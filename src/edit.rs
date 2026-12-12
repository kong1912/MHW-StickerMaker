//! One sticker edit (picture + framing), saving/loading the work, and building the mod zip.
use crate::tex::{self, CH, CW};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// pictures are kept at 1024 px at most: still finer than the sticker at the highest zoom, and 4 MB per sticker instead of 64
const MAX_SIDE: u32 = 1024;
/// biggest picture the app opens: checked from the file header before anything is decoded
pub const MAX_IN_SIDE: u32 = 32768;
pub const MAX_IN_PIXELS: u64 = 100_000_000;
/// memory the picture decoder may use at most
const MAX_DECODE_BYTES: u64 = 512 << 20;

pub struct Edit {
    pub pic_file: String, // inside work\, e.g. pics\1733650000_0.png
    pub pic_name: String, // the file name the user picked
    pub src_w: usize,
    pub src_h: usize,
    src: std::sync::Arc<Vec<u8>>, // straight RGBA, shared between undo copies
    pub fit: bool,
    pub zoom: f32,
    pub cx: f32,
    pub cy: f32,
    /// quarter turns clockwise (0..4) and left-right mirror, applied to the picture after loading
    pub rot: u8,
    pub flip: bool,
    ver: u64,
    cache: Option<(u64, std::sync::Arc<Vec<u8>>)>,
    comp: Option<(u64, std::sync::Arc<Vec<u8>>)>,
}

/// A copy for undo shares the picture and the finished previews (all behind `Arc`), so undo snapshots are cheap and
/// undoing does not redraw stickers that did not change. Every change gives the edit a new version number.
impl Clone for Edit {
    fn clone(&self) -> Edit {
        Edit {
            pic_file: self.pic_file.clone(),
            pic_name: self.pic_name.clone(),
            src: self.src.clone(),
            cache: self.cache.clone(),
            comp: self.comp.clone(),
            ..*self
        }
    }
}

static VER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn next_ver() -> u64 {
    VER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// refuse pictures that would take too long or too much memory to open
pub fn check_size(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err("empty picture".into());
    }
    if w > MAX_IN_SIDE || h > MAX_IN_SIDE || w as u64 * h as u64 > MAX_IN_PIXELS {
        return Err(format!("this picture is too big ({} x {} px). Pictures up to {} px a side and {} megapixels work; make it smaller first",
            w, h, MAX_IN_SIDE, MAX_IN_PIXELS / 1_000_000));
    }
    Ok(())
}

fn not_readable(e: image::ImageError) -> String {
    match e {
        image::ImageError::Limits(_) => "this picture needs too much memory to open; make it smaller first".into(),
        image::ImageError::Unsupported(_) => "this kind of picture is not supported (use png, jpg, webp or bmp)".into(),
        _ => "this file is not a picture this app can read (png, jpg, webp or bmp)".into(),
    }
}

pub fn load_picture(p: &Path) -> Result<image::RgbaImage, String> {
    decode_checked(|| {
        image::ImageReader::open(p)
            .map_err(|e| friendly_error(&e.to_string()))?
            .with_guessed_format()
            .map_err(|e| e.to_string())
    })
}

/// a picture held in memory (from the clipboard), read with the same checks as a file
pub fn load_picture_bytes(d: &[u8]) -> Result<image::RgbaImage, String> {
    decode_checked(|| {
        image::ImageReader::new(std::io::Cursor::new(d))
            .with_guessed_format()
            .map_err(|e| e.to_string())
    })
}

/// read the size from the header first (a small file can hold a huge picture), then decode with memory limits,
/// turn phone photos upright (EXIF) and shrink to MAX_SIDE
fn decode_checked<R: std::io::BufRead + std::io::Seek>(
    open: impl Fn() -> Result<image::ImageReader<R>, String>,
) -> Result<image::RgbaImage, String> {
    use image::ImageDecoder;
    let (w, h) = open()?.into_dimensions().map_err(not_readable)?;
    check_size(w, h)?;
    let mut r = open()?;
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(MAX_IN_SIDE);
    lim.max_image_height = Some(MAX_IN_SIDE);
    lim.max_alloc = Some(MAX_DECODE_BYTES);
    r.limits(lim);
    let mut dec = r.into_decoder().map_err(not_readable)?;
    // phone photos are often stored sideways with a "turn me" note (EXIF); apply it
    let turn = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut dy = image::DynamicImage::from_decoder(dec).map_err(not_readable)?;
    dy.apply_orientation(turn);
    let im = dy.to_rgba8();
    if im.width() == 0 || im.height() == 0 {
        return Err("empty picture".into());
    }
    Ok(shrink(im))
}

/// pictures bigger than MAX_SIDE are scaled down (the sticker never needs more)
fn shrink(mut im: image::RgbaImage) -> image::RgbaImage {
    if im.width().max(im.height()) > MAX_SIDE {
        let k = MAX_SIDE as f32 / im.width().max(im.height()) as f32;
        let (nw, nh) = (
            ((im.width() as f32 * k).round() as u32).max(1),
            ((im.height() as f32 * k).round() as u32).max(1),
        );
        im = image::imageops::resize(&im, nw, nh, image::imageops::FilterType::Lanczos3);
    }
    im
}

/// quarter turn clockwise of a straight RGBA picture (w x h -> h x w)
fn turn_rgba(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; px.len()];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = (h - 1 - y, x);
            out[(ny * h + nx) * 4..][..4].copy_from_slice(&px[(y * w + x) * 4..][..4]);
        }
    }
    out
}

fn mirror_rgba(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; px.len()];
    for y in 0..h {
        for x in 0..w {
            out[(y * w + (w - 1 - x)) * 4..][..4].copy_from_slice(&px[(y * w + x) * 4..][..4]);
        }
    }
    out
}

