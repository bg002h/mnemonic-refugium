//! M12 stage 3b: `mr export`'s bundle-list accounts and children (spec §7
//! `export`, §3, §5c): `--child` and its checks, kind-2 derivation (held,
//! lettered and child entries), the restore text and cheap wallet, the
//! 16-seed cap, and the child discovery scan.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use m12_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{ChildLength, Purpose};

/// Entry lines (`entry <ref> [card …]: …`) of the stdout.
fn entry_lines(o: &std::process::Output) -> Vec<String> {
    lines_with(&out(o), "  entry ")
}

/// The number of discovery labels in the stdout.
fn discovery_labels(o: &std::process::Output) -> usize {
    lines_with(&out(o), "discovery: ").len()
}

/// The owner-heir card with a hot seat 0: seat 0 is child 24/0 of seed A
/// (tag `A13`, letter K), seat 1 the heir H; the entry `A/24/0:86:0`.
fn oh_hot_fx() -> Fx {
    let mut fx = Fx::new(OH);
    fx.owners = vec![SeedSpec::child(0, "A13", 24, 0), SeedSpec::tag(7, TAG)];
    fx.bundle = Some(vec![child_entry(
        0,
        ChildLength::Words24,
        0,
        10,
        Purpose::Bip86,
    )]);
    fx
}

/// The r20 I1 card: seats A, B, H and K (child 24/0 of A), the entry
/// `A/24/0:86:0`.
fn r20_fx() -> Fx {
    let mut fx = Fx::new("wsh(or_d(multi(2,@0,@1,@3),and_v(v:pkh(@2),after(1260000))))");
    fx.owners = vec![
        SeedSpec::tag(0, "A13"),
        SeedSpec::tag(1, TAG),
        SeedSpec::tag(7, TAG),
        SeedSpec::child(0, "A13", 24, 0),
    ];
    fx.bundle = Some(vec![child_entry(
        0,
        ChildLength::Words24,
        0,
        10,
        Purpose::Bip86,
    )]);
    fx
}

// ---- --child -------------------------------------------------------------------

#[test]
fn m12_export_flag_child() {
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            "--child",
            "2=A/24/0",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    has(&o, "rule: @0=plate 1, @1=seed 2, @2=seed 1");
    for bad in ["2=A/25/0", "2=A", "x=A/24/0", "0=A/24/0"] {
        let o = export_tip(&fx, &["--seeds", &s, "--child", bad]);
        code(&o, 2);
    }
}

/// Spec section 18 item 1 (row `pp_rv_export_child_takes_passphrase`): a seed declared
/// a child with `--child` takes a passphrase as any seed does, so the child given the
/// passphrase "x" is another seed, refused as a wrong child is today.
#[test]
fn pp_rv_export_child_takes_passphrase() {
    let fx = r21_fx(true);
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let plate = fx.plate(0);
    let run = |extra: &[&str], stdin: &str| {
        let mut a = args("export", &fx.strings(), &[]);
        a.extend(["--network".to_owned(), fx.network.to_string()]);
        a.extend(tip_args());
        a.extend(
            ["--seeds", &s, "--keys", &plate, "--child", "2=A/24/0"]
                .iter()
                .chain(extra)
                .map(|x| (*x).to_owned()),
        );
        crate::seeds_stdin::run(&a, stdin)
    };
    let o = run(&[], "");
    code(&o, 0);
    let o = run(&["--passphrase-stdin", "2"], "x\n");
    code(&o, 1);
    has(
        &o,
        "mr: seed 2 is not the hot child of set dad495a663f18551",
    );
    assert!(!out(&o).contains("wsh("), "{}", all(&o));
    assert!(!out(&o).contains("tr("), "{}", all(&o));
}

#[test]
fn m12_export_child_needs_seeds() {
    let fx = r21_fx(false);
    let o = export_tip(&fx, &["--keys", &fx.plate(0), "--child", "1=A/24/0"]);
    code(&o, 64);
    has(&o, "--child names a given seed: it needs --seeds");
}

