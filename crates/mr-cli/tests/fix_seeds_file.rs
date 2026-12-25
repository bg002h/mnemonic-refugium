//! FIX seeds file (errata E106): `--seeds-file <file>` reads the seeds from
//! a file only its owner can read, in the `--seeds -` prompt's grammar, at
//! the seeds' turn; each refusal names the file by its place, never by its
//! path or content.
#![cfg(unix)]

use crate::seeds_stdin::run_raw;
use crate::{m11_common, m13a_common, m13b_common};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::Output;

const PROMPT: &str = "seeds: type each seed's words or its ms1 plate, one seed per line, seed 1 first, then an empty line to end:";
const NOTE: &str = "note: the seeds were read from `--seeds-file`; a seeds file is a plaintext copy of each seed in it: keep it on this offline computer, and delete it when it is no longer needed";
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

fn all(o: &Output) -> String {
    m11_common::all(o)
}

/// A fresh directory under the test target dir, unique per call.
fn fresh_dir(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "fix_seeds_file-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make dir");
    d
}

/// Writes `bytes` to `dir/name` with `mode` (set explicitly, umask aside).
fn write_mode(dir: &std::path::Path, name: &str, bytes: &[u8], mode: u32) -> String {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join(name);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&p)
        .expect("create seeds file");
    f.write_all(bytes).expect("write seeds file");
    drop(f);
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).expect("chmod");
    p.to_string_lossy().into_owned()
}

fn fx_seeds() -> (m11_common::Fx, String) {
    let fx = m11_common::Fx::new(OH);
    let specs: Vec<&mr_codec::corpus_m10a::SeedSpec> = fx.owners.iter().collect();
    let sd = m11_common::seeds_arg(&specs);
    (fx, sd)
}

/// The read verbs' argv on the OH fixture, the seeds given by `seeds`
/// (`["--seeds", "-"]` or `["--seeds-file", F, …]`).
fn read_args(v: &str, fx: &m11_common::Fx, seeds: &[&str]) -> Vec<String> {
    let mut a = m11_common::args(v, &fx.strings(), &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    if v != "verify" && v != "export" {
        a.extend(["--epoch".into(), "0".into(), "--slot".into(), "0".into()]);
        a.extend(m11_common::tip_args());
    }
    if v == "address" {
        a.extend(["--index".into(), "0".into()]);
    }
    a.extend(seeds.iter().map(|s| (*s).to_owned()));
    a
}

fn assert_no_seed_echo(o: &Output, sd: &str, what: &str) {
    let text = all(o);
    for (i, seed) in sd.split(',').enumerate() {
        assert!(!text.contains(seed), "{what}: seed {} is echoed", i + 1);
    }
}

fn assert_passed(o: &Output) {
    assert_eq!(code(o), 0, "{}", all(o));
    let out = m11_common::out(o);
    assert!(out.contains("seed 1 → seat @0"), "{out}");
    assert!(out.contains("seed 2 → seat @1"), "{out}");
    assert!(out.contains("verify: passed"), "{out}");
}

/// A 0600 file of the seeds, one per line (a byte-order mark, a leading
/// blank line, CRLF on one, trailing blank lines): the `--seeds -` run, no
/// prompt, the plaintext note on stderr.
#[test]
fn fix_seeds_file_reads() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("reads");
    let seeds: Vec<&str> = sd.split(',').collect();
    let body = format!("\u{feff}\n{}\r\n{}\n\n  \n", seeds[0], seeds[1]);
    let f = write_mode(&d, "seeds.txt", body.as_bytes(), 0o600);
    let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &f]), "");
    assert_passed(&o);
    let e = m11_common::err(&o);
    assert!(!e.contains(PROMPT), "no seeds prompt: {e}");
    assert!(e.contains(NOTE), "{e}");
    assert!(!all(&o).contains(&f), "the path is not printed");
    assert_no_seed_echo(&o, &sd, "file");
    std::fs::remove_dir_all(&d).unwrap();
}

