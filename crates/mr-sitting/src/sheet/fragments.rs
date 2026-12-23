//! A camera or scanner can accumulate overlapping slices after a terminal resize.
//! The short ID groups slices. Completed records must still pass normal recovery checks.
use super::*;
use std::collections::BTreeMap;

pub(crate) const PREFIX: &str = "rs1/";
pub(crate) fn slice(id: &str, total: usize, offset: usize, bytes: &[u8]) -> Zeroizing<String> {
    use std::fmt::Write;
    let mut s = Zeroizing::new(String::with_capacity(40 + 2 * bytes.len()));
    write!(s, "{PREFIX}{id}/{total}/{offset}/").expect("string");
    for b in bytes {
        match *b {
            b'%' | b'\n' => write!(s, "%{b:02x}").expect("string"),
            _ => s.push(char::from(*b)),
        }
    }
    s
}

pub(super) fn expand(text: &str) -> std::result::Result<Zeroizing<String>, String> {
    let mut out = Zeroizing::new(String::with_capacity(MAX_SCANNER_BATCH));
    let mut groups = BTreeMap::new();
    let mut allocated = 0;
    for line in text.split(['\r', '\n']).filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix(PREFIX) {
            let fields: Vec<_> = rest.splitn(4, '/').collect();
            if fields.len() != 4 {
                return Err("Damaged QR fragment. Remove its line and rescan.".into());
            }
            let (id, total, start, content) = (fields[0], fields[1], fields[2], fields[3]);
            let n: usize = total.parse().map_err(|_| INVALID_SCAN)?;
            let start: usize = start.parse().map_err(|_| INVALID_SCAN)?;
            if id.len() != 16
                || !id.bytes().all(|b| b.is_ascii_hexdigit())
                || !(1..=4096).contains(&n)
                || content.is_empty()
                || !content.is_ascii()
                || start >= n
            {
                return Err(INVALID_SCAN.into());
            }
            if !groups.contains_key(&id) {
                allocated += n;
                if allocated > MAX_SCANNER_BATCH || groups.len() >= 1024 {
                    return Err(INVALID_SCAN.into());
                }
                groups.insert(id, Zeroizing::new(vec![0u8; n]));
            }
            let dest = groups.get_mut(id).ok_or(INVALID_SCAN)?;
            if dest.len() != n {
                return Err("Conflicting fragment lengths.".into());
            }
            let mut source = content.bytes();
            let mut offset = start;
            while let Some(mut v) = source.next() {
                if v == b'%' {
                    let hex = [
                        source.next().ok_or(INVALID_SCAN)?,
                        source.next().ok_or(INVALID_SCAN)?,
                    ];
                    v = u8::from_str_radix(
                        std::str::from_utf8(&hex).map_err(|_| INVALID_SCAN)?,
                        16,
                    )
                    .map_err(|_| INVALID_SCAN)?;
                }
                if offset >= n {
                    return Err(INVALID_SCAN.into());
                }
                if !(v.is_ascii_graphic() || v == b' ' || v == b'\n')
                    || (dest[offset] != 0 && dest[offset] != v)
                {
                    return Err("Conflicting QR fragments. Rescan that record.".into());
                }
                dest[offset] = v;
                offset += 1;
            }
        } else {
            if out.len() + line.len() + 1 > MAX_SCANNER_BATCH {
                return Err(INVALID_SCAN.into());
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    for (id, bytes) in groups {
        if let Some(first) = bytes.iter().position(|&b| b == 0) {
            let missing = bytes.iter().filter(|&&b| b == 0).count();
            return Err(format!(
                "Still needed: {missing} bytes of QR {id} starting at offset {first}. Add the remaining page(s)."
            ));
        }
        if !crate::session::sha256_hex(&bytes).starts_with(id) {
            return Err("QR fragment checksum failed. Rescan the record.".into());
        }
        if out.len() + bytes.len() + 1 > MAX_SCANNER_BATCH {
            return Err(INVALID_SCAN.into());
        }
        out.push_str(std::str::from_utf8(&bytes).map_err(|_| INVALID_SCAN)?);
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlaps_duplicates_and_resized_pages_agree_byte_for_byte() {
        let original = "header words\n%test/abc";
        let hash = crate::session::sha256_hex(original.as_bytes());
        let id = &hash[..16];
        let a = slice(id, original.len(), 0, &original.as_bytes()[..12]);
        let b = slice(id, original.len(), 8, &original.as_bytes()[8..]);
        let joined = format!("{}\n{}\n{}", *b, *a, *b);
        assert_eq!(*expand(&joined).unwrap(), format!("{original}\n"));
        assert!(expand(&b).unwrap_err().contains("offset 0"));
        let bad = slice(id, original.len(), 10, b"z");
        assert!(
            expand(&format!("{joined}\n{}", *bad))
                .unwrap_err()
                .contains("Conflicting")
        );
    }
}
