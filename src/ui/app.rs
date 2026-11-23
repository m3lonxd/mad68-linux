//! Main eframe::App tying together the seamless Obsidian Studio topbar with truly centered
//! navigation pills, the White MAD68 HE RGB hardware hero, and 6 studio tabs.

use egui::{
    Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Sense, Stroke, UiBuilder, Vec2,
};

use crate::device::BoardState;
use crate::protocol::BRIGHTNESS_MAX;
use crate::devices::DEFAULT_BOARD;
use crate::features::{DeadBand, RapidTrigger};
use crate::profiles::{load_settings, save_settings, AppSettings};
use crate::ui::keyboard_widget::{CanvasMode, KeyboardWidget};
use crate::ui::switch_dial::{draw_switch_performance_card, PerfAction, SwitchPerformanceState};
use crate::ui::tabs::{
    draw_advanced_tab, draw_keymap_tab, draw_lighting_tab, draw_macros_hardware_tab,
    draw_profiles_tab, TabsUiState,
};
use crate::ui::theme::{
    configure_fonts_and_style, draw_checkmark_icon, draw_chevron, draw_info_triangle,
    draw_status_dot, ACCENT_ERR, ACCENT_MINT, ACCENT_MINT_DIM, ACCENT_MINT_RING, ACCENT_WARN,
    BG_CARD, BG_CARD_ALT, BG_CARD_HOVER, BG_OUTER, BG_SURFACE, BORDER, DIVIDER_HAIRLINE,
    HAIRLINE_TOP, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::ui::travel_graph::TravelGraph;
use crate::worker::{ConnectionInfo, DeviceHandle, WorkerCmd, WorkerEvent};

#[cfg(target_os = "linux")]
const PERMISSION_BADGE: &str = "İzin Gerekli (udev)";
#[cfg(not(target_os = "linux"))]
const PERMISSION_BADGE: &str = "İzin Gerekli";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Lighting,
    Keymap,
    Performance,
    Advanced,
    Macros,
    Profiles,
}

