//! E-OS-1.10 item 4, the residue row (FIX_mr_sitting_memlock_e_os_1.md §6.2):
//! after `sit` (on an approval, on a pty) ended, the process's memory holds none of the
//! fixture secrets. Built only with the cargo feature `residue-row`, which
//! makes step 4's dumpable step a no-op and parks the session after its end
//! text; the test reads every readable mapping of the child through
//! `/proc/<pid>/maps` and `/proc/<pid>/mem` (the bytes `gcore` writes).
//!
//! Run: `cargo nextest run --locked -p mr-sitting --features residue-row --test residue`.

#![cfg(target_os = "linux")]
#![allow(dead_code)]

#[path = "common/mod.rs"]
mod common;

use common::drive::{self, Drive};
use common::{Opts, Pty, RuntimeDir};
use std::os::unix::fs::FileExt;

/// The passphrase typed in the line-mode runs (a fixture, not a real secret).
const PASS: &str = "residue-fixture-passphrase";

/// The end of ST-END-19: the last text a TUI sitting prints.
const END_MARK: &str = "close this terminal window now.";

/// What must not be in the child's memory: the passphrase, the ms1 string, and
/// every three consecutive words (each of 4 or more letters) of seed C's words.
fn needles(ms1: &str, with_pass: bool) -> Vec<String> {
    let mut n = vec![ms1.to_owned()];
    if with_pass {
        n.push(PASS.to_owned());
    }
    let words: Vec<String> = common::c_words()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    for w in words.windows(3) {
        if w.iter().all(|x| x.chars().count() >= 4) {
            n.push(w.join(" "));
        }
    }
    n
}

/// Seed C's ms1 string (its entropy is §9.6's).
fn ms1() -> String {
    mr_codec::root::entropy_plate_string(&common::c_entropy()).expect("ms1 string")
}

/// The needles found in the readable mappings of `pid`: `(needle prefix, mapping)`.
fn finds(pid: u32, needles: &[String]) -> Vec<String> {
    let maps = std::fs::read_to_string(format!("/proc/{pid}/maps")).expect("maps");
    let mem = std::fs::File::open(format!("/proc/{pid}/mem")).expect("mem: ptrace access");
    let longest = needles.iter().map(String::len).max().unwrap_or(0);
    let mut found = Vec::new();
    let mut scanned = 0u64;
    for line in maps.lines() {
        let mut f = line.split_whitespace();
        let range = f.next().expect("range");
        let perms = f.next().expect("perms");
        let name = f.nth(3).unwrap_or("");
        if !perms.starts_with('r') || name.starts_with("[vvar") || name == "[vsyscall]" {
            continue;
        }
        let (a, b) = range.split_once('-').expect("range");
        let (mut at, end) = (
            u64::from_str_radix(a, 16).expect("hex"),
            u64::from_str_radix(b, 16).expect("hex"),
        );
        const CHUNK: u64 = 1 << 20;
        while at < end {
            let len = usize::try_from((end - at).min(CHUNK)).expect("chunk");
            let mut buf = vec![0u8; len];
            // A page that cannot be read (a guard or device page) is skipped.
            if mem.read_exact_at(&mut buf, at).is_ok() {
                scanned += len as u64;
                for n in needles {
                    if buf.windows(n.len()).any(|w| w == n.as_bytes()) {
                        found.push(format!("{} @ {range} {name}", &n[..n.len().min(12)]));
                    }
                }
            }
            // The next chunk starts a needle's length early, so none is split.
            let step = len as u64;
            at += if step > longest as u64 {
                step - longest as u64
            } else {
                step
            };
        }
    }
    assert!(
        scanned > 1 << 20,
        "read only {scanned} bytes: no ptrace access?"
    );
    found
}

/// The usual options with the env var that turns the residue row on in the child.
fn residue_opts(rt: &std::path::Path) -> Opts<'_> {
    let mut o = Opts::wrapped(rt);
    o.env.push(("MR_SITTING_RESIDUE_ROW", "1".to_owned()));
    o
}

/// `sit` on an approval made from `plan-c.txt`, on a pty (the approval route refuses a line
/// terminal), beside the finalizer seam, with the residue row on in the child.
fn start(rt: &RuntimeDir) -> (common::Seam, Pty) {
    let approval = common::approval_fixture("plan-c.txt", &rt.0);
    let hb = rt.0.join("hb");
    let seam = common::seam();
    let p = Pty::start(
        &seam.bin(),
        &[
            "sit",
            "--plan",
            approval.to_str().expect("utf-8"),
            "--hand-back",
            hb.to_str().expect("utf-8"),
        ],
        &residue_opts(&rt.0),
    );
    (seam, p)
}

/// Seed C with [`PASS`] as its passphrase, the backups skipped (a test network), the drive stopping
/// when the body holds `until`.
fn drive_to(p: &mut Pty, until: &str) {
    let mut d = Drive::c().skipping().until(until);
    d.pass = vec![('C', PASS.to_owned())];
    drive::drive(p, &d);
}

/// The normal end, to the last text a TUI sitting prints, then reads the memory for `needles`.
fn end_run(needles: &[String]) {
    let rt = RuntimeDir::new();
    let (_seam, mut p) = start(&rt);
    drive_to(&mut p, "Result check for the desktop");
    p.send("\r");
    // The route-2 end prints no text once the TUI is left: the session is wiped and parked then.
    p.wait_for("\x1b[?1049l");
    let found = finds(p.pid(), needles);
    assert!(found.is_empty(), "secrets left in memory: {found:?}");
}

/// The normal end (ST-END-02).
#[test]
fn ms_eos_residue_end() {
    end_run(&needles(&ms1(), true));
}

/// A typed stop (ST-END-03) at the wallet check: Ctrl-Q, `y`, after the seed and its passphrase
/// were typed.
#[test]
fn ms_eos_residue_quit() {
    quit_at("Press Enter to check the wallet.");
}

/// A typed stop at the finalize step: Ctrl-Q, `y`.
#[test]
fn ms_eos_residue_tui_quit() {
    quit_at("Wallet check passed");
}

fn quit_at(screen: &str) {
    let rt = RuntimeDir::new();
    let (_seam, mut p) = start(&rt);
    drive_to(&mut p, screen);
    p.send("\x11");
    p.wait_body("ST-Q-01", |r| r.join(" ").contains("quit the sitting?"));
    p.send("y");
    p.wait_for(END_MARK);
    let found = finds(p.pid(), &needles(&ms1(), true));
    assert!(found.is_empty(), "secrets left in memory: {found:?}");
}

/// The scan can find: the end text itself is in the child's read-only data, so a scan for it
/// must succeed (a control for the empty results above).
#[test]
fn ms_eos_residue_control() {
    let rt = RuntimeDir::new();
    let (_seam, mut p) = start(&rt);
    drive_to(&mut p, "Result check for the desktop");
    p.send("\r");
    p.wait_for("\x1b[?1049l");
    let found = finds(p.pid(), &[END_MARK.to_owned()]);
    assert!(
        !found.is_empty(),
        "the scan does not find a string the child holds"
    );
}
