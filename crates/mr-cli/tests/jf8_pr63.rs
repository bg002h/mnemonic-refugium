//! Journeys round 8 Part B (phase JF8, errata E58 "Part B: spec PR 63 build
//! …"): the Build impact of spec PR 63, §4 "Journeys round 7: the other spec
//! items", items (2), (3), (4), (6), (9) and (10). Each test is one TRACE
//! row; the function name is the row's name.
//!
//! Every seed is a public test seed (`m11_common`, `m13a_common`); no test
//! prints or snapshots seed words. A hot child's words are derived here only
//! to read its word 1 and its public record.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use m11_common::*;
use m13a_common as c13;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::ChildLength;
use mr_codec::seeds::Seed;

/// The owner-heir template.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// An owner and a 2-of-2 heir path: heir carol holds seeds B and C, two cold
/// seats, and spends nothing today.
const OH2: &str = "wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),after(1260000))))";

/// [`OH2`] typed out of order: typed `@1` is stored seat 0, typed `@0`
/// stored seat 1.
const OH2_TYPED: &str = "wsh(or_d(pk(@1),and_v(v:multi(2,@0,@2),after(1260000))))";

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// stdout and stderr, CRLF-normalised.
fn text(o: &Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// The lines of kit `name`'s block in a `create` print, its head included.
fn kit_block(o: &Output, name: &str) -> Vec<String> {
    let t = out(o).replace("\r\n", "\n");
    let head = format!("kit {name} (");
    let mut v = Vec::new();
    let mut inside = false;
    for l in t.lines() {
        if l.starts_with(&head) {
            inside = true;
        } else if inside && !l.starts_with(' ') {
            break;
        }
        if inside {
            v.push(l.to_owned());
        }
    }
    assert!(!v.is_empty(), "no kit {name}: {t}");
    v
}

/// The bag's text in kit `name`: its label line and its sheet's lines.
fn bag_text(o: &Output, name: &str) -> String {
    kit_block(o, name)
        .into_iter()
        .filter(|l| {
            l.contains("tamper-evident bag") || l.trim_start().starts_with("sheet in the bag:")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Kit `name`'s seat-key lines.
fn seat_key_lines(o: &Output, name: &str) -> Vec<String> {
    kit_block(o, name)
        .iter()
        .map(|l| l.trim().to_owned())
        .filter(|l| l.starts_with("seat key: "))
        .collect()
}

/// A seat-key line's xpub.
fn line_xpub(line: &str) -> String {
    line.split(", xpub ")
        .nth(1)
        .map(|r| r.split(',').next().unwrap_or(r).trim().to_owned())
        .expect("xpub")
}

/// The minted card's set id.
fn created_id(o: &Output) -> String {
    c13::line_starting(o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned()
}

/// The creator's bag step for heir `heir` in kit `creator`.
fn bag_step(o: &Output, creator: &str, heir: &str) -> String {
    let head = format!("heir {heir}'s bag:");
    kit_block(o, creator)
        .into_iter()
        .map(|l| l.trim().to_owned())
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no bag step: {}", text(o)))
}

/// The `--no-fingerprints` 2-of-3 of alice (creator, A), bob (co-signer,
/// B) and carol (heir, C, sealed).
fn nofp_kits() -> c13::Cr {
    c13::Cr::new(c13::MULTI)
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ])
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"])
}

// ---- (2) the `upgrade` clause: PATH quoted, `--privacy-preserving` -----------

#[test]
fn jf8_pr63_2_upgrade_bag_step_quotes_path() {
    // Spec §5c (spec PR 63 (2)): PATH quoted, for its apostrophes.
    let o = m13b_common::Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .fully_keyed()
        .run();
    code(&o, 0);
    // Re-pinned by the JF8 B advice fold (spec PR 64 (9)): each seat's
    // command filled in, PATH still quoted; and by JF8 Part E (spec PR 67
    // (14)): the (0, 0) stub filled in, "STUB as above" gone.
    let stub = crate::jf8_e_pr67::stub_of(&c13::card_strings(&o));
    let bag = bag_step(&o, "alice", "bob");
    assert!(
        bag.contains("or, on an `upgrade` set, the plate of seats @0 and @1, which that set's (0, 0) md1 keys, with `mk encode --xpub tpub"),
        "{bag}"
    );
    assert!(
        bag.contains(&format!(" --origin-path \"m/48'/1'/0'/2'\" --policy-id-stub {stub}` for seat @0 and `mk encode --xpub tpub")),
        "{bag}"
    );
    assert!(
        bag.contains(&format!(" --origin-path \"m/48'/1'/1'/2'\" --policy-id-stub {stub}` for seat @1, filled in from that md1; ")),
        "{bag}"
    );
    assert!(!bag.contains("STUB"), "{bag}");
}

#[test]
fn jf8_pr63_2_upgrade_nofp_md1_prints_privacy_preserving() {
    // Spec §5c (spec PR 63 (2), review r242 M-1): an md1 that declares no
    // fingerprint for its keyed seats gets `--privacy-preserving` in place
    // of `--origin-fingerprint FP`.
    let mut u = m13b_common::Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .fully_keyed()
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ]);
    u.md1_fps = false;
    let o = u.run();
    code(&o, 0);
    // Re-pinned by the JF8 B advice fold (spec PR 64 (9); spec PR
    // 65, 72a9a83a): a card without fingerprints prints
    // `--privacy-preserving` in each seat's filled-in command.
    let bag = bag_step(&o, "alice", "bob");
    let at = bag.find("or, on an `upgrade` set,").expect("clause");
    let clause = &bag[at..bag[at..].find("; a new re-mint sheet").expect("end") + at];
    assert_eq!(
        clause
            .matches(" --privacy-preserving --origin-path ")
            .count(),
        2,
        "{clause}"
    );
    assert!(!clause.contains("--origin-fingerprint"), "{clause}");
}

#[test]
fn jf8_pr63_2_upgrade_mixed_md1_names_each_form() {
    // An md1 that declares a fingerprint for seat @1 and none for seat @0.
    // Re-pinned by JF8 Part E (spec PR 67 (10), ruled "Refuse mixed md1"):
    // `upgrade` refuses it, naming seat @0, before any line is printed; no
    // bag step is printed.
    let mut u = m13b_common::Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .fully_keyed();
    u.fp_over.insert(0, None);
    u.keys_for_keyed.push(0);
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "mr: the md1's Fingerprints TLV declares no fingerprint for seat @0: `upgrade` keeps an md1's fingerprints, so it takes an md1 that declares one for every seat or one without the TLV (it declares one for seat @1): {POINTER}"
        ),
    );
    // Re-pinned by JF8 Part F's A2 fold (review A2 I-1): a plain refusal,
    // no md route.
    lacks(&o, "md encode");
    lacks(&o, "heir bob's bag:");
    assert!(out(&o).trim().is_empty(), "{}", out(&o));
}