#[test]
fn m12_export_child_position() {
    // n counts input positions before merging: the child given twice is
    // positions 2 and 3, and either names it.
    let fx = r21_fx(false);
    let (h, k) = (&fx.owners[2], &fx.owners[1]);
    let s = seeds_of(&[h, k, k]);
    for n in ["2", "3"] {
        let c = format!("{n}=A/24/0");
        let o = export_tip(
            &fx,
            &[
                "--seeds",
                &s,
                "--keys",
                &fx.plate(0),
                "--child",
                &c,
                "--accept-unconfirmed-seeds",
            ],
        );
        code(&o, 0);
        has(&o, W6);
        has(
            &o,
            &format!("seed {n} taken as child 24/0 of seed A on your word"),
        );
    }
    let o = export_tip(&fx, &["--seeds", &s, "--child", "4=A/24/0"]);
    code(&o, 2);
    has(&o, "`--child 4=…`: there is no seed 4 (3 given)");
}

#[test]
fn m12_export_child_no_entry_refused() {
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(&fx, &["--seeds", &s, "--child", "2=A/24/1"]);
    code(&o, 2);
    has(&o, "no card's bundle list names child 24/1 of seed A");
    let o = export_tip(&fx, &["--seeds", &s, "--child", "2=A/12/0"]);
    code(&o, 2);
    has(&o, "no card's bundle list names child 12/0 of seed A");
}

#[test]
fn m12_export_child_parent_letter_refused() {
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = export_tip(&fx, &["--seeds", &s, "--child", "1=A/24/0"]);
    code(&o, 1);
    has(
        &o,
        "seed 1 has letter A, the parent's, which a child never has: seed 1 is not child 24/0 of seed A",
    );
}

#[test]
fn m12_export_child_letter_mismatch_refused() {
    // The heir's own seed is refused: letter H, not the child's K.
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(&fx, &["--seeds", &s, "--child", "1=A/24/0"]);
    code(&o, 1);
    has(
        &o,
        "seed 1 has letter H, but child 24/0 of seed A has letter K on this card: seed 1 is not that child",
    );
}

#[test]
fn m12_export_child_fp_mismatch_refused() {
    let fx = r21_fx(true);
    let id = fx.card().set_id().to_hex();
    // A seed of letter K that is not the hot child.
    let k2 = SeedSpec::tag(10, "k-other");
    let s = seeds_of(&[&fx.owners[2], &k2]);
    let o = export_tip(
        &fx,
        &["--seeds", &s, "--keys", &fx.plate(0), "--child", "2=A/24/0"],
    );
    code(&o, 1);
    has(&o, &format!("seed 2 is not the hot child of set {id}"));
    // The right child: the TLV's fingerprint confirms it.
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(
        &fx,
        &["--seeds", &s, "--keys", &fx.plate(0), "--child", "2=A/24/0"],
    );
    code(&o, 0);
    lacks(&o, "on your word");
    has(&o, "rule: @0=plate 1, @1=seed 2, @2=seed 1");
}

