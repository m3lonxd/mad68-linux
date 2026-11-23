//! Secondary Obsidian Studio tabs: Aydınlatma, Tuş Atama, Gelişmiş Tuşlar, Makro & Donanım, Profiller.
//! Shares identical achromatic obsidian tokens, animated pill toggles, monospace hex/codes,
//! and strict <= 2.5% mint accent discipline with the Performans tab.

use std::time::Instant;

use egui::{Color32, CornerRadius, FontId, Frame, Margin, Pos2, Sense, Stroke, Ui, Vec2};

use crate::device::BoardState;
use crate::features::{
    AdvancedKey, BoxLight, Dks, DksAction, KeyboardFeature, LightInfo, MacroStep, TapDance,
};
use crate::hidraw::enumerate_hidraw;
use crate::keycodes::{basic_key_options, label as keycode_label, picker_categories};
use crate::profiles::{
    capture_from_state, delete_profile, list_profiles, load_profile, profiles_dir, save_profile,
    AppSettings, ProfileDoc,
};
use crate::protocol::{
    boost_rgb, effect_meta, hw_brightness, is_animated_effect, is_colour_effect,
    ui_brightness_from_hw, AdvancedKeyMode, BRIGHTNESS_MAX, BRIGHTNESS_UI_MAX, DEFAULT_EFFECT_COLOUR, DEFAULT_EFFECT_SPEED, LIGHT_EFFECTS, VENDOR_ID,
};
use crate::ui::theme::{
    draw_status_dot, draw_thin_divider, mint_slider, mint_toggle, studio_card, ACCENT_MINT,
    ACCENT_MINT_DIM, ACCENT_MINT_RING, BG_CARD_ALT, BG_SURFACE, BORDER, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};
use crate::worker::WorkerCmd;

pub struct TabsUiState {
    // Lighting
    pub effect_id: u8,
    pub last_nonzero_effect: u8,
    pub brightness: f32,
    /// Mirrors `AppSettings::hw_overdrive`.
    pub hw_overdrive: bool,
    pub speed: f32,
    pub color: [u8; 3],
    pub box_mode: u8,
    pub box_bri: f32,
    pub box_spd: f32,
    pub box_colorful: bool,
    pub base_key_colors: Vec<[u8; 3]>,
    pub pending_light_push: Option<LightInfo>,
    pub last_light_push_at: Option<Instant>,

    // Keymap
    pub keymap_cat_idx: usize,
    pub hex_input: String,

    // Advanced
    pub adv_slot: usize,
    pub adv_mode: AdvancedKeyMode,
    pub adv_layer: u8,
    pub adv_k1: (usize, usize),
    pub adv_k2: (usize, usize),
    pub td_slot: usize,
    pub td_tap: u16,
    pub td_hold: u16,
    pub td_ms: u16,
    pub dks_slot: usize,
    pub dks_actions: [DksAction; 4],

    // Macros & Hardware
    pub macro_slot: usize,
    pub macro_steps: Vec<MacroStep>,
    pub macro_text: String,
    pub macro_step_kind: usize, // 0=tap,1=down,2=up
    pub macro_key_idx: usize,
    pub macro_delay_ms: u16,
    pub feat: KeyboardFeature,
    pub game_mode: u8,
    pub bottom_opt: bool,

    // Profiles
    pub profile_names: Vec<String>,
    pub selected_profile: Option<String>,
    pub new_profile_name: String,
    pub udev_summary: String,
}

impl Default for TabsUiState {
    fn default() -> Self {
        Self {
            effect_id: 5,
            last_nonzero_effect: 5,
            brightness: BRIGHTNESS_MAX as f32,
            hw_overdrive: true,
            speed: 128.0,
            color: [44, 224, 127],
            box_mode: 0,
            box_bri: 150.0,
            box_spd: 128.0,
            box_colorful: false,
            base_key_colors: Vec::new(),
            pending_light_push: None,
            last_light_push_at: None,

            keymap_cat_idx: 0,
            hex_input: "0x0004".into(),

            adv_slot: 0,
            adv_mode: AdvancedKeyMode::Socd,
            adv_layer: 0,
            adv_k1: (2, 1),
            adv_k2: (2, 3),
            td_slot: 0,
            td_tap: 0x0004,
            td_hold: 0x0028,
            td_ms: 200,
            dks_slot: 0,
            dks_actions: [DksAction::default(); 4],

            macro_slot: 0,
            macro_steps: Vec::new(),
            macro_text: String::new(),
            macro_step_kind: 0,
            macro_key_idx: 4,
            macro_delay_ms: 50,
            feat: KeyboardFeature::default(),
            game_mode: 0,
            bottom_opt: false,

            profile_names: list_profiles(),
            selected_profile: None,
            new_profile_name: String::new(),
            udev_summary: String::new(),
        }
    }
}

impl TabsUiState {
    pub fn sync_from_state(&mut self, state: &BoardState) {
        if let Some(li) = state.light {
            self.effect_id = li.effect;
            if li.effect != 0 {
                self.last_nonzero_effect = li.effect;
            }
            if li.brightness > BRIGHTNESS_MAX {
                // Board is running a hardware boost: show where it sits on the 0..=500 scale.
                self.brightness = ui_brightness_from_hw(li.brightness);
            } else if !(li.brightness >= BRIGHTNESS_MAX
                && self.brightness > BRIGHTNESS_MAX as f32)
            {
                // Keep a UI boost (211..=500) when the board reports its 210 ceiling.
                self.brightness = li.brightness as f32;
            }
            self.speed = li.speed.max(1) as f32;
            if li.r != 0 || li.g != 0 || li.b != 0 {
                self.color = [li.r, li.g, li.b];
            }
        }
        if let Some(bx) = state.box_light {
            self.box_mode = bx.mode;
            self.box_bri = bx.brightness.min(BRIGHTNESS_MAX) as f32;
            self.box_spd = bx.speed.max(1) as f32;
            self.box_colorful = bx.colorful != 0;
        }
        if !state.key_colors.is_empty() && self.brightness <= BRIGHTNESS_MAX as f32 {
            self.base_key_colors = state.key_colors.clone();
        }
        if let Some(ak) = state.advanced_keys.get(self.adv_slot) {
            self.adv_mode = ak.mode_enum();
            self.adv_layer = ak.layer;
            self.adv_k1 = (ak.key1_row as usize, ak.key1_col as usize);
            self.adv_k2 = (ak.key2_row as usize, ak.key2_col as usize);
        }
        if let Some(td) = state.tap_dance.get(self.td_slot) {
            self.td_tap = td.tap;
            self.td_hold = td.hold;
            self.td_ms = td.timer_ms.max(50);
        }
        if let Some(d) = state.dks.get(self.dks_slot) {
            self.dks_actions = d.actions;
        }
        if let Some(m) = state.macros.get(self.macro_slot) {
            self.macro_steps = m.clone();
        }
        if let Some(f) = state.feature {
            self.feat = f;
        }
        self.game_mode = state.game_mode;
        self.bottom_opt = state.bottom_optimize != 0;
        self.refresh_udev();
    }

