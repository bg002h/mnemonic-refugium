//! M13a stage 6: `mr create`'s hot child (spec §5c "Hot seat and hot
//! wallet", "Hot seed from a BIP-85 child", §7 `create`): `--hot-child`,
//! `--hot`, `--hot-on`, `--retire-child`, `--first-hot-child`,
//! `--compromised`, `--hot-cold-seed` and `--heir-holds-hot-path`; the
//! questions `create` asks on stdin; the prints before and beside the
//! child's words; the cheap hot wallet; the cross-card guardrail.
//!
//! Every seed is a public test seed (see `m13a_common`). The child's words
//! go to stderr's seed-print channel only, which the tests check stdout
//! never carries.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{AccountSeed, BundleEntry, ChildLength, Purpose};

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// The owner-heir preset, Δ = 52,560 blocks, owners A (typed @0) and B.
fn oh() -> Cr {
    Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
}

/// The owner-heir preset with `--hot @0 --hot-child A:24`: seed A fills no
/// seat (spec §5c "Owner-heir preset with a hot seat").
fn oh_hot() -> Cr {
    oh().hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"])
}

/// With the history input `--first-hot-child A` (spec §5c, r42 M-4).
fn first(c: Cr) -> Cr {
    c.with(&["--first-hot-child", "A"])
}

/// The owner-heir preset with `--hot-child A:24` and no hot seat (a cheap
/// hot wallet only): seed A fills seat @0.
fn oh_cheap() -> Cr {
    oh().seat_map_off_with_seeds()
        .with(&["--hot-child", "A:24"])
}

trait SeedsOnly {
    fn seat_map_off_with_seeds(self) -> Cr;
}

impl SeedsOnly for Cr {
    fn seat_map_off_with_seeds(mut self) -> Cr {
        self.seat_map_off = true;
        self.seeds_of(&[0, 1])
    }
}

/// Every seat's round set to `r`.
fn rounds(mut c: Cr, r: u32) -> Cr {
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, r);
    }
    c
}

/// `--sibling <card>` in place of the default attestation.
fn sib(mut c: Cr, card: &str) -> Cr {
    c.sibling = vec!["--sibling".into(), card.into()];
    c
}

/// Mints `c` (answering `stdin`): its strings as one card value, and its
/// set id.
fn mint(c: &Cr, stdin: &str) -> (String, String) {
    let o = c.run_in(stdin);
    ok(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    (card_strings(&o).join(" "), id)
}

/// Seed A (the default owner of typed @0).
fn seed_a() -> mr_codec::seeds::Seed {
    SeedSpec::tag(0, m13a_common::TAG).seed().expect("seed")
}

/// The child entry of a minted card.
fn child_entry(o: &std::process::Output) -> mr_codec::header::Child {
    let c = minted(o, Network::Testnet);
    c.header
        .bundle
        .iter()
        .flatten()
        .find_map(|e| match e {
            BundleEntry::Account {
                seed: AccountSeed::Letter { child: Some(c), .. },
                ..
            } => Some(*c),
            _ => None,
        })
        .expect("a child entry")
}

/// Asserts stdout carries none of the child's words.
#[track_caller]
fn words_only_on_stderr(o: &std::process::Output, child: &mr_codec::seeds::Seed) {
    let words = child.words_text();
    assert!(!out(o).contains(words.as_str()), "stdout carries the words");
    assert!(err(o).contains(words.as_str()), "stderr lacks the words");
}

/// The position of the first stdout line containing `needle`.
#[track_caller]
fn at(o: &std::process::Output, needle: &str) -> usize {
    lines(o)
        .iter()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?} in:\n{}", all(o)))
}

#[test]
fn m13a_create_flag_hot_child() {
    // `--hot-child A:24` alone: the cheap hot wallet, no hot seat.
    let o = first(oh_cheap()).run_in(DEV);
    ok(&o);
    let e = child_entry(&o);
    assert_eq!(e.length, ChildLength::Words24);
    let child = seed_a()
        .bip85_child(ChildLength::Words24, u32::from(e.index))
        .expect("child");
    assert_eq!(e.child_letter, child.letter());
    // The seat map is the owners' (A, B): the child fills no seat.
    let c = minted(&o, Network::Testnet);
    assert_eq!(c.seat_letters, vec![0, 1]);
    words_only_on_stderr(&o, &child);
    has(&o, "cheap hot wallet A/24/");
    // A malformed value is refused.
    let o = first(
        oh().seat_map_off_with_seeds()
            .with(&["--hot-child", "A:18"]),
    )
    .run_in(DEV);
    code(&o, 2);
    has(&o, "`--hot-child`: expected LETTER:12 or LETTER:24");
    // Without the parent in `--seeds`, refused.
    let o = first(oh().with(&["--hot-child", "A:24"])).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "mr: `--hot-child A:24` derives the hot seed from the cold seed with letter A, which must be given in `--seeds`",
    );
}

