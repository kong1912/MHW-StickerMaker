# User guide

![The main window](images/main-window.png)

MHW Chat Sticker Maker puts your own pictures on the chat stickers of Monster Hunter: World (Iceborne) and makes a mod zip. It runs on Windows 10 and 11. It is a single exe that needs nothing else installed, not even the game files.

## Start

1. Download `MHW-StickerMaker-vX.Y.Z.zip` from [Releases](https://github.com/kong1912/MHW-StickerMaker/releases) and unzip it into its own folder, for example `Documents\StickerMaker`.
2. Run `StickerMaker.exe`. If Windows says "Windows protected your PC", click **More info**, then **Run anyway** (see [FAQ](#windows-protected-your-pc)).

The app keeps your work in a `work` folder next to the exe and puts the zips it makes in an `out` folder there. If it may not write there (for example in Program Files), it uses `%APPDATA%\MHW Chat Sticker Maker` instead; **Open output folder** always shows where the zips are.

## The window

- **Left:** the game's 30 sticker sets with 5 stickers each. A green dot with a tick marks a sticker you changed. "3 changed" under a set name counts them. Sets 28 to 30 are blank in the game files and may not show up in the game.
- **Right:** the editor for the sticker you picked, with before and after previews and a real-size row.
- **Bottom:** the mod name, **Make mod zip**, and a status line that tells you what just happened. Plain messages go away after a few seconds; problems stay in bold red until you press **OK** next to them.

## Put a picture on a sticker

1. Click a sticker on the left.
2. Drop a picture on the window, or press **Open picture...**. PNG, JPG, WebP and BMP work.
3. Or paste it with **Ctrl+V**: a picture copied in a browser or chat app ("Copy image"), a screenshot (Win+Shift+S), or picture files copied in Explorer.
4. To fill several stickers at once, drop, open or paste several pictures. The first goes on the sticker you picked, and the rest go on the stickers after it, in order.

Right-click a sticker for **Open picture for this sticker...**, **Paste picture (Ctrl+V)** and **Use the game's sticker** (takes your picture off again).

Large photos are opened in the background with a progress count. Pictures larger than 100 megapixels, or wider or taller than 32768 pixels, are refused. Phone photos are turned upright. The app keeps its own copy of each picture (at most 1024 px on a side) in `work\pics`, so you can move or delete the original afterwards.

## Frame the picture

The big area shows your picture with the sticker frame on top. The faded part outside the frame is what gets cut off.

| To | Do this |
|---|---|
| Move the picture | Drag it, or use the arrow keys (1 pixel; hold Shift for 5) |
| Zoom | Scroll the mouse wheel over the picture, use the Zoom slider, or press `+` / `-` |
| Cover the whole sticker | **Fill the sticker** (crops the sides that stick out) |
| Fit the whole picture in | **Show whole picture** (the rest of the sticker stays see-through) |
| Turn it a quarter turn to the right | **Turn** |
| Flip it left to right | **Mirror** |
| Start over | **Centre again** (100 % zoom, centred) |
| Undo / redo | **Undo** / **Redo**, or Ctrl+Z / Ctrl+Y |

**Turn** and **Mirror** change only how the picture sits on the sticker. Here the arrow picture was turned once and mirrored:

![A picture turned and mirrored](images/turn-mirror.png)

### Without a mouse

Press **Tab** until a ring shows around a sticker in the list, then use the arrow keys to move between stickers: the one with the ring is picked. **Esc** takes the ring away, and the arrow keys move the picture again. Tab also reaches every button, and Enter or Space presses it.

**After (as the game will show it)** is the real result: the sticker packed the same way as in the zip. **Real size** shows it at 120 x 86 pixels, the size it has in the game, on a dark and a light background.

Transparent pictures stay transparent. The checkerboard shows the see-through parts:

![A picture with a transparent background](images/transparent-picture.png)

## Make the mod zip

1. Type a **Mod name**. It becomes the zip's name (characters Windows doesn't allow in file names are left out, and it is cut to 100 characters).
2. Press **Make mod zip**. The app builds the changed sticker files, checks each one, and writes:
   - `out\<mod name>.zip`: the mod
   - `out\<mod name> - preview.png`: a before/after sheet of every changed sticker
3. **Show zip** opens the `out` folder with the zip selected.

Making the zip again with the same name replaces the old zip.

## Install it in the game

The app never touches the game or your mod manager. Press **How to install** for the same steps inside the app:

![How to install](images/how-to-install.png)

- **Mod manager (easiest):** add the zip in your mod manager like any other Monster Hunter World mod, then turn it on.
- **By hand:** open the zip and copy its `nativePC` folder into the game folder (the one with `MonsterHunterWorld.exe`). Choose to merge the folders if Windows asks.

**To remove it:** turn the mod off in the mod manager, or delete the `chat_stampNN_ID.tex` files from `nativePC\ui\chat\tex\stamp` in the game folder.

## Tips for good stickers

- A sticker is only **120 x 86 pixels** in the game. Check the **Real size** row: what you can't read there, nobody can read in the game.
- Big faces, bold outlines, strong colours and short text (one or two words) work best. Fine detail and small text turn to mush.
- Strong contrast with the chat background helps. The game's own stickers use a frame or a thick outline.
- Use **Fill the sticker** for photos, and **Show whole picture** for logos and cut-outs with a transparent background.
- Clean edges on transparent pictures look best. The app fills colour in under see-through pixels, so the game's smoothing doesn't draw a dark rim.

## Your work is saved

Every change is saved to `work\state.json` a moment after you make it, and everything comes back the next time you start the app. To move your work to another PC, copy the whole folder with the exe, `work` and `out`. Turning and mirroring are saved too.

## FAQ

### "Windows protected your PC"
The exe isn't signed with a paid certificate, so Windows SmartScreen doesn't know it yet. Click **More info**, then **Run anyway**. The source code is in this repository, and GitHub builds the exe from it on every change.

### My sticker doesn't show in the game
- Check that the mod is turned on in your mod manager, or that the files are in `<game folder>\nativePC\ui\chat\tex\stamp`.
- Another mod that changes the same sticker set may win. Turn it off, or change its load order.
- Restart the game after installing.
- Sets 28 to 30 are blank in the game files and may not appear in the sticker list.

### Other players don't see my stickers
That's expected. The mod only changes files on your PC, so other players see the game's normal stickers.

### My sticker looks blurry or blocky
The game shows stickers at 120 x 86 pixels and stores them compressed (BC7). That's what **After** and **Real size** show. Use bigger shapes and less detail, or zoom in on the important part.

### There is a dark or light edge around my cut-out
Make sure the picture's background is really transparent (PNG or WebP with alpha), not white or black.

### "The Sticker Maker is already open"
Only one window may use a `work` folder at a time, so no work gets lost. Close the other window and press **Try again**. If you closed it a moment ago, wait a second.

### "The work folder cannot be used"
The app could not write to its `work` folder, for example because the exe sits in a folder Windows protects. The screen says why. Move the app folder somewhere you can change, such as Documents, or fix the folder's permissions, then press **Try again**.

### "Your saved work could not be read"
`work\state.json` was damaged, for example by a crash or a full disk. The app starts empty and keeps the old file as `work\state.json.bad-<number>`, so nothing is deleted.

### Orange "!" on a sticker
The picture for that sticker is missing from `work\pics`. The sticker is kept: put the file back and restart, open a new picture, or right-click it and choose **Forget the missing picture**.

### Could not make the zip
The status line says why in plain words. The most common cause is that the zip is open in another program. Close it and try again. "Windows refused access" means the folder is read-only or the file is locked; "the disk is full" means what it says.

### "Could not make the zip: ... did not pack well"
The check after packing found a sticker that came out badly broken. This should not happen with a normal picture (before 1.1.1 it could appear wrongly for good stickers). If you see it, please open a bug report with that sticker's picture.

### Ctrl+V does nothing / "The clipboard holds no picture"
Copy the picture itself (right-click it, **Copy image**), not its web address or the text around it. Picture files copied in Explorer work too. A copied folder is not a picture: the status line says so.

### Bug reports
Open an [issue](https://github.com/kong1912/MHW-StickerMaker/issues/new?template=bug_report.md) with a screenshot and, if possible, the picture that caused it. If the app closed by itself, attach `crash.log` from the app folder.
