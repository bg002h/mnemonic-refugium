//! M11 rows for `mr address` (spec §7 `address`; §6 hand-out guardrails;
//! §5c single-key warning; §7a compromised cards and open rows).
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;

use m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, OwnMark, Purpose};
use mr_codec::{Network, render};
use std::process::Output;

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const THREE: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))";
const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// The owners' 2-of-2 at slot 0, the heir @2 at a deadline.
const TWO_OF_TWO: &str = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),after(1260000))))";
const LIANA: &str = "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})";
/// A hot card: the owner A, the heir B at a deadline, the hot seat @2
/// (letter K, the child 24/0 of A) after a short wait.
const HOT: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),older(144)))))";
const SIGNER: &str =
    "before the first deposit to this shape, check this address on a signer's screen";
const MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);

/// `mr address <card> --network <fx's> --height --time <TIP> <rest>`.
fn address(fx: &Fx, rest: &[&str]) -> Output {
    let (h, t) = if fx.network == Network::Main {
        MAIN_TIP
    } else {
        TIP
    };
    let mut a = args("address", &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        fx.network.to_string(),
        "--height".to_owned(),
        h.to_string(),
        "--time".to_owned(),
        t.to_string(),
    ]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

fn seeds(fx: &Fx, seats: &[usize]) -> String {
    let specs: Vec<&SeedSpec> = seats.iter().map(|&i| &fx.owners[i]).collect();
    seeds_arg(&specs)
}

/// Address (e, s) index 0 with every owner's seed.
fn at(fx: &Fx, e: u64, s: usize, rest: &[&str]) -> Output {
    let all: Vec<usize> = (0..fx.owners.len()).collect();
    let sd = seeds(fx, &all);
    let (es, ss) = (e.to_string(), s.to_string());
    let mut a: Vec<&str> = vec![
        "--epoch", &es, "--slot", &ss, "--index", "0", "--seeds", &sd,
    ];
    a.extend_from_slice(rest);
    address(fx, &a)
}

fn oh(rows: &[&str]) -> Fx {
    Fx::new(OH).rows(rows)
}

/// The hot card with rows; seeds A (the child's parent) and B fill it.
pub(crate) fn hot(rows: &[&str]) -> Fx {
    let mut fx = Fx::new(HOT).rows(rows);
    fx.owners[0] = SeedSpec::tag(0, "A13");
    fx.owners[2] = SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    fx
}

pub(crate) fn hot_at(fx: &Fx, s: usize, rest: &[&str]) -> Output {
    let sd = seeds(fx, &[0, 1]);
    let ss = s.to_string();
    let mut a: Vec<&str> = vec![
        "--epoch", "0", "--slot", &ss, "--index", "0", "--seeds", &sd,
    ];
    a.extend_from_slice(rest);
    address(fx, &a)
}

/// The expected address of member (e, s) of `fx` (every seat keyed from
/// its owner).
fn want(fx: &Fx, e: u64, s: usize, change: bool, index: u32) -> String {
    let card = fx.clone().fully_keyed().card();
    let m = card.evaluator().member(e, s).unwrap();
    render::render_member(card.descriptor(), &m, fx.network)
        .unwrap()
        .address(change, index)
        .unwrap()
        .to_string()
}

fn marked(consent: bool, rows: &[&str]) -> Fx {
    let mut fx = oh(rows);
    fx.own_wallet = Some(vec![OwnMark::Marked {
        open_consent: consent,
    }]);
    fx
}

// ---- output -------------------------------------------------------------------

#[test]
fn m11_address_print_check_signer() {
    let o = at(&Fx::new(OH), 0, 0, &[]);
    code(&o, 0);
    has(&o, SIGNER);
    // Never on a refusal (spec PR 50 item (9), journeys r6 J7 N-3: on
    // every run that prints an address; it was every run before).
    let o = at(&oh(&["keep open"]), 0, 1, &[]);
    code(&o, 8);
    lacks(&o, SIGNER);
}

#[test]
fn m11_address_single_key_warn() {
    // One line per seat whose key alone spends within the threshold.
    let o = at(&Fx::new(OH), 0, 0, &[]);
    has(&o, "key @0 alone spends now");
    lacks(&o, "key @1 alone");
    // A wait: at 540 s a block, hours under a day, days rounded down.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(144))))");
    let o = at(&fx, 0, 0, &[]);
    code(&o, 0);
    has(&o, "key @1 alone spends after 144 blocks (21 to 27 hours)");
    // older(2016): within the threshold (closed); 2016 · 540 s = 12.6 days.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(2016))))");
    has(
        &at(&fx, 0, 0, &[]),
        "key @1 alone spends after 2,016 blocks (12 to 16 days)",
    );
    // older(2017): beyond it.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(2017))))");
    lacks(&at(&fx, 0, 0, &[]), "key @1 alone");
    // A quorum: no single key.
    let o = at(&Fx::new(MULTI), 0, 0, &[]);
    code(&o, 0);
    lacks(&o, "alone spends");
}

#[test]
fn m11_address_output_fields() {
    let fx = oh(&["keep shift:+1"]);
    let card = fx.card();
    let o = at(&fx, 0, 1, &[]);
    code(&o, 0);
    has(&o, &format!("set id: {}", card.set_id().to_hex()));
    has(&o, "minimum sensible deposit ≈ ");
    has(&o, "key @0 alone spends now");
    has(
        &o,
        &address_line(&fx.card(), "receive", 0, &want(&fx, 0, 1, false, 0)),
    );
    let o = at(&fx, 0, 1, &["--min-deposit", "250000"]);
    has(
        &o,
        "minimum sensible deposit 250,000 sat (set by `--min-deposit`; the reference is ",
    );
}

#[test]
fn m11_address_index_ge1000_warn() {
    let fx = Fx::new(OH);
    let sd = seeds(&fx, &[0, 1]);
    let run = |i: &str| {
        address(
            &fx,
            &["--epoch", "0", "--slot", "0", "--index", i, "--seeds", &sd],
        )
    };
    let o = run("1000");
    code(&o, 0);
    has(
        &o,
        "the heir's quick scan reaches index 1000 only while an unspent output sits in the top 100 of every window of 1000 before it",
    );
    has(&o, "hand out indexes in order and expect payments in order");
    lacks(&run("999"), "quick scan reaches");
}

#[test]
fn m11_address_liana_c_ge2() {
    let fx = Fx::new(LIANA).rows(&["keep shift:+1", "keep keep"]);
    let o = at(&fx, 2, 1, &[]);
    code(&o, 0);
    has(
        &o,
        &address_line(&fx.card(), "receive", 0, &want(&fx, 2, 1, false, 0)),
    );
}

// ---- refusals -------------------------------------------------------------------

#[test]
fn m11_address_refusals_open_first() {
    // add-wait locks the owner's path (a lock-up) and open opens the heir's:
    // every refusal printed, the open one first.
    let o = at(&oh(&["add-wait:144 open"]), 0, 1, &[]);
    code(&o, 8);
    let t = all(&o);
    let open = t.find("slot 1, epoch 0: open").expect("open refusal");
    let lockup = t.find("is a lock-up").expect("lock-up refusal");
    assert!(open < lockup, "{t}");
    has(&o, "override: --open-slot");
    has(&o, "override: --lockup-slot");
}

#[test]
fn m11_address_open_refusal_slot0_paths() {
    // Row 1 locks the owner's path past the threshold and opens the heir's;
    // row 2 keeps the owner's path locked and is not open: it qualifies.
    let fx = oh(&["add-wait:5000 open", "add-wait:5000 keep"]);
    let o = at(&fx, 0, 1, &[]);
    code(&o, 8);
    // The whole line, as one line of the output (review E49 r1 M2).
    has_line(
        &o,
        "if you are migrating: this row locked or switched off the path of @0; at slot 0 that path spends: keep these funds off slot 0 by moving them to a row that is not open and keeps the path of @0 locked or `off` (a marked row qualifies only if it does), or to a card on which none of @0 fills a seat; take that row's epoch from `mr current …`",
    );
    has(&o, "rows that qualify: 2");
    // No such line at a row that locks nothing open at slot 0.
    let o = at(&oh(&["keep open"]), 0, 1, &[]);
    code(&o, 8);
    lacks(&o, "if you are migrating");
}

/// Asserts that some line of the output, less its leading and trailing
/// blanks, is exactly `want`.
#[track_caller]
fn has_line(o: &Output, want: &str) {
    let t = all(o);
    assert!(
        t.lines().any(|l| l.trim() == want),
        "no line {want:?} in:\n{t}"
    );
}

#[test]
fn m11_address_open_refusal_slot0_paths_several_keys() {
    // Slot 0's 2-of-2 path holds @0 and @1. Row 1 locks it past the
    // threshold and opens the heir's path; row 2 keeps it locked and is not
    // open: it qualifies. <keys> renders every key of the path, "@0, @1"
    // (review E49 r1 M2; spec 94d3854 L10226-L10232; "none of <keys>
    // fills a seat" since spec PR 23, 80ec935).
    let fx = Fx::new(TWO_OF_TWO).rows(&["add-wait:5000 open", "add-wait:5000 keep"]);
    let o = at(&fx, 0, 1, &[]);
    code(&o, 8);
    has_line(
        &o,
        "if you are migrating: this row locked or switched off the path of @0, @1; at slot 0 that path spends: keep these funds off slot 0 by moving them to a row that is not open and keeps the path of @0, @1 locked or `off` (a marked row qualifies only if it does), or to a card on which none of @0, @1 fills a seat; take that row's epoch from `mr current …`",
    );
    has(&o, "rows that qualify: 2");
}

#[test]
fn m11_address_open_row_definition() {
    // A marked row whose consent bit is set is not an open row: address
    // hands it out without --open-slot (S' = S).
    code(&at(&marked(true, &["keep open"]), 0, 1, &[]), 0);
    // Without the bit it is an open row: refused without --open-slot.
    let o = at(&marked(false, &["keep open"]), 0, 1, &[]);
    code(&o, 8);
    has(&o, "override: --open-slot");
}

// ---- --compromised ----------------------------------------------------------------

#[test]
fn m11_address_compromised_refused() {
    let text = "this card is compromised: no address of it is a deposit or sweep destination, since its hot key is the thief's at every epoch and row that keeps the hot path: where that path is unlocked (slot 0 and every row that keeps it so) it spends at once, and where a row locks it, it spends when the lock elapses; this card is never migrated; take the destination from a new set or another card (§7a)";
    let fx = hot(&["keep shift:+1 keep"]);
    for s in [0, 1] {
        let o = hot_at(&fx, s, &["--compromised"]);
        code(&o, 2);
        has(&o, text);
        lacks(&o, "address (");
    }
}

#[test]
fn m11_address_compromised_retired_text() {
    let fx = hot(&["keep keep off"]);
    let o = hot_at(&fx, 1, &["--compromised"]);
    code(&o, 2);
    has(
        &o,
        "this card is retired: its xpubs are the thief's, and §7a's recipe moves every fund off it; take the destination from a new set or another card (§7a)",
    );
    lacks(&o, "this card is compromised");
}

#[test]
fn m11_address_compromised_row_paths() {
    let fx = hot(&["keep keep off"]);
    let o = hot_at(&fx, 1, &["--compromised"]);
    code(&o, 2);
    has(
        &o,
        "this row leaves these paths: path 1: A alone; path 2: B after block 1,260,000 (estimated between 2034-11-27 and 2035-05-26); funds here pass to whoever can satisfy one of them",
    );
}

#[test]
fn m11_address_compromised_hot_off_row_refused() {
    // No row of a compromised card is a destination, a hot-off row included,
    // whatever consents are given.
    let fx = hot(&["keep keep off"]);
    let o = hot_at(
        &fx,
        1,
        &[
            "--compromised",
            "--open-slot",
            "--reorder-slot",
            "--lockup-slot",
        ],
    );
    code(&o, 2);
    lacks(&o, "address (");
    // Without --compromised the same row hands out.
    code(&hot_at(&fx, 1, &["--reorder-slot"]), 0);
}

#[test]
fn m11_address_compromised_reminder() {
    let line =
        "hot child 24/0 of seed A: if its device was ever lost, rerun with `--compromised` (§7a)";
    let o = hot_at(&hot(&[]), 0, &[]);
    code(&o, 0);
    assert_eq!(all(&o).matches(line).count(), 1, "{}", all(&o));
    lacks(&at(&Fx::new(OH), 0, 0, &[]), "hot child");
}

// ---- flags --------------------------------------------------------------------------

#[test]
fn m11_address_flag_card() {
    code(&at(&Fx::new(OH), 0, 0, &[]), 0);
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    code(&at(&big, 0, 0, &[]), 0);
    let mut a = vec!["address".to_owned()];
    a.extend(testnet());
    a.extend(tip_args());
    a.extend(["--epoch", "0", "--slot", "0", "--index", "0"].map(String::from));
    code(&mr(&a), 64);
}

#[test]
fn m11_address_flag_epoch() {
    let fx = Fx::new(OH);
    let o = at(&fx, 1, 0, &[]);
    code(&o, 0);
    has(&o, &format!(": {}", want(&fx, 1, 0, false, 0)));
    let sd = seeds(&fx, &[0, 1]);
    code(
        &address(&fx, &["--slot", "0", "--index", "0", "--seeds", &sd]),
        64,
    );
}

#[test]
fn m11_address_flag_slot() {
    let fx = oh(&["keep shift:+1"]);
    has(&at(&fx, 0, 1, &[]), &want(&fx, 0, 1, false, 0));
    code(&at(&fx, 0, 2, &[]), 2);
    let sd = seeds(&fx, &[0, 1]);
    code(
        &address(&fx, &["--epoch", "0", "--index", "0", "--seeds", &sd]),
        64,
    );
}

#[test]
fn m11_address_flag_index() {
    let fx = Fx::new(OH);
    let sd = seeds(&fx, &[0, 1]);
    let o = address(
        &fx,
        &[
            "--epoch", "0", "--slot", "0", "--index", "5", "--seeds", &sd,
        ],
    );
    code(&o, 0);
    has(
        &o,
        &address_line(&fx.card(), "receive", 5, &want(&fx, 0, 0, false, 5)),
    );
    code(
        &address(&fx, &["--epoch", "0", "--slot", "0", "--seeds", &sd]),
        64,
    );
    code(
        &address(
            &fx,
            &[
                "--epoch", "0", "--slot", "0", "--index", "-1", "--seeds", &sd,
            ],
        ),
        64,
    );
}

#[test]
fn m11_address_flag_change() {
    let fx = Fx::new(OH);
    let o = at(&fx, 0, 0, &["--change"]);
    code(&o, 0);
    has(
        &o,
        &address_line(&fx.card(), "change", 0, &want(&fx, 0, 0, true, 0)),
    );
}

#[test]
fn m11_address_flag_keys() {
    let fx = Fx::new(OH);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let base = ["--epoch", "0", "--slot", "0", "--index", "0", "--keys"];
    let mut a = base.to_vec();
    // Errata E57: every seat a plate alone fills needs its value.
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    a.extend([
        p0.as_str(),
        p1.as_str(),
        "--seat-check",
        &v0,
        "--seat-check",
        &v1,
    ]);
    code(&address(&fx, &a), 0);
    let bad = [format!("@0={p1}"), format!("@1={p0}")];
    // The swapped bindings, given the values too, so the refusal that
    // fires is the binding check's and not the untied seat's (E57 r1 M3).
    let mut a = base.to_vec();
    a.extend([
        bad[0].as_str(),
        bad[1].as_str(),
        "--seat-check",
        &v0,
        "--seat-check",
        &v1,
    ]);
    let o = address(&fx, &a);
    code(&o, 2);
    has(&o, "`@0=`: plate 1 is at");
    has(&o, "`@1=`: plate 2 is at");
    has(&o, "not at seat @0's path");
    lacks(&o, "nothing on this card ties");
    code(
        &address(&fx, &["--epoch", "0", "--slot", "0", "--index", "0"]),
        2,
    );
}

#[test]
fn m11_address_flag_seeds() {
    let fx = Fx::new(OH);
    code(&at(&fx, 0, 0, &[]), 0);
    let o = address(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--seeds",
            &seeds(&fx, &[1]),
            "--keys",
            &fx.plate(0),
            "--seat-check",
            &fx.seat_check(0),
        ],
    );
    code(&o, 0);
    // A seat nothing supplies.
    let o = address(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--seeds",
            &seeds(&fx, &[0]),
        ],
    );
    code(&o, 2);
}

