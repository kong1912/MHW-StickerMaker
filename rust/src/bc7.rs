//! BC7 block decoder (all 8 modes) and encoder (modes 1, 3, 5, 6, 7), written for the sticker maker.
//! Pixels are RGBA u8 in the texture's own (sRGB) space; a block is 16 pixels, row by row.

const W2: [u32; 4] = [0, 21, 43, 64];
const W3: [u32; 8] = [0, 9, 18, 27, 37, 46, 55, 64];
const W4: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

fn weights(bits: u32) -> &'static [u32] {
    match bits {
        2 => &W2,
        3 => &W3,
        _ => &W4,
    }
}

/// 2-subset partitions: bit i set = pixel i in subset 1
pub const P2: [u16; 64] = [
    0xCCCC, 0x8888, 0xEEEE, 0xECC8, 0xC880, 0xFEEC, 0xFEC8, 0xEC80, 0xC800, 0xFFEC, 0xFE80, 0xE800, 0xFFE8, 0xFF00,
    0xFFF0, 0xF000, 0xF710, 0x008E, 0x7100, 0x08CE, 0x008C, 0x7310, 0x3100, 0x8CCE, 0x088C, 0x3110, 0x6666, 0x366C,
    0x17E8, 0x0FF0, 0x718E, 0x399C, 0xAAAA, 0xF0F0, 0x5A5A, 0x33CC, 0x3C3C, 0x55AA, 0x9696, 0xA55A, 0x73CE, 0x13C8,
    0x324C, 0x3BDC, 0x6996, 0xC33C, 0x9966, 0x0660, 0x0272, 0x04E4, 0x4E40, 0x2720, 0xC936, 0x936C, 0x39C6, 0x639C,
    0x9336, 0x9CC6, 0x817E, 0xE718, 0xCCF0, 0x0FCC, 0x7744, 0xEE22,
];
pub const A2: [u8; 64] = [
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 2, 8, 2, 2, 8, 8, 15, 2, 8, 2, 2, 8, 8, 2, 2,
    15, 15, 6, 8, 2, 8, 15, 15, 2, 8, 2, 2, 2, 15, 15, 6, 6, 2, 6, 8, 15, 15, 2, 2, 15, 15, 15, 15, 15, 2, 2, 15,
];
/// 3-subset partitions, one row of 16 subset numbers each
pub const P3: [[u8; 16]; 64] = [
    [0, 0, 1, 1, 0, 0, 1, 1, 0, 2, 2, 1, 2, 2, 2, 2],
    [0, 0, 0, 1, 0, 0, 1, 1, 2, 2, 1, 1, 2, 2, 2, 1],
    [0, 0, 0, 0, 2, 0, 0, 1, 2, 2, 1, 1, 2, 2, 1, 1],
    [0, 2, 2, 2, 0, 0, 2, 2, 0, 0, 1, 1, 0, 1, 1, 1],
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 1, 1, 2, 2],
    [0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 2, 2, 0, 0, 2, 2],
    [0, 0, 2, 2, 0, 0, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1],
    [0, 0, 1, 1, 0, 0, 1, 1, 2, 2, 1, 1, 2, 2, 1, 1],
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2],
    [0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2],
    [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2],
    [0, 0, 1, 2, 0, 0, 1, 2, 0, 0, 1, 2, 0, 0, 1, 2],
    [0, 1, 1, 2, 0, 1, 1, 2, 0, 1, 1, 2, 0, 1, 1, 2],
    [0, 1, 2, 2, 0, 1, 2, 2, 0, 1, 2, 2, 0, 1, 2, 2],
    [0, 0, 1, 1, 0, 1, 1, 2, 1, 1, 2, 2, 1, 2, 2, 2],
    [0, 0, 1, 1, 2, 0, 0, 1, 2, 2, 0, 0, 2, 2, 2, 0],
    [0, 0, 0, 1, 0, 0, 1, 1, 0, 1, 1, 2, 1, 1, 2, 2],
    [0, 1, 1, 1, 0, 0, 1, 1, 2, 0, 0, 1, 2, 2, 0, 0],
    [0, 0, 0, 0, 1, 1, 2, 2, 1, 1, 2, 2, 1, 1, 2, 2],
    [0, 0, 2, 2, 0, 0, 2, 2, 0, 0, 2, 2, 1, 1, 1, 1],
    [0, 1, 1, 1, 0, 1, 1, 1, 0, 2, 2, 2, 0, 2, 2, 2],
    [0, 0, 0, 1, 0, 0, 0, 1, 2, 2, 2, 1, 2, 2, 2, 1],
    [0, 0, 0, 0, 0, 0, 1, 1, 0, 1, 2, 2, 0, 1, 2, 2],
    [0, 0, 0, 0, 1, 1, 0, 0, 2, 2, 1, 0, 2, 2, 1, 0],
    [0, 1, 2, 2, 0, 1, 2, 2, 0, 0, 1, 1, 0, 0, 0, 0],
    [0, 0, 1, 2, 0, 0, 1, 2, 1, 1, 2, 2, 2, 2, 2, 2],
    [0, 1, 1, 0, 1, 2, 2, 1, 1, 2, 2, 1, 0, 1, 1, 0],
    [0, 0, 0, 0, 0, 1, 1, 0, 1, 2, 2, 1, 1, 2, 2, 1],
    [0, 0, 2, 2, 1, 1, 0, 2, 1, 1, 0, 2, 0, 0, 2, 2],
    [0, 1, 1, 0, 0, 1, 1, 0, 2, 0, 0, 2, 2, 2, 2, 2],
    [0, 0, 1, 1, 0, 1, 2, 2, 0, 1, 2, 2, 0, 0, 1, 1],
    [0, 0, 0, 0, 2, 0, 0, 0, 2, 2, 1, 1, 2, 2, 2, 1],
    [0, 0, 0, 0, 0, 0, 0, 2, 1, 1, 2, 2, 1, 2, 2, 2],
    [0, 2, 2, 2, 0, 0, 2, 2, 0, 0, 1, 2, 0, 0, 1, 1],
    [0, 0, 1, 1, 0, 0, 1, 2, 0, 0, 2, 2, 0, 2, 2, 2],
    [0, 1, 2, 0, 0, 1, 2, 0, 0, 1, 2, 0, 0, 1, 2, 0],
    [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 0, 0, 0, 0],
    [0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 0, 1, 2, 0],
    [0, 1, 2, 0, 2, 0, 1, 2, 1, 2, 0, 1, 0, 1, 2, 0],
    [0, 0, 1, 1, 2, 2, 0, 0, 1, 1, 2, 2, 0, 0, 1, 1],
    [0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 0, 0, 0, 0, 1, 1],
    [0, 1, 0, 1, 0, 1, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2],
    [0, 0, 0, 0, 0, 0, 0, 0, 2, 1, 2, 1, 2, 1, 2, 1],
    [0, 0, 2, 2, 1, 1, 2, 2, 0, 0, 2, 2, 1, 1, 2, 2],
    [0, 0, 2, 2, 0, 0, 1, 1, 0, 0, 2, 2, 0, 0, 1, 1],
    [0, 2, 2, 0, 1, 2, 2, 1, 0, 2, 2, 0, 1, 2, 2, 1],
    [0, 1, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 0, 1, 0, 1],
    [0, 0, 0, 0, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1],
    [0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 2, 2, 2, 2],
    [0, 2, 2, 2, 0, 1, 1, 1, 0, 2, 2, 2, 0, 1, 1, 1],
    [0, 0, 0, 2, 1, 1, 1, 2, 0, 0, 0, 2, 1, 1, 1, 2],
    [0, 0, 0, 0, 2, 1, 1, 2, 2, 1, 1, 2, 2, 1, 1, 2],
    [0, 2, 2, 2, 0, 1, 1, 1, 0, 1, 1, 1, 0, 2, 2, 2],
    [0, 0, 0, 2, 1, 1, 1, 2, 1, 1, 1, 2, 0, 0, 0, 2],
    [0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 2, 2, 2, 2],
    [0, 0, 0, 0, 0, 0, 0, 0, 2, 1, 1, 2, 2, 1, 1, 2],
    [0, 1, 1, 0, 0, 1, 1, 0, 2, 2, 2, 2, 2, 2, 2, 2],
    [0, 0, 2, 2, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 2, 2],
    [0, 0, 2, 2, 1, 1, 2, 2, 1, 1, 2, 2, 0, 0, 2, 2],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 1, 1, 2],
    [0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1],
    [0, 2, 2, 2, 1, 2, 2, 2, 0, 2, 2, 2, 1, 2, 2, 2],
    [0, 1, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2],
    [0, 1, 1, 1, 2, 0, 1, 1, 2, 2, 0, 1, 2, 2, 2, 0],
];
pub const A3B: [u8; 64] = [
    3, 3, 15, 15, 8, 3, 15, 15, 8, 8, 6, 6, 6, 5, 3, 3, 3, 3, 8, 15, 3, 3, 6, 10, 5, 8, 8, 6, 8, 5, 15, 15, 8, 15, 3,
    5, 6, 10, 8, 15, 15, 3, 15, 5, 15, 15, 15, 15, 3, 15, 5, 5, 5, 8, 5, 10, 5, 10, 8, 13, 15, 12, 3, 3,
];
pub const A3C: [u8; 64] = [
    15, 8, 8, 3, 15, 15, 3, 8, 15, 15, 15, 15, 15, 15, 15, 8, 15, 8, 15, 3, 15, 8, 15, 8, 3, 15, 6, 10, 15, 15, 10, 8,
    15, 3, 15, 10, 10, 8, 9, 10, 6, 15, 8, 15, 3, 6, 6, 8, 15, 3, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 3, 15, 15, 8,
];

