//! M13b stage 5: `mr upgrade`'s hot child (spec §5c "Hot seat and hot
//! wallet", "Listing `hot`", §7 `upgrade`): the hot flags as in `create`,
//! the hot seat's key checked against the md1's, the `hot` rerun at epoch 0
//! and at the first receivable epoch (the r21 I3 upgrade vector), and the
//! shared parent letter (the r24 M1 vector).
//!
//! Every seed is a public test seed (see `m13a_common`); the child's words
//! go to stderr's seed-print channel only.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{Cr, card_strings, line_starting, lines, minted, ok, record_of};
use m13b_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// The r21 I3 template (spec §5c).
const R21I3: &str = "tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})";

/// The r21 I3 tip: height 1,270,000 at a time extrapolated at 600 s a
/// block from this release's testnet anchor.
fn r21_tip() -> (i64, i64) {
    let a = mr_codec::tip::anchor(Network::Testnet).unwrap();
    (1_270_000, a.time + (1_270_000 - a.height) * 600)
}

/// The r21 I3 md1 upgraded: seats A, the hot child of A, H; `--hot @1
/// --hot-child A:24 --first-hot-child A`, Δ 65,536, tip 1,270,000.
fn r21(roles: &[&str]) -> Up {
    let mut u = Up::new(R21I3);
    u.owners[2] = SeedSpec::tag(7, m13b_common::TAG);
    u.tip = r21_tip();
    let parent = u.owners[0].clone();
    u.hot(1, parent).roles(roles)
}

/// Seed A (the parent).
fn seed_a() -> SeedSpec {
    SeedSpec::tag(0, m13b_common::TAG)
}

/// The owner-heir md1 whose `@0` is the hot child of seed A (which fills
/// no seat): `--hot @0 --hot-child A:24 --first-hot-child A --seeds A`,
/// roles alice (A) and bob (B).
fn oh_hot() -> Up {
    Up::new(OH)
        .hot(0, seed_a())
        .roles(&["alice=creator:A", "bob=heir:B"])
}

/// The first index above `i` whose child of seed A has a letter free on
/// the owner-heir md1 (neither A nor B).
fn next_free(i: u32) -> u32 {
    let a = seed_a().seed().unwrap();
    (i + 1..)
        .find(|&k| {
            let l = a
                .bip85_child(mr_codec::header::ChildLength::Words24, k)
                .unwrap()
                .letter();
            l != 0 && l != 1
        })
        .unwrap()
}

/// The owner-heir md1 with `@0` at child 24/`index` of seed A.
fn oh_hot_at(index: u32) -> Up {
    let mut u = oh_hot();
    u.hot.as_mut().unwrap().index = index;
    u
}

/// `u` without `--seat-map`, the seeds A and B giving the letters: an md1
/// whose hot seat holds another child than the search's is refused by the
/// hot-seat check, not by the seat map's letter for it.
fn no_map(mut u: Up) -> Up {
    u.seat_map_off = true;
    let b = seeds_arg(&[&u.owners[1]]);
    u.with(&["--seeds", &b])
}