// ---- (3) the sheet's records -------------------------------------------------

#[test]
fn jf8_pr63_3_sheet_prints_both_cold_records_and_no_xpub() {
    // Spec §7 kit notes (spec PR 63 (3), journeys r7 J7 N-3): a sealed
    // heir's sheet whose seeds fill two cold seats prints both records,
    // filled in, the xpub as XPUB; no xpub of those seats is in the bag.
    let o = c13::Cr::new(OH2)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "carol=heir:B,C"])
        .run();
    code(&o, 0);
    let lines = seat_key_lines(&o, "carol");
    assert_eq!(lines.len(), 2, "{lines:?}");
    let fp = |l: &str| l.rsplit(", fingerprint ").next().expect("fp").to_owned();
    let bag = bag_text(&o, "carol");
    assert!(
        bag.contains(&format!(
            "; this kit's own seats' keys are its seat-key lines, given in `--keys` as these records: `\"@1=[{}/270028'/1'/1']XPUB\"`, `\"@2=[{}/270028'/1'/2']XPUB\"`, each XPUB the xpub on this kit's seat-key line for that seat, outside this bag)",
            fp(&lines[0]),
            fp(&lines[1])
        )),
        "{bag}"
    );
    assert!(!bag.contains("=[00000000/"), "{bag}");
    assert!(!bag.contains("stands for the fingerprint"), "{bag}");
    for l in &lines {
        let x = line_xpub(l);
        assert!(!bag.contains(&x), "xpub {x} in the bag:\n{bag}");
    }
    assert!(!bag.contains("tpub"), "{bag}");
}

