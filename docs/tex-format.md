# Chat sticker file format

How Monster Hunter: World (Iceborne) stores its chat stickers, as the app reads and writes them. The layout was first documented by eigeen in [mhw-stickers-helper](https://github.com/eigeen/mhw-stickers-helper) and checked again against the game's 30 files. Code: `src/tex.rs`.

## Files

```
nativePC/ui/chat/tex/stamp/chat_stamp00_ID.tex
...
nativePC/ui/chat/tex/stamp/chat_stamp29_ID.tex
```

There are 30 files, one per sticker set (set 1 = `chat_stamp00_ID.tex`). Each file holds 5 stickers. A mod replaces whole files, so changing one sticker means shipping its whole set file, with the other 4 stickers kept as they are.

Every game file is 65,728 bytes: a 0xC0-byte header and 65,536 bytes of pixel data.

## Header

All values are little-endian. The app checks the fields below and copies the whole header unchanged into the files it writes.

| Offset | Size | Value in the game files | Meaning |
|---|---|---|---|
| 0x00 | 4 | `TEX\0` | magic |
| 0x18 | u32 | 128 | width |
| 0x1C | u32 | 512 | height |
| 0x24 | u32 | 31 | pixel format: BC7, sRGB |
| 0xB8 | u64 | 0xC0 | offset of the pixel data (mip 0) |

The other fields (version, mip count and so on) are the same in all 30 files, and the app doesn't change them. There is one mip level.

## Pixels

The pixel data is one 128 x 512 BC7 image: 32 x 128 blocks of 4 x 4 pixels, 16 bytes each, stored row by row. The colours are sRGB, and alpha is plain (not premultiplied).

The 5 stickers are 120 x 86 pixels each, stacked from the top on the left edge:

```
  x 0 ........ 119 120..127
y   0 - 85    sticker 1   | unused
y  86 - 171   sticker 2   |
y 172 - 257   sticker 3   |
y 258 - 343   sticker 4   |
y 344 - 429   sticker 5   |
y 430 - 511   unused
```

## Blocks shared by two stickers

86 is not a multiple of 4, so the 4-pixel block rows at sticker borders hold pixels of two stickers. For example, block row 21 (y 84 to 87) has the last two rows of sticker 1 and the first two rows of sticker 2.

The app works on whole block rows:
1. It decodes the game's file to RGBA.
2. It pastes the changed stickers in.
3. It re-encodes every block row that touches a changed sticker.

Those border blocks are encoded again from the decoded game pixels, so the neighbouring sticker's two edge rows can change by a tiny amount, below what is visible. Every other block keeps the game's exact bytes. `StickerMaker.exe --test` checks this on all 30 files.

## BC7

`src/bc7.rs` has a decoder for all 8 BC7 modes and an encoder that tries modes 1, 3, 5, 6 and 7 and keeps the block with the smallest error. The error counts colour by how visible a pixel is, and always counts alpha. Fully transparent pixels get the colour of their nearest visible neighbour first (`edit::bleed`), so the game's texture filtering doesn't pull a dark rim into cut-out stickers.

After writing a file, the app reads it back and compares the visible pixels with what it meant to write. If a sticker came out too different, the zip is not made.
