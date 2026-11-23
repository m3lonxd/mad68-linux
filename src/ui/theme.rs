//! Obsidian Photo-Studio Console theme (`B - R <= 2` achromatic obsidian),
//! full glyph & tabular monospace font stack, hairline matte-glass cards,
//! animated pill toggle, Photo-4 mint/white sliders, and minimal vector icons.

use std::fs;
use std::ops::RangeInclusive;
use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Sense,
    Shadow, Shape, Stroke, Ui, Vec2,
};

// Achromatic Obsidian Studio Surfaces (B - R <= 2 everywhere)
pub const BG_OUTER: Color32 = Color32::from_rgb(12, 12, 12); // #0C0C0C seamless canvas & topbar
pub const BG_SURFACE: Color32 = Color32::from_rgb(18, 18, 20); // #121214 recessed inset well
pub const BG_CARD: Color32 = Color32::from_rgb(27, 27, 29); // #1B1B1D elevated matte-glass card
pub const BG_CARD_ALT: Color32 = Color32::from_rgb(36, 36, 39); // #242427 raised studio control
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(44, 44, 48); // #2C2C30 hover control

pub const BORDER: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);
pub const HAIRLINE_TOP: Color32 = Color32::from_rgba_premultiplied(23, 23, 23, 23);
pub const BORDER_DASHED: Color32 = Color32::from_rgba_premultiplied(36, 36, 36, 36);
pub const DIVIDER_HAIRLINE: Color32 = Color32::from_rgba_premultiplied(13, 13, 13, 13);

// Strict <= 2.5% Signal & Instrument Accents
pub const ACCENT_MINT: Color32 = Color32::from_rgb(44, 224, 127); // #2CE07F
pub const ACCENT_MINT_DIM: Color32 = Color32::from_rgba_premultiplied(5, 25, 14, 28);
pub const ACCENT_MINT_RING: Color32 = Color32::from_rgba_premultiplied(20, 101, 57, 115);
pub const SLIDER_TRACK_WHITE: Color32 = Color32::from_rgb(220, 222, 228); // #DCDEE4
pub const ACCENT_WARN: Color32 = Color32::from_rgb(234, 179, 8);
pub const ACCENT_ERR: Color32 = Color32::from_rgb(239, 68, 68);

// Neutral Typography Ink Ramp
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 240, 242); // #F0F0F2
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(180, 181, 186); // #B4B5BA
pub const TEXT_MUTED: Color32 = Color32::from_rgb(115, 117, 124); // #73757C
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(75, 77, 84); // #4B4D54

pub fn configure_fonts_and_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    // Primary sans + guaranteed fallbacks for arrows (↑↓←→↔), checkmarks, symbols, and Turkish glyphs.
    let prop_candidates: &[(&str, &str)] = &[
        ("noto", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
        ("dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        (
            "noto_sym",
            "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
        ),
        (
            "noto_sym2",
            "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        ),
        (
            "liberation",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ),
    ];

    let mut loaded_prop: Vec<String> = Vec::new();
    for &(key, path) in prop_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(key.into(), Arc::new(FontData::from_owned(bytes)));
            loaded_prop.push(key.into());
        }
    }

    {
        let fam = fonts.families.entry(FontFamily::Proportional).or_default();
        for (idx, name) in loaded_prop.iter().enumerate() {
            fam.insert(idx.min(fam.len()), name.clone());
        }
    }

    // Tabular monospace font for zero-jitter live numeric readouts & oscilloscope ticks
    let mono_candidates: &[(&str, &str)] = &[
        (
            "dejavu_mono",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ),
        (
            "liberation_mono",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        ),
    ];
    let mut mono_loaded: Vec<String> = Vec::new();
    for &(key, path) in mono_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(key.into(), Arc::new(FontData::from_owned(bytes)));
            mono_loaded.push(key.into());
        }
    }
    {
        let mono = fonts.families.entry(FontFamily::Monospace).or_default();
        for (idx, name) in mono_loaded.iter().enumerate() {
            mono.insert(idx.min(mono.len()), name.clone());
        }
        for fallback in ["dejavu", "noto_sym", "noto_sym2"] {
            if fonts.font_data.contains_key(fallback) {
                mono.push(fallback.into());
            }
        }
    }

    if let Ok(bytes) = fs::read("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf") {
        fonts
            .font_data
            .insert("noto_bold".into(), Arc::new(FontData::from_owned(bytes)));
        let bold_fam = fonts
            .families
            .entry(FontFamily::Name("bold".into()))
            .or_default();
        bold_fam.insert(0, "noto_bold".into());
        for fallback in ["dejavu", "noto_sym", "noto_sym2"] {
            if fonts.font_data.contains_key(fallback) {
                bold_fam.push(fallback.into());
            }
        }
    }

    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = BG_OUTER;
    style.visuals.window_fill = BG_CARD;
    style.visuals.extreme_bg_color = BG_SURFACE;
    style.visuals.faint_bg_color = BG_CARD_ALT;
    style.visuals.widgets.noninteractive.bg_fill = BG_CARD;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.inactive.bg_fill = BG_CARD_ALT;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
    style.visuals.widgets.hovered.bg_fill = BG_CARD_HOVER;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_MINT_RING);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(52, 52, 58);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.1_f32, ACCENT_MINT);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.active.corner_radius = CornerRadius::same(7);
    style.visuals.selection.bg_fill = ACCENT_MINT_DIM;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_MINT_RING);
    ctx.set_style(style);
}

