//! The window: 30 sticker sets x 5 stickers on the left, the editor for the picked sticker on the right, "Make mod zip" at the bottom.
use crate::{edit::*, tex};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Key, Rect, Rounding, Sense, Stroke, TextureHandle,
    TextureOptions,
};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

const SKY: Color32 = Color32::from_rgb(0x2F, 0xB0, 0xF0);
const SKY_DEEP: Color32 = Color32::from_rgb(0x0B, 0x6E, 0xA8);

const INK: Color32 = Color32::from_rgb(0x1E, 0x2A, 0x36);
const SUB: Color32 = Color32::from_rgb(0x5B, 0x6B, 0x7A);
const PANEL: Color32 = Color32::from_rgb(0xF4, 0xF8, 0xFB);
const GREEN: Color32 = Color32::from_rgb(0x22, 0xB5, 0x73);
const RED: Color32 = Color32::from_rgb(0xC0, 0x39, 0x2B);
const SLATE: Color32 = Color32::from_rgb(0x3A, 0x41, 0x4B);
const ORANGE: Color32 = Color32::from_rgb(0xD9, 0x6C, 0x06);

fn f(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Proportional)
}
fn fb(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("bold".into()))
}
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", n, if n == 1 { one } else { many })
}

/// one look for every button: `strong` = filled blue (main action), `on` = picked option of a two-way switch
fn btn(ui: &mut egui::Ui, text: &str, strong: bool, on: bool, enabled: bool) -> egui::Response {
    let (fill, col) = if strong {
        (if enabled { SKY_DEEP } else { Color32::from_gray(185) }, Color32::WHITE)
    } else if on {
        (SKY, Color32::WHITE)
    } else {
        (Color32::from_rgb(0xE8, 0xEE, 0xF3), INK)
    };
    let b = egui::Button::new(
        egui::RichText::new(text)
            .font(if strong || on { fb(14.0) } else { f(14.0) })
            .color(col),
    )
    .fill(fill)
    .rounding(Rounding::same(7.0))
    .min_size(vec2(0.0, 30.0))
    .stroke(Stroke::NONE);
    let r = ui.add_enabled(enabled, b);
    if r.hovered() && enabled {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

enum Act {
    Open(Option<(usize, usize)>),
    Revert((usize, usize)),
    Undo,
    Redo,
}

/// pictures being opened on a worker thread (big photos take a while; the window stays usable)
struct Loading {
    rx: std::sync::mpsc::Receiver<Vec<(PathBuf, Result<Edit, String>)>>,
    done: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    total: usize,
    start: (usize, usize),
}

pub struct App {
    root: PathBuf,
    game: Vec<tex::Tex>,
    game_tex: Vec<TextureHandle>, // one texture per file (128 x 512)
    edits: BTreeMap<(usize, usize), Edit>,
    edit_tex: BTreeMap<(usize, usize), (u64, TextureHandle, Option<TextureHandle>)>, // version, raw result, compressed result
    pic_tex: HashMap<String, TextureHandle>, // whole picture, for the faded view around the frame
    sel: (usize, usize),
    mod_name: String,
    status: (String, bool), // text, is error
    last_zip: Option<PathBuf>,
    save_due: bool,
    last_save: f64,
    undo: Vec<BTreeMap<(usize, usize), Edit>>,
    redo: Vec<BTreeMap<(usize, usize), Edit>>,
    last_ck: Option<(String, f64)>,
    show_help: bool,
    checker: Option<TextureHandle>,
    shot: Option<(PathBuf, u32, bool)>,
    shot_zip: bool,
    scroll_sel: u32,
    shot_keys: Vec<(Key, egui::Modifiers)>,
    shot_drop: Vec<PathBuf>,
    missing: BTreeMap<(usize, usize), Missing>, // saved stickers whose picture is gone: kept and saved back
    loading: Option<Loading>,
    work_lock: Option<WorkLock>, // None = another copy of the app has this work folder open
}

impl App {
    pub fn new(cc: &eframe::CreationContext, root: PathBuf, shot: Option<PathBuf>, shot_zip: bool) -> App {
        fonts(&cc.egui_ctx);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = Color32::WHITE;
        style.visuals.selection.bg_fill = SKY;
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        cc.egui_ctx.set_style(style);
        let (game, _) = tex::load_vanilla(&root);
        let game_tex = game
            .iter()
            .enumerate()
            .map(|(i, t)| {
                cc.egui_ctx.load_texture(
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
            last_zip: None,
            save_due: false,
            last_save: 0.0,
            undo: vec![],
            redo: vec![],
            last_ck: None,
            show_help: false,
            checker: None,
            shot: shot.map(|p| (p, 0, false)),
            shot_zip,
            scroll_sel: 3,
            shot_keys: vec![],
            shot_drop: vec![],
            missing: BTreeMap::new(),
            loading: None,
            work_lock: None,
        };
        app.open_work();
        app
    }

    /// take the work folder (only one copy of the app may use it) and load the saved work
    fn open_work(&mut self) {
        match lock_work(&self.root) {
            Ok(l) => self.work_lock = Some(l),
            Err(_) => return,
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
        self.undo.push(self.edits.clone());
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_ck = Some((tag.into(), now));
    }
    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.edits, prev));
            self.save_due = true;
            self.last_ck = None;
            self.status = ("Undone.".into(), false);
        }
    }
    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.edits, next));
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
        let total = paths.len().min(free);
        let (tx, rx) = std::sync::mpsc::channel();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (root, d2) = (self.root.clone(), done.clone());
        std::thread::spawn(move || {
            let mut out = vec![];
            for (i, p) in paths.into_iter().enumerate() {
                // pictures past Set 30 are not opened at all
                let r = if i < total {
                    Edit::import(&root, &p)
                } else {
                    Err(String::new())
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

    fn place_pictures(&mut self, start: (usize, usize), res: Vec<(PathBuf, Result<Edit, String>)>, now: f64) {
        // first picture goes on the picked sticker, more pictures on the next stickers in order
        self.checkpoint("", now);
        let (mut fi, mut ci) = start;
        let (mut n, mut replaced, mut skipped) = (0, 0, 0);
        let mut bad = vec![];
        let mut full = fi >= 30;
        for (p, r) in res {
            if full {
                skipped += 1;
                continue;
            }
            match r {
                Ok(e) => {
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
        if n == 0 {
            self.undo.pop();
        } else {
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

    fn textures_for(
        &mut self,
        ctx: &egui::Context,
        k: (usize, usize),
        with_comp: bool,
    ) -> Option<(TextureHandle, Option<TextureHandle>)> {
        let e = self.edits.get_mut(&k)?;
        let ver = e.version();
        let need_new = self.edit_tex.get(&k).map_or(true, |(v, _, _)| *v != ver);
        if need_new {
            let img = e.result().clone();
            let t = ctx.load_texture(
                format!("ed{}_{}_{}", k.0, k.1, ver),
                egui::ColorImage::from_rgba_unmultiplied([tex::CW, tex::CH], &img),
                TextureOptions::LINEAR,
            );
            self.edit_tex.insert(k, (ver, t, None));
        }
        if with_comp && self.edit_tex[&k].2.is_none() {
            let e = self.edits.get_mut(&k)?;
            let c = e.compressed(&self.game[k.0], k.1).clone();
            let t = ctx.load_texture(
                format!("edc{}_{}_{}", k.0, k.1, ver),
                egui::ColorImage::from_rgba_unmultiplied([tex::CW, tex::CH], &c),
                TextureOptions::LINEAR,
            );
            self.edit_tex.get_mut(&k).unwrap().2 = Some(t);
        }
        let (_, a, b) = &self.edit_tex[&k];
        Some((a.clone(), b.clone()))
    }

    /// the whole picture of a changed sticker as a smooth (mip-mapped) texture
    fn picture_tex(&mut self, ctx: &egui::Context, k: (usize, usize)) -> Option<TextureHandle> {
        let e = self.edits.get(&k)?;
        if let Some(t) = self.pic_tex.get(&e.pic_file) {
            return Some(t.clone());
        }
        let opts = TextureOptions {
            magnification: egui::TextureFilter::Linear,
            minification: egui::TextureFilter::Linear,
            wrap_mode: egui::TextureWrapMode::ClampToEdge,
            mipmap_mode: Some(egui::TextureFilter::Linear),
        };
        let t = ctx.load_texture(
            format!("pic_{}", e.pic_file),
            egui::ColorImage::from_rgba_unmultiplied([e.src_w, e.src_h], e.picture()),
            opts,
        );
        self.pic_tex.insert(e.pic_file.clone(), t.clone());
        Some(t)
    }

    fn checker(&mut self, ctx: &egui::Context) -> TextureHandle {
        if let Some(t) = &self.checker {
            return t.clone();
        }
        let n = 16;
        let mut px = vec![];
        for y in 0..n {
            for x in 0..n {
                let c = if (x / 8 + y / 8) % 2 == 0 { 0xE6 } else { 0xFF };
                px.push(Color32::from_gray(c));
            }
        }
        let t = ctx.load_texture(
            "checker",
            egui::ColorImage {
                size: [n, n],
                pixels: px,
            },
            TextureOptions {
                magnification: egui::TextureFilter::Nearest,
                minification: egui::TextureFilter::Nearest,
                wrap_mode: egui::TextureWrapMode::Repeat,
                mipmap_mode: None,
            },
        );
        self.checker = Some(t.clone());
        t
    }

    fn draw_checker(&mut self, p: &egui::Painter, ctx: &egui::Context, r: Rect) {
        let t = self.checker(ctx);
        let tiles = r.size() / 16.0;
        p.image(
            t.id(),
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(tiles.x, tiles.y)),
            Color32::WHITE,
        );
    }

    fn game_uv(c: usize) -> Rect {
        Rect::from_min_max(
            pos2(0.0, (c * tex::CH) as f32 / tex::TH as f32),
            pos2(
                tex::CW as f32 / tex::TW as f32,
                ((c + 1) * tex::CH) as f32 / tex::TH as f32,
            ),
        )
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
            Err(e) => self.status = (format!("Could not make the zip: {}", e), true),
        }
    }

    fn keys(&mut self, ctx: &egui::Context, now: f64) {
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

    fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.show_help;
        egui::Window::new(egui::RichText::new("How to use your sticker mod").font(fb(17.0)).color(INK)).open(&mut open).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).default_width(560.0).show(ctx, |ui| {
            ui.set_max_width(560.0);
            let h = |ui: &mut egui::Ui, t: &str| { ui.add_space(6.0); ui.label(egui::RichText::new(t).font(fb(15.0)).color(SKY_DEEP)); };
            let t = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).font(f(14.0)).color(INK)); };
            h(ui, "1. Make the zip");
            t(ui, "Put pictures on the stickers you want, type a mod name, press \"Make mod zip\". The zip appears in the app's \"out\" folder (\"Show zip\" opens it).");
            h(ui, "2a. Install with a mod manager (easiest)");
            t(ui, "In Vortex or Fluffy Mod Manager, add the zip like any other Monster Hunter World mod and turn it on.");
            h(ui, "2b. Or install by hand");
            t(ui, "Open the zip and copy its \"nativePC\" folder into the game folder (the folder with MonsterHunterWorld.exe). If Windows asks, choose to merge the folders.");
            h(ui, "3. In the game");
            t(ui, "Open the chat and the sticker list: your pictures replace the game's stickers you changed. Only your own game shows them - other players see the game's normal stickers.");
            h(ui, "Take it off again");
            t(ui, "Turn the mod off in the mod manager, or delete the chat_stamp..._ID.tex files from nativePC\\ui\\chat\\tex\\stamp in the game folder.");
            h(ui, "Tips");
            t(ui, "Stickers are only 120 x 86 pixels in the game: big faces and bold shapes work best. Arrow keys move the picture by one pixel (Shift = 5), + and - zoom, Ctrl+Z undoes.");
            ui.add_space(6.0);
        });
        self.show_help = open;
    }
}

impl eframe::App for App {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [1.0, 1.0, 1.0, 1.0]
    }

    /// review pictures only (--shot --keys): press the given keys, one per frame, before the picture is taken
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some((_, frames, _)) = &self.shot else { return };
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
        // ---- dropped files
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            self.put_pictures(dropped);
        }
        self.poll_loading(ctx, now);
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        self.keys(ctx, now);
        // forget previews of stickers that are gone
        let live: std::collections::HashSet<String> = self.edits.values().map(|e| e.pic_file.clone()).collect();
        self.pic_tex.retain(|k, _| live.contains(k));
        let edits = &self.edits;
        self.edit_tex.retain(|k, _| edits.contains_key(k));

        egui::TopBottomPanel::top("top").exact_height(64.0).frame(egui::Frame::none().fill(SKY)).show(ctx, |ui| {
            let r = ui.max_rect();
            let p = ui.painter();
            p.text(pos2(r.left() + 22.0, r.top() + 20.0), Align2::LEFT_CENTER, "MHW Chat Sticker Maker", fb(22.0), Color32::WHITE);
            p.text(pos2(r.left() + 22.0, r.top() + 46.0), Align2::LEFT_CENTER,
                "1. Pick a sticker on the left   2. Drop a picture on the window   3. Drag / scroll to frame it   4. Make mod zip", f(13.5), Color32::from_rgb(0xEA, 0xF7, 0xFF));
            let hr = Rect::from_min_size(pos2(r.right() - 168.0, r.top() + 15.0), vec2(150.0, 34.0));
            let b = egui::Button::new(egui::RichText::new("How to install").font(fb(14.0)).color(SKY_DEEP)).fill(Color32::WHITE).rounding(Rounding::same(8.0)).stroke(Stroke::NONE);
            let resp = ui.put(hr, b);
            if resp.hovered() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
            if resp.clicked() { self.show_help = !self.show_help; }
        });

        egui::TopBottomPanel::bottom("bottom")
            .exact_height(78.0)
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(18.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Mod name").font(fb(14.0)).color(INK));
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut self.mod_name)
                            .desired_width(220.0)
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
                    let zip_ok = self.last_zip.as_ref().map_or(false, |z| z.exists());
                    if btn(ui, "Show zip", false, false, zip_ok)
                        .on_hover_text("Open the out folder with the new zip picked")
                        .clicked()
                    {
                        if let Some(z) = &self.last_zip {
                            show_in_explorer(z);
                        }
                    }
                    if btn(ui, "Open output folder", false, false, true).clicked() {
                        let _ = std::fs::create_dir_all(self.root.join("out"));
                        shell_open(&self.root.join("out"));
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} changed  →  out\\{}.zip",
                            plural(n, "sticker", "stickers"),
                            clean_name(&self.mod_name)
                        ))
                        .font(f(13.0))
                        .color(SUB),
                    );
                });
                let (t, err) = &self.status;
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
                            &false,
                        )
                    }
                    None => (t.clone(), err),
                };
                let msg = if t.is_empty() {
                    "The zip goes into the app's \"out\" folder. Nothing is copied into the game or your mod manager."
                        .to_string()
                } else {
                    t.clone()
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(msg)
                            .font(f(13.0))
                            .color(if *err { RED } else { SUB }),
                    )
                    .truncate(),
                );
            });

        // sticker list: thumbnails shrink on narrow windows so the editor keeps its room
        let win_w = ctx.screen_rect().width();
        let side_w = (win_w - 690.0).clamp(330.0, 616.0);
        let tw = ((side_w - 24.0 - 58.0 - 4.0 * 8.0 - 16.0) / 5.0).clamp(36.0, 96.0);
        egui::SidePanel::left("sets")
            .exact_width(side_w)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
                if self.game.len() < 30 {
                    return;
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let th = tw * tex::CH as f32 / tex::CW as f32;
                    for fi in 0..30 {
                        ui.horizontal(|ui| {
                            let (lr, _) = ui.allocate_exact_size(vec2(58.0, th), Sense::hover());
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
                                    f(11.5),
                                    SUB,
                                );
                            } else if nset > 0 {
                                ui.painter().text(
                                    pos2(lr.left() + 2.0, lr.center().y + 10.0),
                                    Align2::LEFT_CENTER,
                                    format!("{} changed", nset),
                                    f(11.5),
                                    GREEN,
                                );
                            }
                            for ci in 0..tex::CELLS {
                                let (r, resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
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
                                if selected {
                                    p.rect_stroke(r.expand(2.0), Rounding::same(4.0), Stroke::new(3.0_f32, SKY));
                                } else if resp.hovered() {
                                    p.rect_stroke(
                                        r.expand(1.0),
                                        Rounding::same(3.0),
                                        Stroke::new(2.0_f32, Color32::from_rgb(0x9C, 0xD8, 0xF7)),
                                    );
                                }
                                if edited {
                                    let c = pos2(r.right() - 9.0, r.top() + 9.0);
                                    p.circle_filled(c, 7.0, GREEN);
                                    p.circle_stroke(c, 7.0, Stroke::new(1.5_f32, Color32::WHITE));
                                } else if self.missing.contains_key(&(fi, ci)) {
                                    let c = pos2(r.right() - 9.0, r.top() + 9.0);
                                    p.circle_filled(c, 8.0, ORANGE);
                                    p.circle_stroke(c, 8.0, Stroke::new(1.5_f32, Color32::WHITE));
                                    p.text(c, Align2::CENTER_CENTER, "!", fb(13.0), Color32::WHITE);
                                }
                                if self.scroll_sel > 0 && self.sel == (fi, ci) {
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
                        });
                        ui.add_space(2.0);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(22.0, 14.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::both()
                    .auto_shrink([false, false])
                    .drag_to_scroll(false)
                    .show(ui, |ui| {
                        self.editor(ui, ctx, now, &mut acts);
                    });
            });

        if self.show_help {
            self.help_window(ctx);
        }

        for a in acts {
            match a {
                Act::Open(k) => {
                    if let Some(k) = k {
                        self.sel = k;
                    }
                    let ps = open_dialog();
                    if !ps.is_empty() {
                        self.put_pictures(ps);
                    }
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

        if hovering {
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

        if self.scroll_sel > 0 {
            self.scroll_sel -= 1;
            ctx.request_repaint();
        }
        if self.save_due && !ctx.input(|i| i.pointer.any_down()) {
            if now - self.last_save >= 0.5 {
                self.save_due = false;
                self.last_save = now;
                if let Err(e) = self.save_work() {
                    self.status = (format!("Could not save your work: {}", e), true);
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
    }
}

impl App {
    /// shown when another copy of the app already has this work folder open
    fn locked_screen(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::WHITE).inner_margin(egui::Margin::same(40.0))).show(ctx, |ui| {
            ui.label(egui::RichText::new("The Sticker Maker is already open").font(fb(22.0)).color(INK));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(format!("Another window of the app is using this work folder:\n{}\n\nOnly one window may use it at a time, so no work gets lost. Close the other window, then press Try again.",
                self.root.join("work").display())).font(f(14.0)).color(INK));
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if btn(ui, "  Try again  ", true, false, true).clicked() { self.open_work(); }
                if btn(ui, "Close", false, false, true).clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            });
        });
    }

    /// picture for review (--shot): wait, optionally drop pictures or make the zip, save the window picture, close
    fn shot_step(&mut self, ctx: &egui::Context) {
        if let Some((file, frames, asked)) = self.shot.clone() {
            if frames == 3 && !self.shot_drop.is_empty() {
                let d = std::mem::take(&mut self.shot_drop);
                self.put_pictures(d);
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

impl App {
    /// the right side: tools row, the framing editor (picture faded around the sticker frame), before / after, real size
    fn editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: f64, acts: &mut Vec<Act>) {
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
        ui.add_space(8.0);

        // ---- layout: editor canvas (sticker frame + faded picture around it) on the left, before / after on the right, real size underneath
        let (cw, chh) = (tex::CW as f32, tex::CH as f32);
        let (mx, my) = (40.0f32, 30.0f32);
        let avail = ui.available_width();
        let sc = ((avail - 2.0 * mx - 28.0 - 2.0 * cw - 36.0) / cw).clamp(2.0, 3.0);
        let o = ui.cursor().min;
        let canvas = Rect::from_min_size(o + vec2(0.0, 22.0), vec2(cw * sc + 2.0 * mx, chh * sc + 2.0 * my));
        let er = Rect::from_min_size(canvas.min + vec2(mx, my), vec2(cw * sc, chh * sc));
        let col = canvas.right() + 28.0;
        let rb = Rect::from_min_size(pos2(col, o.y + 22.0), vec2(cw * 2.0, chh * 2.0));
        let ra = Rect::from_min_size(pos2(col, rb.bottom() + 34.0), vec2(cw * 2.0, chh * 2.0));
        let zoom_y = canvas.bottom() + 8.0;
        let real_y = (zoom_y + 62.0).max(ra.bottom() + 16.0) + 30.0;
        ui.allocate_rect(
            Rect::from_min_max(o, pos2(col + cw * 2.0 + 8.0, real_y + chh + 26.0)),
            Sense::hover(),
        );
        let p = ui.painter().clone();
        p.text(
            o,
            Align2::LEFT_TOP,
            if has {
                "Your picture - drag to move, scroll to zoom"
            } else {
                "Your picture"
            },
            fb(14.0),
            INK,
        );
        p.text(pos2(col, o.y), Align2::LEFT_TOP, "Before (game)", fb(14.0), INK);
        p.text(
            pos2(col, rb.bottom() + 12.0),
            Align2::LEFT_TOP,
            "After (as the game will show it)",
            fb(14.0),
            INK,
        );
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
            p.rect_stroke(
                er,
                Rounding::ZERO,
                Stroke::new(1.5_f32, Color32::from_rgb(0x9C, 0xD8, 0xF7)),
            );
            p.text(
                er.center(),
                Align2::CENTER_CENTER,
                "Drop a picture here\n(or press Open picture...)",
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
        // zoom row under the editor
        if let Some(z0) = self.edits.get(&k).map(|e| e.zoom) {
            let zr = Rect::from_min_size(pos2(canvas.left(), zoom_y), vec2(canvas.width(), 24.0));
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
        let comp = if has && !resp.dragged() && !ctx.input(|i| i.pointer.any_down()) {
            self.textures_for(ctx, k, true).and_then(|x| x.1)
        } else {
            None
        };
        let raw = self.textures_for(ctx, k, false).map(|x| x.0);
        let dark = Color32::from_rgb(0x2B, 0x2F, 0x36);
        let light = Color32::from_rgb(0xE9, 0xED, 0xF1);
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
        draw(rb, dark, false);
        draw(ra, dark, true);
        p.text(
            pos2(o.x, real_y - 26.0),
            Align2::LEFT_TOP,
            "Real size (120 x 86, as in the game)",
            fb(14.0),
            INK,
        );
        let mut x = o.x;
        for (bg, ours, lbl) in [
            (dark, false, "game"),
            (dark, true, "yours"),
            (light, true, "yours on light"),
        ] {
            let r = Rect::from_min_size(pos2(x + 4.0, real_y), vec2(cw, chh));
            draw(r, bg, ours);
            p.text(pos2(r.left(), r.bottom() + 8.0), Align2::LEFT_TOP, lbl, f(12.0), SUB);
            x += cw + 22.0;
        }
    }
}

pub fn set_shot_selection(app: &mut App, f: usize, c: usize) {
    app.sel = (f, c);
}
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
pub fn set_shot_drop(app: &mut App, files: &str) {
    app.shot_drop = files.split('|').map(PathBuf::from).collect();
}

pub fn show_in_explorer(p: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", p.display()))
        .spawn();
}

fn fonts(ctx: &egui::Context) {
    let mut fd = egui::FontDefinitions::default();
    let win = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
    let load = |n: &str| std::fs::read(Path::new(&win).join("Fonts").join(n)).ok();
    if let Some(d) = load("segoeui.ttf") {
        fd.font_data.insert("ui".into(), egui::FontData::from_owned(d));
        fd.families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "ui".into());
    }
    let bold = load("seguisb.ttf").or_else(|| load("segoeuib.ttf"));
    let base = fd.families[&FontFamily::Proportional].clone();
    let v = fd.families.entry(FontFamily::Name("bold".into())).or_default();
    if let Some(d) = bold {
        fd.font_data.insert("bold".into(), egui::FontData::from_owned(d));
        v.push("bold".into());
    }
    let v = fd.families.get_mut(&FontFamily::Name("bold".into())).unwrap();
    for b in base {
        if !v.contains(&b) {
            v.push(b);
        }
    }
    ctx.set_fonts(fd);
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        h: *mut std::ffi::c_void,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> *mut std::ffi::c_void;
}
pub fn shell_open(p: &Path) {
    use std::os::windows::ffi::OsStrExt;
    if !p.exists() {
        return;
    }
    let w: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
    let op: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        );
    }
}

// ---- Windows "Open" dialog (comdlg32), several files allowed
#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: *mut std::ffi::c_void,
    h_instance: *mut std::ffi::c_void,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: *mut std::ffi::c_void,
    lp_template_name: *const u16,
    pv_reserved: *mut std::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(p: *mut OpenFileNameW) -> i32;
}

fn open_dialog() -> Vec<PathBuf> {
    let filter: Vec<u16> = "Pictures (png, jpg, webp, bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Pick one or more pictures\0".encode_utf16().collect();
    let mut buf = vec![0u16; 65536];
    let mut o = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: std::ptr::null_mut(),
        h_instance: std::ptr::null_mut(),
        lpstr_filter: filter.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_cust_filter: 0,
        n_filter_index: 1,
        lpstr_file: buf.as_mut_ptr(),
        n_max_file: buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: std::ptr::null(),
        lpstr_title: title.as_ptr(),
        flags: 0x0008_0000 | 0x0000_0200 | 0x0000_1000 | 0x0000_0800 | 0x0000_0008, // EXPLORER | ALLOWMULTISELECT | FILEMUSTEXIST | PATHMUSTEXIST | NOCHANGEDIR
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: std::ptr::null(),
        l_cust_data: 0,
        lpfn_hook: std::ptr::null_mut(),
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return vec![];
    }
    let parts: Vec<String> = buf
        .split(|&c| c == 0)
        .take_while(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect();
    match parts.len() {
        0 => vec![],
        1 => vec![PathBuf::from(&parts[0])],
        _ => parts[1..].iter().map(|n| Path::new(&parts[0]).join(n)).collect(),
    }
}
