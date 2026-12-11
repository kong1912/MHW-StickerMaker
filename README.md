# MHW Chat Sticker Maker

**Windows only.** Puts your own pictures on Monster Hunter: World (Iceborne) chat stickers and makes a mod zip. One Windows exe, no other tools.

Download the zip from [Releases](https://github.com/kong1912/MHW-StickerMaker/releases), unzip it and run `StickerMaker.exe`. Not affiliated with Capcom.

![The main window](docs/images/main-window.png)

## Use
1. Start `StickerMaker.exe`. Nothing to unpack: the game's 30 sticker files are built into the exe.
2. Click a sticker on the left (30 sets, 5 stickers each).
3. Drop a picture on the window, press **Open picture...**, or paste one with **Ctrl+V** (a picture copied in a browser or chat, a screenshot, or picture files copied in Explorer). Several pictures fill the next stickers too.
4. Drag to move the picture and scroll to zoom. The faded part around the frame is what gets cut off. **Fill the sticker** crops to cover the sticker, **Show whole picture** keeps all of it, **Turn** and **Mirror** turn or flip it. Arrow keys move 1 px (Shift = 5), `+` / `-` zoom, Ctrl+Z / Ctrl+Y undo / redo. Right-click a sticker for more.
5. Type a mod name and press **Make mod zip**. The zip and a before/after preview picture go into the `out` folder (**Show zip** opens it).
6. Install the zip with your mod manager, or copy its `nativePC` folder into the game folder. **How to install** in the app explains both. Only your own game shows the new stickers.

The [user guide](docs/user-guide.md) has every feature, tips and a FAQ.

Notes: a sticker is 120 x 86 pixels in the game, so big faces and bold shapes work best. Pictures: png, jpg, webp, bmp; transparency is kept and phone photos are turned upright. Your work is saved in `work` next to the exe and comes back next time (if that folder is read-only, in `%APPDATA%\MHW Chat Sticker Maker`). Without a mouse: Tab into the sticker list, the arrow keys pick a sticker, Esc goes back to moving the picture.

## How it works
The app changes only the stickers you edit and keeps every other byte of the game's files. See [docs/tex-format.md](docs/tex-format.md) for the file layout and [docs/architecture.md](docs/architecture.md) for the code.

## Build
Rust 1.88 or newer (GNU or MSVC toolchain), on Windows:

```
cargo build --release
```

The exe is `target/release/StickerMaker.exe` and runs on its own. The game's sticker files in `assets/vanilla` are built into it. A `vanilla` folder next to the exe with valid `chat_stampNN_ID.tex` files is used instead, if present. `vendor/webbrowser` is a small stand-in crate (see its README).

Tests: `cargo test` (unit tests, no game files needed). Before a pull request also run `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`; GitHub Actions runs all of them on every push (`.github/workflows/ci.yml`) and keeps the built exe as a download.

Command-line checks: `--test` (decode all 30 game files and re-pack them; the untouched blocks must stay the same), `--encpng <in.png> --out <out.png>` (BC7 round trip of a 128 x 512 picture), `--loadpic <picture> --out <png>`, and `--shot <png> [--select set,sticker] [--zip] [--size WxH] [--help-window] [--keys ...] [--drop "a.png|b.png"] [--do paste,turn,mirror]` (window screenshots for review). `STICKERMAKER_HOME` sets the app folder. If the app crashes it writes `crash.log` in the app folder.

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md) and [CHANGELOG.md](CHANGELOG.md). Docs: [user guide](docs/user-guide.md), [architecture](docs/architecture.md), [file format](docs/tex-format.md), [releasing](docs/releasing.md); older design notes in `docs/history/`.

## Credits
- The sticker file layout was first documented by eigeen in [mhw-stickers-helper](https://github.com/eigeen/mhw-stickers-helper) (MIT licence); it was checked again against the game's files.
- Licences of the libraries and fonts built into the exe: [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).
- Includes the game's original chat sticker textures (`assets/vanilla`), (c) Capcom, used only so the tool can rebuild sticker sheets. Not affiliated with Capcom.
