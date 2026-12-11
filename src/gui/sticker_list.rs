//! The list on the left: 30 sets x 5 thumbnails, with changed / missing marks, tooltips and the right-click menu.
use super::style::{layout::*, *};
use super::{Act, App};
use crate::tex;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Rounding, Sense, Stroke};

impl App {
    pub(super) fn sticker_list(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        // thumbnails shrink on narrow windows so the editor keeps its room
        let win_w = ctx.screen_rect().width();
        let side_w = (win_w - EDITOR_MIN_W).clamp(LIST_MIN_W, LIST_MAX_W);
        let tw = ((side_w - 2.0 * LIST_PAD_X - SET_LABEL_W - 4.0 * ITEM_GAP - SCROLLBAR_W) / 5.0)
            .clamp(THUMB_MIN_W, THUMB_MAX_W);
        egui::SidePanel::left("sets")
            .exact_width(side_w)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(LIST_PAD_X, LIST_PAD_Y)),
            )
            .show(ctx, |ui| {
                if self.game.len() < 30 {
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let th = tw * tex::CH as f32 / tex::CW as f32;
                    for fi in 0..30 {
                        ui.horizontal(|ui| {
                            self.set_label(ui, fi, th);
                            for ci in 0..tex::CELLS {
                                self.thumbnail(ui, ctx, (fi, ci), vec2(tw, th), acts);
                            }
                        });
                        ui.add_space(2.0);
                    }
                });
            });
    }

    /// "Set 12" and, under it, "blank" or "2 changed"
    fn set_label(&self, ui: &mut egui::Ui, fi: usize, th: f32) {
        let (lr, _) = ui.allocate_exact_size(vec2(SET_LABEL_W, th), Sense::hover());
        let nset = (0..tex::CELLS).filter(|c| self.edits.contains_key(&(fi, *c))).count();
        ui.painter().text(
            pos2(lr.left() + 2.0, lr.center().y - 7.0),
            Align2::LEFT_CENTER,
            format!("Set {}", fi + 1),
            fb(14.0),
            if nset > 0 { SKY_DEEP } else { INK },
        );
        if fi >= 27 {
            ui.painter().text(
                pos2(lr.left() + 2.0, lr.center().y + 10.0),
                Align2::LEFT_CENTER,
                "blank",
                f(12.0),
                SUB,
            );
        } else if nset > 0 {
            ui.painter().text(
                pos2(lr.left() + 2.0, lr.center().y + 10.0),
                Align2::LEFT_CENTER,
                format!("{} changed", nset),
                f(12.0),
                GREEN_TEXT,
            );
        }
    }

    /// one sticker: picture, picked / hover frame, green dot (changed) or orange "!" (picture missing)
    fn thumbnail(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        (fi, ci): (usize, usize),
        size: egui::Vec2,
        acts: &mut Vec<Act>,
    ) {
        let (r, resp) = ui.allocate_exact_size(size, Sense::click());
        let p = ui.painter().clone();
        self.draw_checker(&p, ctx, r);
        let edited = self.edits.contains_key(&(fi, ci));
        if edited {
            if let Some((t, _)) = self.textures_for(ctx, (fi, ci), false) {
                p.image(
                    t.id(),
                    r,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        } else {
            p.image(self.game_tex[fi].id(), r, Self::game_uv(ci), Color32::WHITE);
        }
        let selected = self.sel == (fi, ci);
        // keyboard: Tab into the list, arrow keys move between stickers and pick them
        // (egui's gained_focus() misses arrow-key moves, so the focused sticker is remembered here)
        if resp.has_focus() && self.key_focus != Some((fi, ci)) {
            self.key_focus = Some((fi, ci));
            self.sel = (fi, ci);
            ui.scroll_to_rect(r, None);
        }
        if resp.has_focus() {
            p.rect_stroke(r.expand(5.0), Rounding::same(6.0), Stroke::new(2.0_f32, INK));
        }
        if selected {
            p.rect_stroke(r.expand(2.0), Rounding::same(4.0), Stroke::new(3.0_f32, SKY_DEEP));
        } else if resp.hovered() {
            p.rect_stroke(r.expand(1.0), Rounding::same(3.0), Stroke::new(2.0_f32, SKY_LIGHT));
        }
        if edited {
            let c = pos2(r.right() - 9.0, r.top() + 9.0);
            // a tick inside the dot, so "changed" does not rest on colour alone
            p.circle_filled(c, 7.5, GREEN);
            p.circle_stroke(c, 7.5, Stroke::new(1.5_f32, Color32::WHITE));
            let tick = Stroke::new(1.8_f32, Color32::WHITE);
            p.line_segment([c + egui::vec2(-3.5, 0.2), c + egui::vec2(-1.0, 2.8)], tick);
            p.line_segment([c + egui::vec2(-1.0, 2.8), c + egui::vec2(3.6, -2.6)], tick);
        } else if self.missing.contains_key(&(fi, ci)) {
            let c = pos2(r.right() - 9.0, r.top() + 9.0);
            p.circle_filled(c, 8.0, ORANGE);
            p.circle_stroke(c, 8.0, Stroke::new(1.5_f32, Color32::WHITE));
            p.text(c, Align2::CENTER_CENTER, "!", fb(13.0), Color32::WHITE);
        }
        if self.scroll_sel > 0 && selected {
            ui.scroll_to_rect(r, Some(egui::Align::Center));
        }
        if resp.clicked() {
            self.sel = (fi, ci);
        }
        if resp.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let missing = self.missing.get(&(fi, ci));
        let tip = match (self.edits.get(&(fi, ci)), missing) {
            (Some(e), _) => format!(
                "{}\nyour picture: {}\nright-click for more",
                Self::cell_name(fi, ci),
                e.pic_name
            ),
            (None, Some(m)) => format!(
                "{}\nyour picture {} is missing (work\\{})\nright-click for more",
                Self::cell_name(fi, ci),
                m.pic_name,
                m.pic_file.replace('/', "\\")
            ),
            _ => format!("{}\ngame's sticker\nright-click for more", Self::cell_name(fi, ci)),
        };
        let has_missing = missing.is_some();
        resp.context_menu(|ui| {
            if ui.button("Open picture for this sticker...").clicked() {
                acts.push(Act::Open(Some((fi, ci))));
                ui.close_menu();
            }
            if ui.button("Paste picture (Ctrl+V)").clicked() {
                acts.push(Act::Paste(Some((fi, ci))));
                ui.close_menu();
            }
            if edited && ui.button("Use the game's sticker").clicked() {
                acts.push(Act::Revert((fi, ci)));
                ui.close_menu();
            }
            if !edited && has_missing && ui.button("Forget the missing picture").clicked() {
                acts.push(Act::Revert((fi, ci)));
                ui.close_menu();
            }
        });
        resp.on_hover_text(tip);
    }
}
