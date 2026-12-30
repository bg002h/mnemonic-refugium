//! W1 phase 0 (`design/SPEC_mr_sitting.md` §14, `design/PLAN_w1_phase0.md`
//! §3): `mr create --root-record <file>`, the secret-free twin of `--root -`.
//! The rows are `design/TRACE_mr_sitting.md`'s; the journeys, fixture roots
//! and hand-back builders are `root_fixtures`'.

use std::process::Output;

use mr_codec::Network;
use mr_codec::sitting::handback::{self, HandBack};

use crate::m11_common::{code, err, out};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::root_fixtures::{
    self, FX1, Journey, KeyRun, child_seed, handback_of, own_seed, record, write_bytes_file,
};

// ---- the spec's texts (§15) ------------------------------------------------

const ST_RR_12: &str = "root mode from a mr-sitting hand-back: this run reads no root and no seed; every closing-checklist line that types words runs on the offline computer, in a shell with history off";
const ST_RR_09: &str = "export each root child's key with the passphrase that seed was given when it was made, or with none if it was given none";
const ST_RR_13_BODY: &str = "destroy nothing until the closing checklist's `verify` lines pass; then destroy every paper copy of words or of an ms1 string the mr-sitting session showed, and every plate that failed its check and was engraved again (grind or cut through every character); never a plate that passed its check, in the session or later (each root's plate, each seed's own plate, the hot child's plate): each is a root or a seed of this set; ";
const ST_RR_14: &str = "Read the roots of a seed set's first card from the hand-back file `mr-sitting sit` wrote: each root's letters, its grown seeds' indexes and fingerprints, and their seats' records; no root or seed is typed. In place of `--root -`; give `--root-first-card` with it";
const OWN_D: &str = "own-pass-D";
const OWN_B: &str = "own-pass-B";

fn st_rr_10(name: &str, l: char) -> String {
    format!(
        "for {name}'s kit: letter {l}; load it on a new or empty signer, and on no other unless its own seed is backed up, with the passphrase it was given when it was made, or with none if it was given none"
    )
}

/// The procedure pointer the shipped destroy line ends with.
fn destroy_pointer() -> String {
    let whole = mr_codec::error::destroy_line();
    whole
        .strip_prefix(mr_codec::error::DESTROY_LINE_BODY)
        .expect("the destroy line is its body and a pointer")
        .to_owned()
}

fn st_rr_13() -> String {
    format!("{ST_RR_13_BODY}{}", destroy_pointer())
}

/// K41's text for root `n`, and its pointer ("When a day-0 check fails").
fn t8(n: usize, letters: &str) -> String {
    mr_codec::error::t8_line(n, "signet", letters)
}

fn st_rr_07(n: usize) -> String {
    let t8 = t8(n, "B,D");
    let pointer = t8
        .rsplit_once("keep the paper root; ")
        .expect("T8's tail")
        .1;
    format!(
        "root {n}'s plate is not checked yet: the hand-back says verified no. Before any deposit, on the computer that ran the sitting, type the plate as engraved into `mr-sitting verify --plan PLAN --hand-back HAND_BACK --root {n}`, PLAN and HAND_BACK being that sitting's files; it must exit 0. If it does not: deposit nothing, destroy nothing and keep the plate; {pointer}"
    )
}

fn st_rr_01(os: &str) -> String {
    format!("`--root-record` file: cannot read the file: {os}")
}

fn st_rr_05(path: &str, line: usize, what: &str) -> String {
    format!("`--root-record` {path} line {line}: the hand-back does not hold together: {what}")
}

fn st_rr_06(path: &str, j: usize, l: char, r: usize, why: &str) -> String {
    format!(
        "seat @{j} (letter {l}) is root {r}'s child {l} by the hand-back {path}, but the key given for seat @{j} is not the hand-back's: {why}. Give each seat of a root's seed the key of the hand-back's record line for that seat"
    )
}

fn st_rr_19(path: &str, l: char, r: usize) -> String {
    format!(
        "`--root-record` {path}: seed {l} is root {r}'s child: this run makes no hot child of it; give the one the sitting made, from the hand-back's `hot` block, with `--hot-record`, `--hot-key`, `--hot-parent-passphrase` and `--hot-parent-fp`"
    )
}

const ST_RR_11_NO_RECORD_PREFIX: &str = "`mr` never generates a seed: the hand-back ";

fn t24(n: usize) -> String {
    mr_codec::error::t24_label_warning(n)
}

// ---- runs ------------------------------------------------------------------------

const NET: &str = "signet";

