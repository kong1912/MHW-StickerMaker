//! The window: 30 sticker sets x 5 stickers on the left, the editor for the picked sticker on the right, "Make mod zip" at the bottom.
//!
//! This file holds the app state and what it does (saved work, undo, opening pictures, making the zip) and runs one frame.
//! Each part of the window is drawn by its own file:
//! `top_bar` (title + help window), `sticker_list`, `editor_canvas`, `previews`, `status_bar`;
//! `input` handles keys and dropped files, `textures` the GPU pictures, `shot` the review-picture mode,
//! `style` colours, fonts and layout sizes, `win` the Windows dialogs.
use crate::{edit::*, tex};
use eframe::egui::{self, Color32, Key, TextureHandle, TextureOptions};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

mod editor_canvas;
mod input;
mod previews;
mod shot;
mod status_bar;
mod sticker_list;
mod style;
mod textures;
mod top_bar;
mod win;

pub use shot::{set_shot_do, set_shot_drop, set_shot_help, set_shot_keys, set_shot_selection};
use style::*;

/// how many changes Undo can take back (each step shares its pictures with the others, so steps are small)
const UNDO_STEPS: usize = 60;

/// things a click asks for, done after the frame is drawn
enum Act {
    Open(Option<(usize, usize)>),
    Paste(Option<(usize, usize)>),
    Revert((usize, usize)),
    Undo,
    Redo,
}

/// a picture file and how opening it went (None = not opened: no stickers left after Set 30)
type Opened = (PathBuf, Option<Result<Edit, String>>);

/// pictures being opened on a worker thread (big photos take a while; the window stays usable)
struct Loading {
    rx: std::sync::mpsc::Receiver<Vec<Opened>>,
    done: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    total: usize,
    start: (usize, usize),
}

/// one undo step: the stickers made, and the ones whose picture is missing (they must come back together)
type Snap = (BTreeMap<(usize, usize), Edit>, BTreeMap<(usize, usize), Missing>);

pub struct App {
    root: PathBuf,
    game: Vec<tex::Tex>,
    game_tex: Vec<TextureHandle>, // one texture per file (128 x 512)
    edits: BTreeMap<(usize, usize), Edit>,
    edit_tex: BTreeMap<(usize, usize), (u64, TextureHandle, Option<TextureHandle>)>, // version, raw result, compressed result
    pic_tex: HashMap<String, TextureHandle>, // whole picture, for the faded view around the frame
    sel: (usize, usize),
    mod_name: String,
    status: (String, bool),            // text, is error
    status_since: (String, f64),       // the status text and when it first showed: plain messages go away after a while
    paste_down: bool,                  // Ctrl+V held last frame (a paste happens once per press)
    key_focus: Option<(usize, usize)>, // sticker that has the keyboard focus (Tab, arrow keys)
    last_zip: Option<PathBuf>,
    save_due: bool,
    last_save: f64,
    undo: std::collections::VecDeque<Snap>, // oldest first, at most UNDO_STEPS
    redo: Vec<Snap>,
    last_ck: Option<(String, f64)>,
    show_help: bool,
    checker: Option<TextureHandle>,
    shot: Option<(PathBuf, u32, bool)>,
    shot_zip: bool,
    scroll_sel: u32,
    shot_keys: Vec<(Key, egui::Modifiers)>,
    shot_drop: Vec<PathBuf>,
    shot_do: Vec<String>,
    missing: BTreeMap<(usize, usize), Missing>, // saved stickers whose picture is gone: kept and saved back
    loading: Option<Loading>,
    work_lock: Option<WorkLock>, // None = the work folder could not be taken (see lock_err)
    lock_err: Option<String>,    // None = another copy of the app has it open, else why it could not be used
}

impl App {
    pub fn new(cc: &eframe::CreationContext, root: PathBuf, shot: Option<PathBuf>, shot_zip: bool) -> App {
        App::with_ctx(&cc.egui_ctx, root, shot, shot_zip)
    }

