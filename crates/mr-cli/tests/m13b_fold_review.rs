//! The M13b whole-diff review fold (`agent-reports/whole-diff-mr-M13b.md`,
//! RED): the hot seat in §4's rule (I-1), each seat's resolved origin path
//! in the kit notes (I-2), the witness descriptor parsed before any line
//! (m-1), the md1 given back as a keyed copy or a bundle card (m-2), plan
//! R0 r5 m2 and m6 (m-5), the exact sweep (m-6) and the r32 I-1 vector's
//! other legs on an `upgrade` card (n-2).
//!
//! Every seed is a public test seed (see `m13b_common`); no test prints or
//! snapshots its words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::collections::BTreeMap;
use std::process::Output;

use m11_common::*;
use m13a_common::{card_strings, lines, ok};
use m13b_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::seeds::SeedLanguage;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// `mr <verb> <card> --network <net>` with `rest`.
fn on_card(verb: &str, card: &[String], network: Network, rest: &[&str]) -> Output {
    let mut a = vec![verb.to_owned()];
    a.extend(card.iter().cloned());
    a.extend(["--network".to_owned(), network.to_string()]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// The tip arguments of [`TIP`], as `&str`s.
fn tip() -> Vec<String> {
    tip_args()
}

// ---- I-1: the hot seat in §4's rule ------------------------------------------

/// The reviewer's I-1 md1: the owner-heir template, both seats at
/// `m/48'/1'/0'/2'`, no Fingerprints TLV, keyless, the wallet's descriptor
/// as witness; `@0` is the hot child of parent `zzp<t>` (letter A), `@1`
/// is seed `zzq0` of letter B. The run passes `--hot @0 --hot-child A:24
/// --first-hot-child A --seeds <parent> --no-fingerprints
/// --accept-typed-letter @1`.
fn i1_hot(t: u32) -> Up {
    let mut u = Up::new(OH);
    u.paths = Paths::Shared;
    u.md1_fps = false;
    u.owners[1] = SeedSpec::tag(1, "zzq0");
    u.hot(0, SeedSpec::tag(0, &format!("zzp{t}")))
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&["--no-fingerprints", "--accept-typed-letter", "@1"])
}

/// The control: the same keys, the hot child's key given as a plain
/// `--keys @0=<record>` (no hot flags, no seeds).
fn i1_control(t: u32) -> Up {
    let mut u = Up::new(OH);
    u.paths = Paths::Shared;
    u.md1_fps = false;
    u.owners[1] = SeedSpec::tag(1, "zzq0");
    let mut u = u.hot(0, SeedSpec::tag(0, &format!("zzp{t}")));
    u.hot.as_mut().unwrap().flags = false;
    u.no_key.retain(|i| *i != 0);
    let child = u.letter(0);
    u.roles(&[&format!("alice=creator:{child}"), "bob=heir:B"])
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
}

#[test]
fn m13b_fold_hot_seat_in_rule() {
    // Over ten parent seeds, the hot run is refused exactly where the same
    // key given as a plain `--keys @0=` record is: where §4's rule (step
    // (3), canonical order, on a shared path with no fingerprints) seats
    // the child's key at @1. An issued card seats the child's plate at @0.
    let (mut refused, mut issued) = (0, 0);
    for t in 0..10 {
        let hot = i1_hot(t).run_in(DEV);
        let control = i1_control(t).run();
        assert_eq!(
            hot.status.code(),
            control.status.code(),
            "parent zzp{t}: the hot run and the plain run agree\nhot:\n{}\ncontrol:\n{}",
            all(&hot),
            all(&control)
        );
        // The rule's refusal is 2 (ruling 4, errata E105).
        match control.status.code() {
            Some(2) => {
                refused += 1;
                has(
                    &control,
                    "the heir's seating rule seats record 2 at @0, not record 1: an heir would seat it wrong and scan scripts that never held funds",
                );
                has(
                    &hot,
                    "the heir's seating rule seats record 1 at @0, not the hot child's key: an heir would seat it wrong and scan scripts that never held funds",
                );
                lacks(&hot, "card:");
                lacks(&hot, "for the hot device:");
            }
            Some(0) => {
                issued += 1;
                let u = i1_hot(t);
                let card = card_strings(&hot);
                let v = on_card(
                    "verify",
                    &card,
                    Network::Testnet,
                    &["--keys", &u.plate(0, false), &u.plate(1, false)],
                );
                ok(&v);
                has(&v, "plate 1 → seat @0");
                has(&v, "plate 2 → seat @1");
            }
            other => panic!("parent zzp{t}: exit {other:?}:\n{}", all(&control)),
        }
    }
    assert!(refused > 0, "the swap case is hit");
    assert!(issued > 0, "the straight case is hit");
}

// ---- I-2: each seat's resolved origin path ------------------------------------

/// Each stored seat's path as the role table prints it (`  @i: …, path P:
/// …`).
fn role_paths(o: &Output) -> BTreeMap<u8, String> {
    let mut m = BTreeMap::new();
    for l in lines(o) {
        let Some(rest) = l.strip_prefix("  @") else {
            continue;
        };
        let Some((i, rest)) = rest.split_once(": letter ") else {
            continue;
        };
        let Ok(i) = i.split(' ').next().unwrap().parse::<u8>() else {
            continue;
        };
        let p = rest.split_once(", path ").expect("a path").1;
        let p = p.split_once(": ").expect("the uses").0;
        m.insert(i, p.to_owned());
    }
    m
}

/// Every kit note "seat @i (letter L): origin path P", by seat: (letter,
/// path), each kit's the same.
fn note_paths(o: &Output) -> BTreeMap<u8, (char, String)> {
    let mut m: BTreeMap<u8, (char, String)> = BTreeMap::new();
    for l in lines(o) {
        let Some((head, path)) = l.split_once("): origin path ") else {
            continue;
        };
        let Some(at) = head.rfind("seat @") else {
            continue;
        };
        let Some((i, letter)) = head[at + 6..].split_once(" (letter ") else {
            continue;
        };
        let i: u8 = i.parse().expect("a seat");
        // A seat-key line (spec PR 31, §5c L6837-L6847) goes on with the
        // xpub: its path must agree too.
        let path = path.split_once(", xpub ").map_or(path, |(p, _)| p);
        let v = (letter.chars().next().unwrap(), path.to_owned());
        if let Some(prev) = m.insert(i, v.clone()) {
            assert_eq!(prev, v, "every kit prints one path per seat");
        }
    }
    m
}

/// Each `mk encode` command's `--origin-path`, by seat.
fn mk_paths(o: &Output) -> BTreeMap<u8, String> {
    let mut m = BTreeMap::new();
    for l in lines(o) {
        let Some(at) = l.find("plate for seat @") else {
            continue;
        };
        let rest = &l[at + 16..];
        let Some((i, cmd)) = rest.split_once(": `mk encode ") else {
            continue;
        };
        let i: u8 = i.parse().expect("a seat");
        let rest = cmd;
        if let Some(p) = rest.split_once("--origin-path \"") {
            m.insert(i, p.1.split('"').next().unwrap().to_owned());
        }
    }
    m
}

/// The run's kit-note paths are its role table's and the md1's, seat by
/// seat, and so is every `mk encode --origin-path`.
#[track_caller]
fn paths_agree(u: &Up, o: &Output) {
    let roles = role_paths(o);
    let notes = note_paths(o);
    assert_eq!(roles.len(), usize::from(u.n()), "{}", out(o));
    assert_eq!(notes.len(), usize::from(u.n()), "{}", out(o));
    for i in 0..u.n() {
        let want = u.path(i).to_string();
        let want = if want.starts_with("m/") {
            want
        } else {
            format!("m/{want}")
        };
        assert_eq!(roles[&i], want, "role table, seat @{i}");
        assert_eq!(notes[&i].1, want, "kit note, seat @{i}");
        if let Some(p) = mk_paths(o).get(&i) {
            assert_eq!(*p, want, "mk encode, seat @{i}");
        }
    }
}

#[test]
fn m13b_fold_kit_origin_path_bip48() {
    // A BIP 48 md1 (explicit paths, no convention flag): each kit's note
    // gives the seat's own account, never the convention's path.
    let u = Up::new(OH);
    let o = u.run();
    ok(&o);
    has(&o, "seat @0 (letter A): origin path m/48'/1'/0'/2'");
    has(&o, "seat @1 (letter B): origin path m/48'/1'/1'/2'");
    lacks(
        &o,
        &format!("origin path m/{}'", mr_codec::layout::PURPOSE_NUMBER),
    );
    paths_agree(&u, &o);
    // Both seats at one BIP 48 path.
    let mut u = Up::new(OH);
    u.paths = Paths::Shared;
    // Letters typed at one path (errata E-LTR-1).
    u = u.accept_letters();
    let o = u.run();
    ok(&o);
    has(&o, "seat @1 (letter B): origin path m/48'/1'/0'/2'");
    paths_agree(&u, &o);
}

#[test]
fn m13b_fold_kit_origin_path_convention() {
    // An md1 whose paths are the convention written out (seat 1 at round
    // 1): the card sets the flag, and the note is the convention's form.
    let mut u = Up::new(OH);
    u.paths = Paths::Convention([(1u8, 1u32)].into_iter().collect());
    let o = u.run();
    ok(&o);
    let pr = mr_codec::layout::PURPOSE_NUMBER;
    has(
        &o,
        &format!("seat @0 (letter A): origin path m/{pr}'/1'/0'"),
    );
    has(
        &o,
        &format!("seat @1 (letter B): origin path m/{pr}'/1'/33'"),
    );
    assert!(minted_card(&o, Network::Testnet).header.path_convention);
    paths_agree(&u, &o);
}

#[test]
fn m13b_fold_paths_agree_everywhere() {
    // Every line of an `upgrade` run that writes a seat's path (the role
    // table, each kit's notes, the extra-plate commands) gives the card's
    // path: BIP 48 per seat, a 2-of-3 at one path, a partly keyed md1, and
    // a hot seat (its note with the child's letter).
    let mut shared = Up::new(MULTI);
    shared.paths = Paths::Shared;
    // Letters typed at one path (errata E-LTR-1).
    shared = shared.accept_letters();
    let mut keyed = Up::new(MULTI);
    keyed.keyed = vec![1];
    for u in [Up::new(MULTI), shared, keyed] {
        let o = u.run();
        ok(&o);
        paths_agree(&u, &o);
    }
    let u = Up::new(OH)
        .hot(0, SeedSpec::tag(0, m13b_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    let o = u.run_in(DEV);
    ok(&o);
    paths_agree(&u, &o);
    assert_eq!(note_paths(&o)[&0].0, u.letter(0), "the child's letter");
}

// ---- m-1: the witness descriptor parsed first ---------------------------------

#[test]
fn m13b_fold_witness_descriptor_parsed_first() {
    // E48 (1): an unreadable `--witness-descriptor` is refused before any
    // line of the report, as the other witnesses are.
    for bad in ["wsh(garbage)", "not a descriptor", ""] {
        let mut u = Up::new(OH);
        u.witness = W::Raw(vec!["--witness-descriptor".into(), bad.into()]);
        let o = u.run();
        code(&o, 2);
        assert_eq!(out(&o), "", "no line before the refusal");
        has(
            &o,
            "`--witness-descriptor` is not a witness `upgrade` can read (not echoed)",
        );
        if !bad.is_empty() {
            lacks(&o, bad);
        }
    }
    // The others, for comparison.
    let mut u = Up::new(OH);
    u.witness = W::Raw(vec![
        "--funded-address".into(),
        "garbage".into(),
        "--index".into(),
        "0".into(),
    ]);
    let o = u.run();
    code(&o, 2);
    assert_eq!(out(&o), "");
}

// ---- m-2: the md1 given back ----------------------------------------------------

/// The owner-heir md1 without fingerprints (so its keyed copy and another
/// wallet's differ only by their keys).
fn oh_nofp() -> Up {
    let mut u = Up::new(OH);
    u.md1_fps = false;
    u
}

/// The strings of `u`'s md1 keyed at every seat, in one value.
fn keyed_copy(u: &Up) -> String {
    md1_strings(&u.keyed_descriptor()).join(" ")
}

#[test]
fn m13b_fold_keyed_copy_sibling_set_aside() {
    // A keyed copy of the keyless md1 being upgraded, as `--sibling`: the
    // same wallet, set aside with E48 (6)'s note, never a collision; with
    // and without the Fingerprints TLV.
    for u in [Up::new(OH), oh_nofp()] {
        let mut u = u;
        u.sibling = vec!["--sibling".into(), keyed_copy(&u)];
        let o = u.run();
        ok(&o);
        let l = lines(&o)
            .into_iter()
            .find(|l| l.contains("is the md1 card being upgraded"))
            .unwrap_or_else(|| panic!("no set-aside note:\n{}", all(&o)));
        assert!(
            l.starts_with("`--sibling` md1 ")
                && l.ends_with(
                    ": it is the md1 card being upgraded, not its own sibling (§7): set aside"
                ),
            "{l}"
        );
        lacks(&o, "collides");
        lacks(&o, "the order of a move from md1");
    }
}

#[test]
fn m13b_fold_md1_bundle_card_set_aside() {
    // The md1 being upgraded as `--bundle-card` (a keyed md1 itself, and a
    // keyed copy of a keyless one): set aside, not listed, no collision.
    let keyed = Up::new(OH).fully_keyed();
    let mut a = keyed.clone();
    a.sibling = vec!["--bundle-card".into(), keyed.md1().join(" ")];
    let base = Up::new(OH);
    let mut b = base.clone();
    b.sibling = vec!["--bundle-card".into(), keyed_copy(&base)];
    for u in [a, b] {
        let o = u.run();
        ok(&o);
        let l = lines(&o)
            .into_iter()
            .find(|l| l.contains("is the md1 card being upgraded"))
            .unwrap_or_else(|| panic!("no set-aside note:\n{}", all(&o)));
        assert!(
            l.starts_with("`--bundle-card` md1 ")
                && l.ends_with(
                    ": it is the md1 card being upgraded, not its own sibling nor a bundle entry (§7): set aside"
                ),
            "{l}"
        );
        lacks(&o, "collides");
        let c = minted_card(&o, Network::Testnet);
        assert!(c.header.bundle.is_none(), "no bundle list");
    }
}

#[test]
fn m13b_fold_same_template_other_keys_sibling_kept() {
    // Another wallet's keyed md1 on the same template and paths, neither
    // declaring fingerprints: its keys differ, so it is a sibling (the
    // order of a move from it), not the md1 set aside.
    let u0 = oh_nofp();
    let mut other = oh_nofp();
    other.owners = (0..2).map(|i| SeedSpec::tag(i, "m13b-sib")).collect();
    let mut u = u0.clone();
    u.sibling = vec!["--sibling".into(), keyed_copy(&other)];
    let o = u.run();
    ok(&o);
    lacks(&o, "being upgraded");
    has(&o, "the order of a move from md1 ");
    // Keyed at @1 only by the other wallet's key: not the md1 (its @1
    // differs), and its @0 is left to `--sibling-keys`, as before.
    let mut part = other.clone();
    part.keyed = vec![1];
    let mut u = u0;
    u.sibling = vec!["--sibling".into(), part.md1().join(" ")];
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "'s seat @0 (--sibling) and this card's seat @0 are both at m/48'/1'/0'/2': cannot tell whether these share keys; pass the sibling's keys with `--sibling-keys`",
    );
    lacks(&o, "being upgraded");
}

// ---- m-5: plan R0 r5 m2 and m6 -------------------------------------------------

/// The `upgrade` twin of an M11 keyed fixture: its owners (tag `m11`), its
/// Δ of 52,560 blocks, the convention's paths written out (or its one
/// shared BIP 48 path) and its keyed seats.
fn fixture_twin(template: &str, keyed: &[u8], shared: bool) -> Up {
    let mut u = Up::new(template);
    u.owners = (0..u.n()).map(|i| SeedSpec::tag(i, "m11")).collect();
    u.paths = if shared {
        Paths::Shared
    } else {
        Paths::Convention(BTreeMap::new())
    };
    u.keyed = keyed.to_vec();
    if template.contains("after(") {
        u.axis = vec!["--delta-blocks".into(), "52560".into()];
    }
    if shared {
        // Letters typed at one path (errata E-LTR-1).
        u = u.accept_letters();
    }
    u
}

#[test]
fn m13b_fold_keyed_fixtures_byte_identical() {
    // Plan R0 r5 m2: the keyed test cards of M10a-M12 (built through the
    // M4/M6 encoders, `m11_common::Fx`) are what `upgrade` issues from their
    // md1, byte for byte.
    let cases: [(&str, &[u8], bool); 5] = [
        (OH, &[0, 1], false),
        (OH, &[0], false),
        (MULTI, &[0], false),
        (MULTI, &[0, 1, 2], false),
        (MULTI, &[0, 1, 2], true),
    ];
    for (t, keyed, shared) in cases {
        let mut fx = Fx::new(t).keyed(keyed);
        fx.shared_path = shared;
        let u = fixture_twin(t, keyed, shared);
        let o = u.run();
        ok(&o);
        assert_eq!(
            card_strings(&o),
            fx.strings(),
            "{t} keyed {keyed:?} shared {shared}"
        );
    }
}

#[test]
fn m13b_fold_shared_closing_prints() {
    // Plan R0 r5 m6: each closing print `upgrade` shares with `create`,
    // asserted as printed.
    let u = Up::new(OH);
    let o = u.run();
    ok(&o);
    has(
        &o,
        "if this set replaces another, keep the old set's extra plates, if it minted any, at their places until `mr export` on the old card finds nothing (§4); store this set's at the places printed for each, which may differ from the old set's",
    );
    for (l, other) in [('A', 'B'), ('B', 'A')] {
        has(
            &o,
            &format!(
                "for seed {l}: run `mr verify MR1_CARD --network testnet --seeds - --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` (at its seeds prompt, SEED_{other}) before storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate), and check each seat it prints against the plate's label"
            ),
        );
        has(
            &o,
            &format!(
                "  - run `mr verify MR1_CARD --network testnet --seeds - --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` (at its seeds prompt, EVERY_SEED_BUT_{l}) before storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate), and check each seat it prints against the plate's label"
            ),
        );
    }
    // A fully keyed md1: no extra plate, and the old set's line without
    // its second half.
    let o = Up::new(OH).fully_keyed().run();
    ok(&o);
    has(&o, "this card carries every xpub: no extra plate");
    has(
        &o,
        "if this set replaces another, keep the old set's extra plates, if it minted any, at their places until `mr export` on the old card finds nothing (§4)\n",
    );
    // A partly keyed one: the keyed seats' line.
    let mut u = Up::new(MULTI);
    u.keyed = vec![0];
    let o = u.run();
    ok(&o);
    has(
        &o,
        "this card carries the xpubs of seat @0: extra plates for seats @1, @2 only",
    );
    // A Spanish seed, kept with consent: the signet rehearsal line and the
    // consent warning.
    let mut u = Up::new(OH);
    u.seed_over
        .insert(0, Recipe::of(0, SeedLanguage::Spanish, ""));
    let plate = ms1_of(&u.owners[0]);
    let p2 = ms1_of(&u.owners[1]);
    let o = u
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &p2,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
    has(
        &o,
        "  - rehearse on signet a spend by the path of seat @0 (seed 1, Spanish), on the signer that will hold it",
    );
    has(
        &o,
        &mr_codec::seeds::consent_warning(1, SeedLanguage::Spanish),
    );
}

// ---- m-6: the exact sweep ---------------------------------------------------------

/// The owner-heir md1 at `after(<deadline>)`.
fn oh_at(deadline: u32) -> Up {
    Up::new(&OH.replace("1260000", &deadline.to_string()))
}

/// The sweep's command in step `n`: the text between its backticks.
fn step(o: &Output, n: u8) -> String {
    let prefix = format!("  ({n}) `");
    let l = lines(o)
        .into_iter()
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no step {n}:\n{}", out(o)));
    l[prefix.len()..].split('`').next().unwrap().to_owned()
}

/// The sweep's `--seat-check` flags of an unkeyed `upgrade` card (errata
/// E57: every unkeyed seat the run's seeds do not fill), as printed after
/// `--keys MK1_PLATES`.
fn sweep_checks(u: &Up, o: &std::process::Output) -> String {
    let id = m13a_common::line_starting(o, "set id: ")["set id: ".len()..].to_owned();
    let mut s = String::new();
    // Each value over every seat's key (journeys r7 R7-2).
    let all: Vec<bitcoin::bip32::Xpub> = (0..u.n()).map(|j| u.xpub(j)).collect();
    for i in 0..u.n() {
        s.push_str(&format!(" --seat-check {id}:@{i}={}", sc_at(&id, i, &all)));
    }
    s
}

#[test]
fn m13b_fold_sweep_exact_commands() {
    // The sweep prints the minted card and the tip `upgrade` was given,
    // `--as descriptor` in step (3) (§7a, E48 (c)) and `--network` (on
    // every network since E51 r2-N-3; tested off mainnet); E and I stay
    // placeholders, and so do the keys `MK1_PLATES` on a
    // card with a seat it does not key (none on a fully keyed card, E48
    // (b)). Step (1), and step (3) with the plates in place of `MK1_PLATES`,
    // run.
    let (h, t) = TIP;
    for keyed in [false, true] {
        let mut u = oh_at(900_000);
        if keyed {
            u = u.fully_keyed();
        }
        let o = u.run();
        ok(&o);
        let card = card_strings(&o).join(" ");
        let keys = if keyed {
            String::new()
        } else {
            format!(" --keys MK1_PLATES{}", sweep_checks(&u, &o))
        };
        assert_eq!(
            step(&o, 1),
            format!(
                "mr current {card} --network testnet --height {h} --time {t} --lead 30 --slot 0 --min-lead 30"
            )
        );
        assert_eq!(
            step(&o, 2),
            format!(
                "mr address {card} --network testnet --epoch E --slot 0 --index I --height {h} --time {t}{keys}"
            )
        );
        let three = step(&o, 3);
        assert_eq!(
            three,
            format!(
                "mr member {card} --network testnet --epoch 0 --slot 0 --for-spend --as descriptor --height {h} --time {t}{keys}"
            )
        );
        let words =
            |cmd: &str| -> Vec<String> { cmd.split(' ').skip(1).map(str::to_owned).collect() };
        ok(&mr(&words(&step(&o, 1))));
        let mut a = words(&three.replace(" --keys MK1_PLATES", ""));
        a.extend(["--keys".to_owned(), u.plate(0, true), u.plate(1, true)]);
        let m = mr(&a);
        ok(&m);
        has(&m, "wsh(");
    }
}

// ---- n-2: the r32 I-1 vector's other legs on an `upgrade` card ------------------

/// The r32 I-1 md1 (a 2-of-3 keyed for `@0` only) upgraded on `network`,
/// with or without the Fingerprints TLV.
fn r32(network: Network, fingerprints: bool) -> (Up, Vec<String>) {
    let mut u = Up::new(MULTI);
    u.keyed = vec![0];
    u.network = network;
    if !fingerprints {
        u.md1_fps = false;
        u = u.with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ]);
    }
    let o = u.run();
    ok(&o);
    let card = card_strings(&o);
    (u, card)
}

