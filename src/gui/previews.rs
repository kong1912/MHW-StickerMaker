//! The right side, previews: before (game) / after (as the game will show it, BC7-compressed) at 2x,
//! and the real-size row (120 x 86) on dark and light.
use super::editor_canvas::EditorLayout;
use super::style::{layout::*, *};
use super::App;
use crate::tex;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Rounding};

impl App {
    pub(super) fn previews(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, lay: &EditorLayout, dragged: bool) {
        let (fi, ci) = self.sel;
        let k = (fi, ci);
        let has = self.edits.contains_key(&k);
        let (cw, chh) = (tex::CW as f32, tex::CH as f32);
        let p = ui.painter().clone();
        p.text(pos2(lay.col, lay.o.y), Align2::LEFT_TOP, "Before (game)", fb(14.0), INK);
        p.text(
            pos2(lay.col, lay.before.bottom() + 12.0),
            Align2::LEFT_TOP,
            "After (as the game will show it)",
            fb(14.0),
            INK,
        );
        // the compressed look is made only when the mouse is let go (it takes a moment)
        let comp = if has && !dragged && !ctx.input(|i| i.pointer.any_down()) {
            self.textures_for(ctx, k, true).and_then(|x| x.1)
        } else {
            None
        };
        let raw = self.textures_for(ctx, k, false).map(|x| x.0);
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let mine = comp.as_ref().or(raw.as_ref()).map(|t| t.id());
        let game_id = self.game_tex[fi].id();
        let draw = |r: Rect, bg: Color32, ours: bool| {
            p.rect_filled(r.expand(4.0), Rounding::same(4.0), bg);
            match (ours, mine) {
                (true, Some(id)) => p.image(id, r, full, Color32::WHITE),
                _ => p.image(game_id, r, Self::game_uv(ci), Color32::WHITE),
            }
        };
        draw(lay.before, PREVIEW_DARK, false);
        draw(lay.after, PREVIEW_DARK, true);
        p.text(
            pos2(lay.o.x, lay.real_y - 26.0),
            Align2::LEFT_TOP,
            "Real size (120 x 86, as in the game)",
            fb(14.0),
            INK,
        );
        let mut x = lay.o.x;
        for (bg, ours, lbl) in [
            (PREVIEW_DARK, false, "game"),
            (PREVIEW_DARK, true, "yours"),
            (PREVIEW_LIGHT, true, "yours on light"),
        ] {
            let r = Rect::from_min_size(pos2(x + 4.0, lay.real_y), vec2(cw, chh));
            draw(r, bg, ours);
            p.text(pos2(r.left(), r.bottom() + 8.0), Align2::LEFT_TOP, lbl, f(12.0), SUB);
            x += cw + REAL_GAP;
        }
    }
}