#[test]
fn m12_export_child_parent_conflict_warn() {
    let fx = r21_fx(false);
    let k = &fx.owners[1];
    // Seat @2's plate: the card's members are scanned (a card that emits
    // none is refused, errata E51 item 3, review r1-I-2).
    let h = fx.plate(2);
    // A seed of letter A whose child 24/0 has letter K but is not seed 1.
    let a2 = stranger(0, "conflict", true);
    let s = seeds_of(&[k, &a2]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &h,
            "--child",
            "1=A/24/0",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(
        &o,
        "seed 2 has letter A but its child 24/0 is not seed 1: seed 1 is used, as you declared; if seed 2 is the parent, drop `--child`",
    );
    // Its child has another letter: (d)'s drop warning instead.
    let a3 = stranger(0, "conflict", false);
    let s = seeds_of(&[k, &a3]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &h,
            "--child",
            "1=A/24/0",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, "seed 2 has letter A but its child 24/0 has letter");
    has(
        &o,
        "or its passphrase is wrong (a BIP-85 child depends on its parent's passphrase)",
    );
    lacks(&o, "drop `--child`");
    // The true parent: merged with the declared child, confirmed, no
    // warning.
    let s = seeds_of(&[k, &fx.owners[0]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &h,
            "--child",
            "1=A/24/0",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    lacks(&o, "drop `--child`");
    lacks(&o, "on your word");
}

#[test]
fn m12_export_child_unconfirmed_label() {
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            "--child",
            "2=A/24/0",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    has(
        &o,
        "seed 2 taken as child 24/0 of seed A on your word: check the plate's label",
    );
    // The entry's account is the declared seed's, so labelled.
    assert!(
        entry_lines(&o)
            .iter()
            .any(|l| l.contains("seed 2 (declared child 24/0 of seed A, on your word")),
        "{}",
        out(&o)
    );
}

#[test]
fn m12_export_print_child_hint() {
    // Neither seed A nor `--child`: the entry's line says how.
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[2]]);
    // The hot seat's plate too: a card that emits no member is refused
    // (errata E51 item 3, review r1-I-2).
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    has(
        &o,
        "seed A not given: if you hold this child's own plate, rerun with `--child N=A/24/0`",
    );
    // With --child it is not printed.
    let s = seeds_of(&[&fx.owners[2], &fx.owners[1]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            "--child",
            "2=A/24/0",
            "--accept-unconfirmed-seeds",
        ],
    );
    lacks(&o, "rerun with `--child");
}

// ---- kind-2 entries ------------------------------------------------------------

#[test]
fn m12_export_entry_without_child_flag_no_children() {
    // `A:86:0` covers seed A itself: its fingerprint, never a child's.
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![letter_entry(0, Purpose::Bip86, 0)]);
    let a = fx.owners[0].seed().unwrap().master_fingerprint();
    let o = export_tip(
        &fx,
        &["--seeds", &seeds(&fx, &[0, 1]), "--no-child-discovery"],
    );
    code(&o, 0);
    let e = entry_lines(&o);
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].contains(&format!("seed 1 (letter A, {a})")), "{e:?}");
    assert!(!e[0].contains("child"), "{e:?}");
    lacks(&o, "child 24/");
}

#[test]
fn m12_export_child_entry_four_purposes() {
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--no-child-discovery",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    let e = entry_lines(&o);
    assert_eq!(e.len(), 4, "{e:?}");
    // The written purpose first, then the other three.
    for (l, p) in e.iter().zip(["BIP 86", "BIP 44", "BIP 49", "BIP 84"]) {
        assert!(l.contains("child 24/0 of seed A (seed 1,"), "{l}");
        assert!(l.contains(&format!("{p} account 0")), "{l}");
    }
}

#[test]
fn m12_export_nonchild_entry_seed_only() {
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![held_entry(Purpose::Bip84, 0)]);
    let o = export_tip(
        &fx,
        &["--seeds", &seeds(&fx, &[0, 1]), "--no-child-discovery"],
    );
    code(&o, 0);
    let e = entry_lines(&o);
    assert_eq!(e.len(), 2, "{e:?}");
    assert!(e[0].contains("seed 1 (letter A") && e[0].contains("BIP 84 account 0"));
    assert!(e[1].contains("seed 2 (letter B") && e[1].contains("BIP 84 account 0"));
    assert!(e.iter().all(|l| !l.contains("child")), "{e:?}");
}

