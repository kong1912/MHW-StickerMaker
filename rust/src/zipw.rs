//! Small zip writer (deflate), read back and checked before it is put in place.
fn put16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn put32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

pub fn crc32(d: &[u8]) -> u32 {
    let mut t = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 };
        }
        t[i as usize] = c;
    }
    let mut c = 0xFFFFFFFFu32;
    for &b in d {
        c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFFFFFF
}

pub fn write_zip(path: &std::path::Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let (dt, dd) = (0u16, ((2026 - 1980) << 9 | 1 << 5 | 1) as u16);
    let mut out = vec![];
    let mut cd = vec![];
    let mut packed = vec![];
    for (name, data) in files {
        let comp = miniz_oxide::deflate::compress_to_vec(data, 9);
        let crc = crc32(data);
        let off = out.len() as u32;
        let nb = name.as_bytes();
        put32(&mut out, 0x04034b50);
        put16(&mut out, 20);
        put16(&mut out, 0);
        put16(&mut out, 8);
        put16(&mut out, dt);
        put16(&mut out, dd);
        put32(&mut out, crc);
        put32(&mut out, comp.len() as u32);
        put32(&mut out, data.len() as u32);
        put16(&mut out, nb.len() as u16);
        put16(&mut out, 0);
        out.extend_from_slice(nb);
        let doff = out.len();
        out.extend_from_slice(&comp);
        put32(&mut cd, 0x02014b50);
        put16(&mut cd, 20);
        put16(&mut cd, 20);
        put16(&mut cd, 0);
        put16(&mut cd, 8);
        put16(&mut cd, dt);
        put16(&mut cd, dd);
        put32(&mut cd, crc);
        put32(&mut cd, comp.len() as u32);
        put32(&mut cd, data.len() as u32);
        put16(&mut cd, nb.len() as u16);
        put16(&mut cd, 0);
        put16(&mut cd, 0);
        put16(&mut cd, 0);
        put16(&mut cd, 0);
        put32(&mut cd, 0o644 << 16);
        put32(&mut cd, off);
        cd.extend_from_slice(nb);
        packed.push((doff, comp.len()));
    }
    let (cdo, cds) = (out.len() as u32, cd.len() as u32);
    out.extend_from_slice(&cd);
    put32(&mut out, 0x06054b50);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, files.len() as u16);
    put16(&mut out, files.len() as u16);
    put32(&mut out, cds);
    put32(&mut out, cdo);
    put16(&mut out, 0);
    // check every file unpacks to the same bytes
    for ((_, data), (o, n)) in files.iter().zip(&packed) {
        let back =
            miniz_oxide::inflate::decompress_to_vec(&out[*o..*o + *n]).map_err(|_| "zip check failed".to_string())?;
        if &back != data {
            return Err("zip check failed".into());
        }
    }
    let tmp = path.with_extension("zip.part");
    std::fs::write(&tmp, &out).map_err(|e| format!("cannot write {}: {}", tmp.display(), e))?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "cannot replace {} - is it open in another program (mod manager, zip viewer)? Close it and try again. ({})",
            path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            e
        ));
    }
    Ok(())
}