/// Two one-seed files, words-and-one-newline as toolkit `--phrase-out-dir`
/// writes them: read in the order given; the other order seats otherwise.
#[test]
fn fix_seeds_file_two_files() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("two");
    let seeds: Vec<&str> = sd.split(',').collect();
    let a = write_mode(&d, "a.txt", format!("{}\n", seeds[0]).as_bytes(), 0o600);
    let b = write_mode(&d, "b.txt", format!("{}\n", seeds[1]).as_bytes(), 0o400);
    let o = run_raw(
        &read_args("verify", &fx, &["--seeds-file", &a, "--seeds-file", &b]),
        "",
    );
    assert_passed(&o);
    let o = run_raw(
        &read_args("verify", &fx, &["--seeds-file", &b, "--seeds-file", &a]),
        "",
    );
    let out = m11_common::out(&o);
    assert!(!out.contains("seed 1 → seat @0"), "{}", all(&o));
    assert_no_seed_echo(&o, &sd, "swapped");
    std::fs::remove_dir_all(&d).unwrap();
}

/// `member`, `address`, `export`, `verify` and `create`: a file run is the
/// `--seeds -` run (exit, stdout).
#[test]
fn fix_seeds_file_every_verb() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("verbs");
    let lines = sd.replace(',', "\n");
    let f = write_mode(&d, "seeds.txt", format!("{lines}\n").as_bytes(), 0o600);
    for v in ["verify", "member", "address", "export"] {
        let by_stdin = run_raw(
            &read_args(v, &fx, &["--seeds", "-"]),
            &format!("{lines}\n\n"),
        );
        let by_file = run_raw(&read_args(v, &fx, &["--seeds-file", &f]), "");
        assert_eq!(code(&by_file), code(&by_stdin), "{v}: {}", all(&by_file));
        assert_eq!(
            m11_common::out(&by_file),
            m11_common::out(&by_stdin),
            "{v}: stdout"
        );
        assert!(m11_common::err(&by_file).contains(NOTE), "{v}");
        assert_no_seed_echo(&by_file, &sd, v);
    }
    let c = m13a_common::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let specs: Vec<&mr_codec::corpus_m10a::SeedSpec> = c.owners.iter().collect();
    let p = m11_common::seeds_arg(&specs);
    let cf = write_mode(
        &d,
        "create.txt",
        format!("{}\n", p.replace(',', "\n")).as_bytes(),
        0o600,
    );
    let by_stdin = c
        .clone()
        .with(&["--seeds", "-"])
        .run_in(&format!("{p}\n\n"));
    let by_file = run_raw(&c.clone().with(&["--seeds-file", &cf]).args(), "");
    assert_eq!(code(&by_stdin), 0, "{}", all(&by_stdin));
    assert_eq!(code(&by_file), 0, "{}", all(&by_file));
    assert_eq!(
        m11_common::out(&by_file),
        m11_common::out(&by_stdin),
        "create: stdout"
    );
    let u = m13b_common::Up::new(OH);
    let us = m11_common::seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let uf = write_mode(
        &d,
        "upgrade.txt",
        format!("{}\n", us.replace(',', "\n")).as_bytes(),
        0o600,
    );
    let by_stdin = u.clone().with(&["--seeds", &us]).run();
    let by_file = run_raw(&u.clone().with(&["--seeds-file", &uf]).args(), "");
    assert_eq!(code(&by_stdin), 0, "{}", all(&by_stdin));
    assert_eq!(code(&by_file), 0, "{}", all(&by_file));
    assert_eq!(
        m11_common::out(&by_file),
        m11_common::out(&by_stdin),
        "upgrade: stdout"
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// `--seed-language` and `--accept-seed-language` with `--seeds-file` are
/// the `--seeds -` run's (a file counts as `--seeds`).
#[test]
fn fix_seeds_file_seed_language() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("lang");
    let lines = sd.replace(',', "\n");
    let f = write_mode(&d, "s.txt", format!("{lines}\n").as_bytes(), 0o600);
    for extra in [
        &["--seed-language", "1=english"][..],
        &["--accept-seed-language", "1"][..],
    ] {
        let mut a = read_args("verify", &fx, &["--seeds", "-"]);
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        let by_stdin = run_raw(&a, &format!("{lines}\n\n"));
        let mut a = read_args("verify", &fx, &["--seeds-file", &f]);
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        let by_file = run_raw(&a, "");
        assert_ne!(code(&by_file), 64, "{extra:?}: {}", all(&by_file));
        assert_eq!(
            code(&by_file),
            code(&by_stdin),
            "{extra:?}: {}",
            all(&by_file)
        );
        assert_eq!(
            m11_common::out(&by_file),
            m11_common::out(&by_stdin),
            "{extra:?}"
        );
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// A run whose own argv refusal follows reads no file, and meets the
/// refusal the `--seeds -` run meets (`create --root` other than `-`,
/// `verify --passphrase`).
#[test]
fn fix_seeds_file_left_unread() {
    let c = m13a_common::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let d = fresh_dir("left");
    let f = write_mode(&d, "s.txt", b"not read\n", 0o600);
    for extra in [&["--root", "x"][..], &["--passphrase", "root=-"][..]] {
        let by_stdin = run_raw(&c.clone().with(&["--seeds", "-"]).with(extra).args(), "");
        let by_file = run_raw(
            &c.clone().with(&["--seeds-file", &f]).with(extra).args(),
            "",
        );
        assert_eq!(
            code(&by_file),
            code(&by_stdin),
            "{extra:?}: {}",
            all(&by_file)
        );
        assert_eq!(all(&by_file), all(&by_stdin), "{extra:?}");
        assert!(!all(&by_file).contains(NOTE));
    }
    let (fx, _) = fx_seeds();
    let mut a = read_args("verify", &fx, &["--seeds", "-"]);
    a.extend(["--passphrase".to_owned(), "1=-".to_owned()]);
    let by_stdin = run_raw(&a, "");
    let mut a = read_args("verify", &fx, &["--seeds-file", &f]);
    a.extend(["--passphrase".to_owned(), "1=-".to_owned()]);
    let by_file = run_raw(&a, "");
    assert_eq!(code(&by_file), code(&by_stdin), "verify: {}", all(&by_file));
    assert_eq!(all(&by_file), all(&by_stdin), "verify");
    std::fs::remove_dir_all(&d).unwrap();
}

/// A stdin file's form (seeds, an empty line, then a passphrase) is
/// refused: only empty lines may follow the seeds' empty line.
#[test]
fn fix_seeds_file_text_after_empty_line() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("after");
    let f = write_mode(
        &d,
        "s.txt",
        format!("{}\n\npassphrase-line\n", sd.replace(',', "\n")).as_bytes(),
        0o600,
    );
    let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &f]), "");
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        all(&o).contains("`--seeds-file` 1 has text after an empty line: a seeds file holds the seeds only, one per line, with no empty line between them"),
        "{}",
        all(&o)
    );
    assert!(!all(&o).contains("passphrase-line"));
    assert_no_seed_echo(&o, &sd, "after");
    std::fs::remove_dir_all(&d).unwrap();
}

