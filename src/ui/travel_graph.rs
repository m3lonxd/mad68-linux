//! Photo-3 Obsidian Live Oscilloscope Card (`Canlı Test`): 26×26px square icon controls,
//! monospace telemetry, rounded dashed precision frame, dashed horizontal grid lines,
//! GPU vertex-gradient emerald area fill (`egui::Mesh`), and live vertical playhead.

use std::collections::VecDeque;
use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2,
};

use crate::protocol::FULL_TRAVEL_MM;
use crate::ui::theme::{
    draw_dashed_rounded_rect, draw_pause_icon, draw_play_icon, draw_reset_icon, studio_card,
    ACCENT_MINT, ACCENT_MINT_DIM, ACCENT_MINT_RING, BG_CARD_ALT, BG_CARD_HOVER, BG_SURFACE,
    BORDER, BORDER_DASHED, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub struct TravelGraph {
    samples: VecDeque<f32>,
    pub paused: bool,
}

impl Default for TravelGraph {
    fn default() -> Self {
        let mut s = VecDeque::with_capacity(140);
        s.resize(140, 0.0);
        Self {
            samples: s,
            paused: false,
        }
    }
}

impl TravelGraph {
    pub fn push_samples(&mut self, incoming: &[f32]) {
        if self.paused || incoming.is_empty() {
            return;
        }
        for &v in incoming {
            if self.samples.len() >= 140 {
                self.samples.pop_front();
            }
            self.samples.push_back(v.clamp(0.0, FULL_TRAVEL_MM));
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.samples.resize(140, 0.0);
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        actuation_mm: f32,
        focus_legend: &str,
        sample_hz: f32,
        sweep_ms: f32,
    ) -> Option<bool> {
        let mut toggle_telemetry: Option<bool> = None;

        studio_card(ui, |ui| {
            ui.set_min_height(ui.available_height());

            // Photo-3 clean header: title + quiet key badge + monospace Hz + 26×26 square icon buttons
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Canlı Test")
                        .size(13.5)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                Frame::NONE
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(8, 2))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(focus_legend)
                                .font(FontId::monospace(10.5))
                                .color(TEXT_SECONDARY),
                        );
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    if draw_square_icon_button(ui, "Grafiği Sıfırla", false, |p, c, col| {
                        draw_reset_icon(p, c, 4.6, col);
                    }) {
                        self.clear();
                    }

                    let is_paused = self.paused;
                    let tip = if is_paused {
                        "Canlı İzlemeyi Başlat"
                    } else {
                        "Canlı İzlemeyi Duraklat"
                    };
                    if draw_square_icon_button(ui, tip, is_paused, |p, c, col| {
                        if is_paused {
                            draw_play_icon(p, c, 8.5, col);
                        } else {
                            draw_pause_icon(p, c, 8.5, col);
                        }
                    }) {
                        self.paused = !self.paused;
                        toggle_telemetry = Some(!self.paused);
                    }

                    Frame::NONE
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("{sample_hz:.0} Hz · {sweep_ms:.1} ms"))
                                    .font(FontId::monospace(10.0))
                                    .color(TEXT_MUTED),
                            );
                        });
                });
            });

            ui.add_space(10.0);

            // Concise tabular monospace live depth / threshold strip
            let cur = self.samples.back().copied().unwrap_or(0.0);
            let triggered = cur >= actuation_mm;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Derinlik").size(11.0).color(TEXT_MUTED));
                ui.label(
                    egui::RichText::new(format!("{cur:.2} mm"))
                        .font(FontId::monospace(12.5))
                        .strong()
                        .color(if triggered { ACCENT_MINT } else { TEXT_PRIMARY }),
                );
                if triggered {
                    Frame::NONE
                        .fill(ACCENT_MINT_DIM)
                        .stroke(Stroke::new(1.0_f32, ACCENT_MINT_RING))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("AKTİF")
                                    .size(9.5)
                                    .strong()
                                    .color(ACCENT_MINT),
                            );
                        });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{actuation_mm:.2} mm"))
                            .font(FontId::monospace(11.5))
                            .color(TEXT_SECONDARY),
                    );
                    ui.label(egui::RichText::new("Eşik").size(11.0).color(TEXT_MUTED));
                });
            });

            ui.add_space(10.0);

            // Photo-3 recessed obsidian oscilloscope enclosed in a rounded dashed precision frame
            let avail = ui.available_size();
            let box_rect = ui
                .allocate_space(Vec2::new(avail.x, avail.y.max(206.0)))
                .1;
            let p = ui.painter();
            p.rect_filled(box_rect, CornerRadius::same(10), BG_SURFACE);
            draw_dashed_rounded_rect(
                p,
                box_rect.shrink(0.8),
                10.0,
                4.5,
                4.0,
                Stroke::new(1.0_f32, BORDER_DASHED),
            );

            let graph_rect = Rect::from_min_max(
                Pos2::new(box_rect.left() + 40.0, box_rect.top() + 18.0),
                Pos2::new(box_rect.right() - 18.0, box_rect.bottom() - 18.0),
            );

            // Dashed horizontal grid lines (0.5 .. 3.5 mm) + solid 0.0 baseline + monospace Y-axis ticks
            for tick in [0.0f32, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5] {
                let frac = (tick / FULL_TRAVEL_MM).clamp(0.0, 1.0);
                let y = graph_rect.bottom() - frac * graph_rect.height();
                let is_base = tick < 0.01;
                let is_major = (tick - tick.round()).abs() < 0.01 || (tick - 3.5).abs() < 0.01;

                if is_base {
                    p.line_segment(
                        [Pos2::new(graph_rect.left(), y), Pos2::new(graph_rect.right(), y)],
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                    );
                } else {
                    let stroke = Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(
                            255,
                            255,
                            255,
                            if is_major { 18 } else { 9 },
                        ),
                    );
                    draw_dashed_hline(p, graph_rect.left(), graph_rect.right(), y, 3.0, 3.5, stroke);
                }

                if is_major || graph_rect.height() >= 150.0 {
                    p.text(
                        Pos2::new(graph_rect.left() - 8.0, y),
                        egui::Align2::RIGHT_CENTER,
                        format!("{tick:.1}"),
                        FontId::monospace(9.5),
                        if is_major {
                            Color32::from_rgb(107, 109, 117)
                        } else {
                            Color32::from_rgb(76, 78, 86)
                        },
                    );
                }
            }

            // Dashed mint actuation threshold line + crisp monospace value badge
            let act_y = graph_rect.bottom()
                - (actuation_mm / FULL_TRAVEL_MM).clamp(0.0, 1.0) * graph_rect.height();
            draw_dashed_hline(
                p,
                graph_rect.left(),
                graph_rect.right(),
                act_y,
                5.0,
                4.0,
                Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(44, 224, 127, 130)),
            );

            let tag_rect = Rect::from_min_size(
                Pos2::new(
                    graph_rect.right() - 40.0,
                    (act_y - 16.0).max(graph_rect.top() - 2.0),
                ),
                Vec2::new(38.0, 14.0),
            );
            p.rect(
                tag_rect,
                3.0,
                Color32::from_rgba_unmultiplied(18, 34, 25, 225),
                Stroke::new(0.8_f32, ACCENT_MINT_RING),
                egui::StrokeKind::Inside,
            );
            p.text(
                tag_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{actuation_mm:.2}"),
                FontId::monospace(9.0),
                ACCENT_MINT,
            );

            // Real GPU vertex-colored vertical alpha-gradient emerald area fill (`egui::Mesh`)
            let n = self.samples.len();
            if n > 1 {
                let mut line_pts = Vec::with_capacity(n);
                for (i, &val) in self.samples.iter().enumerate() {
                    let x = graph_rect.left() + (i as f32 / (n - 1) as f32) * graph_rect.width();
                    let y = graph_rect.bottom()
                        - (val / FULL_TRAVEL_MM).clamp(0.0, 1.0) * graph_rect.height();
                    line_pts.push(Pos2::new(x, y));
                }

                let mut mesh = egui::Mesh::default();
                let top_col = Color32::from_rgba_unmultiplied(44, 224, 127, 102);
                let bot_col = Color32::from_rgba_unmultiplied(44, 224, 127, 4);
                let base_y = graph_rect.bottom();
                for w in line_pts.windows(2) {
                    if (base_y - w[0].y).abs() < 0.3 && (base_y - w[1].y).abs() < 0.3 {
                        continue;
                    }
                    let idx = mesh.vertices.len() as u32;
                    mesh.colored_vertex(w[0], top_col);
                    mesh.colored_vertex(w[1], top_col);
                    mesh.colored_vertex(Pos2::new(w[1].x, base_y), bot_col);
                    mesh.colored_vertex(Pos2::new(w[0].x, base_y), bot_col);
                    mesh.add_triangle(idx, idx + 1, idx + 2);
                    mesh.add_triangle(idx, idx + 2, idx + 3);
                }
                if !mesh.indices.is_empty() {
                    p.add(Shape::mesh(Arc::new(mesh)));
                }

                // Soft atmospheric trace bloom + crisp 2px emerald waveform line
                p.add(Shape::line(
                    line_pts.clone(),
                    Stroke::new(4.2_f32, Color32::from_rgba_unmultiplied(44, 224, 127, 32)),
                ));
                p.add(Shape::line(
                    line_pts.clone(),
                    Stroke::new(2.0_f32, ACCENT_MINT),
                ));

                // Photo-3 live vertical playhead drop line with top & bottom glowing anchor dots
                if let Some(&last) = line_pts.last() {
                    let base_pt = Pos2::new(last.x, graph_rect.bottom());
                    p.line_segment(
                        [last, base_pt],
                        Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(44, 224, 127, 190)),
                    );
                    p.circle_filled(
                        base_pt,
                        4.5,
                        Color32::from_rgba_unmultiplied(44, 224, 127, 50),
                    );
                    p.circle_filled(base_pt, 2.3, ACCENT_MINT);

                    p.circle_filled(
                        last,
                        6.0,
                        Color32::from_rgba_unmultiplied(44, 224, 127, 55),
                    );
                    p.circle_filled(last, 3.2, ACCENT_MINT);
                    p.circle_filled(last, 1.3, Color32::from_rgb(236, 255, 245));
                }
            }
        });

        toggle_telemetry
    }
}

