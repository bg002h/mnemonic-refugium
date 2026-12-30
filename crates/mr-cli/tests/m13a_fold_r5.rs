//! The M13a confirmation review r5 fold
//! (`design/agent-reports/whole-diff-mr-M13a-r5.md`): the output scrub is
//! replaced by an **allowlist** (errata E47). `mr` quotes a user-supplied
//! text only when it parsed as a public typed value (a card string, an
//! xpub, a fingerprint, a path, a number, a verb, a flag name, a row
//! operation, a language name, one of clap's possible values, a checked
//! role or device name, or a template printed from its parsed form);
//! everything else is named by its flag and position. The report's own
//! lines are printed as they are (r5-i-2, r5-i-3, r5-m-3).
//!
//! Fold I FI-8 re-pinned one line of these stdout snapshots: the closing
//! checklist's signer-screen line, now once per shape ("before the first
//! deposit to shape 0 (id …), register shape 0's policy on a signer and
//! check its first `mr address --shape 0` on the screen", spec §7 `create`
//! *Root mode: day-0 checks*). Nothing else differs.
//!
//! Every phrase and key here is public test data (`test_entropy`, or a
//! string of a key's form made from it), fed to `mr` only as input.
//!
//! The rows `m13a_fold_r5_*_unchanged` compare against outputs of the
//! build at `8f00416` (before the r4 scrub), kept in
//! `tests/snapshots/m13a_fold_r5__<name>.txt`. They were written by
//! running this file with `MR_R5_BASELINE_BIN` set to that build's `mr`;
//! without it the rows compare.
//! Snapshots the W-14 stage 2 S2 build re-expected hold `8f00416`'s output plus
//! only that build's added lines (its `re-expect:` commit).
//!
//! Errata E150 added one line to each `create` snapshot, above the letter
//! line of each seat whose seed is not given: "seat N: the key given for it
//! says fingerprint F, and nothing in this run checks that: its holder's
//! check below is the only check". Nothing else differs.

use crate::m11_common;
use crate::m13a_common;
use crate::m13a_guard;

use m11_common::*;
use m13a_common::*;
use m13a_guard::*;
use mr_codec::corpus_m10a::{SeedSpec, test_words};
use mr_codec::seeds::SeedLanguage;

// ---- r5-i-1: clap's usage errors ----------------------------------------------

#[test]
fn m13a_fold_r5_clap_diluted_phrase() {
    guard(&clap_cases(), &diluted_shapes());
}

#[test]
fn m13a_fold_r5_clap_grouped_ms1_label() {
    guard(&clap_cases(), &ms1_shapes());
}

// ---- r5-i-4: key shapes with a prefix or in groups ------------------------------

#[test]
fn m13a_fold_r5_key_shapes_every_verb() {
    guard(&every_verb_cases(), &key_shapes());
}

// ---- both reviews' language shapes ---------------------------------------------

#[test]
fn m13a_fold_r5_cjk_glued_every_verb() {
    guard(&every_verb_cases(), &cjk_glued_shapes());
}

#[test]
fn m13a_fold_r5_ten_languages_nfc_nfkd() {
    guard(&every_verb_cases(), &language_shapes());
}

// ---- the structural guard: every verb, every shape ------------------------------

#[test]
fn m13a_fold_r5_guard_every_verb() {
    guard(&every_verb_cases(), &guard_shapes());
}

// ---- the allowlist: nothing unparsed is quoted ---------------------------------

#[test]
fn m13a_fold_r5_no_echo_marker() {
    // A marker of no public type, in every slot a user fills: never on
    // either stream, whatever the refusal.
    let marker = "Qz7Xq9Wv";
    let cases = every_verb_cases();
    let mut fails = Vec::new();
    let outs: Vec<(usize, std::process::Output)> = {
        let r = std::sync::Mutex::new(Vec::new());
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|sc| {
            for _ in 0..16 {
                sc.spawn(|| {
                    loop {
                        let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let Some(c) = cases.get(k) else { break };
                        let o = mr(&(c.1)(marker));
                        r.lock().unwrap().push((k, o));
                    }
                });
            }
        });
        r.into_inner().unwrap()
    };
    for (k, o) in outs {
        // A role name that passed `label_secret` is a registered public
        // name (the kits print it): the allowlist's third exception.
        if ["create --role name", "upgrade --role name"].contains(&cases[k].0) {
            continue;
        }
        let t = text(&o);
        if t.to_lowercase().contains(&marker.to_lowercase()) {
            fails.push(format!("{}: the marker shown:\n{t}", cases[k].0));
        }
    }
    // Each answer on stdin too: the device's name is refused unechoed
    // when it looks like a secret, and an own-card answer is never printed.
    let hot = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    let o = hot.run_in(&format!("{}\n", tprv()));
    let t = text(&o);
    if t.contains(&tprv()) {
        fails.push(format!("device name: shown:\n{t}"));
    }
    assert!(fails.is_empty(), "{}", fails.join("\n----\n"));
}

#[test]
fn m13a_fold_r5_clap_positional_form() {
    let s = "Qz7Xq9Wv";
    // An extra positional: named by its position, not quoted.
    let a = oh().with(&[s]).args();
    let at = a.iter().position(|x| x == s).unwrap() + 1;
    let o = mr(&a);
    code(&o, 64);
    let e = err(&o).replace("\r\n", "\n");
    assert!(
        e.contains(&format!(
            "unexpected argument at position {at} (not echoed)"
        )),
        "{e}"
    );
    assert!(e.contains("Usage: mr create"), "{e}");
    lacks(&o, s);
    // A bad flag value: the flag and its position.
    let a = oh().with(&["--min-lead", s]).args();
    let at = a.iter().position(|x| x == s).unwrap() + 1;
    let o = mr(&a);
    code(&o, 64);
    let e = err(&o).replace("\r\n", "\n");
    assert!(
        e.contains(&format!(
            "invalid value for '--min-lead <L>' at position {at} (not echoed): a number of days (e.g. 30)"
        )),
        "{e}"
    );
    lacks(&o, s);
    // A possible-values list is the grammar's own, so it is printed.
    let o = mr(&["units", "--network", s]);
    code(&o, 64);
    has(
        &o,
        "at position 3 (not echoed): use main, signet, testnet or regtest",
    );
    lacks(&o, s);
    // An unknown subcommand, and a flag name of the grammar used where it
    // does not belong (a flag name is public).
    let o = mr(&[s]);
    code(&o, 64);
    has(&o, "unrecognized subcommand at position 1 (not echoed)");
    lacks(&o, s);
    let o = mr(&["units", "--epoch", "3"]);
    code(&o, 64);
    has(&o, "unexpected argument '--epoch' found");
}