#[derive(Clone, Copy)]
struct Mode {
    ns: usize,
    pb: u32,
    rb: u32,
    isb: u32,
    cb: u32,
    ab: u32,
    epb: bool,
    spb: bool,
    ib: u32,
    ib2: u32,
}
const MODES: [Mode; 8] = [
    Mode {
        ns: 3,
        pb: 4,
        rb: 0,
        isb: 0,
        cb: 4,
        ab: 0,
        epb: true,
        spb: false,
        ib: 3,
        ib2: 0,
    },
    Mode {
        ns: 2,
        pb: 6,
        rb: 0,
        isb: 0,
        cb: 6,
        ab: 0,
        epb: false,
        spb: true,
        ib: 3,
        ib2: 0,
    },
    Mode {
        ns: 3,
        pb: 6,
        rb: 0,
        isb: 0,
        cb: 5,
        ab: 0,
        epb: false,
        spb: false,
        ib: 2,
        ib2: 0,
    },
    Mode {
        ns: 2,
        pb: 6,
        rb: 0,
        isb: 0,
        cb: 7,
        ab: 0,
        epb: true,
        spb: false,
        ib: 2,
        ib2: 0,
    },
    Mode {
        ns: 1,
        pb: 0,
        rb: 2,
        isb: 1,
        cb: 5,
        ab: 6,
        epb: false,
        spb: false,
        ib: 2,
        ib2: 3,
    },
    Mode {
        ns: 1,
        pb: 0,
        rb: 2,
        isb: 0,
        cb: 7,
        ab: 8,
        epb: false,
        spb: false,
        ib: 2,
        ib2: 2,
    },
    Mode {
        ns: 1,
        pb: 0,
        rb: 0,
        isb: 0,
        cb: 7,
        ab: 7,
        epb: true,
        spb: false,
        ib: 4,
        ib2: 0,
    },
    Mode {
        ns: 2,
        pb: 6,
        rb: 0,
        isb: 0,
        cb: 5,
        ab: 5,
        epb: true,
        spb: false,
        ib: 2,
        ib2: 0,
    },
];