fn draw_dashed_hline(
    p: &egui::Painter,
    x0: f32,
    x1: f32,
    y: f32,
    dash: f32,
    gap: f32,
    stroke: Stroke,
) {
    let mut x = x0;
    while x < x1 {
        let x2 = (x + dash).min(x1);
        p.line_segment([Pos2::new(x, y), Pos2::new(x2, y)], stroke);
        x += dash + gap;
    }
}

/// Photo-3 crisp `26×26px` rounded square icon control button with hover tooltip.
fn draw_square_icon_button(
    ui: &mut Ui,
    tooltip: &str,
    highlight: bool,
    draw_icon: impl FnOnce(&egui::Painter, Pos2, Color32),
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    let hovered = resp.hovered();
    let fill = if highlight {
        ACCENT_MINT_DIM
    } else if hovered {
        BG_CARD_HOVER
    } else {
        BG_CARD_ALT
    };
    let stroke_col = if highlight || hovered {
        ACCENT_MINT_RING
    } else {
        BORDER
    };
    let fg = if highlight {
        ACCENT_MINT
    } else if hovered {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(7),
        fill,
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );
    draw_icon(p, rect.center(), fg);
    let clicked = resp.clicked();
    resp.on_hover_text(tooltip);
    clicked
}

#[cfg(test)]
mod extra_travel_graph_tests {
    use super::*;

    #[test]
    fn travel_graph_default_push_and_clear() {
        let mut g = TravelGraph::default();
        assert!(!g.paused);
        g.push_samples(&[0.5, 1.2, 2.8]);
        g.paused = true;
        g.clear();
        assert!(g.paused);
    }
}