#[test]
fn m13a_fold_r5_flag_value_positional_form() {
    let s = "Qz7Xq9Wv";
    let refused = |o: &std::process::Output, want: &str| {
        let t = text(o);
        assert_eq!(o.status.code(), Some(2), "{t}");
        assert!(t.contains(want), "want {want:?}:\n{t}");
        assert!(!t.contains(s), "{t}");
    };
    refused(
        &oh().with(&["--round", "1", "--round", s]).run(),
        "`--round` value 2: expected R or @j=R",
    );
    let mut c = oh();
    c.seat_map_off = true;
    refused(
        &c.with(&["--seat-map", &format!("A,{s}")]).run(),
        "`--seat-map`: item 2 is not a letter A … P",
    );
    let f = file("form", &format!("# rows\n\nkeep {s}"));
    refused(
        &oh().table(&["--slots", &f]).run(),
        "`--slots` line 3: operation 2 is not a row operation",
    );
    refused(
        &oh()
            .roles(&["alice=creator:A,B", &format!("bob={s}:B")])
            .run(),
        "`--role` value 2: unknown role (creator, heir, cosigner, executor or helper)",
    );
    refused(
        &oh().table(&["--preset", s]).run(),
        "`--preset`: the slot-table presets are none and classic",
    );
    // A template's parse error names a character, not the text.
    let o = mr(&["units", &format!("wsh(and_v(v:pk(@0),{s}))")]);
    refused(&o, "template: at character 20:");
    let o = mr(&create_template(&format!("wsh(and_v(v:pk(@0),{s}))")));
    refused(&o, "template: at character 20:");
}

// ---- r5-i-2, r5-i-3, r5-m-3: ordinary output is printed as it is ---------------

/// A template of 16 tap leaves, each `pk(@k)` under `locks` older() locks
/// (the stress template of `m13a_create_core`).
fn big(locks: usize) -> String {
    let mut leaves = Vec::new();
    for k in 0..16 {
        let mut inner = format!("pk(@{k})");
        for m in 0..locks {
            inner = format!("and_v(v:older({}),{inner})", 60000 + k * 100 + m);
        }
        leaves.push(inner);
    }
    fn tree(v: &[String]) -> String {
        if v.len() == 1 {
            return v[0].clone();
        }
        let mid = v.len() / 2;
        format!("{{{},{}}}", tree(&v[..mid]), tree(&v[mid..]))
    }
    format!("tr(UNSPENDABLE(liana),{})", tree(&leaves))
}

/// BIP 341's NUMS point as a bare internal key (a public constant).
const NUMS: &str = "tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,{pk(@0),and_v(v:pk(@1),older(52560))})";

/// Twelve tap leaves under older() locks.
fn older12() -> String {
    let leaves: Vec<String> = (0..12)
        .map(|k| format!("and_v(v:pk(@{k}),older({}))", 1000 + k))
        .collect();
    fn tree(v: &[String]) -> String {
        if v.len() == 1 {
            return v[0].clone();
        }
        let mid = v.len() / 2;
        format!("{{{},{}}}", tree(&v[..mid]), tree(&v[mid..]))
    }
    format!("tr(UNSPENDABLE(liana),{})", tree(&leaves))
}

/// A 7-unit, 14-key decaying multisig with 6 recovery paths.
fn decaying() -> String {
    let rec = |k: usize| {
        format!(
            "and_v(v:multi(2,@{}/**,@{}/**),older({}))",
            2 * k,
            2 * k + 1,
            1000 * k
        )
    };
    let mut inner = rec(6);
    for k in (1..6).rev() {
        inner = format!("or_i({},{inner})", rec(k));
    }
    format!("wsh(or_d(multi(2,@0/**,@1/**),{inner}))")
}

/// 31 set-wait rows over 16 units.
fn big_rows() -> String {
    let rows: Vec<String> = (1..=31)
        .map(|s| vec![format!("set-wait:{}", 1000 + s); 16].join(" "))
        .collect();
    scratch("m13a-r5-big.rows", &rows.join("\n"))
}

/// A tag whose test seed of `letter` holds a word `pred` takes.
fn tag_with(letter: u8, pred: impl Fn(&str) -> bool) -> String {
    (0..5000)
        .map(|k| format!("m13a-r5-{k}"))
        .find(|t| test_words(letter, t).split_whitespace().any(&pred))
        .expect("a tag")
}