/// Windows error text in plain words, without "(os error 5)" and the app's temporary file names
pub fn friendly_error(e: &str) -> String {
    let code = e
        .rsplit_once("(os error ")
        .and_then(|(_, r)| r.trim_end_matches(')').trim().parse::<i32>().ok());
    let plain = match code {
        Some(5) => "Windows refused access: the file may be open in another program, or the folder is read-only",
        Some(32) | Some(33) => "the file is open in another program; close it and try again",
        Some(112) | Some(39) => "the disk is full",
        Some(2) | Some(3) => "the file or folder was not found",
        _ => "",
    };
    if !plain.is_empty() {
        return plain.into();
    }
    match e.split_once(" (os error ") {
        Some((head, _)) => head.to_string(),
        None => e.to_string(),
    }
}

impl Edit {
    fn from_image(im: image::RgbaImage, pic_file: String, pic_name: String) -> Edit {
        let (w, h) = (im.width() as usize, im.height() as usize);
        let src = std::sync::Arc::new(im.into_raw());
        let mut e = Edit {
            pic_file,
            pic_name,
            src_w: w,
            src_h: h,
            src,
            fit: false,
            zoom: 1.0,
            cx: 0.0,
            cy: 0.0,
            rot: 0,
            flip: false,
            ver: next_ver(),
            cache: None,
            comp: None,
        };
        e.reset_view();
        e
    }

    /// key for the picture as shown: the same file turned or mirrored is a different picture
    pub fn pic_key(&self) -> String {
        format!("{}#{}{}", self.pic_file, self.rot, if self.flip { "m" } else { "" })
    }

    /// turn the picture a quarter turn clockwise; the framing turns with it
    pub fn rotate(&mut self) {
        self.src = std::sync::Arc::new(turn_rgba(&self.src, self.src_w, self.src_h));
        let (w, h) = (self.src_w, self.src_h);
        (self.cx, self.cy) = (h as f32 - self.cy, self.cx);
        (self.src_w, self.src_h) = (h, w);
        self.rot = (self.rot + 1) % 4;
        self.touch();
    }

    /// mirror the picture left to right; the framing mirrors with it
    pub fn mirror(&mut self) {
        self.src = std::sync::Arc::new(mirror_rgba(&self.src, self.src_w, self.src_h));
        self.cx = self.src_w as f32 - self.cx;
        // stored as "mirror first, then turn": mirroring after r turns equals mirroring first, then -r turns
        self.flip = !self.flip;
        self.rot = (4 - self.rot) % 4;
        self.touch();
    }

    /// turn and mirror a freshly loaded picture the way it was saved (mirror first, then the turns)
    fn apply_saved_transform(&mut self, rot: u8, flip: bool) {
        if flip {
            self.mirror();
        }
        for _ in 0..rot % 4 {
            self.rotate();
        }
    }

    /// copy the picture into the app's work folder (shrunk to 1024 px at most) so the work survives closing the app
    pub fn import(root: &Path, p: &Path) -> Result<Edit, String> {
        if p.is_dir() {
            return Err("this is a folder, not a picture".into());
        }
        let im = load_picture(p)?;
        let pic_name = p
            .file_name()
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_default();
        Edit::import_image(root, im, pic_name)
    }

    /// a picture pasted from the clipboard (PNG or BMP bytes): same checks and shrinking as a file
    pub fn import_pasted(root: &Path, data: &[u8]) -> Result<Edit, String> {
        let mut im = load_picture_bytes(data)?;
        // screenshots copied as 32-bit bitmaps often have an empty alpha channel: show them solid
        if im.pixels().all(|p| p.0[3] == 0) {
            im.pixels_mut().for_each(|p| p.0[3] = 255);
        }
        Edit::import_image(root, im, "pasted picture".into())
    }

    fn import_image(root: &Path, im: image::RgbaImage, pic_name: String) -> Result<Edit, String> {
        let dir = root.join("work").join("pics");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let mut n = 0;
        let mut name;
        loop {
            name = format!("{}_{}.png", stamp, n);
            if !dir.join(&name).exists() {
                break;
            }
            n += 1;
        }
        im.save(dir.join(&name)).map_err(|e| {
            format!(
                "cannot save a copy in the work folder: {}",
                friendly_error(&e.to_string())
            )
        })?;
        Ok(Edit::from_image(im, format!("pics/{}", name), pic_name))
    }

    pub fn version(&self) -> u64 {
        self.ver
    }
    /// the picture itself (straight RGBA, src_w x src_h), for the faded view around the sticker frame
    pub fn picture(&self) -> &[u8] {
        &self.src
    }
    /// picture pixel -> sticker pixel: (offset x, offset y, scale)
    pub fn placement(&self) -> (f32, f32, f32) {
        let s = self.scale();
        (CW as f32 / 2.0 - self.cx * s, CH as f32 / 2.0 - self.cy * s, s)
    }
    fn touch(&mut self) {
        self.ver = next_ver();
    }

    fn base_scale(&self) -> f32 {
        let (a, b) = (CW as f32 / self.src_w as f32, CH as f32 / self.src_h as f32);
        if self.fit {
            a.min(b)
        } else {
            a.max(b)
        }
    }
    fn scale(&self) -> f32 {
        self.base_scale() * self.zoom
    }

