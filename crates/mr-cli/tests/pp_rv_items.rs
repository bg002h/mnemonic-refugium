//! Rows of spec section 18 (unit pp-mr-read-verbs): the read verbs take a
//! passphrase and `export` refuses an unchecked seed.
//!
//! The gated rows run the built `mr` as the spec gate
//! (`scripts/spec-gate-mr-read-verbs.sh`) does: each row's arguments, stdin and
//! Expected checks are read from the `<!-- gate:red -->` table of the spec
//! itself (`gated`), so a row's test cannot drift from the spec's cell. The four
//! fixture cards (and the three of the later rows) are made with `create` from
//! the spec's arguments; nothing reaches a node, a cookie or the network.
#![allow(dead_code)]

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const SPEC: &str = include_str!("../../../design/SPEC_refugium_mr1.md");

pub const SEED_A: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
pub const SEED_Z: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo vote";
const SEED_L: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const SEED_AB: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const PLATE_K0: &str = "mk1ppsatgpqpjyte2ftlcpue0vssqygrqyqsqygpqyqsqyqgdv8e7plwsak59tq4kasmsq3cvfsvv972e3ynydysrg266p2glp7wxp5zlthtl8z mk1ppsatgpp3hqzq42v0kqwyqczp69skq6k9jcrs6p803mdwnulgexwqxl7nsk5sczjmks4adt22z4cw45gw5dv0sehm2ur4csf8";
const SC_MIX0: &str = "230f94a666363f1d:@0=sc:f92b-5d51-1aba-6ec9-3769-882d-2eab-c68c";
const K0: &str = "[88bca92b/270028'/1'/0']tpubDCzf4LxDMRUmHV8m4wMcpQH5mTK2qR6RabQgAY3GG58FGq71xSHSZYGdkQSt8W2qPSL9mP8vNFy5qU46yn4Pk85SyQ4xrvxykjXyaKt93uA";
const K1: &str = "[244c267a/270028'/1'/1']tpubDDo2Qo3oiq4c4o55wJyvQVSRf6gbKVwQbF36z1YzaahCkAi1hdamcThM9fRKAs6J2cz9fvfEgjpNBh6f6HwEQHSgV3wNaTrca4DHFCbS4ZL";
const KZX0: &str = "[d7bd39df/270028'/1'/0']tpubDDeLih4sJ1bU9837vCjdnF97wDc2tDNeYnthnRWkPQRvP5LPWyx1hXGumbsSn9C6Z6mXyu3YGyFNuzj54Q2rzDj2X3DE9hfRDnwDq6KcN2i";
const KA1: &str = "[88bca92b/270028'/1'/1']tpubDCzf4LxDMRUmK8vtgAaYyHTJwsrrsRxaPiS89YacyktH4Rj2cA3dvxPAKNSMjndRRxaQtQtgKWbmfff7ETBC4KscTVhjApck9ezkrfFHchM";

/// Seats @0 and @1 of `SEED_A` with the passphrase `TREZOR ` (errata E196).
const K0E: &str = "[ff07d1c9/270028'/1'/0']tpubDD5JDDYvusECmhw8b4ifGLWwRYv1cgDN4PaijenFiCBQ9FaHzqvUKnhyUFN24ESWxR9WVKPVQ6JPpgm28T1A3N2ye3NNZsWPH9uK7P2yBis";
const KA1E: &str = "[ff07d1c9/270028'/1'/1']tpubDD5JDDYvusECpHtse3jgTvYrjJZi2HsK9MQJwVwbdaNJTqPSsVPVRZhBNSRmFe3zXw5MgojUQCF7JYrNhrVKRfeAbtM6Aa2yi6D6Qm6sjkE";

/// Seat @0's seat-key line of CARD_FP (spec section 18, the gate fixtures).
fn sl_a() -> String {
    let (origin, xpub) = K0.split_once(']').expect("K0");
    let path = origin.split_once('/').expect("path").1;
    format!("seat key: seat @0 (letter A): origin path m/{path}, xpub {xpub}, fingerprint 88bca92b")
}

struct Out {
    rc: i32,
    out: String,
    err: String,
}

