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
    ver: u64,
    cache: Option<(u64, Vec<u8>)>,
    comp: Option<(u64, Vec<u8>)>,
}

impl Clone for Edit {
    /// copy for undo: same picture and framing, fresh version so every preview is redrawn
    fn clone(&self) -> Edit {
        Edit {
            pic_file: self.pic_file.clone(),
            pic_name: self.pic_name.clone(),
            src_w: self.src_w,
            src_h: self.src_h,
            src: self.src.clone(),
            fit: self.fit,
            zoom: self.zoom,
            cx: self.cx,
            cy: self.cy,
            ver: next_ver(),
            cache: None,
            comp: None,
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
    use image::ImageDecoder;
    let open = || -> Result<image::ImageReader<std::io::BufReader<std::fs::File>>, String> {
        image::ImageReader::open(p)
            .map_err(|e| e.to_string())?
            .with_guessed_format()
            .map_err(|e| e.to_string())
    };
    // size first, from the file header only: a small file can hold a huge picture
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
    let mut im = dy.to_rgba8();
    if im.width() == 0 || im.height() == 0 {
        return Err("empty picture".into());
    }
    if im.width().max(im.height()) > MAX_SIDE {
        let k = MAX_SIDE as f32 / im.width().max(im.height()) as f32;
        let (nw, nh) = (
            ((im.width() as f32 * k).round() as u32).max(1),
            ((im.height() as f32 * k).round() as u32).max(1),
        );
        im = image::imageops::resize(&im, nw, nh, image::imageops::FilterType::Lanczos3);
    }
    Ok(im)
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
            ver: next_ver(),
            cache: None,
            comp: None,
        };
        e.reset_view();
        e
    }

    /// copy the picture into the app's work folder (shrunk to 1024 px at most) so the work survives closing the app
    pub fn import(root: &Path, p: &Path) -> Result<Edit, String> {
        let im = load_picture(p)?;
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
        im.save(dir.join(&name))
            .map_err(|e| format!("cannot save a copy: {}", e))?;
        let pic_name = p
            .file_name()
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_default();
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
            self.cache = Some((self.ver, px));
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
            self.comp = Some((self.ver, out));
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
    let mut list: Vec<Value> = edits.iter().map(|((fi, ci), e)| json!({"file": fi, "cell": ci, "pic": e.pic_file, "name": e.pic_name, "fit": e.fit, "zoom": e.zoom, "cx": e.cx, "cy": e.cy})).collect();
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
            let mut worst = 0i32;
            for y in ci * CH..(ci + 1) * CH {
                for x in 0..CW {
                    let o = (y * tex::TW + x) * 4;
                    if rgba[o + 3] > 32 {
                        for c in 0..4 {
                            worst = worst.max((rgba[o + c] as i32 - back.rgba[o + c] as i32).abs());
                        }
                    }
                }
            }
            if worst > 96 {
                return Err(format!(
                    "set {} sticker {} did not pack well (difference {})",
                    fi + 1,
                    ci + 1,
                    worst
                ));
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