    pub fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.cx = self.src_w as f32 / 2.0;
        self.cy = self.src_h as f32 / 2.0;
        self.touch();
    }
    pub fn set_fit(&mut self, fit: bool) {
        self.fit = fit;
        self.reset_view();
    }
    pub fn set_zoom(&mut self, z: f32) {
        self.zoom = z.clamp(0.2, 8.0);
        self.touch();
    }
    /// move the picture by (dx, dy) sticker pixels
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let s = self.scale();
        self.cx -= dx / s;
        self.cy -= dy / s;
        self.touch();
    }
    /// zoom by factor k, keeping the picture point under sticker pixel (ox, oy) in place
    pub fn zoom_at(&mut self, k: f32, ox: f32, oy: f32) {
        let s = self.scale();
        let (sx, sy) = (
            self.cx + (ox - CW as f32 / 2.0) / s,
            self.cy + (oy - CH as f32 / 2.0) / s,
        );
        self.zoom = (self.zoom * k).clamp(0.2, 8.0);
        let s2 = self.scale();
        self.cx = sx - (ox - CW as f32 / 2.0) / s2;
        self.cy = sy - (oy - CH as f32 / 2.0) / s2;
        self.touch();
    }

    fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        // bilinear on premultiplied pixels. A point outside the picture is transparent; a point inside it only uses
        // pixels of the picture (clamped at the border), so the picture's own edges do not fade.
        let mut o = [0f32; 4];
        if !(x >= 0.0 && y >= 0.0 && x < self.src_w as f32 && y < self.src_h as f32) {
            return o;
        }
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (mx, my) = (self.src_w as i64 - 1, self.src_h as i64 - 1);
        for (dx, dy, w) in [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ] {
            if w == 0.0 {
                continue;
            }
            let (xi, yi) = ((x0 as i64 + dx).clamp(0, mx), (y0 as i64 + dy).clamp(0, my));
            let p = &self.src[(yi as usize * self.src_w + xi as usize) * 4..][..4];
            let a = p[3] as f32 * w; // premultiply while sampling
            o[0] += p[0] as f32 * a / 255.0;
            o[1] += p[1] as f32 * a / 255.0;
            o[2] += p[2] as f32 * a / 255.0;
            o[3] += a;
        }
        o
    }

    /// the 120 x 86 sticker (RGBA, straight alpha)
    pub fn result(&mut self) -> &Vec<u8> {
        if self.cache.as_ref().is_none_or(|c| c.0 != self.ver) {
            let s = self.scale();
            let n = ((1.5 / s).ceil() as usize).clamp(1, 24); // samples per output pixel side when shrinking
            let rows: Vec<usize> = (0..CH).collect();
            let out_rows = crate::par_map(&rows, |&y| {
                let mut row = vec![0u8; CW * 4];
                for x in 0..CW {
                    let mut acc = [0f32; 4];
                    for j in 0..n {
                        for i in 0..n {
                            let ox = x as f32 + (i as f32 + 0.5) / n as f32;
                            let oy = y as f32 + (j as f32 + 0.5) / n as f32;
                            let p = self.sample(
                                self.cx + (ox - CW as f32 / 2.0) / s,
                                self.cy + (oy - CH as f32 / 2.0) / s,
                            );
                            for c in 0..4 {
                                acc[c] += p[c];
                            }
                        }
                    }
                    let k = 1.0 / (n * n) as f32;
                    let a = acc[3] * k;
                    let px = &mut row[x * 4..x * 4 + 4];
                    if a > 0.0 {
                        for c in 0..3 {
                            px[c] = (acc[c] * k / (a / 255.0)).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                    px[3] = a.round().clamp(0.0, 255.0) as u8;
                }
                row
            });
            let mut px = out_rows.concat();
            bleed(&mut px);
            self.cache = Some((self.ver, std::sync::Arc::new(px)));
        }
        &self.cache.as_ref().unwrap().1
    }

    /// the sticker as the game will show it: placed in its file and packed with the same encoder as the zip
    pub fn compressed(&mut self, game: &tex::Tex, cell: usize) -> &Vec<u8> {
        if self.comp.as_ref().is_none_or(|c| c.0 != self.ver) {
            let res = self.result().clone();
            let mut rgba = game.rgba.clone();
            paste(&mut rgba, &res, cell);
            let mut dirty = vec![false; tex::TH];
            for y in cell * CH..(cell + 1) * CH {
                dirty[y] = true;
            }
            let blocks = tex::encode_changed(&game.blocks, &rgba, &dirty, 1);
            let dec = tex::decode(&blocks);
            let mut out = vec![0u8; CW * CH * 4];
            for y in 0..CH {
                out[y * CW * 4..(y + 1) * CW * 4].copy_from_slice(&dec[((cell * CH + y) * tex::TW) * 4..][..CW * 4]);
            }
            self.comp = Some((self.ver, std::sync::Arc::new(out)));
        }
        &self.comp.as_ref().unwrap().1
    }
}

/// fully transparent pixels take the colour of their nearest visible neighbours (alpha stays 0), so the game's smooth
/// scaling does not pull a dark rim in around cut-out pictures
fn bleed(px: &mut [u8]) {
    let mut known: Vec<bool> = px.as_chunks::<4>().0.iter().map(|p| p[3] > 0).collect();
    if known.iter().all(|&k| k) || !known.iter().any(|&k| k) {
        return;
    }
    for _ in 0..16 {
        let prev = known.clone();
        let mut changed = false;
        for y in 0..CH {
            for x in 0..CW {
                let i = y * CW + x;
                if prev[i] {
                    continue;
                }
                let (mut acc, mut n) = ([0u32; 3], 0u32);
                for (dx, dy) in [
                    (-1i32, 0i32),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (1, -1),
                    (-1, 1),
                    (1, 1),
                ] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= CW as i32 || ny >= CH as i32 {
                        continue;
                    }
                    let j = ny as usize * CW + nx as usize;
                    if prev[j] {
                        for c in 0..3 {
                            acc[c] += px[j * 4 + c] as u32;
                        }
                        n += 1;
                    }
                }
                if n > 0 {
                    for c in 0..3 {
                        px[i * 4 + c] = (acc[c] + n / 2).checked_div(n).unwrap_or(0) as u8;
                    }
                    known[i] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

pub fn paste(rgba: &mut [u8], cell_px: &[u8], cell: usize) {
    for y in 0..CH {
        rgba[((cell * CH + y) * tex::TW) * 4..][..CW * 4].copy_from_slice(&cell_px[y * CW * 4..(y + 1) * CW * 4]);
    }
}

// ------------------------------------------------------------------ saved work (work\state.json)

/// a saved sticker whose picture could not be read: kept as it was and written back on every save
#[derive(Clone)]
pub struct Missing {
    pub entry: Value,
    pub pic_name: String,
    pub pic_file: String,
}

pub struct State {
    pub mod_name: String,
    pub edits: Vec<((usize, usize), Edit)>,
    pub missing: BTreeMap<(usize, usize), Missing>,
    /// the saved work file could not be read; it was kept under this name
    pub bad_copy: Option<String>,
}

pub fn load_state(root: &Path) -> State {
    let mut st = State {
        mod_name: "My Chat Stickers".into(),
        edits: vec![],
        missing: BTreeMap::new(),
        bad_copy: None,
    };
    let sp = root.join("work").join("state.json");
    let Ok(data) = std::fs::read(&sp) else { return st };
    let v: Value = match serde_json::from_slice(&data) {
        Ok(v) => v,
        Err(_) => {
            // never overwrite work we could not read: move it aside and start empty
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let name = format!("state.json.bad-{}", stamp);
            if std::fs::rename(&sp, root.join("work").join(&name)).is_ok() {
                st.bad_copy = Some(name);
            } else {
                st.bad_copy = Some("(could not be moved aside)".into());
            }
            return st;
        }
    };
    if let Some(n) = v["mod_name"].as_str() {
        st.mod_name = n.to_string();
    }
    let list = v["edits"].as_array().cloned().unwrap_or_default();
    // the pictures are read side by side; a picture that cannot be read is counted and left out
    let loaded = crate::par_map(&list, |e| {
        let (fi, ci) = (
            e["file"].as_u64().unwrap_or(99) as usize,
            e["cell"].as_u64().unwrap_or(99) as usize,
        );
        let pf = e["pic"].as_str().unwrap_or("").to_string();
        if fi >= 30 || ci >= tex::CELLS || pf.is_empty() {
            return None;
        }
        let missing = || {
            Some(Err((
                (fi, ci),
                Missing {
                    entry: e.clone(),
                    pic_name: e["name"].as_str().unwrap_or("").to_string(),
                    pic_file: pf.clone(),
                },
            )))
        };
        // only pictures inside the work folder are read
        let safe = Path::new(&pf)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
        if !safe {
            return missing();
        }
        let im = match load_picture(&root.join("work").join(&pf)) {
            Ok(i) => i,
            Err(_) => return missing(),
        };
        // framing was saved for the picture at its saved size; a picture shrunk on load gets its centre scaled the same way
        let saved_w = image::image_dimensions(root.join("work").join(&pf))
            .map(|d| d.0)
            .unwrap_or(im.width());
        let k = im.width() as f64 / saved_w.max(1) as f64;
        let mut ed = Edit::from_image(im, pf, e["name"].as_str().unwrap_or("").to_string());
        let (rot, flip) = (
            e["rot"].as_u64().unwrap_or(0) as u8 % 4,
            e["flip"].as_bool().unwrap_or(false),
        );
        if rot != 0 || flip {
            ed.apply_saved_transform(rot, flip);
        }
        ed.fit = e["fit"].as_bool().unwrap_or(false);
        ed.zoom = (e["zoom"].as_f64().unwrap_or(1.0) as f32).clamp(0.2, 8.0);
        if let (Some(x), Some(y)) = (e["cx"].as_f64(), e["cy"].as_f64()) {
            if x.is_finite() && y.is_finite() {
                ed.cx = (x * k) as f32;
                ed.cy = (y * k) as f32;
            }
        }
        ed.touch();
        Some(Ok(((fi, ci), ed)))
    });
    for r in loaded.into_iter().flatten() {
        match r {
            Ok(x) => st.edits.push(x),
            Err((k, m)) => {
                st.missing.insert(k, m);
            }
        }
    }
    st
}

/// Did sticker `ci` of a sheet come back from the packed file close to what was asked for? BC7 keeps only a few
/// colours per 4 x 4 block, so a few single pixels at hard clear edges can move a lot (Microsoft's TexConv moves them
/// too); that is normal. A broken sticker is wrong almost everywhere, so the check looks at the visible pixels as a whole:
/// the average difference, and how many pixels are far off.
pub fn packed_ok(want: &[u8], got: &[u8], ci: usize) -> Result<(), String> {
    /// average difference (0-255 per channel) above which a sticker counts as broken; good stickers are about 1-4
    const MAX_MEAN: f64 = 20.0;
    /// a pixel this far off counts as "far off"; more than 2 % of them means broken
    const FAR: i32 = 96;
    let (mut sum, mut n, mut far) = (0f64, 0usize, 0usize);
    for y in ci * CH..(ci + 1) * CH {
        for x in 0..CW {
            let o = (y * tex::TW + x) * 4;
            if want[o + 3] > 32 {
                let d: Vec<i32> = (0..4).map(|c| (want[o + c] as i32 - got[o + c] as i32).abs()).collect();
                sum += d.iter().sum::<i32>() as f64 / 4.0;
                n += 1;
                if d.iter().any(|&v| v > FAR) {
                    far += 1;
                }
            }
        }
    }
    if n == 0 {
        return Ok(());
    }
    let mean = sum / n as f64;
    if mean > MAX_MEAN || far * 50 > n {
        return Err(format!(
            "average difference {:.1}, {} of {} pixels far off",
            mean, far, n
        ));
    }
    Ok(())
}

/// delete the app's own picture copies (work\pics\<number>_<n>.png) that the saved work no longer names.
/// Only runs when the saved work file was read fine; the pictures you picked yourself are never touched.
pub fn clean_unused_pictures(root: &Path) -> usize {
    let v: Value = match std::fs::read(root.join("work").join("state.json"))
        .ok()
        .and_then(|d| serde_json::from_slice(&d).ok())
    {
        Some(v) => v,
        None => return 0,
    };
    let used: std::collections::HashSet<String> = v["edits"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| e["pic"].as_str().map(|s| s.replace('\\', "/").to_lowercase()))
                .collect()
        })
        .unwrap_or_default();
    let ours = |n: &str| {
        let Some(stem) = n.strip_suffix(".png") else {
            return false;
        };
        let mut it = stem.splitn(2, '_');
        matches!((it.next(), it.next()), (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit()))
    };
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(root.join("work").join("pics")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !ours(&name) || used.contains(&format!("pics/{}", name.to_lowercase())) {
                continue;
            }
            if std::fs::remove_file(e.path()).is_ok() {
                n += 1;
            }
        }
    }
    n
}

pub fn save_state(
    root: &Path,
    edits: &BTreeMap<(usize, usize), Edit>,
    missing: &BTreeMap<(usize, usize), Missing>,
    mod_name: &str,
) -> Result<(), String> {
    let dir = root.join("work");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut list: Vec<Value> = edits.iter().map(|((fi, ci), e)| {
        let mut v = json!({"file": fi, "cell": ci, "pic": e.pic_file, "name": e.pic_name, "fit": e.fit, "zoom": e.zoom, "cx": e.cx, "cy": e.cy});
        // written only when used, so saved work without them reads the same in older versions
        if e.rot != 0 {
            v["rot"] = json!(e.rot);
        }
        if e.flip {
            v["flip"] = json!(true);
        }
        v
    }).collect();
    // stickers whose picture is missing are written back unchanged (unless a new picture took their place)
    list.extend(
        missing
            .iter()
            .filter(|(k, _)| !edits.contains_key(k))
            .map(|(_, m)| m.entry.clone()),
    );
    let v = json!({"mod_name": mod_name, "edits": list});
    let tmp = dir.join("state.json.part");
    std::fs::write(&tmp, serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join("state.json")).map_err(|e| e.to_string())?;
    Ok(())
}

/// keeps other copies of the app away from the same work folder while this one runs (released by Windows when the app ends,
/// also after a crash)
pub struct WorkLock {
    _file: std::fs::File,
}

pub fn lock_work(root: &Path) -> Result<WorkLock, String> {
    let dir = root.join("work");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut o = std::fs::OpenOptions::new();
    o.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(0);
    }
    o.open(dir.join(".lock"))
        .map(|f| WorkLock { _file: f })
        .map_err(|e| e.to_string())
}

pub fn clean_name(s: &str) -> String {
    let t: String = s
        .chars()
        .filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control())
        .collect();
    // a zip name past about 250 characters cannot be written by Windows; 100 is plenty for a mod name
    let t: String = t.trim().chars().take(100).collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() {
        "My Chat Stickers".into()
    } else {
        t
    }
}