#[test]
fn m12_export_kind2_derivation() {
    // A child entry covers the child of every given seed of the parent's
    // letter, at all four purposes, labelled "child <len>/<i> of seed <L>".
    let fx = r21_fx(false);
    // A second parent whose child has the entry's letter (errata E51 item
    // 5: one whose child has another letter is not this entry's child, and
    // its wallet is not printed).
    let a2 = stranger(0, "kind2", true);
    let s = seeds_of(&[&fx.owners[0], &a2, &fx.owners[2]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--no-child-discovery",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    let e = entry_lines(&o);
    assert_eq!(e.len(), 8, "{e:?}");
    assert_eq!(
        e.iter()
            .filter(|l| l.contains("of seed A (seed 1,"))
            .count(),
        4
    );
    assert_eq!(
        e.iter()
            .filter(|l| l.contains("of seed A (seed 2,"))
            .count(),
        4
    );
    // Each account's descriptors are in the run.
    let t = out(&o);
    assert!(t.contains("tr(["), "{t}");
}

#[test]
fn m12_export_17th_seed_refused() {
    let fx = Fx::new(OH);
    let specs: Vec<SeedSpec> = (0..17)
        .map(|i| SeedSpec::tag((i % 16) as u8, &format!("cap{i}")))
        .collect();
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    let o = export_tip(&fx, &["--seeds", &seeds_of(&refs)]);
    code(&o, 2);
    // Sixteen pass.
    let o = export_tip(
        &fx,
        &["--seeds", &seeds_of(&refs[..16]), "--no-child-discovery"],
    );
    // Spec section 18 item 5 (architect P3 ruling): the card declares seat
    // @0's fingerprint and no given seed of its letter has it, so `export`
    // refuses with item 4's text (the cap does not).
    code(&o, 1);
    has(
        &o,
        "mr: seat @0, letter A: no given seed has its fingerprint; seed 1 has this letter but fp ",
    );
    lacks(&o, "export takes at most 16 seeds");
}

#[test]
fn m12_export_17th_seed_text() {
    let fx = Fx::new(OH);
    let specs: Vec<SeedSpec> = (0..17)
        .map(|i| SeedSpec::tag((i % 16) as u8, &format!("cap{i}")))
        .collect();
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    let o = export_tip(&fx, &["--seeds", &seeds_of(&refs)]);
    code(&o, 2);
    has(&o, "17 seeds after merging: export takes at most 16 seeds");
    has(&o, "a `held` entry covers at most 16 seeds");
    has(&o, "run export once per group of at most 16");
}

#[test]
fn m12_export_held_every_seed() {
    // Two seeds with one used letter (C): both covered by `held`.
    let mut fx = Fx::new(MULTI);
    fx.bundle = Some(vec![held_entry(Purpose::Bip84, 0)]);
    let c2 = SeedSpec::tag(2, "c2");
    let s = seeds_of(&[&fx.owners[2], &c2]);
    let p = plates(&fx);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..0",
            "--seeds",
            &s,
            "--keys",
            &p[0],
            &p[1],
            "--no-child-discovery",
        ],
    );
    code(&o, 0);
    let e = entry_lines(&o);
    assert_eq!(e.len(), 2, "{e:?}");
    assert!(e[0].contains("seed 1 (letter C") && e[1].contains("seed 2 (letter C"));
    has(&o, "run export once per group of at most 16 seeds");
}

#[test]
fn m12_export_lettered_held_entries() {
    // A letter no given seed has.
    let mut fx = Fx::new(MULTI);
    fx.bundle = Some(vec![letter_entry(2, Purpose::Bip84, 0)]);
    let p = plates(&fx);
    let base = [
        "--epochs",
        "0..0",
        "--keys",
        &p[0],
        &p[1],
        "--no-child-discovery",
    ];
    let mut a: Vec<&str> = base.to_vec();
    let s = seeds(&fx, &[0]);
    a.extend(["--seeds", &s]);
    let o = export(&fx, &a);
    // Seat 2 (letter C) is missing and the entry has no seed: nothing to
    // export, a refusal (errata E51 item 3).
    code(&o, 2);
    has(&o, "no given seed has letter C");
    // Two seeds of the letter: both scanned, named.
    let c2 = SeedSpec::tag(2, "c2");
    let s = seeds_of(&[&fx.owners[2], &c2]);
    let mut a: Vec<&str> = base.to_vec();
    a.extend(["--seeds", &s]);
    let o = export(&fx, &a);
    code(&o, 0);
    has(&o, "seeds 1 and 2 both have letter C");
    assert_eq!(entry_lines(&o).len(), 2);
    // A letter no seat uses (P): a seed that fills no seat.
    let mut fx = Fx::new(MULTI);
    fx.bundle = Some(vec![letter_entry(15, Purpose::Bip84, 0)]);
    let pl = SeedSpec::tag(15, "lightning");
    let s = seeds_of(&[&pl]);
    // Every seat's plate: a card that emits no member is refused (errata
    // E51 item 3, review r1-I-2), and this case is about seed P.
    let a: Vec<&str> = vec![
        "--epochs",
        "0..0",
        "--keys",
        &p[0],
        &p[1],
        &p[2],
        "--no-child-discovery",
        "--seeds",
        &s,
    ];
    let o = export(&fx, &a);
    code(&o, 0);
    has(
        &o,
        "letter P fills no seat of this card: seed 1 is an extra seed",
    );
    assert_eq!(entry_lines(&o).len(), 1);
}

