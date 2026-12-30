//! Phase GS (guard-sweep speed, `design/PLAN_mr_guard_sweep_speed.md`):
//! `create`, `decode` and `verify` print exactly what they printed before
//! the path skeletons and the `open_somewhere` memo.
//!
//! The rows compare against outputs of `mr` built at **`9df167e`** (the
//! plan's base, before either cache), kept in
//! `tests/snapshots/gs__{create_height31,decode_marked,verify_marked}_{out,err}.txt`.
//! They were written by running this file with `MR_GS_BASELINE_BIN` set to
//! that build's `mr`; without it the rows compare. They pass at RED by
//! design.
//!
//! Fold I FI-8 re-pinned one line of these stdout snapshots: the closing
//! checklist's signer-screen line, now once per shape ("before the first
//! deposit to shape 0 (id …), register shape 0's policy on a signer and
//! check its first `mr address --shape 0` on the screen", spec §7 `create`
//! *Root mode: day-0 checks*). Nothing else differs.
//!
//! Errata E150 added one line above the letter line of each seat whose
//! seed `create` was not given; nothing else differs.
//!
//! The last line of the verify stdout snapshot was re-pinned again: a card
//! compared with nothing now says that only the card was read.
//!
//! The decode and verify cards are minted at test time by the head library
//! (`m11_common::Fx`), as phase PE's are. So those two goldens pin the output
//! *for that card*, not the card's bytes; the vector corpus's drift gate pins
//! those.

use crate::m11_common;
use crate::m13a_common;

use m11_common::{Fx, args, testnet};
use m13a_common as c13;
use mr_codec::eval::EpochAxis;
use mr_codec::header::OwnMark;
use std::path::Path;

/// The CLI's 16-unit height-axis template (`jf3_items.rs`, `tr16`).
fn tr16() -> String {
    let leaf = |i: usize| format!("and_v(v:pk(@{}),older({}))", i + 1, 1000 + i * 10);
    let pair = |a: usize, b: usize| format!("{{{},{}}}", leaf(a), leaf(b));
    let quad = |a: usize| format!("{{{},{}}}", pair(a, a + 1), pair(a + 2, a + 3));
    let oct = |a: usize| format!("{{{},{}}}", quad(a), quad(a + 4));
    let t = format!(
        "{{{},{{{},{{{},{{{},pk(@0)}}}}}}}}",
        oct(0),
        quad(8),
        pair(12, 13),
        leaf(14)
    );
    format!("tr(UNSPENDABLE(liana),{t})")
}

/// `bytes` as text, line ends normalised, with the rows file's path and the
/// scratch directory replaced, so the snapshot does not depend on where the
/// test ran.
fn normal(bytes: &[u8], rows: &str) -> String {
    let dir = env!("CARGO_TARGET_TMPDIR");
    let mut t = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
    if !rows.is_empty() {
        t = t.replace(rows, "<rows>");
    }
    crate::m11_common::without_commit(&t.replace(dir, "<scratch>"))
}

