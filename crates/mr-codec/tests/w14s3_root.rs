//! W-14 stage 3's codec rows (TRACE section "W-14 stage 3: root plates
//! name letters"; plan `design/PLAN_w14s3.md`). Each test is named as its
//! TRACE row. The CLI rows are in `crates/mr-cli/tests/w14s3_cli.rs`.

use mr_codec::root::{self, Source};
use mr_codec::seeds::mask_of;

/// 237 coin flips from a label (H when the bit is 1).
fn flips(label: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut bits = Vec::new();
    let mut i = 0u32;
    while bits.len() < 237 {
        let mut h = Sha256::new();
        h.update(label.as_bytes());
        h.update(i.to_be_bytes());
        for b in h.finalize() {
            for k in (0..8).rev() {
                bits.push((b >> k) & 1);
            }
        }
        i += 1;
    }
    bits.iter()
        .take(237)
        .map(|b| if *b == 1 { "H" } else { "T" })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn w14s3_root_t4m_gone() {
    // Spec 4.1 item 3, 8.1: `root_from_draws` with mask 0 returns Ok;
    // `check_root` on a mask-0 letter-A root returns Ok. (That
    // `Error::RootMaskEmpty` does not exist is compile-time: `m9_guard`'s
    // list of variants loses it.)
    let e = root::root_from_draws(Source::Coins, &flips("w14s3 t4m gone"), 0)
        .expect("a root with mask 0 is made");
    assert_eq!(mask_of(&e[..]), 0);
    root::check_root(1, &e).expect("a mask-0 letter-A root is accepted");
    let mut z = [0u8; 32];
    z[31] = 1;
    assert_eq!(mask_of(&z), 0);
    root::check_root(1, &z).expect("another mask-0 letter-A root is accepted");
}

#[test]
fn w14s3_failure_kind_non_exhaustive() {
    // Spec 4.4, 8.1: `FailureKind` carries `#[non_exhaustive]` (a source
    // read of `src/api/typed.rs`).
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/api/typed.rs");
    let text = std::fs::read_to_string(&path).expect("typed.rs");
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.trim_start().starts_with("pub enum FailureKind"))
        .expect("pub enum FailureKind");
    let mut attrs = Vec::new();
    let mut i = at;
    while i > 0 {
        i -= 1;
        let l = lines[i].trim_start();
        if l.starts_with("#[") || l.starts_with("//") {
            attrs.push(l);
        } else {
            break;
        }
    }
    assert!(
        attrs.contains(&"#[non_exhaustive]"),
        "FailureKind lacks #[non_exhaustive]; its attributes: {attrs:?}"
    );
}
