//! The build stamp (spec §3.1, §5, K23).

/// I2's `made-by` commit: `stamp` when it is 8 lowercase hex digits, else
/// `00000000` (`unknown`, `<commit8>-dirty` and anything else).
pub fn made_by_commit(stamp: &str) -> String {
    if stamp.len() == 8
        && stamp
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        stamp.to_owned()
    } else {
        "00000000".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::made_by_commit;

    #[test]
    fn ms_made_by_stamp() {
        assert_eq!(made_by_commit("ee692025"), "ee692025");
        for stamp in ["ee692025-dirty", "unknown", "EE692025", "ee69202", ""] {
            assert_eq!(made_by_commit(stamp), "00000000", "{stamp:?}");
        }
    }
}