fn net() -> Network {
    Network::Signet
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// The `--root -` run of `j`, with `extra` arguments.
fn root_run(j: &Journey, extra: &[String]) -> Output {
    let mut a = j.create_args(NET, true);
    a.extend(extra.iter().cloned());
    run_with_stdin(&a, &j.stdin(&[""]))
}

/// The `--root-record` run of `j` on the hand-back `hb`, with `extra`.
fn rec_run(j: &Journey, hb: &HandBack, extra: &[String]) -> (Output, String) {
    let path = write_bytes_file("handback", &handback::write(hb));
    (rec_run_at(j, &path, extra, ""), path)
}

fn rec_run_at(j: &Journey, path: &str, extra: &[String], stdin: &str) -> Output {
    let mut a = j.create_args(NET, false);
    a.extend(extra.iter().cloned());
    a.extend([
        "--root-record".to_owned(),
        path.to_owned(),
        "--root-first-card".to_owned(),
    ]);
    run_with_stdin(&a, stdin)
}

fn j1_hb(j: &Journey) -> HandBack {
    handback_of(j, net(), "00000001", &[])
}

/// J1 with D's own passphrase: the keys of seat @1 and the hand-back's
/// fingerprints and records are `own-pass-D`'s (J1p, plan §6).
fn j1p() -> (Journey, HandBack) {
    let mut j = root_fixtures::j1();
    let mut run = KeyRun::default();
    run.signer_passphrase.insert(1, OWN_D.to_owned());
    j.keys_for(net(), "", &run);
    let hb = handback_of(&j, net(), "00000001", &[('D', OWN_D)]);
    (j, hb)
}

fn j1_signet() -> Journey {
    let mut j = root_fixtures::j1();
    j.keys_from_children(net(), "");
    j
}

fn j3_signet() -> Journey {
    let mut j = root_fixtures::j3();
    j.keys_from_children(net(), "");
    j
}

fn j3b_signet() -> Journey {
    let mut j = root_fixtures::j3b();
    j.keys_from_children(net(), "");
    j
}

fn j4_signet() -> Journey {
    let mut j = root_fixtures::j4();
    j.keys_from_children(net(), "");
    j
}

fn stdout_of(o: &Output) -> String {
    out(o)
}

#[track_caller]
fn holds(hay: &str, needle: &str) {
    assert!(hay.contains(needle), "missing {needle:?} in:\n{hay}");
}

#[track_caller]
fn lacks(hay: &str, needle: &str) {
    assert!(!hay.contains(needle), "holds {needle:?} in:\n{hay}");
}

#[track_caller]
fn refusal(o: &Output, exit: i32, text: &str) {
    code(o, exit);
    holds(&err(o), &format!("mr: {text}"));
    lacks(&out(o), "card digest:");
}

/// A line's number (1-based) in `text`.
fn line_no(text: &str, whole: &str) -> usize {
    text.lines()
        .position(|l| l == whole)
        .unwrap_or_else(|| panic!("no line {whole:?} in:\n{text}"))
        + 1
}

fn hb_text(hb: &HandBack) -> String {
    String::from_utf8(handback::write(hb)).expect("utf-8")
}

/// Replaces one whole line of a hand-back's text.
fn edit(text: &str, from: &str, to: &str) -> String {
    let want = format!("\n{from}\n");
    assert!(text.contains(&want), "no line {from:?}");
    text.replacen(&want, &format!("\n{to}\n"), 1)
}

fn write_text(prefix: &str, text: &str) -> String {
    write_bytes_file(prefix, text.as_bytes())
}

/// `text` with whitespace runs squeezed to one space.
fn squeeze(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---- §14.6's table, applied to a `--root -` run's stdout ----------------------

/// `line` with `from` replaced by `to` in each of `lines` the test selects,
/// asserting at least one line was changed.
fn fix_lines(
    text: &str,
    must: bool,
    pick: &dyn Fn(&str) -> bool,
    fix: &dyn Fn(&str) -> String,
) -> String {
    let mut n = 0;
    let body: Vec<String> = text
        .lines()
        .map(|l| {
            if pick(l) {
                n += 1;
                fix(l)
            } else {
                l.to_owned()
            }
        })
        .collect();
    assert!(!must || n > 0, "no line of the root run is picked");
    body.join("\n") + "\n"
}

/// `whole` with its span `from` replaced by `to`, asserting `from` occurs.
fn span(whole: &str, from: &str, to: &str) -> String {
    assert!(whole.contains(from), "no span {from:?} in {whole:?}");
    whole.replacen(from, to, 1)
}

/// ST-RR-08: K42's text with its three spans changed.
fn st_rr_08(k42: &str) -> String {
    let a = span(
        k42,
        "not the file given to `create`, which `create` already checked",
        "not the hand-back's records given to `create`",
    );
    let b = span(
        &a,
        "SEEDS_YOU_HOLD every word set `mr child` printed for this card, and every other seed your role lists",
        "SEEDS_YOU_HOLD every seed your role lists",
    );
    let from = "for a word set `mr child` printed";
    let at = b.find(from).expect("the third span's start");
    let endmark = "with other keys";
    let end = at + b[at..].find(endmark).expect("the third span's end") + endmark.len();
    format!(
        "{}for a seed a root made, check that root's plate with `mr-sitting verify`, typing it from the steel, with that sitting's plan and hand-back{}",
        &b[..at],
        &b[end..]
    )
}

/// The root run's stdout of `j` as the record run prints it (§14.6), the
/// roots' `verified` flags `verified`.
fn record_stdout(root_out: &str, j: &Journey, verified: &[bool], must: bool) -> String {
    let set_id = root_out
        .lines()
        .find_map(|l| l.strip_prefix("set id: "))
        .expect("a set id line")
        .to_owned();
    let mut t = root_out.to_owned();
    // K40 -> ST-RR-12.
    t = fix_lines(
        &t,
        true,
        &|l| l == mr_codec::error::ROOT_MODE_FIRST_LINE,
        &|_| ST_RR_12.to_owned(),
    );
    // K41 (T8), each root: not printed (`verified yes`) or ST-RR-07.
    for (k, root) in j.roots.iter().enumerate() {
        let n = k + 1;
        // The letters this root made: its mask letters some seat takes.
        let letters = mr_codec::chain_text::letters_csv(
            &root
                .letters
                .chars()
                .filter(|c| j.seat_map.split(',').any(|l| l == c.to_string()))
                .map(|c| c as u8 - b'A')
                .collect::<Vec<u8>>(),
        );
        let want = t8(n, &letters);
        let kept: Vec<String> = t
            .lines()
            .filter_map(|l| {
                let bare = l.trim_start().trim_start_matches("- ");
                if bare == want {
                    if verified[k] {
                        None
                    } else {
                        Some(l.replacen(&want, &st_rr_07(n), 1))
                    }
                } else {
                    Some(l.to_owned())
                }
            })
            .collect();
        assert!(
            t.lines().any(|l| l.contains(&want)),
            "K41 for root {n} is in the root run"
        );
        t = kept.join("\n") + "\n";
    }
    // K43 (the heir-plate re-run branch): not printed (§14.6).
    for role in &j.roles {
        let Some((name, rest)) = role.split_once('=') else {
            continue;
        };
        if !rest.starts_with("heir:") {
            continue;
        }
        let rerun = mr_codec::error::heir_plate_rerun(name);
        assert!(
            t.lines().any(|l| l.contains(&rerun)),
            "K43 for {name} is in the root run"
        );
        t = t
            .lines()
            .filter(|l| l.trim_start().trim_start_matches("- ") != rerun)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
    }
    // K42 -> ST-RR-08.
    let k42 = mr_codec::error::t20_line("signet", &set_id);
    assert!(t.contains(&k42), "K42 is in the root run");
    t = t.replace(&k42, &st_rr_08(&k42));
    // K44 -> ST-RR-09.
    assert!(t.contains(mr_codec::error::EXPORT_NO_PASSPHRASE));
    t = t.replace(mr_codec::error::EXPORT_NO_PASSPHRASE, ST_RR_09);
    // K46 -> ST-RR-10 (a whole line on its channel).
    t = fix_lines(
        &t,
        must,
        &|l| {
            l.starts_with("for ") && l.contains("'s kit: letter ") && l.ends_with(", no passphrase")
        },
        &|l| {
            let body = l.strip_suffix(", no passphrase").expect("K46");
            let (head, letter) = body.rsplit_once("letter ").expect("K46's letter");
            format!(
                "{head}letter {letter}; load it on a new or empty signer, and on no other unless its own seed is backed up, with the passphrase it was given when it was made, or with none if it was given none"
            )
        },
    );
    // K45 -> ST-RR-13, both places.
    let k45 = mr_codec::error::destroy_line();
    assert!(t.contains(&k45), "K45 is in the root run");
    t = t.replace(&k45, &st_rr_13());
    // K63 -> ST-RR-15.
    t = fix_lines(
        &t,
        must,
        &|l| l.contains("rehearse yearly, on the offline computer: `mr child --check"),
        &|l| {
            span(
                l,
                "at its prompt and its passphrase from memory (none if it has none), must exit 0",
                "at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none), must exit 0",
            )
        },
    );
    // K66 -> ST-RR-16 (either form).
    t = fix_lines(&t, must, &|l| l.contains("your restore line"), &|l| {
        span(
            l,
            "typed at its prompt",
            "typed at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none)",
        )
    });
    // K68 -> ST-RR-17.
    t = fix_lines(
        &t,
        must,
        &|l| l.contains("if the digest differs or `create` refuses a child's words"),
        &|l| {
            span(
                l,
                "these words carry none",
                "give each with the passphrase that seed was given when it was made, in `--passphrase <n>=-`, or with none if it was given none",
            )
        },
    );
    // K67 -> ST-RR-18.
    t = fix_lines(
        &t,
        must,
        &|l| l.contains("child of root ") && l.contains("given in `--seeds`; key:"),
        &|l| {
            let a = span(
                l,
                " given in `--seeds`; ",
                " given in `--seeds` (with `--passphrase <n>=-` if that seed was given its own passphrase); ",
            );
            span(
                &a,
                "(no passphrase)",
                "(with the passphrase that seed was given when it was made, or with none if it was given none)",
            )
        },
    );
    t
}

/// The lines of the root run's stderr the record run does not print: K30's
/// prompts, K51, G10a, the ms1 plate lines (§14.6).
fn record_stderr(root_err: &str) -> String {
    root_err
        .lines()
        .filter(|l| {
            !(l.starts_with("root ")
                && (l.contains(": type its 24 words") || l.contains("'s passphrase")))
                && !l.contains("fingerprint with this passphrase:")
                && !l.contains("engrave this ms1 string")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn same_card(a: &Output, b: &Output) {
    assert_eq!(card_strings(a), card_strings(b), "the two cards' strings");
}

/// One run of `ms_rr_matches_root_run` on journey `j`.
fn matches_root_run(j: &Journey, plan_id: &str) {
    let hb = handback_of(j, net(), plan_id, &[]);
    let root = root_run(j, &[]);
    code(&root, 0);
    let (rec, _) = rec_run(j, &hb, &[]);
    code(&rec, 0);
    let verified = vec![true; j.roots.len()];
    assert_eq!(
        stdout_of(&rec),
        record_stdout(&stdout_of(&root), j, &verified, true),
        "the record run's stdout is the root run's with §14.6's rows applied"
    );
    let e = err(&rec);
    for bad in [
        ": type its 24 words",
        "fingerprint with this passphrase:",
        "engrave this ms1 string",
        "'s passphrase (empty for none",
    ] {
        lacks(&e, bad);
    }
    assert_eq!(
        e.lines().collect::<Vec<_>>().join("\n"),
        record_stderr(&err(&root)),
        "the record run's stderr is the root run's less K30, K51 and the plate lines"
    );
    same_card(&root, &rec);
}

#[test]
fn ms_rr_matches_root_run() {
    let j = j1_signet();
    let j1_file = include_str!("../../mr-codec/tests/fixtures/j1-lf.handback");
    assert_eq!(
        hb_text(&j1_hb(&j)),
        j1_file,
        "the J1 builder and the codec row share one byte source"
    );
    matches_root_run(&j, "00000001");
}

#[test]
fn ms_rr_matches_root_run_seven() {
    matches_root_run(&j3_signet(), "00000003");
}

// ---- the grown passphrase ---------------------------------------------------------

fn root_fp1() -> String {
    use bitcoin::secp256k1::Secp256k1;
    let e = mr_codec::root::read_root(1, FX1.words).expect("FX1");
    mr_codec::root::root_master(&e, "")
        .expect("master")
        .fingerprint(&Secp256k1::new())
        .to_string()
}

fn path_of(i: u8) -> String {
    mr_codec::card::path_text(
        &mr_codec::card::convention_path(i, 0, net()).expect("a convention path"),
    )
}

fn d_fp(own: &str) -> String {
    child_seed(&FX1, 'D', net(), "", own)
        .master_fingerprint()
        .to_string()
}

#[test]
fn ms_rr_grown_passphrase_minted() {
    let (j, hb) = j1p();
    let (o, _) = rec_run(&j, &hb, &[]);
    code(&o, 0);
    let so = stdout_of(&o);
    holds(&so, "root 1 makes seats @0 and @1");
    holds(&so, &st_rr_10("bob", 'D'));
    // ST-RR-15 .. ST-RR-18 in place of K63, K66, K68, K67; the four shipped
    // spans are in no output.
    holds(
        &so,
        "at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none), must exit 0",
    );
    holds(
        &so,
        "typed at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none)",
    );
    holds(
        &so,
        "give each with the passphrase that seed was given when it was made, in `--passphrase <n>=-`, or with none if it was given none",
    );
    holds(
        &so,
        " given in `--seeds` (with `--passphrase <n>=-` if that seed was given its own passphrase); ",
    );
    holds(
        &so,
        "(with the passphrase that seed was given when it was made, or with none if it was given none)",
    );
    let all = format!("{so}{}", err(&o));
    lacks(
        &all,
        "its passphrase from memory (none if it has none), must exit 0",
    );
    lacks(&all, "these words carry none");
    lacks(&all, "(no passphrase)");
    assert!(
        !so.lines()
            .any(|l| l.contains("your restore line") && l.contains("typed at its prompt;")),
        "K66 still holds its shipped span"
    );
    lacks(&all, "engrave this ms1 string");
    lacks(&all, OWN_D);
    // The card declares D's fingerprint with `own-pass-D` for seat @1.
    let card =
        mr_codec::chunked::decode_strings(&card_strings(&o), net()).expect("the card decodes");
    let want = d_fp(OWN_D);
    assert_ne!(want, d_fp(""), "own-pass-D changes D's fingerprint");
    let shown = format!("{:?}", card);
    holds(&shown.to_lowercase(), &want);
    lacks(&shown.to_lowercase(), &d_fp(""));
}

#[test]
fn ms_rr_root_dash_refuses_grown_passphrase() {
    // REG: T20c for seat @1 on 4e927cc7 and after.
    let (j, _) = j1p();
    let o = root_run(&j, &[]);
    code(&o, 2);
    let want = format!(
        "seat @1 (letter D) is root 1's child D, but the key given is not its key at {}. Seat @0 (letter B) matched with this root (fingerprint {}), its passphrase and the network (signet, base index {}), so none of them is the cause: a mistyped passphrase gives these same letters with other keys on every seat.",
        path_of(1),
        root_fp1(),
        mr_codec::root::base(mr_codec::root::coin(net())),
    );
    holds(&err(&o), &format!("mr: {want} nothing is minted"));
    lacks(&out(&o), "card digest:");
}

// ---- the flag ---------------------------------------------------------------------

#[test]
fn ms_rr_flag_conflicts() {
    let j = j1_signet();
    let (_, path) = rec_run(&j, &j1_hb(&j), &[]);
    let card = card_strings(&root_run(&j, &[])).join(" ");
    let mut cases: Vec<(Vec<String>, Vec<&str>)> = Vec::new();
    cases.push((
        s(&["--root", "-"]),
        vec!["--root-record <file>", "--root <->", "cannot be used with"],
    ));
    cases.push((
        vec!["--addendum-to".to_owned(), card.clone()],
        vec![
            "--root-record <file>",
            "--addendum-to <mr1>",
            "cannot be used with",
        ],
    ));
    cases.push((
        vec!["--supersedes".to_owned(), card],
        vec![
            "--root-record <file>",
            "--supersedes <mr1>",
            "cannot be used with",
        ],
    ));
    cases.push((
        vec!["--root-record".to_owned(), path.clone()],
        vec!["--root-record <file>", "cannot be used multiple times"],
    ));
    for (extra, needles) in cases {
        let o = rec_run_at(&j, &path, &extra, "");
        code(&o, 64);
        for n in needles {
            holds(&err(&o), n);
        }
        lacks(&out(&o), "card digest:");
    }
}

#[test]
fn ms_rr_needs_first_card() {
    for (j, roots, plan) in [
        (j1_signet(), 1usize, "00000001"),
        (j3b_signet(), 2, "00000003"),
    ] {
        let path = write_bytes_file(
            "handback",
            &handback::write(&handback_of(&j, net(), plan, &[])),
        );
        let mut a = j.create_args(NET, false);
        a.extend(["--root-record".to_owned(), path]);
        let o = run_with_stdin(&a, "");
        code(&o, 8);
        assert_eq!(
            err(&o).trim_end(),
            format!("mr: {}", mr_codec::chain_text::at23(roots, NET)),
            "AT23 names {roots} root(s)"
        );
    }
}

#[test]
fn ms_rr_group_requirement() {
    let j = j1_signet();
    for flag in ["--root-first-card", "--accept-grown-cosigner"] {
        let mut a = j.create_args(NET, false);
        a.push(flag.to_owned());
        let o = run_with_stdin(&a, "");
        code(&o, 64);
        holds(
            &err(&o),
            "the following required arguments were not provided:\n  <--root <->|--root-record <file>>",
        );
    }
}

#[test]
fn ms_rr_label_set_id() {
    let j = j1_signet();
    let (o, _) = rec_run(&j, &j1_hb(&j), &["--root-label-set-id".to_owned()]);
    code(&o, 0);
    assert_eq!(
        err(&o).matches(&t24(1)).count(),
        1,
        "T24 once:\n{}",
        err(&o)
    );
    // Without a source: Q31's text, exit 2.
    let mut a = j.create_args(NET, false);
    a.push("--root-label-set-id".to_owned());
    let o = run_with_stdin(&a, "");
    code(&o, 64);
    holds(
        &err(&o),
        "`--root-label-set-id` labels a root plate: give it with `--root -`",
    );
    // Its help names both sources (FOLLOWUPS `w1-spec-r1p-m3`), in both forms.
    for flag in ["--help", "-h"] {
        let o = run_with_stdin(&s(&["create", flag]), "");
        code(&o, 0);
        let t = squeeze(&out(&o));
        assert_eq!(
            t.matches("--root-label-set-id Put the card's set id on every root plate's label (only with `--root -` or `--root-record`)").count(),
            1,
            "create {flag}: the `--root-label-set-id` help once, in:\n{}",
            out(&o)
        );
    }
}

#[test]
fn ms_rr_help_text() {
    for flag in ["--help", "-h"] {
        let o = run_with_stdin(&s(&["create", flag]), "");
        code(&o, 0);
        let t = squeeze(&out(&o));
        assert_eq!(
            t.matches(&format!("--root-record <file> {ST_RR_14}"))
                .count(),
            1,
            "create {flag}: ST-RR-14 once, directly under `--root-record <file>`, in:\n{}",
            out(&o)
        );
    }
}

// ---- the file --------------------------------------------------------------------------

fn os_error(path: &str) -> String {
    std::fs::read(path)
        .expect_err("the path does not exist")
        .to_string()
}

#[test]
fn ms_rr_file_refusals() {
    let j = j1_signet();
    let hb = j1_hb(&j);
    // ST-RR-01: a path that does not exist; leg 1: before AT23 (no
    // `--root-first-card`, exit 1 not 2).
    let missing = "/nonexistent-w1p0/hand-back.txt";
    let o = rec_run_at(&j, missing, &[], "");
    assert!(!String::from_utf8_lossy(&o.stderr).contains(missing));
    refusal(&o, 32, &st_rr_01(&os_error(missing)));
    let mut a = j.create_args(NET, false);
    a.extend(["--root-record".to_owned(), missing.to_owned()]);
    let o = run_with_stdin(&a, "");
    refusal(&o, 32, &st_rr_01(&os_error(missing)));
    // ST-RR-02: version 2.
    let v2 = write_text(
        "hb-v2",
        &hb_text(&hb).replacen("refugium-handback 1", "refugium-handback 2", 1),
    );
    let o = rec_run_at(&j, &v2, &[], "");
    refusal(
        &o,
        2,
        "`--root-record` file line 1: version 2 is newer than this release reads (1): use a newer release of mr and mr-sitting",
    );
    // ST-RR-03: network main, every record the same key at main's kind.
    let mut main_hb = hb.clone();
    main_hb.network = "main".into();
    for k in &mut main_hb.keys {
        for r in &mut k.records {
            r.xpub = main_kind_of(&r.xpub);
        }
    }
    let main = write_bytes_file("hb-main", &handback::write(&main_hb));
    let o = rec_run_at(&j, &main, &[], "");
    refusal(
        &o,
        8,
        "`--root-record` file: this hand-back is for network main; this run is on signet",
    );
    // ST-RR-02: `network main` alone: the first record's xpub is signet's (§5).
    let only = edit(&hb_text(&hb), "network signet", "network main");
    let first = only
        .lines()
        .find(|l| l.starts_with("record "))
        .expect("a record")
        .to_owned();
    let n = line_no(&only, &first);
    let p = write_text("hb-main-only", &only);
    let o = rec_run_at(&j, &p, &[], "");
    refusal(
        &o,
        2,
        &format!(
            "`--root-record` file line {n}: {first}: record is @<j>=[<fp>/<path>]<xpub>: a seat number 0 to 255, the block's fingerprint (8 lowercase hex digits), a path with h for hardened steps, and an extended public key of the network (tpub on a test network, xpub on main)"
        ),
    );
    // ST-RR-04: key blocks only.
    let mut keys_only = hb.clone();
    keys_only.roots.clear();
    let p = write_bytes_file("hb-keys", &handback::write(&keys_only));
    let o = rec_run_at(&j, &p, &[], "");
    refusal(
        &o,
        2,
        "`--root-record` file: this hand-back has no root: give its keys with `--keys-file`, without `--root-record` and `--root-first-card`",
    );
    // Leg 2: `network main` and no root block: ST-RR-03, not ST-RR-04.
    let mut main_no_root = keys_only.clone();
    main_no_root.network = "main".into();
    main_no_root.keys.clear();
    let p = write_bytes_file("hb-main-noroot", &handback::write(&main_no_root));
    let o = rec_run_at(&j, &p, &[], "");
    refusal(
        &o,
        8,
        "`--root-record` file: this hand-back is for network main; this run is on signet",
    );
}

#[test]
fn ms_rr_record_holds_together() {
    let j = j1_signet();
    let hb = j1_hb(&j);
    let base = hb_text(&hb);
    let fp_b = "b38db19b";
    let _ = fp_b;
    let d_child = format!("child D 274131 {}", d_fp(""));
    let case = |text: String, line: usize, what: &str| {
        let p = write_text("hb-holds", &text);
        let o = rec_run_at(&j, &p, &[], "");
        refusal(&o, 2, &st_rr_05("file", line, what));
    };
    // (a) a letter with no child line, at the `letters` line.
    case(
        edit(&base, "letters B,D", "letters B,D,F"),
        9,
        "root 1 lists letter F, but has no child F line",
    );
    // (b) a child line whose letter the letters do not list.
    case(
        edit(&base, "letters B,D", "letters B"),
        line_no(&base, &d_child),
        "root 1 has a child D line, but its letters do not list D",
    );
    // (c) `letters none` with no child line (key blocks kept).
    let c = base
        .replacen("letters B,D", "letters none", 1)
        .replace(&format!("{d_child}\n"), "")
        .replace("child B 274147 b38db19b\n", "");
    case(c, 8, "root 1 (letters none) has no child line");
    // (d) key D's block removed.
    let (head, _) = base.split_once("\nkey D\n").expect("key D");
    case(
        head.to_owned(),
        line_no(&base, &d_child),
        "child D of root 1 has no key D block",
    );
    // (e) key D's fingerprint changed.
    let key_d_fp = format!("fingerprint {}", d_fp(""));
    let rec_d_at = format!("record @1=[{}/", d_fp(""));
    let refp = |t: String| t.replacen(&rec_d_at, "record @1=[0badf00d/", 1);
    case(
        refp(edit(&base, &key_d_fp, "fingerprint 0badf00d")),
        line_no(&base, &key_d_fp),
        &format!(
            "key D's fingerprint 0badf00d is not that of root 1's child D, {}",
            d_fp("")
        ),
    );
    // (f) a second child D line.
    case(
        edit(&base, &d_child, &format!("{d_child}\n{d_child}")),
        line_no(&base, &d_child) + 1,
        "letter D has a child line in root 1 and in root 1",
    );
    // The tie: a `child C` line, no key C block: items 2 and 4 both name it.
    let c_line = format!("child C 274140 {}", d_fp("own"));
    case(
        edit(&base, &d_child, &format!("{d_child}\n{c_line}")),
        line_no(&base, &d_child) + 1,
        "root 1 has a child C line, but its letters do not list C",
    );
    // Leg 1: `letters B,D,F` and key D's fingerprint changed: form (a), the
    // earlier line, not form (e).
    case(
        refp(edit(
            &edit(&base, "letters B,D", "letters B,D,F"),
            &key_d_fp,
            "fingerprint 0badf00d",
        )),
        9,
        "root 1 lists letter F, but has no child F line",
    );
}

#[test]
fn ms_rr_reads_only_its_fields() {
    let j = j1_signet();
    let hb = j1_hb(&j);
    let (base, _) = rec_run(&j, &hb, &[]);
    code(&base, 0);
    let mut changed = hb.clone();
    changed.plan_id = "ffffffff".into();
    changed.plan_sha256 = "f".repeat(64);
    changed.made_by_version = "9.9.9".into();
    changed.made_by_commit = "ffffffff".into();
    changed.networked = true;
    changed.keys[0].person = "zed".into();
    changed.keys[1].person = "yan".into();
    changed.keys[1].verified = false;
    let (o, _) = rec_run(&j, &changed, &[]);
    code(&o, 0);
    assert_eq!(stdout_of(&o), stdout_of(&base));
}

// ---- the record check ------------------------------------------------------------------

fn with_key(j: &Journey, seat: usize, key: String) -> Journey {
    let mut j = j.clone();
    let k = j
        .keys
        .iter()
        .position(|k| k.starts_with(&format!("@{seat}=")))
        .expect("the seat's key");
    j.keys[k] = format!("@{seat}={key}");
    j
}

#[test]
fn ms_rr_record_check() {
    let j = j1_signet();
    let hb = j1_hb(&j);
    let wrong_fp = |j: &Journey, seat: usize| {
        let rec = j.keys[seat].split_once('=').expect("a record").1.to_owned();
        let (_, tail) = rec.split_once('/').expect("a record");
        format!("[00000000/{tail}")
    };
    // (a) fingerprint 00000000.
    let ja = with_key(&j, 1, wrong_fp(&j, 1));
    let (o, _) = rec_run(&ja, &hb, &[]);
    refusal(
        &o,
        1,
        &st_rr_06(
            "file",
            1,
            'D',
            1,
            &format!(
                "its fingerprint is 00000000; the hand-back's is {}",
                d_fp("")
            ),
        ),
    );
    // (b) another seed's xpub with D's fingerprint written in.
    let other = own_seed('D', 1, "");
    let rec = record(&other, 1, net());
    let (_, tail) = rec.split_once('/').expect("a record");
    let jb = with_key(&j, 1, format!("[{}/{tail}", d_fp("")));
    let (o, _) = rec_run(&jb, &hb, &[]);
    refusal(
        &o,
        1,
        &st_rr_06(
            "file",
            1,
            'D',
            1,
            "the fingerprints match, but the path or the xpub differs",
        ),
    );
    // (c) no `record @1` line for key D.
    let mut hc = hb.clone();
    hc.keys[1].records.clear();
    let (o, _) = rec_run(&j, &hc, &[]);
    refusal(
        &o,
        1,
        &st_rr_06(
            "file",
            1,
            'D',
            1,
            "key D's block in the hand-back has no record for seat @1",
        ),
    );
    // Leg 1: @0 and @1 both wrong: seat @0 only (letter B).
    let jboth = with_key(&ja, 0, wrong_fp(&j, 0));
    let (o, _) = rec_run(&jboth, &hb, &[]);
    refusal(
        &o,
        1,
        &st_rr_06(
            "file",
            0,
            'B',
            1,
            &format!(
                "its fingerprint is 00000000; the hand-back's is {}",
                child_seed(&FX1, 'B', net(), "", "").master_fingerprint()
            ),
        ),
    );
    lacks(&err(&o), "seat @1 (letter D)");
    // Leg 2: key D's record @1 changed and D's child words in `--seeds`: the
    // letter is a `--seeds` seed's (K59), so no record check, no warning.
    let mut hs = hb.clone();
    let x = own_seed('D', 1, "");
    let r = record(&x, 1, net());
    let (_, xpub) = r.split_once(']').expect("a record");
    hs.keys[1].records[0].xpub = xpub.to_owned();
    let words = child_seed(&FX1, 'D', net(), "", "")
        .words_text()
        .to_string();
    let (o, _) = rec_run(&j, &hs, &["--seeds".to_owned(), words]);
    code(&o, 0);
    lacks(
        &err(&o),
        "seat @1 (letter D) is root 1's child D by the hand-back",
    );
    lacks(&err(&o), "derives no seat's key");
    lacks(&err(&o), "does not match");
    typed_numbering_leg();
}

#[test]
fn ms_rr_has_no_key_tail() {
    let mut j = j1_signet();
    j.keys.retain(|k| !k.starts_with("@1="));
    let hb = j1_hb(&j);
    let (o, _) = rec_run(&j, &hb, &[]);
    let want = format!(
        "@1 has no key: give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {}; `mr` never generates a seed: the hand-back file holds seat @1's key in key D's record lines; give it to `create` with the other records",
        path_of(1)
    );
    refusal(&o, 2, &want);
    lacks(&err(&o), "on the offline computer");
}

#[test]
fn ms_rr_root_not_verified() {
    let j = j1_signet();
    let mut hb = j1_hb(&j);
    hb.roots[0].verified = false;
    let (o, _) = rec_run(&j, &hb, &[]);
    code(&o, 0);
    let so = stdout_of(&o);
    let want = st_rr_07(1);
    assert_eq!(
        so.lines().filter(|l| l.contains(&want)).count(),
        2,
        "ST-RR-07 in the closing checklist and in the kit notes:\n{so}"
    );
    lacks(
        &so,
        "typing the plate's ms1 string at its prompt; it exits 0 only when",
    );
}

// ---- the hot child ------------------------------------------------------------------

/// J4's hot child of FX1's child B: the first index at 24 words whose letter
/// no seat of the card takes (B, D), and its `[fp/path]xpub` records.
struct HotChild {
    index: u32,
    word1: String,
    letter: u8,
    records: Vec<String>,
    parent_fp: String,
}

fn hot_child() -> HotChild {
    use mr_codec::header::ChildLength;
    let parent = child_seed(&FX1, 'B', net(), "", "");
    let (index, child) = (0..64u32)
        .map(|i| {
            (
                i,
                parent.bip85_child(ChildLength::Words24, i).expect("child"),
            )
        })
        .find(|(_, c)| !matches!(c.letter(), 0..=3))
        .expect("a hot child");
    let records = [
        "m/86'/1'/0'",
        "m/84'/1'/0'",
        "m/49'/1'/0'",
        "m/44'/1'/0'",
        "m/270028'/1'/2'",
    ]
    .iter()
    .map(|p| {
        let dp: bitcoin::bip32::DerivationPath = p.parse().expect("path");
        let x = child.xpub_at(&dp, net()).expect("xpub");
        format!(
            "[{}/{}]{x}",
            child.master_fingerprint(),
            p.trim_start_matches("m/")
        )
    })
    .collect();
    HotChild {
        index,
        word1: child.word1().to_owned(),
        letter: child.letter(),
        records,
        parent_fp: parent.master_fingerprint().to_string(),
    }
}

#[test]
fn ms_rr_hot_record_route() {
    let j = j4_signet();
    let h = hot_child();
    let mut hb = j1_hb(&j);
    hb.hot = Some(handback::Hot {
        letter: 'B',
        words: 24,
        index: h.index,
        word1: char::from(b'A' + h.letter).to_string(),
        parent_passphrase: false,
        seat: Some(2),
        keys: h.records.iter().map(|r| r.replace('\'', "h")).collect(),
        verified: Some(true),
    });
    let mut extra = vec![
        "--hot-record".to_owned(),
        format!("B/24/{}={}", h.index, h.word1),
        "--hot-key".to_owned(),
    ];
    extra.extend(h.records.iter().cloned());
    extra.extend(s(&[
        "--hot-parent-passphrase",
        "no",
        "--hot-parent-fp",
        &h.parent_fp,
    ]));
    let path = write_bytes_file("handback", &handback::write(&hb));
    // The hot child's device name, asked on stdin after the roots (none here).
    let o = rec_run_at(&j, &path, &extra, "Alice's phone\n");
    code(&o, 0);
    assert!(
        err(&o)
            .lines()
            .all(|l| !l.contains("engrave this ms1 string")),
        "no `engrave this ms1 string` line:\n{}",
        err(&o)
    );
    // The card's hot seat key is the block's `hot-key` record for @2.
    // An mr1 card is keyless: seat @2 is its declared fingerprint at its
    // path, which must be the `hot-key` record for @2 (the fifth).
    let (origin, _) = h.records[4].split_once(']').expect("a record");
    let (fp, path) = origin
        .trim_start_matches('[')
        .split_once('/')
        .expect("an origin");
    let card =
        mr_codec::chunked::decode_strings(&card_strings(&o), net()).expect("the card decodes");
    let seats = card.card_seats();
    assert_eq!(
        seats.fingerprints[2].map(|f| f.to_string()).as_deref(),
        Some(fp),
        "seat @2's fingerprint is the hot block's hot-key record's"
    );
    let card_path = seats.paths[2]
        .components
        .iter()
        .map(|c| format!("{}{}", c.value, if c.hardened { "h" } else { "" }))
        .collect::<Vec<_>>()
        .join("/");
    assert_eq!(
        card_path,
        path.replace('\'', "h"),
        "seat @2's path is the hot-key record's"
    );
    holds(&stdout_of(&o), "@2");
}

#[test]
fn ms_rr_hot_search_refused() {
    let j = j4_signet();
    let mut hb = j1_hb(&j);
    hb.hot = None;
    let b_words = child_seed(&FX1, 'B', net(), "", "")
        .words_text()
        .to_string();
    let seeds = vec!["--seeds".to_owned(), b_words];
    let (o, _) = rec_run(&j, &hb, &seeds);
    refusal(&o, 2, &st_rr_19("file", 'B', 1));
    // Leg 1: refused after the record check: `--keys` @1 wrong gives
    // ST-RR-06 for seat @1, not ST-RR-19.
    let other = own_seed('D', 1, "");
    let jw = with_key(&j, 1, record(&other, 1, net()));
    let (o, _) = rec_run(&jw, &hb, &seeds);
    code(&o, 1);
    holds(
        &err(&o),
        "mr: seat @1 (letter D) is root 1's child D by the hand-back file",
    );
    lacks(&err(&o), "this run makes no hot child of it");
}

// ---- the re-mint ---------------------------------------------------------------------

/// The 24-word lines of a `mr child` run.
fn words_lines(o: &Output) -> Vec<String> {
    format!("{}{}", out(o), err(o))
        .lines()
        .map(str::trim)
        .filter(|l| {
            l.split(' ').count() == 24 && l.chars().all(|c| c.is_ascii_lowercase() || c == ' ')
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn ms_rr_remint_grown_passphrase() {
    let (j, hb) = j1p();
    let (card, _) = rec_run(&j, &hb, &[]);
    code(&card, 0);
    let digest = out(&card)
        .lines()
        .find_map(|l| l.strip_prefix("card digest: "))
        .expect("a digest line")
        .trim()
        .to_owned();
    // The sheet's `mr child --letters D` (no card), the child stdin.
    let child_stdin = format!("{}\n\n\n\n", FX1.words);
    let child = run_with_stdin(
        &s(&["child", "--network", NET, "--letters", "D"]),
        &child_stdin,
    );
    code(&child, 0);
    let d_words = words_lines(&child);
    assert_eq!(d_words.len(), 1, "D's words once");
    let want_d = child_seed(&FX1, 'D', net(), "", "")
        .words_text()
        .to_string();
    assert_eq!(d_words[0], want_d);
    let b_words = child_seed(&FX1, 'B', net(), "", "")
        .words_text()
        .to_string();
    // `create` with every input the sheet prints: no root source, B's and D's
    // words in `--seeds`, D's own passphrase by `--passphrase 2=`.
    let mut a = j.create_args(NET, false);
    a.extend(["--seeds".to_owned(), b_words, d_words[0].clone()]);
    a.extend(s(&["--passphrase", "2=-"]));
    let remint = run_with_stdin(&a, &format!("{OWN_D}\n{OWN_D}\n"));
    code(&remint, 0);
    assert_eq!(
        card_strings(&remint),
        card_strings(&card),
        "the re-mint's card equals J1p's"
    );
    let mut v = vec!["verify".to_owned()];
    v.extend(card_strings(&card));
    v.extend(s(&["--network", NET, "--digest", &digest]));
    code(&run_with_stdin(&v, ""), 0);
}

// ---- the same checks and refusals as a `--root -` run ---------------------------------

#[test]
fn ms_rr_usage_checks_as_root_run() {
    let j = j1_signet();
    let hb = j1_hb(&j);
    let path = write_bytes_file("handback", &handback::write(&hb));
    let drop_flag = |mut a: Vec<String>, flag: &str| {
        let at = a.iter().position(|x| x == flag).expect("the flag");
        a.drain(at..at + 2);
        a
    };
    type Change = Box<dyn Fn(Vec<String>) -> Vec<String>>;
    let cases: Vec<(&str, Change, i32)> = vec![
        (
            "without --seat-map",
            Box::new(move |a| drop_flag(a, "--seat-map")),
            64,
        ),
        (
            "--no-fingerprints",
            Box::new(|mut a| {
                a.push("--no-fingerprints".into());
                a
            }),
            2,
        ),
        (
            "--passphrase root=x",
            Box::new(|mut a| {
                a.extend(s(&["--passphrase", "root=x"]));
                a
            }),
            8,
        ),
    ];
    for (name, change, exit) in cases {
        let root = run_with_stdin(&change(j.create_args(NET, true)), &j.stdin(&[""]));
        let mut rec_args = change(j.create_args(NET, false));
        rec_args.extend([
            "--root-record".to_owned(),
            path.clone(),
            "--root-first-card".to_owned(),
        ]);
        let rec = run_with_stdin(&rec_args, "");
        code(&root, exit);
        code(&rec, exit);
        assert_eq!(
            err(&rec),
            err(&root),
            "{name}: stderr equals the --root - run's"
        );
        lacks(&out(&rec), "card digest:");
    }
}

/// One scenario of `ms_rr_same_refusals_as_root_run`: a journey and the
/// extra arguments of both runs.
fn scenarios() -> Vec<(&'static str, Journey, Vec<String>)> {
    let mut v: Vec<(&'static str, Journey, Vec<String>)> = Vec::new();
    // T11m: the mask lists a letter no seat takes (J3c's second case).
    let mut t11m = root_fixtures::j3c(root_fixtures::J3c::LetterINoSeat);
    t11m.keys_from_children(net(), "");
    v.push(("T11m", t11m, vec![]));
    // A letter on a co-signer's seat (G5 refuses), and with the override G11
    // is not met.
    let mut g5 = root_fixtures::j2('B');
    g5.keys_from_children(net(), "");
    v.push(("G5", g5.clone(), vec![]));
    v.push((
        "G5 accepted",
        g5,
        vec!["--accept-grown-cosigner".to_owned()],
    ));
    // G11: the override with no co-signer seat made by a root.
    v.push((
        "G11",
        j1_signet(),
        vec!["--accept-grown-cosigner".to_owned()],
    ));
    // A letter no role lists.
    let mut nr = j1_signet();
    nr.roles = vec!["alice=creator:B".to_owned(), "bob=heir:B".to_owned()];
    v.push(("no role lists D", nr, vec![]));
    // G6: a letter on an executor's seat.
    let mut ex = j1_signet();
    ex.roles = vec!["alice=creator:B".to_owned(), "bob=executor:D".to_owned()];
    v.push(("G6", ex, vec![]));
    v
}

#[test]
fn ms_rr_same_refusals_as_root_run() {
    for (name, j, extra) in scenarios() {
        let mut hb = handback_of(&j, net(), "00000001", &[]);
        if name == "T11m" {
            // The plate names I, which no seat takes: a `child I` line and a
            // key I block with no record (the hand-back holds together).
            let fp = child_seed(&root_fixtures::FX8, 'I', net(), "", "")
                .master_fingerprint()
                .to_string();
            let e = mr_codec::root::read_root(1, root_fixtures::FX8.words).expect("FX8");
            let x = mr_codec::root::root_master(&e, "").expect("master");
            let index = mr_codec::bip85::grown(&x, mr_codec::root::coin(net()), b'I' - b'A')
                .expect("walk 2b")
                .index;
            hb.roots[0].children.push(handback::Child {
                letter: 'I',
                index,
                fingerprint: fp.clone(),
            });
            hb.keys.push(handback::Key {
                letter: 'I',
                person: "alice".into(),
                role: "creator".into(),
                fingerprint: fp,
                records: Vec::new(),
                verified: true,
            });
        }
        let root = root_run(&j, &extra);
        let (rec, _) = rec_run(&j, &hb, &extra);
        assert_eq!(
            rec.status.code(),
            root.status.code(),
            "{name}: exit\nroot run stderr:\n{}\nrecord run stderr:\n{}",
            err(&root),
            err(&rec)
        );
        assert_eq!(
            err(&rec).lines().collect::<Vec<_>>().join("\n"),
            record_stderr(&err(&root)),
            "{name}: stderr"
        );
        if root.status.success() {
            let verified = vec![true; j.roots.len()];
            assert_eq!(
                stdout_of(&rec),
                record_stdout(&stdout_of(&root), &j, &verified, false),
                "{name}: stdout"
            );
        } else {
            // A refusal prints the report so far: K40's line is ST-RR-12.
            assert_eq!(
                stdout_of(&rec),
                stdout_of(&root).replacen(mr_codec::error::ROOT_MODE_FIRST_LINE, ST_RR_12, 1),
                "{name}: stdout"
            );
        }
    }
    // Outside the loop: a grown seed's own passphrase seated through
    // `--seeds` (J3c OldCInSeeds's form, D's child words in `--seeds`).
    let (j, hb) = j1p();
    let d_words = child_seed(&FX1, 'D', net(), "", OWN_D)
        .words_text()
        .to_string();
    let seeds = vec!["--seeds".to_owned(), d_words.clone()];
    let mut with_pass = seeds.clone();
    with_pass.extend(s(&["--passphrase", "1=-"]));
    let path = write_bytes_file("handback", &handback::write(&hb));
    let o = rec_run_at(&j, &path, &with_pass, &format!("{OWN_D}\n{OWN_D}\n"));
    code(&o, 0);
    lacks(&err(&o), "derives no seat's key");
    let (o, _) = rec_run(&j, &hb, &seeds);
    code(&o, 1);
    let bare = child_seed(&FX1, 'D', net(), "", "").master_fingerprint();
    let _ = bare;
    holds(
        &err(&o),
        "derives no seat's key: a wrong seed or a wrong passphrase? drop it or fix it",
    );
    lacks(&format!("{}{}", out(&o), err(&o)), OWN_D);
}

// ---- two roots, letters none -----------------------------------------------------------

#[test]
fn ms_rr_two_roots_in_order() {
    let j = j3b_signet();
    let mut hb = handback_of(&j, net(), "00000003", &[]);
    hb.roots[1].verified = false;
    let (o, _) = rec_run(&j, &hb, &["--root-label-set-id".to_owned()]);
    code(&o, 0);
    let e = err(&o);
    let (t1, t2) = (t24(1), t24(2));
    assert_eq!(e.matches(&t1).count(), 1, "T24 for root 1 once");
    assert_eq!(e.matches(&t2).count(), 1, "T24 for root 2 once");
    assert!(e.find(&t1) < e.find(&t2), "root 1's T24 before root 2's");
    let so = stdout_of(&o);
    let want = st_rr_07(2);
    assert_eq!(
        so.lines().filter(|l| l.contains(&want)).count(),
        2,
        "ST-RR-07 for root 2, twice:\n{so}"
    );
    assert!(!so.contains(&st_rr_07(1)), "no ST-RR-07 for root 1");
    lacks(
        &so,
        "typing the plate's ms1 string at its prompt; it exits 0 only when",
    );
}

#[test]
fn ms_rr_letters_none_root() {
    let j = j1_signet();
    let mut hb = j1_hb(&j);
    hb.roots[0].letters.clear();
    let (o, _) = rec_run(&j, &hb, &[]);
    code(&o, 0);
    holds(&stdout_of(&o), "root 1 makes seats @0 and @1");
    lacks(&err(&o), "does not hold together");
    // The record check runs for a `letters none` root's children.
    let mut bad = hb.clone();
    let x = own_seed('D', 1, "");
    let r = record(&x, 1, net());
    let (_, xpub) = r.split_once(']').expect("a record");
    bad.keys[1].records[0].xpub = xpub.to_owned();
    let (o, _) = rec_run(&j, &bad, &[]);
    code(&o, 1);
    holds(
        &err(&o),
        "mr: seat @1 (letter D) is root 1's child D by the hand-back file",
    );
}

#[allow(dead_code)]
fn unused() {
    let _ = ST_RR_11_NO_RECORD_PREFIX;
    let _ = OWN_B;
    let _: Option<&str> = None;
}

fn main_kind_of(x: &str) -> String {
    use std::str::FromStr;
    let mut k = bitcoin::bip32::Xpub::from_str(x).expect("xpub");
    k.network = bitcoin::NetworkKind::Main;
    k.to_string()
}

/// Reviewer leg (I-4): a template typed in another order than it is stored.
/// ST-RR-06 and ST-RR-11 name the stored seat with its typed number beside
/// it, like every other print, and the record check walks the typed order.
fn typed_numbering_leg() {
    let j = j1_signet();
    let (k0, k1) = (j.keys[0].clone(), j.keys[1].clone());
    let mut t = j1_signet();
    t.template = "wsh(or_d(pk(@1),and_v(v:pkh(@0),older(52560))))".to_owned();
    // Stored @0 (B) is typed @1; stored @1 (D) is typed @0.
    t.keys = vec![
        format!("@1={}", k0.strip_prefix("@0=").expect("@0")),
        format!("@0={}", k1.strip_prefix("@1=").expect("@1")),
    ];
    let mut hb = j1_hb(&j);
    hb.keys[0].records[0].seat = 1;
    hb.keys[1].records[0].seat = 0;
    let (o, _) = rec_run(&t, &hb, &[]);
    code(&o, 0);
    // B's key wrong: B is stored @0, typed @1.
    let mut bad = t.keys.clone();
    bad[0] = bad[0].replacen("@1=[b38db19b/", "@1=[00000000/", 1);
    let mut tb = j1_signet();
    tb.template = t.template.clone();
    tb.keys = bad.clone();
    let (o, _) = rec_run(&tb, &hb, &[]);
    refusal(
        &o,
        1,
        "seat @0 (typed @1, letter B) is root 1's child B by the hand-back file, but the key given for seat @0 (typed @1) is not the hand-back's: its fingerprint is 00000000; the hand-back's is b38db19b. Give each seat of a root's seed the key of the hand-back's record line for that seat",
    );
    // Both wrong: typed @0 (D, stored @1) is the first in typed order.
    tb.keys = vec![
        bad[0].clone(),
        t.keys[1].replacen("@0=[fef1645d/", "@0=[00000000/", 1),
    ];
    let (o, _) = rec_run(&tb, &hb, &[]);
    code(&o, 1);
    holds(
        &err(&o),
        "mr: seat @1 (typed @0, letter D) is root 1's child D",
    );
    // D's key missing (typed @0, stored @1): the root tail names stored @1.
    tb.keys = vec![t.keys[0].clone()];
    let (o, _) = rec_run(&tb, &hb, &[]);
    code(&o, 2);
    holds(
        &err(&o),
        "the hand-back file holds seat @1 (typed @0)'s key in key D's record lines",
    );
    // Key D's block has no record for typed @0 (stored @1): ST-RR-06 (c)
    // names the stored seat, and the print layer adds "(typed @0)".
    let mut hn = hb.clone();
    hn.keys[1].records.clear();
    let (o, _) = rec_run(&t, &hn, &[]);
    code(&o, 1);
    holds(
        &err(&o),
        "key D's block in the hand-back has no record for seat @1 (typed @0)",
    );
}

// ---- item U (xr): `create` refuses a key of the other network's kind ------------

/// `record` (`[fp/path]xpub`) re-encoded at main's version: the same key.
fn at_main(record: &str) -> String {
    let (origin, key) = record.split_once(']').expect("record");
    let mut x: bitcoin::bip32::Xpub = key.parse().expect("xpub");
    x.network = bitcoin::NetworkKind::Main;
    format!("{origin}]{x}")
}

#[test]
fn xrkk_root_record_key_other_kind() {
    let want = "mr: seat @1: record 2's xpub is for mainnet, but `--network` is signet: export each key named again with its signer set to a test network (a tpub, at the same path), then rerun";
    let last = |o: &Output| err(o).trim_end().lines().last().unwrap_or("").to_owned();
    let j = j1_signet();
    let hb = j1_hb(&j);
    let (c, _) = rec_run(&j, &hb, &[]);
    code(&c, 0); // control
    let mut bad = j.clone();
    let k = bad
        .keys
        .iter()
        .position(|k| k.starts_with("@1="))
        .expect("@1");
    bad.keys[k] = format!("@1={}", at_main(&bad.keys[k]["@1=".len()..]));
    let (o, _) = rec_run(&bad, &hb, &[]);
    code(&o, 8);
    assert_eq!(last(&o), want);
    // the `--root -` run
    let o = root_run(&bad, &[]);
    code(&o, 8);
    assert_eq!(last(&o), want);
}

/// §14.5 as changed by FIX_sec_root_record_check_excluded_seats: a seat that
/// K33's exclusions leave out is record-checked all the same when the seat to
/// root map gave it to a root, but a `--seeds` seed's letter is not.
#[test]
fn ms_rr_record_check_root_made_excluded() {
    const WHY_B: &str = "the fingerprints match, but the path or the xpub differs";
    const EXECUTOR: [&str; 3] = ["alice=creator:B", "bob=heir:D", "ed=executor:D"];
    // Seat @1's key: another seed's path and xpub with D's fingerprint
    // written in (ms_rr_record_check case (b)'s key).
    let forged = || {
        let rec = record(&own_seed('D', 1, ""), 1, net());
        let (_, tail) = rec.split_once('/').expect("a record");
        format!("[{}/{tail}", d_fp(""))
    };
    let journey = |roles: &[&str]| {
        let mut j = j1_signet();
        j.roles = s(roles);
        j
    };
    // Leg 1: an executor's letter (K59 (a)), the forged key: ST-RR-06 (b).
    let j = journey(&EXECUTOR);
    let hb = j1_hb(&j);
    let (o, _) = rec_run(&with_key(&j, 1, forged()), &hb, &[]);
    refusal(&o, 1, &st_rr_06("file", 1, 'D', 1, WHY_B));
    // Leg 2: a co-signer's letter, G5 overridden: ST-RR-06 (b), before G5's
    // override warning.
    let j = journey(&["alice=creator:B", "bob=cosigner:D"]);
    let hb = j1_hb(&j);
    let (o, _) = rec_run(
        &with_key(&j, 1, forged()),
        &hb,
        &s(&["--accept-grown-cosigner"]),
    );
    refusal(&o, 1, &st_rr_06("file", 1, 'D', 1, WHY_B));
    lacks(&err(&o), "is grown from root 1 (--accept-grown-cosigner)");
    // Leg 3: a letter no role lists: ST-RR-06 (b), not the kit refusal.
    let j = journey(&["alice=creator:B"]);
    let hb = j1_hb(&j);
    let (o, _) = rec_run(&with_key(&j, 1, forged()), &hb, &[]);
    refusal(&o, 1, &st_rr_06("file", 1, 'D', 1, WHY_B));
    lacks(&err(&o), "no kit holds seed D");
    // Leg 4: leg 1's set, J1's own key, key D's block without `record @1`:
    // ST-RR-06 (c).
    let j = journey(&EXECUTOR);
    let mut hc = j1_hb(&j);
    hc.keys[1].records.clear();
    let (o, _) = rec_run(&j, &hc, &[]);
    refusal(
        &o,
        1,
        &st_rr_06(
            "file",
            1,
            'D',
            1,
            "key D's block in the hand-back has no record for seat @1",
        ),
    );
    // Leg 5 (unchanged): leg 1's set with J1's own key, which equals the
    // record: the card is made, seat @1 root-made, G6's warning.
    let hb = j1_hb(&j);
    let (o, _) = rec_run(&j, &hb, &[]);
    code(&o, 0);
    holds(&out(&o), "root 1 makes seats @0 and @1");
    holds(
        &err(&o),
        "warning: executor ed's seat @1 (letter D) is grown from root 1: whoever holds root 1's plate can sign as the executor too",
    );
    // Leg 6 (unchanged): leg 1's set with a key that is no child of root 1
    // (its own fingerprint): not root-made, so not record-checked.
    let own = record(&own_seed('D', 1, ""), 1, net());
    let (o, _) = rec_run(&with_key(&j, 1, own), &hb, &[]);
    code(&o, 0);
    lacks(&err(&o), "is root 1's child D by the hand-back");
    lacks(&out(&o), "root 1 makes seats @0 and @1");
    // Leg 7: J1's roles, a `--seeds` seed at letter D that is not root 1's
    // child D, seat @1 its key with child D's fingerprint written in: the
    // seat is the seed's, not root-made (as the `--root -` run).
    let j = j1_signet();
    let hb = j1_hb(&j);
    let other = own_seed('D', 1, "");
    let words = other.words_text().to_string();
    let (o, _) = rec_run(
        &with_key(&j, 1, forged()),
        &hb,
        &["--seeds".to_owned(), words],
    );
    code(&o, 0);
    lacks(&out(&o), "root 1 makes seats @0 and @1");
    holds(&out(&o), "seat @1 (letter D): ms1 plate D");
}
