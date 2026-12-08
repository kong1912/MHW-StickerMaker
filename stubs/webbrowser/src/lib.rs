//! Local stand-in for the `webbrowser` crate (NPCSwapper build): opens a URL with ShellExecuteW (shell32).
use std::io;
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(hwnd: isize, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
}
fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }
pub fn open(url: &str) -> io::Result<()> {
    let (op, f) = (w("open"), w(url));
    let r = unsafe { ShellExecuteW(0, op.as_ptr(), f.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
    if r > 32 { Ok(()) } else { Err(io::Error::new(io::ErrorKind::Other, "ShellExecuteW failed")) }
}