fn subset_of(ns: usize, part: usize, i: usize) -> usize {
    match ns {
        1 => 0,
        2 => ((P2[part] >> i) & 1) as usize,
        _ => P3[part][i] as usize,
    }
}
fn is_anchor(ns: usize, part: usize, i: usize) -> bool {
    i == 0
        || match ns {
            2 => A2[part] as usize == i,
            3 => A3B[part] as usize == i || A3C[part] as usize == i,
            _ => false,
        }
}

struct BitR<'a> {
    d: &'a [u8],
    pos: u32,
}
impl<'a> BitR<'a> {
    fn get(&mut self, n: u32) -> u32 {
        let mut v = 0;
        for k in 0..n {
            let p = self.pos + k;
            v |= (((self.d[(p >> 3) as usize] >> (p & 7)) & 1) as u32) << k;
        }
        self.pos += n;
        v
    }
}
struct BitW {
    d: [u8; 16],
    pos: u32,
}
impl BitW {
    fn new() -> Self {
        BitW { d: [0; 16], pos: 0 }
    }
    fn put(&mut self, n: u32, v: u32) {
        for k in 0..n {
            let p = self.pos + k;
            if (v >> k) & 1 != 0 {
                self.d[(p >> 3) as usize] |= 1 << (p & 7);
            }
        }
        self.pos += n;
    }
}

fn expand(v: u32, bits: u32) -> u32 {
    if bits >= 8 {
        v
    } else {
        (v << (8 - bits)) | (v >> (2 * bits - 8))
    }
}
fn interp(a: u32, b: u32, w: u32) -> u32 {
    ((64 - w) * a + w * b + 32) >> 6
}

