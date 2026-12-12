# Architecture

A small Rust program with one window (egui / eframe) and no runtime downloads. The game's sticker files are built into the exe. Windows only.

## Source map

```
src/
  main.rs          start-up, window size, command-line checks (--test, --shot, --encpng, --loadpic)
  edit.rs          one sticker edit (picture + framing), saved work, building the mod zip
  tex.rs           reading / writing the game's sticker .tex files, built-in copies of them
  bc7.rs           BC7 decoder (all modes) and encoder (modes 1, 3, 5, 6, 7)
  zipw.rs          small zip writer (deflate via miniz_oxide), read back before it is put in place
  gui/
    mod.rs         App state and what it does: open work, undo / redo, open pictures, make zip; one frame
    style.rs       colours, fonts, the shared button, every layout size (style::layout)
    top_bar.rs     title bar and the "How to install" window
    sticker_list.rs  30 sets x 5 thumbnails, marks, tooltips, right-click menu
    editor_canvas.rs tool rows, framing canvas (drag / wheel), zoom row
    previews.rs    before / after and real-size previews
    status_bar.rs  mod name, Make mod zip, status line
    input.rs       keyboard, dropped files, drop overlay
    textures.rs    GPU textures for stickers, pictures, checkerboard
    shot.rs        --shot review mode (scripted screenshots)
    win.rs         Windows calls: Open dialog, Explorer, ShellExecute, reading the clipboard
assets/            the game's 30 sticker files (Capcom) and the app icon
vendor/webbrowser  stand-in for the webbrowser crate (see its README)
tools/             helper scripts (licence list for releases)
```

## From picture to mod zip

```
picture file
  │  edit::load_picture: size check from the header, decode (image crate, 512 MB limit), EXIF turn
  ▼
Edit (work\pics copy, ≤1024 px, RGBA) + framing (fit / zoom / centre)
  │  Edit::result: box-filtered resample into 120 x 86, premultiplied while averaging, then bleed
  ▼
120 x 86 sticker (RGBA)
  │  edit::paste into the decoded 128 x 512 game picture of its set
  │  tex::encode_changed: BC7-encode only the block rows of changed stickers (threads: main::par_map)
  ▼
.tex bytes = game header + blocks
  │  tex::read again + compare with what was meant (build_mod, packed_ok: a sticker fails only if its average
  │  difference is over 20 or more than 2 % of its pixels are off by more than 96; BC7 moves a few single pixels
  │  at hard transparent edges, which is normal)
  ▼
out\<name>.zip (zipw, read back first) + out\<name> - preview.png
```

The "After" preview uses the same path (`Edit::compressed`), so what you see is what the zip holds. Results are cached per edit version: a change makes a new version, and the previews are redrawn from it. The picture and the cached results sit behind `Arc`, so an undo step (a copy of all edits, plus the missing-picture entries so they come back together) costs almost nothing and undoing shows the cached previews again.

**Turn** and **Mirror** (`Edit::rotate`, `Edit::mirror`) change the picture in memory and move the framing centre with it. The copy in `work\pics` stays as it was; `state.json` stores the turns and the mirror and applies them again on load (mirror first, then the turns).

**Paste** (`App::paste`, `win::read_clipboard`): files copied in Explorer (`CF_HDROP`) go the same way as dropped files; a copied picture comes as PNG bytes or a bitmap (`CF_DIB`, turned into `.bmp` bytes) and is read by `edit::load_picture_bytes` with the same size checks as a file. Windows does not pass Ctrl+V on as a key when the clipboard holds no text, so `input.rs` reads the key state itself.

Pictures are opened on a worker thread (`App::put_pictures`, `poll_loading`) so the window stays usable. A counter shows progress in the status line.

## Saved work

Everything lives next to the exe, or in `STICKERMAKER_HOME` if that is set. If the exe folder is read-only (and holds no `work` folder yet), `%APPDATA%\MHW Chat Sticker Maker` is used (`main.rs`, `pick_app_dir`):

```
work\state.json        mod name + one entry per changed sticker: set, sticker, picture file, name, fit, zoom, centre,
                       and "rot" (quarter turns) / "flip" only when used
work\pics\<time>_<n>.png  the app's copies of your pictures
work\.lock             held open without sharing while the app runs: a second copy of the app sees it and shows "already open";
                       any other error (folder not writable) shows "The work folder cannot be used" with the reason
out\                   zips and preview sheets
crash.log              written only if the app crashes (panic message and place)
```

- `state.json` is written to `state.json.part` first, then renamed, so a crash never leaves half a file.
- A file that can't be read is renamed to `state.json.bad-<seconds>`. It is never overwritten.
- Entries whose picture is missing are kept as they are and written back on every save. They show an orange "!".
- On start, picture copies that no entry names are deleted, but only when `state.json` was read fine.
- Saving happens half a second after the last change, never mid-drag, and once more on exit.

## Tests and CI

- `cargo test` runs 36 unit tests: BC7 tables, modes and error bounds; tex read/write and malformed files (made-up data); only changed rows re-encoded; resampling, bleed and zoom; turn and mirror (and their save round trip); pasted pictures and clipboard bitmaps; plain error text; picture size limits; saved work (round trip, corrupt file, missing pictures, clean-up, work-folder lock); the app-folder fallback; the Open dialog struct size; zip CRC and read-back; the pack check (a few far-off edge pixels pass, broken stickers are caught); and app-level undo / paste cases (a failed paste keeps Redo, Undo brings back a missing-picture sticker, a broken file takes no sticker; `App::with_ctx` builds the app without a window). They need no game files.
- `StickerMaker.exe --test` decodes the 30 built-in game files, re-packs one sticker per set from its own pixels, and checks that untouched blocks keep the game's bytes and that sizes match. It prints `ALL OK`.
- `--shot <png>` with `--select`, `--keys`, `--drop`, `--do paste,turn,mirror`, `--zip`, `--size` and `--help-window` makes repeatable window screenshots. They were used to check that refactors change no pixels. The review window counts as focused, so keyboard focus (Tab) shows in them.
- `.github/workflows/ci.yml` runs on windows-latest for every push and pull request: `cargo fmt --check`, build, test, `clippy -D warnings`, the self-test, and it uploads the built exe.

## Why a stand-in webbrowser crate

eframe depends on `webbrowser`, and the real crate needs `dlltool` with the GNU toolchain. The app never opens web links, so `vendor/webbrowser` is a tiny MIT stand-in, used through `[patch.crates-io]` in `Cargo.toml`.