    pub fn refresh_udev(&mut self) {
        let ifaces = enumerate_hidraw(Some(VENDOR_ID));
        if ifaces.is_empty() {
            self.udev_summary = "VID 0x373B aygıtı şu anda algılanmadı.".into();
            return;
        }
        let lines: Vec<String> = ifaces
            .into_iter()
            .map(|d| {
                let perm = if d.accessible { "Erişim OK" } else { "İZİN YOK" };
                format!(
                    "• {} (PID 0x{:04X}, UP=0x{:04X}): {perm}",
                    d.path,
                    d.product_id,
                    d.usage_page.unwrap_or(0)
                )
            })
            .collect();
        self.udev_summary = lines.join("\n");
    }
    pub fn build_light_info(&self) -> LightInfo {
        let spd = if is_animated_effect(self.effect_id) && self.speed < 1.0 {
            DEFAULT_EFFECT_SPEED
        } else {
            self.speed.round().clamp(1.0, 255.0) as u8
        };
        let mut rgb = self.color;
        if is_colour_effect(self.effect_id) && rgb == [0, 0, 0] {
            rgb = DEFAULT_EFFECT_COLOUR;
        }
        let boosted = boost_rgb(rgb, self.brightness);
        LightInfo {
            effect: self.effect_id,
            speed: spd,
            r: boosted[0],
            g: boosted[1],
            b: boosted[2],
            brightness: hw_brightness(self.brightness, self.hw_overdrive),
        }
    }

    pub fn flush_pending_light(&mut self, cmds: &mut Vec<WorkerCmd>) {
        if let Some(li) = self.pending_light_push {
            let ready = self
                .last_light_push_at
                .is_none_or(|at| at.elapsed().as_millis() >= 40);
            if ready {
                self.pending_light_push = None;
                self.last_light_push_at = Some(Instant::now());
                cmds.push(WorkerCmd::SetLightInfo(li));
            }
        }
    }
}

fn studio_pill_tag(ui: &mut Ui, text: &str, live_dot: bool, mono: bool) {
    let font = if mono {
        FontId::monospace(10.5)
    } else {
        FontId::proportional(10.5)
    };
    let text_col = if mono || live_dot {
        TEXT_SECONDARY
    } else {
        TEXT_MUTED
    };
    let text_w = ui.fonts(|f| f.layout_no_wrap(text.into(), font.clone(), text_col).size().x);
    let dot_extra = if live_dot { 12.0 } else { 0.0 };
    let pill_w = 9.0 + dot_extra + text_w + 9.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(pill_w, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(10),
        BG_SURFACE,
        Stroke::new(1.0_f32, BORDER),
        egui::StrokeKind::Inside,
    );
    if live_dot {
        draw_status_dot(
            p,
            Pos2::new(rect.left() + 12.0, rect.center().y),
            2.5,
            ACCENT_MINT,
        );
    }
    p.text(
        Pos2::new(rect.left() + 9.0 + dot_extra, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        text_col,
    );
}

fn studio_tab_pill(ui: &mut Ui, selected: bool, text: &str) -> bool {
    let btn = egui::Button::new(
        egui::RichText::new(text)
            .size(11.5)
            .color(if selected { TEXT_PRIMARY } else { TEXT_MUTED }),
    )
    .fill(if selected {
        Color32::from_rgb(40, 40, 44)
    } else {
        BG_SURFACE
    })
    .stroke(Stroke::new(
        1.0_f32,
        if selected { ACCENT_MINT_RING } else { BORDER },
    ))
    .corner_radius(CornerRadius::same(12));
    ui.add(btn).clicked()
}

/// Restrained primary CTA button (calm elevated obsidian with subtle mint rim, zero neon box clash).
fn primary_studio_button(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(11.8).color(TEXT_PRIMARY))
            .fill(Color32::from_rgb(42, 42, 46))
            .stroke(Stroke::new(1.0_f32, ACCENT_MINT_RING))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 26.0)),
    )
    .clicked()
}

fn toggle_row(ui: &mut Ui, val: &mut bool, label: &str) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        if mint_toggle(ui, val).changed() {
            changed = true;
        }
        ui.label(
            egui::RichText::new(label)
                .size(12.0)
                .color(if *val { TEXT_PRIMARY } else { TEXT_SECONDARY }),
        );
    });
    changed
}

fn subtle_divider(ui: &mut Ui) {
    ui.add_space(8.0);
    draw_thin_divider(ui);
    ui.add_space(8.0);
}

fn short_effect_label(id: u8) -> &'static str {
    match id {
        1 => "Özel RGB",
        2 => "Sabit Renk",
        3 => "Odak",
        4 => "Gökkuşağı Dik",
        5 => "Gökkuşağı Yat",
        6 => "Tek Renk Nefes",
        7 => "Şerit Dalga 1",
        8 => "Şerit Dalga 2",
        9 => "Dönen Kuşak 1",
        11 => "Dönen Kuşak 2",
        13 => "Spektrum Döngü",
        19 => "Renkli Girdap 1",
        23 => "Renkli Girdap 2",
        25 => "Yılbaşı",
        26 => "Spektrum Nefes",
        28 => "Spektrum Akışı",
        30 => "Dijital Yağmur",
        31 => "Tepkime",
        36 => "Haç Işığı",
        39 => "Parmak Gökkuşağı",
        _ => "Efekt",
    }
}

fn persist_brightness(settings: &mut AppSettings, t: &TabsUiState) {
    let v = if t.brightness > BRIGHTNESS_MAX as f32 {
        Some(t.brightness.round() as u16)
    } else {
        None
    };
    if settings.brightness_ui != v {
        settings.brightness_ui = v;
        crate::profiles::save_settings(settings);
    }
}

