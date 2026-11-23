//! Physical White MAD68 HE RGB hardware hero: overhead studio softbox lighting,
//! obsidian desk RGB bounce, seamless 45°-chamfered strap ear, 3-band debossed chin,
//! 4-trapezoid physically lit satin-white PBT keycaps, and Photo-2 4-pass under-keycap glow.

use std::collections::HashSet;
use std::sync::Arc;

use egui::{
    Color32, ColorImage, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2,
};

use crate::device::BoardState;
use crate::features::LightInfo;
use crate::keycodes::label as keycode_label;
use crate::layout::{fallback_legend, layout_for};
use crate::protocol::{AdvancedKeyMode, FULL_TRAVEL_MM};
use crate::ui::theme::{
    draw_arrow_glyph, ACCENT_MINT, ACCENT_MINT_DIM, ACCENT_MINT_RING, BG_OUTER, BORDER,
    TEXT_MUTED, TEXT_PRIMARY,
};

const LANYARD_PNG: &[u8] = include_bytes!("../../assets/lanyard.png");

#[derive(Clone, Copy)]
struct KeyBox {
    row: usize,
    col: usize,
    rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasMode {
    Performance,
    Lighting,
    Keymap,
    Advanced,
}

pub struct KeyboardWidget {
    lanyard_tex: Option<TextureHandle>,
    pub selected: HashSet<(usize, usize)>,
    pub focused: (usize, usize),
    pub active_layer: usize,
    /// Lighting shown on the hero when the board has not reported its own
    /// (disconnected / not yet read): the lighting panel's current settings,
    /// so the picture always matches the selected effect.
    pub light_preview: Option<LightInfo>,
    show_key_values: bool,
    drag_start: Option<Pos2>,
    drag_rect: Option<Rect>,
    dragging: bool,
}

impl Default for KeyboardWidget {
    fn default() -> Self {
        let mut selected = HashSet::new();
        selected.insert((2, 1)); // 'A'
        Self {
            lanyard_tex: None,
            selected,
            focused: (2, 1),
            active_layer: 0,
            light_preview: None,
            show_key_values: false,
            drag_start: None,
            drag_rect: None,
            dragging: false,
        }
    }
}

impl KeyboardWidget {
    fn ensure_lanyard_texture(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.lanyard_tex.is_none() {
            if let Ok(decoder) = png::Decoder::new(LANYARD_PNG)
                .read_info()
                .map(|mut reader| {
                    let mut buf = vec![0u8; reader.output_buffer_size()];
                    let info = reader.next_frame(&mut buf).ok()?;
                    let rgba = match info.color_type {
                        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
                        png::ColorType::Rgb => {
                            let mut out =
                                Vec::with_capacity((info.width * info.height * 4) as usize);
                            for chunk in buf[..info.buffer_size()].chunks_exact(3) {
                                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
                            }
                            out
                        }
                        _ => return None,
                    };
                    Some(ColorImage::from_rgba_unmultiplied(
                        [info.width as usize, info.height as usize],
                        &rgba,
                    ))
                })
            {
                if let Some(img) = decoder {
                    self.lanyard_tex = Some(ctx.load_texture(
                        "mad68_lanyard",
                        img,
                        TextureOptions::LINEAR,
                    ));
                }
            }
        }
        self.lanyard_tex.as_ref()
    }

    pub fn selected_vec(&self) -> Vec<(usize, usize)> {
        let mut v: Vec<_> = self.selected.iter().copied().collect();
        v.sort();
        v
    }

    pub fn select_wasd(&mut self) {
        self.selected.clear();
        for k in [(1, 2), (2, 1), (2, 2), (2, 3)] {
            self.selected.insert(k);
        }
        self.focused = (2, 1);
    }

    fn is_wasd_selected(&self) -> bool {
        self.selected.len() == 4
            && [(1, 2), (2, 1), (2, 2), (2, 3)]
                .iter()
                .all(|k| self.selected.contains(k))
    }