#[test]
fn m11_address_flag_seed_language() {
    let fx = Fx::new(OH);
    code(&at(&fx, 0, 0, &["--seed-language", "1=klingon"]), 2);
    // The flag reaches the seed reader: a French reading needs its consent.
    let o = at(&fx, 0, 0, &["--seed-language", "1=french"]);
    code(&o, 8);
    has(&o, "--accept-seed-language 1");
    code(&at(&fx, 0, 0, &["--seed-language", "1=english"]), 0);
}

#[test]
fn m11_address_flag_accept_seed_language() {
    // With consent seed 1 is read in French: another seed, so another
    // address; typed French words read the same seed.
    let fx = Fx::new(OH).no_fingerprints();
    let line = |o: &Output| -> String {
        out(o)
            .lines()
            .find(|l| l.starts_with("address (receive, index 0, "))
            .unwrap_or_else(|| panic!("no address in:\n{}", all(o)))
            .to_owned()
    };
    let english = at(&fx, 0, 0, &["--accept-unconfirmed-seeds"]);
    code(&english, 0);
    assert_eq!(
        line(&english),
        address_line(&fx.card(), "receive", 0, &want(&fx, 0, 0, false, 0))
    );
    let french = at(
        &fx,
        0,
        0,
        &[
            "--accept-unconfirmed-seeds",
            "--seed-language",
            "1=french",
            "--accept-seed-language",
            "1",
        ],
    );
    code(&french, 0);
    assert_ne!(line(&french), line(&english));
    let words = french_seed(&fx).words_text().to_string();
    let typed = format!("{words},{}", ms1_of(&fx.owners[1]));
    let o = address(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--seeds",
            &typed,
            "--accept-unconfirmed-seeds",
            "--accept-seed-language",
            "1",
        ],
    );
    code(&o, 0);
    has(&o, "seed 1 read as French: ");
    assert_eq!(line(&o), line(&french));
    code(&at(&fx, 0, 0, &["--accept-seed-language", "x"]), 64);
}