#[test]
fn m13a_create_flag_hot() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let e = child_entry(&o);
    let child = seed_a()
        .bip85_child(ChildLength::Words24, u32::from(e.index))
        .expect("child");
    // The child's own letter fills the hot seat on the seat map.
    let c = minted(&o, Network::Testnet);
    assert_eq!(c.seat_letters, vec![child.letter(), 1]);
    words_only_on_stderr(&o, &child);
    // The hot seat's key is derived: a `--keys @0=` for it must be the
    // child's.
    let mut c = first(oh_hot());
    c.no_key.clear();
    let path = c.path(0);
    c.record_over
        .insert(0, record_of(&child, &path, Network::Testnet));
    ok(&c.run_in(DEV));
    let mut c = first(oh_hot());
    c.no_key.clear();
    let o = c.run_in(DEV);
    code(&o, 2);
    has(&o, "the hot seat's key is the child's");
    // `--hot` without `--hot-child` is a usage error; `--hot @5` names no
    // placeholder.
    let o = oh().with(&["--hot", "@0"]).run();
    code(&o, 64);
    has(
        &o,
        "error: the following required arguments were not provided:",
    );
    has(&o, "--hot-child <letter:12|24>");
    let mut c = first(oh_hot());
    let at0 = c.extra.iter().position(|x| x == "@0").expect("--hot @0");
    c.extra[at0] = "@5".into();
    let o = c.run_in(DEV);
    code(&o, 2);
    has(&o, "`--hot @5`: the template has no placeholder `@5`");
}

#[test]
fn m13a_create_owner_heir_hot0() {
    // Spec §5c: `create --scheme owner-heir --hot @0 --hot-child
    // A:24 --first-hot-child A --seeds A,H --role alice=creator:A --role
    // bob=heir:H` (H is the heir's seed, letter B here): seed A fills no
    // seat, the child fills @0, the entry is A/24/i:86:0.
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let e = child_entry(&o);
    let child = seed_a()
        .bip85_child(ChildLength::Words24, u32::from(e.index))
        .expect("child");
    // i is the first index whose child's letter is neither A (the parent's
    // own, though no seat uses it) nor B.
    for i in 0..u32::from(e.index) {
        let l = seed_a()
            .bip85_child(ChildLength::Words24, i)
            .expect("child")
            .letter();
        assert!(l == 0 || l == 1, "index {i} was free");
    }
    assert!(child.letter() != 0 && child.letter() != 1);
    has(
        &o,
        &format!("A/24/{}:86:0: child 24/{} of seed A", e.index, e.index),
    );
    // No role lists A: refused.
    let o = first(oh_hot().roles(&["alice=creator:B"])).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "no kit holds seed A, the hot child's parent: add it to the role that keeps it",
    );
    // The heir lists the parent: refused.
    let o = first(oh_hot().roles(&["alice=creator:A", "bob=heir:A,B"])).run_in(DEV);
    code(&o, 2);
    has(&o, "that heir would hold the hot path through the parent");
}

#[test]
fn m13a_create_flag_first_hot_child() {
    // No history input: refused.
    let o = oh_hot().run_in(DEV);
    code(&o, 2);
    has(&o, "seed A's hot-child history is missing");
    // With the attestation: minted, and its kit note.
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    has(&o, "seed A's first hot child, 24/");
    // Without `--hot-child`: refused (errata E47).
    let o = oh().with(&["--first-hot-child", "A"]).run();
    code(&o, 64);
    has(
        &o,
        "`--first-hot-child A` needs `--hot-child A:WORDS` (WORDS: 12 or 24)",
    );
    // Another parent's letter: refused (errata E47; review M13a m-3, n-2).
    let o = oh_hot().with(&["--first-hot-child", "B"]).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "mr: `--first-hot-child B` names seed B, but the hot child's parent is seed A: the attestation is for the `--hot-child` parent only",
    );
    // Two letters: refused (errata E47).
    let o = oh_hot()
        .with(&["--first-hot-child", "A", "--first-hot-child", "B"])
        .run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "mr: `--first-hot-child` names two letters: it attests one parent's history, the `--hot-child` parent's",
    );
}