    pub fn select_all(&mut self, rows: usize, cols: usize) {
        self.selected.clear();
        for row_items in layout_for(rows, cols) {
            for (r, c, _) in row_items {
                self.selected.insert((r, c));
            }
        }
        if let Some(&first) = self.selected.iter().min() {
            self.focused = first;
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    fn key_legend(&self, state: &BoardState, row: usize, col: usize) -> String {
        if let Some(lyr) = state.layers.get(self.active_layer) {
            if let Some(r) = lyr.get(row) {
                if let Some(&kc) = r.get(col) {
                    return keycode_label(kc);
                }
            }
        }
        fallback_legend(row, col, state.cols)
    }

    fn adv_badge(&self, state: &BoardState, row: usize, col: usize) -> &'static str {
        for ak in &state.advanced_keys {
            let mode = ak.mode_enum();
            if mode == AdvancedKeyMode::None {
                continue;
            }
            if (ak.key1_row as usize == row && ak.key1_col as usize == col)
                || (ak.key2_row as usize == row && ak.key2_col as usize == col)
            {
                return mode.short_badge();
            }
        }
        ""
    }

    fn effective_light(&self, state: &BoardState) -> Option<LightInfo> {
        state.light.or(self.light_preview)
    }

    /// Computes raw (r, g, b, brightness_factor) for soft under-keycap RGB glow matching Photo 2.
    fn compute_led_rgb(
        &self,
        state: &BoardState,
        row: usize,
        col: usize,
        time_s: f64,
    ) -> ([u8; 3], f32) {
        let idx = row * state.cols + col;
        let li = self.effective_light(state).unwrap_or_default();
        if li.effect == 0 {
            return ([0, 0, 0], 0.0);
        }
        // 210 = vendor ceiling (1.0); hardware boost up to 255 lights the preview a little more.
        let bri_factor = (li.brightness as f32 / 210.0).clamp(0.22, 255.0 / 210.0);
        let speed_hz = 0.20 + (li.speed as f32 / 255.0) * 1.15;

        let (r, g, b) = if li.effect == 1 {
            let raw = state
                .key_colors
                .get(idx)
                .copied()
                .unwrap_or([li.r, li.g, li.b]);
            (raw[0] as f32, raw[1] as f32, raw[2] as f32)
        } else if matches!(li.effect, 2 | 3 | 6 | 31) {
            let wave = if li.effect == 6 {
                ((time_s * speed_hz as f64 * 2.2).sin() * 0.38 + 0.62) as f32
            } else {
                1.0
            };
            let base = if li.r == 0 && li.g == 0 && li.b == 0 {
                [255, 255, 255]
            } else {
                [li.r, li.g, li.b]
            };
            (
                base[0] as f32 * wave,
                base[1] as f32 * wave,
                base[2] as f32 * wave,
            )
        } else {
            // Photo 2 authentic warm-amber -> peach -> rose-magenta -> lavender-violet -> sapphire-blue
            let norm_x =
                (col as f32 / (state.cols.saturating_sub(1).max(1) as f32)).clamp(0.0, 1.0);
            let norm_y =
                (row as f32 / (state.rows.saturating_sub(1).max(1) as f32)).clamp(0.0, 1.0);
            if matches!(li.effect, 4 | 5) {
                let t = if li.effect == 4 { norm_y } else { norm_x };
                photo2_rainbow_gradient(t)
            } else {
                let anim = (time_s * speed_hz as f64 * 0.26) as f32;
                let phase = (norm_x * 0.85 + norm_y * 0.12 - anim).rem_euclid(1.0);
                photo2_cyclic_gradient(phase)
            }
        };

        (
            [
                r.clamp(0.0, 255.0) as u8,
                g.clamp(0.0, 255.0) as u8,
                b.clamp(0.0, 255.0) as u8,
            ],
            bri_factor,
        )
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        state: &BoardState,
        trips_mm: &[f32],
        mode: CanvasMode,
        show_lanyard: bool,
    ) -> Option<(usize, usize)> {
        let mut clicked_focus: Option<(usize, usize)> = None;
        let ctx = ui.ctx().clone();
        let time_s = ctx.input(|i| i.time);
        if self.effective_light(state).is_some_and(|l| {
            l.effect != 0 && l.effect != 1 && l.effect != 2 && l.effect != 4 && l.effect != 5
        }) {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }

        let avail = ui.available_size();
        let stage_h = (avail.y * 0.44).clamp(242.0, 286.0);
        let stage_rect = ui.allocate_space(Vec2::new(avail.x, stage_h)).1;

        // Compute keyboard geometry centered in hero stage
        let rows_spec = layout_for(state.rows, state.cols);
        let max_units: f32 = rows_spec
            .iter()
            .map(|r| r.iter().map(|&(_, _, u)| u).sum::<f32>())
            .fold(15.0, f32::max);
        let gap = 3.8f32;
        let avail_kb_w = (stage_rect.width() - 185.0).max(460.0);
        let avail_kb_h = (stage_rect.height() - 40.0).max(165.0);
        let unit = ((avail_kb_w - gap * (state.cols as f32)) / (max_units + 0.5))
            .min((avail_kb_h - gap * 4.0) / 5.0)
            .min(45.0);

        let key_gap_x = gap * 0.65;
        let key_well_w = max_units * unit + (14.0 * key_gap_x);
        let key_well_h = 5.0 * unit + 4.0 * gap;
        let pad_side = 10.0;
        let pad_top = 9.0;
        let chin_h = 20.0;
        let chassis_w = key_well_w + pad_side * 2.0;
        let chassis_h = key_well_h + pad_top + chin_h;

        let kb_left =
            stage_rect.center().x - chassis_w * 0.5 + if show_lanyard { 24.0 } else { 0.0 };
        let kb_top = stage_rect.center().y - chassis_h * 0.5;
        let chassis_rect =
            Rect::from_min_size(Pos2::new(kb_left, kb_top), Vec2::new(chassis_w, chassis_h));

        let light_on = self
            .effective_light(state)
            .is_some_and(|l| l.effect != 0 && l.brightness > 0);

        // PASS 0: GPU-feathered Gaussian-like overhead studio spot + tight subtle desk RGB bounce
        {
            let sp = ui.painter().with_clip_rect(stage_rect);
            let spot_c = chassis_rect.center() + Vec2::new(0.0, -4.0);
            let max_ry = (stage_rect.height() * 0.49).max(60.0);
            draw_radial_glow_mesh(
                &sp,
                spot_c,
                chassis_rect.width() * 0.58,
                (chassis_rect.height() * 0.62).min(max_ry),
                Color32::from_rgba_unmultiplied(255, 255, 255, 11),
            );
            if light_on && state.cols > 0 {
                let bounce_ry = (chassis_rect.height() * 0.55).min(max_ry);
                for z in 0..5usize {
                    let t = (z as f32 + 0.5) / 5.0;
                    let col_idx = ((t * (state.cols.saturating_sub(1)) as f32).round() as usize)
                        .min(state.cols - 1);
                    let (rgb, bri) =
                        self.compute_led_rgb(state, 2.min(state.rows - 1), col_idx, time_s);
                    if bri > 0.05 && (rgb[0] > 0 || rgb[1] > 0 || rgb[2] > 0) {
                        // Light leaking from under the front edge onto the desk,
                        // kept inside the chassis width so it never reads as a side smudge.
                        let zx = chassis_rect.left() + (0.08 + t * 0.84) * chassis_rect.width();
                        draw_radial_glow_mesh(
                            &sp,
                            Pos2::new(zx, chassis_rect.bottom() - 2.0),
                            chassis_rect.width() * 0.13,
                            bounce_ry.min(22.0),
                            Color32::from_rgba_unmultiplied(
                                rgb[0],
                                rgb[1],
                                rgb[2],
                                (30.0 * bri) as u8,
                            ),
                        );
                    }
                }
            }
        }

        // Photo-3 frameless floating WASD micro-cluster top-left (no outer box, no idle green!)
        let quick_origin = Pos2::new(stage_rect.left() + 8.0, stage_rect.top() + 10.0);
        let wasd_btn_rect = Rect::from_min_size(quick_origin, Vec2::new(46.0, 30.0));
        let wasd_resp = ui.interact(wasd_btn_rect, ui.id().with("wasd_quick"), Sense::click());
        if wasd_resp.clicked() {
            self.select_wasd();
            clicked_focus = Some(self.focused);
        }
        {
            let p = ui.painter();
            let wasd_active = wasd_resp.hovered() || self.is_wasd_selected();
            let key_stroke = if wasd_active {
                Stroke::new(1.0_f32, ACCENT_MINT_RING)
            } else {
                Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42))
            };
            let key_fill = if wasd_active {
                Color32::from_rgb(26, 30, 28)
            } else {
                Color32::from_rgb(24, 24, 26)
            };
            let lbl_col = if wasd_active {
                TEXT_PRIMARY
            } else {
                Color32::from_rgb(154, 156, 164)
            };
            let ksz = 11.5;
            let cx = wasd_btn_rect.center().x;
            let cy = wasd_btn_rect.center().y;
            for (dx, dy, lbl) in [
                (0.0, -7.0, "W"),
                (-13.0, 6.0, "A"),
                (0.0, 6.0, "S"),
                (13.0, 6.0, "D"),
            ] {
                let kr = Rect::from_center_size(Pos2::new(cx + dx, cy + dy), Vec2::splat(ksz));
                p.rect(kr, 2.5, key_fill, key_stroke, egui::StrokeKind::Inside);
                p.text(
                    kr.center(),
                    egui::Align2::CENTER_CENTER,
                    lbl,
                    FontId::proportional(7.5),
                    lbl_col,
                );
            }
        }
        wasd_resp.on_hover_text("WASD Tuşlarını Hızlı Seç");