impl ActiveTab {
    fn title(self) -> &'static str {
        match self {
            Self::Lighting => "Aydınlatma",
            Self::Keymap => "Tuş Atama",
            Self::Performance => "Performans",
            Self::Advanced => "Gelişmiş Tuşlar",
            Self::Macros => "Makro & Donanım",
            Self::Profiles => "Profiller",
        }
    }

    fn canvas_mode(self) -> CanvasMode {
        match self {
            Self::Lighting => CanvasMode::Lighting,
            Self::Keymap | Self::Macros => CanvasMode::Keymap,
            Self::Advanced => CanvasMode::Advanced,
            Self::Performance | Self::Profiles => CanvasMode::Performance,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Info,
    Ok,
    Err,
}

pub struct Mad68App {
    worker: DeviceHandle,
    settings: AppSettings,
    conn: ConnectionInfo,
    state: BoardState,
    trips_mm: Vec<f32>,
    sample_hz: f32,
    sweep_ms: f32,

    active_tab: ActiveTab,
    hero_collapsed: bool,
    keyboard: KeyboardWidget,
    perf: SwitchPerformanceState,
    graph: TravelGraph,
    tabs_state: TabsUiState,

    toast: String,
    toast_kind: ToastKind,
    confirm_flash_modal: bool,
    worker_telemetry_active: bool,
    /// When the last boosted (brightness > 210) lighting write was sent.
    last_overdrive_push: Option<std::time::Instant>,
    /// Re-send lighting on the next frame (re-apply boost after reconnect, or
    /// pull an overdriven board back under 210 when boost is off).
    repush_light: bool,
}

impl Mad68App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts_and_style(&cc.egui_ctx);
        let settings = load_settings();
        let worker = DeviceHandle::spawn(settings.gain(), settings.telemetry_enabled);
        worker.set_egui_ctx(&cc.egui_ctx);

        let default_state = empty_default_state();
        let telemetry_on = settings.telemetry_enabled;
        let mut app = Self {
            worker,
            settings,
            conn: ConnectionInfo::default(),
            state: default_state,
            trips_mm: vec![0.0; DEFAULT_BOARD.total_keys()],
            sample_hz: 0.0,
            sweep_ms: 0.0,
            active_tab: match std::env::var("MAD68_START_TAB").as_deref() {
                Ok("light") => ActiveTab::Lighting,
                Ok("keymap") => ActiveTab::Keymap,
                Ok("advanced") => ActiveTab::Advanced,
                Ok("macros") => ActiveTab::Macros,
                Ok("profiles") => ActiveTab::Profiles,
                _ => ActiveTab::Performance,
            },
            hero_collapsed: false,
            keyboard: KeyboardWidget::default(),
            perf: SwitchPerformanceState::default(),
            graph: TravelGraph::default(),
            tabs_state: TabsUiState::default(),
            toast: "Hazır.".into(),
            toast_kind: ToastKind::Info,
            confirm_flash_modal: false,
            worker_telemetry_active: telemetry_on,
            last_overdrive_push: None,
            repush_light: false,
        };
        app.tabs_state.hw_overdrive = app.settings.hw_overdrive;
        app.tabs_state.refresh_udev();
        if let Some(b) = app.settings.brightness_ui {
            app.tabs_state.brightness =
                (b as f32).clamp(0.0, crate::protocol::BRIGHTNESS_UI_MAX as f32);
        }
        app
    }

    fn sync_perf_for_focus(&mut self) {
        let (r, c) = self.keyboard.focused;
        let idx = r * self.state.cols + c;
        if let Some(&act) = self.state.actuation.get(idx) {
            self.perf.act_mm = act;
        }
        if let Some(rt) = self.state.rapid_trigger.get(idx) {
            self.perf.rt_enabled = rt.enabled;
            self.perf.rt_press_mm = rt.press_mm;
            self.perf.rt_release_mm = rt.release_mm;
        }
        if let Some(db) = self.state.dead_band {
            self.perf.dead_top_mm = db.top_mm;
            self.perf.dead_bottom_mm = db.bottom_mm;
        }
    }

    fn process_worker_events(&mut self) {
        for ev in self.worker.drain_events() {
            match ev {
                WorkerEvent::ConnectionChanged(c) => {
                    let dropped = self.conn.connected && !c.connected;
                    let after_boost = self
                        .last_overdrive_push
                        .is_some_and(|t| t.elapsed() < OVERDRIVE_DROP_WINDOW);
                    if dropped && after_boost {
                        // Most likely the extra LED current pulled the board under
                        // USB's power budget and it reset: back off for good.
                        self.disable_overdrive(
                            "Klavye BOOST'tan hemen sonra USB'den düştü (güç sınırı olabilir). Donanım BOOST kapatıldı.",
                        );
                    }
                    self.conn = c;
                }
                WorkerEvent::OverdriveResult { requested, applied } => {
                    if let Some(li) = self.state.light.as_mut() {
                        li.brightness = applied;
                    }
                    if applied >= requested {
                        self.toast = format!("BOOST uygulandı: parlaklık {applied}/255 (üretici sınırı 210)");
                        self.toast_kind = ToastKind::Ok;
                    } else if applied <= BRIGHTNESS_MAX {
                        self.disable_overdrive(
                            "Klavye 210 üstünü kabul etmiyor (firmware sınırlıyor). Donanım BOOST kapatıldı; BOOST yalnız RGB güçlendirme yapar.",
                        );
                    } else {
                        self.toast = format!("BOOST kısmen uygulandı: klavye en fazla {applied}/255 kabul etti");
                        self.toast_kind = ToastKind::Ok;
                    }
                }
                WorkerEvent::StateLoaded(st) => {
                    self.state = *st;
                    self.trips_mm.resize(self.state.total_keys, 0.0);
                    self.tabs_state.sync_from_state(&self.state);
                    if let Some(cur) = self.state.light {
                        let want = self.tabs_state.build_light_info().brightness;
                        // The board boots at its saved (<= 210) brightness: re-apply a
                        // UI boost, or bring an overdriven board back when boost is off.
                        if cur.brightness != want
                            && (cur.brightness > BRIGHTNESS_MAX || want > BRIGHTNESS_MAX)
                        {
                            self.repush_light = true;
                        }
                    }
                    self.sync_perf_for_focus();
                    self.toast = format!("{} durumu yüklendi.", self.state.board);
                    self.toast_kind = ToastKind::Ok;
                }
                WorkerEvent::Telemetry(pkt) => {
                    self.trips_mm = pkt.trips_mm;
                    self.sample_hz = pkt.sample_hz;
                    self.sweep_ms = pkt.sweep_ms;
                    if !pkt.focus_samples.is_empty() {
                        self.graph.push_samples(&pkt.focus_samples);
                    }
                }
                WorkerEvent::CommandOk(msg) => {
                    self.toast = msg;
                    self.toast_kind = ToastKind::Ok;
                }
                WorkerEvent::CommandError(err) => {
                    self.toast = err;
                    self.toast_kind = ToastKind::Err;
                }
            }
        }
    }
}

