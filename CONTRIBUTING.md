# Contributing

Thanks for helping. Bug reports, ideas and pull requests are all welcome.

## Build

Windows 10 or 11 and Rust 1.88 or newer (GNU or MSVC toolchain):

```
cargo build --release
```

The exe is `target/release/StickerMaker.exe`. No game files are needed: the game's sticker files are in `assets/vanilla` and built into the exe.

## Before you open a pull request

```
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

All three must pass; GitHub Actions runs them on every push and pull request (`.github/workflows/ci.yml`).

- Keep the `.tex` output byte-compatible with the game's files: same 0xC0-byte header, 128 x 512 BC7 sRGB, one mip. Untouched blocks must keep the game's bytes (`StickerMaker.exe --test` checks this).
- Unit tests use data made in the test, not game files.
- One topic per pull request. Describe what changed and how you checked it; for UI changes add a screenshot (`StickerMaker.exe --shot out.png` makes one).
- No new dependencies without a short reason in the pull request.

## Where things are

See [docs/architecture.md](docs/architecture.md) for the full map and data flow.

| Path | What |
|---|---|
| `src/main.rs` | start-up, app folder, crash log, command-line checks (`--test`, `--shot`, ...) |
| `src/gui/` | the window: top bar, sticker list, editor, previews, status bar |
| `src/edit.rs` | one sticker edit (picture + framing), saved work, building the mod zip |
| `src/tex.rs` | reading and writing the game's sticker `.tex` files |
| `src/bc7.rs` | BC7 texture encoder and decoder |
| `src/zipw.rs` | small zip writer |
| `assets/` | the game's sticker files and the app icon |
| `vendor/webbrowser` | small stand-in crate, see its README |
| `docs/` | user guide, architecture, file format, release checklist; `docs/history/` older notes |
| `tools/` | helper scripts (`third_party_licenses.py`) |

## Reporting a bug

Use the bug report form under Issues. Please say your Windows version, what you did, what happened, and attach a screenshot and, if possible, the picture that caused it.