pub fn draw_lighting_tab(
    ui: &mut Ui,
    t: &mut TabsUiState,
    state: &mut BoardState,
    settings: &mut AppSettings,
    selected: &[(usize, usize)],
    cmds: &mut Vec<WorkerCmd>,
    toast: &mut String,
) {
    let queue_light_debounced = |t: &mut TabsUiState, state: &mut BoardState| {
        if t.effect_id != 0 {
            t.last_nonzero_effect = t.effect_id;
        }
        let li = t.build_light_info();
        state.light = Some(li);
        t.pending_light_push = Some(li);
    };

    let push_light_now = |t: &mut TabsUiState, state: &mut BoardState, cmds: &mut Vec<WorkerCmd>| {
        if t.effect_id != 0 {
            t.last_nonzero_effect = t.effect_id;
        }
        let li = t.build_light_info();
        state.light = Some(li);
        t.pending_light_push = None;
        t.last_light_push_at = Some(Instant::now());
        cmds.push(WorkerCmd::SetLightInfo(li));
    };

    // Re-push per-key colours with RGB overdrive applied (Özel mode only).
    let push_boosted_keys_if_custom =
        |t: &mut TabsUiState, state: &mut BoardState, cmds: &mut Vec<WorkerCmd>| {
            if t.effect_id != 1 {
                return;
            }
            if t.base_key_colors.is_empty() {
                t.base_key_colors = state.key_colors.clone();
            }
            if t.base_key_colors.is_empty() {
                return;
            }
            let boosted: Vec<[u8; 3]> = t
                .base_key_colors
                .iter()
                .map(|&c| boost_rgb(c, t.brightness))
                .collect();
            state.key_colors = boosted.clone();
            cmds.push(WorkerCmd::SetKeyColors(boosted));
        };

    ui.columns(2, |cols| {
        cols[0].spacing_mut().item_spacing.x = 8.0;
        cols[1].spacing_mut().item_spacing.x = 8.0;

        // Left Card: Compact Live-Apply Lighting Controls
        studio_card(&mut cols[0], |ui| {
            let card_w = ui.available_width();
            ui.set_max_width(card_w);
            ui.set_min_height(ui.available_height());

            let has_speed = effect_meta(t.effect_id)
                .map(|m| m.has_speed)
                .unwrap_or_else(|| is_animated_effect(t.effect_id));

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Aydınlatma")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                let mut is_on = t.effect_id != 0;
                if mint_toggle(ui, &mut is_on).changed() {
                    t.effect_id = if is_on {
                        t.last_nonzero_effect.max(1)
                    } else {
                        0
                    };
                    push_light_now(t, state, cmds);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_studio_button(ui, "Kaydet") {
                        push_light_now(t, state, cmds);
                        cmds.push(WorkerCmd::SaveLighting);
                    }
                    let mode_tag = if t.effect_id == 0 {
                        "Kapalı"
                    } else if t.effect_id == 1 {
                        "Özel"
                    } else if has_speed {
                        "Canlı"
                    } else {
                        "Sabit"
                    };
                    studio_pill_tag(ui, mode_tag, t.effect_id != 0, false);
                    if t.brightness > BRIGHTNESS_MAX as f32 {
                        studio_pill_tag(ui, "BOOST", true, true);
                    }
                });
            });

            ui.add_space(8.0);

            // All 20 effects visible at once (4 columns x 5 rows), plain Turkish labels
            let col_w = ((card_w - 24.0) / 4.0).floor().max(90.0);
            egui::Grid::new("rgb_eff_grid")
                .num_columns(4)
                .spacing([5.0, 4.0])
                .show(ui, |ui| {
                    let mut n = 0usize;
                    for eff in LIGHT_EFFECTS.iter().filter(|e| e.id != 0) {
                        let sel = t.effect_id == eff.id;
                        let btn = egui::Button::new(
                            egui::RichText::new(short_effect_label(eff.id))
                                .size(10.5)
                                .color(if sel { TEXT_PRIMARY } else { TEXT_MUTED }),
                        )
                        .fill(if sel { Color32::from_rgb(40, 40, 44) } else { BG_SURFACE })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if sel { ACCENT_MINT_RING } else { BORDER },
                        ))
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(col_w, 22.0));
                        let resp = ui
                            .add(btn)
                            .on_hover_text(format!("{} ({})", eff.tr_name, eff.en_name));
                        if resp.clicked() {
                            t.effect_id = eff.id;
                            push_light_now(t, state, cmds);
                            if eff.id == 1 {
                                push_boosted_keys_if_custom(t, state, cmds);
                            }
                        }
                        n += 1;
                        if n % 4 == 0 {
                            ui.end_row();
                        }
                    }
                });

            ui.add_space(8.0);

            // Brightness 0..=500: 0-210 hardware PWM, 211-500 RGB overdrive
            ui.horizontal(|ui| {
                ui.add_sized(
                    Vec2::new(64.0, 20.0),
                    egui::Label::new(
                        egui::RichText::new("Parlaklık")
                            .size(12.0)
                            .color(TEXT_SECONDARY),
                    )
                    .selectable(false),
                );
                let max_btn_w = 46.0;
                let item_gap = ui.spacing().item_spacing.x;
                let slider_w = (card_w - 64.0 - max_btn_w - item_gap * 2.0 - 4.0).max(110.0);
                let resp = mint_slider(
                    ui,
                    &mut t.brightness,
                    0.0..=(BRIGHTNESS_UI_MAX as f32),
                    1.0,
                    "",
                    slider_w,
                )
                .on_hover_text(if t.hw_overdrive {
                    "0–210: üretici sınırı · 211–500: BOOST — klavyeye 255'e kadar gerçek parlaklık + RGB güçlendirme (flash'a hep 210 kaydedilir)"
                } else {
                    "0–210: donanım parlaklığı · 211–500: yalnız RGB kanal güçlendirme (Donanım BOOST kapalı)"
                });
                if resp.drag_stopped() || resp.clicked() {
                    push_light_now(t, state, cmds);
                    push_boosted_keys_if_custom(t, state, cmds);
                    persist_brightness(settings, t);
                } else if resp.changed() {
                    queue_light_debounced(t, state);
                }
                let at_max = t.brightness >= BRIGHTNESS_UI_MAX as f32;
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("MAX")
                                .size(10.5)
                                .strong()
                                .color(if at_max { ACCENT_MINT } else { TEXT_PRIMARY }),
                        )
                        .fill(BG_CARD_ALT)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if at_max { ACCENT_MINT_RING } else { BORDER },
                        ))
                        .min_size(Vec2::new(42.0, 22.0)),
                    )
                    .on_hover_text("En yüksek parlaklık (500)")
                    .clicked()
                {
                    t.brightness = BRIGHTNESS_UI_MAX as f32;
                    push_light_now(t, state, cmds);
                    push_boosted_keys_if_custom(t, state, cmds);
                    persist_brightness(settings, t);
                }
            });

            // Effect speed: always visible, enabled only for animated effects
            ui.add_space(4.0);
            ui.add_enabled_ui(has_speed, |ui| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        Vec2::new(64.0, 20.0),
                        egui::Label::new(
                            egui::RichText::new("Efekt Hızı")
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                        )
                        .selectable(false),
                    );
                    let w = (card_w - 64.0 - ui.spacing().item_spacing.x - 4.0).max(110.0);
                    let resp = mint_slider(ui, &mut t.speed, 1.0..=255.0, 1.0, "", w);
                    if resp.drag_stopped() || resp.clicked() {
                        push_light_now(t, state, cmds);
                    } else if resp.changed() {
                        queue_light_debounced(t, state);
                    }
                });
            });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_sized(
                    Vec2::new(64.0, 20.0),
                    egui::Label::new(
                        egui::RichText::new("Renk")
                            .size(12.0)
                            .color(TEXT_SECONDARY),
                    )
                    .selectable(false),
                );
                if ui.color_edit_button_srgb(&mut t.color).changed() {
                    queue_light_debounced(t, state);
                }
                for hx in [
                    [255, 255, 255],
                    [44, 224, 127],
                    [255, 42, 60],
                    [255, 136, 0],
                    [255, 230, 0],
                    [0, 212, 255],
                    [41, 121, 255],
                    [168, 85, 247],
                    [255, 51, 204],
                ] {
                    let c = Color32::from_rgb(hx[0], hx[1], hx[2]);
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::click());
                    if t.color == hx {
                        ui.painter().circle_stroke(
                            r.center(),
                            9.0,
                            Stroke::new(1.5_f32, TEXT_PRIMARY),
                        );
                    } else if resp.hovered() {
                        ui.painter().circle_stroke(
                            r.center(),
                            8.8,
                            Stroke::new(1.1_f32, ACCENT_MINT_RING),
                        );
                    }
                    ui.painter().circle_filled(r.center(), 7.2, c);
                    if resp.clicked() {
                        t.color = hx;
                        push_light_now(t, state, cmds);
                    }
                }
                ui.add_space(4.0);
                studio_pill_tag(
                    ui,
                    &format!("#{:02X}{:02X}{:02X}", t.color[0], t.color[1], t.color[2]),
                    false,
                    true,
                );
            });

            subtle_divider(ui);

            let mut full_power = !settings.calibrated_led_gain;
            if toggle_row(ui, &mut full_power, "Tam Güç (Maks. Parlaklık)") {
                settings.calibrated_led_gain = !full_power;
                crate::profiles::save_settings(settings);
                let li = t.build_light_info();
                state.light = Some(li);
                cmds.push(WorkerCmd::SetLedGain {
                    gain: settings.gain(),
                    reapply_light: Some(li),
                    reapply_colors: if li.effect == 1 {
                        Some(state.key_colors.clone())
                    } else {
                        None
                    },
                });
            }

            let mut overdrive = settings.hw_overdrive;
            if toggle_row(ui, &mut overdrive, "Donanım BOOST (210 üstü, en fazla 255)") {
                settings.hw_overdrive = overdrive;
                t.hw_overdrive = overdrive;
                crate::profiles::save_settings(settings);
                push_light_now(t, state, cmds);
            }
            if settings.hw_overdrive {
                ui.label(
                    egui::RichText::new(
                        "Üretici sınırının üstü. Flash'a hep 210 yazılır; klavye USB'den düşerse otomatik kapanır.",
                    )
                    .size(10.5)
                    .color(TEXT_MUTED),
                );
            }
        });

        // Right Card: Fast Sparse Per-Key Painter + Collapsible Box Light
        studio_card(&mut cols[1], |ui| {
            let r_card_w = ui.available_width();
            ui.set_max_width(r_card_w);
            ui.set_min_height(ui.available_height());

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Tuş Boyama")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    studio_pill_tag(
                        ui,
                        &format!("{} tuş seçili", selected.len()),
                        !selected.is_empty(),
                        false,
                    );
                });
            });
            ui.add_space(10.0);

            let ensure_custom_mode = |t: &mut TabsUiState, state: &mut BoardState, cmds: &mut Vec<WorkerCmd>| {
                if t.effect_id != 1 || state.light.is_none_or(|l| l.effect != 1) {
                    t.effect_id = 1;
                    t.last_nonzero_effect = 1;
                    let li = t.build_light_info();
                    state.light = Some(li);
                    cmds.push(WorkerCmd::SetLightInfo(li));
                }
            };

            let paint_sparse = |updates: Vec<(u8, u8, [u8; 3])>,
                                t: &mut TabsUiState,
                                state: &mut BoardState,
                                cmds: &mut Vec<WorkerCmd>| {
                if updates.is_empty() {
                    return;
                }
                ensure_custom_mode(t, state, cmds);
                state.key_colors.resize(state.total_keys, [0, 0, 0]);
                if t.base_key_colors.len() != state.total_keys {
                    t.base_key_colors.resize(state.total_keys, [0, 0, 0]);
                }
                let bri = t.brightness;
                let mut boosted_updates = Vec::with_capacity(updates.len());
                for &(r, c, rgb) in &updates {
                    let idx = (r as usize) * state.cols + (c as usize);
                    let b = boost_rgb(rgb, bri);
                    if idx < state.key_colors.len() {
                        state.key_colors[idx] = b;
                        t.base_key_colors[idx] = rgb;
                    }
                    boosted_updates.push((r, c, b));
                }
                cmds.push(WorkerCmd::SetKeyColorsSparse {
                    updates: boosted_updates,
                });
            };

            ui.horizontal_wrapped(|ui| {
                if primary_studio_button(ui, "Seçiliyi Boya") {
                    if selected.is_empty() {
                        *toast = "Boyamak için önce tuş seçin.".into();
                    } else {
                        let ups = selected
                            .iter()
                            .map(|&(r, c)| (r as u8, c as u8, t.color))
                            .collect();
                        paint_sparse(ups, t, state, cmds);
                    }
                }
                if ui.button("Tümünü").clicked() {
                    ensure_custom_mode(t, state, cmds);
                    let cols_vec = vec![boost_rgb(t.color, t.brightness); state.total_keys];
                    t.base_key_colors = vec![t.color; state.total_keys];
                    state.key_colors = cols_vec.clone();
                    cmds.push(WorkerCmd::SetKeyColors(cols_vec));
                }
                if ui.button("WASD").clicked() {
                    let ups = [(1, 2), (2, 1), (2, 2), (2, 3)]
                        .into_iter()
                        .map(|(r, c)| (r as u8, c as u8, t.color))
                        .collect();
                    paint_sparse(ups, t, state, cmds);
                }
                if ui.button("Gökkuşağı").clicked() {
                    ensure_custom_mode(t, state, cmds);
                    let mut cols_vec = Vec::with_capacity(state.total_keys);
                    for i in 0..state.total_keys {
                        let col = i % state.cols;
                        let h = (col as f32 / state.cols.max(1) as f32) * 6.0;
                        let x = 1.0 - (h % 2.0 - 1.0).abs();
                        let (r, g, b) = match h.floor() as i32 {
                            0 => (1.0, x, 0.0),
                            1 => (x, 1.0, 0.0),
                            2 => (0.0, 1.0, x),
                            3 => (0.0, x, 1.0),
                            4 => (x, 0.0, 1.0),
                            _ => (1.0, 0.0, x),
                        };
                        cols_vec.push([(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]);
                    }
                    t.base_key_colors = cols_vec.clone();
                    let cols_vec: Vec<[u8; 3]> = cols_vec
                        .iter()
                        .map(|&c| boost_rgb(c, t.brightness))
                        .collect();
                    state.key_colors = cols_vec.clone();
                    cmds.push(WorkerCmd::SetKeyColors(cols_vec));
                }
                if ui.button("Söndür").clicked() {
                    if selected.is_empty() {
                        *toast = "Söndürmek için önce tuş seçin.".into();
                    } else {
                        let ups = selected
                            .iter()
                            .map(|&(r, c)| (r as u8, c as u8, [0, 0, 0]))
                            .collect();
                        paint_sparse(ups, t, state, cmds);
                    }
                }
            });

            if state.capabilities.box_light {
                subtle_divider(ui);
                let send_box = |t: &TabsUiState, cmds: &mut Vec<WorkerCmd>| {
                    cmds.push(WorkerCmd::SetBoxLight(BoxLight {
                        mode: t.box_mode,
                        colorful: if t.box_colorful { 1 } else { 0 },
                        brightness: t.box_bri.round().clamp(0.0, BRIGHTNESS_MAX as f32) as u8,
                        speed: t.box_spd.round().clamp(1.0, 255.0) as u8,
                    }));
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Yan Şerit (Box Light)")
                            .size(12.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Uygula").clicked() {
                            send_box(t, cmds);
                        }
                        let mut colorful = t.box_colorful;
                        ui.label(egui::RichText::new("Renkli").size(11.5).color(TEXT_SECONDARY));
                        if mint_toggle(ui, &mut colorful).changed() {
                            t.box_colorful = colorful;
                            send_box(t, cmds);
                        }
                        if ui
                            .add(egui::DragValue::new(&mut t.box_mode).range(0..=20))
                            .changed()
                        {
                            send_box(t, cmds);
                        }
                        ui.label(egui::RichText::new("Mod").size(11.5).color(TEXT_MUTED));
                    });
                });
                ui.add_space(4.0);
                let bw = (r_card_w - 64.0 - ui.spacing().item_spacing.x - 4.0).max(110.0);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        Vec2::new(62.0, 20.0),
                        egui::Label::new(
                            egui::RichText::new("Parlaklık").size(11.5).color(TEXT_SECONDARY),
                        )
                        .selectable(false),
                    );
                    let r1 = mint_slider(ui, &mut t.box_bri, 0.0..=(BRIGHTNESS_MAX as f32), 1.0, "", bw);
                    if r1.drag_stopped() || r1.clicked() {
                        send_box(t, cmds);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized(
                        Vec2::new(62.0, 20.0),
                        egui::Label::new(
                            egui::RichText::new("Hız").size(11.5).color(TEXT_SECONDARY),
                        )
                        .selectable(false),
                    );
                    let r2 = mint_slider(ui, &mut t.box_spd, 1.0..=255.0, 1.0, "", bw);
                    if r2.drag_stopped() || r2.clicked() {
                        send_box(t, cmds);
                    }
                });
            }
        });
    });
}