fn run_mr(args: &[String], stdin: &[u8]) -> Out {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mr"))
        .arg("--network")
        .arg("signet")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run mr");
    {
        let mut i = child.stdin.take().expect("stdin");
        // `mr` may exit before reading everything.
        let _ = i.write_all(stdin);
    }
    let o = child.wait_with_output().expect("wait for mr");
    Out {
        rc: o.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&o.stdout).into_owned(),
        err: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn card_from(out: &str) -> String {
    let lines: Vec<&str> = out.split('\n').collect();
    let i = lines
        .iter()
        .position(|l| l.starts_with("card:"))
        .unwrap_or_else(|| panic!("no card in:\n{out}"));
    lines[i + 1].replace(' ', "").trim().to_owned()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

#[allow(clippy::needless_late_init)] // each arm sets `stdin` after its own pushes
fn card_inputs(name: &str) -> (Vec<String>, String) {
    let pre = [
        "create",
        "--template-preset",
        "owner-heir",
        "--height",
        "300000",
        "--time",
        "1700000000",
        "--accept-tip",
        "--no-other-cards-on-these-paths",
        "--preset",
        "none",
    ];
    let seeds_in = format!("{SEED_A}\n{SEED_Z}\n\nTREZOR\nTREZOR\n");
    let typed = ["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"];
    let z0 = format!("[00000000/{}", K0.split_once('/').expect("K0").1);
    let z1 = format!("[00000000/{}", K1.split_once('/').expect("K1").1);
    let mut a = s(&pre);
    let stdin;
    let edge_in = format!("{SEED_A}\n{SEED_Z}\n\nTREZOR \nTREZOR \n");
    match name {
        "CARD_FP" | "CARD_NOFP" | "CARD_NOFP_EDGE" => {
            a.extend(s(&[
                "--seat-map",
                "A,P",
                "--role",
                "alice=creator:A,P",
                "--keys",
            ]));
            if name == "CARD_NOFP_EDGE" {
                a.push(format!("@0={K0E}"));
            } else {
                a.push(format!("@0={K0}"));
            }
            a.push(format!("@1={K1}"));
            a.extend(s(&["--seeds", "-", "--passphrase", "1=-"]));
            if name != "CARD_FP" {
                a.push("--no-fingerprints".into());
            }
            if name == "CARD_NOFP_EDGE" {
                a.push("--passphrase-exact".into());
                stdin = edge_in;
            } else {
                stdin = seeds_in;
            }
        }
        "CARD_ZERO" | "CARD_MIX" => {
            a.extend(s(&[
                "--seat-map",
                "A,P",
                "--role",
                "alice=creator:A,P",
                "--keys",
            ]));
            if name == "CARD_ZERO" {
                a.push(format!("@0={z0}"));
                a.push(format!("@1={K1}"));
            } else {
                a.push(format!("@0={K0}"));
                a.push(format!("@1={z1}"));
            }
            a.extend(s(&typed));
            stdin = String::new();
        }
        "CARD_PA" => {
            a.extend(s(&[
                "--seat-map",
                "P,A",
                "--role",
                "alice=creator:A,P",
                "--keys",
            ]));
            a.push(format!("@0={KZX0}"));
            a.push(format!("@1={KA1}"));
            a.extend(s(&typed));
            stdin = String::new();
        }
        "CARD_AZ" => {
            a.extend(s(&[
                "--seat-map",
                "A,A",
                "--role",
                "alice=creator:A#00000000,A#88bca92b",
                "--keys",
            ]));
            a.push(format!("@0={z0}"));
            a.push(format!("@1={KA1}"));
            a.extend(s(&typed));
            stdin = String::new();
        }
        "CARD_AA" | "CARD_AA_EDGE" => {
            a.extend(s(&[
                "--seat-map",
                "A,A",
                "--role",
                "alice=creator:A",
                "--keys",
            ]));
            if name == "CARD_AA_EDGE" {
                a.push(format!("@0={K0E}"));
                a.push(format!("@1={KA1E}"));
            } else {
                a.push(format!("@0={K0}"));
                a.push(format!("@1={KA1}"));
            }
            a.push("--no-fingerprints".into());
            a.extend(s(&typed));
            stdin = String::new();
        }
        other => panic!("no fixture card {other}"),
    }
    (a, stdin)
}

fn input_digest(args: &[String], stdin: &str) -> String {
    use bitcoin::hashes::{Hash, sha256};
    let bytes = serde_json::to_vec(&(args, stdin)).expect("serialize public fixture");
    sha256::Hash::hash(&bytes).to_string()
}

#[test]
fn fixture_cache_binds_arguments_and_input() {
    let (mut args, input) = card_inputs("CARD_AA");
    let digest = input_digest(&args, &input);
    assert_ne!(digest, input_digest(&args, "different"));
    args.push("different".into());
    assert_ne!(digest, input_digest(&args, &input));
    assert!(card("CARD_AA").starts_with("mr1"));
}

/// Cache by executable and complete public fixture input.
pub fn card(name: &str) -> String {
    let (args, stdin) = card_inputs(name);
    crate::bin_cache::kept(
        "pp_rv_cards",
        &format!("{name}-{}.txt", input_digest(&args, &stdin)),
        |c| c.starts_with("mr1"),
        || {
            let o = run_mr(&args, stdin.as_bytes());
            assert_eq!(o.rc, 0, "create {name}: {}", o.err);
            card_from(&o.out)
        },
    )
}

fn unescape(t: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"\\377") {
            out.push(0xff);
            i += 4;
        } else if b[i] == b'\\' && i + 1 < b.len() {
            match b[i + 1] {
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'\\' => out.push(b'\\'),
                c => {
                    out.push(b'\\');
                    out.push(c);
                }
            }
            i += 2;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

fn files(dir: &std::path::Path) -> Vec<(&'static str, PathBuf)> {
    let long_na = format!("É{}", "x".repeat(100));
    let table: Vec<(&'static str, Vec<u8>)> = vec![
        ("F_TREZOR_NL", b"TREZOR\n".to_vec()),
        ("F_TREZOR", b"TREZOR".to_vec()),
        ("F_TREZOR_CRLF", b"TREZOR\r\n".to_vec()),
        ("F_TREZOR_2NL", b"TREZOR\n\n".to_vec()),
        ("F_EMPTY", Vec::new()),
        ("F_NL", b"\n".to_vec()),
        ("F_BOM", b"\xef\xbb\xbfTREZOR".to_vec()),
        ("F_NOTUTF8", b"\xff".to_vec()),
        ("F_X", b"x".to_vec()),
        ("F_LONG", vec![b'x'; 101]),
        ("F_100", vec![b'x'; 100]),
        ("F_NONASCII", "TRÉZOR".as_bytes().to_vec()),
        ("F_LONG_NONASCII", long_na.into_bytes()),
        ("F_SP_TREZOR", b" TREZOR\n".to_vec()),
    ];
    let mut v = Vec::new();
    for (k, c) in table {
        let p = dir.join(k);
        std::fs::write(&p, c).expect("write fixture file");
        v.push((k, p));
    }
    v.push(("F_MISSING", dir.join("no-such-file")));
    v
}

/// The checks of a cell: `rc=N`, `err~`, `err!~`, `err1~` (exactly once),
/// `out~`, `out!~`, `outw~`, `outw!~` (stdout with every run of white space
/// made one space). Returns the checks that fail.
fn failing(cell: &str, o: &Out) -> Vec<String> {
    let mut fails = Vec::new();
    for c in cell.split(";;").map(str::trim) {
        let ok = if let Some(n) = c.strip_prefix("rc=") {
            o.rc == n.parse::<i32>().expect("rc")
        } else if let Some(t) = c.strip_prefix("err1~") {
            o.err.matches(t).count() == 1
        } else if let Some(t) = c.strip_prefix("err!~") {
            !o.err.contains(t)
        } else if let Some(t) = c.strip_prefix("out!~") {
            !o.out.contains(t)
        } else if let Some(t) = c.strip_prefix("outw!~") {
            !o.out
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains(t)
        } else if let Some(t) = c.strip_prefix("outw~") {
            o.out
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains(t)
        } else if let Some(t) = c.strip_prefix("err~") {
            o.err.contains(t)
        } else if let Some(t) = c.strip_prefix("out~") {
            o.out.contains(t)
        } else {
            false
        };
        if !ok {
            fails.push(c.to_owned());
        }
    }
    fails
}

/// Runs the row `name` of the spec's `<!-- gate:red -->` table on the built
/// `mr` and requires its Expected cell to hold.
fn gated(name: &str) {
    gated_run(name);
}

/// [`gated`], returning the row's arguments, its stdin and its run, for a
/// row that then runs a command the run printed (run what you print).
fn gated_run(name: &str) -> (Vec<String>, Vec<u8>, Out) {
    let a = SPEC.find("<!-- gate:red -->").expect("gate:red");
    let b = SPEC.find("<!-- /gate:red -->").expect("/gate:red");
    let line = SPEC[a..b]
        .lines()
        .find(|l| l.starts_with(&format!("| {name} |")))
        .unwrap_or_else(|| panic!("no row {name} in the spec's table"));
    let cells: Vec<&str> = line
        .trim()
        .trim_matches('|')
        .split(" | ")
        .map(str::trim)
        .collect();
    assert_eq!(cells.len(), 5, "{name}: {} cells", cells.len());
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("pp_rv_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let fs = files(&dir);
    let mut args: Vec<String> = Vec::new();
    for t in cells[1].split_whitespace() {
        if t.starts_with("CARD_") {
            args.push(card(t));
        } else if t == "TIP" {
            args.extend(s(&["--height", "300000", "--time", "1700000000"]));
        } else if t == "TIPA" {
            args.extend(s(&[
                "--height",
                "300000",
                "--time",
                "1700000000",
                "--accept-tip",
            ]));
        } else if t == "SL_A" {
            args.push(sl_a());
        } else if t == "K0" {
            args.push(K0.to_owned());
        } else if t == "PLATE_K0" {
            args.push(PLATE_K0.to_owned());
        } else if t == "SC_MIX0" {
            args.push(SC_MIX0.to_owned());
        } else if let Some((k, f)) = t.split_once("=F_") {
            let f = format!("F_{f}");
            let p = &fs
                .iter()
                .find(|(n, _)| *n == f)
                .unwrap_or_else(|| panic!("no file {f}"))
                .1;
            args.push(format!("{k}={}", p.display()));
        } else {
            args.push(t.to_owned());
        }
    }
    let stdin = unescape(
        &cells[2]
            .replace("{AB}", SEED_AB)
            .replace("{A}", SEED_A)
            .replace("{Z}", SEED_Z)
            .replace("{L}", SEED_L),
    );
    let o = run_mr(&args, &stdin);
    let _ = std::fs::remove_dir_all(&dir);
    let mut expected = cells[4].to_owned();
    // The spec's text is the Linux OS message; take the running OS's own text
    // for a missing file (a real failed open), so only that phrase varies.
    let linux_nf = "No such file or directory (os error 2)";
    if expected.contains(linux_nf) {
        let nf = std::fs::File::open(
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("no-such-file-for-os-text"),
        )
        .expect_err("the probe path is missing")
        .to_string();
        expected = expected.replace(linux_nf, &nf);
    }
    let f = failing(&expected, &o);
    assert!(
        f.is_empty(),
        "{name}: Expected checks failed: {f:?}\nrc={}\nstdout:\n{}\nstderr:\n{}",
        o.rc,
        o.out,
        o.err
    );
    (args, stdin, o)
}

// ---- P1: the flags, the reading, the refusals ----

/// One passphrase by every road: a file, a line of stdin by either flag, and
/// `create`'s prompt. A reading verb takes it as given and warns; `create`
/// takes 1 to 100 printable ASCII characters. A second newline is a character
/// of a file's passphrase alone: a typed or piped one is one line.
#[test]
fn pp_rv_one_passphrase_by_every_road() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("pp_rv_roads_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let seeds = format!("{SEED_A}\n{SEED_Z}\n\n");
    let read = |road: &str, pass: &str| {
        let mut a = s(&["verify", &card("CARD_FP"), "--seeds", "-"]);
        // Errata E196: these two have an edge, and the case is the passphrase
        // as given.
        if pass == "TREZOR\t" || pass == "\u{feff}TREZOR" {
            a.push("--passphrase-exact".to_owned());
        }
        let mut stdin = seeds.clone();
        match road {
            "file" => {
                let p = dir.join("passphrase");
                std::fs::write(&p, format!("{pass}\n")).expect("write");
                a.extend(s(&["--passphrase-file", &format!("1={}", p.display())]));
            }
            "1=-" => {
                a.extend(s(&["--passphrase-file", "1=-"]));
                stdin.push_str(&format!("{pass}\n"));
            }
            _ => {
                a.extend(s(&["--passphrase-stdin", "1"]));
                stdin.push_str(&format!("{pass}\n"));
            }
        }
        run_mr(&a, stdin.as_bytes())
    };
    let made = |pass: &str| {
        let (a, _) = card_inputs("CARD_FP");
        run_mr(&a, format!("{seeds}{pass}\n{pass}\n").as_bytes())
    };
    let odd = |at: usize| format!("holds a character at place {at} that is not printable ASCII");
    let (at100, at101) = ("x".repeat(100), "x".repeat(101));
    let both = format!("{at100}\u{e9}");
    // The passphrase, the warning of a reading verb and `create`'s fault.
    for (pass, warned, fault) in [
        ("TRE\tZOR", format!("{} (a tab)", odd(4)), odd(4)),
        ("TREZOR\t", format!("{} (a tab)", odd(7)), odd(7)),
        (
            "\u{feff}TREZOR",
            format!("{} (a byte order mark)", odd(1)),
            odd(1),
        ),
        ("TR\u{c9}ZOR", odd(3), odd(3)),
        (&at100, String::new(), String::new()),
        (
            &at101,
            "is longer than 100 characters".into(),
            "is longer than 100 characters".into(),
        ),
        (
            &both,
            format!("is longer than 100 characters and {}", odd(101)),
            odd(101),
        ),
    ] {
        for road in ["file", "1=-", "stdin"] {
            let o = read(road, pass);
            assert_eq!(o.rc, 1, "{road} {pass:?}: {}", o.err);
            assert!(
                o.err.contains("(a passphrase was given)"),
                "{road} {pass:?}: {}",
                o.err
            );
            let line = format!(
                "warning: seed 1's passphrase {warned}, so it cannot go on a plate or into a new kit (those take 1 to 100 printable ASCII characters); this run uses it all the same"
            );
            let n = o.err.matches("cannot go on a plate").count();
            assert_eq!(
                n,
                usize::from(!warned.is_empty()),
                "{road} {pass:?}: {}",
                o.err
            );
            assert!(
                warned.is_empty() || o.err.contains(&line),
                "{road} {pass:?}: {}",
                o.err
            );
        }
        let o = made(pass);
        let line = format!(
            "mr: seed 1's passphrase {fault}, so it was not used. A new card takes a passphrase of 1 to 100 printable ASCII characters"
        );
        assert_eq!(
            o.err.contains(&line),
            !fault.is_empty(),
            "{pass:?}: {}",
            o.err
        );
        assert_eq!(
            o.rc,
            if fault.is_empty() { 1 } else { 8 },
            "{pass:?}: {}",
            o.err
        );
    }
    // No character: a reading verb refuses it, `create` reads "none".
    for road in ["file", "1=-", "stdin"] {
        let o = read(road, "");
        assert_eq!(o.rc, 2, "{road}: {}", o.err);
        assert!(
            o.err.contains("the passphrase is empty"),
            "{road}: {}",
            o.err
        );
    }
    let o = made("");
    assert_eq!(o.rc, 1, "{}", o.err);
    assert!(
        o.err
            .contains("mr: seed 1 (letter A, fp 5436d724) derives no seat's key"),
        "{}",
        o.err
    );
    // A second newline.
    let o = read("file", "TREZOR\n");
    assert_eq!(o.rc, 1, "{}", o.err);
    assert!(
        o.err.contains(&format!("{} (a line end)", odd(7))),
        "{}",
        o.err
    );
    for road in ["1=-", "stdin"] {
        assert_eq!(read(road, "TREZOR\n").rc, 0, "{road}");
    }
    let o = made("TREZOR\n");
    assert_eq!(o.rc, 1, "{}", o.err);
    assert!(
        o.err
            .contains("typed a second time, differs from the first"),
        "{}",
        o.err
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pp_rv_address_passphrase_file_crlf() {
    gated("pp_rv_address_passphrase_file_crlf");
}

#[test]
fn pp_rv_export_passphrase_stdin() {
    gated("pp_rv_export_passphrase_stdin");
}

#[test]
fn pp_rv_export_passphrase_stdin_crlf() {
    gated("pp_rv_export_passphrase_stdin_crlf");
}

#[test]
fn pp_rv_extra_seed_letter_valid() {
    gated("pp_rv_extra_seed_letter_valid");
}

#[test]
fn pp_rv_file_bom_refused() {
    gated("pp_rv_file_bom_refused");
}

#[test]
fn pp_rv_file_empty_refused() {
    gated("pp_rv_file_empty_refused");
}

#[test]
fn pp_rv_file_newline_only_refused() {
    gated("pp_rv_file_newline_only_refused");
}

#[test]
fn pp_rv_file_not_utf8_refused() {
    gated("pp_rv_file_not_utf8_refused");
}

#[test]
fn pp_rv_file_two_newlines_refused() {
    gated("pp_rv_file_two_newlines_refused");
}

#[test]
fn pp_rv_file_unreadable() {
    gated("pp_rv_file_unreadable");
}

#[test]
fn pp_rv_file_value_not_echoed() {
    gated("pp_rv_file_value_not_echoed");
}

#[test]
fn pp_rv_help_address_flags() {
    gated("pp_rv_help_address_flags");
}

#[test]
fn pp_rv_help_export_flags() {
    gated("pp_rv_help_export_flags");
}

#[test]
fn pp_rv_help_member_flags() {
    gated("pp_rv_help_member_flags");
}

#[test]
fn pp_rv_help_verify_flags() {
    gated("pp_rv_help_verify_flags");
}

#[test]
fn pp_rv_key_letter_none() {
    gated("pp_rv_key_letter_none");
}

#[test]
fn pp_rv_key_mixed_flags_names_refused_entry() {
    gated("pp_rv_key_mixed_flags_names_refused_entry");
}

#[test]
fn pp_rv_key_no_seed() {
    gated("pp_rv_key_no_seed");
}

#[test]
fn pp_rv_member_passphrase_file() {
    gated("pp_rv_member_passphrase_file");
}

#[test]
fn pp_rv_member_passphrase_file_no_newline() {
    gated("pp_rv_member_passphrase_file_no_newline");
}

#[test]
fn pp_rv_no_seeds() {
    gated("pp_rv_no_seeds");
}

#[test]
fn pp_rv_one_seed_two_passphrases() {
    gated("pp_rv_one_seed_two_passphrases");
}

#[test]
fn pp_rv_order_file_read_before_byte_rule() {
    gated("pp_rv_order_file_read_before_byte_rule");
}

#[test]
fn pp_rv_order_key_before_no_seeds() {
    gated("pp_rv_order_key_before_no_seeds");
}

#[test]
fn pp_rv_order_stdin_values_checked_first() {
    gated("pp_rv_order_stdin_values_checked_first");
}

#[test]
fn pp_rv_stdin_eof_refused() {
    gated("pp_rv_stdin_eof_refused");
}

#[test]
fn pp_rv_stdin_key_not_echoed() {
    gated("pp_rv_stdin_key_not_echoed");
}

#[test]
fn pp_rv_stdin_tab_refused() {
    gated("pp_rv_stdin_tab_refused");
}

#[test]
fn pp_rv_verify_hot_record_flag_taken() {
    gated("pp_rv_verify_hot_record_flag_taken");
}

#[test]
fn pp_rv_verify_passphrase_stdin() {
    gated("pp_rv_verify_passphrase_stdin");
}

#[test]
fn pp_rv_verify_seat_lines_passphrase_stdin() {
    gated("pp_rv_verify_seat_lines_passphrase_stdin");
}

// ---- P2: the fingerprint template ----

#[test]
fn pp_rv_address_fp_template() {
    gated("pp_rv_address_fp_template");
}

#[test]
fn pp_rv_file_leading_space_kept() {
    gated("pp_rv_file_leading_space_kept");
}

#[test]
fn pp_rv_member_fp_template() {
    gated("pp_rv_member_fp_template");
}

#[test]
fn pp_rv_member_wrong_passphrase_given() {
    gated("pp_rv_member_wrong_passphrase_given");
}

#[test]
fn pp_rv_two_seeds_stdin_and_file() {
    gated("pp_rv_two_seeds_stdin_and_file");
}

#[test]
fn pp_rv_verify_fp_template() {
    gated("pp_rv_verify_fp_template");
}

// ---- P3: export refuses a fingerprint mismatch and an unconfirmed seed ----

#[test]
fn pp_rv_export_accept_nothing_unconfirmed() {
    gated("pp_rv_export_accept_nothing_unconfirmed");
}

#[test]
fn pp_rv_export_cards_first_refuses() {
    gated("pp_rv_export_cards_first_refuses");
}

#[test]
fn pp_rv_export_fp_before_zero_same_letter() {
    gated("pp_rv_export_fp_before_zero_same_letter");
}

#[test]
fn pp_rv_export_fp_letter_order() {
    gated("pp_rv_export_fp_letter_order");
}

#[test]
fn pp_rv_export_fp_refused() {
    gated("pp_rv_export_fp_refused");
}

#[test]
fn pp_rv_export_fp_refused_flag_no_lift() {
    gated("pp_rv_export_fp_refused_flag_no_lift");
}

#[test]
fn pp_rv_export_mixed_fp_first() {
    gated("pp_rv_export_mixed_fp_first");
}

#[test]
fn pp_rv_export_next_same_arguments() {
    let (args, stdin, o) = gated_run("pp_rv_export_next_same_arguments");
    // Run what you print (architect P3b Q2): the first `--next` command the
    // run prints, SAME_ARGUMENTS filled with the run's own arguments (its
    // card, seeds, tip and `--accept-unconfirmed-seeds`), as a holder fills
    // it: exit 0 and, the seats being unconfirmed, item 6's warning once.
    let cmd = o
        .out
        .lines()
        .find_map(|l| {
            l.find("mr export SAME_ARGUMENTS ")
                .map(|i| l[i..].to_owned())
        })
        .expect("a `--next` command");
    let mut a: Vec<String> = Vec::new();
    for w in cmd.split_whitespace().skip(1) {
        if w == "SAME_ARGUMENTS" {
            a.extend(args.iter().skip(1).cloned());
        } else {
            a.push(w.to_owned());
        }
    }
    let v = run_mr(&a, &stdin);
    assert_eq!(v.rc, 0, "{cmd}\nstdout:\n{}\nstderr:\n{}", v.out, v.err);
    assert_eq!(
        v.err
            .matches("warning: nothing on this card checks these seeds: ")
            .count(),
        1,
        "{}",
        v.err
    );
    // The flag is what lets it run: without it, item 6's refusal.
    let bare: Vec<String> = a
        .iter()
        .filter(|w| *w != "--accept-unconfirmed-seeds")
        .cloned()
        .collect();
    let b = run_mr(&bare, &stdin);
    assert_eq!(b.rc, 8, "stdout:\n{}\nstderr:\n{}", b.out, b.err);
    assert!(
        b.err.contains(
            "mr: seats @0, @1 are unconfirmed: nothing on this card checks their seeds; "
        ),
        "{}",
        b.err
    );
}

#[test]
fn pp_rv_export_nofp_accept_warns() {
    let (args, stdin, o) = gated_run("pp_rv_export_nofp_accept_warns");
    // Run what you print (architect P3b Q2): the warning's `mr verify`
    // command as printed, MR1_CARD the card, KEY_1 and KEY_2 the records
    // the card was made from (seats @0 and @1), the run's seeds at its seeds
    // prompt. Seed 1 was typed without its passphrase, so the check the
    // warning names finds it: exit 1, seat 0's seed and record disagree.
    let cmd = o
        .err
        .split('`')
        .find(|t| t.starts_with("mr verify MR1_CARD "))
        .expect("the warning's command")
        .to_owned();
    let mut a: Vec<String> = Vec::new();
    for w in cmd.split_whitespace().skip(1) {
        match w {
            "MR1_CARD" => a.push(args[1].clone()),
            "\"KEY_1\"" => a.push(K0.to_owned()),
            "\"KEY_2\"" => a.push(K1.to_owned()),
            _ => a.push(w.to_owned()),
        }
    }
    let v = run_mr(&a, &stdin);
    assert_eq!(v.rc, 1, "{cmd}\nstdout:\n{}\nstderr:\n{}", v.out, v.err);
    assert!(
        v.err
            .contains("mr: seat 0: seed 1 and record 1 give different keys: a wrong record, a wrong seed or a wrong passphrase"),
        "{}",
        v.err
    );
}

#[test]
fn pp_rv_export_nofp_refused() {
    gated("pp_rv_export_nofp_refused");
}

#[test]
fn pp_rv_export_zero_accept_candidate() {
    gated("pp_rv_export_zero_accept_candidate");
}

#[test]
fn pp_rv_export_zero_refused() {
    gated("pp_rv_export_zero_refused");
}

#[test]
fn pp_rv_export_zero_value_confirms_candidate() {
    gated("pp_rv_export_zero_value_confirms_candidate");
}

#[test]
fn pp_rv_help_export_accept() {
    gated("pp_rv_help_export_accept");
}

/// A printed command's words with its placeholders filled as a holder would
/// (run what you print, R8): MR1_CARD the run's card (`args[1]`), EPOCH and
/// SLOT 0, HEIGHT and TIME the tip the rows use, KEY_1 and KEY_2 the records
/// of seats @0 and @1 (`key1` is seat @0's); a redirection to import.json
/// is left to the shell.
fn fill_printed(cmd: &str, args: &[String], key1: &str) -> Vec<String> {
    cmd.trim_end_matches(" > import.json")
        .split_whitespace()
        .skip(1)
        .map(|w| match w {
            "MR1_CARD" => args[1].clone(),
            "EPOCH" | "SLOT" => "0".to_owned(),
            "HEIGHT" => "300000".to_owned(),
            "TIME" => "1700000000".to_owned(),
            "\"KEY_1\"" => key1.to_owned(),
            "\"KEY_2\"" => K1.to_owned(),
            w => w.to_owned(),
        })
        .collect()
}

/// The first spend line `o` prints (the line that holds `mr member `),
/// filled and run with the run's own stdin; it must exit 0 and never call a
/// seat unconfirmed (its flag and `--seat-check` value, if any, carry the
/// check).
fn run_spend_line(args: &[String], stdin: &[u8], o: &Out) -> Out {
    let cmd = o
        .out
        .lines()
        .find_map(|l| {
            l.find("mr member ")
                .filter(|_| l.contains("--for-spend --epoch EPOCH --slot SLOT --height HEIGHT"))
                .map(|i| l[i..].to_owned())
        })
        .expect("a spend line");
    let v = run_mr(&fill_printed(&cmd, args, K0), stdin);
    assert_eq!(v.rc, 0, "{cmd}\nstdout:\n{}\nstderr:\n{}", v.out, v.err);
    assert!(!v.err.contains("is unconfirmed"), "{}", v.err);
    v
}

// ---- P4: the other printed texts ----

#[test]
fn pp_rv_export_spend_line_carries_passphrase_flag() {
    let (args, stdin, o) = gated_run("pp_rv_export_spend_line_carries_passphrase_flag");
    // Run what you print: the spend line, seed A's passphrase typed after the
    // empty line that ends the seeds, as its header says.
    run_spend_line(&args, &stdin, &o);
}

#[test]
fn pp_rv_export_spend_line_carries_seed_seat_value() {
    let (args, stdin, o) = gated_run("pp_rv_export_spend_line_carries_seed_seat_value");
    run_spend_line(&args, &stdin, &o);
}

#[test]
fn pp_rv_export_spend_line_flag_renumbered() {
    let (args, stdin, o) = gated_run("pp_rv_export_spend_line_flag_renumbered");
    // The line types seeds A and Z (not L): its stdin is theirs, seed A's
    // passphrase after the empty line.
    let line_stdin = format!("{SEED_A}\n{SEED_Z}\n\nTREZOR\n");
    let _ = stdin;
    run_spend_line(&args, line_stdin.as_bytes(), &o);
}

#[test]
fn pp_rv_export_stem_carries_passphrase_flag() {
    let (args, stdin, o) = gated_run("pp_rv_export_stem_carries_passphrase_flag");
    // Run what you print: the stem, completed as a holder does (the card,
    // EPOCH, SLOT, and the tip the stem leaves to its holder), seed A (the
    // seed it types) and its passphrase at the prompts.
    let cmd = o
        .out
        .lines()
        .find_map(|l| l.find("mr member ").map(|i| l[i..].to_owned()))
        .expect("a stem");
    let mut a = fill_printed(&cmd, &args, K0);
    a.extend(s(&["--height", "300000", "--time", "1700000000"]));
    let _ = stdin;
    let v = run_mr(&a, format!("{SEED_A}\n\nTREZOR\n").as_bytes());
    assert_eq!(v.rc, 0, "{cmd}\nstdout:\n{}\nstderr:\n{}", v.out, v.err);
}

#[test]
fn pp_rv_help_verify_passphrase_line() {
    gated("pp_rv_help_verify_passphrase_line");
}

#[test]
fn pp_rv_member_recipe_carries_passphrase_flag() {
    let (args, stdin, o) = gated_run("pp_rv_member_recipe_carries_passphrase_flag");
    // Run what you print: the recipe's `mr member` command (its redirection
    // to import.json left to the shell), the run's seeds and then seed A's
    // passphrase at the prompts, as its gloss says.
    let cmd = o
        .err
        .split('`')
        .find(|t| t.starts_with("mr member ") && t.contains("--passphrase-stdin 1"))
        .expect("the recipe's command")
        .to_owned();
    let v = run_mr(&fill_printed(&cmd, &args, K0), &stdin);
    assert_eq!(v.rc, 0, "{cmd}\nstdout:\n{}\nstderr:\n{}", v.out, v.err);
}

#[test]
fn pp_rv_passphrase_note_new_flags() {
    gated("pp_rv_passphrase_note_new_flags");
}

#[test]
fn pp_rv_verify_card_form_note() {
    gated("pp_rv_verify_card_form_note");
}

#[test]
fn pp_rv_verify_hot_record_passphrase_text() {
    gated("pp_rv_verify_hot_record_passphrase_text");
}

#[test]
fn pp_rv_verify_seat_lines_text() {
    gated("pp_rv_verify_seat_lines_text");
}

#[test]
fn pp_rv_warn_unconfirmed_verify_carries_flag() {
    let (args, stdin, o) = gated_run("pp_rv_warn_unconfirmed_verify_carries_flag");
    // Run what you print: the warning's `mr verify` command, KEY_1 and KEY_2
    // the card's records, the run's seeds and seed A's passphrase at the
    // prompts: the check passes (exit 0).
    let cmd = o
        .err
        .split('`')
        .find(|t| t.starts_with("mr verify MR1_CARD "))
        .expect("the warning's command")
        .to_owned();
    let v = run_mr(&fill_printed(&cmd, &args, K0), &stdin);
    assert_eq!(v.rc, 0, "{cmd}\nstdout:\n{}\nstderr:\n{}", v.out, v.err);
}

#[test]
fn pp_rv_spend_line_value_refuses_mistyped_passphrase() {
    let (args, _stdin, o) = gated_run("pp_rv_export_spend_line_carries_seed_seat_value");
    // Run what you print (R8; review r3 I-1): the spend line the row prints,
    // placeholders filled as a holder would (EPOCH 0, SLOT 0, HEIGHT 300000,
    // TIME 1700000000, MR1_CARD the card), seeds A and Z at the prompt, then
    // the passphrase after the empty line. A mistyped passphrase is refused by
    // the `--seat-check` value the line carries; the right one runs.
    let cmd = o
        .out
        .lines()
        .find_map(|l| {
            l.find("mr member ")
                .filter(|_| {
                    l.contains("--height HEIGHT --time TIME --seeds - --passphrase-stdin 1")
                })
                .map(|i| l[i..].to_owned())
        })
        .expect("the spend line");
    let mut a: Vec<String> = Vec::new();
    for w in cmd.split_whitespace().skip(1) {
        a.push(
            match w {
                "MR1_CARD" => args[1].as_str(),
                "EPOCH" | "SLOT" => "0",
                "HEIGHT" => "300000",
                "TIME" => "1700000000",
                w => w,
            }
            .to_owned(),
        );
    }
    let bad = run_mr(&a, format!("{SEED_A}\n{SEED_Z}\n\nTREZOX\n").as_bytes());
    assert_eq!(
        bad.rc, 1,
        "{cmd}\nstdout:\n{}\nstderr:\n{}",
        bad.out, bad.err
    );
    assert!(bad.err.contains("not `--seat-check` value"), "{}", bad.err);
    let good = run_mr(&a, format!("{SEED_A}\n{SEED_Z}\n\nTREZOR\n").as_bytes());
    assert_eq!(
        good.rc, 0,
        "{cmd}\nstdout:\n{}\nstderr:\n{}",
        good.out, good.err
    );
}

// ---- P5: the passphrase warning ----

#[test]
fn pp_rv_warn_long_passphrase() {
    gated("pp_rv_warn_long_passphrase");
}

#[test]
fn pp_rv_warn_non_ascii() {
    gated("pp_rv_warn_non_ascii");
}

#[test]
fn pp_rv_warn_none_at_100() {
    gated("pp_rv_warn_none_at_100");
}

#[test]
fn pp_rv_warn_seat_lines() {
    gated("pp_rv_warn_seat_lines");
}

#[test]
fn pp_rv_warn_two_seeds_once_each() {
    gated("pp_rv_warn_two_seeds_once_each");
}

// ---- P7

#[test]
fn pp_rv_root_procedure_words() {
    gated("pp_rv_root_procedure_words");
}

#[test]
fn missing_seeds_names_the_first_input_flag() {
    for (first, second) in [
        (
            ["--passphrase-file", "B=unused"],
            ["--passphrase-stdin", "P"],
        ),
        (
            ["--passphrase-stdin", "P"],
            ["--passphrase-file", "B=unused"],
        ),
    ] {
        let mut args = s(&[
            "export",
            &card("CARD_FP"),
            "--height",
            "300000",
            "--time",
            "1700000000",
        ]);
        args.extend(s(&first));
        args.extend(s(&second));
        let o = run_mr(&args, &[]);
        assert_eq!(o.rc, 64, "{}", o.err);
        assert!(o.err.contains(&format!("`{}`: no --seeds given", first[0])));
    }
}

#[test]
fn input_letter_above_p_is_invalid_before_seed_lookup() {
    for flag in [
        ["--passphrase-stdin", "q"],
        ["--passphrase-file", "Q=unused"],
    ] {
        let mut args = s(&[
            "export",
            &card("CARD_FP"),
            "--height",
            "300000",
            "--time",
            "1700000000",
        ]);
        args.extend(s(&flag));
        let o = run_mr(&args, &[]);
        assert_eq!(o.rc, 2, "{}", o.err);
        assert!(o.err.contains("A to P"));
    }
}

// ---- E196: a reading verb removes the spaces at a passphrase's ends ----

#[test]
fn pp_rv_file_bom_exact() {
    gated("pp_rv_file_bom_exact");
}

#[test]
fn pp_rv_file_leading_space_exact() {
    gated("pp_rv_file_leading_space_exact");
}

/// Errata E196's note.
fn edge_note(source: &str) -> String {
    format!(
        "mr: the passphrase from {source} began or ended with spaces, tabs or a byte-order mark; they were removed. If they are part of the passphrase, give --passphrase-exact; it then keeps them on every passphrase of this command."
    )
}

/// The words of every note of errata E196 that no other line holds.
const EDGE_NOTE_WORDS: &str = "began or ended with spaces";

/// The words of errata E196's note on a passphrase that is made.
const EDGE_MADE_WORDS: &str = "passphrase begins or ends with spaces";

/// The arguments of a reading verb on `card_text`, seeds at the prompt.
fn read_args(verb: &str, card_text: &str) -> Vec<String> {
    let mut a = s(&[verb, card_text, "--seeds", "-"]);
    if verb != "verify" {
        a.extend(s(&["--height", "300000", "--time", "1700000000"]));
    }
    if verb == "member" || verb == "address" {
        a.extend(s(&["--accept-tip", "--epoch", "0", "--slot", "0"]));
    }
    if verb == "address" {
        a.extend(s(&["--index", "0"]));
    }
    a
}

/// Errata E196: every reading verb, by every road, removes the characters
/// at a passphrase's ends and says so once; with `--passphrase-exact` it
/// takes them; one that holds nothing else is refused (exit 8).
#[test]
fn pp_rv_edge_strips_by_every_road() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("pp_rv_edge_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("passphrase");
    let seeds = format!("{SEED_A}\n{SEED_Z}\n\n");
    let fp = card("CARD_FP");
    let run = |verb: &str, road: (&str, &str), pass: &str, exact: bool| {
        let mut a = read_args(verb, &fp);
        let mut stdin = seeds.clone();
        a.push(road.0.to_owned());
        if road.1 == "1=" {
            std::fs::write(&path, format!("{pass}\n")).expect("write");
            a.push(format!("1={}", path.display()));
        } else {
            a.push(road.1.to_owned());
            stdin.push_str(&format!("{pass}\n"));
        }
        if exact {
            a.push("--passphrase-exact".to_owned());
        }
        run_mr(&a, stdin.as_bytes())
    };
    let shown = dir.display().to_string();
    for verb in ["verify", "member", "address", "export"] {
        for (road, source) in [
            (("--passphrase-stdin", "1"), "`--passphrase-stdin 1`"),
            (("--passphrase-stdin", "a"), "`--passphrase-stdin A`"),
            (("--passphrase-file", "1="), "`--passphrase-file 1`"),
            (("--passphrase-file", "1=-"), "`--passphrase-file 1`"),
        ] {
            for pass in [
                "TREZOR ",
                "\t TREZOR",
                "TREZOR\u{feff}",
                "\u{3000}TREZOR\u{a0}",
            ] {
                let o = run(verb, road, pass, false);
                let at = format!("{verb} {road:?} {pass:?}");
                assert_eq!(o.rc, 0, "{at}: {}", o.err);
                assert_eq!(
                    o.err.matches(&edge_note(source)).count(),
                    1,
                    "{at}: {}",
                    o.err
                );
                assert_eq!(o.err.matches(EDGE_NOTE_WORDS).count(), 1, "{at}: {}", o.err);
                assert!(!o.err.contains("TREZOR"), "{at}: {}", o.err);
                assert!(!o.err.contains(&shown), "{at}: {}", o.err);
                let o = run(verb, road, pass, true);
                assert_eq!(o.rc, 1, "{at} exact: {}", o.err);
                assert!(!o.err.contains(EDGE_NOTE_WORDS), "{at}: {}", o.err);
            }
            let o = run(verb, road, "   ", false);
            let at = format!("{verb} {road:?}");
            assert_eq!(o.rc, 8, "{at}: {}", o.err);
            let line = format!(
                "mr: the passphrase from {source} held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, leave out {source}."
            );
            assert!(o.err.contains(&line), "{at}: {}", o.err);
            assert!(o.out.is_empty(), "{at}: {}", o.out);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Errata E196: two passphrases of one run, one of them with a space that is
/// meant: `create` says so for that seed alone, and a reading run that does
/// not give the flag names that seed alone.
#[test]
fn pp_rv_edge_two_passphrases() {
    let (mut a, _) = card_inputs("CARD_NOFP");
    let at = a.iter().position(|w| w.starts_with("@1=")).expect("@1");
    a[at] = "@1=[92aaecaf/270028'/1'/1']tpubDDnzSbBaxuoRj4AXaYZ3Wu5uMkMu32ddTQ9movRwc1ioaUuFg23JS7GctjQDVjTheFQJk5WDTdB5KD1xRrw25pZxtUTBNAy9iAxXaMXb78A".to_owned();
    let at = a.iter().position(|w| w == "1=-").expect("1=-");
    a.splice(at + 1..at + 1, s(&["--passphrase", "2=-"]));
    a.push("--passphrase-exact".to_owned());
    let stdin = format!("{SEED_A}\n{SEED_Z}\n\nTREZOR\nTREZOR\nx \nx \n");
    let o = run_mr(&a, stdin.as_bytes());
    assert_eq!(o.rc, 0, "{}", o.err);
    assert_eq!(o.err.matches(EDGE_MADE_WORDS).count(), 1, "{}", o.err);
    let line = "note: seed 2's passphrase begins or ends with spaces, tabs or a byte-order mark. Write that down with it. Every mr command that reads it needs --passphrase-exact; without that flag mr removes those characters, and another wallet opens.";
    assert_eq!(o.err.matches(line).count(), 1, "{}", o.err);
    let mut a = s(&["address", &card_from(&o.out)]);
    a.extend(s(&[
        "--epoch",
        "0",
        "--slot",
        "0",
        "--index",
        "0",
        "--height",
        "300000",
        "--time",
        "1700000000",
        "--seeds",
        "-",
        "--passphrase-stdin",
        "1",
        "--passphrase-stdin",
        "2",
        "--accept-unconfirmed-seeds",
    ]));
    let o = run_mr(&a, format!("{SEED_A}\n{SEED_Z}\n\nTREZOR\nx \n").as_bytes());
    assert_eq!(o.rc, 0, "{}", o.err);
    assert_eq!(o.err.matches(EDGE_NOTE_WORDS).count(), 1, "{}", o.err);
    assert!(
        o.err.contains(&edge_note("`--passphrase-stdin 2`")),
        "{}",
        o.err
    );
}

/// Errata E196: the flag changes nothing about an empty value's refusal.
#[test]
fn pp_rv_exact_with_an_empty_passphrase() {
    let mut a = read_args("verify", &card("CARD_FP"));
    a.extend(s(&["--passphrase-stdin", "1"]));
    let stdin = format!("{SEED_A}\n{SEED_Z}\n\n\n");
    let without = run_mr(&a, stdin.as_bytes());
    a.push("--passphrase-exact".to_owned());
    let with = run_mr(&a, stdin.as_bytes());
    assert_eq!(without.rc, 2, "{}", without.err);
    assert_eq!(with.rc, without.rc, "{}", with.err);
    assert_eq!(with.err, without.err);
}

/// Errata E196: the line ends left at a value's end are set aside to judge
/// its ends and put back after. "TREZOR " and two line ends is the passphrase
/// of "TREZOR" and two; a space and two line ends holds nothing else.
#[test]
fn pp_rv_edge_line_ends_put_back() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("pp_rv_ends_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let path = dir.join("passphrase");
    let seeds = format!("{SEED_A}\n{SEED_Z}\n\n");
    let mut a = read_args("verify", &card("CARD_FP"));
    a.extend(s(&["--passphrase-file", &format!("1={}", path.display())]));
    let run = |content: &str| {
        std::fs::write(&path, content).expect("write");
        run_mr(&a, seeds.as_bytes())
    };
    let warned = "warning: seed 1's passphrase holds a character at place 7 that is not printable ASCII (a line end)";
    let plain = run("TREZOR\n\n");
    assert_eq!(plain.rc, 1, "{}", plain.err);
    assert!(plain.err.contains("fp e14060a7"), "{}", plain.err);
    let o = run("TREZOR \n\n");
    assert_eq!(o.rc, 1, "{}", o.err);
    let note = edge_note("`--passphrase-file 1`");
    assert_eq!(o.err.matches(&note).count(), 1, "{}", o.err);
    assert!(o.err.contains(warned), "{}", o.err);
    assert!(o.err.contains("fp e14060a7"), "{}", o.err);
    let o = run(" \n\n");
    assert_eq!(o.rc, 8, "{}", o.err);
    let only = "mr: the passphrase from `--passphrase-file 1` held only spaces, tabs or a byte-order mark. To use them as the passphrase, give --passphrase-exact; for no passphrase, leave out `--passphrase-file 1`.";
    assert!(o.err.contains(only), "{}", o.err);
    assert!(o.out.is_empty(), "{}", o.out);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The commands in backquotes of `text` that begin with `start`.
fn quoted_commands(text: &str, start: &str) -> Vec<String> {
    text.split('`')
        .filter(|t| t.starts_with(start))
        .map(str::to_owned)
        .collect()
}

/// The commands that `member --for-spend`, `export` and `address` print on
/// the card `name` for the seeds `SEED_A` (passphrase `pass`, typed with
/// `--passphrase-exact`) and `SEED_Z`: the `mr verify` command of each, the
/// recipe's two `mr member` commands and `export`'s spend line. Each comes
/// with its verb's name.
fn printed_by_the_read_verbs(name: &str, stdin: &[u8]) -> Vec<(&'static str, String)> {
    let card_text = card(name);
    let mut out = Vec::new();
    for verb in ["member", "export", "address"] {
        let mut a = s(&[verb, &card_text]);
        a.extend(s(&["--height", "300000", "--time", "1700000000"]));
        if verb != "export" {
            a.extend(s(&["--epoch", "0", "--slot", "0"]));
        }
        match verb {
            "member" => a.push("--for-spend".to_owned()),
            "address" => a.extend(s(&["--index", "0"])),
            _ => {}
        }
        a.extend(s(&[
            "--seeds",
            "-",
            "--passphrase-stdin",
            "1",
            "--passphrase-exact",
            "--accept-unconfirmed-seeds",
        ]));
        let o = run_mr(&a, stdin);
        assert_eq!(o.rc, 0, "{verb}: {}", o.err);
        let verify = quoted_commands(&o.err, "mr verify MR1_CARD ");
        assert_eq!(verify.len(), 1, "{verb}: {}", o.err);
        out.push((verb, verify[0].clone()));
        if verb == "member" {
            let recipe = quoted_commands(&o.err, "mr member ");
            assert_eq!(recipe.len(), 2, "{}", o.err);
            out.extend(recipe.into_iter().map(|c| (verb, c)));
        }
        if verb == "export" {
            let spend: Vec<String> = o
                .out
                .lines()
                .filter(|l| l.contains("--for-spend --epoch EPOCH --slot SLOT --height HEIGHT"))
                .filter_map(|l| l.find("mr member ").map(|i| l[i..].to_owned()))
                .collect();
            assert_eq!(spend.len(), 1, "{}", o.out);
            out.push((verb, spend[0].clone()));
        }
    }
    out
}

/// Errata E196, run what you print: every printed command that types a seed
/// whose passphrase has an edge carries `--passphrase-exact` once, and run
/// as printed opens the wallet; no other printed command carries it.
#[test]
fn pp_rv_exact_printed_commands_open_the_wallet() {
    // (a) One seed's passphrase has an edge.
    let stdin = format!("{SEED_A}\n{SEED_Z}\n\nTREZOR \n");
    let args = ["".to_owned(), card("CARD_NOFP_EDGE")];
    let commands = printed_by_the_read_verbs("CARD_NOFP_EDGE", stdin.as_bytes());
    assert_eq!(commands.len(), 6, "{commands:?}");
    for (verb, cmd) in commands {
        assert_eq!(
            cmd.matches("--passphrase-stdin 1 --passphrase-exact")
                .count(),
            1,
            "{verb}: {cmd}"
        );
        assert_eq!(
            cmd.matches("--passphrase-exact").count(),
            1,
            "{verb}: {cmd}"
        );
        let v = run_mr(&fill_printed(&cmd, &args, K0E), stdin.as_bytes());
        assert_eq!(v.rc, 0, "{verb}: {cmd}\n{}\n{}", v.out, v.err);
        assert!(!v.err.contains(EDGE_NOTE_WORDS), "{verb}: {}", v.err);
    }
    // (b) Two seatings: only the line that types that seed carries the flag.
    let card_text = card("CARD_AA_EDGE");
    let mut a = s(&["export", &card_text]);
    a.extend(s(&[
        "--height",
        "300000",
        "--time",
        "1700000000",
        "--seeds",
        "-",
        "--passphrase-stdin",
        "2",
        "--passphrase-exact",
        "--accept-unconfirmed-seeds",
    ]));
    let o = run_mr(&a, format!("{SEED_AB}\n{SEED_A}\n\nTREZOR \n").as_bytes());
    assert_eq!(o.rc, 0, "{}", o.err);
    let stems: Vec<&str> = o.out.lines().filter(|l| l.contains("stem: ")).collect();
    let spends: Vec<String> = o
        .out
        .lines()
        .filter(|l| l.contains("--for-spend --epoch EPOCH --slot SLOT --height HEIGHT"))
        .filter_map(|l| l.find("mr member ").map(|i| l[i..].to_owned()))
        .collect();
    let flags = "--seeds - --passphrase-stdin 1 --passphrase-exact";
    for (what, lines) in [
        ("stem", stems),
        ("spend", spends.iter().map(String::as_str).collect()),
    ] {
        let (with, without): (Vec<&str>, Vec<&str>) = lines.iter().partition(|l| l.contains(flags));
        assert_eq!(with.len(), 1, "{what}: {}", o.out);
        assert_eq!(without.len(), 1, "{what}: {}", o.out);
        assert_eq!(with[0].matches("--passphrase-exact").count(), 1, "{what}");
        assert!(
            !without[0].contains("--passphrase-stdin"),
            "{what}: {}",
            o.out
        );
        assert!(
            !without[0].contains("--passphrase-exact"),
            "{what}: {}",
            o.out
        );
    }
    let spend = spends.iter().find(|l| l.contains(flags)).expect("a line");
    let v = run_mr(
        &fill_printed(spend, &["".to_owned(), card_text.clone()], K0E),
        format!("{SEED_A}\n\nTREZOR \n").as_bytes(),
    );
    assert_eq!(v.rc, 0, "{spend}\n{}\n{}", v.out, v.err);
    assert!(!v.err.contains(EDGE_NOTE_WORDS), "{}", v.err);
    // (c) No edge: the flag the run was given is on no printed command.
    let stdin = format!("{SEED_A}\n{SEED_Z}\n\nTREZOR\n");
    let commands = printed_by_the_read_verbs("CARD_NOFP", stdin.as_bytes());
    assert_eq!(commands.len(), 6, "{commands:?}");
    for (verb, cmd) in commands {
        assert!(!cmd.contains("--passphrase-exact"), "{verb}: {cmd}");
    }
}

/// The `create` run that makes the card `name` (the cache keeps only the card).
fn create_run(name: &str) -> Out {
    let (a, stdin) = card_inputs(name);
    run_mr(&a, stdin.as_bytes())
}

/// Errata E196: the closing checklist's step of a seed whose passphrase has
/// an edge adds the flag, and the checklist's `mr verify` command, run with
/// both, opens the card.
#[test]
fn pp_rv_checklist_exact_step() {
    let o = create_run("CARD_NOFP_EDGE");
    assert_eq!(o.rc, 0, "{}", o.err);
    assert!(
        o.out.contains(
            "adds `--passphrase-stdin N` and `--passphrase-exact`, N its position among the seeds that run types"
        ),
        "{}",
        o.out
    );
    let cmd = quoted_commands(&o.out, "mr verify MR1_CARD --network signet --set-id ")
        .into_iter()
        .next()
        .expect("the checklist's command");
    let mut filled = fill_printed(&cmd, &["".to_owned(), card_from(&o.out)], K0E);
    filled.extend(s(&["--passphrase-stdin", "1", "--passphrase-exact"]));
    let v = run_mr(
        &filled,
        format!("{SEED_A}\n{SEED_Z}\n\nTREZOR \n").as_bytes(),
    );
    assert_eq!(v.rc, 0, "{cmd}\n{}\n{}", v.out, v.err);
}