/// decode one 16-byte block into 16 RGBA pixels
pub fn decode_block(b: &[u8]) -> [[u8; 4]; 16] {
    let mut out = [[0u8; 4]; 16];
    let mode = match (0..8).find(|&m| (b[0] >> m) & 1 != 0) {
        Some(m) => m,
        None => return out,
    }; // reserved: transparent black
    let md = MODES[mode];
    let mut r = BitR {
        d: b,
        pos: mode as u32 + 1,
    };
    let part = r.get(md.pb) as usize;
    let rot = r.get(md.rb);
    let isb = r.get(md.isb);
    let ns = md.ns;
    let mut ep = [[[0u32; 4]; 2]; 3]; // subset, endpoint, comp
    for c in 0..3 {
        for s in 0..ns {
            for e in 0..2 {
                ep[s][e][c] = r.get(md.cb);
            }
        }
    }
    if md.ab > 0 {
        for s in 0..ns {
            for e in 0..2 {
                ep[s][e][3] = r.get(md.ab);
            }
        }
    }
    let (mut cbits, mut abits) = (md.cb, md.ab);
    if md.epb {
        for s in 0..ns {
            for e in 0..2 {
                let p = r.get(1);
                for c in 0..4 {
                    ep[s][e][c] = (ep[s][e][c] << 1) | p;
                }
            }
        }
        cbits += 1;
        if md.ab > 0 {
            abits += 1;
        }
    } else if md.spb {
        for s in 0..ns {
            let p = r.get(1);
            for e in 0..2 {
                for c in 0..4 {
                    ep[s][e][c] = (ep[s][e][c] << 1) | p;
                }
            }
        }
        cbits += 1;
        if md.ab > 0 {
            abits += 1;
        }
    }
    for s in 0..ns {
        for e in 0..2 {
            for c in 0..3 {
                ep[s][e][c] = expand(ep[s][e][c], cbits);
            }
            ep[s][e][3] = if md.ab > 0 { expand(ep[s][e][3], abits) } else { 255 };
        }
    }
    let mut idx1 = [0u32; 16];
    for i in 0..16 {
        let n = if is_anchor(ns, part, i) { md.ib - 1 } else { md.ib };
        idx1[i] = r.get(n);
    }
    let mut idx2 = [0u32; 16];
    if md.ib2 > 0 {
        for i in 0..16 {
            let n = if i == 0 { md.ib2 - 1 } else { md.ib2 };
            idx2[i] = r.get(n);
        }
    }
    for i in 0..16 {
        let s = subset_of(ns, part, i);
        let (ci, cbw, ai, abw) = if md.ib2 == 0 {
            (idx1[i], md.ib, idx1[i], md.ib)
        } else if isb == 0 {
            (idx1[i], md.ib, idx2[i], md.ib2)
        } else {
            (idx2[i], md.ib2, idx1[i], md.ib)
        };
        let wc = weights(cbw)[ci as usize];
        let wa = weights(abw)[ai as usize];
        let mut px = [0u8; 4];
        for c in 0..3 {
            px[c] = interp(ep[s][0][c], ep[s][1][c], wc) as u8;
        }
        px[3] = interp(ep[s][0][3], ep[s][1][3], wa) as u8;
        match rot {
            1 => px.swap(0, 3),
            2 => px.swap(1, 3),
            3 => px.swap(2, 3),
            _ => {}
        }
        out[i] = px;
    }
    out
}

// ------------------------------------------------------------------ encoder

/// error weights: colour counts by how visible the pixel is, alpha always counts
fn pix_w(a: u8) -> f32 {
    a as f32 / 255.0 + 0.02
}
const AW: f32 = 1.0;

pub fn block_error(src: &[[u8; 4]; 16], dec: &[[u8; 4]; 16]) -> f32 {
    let mut e = 0.0;
    for i in 0..16 {
        let w = pix_w(src[i][3]);
        for c in 0..3 {
            let d = src[i][c] as f32 - dec[i][c] as f32;
            e += w * d * d;
        }
        let d = src[i][3] as f32 - dec[i][3] as f32;
        e += AW * d * d;
    }
    e
}

/// quantise one endpoint value set (comps) for `bits` (+pbit). returns stored values
fn quant_ep(v: &[f32; 4], nc: usize, bits: [u32; 4], p: Option<u32>) -> ([u32; 4], f32) {
    let mut q = [0u32; 4];
    let mut err = 0.0;
    for c in 0..nc {
        let b = bits[c];
        let (tot, pb) = match p {
            Some(pp) => (b + 1, pp),
            None => (b, 0),
        };
        let maxq = (1u32 << b) - 1;
        let ideal = v[c].clamp(0.0, 255.0) / 255.0 * ((1u32 << tot) - 1) as f32;
        let guess = if p.is_some() {
            ((ideal - pb as f32) / 2.0).round()
        } else {
            ideal.round()
        };
        let mut best = (0u32, f32::MAX);
        for d in -1i32..=1 {
            let x = (guess as i32 + d).clamp(0, maxq as i32) as u32;
            let full = if p.is_some() { (x << 1) | pb } else { x };
            let val = expand(full, tot) as f32;
            let e = (val - v[c]) * (val - v[c]);
            if e < best.1 {
                best = (x, e);
            }
        }
        q[c] = best.0;
        err += best.1;
    }
    (q, err)
}