/// The words of the block table (`create` prints it on every run).
fn block_words() -> std::collections::BTreeSet<String> {
    mr_codec::seeds::block_table()
        .iter()
        .flat_map(|l| {
            l.split(|c: char| !c.is_alphabetic())
                .filter(|w| w.len() > 1)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The output of `args` (on `stdin`) as a snapshot: the exit code, stdout,
/// and stderr without the seed-print channel's "read as" lines, with the
/// slot table's rows-file line made machine-independent.
fn snap_of(o: &std::process::Output, stderr: bool) -> String {
    let plain = |s: &[u8]| {
        crate::m11_common::without_commit(&String::from_utf8_lossy(s).replace("\r\n", "\n"))
    };
    let fix = |t: String| -> String {
        t.split('\n')
            .map(|l| {
                if l.starts_with("slot table (") {
                    let rest = l.split_once("): ").map_or("", |x| x.1);
                    format!("slot table (…): {rest}")
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut s = format!("exit {:?}\n--- stdout\n", o.status.code());
    s.push_str(&fix(plain(&o.stdout)));
    if stderr {
        s.push_str("--- stderr\n");
        let e: Vec<String> = plain(&o.stderr)
            .split('\n')
            .filter(|l| !l.contains(" read as "))
            .map(str::to_owned)
            .collect();
        s.push_str(&e.join("\n"));
    }
    s
}

/// Compares the run of `args` against the `8f00416` snapshot `name` (or,
/// with `MR_R5_BASELINE_BIN` set, writes the snapshot from that build).
#[track_caller]
fn unchanged(name: &str, args: &[String], stdin: Option<&str>, stderr: bool) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("m13a_fold_r5__{name}.txt"));
    let run = |bin: &std::ffi::OsStr| {
        use std::io::Write;
        use std::process::{Command, Stdio};
        // Seeds on stdin, as `mr` takes them (errata E92); the prompt's line
        // is not part of the snapshot. (The `MR_R5_BASELINE_BIN` build is
        // the old one: argv as it was.)
        let (args, stdin) = if bin == std::ffi::OsStr::new(env!("CARGO_BIN_EXE_mr")) {
            crate::seeds_stdin::seeds_to_stdin(args, stdin.unwrap_or(""))
        } else {
            (args.to_vec(), stdin.unwrap_or("").to_owned())
        };
        let mut child = Command::new(bin)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run mr");
        {
            let mut i = child.stdin.take().expect("stdin");
            let _ = i.write_all(stdin.as_bytes());
        }
        let mut o = child.wait_with_output().expect("wait");
        let e = String::from_utf8_lossy(&o.stderr)
            .replacen(crate::seeds_stdin::PROMPT_LINE, "", 1)
            .into_bytes();
        o.stderr = e;
        o
    };
    if let Some(base) = std::env::var_os("MR_R5_BASELINE_BIN") {
        let o = run(&base);
        std::fs::write(&path, snap_of(&o, stderr)).expect("write snapshot");
        return;
    }
    let want = std::fs::read_to_string(&path)
        .expect("snapshot")
        .replace("\r\n", "\n");
    let o = run(std::ffi::OsStr::new(env!("CARGO_BIN_EXE_mr")));
    let got = snap_of(&o, stderr);
    if got != want {
        let diff: Vec<String> = want
            .split('\n')
            .zip(got.split('\n'))
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(10)
            .map(|(i, (a, b))| format!("line {}:\n  8f00416: {a}\n  now:     {b}", i + 1))
            .collect();
        panic!(
            "{name}: differs from 8f00416 ({} vs {} lines):\n{}",
            want.split('\n').count(),
            got.split('\n').count(),
            diff.join("\n")
        );
    }
}

fn units(t: &str) -> Vec<String> {
    vec![
        "units".into(),
        t.into(),
        "--network".into(),
        "testnet".into(),
    ]
}

#[test]
fn m13a_fold_r5_nums_template_unchanged() {
    // r5-i-2: BIP 341's NUMS point is a public constant; the template
    // print, the units and the role table are printed as they are.
    unchanged("nums_create", &Cr::new(NUMS).args(), None, true);
    unchanged("nums_units", &units(NUMS), None, true);
}

#[test]
fn m13a_fold_r5_older12_template_unchanged() {
    // r5-i-2: twelve `older()` fragments are not a phrase.
    unchanged("older12_create", &Cr::new(&older12()).args(), None, true);
    unchanged("older12_units", &units(&older12()), None, true);
}

#[test]
fn m13a_fold_r5_decaying_units_unchanged() {
    // r5-i-2: the reviewer's 7-unit, 14-key decaying multisig.
    unchanged("decaying_units", &units(&decaying()), None, true);
    unchanged("decaying_create", &Cr::new(&decaying()).args(), None, true);
}

#[test]
fn m13a_fold_r5_stress_template_unchanged() {
    // r5-i-2: the 16-unit stress template under 31 set-wait rows.
    let c = Cr::new(&big(14)).table(&["--slots", &big_rows()]);
    unchanged("stress_create", &c.args(), None, true);
}

#[test]
fn m13a_fold_r5_golden_create_unchanged() {
    // Ordinary `create` runs: printed as `8f00416` printed them.
    unchanged("oh_create", &oh().args(), None, true);
    unchanged(
        "oh_tr_create",
        &Cr::preset("owner-heir-tr").args(),
        None,
        true,
    );
    unchanged("3of5_create", &Cr::preset("3of5-2heirs").args(), None, true);
    unchanged("multi_units", &units(MULTI), None, true);
}

#[test]
fn m13a_fold_r5_block_table_not_masked() {
    // r5-i-3: a seed that shares words with the block table (printed on
    // every run): stdout is `8f00416`'s, the block table whole.
    let bw = block_words();
    let t = tag_with(0, |w| bw.contains(w));
    let mut c = oh();
    c.owners[0] = SeedSpec::tag(0, &t);
    let c = c.seeds_of(&[0]);
    unchanged("block_table_seeds", &c.args(), None, false);
    let o = c.run();
    ok(&o);
    for l in mr_codec::seeds::block_table() {
        has(&o, &format!("  {l}"));
    }
}

#[test]
fn m13a_fold_r5_word1_block_line_kept() {
    // r5-i-3: `--word1 @0=abandon`: the letter's block is printed whole.
    let c = oh().with(&["--word1", "@0=abandon"]);
    unchanged("word1_abandon", &c.args(), None, false);
    let o = c.run();
    ok(&o);
    lacks(&o, "not echoed");
}

#[test]
fn m13a_fold_r5_seat_word_not_masked() {
    // r5-i-3: a phrase holding `seat` given to `verify` and `member`: the
    // refusal's own words are printed.
    let t = tag_with(0, |w| w == "seat");
    let phrase = test_words(0, &t);
    let card = Fx::new(OH).strings();
    for v in ["verify", "member"] {
        let mut rest = vec!["--seeds", phrase.as_str()];
        if v == "member" {
            rest.extend(["--epoch", "0", "--slot", "0"]);
        }
        let o = mr(&verb(v, &card, &rest));
        let t = text(&o);
        assert!(!t.contains("not echoed"), "{v}: {t}");
        assert!(!t.contains("<seed words"), "{v}: {t}");
    }
}

#[test]
fn m13a_fold_r5_role_beside_phrase_word() {
    // r5-m-3: a role named after a list word (the review's `wallet` is
    // no list word; `vault` is) beside a seed whose phrase holds it: the
    // kit is `kit vault`.
    let t = tag_with(0, |w| w == "vault");
    let mut c = oh();
    c.owners[0] = SeedSpec::tag(0, &t);
    let c = c.roles(&["vault=creator:A,B"]).seeds_of(&[0]);
    unchanged("role_vault", &c.args(), None, false);
    let o = c.run();
    ok(&o);
    has(&o, "kit vault (creator):");
}

// ---- r5-m-2: the one writer and its exceptions ---------------------------------

/// The files of the CLI's source, with their text.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let name = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((
                    name,
                    std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n"),
                ));
            }
        }
    }
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for root in [manifest.join("src"), manifest.join("../mr-codec/src/app")] {
        if root.is_dir() {
            walk(&root, &root, &mut out);
        }
    }
    // design/SPEC_mr_codec_api.md P2: the code moved into `mr-codec`'s `app`
    // tree is scanned as the CLI file it came from.
    let mut joined: std::collections::BTreeMap<String, String> = Default::default();
    for (name, text) in out {
        joined.entry(name).or_default().push_str(&text);
    }
    joined.into_iter().collect()
}