#[test]
fn m12_export_restore_account_text() {
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![letter_entry(0, Purpose::Bip84, 0)]);
    let o = export_tip(
        &fx,
        &["--seeds", &seeds(&fx, &[0, 1]), "--no-child-discovery"],
    );
    code(&o, 0);
    has(
        &o,
        "restore this wallet in any BIP 84 wallet, account 0, from seed A's words with its passphrase if it has one; it needs no card, no registration and no migration",
    );
    let e = entry_lines(&o);
    assert!(e[0].contains(": first receive address tb1q"), "{e:?}");
    let fp = fx.owners[0].seed().unwrap().master_fingerprint();
    assert!(
        out(&o).contains(&format!("wpkh([{fp}/84h/1h/0h]")),
        "{}",
        out(&o)
    );
}

#[test]
fn m12_export_cheap_wallet() {
    // The hot wallet `A/24/0:86:0`: `tr(<key>)` at m/86'/coin'/0' of the
    // child, restored at four purposes from the parent.
    let fx = r21_fx(false);
    let kid = fx.owners[1].seed().unwrap();
    let fp = kid.master_fingerprint();
    let s = seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--no-child-discovery",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    let t = out(&o);
    assert!(t.contains(&format!("  tr([{fp}/86h/1h/0h]")), "{t}");
    has(
        &o,
        // Errata E53 R3-6: the child's words first, the parent's at the
        // child's BIP-85 path.
        "restore this wallet in any BIP 86 wallet, account 0, from its BIP-85 child's words (the words of child 24/0 of seed A; they have no passphrase of their own), or derive that child from seed A's words, with its passphrase if it has one, at m/83696968'/39'/0'/24'/0'; it needs no card, no registration and no migration",
    );
    let acct = mr_codec::export::account(&kid, Purpose::Bip86, 0, fx.network).unwrap();
    assert!(t.contains(&acct.first_address), "{t}");
    assert!(t.contains(&acct.descriptors[0]) && t.contains(&acct.descriptors[1]));
}

// ---- child discovery -----------------------------------------------------------

#[test]
fn m12_export_flag_no_child_discovery() {
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0, 1]);
    let o = export_tip(&fx, &["--seeds", &s]);
    code(&o, 0);
    assert!(discovery_labels(&o) > 0);
    let o = export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    code(&o, 0);
    assert_eq!(discovery_labels(&o), 0);
    lacks(&o, "child discovery:");
}

#[test]
fn m12_export_child_discovery() {
    // One seed: children 0 … 15 of both lengths at four purposes, 128
    // accounts, 256 descriptors.
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0]), "--keys", &fx.plate(1)]);
    code(&o, 0);
    assert_eq!(discovery_labels(&o), 128);
    // Less the child a child entry names: seed A's 24/0 at four purposes.
    let fx = r21_fx(false);
    let s = seeds_of(&[&fx.owners[0], &fx.owners[2]]);
    let o = export_tip(&fx, &["--seeds", &s, "--accept-unconfirmed-seeds"]);
    code(&o, 0);
    has(&o, W6);
    assert_eq!(discovery_labels(&o), 252);
    let t = out(&o);
    assert!(
        !t.contains("discovery: child 24/0 of seed A,"),
        "named child left out"
    );
    assert!(t.contains("discovery: child 24/0 of seed H, BIP 86 account 0"));
}

#[test]
fn m12_export_discovery_not_in_history() {
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[0]);
    let o = export_tip(&fx, &["--seeds", &s, "--keys", &fx.plate(1), "--history"]);
    code(&o, 0);
    assert_eq!(discovery_labels(&o), 0);
    // A hit's --history command, for that one child account alone.
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(1),
            "--history",
            "--next",
            "0:A/12/3:84:0",
        ],
    );
    code(&o, 0);
    let imports = calls(&out(&o), "importdescriptors");
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].as_array().unwrap().len(), 2, "{}", out(&o));
    has(&o, "discovery: child 12/3 of seed A, BIP 84 account 0");
}