/// Matte-glass obsidian studio card with soft drop shadow, subtle perimeter hairline,
/// and the signature 1px overhead specular hairline along its top edge.
pub fn studio_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let resp = egui::Frame::NONE
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 95),
        })
        .show(ui, add_contents)
        .response;

    let r = resp.rect;
    ui.painter().line_segment(
        [
            Pos2::new(r.left() + 12.0, r.top() + 0.8),
            Pos2::new(r.right() - 12.0, r.top() + 0.8),
        ],
        Stroke::new(1.0_f32, HAIRLINE_TOP),
    );
}

/// Whisper-subtle 1px horizontal divider inside cards.
pub fn draw_thin_divider(ui: &mut Ui) {
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, DIVIDER_HAIRLINE),
    );
}

/// Tactile animated hardware pill toggle (`32×17px`), replacing default checkboxes.
pub fn mint_toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(32.0, 17.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let track_col = if *on {
        Color32::from_rgb(34, 197, 106)
    } else if resp.hovered() {
        Color32::from_rgb(72, 73, 80)
    } else {
        // Visible recessed track on #1B1B1D cards (the old #2A2A2E vanished into them).
        Color32::from_rgb(58, 59, 65)
    };
    p.rect(
        rect,
        CornerRadius::same(9),
        track_col,
        Stroke::new(1.0_f32, if *on { ACCENT_MINT_RING } else { BORDER }),
        egui::StrokeKind::Inside,
    );
    let cx = egui::lerp((rect.left() + 8.5)..=(rect.right() - 8.5), how_on);
    // Muted knob when off, bright white when on: a white knob on a dark track
    // read as "enabled" at a glance.
    let knob = egui::lerp(142.0_f32..=250.0, how_on).round() as u8;
    p.circle_filled(
        Pos2::new(cx, rect.center().y),
        6.2,
        Color32::from_rgb(knob, knob.saturating_add(1), knob.saturating_add(4)),
    );
    resp
}