        // Whisper-quiet ghost micro-pills under WASD (`Tümü`, `Temizle`, optional `mm` readout toggle)
        let draw_ghost_chip = |ui: &mut Ui, id: &str, rect: Rect, text: &str, active: bool| -> egui::Response {
            let resp = ui.interact(rect, ui.id().with(id), Sense::click());
            let hov = resp.hovered();
            let fill = if active {
                ACCENT_MINT_DIM
            } else if hov {
                Color32::from_rgb(28, 28, 31)
            } else {
                Color32::from_rgba_unmultiplied(24, 24, 27, 175)
            };
            let stroke = if active {
                Stroke::new(0.9_f32, ACCENT_MINT_RING)
            } else if hov {
                Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36))
            } else {
                Stroke::new(0.9_f32, BORDER)
            };
            let tc = if active {
                ACCENT_MINT
            } else if hov {
                TEXT_PRIMARY
            } else {
                TEXT_MUTED
            };
            ui.painter().rect(rect, 5.0, fill, stroke, egui::StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                text,
                FontId::proportional(9.5),
                tc,
            );
            resp
        };

        let all_rect = Rect::from_min_size(
            Pos2::new(quick_origin.x, quick_origin.y + 38.0),
            Vec2::new(46.0, 20.0),
        );
        if draw_ghost_chip(ui, "sel_all", all_rect, "Tümü", false).clicked() {
            self.select_all(state.rows, state.cols);
            clicked_focus = Some(self.focused);
        }

        let clr_rect = Rect::from_min_size(
            Pos2::new(quick_origin.x, quick_origin.y + 62.0),
            Vec2::new(46.0, 20.0),
        );
        if draw_ghost_chip(ui, "sel_clr", clr_rect, "Temizle", false).clicked() {
            self.clear_selection();
        }

        if mode == CanvasMode::Performance {
            let mm_rect = Rect::from_min_size(
                Pos2::new(quick_origin.x, quick_origin.y + 86.0),
                Vec2::new(46.0, 20.0),
            );
            let mm_resp = draw_ghost_chip(ui, "toggle_mm", mm_rect, "mm", self.show_key_values);
            if mm_resp.clicked() {
                self.show_key_values = !self.show_key_values;
            }
            mm_resp.on_hover_text("Tüm tuşlarda tetikleme değerini (mm) göster/gizle");
        }

        // Draw kitsune lanyard on the left (matching Photo 1 & 2, 2-layer shadow + subtle fabric rim)
        if show_lanyard {
            if let Some(tex) = self.ensure_lanyard_texture(&ctx) {
                let lan_h = (chassis_h * 1.04).min(stage_rect.height() - 10.0);
                let lan_w = lan_h * (64.0 / 356.0);
                let lan_rect = Rect::from_min_size(
                    Pos2::new(
                        chassis_rect.left() - lan_w - 22.0,
                        chassis_rect.center().y - lan_h * 0.50,
                    ),
                    Vec2::new(lan_w, lan_h),
                );
                let p = ui.painter();
                p.rect_filled(
                    lan_rect.expand(4.0).translate(Vec2::new(2.0, 7.0)),
                    6.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 70),
                );
                p.rect_filled(
                    lan_rect.expand(1.0).translate(Vec2::new(1.0, 3.0)),
                    4.0,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 130),
                );
                p.image(
                    tex.id(),
                    lan_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                // Delicate fabric edge integration into dark studio
                p.rect_stroke(
                    lan_rect,
                    CornerRadius::same(2),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 48)),
                    egui::StrokeKind::Inside,
                );
                p.line_segment(
                    [
                        Pos2::new(lan_rect.left() + 1.0, lan_rect.top() + 1.0),
                        Pos2::new(lan_rect.right() - 1.0, lan_rect.top() + 1.0),
                    ],
                    Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 35)),
                );
            }
        }

        // Interaction area over the keyboard
        let kb_resp = ui.interact(
            chassis_rect,
            ui.id().with("mad68_canvas"),
            Sense::click_and_drag(),
        );

        let mut boxes = Vec::with_capacity(75);
        let start_x = chassis_rect.left() + pad_side;
        let start_y = chassis_rect.top() + pad_top;
        for (r_idx, row_items) in rows_spec.iter().enumerate() {
            let mut x = start_x;
            let y = start_y + r_idx as f32 * (unit + gap);
            for &(row, col, wu) in row_items {
                let w = wu * unit + (wu - 1.0) * key_gap_x;
                boxes.push(KeyBox {
                    row,
                    col,
                    rect: Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, unit)),
                });
                x += w + key_gap_x;
            }
        }

        // Handle pointer input (click, ctrl-toggle, drag rubber-band)
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        if kb_resp.drag_started() {
            self.drag_start = kb_resp.interact_pointer_pos();
            self.dragging = true;
        }
        if self.dragging {
            if let (Some(s), Some(cur)) =
                (self.drag_start, ui.input(|i| i.pointer.interact_pos()))
            {
                if (cur - s).length() > 6.0 {
                    self.drag_rect = Some(Rect::from_two_pos(s, cur));
                }
            }
        }
        if kb_resp.drag_stopped() {
            if let Some(dr) = self.drag_rect.take() {
                let hits: Vec<(usize, usize)> = boxes
                    .iter()
                    .filter(|b| dr.intersects(b.rect))
                    .map(|b| (b.row, b.col))
                    .collect();
                if !hits.is_empty() {
                    if !ctrl {
                        self.selected.clear();
                    }
                    for k in &hits {
                        self.selected.insert(*k);
                    }
                    self.focused = hits[0];
                    clicked_focus = Some(self.focused);
                }
            }
            self.drag_start = None;
            self.dragging = false;
        } else if kb_resp.clicked() {
            if let Some(pos) = kb_resp.interact_pointer_pos() {
                if let Some(hit) = boxes.iter().find(|b| b.rect.contains(pos)) {
                    let k = (hit.row, hit.col);
                    if ctrl {
                        if self.selected.contains(&k) {
                            self.selected.remove(&k);
                        } else {
                            self.selected.insert(k);
                        }
                    } else {
                        self.selected.clear();
                        self.selected.insert(k);
                    }
                    self.focused = k;
                    clicked_focus = Some(k);
                }
            }
        }

        let p = ui.painter();

        // 3-layer realistic studio drop shadow beneath white MAD68 HE chassis
        p.rect_filled(
            chassis_rect
                .expand2(Vec2::new(14.0, 10.0))
                .translate(Vec2::new(0.0, 11.0)),
            18.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 62),
        );
        p.rect_filled(
            chassis_rect
                .expand2(Vec2::new(6.0, 5.0))
                .translate(Vec2::new(0.0, 6.0)),
            13.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 115),
        );
        p.rect_filled(
            chassis_rect.expand(1.5).translate(Vec2::new(0.0, 2.5)),
            9.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 165),
        );

        // White MAD68 HE outer chassis body
        let bezel_col = Color32::from_rgb(243, 243, 245); // #F3F3F5
        p.rect(
            chassis_rect,
            CornerRadius::same(8),
            bezel_col,
            Stroke::new(1.0_f32, Color32::from_rgb(212, 213, 220)),
            egui::StrokeKind::Inside,
        );

        // Seamless 45°-chamfered left strap ear (merged cleanly with zero vertical seam!)
        let ear_x = chassis_rect.left() - 10.5;
        let ear_top = chassis_rect.top() + 4.0;
        let ear_mid = ear_top + 45.0;
        let ear_bot = ear_mid + 11.0;
        let ear_poly = vec![
            Pos2::new(chassis_rect.left() + 3.0, ear_top),
            Pos2::new(ear_x + 3.0, ear_top),
            Pos2::new(ear_x, ear_top + 3.0),
            Pos2::new(ear_x, ear_mid),
            Pos2::new(chassis_rect.left() + 3.0, ear_bot),
        ];
        p.add(Shape::convex_polygon(ear_poly, bezel_col, Stroke::NONE));
        p.add(Shape::line(
            vec![
                Pos2::new(chassis_rect.left(), ear_top),
                Pos2::new(ear_x + 2.5, ear_top),
                Pos2::new(ear_x, ear_top + 2.5),
                Pos2::new(ear_x, ear_mid),
                Pos2::new(chassis_rect.left(), ear_bot),
            ],
            Stroke::new(1.0_f32, Color32::from_rgb(208, 210, 218)),
        ));
        // Milled strap slot punched through to obsidian studio background
        let slot = Rect::from_min_size(
            Pos2::new(ear_x + 3.2, ear_top + 5.5),
            Vec2::new(3.8, 34.0),
        );
        p.rect_filled(slot, 1.9, BG_OUTER);
        p.line_segment(
            [
                Pos2::new(slot.left() - 0.4, slot.top() + 1.5),
                Pos2::new(slot.left() - 0.4, slot.bottom() - 1.5),
            ],
            Stroke::new(0.8_f32, Color32::from_rgb(180, 182, 190)),
        );
        p.line_segment(
            [
                Pos2::new(slot.right() + 0.5, slot.top() + 1.5),
                Pos2::new(slot.right() + 0.5, slot.bottom() - 1.5),
            ],
            Stroke::new(0.8_f32, Color32::from_rgb(255, 255, 255)),
        );

        // Overhead specular rim along top bezel edge
        p.line_segment(
            [
                Pos2::new(chassis_rect.left() + 8.0, chassis_rect.top() + 1.0),
                Pos2::new(chassis_rect.right() - 8.0, chassis_rect.top() + 1.0),
            ],
            Stroke::new(1.0_f32, Color32::from_rgb(255, 255, 255)),
        );

        // 3-band beveled lower chin + deep shadow groove + 3-pass debossed M A D L I O N S (Photo 1)
        let chin_rect = Rect::from_min_max(
            Pos2::new(chassis_rect.left() + 1.2, chassis_rect.bottom() - chin_h),
            Pos2::new(chassis_rect.right() - 1.2, chassis_rect.bottom() - 1.2),
        );
        // Band 1: upper bevel slope
        p.rect_filled(
            chin_rect,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 7,
                se: 7,
            },
            Color32::from_rgb(220, 220, 224),
        );
        // Band 2: main mid chin face
        let chin_mid = Rect::from_min_max(
            Pos2::new(chin_rect.left(), chin_rect.top() + 4.0),
            chin_rect.right_bottom(),
        );
        p.rect_filled(
            chin_mid,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 7,
                se: 7,
            },
            Color32::from_rgb(198, 198, 202),
        );
        // Band 3: lower chamfer
        let chin_low = Rect::from_min_max(
            Pos2::new(chin_rect.left(), chin_rect.bottom() - 5.0),
            chin_rect.right_bottom(),
        );
        p.rect_filled(
            chin_low,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: 7,
                se: 7,
            },
            Color32::from_rgb(184, 184, 188),
        );
        // Crisp recessed dark shadow seam separating bottom key row from chin
        p.line_segment(
            [
                Pos2::new(start_x - 3.5, chin_rect.top()),
                Pos2::new(start_x + key_well_w + 3.5, chin_rect.top()),
            ],
            Stroke::new(1.4_f32, Color32::from_rgb(46, 46, 50)),
        );
        // 3-pass debossed M A D L I O N S wordmark (molded relief, not ink!)
        let word_pos = Pos2::new(chin_rect.right() - 14.0, chin_rect.center().y + 1.0);
        let word_font = FontId::proportional(8.4);
        p.text(
            word_pos + Vec2::new(0.0, -0.7),
            egui::Align2::RIGHT_CENTER,
            "M A D L I O N S",
            word_font.clone(),
            Color32::from_rgba_unmultiplied(110, 114, 124, 130),
        );
        p.text(
            word_pos + Vec2::new(0.0, 0.8),
            egui::Align2::RIGHT_CENTER,
            "M A D L I O N S",
            word_font.clone(),
            Color32::from_rgba_unmultiplied(255, 255, 255, 190),
        );
        p.text(
            word_pos,
            egui::Align2::RIGHT_CENTER,
            "M A D L I O N S",
            word_font,
            Color32::from_rgb(178, 181, 189),
        );

        // Inner plate well: deep recessed crevice shadow when OFF (#54565E), reflective white plate when ON (#EAEBF0)
        let well_rect = Rect::from_min_size(
            Pos2::new(start_x - 3.5, start_y - 3.5),
            Vec2::new(key_well_w + 7.0, key_well_h + 7.0),
        );
        let well_bg = if light_on {
            Color32::from_rgb(234, 235, 240)
        } else {
            Color32::from_rgb(84, 86, 94)
        };
        p.rect_filled(well_rect, 4.0, well_bg);

        let led_data: Vec<([u8; 3], f32)> = boxes
            .iter()
            .map(|b| self.compute_led_rgb(state, b.row, b.col, time_s))
            .collect();

        // PASS 1: 4-pass south-weighted Photo-2 soft under-keycap RGB bleed (clipped cleanly inside well)
        if light_on {
            let wp = p.with_clip_rect(well_rect);
            for (b, &(rgb, bri)) in boxes.iter().zip(led_data.iter()) {
                if bri <= 0.01 || (rgb[0] == 0 && rgb[1] == 0 && rgb[2] == 0) {
                    continue;
                }
                // Layer 1: Wide plate diffusion
                wp.rect_filled(
                    b.rect.expand(8.5),
                    10.0,
                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (22.0 * bri) as u8),
                );
                // Layer 2: Mid atmospheric bloom
                wp.rect_filled(
                    b.rect.expand(4.8),
                    7.0,
                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (58.0 * bri) as u8),
                );
                // Layer 3: Tight gap halo
                wp.rect_filled(
                    b.rect.expand(2.3).translate(Vec2::new(0.0, 0.4)),
                    4.5,
                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (150.0 * bri) as u8),
                );
                // Layer 4: South-facing crevice core
                wp.rect_filled(
                    b.rect.expand(1.0).translate(Vec2::new(0.0, 0.85)),
                    3.5,
                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (236.0 * bri) as u8),
                );
            }
        }

        let hover_pos = ui.input(|i| i.pointer.hover_pos());
        let mut hover_tip: Option<String> = None;

        // PASS 2: Physically shaded 4-trapezoid Satin-White PBT Keycaps
        for (b, &(rgb, bri)) in boxes.iter().zip(led_data.iter()) {
            let idx = b.row * state.cols + b.col;
            let key = (b.row, b.col);
            let is_sel = self.selected.contains(&key);
            let is_focus = key == self.focused;
            let is_hover = hover_pos.is_some_and(|hp| b.rect.contains(hp));

            let act = state.actuation.get(idx).copied().unwrap_or(2.0);
            let rt_opt = state.rapid_trigger.get(idx);
            let rt_on = rt_opt.is_some_and(|r| r.enabled);
            let trip = trips_mm.get(idx).copied().unwrap_or(0.0);
            let travel_frac = (trip / FULL_TRAVEL_MM).clamp(0.0, 1.0);
            let triggered = trip >= act;

            let press_px = travel_frac * 2.5;
            let cap_outer = b.rect.translate(Vec2::new(0.0, press_px));

            // Contact shadow beneath floating PBT keycap skirt
            p.rect_filled(
                cap_outer.translate(Vec2::new(0.0, 1.3)),
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(18, 20, 24, if light_on { 34 } else { 78 }),
            );

            // Outer rounded base fill
            let base_col = blend_rgb(
                [214, 214, 220],
                rgb,
                if light_on { 0.34 * bri } else { 0.0 },
            );
            p.rect_filled(cap_outer, CornerRadius::same(4), base_col);

            // Inner concave top dish shifted north to create taller south-facing legend bevel (Photo 1 & 2!)
            let cap_top = Rect::from_min_max(
                Pos2::new(cap_outer.left() + 3.4, cap_outer.top() + 2.0),
                Pos2::new(cap_outer.right() - 3.4, cap_outer.bottom() - 7.8),
            );

            // 4 physically-lit trapezoid bevel walls (North=bright, West/East=mid satin, South=shadow legend wall)
            let c_n = blend_rgb(
                [248, 248, 251],
                rgb,
                if light_on { 0.06 * bri } else { 0.0 },
            );
            let c_s = blend_rgb(
                [202, 203, 210],
                rgb,
                if light_on { 0.40 * bri } else { 0.0 },
            );
            let c_lr = blend_rgb(
                [222, 223, 229],
                rgb,
                if light_on { 0.24 * bri } else { 0.0 },
            );

            let (ol, ot, or_, ob) = (
                cap_outer.left() + 1.0,
                cap_outer.top() + 1.0,
                cap_outer.right() - 1.0,
                cap_outer.bottom() - 1.0,
            );
            let (il, it, ir, ib) = (cap_top.left(), cap_top.top(), cap_top.right(), cap_top.bottom());

            p.add(Shape::convex_polygon(
                vec![Pos2::new(ol, ot), Pos2::new(or_, ot), Pos2::new(ir, it), Pos2::new(il, it)],
                c_n,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![Pos2::new(ol, ot), Pos2::new(il, it), Pos2::new(il, ib), Pos2::new(ol, ob)],
                c_lr,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![Pos2::new(or_, ot), Pos2::new(or_, ob), Pos2::new(ir, ib), Pos2::new(ir, it)],
                c_lr,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![Pos2::new(il, ib), Pos2::new(ir, ib), Pos2::new(or_, ob), Pos2::new(ol, ob)],
                c_s,
                Stroke::NONE,
            ));

            // Pure satin-white concave PBT top dish (zero wireframe box outline!)
            let dish_base = if triggered {
                [224u8, 250, 236]
            } else if is_focus && is_sel {
                [244u8, 252, 248]
            } else {
                [242u8, 241, 245]
            };
            let dish_col = blend_rgb(
                dish_base,
                rgb,
                if light_on && !triggered { 0.045 * bri } else { 0.0 },
            );
            p.rect_filled(cap_top, CornerRadius::same(3), dish_col);

            // Overhead specular catch-light along top of dish + whisper-soft concave bottom lip
            p.line_segment(
                [
                    Pos2::new(cap_top.left() + 2.5, cap_top.top() + 0.7),
                    Pos2::new(cap_top.right() - 2.5, cap_top.top() + 0.7),
                ],
                Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 215)),
            );
            p.line_segment(
                [
                    Pos2::new(cap_top.left() + 2.5, cap_top.bottom() - 0.5),
                    Pos2::new(cap_top.right() - 2.5, cap_top.bottom() - 0.5),
                ],
                Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(150, 155, 166, 75)),
            );

            // Selection / hover cue ONLY (unselected keys remain pure borderless molded PBT!)
            if is_focus && is_sel {
                p.rect_stroke(
                    cap_outer.expand(1.2),
                    CornerRadius::same(5),
                    Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(44, 224, 127, 55)),
                    egui::StrokeKind::Outside,
                );
                p.rect_stroke(
                    cap_outer,
                    CornerRadius::same(4),
                    Stroke::new(1.9_f32, ACCENT_MINT),
                    egui::StrokeKind::Inside,
                );
            } else if is_sel {
                p.rect_stroke(
                    cap_outer,
                    CornerRadius::same(4),
                    Stroke::new(1.6_f32, ACCENT_MINT),
                    egui::StrokeKind::Inside,
                );
            } else if is_hover {
                p.rect_stroke(
                    cap_outer,
                    CornerRadius::same(4),
                    Stroke::new(1.2_f32, ACCENT_MINT_RING),
                    egui::StrokeKind::Inside,
                );
            }

            // Live Hall-Effect travel progress bar along inner top edge when key is pressed
            if travel_frac > 0.02 {
                let bar_w = (cap_top.width() - 4.0) * travel_frac;
                let bar_rect = Rect::from_min_size(
                    Pos2::new(cap_top.left() + 2.0, cap_top.top() + 1.5),
                    Vec2::new(bar_w.max(2.0), 2.2),
                );
                p.rect_filled(bar_rect, 1.0, ACCENT_MINT);
            }

            // Crisp side-printed (south-facing lower bevel) keycap legend matching Photo 1 & 2!
            let legend = self.key_legend(state, b.row, b.col);
            let leg_pos = Pos2::new(cap_outer.center().x, cap_outer.bottom() - 4.5);
            let leg_col = Color32::from_rgb(84, 88, 99); // #545863 graphite ink
            match legend.as_str() {
                "↑" => draw_arrow_glyph(p, leg_pos, 5.8, '↑', leg_col),
                "↓" => draw_arrow_glyph(p, leg_pos, 5.8, '↓', leg_col),
                "←" => draw_arrow_glyph(p, leg_pos, 5.8, '←', leg_col),
                "→" => draw_arrow_glyph(p, leg_pos, 5.8, '→', leg_col),
                _ => {
                    p.text(
                        leg_pos,
                        egui::Align2::CENTER_CENTER,
                        &legend,
                        FontId::proportional(if legend.len() > 4 { 6.8 } else { 7.6 }),
                        leg_col,
                    );
                }
            }

            // Clean Keycap Top-Face Policy: pure porcelain white by default (no 68x spreadsheet clutter!)
            match mode {
                CanvasMode::Performance => {
                    if self.show_key_values || is_sel || is_focus || is_hover {
                        p.text(
                            cap_top.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{act:.2}"),
                            FontId::monospace(7.6),
                            if is_sel || is_focus {
                                Color32::from_rgb(16, 134, 72)
                            } else {
                                Color32::from_rgb(112, 116, 126)
                            },
                        );
                    }
                    // Whisper-thin 4×1.5px RT micro-dash instead of loud dots
                    if rt_on {
                        let dash = Rect::from_min_size(
                            Pos2::new(cap_top.right() - 6.0, cap_top.top() + 2.5),
                            Vec2::new(4.0, 1.5),
                        );
                        p.rect_filled(
                            dash,
                            0.75,
                            Color32::from_rgba_unmultiplied(44, 224, 127, 175),
                        );
                    }
                }
                CanvasMode::Advanced => {
                    let badge = self.adv_badge(state, b.row, b.col);
                    if !badge.is_empty() {
                        p.text(
                            cap_top.center(),
                            egui::Align2::CENTER_CENTER,
                            badge,
                            FontId::monospace(7.6),
                            Color32::from_rgb(16, 134, 72),
                        );
                    }
                }
                CanvasMode::Keymap => {
                    if self.active_layer > 0 || is_sel || is_focus {
                        p.text(
                            cap_top.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("L{}", self.active_layer),
                            FontId::monospace(7.5),
                            if is_sel || is_focus {
                                Color32::from_rgb(16, 134, 72)
                            } else {
                                Color32::from_rgb(122, 126, 136)
                            },
                        );
                    }
                }
                CanvasMode::Lighting => {}
            }

            if is_hover {
                let rt_str = rt_opt
                    .filter(|r| r.enabled)
                    .map(|r| {
                        format!(
                            "Açık (Bas:{:.2} / Bırak:{:.2} mm)",
                            r.press_mm, r.release_mm
                        )
                    })
                    .unwrap_or_else(|| "Kapalı".into());
                let key_rgb = state.key_colors.get(idx).copied().unwrap_or([0, 0, 0]);
                hover_tip = Some(format!(
                    "{legend} (r{}, c{})\nTetikleme: {act:.2} mm\nRapid Trigger: {rt_str}\nSeyahat: {trip:.2} mm | RGB: #{:02X}{:02X}{:02X}",
                    b.row, b.col, key_rgb[0], key_rgb[1], key_rgb[2]
                ));
            }
        }

        if let Some(dr) = self.drag_rect {
            p.rect(
                dr,
                3.0,
                Color32::from_rgba_unmultiplied(44, 224, 127, 28),
                Stroke::new(1.2_f32, ACCENT_MINT),
                egui::StrokeKind::Inside,
            );
        }

        if let Some(tip) = hover_tip {
            kb_resp.on_hover_text(tip);
        }

        clicked_focus
    }
}