/// Text with its whitespace removed, as the scan matches it.
fn squash(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace()).collect()
}

/// What no file but `out.rs` may name (whitespace removed before
/// matching): a standard stream, a printing macro, or a raw descriptor or
/// handle in its ordinary spellings, the descriptor namespaces included
/// (`/dev/fd`, `/dev/std*`, `/proc/`), `libc`, a foreign-function block,
/// `include!` and a spawned process. This is a drift guard against the
/// ordinary spellings, not a proof: a text scan cannot see a deliberate
/// respelling (a `concat!`ed path, a `\x`-escaped one, an alias that
/// renames an import, a macro or an item made elsewhere), and finding
/// one is a review matter (review r3 M-1 of the spec PR 25 to 28 build).
/// Review r2 I-1 of that build: `95951f2` passed this scan by respelling a
/// raw descriptor call (`BorrowedFd::borrow_raw`, `try_clone_to_owned`,
/// `/proc/self/fd`), so the descriptor family is banned whole and
/// export.rs's uses are anchored below.
const BANNED: &[&str] = &[
    "std::io::stdout",
    "std::io::stderr",
    "io::stdout(",
    "io::stderr(",
    "{stdout",
    "{stderr",
    ",stdout",
    ",stderr",
    "stdout()",
    "stderr()",
    "println!",
    "eprintln!",
    "print!",
    "dbg!",
    ".print()",
    "write_fmt",
    "from_raw_fd",
    "from_raw_handle",
    "/dev/std",
    "/dev/fd",
    "/dev/tty",
    "/proc/",
    "libc",
    "libc::",
    "libc::write",
    "nix::",
    "AsFd",
    "AsRawFd",
    "RawFd",
    "IntoRawFd",
    "BorrowedFd",
    "OwnedFd",
    "borrow_raw",
    "try_clone_to_owned",
    "std::os::fd",
    "os::fd::",
    "fd::",
    "::dup",
    "dup2",
    "dup3",
    "DUPFD",
    "RawHandle",
    "AsHandle",
    "OwnedHandle",
    "BorrowedHandle",
    "GetStdHandle",
    "CONOUT$",
    "windows_sys",
    "winapi",
    "STD_OUTPUT_HANDLE",
    "STD_ERROR_HANDLE",
    "STDOUT_FILENO",
    "STDERR_FILENO",
    "WriteFile",
    "WriteConsole",
    "extern \"C\" {",
    "extern \"system\" {",
    "r#std",
    "include!",
    "process::Command",
    "Command::new",
];

/// `export.rs`'s heir file, and only there (review r3-N-2 of the fix-list
/// Minors: each entry is anchored to its file, so the same spelling
/// anywhere else is a hit). Each entry is the exact text, found once in
/// `export.rs`, and none of them writes a byte but the heir file's.
/// - It asks which user runs `mr` (review r1-I-1): it reads an id and
///   writes nothing.
/// - Its write checks (review r2-M-1, r2-N-2): `faccessat` asks whether
///   the path may be written, without opening it; a `Replace` plan is
///   opened non-blocking and `fcntl` clears that once it is classified.
/// - The anonymous-pipe heir file (review r1 M-2 of the spec PR 25 to 28
///   build, anchored by its review r2 I-1): the two `/proc` folders it
///   reads (a descriptor's link and its access mode; reading writes
///   nothing), and the one duplicate of a borrowed raw descriptor, which
///   becomes the `File` the heir bytes go to after `heir_check` and the
///   post-open recheck have classified it as an anonymous pipe open for
///   writing. The unit tests' one conversion of a child's pipe end into a
///   `File` (test-only, under `#[cfg(test)]`).
/// - The replacement of the user's own heir file (errata E111): each raw
///   call is one anchor: `fstat` of descriptors 1 and 2 (read: is the path
///   the file the run's own stdout or stderr goes to), `open` of the
///   folder, `openat` of the new file (O_EXCL, O_NOFOLLOW), `fstatat` of
///   the entry, `renameat` of the new file over it, `unlinkat` of the new
///   file after a failure, and the one `from_raw_fd` that owns a just
///   opened descriptor; off unix, `GetFileInformationByHandle` and
///   `MoveFileExW`. Every `std::os::unix` path goes through the file's
///   `posix` alias.
/// - `--heir-file` is never an input file (FIX stdio contract D8): the two
///   descriptor namespaces (`/dev/fd/`, `/dev/stdin`) an input path may name
///   a descriptor through (only its number is taken, nothing is opened; the
///   fstat is the anchored one above), and the same-file unit test's one
///   descriptor number.
/// - The unit tests spawn `mkfifo` and `cat` (test-only) to make a named
///   FIFO and a child's anonymous pipe; no production code spawns a
///   process.
const EXPORT_ONLY: &[&str] = &[
    "unsafe{libc::geteuid()}",
    "unsafe{libc::faccessat(libc::AT_FDCWD,c.as_ptr(),ifdir{libc::W_OK|libc::X_OK}else{libc::W_OK},libc::AT_EACCESS,)}",
    "o.custom_flags(libc::O_NONBLOCK);",
    "useposix::io::AsRawFdas_;",
    "unsafe{libc::fcntl(fd,libc::F_GETFL)}",
    "unsafe{libc::fcntl(fd,libc::F_SETFL,flags&!libc::O_NONBLOCK)}",
    "constPROC_SELF_FD:&str=\"/proc/self/fd\";",
    "constPROC_SELF_FDINFO:&str=\"/proc/self/fdinfo\";",
    "letb=unsafe{std::os::fd::BorrowedFd::borrow_raw(fd)};Ok(std::fs::File::from(b.try_clone_to_owned()?))",
    "fnowned(f:implInto<std::os::fd::OwnedFd>)->std::fs::File{std::fs::File::from(f.into())}",
    "unsafe{letmutst:libc::stat=std::mem::zeroed();letr=libc::fstat(fd,&mutst);(r,st.st_dev,st.st_ino)}",
    "useposix::io::FromRawFdas_;",
    "unsafe{std::fs::File::from_raw_fd(fd)}",
    "unsafe{libc::open(c.as_ptr(),libc::O_RDONLY|libc::O_DIRECTORY|libc::O_CLOEXEC,)}",
    "unsafe{letmutst:libc::stat=std::mem::zeroed();letr=libc::fstatat(dfd,name.as_ptr(),&mutst,libc::AT_SYMLINK_NOFOLLOW);(r,st.st_dev,st.st_ino)}",
    "unsafe{libc::openat(dfd,name.as_ptr(),libc::O_WRONLY|libc::O_CREAT|libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC,0o600aslibc::c_uint,)}",
    "unsafe{libc::renameat(dfd,from.as_ptr(),dfd,to.as_ptr())}",
    "unsafe{libc::unlinkat(dfd,name.as_ptr(),0)}",
    "std::io::Error::from_raw_os_error(libc::EEXIST)",
    "usestd::os::windows::io::AsRawHandleas_;",
    "unsafe{letmuti:windows_sys::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION=std::mem::zeroed();letok=windows_sys::Win32::Storage::FileSystem::GetFileInformationByHandle(f.as_raw_handle(),&muti,);(ok,i.dwVolumeSerialNumber,(u64::from(i.nFileIndexHigh)<<32)|u64::from(i.nFileIndexLow),)}",
    "unsafe{windows_sys::Win32::Storage::FileSystem::MoveFileExW(a.as_ptr(),b.as_ptr(),windows_sys::Win32::Storage::FileSystem::MOVEFILE_REPLACE_EXISTING|windows_sys::Win32::Storage::FileSystem::MOVEFILE_WRITE_THROUGH,)}",
    // FIX stdio contract D8: the descriptor namespaces an input path is read
    // through (a number is taken from them; nothing is opened), and the unit
    // test's one descriptor number.
    "#[cfg(unix)]constDEV_FD:&str=\"/dev/fd/\";",
    "#[cfg(unix)]constDEV_STDIN:&str=\"/dev/stdin\";",
    "std::os::unix::io::AsRawFd::as_raw_fd(&held)",
    "std::process::Command::new(\"mkfifo\")",
    "std::process::Command::new(\"cat\")",
];

