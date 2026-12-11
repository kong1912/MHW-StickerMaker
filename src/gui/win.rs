//! Windows calls: open a folder or file in Explorer, the "Open" dialog for pictures, and reading the clipboard.
use std::path::{Path, PathBuf};

/// Explorer window with `p` picked
pub fn show_in_explorer(p: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", p.display()))
        .spawn();
}

#[link(name = "shell32")]
extern "system" {
    #[allow(clippy::too_many_arguments)]
    fn ShellExecuteW(
        h: *mut std::ffi::c_void,
        op: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> *mut std::ffi::c_void;
}

/// open a folder (or file) the way a double-click would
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
#[link(name = "user32")]
extern "system" {
    fn GetActiveWindow() -> *mut std::ffi::c_void;
    fn GetKeyState(key: i32) -> i16;
    fn OpenClipboard(owner: *mut std::ffi::c_void) -> i32;
    fn CloseClipboard() -> i32;
    fn GetClipboardData(format: u32) -> *mut std::ffi::c_void;
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalLock(h: *mut std::ffi::c_void) -> *const u8;
    fn GlobalUnlock(h: *mut std::ffi::c_void) -> i32;
    fn GlobalSize(h: *mut std::ffi::c_void) -> usize;
}
#[link(name = "shell32")]
extern "system" {
    fn DragQueryFileW(drop: *mut std::ffi::c_void, i: u32, buf: *mut u16, len: u32) -> u32;
}

/// is the key down right now (Windows virtual-key code)
pub fn key_down(vk: i32) -> bool {
    unsafe { GetKeyState(vk) < 0 }
}

/// what the clipboard holds that the app can use
pub enum Clip {
    /// files copied in Explorer
    Files(Vec<PathBuf>),
    /// a copied picture, as PNG or BMP file bytes
    Picture(Vec<u8>),
    Nothing,
}

const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;

pub fn read_clipboard() -> Clip {
    unsafe {
        if OpenClipboard(GetActiveWindow()) == 0 {
            return Clip::Nothing;
        }
        let clip = read_open_clipboard();
        CloseClipboard();
        clip
    }
}

/// bytes of one clipboard format (the clipboard must be open)
unsafe fn clipboard_bytes(format: u32) -> Option<Vec<u8>> {
    let h = GetClipboardData(format);
    if h.is_null() {
        return None;
    }
    let p = GlobalLock(h);
    if p.is_null() {
        return None;
    }
    let v = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
    GlobalUnlock(h);
    Some(v)
}

unsafe fn read_open_clipboard() -> Clip {
    let h = GetClipboardData(CF_HDROP);
    if !h.is_null() {
        let n = DragQueryFileW(h, u32::MAX, std::ptr::null_mut(), 0);
        let mut files = vec![];
        for i in 0..n {
            let len = DragQueryFileW(h, i, std::ptr::null_mut(), 0);
            let mut buf = vec![0u16; len as usize + 1];
            DragQueryFileW(h, i, buf.as_mut_ptr(), buf.len() as u32);
            files.push(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])));
        }
        if !files.is_empty() {
            return Clip::Files(files);
        }
    }
    // browsers and chat apps put a PNG (keeps transparency); screenshots only a bitmap
    let png: Vec<u16> = "PNG".encode_utf16().chain(Some(0)).collect();
    let fmt = RegisterClipboardFormatW(png.as_ptr());
    if let Some(d) = clipboard_bytes(fmt).filter(|d| d.starts_with(b"\x89PNG")) {
        return Clip::Picture(d);
    }
    match clipboard_bytes(CF_DIB).and_then(|d| dib_to_bmp(&d)) {
        Some(b) => Clip::Picture(b),
        None => Clip::Nothing,
    }
}

/// a clipboard bitmap (BITMAPINFO + pixels) as the bytes of a .bmp file
pub fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |o: usize| Some(u32::from_le_bytes(dib.get(o..o + 4)?.try_into().ok()?));
    let header = u32_at(0)? as usize;
    let bits = u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?) as usize;
    let compression = u32_at(16)?;
    let used = u32_at(32)? as usize;
    if header < 40 || header > dib.len() {
        return None;
    }
    // colour masks follow a plain 40-byte header when the pixels use them (BI_BITFIELDS)
    let masks = if header == 40 && compression == 3 { 12 } else { 0 };
    let colours = if bits <= 8 && used == 0 { 1 << bits } else { used };
    let palette = colours * 4;
    let offset = 14 + header + masks + palette;
    if offset - 14 > dib.len() {
        return None;
    }
    let mut v = Vec::with_capacity(14 + dib.len());
    v.extend_from_slice(b"BM");
    v.extend_from_slice(&((14 + dib.len()) as u32).to_le_bytes());
    v.extend_from_slice(&[0; 4]);
    v.extend_from_slice(&(offset as u32).to_le_bytes());
    v.extend_from_slice(dib);
    Some(v)
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(p: *mut OpenFileNameW) -> i32;
}

/// the picked pictures, or nothing if the dialog was cancelled
pub fn open_dialog() -> Vec<PathBuf> {
    let filter: Vec<u16> = "Pictures (png, jpg, webp, bmp)\0*.png;*.jpg;*.jpeg;*.webp;*.bmp\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title: Vec<u16> = "Pick one or more pictures\0".encode_utf16().collect();
    let mut buf = vec![0u16; 65536];
    let mut o = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: unsafe { GetActiveWindow() }, // the dialog belongs to the app window: it opens in front of it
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
    // one file: the full path; several: the folder, then the file names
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_dialog_struct_has_the_windows_size() {
        // OPENFILENAMEW is 152 bytes on 64-bit Windows; a wrong layout would crash the dialog
        assert_eq!(std::mem::size_of::<OpenFileNameW>(), 152);
    }

    #[test]
    fn clipboard_bitmap_becomes_a_readable_bmp() {
        // 2 x 1 picture, 24 bits, bottom-up rows padded to 4 bytes: blue, red
        let mut dib = vec![];
        for v in [40u32, 2, 1] {
            dib.extend_from_slice(&v.to_le_bytes());
        }
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&24u16.to_le_bytes());
        dib.extend_from_slice(&[0; 24]);
        dib.extend_from_slice(&[255, 0, 0, 0, 0, 255, 0, 0]);
        let bmp = dib_to_bmp(&dib).unwrap();
        let im = image::load_from_memory(&bmp).unwrap().to_rgba8();
        assert_eq!(im.dimensions(), (2, 1));
        assert_eq!(im.get_pixel(0, 0).0, [0, 0, 255, 255]);
        assert_eq!(im.get_pixel(1, 0).0, [255, 0, 0, 255]);
        assert!(dib_to_bmp(&[1, 2, 3]).is_none());
    }
}