pub fn draw_keymap_tab(
    ui: &mut Ui,
    t: &mut TabsUiState,
    state: &mut BoardState,
    active_layer: &mut usize,
    selected: &[(usize, usize)],
    focused: (usize, usize),
    cmds: &mut Vec<WorkerCmd>,
    toast: &mut String,
) {
    let cats = picker_categories();
    let assign = |kc: u16,
                  layer: usize,
                  selected: &[(usize, usize)],
                  state: &mut BoardState,
                  cmds: &mut Vec<WorkerCmd>,
                  toast: &mut String| {
        if selected.is_empty() {
            *toast = "Tuş atamak için klavyeden tuş seçin.".into();
            return;
        }
        if let Some(lyr) = state.layers.get_mut(layer) {
            for &(r, c) in selected {
                if let Some(row) = lyr.get_mut(r) {
                    if let Some(slot) = row.get_mut(c) {
                        *slot = kc;
                    }
                }
            }
        }
        cmds.push(WorkerCmd::SetKeycode {
            layer: layer as u8,
            keys: selected.to_vec(),
            keycode: kc,
        });
    };

    studio_card(ui, |ui| {
        ui.set_min_height(ui.available_height());

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Tuş Atama")
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            for lyr in 0..4usize {
                let lbl = if lyr == 1 {
                    "Katman 1 (Fn)".to_string()
                } else {
                    format!("Katman {lyr}")
                };
                if studio_tab_pill(ui, *active_layer == lyr, &lbl) {
                    *active_layer = lyr;
                }
            }

            ui.add_space(6.0);
            let cur_kc = state
                .layers
                .get(*active_layer)
                .and_then(|l| l.get(focused.0))
                .and_then(|r| r.get(focused.1))
                .copied()
                .unwrap_or(0);
            studio_pill_tag(
                ui,
                &format!(
                    "r{},c{} · {} · 0x{cur_kc:04X}",
                    focused.0,
                    focused.1,
                    keycode_label(cur_kc)
                ),
                true,
                true,
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_studio_button(ui, "Hex Ata") {
                    let clean = t
                        .hex_input
                        .trim()
                        .trim_start_matches("0x")
                        .trim_start_matches("0X");
                    if let Ok(v) = u16::from_str_radix(clean, 16) {
                        assign(v, *active_layer, selected, state, cmds, toast);
                    } else {
                        *toast = "Geçersiz hex tuş kodu.".into();
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut t.hex_input).desired_width(72.0));
            });
        });

        subtle_divider(ui);

        ui.horizontal_wrapped(|ui| {
            for (idx, (cat_name, _)) in cats.iter().enumerate() {
                if studio_tab_pill(ui, t.keymap_cat_idx == idx, cat_name) {
                    t.keymap_cat_idx = idx;
                }
            }
        });

        ui.add_space(8.0);
        Frame::NONE
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(CornerRadius::same(9))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if let Some((_, items)) = cats.get(t.keymap_cat_idx) {
                        ui.horizontal_wrapped(|ui| {
                            for (lbl, kc) in items {
                                let b = egui::Button::new(
                                    egui::RichText::new(lbl.as_str())
                                        .size(11.5)
                                        .color(TEXT_PRIMARY),
                                )
                                .min_size(Vec2::new(66.0, 28.0))
                                .fill(BG_CARD_ALT)
                                .stroke(Stroke::new(1.0_f32, BORDER))
                                .corner_radius(CornerRadius::same(6));
                                if ui.add(b).on_hover_text(format!("0x{kc:04X}")).clicked() {
                                    assign(*kc, *active_layer, selected, state, cmds, toast);
                                }
                            }
                        });
                    }
                });
            });
    });
}

