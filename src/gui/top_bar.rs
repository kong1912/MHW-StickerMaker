//! The blue title bar with the four steps and "How to install", and the help window it opens.
use super::style::{layout::*, *};
use super::App;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Rounding, Stroke};

impl App {
    pub(super) fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top").exact_height(TOP_BAR_H).frame(egui::Frame::none().fill(HEADER)).show(ctx, |ui| {
            let r = ui.max_rect();
            let p = ui.painter();
            p.text(pos2(r.left() + 22.0, r.top() + 20.0), Align2::LEFT_CENTER, "MHW Chat Sticker Maker", fb(22.0), Color32::WHITE);
            p.text(pos2(r.left() + 22.0, r.top() + 46.0), Align2::LEFT_CENTER,
                "1. Pick a sticker on the left   2. Drop or paste (Ctrl+V) a picture   3. Drag / scroll to frame it   4. Make mod zip", f(13.5), Color32::from_rgb(0xEA, 0xF7, 0xFF));
            let top = (TOP_BAR_H - HELP_BTN_H) / 2.0; // button centred in the bar
            let hr = Rect::from_min_size(pos2(r.right() - HELP_BTN_RIGHT, r.top() + top), vec2(HELP_BTN_W, HELP_BTN_H));
            let b = egui::Button::new(egui::RichText::new("How to install").font(fb(14.0)).color(SKY_DEEP)).fill(Color32::WHITE).rounding(Rounding::same(8.0)).stroke(Stroke::NONE);
            let resp = ui.put(hr, b);
            if resp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
            focus_ring(ui, &resp, Color32::WHITE);
            if resp.clicked() { self.show_help = !self.show_help; }
        });
    }

    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_help;
        egui::Window::new(egui::RichText::new("How to use your sticker mod").font(fb(17.0)).color(INK)).open(&mut open).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).default_width(560.0).show(ctx, |ui| {
            ui.set_max_width(560.0);
            let h = |ui: &mut egui::Ui, t: &str| { ui.add_space(6.0); ui.label(egui::RichText::new(t).font(fb(15.0)).color(SKY_DEEP)); };
            let t = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).font(f(14.0)).color(INK)); };
            h(ui, "1. Make the zip");
            t(ui, "Put pictures on the stickers you want, type a mod name, press \"Make mod zip\". The zip appears in the app's \"out\" folder (\"Show zip\" opens it).");
            h(ui, "2a. Install with a mod manager (easiest)");
            t(ui, "In your mod manager, add the zip like any other Monster Hunter World mod and turn it on.");
            h(ui, "2b. Or install by hand");
            t(ui, "Open the zip and copy its \"nativePC\" folder into the game folder (the folder with MonsterHunterWorld.exe). If Windows asks, choose to merge the folders.");
            h(ui, "3. In the game");
            t(ui, "Open the chat and the sticker list: your pictures replace the game's stickers you changed. Only your own game shows them - other players see the game's normal stickers.");
            h(ui, "Take it off again");
            t(ui, "Turn the mod off in the mod manager, or delete the chat_stamp..._ID.tex files from nativePC\\ui\\chat\\tex\\stamp in the game folder.");
            h(ui, "Tips");
            t(ui, "Stickers are only 120 x 86 pixels in the game: big faces and bold shapes work best. Ctrl+V pastes a copied picture. Arrow keys move the picture by one pixel (Shift = 5), + and - zoom, Ctrl+Z undoes. Tab then arrow keys pick stickers without the mouse (Esc to stop).");
            ui.add_space(6.0);
        });
        self.show_help = open;
    }
}