    fn with_ctx(ctx: &egui::Context, root: PathBuf, shot: Option<PathBuf>, shot_zip: bool) -> App {
        style::apply(ctx);
        let (game, _) = tex::load_vanilla(&root);
        let game_tex = game
            .iter()
            .enumerate()
            .map(|(i, t)| {
                ctx.load_texture(
                    format!("game{}", i),
                    egui::ColorImage::from_rgba_unmultiplied([tex::TW, tex::TH], &t.rgba),
                    TextureOptions::LINEAR,
                )
            })
            .collect();
        let mut app = App {
            root,
            game,
            game_tex,
            edits: BTreeMap::new(),
            edit_tex: BTreeMap::new(),
            pic_tex: HashMap::new(),
            sel: (0, 0),
            mod_name: "My Chat Stickers".into(),
            status: (String::new(), false),
            status_since: (String::new(), 0.0),
            paste_down: false,
            key_focus: None,
            last_zip: None,
            save_due: false,
            last_save: 0.0,
            undo: Default::default(),
            redo: vec![],
            last_ck: None,
            show_help: false,
            checker: None,
            shot: shot.map(|p| (p, 0, false)),
            shot_zip,
            scroll_sel: 3,
            shot_keys: vec![],
            shot_drop: vec![],
            shot_do: vec![],
            missing: BTreeMap::new(),
            loading: None,
            work_lock: None,
            lock_err: None,
        };
        app.open_work();
        app
    }

    /// take the work folder (only one copy of the app may use it) and load the saved work
    fn open_work(&mut self) {
        match lock_work(&self.root) {
            Ok(l) => {
                self.work_lock = Some(l);
                self.lock_err = None;
            }
            Err(e) => {
                // 32 / 33 = the lock file is held by another copy of the app; anything else is a folder problem
                let busy = e.contains("(os error 32)") || e.contains("(os error 33)");
                self.lock_err = (!busy).then(|| friendly_error(&e));
                return;
            }
        }
        clean_unused_pictures(&self.root);
        let st = load_state(&self.root);
        self.mod_name = st.mod_name;
        self.edits = st.edits.into_iter().collect();
        self.missing = st.missing;
        let mut msg = vec![];
        if let Some(b) = &st.bad_copy {
            msg.push(format!(
                "Your saved work could not be read, so the app started empty. The old file was kept as work\\{}.",
                b
            ));
        }
        if !self.missing.is_empty() {
            msg.push(format!("{} from last time could not be found in the work folder. They are kept (orange \"!\" on the sticker): put the files back and restart, or pick new pictures.",
                plural(self.missing.len(), "picture", "pictures")));
        }
        self.status = (msg.join(" "), !msg.is_empty());
    }

    fn save_work(&self) -> Result<(), String> {
        if self.work_lock.is_none() {
            return Ok(());
        }
        save_state(&self.root, &self.edits, &self.missing, &self.mod_name)
    }

    fn cell_name(f: usize, c: usize) -> String {
        format!("Set {} · sticker {}", f + 1, c + 1)
    }