/// Seat 0's owner read in French: the same entropy, another seed (public
/// test data).
fn french_seed(fx: &Fx) -> mr_codec::seeds::Seed {
    let (l, tag) = fx.owners[0].0.split_once('/').expect("spec");
    mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::French,
        &mr_codec::corpus_m10a::test_entropy(l.as_bytes()[0] - b'A', tag, 32),
        "",
    )
    .expect("seed")
}

fn with_tip(h: &str, t: &str) -> Output {
    let fx = Fx::new(OH);
    let mut a = args("address", &fx.strings(), &[]);
    a.extend(testnet());
    let sd = seeds(&fx, &[0, 1]);
    a.extend(
        [
            "--epoch", "0", "--slot", "0", "--index", "0", "--seeds", &sd, "--height", h, "--time",
            t,
        ]
        .iter()
        .map(|s| (*s).to_owned()),
    );
    mr(&a)
}

#[test]
fn m11_address_flag_height() {
    code(&with_tip("1000000", "1900000000"), 0);
    code(&with_tip("lots", "1900000000"), 2);
}

#[test]
fn m11_address_flag_time() {
    code(&with_tip("1000000", "4294967295"), 0);
    code(&with_tip("1000000", "4294967296"), 2);
}

#[test]
fn m11_address_flag_open_slot() {
    let fx = oh(&["keep open"]);
    code(&at(&fx, 0, 1, &[]), 8);
    code(&at(&fx, 0, 1, &["--open-slot"]), 0);
}

