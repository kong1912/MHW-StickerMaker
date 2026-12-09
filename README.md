# MHW Chat Sticker Maker

**Windows only.** Puts your own pictures on Monster Hunter: World (Iceborne) chat stickers and makes a mod zip. One Windows exe, no other tools.

Download `StickerMaker.exe` from [Releases](https://github.com/kong1912/MHW-StickerMaker/releases). Not affiliated with Capcom.

## Use
1. Start `StickerMaker.exe`. Nothing to unpack: the game's 30 sticker files are built into the exe.
2. Click a sticker on the left (30 sets, 5 stickers each).
3. Drop a picture on the window, or press **Open picture...**. Dropping several pictures fills the next stickers too.
4. Drag to move the picture and scroll to zoom. The faded part around the frame is what gets cut off. **Fill the sticker** crops to cover the sticker, **Show whole picture** keeps all of it. Arrow keys move 1 px (Shift = 5), `+` / `-` zoom, Ctrl+Z / Ctrl+Y undo / redo. Right-click a sticker for more.
5. Type a mod name and press **Make mod zip**. The zip and a before/after preview picture go into the `out` folder (**Show zip** opens it).
6. Install the zip with your mod manager, or copy its `nativePC` folder into the game folder. **How to install** in the app explains both. Only your own game shows the new stickers.

Notes: a sticker is 120 x 86 pixels in the game, so big faces and bold shapes work best. Pictures: png, jpg, webp, bmp; transparency is kept and phone photos are turned upright. Your work is saved in `work` and comes back next time.

## How it works
Each sticker file is 128 x 512, BC7 sRGB, one mip, 0xC0-byte header (65,728 bytes), with 5 stickers of 120 x 86 stacked from the top. The app decodes the game's file, resizes your picture into the sticker cell (box-filtered, premultiplied alpha), and re-encodes only the 4x4 blocks that touch changed stickers with its own BC7 encoder. Every other block keeps the game's bytes. Each written file is read back and checked before the zip is made. The zip holds `nativePC/ui/chat/tex/stamp/chat_stampNN_ID.tex` for the changed sets only.

## Build
Rust 1.88 or newer (GNU or MSVC toolchain), on Windows:

```
cargo build --release
```

The exe is `target/release/StickerMaker.exe` and runs on its own. The game's sticker files in `assets/vanilla` are built into it. A `vanilla` folder next to the exe with valid `chat_stampNN_ID.tex` files is used instead, if present. `vendor/webbrowser` is a small stand-in crate (see its README).

Tests: `cargo test` (unit tests, no game files needed). Before a pull request also run `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`; GitHub Actions runs all of them on every push (`.github/workflows/ci.yml`) and keeps the built exe as a download.

Command-line checks: `--test` (decode all 30 game files and re-pack them; the untouched blocks must stay the same), `--encpng <in.png> --out <out.png>` (BC7 round trip of a 128 x 512 picture), `--loadpic <picture> --out <png>`, and `--shot <png> [--select set,sticker] [--zip] [--size WxH] [--help-window] [--keys ...] [--drop "a.png|b.png"]` (window screenshots for review). `STICKERMAKER_HOME` sets the app folder.

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md) and [CHANGELOG.md](CHANGELOG.md). Design notes are in `docs/`.

## Credits
- The sticker file layout was first documented by eigeen in [mhw-stickers-helper](https://github.com/eigeen/mhw-stickers-helper) (MIT licence); it was checked again against the game's files.
- Licences of the libraries and fonts built into the exe: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
- Includes the game's original chat sticker textures (`assets/vanilla`), (c) Capcom, used only so the tool can rebuild sticker sheets. Not affiliated with Capcom.