/// A minted `create` card (the owner-heir preset, `--hot @0 --hot-child
/// A:24 --first-hot-child A`, rounds 1 so its paths are its own): its
/// strings as one value, and its set id. Its child is the one the
/// owner-heir md1's search takes.
fn create_sibling() -> (String, String) {
    let mut c = Cr::preset("owner-heir");
    c.owners = vec![seed_a(), SeedSpec::tag(1, m13b_common::TAG)];
    let mut c = c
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
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    let o = c.run_in(DEV);
    ok(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    (card_strings(&o).join(" "), id)
}

/// `--sibling <card>` in place of the default attestation, and no
/// `--first-hot-child` (the card is the history input).
fn sib(mut u: Up, card: &str) -> Up {
    u.sibling = vec!["--sibling".into(), card.into()];
    u.hot.as_mut().unwrap().flags = false;
    let p = seeds_arg(&[&seed_a()]);
    u.with(&["--hot", "@0", "--hot-child", "A:24", "--seeds", &p])
}

/// The child entry's index on a minted card.
fn child_index(o: &std::process::Output) -> u32 {
    use mr_codec::header::{AccountSeed, BundleEntry};
    let c = minted(o, Network::Testnet);
    c.header
        .bundle
        .iter()
        .flatten()
        .find_map(|e| match e {
            BundleEntry::Account {
                seed: AccountSeed::Letter { child: Some(c), .. },
                ..
            } => Some(u32::from(c.index)),
            _ => None,
        })
        .expect("a child entry")
}

#[test]
fn m13b_upgrade_vec_r21i3_hot_rerun() {
    // Spec §5c "Upgrade vector" (r39 I-1).
    let warn = "warning: heir bob: the heir's kit spends the funds at (0, 0) today: sweep them";
    let hands = "`--heir-holds-hot-path` hands the hot path to heir bob";
    // Without the flag: refused at the first receivable epoch, naming it.
    let o = r21(&["alice=creator:A", "bob=heir:H,hot"]).run_in(DEV);
    code(&o, 8);
    has(
        &o,
        "heir bob's kit would spend deposits at slot 0 today through the hot child: rerun with `--heir-holds-hot-path` to hand it the hot path, or drop `hot`",
    );
    lacks(&o, "card:");
    // With it: admitted, epoch 0 only warns; Bob's kit holds seed H and
    // the child's own plate, and its note lists slot 0.
    let o = r21(&["alice=creator:A", "bob=heir:H,hot"])
        .with(&["--heir-holds-hot-path"])
        .run_in(DEV);
    ok(&o);
    has(&o, warn);
    has(&o, hands);
    lacks(&o, "is not needed here");
    let l = lines(&o);
    let bob = l
        .iter()
        .position(|x| x == "kit bob (heir):")
        .expect("kit bob");
    assert!(
        l[bob..]
            .iter()
            .take(12)
            .any(|x| x.starts_with("  ms1 plates: seed H, hot child 24/")),
        "{}",
        all(&o)
    );
    // bob's card is sealed by default (spec PR 31, §5c L6790): the
    // listing gains the bag's three lines and the notes the passphrase
    // note and (FI-10) the seed rehearsal line, so the note sits further
    // down.
    assert!(
        l[bob..]
            .iter()
            .take(17)
            .any(|x| x.contains("this kit's hot child spends the hot path at slot 0")),
        "{}",
        all(&o)
    );
    // Without `hot`: the epoch-0 warning alone, no flag needed.
    let o = r21(&["alice=creator:A", "bob=heir:H"]).run_in(DEV);
    ok(&o);
    has(&o, warn);
    lacks(&o, hands);
}

#[test]
fn m13b_upgrade_vec_r24m1_shared_parent_letter() {
    // Spec §5c (r24 M1): the shared-letter BIP 48 card (A, C1, C2), its
    // seats @0 and @1 keyed by the md1, upgraded with `--seeds A,C1 --keys
    // @2=<C2 record> --hot-child C:24`: refused although only C1 is given.
    let mut u = Up::new(MULTI);
    u.owners = vec![
        SeedSpec::tag(0, m13b_common::TAG),
        SeedSpec::tag(2, "m13b-c1"),
        SeedSpec::tag(2, "m13b-c2"),
    ];
    u.paths = Paths::Shared;
    u.keyed = vec![0, 1];
    let fp = |i: u8| u.seed(i).master_fingerprint();
    u.roles = Some(vec![
        format!("alice=creator:A,C#{}", fp(1)),
        format!("bob=cosigner:C#{}", fp(2)),
    ]);
    let seeds = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let text = "seeds of letter C are told apart only by fingerprint, and the hot entry names its parent by letter: choose a parent whose letter no other seed has";
    let o = u
        .clone()
        .with(&[
            "--seeds",
            &seeds,
            "--hot-child",
            "C:24",
            "--first-hot-child",
            "C",
        ])
        .run_in(DEV);
    code(&o, 2);
    has(&o, text);
    lacks(&o, "card:");
    // Seed A names one seed: the cheap hot wallet is issued.
    let o = u
        .with(&[
            "--seeds",
            &seeds,
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
        .run_in(DEV);
    ok(&o);
    lacks(&o, text);
}

#[test]
fn m13b_upgrade_flag_hot_child() {
    // `--hot-child A:24` alone: the cheap hot wallet, seed A on seat @0.
    let u = Up::new(OH).roles(&["alice=creator:A", "bob=heir:B"]);
    let a = seeds_arg(&[&u.owners[0]]);
    let o = u
        .clone()
        .with(&[
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--seeds",
            &a,
        ])
        .run_in(DEV);
    ok(&o);
    let i = child_index(&o);
    let child = u
        .seed(0)
        .bip85_child(mr_codec::header::ChildLength::Words24, i)
        .unwrap();
    assert!(
        !out(&o).contains(child.words_text().as_str()),
        "stdout carries the words"
    );
    assert!(err(&o).contains(child.words_text().as_str()));
    // Without the parent's seed: refused.
    let o = u
        .with(&["--hot-child", "A:24", "--first-hot-child", "A"])
        .run_in(DEV);
    code(&o, 2);
    lacks(&o, "card:");
}

#[test]
fn m13b_upgrade_flag_hot() {
    // The md1's `@0` is the child the search takes: issued, the child's
    // letter on the seat map, its words on stderr only.
    let u = oh_hot();
    let o = u.run_in(DEV);
    ok(&o);
    let child = u.seed(0);
    assert_eq!(child_index(&o), u.hot.as_ref().unwrap().index);
    assert_eq!(
        minted(&o, Network::Testnet).seat_letters,
        vec![child.letter(), 1]
    );
    assert!(!out(&o).contains(child.words_text().as_str()));
    // A `--keys @0=` for the hot seat must be the child's.
    let mut k = oh_hot();
    k.no_key.clear();
    ok(&k.run_in(DEV));
    let mut k = oh_hot();
    k.no_key.clear();
    k.record_over.insert(
        0,
        record_of(
            &seed_a().seed().unwrap(),
            &k.path(0).to_string(),
            Network::Testnet,
        ),
    );
    let o = k.run_in(DEV);
    code(&o, 2);
    has(&o, "the hot seat's key is the child's");
    // An md1 whose hot seat holds another child: refused, by its declared
    // fingerprint (errata E48) …
    let other = oh_hot_at(next_free(u.hot.as_ref().unwrap().index));
    let o = no_map(other.clone()).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "`@0`, the hot seat: the md1 card declares master fingerprint",
    );
    has(&o, "`upgrade` keeps the md1's keys");
    lacks(&o, "card:");
    // … by its xpub on a keyed md1 without fingerprints …
    let mut keyed = other.clone();
    keyed.keyed = vec![0];
    keyed.md1_fps = false;
    let o = no_map(keyed).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "`@0`, the hot seat: the md1 card carries this seat's xpub, and it is not hot child 24/",
    );
    // … and by the witness otherwise.
    let mut bare = other;
    bare.md1_fps = false;
    let o = no_map(bare).run_in(DEV);
    code(&o, 1);
    lacks(&o, "card:");
    // `--hot` without `--hot-child` is a usage error; `--hot @5` names no
    // placeholder.
    let o = Up::new(OH).with(&["--hot", "@0"]).run();
    code(&o, 64);
    has(&o, "--hot-child <letter:12|24>");
    let mut f = oh_hot();
    f.hot.as_mut().unwrap().flags = false;
    let a = seeds_arg(&[&seed_a()]);
    let o = f
        .with(&[
            "--hot",
            "@5",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--seeds",
            &a,
        ])
        .run_in(DEV);
    code(&o, 2);
    has(&o, "`--hot @5`");
}

#[test]
fn m13b_upgrade_flag_first_hot_child() {
    // No history input: refused.
    let mut u = oh_hot();
    u.hot.as_mut().unwrap().flags = false;
    let a = seeds_arg(&[&seed_a()]);
    let o = u
        .clone()
        .with(&["--hot", "@0", "--hot-child", "A:24", "--seeds", &a])
        .run_in(DEV);
    code(&o, 2);
    has(&o, "seed A's hot-child history is missing");
    // With it: issued, and its kit note.
    let o = oh_hot().run_in(DEV);
    ok(&o);
    has(&o, "seed A's first hot child, 24/");
    // Without `--hot-child`: refused.
    let o = Up::new(OH).with(&["--first-hot-child", "A"]).run();
    code(&o, 64);
    has(
        &o,
        "`--first-hot-child A` needs `--hot-child A:WORDS` (WORDS: 12 or 24)",
    );
}

#[test]
fn m13b_upgrade_flag_retire_child() {
    // `--retire-child A/24/<i>` raises the floor above the md1's child: the
    // search takes the next one, which the md1 does not carry.
    let i = oh_hot().hot.unwrap().index;
    let mut u = oh_hot();
    u.hot.as_mut().unwrap().flags = false;
    let a = seeds_arg(&[&seed_a()]);
    let base = u.with(&["--hot", "@0", "--hot-child", "A:24", "--seeds", &a]);
    let o = no_map(base)
        .with(&["--retire-child", &format!("A/24/{i}")])
        .run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "`@0`, the hot seat: the md1 card declares master fingerprint",
    );
    // An md1 carrying the next child: issued.
    let mut next = oh_hot_at(next_free(i));
    next.hot.as_mut().unwrap().flags = false;
    let o = next
        .with(&["--hot", "@0", "--hot-child", "A:24", "--seeds", &a])
        .with(&["--retire-child", &format!("A/24/{i}")])
        .run_in(DEV);
    ok(&o);
    has(
        &o,
        &format!(
            "indexes ≤ {i} of seed A's children, both lengths, skipped: at or below child 24/{i} named by `--retire-child`"
        ),
    );
    // Without `--hot-child`: refused.
    let o = Up::new(OH).with(&["--retire-child", "A/24/0"]).run();
    code(&o, 2);
    has(&o, "`--retire-child A/24/0` needs `--hot-child`");
}

