//! The M13b whole-diff review r7 fold (`agent-reports/whole-diff-mr-M13b-r7.md`):
//!
//! - I-1 (r7): a given `mr1` card's Pubkeys TLV key is its seat's
//!   identified key, as a `--sibling-keys` key identified with the seat
//!   is, in every per-seat reader: the hot/cold guardrail (both orders),
//!   parent confirmation and `--hot-on`, the letter warnings, and the
//!   cross-card-impossible print.
//! - m-2 (r7): the letter-reuse warning reads this card's `00000000`
//!   record as no fingerprint (E29's record rule governs what a card
//!   declares; reading it as none here is the build's reading, for the
//!   spec thread).
//! - The `create` forms are M13a rows added by this fold.
//!
//! Every seed is a public test seed (see `m13b_common`); the hot child's
//! words go to stderr's seed-print channel only, and no test prints or
//! snapshots any words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{Cr, line_starting, ok};
use m13b_common::*;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// `flag <card> --sibling-keys <keys…>`.
fn given(flag: &str, card: &[String], keys: &[String]) -> Vec<String> {
    let mut v = vec![flag.to_owned(), card.join(" ")];
    if !keys.is_empty() {
        v.push("--sibling-keys".into());
        v.extend(keys.iter().cloned());
    }
    v
}

/// Runs `create` `c` with `sibling` in place of its sibling answer.
fn create_with(c: &Cr, sibling: Vec<String>, stdin: &str) -> std::process::Output {
    let mut run = c.clone();
    run.sibling = sibling;
    run.run_in(stdin)
}

/// Refused (exit 2, errata E105), nothing issued nor listed.
#[track_caller]
fn refused(o: &std::process::Output) {
    code(o, 2);
    lacks(o, "card:");
    lacks(o, "bundle list");
}