#[test]
fn m11_address_flag_accept_clamped() {
    let fx = oh(&["keep shift:-24"]);
    let o = at(&fx, 0, 1, &["--open-slot", "--accept-deadline"]);
    code(&o, 8);
    has(&o, "override: --accept-clamped");
    let o = at(
        &fx,
        0,
        1,
        &["--open-slot", "--accept-deadline", "--accept-clamped"],
    );
    code(&o, 0);
    has(&o, "spendable immediately by @1");
}

#[test]
fn m11_address_flag_lockup_slot() {
    let fx = oh(&["add-wait:144 keep"]);
    code(&at(&fx, 0, 1, &[]), 8);
    let o = at(&fx, 0, 1, &["--lockup-slot"]);
    code(&o, 0);
    has(&o, "or the window closes");
}

#[test]
fn m11_address_flag_lockup_no_window() {
    let fx = oh(&["add-wait:144 keep"]);
    let base = ["--lockup-slot", "--accept-deadline", "--min-lead", "2000"];
    code(&at(&fx, 0, 1, &base), 8);
    let mut w = base.to_vec();
    w.push("--lockup-no-window");
    code(&at(&fx, 0, 1, &w), 0);
}

#[test]
fn m11_address_flag_min_lead() {
    let fx = Fx::new(OH);
    code(&at(&fx, 0, 0, &["--min-lead", "30d"]), 0);
    code(&at(&fx, 0, 0, &["--min-lead", "2000"]), 8);
    code(&at(&fx, 0, 0, &["--min-lead", "a year"]), 64);
}