// ------------------------------------------------------------------ the mod zip

pub const ZIP_DIR: &str = "nativePC/ui/chat/tex/stamp";

/// build every changed sticker file, check it, write out\<name>.zip and out\<name> - preview.png. returns (zip path, files, an older zip was replaced)
pub fn build_mod(
    root: &Path,
    game: &[tex::Tex],
    edits: &mut BTreeMap<(usize, usize), Edit>,
    name: &str,
) -> Result<(PathBuf, usize, bool), String> {
    let mut by_file: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (fi, ci) in edits.keys() {
        by_file.entry(*fi).or_default().push(*ci);
    }
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut pairs: Vec<(Vec<u8>, Vec<u8>)> = vec![]; // before, after (decoded from the written file) per changed sticker
    for (fi, cells) in &by_file {
        let g = &game[*fi];
        let mut rgba = g.rgba.clone();
        let mut dirty = vec![false; tex::TH];
        for &ci in cells {
            let res = edits.get_mut(&(*fi, ci)).unwrap().result().clone();
            paste(&mut rgba, &res, ci);
            for y in ci * CH..(ci + 1) * CH {
                dirty[y] = true;
            }
        }
        let blocks = tex::encode_changed(&g.blocks, &rgba, &dirty, 1);
        let data = tex::write(&g.header, &blocks);
        // check: same size and header as the game's file, reads back, and the stickers came out close to the pictures
        if data.len() != g.header.len() + g.blocks.len() || data[..tex::HDR] != g.header[..tex::HDR] {
            return Err(format!("set {} came out the wrong size", fi + 1));
        }
        let back = tex::read(&data)?;
        for &ci in cells {
            if let Err(why) = packed_ok(&rgba, &back.rgba, ci) {
                return Err(format!("set {} sticker {} did not pack well ({})", fi + 1, ci + 1, why));
            }
            let cut = |px: &[u8]| {
                let mut v = vec![0u8; CW * CH * 4];
                for y in 0..CH {
                    v[y * CW * 4..(y + 1) * CW * 4].copy_from_slice(&px[((ci * CH + y) * tex::TW) * 4..][..CW * 4]);
                }
                v
            };
            pairs.push((cut(&g.rgba), cut(&back.rgba)));
        }
        files.push((format!("{}/chat_stamp{:02}_ID.tex", ZIP_DIR, fi), data));
    }
    let out = root.join("out");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let zp = out.join(format!("{}.zip", name));
    let replaced = zp.exists();
    crate::zipw::write_zip(&zp, &files)?;
    let _ = preview_sheet(&pairs).save(out.join(format!("{} - preview.png", name)));
    Ok((zp, files.len(), replaced))
}