/// Seeds come from one place: `--seeds` beside `--seeds-file` is a usage
/// error.
#[test]
fn fix_seeds_file_conflicts_seeds() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("conflict");
    let f = write_mode(
        &d,
        "s.txt",
        format!("{}\n", sd.replace(',', "\n")).as_bytes(),
        0o600,
    );
    let o = run_raw(
        &read_args("verify", &fx, &["--seeds", "-", "--seeds-file", &f]),
        "",
    );
    assert_eq!(code(&o), 64, "{}", all(&o));
    assert!(!m11_common::err(&o).contains(PROMPT), "{}", all(&o));
    std::fs::remove_dir_all(&d).unwrap();
}

/// A file the group or others can reach is refused, its mode named, before
/// anything is read: no prompt, no seed, no path.
#[test]
fn fix_seeds_file_mode_refused() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("mode");
    let body = format!("{}\n", sd.replace(',', "\n"));
    for (mode, shown) in [(0o644, "644"), (0o640, "640"), (0o602, "602")] {
        let f = write_mode(&d, &format!("s{shown}.txt"), body.as_bytes(), mode);
        let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &f]), "");
        assert_eq!(code(&o), 8, "{}", all(&o));
        let want = format!(
            "`--seeds-file` 1 can be read or written by other users (mode {shown}): a seeds file is private: run `chmod 600` on it (on a drive without file modes, copy it to a private file on this computer's own disk first), or type the seeds at the prompt with `--seeds -`"
        );
        assert!(all(&o).contains(&want), "{}", all(&o));
        assert!(!all(&o).contains(&f), "the path is not printed");
        assert!(!all(&o).contains(NOTE));
        assert_no_seed_echo(&o, &sd, "mode");
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// A folder is refused as no file.
#[test]
fn fix_seeds_file_not_a_file() {
    let (fx, _) = fx_seeds();
    let d = fresh_dir("dir");
    let p = d.to_string_lossy().into_owned();
    let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &p]), "");
    assert_eq!(code(&o), 32, "{}", all(&o));
    assert!(
        all(&o)
            .contains("`--seeds-file` 1 is not a file: give the path of a file holding the seeds"),
        "{}",
        all(&o)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// A missing file: cannot read, the path not printed.
#[test]
fn fix_seeds_file_missing() {
    let (fx, _) = fx_seeds();
    let d = fresh_dir("missing");
    let p = d
        .join("no-such-seeds-file.txt")
        .to_string_lossy()
        .into_owned();
    let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &p]), "");
    assert_eq!(code(&o), 32, "{}", all(&o));
    assert!(
        all(&o).contains("`--seeds-file` 1: cannot read the file:"),
        "{}",
        all(&o)
    );
    assert!(!all(&o).contains("no-such-seeds-file"), "{}", all(&o));
    std::fs::remove_dir_all(&d).unwrap();
}