#[test]
fn m11_address_flag_accept_deadline() {
    let fx = Fx::new(OH);
    let o = at(&fx, 0, 0, &["--min-lead", "2000"]);
    code(&o, 8);
    has(&o, "override: --accept-deadline");
    code(
        &at(&fx, 0, 0, &["--min-lead", "2000", "--accept-deadline"]),
        0,
    );
}

#[test]
fn m11_address_flag_beyond_horizon() {
    let fx = Fx::new(OH);
    code(&at(&fx, 20, 0, &[]), 8);
    let o = at(&fx, 20, 0, &["--beyond-horizon"]);
    code(&o, 0);
    has(
        &o,
        "an heir's default scan will not find this; tell them to use `--horizon` or `--exhaustive`",
    );
}

#[test]
fn m11_address_flag_accept_tie_mismatch() {
    let fx = Fx::new(OH);
    let odd = fx.plate_of(1, &fx.owners[1].clone(), true, Some([1, 2, 3, 4]));
    let s = seeds(&fx, &[0]);
    let base = [
        "--epoch", "0", "--slot", "0", "--index", "0", "--seeds", &s, "--keys", &odd,
    ];
    let o = address(&fx, &base);
    code(&o, 1);
    has(&o, "--accept-tie-mismatch");
    let mut w = base.to_vec();
    let v = fx.seat_check(1);
    w.extend(["--accept-tie-mismatch", "--seat-check", &v]);
    code(&address(&fx, &w), 0);
}

