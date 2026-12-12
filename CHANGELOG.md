# Changelog

All notable changes to MHW Chat Sticker Maker. Dates are UTC.

## 1.1.2 - 2026-12-13

### Fixed
- Undo after putting a picture on a sticker whose picture was missing now brings the "missing picture" sticker back, instead of dropping it from the saved work.
- A paste or open that fails no longer clears Redo (or the oldest Undo step).
- When several files are dropped or pasted and one of them is not a picture, it no longer uses up a sticker: the next good picture goes there, and no file is left out with an empty "Could not open" message.
- If the work folder cannot be used (for example the app sits in a folder Windows will not let it change), the app now says so, instead of claiming another window is open.
- A folder dropped or pasted by mistake says "this is a folder, not a picture".
- Very long mod names are shortened to 100 characters, so the zip can always be written.

## 1.1.1 - 2026-12-11

### Fixed
- "Could not make the zip: ... did not pack well" for good stickers. The check after packing stopped the zip when a single pixel moved a lot, which the game's compressed format (BC7) does now and then at hard transparent edges (Microsoft's TexConv does too). It now stops only when a sticker is really broken: an average difference above 20 (good stickers are about 1-4), or more than 2 % of its pixels far off.

## 1.1.0 - 2026-12-11

### Added
- Paste with Ctrl+V (or right-click a sticker, **Paste picture**): a picture copied in a browser or chat app, a screenshot, or picture files copied in Explorer.
- **Turn** (quarter turn to the right) and **Mirror** buttons. Both are saved with your work.
- Keyboard use of the sticker list: Tab into it, the arrow keys move between stickers and pick them, Esc goes back to moving the picture. Every button shows a focus ring.
- If the exe folder is read-only, work and zips go to `%APPDATA%\MHW Chat Sticker Maker`.
- A crash writes `crash.log` in the app folder, for bug reports.
- New app icon: the thumbs-up hunter from Set 1.

### Changed
- Colours meet WCAG AA contrast (title bar, picked options, "changed" counts, missing-picture notes); the changed mark has a tick, so it does not rest on colour alone.
- Plain status messages go away after 12 seconds; problems stay, in bold, until **OK** is pressed.
- Error messages use plain words instead of Windows error codes.
- The Open dialog belongs to the app window; the "already open" screen has the app's look.
- Keys no longer act on the picture while the help window or a right-click menu is open; Ctrl + / - is left to the window zoom.
- Undo steps share pictures and previews, so they cost almost no memory.

### Not changed
- Zips: for the same pictures and framing the zip is byte-for-byte the same as 1.0.0. Saved work from 1.0.0 opens as before.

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
