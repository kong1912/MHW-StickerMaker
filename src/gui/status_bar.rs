//! The bottom bar: mod name, "Make mod zip", "Show zip", "Open output folder", and the status line.
use super::style::{layout::*, *};
use super::{win, App};
use crate::edit::clean_name;
use eframe::egui;

impl App {
    pub(super) fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("bottom")
            .exact_height(BOTTOM_BAR_H)
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(BOTTOM_PAD_X, BOTTOM_PAD_Y)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Mod name").font(fb(14.0)).color(INK));
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut self.mod_name)
                            .desired_width(MOD_NAME_W)
                            .font(f(14.0))
                            .hint_text("My Chat Stickers"),
                    );
                    if te.changed() {
                        self.save_due = true;
                    }
                    let n = self.edits.len();
                    if btn(ui, "  Make mod zip  ", true, false, n > 0).clicked() {
                        self.make_zip();
                    }
                    let zip_ok = self.last_zip.as_ref().is_some_and(|z| z.exists());
                    if btn(ui, "Show zip", false, false, zip_ok)
                        .on_hover_text("Open the out folder with the new zip picked")
                        .clicked()
                    {
                        if let Some(z) = &self.last_zip {
                            win::show_in_explorer(z);
                        }
                    }
                    if btn(ui, "Open output folder", false, false, true).clicked() {
                        let _ = std::fs::create_dir_all(self.root.join("out"));
                        win::shell_open(&self.root.join("out"));
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} changed  →  out\\{}.zip",
                            plural(n, "sticker", "stickers"),
                            clean_name(&self.mod_name)
                        ))
                        .font(f(13.0))
                        .color(if n > 0 { GREEN_TEXT } else { SUB }),
                    );
                });
                let (t, err) = self.status_line();
                ui.horizontal(|ui| {
                    if err && self.loading.is_none() {
                        // problems stay until read: a small button puts them away
                        let x = egui::Button::new(egui::RichText::new("OK").font(fb(12.0)).color(RED))
                            .fill(egui::Color32::WHITE)
                            .stroke(egui::Stroke::new(1.0_f32, RED))
                            .rounding(egui::Rounding::same(5.0))
                            .min_size(egui::vec2(30.0, 20.0));
                        if ui.add(x).on_hover_text("Hide this message").clicked() {
                            self.status = (String::new(), false);
                        }
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(t)
                                .font(if err { fb(13.0) } else { f(13.0) })
                                .color(if err { RED } else { SUB }),
                        )
                        .truncate(),
                    );
                });
            });
    }

    /// plain messages ("Undone.", "3 pictures added.") go away after a while; problems stay until "OK" is pressed
    pub(super) fn age_status(&mut self, ctx: &egui::Context, now: f64) {
        const SHOW_FOR: f64 = 12.0;
        if self.status.0 != self.status_since.0 {
            self.status_since = (self.status.0.clone(), now);
        }
        if self.status.1 || self.status.0.is_empty() || self.shot.is_some() {
            return;
        }
        let left = SHOW_FOR - (now - self.status_since.1);
        if left <= 0.0 {
            self.status = (String::new(), false);
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    }

    /// the text under the buttons: progress while pictures open, else the last message, else a hint
    fn status_line(&self) -> (String, bool) {
        let (t, err) = match &self.loading {
            Some(l) => {
                let n = (l.done.load(std::sync::atomic::Ordering::Relaxed) + 1)
                    .min(l.total)
                    .max(1);
                (
                    format!(
                        "Opening {} {}/{}...",
                        if l.total == 1 { "picture" } else { "pictures" },
                        n,
                        l.total.max(1)
                    ),
                    false,
                )
            }
            None => self.status.clone(),
        };
        if t.is_empty() {
            (
                "The zip goes into the app's \"out\" folder. Nothing is copied into the game or your mod manager."
                    .to_string(),
                err,
            )
        } else {
            (t, err)
        }
    }
}