/// `out.rs`'s stdout probe (FIX_mr_output_sink_read_only), and only there:
/// `fcntl(1, F_GETFL)` reads fd 1's access mode and writes nothing, and
/// EBADF is the error the sink records. The closed-fd probe
/// (`probe_std_fds`, run from the initializer list): `fcntl(F_GETFD)` asks
/// whether fd 0, 1 or 2 is open, and a closed one is plugged with
/// `/dev/null` (opened, and closed again only if it did not land on that
/// number); it writes nothing. Each entry is the exact text, found once in
/// `out.rs`; any other `libc` in `out.rs` is still a hit.
const OUT_ONLY: &[&str] = &[
    "unsafe{libc::fcntl(fd,libc::F_GETFL)}",
    "fl>=0&&!matches!(fl&libc::O_ACCMODE,libc::O_WRONLY|libc::O_RDWR)",
    "std::io::Error::from_raw_os_error(libc::EBADF)",
    concat!(
        "unsafe{iflibc::fcntl(fd,libc::F_GETFD)!=-1",
        "||std::io::Error::last_os_error().raw_os_error()!=Some(libc::EBADF)",
        "{continue;}iffd==1{STDOUT_CLOSED.store(true,std::sync::atomic::Ordering::Relaxed);}",
        "iffd==2{STDERR_CLOSED.store(true,std::sync::atomic::Ordering::Relaxed);}",
        "letn=libc::open(c\"/dev/null\".as_ptr(),libc::O_RDWR);",
        "ifn>=0&&n!=fd{libc::close(n);}}",
    ),
];

/// The spellings the scan must flag, kept here as a second, independent
/// list (review r3 M-4): `m13a_fold_r5_single_writer_scan_bites` checks
/// each one against [`scan_hits`], so an entry dropped from [`BANNED`] is
/// a failure and not silently a hole.
const MUST_FLAG: &[&str] = &[
    "std::io::stdout",
    "std::io::stderr",
    "io::stdout(",
    "io::stderr(",
    "{stdout",
    "{stderr",
    ",stdout",
    ",stderr",
    "stdout()",
    "stderr()",
    "println!",
    "eprintln!",
    "print!",
    "dbg!",
    ".print()",
    "write_fmt",
    "from_raw_fd",
    "from_raw_handle",
    "/dev/std",
    "/dev/fd",
    "/dev/tty",
    "/proc/",
    "libc",
    "libc::",
    "libc::write",
    "nix::",
    "AsFd",
    "AsRawFd",
    "RawFd",
    "IntoRawFd",
    "BorrowedFd",
    "OwnedFd",
    "borrow_raw",
    "try_clone_to_owned",
    "std::os::fd",
    "os::fd::",
    "fd::",
    "::dup",
    "dup2",
    "dup3",
    "DUPFD",
    "RawHandle",
    "AsHandle",
    "OwnedHandle",
    "BorrowedHandle",
    "GetStdHandle",
    "CONOUT$",
    "windows_sys",
    "winapi",
    "STD_OUTPUT_HANDLE",
    "STD_ERROR_HANDLE",
    "STDOUT_FILENO",
    "STDERR_FILENO",
    "WriteFile",
    "WriteConsole",
    "extern \"C\" {",
    "extern \"system\" {",
    "r#std",
    "include!",
    "process::Command",
    "Command::new",
];

