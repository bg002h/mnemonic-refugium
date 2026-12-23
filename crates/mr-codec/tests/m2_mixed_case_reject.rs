//! Port of md-codec's `tests/mixed_case_reject.rs` to mr1 (plan M2 RED).
//!
//! BIP 173: a string must not mix upper and lower case. All-upper (the QR
//! form) and all-lower are valid. The refusal holds at both boundaries, the
//! verifying [`codex32::unwrap`] and the correcting [`repair::repair`], and
//! case is judged per string, so a wholly upper-case string among lower-case
//! siblings is legal.

use mr_codec::Error;
use mr_codec::codex32::{self, ALPHABET};
use mr_codec::repair;

fn one() -> String {
    codex32::wrap(&[3, 1, 4, 1, 5, 9, 2, 6]).unwrap()
}

fn many() -> Vec<String> {
    (0..3u8)
        .map(|k| codex32::wrap(&[k + 1; 50]).unwrap())
        .collect()
}

fn refusal_of_string(r: Result<repair::Repair, Error>, index: usize) -> Error {
    match r {
        Err(Error::InString { index: i, error }) => {
            assert_eq!(i, index);
            *error
        }
        other => panic!("expected a refusal of string {index}, got {other:?}"),
    }
}

#[test]
fn m2_port_mixed_case_unwrap_rejects_mixed_data_char() {
    let s = one();
    let mut chars: Vec<char> = s.chars().collect();
    for c in chars.iter_mut().skip(3) {
        if c.is_ascii_lowercase() {
            *c = c.to_ascii_uppercase();
            break;
        }
    }
    let mixed: String = chars.into_iter().collect();
    assert_eq!(codex32::unwrap(&mixed), Err(Error::MixedCase));
}

#[test]
fn m2_port_mixed_case_unwrap_rejects_mixed_hrp() {
    let s = one();
    assert_eq!(
        codex32::unwrap(&format!("Mr1{}", &s[3..])),
        Err(Error::MixedCase)
    );
    assert_eq!(
        codex32::unwrap(&format!("mR1{}", &s[3..])),
        Err(Error::MixedCase)
    );
}

#[test]
fn m2_port_mixed_case_unwrap_accepts_uppercase_round_trip() {
    let s = one();
    assert_eq!(
        codex32::unwrap(&s.to_uppercase()).unwrap(),
        vec![3, 1, 4, 1, 5, 9, 2, 6]
    );
}

#[test]
fn m2_port_mixed_case_repair_accepts_cross_string_case_heterogeneity() {
    let s = many();
    let mut set = s.clone();
    set[0] = set[0].to_uppercase();
    let r = repair::repair(&set).unwrap();
    assert!(!r.corrected());
    assert_eq!(r.strings, set, "each string keeps its own case");
}

#[test]
fn m2_port_mixed_case_repair_rejects_internally_mixed_string() {
    let s = many();
    let mut set = s.clone();
    set[1] = format!("MR1{}", &s[1][3..]);
    assert_eq!(refusal_of_string(repair::repair(&set), 1), Error::MixedCase);
}

#[test]
fn m2_port_mixed_case_repair_accepts_all_upper() {
    let s = many();
    let set: Vec<String> = s.iter().map(|c| c.to_uppercase()).collect();
    let r = repair::repair(&set).unwrap();
    assert!(r.corrections.is_empty());
    assert_eq!(r.strings, set);
}

/// md's key pin: a string that is internally mixed AND carries a correctable
/// error is refused, not corrected (the correction branch must check case
/// too, or a 0-error mixed string refuses while a 1-error one is accepted).
#[test]
fn m2_port_mixed_case_repair_rejects_mixed_with_symbol_error() {
    let s = many();
    let mut cs: Vec<char> = s[0].chars().collect();
    for c in cs.iter_mut().skip(3) {
        if ALPHABET.contains(*c) {
            *c = ALPHABET.chars().find(|&a| a != *c).unwrap();
            break;
        }
    }
    let corrupted: String = cs.into_iter().collect();
    assert!(repair::repair(&[corrupted.as_str()]).unwrap().corrected());
    let mut set = s.clone();
    set[0] = format!("MR1{}", &corrupted[3..]);
    assert_eq!(refusal_of_string(repair::repair(&set), 0), Error::MixedCase);
}

/// An upper-case string with an error is corrected in upper case: the output
/// is never mixed (md-cli's whole-branch review M-9).
#[test]
fn m2_port_mixed_case_repair_keeps_upper_case() {
    let s = one().to_uppercase();
    let mut c: Vec<char> = s.chars().collect();
    c[5] = if c[5] == 'Q' { 'P' } else { 'Q' };
    let bad: String = c.into_iter().collect();
    let r = repair::repair(&[bad.as_str()]).unwrap();
    assert_eq!(r.strings, vec![s]);
    assert!(codex32::unwrap(&r.strings[0]).is_ok());
}