#[test]
fn jf8_pr63_3_nofp_sheet_has_the_00000000_parenthesis() {
    // Spec §7 kit notes: a `--no-fingerprints` card's record carries
    // `00000000`, which the inner parenthesis names.
    let o = nofp_kits().run();
    code(&o, 0);
    let bag = bag_text(&o, "carol");
    assert!(
        bag.contains(
            "given in `--keys` as these records: `\"@2=[00000000/270028'/1'/2']XPUB\"`, each XPUB the xpub on this kit's seat-key line for that seat, outside this bag (`00000000` stands for the fingerprint this card does not carry))"
        ),
        "{bag}"
    );
    assert!(!bag.contains("tpub"), "{bag}");
}

#[test]
fn jf8_pr63_3_sheet_records_bind_by_the_typed_number() {
    // Spec §7 kit notes: <j> the seat's number as the run binds it, typed
    // for `create`.
    let o = c13::Cr::new(OH2_TYPED)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:B", "carol=heir:A,C"])
        .run();
    code(&o, 0);
    let bag = bag_text(&o, "carol");
    assert!(bag.contains("`\"@0=["), "{bag}");
    assert!(bag.contains("/270028'/1'/1']XPUB\"`"), "{bag}");
    assert!(!bag.contains("`\"@1=["), "{bag}");
}

// ---- (4) the bag step's route and `create`'s "has no key" --------------------

/// Spec §5c's bag step in the card's form (spec PR 63 (4)(a)): `fp` the
/// card's FP clause (", FP <fp> for seat @<i> …"), `None` on a card without
/// fingerprints; `stub` the (0, 0) stub. Re-pinned by JF8 Part E (spec PR
/// 67 (14), (15)): the stub filled in, FP filled in per seat, the copied
/// plates after "; or".
fn route(fp: Option<&str>, stub: &str) -> String {
    let (cmd, parts) = match fp {
        Some(f) => (
            format!(
                "`mk encode --xpub XPUB --origin-fingerprint FP --origin-path \"PATH\" --policy-id-stub {stub}`"
            ),
            format!("XPUB and PATH from the `[fingerprint/path]xpub` record each seed's signer exports at its seat's path (the hot seat's from the hot child's record at that path, as `--hot-key` takes it), {f}"),
        ),
        None => (
            format!(
                "`mk encode --xpub XPUB --privacy-preserving --origin-path \"PATH\" --policy-id-stub {stub}`"
            ),
            "XPUB and PATH from the `[fingerprint/path]xpub` record each seed's signer exports at its seat's path (the hot seat's from the hot child's record at that path, as `--hot-key` takes it)".to_owned(),
        ),
    };
    format!(
        "make a new bag (the card from your kit; the mk1 plates of the seats your seeds fill minted again from your seeds at an offline sitting with {cmd}, {parts}; or the plates copied from a helper's or co-signer's kit or an extra plate, never from another heir's sealed bag; a co-signer's seat's plate from that co-signer's own sitting; a new re-mint sheet"
    )
}

#[test]
fn jf8_pr63_4a_bag_step_route_with_fingerprints() {
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"]);
    let o = c.run();
    code(&o, 0);
    let stub = crate::jf8_e_pr67::stub_of(&c13::card_strings(&o));
    let fp = c.owners[0].seed().expect("seed").master_fingerprint();
    let bag = bag_step(&o, "alice", "carol");
    assert!(
        bag.contains(&route(Some(&format!("FP {fp} for seat @0")), &stub)),
        "{bag}"
    );
    assert!(!bag.contains("derived there"), "{bag}");
    assert!(!bag.contains("STUB"), "{bag}");
}