/// Runs `args` with `mr` at `9df167e` to write the snapshots `<name>_out`
/// and `<name>_err` (with `MR_GS_BASELINE_BIN`), or with this build's `mr`
/// to compare against them. `rows` is a path to normalise ("" for none).
fn golden(name: &str, args: &[String], rows: &str, want_code: i32) {
    let run = |bin: &std::ffi::OsStr| {
        std::process::Command::new(bin)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
            .expect("run mr")
    };
    let snap = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let out_path = snap.join(format!("gs__{name}_out.txt"));
    let err_path = snap.join(format!("gs__{name}_err.txt"));
    if let Some(base) = std::env::var_os("MR_GS_BASELINE_BIN") {
        let o = run(&base);
        assert_eq!(
            o.status.code(),
            Some(want_code),
            "{}",
            normal(&o.stderr, rows)
        );
        std::fs::write(&out_path, normal(&o.stdout, rows)).expect("write stdout");
        std::fs::write(&err_path, normal(&o.stderr, rows)).expect("write stderr");
        return;
    }
    let read = |p: &Path| {
        std::fs::read_to_string(p)
            .expect("a snapshot")
            .replace("\r\n", "\n")
    };
    let (want_out, want_err) = (read(&out_path), read(&err_path));
    let o = run(std::ffi::OsStr::new(env!("CARGO_BIN_EXE_mr")));
    assert_eq!(
        o.status.code(),
        Some(want_code),
        "{}",
        normal(&o.stderr, rows)
    );
    let (got_out, got_err) = (normal(&o.stdout, rows), normal(&o.stderr, rows));
    for (what, want, got) in [
        ("stdout", &want_out, &got_out),
        ("stderr", &want_err, &got_err),
    ] {
        if got != want {
            let (wl, gl): (Vec<&str>, Vec<&str>) =
                (want.split('\n').collect(), got.split('\n').collect());
            // Lines past the shorter side are listed too (against "<none>").
            let diff: Vec<String> = (0..wl.len().max(gl.len()))
                .filter(|&i| wl.get(i) != gl.get(i))
                .take(10)
                .map(|i| {
                    format!(
                        "line {}:\n  9df167e: {}\n  now:     {}",
                        i + 1,
                        wl.get(i).copied().unwrap_or("<none>"),
                        gl.get(i).copied().unwrap_or("<none>")
                    )
                })
                .collect();
            panic!(
                "{name} {what} differs from 9df167e ({} vs {} lines):\n{}",
                wl.len(),
                gl.len(),
                diff.join("\n")
            );
        }
    }
}

#[test]
fn gs_create_height31_output_unchanged() {
    // 31 rows of 16 operations on a height axis (Δ 65,536, the default
    // capped sweeps): `add-deadline-height:1` (rows 1-16) or `:2` (rows
    // 17-31) on unit r mod 16, `keep` on every other unit. The uncapped open
    // scan runs over about 7,600 epochs a row.
    let mut text = String::new();
    for r in 1..=31 {
        let j = if r <= 16 { 1 } else { 2 };
        let ops: Vec<String> = (0..16)
            .map(|u| {
                if u == r % 16 {
                    format!("add-deadline-height:{j}")
                } else {
                    "keep".to_owned()
                }
            })
            .collect();
        text.push_str(&ops.join(" "));
        text.push('\n');
    }
    let rows = m11_common::scratch("gs-create-height31.rows", &text);
    let args = c13::Cr::new(&tr16())
        .table(&["--slots", &rows])
        .with(&[
            "--accept-set-end",
            "--reorder-slot",
            "--far-slot",
            "--lockup-slot",
            "--lockup-no-window",
            "--accept-deadline",
            "--delta-blocks",
            "65536",
            "--anchor-height",
            "1300000",
        ])
        .args();
    golden("create_height31", &args, &rows, 0);
}

/// The marked card: owner/heir on a height axis (Δ 65,536, so each open
/// scan runs about 7,600 epochs), with a consent-marked row that is never
/// open (§3's warning), a consent-marked row that is open, a marked row with
/// the bit clear and an unmarked row.
fn marked() -> Fx {
    let mut fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))")
        .axis(EpochAxis {
            delta_height: Some(65_536),
            ..EpochAxis::none()
        })
        .rows(&[
            "keep shift:+1",
            "keep open",
            "keep shift:+2",
            "keep shift:+3",
        ]);
    fx.own_wallet = Some(vec![
        OwnMark::Marked { open_consent: true },
        OwnMark::Marked { open_consent: true },
        OwnMark::Marked {
            open_consent: false,
        },
        OwnMark::Unmarked,
    ]);
    fx
}

#[test]
fn gs_decode_marked_card_output_unchanged() {
    let mut a = args("decode", &marked().strings(), &[]);
    a.extend(testnet());
    golden("decode_marked", &a, "", 0);
}

#[test]
fn gs_verify_marked_card_output_unchanged() {
    let mut a = args("verify", &marked().strings(), &[]);
    a.extend(testnet());
    golden("verify_marked", &a, "", 0);
}