/// Photo 2's pixel-sampled left-to-right spectrum: warm amber -> peach -> rose-magenta -> lavender-violet -> sapphire-blue.
fn photo2_rainbow_gradient(t: f32) -> (f32, f32, f32) {
    const STOPS: &[(f32, [f32; 3])] = &[
        (0.00, [232.0, 146.0, 56.0]),  // #E89238 Warm golden amber
        (0.26, [242.0, 138.0, 84.0]),  // #F28A54 Soft peach-amber
        (0.48, [242.0, 84.0, 191.0]),  // #F254BF Luminous rose-magenta
        (0.70, [155.0, 94.0, 232.0]),  // #9B5EE8 Electric lavender-violet
        (1.00, [32.0, 116.0, 244.0]),  // #2074F4 Crisp sapphire-sky blue
    ];
    sample_stops(STOPS, t.clamp(0.0, 1.0))
}

/// Seamless periodic wave cycling purely through Photo 2's luminous warm-to-sapphire spectrum (no harsh cyan-green band!).
fn photo2_cyclic_gradient(phase: f32) -> (f32, f32, f32) {
    const STOPS: &[(f32, [f32; 3])] = &[
        (0.00, [232.0, 146.0, 56.0]),  // Warm amber
        (0.22, [242.0, 138.0, 84.0]),  // Soft peach
        (0.42, [242.0, 84.0, 191.0]),  // Rose-magenta
        (0.64, [155.0, 94.0, 232.0]),  // Lavender-violet
        (0.82, [32.0, 116.0, 244.0]),  // Sapphire-sky blue
        (0.92, [196.0, 108.0, 212.0]), // Soft orchid bridge back to warm amber
        (1.00, [232.0, 146.0, 56.0]),  // Warm amber
    ];
    sample_stops(STOPS, phase.rem_euclid(1.0))
}