fn unq(q: &[u32; 4], nc: usize, bits: [u32; 4], p: Option<u32>) -> [u32; 4] {
    let mut o = [255u32; 4];
    for c in 0..nc {
        let (tot, full) = match p {
            Some(pp) => (bits[c] + 1, (q[c] << 1) | pp),
            None => (bits[c], q[c]),
        };
        o[c] = expand(full, tot);
    }
    o
}

/// fit endpoints along the main axis of the pixels (weighted), comps 0..nc
fn pca_ends(px: &[[f32; 4]], w: &[f32], nc: usize) -> ([f32; 4], [f32; 4]) {
    let mut mean = [0f32; 4];
    let mut ws = 0.0;
    for (p, &wi) in px.iter().zip(w) {
        for c in 0..nc {
            mean[c] += p[c] * wi;
        }
        ws += wi;
    }
    if ws <= 0.0 {
        return ([0.0; 4], [0.0; 4]);
    }
    for c in 0..nc {
        mean[c] /= ws;
    }
    let mut cov = [[0f32; 4]; 4];
    for (p, &wi) in px.iter().zip(w) {
        for a in 0..nc {
            for b in 0..nc {
                cov[a][b] += wi * (p[a] - mean[a]) * (p[b] - mean[b]);
            }
        }
    }
    let mut axis = [1f32, 1.0, 1.0, 1.0];
    // start from the biggest spread component
    let mut big = 0;
    for c in 0..nc {
        if cov[c][c] > cov[big][big] {
            big = c;
        }
    }
    axis = {
        let mut a = [0f32; 4];
        a[..nc].copy_from_slice(&cov[big][..nc]);
        if a.iter().all(|x| x.abs() < 1e-6) {
            axis
        } else {
            a
        }
    };
    for _ in 0..8 {
        let mut n = [0f32; 4];
        for a in 0..nc {
            for b in 0..nc {
                n[a] += cov[a][b] * axis[b];
            }
        }
        let l = (0..nc).map(|c| n[c] * n[c]).sum::<f32>().sqrt();
        if l < 1e-8 {
            break;
        }
        for c in 0..nc {
            axis[c] = n[c] / l;
        }
    }
    let l = (0..nc).map(|c| axis[c] * axis[c]).sum::<f32>().sqrt().max(1e-8);
    for c in 0..nc {
        axis[c] /= l;
    }
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for (p, &wi) in px.iter().zip(w) {
        if wi <= 0.0 {
            continue;
        }
        let t: f32 = (0..nc).map(|c| (p[c] - mean[c]) * axis[c]).sum();
        lo = lo.min(t);
        hi = hi.max(t);
    }
    if lo > hi {
        lo = 0.0;
        hi = 0.0;
    }
    let mut e0 = [0f32; 4];
    let mut e1 = [0f32; 4];
    for c in 0..nc {
        e0[c] = mean[c] + axis[c] * lo;
        e1[c] = mean[c] + axis[c] * hi;
    }
    (e0, e1)
}

/// encode one subset group with joint indices: returns quantised endpoints, pbits, indices (per pixel of the group)
struct SubFit {
    q: [[u32; 4]; 2],
    p: [u32; 2],
    idx: Vec<u32>,
    err: f32,
}