#[test]
fn m13a_create_print_first_hot_child_screen() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let screen = format!(
        "if you make another set with a hot child of seed A now, give it this card (set {id}) as `--sibling` or `--bundle-card`; never repeat `--first-hot-child`"
    );
    has(&o, &screen);
    assert!(at(&o, &screen) < at(&o, "hot child: child 24/"));
    // Not printed without the attestation.
    let (s, _) = mint(&first(oh_hot()), DEV);
    let o = sib(rounds(oh_hot(), 1), &s).run_in(DEV);
    ok(&o);
    lacks(&o, "never repeat `--first-hot-child`");
}

#[test]
fn m13a_create_flag_retire_child() {
    // `--retire-child A/24/0` alone is a history input: the floor is 0.
    let o = oh_hot().with(&["--retire-child", "A/24/0"]).run_in(DEV);
    ok(&o);
    assert!(child_entry(&o).index >= 1);
    has(
        &o,
        "indexes ≤ 0 of seed A's children, both lengths, skipped: at or below child 24/0 named by `--retire-child`",
    );
    // Without `--hot-child`: refused.
    let o = oh().with(&["--retire-child", "A/24/0"]).run();
    code(&o, 2);
    has(
        &o,
        "`--retire-child A/24/0` needs `--hot-child`: it raises the floor of a hot-child search, and this run has none",
    );
    // Another parent's child changes nothing, and says so.
    let o = first(oh_hot())
        .with(&["--retire-child", "B/24/3"])
        .run_in(DEV);
    ok(&o);
    has(
        &o,
        "`--retire-child B/24/3` names a child of seed B, not of seed A, the hot child's parent: it changes nothing in this search",
    );
}

#[test]
fn m13a_create_print_retired_children() {
    let o = oh_hot()
        .with(&["--retire-child", "A/24/2", "--retire-child", "A/12/0"])
        .run_in(DEV);
    ok(&o);
    has(
        &o,
        "children of seed A retired by this create's inputs: A/24/2 (named by `--retire-child`), A/12/0 (named by `--retire-child`)",
    );
    assert!(child_entry(&o).index >= 3);
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    has(
        &o,
        "children of seed A retired by this create's inputs: none",
    );
}

#[test]
fn m13a_create_flag_compromised() {
    // S1 takes A/24/i; S2, given S1 as compromised, takes an index above.
    let (s1, id) = mint(&first(oh_hot()), DEV);
    let o1 = first(oh_hot()).run_in(DEV);
    let i1 = child_entry(&o1).index;
    let o = sib(rounds(oh_hot(), 1), &s1)
        .with(&["--compromised", &id])
        .run_in(DEV);
    ok(&o);
    assert!(child_entry(&o).index > i1);
    has(
        &o,
        &format!(
            "set {id} is compromised: move every funded member by §7a (deadline: its hot path's opening, or now when that path is open already)"
        ),
    );
    has(
        &o,
        &format!("set {id} is compromised: never pass `--hot-on {id}`"),
    );
    lacks(&o, "to keep set");
    // `--hot-on` of a compromised card: refused.
    let o = sib(rounds(oh_hot(), 1), &s1)
        .with(&["--compromised", &id, "--hot-on", &id])
        .run_in(DEV);
    code(&o, 2);
    has(
        &o,
        &format!("set {id} is compromised: its hot child is the thief's key"),
    );
    // Without `--hot-child`, or naming no given card: refused.
    let o = sib(rounds(oh(), 1), &s1)
        .with(&["--compromised", &id])
        .run();
    code(&o, 2);
    has(&o, "needs `--hot-child` in `create` and `upgrade`");
    let o = first(oh_hot())
        .with(&["--compromised", "0123456789abcdef"])
        .run_in(DEV);
    code(&o, 2);
    has(&o, "names a card that is not given");
}

#[test]
fn m13a_create_flag_hot_on() {
    let (s, id) = mint(&first(oh_hot()), DEV);
    let i = child_entry(&first(oh_hot()).run_in(DEV)).index;
    // V shares S's device: the same child, on new rounds.
    let o = sib(rounds(oh_hot(), 1), &s)
        .with(&["--hot-on", &id])
        .run_in(DEV);
    ok(&o);
    assert_eq!(child_entry(&o).index, i);
    let v = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    has(
        &o,
        &format!("set {v} shares child 24/{i} with set {id}; it is not a history record"),
    );
    // Spec PR 63 (10)(b): no device line; the note in its place.
    has(
        &o,
        &format!(
            "child 24/{i} of seed A is already on a device: load nothing; add set {v} to each device line in your kit notes that lists child 24/{i} of seed A"
        ),
    );
    lacks(&o, "device Alice's phone");
    // Without `--hot-on` the search takes a new child above S's, and hints
    // at `--hot-on`.
    let o = sib(rounds(oh_hot(), 1), &s).run_in(DEV);
    ok(&o);
    assert!(child_entry(&o).index > i);
    has(
        &o,
        &format!("to keep set {id}'s live hot device on this set, pass `--hot-on {id}`"),
    );
    // Without `--hot`, `--hot-on` is the sharing form (spec PR 45, §5c
    // *Sharing the cheap wallet*): the card takes no hot seat and names
    // S's child as its own; and `--hot-on` needs a given card.
    let o = sib(rounds(oh_cheap(), 1), &s)
        .with(&["--hot-on", &id])
        .run_in(DEV);
    ok(&o);
    assert_eq!(child_entry(&o).index, i);
    let o = first(oh_hot())
        .with(&["--hot-on", "0123456789abcdef"])
        .run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "`--hot-on 0123456789abcdef` names a card that is not given",
    );
}

