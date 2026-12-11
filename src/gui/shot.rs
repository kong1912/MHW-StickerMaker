//! Review pictures (`--shot`): set up a state from the command line, wait a few frames, save the window as a PNG, close.
use super::App;
use eframe::egui::{self, Key};
use std::path::PathBuf;

pub fn set_shot_selection(app: &mut App, f: usize, c: usize) {
    app.sel = (f, c);
}
/// `--keys ArrowRight,shift+ArrowDown,ctrl+Z`: pressed one per frame before the picture is taken
pub fn set_shot_keys(app: &mut App, list: &str) {
    for k in list.split(',') {
        let mut m = egui::Modifiers::NONE;
        let mut name = k.trim();
        if let Some(r) = name.strip_prefix("ctrl+") {
            m = egui::Modifiers::COMMAND;
            name = r;
        }
        if let Some(r) = name.strip_prefix("shift+") {
            m = m | egui::Modifiers::SHIFT;
            name = r;
        }
        if let Some(key) = Key::from_name(name) {
            app.shot_keys.push((key, m));
        }
    }
}
pub fn set_shot_help(app: &mut App) {
    app.show_help = true;
}
/// `--do paste,turn,mirror`: buttons pressed in this order (on the picked sticker) before the picture is taken
pub fn set_shot_do(app: &mut App, list: &str) {
    app.shot_do = list.split(',').map(|s| s.trim().to_string()).collect();
}
/// `--drop "a.png|b.jpg"`: as if these files were dropped on the window
pub fn set_shot_drop(app: &mut App, files: &str) {
    app.shot_drop = files.split('|').map(PathBuf::from).collect();
}

impl App {
    /// press the `--keys` keys, one per frame, from frame 6 on
    pub(super) fn shot_press_keys(&mut self, raw: &mut egui::RawInput) {
        let Some((_, frames, _)) = &self.shot else { return };
        // the review window opens off-screen and inactive; keyboard focus only shows in a focused window
        raw.focused = true;
        let i = *frames as usize;
        if i >= 6 && i - 6 < self.shot_keys.len() {
            let (key, modifiers) = self.shot_keys[i - 6];
            raw.modifiers = modifiers;
            raw.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            });
        }
    }

    /// wait, optionally drop pictures or make the zip, save the window picture, close
    pub(super) fn shot_step(&mut self, ctx: &egui::Context) {
        if let Some((file, frames, asked)) = self.shot.clone() {
            if frames == 3 && !self.shot_drop.is_empty() {
                let d = std::mem::take(&mut self.shot_drop);
                self.put_pictures(d);
            }
            if frames == 4 {
                for a in std::mem::take(&mut self.shot_do) {
                    if a == "paste" {
                        self.paste(0.0);
                    } else if let Some(e) = self.edits.get_mut(&self.sel) {
                        match a.as_str() {
                            "turn" => e.rotate(),
                            "mirror" => e.mirror(),
                            _ => continue,
                        }
                        self.save_due = true;
                    }
                }
            }
            if self.shot_zip && frames == 5 {
                self.make_zip();
            }
            if !asked && frames > 15 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                self.shot = Some((file.clone(), frames + 1, true));
            } else {
                self.shot = Some((file.clone(), frames + 1, asked));
            }
            for e in ctx.input(|i| i.raw.events.clone()) {
                if let egui::Event::Screenshot { image, .. } = e {
                    if let Some(im) =
                        image::RgbaImage::from_raw(image.size[0] as u32, image.size[1] as u32, image.as_raw().to_vec())
                    {
                        let _ = im.save(&file);
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            ctx.request_repaint();
        }
    }
}