#[test]
fn m13b_upgrade_flag_hot_on() {
    // The md1's hot device is also set S's: `--hot-on S` takes S's child,
    // the md1's.
    let (s, id) = create_sibling();
    let o = sib(oh_hot(), &s).with(&["--hot-on", &id]).run_in(DEV);
    ok(&o);
    assert_eq!(child_index(&o), oh_hot().hot.unwrap().index);
    let v = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    // Spec PR 63 (10)(b): no device line; the note in its place.
    has(
        &o,
        &format!(
            "child 24/{0} of seed A is already on a device: load nothing; add set {v} to each device line in your kit notes that lists child 24/{0} of seed A",
            child_index(&o)
        ),
    );
    lacks(&o, "device Alice's phone");
    // Without it the search takes a new child above S's, which the md1
    // does not carry.
    let o = no_map(sib(oh_hot(), &s)).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "`@0`, the hot seat: the md1 card declares master fingerprint",
    );
    // `--hot-on` of a card not given: refused.
    let o = oh_hot().with(&["--hot-on", "0123456789abcdef"]).run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "`--hot-on 0123456789abcdef` names a card that is not given",
    );
}

#[test]
fn m13b_upgrade_flag_compromised() {
    // S is compromised: the search skips its child, and the md1 carrying
    // the next one is issued with the §7a advice.
    let (s, id) = create_sibling();
    let i = oh_hot().hot.unwrap().index;
    let o = sib(oh_hot_at(next_free(i)), &s)
        .with(&["--compromised", &id])
        .run_in(DEV);
    ok(&o);
    assert!(child_index(&o) > i);
    has(
        &o,
        &format!(
            "set {id} is compromised: move every funded member by §7a (deadline: its hot path's opening, or now when that path is open already)"
        ),
    );
    // `--hot-on` of it: refused.
    let o = sib(oh_hot(), &s)
        .with(&["--compromised", &id, "--hot-on", &id])
        .run_in(DEV);
    code(&o, 2);
    has(
        &o,
        &format!("set {id} is compromised: its hot child is the thief's key"),
    );
    // Without `--hot-child`: refused.
    let mut u = Up::new(OH);
    u.sibling = vec!["--sibling".into(), s.clone()];
    let o = u.with(&["--compromised", &id]).run();
    code(&o, 2);
    has(&o, "needs `--hot-child` in `create` and `upgrade`");
}