#[test]
fn m13a_create_hoton_id_forms() {
    let (s, id) = mint(&first(oh_hot()), DEV);
    for form in [id.clone(), id[..8].to_owned(), id.to_ascii_uppercase()] {
        let o = sib(rounds(oh_hot(), 1), &s)
            .with(&["--hot-on", &form])
            .run_in(DEV);
        ok(&o);
        has(&o, &format!("with set {id};"));
    }
}

#[test]
fn m13a_create_print_hoton_floor() {
    let (s, id) = mint(&first(oh_hot()), DEV);
    let i = child_entry(&first(oh_hot()).run_in(DEV)).index;
    let o = sib(rounds(oh_hot(), 1), &s)
        .with(&["--hot-on", &id])
        .run_in(DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "set {id}'s child 24/{i} is used as the floor: if you hold a newer card with a child of seed A, give it too; if your kit notes name a newer child of seed A whose card you lack, pass `--retire-child` for it; otherwise this set's index is stale"
        ),
    );
}

#[test]
fn m13a_create_sibling_collision_hot_addendum() {
    // The same child at the same seat and round on both cards is one key.
    let (s, id) = mint(&first(oh_hot()), DEV);
    let o = sib(oh_hot(), &s).with(&["--hot-on", &id]).run_in(DEV);
    code(&o, 2);
    has(&o, "collides with");
    has(
        &o,
        "if the hot device was lost, a new round does not help: drop `--hot-on` and let the search take a child above the floor (§7a)",
    );
    // A cold seat's collision carries no addendum.
    let (m, _) = mint(&Cr::new(MULTI), "");
    let o = sib(Cr::new(MULTI), &m).run();
    code(&o, 2);
    lacks(&o, "a new round does not help");
}

#[test]
fn m13a_create_own_card_question() {
    // S: a cheap-wallet-only card without fingerprints, so nothing can
    // confirm its parent. (With fingerprints a seat of letter A declares
    // seed A's own, which confirms the parent since journeys r8 J6 §4,
    // errata E58 Part C: `jf8_pr64_12_*`.)
    let (s, id) = mint(&first(oh_cheap()).with(&["--no-fingerprints"]), DEV);
    let i = child_entry(&first(oh_cheap()).run_in(DEV)).index;
    let t = || sib(rounds(oh_hot(), 1), &s);
    // "yes": the owner's own card, a history input.
    let o = t().run_in(&format!("yes\n{DEV}"));
    ok(&o);
    assert!(child_entry(&o).index > i);
    // FIX stdio contract D1: run off a terminal, so the question is not
    // printed (its answer above still took effect).
    lacks(
        &o,
        &format!("is set {id} your own card, with child 24/{i} of this seed A?"),
    );
    // "no": no history input, so the history refusal.
    let o = t().run_in(&format!("no\n{DEV}"));
    code(&o, 2);
    has(&o, "seed A's hot-child history is missing");
    // A card given with `--compromised` is not asked.
    let o = t().with(&["--compromised", &id]).run_in(DEV);
    ok(&o);
    lacks(&o, "your own card");
}

#[test]
fn m13a_create_print_unconfirmed_parent() {
    // S has no fingerprints: see `m13a_create_own_card_question`.
    let (s, id) = mint(&first(oh_cheap()).with(&["--no-fingerprints"]), DEV);
    let i = child_entry(&first(oh_cheap()).run_in(DEV)).index;
    // "no", with the attestation: the card raises only the floor.
    let o = first(sib(rounds(oh_hot(), 1), &s)).run_in(&format!("no\n{DEV}"));
    ok(&o);
    has(
        &o,
        &format!(
            "set {id}'s hot parent A is unconfirmed as this seed: its index {i} is used as a floor; pass its `--sibling-keys` to confirm. This card does not count as seed A's history: give your own newest card or `--retire-child`, or `--first-hot-child` only if seed A truly never issued a hot child"
        ),
    );
    assert!(child_entry(&o).index > i);
}