/// before -> after pairs on a dark board, 3 pairs per row
fn preview_sheet(pairs: &[(Vec<u8>, Vec<u8>)]) -> image::RgbaImage {
    let per = 3usize;
    let pad = 12u32;
    let s = 2u32;
    let pw = CW as u32 * s * 2 + pad * 3;
    let ph = CH as u32 * s + pad * 2;
    let rows = pairs.len().div_ceil(per).max(1) as u32;
    let mut im = image::RgbaImage::from_pixel(
        pw * per.min(pairs.len().max(1)) as u32,
        ph * rows,
        image::Rgba([43, 47, 54, 255]),
    );
    for (i, (b, a)) in pairs.iter().enumerate() {
        let (ox, oy) = ((i % per) as u32 * pw, (i / per) as u32 * ph);
        for (k, px) in [b, a].iter().enumerate() {
            let bx = ox + pad + k as u32 * (CW as u32 * s + pad);
            for y in 0..CH as u32 * s {
                for x in 0..CW as u32 * s {
                    let o = (((y / s) as usize) * CW + (x / s) as usize) * 4;
                    let al = px[o + 3] as u32;
                    let dst = im.get_pixel_mut(bx + x, oy + pad + y);
                    for c in 0..3 {
                        dst[c] = ((px[o + c] as u32 * al + dst[c] as u32 * (255 - al)) / 255) as u8;
                    }
                }
            }
        }
    }
    im
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sm_test_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn solid(w: u32, h: u32, c: [u8; 4]) -> image::RgbaImage {
        image::RgbaImage::from_pixel(w, h, image::Rgba(c))
    }

    #[test]
    fn clean_name_cases() {
        assert_eq!(clean_name(r"..\..\x"), "....x");
        assert_eq!(clean_name("CON"), "CON");
        assert_eq!(clean_name("a/b"), "ab");
        assert_eq!(clean_name("name..."), "name");
        assert_eq!(clean_name(""), "My Chat Stickers");
        assert_eq!(clean_name("  <>:|?*  "), "My Chat Stickers");
        assert_eq!(clean_name("tab\there"), "tabhere");
        let long = "x".repeat(300);
        assert_eq!(clean_name(&long), "x".repeat(100));
        assert_eq!(clean_name(&format!("{}. b", "a".repeat(98))), "a".repeat(98));
        for bad in ['<', '>', ':', '"', '/', '\\', '|', '?', '*'] {
            assert!(!clean_name(&format!("a{}b", bad)).contains(bad));
        }
    }

    #[test]
    fn bleed_keeps_alpha_and_fills_colour() {
        let mut px = vec![0u8; CW * CH * 4];
        // one opaque red pixel in the middle, everything else clear
        let mid = (CH / 2 * CW + CW / 2) * 4;
        px[mid..mid + 4].copy_from_slice(&[255, 0, 0, 255]);
        let alpha: Vec<u8> = px.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        bleed(&mut px);
        assert_eq!(px.as_chunks::<4>().0.iter().map(|p| p[3]).collect::<Vec<u8>>(), alpha);
        // a clear neighbour took the red
        assert_eq!(&px[mid + 4..mid + 7], &[255, 0, 0]);
        // all clear and all opaque pictures are left alone
        let mut clear = vec![0u8; CW * CH * 4];
        bleed(&mut clear);
        assert!(clear.iter().all(|&b| b == 0));
    }

    #[test]
    fn picture_edges_do_not_fade() {
        // a 1 x 1 picture filling the sticker: every pixel fully red and opaque
        let mut e = Edit::from_image(solid(1, 1, [255, 0, 0, 255]), "p".into(), "p".into());
        let r = e.result().clone();
        assert!(
            r.as_chunks::<4>().0.iter().all(|p| *p == [255, 0, 0, 255]),
            "1x1 picture faded"
        );
        // a thin strip filling the sticker: no pale bands at the top and bottom
        let mut e = Edit::from_image(solid(1024, 10, [0, 0, 255, 255]), "p".into(), "p".into());
        let r = e.result().clone();
        assert!(r.as_chunks::<4>().0.iter().all(|p| p[3] == 255 && p[2] == 255));
        // "show whole picture" leaves the area outside the picture clear
        let mut e = Edit::from_image(solid(100, 10, [0, 255, 0, 255]), "p".into(), "p".into());
        e.set_fit(true);
        let r = e.result().clone();
        assert_eq!(r[3], 0, "corner outside the picture");
        let c = (CH / 2 * CW + CW / 2) * 4;
        assert_eq!(&r[c..c + 4], &[0, 255, 0, 255]);
        // sampling straight: outside is transparent, inside at the very border is the border colour
        let e = Edit::from_image(solid(4, 4, [10, 20, 30, 255]), "p".into(), "p".into());
        assert_eq!(e.sample(-0.01, 2.0), [0.0; 4]);
        assert_eq!(e.sample(4.0, 2.0), [0.0; 4]);
        let s = e.sample(0.0, 0.0);
        assert!((s[3] - 255.0).abs() < 1e-3 && (s[0] - 10.0).abs() < 1e-3);
    }

    #[test]
    fn zoom_at_keeps_the_point_under_the_cursor() {
        let mut e = Edit::from_image(solid(300, 200, [1, 2, 3, 255]), "p".into(), "p".into());
        let pic_point = |e: &Edit, ox: f32, oy: f32| {
            let (dx, dy, s) = e.placement();
            ((ox - dx) / s, (oy - dy) / s)
        };
        for (k, ox, oy) in [(1.5, 10.0, 20.0), (0.5, 100.0, 80.0), (3.0, 60.0, 43.0)] {
            let before = pic_point(&e, ox, oy);
            e.zoom_at(k, ox, oy);
            let after = pic_point(&e, ox, oy);
            assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3);
        }
        e.set_zoom(100.0);
        assert_eq!(e.zoom, 8.0);
        e.set_zoom(0.0);
        assert_eq!(e.zoom, 0.2);
    }

    #[test]
    fn size_check_before_decoding() {
        assert!(check_size(16000, 6000).is_ok());
        assert!(check_size(20000, 200).is_ok());
        assert!(check_size(30000, 30000).is_err());
        assert!(check_size(40000, 10).is_err());
        assert!(check_size(0, 10).is_err());
        assert!(check_size(10001, 10000).is_err());
    }

    #[test]
    fn state_round_trip() {
        let root = tmp("state");
        let src = root.join("my picture.png");
        solid(40, 30, [200, 100, 50, 255]).save(&src).unwrap();
        let mut e = Edit::import(&root, &src).unwrap();
        e.set_fit(true);
        e.zoom_at(1.5, 10.0, 10.0);
        let (zoom, cx, cy) = (e.zoom, e.cx, e.cy);
        let mut edits = BTreeMap::new();
        edits.insert((3, 2), e);
        save_state(&root, &edits, &BTreeMap::new(), "Name").unwrap();
        let st = load_state(&root);
        assert_eq!(st.mod_name, "Name");
        assert!(st.missing.is_empty() && st.bad_copy.is_none());
        let ((k, l), got) = (st.edits[0].0, &st.edits[0].1);
        assert_eq!((k, l), (3, 2));
        assert!(got.fit && (got.zoom - zoom).abs() < 1e-5 && (got.cx - cx).abs() < 1e-3 && (got.cy - cy).abs() < 1e-3);
        assert_eq!(got.pic_name, "my picture.png");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// a 3 x 2 picture with a different colour in every pixel
    fn numbered() -> image::RgbaImage {
        image::RgbaImage::from_fn(3, 2, |x, y| image::Rgba([(x * 10) as u8, (y * 10) as u8, 7, 255]))
    }

    #[test]
    fn turn_and_mirror() {
        let im = numbered();
        let mut e = Edit::from_image(im.clone(), "p.png".into(), "p".into());
        let orig = e.picture().to_vec();
        e.rotate();
        assert_eq!((e.src_w, e.src_h), (2, 3));
        // top-left after a clockwise turn = bottom-left before
        assert_eq!(&e.picture()[..4], &im.get_pixel(0, 1).0);
        for _ in 0..3 {
            e.rotate();
        }
        assert_eq!(e.rot, 0);
        assert_eq!(e.picture(), &orig[..]);
        e.mirror();
        assert_eq!(&e.picture()[..4], &im.get_pixel(2, 0).0);
        e.mirror();
        assert_eq!(e.picture(), &orig[..]);
        // the framing centre follows the picture
        e.cx = 1.0;
        e.cy = 0.5;
        e.rotate();
        assert_eq!((e.cx, e.cy), (1.5, 1.0));
        e.mirror();
        assert_eq!(e.cx, 0.5);
    }

    #[test]
    fn saved_turns_and_mirror_come_back_the_same() {
        let root = tmp("turns");
        let src = root.join("n.png");
        numbered().save(&src).unwrap();
        // turn, mirror, turn: the stored (mirror, turns) pair must rebuild the same picture
        let mut e = Edit::import(&root, &src).unwrap();
        e.rotate();
        e.mirror();
        e.rotate();
        e.zoom_at(1.3, 20.0, 30.0);
        let (px, cx, cy, w) = (e.picture().to_vec(), e.cx, e.cy, e.src_w);
        let mut edits = BTreeMap::new();
        edits.insert((0, 0), e);
        save_state(&root, &edits, &BTreeMap::new(), "T").unwrap();
        let st = load_state(&root);
        let got = &st.edits[0].1;
        assert_eq!(got.picture(), &px[..]);
        assert_eq!(got.src_w, w);
        assert!((got.cx - cx).abs() < 1e-3 && (got.cy - cy).abs() < 1e-3);
        // untouched pictures write no turn / mirror keys (saved work stays the same as before)
        let mut plain = BTreeMap::new();
        plain.insert((0, 1), Edit::import(&root, &src).unwrap());
        save_state(&root, &plain, &BTreeMap::new(), "T").unwrap();
        let text = std::fs::read_to_string(root.join("work").join("state.json")).unwrap();
        assert!(!text.contains("rot") && !text.contains("flip"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn undo_copies_share_finished_previews() {
        let mut e = Edit::from_image(solid(50, 40, [9, 9, 9, 255]), "p.png".into(), "p".into());
        let r = e.result().clone();
        let mut copy = e.clone();
        assert_eq!(copy.version(), e.version());
        assert!(std::ptr::eq(copy.result(), e.result()) || copy.result() == &r);
        e.pan(3.0, 0.0);
        assert_ne!(copy.version(), e.version());
        assert_eq!(copy.result(), &r);
    }

    #[test]
    fn pasted_pictures_are_checked_and_shrunk() {
        let root = tmp("paste");
        let png = |im: image::RgbaImage| {
            let mut v = vec![];
            im.write_to(&mut std::io::Cursor::new(&mut v), image::ImageFormat::Png)
                .unwrap();
            v
        };
        let e = Edit::import_pasted(&root, &png(solid(2000, 500, [1, 2, 3, 255]))).unwrap();
        assert_eq!((e.src_w, e.src_h), (1024, 256));
        assert_eq!(e.pic_name, "pasted picture");
        assert!(root.join("work").join(&e.pic_file).exists());
        // an all-clear bitmap (screenshot without alpha) is made solid
        let e = Edit::import_pasted(&root, &png(solid(4, 4, [50, 60, 70, 0]))).unwrap();
        assert!(e.picture().chunks(4).all(|p| p[3] == 255));
        assert!(Edit::import_pasted(&root, b"not a picture").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// a sheet with sticker 2 filled with one colour, and a copy with some pixels changed
    fn sheets(colour: [u8; 4]) -> (Vec<u8>, Vec<u8>) {
        let mut want = vec![0u8; tex::TW * tex::TH * 4];
        for y in 2 * CH..3 * CH {
            for x in 0..CW {
                want[(y * tex::TW + x) * 4..][..4].copy_from_slice(&colour);
            }
        }
        let got = want.clone();
        (want, got)
    }

    #[test]
    fn a_few_far_off_pixels_at_edges_still_pack_well() {
        // like a real sticker: everything a little off, and 3 single pixels far off (BC7 at a hard clear edge)
        let (want, mut got) = sheets([200, 150, 60, 255]);
        for (i, v) in got.iter_mut().enumerate() {
            if i % 4 != 3 && *v > 0 {
                *v -= 3;
            }
        }
        for x in [0, 40, 119] {
            got[((2 * CH + 5) * tex::TW + x) * 4] = 60;
        }
        assert!(packed_ok(&want, &got, 2).is_ok());
        // the other stickers of the sheet are not looked at
        assert!(packed_ok(&want, &vec![0; want.len()], 0).is_ok());
    }

    #[test]
    fn a_broken_sticker_is_caught() {
        // wrong everywhere (for example garbage blocks)
        let (want, got) = sheets([200, 150, 60, 255]);
        let black = vec![0u8; got.len()];
        assert!(packed_ok(&want, &black, 2).unwrap_err().contains("average difference"));
        // or right on average but with many pixels far off (a stripe of broken blocks: 4 of 86 rows = 4.7 %)
        let mut striped = got.clone();
        for y in 2 * CH + 10..2 * CH + 14 {
            for x in 0..CW {
                striped[(y * tex::TW + x) * 4..][..4].copy_from_slice(&[0, 0, 0, 255]);
            }
        }
        assert!(packed_ok(&want, &striped, 2).is_err());
        // clear pixels do not count
        let (clear, _) = sheets([200, 150, 60, 0]);
        assert!(packed_ok(&clear, &black, 2).is_ok());
    }

    #[test]
    fn friendly_errors() {
        assert!(friendly_error("out\\x.zip.part: Access is denied. (os error 5)").starts_with("Windows refused access"));
        assert!(friendly_error("The process cannot access the file (os error 32)").contains("open in another program"));
        assert_eq!(
            friendly_error("There is not enough space on the disk. (os error 112)"),
            "the disk is full"
        );
        assert_eq!(friendly_error("Something odd (os error 1234)"), "Something odd");
        assert_eq!(friendly_error("plain text"), "plain text");
    }

    #[test]
    fn corrupt_state_is_kept_aside() {
        let root = tmp("corrupt");
        std::fs::create_dir_all(root.join("work")).unwrap();
        std::fs::write(root.join("work").join("state.json"), b"{\"mod_name\": \"Half writ").unwrap();
        let st = load_state(&root);
        let bad = st.bad_copy.expect("bad copy name");
        assert!(st.edits.is_empty());
        assert!(!root.join("work").join("state.json").exists());
        assert_eq!(
            std::fs::read(root.join("work").join(&bad)).unwrap(),
            b"{\"mod_name\": \"Half writ"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_pictures_are_kept_and_saved_back() {
        let root = tmp("missing");
        std::fs::create_dir_all(root.join("work")).unwrap();
        let entries = serde_json::json!({"mod_name": "M", "edits": [
            {"file": 1, "cell": 1, "pic": "pics/gone.png", "name": "gone.png", "fit": false, "zoom": 2.0, "cx": 5.0, "cy": 6.0},
            {"file": 2, "cell": 0, "pic": "../../outside.png", "name": "outside", "fit": false, "zoom": 1.0},
            {"file": 2, "cell": 1, "pic": "C:/Windows/win.ini", "name": "abs", "fit": false, "zoom": 1.0}
        ]});
        std::fs::write(root.join("work").join("state.json"), entries.to_string()).unwrap();
        let st = load_state(&root);
        assert!(st.edits.is_empty());
        assert_eq!(st.missing.len(), 3);
        assert_eq!(st.missing[&(1, 1)].pic_name, "gone.png");
        // saved back unchanged
        save_state(&root, &BTreeMap::new(), &st.missing, "M").unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(root.join("work").join("state.json")).unwrap()).unwrap();
        let list = v["edits"].as_array().unwrap();
        assert_eq!(list.len(), 3);
        assert!(list.contains(&entries["edits"][0]));
        // a new picture on that sticker replaces the missing one
        let src = root.join("new.png");
        solid(8, 8, [1, 1, 1, 255]).save(&src).unwrap();
        let mut edits = BTreeMap::new();
        edits.insert((1, 1), Edit::import(&root, &src).unwrap());
        save_state(&root, &edits, &st.missing, "M").unwrap();
        let st2 = load_state(&root);
        assert_eq!((st2.edits.len(), st2.missing.len()), (1, 2));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cleanup_only_removes_our_unused_copies() {
        let root = tmp("cleanup");
        let pics = root.join("work").join("pics");
        std::fs::create_dir_all(pics.join("456_0.png")).unwrap(); // a folder with our name pattern
        for n in ["123_0.png", "123_1.png", "my photo.png", "123_x.png", "_1.png"] {
            std::fs::write(pics.join(n), b"x").unwrap();
        }
        // no saved work yet: nothing is touched
        assert_eq!(clean_unused_pictures(&root), 0);
        std::fs::write(root.join("work").join("state.json"), b"not json").unwrap();
        assert_eq!(clean_unused_pictures(&root), 0);
        let st = serde_json::json!({"mod_name": "M", "edits": [{"file": 0, "cell": 0, "pic": "pics/123_1.png"}]});
        std::fs::write(root.join("work").join("state.json"), st.to_string()).unwrap();
        assert_eq!(clean_unused_pictures(&root), 1);
        assert!(!pics.join("123_0.png").exists());
        for keep in ["123_1.png", "my photo.png", "123_x.png", "_1.png", "456_0.png"] {
            assert!(pics.join(keep).exists(), "{} was removed", keep);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn second_copy_cannot_take_the_work_folder() {
        let root = tmp("lock");
        let first = lock_work(&root).unwrap();
        assert!(lock_work(&root).is_err());
        drop(first);
        assert!(lock_work(&root).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn huge_and_broken_pictures_are_refused() {
        let root = tmp("pics");
        let p = root.join("huge.png");
        // a 40000 x 1 png: refused from its header (no 160 MB of pixels needed in the test)
        image::GrayImage::new(40000, 1).save(&p).unwrap();
        assert!(load_picture(&p).unwrap_err().contains("too big"));
        std::fs::write(root.join("text.png"), b"hello").unwrap();
        assert!(load_picture(&root.join("text.png")).is_err());
        std::fs::write(root.join("empty.png"), b"").unwrap();
        assert!(load_picture(&root.join("empty.png")).is_err());
        let big = root.join("big.png");
        solid(2000, 500, [9, 9, 9, 255]).save(&big).unwrap();
        let im = load_picture(&big).unwrap();
        assert_eq!((im.width(), im.height()), (1024, 256));
        let _ = std::fs::remove_dir_all(&root);
    }
}