/// `gui_schema.rs`'s unit tests `gs_builder_synthetic` and `gs_builder_hidden_global_repeating_built` build synthetic
/// clap trees (spec §19 item 2); `clap::Command::new` spawns no process.
/// Each entry is the exact text, found once in `gui_schema.rs`, and the
/// same spelling anywhere else is a hit.
const GUI_SCHEMA_ONLY: &[&str] = &[
    "letroot=clap::Command::new(\"mr\")",
    ".subcommand(clap::Command::new(\"shown\")",
    ".subcommand(clap::Command::new(\"gone\")",
    ".subcommand(clap::Command::new(\"sysw\")",
    ".subcommand(clap::Command::new(\"pack\")",
    "letroot=clap::Command::new(\"mr-built\")",
    ".subcommand(clap::Command::new(\"v1\")",
    ".subcommand(clap::Command::new(\"v2\")",
    ".subcommand(clap::Command::new(\"v3\")",
];

/// The code of the file `name` as the scan reads it: comments dropped,
/// whitespace removed, and the three spellings that reach the writer
/// (`Sink::stdout()`, `Sink::stderr()`) or ask clap which stream an error
/// belongs to (`use_stderr()`) taken out, so any other `stdout()` or
/// `stderr()` is a hit. In `export.rs` each [`EXPORT_ONLY`] anchor, and in
/// `out.rs` each [`OUT_ONLY`] anchor, is asserted found exactly once and
/// then taken out.
fn scan_code(name: &str, t: &str) -> String {
    let kept: Vec<&str> = t
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect();
    let mut c = squash(&kept.join("\n"))
        .replace("Sink::stdout()", "")
        .replace("Sink::stderr()", "")
        .replace(".use_stderr()", "");
    if name == "export.rs" {
        for e in EXPORT_ONLY {
            assert_eq!(c.matches(e).count(), 1, "export.rs: {e}");
            c = c.replace(e, "");
        }
    }
    if name == "gui_schema.rs" {
        for e in GUI_SCHEMA_ONLY {
            assert_eq!(c.matches(e).count(), 1, "gui_schema.rs: {e}");
            c = c.replace(e, "");
        }
    }
    if name == "out.rs" {
        for e in OUT_ONLY {
            assert_eq!(c.matches(e).count(), 1, "out.rs: {e}");
            c = c.replace(e, "");
        }
    }
    c
}

/// Each banned spelling a file names, as `<file>: <spelling>`.
/// `out.rs` may name the streams and macros and its [`OUT_ONLY`] probe,
/// not any other `libc`, a `/dev/` or a
/// `/proc/` path; `noecho.rs` sets the terminal's echo on stdin's
/// descriptor or console handle (termios, `GetStdHandle`) and writes
/// nothing: its exceptions are `libc`, `windows_sys` and `GetStdHandle`
/// only, so a printing macro, a descriptor namespace, a standard-stream
/// handle (`STDOUT_FILENO`, `STD_OUTPUT_HANDLE`, ...) or a write call
/// (`libc::write`, `WriteFile`, `WriteConsole`) in it is a hit; `winacl.rs`
/// (Windows only) reads and sets a file's access list through `windows_sys`
/// and its raw handle, and writes nothing, so those two spellings are its
/// only exceptions; `common.rs` may name the descriptor-duplicate
/// spellings (`AsFd`, `AsHandle`, `try_clone_to_owned`, `fd::`) that
/// `--seeds-file -` reads fd 0's metadata with, and nothing else.
fn scan_hits(src: &[(String, String)]) -> Vec<String> {
    let mut hits = Vec::new();
    for (name, text) in src {
        let t = scan_code(name, text);
        for b in BANNED {
            let allowed = (name == "out.rs"
                && !b.contains("libc")
                && !b.contains("dev/")
                && !b.contains("proc/"))
                || (name == "noecho.rs"
                    && matches!(*b, "libc" | "libc::" | "GetStdHandle" | "windows_sys"))
                // `process.rs` sets a limit and a flag of this process.
                || (name == "process.rs" && matches!(*b, "libc" | "libc::"))
                || (name == "winacl.rs" && matches!(*b, "windows_sys" | "RawHandle"))
                // `--seeds-file -` reads fd 0's metadata through a duplicate
                // (FIX in-dash-stdin D3): it writes nothing.
                || (name == "common.rs"
                    && matches!(
                        *b,
                        "AsFd" | "try_clone_to_owned" | "std::os::fd" | "os::fd::" | "fd::" | "AsHandle"
                    ));
            if !allowed && t.contains(&squash(b)) {
                hits.push(format!("{name}: {b}"));
            }
        }
    }
    hits
}