#[test]
fn jf8_pr63_4a_bag_step_route_without_fingerprints() {
    let o = nofp_kits().run();
    code(&o, 0);
    let stub = crate::jf8_e_pr67::stub_of(&c13::card_strings(&o));
    let bag = bag_step(&o, "alice", "carol");
    assert!(bag.contains(&route(None, &stub)), "{bag}");
    assert!(!bag.contains("--origin-fingerprint"), "{bag}");
}

#[test]
fn jf8_pr63_4b_create_missing_key_asks_for_plate_or_record() {
    // Spec §7 `create` (spec PR 63 (4)(b)): KEY its mk1 plate or record.
    let mut c = c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"]);
    c.no_key.push(1);
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "@1 has no key: give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at m/270028'/1'/1'; `mr` never generates a seed",
    );
    lacks(&o, "the xpub at");
}

// ---- (6) the scan refusal ----------------------------------------------------

/// `current` on `fx` at `tip` (testnet).
fn current_at(fx: &Fx, tip: (i64, i64), rest: &[&str]) -> Output {
    let mut a = args("current", &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        "testnet".to_owned(),
        "--height".to_owned(),
        tip.0.to_string(),
        "--time".to_owned(),
        tip.1.to_string(),
    ]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// A testnet tip at `height`, its time 10 minutes a block after [`TIP`].
fn tip_at(height: i64) -> (i64, i64) {
    (height, TIP.1 + (height - TIP.0) * 600)
}

/// [`OH`] with slot 1's `after()` shifted `k` epochs earlier.
fn shifted(k: u32) -> Fx {
    Fx::new(OH).rows(&[&format!("keep shift:-{k}")])
}

#[test]
fn jf8_pr63_6_current_min_lead_above_the_scan_names_the_flag() {
    // J5 N1 (spec PR 63 (6)): `--min-lead` above the scan on a slot valid
    // past e_hi: years, the lead in force rounded up and e_hi's down, and
    // the tail.
    let o = current_at(
        &Fx::new(OH),
        TIP,
        &["--lead", "30", "--min-lead", "4000", "--slot", "0"],
    );
    code(&o, 8);
    has(
        &o,
        "mr: within the heir's scan this slot gives no lead of `--min-lead` 11.0y (the longest is 10.7y): move to a new set, or give the `--min-lead` you meant",
    );
    lacks(&o, "this slot ends within the heir's scan");
}

#[test]
fn jf8_pr63_6_address_repeats_the_scan_refusal() {
    let fx = Fx::new(OH);
    let mut a = args(
        "address",
        &fx.strings(),
        &[
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--network",
            "testnet",
            "--epoch",
            "2",
            "--slot",
            "0",
            "--index",
            "0",
            "--min-lead",
            "4000",
        ],
    );
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 8);
    has(
        &o,
        // Re-pinned by JF8 Part E (spec PR 67 (11), ST-B9).
        "`mr current` offers no epoch of slot 0: within the heir's scan this slot gives no lead of `--min-lead` 4000d (the longest is 3924d): move to a new set, or give the `--min-lead` you meant",
    );
}

#[test]
fn jf8_pr63_6_default_min_lead_in_days_without_the_tail() {
    // A row moved earlier, at the default `--min-lead`: days, "(the
    // default)", no tail inviting a lower guardrail.
    let o = current_at(
        &shifted(12),
        tip_at(1_256_000),
        &["--lead", "1d", "--slot", "1"],
    );
    code(&o, 8);
    has(
        &o,
        "mr: within the heir's scan this slot gives no lead of `--min-lead` 30d (the default) (the longest is 25d): move to a new set\n",
    );
    lacks(&o, "the `--min-lead` you meant");
}