#[test]
fn m13b_upgrade_flag_hot_cold_seed() {
    // Spec §5c (r52 M-5): @0 alone spends after 144 blocks and sits in the
    // quorum {@0, @1}.
    let u = Up::new("wsh(and_v(v:pk(@0),or_d(pk(@1),older(144))))");
    let s = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let o = u.clone().with(&["--seeds", &s]).run();
    code(&o, 8);
    has(&o, "pass `--hot-cold-seed` to accept");
    let o = u.with(&["--seeds", &s, "--hot-cold-seed"]).run();
    ok(&o);
    has(
        &o,
        "`--hot-cold-seed`: seat @0's seed alone spends after 144 blocks (21 to 27 hours)",
    );
}

#[test]
fn m13b_upgrade_flag_heir_holds_hot_path() {
    // The r21 I3 upgrade: refused without it, admitted with it (the vector
    // row checks the prints).
    let roles = ["alice=creator:A", "bob=heir:H,hot"];
    code(&r21(&roles).run_in(DEV), 8);
    ok(&r21(&roles).with(&["--heir-holds-hot-path"]).run_in(DEV));
    // Epoch 0 decides (r39 I-1): the hot branch is past the tip at epoch 0
    // and bob's own opens 50,000 blocks after it.
    let t = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1240000)),and_v(v:pk(@2),after(1300000))}})";
    let at = |t: &str| {
        let mut u = Up::new(t);
        u.owners[2] = SeedSpec::tag(7, m13b_common::TAG);
        u.tip = (1_250_000, r21_tip().1 - 20_000 * 600);
        u.hot(1, seed_a()).roles(&roles)
    };
    let o = at(t).run_in(DEV);
    code(&o, 8);
    has(
        &o,
        "rerun with `--heir-holds-hot-path` to hand it the hot path",
    );
    let o = at(t).with(&["--heir-holds-hot-path"]).run_in(DEV);
    ok(&o);
    has(&o, "`--heir-holds-hot-path` hands the hot path to heir bob");
    // Neither epoch fires: not needed.
    let t = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})";
    let o = at(t).with(&["--heir-holds-hot-path"]).run_in(DEV);
    ok(&o);
    has(&o, "`--heir-holds-hot-path` is not needed here");
}