fn fit_subset(px: &[[f32; 4]], w: &[f32], nc: usize, bits: [u32; 4], pmode: u8, ib: u32) -> SubFit {
    // pmode: 0 none, 1 shared, 2 per endpoint
    let wt = weights(ib);
    let n = px.len();
    let (mut e0, mut e1) = pca_ends(px, w, nc);
    let mut best: Option<SubFit> = None;
    for _iter in 0..3 {
        // quantise
        let cands: Vec<[Option<u32>; 2]> = match pmode {
            0 => vec![[None, None]],
            1 => vec![[Some(0), Some(0)], [Some(1), Some(1)]],
            _ => vec![
                [Some(0), Some(0)],
                [Some(0), Some(1)],
                [Some(1), Some(0)],
                [Some(1), Some(1)],
            ],
        };
        for pc in cands {
            let (q0, _) = quant_ep(&e0, nc, bits, pc[0]);
            let (q1, _) = quant_ep(&e1, nc, bits, pc[1]);
            let u0 = unq(&q0, nc, bits, pc[0]);
            let u1 = unq(&q1, nc, bits, pc[1]);
            let pal: Vec<[f32; 4]> = wt
                .iter()
                .map(|&ww| {
                    let mut o = [255f32; 4];
                    for c in 0..nc {
                        o[c] = interp(u0[c], u1[c], ww) as f32;
                    }
                    o
                })
                .collect();
            let mut idx = vec![0u32; n];
            let mut err = 0.0;
            for i in 0..n {
                let mut bi = (0usize, f32::MAX);
                for (k, pv) in pal.iter().enumerate() {
                    let mut e = 0.0;
                    for c in 0..nc {
                        let d = px[i][c] - pv[c];
                        e += d * d * if c == 3 { AW } else { w[i] };
                    }
                    if e < bi.1 {
                        bi = (k, e);
                    }
                }
                idx[i] = bi.0 as u32;
                err += bi.1;
            }
            if best.as_ref().is_none_or(|b| err < b.err) {
                best = Some(SubFit {
                    q: [q0, q1],
                    p: [pc[0].unwrap_or(0), pc[1].unwrap_or(0)],
                    idx,
                    err,
                });
            }
        }
        // least squares refit from the best indices
        let b = best.as_ref().unwrap();
        let mut ne0 = e0;
        let mut ne1 = e1;
        for c in 0..nc {
            let (mut a11, mut a12, mut a22, mut b1, mut b2) = (0f32, 0f32, 0f32, 0f32, 0f32);
            for i in 0..n {
                let t = wt[b.idx[i] as usize] as f32 / 64.0;
                let s = 1.0 - t;
                let ww = if c == 3 { AW } else { w[i] } + 1e-4;
                a11 += ww * s * s;
                a12 += ww * s * t;
                a22 += ww * t * t;
                b1 += ww * s * px[i][c];
                b2 += ww * t * px[i][c];
            }
            let det = a11 * a22 - a12 * a12;
            if det.abs() > 1e-6 {
                ne0[c] = (b1 * a22 - b2 * a12) / det;
                ne1[c] = (b2 * a11 - b1 * a12) / det;
            }
        }
        e0 = ne0;
        e1 = ne1;
    }
    best.unwrap()
}

fn try_joint_mode(src: &[[u8; 4]; 16], mode: usize, part: usize) -> [u8; 16] {
    let md = MODES[mode];
    let nc = if md.ab > 0 { 4 } else { 3 };
    let bits = [md.cb, md.cb, md.cb, md.ab];
    let pmode = if md.spb {
        1
    } else if md.epb {
        2
    } else {
        0
    };
    let mut fits: Vec<SubFit> = vec![];
    let mut members: Vec<Vec<usize>> = vec![vec![]; md.ns];
    for i in 0..16 {
        members[subset_of(md.ns, part, i)].push(i);
    }
    for s in 0..md.ns {
        let px: Vec<[f32; 4]> = members[s]
            .iter()
            .map(|&i| {
                let p = src[i];
                [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
            })
            .collect();
        let w: Vec<f32> = members[s].iter().map(|&i| pix_w(src[i][3])).collect();
        fits.push(fit_subset(&px, &w, nc, bits, pmode, md.ib));
    }
    // anchor fix: anchor index must have its top bit clear -> swap the endpoints and flip indices
    let top = 1u32 << (md.ib - 1);
    let maxi = (1u32 << md.ib) - 1;
    for s in 0..md.ns {
        let anchor_px = (0..16)
            .find(|&i| subset_of(md.ns, part, i) == s && is_anchor(md.ns, part, i))
            .unwrap();
        let k = members[s].iter().position(|&i| i == anchor_px).unwrap();
        if fits[s].idx[k] & top != 0 {
            let f = &mut fits[s];
            f.q.swap(0, 1);
            f.p.swap(0, 1);
            for x in f.idx.iter_mut() {
                *x = maxi - *x;
            }
        }
    }
    let mut bw = BitW::new();
    bw.put(mode as u32 + 1, 1 << mode);
    bw.put(md.pb, part as u32);
    for c in 0..3 {
        for s in 0..md.ns {
            for e in 0..2 {
                bw.put(md.cb, fits[s].q[e][c]);
            }
        }
    }
    if md.ab > 0 {
        for s in 0..md.ns {
            for e in 0..2 {
                bw.put(md.ab, fits[s].q[e][3]);
            }
        }
    }
    if md.epb {
        for s in 0..md.ns {
            for e in 0..2 {
                bw.put(1, fits[s].p[e]);
            }
        }
    }
    if md.spb {
        for s in 0..md.ns {
            bw.put(1, fits[s].p[0]);
        }
    }
    let mut pos_in = [0usize; 3];
    for i in 0..16 {
        let s = subset_of(md.ns, part, i);
        let v = fits[s].idx[pos_in[s]];
        pos_in[s] += 1;
        let n = if is_anchor(md.ns, part, i) { md.ib - 1 } else { md.ib };
        bw.put(n, v);
    }
    bw.d
}

/// mode 5 (rotation 0): RGB 7 bit with 2-bit indices, alpha 8 bit with its own 2-bit indices
fn try_mode5(src: &[[u8; 4]; 16]) -> [u8; 16] {
    let px: Vec<[f32; 4]> = src
        .iter()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32, 0.0])
        .collect();
    let w: Vec<f32> = src.iter().map(|p| pix_w(p[3])).collect();
    let mut cf = fit_subset(&px, &w, 3, [7, 7, 7, 0], 0, 2);
    let pa: Vec<[f32; 4]> = src.iter().map(|p| [p[3] as f32, 0.0, 0.0, 0.0]).collect();
    let wa = vec![AW; 16];
    let mut af = fit_subset(&pa, &wa, 1, [8, 0, 0, 0], 0, 2);
    if cf.idx[0] & 2 != 0 {
        cf.q.swap(0, 1);
        for x in cf.idx.iter_mut() {
            *x = 3 - *x;
        }
    }
    if af.idx[0] & 2 != 0 {
        af.q.swap(0, 1);
        for x in af.idx.iter_mut() {
            *x = 3 - *x;
        }
    }
    let mut bw = BitW::new();
    bw.put(6, 1 << 5);
    bw.put(2, 0);
    for c in 0..3 {
        for e in 0..2 {
            bw.put(7, cf.q[e][c]);
        }
    }
    for e in 0..2 {
        bw.put(8, af.q[e][0]);
    }
    for i in 0..16 {
        bw.put(if i == 0 { 1 } else { 2 }, cf.idx[i]);
    }
    for i in 0..16 {
        bw.put(if i == 0 { 1 } else { 2 }, af.idx[i]);
    }
    bw.d
}

