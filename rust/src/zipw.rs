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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_test_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn zip_reads_back() {
        let dir = std::env::temp_dir().join(format!("sm_test_zip_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zp = dir.join("t.zip");
        let files = vec![
            (
                "nativePC/a.tex".to_string(),
                (0..5000u32).map(|i| (i % 251) as u8).collect::<Vec<u8>>(),
            ),
            ("nativePC/b.tex".to_string(), vec![7u8; 3000]),
        ];
        write_zip(&zp, &files).unwrap();
        let z = std::fs::read(&zp).unwrap();
        let (u16_at, u32_at) = (
            |o: usize| u16::from_le_bytes([z[o], z[o + 1]]) as usize,
            |o: usize| u32::from_le_bytes(z[o..o + 4].try_into().unwrap()) as usize,
        );
        // walk the local headers
        let mut o = 0;
        for (name, data) in &files {
            assert_eq!(u32_at(o), 0x04034b50);
            assert_eq!(u16_at(o + 8), 8); // deflate
            let (csize, usize_, nl) = (u32_at(o + 18), u32_at(o + 22), u16_at(o + 26));
            assert_eq!(&z[o + 30..o + 30 + nl], name.as_bytes());
            assert_eq!(usize_, data.len());
            let body = &z[o + 30 + nl..o + 30 + nl + csize];
            assert_eq!(&miniz_oxide::inflate::decompress_to_vec(body).unwrap(), data);
            assert_eq!(u32_at(o + 14) as u32, crc32(data));
            o += 30 + nl + csize;
        }
        // end record: 2 entries, central directory right after the data
        let e = z.len() - 22;
        assert_eq!(u32_at(e), 0x06054b50);
        assert_eq!(u16_at(e + 10), 2);
        assert_eq!(u32_at(e + 16), o);
        // same input, same bytes (the date is fixed on purpose)
        write_zip(&zp, &files).unwrap();
        assert_eq!(std::fs::read(&zp).unwrap(), z);
        assert!(!dir.join("t.zip.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