impl eframe::App for Mad68App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.worker.set_egui_ctx(ctx);
        self.process_worker_events();

        let mut pending_cmds: Vec<WorkerCmd> = Vec::new();

        // Seamless Obsidian Topbar (Photo 3: floats directly on #0C0C0C, ZERO bottom divider!)
        egui::TopBottomPanel::top("topbar")
            .frame(
                Frame::NONE
                    .fill(BG_OUTER)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(20, 12)),
            )
            .show(ctx, |ui| {
                let bar_rect = ui
                    .allocate_space(Vec2::new(ui.available_width(), 30.0))
                    .1;

                // Left zone: Clean achromatic brand wordmark (MAD68 HE in muted neutral, NOT green!)
                let left_end_x = ui
                    .scope_builder(
                        UiBuilder::new()
                            .max_rect(bar_rect)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            ui.label(
                                egui::RichText::new("MADLIONS")
                                    .size(14.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(
                                egui::RichText::new("MAD68 HE")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.min_rect().right()
                        },
                    )
                    .inner;

                // Right zone: Calm dark glass connection pill (dot only in mint!) + ghost Yenile + restrained Flash Kaydet
                let right_start_x = ui
                    .scope_builder(
                        UiBuilder::new()
                            .max_rect(bar_rect)
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            let save_btn = egui::Button::new(
                                egui::RichText::new("Flash Kaydet")
                                    .size(11.5)
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(BG_CARD_ALT)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(0.0, 26.0));
                            if ui.add(save_btn).clicked() {
                                self.confirm_flash_modal = true;
                            }

                            let reload_btn = egui::Button::new(
                                egui::RichText::new("Yenile")
                                    .size(11.5)
                                    .color(TEXT_SECONDARY),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(0.0, 26.0));
                            if ui.add(reload_btn).clicked() {
                                pending_cmds.push(WorkerCmd::ReloadState);
                            }

                            let (badge_txt, dot_col) = if self.conn.connected {
                                (
                                    format!(
                                        "{} · v{}",
                                        self.conn.board,
                                        self.conn.protocol_version.unwrap_or(0)
                                    ),
                                    ACCENT_MINT,
                                )
                            } else if self.conn.permission_denied {
                                (PERMISSION_BADGE.into(), ACCENT_ERR)
                            } else {
                                ("Bağlı Değil".into(), ACCENT_WARN)
                            };
                            let pill_font = FontId::proportional(11.0);
                            let badge_text_w = ui.fonts(|f| {
                                f.layout_no_wrap(
                                    badge_txt.clone(),
                                    pill_font.clone(),
                                    TEXT_PRIMARY,
                                )
                                .size()
                                .x
                            });
                            let pill_w = 26.0 + badge_text_w + 12.0;
                            let (pill_rect, _) =
                                ui.allocate_exact_size(Vec2::new(pill_w, 26.0), Sense::hover());
                            let p = ui.painter();
                            p.rect(
                                pill_rect,
                                CornerRadius::same(13),
                                Color32::from_rgb(22, 22, 24),
                                Stroke::new(1.0_f32, BORDER),
                                egui::StrokeKind::Inside,
                            );
                            draw_status_dot(
                                p,
                                Pos2::new(pill_rect.left() + 14.5, pill_rect.center().y),
                                3.4,
                                dot_col,
                            );
                            p.text(
                                Pos2::new(pill_rect.left() + 26.0, pill_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                badge_txt,
                                pill_font,
                                Color32::from_rgb(212, 213, 218),
                            );

                            pill_rect.left()
                        },
                    )
                    .inner;

                // Center zone: Truly centered 6 navigation tabs with Photo-3 #262629 active capsule + 1px top hairline
                let tabs = [
                    ActiveTab::Lighting,
                    ActiveTab::Keymap,
                    ActiveTab::Performance,
                    ActiveTab::Advanced,
                    ActiveTab::Macros,
                    ActiveTab::Profiles,
                ];
                let tab_font = FontId::proportional(12.0);
                let tab_widths: Vec<f32> = tabs
                    .iter()
                    .map(|t| {
                        let tw = ui.fonts(|f| {
                            f.layout_no_wrap(t.title().into(), tab_font.clone(), TEXT_PRIMARY)
                                .size()
                                .x
                        });
                        (tw + 20.0).max(66.0)
                    })
                    .collect();
                let tab_gap = 4.0_f32;
                let total_nav_w: f32 =
                    tab_widths.iter().sum::<f32>() + tab_gap * (tabs.len() as f32 - 1.0);

                // Mathematically center across full bar_rect, safely clamped between left & right zones
                let ideal_x = bar_rect.center().x - total_nav_w * 0.5;
                let min_x = left_end_x + 14.0;
                let max_x = (right_start_x - 14.0 - total_nav_w).max(min_x);
                let nav_x = ideal_x.clamp(min_x, max_x);
                let nav_rect = Rect::from_min_size(
                    Pos2::new(nav_x, bar_rect.top()),
                    Vec2::new(total_nav_w.min((right_start_x - min_x).max(200.0)), bar_rect.height()),
                );

                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(nav_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = tab_gap;
                        for (tab, w) in tabs.into_iter().zip(tab_widths.into_iter()) {
                            let active = self.active_tab == tab;
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
                            let hovered = resp.hovered();
                            let p = ui.painter();
                            if active {
                                p.rect(
                                    r,
                                    CornerRadius::same(14),
                                    Color32::from_rgb(38, 38, 41),
                                    Stroke::new(1.0_f32, BORDER),
                                    egui::StrokeKind::Inside,
                                );
                                p.line_segment(
                                    [
                                        Pos2::new(r.left() + 12.0, r.top() + 0.8),
                                        Pos2::new(r.right() - 12.0, r.top() + 0.8),
                                    ],
                                    Stroke::new(1.0_f32, HAIRLINE_TOP),
                                );
                            } else if hovered {
                                p.rect_filled(
                                    r,
                                    CornerRadius::same(14),
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                                );
                            }
                            let text_col = if active {
                                TEXT_PRIMARY
                            } else if hovered {
                                TEXT_SECONDARY
                            } else {
                                TEXT_MUTED
                            };
                            p.text(
                                r.center(),
                                egui::Align2::CENTER_CENTER,
                                tab.title(),
                                tab_font.clone(),
                                text_col,
                            );
                            if resp.clicked() {
                                self.active_tab = tab;
                            }
                        }
                    },
                );
            });

        // Whisper-quiet borderless obsidian status footer with faint top hairline & monospace path
        egui::TopBottomPanel::bottom("statusbar")
            .frame(
                Frame::NONE
                    .fill(BG_OUTER)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(20, 6)),
            )
            .show(ctx, |ui| {
                let top_r = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(top_r.left(), top_r.top() - 6.0),
                        Pos2::new(top_r.right(), top_r.top() - 6.0),
                    ],
                    Stroke::new(1.0_f32, DIVIDER_HAIRLINE),
                );
                ui.horizontal(|ui| {
                    let icon_rect = ui.allocate_space(Vec2::splat(12.0)).1;
                    match self.toast_kind {
                        ToastKind::Ok => {
                            draw_checkmark_icon(ui.painter(), icon_rect.center(), 8.5, ACCENT_MINT)
                        }
                        ToastKind::Err => {
                            draw_info_triangle(ui.painter(), icon_rect.center(), 8.5, ACCENT_WARN)
                        }
                        ToastKind::Info => {
                            draw_status_dot(ui.painter(), icon_rect.center(), 2.5, TEXT_MUTED)
                        }
                    }
                    let msg_col = match self.toast_kind {
                        ToastKind::Err => ACCENT_WARN,
                        _ => TEXT_MUTED,
                    };
                    ui.label(egui::RichText::new(&self.toast).size(11.0).color(msg_col));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let path_disp = if self.conn.path.is_empty() {
                            "—"
                        } else {
                            self.conn.path.as_str()
                        };
                        ui.label(
                            egui::RichText::new(format!("{} · {path_disp}", self.state.product_id))
                                .font(FontId::monospace(10.5))
                                .color(TEXT_MUTED),
                        );
                    });
                });
            });

        // Main Obsidian Workspace (20px generous studio padding)
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(BG_OUTER)
                    .inner_margin(Margin::symmetric(20, 6)),
            )
            .show(ctx, |ui| {
                // Collapsible White MAD68 HE RGB Hero Stage!
                if !self.hero_collapsed {
                    if self.active_tab != ActiveTab::Keymap {
                        self.keyboard.active_layer = 0;
                    }
                    self.keyboard.light_preview = if self.state.light.is_none() {
                        Some(self.tabs_state.build_light_info())
                    } else {
                        None
                    };
                    if let Some((fr, fc)) = self.keyboard.ui(
                        ui,
                        &self.state,
                        &self.trips_mm,
                        self.active_tab.canvas_mode(),
                        self.settings.show_lanyard,
                    ) {
                        self.sync_perf_for_focus();
                        pending_cmds.push(WorkerCmd::SetFocusedKey(Some((fr, fc))));
                        self.graph.clear();
                    }
                }

                // Centered Photo-3 minimal chevron stage divider
                ui.vertical_centered(|ui| {
                    let size = if self.hero_collapsed {
                        Vec2::new(136.0, 22.0)
                    } else {
                        Vec2::new(40.0, 16.0)
                    };
                    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
                    let hovered = resp.hovered();
                    let col = if hovered { TEXT_PRIMARY } else { TEXT_MUTED };
                    if self.hero_collapsed {
                        ui.painter().rect(
                            rect,
                            CornerRadius::same(11),
                            if hovered { BG_CARD_HOVER } else { BG_SURFACE },
                            Stroke::new(1.0_f32, if hovered { ACCENT_MINT_RING } else { BORDER }),
                            egui::StrokeKind::Inside,
                        );
                        draw_chevron(
                            ui.painter(),
                            Pos2::new(rect.left() + 16.0, rect.center().y),
                            4.5,
                            false,
                            col,
                        );
                        ui.painter().text(
                            Pos2::new(rect.left() + 26.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Klavyeyi Göster",
                            FontId::proportional(11.0),
                            col,
                        );
                    } else {
                        if hovered {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(8),
                                Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                            );
                        }
                        draw_chevron(ui.painter(), rect.center(), 5.0, true, col);
                    }
                    if resp.clicked() {
                        self.hero_collapsed = !self.hero_collapsed;
                    }
                    resp.on_hover_text(if self.hero_collapsed {
                        "Klavyeyi Göster"
                    } else {
                        "Klavyeyi Gizle"
                    });
                });

                ui.add_space(6.0);

                // Active Tab Content (generous 14px inter-card gutter!)
                ui.spacing_mut().item_spacing.x = 14.0;
                match self.active_tab {
                    ActiveTab::Performance => {
                        let sel = self.keyboard.selected_vec();
                        let (fr, fc) = self.keyboard.focused;
                        let legend = self
                            .state
                            .layers
                            .first()
                            .and_then(|l| l.get(fr))
                            .and_then(|r| r.get(fc))
                            .map(|&kc| crate::keycodes::label(kc))
                            .unwrap_or_else(|| {
                                crate::layout::fallback_legend(fr, fc, self.state.cols)
                            });

                        ui.columns(2, |cols| {
                            cols[0].spacing_mut().item_spacing.x = 8.0;
                            cols[1].spacing_mut().item_spacing.x = 8.0;

                            if let Some(act) = draw_switch_performance_card(
                                &mut cols[0],
                                &mut self.perf,
                                sel.len(),
                                &legend,
                            ) {
                                if sel.is_empty() {
                                    self.toast = "Önce klavyeden en az bir tuş seçin.".into();
                                    self.toast_kind = ToastKind::Err;
                                } else {
                                    match act {
                                        PerfAction::ApplyActuation(mm) => {
                                            for &(r, c) in &sel {
                                                let idx = r * self.state.cols + c;
                                                if idx < self.state.actuation.len() {
                                                    self.state.actuation[idx] = mm;
                                                }
                                            }
                                            pending_cmds.push(WorkerCmd::SetActuation {
                                                keys: sel.clone(),
                                                mm,
                                            });
                                        }
                                        PerfAction::ApplyRt {
                                            enabled,
                                            press_mm,
                                            release_mm,
                                        } => {
                                            for &(r, c) in &sel {
                                                let idx = r * self.state.cols + c;
                                                if let Some(slot) =
                                                    self.state.rapid_trigger.get_mut(idx)
                                                {
                                                    slot.enabled = enabled;
                                                    slot.press_mm = press_mm;
                                                    slot.release_mm = release_mm;
                                                }
                                            }
                                            pending_cmds.push(WorkerCmd::SetRapidTrigger {
                                                keys: sel.clone(),
                                                enabled,
                                                press_mm,
                                                release_mm,
                                            });
                                        }
                                        PerfAction::ApplyDeadBand { top_mm, bottom_mm } => {
                                            let db = DeadBand { top_mm, bottom_mm };
                                            self.state.dead_band = Some(db);
                                            pending_cmds.push(WorkerCmd::SetDeadBand(db));
                                        }
                                        PerfAction::ApplyPreset {
                                            act_mm,
                                            rt_on,
                                            press_mm,
                                            release_mm,
                                        } => {
                                            for &(r, c) in &sel {
                                                let idx = r * self.state.cols + c;
                                                if idx < self.state.actuation.len() {
                                                    self.state.actuation[idx] = act_mm;
                                                }
                                                if let Some(slot) =
                                                    self.state.rapid_trigger.get_mut(idx)
                                                {
                                                    slot.enabled = rt_on;
                                                    slot.press_mm = press_mm;
                                                    slot.release_mm = release_mm;
                                                }
                                            }
                                            pending_cmds.push(WorkerCmd::SetActuation {
                                                keys: sel.clone(),
                                                mm: act_mm,
                                            });
                                            pending_cmds.push(WorkerCmd::SetRapidTrigger {
                                                keys: sel.clone(),
                                                enabled: rt_on,
                                                press_mm,
                                                release_mm,
                                            });
                                        }
                                    }
                                }
                            }

                            if let Some(en) = self.graph.ui(
                                &mut cols[1],
                                self.perf.act_mm,
                                &legend,
                                self.sample_hz,
                                self.sweep_ms,
                            ) {
                                self.settings.telemetry_enabled = en;
                                save_settings(&self.settings);
                                pending_cmds.push(WorkerCmd::SetTelemetryEnabled(en));
                            }
                        });
                    }
                    ActiveTab::Lighting => {
                        let sel = self.keyboard.selected_vec();
                        let prev = self.toast.clone();
                        draw_lighting_tab(
                            ui,
                            &mut self.tabs_state,
                            &mut self.state,
                            &mut self.settings,
                            &sel,
                            &mut pending_cmds,
                            &mut self.toast,
                        );
                        if self.toast != prev {
                            self.toast_kind = ToastKind::Info;
                        }
                    }
                    ActiveTab::Keymap => {
                        let sel = self.keyboard.selected_vec();
                        let mut lyr = self.keyboard.active_layer;
                        let prev = self.toast.clone();
                        draw_keymap_tab(
                            ui,
                            &mut self.tabs_state,
                            &mut self.state,
                            &mut lyr,
                            &sel,
                            self.keyboard.focused,
                            &mut pending_cmds,
                            &mut self.toast,
                        );
                        if self.toast != prev {
                            self.toast_kind = ToastKind::Info;
                        }
                        self.keyboard.active_layer = lyr;
                    }
                    ActiveTab::Advanced => {
                        let sel = self.keyboard.selected_vec();
                        let prev = self.toast.clone();
                        draw_advanced_tab(
                            ui,
                            &mut self.tabs_state,
                            &self.state,
                            &sel,
                            self.keyboard.focused,
                            &mut pending_cmds,
                            &mut self.toast,
                        );
                        if self.toast != prev {
                            self.toast_kind = ToastKind::Info;
                        }
                    }
                    ActiveTab::Macros => {
                        draw_macros_hardware_tab(
                            ui,
                            &mut self.tabs_state,
                            &self.state,
                            &mut pending_cmds,
                        );
                    }
                    ActiveTab::Profiles => {
                        let prev = self.toast.clone();
                        draw_profiles_tab(
                            ui,
                            &mut self.tabs_state,
                            &self.state,
                            &mut self.settings,
                            &mut pending_cmds,
                            &mut self.toast,
                        );
                        if self.toast != prev {
                            self.toast_kind = ToastKind::Info;
                        }
                    }
                }
            });

        // Confirmation dialog for permanent Flash write
        if self.confirm_flash_modal {
            egui::Window::new("Kalıcı Flash Kaydı")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(
                    Frame::window(&ctx.style())
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CornerRadius::same(12)),
                )
                .show(ctx, |ui| {
                    ui.label("Mevcut Actuation, Rapid Trigger ve RGB ayarları klavye flash belleğine kalıcı yazılsın mı?");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new("Evet, Flash'a Yaz")
                                    .fill(ACCENT_MINT_DIM)
                                    .stroke(Stroke::new(1.0_f32, ACCENT_MINT_RING)),
                            )
                            .clicked()
                        {
                            pending_cmds.push(WorkerCmd::CommitFlash);
                            self.confirm_flash_modal = false;
                        }
                        if ui.button("Vazgeç").clicked() {
                            self.confirm_flash_modal = false;
                        }
                    });
                });
        }

        // Flush debounced live lighting slider edits cleanly
        self.tabs_state.flush_pending_light(&mut pending_cmds);
        if self.tabs_state.pending_light_push.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(45));
        }

        // Smart telemetry pacing: run 77 Hz Hall-Effect polling only on Performans tab (frees USB HID for Aydınlatma!)
        let want_telem =
            self.active_tab == ActiveTab::Performance && !self.graph.paused && self.settings.telemetry_enabled;
        if want_telem != self.worker_telemetry_active {
            self.worker_telemetry_active = want_telem;
            pending_cmds.push(WorkerCmd::SetTelemetryEnabled(want_telem));
        }

        if std::mem::take(&mut self.repush_light) && self.conn.connected {
            let li = self.tabs_state.build_light_info();
            self.state.light = Some(li);
            pending_cmds.push(WorkerCmd::SetLightInfo(li));
        }

        for cmd in pending_cmds {
            let boosted = match &cmd {
                WorkerCmd::SetLightInfo(li) => li.brightness > BRIGHTNESS_MAX,
                WorkerCmd::SetLedGain {
                    reapply_light: Some(li),
                    ..
                } => li.brightness > BRIGHTNESS_MAX,
                _ => false,
            };
            if boosted {
                self.last_overdrive_push = Some(std::time::Instant::now());
            }
            self.worker.send(cmd);
        }
    }
}

