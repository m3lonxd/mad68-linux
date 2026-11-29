//! Minimal Obsidian Studio Performance Card (ZERO switch art / ZERO circular dial):
//! serene recessed tabular metric wells, animated pill toggle, Photo-4 mint/white sliders,
//! Dead Zone controls, and 4 quick FPS presets.

use egui::{Color32, CornerRadius, FontId, Frame, Margin, Pos2, Stroke, Ui, Vec2};

use crate::protocol::FULL_TRAVEL_MM;
use crate::ui::theme::{
    draw_status_dot, draw_thin_divider, mint_slider, mint_toggle, studio_card, ACCENT_MINT,
    ACCENT_MINT_DIM, ACCENT_MINT_RING, BG_CARD_ALT, BG_SURFACE, BORDER, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY,
};

pub enum PerfAction {
    ApplyActuation(f32),
    ApplyRt {
        enabled: bool,
        press_mm: f32,
        release_mm: f32,
    },
    ApplyDeadBand {
        top_mm: f32,
        bottom_mm: f32,
    },
    ApplyPreset {
        act_mm: f32,
        rt_on: bool,
        press_mm: f32,
        release_mm: f32,
    },
}

pub struct SwitchPerformanceState {
    pub act_mm: f32,
    pub rt_enabled: bool,
    pub rt_press_mm: f32,
    pub rt_release_mm: f32,
    pub dead_top_mm: f32,
    pub dead_bottom_mm: f32,
}

impl Default for SwitchPerformanceState {
    fn default() -> Self {
        Self {
            act_mm: 0.90,
            rt_enabled: true,
            rt_press_mm: 0.15,
            rt_release_mm: 0.15,
            dead_top_mm: 0.0,
            dead_bottom_mm: 0.0,
        }
    }
}

pub fn draw_switch_performance_card(
    ui: &mut Ui,
    perf: &mut SwitchPerformanceState,
    selected_count: usize,
    focus_legend: &str,
) -> Option<PerfAction> {
    let mut action: Option<PerfAction> = None;

    studio_card(ui, |ui| {
        ui.set_min_height(ui.available_height());

        // Clean header row
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Tetikleme & Rapid Trigger")
                    .size(13.5)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                Frame::NONE
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(9, 2))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!("{selected_count} tuş · {focus_legend}"))
                                .size(10.5)
                                .color(TEXT_MUTED),
                        );
                    });
            });
        });

        ui.add_space(8.0);

        // 3 serene recessed tabular metric wells (ZERO green box borders!)
        ui.columns(3, |cols| {
            draw_metric_well(
                &mut cols[0],
                "TETİKLEME",
                &format!("{:.2} mm", perf.act_mm),
                false,
                false,
            );
            let rt_val = if perf.rt_enabled {
                format!("{:.2} / {:.2}", perf.rt_press_mm, perf.rt_release_mm)
            } else {
                "Kapalı".into()
            };
            draw_metric_well(
                &mut cols[1],
                "RAPID TRIGGER",
                &rt_val,
                perf.rt_enabled,
                !perf.rt_enabled,
            );
            draw_metric_well(
                &mut cols[2],
                "DEAD ZONE",
                &format!("{:.2} / {:.2}", perf.dead_top_mm, perf.dead_bottom_mm),
                false,
                false,
            );
        });

        ui.add_space(8.0);
        draw_thin_divider(ui);
        ui.add_space(8.0);

        // Actuation slider (0.10–3.50 mm) + calm neutral Uygula button
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(74.0, 20.0),
                egui::Label::new(
                    egui::RichText::new("Tetikleme")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                )
                .selectable(false),
            );
            let slider_w = (ui.available_width() - 72.0).max(120.0);
            let r = mint_slider(
                ui,
                &mut perf.act_mm,
                0.10..=FULL_TRAVEL_MM,
                0.02,
                " mm",
                slider_w,
            );
            if r.drag_stopped() || r.clicked() {
                action = Some(PerfAction::ApplyActuation(perf.act_mm));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if calm_studio_button(ui, "Uygula", 64.0) {
                    action = Some(PerfAction::ApplyActuation(perf.act_mm));
                }
            });
        });

        ui.add_space(7.0);

        // Rapid Trigger animated pill toggle + calm RT Uygula button
        ui.horizontal(|ui| {
            let toggle = mint_toggle(ui, &mut perf.rt_enabled);
            if toggle.changed() {
                action = Some(PerfAction::ApplyRt {
                    enabled: perf.rt_enabled,
                    press_mm: perf.rt_press_mm,
                    release_mm: perf.rt_release_mm,
                });
            }
            ui.label(
                egui::RichText::new("Rapid Trigger")
                    .size(12.0)
                    .color(if perf.rt_enabled {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    }),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if calm_studio_button(ui, "RT Uygula", 74.0) {
                    action = Some(PerfAction::ApplyRt {
                        enabled: perf.rt_enabled,
                        press_mm: perf.rt_press_mm,
                        release_mm: perf.rt_release_mm,
                    });
                }
            });
        });

        ui.add_space(5.0);

        // Full-width comfortable RT Basma & Bırakma sliders
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(74.0, 20.0),
                egui::Label::new(
                    egui::RichText::new("Basma")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                )
                .selectable(false),
            );
            let w = ui.available_width();
            let r1 = mint_slider(
                ui,
                &mut perf.rt_press_mm,
                0.02_f32..=2.00_f32,
                0.02_f32,
                " mm",
                w,
            );
            if r1.drag_stopped() {
                action = Some(PerfAction::ApplyRt {
                    enabled: perf.rt_enabled,
                    press_mm: perf.rt_press_mm,
                    release_mm: perf.rt_release_mm,
                });
            }
        });

        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(74.0, 20.0),
                egui::Label::new(
                    egui::RichText::new("Bırakma")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                )
                .selectable(false),
            );
            let w = ui.available_width();
            let r2 = mint_slider(
                ui,
                &mut perf.rt_release_mm,
                0.02_f32..=2.00_f32,
                0.02_f32,
                " mm",
                w,
            );
            if r2.drag_stopped() {
                action = Some(PerfAction::ApplyRt {
                    enabled: perf.rt_enabled,
                    press_mm: perf.rt_press_mm,
                    release_mm: perf.rt_release_mm,
                });
            }
        });

        ui.add_space(7.0);

        // Dead Zone Top / Bottom + calm Kaydet
        ui.horizontal(|ui| {
            ui.add_sized(
                Vec2::new(74.0, 20.0),
                egui::Label::new(
                    egui::RichText::new("Dead Zone")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                )
                .selectable(false),
            );
            ui.label(egui::RichText::new("Üst").size(11.0).color(TEXT_MUTED));
            ui.add(
                egui::DragValue::new(&mut perf.dead_top_mm)
                    .range(0.0..=1.0)
                    .speed(0.02)
                    .fixed_decimals(2)
                    .suffix(" mm"),
            );
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Alt").size(11.0).color(TEXT_MUTED));
            ui.add(
                egui::DragValue::new(&mut perf.dead_bottom_mm)
                    .range(0.0..=1.0)
                    .speed(0.02)
                    .fixed_decimals(2)
                    .suffix(" mm"),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if calm_studio_button(ui, "Kaydet", 64.0) {
                    action = Some(PerfAction::ApplyDeadBand {
                        top_mm: perf.dead_top_mm,
                        bottom_mm: perf.dead_bottom_mm,
                    });
                }
            });
        });

        ui.add_space(8.0);
        draw_thin_divider(ui);
        ui.add_space(8.0);

        // 4 restrained FPS preset buttons (subtle mint wash + tiny indicator dot when active)
        ui.columns(4, |cols| {
            let presets = [
                ("FPS 0.15 / RT", 0.15_f32, true, 0.10_f32, 0.10_f32),
                ("Rekabet 0.50", 0.50_f32, true, 0.20_f32, 0.20_f32),
                ("Dengeli 1.20", 1.20_f32, false, 0.30_f32, 0.30_f32),
                ("Yazım 2.00", 2.00_f32, false, 0.30_f32, 0.30_f32),
            ];
            for (i, &(label, act, rt_on, pm, rm)) in presets.iter().enumerate() {
                let is_match = (perf.act_mm - act).abs() < 0.015 && perf.rt_enabled == rt_on;
                cols[i].vertical_centered_justified(|ui| {
                    let btn = egui::Button::new(
                        egui::RichText::new(label)
                            .size(11.0)
                            .color(if is_match { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                    )
                    .fill(if is_match { ACCENT_MINT_DIM } else { BG_CARD_ALT })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_match { ACCENT_MINT_RING } else { BORDER },
                    ))
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(0.0, 26.0));
                    let resp = ui.add(btn);
                    if is_match {
                        let r = resp.rect;
                        ui.painter().circle_filled(
                            Pos2::new(r.left() + 8.0, r.center().y),
                            2.4,
                            ACCENT_MINT,
                        );
                    }
                    if resp.clicked() {
                        perf.act_mm = act;
                        perf.rt_enabled = rt_on;
                        perf.rt_press_mm = pm;
                        perf.rt_release_mm = rm;
                        action = Some(PerfAction::ApplyPreset {
                            act_mm: act,
                            rt_on,
                            press_mm: pm,
                            release_mm: rm,
                        });
                    }
                });
            }
        });
    });

    action
}

