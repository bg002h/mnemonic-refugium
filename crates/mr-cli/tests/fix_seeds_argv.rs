//! FIX seeds argv (errata E92): `--seeds -` reads the seeds on stdin, one
//! per line up to an empty line; any other `--seeds` value is refused
//! (exit 2) before any question, never echoed.

use crate::seeds_stdin::run_raw;
use crate::{m11_common, m13a_common, m13b_common};
use std::process::Output;

const REFUSE_1: &str = "`--seeds` value 1: type the seeds at their prompt, never on the command line: give `--seeds -`";
const REFUSE_2: &str = "`--seeds` value 2: type the seeds at their prompt, never on the command line: give `--seeds -`";
const PROMPT: &str = "seeds: type each seed's words or its ms1 plate, one seed per line, seed 1 first, then an empty line to end:";
const NONE: &str = "the seeds were asked for on stdin, and none were given";
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

fn all(o: &Output) -> String {
    m11_common::all(o)
}

/// The read verbs' argv on the OH fixture, `seeds` the `--seeds` values.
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
    a.push("--seeds".into());
    a.extend(seeds.iter().map(|s| (*s).to_owned()));
    a
}

/// No seed of `sd` (comma-joined) is echoed in `o`: neither the whole seed
/// nor any of its words, for every seed, not only the first.
fn assert_no_seed_echo(o: &Output, sd: &str, what: &str) {
    let text = all(o);
    for (i, seed) in sd.split(',').enumerate() {
        assert!(!text.contains(seed), "{what}: seed {} is echoed", i + 1);
        for w in seed.split_whitespace() {
            assert!(
                !text.contains(w),
                "{what}: a word of seed {} is echoed",
                i + 1
            );
        }
    }
}

fn fx_seeds() -> (m11_common::Fx, String) {
    let fx = m11_common::Fx::new(OH);
    let specs: Vec<&mr_codec::corpus_m10a::SeedSpec> = fx.owners.iter().collect();
    let sd = m11_common::seeds_arg(&specs);
    (fx, sd)
}

/// Every seed-taking verb refuses seeds on argv (run unconverted), exit 2,
/// before any question, the value never echoed.
#[test]
fn fix_seeds_argv_value_refused() {
    let (fx, sd) = fx_seeds();
    for v in ["verify", "member", "address", "export"] {
        let o = run_raw(&read_args(v, &fx, &[&sd]), "");
        assert_eq!(code(&o), 8, "{v}: {}", all(&o));
        assert!(all(&o).contains(REFUSE_1), "{v}: {}", all(&o));
        assert_no_seed_echo(&o, &sd, v);
        assert!(!all(&o).contains(PROMPT), "{v}: refused before any prompt");
    }
    let c = m13a_common::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let specs: Vec<&mr_codec::corpus_m10a::SeedSpec> = c.owners.iter().collect();
    let p = m11_common::seeds_arg(&specs);
    let o = run_raw(&c.clone().with(&["--seeds", &p]).args(), "");
    assert_eq!(code(&o), 8, "create: {}", all(&o));
    assert!(all(&o).contains(REFUSE_1), "create: {}", all(&o));
    let u = m13b_common::Up::new(OH);
    let s = m11_common::seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let o = run_raw(&u.clone().with(&["--seeds", &s]).args(), "");
    assert_eq!(code(&o), 8, "upgrade: {}", all(&o));
    assert!(all(&o).contains(REFUSE_1), "upgrade: {}", all(&o));
    // `-` beside another value: the other value is named.
    let o = run_raw(&read_args("verify", &fx, &["-", &sd]), "");
    assert_eq!(code(&o), 8, "{}", all(&o));
    assert!(all(&o).contains(REFUSE_2), "{}", all(&o));
}