#[test]
fn m11_address_flag_accept_unconfirmed_seeds() {
    let fx = Fx::new(OH).no_fingerprints();
    code(&at(&fx, 0, 0, &[]), 8);
    let o = at(&fx, 0, 0, &["--accept-unconfirmed-seeds"]);
    code(&o, 0);
    has(&o, "nothing on this card checks these seeds");
}

#[test]
fn m11_address_flag_reorder_slot() {
    let fx = Fx::new(THREE).rows(&["keep keep shift:-4"]);
    let o = at(&fx, 0, 1, &["--open-slot"]);
    code(&o, 8);
    has(&o, "override: --reorder-slot");
    code(&at(&fx, 0, 1, &["--open-slot", "--reorder-slot"]), 0);
}

#[test]
fn m11_address_flag_accept_tip() {
    let fx = Fx::new(OH).network(Network::Main);
    let mut a = args("address", &fx.strings(), &[]);
    let sd = seeds(&fx, &[0, 1]);
    a.extend(
        [
            "--network",
            "main",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--seeds",
            &sd,
            "--height",
            "1000000",
            "--time",
            "1900000000",
        ]
        .iter()
        .map(|s| (*s).to_owned()),
    );
    let o = mr(&a);
    code(&o, 8);
    has(&o, "override: --accept-tip");
    a.push("--accept-tip".into());
    let o = mr(&a);
    code(&o, 0);
    has_address(&o, "receive", 0, "bc1");
}

#[test]
fn m11_address_flag_min_deposit() {
    let fx = Fx::new(OH);
    code(&at(&fx, 0, 0, &["--min-deposit", "100000"]), 0);
    code(&at(&fx, 0, 0, &["--min-deposit", "-5"]), 64);
}

#[test]
fn m11_address_flag_compromised() {
    // Refuses every row, on a card without a hot seat too.
    let fx = oh(&["keep shift:+1"]);
    for s in [0, 1] {
        let o = at(&fx, 0, s, &["--compromised"]);
        code(&o, 2);
        has(
            &o,
            "this card is compromised: no address of it is a deposit or sweep destination",
        );
    }
}

// ---- spec PR 24 (journeys r3 M-r, R2-X4) ------------------------------------------

/// The `mr current` command the migrating line prints for qualifying row
/// `r` (spec §7 `address`, journeys r3 M-r): this card's strings,
/// `--network` (always, mainnet included: a build-found spec gap, see
/// `handout::current_command`), the `--height` and `--time` given,
/// `--lead L` left open and `--slot` set to that row.
fn current_cmd(fx: &Fx, r: usize) -> String {
    let (h, t) = if fx.network == Network::Main {
        MAIN_TIP
    } else {
        TIP
    };
    format!(
        "row {r}: `mr current {} --network {} --height {h} --time {t} --lead L --slot {r}`",
        fx.strings().join(" "),
        fx.network
    )
}

#[test]
fn m11_address_migrating_current_commands() {
    // Row 1 locks the owner's path past the threshold and opens the heir's;
    // rows 2 and 3 keep it locked and are not open: both qualify, each with
    // its own `mr current` command, `--network testnet` off mainnet, only
    // the lead left open (spec §7 `address`: "each with its own `mr
    // current` command … with only the lead left open, as `--lead L`").
    let fx = oh(&[
        "add-wait:5000 open",
        "add-wait:5000 keep",
        "add-wait:6000 keep",
    ]);
    let o = at(&fx, 0, 1, &[]);
    code(&o, 8);
    has_line(&o, "rows that qualify: 2, 3");
    has_line(&o, &current_cmd(&fx, 2));
    has_line(&o, &current_cmd(&fx, 3));
    assert!(
        current_cmd(&fx, 2)
            .contains(" --network testnet --height 1000000 --time 1900000000 --lead L --slot 2`")
    );
    // The commands follow the list, row 2 first.
    let t = all(&o);
    let list = t.find("rows that qualify: 2, 3").expect("list");
    let r2 = t.find(&current_cmd(&fx, 2)).expect("row 2");
    let r3 = t.find(&current_cmd(&fx, 3)).expect("row 3");
    assert!(list < r2 && r2 < r3, "{t}");
    // The bare `<it>` is gone (it read as a shell redirection).
    lacks(&o, "<it>");
    lacks(&o, "mr current --slot");
    // Each command runs as printed once the lead is filled in.
    for r in [2, 3] {
        code(&mr(&printed_command(&row_line(&o, r), "30")), 0);
    }
}

