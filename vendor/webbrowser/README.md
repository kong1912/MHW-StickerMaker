# webbrowser (local stand-in)

`egui-winit` depends on the [`webbrowser`](https://crates.io/crates/webbrowser) crate to open links. The real crate needs extra Windows import libraries (`dlltool`), which the MinGW (GNU) Rust toolchain does not ship, so the build fails there.

This folder is a tiny replacement with the same `open(url)` function, built on `ShellExecuteW` from `shell32`. The main `Cargo.toml` uses it through `[patch.crates-io]`. The app itself never opens a URL.

It is part of this project and under the same MIT licence (see `../../LICENSE`).