#[test]
fn m13a_create_noseat_parent_passphrase_twice() {
    let pw = "hot-parent-pw-m13a";
    let c = || first(oh_hot()).with(&["--passphrase", "1=-"]);
    let o = c().run_in(&format!("{pw}\n{pw}\n{pw}\n{DEV}"));
    ok(&o);
    let parent = mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &mr_codec::corpus_m10a::test_entropy(0, m13a_common::TAG, 32),
        pw,
    )
    .expect("seed");
    has(
        &o,
        &format!(
            "seed A, with its passphrase, has master fingerprint {}",
            parent.master_fingerprint()
        ),
    );
    assert!(!all(&o).contains(pw), "the passphrase is echoed");
    // A mismatch, or no second answer, refuses.
    let o = c().run_in(&format!("{pw}\n{pw}\nwrong-{pw}\n{DEV}"));
    code(&o, 1);
    has(&o, "typed a second time, differs from the one given");
    assert!(!all(&o).contains(pw), "the passphrase is echoed");
    let o = c().run_in(&format!("{pw}\n{pw}\n"));
    code(&o, 2);
    has(&o, "asks for it a second time on stdin");
    // A parent that fills a seat is not asked.
    let mut c = first(oh_cheap()).with(&["--passphrase", "1=-"]);
    let path = c.path(0);
    c.record_over
        .insert(0, record_of(&parent, &path, Network::Testnet));
    let o = c.run_in(&format!("{pw}\n{pw}\n{DEV}"));
    ok(&o);
    lacks(&o, "type it again");
    lacks(&o, "has master fingerprint");
}

#[test]
fn m13a_create_print_one_device() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let i = child_entry(&o).index;
    has(
        &o,
        &format!(
            "load child 24/{i} of seed A on a new or empty device, and on no other unless its own seed is backed up and it holds no other `mr` hot child; to serve several sets from one device, use `--hot-on`"
        ),
    );
    has(
        &o,
        "device Alice's phone: if an earlier line names this device, copy its children and sets into this one",
    );
    lacks(&o, "name of the device that will hold child 24/");
    // No name given: refused.
    let o = first(oh_hot()).run_in("");
    code(&o, 2);
    has(&o, "on stdin, and none was given");
    let o = first(oh_hot()).run_in("\n");
    code(&o, 2);
    has(
        &o,
        "mr: `create` asks for the name of the device that will hold child 24/",
    );
    has(&o, "on stdin, and none was given");
}

#[test]
fn m13a_create_print_reservation() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let i = child_entry(&o).index;
    let text = format!(
        "child 24/{i} of seed A must not already be in use by another wallet or node: indexes 0 … 15 of seed A's BIP-39 children are reserved for this hot seat"
    );
    has(&o, &text);
    assert!(at(&o, &text) < at(&o, "hot child: child 24/"));
}

#[test]
fn m13a_create_print_reserved_child_advice() {
    let o = first(oh_hot())
        .with(&["--bundle-account", "B:84:0"])
        .run_in(DEV);
    ok(&o);
    // Beside the reservation and every non-child entry.
    has(
        &o,
        "if its letter is already taken on the card, it cannot be named by letter: sweep that wallet to a new child at index 16 or higher whose letter is free, and back that one up",
    );
    has(
        &o,
        "B:84:0: covers seed B only, not its BIP-85 children: a child you use at any index, 0 … 15 included, needs its own entry by its own letter (`--accept-12-word N` for a 12-word child); a child in use at 0 … 15 whose letter is already taken on the card cannot be named: sweep it to a new child at index 16 or higher whose letter is free",
    );
}

#[test]
fn m13a_create_vec_r20i1_reservation_print() {
    // Spec §5c (r20 I1): child 24/0 of A has letter C here, which seat @2
    // takes, so the search takes i = 1, and the reservation comes before
    // the words.
    assert_eq!(
        seed_a()
            .bip85_child(ChildLength::Words24, 0)
            .expect("child")
            .letter(),
        2
    );
    let c = Cr::new("wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,B,C"])
        .hot_seat(3)
        .seeds_of(&[0, 1, 2])
        .with(&[
            "--hot",
            "@3",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    let o = c.run_in(DEV);
    ok(&o);
    assert_eq!(child_entry(&o).index, 1);
    has(&o, "A/24/1:86:0: child 24/1 of seed A");
    let r = at(&o, "child 24/1 of seed A must not already be in use");
    assert!(r < at(&o, "hot child: child 24/1"));
}

#[test]
fn m13a_create_print_child_nothing_else() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let i = child_entry(&o).index;
    has(&o, &format!("use child 24/{i} of seed A for nothing else"));
    has(
        &o,
        &format!("hot child: child 24/{i} of seed A, path m/83696968'/39'/0'/24'/{i}'"),
    );
}