pub fn draw_advanced_tab(
    ui: &mut Ui,
    t: &mut TabsUiState,
    state: &BoardState,
    selected: &[(usize, usize)],
    focused: (usize, usize),
    cmds: &mut Vec<WorkerCmd>,
    toast: &mut String,
) {
    let key_opts = basic_key_options();
    ui.columns(2, |cols| {
        cols[0].spacing_mut().item_spacing.x = 8.0;
        cols[1].spacing_mut().item_spacing.x = 8.0;

        // Left: SOCD / Rappy Snappy / OKS + Tap Dance
        studio_card(&mut cols[0], |ui| {
            ui.set_min_height(ui.available_height());
            ui.label(
                egui::RichText::new("SOCD / Rappy Snappy / OKS (16 Slot)")
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(8.0);

            Frame::NONE
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(104.0).show(ui, |ui| {
                        for i in 0..16usize {
                            let ak = state.advanced_keys.get(i);
                            let desc = ak
                                .filter(|a| a.mode_enum() != AdvancedKeyMode::None)
                                .map(|a| {
                                    format!(
                                        "Slot #{i:02}: {} (r{},c{} ↔ r{},c{})",
                                        a.mode_name,
                                        a.key1_row,
                                        a.key1_col,
                                        a.key2_row,
                                        a.key2_col
                                    )
                                })
                                .unwrap_or_else(|| format!("Slot #{i:02}: — (Boş)"));
                            if ui.selectable_label(t.adv_slot == i, desc).clicked() {
                                t.adv_slot = i;
                                if let Some(a) = ak {
                                    t.adv_mode = a.mode_enum();
                                    t.adv_layer = a.layer;
                                    t.adv_k1 = (a.key1_row as usize, a.key1_col as usize);
                                    t.adv_k2 = (a.key2_row as usize, a.key2_col as usize);
                                }
                            }
                        }
                    });
                });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Mod").size(11.5).color(TEXT_MUTED));
                egui::ComboBox::from_id_salt("adv_mode_cmb")
                    .selected_text(t.adv_mode.label_tr())
                    .show_ui(ui, |ui| {
                        for m in [
                            AdvancedKeyMode::None,
                            AdvancedKeyMode::Socd,
                            AdvancedKeyMode::Rs,
                            AdvancedKeyMode::SocdKey1,
                            AdvancedKeyMode::SocdKey2,
                            AdvancedKeyMode::SocdBalance,
                            AdvancedKeyMode::Oks,
                        ] {
                            ui.selectable_value(&mut t.adv_mode, m, m.label_tr());
                        }
                    });
                ui.label(egui::RichText::new("Katman").size(11.5).color(TEXT_MUTED));
                ui.add(egui::DragValue::new(&mut t.adv_layer).range(0..=3));
            });

            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("Tuş 1: r{},c{}", t.adv_k1.0, t.adv_k1.1))
                        .font(FontId::monospace(11.0))
                        .color(TEXT_SECONDARY),
                );
                if ui.button("Seçileni Al → 1").clicked() {
                    if selected.is_empty() {
                        *toast = "Klavyeden bir tuş seçin.".into();
                    } else {
                        t.adv_k1 = focused;
                    }
                }
                ui.label(
                    egui::RichText::new(format!("Tuş 2: r{},c{}", t.adv_k2.0, t.adv_k2.1))
                        .font(FontId::monospace(11.0))
                        .color(TEXT_SECONDARY),
                );
                if ui.button("Seçileni Al → 2").clicked() {
                    if selected.is_empty() {
                        *toast = "Klavyeden bir tuş seçin.".into();
                    } else {
                        t.adv_k2 = focused;
                    }
                }
            });

            ui.horizontal_wrapped(|ui| {
                if primary_studio_button(ui, "1-Tık A+D SOCD (Snap Tap)") {
                    let free = state
                        .advanced_keys
                        .iter()
                        .position(|a| a.mode_enum() == AdvancedKeyMode::None)
                        .unwrap_or(0);
                    t.adv_slot = free;
                    t.adv_mode = AdvancedKeyMode::Socd;
                    t.adv_k1 = (2, 1);
                    t.adv_k2 = (2, 3);
                    let ak = AdvancedKey {
                        index: free as u8,
                        mode: AdvancedKeyMode::Socd as u8,
                        mode_name: "SOCD".into(),
                        id: free as u8,
                        rs_apc_lv: 0,
                        gapc_sw: 0,
                        rt_sw: 0,
                        key1_row: 2,
                        key1_col: 1,
                        key2_row: 2,
                        key2_col: 3,
                        layer: 0,
                    };
                    cmds.push(WorkerCmd::SetAdvancedKey(ak));
                }
                if ui.button("Slotu Kaydet").clicked() {
                    let ak = AdvancedKey {
                        index: t.adv_slot as u8,
                        mode: t.adv_mode as u8,
                        mode_name: format!("{:?}", t.adv_mode).to_uppercase(),
                        id: t.adv_slot as u8,
                        rs_apc_lv: 0,
                        gapc_sw: 0,
                        rt_sw: 0,
                        key1_row: t.adv_k1.0 as u8,
                        key1_col: t.adv_k1.1 as u8,
                        key2_row: t.adv_k2.0 as u8,
                        key2_col: t.adv_k2.1 as u8,
                        layer: t.adv_layer,
                    };
                    cmds.push(WorkerCmd::SetAdvancedKey(ak));
                }
                if ui.button("Temizle").clicked() {
                    cmds.push(WorkerCmd::SetAdvancedKey(AdvancedKey::empty(
                        t.adv_slot as u8,
                    )));
                }
            });

            subtle_divider(ui);
            ui.label(
                egui::RichText::new("Tap Dance / Bas-Tut (MT)")
                    .size(13.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Slot").size(11.5).color(TEXT_MUTED));
                if ui
                    .add(egui::DragValue::new(&mut t.td_slot).range(0..=7))
                    .changed()
                {
                    if let Some(td) = state.tap_dance.get(t.td_slot) {
                        t.td_tap = td.tap;
                        t.td_hold = td.hold;
                        t.td_ms = td.timer_ms.max(50);
                    }
                }
                egui::ComboBox::from_id_salt("td_tap")
                    .width(70.0)
                    .selected_text(keycode_label(t.td_tap))
                    .show_ui(ui, |ui| {
                        for (lbl, kc) in &key_opts {
                            ui.selectable_value(&mut t.td_tap, *kc, lbl);
                        }
                    });
                egui::ComboBox::from_id_salt("td_hold")
                    .width(70.0)
                    .selected_text(keycode_label(t.td_hold))
                    .show_ui(ui, |ui| {
                        for (lbl, kc) in &key_opts {
                            ui.selectable_value(&mut t.td_hold, *kc, lbl);
                        }
                    });
                ui.add(
                    egui::DragValue::new(&mut t.td_ms)
                        .range(50..=2000)
                        .suffix(" ms"),
                );
                if ui.button("Kaydet").clicked() {
                    cmds.push(WorkerCmd::SetTapDance(TapDance {
                        index: t.td_slot as u8,
                        tap: t.td_tap,
                        hold: t.td_hold,
                        timer_ms: t.td_ms,
                    }));
                }
            });
        });

        // Right: DKS (16 slots) with compact non-clipping 10-bit toggle chips
        studio_card(&mut cols[1], |ui| {
            ui.set_min_height(ui.available_height());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("DKS — Dinamik Tuş Vuruşu")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::DragValue::new(&mut t.dks_slot).range(0..=15))
                        .changed()
                    {
                        if let Some(d) = state.dks.get(t.dks_slot) {
                            t.dks_actions = d.actions;
                        }
                    }
                    ui.label(egui::RichText::new("Slot").size(11.5).color(TEXT_MUTED));
                });
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "4 eylem için tuş ve 10-bit hareket tetikleme maskesini seçin.",
                )
                .size(11.5)
                .color(TEXT_MUTED),
            );
            ui.add_space(10.0);

            for i in 0..4usize {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_sized(
                        Vec2::new(22.0, 22.0),
                        egui::Label::new(
                            egui::RichText::new(format!("#{}", i + 1))
                                .font(FontId::monospace(11.0))
                                .color(TEXT_MUTED),
                        )
                        .selectable(false),
                    );
                    egui::ComboBox::from_id_salt(format!("dks_kc_{i}"))
                        .width(78.0)
                        .selected_text(keycode_label(t.dks_actions[i].keycode))
                        .show_ui(ui, |ui| {
                            for (lbl, kc) in &key_opts {
                                ui.selectable_value(&mut t.dks_actions[i].keycode, *kc, lbl);
                            }
                        });
                    for bit in 0..10u16 {
                        let on = (t.dks_actions[i].status & (1 << bit)) != 0;
                        let chip = egui::Button::new(
                            egui::RichText::new(format!("{bit}"))
                                .font(FontId::monospace(10.0))
                                .color(if on { TEXT_PRIMARY } else { TEXT_MUTED }),
                        )
                        .min_size(Vec2::new(22.0, 22.0))
                        .fill(if on { ACCENT_MINT_DIM } else { BG_SURFACE })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if on { ACCENT_MINT_RING } else { BORDER },
                        ))
                        .corner_radius(CornerRadius::same(5));
                        if ui.add(chip).clicked() {
                            t.dks_actions[i].status ^= 1 << bit;
                        }
                    }
                });
                ui.add_space(4.0);
            }

            ui.add_space(10.0);
            if primary_studio_button(ui, "DKS Slotunu Kaydet") {
                cmds.push(WorkerCmd::SetDks(Dks {
                    index: t.dks_slot as u8,
                    actions: t.dks_actions,
                }));
            }
        });
    });
}