#[test]
fn m13a_fold_r5_single_writer_source_scan() {
    // Every byte `mr` writes goes through `out.rs`: no other file names a
    // standard stream, a raw descriptor or a printing macro in the
    // ordinary spellings (see `BANNED`, `EXPORT_ONLY` and `scan_hits`). A
    // text scan guards against drift, not against a deliberate
    // respelling, which is a review matter.
    let src = sources();
    assert!(src.iter().any(|(n, _)| n == "out.rs"), "no out.rs");
    let hits = scan_hits(&src);
    assert!(hits.is_empty(), "a write outside out.rs: {hits:?}");
    // Every route into the exceptions is pinned: the seed-print channel
    // (spec §5c's "seed n read as" lines, a seed's word 1, the hot child's
    // words) and `Failure::keep` (the `--word1` nearest words, E29).
    let uses = |pat: &str| -> Vec<String> {
        let p = squash(pat);
        src.iter()
            .filter(|(n, t)| scan_code(n, t).contains(&p))
            .map(|(n, t)| format!("{n}:{}", scan_code(n, t).matches(&p).count()))
            .collect()
    };
    assert_eq!(uses("secret_line("), ["common.rs:1", "out.rs:1"]);
    assert_eq!(uses("fn secret_lines("), ["common.rs:1"]);
    assert_eq!(
        // `mr root`'s words and `mr child`'s children's words (spec §5c
        // *Root mode*, "Where secrets print"; fold I FI-3); fold I FI-6:
        // `create --root`'s heirs' and hot child's ms1 plate strings and the
        // roots' own (spec §5c, "The root plate's form"; "The root's
        // children's plates"), two more calls in `create.rs`.
        uses(".secret_lines("),
        [
            "child.rs:2",
            "create.rs:4",
            "create/kitrun.rs:1",
            "root.rs:1"
        ],
        "the callers of Report::secret_lines"
    );
    assert_eq!(
        uses("take_seed_prints("),
        ["common.rs:2", "seat.rs:1"],
        "the callers of Report::take_seed_prints"
    );
    // `keep:` in any form: the field, the one constructor's `None`
    // (`Failure::with_code`, which every class's constructor calls; errata
    // E105) and the one `Some` (the `--word1` nearest words).
    assert_eq!(uses("keep:"), ["common.rs:3"], "`keep:` in any form");
    assert_eq!(uses("keep:None"), ["common.rs:1"]);
    assert_eq!(uses("pubkeep:Option<String>"), ["common.rs:1"]);
    assert_eq!(uses(".keep"), ["lib.rs:1"], "the one reader of `keep`");
    assert_eq!(uses("keep:Some("), ["common.rs:1"]);
    assert_eq!(uses("out::public("), Vec::<String>::new());
    assert_eq!(uses("fn public("), Vec::<String>::new());
    // The one registration of a user label as public: `label_secret` at
    // the two places a label is taken.
    assert_eq!(
        uses("label_secret("),
        ["common.rs:1", "create.rs:1", "create/hotrun.rs:1"]
    );
    // A panic goes through the writer with a fixed text (r5-n-1).
    assert_eq!(uses("panic::set_hook("), ["lib.rs:1"]);
    // The anchors pin export.rs's raw-descriptor code at its definitions;
    // these pin its call sites, so a new route to the duplicate, to the
    // `/proc` folders or to the access-mode read is a failure here and
    // not a silent addition (review r3 M-2 of the spec PR 25 to 28
    // build). Counted in export.rs alone, anchored definitions left out:
    // `dup_fd(` is its definition, its non-Linux stub, `heir_check`,
    // `write_heir` and two unit-test calls.
    assert_eq!(uses("dup_fd("), ["export.rs:6"], "dup_fd call sites");
    assert_eq!(uses("try_clone_to_owned("), ["common.rs:2"]);
    assert_eq!(uses(".as_fd()"), ["common.rs:1"]);
    assert_eq!(uses(".as_handle()"), ["common.rs:1"]);
    assert_eq!(uses("stdin_metadata("), ["common.rs:2"]);
    assert_eq!(
        uses("PROC_SELF_FD"),
        // 10 before FIX stdio contract D8; its one added use is
        // `input_descriptor` (an input path `<constant>/N` names a descriptor);
        // 12 with the unit test `input_descriptor_names_each_namespace`.
        ["export.rs:12"],
        "the /proc/self/fd constant's uses (the fdinfo one included)"
    );
    assert_eq!(
        uses("PROC_SELF_FDINFO"),
        ["export.rs:1"],
        "the /proc/self/fdinfo constant's uses"
    );
    assert_eq!(
        uses("fd_access_mode("),
        ["export.rs:3"],
        "fd_access_mode call sites"
    );
}