#[test]
fn m13a_create_print_child_parent_passphrase() {
    // The spec's line for a parent given with a passphrase; one given
    // without is named so (errata E53 R3-5, journey J6 N1).
    let pw = "hot-parent-pw-m13a";
    let o = first(oh_hot())
        .with(&["--passphrase", "1=-"])
        .run_in(&format!("{pw}\n{pw}\n{pw}\n{DEV}"));
    ok(&o);
    has(
        &o,
        "this child is derived from seed A with its passphrase: the same seed with another passphrase gives another child",
    );
    // Spec PR 49 (6): the §5c tail names the exposure and the rerun, no
    // "stop", exit 0.
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    has(
        &o,
        "this child is derived from seed A with no passphrase: if seed A has one, anyone holding seed A's words or plate can derive this child without it: rerun with `--passphrase` for the child of seed A with its passphrase, a child the passphrase guards; the same seed with a passphrase gives another child",
    );
    lacks(&o, "stop and give it");
}

#[test]
fn m13a_create_print_entry_child() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let e = child_entry(&o);
    let l = (b'A' + e.child_letter) as char;
    has(
        &o,
        &format!(
            "  A/24/{i}:86:0: child 24/{i} of seed A, letter {l}, with no passphrase of its own",
            i = e.index
        ),
    );
}

/// The child's account 0 at `p`.
fn account(o: &std::process::Output, p: Purpose) -> mr_codec::export::Account {
    let e = child_entry(o);
    let child = seed_a()
        .bip85_child(ChildLength::Words24, u32::from(e.index))
        .expect("child");
    mr_codec::export::account(&child, p, 0, Network::Testnet).expect("account")
}

#[test]
fn m13a_create_print_cheap_wallet_addresses() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let a86 = account(&o, Purpose::Bip86);
    has(&o, &a86.descriptors[0]);
    let mut want = Vec::new();
    for p in [
        Purpose::Bip86,
        Purpose::Bip84,
        Purpose::Bip49,
        Purpose::Bip44,
    ] {
        want.push(format!(
            "{} (BIP {})",
            account(&o, p).first_address,
            p.number()
        ));
    }
    has(
        &o,
        &format!("  first receive address of account 0: {}", want.join(", ")),
    );
    has(
        &o,
        &format!("  the hot child's master fingerprint: {}", a86.fingerprint),
    );
}

#[test]
fn m13a_create_print_hot_device_check() {
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    let a = |p| account(&o, p).first_address;
    has(&o, "closing checklist:");
    has(
        &o,
        &format!(
            "  - before the first deposit to the cheap hot wallet, check that the hot device's first receive address is one of {} (BIP 86), {} (BIP 84), {} (BIP 49) or {} (BIP 44), and, if the app shows it, that its master fingerprint is {}; a match with any of the four is fine, since `export` scans account 0 at all four purposes (§3); no match means another account or another seed: fix that before any deposit, since `export` scans no other account",
            a(Purpose::Bip86),
            a(Purpose::Bip84),
            a(Purpose::Bip49),
            a(Purpose::Bip44),
            account(&o, Purpose::Bip86).fingerprint
        ),
    );
}

#[test]
fn m13a_create_print_seed_count_groups() {
    // Seeds A and B and the hot child: three.
    let o = first(oh_hot()).run_in(DEV);
    ok(&o);
    has(
        &o,
        "seed count: 3 seeds, the hot child included, toward the 16 an heir gives `export` at once",
    );
    lacks(&o, "once per group of at most 16 seeds");
}

#[test]
fn m13a_create_print_history_sibling() {
    let (s, id) = mint(&first(oh_hot()), DEV);
    let o = sib(rounds(oh_hot(), 1), &s).run_in(DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "set {id} given as seed A's hot-child history. If you are moving from it, follow the order of a move: engrave, then every kit with `verify --digest` and `verify --keys`, then sweep, then keep its card, its plates and its extra plates until `mr export` on it finds nothing"
        ),
    );
    let o = sib(rounds(oh_hot(), 1), &s)
        .with(&["--compromised", &id])
        .run_in(DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "set {id} is compromised: move every funded member by §7a (deadline: its hot path's opening, or now when that path is open already)"
        ),
    );
    lacks(&o, "given as seed A's hot-child history");
}