/// The minted card's strings and set id.
#[track_caller]
fn mint(u: &Up) -> (Vec<String>, String) {
    let o = u.run_in(DEV);
    ok(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    (card_of(&o), id)
}

/// `record` with its origin fingerprint written `fp`.
fn with_fp(record: &str, fp: &str) -> String {
    let end = record.find('/').unwrap();
    format!("[{fp}{}", &record[end..])
}

/// The owner-heir preset with `--hot @0 --hot-child A:24` (seed A fills
/// no seat), every seat at round 1: with `--first-hot-child A` its hot
/// child is child 24/0 of seed A (`m13a_common::TAG`), letter C.
fn oh_hot() -> Cr {
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// An `mr1` card without fingerprints whose Pubkeys TLV keys every seat, a
/// 2-of-3 with every seat at `at`, minted by `upgrade`: its seats hold
/// `owners` (some order of them that mints), their letters typed.
fn keyed_no_fps(owners: &[SeedSpec; 3], at: Paths) -> Up {
    let perms = [
        [0usize, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for p in perms {
        let mut u = Up::new(MULTI);
        u.paths = at.clone();
        u.md1_fps = false;
        u.owners = p.iter().map(|&k| owners[k].clone()).collect();
        let u = u.fully_keyed().with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ]);
        if u.run().status.code() == Some(0) {
            return u;
        }
    }
    panic!("no order of the owners mints");
}

// ------------------------------------------------------------------- I-1

#[test]
fn m13a_create_hot_child_on_tlv_keyed_seat_refused() {
    // Review r7 I-1, the probe: a given `mr1` card without fingerprints
    // whose Pubkeys TLV keys every seat, a 2-of-3 on `m/48'/1'/0'/2'`, one
    // of whose cold seats holds child 24/0 of seed A, the hot child
    // `create` takes. With no `--sibling-keys`, given as `--sibling` or as
    // `--bundle-card`: the card's own key for that seat decides it, and
    // the run is refused on that seat, not issued with the letter-only
    // print.
    let u = keyed_no_fps(
        &[
            SeedSpec::tag(0, "other"),
            SeedSpec::tag(1, "other"),
            SeedSpec::child(0, m13a_common::TAG, 24, 0),
        ],
        Paths::Shared,
    );
    let (card, id) = mint(&u);
    let seat = (0..3u8)
        .find(|&i| u.owners[usize::from(i)].seed().unwrap().letter() == 2)
        .expect("the child's seat");
    let c = oh_hot().with(&["--first-hot-child", "A"]);
    for flag in ["--sibling", "--bundle-card"] {
        let o = create_with(&c, given(flag, &card, &[]), DEV);
        refused(&o);
        has(
            &o,
            &format!(
                "hot child 24/0 of seed A fills set {id}'s seat @{seat}: a BIP-85 child may fill only the hot seat; let the search take another child"
            ),
        );
        lacks(&o, "warning: the hot child's letter C fills set");
    }
}

#[test]
fn m13b_fold_r7_hot_child_on_tlv_keyed_seat_refused() {
    // Review r7 I-1, the `upgrade` form: the owner-heir md1 whose seat @0
    // is the hot child of seed A, and a given `mr1` card without
    // fingerprints whose Pubkeys TLV keys every seat, on another shared
    // path, one of whose cold seats holds that child; no `--sibling-keys`:
    // refused.
    let u = Up::new(OH)
        .hot(0, SeedSpec::tag(0, m13b_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    let i = u.hot.as_ref().unwrap().index;
    let s = keyed_no_fps(
        &[
            SeedSpec::tag(3, "other"),
            SeedSpec::tag(4, "other"),
            SeedSpec::child(0, m13b_common::TAG, 24, i),
        ],
        Paths::SharedAt("m/48'/1'/5'/2'".parse().unwrap()),
    );
    let (card, id) = mint(&s);
    let child_letter = u.seed(0).letter();
    let seat = (0..3u8)
        .find(|&k| s.seed(k).letter() == child_letter)
        .expect("the child's seat");
    for flag in ["--sibling", "--bundle-card"] {
        let mut run = u.clone();
        run.sibling = given(flag, &card, &[]);
        let o = run.run_in(DEV);
        refused(&o);
        has(
            &o,
            &format!(
                "hot child 24/{i} of seed A fills set {id}'s seat @{seat}: a BIP-85 child may fill only the hot seat"
            ),
        );
    }
}

/// A 2-of-2 with a hot branch.
const HOT_BRANCH: &str = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))";

/// A [`HOT_BRANCH`] `mr1` card on `m/48'/1'/0'/2'` without fingerprints,
/// every seat keyed by its Pubkeys TLV, whose hot seat @2 holds a child of
/// seed A (`m13a_common::TAG`) and whose cold seats hold seeds B and C, in
/// the order that the heir's canonical-order seating rule accepts.
fn keyed_hot_sibling() -> Up {
    let hot = 2u8;
    for n in 0..8 {
        for swap in [false, true] {
            let mut u = Up::new(HOT_BRANCH);
            let cold: Vec<usize> = (0..3).filter(|&k| k != usize::from(hot)).collect();
            let (b, c) = if swap {
                (cold[1], cold[0])
            } else {
                (cold[0], cold[1])
            };
            u.owners[b] = SeedSpec::tag(1, &format!("m13b-r7-b{n}"));
            u.owners[c] = SeedSpec::tag(2, &format!("m13b-r7-c{n}"));
            let mut u = u
                .hot(hot, SeedSpec::tag(0, m13a_common::TAG))
                .roles(&["alice=creator:A,B,C"])
                .fully_keyed()
                .with(&[
                    "--no-fingerprints",
                    "--accept-typed-letter",
                    &format!("@{b}"),
                    "--accept-typed-letter",
                    &format!("@{c}"),
                ]);
            u.paths = Paths::Shared;
            u.md1_fps = false;
            if u.run_in(DEV).status.code() == Some(0) {
                return u;
            }
        }
    }
    panic!("no seat order mints");
}

#[test]
fn m13a_create_confirmed_tlv_keyed_hot_seat() {
    // Review r7 I-1 (`confirm`, `--hot-on`): a given card without
    // fingerprints whose Pubkeys TLV keys its hot seat confirms its hot
    // parent: no own-card question and no "unconfirmed" print, and it
    // counts as seed A's history (no `--first-hot-child`); `--hot-on` of
    // it is honoured, its child shared.
    let u = keyed_hot_sibling();
    let (card, id) = mint(&u);
    let o = create_with(&oh_hot(), given("--sibling", &card, &[]), DEV);
    ok(&o);
    lacks(&o, "your own card");
    lacks(&o, "is unconfirmed as this seed");
    let o = create_with(
        &oh_hot().with(&["--hot-on", &id]),
        given("--sibling", &card, &[]),
        DEV,
    );
    ok(&o);
    lacks(&o, "cannot confirm the hot child");
    has(&o, "shares child 24/");
    has(&o, &format!("with set {id}"));
}

#[test]
fn m13a_create_reverse_tlv_keyed_hot_seat_refused() {
    // Review r7 I-1, the reverse order: this card's seat @0 holds the
    // given card's hot child (its hot seat keyed by its Pubkeys TLV, no
    // fingerprints), given in `--seeds`: refused, not the letter-only
    // print.
    let u = keyed_hot_sibling();
    let i = u.hot.as_ref().unwrap().index;
    let (card, id) = mint(&u);
    let mut c = Cr::new(m13a_common::OH).with(&["--delta-blocks", "52560"]);
    c.owners[0] = SeedSpec::child(0, m13a_common::TAG, 24, i);
    // A child's words (a public test seed), since an ms1 test plate is
    // only a parent's.
    let words = c.owners[0].seed().unwrap().words_text().to_string();
    let c = c.with(&["--seeds", &words]);
    let l = c.letter(0);
    let o = create_with(&c, given("--sibling", &card, &[]), "");
    refused(&o);
    has(
        &o,
        &format!(
            "seed {l} is set {id}'s hot child 24/{i}: a BIP-85 child may fill only the hot seat"
        ),
    );
    lacks(&o, "has the letter of set");
}

#[test]
fn m13a_create_crosscard_impossible_tlv_keyed_md1() {
    // Review r7 I-1 (`crosscard_impossible`; trigger, selection and text
    // changed by §9 Q39): a given md1 on other paths with no fingerprints,
    // no `--sibling-keys`, on a run given `--hot-child`: a seat its Pubkeys
    // TLV keys is decided, so not listed. Keying @0 leaves @1 listed;
    // keying both leaves no line; keying none lists both.
    let c = oh_hot().with(&["--first-hot-child", "A"]);
    let head = "the cross-card hot/cold check was not possible for md1 ";
    let line = |u: &Up, seats: &str| {
        let d = u.descriptor();
        let id = if d.is_wallet_policy() {
            policy_id(&d)
        } else {
            template_id(&d)
        };
        format!(
            "{head}{}'s seats {seats}: no fingerprints and no `--sibling-keys` tie them to the hot child (§5c)",
            &id[..8]
        )
    };
    let mut u = Up::new(OH);
    u.md1_fps = false;
    let o = create_with(&c, given("--sibling", &u.md1(), &[]), DEV);
    ok(&o);
    assert!(has_line(&o, &line(&u, "@0 and @1")), "in:\n{}", all(&o));
    u.keyed = vec![0];
    let o = create_with(&c, given("--sibling", &u.md1(), &[]), DEV);
    ok(&o);
    assert!(has_line(&o, &line(&u, "@1")), "in:\n{}", all(&o));
    let u = u.fully_keyed();
    let o = create_with(&c, given("--sibling", &u.md1(), &[]), DEV);
    ok(&o);
    lacks(&o, head);
}

// ------------------------------------------------------------------- m-2

#[test]
fn m13a_create_letter_reuse_zero_record_this_side() {
    // Review r7 m-2 (Z7): this card's seat @1 (letter B) is known by a
    // `[00000000/…]` record only, no seed; the given `mr1` card's seat @1
    // (letter B) declares a real fingerprint: nothing decides whether they
    // are one seed, so the letter-only warning, not "which is another
    // seed".
    let s = Up::new(OH);
    let (card, id) = mint(&s);
    let mut c = Cr::new(m13a_common::OH).with(&["--delta-blocks", "52560"]);
    c.record_over.insert(1, with_fp(&c.record(1), "00000000"));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@1".to_owned()]);
    let o = create_with(&c, given("--sibling", &card, &[]), "");
    ok(&o);
    has(
        &o,
        &format!(
            "has letter B, as set {id}'s seat @1: if that seat's seed is not this seed, an heir holding both sets' plates holds two seeds of letter B"
        ),
    );
    lacks(&o, &format!("as set {id}'s seat @1, which is another seed"));
}
