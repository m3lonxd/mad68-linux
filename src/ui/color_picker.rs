//! Studio colour picker: saturation/value field, hue rail, large preview,
//! editable hex + R/G/B fields, preset and recent swatches.
//!
//! Painted entirely with `egui::Painter` meshes in the obsidian studio tokens,
//! replacing egui's stock colour popup (which floated over the effect grid and
//! clipped at the window edge). HSV is computed in sRGB space so the field
//! looks perceptually even, like vendor and design-tool pickers.

use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::ui::theme::{BG_SURFACE, BORDER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};

/// Swatches offered on every board; tuned for under-keycap LEDs.
pub const PRESET_COLOURS: [[u8; 3]; 10] = [
    [255, 255, 255],
    [255, 42, 60],
    [255, 122, 24],
    [255, 214, 0],
    [44, 224, 127],
    [0, 212, 255],
    [23, 116, 255],
    [98, 64, 255],
    [190, 80, 255],
    [255, 51, 204],
];

/// How many recently used colours are remembered.
pub const RECENT_MAX: usize = 8;

/// Picker interaction state that must survive between frames.
#[derive(Debug, Clone)]
pub struct ColorPickerState {
    /// Hue, saturation, value in 0..=1 (kept separately from RGB so hue
    /// survives greys and black).
    hsv: [f32; 3],
    /// RGB the HSV above was derived from; detects outside changes.
    synced_rgb: Option<[u8; 3]>,
    hex_buf: String,
    hex_editing: bool,
}

impl Default for ColorPickerState {
    fn default() -> Self {
        Self {
            hsv: [0.0, 0.0, 1.0],
            synced_rgb: None,
            hex_buf: String::new(),
            hex_editing: false,
        }
    }
}

/// What happened this frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PickerOutcome {
    /// Colour changed (live: dragging or typing).
    pub changed: bool,
    /// The user finished a pick (drag released, swatch clicked, field committed).
    pub committed: bool,
}

impl PickerOutcome {
    fn merge(&mut self, other: PickerOutcome) {
        self.changed |= other.changed;
        self.committed |= other.committed;
    }
}

