#![windows_subsystem = "windows"]
// The BC7 codec and the pixel loops index several arrays with the same counter; iterator chains would read worse there.
#![allow(clippy::needless_range_loop)]
//! MHW Chat Sticker Maker: put your own pictures on the game's chat stickers and get a mod zip.
// The app uses the Windows file dialog, shell and screen APIs, and the game itself runs on Windows.
#[cfg(not(windows))]
compile_error!("MHW Chat Sticker Maker is a Windows program: build it on Windows (GNU or MSVC toolchain).");

mod bc7;
mod edit;
mod gui;
mod tex;
mod zipw;
use std::path::PathBuf;

pub fn par_map<T: Sync, U: Send>(xs: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let n = std::thread::available_parallelism()
        .map(|x| x.get())
        .unwrap_or(4)
        .clamp(1, 16);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let slots: Vec<std::sync::Mutex<Option<U>>> = (0..xs.len()).map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..n.min(xs.len().max(1)) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= xs.len() {
                    break;
                }
                *slots[i].lock().unwrap() = Some(f(&xs[i]));
            });
        }
    });
    slots.into_iter().map(|s| s.into_inner().unwrap().unwrap()).collect()
}

/// The folder for work\ and out\: STICKERMAKER_HOME if set, else next to the exe. When the exe sits in a folder the
/// app may not write to (Program Files, a read-only share), %APPDATA%\MHW Chat Sticker Maker is used instead.
fn app_dir() -> PathBuf {
    if let Ok(v) = std::env::var("STICKERMAKER_HOME") {
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or(PathBuf::from("."));
    let appdata = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("MHW Chat Sticker Maker"));
    pick_app_dir(exe_dir, appdata, can_write)
}

fn pick_app_dir(exe_dir: PathBuf, appdata: Option<PathBuf>, writable: impl Fn(&std::path::Path) -> bool) -> PathBuf {
    // work already saved next to the exe stays in use
    if exe_dir.join("work").is_dir() || writable(&exe_dir) {
        return exe_dir;
    }
    match appdata {
        Some(a) if std::fs::create_dir_all(&a).is_ok() => a,
        _ => exe_dir,
    }
}

/// can a file be made in this folder (tried with a small file that is removed again)
fn can_write(dir: &std::path::Path) -> bool {
    let t = dir.join(format!(".write_test_{}", std::process::id()));
    let ok = std::fs::write(&t, b"").is_ok();
    let _ = std::fs::remove_file(&t);
    ok
}

static ICON_PNG: &[u8] = include_bytes!("../assets/app_icon.png");

/// on a crash, write what happened to crash.log in the app folder, so a bug report can include it
fn log_crashes() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let text = format!(
            "MHW Chat Sticker Maker {} crashed (unix time {}):\n{}\n\n",
            env!("CARGO_PKG_VERSION"),
            when,
            info
        );
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(app_dir().join("crash.log"))
        {
            use std::io::Write;
            let _ = f.write_all(text.as_bytes());
        }
        default(info);
    }));
}

fn main() {
    log_crashes();
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    if let Some(inp) = get("--encpng") {
        // quality check: encode a 128 x 512 picture with our encoder, write the decoded result
        let im = image::open(&inp).unwrap().to_rgba8();
        let blocks = tex::encode_changed(&vec![0u8; 65536], im.as_raw(), &vec![true; tex::TH], 1);
        image::RgbaImage::from_raw(128, 512, tex::decode(&blocks))
            .unwrap()
            .save(get("--out").unwrap())
            .unwrap();
        return;
    }
    if let Some(inp) = get("--loadpic") {
        // check: read a picture the way the app does (turned upright, at most 1024 px) and write it out
        match edit::load_picture(std::path::Path::new(&inp)) {
            Ok(im) => {
                let _ = im.save(get("--out").unwrap_or("loadpic.png".into()));
            }
            Err(e) => {
                unsafe {
                    AttachConsole(u32::MAX);
                }
                println!("{}", e);
            }
        }
        return;
    }
    if a.iter().any(|x| x == "--test") {
        unsafe {
            AttachConsole(u32::MAX);
        }
        std::process::exit(selftest(&app_dir()));
    }
    let shot = get("--shot").map(PathBuf::from);
    let sel = get("--select").and_then(|s| {
        let v: Vec<usize> = s.split(',').filter_map(|x| x.parse().ok()).collect();
        if v.len() == 2 {
            Some((v[0], v[1]))
        } else {
            None
        }
    });
    let shot_zip = a.iter().any(|x| x == "--zip");
    let icon = image::load_from_memory(ICON_PNG).unwrap().to_rgba8();
    let mut vp = eframe::egui::ViewportBuilder::default();
    if shot.is_some() {
        vp = vp.with_position([-20000.0, 0.0]).with_taskbar(false).with_active(false);
    }
    // fit the window to the screen's free area (in Windows "scaled" units), so small or zoomed screens still show the bottom bar
    let (sw, sh) = work_area();
    let mut size = [1340f32.min(sw - 24.0).max(640.0), 880f32.min(sh - 48.0).max(480.0)];
    // --size WxH (review pictures): pretend to be a smaller screen
    if let Some(v) = get("--size") {
        let w: Vec<f32> = v.split('x').filter_map(|x| x.parse().ok()).collect();
        if w.len() == 2 {
            size = [w[0], w[1]];
        }
    }
    let min = [960f32.min(size[0]), 620f32.min(size[1])];
    let help = a.iter().any(|x| x == "--help-window");
    let keys = get("--keys");
    let drop = get("--drop");
    let todo = get("--do");
    let opts = eframe::NativeOptions {
        viewport: vp
            .with_title("MHW Chat Sticker Maker")
            .with_inner_size(size)
            .with_min_inner_size(min)
            .with_icon(std::sync::Arc::new(eframe::egui::IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            })),
        centered: shot.is_none(),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "MHW Chat Sticker Maker",
        opts,
        Box::new(move |cc| {
            let mut app = gui::App::new(cc, app_dir(), shot, shot_zip);
            if let Some((f, c)) = sel {
                gui::set_shot_selection(&mut app, f, c);
            }
            if help {
                gui::set_shot_help(&mut app);
            }
            if let Some(k) = &keys {
                gui::set_shot_keys(&mut app, k);
            }
            if let Some(d) = &drop {
                gui::set_shot_drop(&mut app, d);
            }
            if let Some(d) = &todo {
                gui::set_shot_do(&mut app, d);
            }
            Ok(Box::new(app))
        }),
    );
}

