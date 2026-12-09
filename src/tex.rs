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
    let end = off
        .checked_add(n)
        .filter(|&e| e <= d.len())
        .ok_or("tex file too short")?;
    let blocks = d[off..end].to_vec();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// a sticker file made in the test (no game bytes): header + blocks of a synthetic picture
    pub fn synthetic(seed: u8) -> Vec<u8> {
        let mut h = vec![0u8; HDR];
        h[0..4].copy_from_slice(b"TEX\0");
        h[0x18..0x1C].copy_from_slice(&(TW as u32).to_le_bytes());
        h[0x1C..0x20].copy_from_slice(&(TH as u32).to_le_bytes());
        h[0x24..0x28].copy_from_slice(&31u32.to_le_bytes());
        h[0xB8..0xC0].copy_from_slice(&(HDR as u64).to_le_bytes());
        let mut rgba = vec![0u8; TW * TH * 4];
        for (i, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % TW, i / TW);
            p.copy_from_slice(&[(x * 2) as u8, (y / 2) as u8, seed, if x < 120 { 255 } else { 0 }]);
        }
        let blocks = encode_changed(&vec![0u8; (TW / 4) * (TH / 4) * 16], &rgba, &vec![true; TH], 1);
        write(&h, &blocks)
    }

    #[test]
    fn read_write_round_trip() {
        let d = synthetic(7);
        assert_eq!(d.len(), 65_728);
        let t = read(&d).unwrap();
        assert_eq!(t.header.len(), HDR);
        assert_eq!(write(&t.header, &t.blocks), d);
        assert_eq!(t.rgba.len(), TW * TH * 4);
        // the picture came through the codec close to what went in
        assert!((t.rgba[(10 * TW + 20) * 4] as i32 - 40).abs() <= 4);
    }

    #[test]
    fn malformed_files_give_errors_not_panics() {
        let good = synthetic(1);
        assert!(read(&[]).is_err());
        assert!(read(&good[..100]).is_err());
        assert!(read(&good[..good.len() - 1]).is_err());
        let mut bad = good.clone();
        bad[0] = b'X';
        assert!(read(&bad).is_err());
        let mut bad = good.clone();
        bad[0x24] = 7;
        assert!(read(&bad).is_err());
        let mut bad = good.clone();
        bad[0x18] = 64;
        assert!(read(&bad).is_err());
        for off in [0u64, 0x10, u64::MAX, u64::MAX - 10, 1 << 40] {
            let mut bad = good.clone();
            bad[0xB8..0xC0].copy_from_slice(&off.to_le_bytes());
            assert!(read(&bad).is_err(), "offset {:#x}", off);
        }
    }

    #[test]
    fn only_changed_rows_are_re_encoded() {
        let t = read(&synthetic(3)).unwrap();
        let mut rgba = t.rgba.clone();
        let mut dirty = vec![false; TH];
        for y in CH..2 * CH {
            dirty[y] = true;
            for x in 0..CW {
                rgba[(y * TW + x) * 4] = 255;
            }
        }
        let nb = encode_changed(&t.blocks, &rgba, &dirty, 1);
        let row = (TW / 4) * 16; // bytes per row of blocks
        assert_eq!(nb[..(CH / 4) * row], t.blocks[..(CH / 4) * row]);
        assert_eq!(nb[(2 * CH / 4 + 1) * row..], t.blocks[(2 * CH / 4 + 1) * row..]);
        assert_ne!(nb, t.blocks);
    }

    #[test]
    fn built_in_files_load_and_disk_files_win_when_valid() {
        let dir = std::env::temp_dir().join(format!("sm_test_vanilla_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (v, n) = load_vanilla(&dir);
        assert_eq!((v.len(), n), (30, 0));
        for i in 0..30 {
            assert!(read(embedded(i)).is_ok());
        }
        std::fs::create_dir_all(dir.join("vanilla")).unwrap();
        std::fs::write(dir.join("vanilla").join("chat_stamp00_ID.tex"), synthetic(9)).unwrap();
        std::fs::write(dir.join("vanilla").join("chat_stamp01_ID.tex"), b"broken").unwrap();
        let (v, n) = load_vanilla(&dir);
        assert_eq!(n, 1);
        assert_eq!(v[0].blocks, read(&synthetic(9)).unwrap().blocks);
        assert_eq!(v[1].blocks, read(embedded(1)).unwrap().blocks);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