#[test]
fn m13b_fold_vec_partial_keyed_other_legs() {
    // Spec §5c (r32 I-1), the legs `m13b_upgrade_vec_partial_keyed_extras`
    // leaves to other cards, on `upgrade`'s own card.
    let (u, card) = r32(Network::Testnet, true);
    let a_prime = other(0, "a-prime");
    let bc = seeds_arg(&[&u.owners[1], &u.owners[2]]);
    let a2bc = seeds_arg(&[&a_prime, &u.owners[1], &u.owners[2]]);
    let net = Network::Testnet;
    let tip_scan: Vec<String> = vec![
        "--epochs".into(),
        "0..0".into(),
        "--no-child-discovery".into(),
    ];
    let with = |extra: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = extra.iter().map(|s| (*s).to_owned()).collect();
        v.extend(tip_scan.iter().cloned());
        v
    };
    // `export --seeds B,C` fills @0 from the Pubkeys TLV and passes.
    let a = with(&["--seeds", &bc]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = on_card("export", &card, net, &refs);
    ok(&o);
    has(&o, "rule: @0=the card's xpub, @1=seed 1, @2=seed 2");
    // `member` and `address` refuse A′,B,C as `verify` does.
    let mut tipv = tip();
    tipv.extend(["--epoch".into(), "0".into(), "--slot".into(), "0".into()]);
    for verb in ["member", "address"] {
        let mut a = vec!["--seeds".to_owned(), a2bc.clone()];
        if verb == "address" {
            a.extend(["--index".to_owned(), "0".to_owned()]);
        }
        a.extend(tipv.iter().cloned());
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        let o = on_card(verb, &card, net, &refs);
        code(&o, 1);
        has(&o, "seat @0, letter A: no given seed has its fingerprint");
    }
    // With the correct A: `verify --seeds A,B,C` passes, and so does
    // `member --for-spend --seeds A,B --keys <@2's extra plate>`, on the
    // card and on its signet twin.
    for network in [Network::Testnet, Network::Signet] {
        let (u, card) = if network == Network::Testnet {
            (u.clone(), card.clone())
        } else {
            r32(network, true)
        };
        let abc = seeds_arg(&[&u.owners[0], &u.owners[1], &u.owners[2]]);
        ok(&on_card("verify", &card, network, &["--seeds", &abc]));
        let ab = seeds_arg(&[&u.owners[0], &u.owners[1]]);
        let c = u.plate(2, true);
        let mut a = vec![
            "--for-spend".to_owned(),
            "--seeds".to_owned(),
            ab,
            "--keys".to_owned(),
            c,
        ];
        a.extend(tipv.iter().cloned());
        let refs: Vec<&str> = a.iter().map(String::as_str).collect();
        let o = on_card("member", &card, network, &refs);
        ok(&o);
    }
    // The `--no-fingerprints` twin: `verify --seeds A′,B,C` is refused;
    // `export --seeds A′,B,C` sets A′ aside and seats @0 from the TLV.
    let (_, card) = r32(Network::Testnet, false);
    let o = on_card("verify", &card, net, &["--seeds", &a2bc]);
    code(&o, 1);
    has(
        &o,
        "seat 0: the card carries its xpub and seed 1 derives another",
    );
    let a = with(&["--seeds", &a2bc, "--accept-unconfirmed-seeds"]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = on_card("export", &card, net, &refs);
    ok(&o);
    has(
        &o,
        "seat 0: the card carries its xpub and seed 1 derives another: set aside, not seated",
    );
    has(&o, "rule: @0=the card's xpub, @1=seed 2, @2=seed 3");
}