#[test]
fn jf8_pr63_6_lead_at_or_before_the_tip_reads_none() {
    let o = current_at(
        &shifted(13),
        tip_at(1_256_000),
        &["--lead", "1d", "--slot", "1"],
    );
    code(&o, 8);
    has(
        &o,
        "within the heir's scan this slot gives no lead of `--min-lead` 30d (the default) (the longest is none): move to a new set",
    );
}

#[test]
fn jf8_pr63_6_hours_under_the_default_read_in_hours() {
    // Re-pinned and renamed by JF8 Part E (spec PR 67 (12), ST-B10; was
    // `…_read_less_than_one_day`): an <N> that rounds down to 0 days is
    // printed in hours, which can be given back.
    let o = current_at(
        &shifted(12),
        tip_at(1_259_950),
        &["--lead", "1d", "--slot", "1"],
    );
    code(&o, 8);
    let t = all(&o);
    let head = "within the heir's scan this slot gives no lead of `--min-lead` 30d (the default) (the longest is ";
    let at = t.find(head).unwrap_or_else(|| panic!("{t}")) + head.len();
    let n = &t[at..at + t[at..].find(')').expect(")")];
    assert!(
        n.ends_with('h') && n[..n.len() - 1].parse::<u32>().is_ok_and(|h| h > 0),
        "{t}"
    );
    assert!(
        t[at..].starts_with(&format!("{n}): move to a new set")),
        "{t}"
    );
    lacks(&o, "less than 1 day");
    let back = current_at(
        &shifted(12),
        tip_at(1_259_950),
        &["--lead", "1h", "--slot", "1", "--min-lead", n],
    );
    assert_eq!(back.status.code(), Some(0), "{}", all(&back));
}

// ---- (9)(a) the wrong-network lines --------------------------------------------

pub const RERUN_TEST: &str =
    "rerun with `--network signet`, `--network testnet` or `--network regtest`";