fn draw_metric_well(ui: &mut Ui, overline: &str, value: &str, show_mint_dot: bool, muted_val: bool) {
    let resp = Frame::NONE
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    if show_mint_dot {
                        let dr = ui.allocate_space(Vec2::splat(8.0)).1;
                        draw_status_dot(ui.painter(), dr.center(), 2.8, ACCENT_MINT);
                    }
                    ui.label(egui::RichText::new(overline).size(9.5).color(TEXT_MUTED));
                });
                ui.label(
                    egui::RichText::new(value)
                        .font(FontId::monospace(15.5))
                        .strong()
                        .color(if muted_val { TEXT_MUTED } else { TEXT_PRIMARY }),
                );
            });
        })
        .response;

    // Subtle dark inner top shadow edge to emphasize recessed depth
    let r = resp.rect;
    ui.painter().line_segment(
        [
            Pos2::new(r.left() + 9.0, r.top() + 1.0),
            Pos2::new(r.right() - 9.0, r.top() + 1.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 115)),
    );
}

fn calm_studio_button(ui: &mut Ui, text: &str, min_w: f32) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(11.5).color(TEXT_SECONDARY))
            .fill(BG_CARD_ALT)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(min_w, 24.0)),
    )
    .clicked()
}

#[cfg(test)]
mod extra_switch_dial_tests {
    use super::*;

    #[test]
    fn switch_performance_default_values_are_bounded() {
        let st = SwitchPerformanceState::default();
        assert!(st.act_mm > 0.0 && st.act_mm <= 3.5);
        assert!(st.rt_press_mm >= 0.0 && st.rt_release_mm >= 0.0);
        assert!(st.dead_top_mm >= 0.0 && st.dead_bottom_mm >= 0.0);
        let act = PerfAction::ApplyPreset {
            act_mm: st.act_mm,
            rt_on: st.rt_enabled,
            press_mm: st.rt_press_mm,
            release_mm: st.rt_release_mm,
        };
        assert!(matches!(act, PerfAction::ApplyPreset { .. }));
    }
}