#[test]
fn m11_address_migrating_current_network_main() {
    // On mainnet the command carries `--network main` too: spec §7
    // `address` prints `--network` on every network (E51 items 9, 10
    // review r1 choice (c), replacing "off mainnet").
    let fx = oh(&["add-wait:5000 open", "add-wait:5000 keep"]).network(Network::Main);
    let o = at(&fx, 0, 1, &[]);
    code(&o, 8);
    has_line(&o, "rows that qualify: 2");
    let want = current_command_main(&fx);
    has_line(&o, &want);
    lacks(&o, "<it>");
}

/// Row 2's command on mainnet, written out.
fn current_command_main(fx: &Fx) -> String {
    let want = current_cmd(fx, 2);
    assert!(
        want.ends_with(" --network main --height 900000 --time 1749571767 --lead L --slot 2`"),
        "{want}"
    );
    want
}

#[test]
fn m11_address_migrating_no_rows_no_commands() {
    // No row qualifies. The migration shorthand remains, but the open-slot
    // deadline refusal supplies no complete current query.
    let fx = oh(&["add-wait:5000 open"]);
    let o = at(&fx, 0, 1, &[]);
    code(&o, 8);
    has(&o, "take that row's epoch from `mr current …`");
    lacks(&o, "rows that qualify");
    lacks(&o, "--lead L");
    has(&o, "override: --open-slot");
    has(&o, "(the open row's lock: `--open-slot` lifts this too)");
    lacks(&o, "to hand out a member of this slot");
    lacks(&o, "FIXED or ETERNAL is not stored on this card:");
    let t = all(&o);
    assert!(
        !t.split('`')
            .any(|c| c.starts_with("mr current ") && c != "mr current …"),
        "{t}"
    );
}

/// The command a row line prints, its `L` replaced by `lead`, as arguments.
fn printed_command(line: &str, lead: &str) -> Vec<String> {
    let cmd = line
        .split('`')
        .nth(1)
        .unwrap_or_else(|| panic!("no command in {line:?}"));
    let mut words: Vec<String> = cmd.split_whitespace().map(str::to_owned).collect();
    assert_eq!(words.remove(0), "mr");
    let at = words.iter().position(|w| w == "--lead").expect("--lead");
    assert_eq!(words[at + 1], "L");
    words[at + 1] = lead.to_owned();
    words
}

/// The output line of row `r`'s command.
fn row_line(o: &Output, r: usize) -> String {
    all(o)
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with(&format!("row {r}: `mr current ")))
        .unwrap_or_else(|| panic!("no row {r} line in:\n{}", all(o)))
        .to_owned()
}

#[test]
fn m11_address_migrating_current_canonical_strings() {
    // Spec PR 24 review r1 I-2: the card given as one quoted value of
    // grouped, upper-case strings; the printed command carries the card's
    // canonical strings (separators dropped, lower case), so it runs as
    // printed once the lead is filled in.
    let fx = oh(&["add-wait:5000 open", "add-wait:5000 keep"]);
    let grouped: Vec<String> = fx
        .strings()
        .iter()
        .map(|s| {
            let up = s.to_ascii_uppercase();
            let (head, rest) = up.split_at(3);
            let groups: Vec<String> = rest
                .as_bytes()
                .chunks(4)
                .map(|c| String::from_utf8(c.to_vec()).unwrap())
                .collect();
            format!("{head}{}", groups.join(" "))
        })
        .collect();
    let one = grouped.join(" ");
    let all_seeds: Vec<usize> = (0..fx.owners.len()).collect();
    let sd = seeds(&fx, &all_seeds);
    let (h, t) = TIP;
    let (h, t) = (h.to_string(), t.to_string());
    let o = mr(&[
        "address",
        &one,
        "--network",
        "testnet",
        "--height",
        &h,
        "--time",
        &t,
        "--epoch",
        "0",
        "--slot",
        "1",
        "--index",
        "0",
        "--seeds",
        &sd,
    ]);
    code(&o, 8);
    has_line(&o, &current_cmd(&fx, 2));
    // Run it back through `mr current`, the lead filled in.
    let o = mr(&printed_command(&row_line(&o, 2), "30"));
    code(&o, 0);
    has(&o, "slot 2: epoch ");
}

#[test]
fn m11_address_migrating_current_min_lead() {
    // Spec PR 24 review r1 M-4 (the build erratum): a run given a
    // `--min-lead` other than the default prints it in each command,
    // after `--slot`, so `mr current` answers at the run's lead.
    let fx = oh(&["add-wait:5000 open", "add-wait:5000 keep"]);
    let o = at(&fx, 0, 1, &["--min-lead", "40"]);
    code(&o, 8);
    let l = row_line(&o, 2);
    assert!(l.ends_with(" --lead L --slot 2 --min-lead 40`"), "{l}");
    let o = mr(&printed_command(&l, "60"));
    code(&o, 0);
    // The default prints none.
    let o = at(&fx, 0, 1, &[]);
    assert!(!row_line(&o, 2).contains("--min-lead"));
}

