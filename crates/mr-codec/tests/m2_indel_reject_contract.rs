//! Port of md-codec's `tests/indel_reject_contract.rs` to mr1 (plan M2 RED).
//!
//! The verifying path ([`codex32::unwrap`]) fails closed on a string whose
//! length changed (an inserted or deleted symbol): it never corrects, so an
//! indel oracle built on it (the toolkit's `repair --max-indel` for md1) can
//! trust a pass. The correcting path corrects substitutions only and never
//! turns an indel back into the original.

use mr_codec::Error;
use mr_codec::codex32;
use mr_codec::repair;

fn fixture() -> Vec<String> {
    (0..4u8)
        .map(|k| codex32::wrap(&[(k * 5) % 32; 60]).unwrap())
        .collect()
}

#[test]
fn m2_port_indel_insert_rejected() {
    let s = &fixture()[0];
    let mut chars: Vec<char> = s.chars().collect();
    chars.insert(3 + 10, 'p');
    let bad: String = chars.into_iter().collect();
    assert_eq!(codex32::unwrap(&bad), Err(Error::ChecksumInvalid));
}

#[test]
fn m2_port_indel_delete_rejected() {
    let s = &fixture()[0];
    let mut chars: Vec<char> = s.chars().collect();
    chars.remove(3 + 10);
    let bad: String = chars.into_iter().collect();
    assert_eq!(codex32::unwrap(&bad), Err(Error::ChecksumInvalid));
}

#[test]
fn m2_port_indel_truncate_below_checksum() {
    let s = &fixture()[0];
    let trimmed: String = s.chars().take(3 + 5).collect();
    assert_eq!(codex32::unwrap(&trimmed), Err(Error::TooFewSymbols(5)));
    assert!(repair::repair(&[trimmed.as_str()]).is_err());
}

#[test]
fn m2_port_indel_set_fails_closed() {
    let set = fixture();
    let mut cs = set.clone();
    let mut chars: Vec<char> = cs[0].chars().collect();
    chars.insert(3 + 8, 'q');
    cs[0] = chars.into_iter().collect();
    // Verify-only: the changed string is refused, its siblings pass.
    assert_eq!(codex32::unwrap(&cs[0]), Err(Error::ChecksumInvalid));
    for s in &cs[1..] {
        assert!(codex32::unwrap(s).is_ok());
    }
    // Repair never gives the original set back from an indel.
    // Measured: refused as uncorrectable, deterministically; a regression to
    // a miscorrection (any `Ok`) fails here.
    assert_eq!(
        repair::repair(&cs),
        Err(Error::InString {
            index: 0,
            error: Box::new(Error::Uncorrectable)
        }),
        "an indel must never self-correct"
    );
    // Nor does a deletion.
    let mut cs = set.clone();
    let mut chars: Vec<char> = cs[3].chars().collect();
    chars.remove(3 + 30);
    cs[3] = chars.into_iter().collect();
    assert_eq!(
        repair::repair(&cs),
        Err(Error::InString {
            index: 3,
            error: Box::new(Error::Uncorrectable)
        })
    );
}