/// A minted `create` card like [`create_sibling`], its child `A:<words>`,
/// at `rounds`, with `sibling` given (its history input, so no
/// `--first-hot-child`) or, with none, `--first-hot-child A`: its strings
/// as one value, its set id and its child's index.
fn create_card(words: u32, rounds: u32, sibling: Option<&str>) -> (String, String, u32) {
    let mut c = Cr::preset("owner-heir");
    c.owners = vec![seed_a(), SeedSpec::tag(1, m13b_common::TAG)];
    let child = format!("A:{words}");
    let mut c = c
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", &child]);
    match sibling {
        Some(s) => c.sibling = vec!["--sibling".into(), s.into()],
        None => c = c.with(&["--first-hot-child", "A"]),
    }
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, rounds);
    }
    let o = c.run_in(DEV);
    ok(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    (card_strings(&o).join(" "), id, child_index(&o))
}

/// The `upgrade` remedy of the `--hot-on` floor refusals (review M13b r10
/// n-1): the md1's hot child is fixed, so no search takes a new one.
const HOT_ON_UPGRADE_TAIL: &str = "cannot serve a new set; `upgrade` keeps the md1's hot child, so this md1 cannot be upgraded on that device: move its funds with `create`, whose search takes a new child";

#[test]
fn m13b_fold_r10_hot_on_newer_child_upgrade_remedy() {
    // Review r10 n-1: `--hot-on S` in `upgrade` beside a card T of a newer
    // child of seed A: refused, and the remedy is `upgrade`'s (the md1's
    // child is fixed), not "let the search take a new child".
    let (s, id) = create_sibling();
    let i = oh_hot().hot.unwrap().index;
    let (t, tid, ti) = create_card(24, 2, Some(&s));
    assert!(ti > i, "T's child is newer");
    let mut u = sib(oh_hot(), &s).with(&["--hot-on", &id]);
    u.sibling.extend(["--sibling".into(), t]);
    let o = u.run_in(DEV);
    code(&o, 2);
    lacks(&o, "card:");
    has(
        &o,
        &format!(
            "set {tid}'s hot child 24/{ti} is newer than set {id}'s hot child 24/{i}: set {id}'s device is not seed A's newest hot device and {HOT_ON_UPGRADE_TAIL}"
        ),
    );
    lacks(&o, "let the search take a new child");
}