pub fn rgb_to_hsv(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= f32::EPSILON {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max <= f32::EPSILON { 0.0 } else { d / max };
    [h, s, max]
}

pub fn hsv_to_rgb(hsv: [f32; 3]) -> [u8; 3] {
    let h = hsv[0].rem_euclid(1.0) * 6.0;
    let s = hsv[1].clamp(0.0, 1.0);
    let v = hsv[2].clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r, g, b].map(|ch| ((ch + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

pub fn format_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Accepts `#RRGGBB`, `RRGGBB`, `#RGB` and `RGB` (case-insensitive).
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let t = text.trim().trim_start_matches('#');
    if !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match t.len() {
        6 => Some([
            u8::from_str_radix(&t[0..2], 16).ok()?,
            u8::from_str_radix(&t[2..4], 16).ok()?,
            u8::from_str_radix(&t[4..6], 16).ok()?,
        ]),
        3 => {
            let d = |i: usize| u8::from_str_radix(&t[i..i + 1], 16).ok().map(|v| v * 17);
            Some([d(0)?, d(1)?, d(2)?])
        }
        _ => None,
    }
}

/// Moves `rgb` to the front of `recent`, de-duplicated and capped.
pub fn push_recent(recent: &mut Vec<[u8; 3]>, rgb: [u8; 3]) {
    recent.retain(|c| *c != rgb);
    recent.insert(0, rgb);
    recent.truncate(RECENT_MAX);
}

fn c32(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Saturation (x) / value (y) field for the current hue, as a vertex-coloured grid.
fn paint_sv_field(p: &egui::Painter, rect: Rect, hue: f32) {
    const NX: usize = 24;
    const NY: usize = 12;
    let mut mesh = egui::Mesh::default();
    for j in 0..=NY {
        for i in 0..=NX {
            let s = i as f32 / NX as f32;
            let v = 1.0 - j as f32 / NY as f32;
            let pos = Pos2::new(
                egui::lerp(rect.left()..=rect.right(), s),
                egui::lerp(rect.top()..=rect.bottom(), 1.0 - v),
            );
            mesh.colored_vertex(pos, c32(hsv_to_rgb([hue, s, v])));
        }
    }
    let w = (NX + 1) as u32;
    for j in 0..NY as u32 {
        for i in 0..NX as u32 {
            let a = j * w + i;
            mesh.add_triangle(a, a + 1, a + w);
            mesh.add_triangle(a + 1, a + w + 1, a + w);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

fn paint_hue_rail(p: &egui::Painter, rect: Rect) {
    const N: usize = 36;
    let mut mesh = egui::Mesh::default();
    for i in 0..=N {
        let t = i as f32 / N as f32;
        let x = egui::lerp(rect.left()..=rect.right(), t);
        let col = c32(hsv_to_rgb([t, 1.0, 1.0]));
        mesh.colored_vertex(Pos2::new(x, rect.top()), col);
        mesh.colored_vertex(Pos2::new(x, rect.bottom()), col);
    }
    for i in 0..N as u32 {
        let a = i * 2;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Recessed well around a gradient: matches the studio inset surfaces.
fn well(p: &egui::Painter, outer: Rect) -> Rect {
    p.rect(
        outer,
        CornerRadius::same(7),
        BG_SURFACE,
        Stroke::new(1.0_f32, BORDER),
        StrokeKind::Inside,
    );
    outer.shrink(4.0)
}

/// Picker thumb: colour core, white ring, soft dark outer ring for contrast on light areas.
fn thumb(p: &egui::Painter, c: Pos2, r: f32, fill: Color32, active: bool) {
    p.circle_filled(c, r + 2.4, Color32::from_black_alpha(90));
    p.circle_filled(c, r + 1.6, Color32::WHITE);
    p.circle_filled(c, r - 0.2, fill);
    if active {
        p.circle_stroke(c, r + 4.2, Stroke::new(1.0_f32, Color32::from_white_alpha(60)));
    }
}

fn swatch(ui: &mut Ui, rgb: [u8; 3], selected: bool, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.circle_stroke(r.center(), 10.2, Stroke::new(1.6_f32, TEXT_PRIMARY));
    } else if resp.hovered() {
        p.circle_stroke(r.center(), 10.0, Stroke::new(1.2_f32, TEXT_MUTED));
    }
    p.circle_filled(r.center(), 7.6, c32(rgb));
    // Hairline so white and very dark swatches keep an edge on the card.
    p.circle_stroke(r.center(), 7.6, Stroke::new(1.0_f32, Color32::from_white_alpha(28)));
    resp.on_hover_text(format!("{tip} {}", format_hex(rgb))).clicked()
}

fn row_label(ui: &mut Ui, text: &str) {
    ui.add_sized(
        Vec2::new(44.0, 22.0),
        egui::Label::new(egui::RichText::new(text).size(11.0).color(TEXT_MUTED)).selectable(false),
    );
}

/// Draws the full picker for `rgb` within `width` and updates it in place.
pub fn studio_color_picker(
    ui: &mut Ui,
    st: &mut ColorPickerState,
    rgb: &mut [u8; 3],
    recent: &[[u8; 3]],
    width: f32,
) -> PickerOutcome {
    let mut out = PickerOutcome::default();

    // Re-derive HSV only when the colour changed outside the picker, keeping
    // the hue (and saturation) the user had for greys / black.
    if st.synced_rgb != Some(*rgb) {
        let hsv = rgb_to_hsv(*rgb);
        st.hsv = [
            if hsv[1] > 0.0 && hsv[2] > 0.0 { hsv[0] } else { st.hsv[0] },
            if hsv[2] > 0.0 { hsv[1] } else { st.hsv[1] },
            hsv[2],
        ];
        st.synced_rgb = Some(*rgb);
        if !st.hex_editing {
            st.hex_buf = format_hex(*rgb);
        }
    }

    let side_w = 144.0_f32;
    let gap = 12.0_f32;
    let field_w = (width - side_w - gap).max(160.0);
    let field_h = 108.0_f32;
    let rail_h = 18.0_f32;

    ui.horizontal_top(|ui| {
        // --- Left: SV field + hue rail ---
        ui.vertical(|ui| {
            let (outer, resp) =
                ui.allocate_exact_size(Vec2::new(field_w, field_h), Sense::click_and_drag());
            let p = ui.painter();
            let inner = well(p, outer);
            paint_sv_field(p, inner, st.hsv[0]);
            if let Some(pos) = resp.interact_pointer_pos() {
                if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
                    st.hsv[1] = ((pos.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
                    st.hsv[2] = 1.0 - ((pos.y - inner.top()) / inner.height()).clamp(0.0, 1.0);
                    out.changed = true;
                }
            }
            if resp.drag_stopped() || resp.clicked() {
                out.committed = true;
            }
            let tp = Pos2::new(
                egui::lerp(inner.left()..=inner.right(), st.hsv[1]),
                egui::lerp(inner.top()..=inner.bottom(), 1.0 - st.hsv[2]),
            );
            let p = ui.painter().with_clip_rect(outer.expand(8.0));
            thumb(&p, tp, 6.0, c32(hsv_to_rgb(st.hsv)), resp.dragged());

            ui.add_space(6.0);
            let (rail_outer, rresp) =
                ui.allocate_exact_size(Vec2::new(field_w, rail_h), Sense::click_and_drag());
            let p = ui.painter();
            p.rect(
                rail_outer,
                CornerRadius::same(6),
                BG_SURFACE,
                Stroke::new(1.0_f32, BORDER),
                StrokeKind::Inside,
            );
            let rail = rail_outer.shrink2(Vec2::new(4.0, 5.0));
            paint_hue_rail(p, rail);
            if let Some(pos) = rresp.interact_pointer_pos() {
                if rresp.dragged() || rresp.clicked() || rresp.is_pointer_button_down_on() {
                    st.hsv[0] = ((pos.x - rail.left()) / rail.width()).clamp(0.0, 0.9999);
                    // Picking a hue on a grey/black colour should show that hue.
                    if st.hsv[1] < 0.05 {
                        st.hsv[1] = 1.0;
                    }
                    if st.hsv[2] < 0.05 {
                        st.hsv[2] = 1.0;
                    }
                    out.changed = true;
                }
            }
            if rresp.drag_stopped() || rresp.clicked() {
                out.committed = true;
            }
            let hx = egui::lerp(rail.left()..=rail.right(), st.hsv[0]);
            let p = ui.painter().with_clip_rect(rail_outer.expand(8.0));
            thumb(
                &p,
                Pos2::new(hx, rail.center().y),
                5.0,
                c32(hsv_to_rgb([st.hsv[0], 1.0, 1.0])),
                rresp.dragged(),
            );
        });

        if out.changed {
            *rgb = hsv_to_rgb(st.hsv);
            st.synced_rgb = Some(*rgb);
            st.hex_buf = format_hex(*rgb);
        }

        ui.add_space(gap - ui.spacing().item_spacing.x);

        // --- Right: preview, hex, R/G/B ---
        ui.vertical(|ui| {
            ui.set_width(side_w);
            let (pr, _) = ui.allocate_exact_size(Vec2::new(side_w, 52.0), Sense::hover());
            let p = ui.painter();
            p.rect(
                pr,
                CornerRadius::same(8),
                c32(*rgb),
                Stroke::new(1.0_f32, Color32::from_white_alpha(30)),
                StrokeKind::Inside,
            );
            // Satin top hairline, same material cue as the studio cards.
            p.line_segment(
                [
                    Pos2::new(pr.left() + 9.0, pr.top() + 1.2),
                    Pos2::new(pr.right() - 9.0, pr.top() + 1.2),
                ],
                Stroke::new(1.0_f32, Color32::from_white_alpha(70)),
            );

            ui.add_space(6.0);
            let hex_resp = ui.add(
                egui::TextEdit::singleline(&mut st.hex_buf)
                    .font(FontId::monospace(12.5))
                    .char_limit(7)
                    .desired_width(side_w - 8.0)
                    .horizontal_align(egui::Align::Center),
            );
            st.hex_editing = hex_resp.has_focus();
            if hex_resp.changed() {
                if let Some(v) = parse_hex(&st.hex_buf).filter(|_| {
                    st.hex_buf.trim().trim_start_matches('#').len() == 6
                }) {
                    if v != *rgb {
                        *rgb = v;
                        out.changed = true;
                    }
                }
            }
            if hex_resp.lost_focus() {
                if let Some(v) = parse_hex(&st.hex_buf) {
                    if v != *rgb {
                        *rgb = v;
                        out.changed = true;
                    }
                    out.committed = true;
                }
                st.hex_buf = format_hex(*rgb);
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().button_padding.x = 2.0;
                ui.style_mut().override_font_id = Some(FontId::proportional(11.0));
                for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
                    let mut v = rgb[i];
                    let resp = ui
                        .add_sized(
                            Vec2::new((side_w - 8.0) / 3.0, 22.0),
                            egui::DragValue::new(&mut v)
                                .range(0..=255)
                                .speed(0.6)
                                .prefix(format!("{name} ")),
                        )
                        .on_hover_text("Sürükle veya çift tıklayıp yaz");
                    if resp.changed() && v != rgb[i] {
                        rgb[i] = v;
                        out.changed = true;
                    }
                    if resp.drag_stopped() || resp.lost_focus() {
                        out.committed = true;
                    }
                }
            });
        });
    });

    if out.changed {
        let hsv = rgb_to_hsv(*rgb);
        if st.synced_rgb != Some(*rgb) {
            st.hsv = [
                if hsv[1] > 0.0 && hsv[2] > 0.0 { hsv[0] } else { st.hsv[0] },
                if hsv[2] > 0.0 { hsv[1] } else { st.hsv[1] },
                hsv[2],
            ];
            st.synced_rgb = Some(*rgb);
        }
        if !st.hex_editing {
            st.hex_buf = format_hex(*rgb);
        }
    }

    // --- Presets + recent ---
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        row_label(ui, "Hazır");
        for c in PRESET_COLOURS {
            if swatch(ui, c, *rgb == c, "Hazır renk") {
                *rgb = c;
                out.merge(PickerOutcome {
                    changed: true,
                    committed: true,
                });
            }
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        row_label(ui, "Son");
        if recent.is_empty() {
            ui.label(
                egui::RichText::new("Seçtiğin renkler burada birikir")
                    .size(10.5)
                    .color(TEXT_MUTED),
            );
        }
        for &c in recent {
            if swatch(ui, c, *rgb == c, "Son kullanılan") {
                *rgb = c;
                out.merge(PickerOutcome {
                    changed: true,
                    committed: true,
                });
            }
        }
    });

    if out.changed && st.synced_rgb != Some(*rgb) {
        st.synced_rgb = None; // re-derive HSV next frame from the swatch colour
    }
    out
}

/// Small caption shown when the selected effect ignores the colour.
pub fn colour_unused_hint(ui: &mut Ui) {
    ui.label(
        egui::RichText::new("Seçili efekt renk kullanmıyor; renk tuş boyamada kullanılır.")
            .size(10.5)
            .color(TEXT_SECONDARY),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trip_is_exact_for_all_presets_and_primaries() {
        let mut samples = PRESET_COLOURS.to_vec();
        samples.extend([[0, 0, 0], [128, 128, 128], [255, 0, 0], [0, 255, 0], [0, 0, 255], [12, 200, 77]]);
        for c in samples {
            assert_eq!(hsv_to_rgb(rgb_to_hsv(c)), c, "{c:?}");
        }
    }

    #[test]
    fn hue_wraps() {
        assert_eq!(hsv_to_rgb([1.0, 1.0, 1.0]), [255, 0, 0]);
        assert_eq!(hsv_to_rgb([-0.5, 1.0, 1.0]), hsv_to_rgb([0.5, 1.0, 1.0]));
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#2CE07F"), Some([44, 224, 127]));
        assert_eq!(parse_hex("2ce07f"), Some([44, 224, 127]));
        assert_eq!(parse_hex("#fff"), Some([255, 255, 255]));
        assert_eq!(parse_hex(" #0a0 "), Some([0, 170, 0]));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#GG0000"), None);
        assert_eq!(parse_hex(""), None);
        assert_eq!(format_hex([44, 224, 127]), "#2CE07F");
    }

    #[test]
    fn recent_is_deduplicated_and_capped() {
        let mut r = Vec::new();
        for i in 0..20u8 {
            push_recent(&mut r, [i, 0, 0]);
        }
        assert_eq!(r.len(), RECENT_MAX);
        assert_eq!(r[0], [19, 0, 0]);
        push_recent(&mut r, [15, 0, 0]);
        assert_eq!(r[0], [15, 0, 0]);
        assert_eq!(r.len(), RECENT_MAX);
        assert_eq!(r.iter().filter(|c| **c == [15, 0, 0]).count(), 1);
    }
}

#[cfg(test)]
mod extra_color_picker_tests {
    use super::*;

    #[test]
    fn preset_colours_all_roundtrip_via_hex_and_hsv() {
        assert_eq!(PRESET_COLOURS.len(), 10);
        for rgb in PRESET_COLOURS {
            let hex = format_hex(rgb);
            assert_eq!(parse_hex(&hex), Some(rgb));
            let back = hsv_to_rgb(rgb_to_hsv(rgb));
            for i in 0..3 {
                assert!((rgb[i] as i16 - back[i] as i16).abs() <= 1);
            }
        }
    }
}
