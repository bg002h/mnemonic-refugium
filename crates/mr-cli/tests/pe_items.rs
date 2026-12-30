//! Phase PE (parallel epoch sweeps, `design/PLAN_mr_parallel_epochs.md`):
//! `create`'s output does not change when its guardrail sweeps run on
//! several threads.
//!
//! `pe_create_height_table_output_unchanged` compares against outputs of
//! `mr` built at **`f407627`** (the base of phase PE, before any sweep ran
//! in parallel), kept in `tests/snapshots/pe__create_height8_{out,err}.txt`.
//! They were written by running this file with `MR_PE_BASELINE_BIN` set to
//! that build's `mr`; without it the row compares. The run uses the
//! machine's cores.
//!
//! The spec PR 31 build changed one line of that output, the closing
//! checklist's "each co-signer, and each heir whose card is open, runs"
//! (spec §7), so the stdout snapshot carries that line as it now reads; a
//! sweep change still shows as a difference.
//!
//! Fold I FI-8 re-pinned one line of these stdout snapshots: the closing
//! checklist's signer-screen line, now once per shape ("before the first
//! deposit to shape 0 (id …), register shape 0's policy on a signer and
//! check its first `mr address --shape 0` on the screen", spec §7 `create`
//! *Root mode: day-0 checks*). Nothing else differs.
//!
//! The spec PR 32 build caps the reorder and lock-up window sweeps at two
//! horizons past the tip (spec §6 "How far `create` checks"), which would
//! leave about 15 epochs a row here; the run therefore passes
//! `--check-all-epochs`, so the sweeps still cover about 7,600 epochs a
//! row. The snapshots are unchanged: with the flag no checked-to line or
//! kit-note suffix is printed, and every row of this table already needs
//! `--reorder-slot` at its first receivable epoch, so the kit notes' new
//! reorder wording (spec §7 `create`) does not show here.

use crate::m11_common;
use crate::m13a_common;

use m13a_common as c13;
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

/// `bytes` as text, with the rows file's path and the scratch directory
/// replaced, so the snapshot does not depend on where the test ran.
fn normal(bytes: &[u8], rows: &str) -> String {
    let dir = env!("CARGO_TARGET_TMPDIR");
    let t = String::from_utf8_lossy(bytes)
        .replace("\r\n", "\n")
        .replace(rows, "<rows>")
        .replace(dir, "<scratch>");
    crate::m11_common::without_commit(&t)
}

#[test]
fn pe_create_height_table_output_unchanged() {
    // 8 rows of 16 operations on a height axis (Δ 65,536): `add-deadline-
    // height:1` on unit r of row r, `keep` on every other unit; the reorder,
    // open, far-lock and lock-up sweeps run over about 7,600 epochs a row.
    let mut text = String::new();
    for r in 0..8 {
        let ops: Vec<&str> = (0..16)
            .map(|u| {
                if u == r {
                    "add-deadline-height:1"
                } else {
                    "keep"
                }
            })
            .collect();
        text.push_str(&ops.join(" "));
        text.push('\n');
    }
    let rows = m11_common::scratch("pe-create-height8.rows", &text);
    let args = c13::Cr::new(&tr16())
        .table(&["--slots", &rows])
        .with(&[
            "--accept-set-end",
            "--check-all-epochs",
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
    let run = |bin: &std::ffi::OsStr| {
        std::process::Command::new(bin)
            .args(&args)
            .stdin(std::process::Stdio::null())
            .output()
            .expect("run mr")
    };
    let snap = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots");
    let out_path = snap.join("pe__create_height8_out.txt");
    let err_path = snap.join("pe__create_height8_err.txt");
    if let Some(base) = std::env::var_os("MR_PE_BASELINE_BIN") {
        let o = run(&base);
        assert_eq!(o.status.code(), Some(0), "{}", normal(&o.stderr, &rows));
        std::fs::write(&out_path, normal(&o.stdout, &rows)).expect("write stdout");
        std::fs::write(&err_path, normal(&o.stderr, &rows)).expect("write stderr");
        return;
    }
    let want_out = std::fs::read_to_string(&out_path).expect("stdout snapshot");
    let want_err = std::fs::read_to_string(&err_path).expect("stderr snapshot");
    let o = run(std::ffi::OsStr::new(env!("CARGO_BIN_EXE_mr")));
    assert_eq!(o.status.code(), Some(0), "{}", normal(&o.stderr, &rows));
    let (got_out, got_err) = (normal(&o.stdout, &rows), normal(&o.stderr, &rows));
    for (what, want, got) in [
        ("stdout", &want_out, &got_out),
        ("stderr", &want_err, &got_err),
    ] {
        if got != want {
            let diff: Vec<String> = want
                .split('\n')
                .zip(got.split('\n'))
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .take(10)
                .map(|(i, (a, b))| format!("line {}:\n  f407627: {a}\n  now:     {b}", i + 1))
                .collect();
            panic!(
                "{what} differs from f407627 ({} vs {} lines):\n{}",
                want.split('\n').count(),
                got.split('\n').count(),
                diff.join("\n")
            );
        }
    }
}