#[test]
fn m13b_fold_r10_hot_on_shares_index_upgrade_remedy() {
    // Review r10 n-1: `--hot-on S` in `upgrade` beside a card T of seed A's
    // 12-word child at S's index: refused with `upgrade`'s remedy.
    let (s, id) = create_sibling();
    let i = oh_hot().hot.unwrap().index;
    let (t, tid, ti) = create_card(12, 2, None);
    assert_eq!(ti, i, "T's 12-word child shares S's index");
    let mut u = sib(oh_hot(), &s).with(&["--hot-on", &id]);
    u.sibling.extend(["--sibling".into(), t]);
    let o = u.run_in(DEV);
    code(&o, 2);
    lacks(&o, "card:");
    has(
        &o,
        &format!(
            "set {tid}'s hot child 12/{i} shares index {i} with set {id}'s hot child 24/{i}: set {id}'s device is not seed A's newest hot device and {HOT_ON_UPGRADE_TAIL}"
        ),
    );
    lacks(&o, "let the search take a new child");
}

#[test]
fn m13b_upgrade_accept_disproved_needs_first_hot_child() {
    let u = Up::new(OH).roles(&["alice=creator:A", "bob=heir:B"]);
    let a = seeds_arg(&[&u.owners[0]]);
    let o = u
        .with(&[
            "--hot-child",
            "A:24",
            "--accept-disproved-card",
            "0123456789abcdef",
            "--seeds",
            &a,
        ])
        .run_in(DEV);
    code(&o, 2);
    has(
        &o,
        "mr: `--accept-disproved-card 0123456789abcdef` needs `--first-hot-child`",
    );
    lacks(&o, "card:");
}

#[test]
fn m13b_upgrade_accept_disproved_card() {
    // Seed A of another tag disproves the create card's child entry A/24/0.
    let (card, id) = create_sibling();
    let other = SeedSpec::tag(0, "s2other");
    let mk = |extra: &[&str]| {
        let mut u = Up::new(OH)
            .hot(0, other.clone())
            .roles(&["alice=creator:A", "bob=heir:B"]);
        u.sibling = vec!["--sibling".into(), card.clone()];
        u.hot.as_mut().unwrap().flags = false;
        let p = seeds_arg(&[&other]);
        u.with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--seeds",
            &p,
        ])
        .with(extra)
        .run_in(DEV)
    };
    let o = mk(&[]);
    code(&o, 8);
    lacks(&o, "card:");
    ok(&mk(&["--accept-disproved-card", &id]));
}

/// Errata E157, *Two sources*: at the hot seat too the card and its
/// `mk encode` line state the md1's parent fingerprint, or the line the hot
/// child's where the md1 states none; two known ones that differ are named.
#[test]
fn upgrade_hot_seat_prints_the_md1_cards_parent() {
    let u = oh_hot().fully_keyed();
    let key = u.xpub(0);
    let own = key.parent_fingerprint.to_bytes();
    let (none, other) = ([0; 4], [0x0b, 0xad, 0xca, 0xfe]);
    for (md1, printed, warns) in [(own, own, 0), (none, own, 0), (other, other, 1)] {
        let mut d = u.descriptor();
        d.tlv.pubkeys.as_mut().expect("a Pubkeys TLV")[0]
            .1
            .parent_fingerprint = md1;
        let mut args = u.args();
        args.splice(1..1 + u.md1().len(), md1_strings(&d));
        let o = crate::m13a_common::run_with_stdin(&args, DEV);
        code(&o, 0);
        let keys = minted(&o, Network::Testnet)
            .descriptor()
            .tlv
            .pubkeys
            .clone();
        assert_eq!(keys.expect("a Pubkeys TLV")[0].1.parent_fingerprint, md1);
        let (stdout, stderr) = (
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr),
        );
        for p in [own, none, other] {
            let mut x = key;
            x.parent_fingerprint = p.into();
            let line = format!("mk encode --xpub {x}");
            assert_eq!(stdout.contains(&line), p == printed, "{md1:?} {p:?}");
        }
        let want = format!(
            "warning: seat @0: the md1 card states the parent fingerprint 0badcafe, the hot child's key states {}: the key and the addresses are the same, but only one of the two xpub texts is the signer's own: compare them with the signer; the md1 card's is used; if the signer shows the other one, make the md1 card again with the signer's own xpub before you engrave",
            key.parent_fingerprint
        );
        assert_eq!(stderr.lines().filter(|l| *l == want).count(), warns);
        assert_eq!(
            stderr.matches("states the parent fingerprint").count(),
            warns
        );
    }
}