    /// remember the stickers before a change, for Undo. Changes with the same `tag` within a second count as one step (scroll zoom, arrow keys).
    fn checkpoint(&mut self, tag: &str, now: f64) {
        if let Some((t, at)) = &self.last_ck {
            if !tag.is_empty() && t == tag && now - at < 1.0 {
                self.last_ck = Some((tag.into(), now));
                return;
            }
        }
        self.undo.push_back(self.snap());
        if self.undo.len() > UNDO_STEPS {
            self.undo.pop_front();
        }
        self.redo.clear();
        self.last_ck = Some((tag.into(), now));
    }
    fn snap(&self) -> Snap {
        (self.edits.clone(), self.missing.clone())
    }
    fn restore(&mut self, s: Snap) -> Snap {
        let now = self.snap();
        (self.edits, self.missing) = s;
        now
    }
    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop_back() {
            let cur = self.restore(prev);
            self.redo.push(cur);
            self.save_due = true;
            self.last_ck = None;
            self.status = ("Undone.".into(), false);
        }
    }
    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            let cur = self.restore(next);
            self.undo.push_back(cur);
            self.save_due = true;
            self.last_ck = None;
            self.status = ("Redone.".into(), false);
        }
    }

    /// open the pictures on a worker thread; `place_pictures` puts them on the stickers when all are read
    fn put_pictures(&mut self, paths: Vec<PathBuf>) {
        if self.loading.is_some() {
            self.status = (
                "Still opening the last pictures - try again when that is done.".into(),
                true,
            );
            return;
        }
        let free = (30 - self.sel.0) * tex::CELLS - self.sel.1;
        let total = paths.len();
        let (tx, rx) = std::sync::mpsc::channel();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (root, d2) = (self.root.clone(), done.clone());
        std::thread::spawn(move || {
            let (mut out, mut placed) = (vec![], 0);
            for p in paths {
                // a file that does not open takes no sticker; once the stickers up to Set 30 are used up, the rest
                // is not opened at all
                let r = if placed < free {
                    let r = Edit::import(&root, &p);
                    placed += r.is_ok() as usize;
                    Some(r)
                } else {
                    None
                };
                out.push((p, r));
                d2.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            let _ = tx.send(out);
        });
        self.loading = Some(Loading {
            rx,
            done,
            total,
            start: self.sel,
        });
    }

    fn poll_loading(&mut self, ctx: &egui::Context, now: f64) {
        let Some(l) = &self.loading else { return };
        match l.rx.try_recv() {
            Ok(res) => {
                let start = l.start;
                self.loading = None;
                self.place_pictures(start, res, now);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.loading = None;
                self.status = ("Opening the pictures failed unexpectedly.".into(), true);
            }
        }
    }

    fn place_pictures(&mut self, start: (usize, usize), res: Vec<Opened>, now: f64) {
        // first picture goes on the picked sticker, more pictures on the next stickers in order
        let (mut fi, mut ci) = start;
        let (mut n, mut replaced, mut skipped) = (0, 0, 0);
        let mut bad = vec![];
        let mut full = fi >= 30;
        for (p, r) in res {
            let Some(r) = r.filter(|_| !full) else {
                skipped += 1;
                continue;
            };
            match r {
                Ok(e) => {
                    // undo step only when something changes (a failed paste keeps Redo and the oldest Undo step)
                    if n == 0 {
                        self.checkpoint("", now);
                    }
                    self.missing.remove(&(fi, ci));
                    if self.edits.insert((fi, ci), e).is_some() {
                        replaced += 1;
                    }
                    n += 1;
                    ci += 1;
                    if ci == tex::CELLS {
                        ci = 0;
                        fi += 1;
                    }
                    if fi >= 30 {
                        full = true;
                    }
                }
                Err(er) => bad.push(format!(
                    "{}: {}",
                    p.file_name()
                        .map(|x| x.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    er
                )),
            }
        }
        if n > 0 {
            self.save_due = true;
        }
        let mut msg = if n == 0 && !bad.is_empty() {
            String::new()
        } else {
            format!("{} added.", plural(n, "picture", "pictures"))
        };
        if replaced > 0 {
            msg += &format!(
                " {} replaced a sticker you had made (Undo brings it back).",
                plural(replaced, "picture", "pictures")
            );
        }
        if skipped > 0 {
            msg += &format!(
                " {} left out: no stickers left after Set 30.",
                plural(skipped, "picture", "pictures")
            );
        }
        if !bad.is_empty() {
            msg += &format!(" Could not open {}", bad.join("; "));
        }
        let msg = msg.trim().to_string();
        self.status = (msg, !bad.is_empty() || skipped > 0);
    }

    /// Ctrl+V: files copied in Explorer, or a copied picture (browser, chat, screenshot), go on the picked sticker
    fn paste(&mut self, now: f64) {
        match win::read_clipboard() {
            win::Clip::Files(v) => self.put_pictures(v),
            win::Clip::Picture(d) => {
                if self.loading.is_some() {
                    self.status = ("Still opening the last pictures - try again when that is done.".into(), true);
                    return;
                }
                let r = Edit::import_pasted(&self.root, &d);
                self.place_pictures(self.sel, vec![(PathBuf::from("pasted picture"), Some(r))], now);
            }
            win::Clip::Nothing => {
                self.status = (
                    "The clipboard holds no picture. Copy a picture (or picture files in Explorer) first, then press Ctrl+V."
                        .into(),
                    true,
                )
            }
        }
    }

    fn make_zip(&mut self) {
        let name = clean_name(&self.mod_name);
        if self.edits.is_empty() {
            self.status = ("Put a picture on at least one sticker first.".into(), true);
            return;
        }
        match build_mod(&self.root, &self.game, &mut self.edits, &name) {
            Ok((zp, nfiles, replaced)) => {
                self.status = (
                    format!(
                        "Made \"{}\" ({}, {} changed){}. Install it with your mod manager - see \"How to install\".",
                        zp.file_name().unwrap_or_default().to_string_lossy(),
                        plural(nfiles, "sticker file", "sticker files"),
                        plural(self.edits.len(), "sticker", "stickers"),
                        if replaced {
                            ", replacing the older zip with that name"
                        } else {
                            ""
                        }
                    ),
                    false,
                );
                self.last_zip = Some(zp);
            }
            Err(e) => self.status = (format!("Could not make the zip: {}", friendly_error(&e)), true),
        }
    }

    /// do what the clicks of this frame asked for
    fn run_acts(&mut self, acts: Vec<Act>, now: f64) {
        for a in acts {
            match a {
                Act::Open(k) => {
                    if let Some(k) = k {
                        self.sel = k;
                    }
                    let ps = win::open_dialog();
                    if !ps.is_empty() {
                        self.put_pictures(ps);
                    }
                }
                Act::Paste(k) => {
                    if let Some(k) = k {
                        self.sel = k;
                    }
                    self.paste(now);
                }
                Act::Revert(k) if !self.edits.contains_key(&k) && self.missing.remove(&k).is_some() => {
                    self.save_due = true;
                    self.status = (
                        format!("{} no longer waits for its missing picture.", Self::cell_name(k.0, k.1)),
                        false,
                    );
                }
                Act::Revert(k) => {
                    if self.edits.contains_key(&k) {
                        self.checkpoint("", now);
                        self.edits.remove(&k);
                        self.save_due = true;
                        self.status = (
                            format!(
                                "{} is back to the game's own sticker (Undo brings your picture back).",
                                Self::cell_name(k.0, k.1)
                            ),
                            false,
                        );
                    }
                }
                Act::Undo => self.undo(),
                Act::Redo => self.redo(),
            }
        }
    }

    /// save half a second after the last change, but not while a mouse button is held (mid-drag)
    fn autosave(&mut self, ctx: &egui::Context, now: f64) {
        if self.save_due && !ctx.input(|i| i.pointer.any_down()) {
            if now - self.last_save >= 0.5 {
                self.save_due = false;
                self.last_save = now;
                if let Err(e) = self.save_work() {
                    self.status = (format!("Could not save your work: {}", friendly_error(&e)), true);
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
    }

    /// shown when another copy of the app already has this work folder open
    fn locked_screen(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_locked")
            .exact_height(style::layout::TOP_BAR_H)
            .frame(
                egui::Frame::none()
                    .fill(HEADER)
                    .inner_margin(egui::Margin::symmetric(22.0, 0.0)),
            )
            .show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("MHW Chat Sticker Maker")
                                .font(fb(22.0))
                                .color(Color32::WHITE),
                        );
                    });
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(PANEL)).show(ctx, |ui| {
            ui.add_space((ui.available_height() / 2.0 - 130.0).max(24.0));
            ui.vertical_centered(|ui| {
                egui::Frame::none()
                    .fill(Color32::WHITE)
                    .stroke(egui::Stroke::new(1.0_f32, BUTTON_OFF))
                    .rounding(egui::Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(28.0))
                    .show(ui, |ui| {
                        ui.set_width(560.0f32.min(ui.available_width() - 60.0));
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            let (title, line, help) = match &self.lock_err {
                                None => (
                                    "The Sticker Maker is already open".to_string(),
                                    "Another window of the app is using this work folder:",
                                    "Only one window may use it at a time, so no work gets lost. Close the other window, then press Try again.".to_string(),
                                ),
                                Some(e) => (
                                    "The work folder cannot be used".to_string(),
                                    "The app keeps your stickers in this folder:",
                                    format!("Problem: {}. Move the app to a folder you can change (for example Documents), or fix the folder, then press Try again.", e),
                                ),
                            };
                            ui.label(egui::RichText::new(title).font(fb(22.0)).color(INK));
                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new(line)
                                    .font(f(14.0))
                                    .color(INK),
                            );
                            ui.label(
                                egui::RichText::new(self.root.join("work").display().to_string())
                                    .font(f(13.0))
                                    .color(SUB),
                            );
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new(help).font(f(14.0)).color(INK));
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                if btn(ui, "  Try again  ", true, false, true).clicked() {
                                    self.open_work();
                                }
                                if btn(ui, "Close", false, false, true).clicked() {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            });
                        });
                    });
            });
        });
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [1.0, 1.0, 1.0, 1.0]
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.shot_press_keys(raw);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.save_due {
            let _ = self.save_work();
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        self.shot_step(ctx);
        if self.work_lock.is_none() {
            self.locked_screen(ctx);
            return;
        }
        let mut acts: Vec<Act> = vec![];
        self.take_dropped_files(ctx);
        self.poll_loading(ctx, now);
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        self.keys(ctx, now);
        self.forget_unused_textures();

        // panels: top and bottom bars first, then the list on the left, the editor gets the rest
        self.top_bar(ctx);
        self.status_bar(ctx);
        self.sticker_list(ctx, &mut acts);
        self.editor_panel(ctx, now, &mut acts);
        if self.show_help {
            self.help_window(ctx);
        }

        self.run_acts(acts, now);
        self.age_status(ctx, now);
        if hovering {
            self.drop_overlay(ctx);
        }
        if self.scroll_sel > 0 {
            self.scroll_sel -= 1;
            ctx.request_repaint();
        }
        self.autosave(ctx, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let im = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 90, 40, 255]));
        let mut out = std::io::Cursor::new(vec![]);
        im.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    fn app(name: &str) -> (App, PathBuf) {
        let root = std::env::temp_dir().join(format!("sm_app_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        (
            App::with_ctx(&egui::Context::default(), root.clone(), None, false),
            root,
        )
    }

    fn pasted(root: &std::path::Path) -> Opened {
        (
            PathBuf::from("pasted picture"),
            Some(Edit::import_pasted(root, &png(64, 48))),
        )
    }

    #[test]
    fn a_failed_paste_keeps_redo_and_old_undo_steps() {
        let (mut a, root) = app("paste");
        for i in 0..UNDO_STEPS {
            a.place_pictures((i / tex::CELLS, i % tex::CELLS), vec![pasted(&root)], i as f64 * 10.0);
        }
        a.undo();
        assert_eq!((a.undo.len(), a.redo.len()), (UNDO_STEPS - 1, 1));
        let bad: Opened = (PathBuf::from("x.png"), Some(Err("not a picture".into())));
        a.place_pictures((5, 0), vec![bad], 1000.0);
        assert_eq!(
            (a.undo.len(), a.redo.len()),
            (UNDO_STEPS - 1, 1),
            "nothing placed = no undo step"
        );
        assert!(a.status.0.contains("x.png: not a picture"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn undo_brings_back_a_missing_picture_record() {
        let (mut a, root) = app("missing");
        a.missing.insert(
            (2, 1),
            Missing {
                entry: serde_json::Value::Null,
                pic_name: "gone.png".into(),
                pic_file: "gone.png".into(),
            },
        );
        a.place_pictures((2, 1), vec![pasted(&root)], 0.0);
        assert!(!a.missing.contains_key(&(2, 1)) && a.edits.contains_key(&(2, 1)));
        a.undo();
        assert_eq!(a.missing.get(&(2, 1)).map(|m| m.pic_name.as_str()), Some("gone.png"));
        assert!(!a.edits.contains_key(&(2, 1)));
        a.redo();
        assert!(!a.missing.contains_key(&(2, 1)) && a.edits.contains_key(&(2, 1)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_broken_file_does_not_use_up_a_sticker() {
        // Set 30 sticker 4: two stickers left; a broken file, then two good ones -> both good ones are placed
        let (mut a, root) = app("broken");
        let bad = root.join("note.txt");
        std::fs::write(&bad, b"hello").unwrap();
        let (g1, g2) = (root.join("a.png"), root.join("b.png"));
        std::fs::write(&g1, png(40, 40)).unwrap();
        std::fs::write(&g2, png(40, 40)).unwrap();
        a.sel = (29, 3);
        a.put_pictures(vec![bad, g1, g2, root.join("c.png")]);
        let res = a.loading.take().unwrap().rx.recv().unwrap();
        a.place_pictures((29, 3), res, 0.0);
        assert!(a.edits.contains_key(&(29, 3)) && a.edits.contains_key(&(29, 4)));
        assert!(
            a.status.0.contains("note.txt") && a.status.0.contains("1 picture left out"),
            "{}",
            a.status.0
        );
        assert!(
            !a.status.0.contains("c.png"),
            "files past Set 30 are not opened: {}",
            a.status.0
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