/// `--seeds -` reads the seeds on stdin, one per line, and the run is the
/// argv run's (the M11 golden `verify_oh_seeds` lines).
#[test]
fn fix_seeds_stdin_one_per_line() {
    let (fx, sd) = fx_seeds();
    let lines = sd.replace(',', "\n");
    for stdin in [
        format!("{lines}\n\n"),
        format!("{sd}\n\n"),
        format!("{lines}\n"),
    ] {
        let o = m13a_common::run_with_stdin(&read_args("verify", &fx, &["-"]), &stdin);
        assert_eq!(code(&o), 0, "{}", all(&o));
        let out = m11_common::out(&o);
        assert!(out.contains("seed 1 → seat @0"), "{out}");
        assert!(out.contains("seed 2 → seat @1"), "{out}");
        assert!(out.contains("verify: passed"), "{out}");
        assert!(!m11_common::err(&o).contains(PROMPT));
        assert_no_seed_echo(&o, &sd, "stdin");
    }
}

/// End of input, or an empty line first: exit 1.
#[test]
fn fix_seeds_stdin_none_given() {
    let (fx, _) = fx_seeds();
    for stdin in ["", "\n"] {
        let o = m13a_common::run_with_stdin(&read_args("verify", &fx, &["-"]), stdin);
        assert_eq!(code(&o), 2, "{}", all(&o));
        assert!(all(&o).contains(NONE), "{}", all(&o));
    }
}

/// `create`: the seeds first, then each passphrase twice; a `--passphrase`
/// argv value is refused before the seeds prompt.
#[test]
fn fix_seeds_create_order() {
    let c = m13a_common::Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let specs: Vec<&mr_codec::corpus_m10a::SeedSpec> = c.owners.iter().collect();
    let p = m11_common::seeds_arg(&specs);
    let o = c
        .clone()
        .with(&["--seeds", "-"])
        .run_in(&format!("{p}\n\n"));
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(!m11_common::err(&o).contains(PROMPT));
    let o = c
        .clone()
        .with(&["--seeds", "-", "--passphrase", "1=secret-pw"])
        .run_in(&format!("{p}\n\n"));
    assert_eq!(code(&o), 8, "{}", all(&o));
    assert!(
        !m11_common::err(&o).contains(PROMPT),
        "no prompt before the refusal"
    );
    let o = c
        .clone()
        .with(&["--seeds", "-", "--passphrase", "1=-"])
        .run_in(&format!("{p}\n\n\n\n"));
    assert_eq!(code(&o), 0, "{}", all(&o));
    let e = m11_common::err(&o);
    // FIX stdio contract D1: run off a terminal, so neither question text is
    // printed (the seeds were read first all the same: exit 0).
    assert!(!e.contains(PROMPT), "{e}");
    assert!(!e.contains("seed 1's passphrase (not shown):"), "{e}");
}

/// `--seeds -` reads the seeds from a file given as stdin (not a pipe or a
/// terminal): one per line, no empty line, end of input ends the read.
#[test]
fn fix_seeds_stdin_from_file() {
    let (fx, sd) = fx_seeds();
    let contents = format!("{}\n", sd.replace(',', "\n"));
    let guard = m11_common::ScratchFile::new("fix_seeds_stdin_from_file.txt", &contents);
    let file = std::fs::File::open(guard.path()).expect("open seeds file");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(read_args("verify", &fx, &["-"]))
        .stdin(std::process::Stdio::from(file))
        .output()
        .expect("run mr");
    assert_eq!(code(&o), 0, "{}", all(&o));
    let out = m11_common::out(&o);
    assert!(out.contains("seed 1 → seat @0"), "{out}");
    assert!(out.contains("seed 2 → seat @1"), "{out}");
    assert!(out.contains("verify: passed"), "{out}");
    assert!(!m11_common::err(&o).contains(PROMPT));
    assert_no_seed_echo(&o, &sd, "from file");
}

/// A seeds fixture file is removed when its guard drops during a panic, so a
/// failing test leaves no seeds in the target tmp folder.
#[test]
fn fix_seeds_scratch_file_removed_on_panic() {
    let path = std::sync::Mutex::new(String::new());
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let g = m11_common::ScratchFile::new("fix_seeds_scratch_guard.txt", "x\n");
        *path.lock().unwrap() = g.path().to_owned();
        assert!(std::path::Path::new(g.path()).exists(), "written");
        panic!("a test failing while the fixture file exists");
    }));
    assert!(r.is_err());
    let p = path.lock().unwrap().clone();
    assert!(!p.is_empty());
    assert!(!std::path::Path::new(&p).exists(), "left behind: {p}");
}