/// free screen area (without the taskbar) in Windows "scaled" units (96 per inch)
fn work_area() -> (f32, f32) {
    let mut r = [0i32; 4];
    let ok = unsafe { SystemParametersInfoW(0x30, 0, r.as_mut_ptr() as *mut std::ffi::c_void, 0) } != 0;
    if !ok {
        return (1340.0 + 24.0, 880.0 + 48.0);
    }
    let dpi = unsafe { GetDpiForSystem() }.max(96) as f32;
    (((r[2] - r[0]) as f32) * 96.0 / dpi, ((r[3] - r[1]) as f32) * 96.0 / dpi)
}

/// command-line check: decode every game file, re-pack one sticker per set from its own pixels, check sizes
fn selftest(root: &std::path::Path) -> i32 {
    let mut bad = 0;
    println!("tables ok: {}", bc7::tables_ok());
    let (game, from_disk) = tex::load_vanilla(root);
    println!(
        "game files: {} from the vanilla folder, {} built in",
        from_disk,
        30 - from_disk
    );
    for i in 0..30 {
        if let Err(e) = tex::read(tex::embedded(i)) {
            println!("built-in set {:2}: {}", i + 1, e);
            bad += 1;
        }
    }
    for (i, t) in game.iter().enumerate() {
        let mut dirty = vec![false; tex::TH];
        for y in 0..tex::CH {
            dirty[y] = true;
        }
        let nb = tex::encode_changed(&t.blocks, &t.rgba, &dirty, 1);
        let same_rest = nb[22 * 32 * 16..] == t.blocks[22 * 32 * 16..];
        if !same_rest {
            bad += 1;
        }
        // colour kept under fully transparent pixels? (yes = the game uses plain alpha, so filling it in is safe)
        let (mut n0, mut lit) = (0, 0);
        // semi-clear pixels brighter than their alpha = plain (not premultiplied) alpha
        let (mut semi, mut bright) = (0, 0);
        for p in t.rgba.as_chunks::<4>().0 {
            if p[3] == 0 {
                n0 += 1;
                if p[0] as u32 + p[1] as u32 + p[2] as u32 > 24 {
                    lit += 1;
                }
            } else if p[3] < 200 {
                semi += 1;
                if p[0].max(p[1]).max(p[2]) as u32 > p[3] as u32 + 24 {
                    bright += 1;
                }
            }
        }
        println!("set {:2}: ok, untouched blocks kept: {}, clear pixels {} (with colour {}), semi-clear {} (brighter than alpha {})", i + 1, same_rest, n0, lit, semi, bright);
    }
    println!("{}", if bad == 0 { "ALL OK" } else { "PROBLEMS" });
    if bad == 0 {
        0
    } else {
        1
    }
}

#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(pid: u32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, pv: *mut std::ffi::c_void, win_ini: u32) -> i32;
    fn GetDpiForSystem() -> u32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_folder_falls_back_to_appdata_when_the_exe_folder_is_read_only() {
        let base = std::env::temp_dir().join(format!("sm_appdir_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (exe, ad) = (base.join("exe"), base.join("appdata").join("MHW Chat Sticker Maker"));
        std::fs::create_dir_all(&exe).unwrap();
        assert_eq!(pick_app_dir(exe.clone(), Some(ad.clone()), |_| true), exe);
        assert!(can_write(&exe));
        // read-only exe folder: %APPDATA% is made and used
        assert_eq!(pick_app_dir(exe.clone(), Some(ad.clone()), |_| false), ad);
        assert!(ad.is_dir());
        // no %APPDATA%: stay next to the exe (saving then reports the problem)
        assert_eq!(pick_app_dir(exe.clone(), None, |_| false), exe);
        // work already next to the exe keeps being used
        std::fs::create_dir_all(exe.join("work")).unwrap();
        assert_eq!(pick_app_dir(exe.clone(), Some(ad), |_| false), exe);
        let _ = std::fs::remove_dir_all(&base);
    }
}