#[test]
fn m11_address_migrating_current_accept_tip() {
    // Spec PR 24 review r1 M-4: a run given `--accept-tip` prints it in
    // each command, last, as `mr current` runs the same tip check.
    let fx = oh(&["add-wait:5000 open", "add-wait:5000 keep"]);
    let o = at(&fx, 0, 1, &["--accept-tip", "--min-lead", "40"]);
    code(&o, 8);
    let l = row_line(&o, 2);
    assert!(
        l.ends_with(" --lead L --slot 2 --min-lead 40 --accept-tip`"),
        "{l}"
    );
    code(&mr(&printed_command(&l, "60")), 0);
    let o = at(&fx, 0, 1, &[]);
    assert!(!row_line(&o, 2).contains("--accept-tip"));
}

#[test]
fn m11_address_migrating_current_chunked() {
    // Spec PR 24 review r2 N-r2-2: a chunked card (its Pubkeys TLV makes it
    // several strings): each row's command carries every string, in order,
    // and runs as printed through `mr current`.
    let fx = oh(&["add-wait:5000 open", "add-wait:5000 keep"]).fully_keyed();
    assert!(fx.strings().len() > 1, "{:?}", fx.strings());
    let o = at(&fx, 0, 1, &[]);
    code(&o, 8);
    has_line(&o, &current_cmd(&fx, 2));
    let o = mr(&printed_command(&row_line(&o, 2), "30"));
    code(&o, 0);
    has(&o, "slot 2: epoch ");
}

#[test]
fn m11_address_tie_keyed_card() {
    // A keyed card: a plate that names its wallet is taken without a word of
    // warning; one that names another is refused.
    let fx = Fx::new(OH).keyed(&[0]);
    let base = ["--epoch", "0", "--slot", "0", "--index", "0", "--keys"];
    let t = mr_codec::ties::tie_hex(&fx.tie());
    let plate = fx.plate(1);
    let mut a = base.to_vec();
    let v = fx.seat_check(1);
    a.extend([plate.as_str(), "--seat-check", &v]);
    let o = address(&fx, &a);
    code(&o, 0);
    has(
        &o,
        &format!("the key plates name this wallet: {t} (1 of 1)"),
    );
    lacks(&o, "names another wallet");
    let odd = fx.plate_of(
        1,
        &fx.owners[1].clone(),
        true,
        Some([0xde, 0xad, 0xbe, 0xef]),
    );
    let mut a = base.to_vec();
    a.push(&odd);
    let o = address(&fx, &a);
    code(&o, 1);
    has(
        &o,
        &format!(
            "mr: key plates of another wallet may be among these: the keys make {t}, and no plate names it: plate 1 names deadbeef. Do not make a plate again with {t}: it is the name of whatever these keys make, right or wrong. Compare each plate with the person who holds its seed. If you know that these keys belong together, pass --accept-tie-mismatch to mr address, and compare the first two addresses before you trust it."
        ),
    );
}

/// Any epoch within an heir's default scan is handed out: the chooser of a wallet program relies on it.
#[test]
fn m11_address_every_epoch_a_wallet_program_offers() {
    let fx = Fx::new(OH);
    let sd = seeds(&fx, &[0, 1]);
    let ask = |e: &str, h: &str, t: &str, rest: &[&str]| {
        let mut a = args("address", &fx.strings(), &[]);
        a.extend(testnet());
        let own = [
            "--epoch",
            e,
            "--slot",
            "0",
            "--index",
            "0",
            "--seeds",
            &sd,
            "--height",
            h,
            "--time",
            t,
            "--min-lead",
            "180",
        ];
        a.extend(own.iter().chain(rest).map(|s| (*s).to_owned()));
        mr(&a)
    };
    let far = ("1000000", "1900000000");
    let near = ("1250000", "2050000000");
    let past = ("1260001", "2056000000");
    let mut seen = std::collections::BTreeSet::new();
    for e in ["0", "1", "2", "3"] {
        let o = ask(e, far.0, far.1, &[]);
        code(&o, 0);
        assert!(
            seen.insert(o.stdout.clone()),
            "epoch {e}: an address of its own"
        );
    }
    for (h, t) in [near, past] {
        let o = ask("0", h, t, &[]);
        code(&o, 8);
        has(&o, "override: --accept-deadline");
        code(&ask("0", h, t, &["--accept-deadline"]), 0);
        code(&ask("1", h, t, &[]), 0);
    }
    let o = ask("20", far.0, far.1, &["--accept-deadline"]);
    code(&o, 8);
    has(&o, "override: --beyond-horizon");
}