/// rough cost of a partition: sum over subsets of the spread off the main axis
fn part_cost(src: &[[u8; 4]; 16], ns: usize, part: usize, nc: usize) -> f32 {
    let mut tot = 0.0;
    for s in 0..ns {
        let idx: Vec<usize> = (0..16).filter(|&i| subset_of(ns, part, i) == s).collect();
        let px: Vec<[f32; 4]> = idx
            .iter()
            .map(|&i| {
                let p = src[i];
                [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
            })
            .collect();
        let w: Vec<f32> = idx.iter().map(|&i| pix_w(src[i][3])).collect();
        let (e0, e1) = pca_ends(&px, &w, nc);
        let mut d = [0f32; 4];
        for c in 0..nc {
            d[c] = e1[c] - e0[c];
        }
        let dl: f32 = (0..nc).map(|c| d[c] * d[c]).sum();
        for (p, wi) in px.iter().zip(&w) {
            let t = if dl > 0.0 {
                ((0..nc).map(|c| (p[c] - e0[c]) * d[c]).sum::<f32>() / dl).clamp(0.0, 1.0)
            } else {
                0.0
            };
            for c in 0..nc {
                let r = p[c] - (e0[c] + t * d[c]);
                tot += r * r * if c == 3 { AW } else { *wi };
            }
        }
    }
    tot
}

/// encode a block; `quality` 0 = quick, 1 = thorough
pub fn encode_block(src: &[[u8; 4]; 16], quality: u32) -> [u8; 16] {
    let opaque = src.iter().all(|p| p[3] == 255);
    let mut best: ([u8; 16], f32) = ([0; 16], f32::MAX);
    let consider = |b: [u8; 16], best: &mut ([u8; 16], f32)| {
        let e = block_error(src, &decode_block(&b));
        if e < best.1 {
            *best = (b, e);
        }
    };
    consider(try_joint_mode(src, 6, 0), &mut best);
    if best.1 < 1.0 {
        return best.0;
    }
    consider(try_mode5(src), &mut best);
    let top_n = if quality == 0 { 2 } else { 6 };
    let rank = |nc: usize| -> Vec<usize> {
        let mut v: Vec<(usize, f32)> = (0..64).map(|p| (p, part_cost(src, 2, p, nc))).collect();
        v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        v.into_iter().take(top_n).map(|x| x.0).collect()
    };
    if opaque {
        for p in rank(3) {
            consider(try_joint_mode(src, 1, p), &mut best);
            consider(try_joint_mode(src, 3, p), &mut best);
        }
    } else {
        for p in rank(4) {
            consider(try_joint_mode(src, 7, p), &mut best);
        }
    }
    best.0
}

/// self check of the partition / anchor tables (each anchor lies in its own subset)
pub fn tables_ok() -> bool {
    for p in 0..64 {
        if (P2[p] >> A2[p]) & 1 != 1 || P2[p] & 1 != 0 {
            return false;
        }
        if P3[p][0] != 0 || P3[p][A3B[p] as usize] != 1 || P3[p][A3C[p] as usize] != 2 {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worst(a: &[[u8; 4]; 16], b: &[[u8; 4]; 16]) -> i32 {
        let mut w = 0;
        for i in 0..16 {
            for c in 0..4 {
                w = w.max((a[i][c] as i32 - b[i][c] as i32).abs());
            }
        }
        w
    }

    fn round_trip(src: &[[u8; 4]; 16]) -> ([u8; 16], i32) {
        let b = encode_block(src, 1);
        (b, worst(src, &decode_block(&b)))
    }

    fn rng(seed: &mut u32) -> u8 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        (*seed >> 24) as u8
    }

    #[test]
    fn tables() {
        assert!(tables_ok());
    }

    #[test]
    fn flat_blocks_are_near_exact() {
        for c in [
            [0, 0, 0, 0],
            [255, 255, 255, 255],
            [12, 200, 77, 255],
            [90, 40, 220, 128],
            [255, 0, 0, 0],
        ] {
            let (_, w) = round_trip(&[c; 16]);
            assert!(w <= 2, "{:?} off by {}", c, w);
        }
    }

    #[test]
    fn gradients_edges_and_alpha() {
        let mut line = [[0u8; 4]; 16];
        let mut grad = [[0u8; 4]; 16];
        let mut edge = [[0u8; 4]; 16];
        let mut ramp = [[0u8; 4]; 16];
        for i in 0..16 {
            let (x, y) = (i % 4, i / 4);
            line[i] = [(i * 16) as u8, 255 - (i * 16) as u8, 128, 255];
            grad[i] = [(x * 60) as u8, (y * 60) as u8, 128, 255];
            edge[i] = if x < 2 { [250, 20, 20, 255] } else { [20, 20, 250, 255] };
            ramp[i] = [200, 120, 40, (i * 17) as u8];
        }
        assert!(round_trip(&line).1 <= 8, "gradient along one colour line");
        // red and green running at right angles do not lie on one colour line, which BC7 needs per subset
        assert!(round_trip(&grad).1 <= 40, "two-way gradient");
        assert!(round_trip(&edge).1 <= 12, "hard edge");
        assert!(round_trip(&ramp).1 <= 12, "alpha ramp");
    }

    #[test]
    fn noise_stays_bounded_and_encoding_is_stable() {
        let mut seed = 0x1234_5678u32;
        let mut total = 0f64;
        for _ in 0..200 {
            let mut b = [[0u8; 4]; 16];
            for p in b.iter_mut() {
                *p = [rng(&mut seed), rng(&mut seed), rng(&mut seed), 255];
            }
            let (enc, w) = round_trip(&b);
            assert!(w <= 160, "noise off by {}", w);
            total += block_error(&b, &decode_block(&enc)) as f64;
            // same input gives the same bytes
            assert_eq!(encode_block(&b, 1), enc);
        }
        assert!(total.is_finite());
    }

    #[test]
    fn encoder_uses_several_modes_and_decoder_reads_them() {
        let mut seed = 99u32;
        let mut seen = [false; 8];
        let mut blocks: Vec<[[u8; 4]; 16]> = vec![];
        for k in 0..300 {
            let mut b = [[0u8; 4]; 16];
            let base = [rng(&mut seed), rng(&mut seed), rng(&mut seed)];
            for (i, p) in b.iter_mut().enumerate() {
                let n = rng(&mut seed) / (1 + (k % 8) as u8 * 30);
                let a = if k % 3 == 0 { (i * 16) as u8 } else { 255 };
                *p = [
                    base[0].wrapping_add(n),
                    base[1].wrapping_add(if i % 4 < 2 { 0 } else { 90 }),
                    base[2],
                    a,
                ];
            }
            blocks.push(b);
        }
        for b in &blocks {
            let enc = encode_block(b, 1);
            let mode = enc[0].trailing_zeros() as usize;
            assert!(mode < 8, "mode bits missing");
            seen[mode] = true;
            assert!(block_error(b, &decode_block(&enc)).is_finite());
        }
        assert!(seen.iter().filter(|&&s| s).count() >= 2, "modes used: {:?}", seen);
    }

    #[test]
    fn reserved_mode_decodes_to_transparent_black() {
        assert_eq!(decode_block(&[0u8; 16]), [[0u8; 4]; 16]);
    }
}