/// A disconnect this soon after a boosted write is treated as a power brown-out.
const OVERDRIVE_DROP_WINDOW: std::time::Duration = std::time::Duration::from_secs(6);

impl Mad68App {
    fn disable_overdrive(&mut self, why: &str) {
        self.settings.hw_overdrive = false;
        self.tabs_state.hw_overdrive = false;
        self.last_overdrive_push = None;
        save_settings(&self.settings);
        self.toast = why.to_string();
        self.toast_kind = ToastKind::Err;
    }
}

fn empty_default_state() -> BoardState {
    let total = DEFAULT_BOARD.total_keys();
    let rt = (0..total)
        .map(|i| RapidTrigger {
            row: (i / DEFAULT_BOARD.cols) as u8,
            col: (i % DEFAULT_BOARD.cols) as u8,
            enabled: false,
            release_mm: 0.30,
            press_mm: 0.30,
        })
        .collect();
    BoardState {
        board: DEFAULT_BOARD.name.into(),
        product_id: format!("0x{:04x}", DEFAULT_BOARD.product_id),
        path: String::new(),
        rows: DEFAULT_BOARD.rows,
        cols: DEFAULT_BOARD.cols,
        matrix_layers: DEFAULT_BOARD.layers,
        total_keys: total,
        form_factor: DEFAULT_BOARD.form_factor().into(),
        board_verified: true,
        protocol_version: None,
        protocol_version_known: false,
        writes_allowed: false,
        populated: vec![true; total],
        actuation: vec![1.50; total],
        rapid_trigger: rt,
        key_colors: vec![[44, 224, 127]; total],
        light: None,
        box_light: None,
        dead_band: None,
        feature: None,
        game_mode: 0,
        bottom_optimize: 0,
        layers: Vec::new(),
        advanced_keys: Vec::new(),
        dks: Vec::new(),
        tap_dance: Vec::new(),
        macros: Vec::new(),
        macro_count: 16,
        macro_buffer_size: 512,
        capabilities: Default::default(),
    }
}