/// Photo-3 crisp rounded dashed precision border (used around the live oscilloscope plot).
pub fn draw_dashed_rounded_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    dash: f32,
    gap: f32,
    stroke: Stroke,
) {
    let r = radius
        .min(rect.width() * 0.25)
        .min(rect.height() * 0.25);

    let draw_seg = |a: Pos2, b: Pos2| {
        let delta = b - a;
        let len = delta.length();
        if len <= 0.01 {
            return;
        }
        let dir = delta / len;
        let mut t = 0.0_f32;
        while t < len {
            let t2 = (t + dash).min(len);
            painter.line_segment([a + dir * t, a + dir * t2], stroke);
            t += dash + gap;
        }
    };

    draw_seg(
        Pos2::new(rect.left() + r, rect.top()),
        Pos2::new(rect.right() - r, rect.top()),
    );
    draw_seg(
        Pos2::new(rect.right(), rect.top() + r),
        Pos2::new(rect.right(), rect.bottom() - r),
    );
    draw_seg(
        Pos2::new(rect.right() - r, rect.bottom()),
        Pos2::new(rect.left() + r, rect.bottom()),
    );
    draw_seg(
        Pos2::new(rect.left(), rect.bottom() - r),
        Pos2::new(rect.left(), rect.top() + r),
    );

    let corners = [
        (
            Pos2::new(rect.right() - r, rect.top() + r),
            -std::f32::consts::FRAC_PI_2,
            0.0_f32,
        ),
        (
            Pos2::new(rect.right() - r, rect.bottom() - r),
            0.0_f32,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + r, rect.bottom() - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.left() + r, rect.top() + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
    ];
    for (c, a0, a1) in corners {
        let mut pts = Vec::with_capacity(5);
        for i in 0..=4 {
            let a = a0 + (a1 - a0) * (i as f32 / 4.0);
            pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
        }
        painter.add(Shape::line(pts, stroke));
    }
}

/// Thin two-tone Photo-4 slider: `3.5px` `#2CE07F` active track + crisp `#DCDEE4` satin-white
/// unfilled track + padded circular handle + tabular monospace numeric readout.
pub fn mint_slider(
    ui: &mut Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    step: f32,
    suffix: &str,
    width: f32,
) -> egui::Response {
    const KNOB_PAD: f32 = 8.0;

    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(0.0001);
    let enabled = ui.is_enabled();

    let val_w = if suffix.is_empty() { 34.0 } else { 58.0 };
    let desired_w = width.min(ui.available_width()).max(val_w + 56.0);
    let bar_w = (desired_w - val_w - 8.0).max(52.0);

    let mut out_resp = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (rect, mut resp) =
            ui.allocate_exact_size(Vec2::new(bar_w, 20.0), Sense::click_and_drag());

        let track_left = rect.left() + KNOB_PAD;
        let track_right = (rect.right() - KNOB_PAD).max(track_left + 12.0);
        let track_w = track_right - track_left;

        if enabled && (resp.dragged() || resp.clicked()) {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - track_left) / track_w).clamp(0.0, 1.0);
                let mut v = min + t * span;
                if step > 0.0 {
                    v = (v / step).round() * step;
                }
                v = v.clamp(min, max);
                if (v - *value).abs() > 1e-4 {
                    *value = v;
                    resp.mark_changed();
                }
            }
        }

        let t = ((*value - min) / span).clamp(0.0, 1.0);
        let p = ui.painter();
        let cy = rect.center().y;
        let track_h = 3.5_f32;
        let track_rect = Rect::from_min_max(
            Pos2::new(track_left, cy - track_h * 0.5),
            Pos2::new(track_right, cy + track_h * 0.5),
        );

        let unfilled_col = if enabled {
            SLIDER_TRACK_WHITE
        } else {
            Color32::from_rgb(66, 68, 74)
        };
        let active_col = if enabled {
            ACCENT_MINT
        } else {
            Color32::from_rgb(64, 108, 84)
        };

        p.rect_filled(track_rect, 1.75, unfilled_col);

        let knob_x = track_left + t * track_w;
        if knob_x > track_left + 0.5 {
            let active_rect = Rect::from_min_max(
                track_rect.left_top(),
                Pos2::new(knob_x, track_rect.bottom()),
            );
            if enabled {
                p.rect_filled(
                    active_rect.expand2(Vec2::new(0.0, 1.4)),
                    2.5,
                    Color32::from_rgba_unmultiplied(44, 224, 127, 34),
                );
            }
            p.rect_filled(active_rect, 1.75, active_col);
        }

        let active_interact = enabled && (resp.hovered() || resp.dragged());
        let r = if active_interact { 6.5 } else { 5.5 };
        if active_interact {
            p.circle_filled(
                Pos2::new(knob_x, cy),
                r + 3.0,
                Color32::from_rgba_unmultiplied(44, 224, 127, 45),
            );
        }
        p.circle(
            Pos2::new(knob_x, cy),
            r,
            if enabled {
                Color32::from_rgb(248, 250, 252)
            } else {
                Color32::from_rgb(142, 146, 154)
            },
            Stroke::new(1.8_f32, active_col),
        );

        let val_text = if step >= 1.0 && suffix.is_empty() {
            format!("{:.0}", *value)
        } else {
            format!("{value:.2}{suffix}")
        };
        let val_col = if enabled {
            TEXT_PRIMARY
        } else {
            TEXT_DISABLED
        };
        ui.add_sized(
            Vec2::new(val_w, 18.0),
            egui::Label::new(
                egui::RichText::new(val_text)
                    .font(FontId::monospace(11.5))
                    .color(val_col),
            )
            .selectable(false),
        );
        out_resp = Some(resp);
    });
    out_resp.unwrap()
}

// ---------------------------------------------------------------------------
// Minimal painter-drawn functional control icons (zero missing font glyphs!)
// ---------------------------------------------------------------------------

/// Glowing circular connection/status indicator dot.
pub fn draw_status_dot(p: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let glow = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 60);
    p.circle_filled(center, radius + 2.4, glow);
    p.circle_filled(center, radius, color);
}

/// Crisp vector chevron pointing up (`^`) or down (`v`).
pub fn draw_chevron(p: &egui::Painter, center: Pos2, half_w: f32, up: bool, color: Color32) {
    let dy = if up { half_w * 0.55 } else { -half_w * 0.55 };
    let pts = vec![
        Pos2::new(center.x - half_w, center.y + dy * 0.5),
        Pos2::new(center.x, center.y - dy * 0.5),
        Pos2::new(center.x + half_w, center.y + dy * 0.5),
    ];
    p.add(Shape::line(pts, Stroke::new(1.5_f32, color)));
}