#[test]
fn m13a_create_hot_child_sibling_letter_warn() {
    // The hot child's letter (C, child 24/0 of A) is the seat letter of a
    // 2-of-3 of other seeds whose TLV decides it is another seed.
    let mut m = Cr::new(MULTI);
    m.owners = (0..3).map(|j| SeedSpec::tag(j, "other")).collect();
    let (card, id) = mint(&m, "");
    let o = first(sib(rounds(oh_hot(), 1), &card)).run_in(DEV);
    ok(&o);
    assert_eq!(child_entry(&o).index, 0);
    has(
        &o,
        &format!(
            "hot child 24/0 has letter C, which set {id} uses for seat @2 with another seed: an heir holding both may hold two seeds of letter C; letters should stay distinct across every seed the heir holds together"
        ),
    );
    // Without that card's fingerprints nothing decides: the letter-only
    // line of the cross-card guardrail instead.
    let m = m.with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]);
    let (card, id) = mint(&m, "");
    let o = first(sib(rounds(oh_hot(), 1), &card)).run_in(DEV);
    ok(&o);
    lacks(&o, "with another seed: an heir holding both");
    has(
        &o,
        &format!(
            "the hot child's letter C fills set {id}'s seat @2: if that seat's seed is this child's words, stop, since the hot device's loss would compromise set {id} (§7a)"
        ),
    );
}

#[test]
fn m13a_create_print_crosscard_impossible() {
    // Spec §5c, §9 Q39: an md1 sibling on other paths, without
    // fingerprints. A run without `--hot-child` has no hot child and no
    // print, with or without seeds; a run with one lists the md1's seats.
    let m = Cr::new(MULTI).with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]);
    let o = m.run();
    ok(&o);
    let ls = lines(&o);
    let at_md1 = ls
        .iter()
        .position(|l| l == "(0, 0) md1 card:")
        .expect("md1");
    let md1: Vec<String> = ls[at_md1 + 1..]
        .iter()
        .take_while(|l| l.starts_with("  md1"))
        .map(|l| l.trim().to_owned())
        .collect();
    let head = "the cross-card hot/cold check was not possible for md1 ";
    let o = sib(rounds(Cr::new(MULTI), 1), &md1.join(" ")).run();
    ok(&o);
    lacks(&o, "was not possible");
    let o = sib(rounds(Cr::new(MULTI), 1), &md1.join(" "))
        .seeds_of(&[0, 1, 2])
        .run();
    ok(&o);
    lacks(&o, "was not possible");
    // With `--hot-child`: one line naming the md1's three seats.
    let o = first(sib(rounds(oh_hot(), 1), &md1.join(" "))).run_in(DEV);
    ok(&o);
    let printed: Vec<String> = lines(&o)
        .into_iter()
        .filter(|l| l.starts_with(head))
        .collect();
    assert_eq!(printed.len(), 1, "in:\n{}", all(&o));
    assert!(
        printed[0].ends_with(
            "'s seats @0, @1 and @2: no fingerprints and no `--sibling-keys` tie them to the hot child (§5c)"
        ),
        "in:\n{}",
        all(&o)
    );
}

#[test]
fn hot_cold_consent_help_states_card_boundary() {
    for command in ["create", "upgrade"] {
        let o = run_with_stdin(&[command.to_owned(), "--help".to_owned()], "");
        code(&o, 0);
        let text = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            text.contains(
                "This check covers this card only. Compare the other live cards separately"
            ),
            "{command} help does not identify the scope of consent"
        );
    }
}

#[test]
fn m13a_create_flag_hot_cold_seed() {
    // Spec §5c (r52 M-5): seeds A on @0 and B on @1; @0 alone spends after
    // 144 blocks and sits in the quorum {@0, @1}.
    let c = || Cr::new("wsh(and_v(v:pk(@0),or_d(pk(@1),older(144))))").seeds_of(&[0, 1]);
    let o = c().run();
    code(&o, 8);
    has(
        &o,
        "seat @0's seed alone spends after 144 blocks (21 to 27 hours), and the same seed sits in a multi-key quorum at seat @0: whoever holds its device holds that quorum key too; pass `--hot-cold-seed` to accept",
    );
    let o = c().with(&["--hot-cold-seed"]).run();
    ok(&o);
    has(
        &o,
        "`--hot-cold-seed`: seat @0's seed alone spends after 144 blocks (21 to 27 hours)",
    );
}