pub fn draw_macros_hardware_tab(
    ui: &mut Ui,
    t: &mut TabsUiState,
    state: &BoardState,
    cmds: &mut Vec<WorkerCmd>,
) {
    let key_opts = basic_key_options();
    ui.columns(2, |cols| {
        cols[0].spacing_mut().item_spacing.x = 8.0;
        cols[1].spacing_mut().item_spacing.x = 8.0;

        studio_card(&mut cols[0], |ui| {
            ui.set_min_height(ui.available_height());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Makro Düzenleyici (Kuyruk Korumalı)")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let max_slot = state.macro_count.saturating_sub(1).max(15);
                    if ui
                        .add(egui::DragValue::new(&mut t.macro_slot).range(0..=max_slot))
                        .changed()
                    {
                        t.macro_steps =
                            state.macros.get(t.macro_slot).cloned().unwrap_or_default();
                    }
                    ui.label(egui::RichText::new("Slot").size(11.5).color(TEXT_MUTED));
                });
            });
            ui.add_space(8.0);

            Frame::NONE
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(115.0).show(ui, |ui| {
                        if t.macro_steps.is_empty() {
                            ui.label(
                                egui::RichText::new("Bu slotta henüz makro adımı yok.")
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                        let mut remove_idx: Option<usize> = None;
                        for (i, s) in t.macro_steps.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let desc = match s.kind.as_str() {
                                    "text" => format!("{}. Metin: {:?}", i + 1, s.text),
                                    "delay" => format!("{}. Bekle: {} ms", i + 1, s.delay_ms),
                                    other => format!(
                                        "{}. {}: {} (0x{:04X})",
                                        i + 1,
                                        other.to_uppercase(),
                                        keycode_label(s.keycode),
                                        s.keycode
                                    ),
                                };
                                ui.label(
                                    egui::RichText::new(desc)
                                        .font(FontId::monospace(11.0))
                                        .color(TEXT_SECONDARY),
                                );
                                if ui.small_button("Sil").clicked() {
                                    remove_idx = Some(i);
                                }
                            });
                        }
                        if let Some(idx) = remove_idx {
                            t.macro_steps.remove(idx);
                        }
                    });
                });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut t.macro_text)
                        .hint_text("ASCII metin...")
                        .desired_width(175.0),
                );
                if ui.button("Metin Ekle").clicked() && !t.macro_text.is_empty() {
                    t.macro_steps.push(MacroStep {
                        kind: "text".into(),
                        text: std::mem::take(&mut t.macro_text),
                        keycode: 0,
                        delay_ms: 0,
                    });
                }
            });

            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("mk_kind")
                    .width(76.0)
                    .selected_text(match t.macro_step_kind {
                        1 => "Bas",
                        2 => "Bırak",
                        _ => "Tıkla",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut t.macro_step_kind, 0, "Tıkla");
                        ui.selectable_value(&mut t.macro_step_kind, 1, "Bas");
                        ui.selectable_value(&mut t.macro_step_kind, 2, "Bırak");
                    });
                let sel_lbl = key_opts
                    .get(t.macro_key_idx)
                    .map(|x| x.0.as_str())
                    .unwrap_or("A");
                egui::ComboBox::from_id_salt("mk_key")
                    .width(72.0)
                    .selected_text(sel_lbl)
                    .show_ui(ui, |ui| {
                        for (idx, (lbl, _)) in key_opts.iter().enumerate() {
                            ui.selectable_value(&mut t.macro_key_idx, idx, lbl);
                        }
                    });
                if ui.button("Tuş Ekle").clicked() {
                    let kc = key_opts.get(t.macro_key_idx).map(|x| x.1).unwrap_or(0x0004);
                    let kind = match t.macro_step_kind {
                        1 => "down",
                        2 => "up",
                        _ => "tap",
                    };
                    t.macro_steps.push(MacroStep {
                        kind: kind.into(),
                        text: String::new(),
                        keycode: kc,
                        delay_ms: 0,
                    });
                }
                ui.add(
                    egui::DragValue::new(&mut t.macro_delay_ms)
                        .range(1..=10000)
                        .suffix(" ms"),
                );
                if ui.button("Gecikme").clicked() {
                    t.macro_steps.push(MacroStep {
                        kind: "delay".into(),
                        text: String::new(),
                        keycode: 0,
                        delay_ms: t.macro_delay_ms,
                    });
                }
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if primary_studio_button(ui, "Makroyu Kaydet") {
                    cmds.push(WorkerCmd::SetMacroSlot {
                        slot: t.macro_slot,
                        steps: t.macro_steps.clone(),
                    });
                }
                if ui.button("Slotu Temizle").clicked() {
                    t.macro_steps.clear();
                }
            });
        });

        studio_card(&mut cols[1], |ui| {
            ui.set_min_height(ui.available_height());
            ui.label(
                egui::RichText::new("Donanım & Oyun Ayarları")
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(12.0);

            let mut wasd = t.feat.wasd_switch != 0;
            let mut mac = t.feat.mac_switch != 0;
            let mut wlock = t.feat.win_lock != 0;
            let mut nkro6 = t.feat.nkro_switch != 0;

            toggle_row(ui, &mut wasd, "WASD ↔ Ok Tuşlarını Değiştir");
            ui.add_space(4.0);
            toggle_row(ui, &mut mac, "Mac Modu (Win / Alt düzeni)");
            ui.add_space(4.0);
            toggle_row(ui, &mut wlock, "Windows Tuşunu Kilitle (Win Lock)");
            ui.add_space(4.0);
            toggle_row(ui, &mut nkro6, "6-Tuş Rollover (6KRO; kapalıysa NKRO)");
            ui.add_space(4.0);
            toggle_row(
                ui,
                &mut t.bottom_opt,
                "Alt Vuruş Optimizasyonu (Bottom Optimize)",
            );

            t.feat.wasd_switch = u8::from(wasd);
            t.feat.mac_switch = u8::from(mac);
            t.feat.win_lock = u8::from(wlock);
            t.feat.nkro_switch = u8::from(nkro6);

            subtle_divider(ui);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Oyun Modu (Game Mode)")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
                ui.add(egui::DragValue::new(&mut t.game_mode).range(0..=255));
            });

            ui.add_space(14.0);
            if primary_studio_button(ui, "Donanım Ayarlarını Uygula") {
                cmds.push(WorkerCmd::SetFeature(t.feat));
                cmds.push(WorkerCmd::SetBottomOptimize(u8::from(t.bottom_opt)));
                cmds.push(WorkerCmd::SetGameMode(t.game_mode));
            }
        });
    });
}