/// Crisp vector Play triangle.
pub fn draw_play_icon(p: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let h = size * 0.52;
    let w = size * 0.45;
    let pts = vec![
        Pos2::new(center.x - w * 0.65, center.y - h),
        Pos2::new(center.x + w * 1.15, center.y),
        Pos2::new(center.x - w * 0.65, center.y + h),
    ];
    p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// Crisp vector Pause two vertical rounded bars.
pub fn draw_pause_icon(p: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let h = size * 0.92;
    let bw = (size * 0.24).max(2.0);
    let gap = size * 0.22;
    let left = Rect::from_center_size(Pos2::new(center.x - gap, center.y), Vec2::new(bw, h));
    let right = Rect::from_center_size(Pos2::new(center.x + gap, center.y), Vec2::new(bw, h));
    p.rect_filled(left, 1.0, color);
    p.rect_filled(right, 1.0, color);
}

/// Crisp vector Reset circular arrow.
pub fn draw_reset_icon(p: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let segs = 14usize;
    let start = -std::f32::consts::FRAC_PI_2 + 0.45;
    let sweep = std::f32::consts::TAU * 0.78;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = start + sweep * (i as f32 / segs as f32);
        pts.push(Pos2::new(
            center.x + a.cos() * radius,
            center.y + a.sin() * radius,
        ));
    }
    p.add(Shape::line(pts, Stroke::new(1.35_f32, color)));
    let tip = Pos2::new(
        center.x + start.cos() * radius,
        center.y + start.sin() * radius,
    );
    let head = vec![
        tip + Vec2::new(0.5, -2.5),
        tip + Vec2::new(-3.2, -0.5),
        tip + Vec2::new(-0.2, 2.5),
    ];
    p.add(Shape::convex_polygon(head, color, Stroke::NONE));
}

/// Crisp small outlined warning triangle for status bar errors.
pub fn draw_info_triangle(p: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let h = size * 0.55;
    let w = size * 0.62;
    let pts = vec![
        Pos2::new(center.x, center.y - h),
        Pos2::new(center.x + w, center.y + h),
        Pos2::new(center.x - w, center.y + h),
        Pos2::new(center.x, center.y - h),
    ];
    p.add(Shape::line(pts, Stroke::new(1.2_f32, color)));
    p.line_segment(
        [
            Pos2::new(center.x, center.y - h * 0.25),
            Pos2::new(center.x, center.y + h * 0.35),
        ],
        Stroke::new(1.2_f32, color),
    );
    p.circle_filled(Pos2::new(center.x, center.y + h * 0.66), 0.9, color);
}

/// Crisp vector checkmark for status bar.
pub fn draw_checkmark_icon(p: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.5;
    let pts = vec![
        center + Vec2::new(-s, 0.2 * s),
        center + Vec2::new(-0.25 * s, s * 0.85),
        center + Vec2::new(s, -s * 0.75),
    ];
    p.add(Shape::line(pts, Stroke::new(1.5_f32, color)));
}

/// Crisp vector arrow (`↑`, `↓`, `←`, `→`) for keycap side-printed legends.
pub fn draw_arrow_glyph(p: &egui::Painter, center: Pos2, size: f32, dir: char, color: Color32) {
    let stroke = Stroke::new(1.25_f32, color);
    let h = size * 0.5;
    let head = size * 0.34;
    match dir {
        '↑' => {
            p.line_segment(
                [center + Vec2::new(0.0, h), center + Vec2::new(0.0, -h)],
                stroke,
            );
            p.add(Shape::line(
                vec![
                    center + Vec2::new(-head, -h + head),
                    center + Vec2::new(0.0, -h),
                    center + Vec2::new(head, -h + head),
                ],
                stroke,
            ));
        }
        '↓' => {
            p.line_segment(
                [center + Vec2::new(0.0, -h), center + Vec2::new(0.0, h)],
                stroke,
            );
            p.add(Shape::line(
                vec![
                    center + Vec2::new(-head, h - head),
                    center + Vec2::new(0.0, h),
                    center + Vec2::new(head, h - head),
                ],
                stroke,
            ));
        }
        '←' => {
            p.line_segment(
                [center + Vec2::new(h, 0.0), center + Vec2::new(-h, 0.0)],
                stroke,
            );
            p.add(Shape::line(
                vec![
                    center + Vec2::new(-h + head, -head),
                    center + Vec2::new(-h, 0.0),
                    center + Vec2::new(-h + head, head),
                ],
                stroke,
            ));
        }
        '→' => {
            p.line_segment(
                [center + Vec2::new(-h, 0.0), center + Vec2::new(h, 0.0)],
                stroke,
            );
            p.add(Shape::line(
                vec![
                    center + Vec2::new(h - head, -head),
                    center + Vec2::new(h, 0.0),
                    center + Vec2::new(h - head, head),
                ],
                stroke,
            ));
        }
        _ => {}
    }
}