/// A run of `verb` with no `--network` (mainnet): seat @0's plate minted on
/// testnet, seat @1 by its seed.
pub fn slip(verb: &str, extra: &[&str]) -> Output {
    let fx = Fx::new(OH);
    let seeds = m12_common::seeds(&fx, &[1]);
    let mut a = args(
        verb,
        &fx.strings(),
        &["--seeds", &seeds, "--keys", &fx.plate(0)],
    );
    if verb != "verify" {
        a.extend(tip_args());
    }
    a.extend(extra.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

#[test]
fn jf8_pr63_9a_export_reruns_once_on_stderr_and_keeps_the_tail_on_stdout() {
    // J3 §5 (spec PR 63 (9)(a)): three lines on stderr gave one rerun; the
    // stdout line, read alone, keeps its tail. The run is given a tip, so
    // `export` names it in its rerun (mr-batch-3 item (7), B3-MD1 (c)): the
    // shared `RERUN_TEST` gains the tip clause here (`jf8_e_pr67.rs` reads
    // the bare one).
    let rerun = format!("{RERUN_TEST} and that network's tip in `--height` and `--time`");
    let o = slip("export", &[]);
    let e = err(&o);
    assert_eq!(e.matches(&rerun).count(), 1, "{e}");
    assert!(
        e.contains(&format!(
            "warning: these plates are for a test network; {rerun}"
        )),
        "{e}"
    );
    assert!(
        e.contains("warning: plate 1 at m/270028'/1'/0' is this seat's path on a test network\n"),
        "{e}"
    );
    // The set-aside line is folded into the seat's note.
    assert!(
        !e.contains("no seat of this card with `--network main`"),
        "{e}"
    );
    let so = out(&o);
    assert!(
        so.lines().any(|l| l.starts_with("card 1: seat @0")
            && l.ends_with(&format!(
                "plate 1 at m/270028'/1'/0' is this seat's path on a test network: {rerun}"
            ))),
        "{so}"
    );
}

#[test]
fn jf8_pr63_9a_verify_reruns_once() {
    let o = slip("verify", &[]);
    code(&o, 2);
    let t = text(&o);
    assert_eq!(t.matches(RERUN_TEST).count(), 1, "{t}");
    has(
        &o,
        "mr: seat @0, letter A: no seed and no plate given; plate 1 at m/270028'/1'/0' is this seat's path on a test network\n",
    );
    // The set-aside line, on stdout before, is folded.
    lacks(&o, "plate at m/270028'/1'/0': no seat of this card");
}

#[test]
fn jf8_pr63_9a_member_refusal_drops_its_tail() {
    // Re-pinned and renamed by JF8 Part E (spec PR 67 (4), ST-B2; was
    // `…_keeps_its_tail`): `member` prints the rerun line too, so its
    // refusal drops the tail, as `export`'s and `verify`'s do; the set-aside
    // line is folded as anywhere.
    let o = slip("member", &["--epoch", "1", "--slot", "0", "--for-spend"]);
    code(&o, 2);
    has(
        &o,
        "mr: seat @0, letter A: no seed and no plate of this set given (plate 1 at m/270028'/1'/0' is this seat's path on a test network): give seat @0's seed with `--seeds` or its mk1 plate with `--keys`;",
    );
    assert_eq!(err(&o).matches(RERUN_TEST).count(), 1, "{}", err(&o));
    lacks(&o, "plate at m/270028'/1'/0': no seat of this card");
}

// ---- (9)(b) the member recipe's seeds ------------------------------------------

#[test]
fn jf8_pr63_9b_recipe_names_the_seeds_as_export_does() {
    let fx = Fx::new(OH);
    let sd = m12_common::seeds(&fx, &[0, 1]);
    let strings = fx.strings().join(" ");
    let tip = tip_args().join(" ");
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--height",
            &TIP.0.to_string(),
            "--time",
            &TIP.1.to_string(),
            "--seeds",
            &sd,
        ],
    ));
    code(&o, 0);
    has(
        &o,
        &format!(
            "mr member {strings} --network testnet --epoch 0 --slot 0 --for-spend --as descriptor {tip} --seeds - > import.json"
        ),
    );
    has(
        &o,
        &format!(
            "(4) sign on the signers that registered the member's policy: run `mr member {strings} --network testnet --epoch 0 --slot 0 --for-spend --as policy {tip} --seeds -` (at its seeds prompt, GIVEN_SEED_1,GIVEN_SEED_2)"
        ),
    );
    lacks(&o, "\"SEED_1");
}

// ---- (10) the hot texts --------------------------------------------------------

/// Seed A (m13a tag).
fn seed_a() -> Seed {
    SeedSpec::tag(0, m13a_common::TAG).seed().expect("seed")
}

/// Child 24/`i` (or 12/`i`) of seed A.
fn child_a(len: ChildLength, i: u32) -> Seed {
    seed_a().bip85_child(len, i).expect("child")
}

/// The record value `A/<len>/<i>=<word 1>`.
fn value_a(len: ChildLength, i: u32) -> String {
    let w = child_a(len, i)
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    format!("A/{}/{i}={w}", len.words())
}

