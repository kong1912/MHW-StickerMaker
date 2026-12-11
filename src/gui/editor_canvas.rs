//! The right side, top part: sticker name + Undo/Redo, picture and framing buttons,
//! the framing canvas (sticker frame with the faded picture around it: drag to move, scroll to zoom) and the zoom row.
use super::style::{layout::*, *};
use super::{Act, App};
use crate::tex;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Pos2, Rect, Rounding, Sense, Stroke};

/// where everything on the right side goes, worked out once per frame from the available width
pub(super) struct EditorLayout {
    /// top-left corner of the drawing area
    pub o: Pos2,
    /// screen pixels per sticker pixel in the canvas
    pub sc: f32,
    /// the canvas: sticker frame plus dark margin
    pub canvas: Rect,
    /// the sticker frame inside the canvas
    pub frame: Rect,
    /// left edge of the before / after column
    pub col: f32,
    pub before: Rect,
    pub after: Rect,
    /// top of the zoom row, and of the real-size pictures
    pub zoom_y: f32,
    pub real_y: f32,
}

impl EditorLayout {
    fn new(o: Pos2, avail: f32) -> EditorLayout {
        let (cw, chh) = (tex::CW as f32, tex::CH as f32);
        let (mx, my) = (CANVAS_MARGIN_X, CANVAS_MARGIN_Y);
        let sc = ((avail - 2.0 * mx - COLUMN_GAP - PREVIEW_SCALE * cw - CANVAS_SPARE_W) / cw)
            .clamp(CANVAS_MIN_SCALE, CANVAS_MAX_SCALE);
        let canvas = Rect::from_min_size(o + vec2(0.0, HEADING_H), vec2(cw * sc + 2.0 * mx, chh * sc + 2.0 * my));
        let frame = Rect::from_min_size(canvas.min + vec2(mx, my), vec2(cw * sc, chh * sc));
        let col = canvas.right() + COLUMN_GAP;
        let preview = vec2(cw * PREVIEW_SCALE, chh * PREVIEW_SCALE);
        let before = Rect::from_min_size(pos2(col, o.y + HEADING_H), preview);
        let after = Rect::from_min_size(pos2(col, before.bottom() + PREVIEW_GAP), preview);
        let zoom_y = canvas.bottom() + ZOOM_ROW_GAP;
        let real_y = (zoom_y + ZOOM_INFO_H).max(after.bottom() + AFTER_GAP) + REAL_HEADING_H;
        EditorLayout {
            o,
            sc,
            canvas,
            frame,
            col,
            before,
            after,
            zoom_y,
            real_y,
        }
    }
    /// the whole area, so the scroll area knows how big the page is
    fn total(&self) -> Rect {
        let (cw, chh) = (tex::CW as f32, tex::CH as f32);
        Rect::from_min_max(
            self.o,
            pos2(self.col + cw * PREVIEW_SCALE + 8.0, self.real_y + chh + 26.0),
        )
    }
}

