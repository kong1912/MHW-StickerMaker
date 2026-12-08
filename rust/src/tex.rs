//! MHW chat sticker .tex files: 0xC0-byte header + one BC7 sRGB mip (128 x 512). Five stickers of 120 x 86 stacked from the top.
use crate::bc7;

pub const TW: usize = 128;
pub const TH: usize = 512;
pub const CW: usize = 120;
pub const CH: usize = 86;
pub const CELLS: usize = 5;
pub const HDR: usize = 0xC0;

pub struct Tex {
    pub header: Vec<u8>,
    pub blocks: Vec<u8>,
    pub rgba: Vec<u8>,
}

pub fn read(d: &[u8]) -> Result<Tex, String> {
    if d.len() < HDR || &d[0..4] != b"TEX\0" {
        return Err("not a MHW tex file".into());
    }
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let (w, h, fmt) = (u(0x18) as usize, u(0x1C) as usize, u(0x24));
    let off = u64::from_le_bytes(d[0xB8..0xC0].try_into().unwrap()) as usize;
    if w != TW || h != TH || fmt != 31 {
        return Err(format!("unexpected sticker texture {}x{} format {}", w, h, fmt));
    }
    if off < HDR {
        return Err(format!(
            "unexpected data offset {:#x} (expected {:#x} or more)",
            off, HDR
        ));
    }
    let n = (TW / 4) * (TH / 4) * 16;
    if d.len() < off + n {
        return Err("tex file too short".into());
    }
    let blocks = d[off..off + n].to_vec();
    let rgba = decode(&blocks);
    Ok(Tex {
        header: d[..off].to_vec(),
        blocks,
        rgba,
    })
}

/// The game's 30 sticker files (Capcom), built into the exe so the app works without unpacking anything.
static EMBEDDED: [&[u8]; 30] = [
    include_bytes!("../assets/vanilla/chat_stamp00_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp01_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp02_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp03_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp04_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp05_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp06_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp07_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp08_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp09_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp10_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp11_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp12_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp13_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp14_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp15_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp16_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp17_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp18_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp19_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp20_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp21_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp22_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp23_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp24_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp25_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp26_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp27_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp28_ID.tex"),
    include_bytes!("../assets/vanilla/chat_stamp29_ID.tex"),
];

/// Load the 30 game sticker files. A valid file in `root/vanilla` is used first (lets people swap in their own copy);
/// anything missing or unreadable there falls back to the copy built into the exe.
/// Returns the files and how many came from the disk folder.
pub fn load_vanilla(root: &std::path::Path) -> (Vec<Tex>, usize) {
    let mut v = Vec::with_capacity(30);
    let mut from_disk = 0;
    for (i, emb) in EMBEDDED.iter().enumerate() {
        let p = root.join("vanilla").join(format!("chat_stamp{:02}_ID.tex", i));
        match std::fs::read(&p).ok().and_then(|d| read(&d).ok()) {
            Some(t) => {
                v.push(t);
                from_disk += 1;
            }
            None => v.push(read(emb).expect("built-in sticker file")),
        }
    }
    (v, from_disk)
}

/// The built-in copy of game file `i` (0..30), for checks.
pub fn embedded(i: usize) -> &'static [u8] {
    EMBEDDED[i]
}

pub fn decode(blocks: &[u8]) -> Vec<u8> {
    let mut rgba = vec![0u8; TW * TH * 4];
    let bw = TW / 4;
    for (bi, b) in blocks.as_chunks::<16>().0.iter().enumerate() {
        let (bx, by) = (bi % bw, bi / bw);
        let px = bc7::decode_block(b);
        for i in 0..16 {
            let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
            rgba[(y * TW + x) * 4..][..4].copy_from_slice(&px[i]);
        }
    }
    rgba
}

/// re-encode only the blocks that touch a changed pixel row range; untouched blocks keep the game's own bytes
pub fn encode_changed(orig_blocks: &[u8], rgba: &[u8], dirty_rows: &[bool], quality: u32) -> Vec<u8> {
    let bw = TW / 4;
    let mut out = orig_blocks.to_vec();
    let jobs: Vec<usize> = (0..(TW / 4) * (TH / 4))
        .filter(|bi| {
            let by = bi / bw;
            (by * 4..by * 4 + 4).any(|y| dirty_rows[y])
        })
        .collect();
    let enc = crate::par_map(&jobs, |&bi| {
        let (bx, by) = (bi % bw, bi / bw);
        let mut src = [[0u8; 4]; 16];
        for i in 0..16 {
            let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
            src[i].copy_from_slice(&rgba[(y * TW + x) * 4..][..4]);
        }
        bc7::encode_block(&src, quality)
    });
    for (bi, b) in jobs.iter().zip(enc) {
        out[bi * 16..bi * 16 + 16].copy_from_slice(&b);
    }
    out
}

pub fn write(header: &[u8], blocks: &[u8]) -> Vec<u8> {
    let mut v = header.to_vec();
    v.extend_from_slice(blocks);
    v
}