/// `c` plus a record run for `value` with `child`'s records at the four
/// accounts and at typed `@hot`'s path, `--hot-parent-passphrase no`.
fn rec(c: c13::Cr, value: &str, child: &Seed, hot: Option<u32>) -> c13::Cr {
    let coin = c.network.coin_type();
    let mut paths: Vec<String> = [86, 84, 49, 44]
        .iter()
        .map(|p| format!("m/{p}'/{coin}'/0'"))
        .collect();
    if let Some(j) = hot {
        paths.push(c.path(j));
    }
    let mut a = vec![
        "--hot-record".to_owned(),
        value.to_owned(),
        "--hot-key".to_owned(),
    ];
    for p in &paths {
        a.push(c13::record_of(child, p, c.network));
    }
    a.extend(["--hot-parent-passphrase".to_owned(), "no".to_owned()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    c.with(&refs)
}

/// The owner-heir preset, hot `@0`, child of seed A, seeds of `js`.
fn oh_hot(js: &[u32]) -> c13::Cr {
    c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(js)
        .with(&["--hot", "@0", "--hot-child", "A:24"])
}

/// [`oh_hot`] at round 1 (off a round-0 card's paths).
fn round_1(mut c: c13::Cr) -> c13::Cr {
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// The first card: [`oh_hot`] with `--first-hot-child A` (child A/24/0).
fn first_card() -> Output {
    let o = oh_hot(&[0, 1])
        .with(&["--first-hot-child", "A"])
        .run_in(DEV);
    c13::ok(&o);
    o
}

/// The `--hot-on` note for child 24/0 of seed A and set `id`.
fn hot_on_note(id: &str) -> String {
    format!(
        "child 24/0 of seed A is already on a device: load nothing; add set {id} to each device line in your kit notes that lists child 24/0 of seed A"
    )
}

/// Asserts a `--hot-on` run's device texts: no name asked, no device line,
/// no merge print, no load line, no words, and the note on screen and in
/// the creator's kit notes.
#[track_caller]
fn hot_on_texts(o: &Output, note: &str) {
    c13::ok(o);
    let t = text(o);
    assert!(!t.contains("name of the device"), "{t}");
    assert!(!t.contains("device Alice's phone"), "{t}");
    assert!(
        !t.lines().any(|l| l.trim_start().starts_with("device ")),
        "{t}"
    );
    assert!(!t.contains("load child"), "{t}");
    assert!(!t.contains("is already on the device of set"), "{t}");
    assert!(!t.contains("for the hot device:"), "{t}");
    let alice = kit_block(o, "alice").join("\n");
    assert!(alice.contains(note), "{alice}");
    let screen = out(o)
        .lines()
        .filter(|l| !l.starts_with(' ') && l.contains(note))
        .count();
    assert_eq!(screen, 1, "{t}");
}

#[test]
fn jf8_pr63_10a_compromised_card_without_a_child_entry() {
    // J6 §4 (spec PR 63 (10)(a)): a cold card given `--compromised` gets
    // "set <id> is compromised" alone.
    let x = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
        .run();
    c13::ok(&x);
    let xid = created_id(&x);
    let mut c = round_1(oh_hot(&[0, 1]).with(&["--first-hot-child", "A", "--compromised", &xid]));
    c.sibling = vec!["--sibling".into(), c13::card_strings(&x).join(" ")];
    let o = c.run_in(DEV);
    c13::ok(&o);
    let alice = kit_block(&o, "alice");
    assert!(
        alice
            .iter()
            .any(|l| l.trim() == format!("set {xid} is compromised")),
        "{alice:?}"
    );
    lacks(&o, &format!("never pass `--hot-on {xid}`"));
}

#[test]
fn jf8_pr63_10b_hot_on_with_a_hot_seat_asks_no_name() {
    // J6 §4 (spec PR 63 (10)(b)): with `--hot-on` the child is already on
    // a device; no stdin answer is needed.
    let s = first_card();
    let id = created_id(&s);
    let mut c = round_1(oh_hot(&[0, 1]).with(&["--hot-on", &id]));
    c.sibling = vec!["--sibling".into(), c13::card_strings(&s).join(" ")];
    let o = c.run_in("");
    let new = created_id(&o);
    hot_on_texts(&o, &hot_on_note(&new));
    // The other lines beside the words stay.
    has(
        &o,
        "hot child: child 24/0 of seed A, path m/83696968'/39'/0'/24'/0'",
    );
    has(&o, "use child 24/0 of seed A for nothing else");
    has(&o, &format!("set {new} shares child 24/0 with set {id}"));
}

/// The sharing form's run (no `--hot`): seats D (typed @0, creator) and B
/// (@1, heir) at round 1, seed A listed by the creator but seated nowhere.
fn sharing() -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,D", "bob=heir:B"]);
    c.owners[0] = SeedSpec::tag(3, m13a_common::TAG);
    round_1(c)
}

#[test]
fn jf8_pr63_10b_hot_on_sharing_form_asks_no_name() {
    let s = first_card();
    let id = created_id(&s);
    let specs = [SeedSpec::tag(0, m13a_common::TAG)];
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    let o = sharing()
        .with(&[
            "--seeds",
            &seeds_arg(&refs),
            "--hot-child",
            "A:24",
            "--hot-on",
            &id,
            "--sibling",
            &c13::card_strings(&s).join(" "),
        ])
        .run_in("");
    let new = created_id(&o);
    hot_on_texts(&o, &hot_on_note(&new));
}

#[test]
fn jf8_pr63_10b_hot_on_record_run_keeps_not_checked_and_shares_lines() {
    // Spec §5c: a record run's "not checked against seed <L>" line and the
    // "shares child" line stay on screen under `--hot-on`.
    let s = first_card();
    let id = created_id(&s);
    let o = rec(
        sharing().with(&[
            "--hot-child",
            "A:24",
            "--hot-on",
            &id,
            "--sibling",
            &c13::card_strings(&s).join(" "),
        ]),
        &value_a(ChildLength::Words24, 0),
        &child_a(ChildLength::Words24, 0),
        None,
    )
    .run_in("");
    let new = created_id(&o);
    hot_on_texts(&o, &hot_on_note(&new));
    has(
        &o,
        "hot child 24/0 of seed A taken from its public record, not checked against seed A: run the closing checklist's parentage check before the first deposit",
    );
    has(&o, &format!("set {new} shares child 24/0 with set {id}"));
}

#[test]
fn jf8_pr63_10b_hot_on_record_run_note_lists_its_tried_children() {
    let s = first_card();
    let id = created_id(&s);
    let o = rec(
        sharing().with(&[
            "--hot-child",
            "A:24",
            "--hot-on",
            &id,
            "--sibling",
            &c13::card_strings(&s).join(" "),
            "--hot-record",
            &value_a(ChildLength::Words12, 0),
        ]),
        &value_a(ChildLength::Words24, 0),
        &child_a(ChildLength::Words24, 0),
        None,
    )
    .run_in("");
    let new = created_id(&o);
    hot_on_texts(
        &o,
        &format!(
            "{}, and add `; tried, not used: A/12/0` to it",
            hot_on_note(&new)
        ),
    );
}

#[test]
fn jf8_pr63_10c_record_run_says_where_the_letter_comes_from() {
    // J6 §4 (spec PR 63 (10)(c)): a record run without `--hot-on` says the
    // hot seat's letter comes from the typed word alone.
    let child = child_a(ChildLength::Words24, 0);
    let o = rec(
        oh_hot(&[1]).with(&["--first-hot-child", "A"]),
        &value_a(ChildLength::Words24, 0),
        &child,
        Some(0),
    )
    .run_in(DEV);
    c13::ok(&o);
    let k = char::from(b'A' + child.letter());
    has(
        &o,
        &format!(
            "hot child 24/0's letter {k} comes from the word given in `--hot-record` alone, which no online check can confirm: the closing sitting's `mr verify --hot-record` with seed A checks it"
        ),
    );
}

#[test]
fn jf8_pr63_10c_hot_on_record_run_has_no_letter_line() {
    // With `--hot-on` the named card's entry checks the letter online.
    let s = first_card();
    let id = created_id(&s);
    let o = rec(
        sharing().with(&[
            "--hot-child",
            "A:24",
            "--hot-on",
            &id,
            "--sibling",
            &c13::card_strings(&s).join(" "),
        ]),
        &value_a(ChildLength::Words24, 0),
        &child_a(ChildLength::Words24, 0),
        None,
    )
    .run_in("");
    c13::ok(&o);
    lacks(&o, "comes from the word given in `--hot-record` alone");
    has(&o, "not checked against seed A");
}