/// An empty file, or blank lines only: no seed.
#[test]
fn fix_seeds_file_empty() {
    let (fx, _) = fx_seeds();
    let d = fresh_dir("empty");
    for (n, body) in ["", "\n", " \r\n\n"].iter().enumerate() {
        let f = write_mode(&d, &format!("e{n}.txt"), body.as_bytes(), 0o600);
        let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &f]), "");
        assert_eq!(code(&o), 2, "{}", all(&o));
        assert!(
            all(&o).contains("`--seeds-file` 1 holds no seed"),
            "{}",
            all(&o)
        );
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// More than 64 KiB is refused.
#[test]
fn fix_seeds_file_too_large() {
    let (fx, _) = fx_seeds();
    let d = fresh_dir("large");
    let f = write_mode(&d, "big.txt", &vec![b'a'; 65_537], 0o600);
    let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &f]), "");
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        all(&o).contains("`--seeds-file` 1 is larger than 64 KiB: a seeds file holds seed words or ms1 plates, one seed per line"),
        "{}",
        all(&o)
    );
    std::fs::remove_dir_all(&d).unwrap();
}

/// A byte that is not UTF-8 is refused, quoting nothing.
#[test]
fn fix_seeds_file_not_utf8() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("utf8");
    let mut body = format!("{}\n", sd.replace(',', "\n")).into_bytes();
    body.push(0xff);
    let f = write_mode(&d, "bad.txt", &body, 0o600);
    let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &f]), "");
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        all(&o).contains("`--seeds-file` 1 is not UTF-8 text: a seeds file holds seed words or ms1 plates, one seed per line"),
        "{}",
        all(&o)
    );
    assert_no_seed_echo(&o, &sd, "utf8");
    std::fs::remove_dir_all(&d).unwrap();
}

/// A named FIFO is mode-checked like a file: 0600 is read, 0644 refused;
/// an anonymous pipe (`/dev/stdin` a pipe, as `<(…)` gives) is read.
#[test]
fn fix_seeds_file_fifo() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("fifo");
    let body = format!("{}\n", sd.replace(',', "\n"));
    for (mode, ok) in [("600", true), ("644", false)] {
        let p = d.join(format!("seeds-{mode}.fifo"));
        let st = std::process::Command::new("mkfifo")
            .arg("-m")
            .arg(mode)
            .arg(&p)
            .status()
            .expect("mkfifo");
        assert!(st.success());
        let w = ok.then(|| {
            let (wp, b) = (p.clone(), body.clone());
            std::thread::spawn(move || {
                let mut f = std::fs::OpenOptions::new()
                    .write(true)
                    .open(&wp)
                    .expect("open fifo");
                f.write_all(b.as_bytes()).expect("write fifo");
            })
        });
        let ps = p.to_string_lossy().into_owned();
        let o = run_raw(&read_args("verify", &fx, &["--seeds-file", &ps]), "");
        if let Some(w) = w {
            w.join().unwrap();
            assert_passed(&o);
        } else {
            assert_eq!(code(&o), 8, "{}", all(&o));
            assert!(all(&o).contains("(mode 644)"), "{}", all(&o));
        }
    }
    if std::path::Path::new("/dev/stdin").exists() {
        let o = run_raw(
            &read_args("verify", &fx, &["--seeds-file", "/dev/stdin"]),
            &body,
        );
        assert_passed(&o);
        assert!(!m11_common::err(&o).contains(PROMPT));
    }
    std::fs::remove_dir_all(&d).unwrap();
}