pub fn draw_profiles_tab(
    ui: &mut Ui,
    t: &mut TabsUiState,
    state: &BoardState,
    settings: &mut AppSettings,
    cmds: &mut Vec<WorkerCmd>,
    toast: &mut String,
) {
    ui.columns(2, |cols| {
        cols[0].spacing_mut().item_spacing.x = 8.0;
        cols[1].spacing_mut().item_spacing.x = 8.0;

        studio_card(&mut cols[0], |ui| {
            ui.set_min_height(ui.available_height());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Yerel Profiller")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    studio_pill_tag(ui, &format!("{} profil", t.profile_names.len()), false, false);
                });
            });
            ui.label(
                egui::RichText::new(format!("{}", profiles_dir().display()))
                    .font(FontId::monospace(10.0))
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);

            Frame::NONE
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(124.0).show(ui, |ui| {
                        if t.profile_names.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "Henüz kayıtlı profil yok. Aşağıdan yeni bir profil kaydedin.",
                                )
                                .size(11.5)
                                .color(TEXT_MUTED),
                            );
                        }
                        for name in &t.profile_names {
                            let sel = t.selected_profile.as_deref() == Some(name.as_str());
                            if ui.selectable_label(sel, name).clicked() {
                                t.selected_profile = Some(name.clone());
                            }
                        }
                    });
                });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut t.new_profile_name)
                        .hint_text("Yeni profil adı (ör. Valorant)...")
                        .desired_width(180.0),
                );
                if primary_studio_button(ui, "Mevcut Durumu Kaydet") {
                    let target = if !t.new_profile_name.trim().is_empty() {
                        t.new_profile_name.trim().to_string()
                    } else if let Some(ref s) = t.selected_profile {
                        s.clone()
                    } else {
                        String::new()
                    };
                    match capture_from_state(&target, state)
                        .and_then(|doc: ProfileDoc| save_profile(&target, doc))
                    {
                        Ok(_) => {
                            t.new_profile_name.clear();
                            t.profile_names = list_profiles();
                            t.selected_profile = Some(target.clone());
                            *toast = format!("'{target}' profili kaydedildi.");
                        }
                        Err(e) => *toast = e,
                    }
                }
            });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("RAM'e Uygula").clicked() {
                    if let Some(ref name) = t.selected_profile {
                        match load_profile(name) {
                            Ok(doc) => cmds.push(WorkerCmd::ApplyProfile {
                                doc,
                                commit_flash: false,
                            }),
                            Err(e) => *toast = e,
                        }
                    }
                }
                if ui.button("Flash'a Uygula (Kalıcı)").clicked() {
                    if let Some(ref name) = t.selected_profile {
                        match load_profile(name) {
                            Ok(doc) => cmds.push(WorkerCmd::ApplyProfile {
                                doc,
                                commit_flash: true,
                            }),
                            Err(e) => *toast = e,
                        }
                    }
                }
                if ui.button("Sil").clicked() {
                    if let Some(name) = t.selected_profile.take() {
                        let _ = delete_profile(&name);
                        t.profile_names = list_profiles();
                    }
                }
            });
        });

        studio_card(&mut cols[1], |ui| {
            ui.set_min_height(ui.available_height());
            ui.label(
                egui::RichText::new("Görünüm & Sistem")
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(12.0);

            if toggle_row(
                ui,
                &mut settings.show_lanyard,
                "Klavye Yanındaki Tilki (Kitsune) Askısını Göster",
            ) {
                crate::profiles::save_settings(settings);
            }

            subtle_divider(ui);
            ui.label(
                egui::RichText::new(HID_STATUS_TITLE)
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);
            Frame::NONE
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(&t.udev_summary)
                            .font(FontId::monospace(11.0))
                            .color(TEXT_SECONDARY),
                    );
                });

            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("İzinleri Yenile").clicked() {
                    t.refresh_udev();
                }
                #[cfg(target_os = "linux")]
                if primary_studio_button(ui, "udev Kuralını Kur (pkexec)") {
                    *toast = match install_udev_rule() {
                        Ok(true) => "udev kuralı kuruldu!".into(),
                        Ok(false) => "udev kurulumu iptal edildi veya yetki hatası.".into(),
                        Err(e) => e,
                    };
                    t.refresh_udev();
                }
            });
        });
    });
}

