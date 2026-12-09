//! Keyboard (undo / redo, arrow keys, + / -) and pictures dropped on the window.
use super::style::*;
use super::App;
use crate::tex;
use eframe::egui::{self, Align2, Color32, Key, Rounding};
use std::path::PathBuf;

impl App {
    pub(super) fn keys(&mut self, ctx: &egui::Context, now: f64) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (undo, redo) = ctx.input_mut(|i| {
            let r = i.consume_key(egui::Modifiers::COMMAND, Key::Y)
                || i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z);
            (i.consume_key(egui::Modifiers::COMMAND, Key::Z), r)
        });
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        let k = self.sel;
        if !self.edits.contains_key(&k) {
            return;
        }
        let (mut dx, mut dy, mut zk) = (0.0f32, 0.0f32, 1.0f32);
        ctx.input(|i| {
            let step = if i.modifiers.shift { 5.0 } else { 1.0 };
            if i.key_pressed(Key::ArrowLeft) {
                dx -= step;
            }
            if i.key_pressed(Key::ArrowRight) {
                dx += step;
            }
            if i.key_pressed(Key::ArrowUp) {
                dy -= step;
            }
            if i.key_pressed(Key::ArrowDown) {
                dy += step;
            }
            if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                zk *= 1.1;
            }
            if i.key_pressed(Key::Minus) {
                zk /= 1.1;
            }
        });
        if dx != 0.0 || dy != 0.0 || zk != 1.0 {
            self.checkpoint(&format!("key{:?}", k), now);
            let e = self.edits.get_mut(&k).unwrap();
            if dx != 0.0 || dy != 0.0 {
                e.pan(dx, dy);
            }
            if zk != 1.0 {
                e.zoom_at(zk, tex::CW as f32 / 2.0, tex::CH as f32 / 2.0);
            }
            self.save_due = true;
        }
    }

    /// files dropped on the window go on the picked sticker and the ones after it
    pub(super) fn take_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            self.put_pictures(dropped);
        }
    }

    /// blue cover while files are dragged over the window
    pub(super) fn drop_overlay(&self, ctx: &egui::Context) {
        let r = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
        p.rect_filled(r, Rounding::ZERO, Color32::from_rgba_unmultiplied(11, 110, 168, 170));
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            format!(
                "Drop to put the picture on {}\n(more pictures go on the next stickers)",
                Self::cell_name(self.sel.0, self.sel.1)
            ),
            fb(24.0),
            Color32::WHITE,
        );
    }
}