/// Spec §5c r21 I3's tap tree with `--hot @1`: `pk(@1)` spends now.
fn r21(roles: &[&str]) -> Cr {
    Cr::new("tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})")
        .with(&["--delta-blocks", "52560"])
        .roles(roles)
        .hot_seat(1)
        .seeds_of(&[0, 2])
        .with(&[
            "--hot",
            "@1",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
}

#[test]
fn m13a_create_flag_heir_holds_hot_path() {
    let roles = ["alice=creator:A", "bob=heir:C,hot"];
    let o = r21(&roles).run_in(DEV);
    code(&o, 8);
    has(
        &o,
        "heir bob's kit would spend deposits at slot 0 today through the hot child: rerun with `--heir-holds-hot-path` to hand it the hot path, or drop `hot`",
    );
    let o = r21(&roles).with(&["--heir-holds-hot-path"]).run_in(DEV);
    ok(&o);
}

#[test]
fn m13a_create_print_heir_holds_hot_path_hands() {
    let roles = ["alice=creator:A", "bob=heir:C,hot", "dave=heir:C,hot"];
    let o = r21(&roles).with(&["--heir-holds-hot-path"]).run_in(DEV);
    ok(&o);
    has(&o, "`--heir-holds-hot-path` hands the hot path to heir bob");
    has(
        &o,
        "`--heir-holds-hot-path` hands the hot path to heir dave",
    );
    lacks(&o, "is not needed here");
}

#[test]
fn m13a_create_heir_holds_hot_path_not_needed() {
    // Spec §5c (r41 I-1): the hot branch opens at 1,300,000, so the rerun
    // passes and the flag is not needed.
    let c = Cr::new(
        "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
    )
    .with(&["--delta-blocks", "52560"])
    .roles(&["alice=creator:A", "bob=heir:C,hot"])
    .hot_seat(1)
    .seeds_of(&[0, 2])
    .with(&["--hot", "@1", "--hot-child", "A:24", "--first-hot-child", "A"]);
    let o = c.clone().with(&["--heir-holds-hot-path"]).run_in(DEV);
    ok(&o);
    has(&o, "`--heir-holds-hot-path` is not needed here");
    let o = c.run_in(DEV);
    ok(&o);
    lacks(&o, "is not needed here");
    // A run the every-seat rule refuses prints no "not needed".
    let o = first(oh_hot().roles(&["alice=creator:A", "bob=heir:B,hot"]))
        .with(&["--heir-holds-hot-path"])
        .run_in(DEV);
    code(&o, 2);
    has(&o, "heir bob's kit would hold every seat");
    lacks(&o, "is not needed here");
}

#[test]
fn m13a_create_vec_bundle_entry_order() {
    // Spec §3: `--hot-child A:24 --bundle-account A:84:0 --bundle-card X`
    // writes kind-0 X, then A:84:0, then the child entry.
    let mut x = Cr::new(MULTI);
    x.owners = (0..3).map(|j| SeedSpec::tag(j, "other")).collect();
    let x = rounds(x, 1);
    let (xcard, xid) = mint(&x, "");
    let o = first(oh_hot())
        .with(&["--bundle-account", "A:84:0", "--bundle-card", &xcard])
        .run_in(DEV);
    ok(&o);
    let c = minted(&o, Network::Testnet);
    let b = c.header.bundle.clone().expect("a bundle list");
    assert_eq!(b.len(), 3);
    assert!(
        matches!(b[0], BundleEntry::Card { set_id_prefix } if format!("{set_id_prefix:08x}") == xid[..8])
    );
    assert!(matches!(
        b[1],
        BundleEntry::Account {
            seed: AccountSeed::Letter {
                letter: 0,
                child: None
            },
            purpose: Purpose::Bip84,
            account: 0
        }
    ));
    assert!(matches!(
        b[2],
        BundleEntry::Account {
            seed: AccountSeed::Letter { child: Some(_), .. },
            ..
        }
    ));
}

#[test]
fn m13a_create_seat_prints_typed_beside() {
    // Typed @1 is stored @0: the hot/cold refusal names both.
    let o = Cr::new("wsh(and_v(v:pk(@1),or_d(pk(@0),older(144))))")
        .seeds_of(&[0, 1])
        .run();
    code(&o, 8);
    has(
        &o,
        "seat @0 (typed @1)'s seed alone spends after 144 blocks (21 to 27 hours)",
    );
    // Typed @1 is stored @0 and the hot seat: the kit and plate lines.
    let c = Cr::new("wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:B", "bob=heir:A"])
        .hot_seat(1)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@1",
            "--hot-child",
            "B:24",
            "--first-hot-child",
            "B",
        ]);
    let o = c.run_in(DEV);
    ok(&o);
    has(&o, "kit bob: the mk1 plate of hot seat @0 (typed @1)");
    has(&o, "  mk1 plates: seat @0 (typed @1)");
    lacks(&o, "hot seat @0:");
}