#[cfg(target_os = "linux")]
const HID_STATUS_TITLE: &str = "HID Aygıt & udev İzin Durumu";
#[cfg(not(target_os = "linux"))]
const HID_STATUS_TITLE: &str = "HID Aygıt Durumu";

/// Installs the bundled udev rule via pkexec.
///
/// The rule and installer are embedded in the binary, so this works no matter
/// where the app was built or copied to. They are staged in a fresh 0700
/// directory owned by the user (so nobody else can swap them before root runs
/// them) and removed afterwards. Returns `Ok(false)` if the user cancelled.
#[cfg(target_os = "linux")]
fn install_udev_rule() -> Result<bool, String> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::process::Command;

    const RULES: &str = include_str!("../../udev/68-mad68he.rules");
    const SCRIPT: &str = include_str!("../../udev/install_udev.sh");

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("mad68-udev-{}-{nonce}", std::process::id()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("Geçici klasör oluşturulamadı: {e}"))?;

    let result = (|| {
        let script = dir.join("install_udev.sh");
        std::fs::write(dir.join("68-mad68he.rules"), RULES)
            .and_then(|_| std::fs::write(&script, SCRIPT))
            .and_then(|_| std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)))
            .map_err(|e| format!("udev dosyaları hazırlanamadı: {e}"))?;
        Command::new("pkexec")
            .arg("/bin/bash")
            .arg(&script)
            .status()
            .map(|st| st.success())
            .map_err(|e| format!("pkexec çalıştırılamadı: {e}"))
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