#[test]
fn m12_export_discovery_label() {
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0]), "--keys", &fx.plate(1)]);
    code(&o, 0);
    has(&o, "discovery: child 12/0 of seed A, BIP 44 account 0");
    has(&o, "discovery: child 24/15 of seed A, BIP 86 account 0");
    // Never used for seating, never in the checklist.
    let t = out(&o);
    let rule = t.lines().find(|l| l.starts_with("rule: ")).unwrap();
    assert_eq!(rule, "rule: @0=seed 1, @1=plate 1");
}

#[test]
fn m12_export_discovery_hit_print() {
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0]), "--keys", &fx.plate(1)]);
    code(&o, 0);
    has(
        &o,
        "funds on child 24/7 of seed A, which no bundle entry names: restore it from seed A with its passphrase, if any, at that child, in any BIP 49 wallet",
    );
    has(
        &o,
        "mr export SAME_ARGUMENTS --history --next 0:A/24/7:49:0",
    );
}

#[test]
fn m12_export_discovery_count() {
    let fx = Fx::new(OH);
    let o = export_tip(&fx, &["--seeds", &seeds(&fx, &[0, 1])]);
    code(&o, 0);
    has(
        &o,
        "child discovery: 256 accounts, 512 descriptors, 512,000 scripts per window",
    );
    has(&o, "`--no-child-discovery` leaves it out");
}

// ---- vectors -------------------------------------------------------------------

#[test]
fn m12_export_vec_parent_passphrase_mistyped() {
    // A's passphrase mistyped (a seed of letter A whose child 24/0 is not
    // the hot child): 15 times in 16 another letter, and (d)'s drop
    // warning; once in 16 letter K, and the TLV's fingerprint leaves the
    // hot seat unfilled.
    let fx = oh_hot_fx();
    let h = fx.plate(1);
    let typo = stranger(0, "typo", false);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &seeds_of(&[&typo]),
            "--keys",
            &h,
            "--no-child-discovery",
        ],
    );
    // No member and no cheap wallet: nothing to export (errata E51 items
    // 3 and 5).
    code(&o, 2);
    let letter = typo
        .seed()
        .unwrap()
        .bip85_child(ChildLength::Words24, 0)
        .unwrap()
        .letter();
    let x = mr_codec::header::letter_char(letter);
    has(
        &o,
        &format!(
            "seed 1 has letter A but its child 24/0 has letter {x}, not K: seed 1 is not this card's parent, or its passphrase is wrong (a BIP-85 child depends on its parent's passphrase)"
        ),
    );
    has(&o, "seat 0 missing: no descriptor is emitted for it");
    assert!(lines_with(&out(&o), "member (").is_empty());
    let typo_k = stranger(0, "typo", true);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &seeds_of(&[&typo_k]),
            "--keys",
            &h,
            "--no-child-discovery",
        ],
    );
    // No member and no cheap wallet: nothing to export (errata E51 items
    // 3 and 5).
    code(&o, 2);
    // No drop warning (the child has letter K); the cheap-wallet note
    // names the fingerprint (errata E51 item 5, review r1-N-3).
    lacks(&o, "its child 24/0 has letter");
    has(&o, "its child 24/0 has fingerprint");
    has(&o, "seat 0 missing: no descriptor is emitted for it");
    assert!(lines_with(&out(&o), "member (").is_empty());
}

#[test]
fn m12_export_vec_r20i1_hot_seat_from_child() {
    let fx = r20_fx();
    let kid = fx.owners[3].seed().unwrap();
    let fp = kid.master_fingerprint();
    let s = seeds(&fx, &[0, 1, 2]);
    let o = export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    code(&o, 0);
    has(
        &o,
        "rule: @0=seed 1, @1=seed 2, @2=seed 3, @3=child 24/0 of seed 1",
    );
    assert!(
        out(&o).contains(&format!("  tr([{fp}/86h/1h/0h]")),
        "{}",
        out(&o)
    );
    assert!(!lines_with(&out(&o), "member (").is_empty());
    // --seeds A,B with H's plate: the same.
    let s = seeds(&fx, &[0, 1]);
    let o = export_tip(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(2),
            "--no-child-discovery",
        ],
    );
    code(&o, 0);
    has(
        &o,
        "rule: @0=seed 1, @1=seed 2, @2=plate 1, @3=child 24/0 of seed 1",
    );
    assert!(out(&o).contains(&format!("  tr([{fp}/86h/1h/0h]")));
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
