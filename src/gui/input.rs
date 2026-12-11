//! Keyboard (undo / redo, paste, arrow keys, + / -) and pictures dropped on the window.
use super::style::*;
use super::{win, App};
use crate::tex;
use eframe::egui::{self, Align2, Color32, Key, Rounding};
use std::path::PathBuf;

const VK_CONTROL: i32 = 0x11;
const VK_V: i32 = 0x56;

impl App {
    pub(super) fn keys(&mut self, ctx: &egui::Context, now: f64) {
        // Ctrl+V: Windows does not pass it on as a key when the clipboard holds no text, so the key state is read directly
        let paste = win::key_down(VK_CONTROL) && win::key_down(VK_V);
        let new_paste = paste && !self.paste_down;
        self.paste_down = paste;
        // typing in the mod name, the help window or a right-click menu: the keys belong to them
        if ctx.wants_keyboard_input() || self.show_help || ctx.memory(|m| m.any_popup_open()) {
            return;
        }
        if new_paste && ctx.input(|i| i.focused) {
            self.paste(now);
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
        if ctx.memory(|m| m.focused().is_none()) {
            self.key_focus = None;
        }
        let k = self.sel;
        // after Tab the arrow keys move between stickers and buttons (Esc goes back to moving the picture)
        if !self.edits.contains_key(&k) || ctx.memory(|m| m.focused().is_some()) {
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
            // Ctrl + / - is left alone (it is the zoom of the whole window)
            if !i.modifiers.command {
                if i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals) {
                    zk *= 1.1;
                }
                if i.key_pressed(Key::Minus) {
                    zk /= 1.1;
                }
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