#[test]
fn m13a_fold_r5_single_writer_scan_bites() {
    // Review r2 I-1 of the spec PR 25 to 28 build: the scan must flag a raw
    // descriptor write however it is spelled. The reviewer's probe, a
    // borrowed raw descriptor 1 and `/proc/self/fd/2` in `member.rs`, is a
    // hit; so is every banned spelling in a file with no exception, and
    // export.rs's anchors exempt no other file.
    let file = |name: &str, text: &str| vec![(name.to_owned(), text.to_owned())];
    let probe = "fn leak(s: &str) {\n    let b = unsafe { std::os::fd::BorrowedFd::borrow_raw(1) };\n    let mut f = std::fs::File::from(b.try_clone_to_owned().unwrap());\n    let _ = std::io::Write::write_all(&mut f, s.as_bytes());\n    let _ = std::fs::OpenOptions::new().write(true).open(\"/proc/self/fd/2\");\n}\n";
    let hits = scan_hits(&file("member.rs", probe));
    for b in [
        "borrow_raw",
        "BorrowedFd",
        "try_clone_to_owned",
        "/proc/",
        "fd::",
    ] {
        assert!(
            hits.contains(&format!("member.rs: {b}")),
            "{b} not flagged: {hits:?}"
        );
    }
    // Review r3 M-4 of the same build: each spelling below, an independent
    // copy and not `BANNED` itself (so removing an entry from `BANNED`
    // fails here), is flagged under its own name in a file with no
    // exception.
    for b in MUST_FLAG {
        let t = format!("fn f() {{ let _ = {b}; }}");
        let hits = scan_hits(&file("member.rs", &t));
        assert!(
            hits.contains(&format!("member.rs: {b}")),
            "{b} not flagged in member.rs: {hits:?}"
        );
    }
    for e in EXPORT_ONLY {
        assert!(
            !scan_hits(&file("member.rs", e)).is_empty(),
            "export.rs's anchor {e} exempts member.rs"
        );
    }
    for e in OUT_ONLY {
        assert!(
            !scan_hits(&file("member.rs", e)).is_empty(),
            "out.rs's anchor {e} exempts member.rs"
        );
    }
    for e in GUI_SCHEMA_ONLY {
        assert!(
            !scan_hits(&file("member.rs", e)).is_empty(),
            "gui_schema.rs's anchor {e} exempts member.rs"
        );
    }
    // A real process spawn in gui_schema.rs is still a hit, the
    // anchors present once each beside it.
    let t = format!(
        "fn f() {{ {}; std::process::Command::new(\"mr\"); }}",
        GUI_SCHEMA_ONLY.join("; ")
    );
    let hits = scan_hits(&file("gui_schema.rs", &t));
    assert!(
        hits.contains(&"gui_schema.rs: Command::new".to_owned()),
        "gui_schema.rs spawn not flagged: {hits:?}"
    );
    let flagged = |name: &str, text: &str, b: &str| {
        // `out.rs` carries its probe's anchors, as the real file does.
        let text = if name == "out.rs" {
            format!("{}{text}", OUT_ONLY.concat())
        } else {
            text.to_owned()
        };
        let hits = scan_hits(&file(name, &text));
        assert!(
            hits.contains(&format!("{name}: {b}")),
            "{name}: {b} not flagged in {text:?}: {hits:?}"
        );
    };
    // `out.rs` may name the streams and macros and its probe's anchors, not a
    // descriptor namespace or any other `libc`.
    for (text, b) in [
        ("let _ = \"/proc/self/fd/1\";", "/proc/"),
        ("let _ = \"/dev/stdout\";", "/dev/std"),
        ("let _ = \"/dev/fd/1\";", "/dev/fd"),
        ("let _ = \"/dev/tty\";", "/dev/tty"),
        ("let _ = libc::write(1, p, 1);", "libc::"),
        ("let _ = libc::write(1, p, 1);", "libc::write"),
        ("let _ = libc::dup(1);", "libc::"),
        ("let _ = libc::fcntl(1, libc::F_DUPFD, 3);", "libc::"),
        ("let _ = libc::fcntl(1, libc::F_SETFL, 0);", "libc::"),
    ] {
        flagged("out.rs", text, b);
    }
    let out_rs = |t: &str| file("out.rs", &format!("{}{t}", OUT_ONLY.concat()));
    assert!(scan_hits(&out_rs("")).is_empty());
    assert!(scan_hits(&out_rs("let _ = std::io::stdout();")).is_empty());
    assert!(scan_hits(&out_rs("println!(\"x\");")).is_empty());
    // `noecho.rs` names only the terminal-mode calls: `libc::`, `libc`,
    // `GetStdHandle` and `windows_sys` are its exceptions; a macro, a
    // descriptor namespace, a standard-stream handle or a write call is a
    // hit, which guards the ordinary spellings of a write to stdout or
    // stderr (a deliberate respelling is a review matter).
    for t in [
        "libc::tcgetattr(0, &mut t);",
        "extern \"C\" fn stop(_s: libc::c_int) {}",
        "windows_sys::Win32::System::Console::GetStdHandle(x);",
    ] {
        assert!(
            scan_hits(&file("noecho.rs", t)).is_empty(),
            "noecho.rs's own use flagged: {t}"
        );
    }
    for (text, b) in [
        ("print!(\"x\");", "print!"),
        ("let _ = \"/proc/self/fd/1\";", "/proc/"),
        ("let _ = std::io::stdout();", "std::io::stdout"),
        ("libc::write(libc::STDOUT_FILENO, p, 1);", "libc::write"),
        ("libc::write(libc::STDOUT_FILENO, p, 1);", "STDOUT_FILENO"),
        ("let _ = STDERR_FILENO;", "STDERR_FILENO"),
        ("let _ = STD_OUTPUT_HANDLE;", "STD_OUTPUT_HANDLE"),
        ("let _ = STD_ERROR_HANDLE;", "STD_ERROR_HANDLE"),
        ("WriteFile(h, p, 1, q, r);", "WriteFile"),
        ("WriteConsoleW(h, p, 1, q, r);", "WriteConsole"),
        ("let _ = from_raw_fd;", "from_raw_fd"),
        ("let _ = AsRawFd;", "AsRawFd"),
        ("let _ = AsFd;", "AsFd"),
    ] {
        flagged("noecho.rs", text, b);
    }
    // `winacl.rs` (Windows only) names `windows_sys` and `RawHandle` and nothing
    // else banned: any other banned spelling in it is a hit.
    for t in [
        "windows_sys::Win32::Security::GetAce(a, 0, &mut p);",
        "use std::os::windows::io::AsRawHandle as _;",
    ] {
        assert!(
            scan_hits(&file("winacl.rs", t)).is_empty(),
            "winacl.rs's own use flagged: {t}"
        );
        for &b in MUST_FLAG {
            if !matches!(b, "windows_sys" | "RawHandle") {
                flagged("winacl.rs", &format!("fn f() {{ let _ = {b}; }}"), b);
            }
        }
    }
    for (text, b) in [
        ("print!(\"x\");", "print!"),
        ("libc::write(1, p, 1);", "libc::write"),
        ("WriteFile(h, p, 1, q, r);", "WriteFile"),
        ("let _ = GetStdHandle;", "GetStdHandle"),
        ("let _ = \"/proc/self/fd/1\";", "/proc/"),
    ] {
        flagged("winacl.rs", text, b);
    }
    // A brace-grouped import of a process spawner (review of the Minors
    // fold, M-1) is no way round the ban: the spawn itself, `Command::new`,
    // is a hit however `Command` was imported. (`{Command` and `,Command`
    // alone are not banned: clap's `CommandFactory` and main.rs's own
    // `Command` enum contain them.)
    for t in [
        "use std::process::{Command, Stdio};\nfn f() { Command::new(\"echo\"); }",
        "use std::process::{Stdio, Command};\nfn f() { Command::new(\"echo\"); }",
        "use std::process::{self, Command};\nfn f() { Command::new(\"echo\"); }",
        "let c = Command::new(\"echo\");",
    ] {
        let hits = scan_hits(&file("member.rs", t));
        assert!(
            hits.contains(&"member.rs: Command::new".to_owned()),
            "not flagged: {t}: {hits:?}"
        );
    }
    // A trailing comment does not hide the code before it.
    flagged(
        "member.rs",
        "let f = open(\"/dev/stdout\"); // note\n",
        "/dev/std",
    );
    flagged(
        "member.rs",
        "let f = open(\"/proc/self/fd/2\"); /* note */\n",
        "/proc/",
    );
    // A comment is not code.
    assert!(scan_hits(&file("member.rs", "// BorrowedFd::borrow_raw(1)\n")).is_empty());
}

// ---- r5-n-2: help is static text ------------------------------------------------

#[test]
fn m13a_fold_r5_help_not_scrubbed() {
    let phrase = words(SeedLanguage::English, 16, 5).join(" ");
    let plain = mr(&["create", "--help"]);
    let with = mr(&["create", "--help", "--seeds", &phrase]);
    code(&plain, 0);
    code(&with, 0);
    assert_eq!(out(&plain), out(&with));
    lacks(&with, "not echoed");
}

// ---- the registered names: printed in refusals too ------------------------------

#[test]
fn m13a_fold_r5_role_name_in_refusal() {
    // A role name that passed the check is public: a refusal that names
    // the participant quotes it.
    let o = oh().roles(&["alice=creator:A,B", "carol=helper:A"]).run();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(t.contains("role carol=helper lists seeds"), "{t}");
}

#[test]
fn repeated_extra_position_is_the_first_rejected_word() {
    for args in [
        vec!["procedure", "abandon", "abandon"],
        vec!["procedure", "abandon", "abandon", "abandon", "about"],
    ] {
        let o = mr(&args);
        code(&o, 64);
        assert!(
            err(&o).contains("unexpected argument at position 3 (not echoed)"),
            "{}",
            err(&o)
        );
        lacks(&o, "abandon");
    }
}