/// `create --seeds-file F --passphrase 1=-`: stdin is free for the
/// passphrase; no seeds prompt.
#[test]
fn fix_seeds_file_passphrase_on_stdin() {
    let c = m13a_common::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let specs: Vec<&mr_codec::corpus_m10a::SeedSpec> = c.owners.iter().collect();
    let p = m11_common::seeds_arg(&specs);
    let d = fresh_dir("pp");
    let f = write_mode(
        &d,
        "s.txt",
        format!("{}\n", p.replace(',', "\n")).as_bytes(),
        0o600,
    );
    let o = run_raw(
        &c.clone()
            .with(&["--seeds-file", &f, "--passphrase", "1=-"])
            .args(),
        "\n\n",
    );
    assert_eq!(code(&o), 0, "{}", all(&o));
    let e = m11_common::err(&o);
    assert!(!e.contains(PROMPT), "{e}");
    assert!(!e.contains("seed 1's passphrase (not shown):"), "{e}");
    std::fs::remove_dir_all(&d).unwrap();
}

/// The second file's refusal names it by its place.
#[test]
fn fix_seeds_file_second_file_refused() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("second");
    let seeds: Vec<&str> = sd.split(',').collect();
    let a = write_mode(&d, "a.txt", format!("{}\n", seeds[0]).as_bytes(), 0o600);
    let b = write_mode(&d, "b.txt", format!("{}\n", seeds[1]).as_bytes(), 0o644);
    let o = run_raw(
        &read_args("verify", &fx, &["--seeds-file", &a, "--seeds-file", &b]),
        "",
    );
    assert_eq!(code(&o), 8, "{}", all(&o));
    assert!(
        all(&o).contains("`--seeds-file` 2 can be read or written by other users (mode 644)"),
        "{}",
        all(&o)
    );
    assert!(!all(&o).contains(NOTE));
    std::fs::remove_dir_all(&d).unwrap();
}

/// More than 16 files is refused before any is read.
#[test]
fn fix_seeds_file_too_many() {
    let (fx, _) = fx_seeds();
    let mut a = read_args("verify", &fx, &[]);
    for _ in 0..17 {
        a.extend(["--seeds-file".to_owned(), "/nonexistent-seeds".to_owned()]);
    }
    let o = run_raw(&a, "");
    assert_eq!(code(&o), 64, "{}", all(&o));
    assert!(
        all(&o).contains("`--seeds-file` is given 17 times, more than 16: put several seeds in one file, one per line"),
        "{}",
        all(&o)
    );
}

/// §19 item 6 (pinning existing behaviour): the seeds of every
/// `--seeds-file` are one list, numbered across the files, and
/// `--passphrase-file N=PATH`'s N is a position in it.
#[test]
fn gs_passphrase_file_counts_across_files() {
    let (fx, sd) = fx_seeds();
    let d = fresh_dir("pfpos");
    let seeds: Vec<&str> = sd.split(',').collect();
    let a = write_mode(&d, "a.txt", format!("{}\n", seeds[0]).as_bytes(), 0o600);
    let b = write_mode(&d, "b.txt", format!("{}\n", seeds[1]).as_bytes(), 0o600);
    let p = write_mode(&d, "p.txt", b"pw\n", 0o600);
    let run = |n: &str| {
        run_raw(
            &read_args(
                "verify",
                &fx,
                &[
                    "--seeds-file",
                    &a,
                    "--seeds-file",
                    &b,
                    "--passphrase-file",
                    &format!("{n}={p}"),
                ],
            ),
            "",
        )
    };
    let o = run("2");
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        all(&o).contains("seed 2 has this letter but fp 68ec18b5, not the card's 59ead534"),
        "{}",
        all(&o)
    );
    assert!(!all(&o).contains("warning: `--passphrase-file 2`"));
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o640)).unwrap();
    let shared = run("2");
    assert_eq!(code(&shared), code(&o));
    assert_eq!(shared.stdout, o.stdout);
    let warning = String::from_utf8_lossy(&shared.stderr);
    assert!(
        warning
            .contains("warning: `--passphrase-file 2` has group or other permissions (mode 640)")
    );
    assert!(!warning.contains(&p) && !warning.contains("pw"));
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
    let o = run("3");
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        all(&o).contains("mr: `--passphrase-file 3`: there is no seed 3 (2 given)"),
        "{}",
        all(&o)
    );
    std::fs::remove_dir_all(&d).unwrap();
}
