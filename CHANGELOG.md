# Changelog

All notable changes to MHW Chat Sticker Maker. Dates are UTC.

## 1.0.0 - 2026-12-09

First public version.

### Added
- Put your own pictures on any of the 150 chat stickers (30 sets x 5) of Monster Hunter: World (Iceborne) and make a mod zip (`nativePC/ui/chat/tex/stamp/chat_stampNN_ID.tex`).
- The game's 30 sticker files are built into the exe: nothing to unpack. A valid `vanilla` folder next to the exe is used instead, if present.
- Framing editor: drag to move, scroll to zoom, "Fill the sticker" / "Show whole picture", arrow keys and `+` / `-`, undo / redo, before / after and real-size previews.
- Own BC7 encoder: only the blocks that touch changed stickers are re-encoded, every other block keeps the game's bytes; each written file is read back and checked.
- Phone photos are turned upright (EXIF); transparency is kept, with colour filled in under clear pixels.
- Work is saved in `work\` and comes back next time.
- Big pictures are checked from the file header first (more than 100 megapixels or 32768 px a side is refused) and opened on a worker thread with progress.
- A saved-work file that cannot be read is kept as `state.json.bad-<time>`; stickers whose picture is missing are kept and saved back; a second copy of the app on the same work folder is refused cleanly.
- Unit tests, `cargo fmt` / `clippy` clean, and CI on Windows.