fn sample_stops(stops: &[(f32, [f32; 3])], t: f32) -> (f32, f32, f32) {
    for w in stops.windows(2) {
        let (t0, c0) = w[0];
        let (t1, c1) = w[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0).max(0.0001)).clamp(0.0, 1.0);
            return (
                c0[0] + (c1[0] - c0[0]) * f,
                c0[1] + (c1[1] - c0[1]) * f,
                c0[2] + (c1[2] - c0[2]) * f,
            );
        }
    }
    let last = stops.last().map(|s| s.1).unwrap_or([255.0, 255.0, 255.0]);
    (last[0], last[1], last[2])
}

fn blend_rgb(base: [u8; 3], tint: [u8; 3], amt: f32) -> Color32 {
    let a = amt.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    Color32::from_rgb(
        (base[0] as f32 * inv + tint[0] as f32 * a).round() as u8,
        (base[1] as f32 * inv + tint[1] as f32 * a).round() as u8,
        (base[2] as f32 * inv + tint[2] as f32 * a).round() as u8,
    )
}

/// GPU-feathered 2-ring radial gradient glow mesh (center -> 35% mid ring -> 0% transparent rim).
/// Guarantees zero hard polygon edges or Venn-diagram cut-outs on dark obsidian surfaces.
fn draw_radial_glow_mesh(p: &egui::Painter, center: Pos2, rx: f32, ry: f32, inner_col: Color32) {
    if inner_col.a() == 0 || rx <= 1.0 || ry <= 1.0 {
        return;
    }
    const SEGS: usize = 36;
    let mid_col = Color32::from_rgba_premultiplied(
        ((inner_col.r() as f32) * 0.35).round() as u8,
        ((inner_col.g() as f32) * 0.35).round() as u8,
        ((inner_col.b() as f32) * 0.35).round() as u8,
        ((inner_col.a() as f32) * 0.35).round() as u8,
    );
    let mut mesh = egui::Mesh::default();
    // Vertex 0: center
    mesh.colored_vertex(center, inner_col);
    // Vertices 1..=SEGS+1: mid ring (0.55r)
    for i in 0..=SEGS {
        let a = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
        mesh.colored_vertex(
            Pos2::new(center.x + a.cos() * rx * 0.55, center.y + a.sin() * ry * 0.55),
            mid_col,
        );
    }
    // Vertices SEGS+2..=2*SEGS+2: outer ring (1.0r, strictly alpha=0)
    let outer_base = (SEGS + 2) as u32;
    for i in 0..=SEGS {
        let a = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
        mesh.colored_vertex(
            Pos2::new(center.x + a.cos() * rx, center.y + a.sin() * ry),
            Color32::TRANSPARENT,
        );
    }
    for i in 0..SEGS {
        let m0 = (1 + i) as u32;
        let m1 = (2 + i) as u32;
        let o0 = outer_base + i as u32;
        let o1 = outer_base + (i + 1) as u32;
        mesh.add_triangle(0, m0, m1);
        mesh.add_triangle(m0, o0, o1);
        mesh.add_triangle(m0, o1, m1);
    }
    p.add(Shape::mesh(Arc::new(mesh)));
}
