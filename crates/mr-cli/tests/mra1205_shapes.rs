//! FIX_mra1205_shapes (Codex mr audit 12-05, cli-3a, cli-3b): `create
//! --shapes FILE` reads FILE once; the re-mint sheet prints the text the
//! card was made from (spec §7 *Re-mint lines on a shapes or root-mode
//! card*: "the shapes file printed in full").
//!
//! The file is a FIFO served by a thread that hands out a different text
//! on each open (or unlinks itself after the first), so a second read is
//! observed deterministically ("opens served: N" on stderr).
#![cfg(target_os = "linux")]
use std::os::unix::ffi::OsStrExt;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use crate::fj1_common;
use crate::m11_common::{code, out};
use crate::m13a_common::run_with_stdin;
use crate::root_fixtures::{self, Journey};

const NET: &str = "testnet";
const DEV: &str = "Alice's phone\n";
const T0: &str = "wsh(or_d(pk(@1),and_v(v:pkh(@0),older(52560))))";
const CHANGED: &str = "# CHANGED AFTER THE CARD WAS MADE\n";

fn journey(file: &str) -> Journey {
    let mut j = root_fixtures::j1();
    j.shapes_file = Some(file.to_owned());
    j.keys_from_children(mr_codec::Network::Testnet, "");
    j.keys = j
        .keys
        .iter()
        .map(|k| match k.split_once('=') {
            Some(("@0", r)) => format!("@1={r}"),
            Some(("@1", r)) => format!("@0={r}"),
            _ => k.clone(),
        })
        .collect();
    j
}

type Served = (
    String,
    Arc<AtomicUsize>,
    Arc<AtomicBool>,
    std::thread::JoinHandle<()>,
);

/// A FIFO that serves `seq[i]` to the i-th open; past the end it keeps
/// serving the last item. An item `None` unlinks the FIFO (a later open
/// fails with ENOENT). Returns (path, opens counter, stop flag, thread).
fn serve(seq: Vec<Option<String>>, name: &str) -> Served {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("mra1205_shapes");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    let _ = std::fs::remove_file(&p);
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let n = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (n2, stop2, p2) = (n.clone(), stop.clone(), p.clone());
    let h = std::thread::spawn(move || {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut i = 0usize;
        while !stop2.load(Ordering::Relaxed) {
            let item = seq[i.min(seq.len() - 1)].clone();
            let Some(text) = item else {
                let _ = std::fs::remove_file(&p2);
                return;
            };
            match std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(&p2)
            {
                Ok(mut f) => {
                    f.write_all(text.as_bytes()).unwrap();
                    drop(f);
                    n2.fetch_add(1, Ordering::SeqCst);
                    i += 1;
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(2)),
            }
        }
    });
    (p.to_string_lossy().into_owned(), n, stop, h)
}

/// `args` with the value of `--shapes` replaced by `path`; returns the
/// text of the file it named.
fn swap_shapes(args: &mut [String], path: &str) -> String {
    let i = args.iter().position(|x| x == "--shapes").unwrap();
    let text = std::fs::read_to_string(&args[i + 1]).unwrap();
    args[i + 1] = path.to_owned();
    text
}

/// The lines of the first "the shapes file, in full" block in `text`.
fn sheet(text: &str) -> Option<String> {
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.trim_start().starts_with("the shapes file, in full"))?;
    let mut s = String::new();
    for l in &ls[at + 1..] {
        let l = l.strip_prefix("    ").unwrap_or(l);
        if l.is_empty() {
            s.push('\n');
            continue;
        }
        let Some(b) = l.strip_prefix("  ") else { break };
        s.push_str(b);
        s.push('\n');
    }
    Some(s)
}

fn stop_and_count(stop: &AtomicBool, h: std::thread::JoinHandle<()>, n: &AtomicUsize) {
    stop.store(true, Ordering::Relaxed);
    h.join().unwrap();
    eprintln!("opens served: {}", n.load(Ordering::SeqCst));
}

/// cli-3a: the file changes between reads; the sheet prints what the card
/// was made from.
#[test]
fn triage_shapes_file_changed_between_reads_sheet_matches_card() {
    let a_text = format!("template {T0}\nslots none\n");
    let b_text = format!("{a_text}{CHANGED}");
    let j = journey(&a_text);
    let (p, n, stop, h) = serve(vec![Some(a_text.clone()), Some(b_text)], "changed.fifo");
    let mut args = j.create_args(NET, false);
    swap_shapes(&mut args, &p);
    let o = run_with_stdin(&args, DEV);
    stop_and_count(&stop, h, &n);
    code(&o, 0);
    let s = sheet(&out(&o)).expect("a shapes file on the sheet");
    assert_eq!(
        s, a_text,
        "the sheet prints another file than the card was made from"
    );
}

/// cli-3b: a second open fails; the sheet still carries the shapes file.
#[test]
fn triage_shapes_file_second_read_fails_sheet_keeps_file() {
    let a_text = format!("template {T0}\nslots none\n");
    let j = journey(&a_text);
    let (p, n, stop, h) = serve(vec![Some(a_text.clone()), None], "vanish.fifo");
    let mut args = j.create_args(NET, false);
    swap_shapes(&mut args, &p);
    let o = run_with_stdin(&args, DEV);
    stop_and_count(&stop, h, &n);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let s = sheet(&out(&o));
    assert_eq!(
        s.as_deref(),
        Some(a_text.as_str()),
        "a failed second read became an absent shapes file"
    );
}

/// cli-3a on a chain run (`--addendum-to`, read at chainrun step 7): the
/// sheet prints what the card was made from.
#[test]
fn fix_shapes_addendum_file_changed_between_reads_sheet_matches_card() {
    let parent = fj1_common::n();
    let mut args = fj1_common::a_args(&parent, &[]);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("mra1205_shapes");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("addendum.fifo").to_string_lossy().into_owned();
    let a_text = swap_shapes(&mut args, &path);
    let b_text = format!("{a_text}{CHANGED}");
    let (p, n, stop, h) = serve(vec![Some(a_text.clone()), Some(b_text)], "addendum.fifo");
    assert_eq!(p, path);
    let o = fj1_common::create_output(&args);
    stop_and_count(&stop, h, &n);
    code(&o, 0);
    let s = sheet(&out(&o)).expect("a shapes file on the sheet");
    assert_eq!(
        s, a_text,
        "the sheet prints another file than the card was made from"
    );
}

/// cli-3a on a room successor (`--supersedes … --room`, read at chainrun
/// step 10): the sheet prints what the card was made from.
#[test]
fn fix_shapes_room_successor_file_changed_between_reads_sheet_matches_card() {
    let parent = fj1_common::n();
    let mut args = fj1_common::r_args(&parent, &[]);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("mra1205_shapes");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("room.fifo").to_string_lossy().into_owned();
    let a_text = swap_shapes(&mut args, &path);
    let b_text = format!("{a_text}{CHANGED}");
    let (p, n, stop, h) = serve(vec![Some(a_text.clone()), Some(b_text)], "room.fifo");
    assert_eq!(p, path);
    let o = fj1_common::create_output(&args);
    stop_and_count(&stop, h, &n);
    code(&o, 0);
    let s = sheet(&out(&o)).expect("a shapes file on the sheet");
    assert_eq!(
        s, a_text,
        "the sheet prints another file than the card was made from"
    );
}