impl App {
    pub(super) fn editor_panel(&mut self, ctx: &egui::Context, now: f64, acts: &mut Vec<Act>) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(EDITOR_PAD_X, EDITOR_PAD_Y)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .drag_to_scroll(false)
                    .show(ui, |ui| {
                        self.editor(ui, ctx, now, acts);
                    });
            });
    }

    /// tools rows, the framing canvas, the zoom row, then the previews
    fn editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: f64, acts: &mut Vec<Act>) {
        let k = self.sel;
        self.tool_rows(ui, now, acts);
        ui.add_space(8.0);
        let lay = EditorLayout::new(ui.cursor().min, ui.available_width());
        ui.allocate_rect(lay.total(), Sense::hover());
        let has = self.edits.contains_key(&k);
        let p = ui.painter().clone();
        p.text(
            lay.o,
            Align2::LEFT_TOP,
            if has {
                "Your picture - drag to move, scroll to zoom"
            } else {
                "Your picture"
            },
            fb(14.0),
            INK,
        );
        let dragged = self.canvas(ui, ctx, &lay, now, acts);
        self.zoom_row(ui, &lay, now);
        self.previews(ui, ctx, &lay, dragged);
    }

    /// "Set 3 · sticker 2", Undo / Redo / Use the game's sticker, notes, then Open picture and the framing buttons
    fn tool_rows(&mut self, ui: &mut egui::Ui, now: f64, acts: &mut Vec<Act>) {
        let (fi, ci) = self.sel;
        let k = (fi, ci);
        let has = self.edits.contains_key(&k);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(Self::cell_name(fi, ci)).font(fb(20.0)).color(INK));
            ui.add_space(12.0);
            if btn(ui, "Undo", false, false, !self.undo.is_empty())
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                acts.push(Act::Undo);
            }
            if btn(ui, "Redo", false, false, !self.redo.is_empty())
                .on_hover_text("Ctrl+Y")
                .clicked()
            {
                acts.push(Act::Redo);
            }
            if has {
                ui.add_space(8.0);
                if btn(ui, "Use the game's sticker", false, false, true)
                    .on_hover_text("Take your picture off this sticker")
                    .clicked()
                {
                    acts.push(Act::Revert(k));
                }
            }
        });
        if let (false, Some(m)) = (has, self.missing.get(&k)) {
            ui.label(egui::RichText::new(format!("Your picture \"{}\" for this sticker is missing (work\\{}). It stays in your saved work: put the file back and restart the app, or open a new picture.",
                m.pic_name, m.pic_file.replace('/', "\\"))).font(f(13.0)).color(ORANGE));
        }
        if fi >= 27 {
            ui.label(
                egui::RichText::new("This set is blank in the game files, so it may not show up in the game.")
                    .font(f(13.0))
                    .color(SUB),
            );
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            if btn(
                ui,
                if has { "Change picture..." } else { "Open picture..." },
                true,
                false,
                true,
            )
            .clicked()
            {
                acts.push(Act::Open(None));
            }
            if has {
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Framing").font(fb(14.0)).color(SUB));
                let fit = self.edits[&k].fit;
                let a = btn(ui, "Fill the sticker", false, !fit, true)
                    .on_hover_text("Crop the picture so it covers the whole sticker");
                let b = btn(ui, "Show whole picture", false, fit, true)
                    .on_hover_text("Shrink the picture so all of it fits; the rest stays see-through");
                let c = btn(ui, "Centre again", false, false, true).on_hover_text("Back to 100% zoom, picture centred");
                let turn =
                    btn(ui, "Turn", false, false, true).on_hover_text("Turn the picture a quarter turn to the right");
                let mirror = btn(ui, "Mirror", false, false, true).on_hover_text("Flip the picture left to right");
                if turn.clicked() || mirror.clicked() {
                    self.checkpoint("", now);
                    let e = self.edits.get_mut(&k).unwrap();
                    if turn.clicked() {
                        e.rotate();
                    } else {
                        e.mirror();
                    }
                    self.save_due = true;
                }
                if (a.clicked() && fit) || (b.clicked() && !fit) {
                    self.checkpoint("", now);
                    self.edits.get_mut(&k).unwrap().set_fit(b.clicked());
                    self.save_due = true;
                }
                if c.clicked() {
                    self.checkpoint("", now);
                    self.edits.get_mut(&k).unwrap().reset_view();
                    self.save_due = true;
                }
            }
        });
    }

    /// the framing canvas; returns whether the picture is being dragged
    fn canvas(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        lay: &EditorLayout,
        now: f64,
        acts: &mut Vec<Act>,
    ) -> bool {
        let (fi, ci) = self.sel;
        let k = (fi, ci);
        let has = self.edits.contains_key(&k);
        let (canvas, er, sc) = (lay.canvas, lay.frame, lay.sc);
        let p = ui.painter().clone();
        let resp = ui.interact(canvas, egui::Id::new("editor"), Sense::click_and_drag());
        let cp = p.with_clip_rect(canvas);
        if has {
            if resp.drag_started() {
                self.checkpoint("", now);
            }
            if resp.dragged() {
                let d = resp.drag_delta() / sc;
                if let Some(e) = self.edits.get_mut(&k) {
                    e.pan(d.x, d.y);
                }
            }
            if resp.drag_stopped() {
                self.save_due = true;
            }
            if resp.hovered() {
                let s = ui.input(|i| i.smooth_scroll_delta.y);
                if s != 0.0 {
                    ctx.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO); // the wheel zooms here, it does not scroll the page
                    if let Some(pp) = resp.hover_pos() {
                        self.checkpoint(&format!("wheel{:?}", k), now);
                        let q = (pp - er.min) / sc;
                        if let Some(e) = self.edits.get_mut(&k) {
                            e.zoom_at((s / 300.0).exp(), q.x, q.y);
                        }
                        self.save_due = true;
                    }
                }
                ctx.set_cursor_icon(if resp.dragged() {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
            // around the frame: the whole picture, faded, on dark
            cp.rect_filled(canvas, Rounding::same(6.0), SLATE);
            if let Some(t) = self.picture_tex(ctx, k) {
                let e = &self.edits[&k];
                let (ox, oy, s) = e.placement();
                let pr = Rect::from_min_size(
                    er.min + vec2(ox, oy) * sc,
                    vec2(e.src_w as f32, e.src_h as f32) * s * sc,
                );
                cp.image(
                    t.id(),
                    pr,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::from_white_alpha(105),
                );
            }
            let pc = p.clone();
            self.draw_checker(&pc, ctx, er);
            if let Some((t, _)) = self.textures_for(ctx, k, false) {
                p.image(
                    t.id(),
                    er,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            p.rect_stroke(er.expand(1.0), Rounding::ZERO, Stroke::new(2.0_f32, Color32::WHITE));
            p.text(
                pos2(canvas.right() - 8.0, canvas.bottom() - 6.0),
                Align2::RIGHT_BOTTOM,
                "faded = cut off",
                f(11.5),
                Color32::from_gray(200),
            );
        } else {
            cp.rect_filled(canvas, Rounding::same(6.0), Color32::from_rgb(0xEE, 0xF3, 0xF7));
            p.image(self.game_tex[fi].id(), er, Self::game_uv(ci), Color32::WHITE);
            p.rect_filled(er, Rounding::ZERO, Color32::from_rgba_unmultiplied(255, 255, 255, 185));
            p.rect_stroke(er, Rounding::ZERO, Stroke::new(1.5_f32, SKY_LIGHT));
            p.text(
                er.center(),
                Align2::CENTER_CENTER,
                "Drop a picture here\n(or Open picture..., or Ctrl+V)",
                fb(18.0),
                SKY_DEEP,
            );
            if resp.clicked() {
                acts.push(Act::Open(None));
            }
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        resp.dragged()
    }

    /// zoom slider under the canvas, with the picture's name and size and a key reminder
    fn zoom_row(&mut self, ui: &mut egui::Ui, lay: &EditorLayout, now: f64) {
        let k = self.sel;
        let Some(z0) = self.edits.get(&k).map(|e| e.zoom) else {
            return;
        };
        let (canvas, zoom_y) = (lay.canvas, lay.zoom_y);
        let zr = Rect::from_min_size(pos2(canvas.left(), zoom_y), vec2(canvas.width(), ZOOM_ROW_H));
        let mut z = z0.ln();
        let mut changed = false;
        let mut started = false;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(zr), |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Zoom").font(f(13.5)).color(SUB));
                let s = ui.add(egui::Slider::new(&mut z, (0.2f32).ln()..=(8.0f32).ln()).show_value(false));
                changed = s.changed();
                started = s.drag_started() || (s.clicked() && changed);
                ui.label(
                    egui::RichText::new(format!("{:.0}%", z0 * 100.0))
                        .font(f(13.5))
                        .color(SUB),
                );
            });
        });
        if started {
            self.checkpoint("", now);
        }
        if changed {
            if !started {
                self.checkpoint(&format!("slider{:?}", k), now);
            }
            self.edits.get_mut(&k).unwrap().set_zoom(z.exp());
            self.save_due = true;
        }
        let e = &self.edits[&k];
        let p = ui.painter();
        p.text(
            pos2(canvas.left(), zoom_y + 30.0),
            Align2::LEFT_TOP,
            format!("Picture: {}  ({} x {} px)", e.pic_name, e.src_w, e.src_h),
            f(12.5),
            SUB,
        );
        p.text(
            pos2(canvas.left(), zoom_y + 48.0),
            Align2::LEFT_TOP,
            "Arrow keys move 1 px (Shift = 5) · + / - zoom · Ctrl+Z undo",
            f(12.0),
            SUB,
        );
    }
}
