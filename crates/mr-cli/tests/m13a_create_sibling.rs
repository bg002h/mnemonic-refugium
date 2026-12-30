//! M13a stage 5: `mr create`'s sibling question (spec §4 "One `mr1` card per
//! key set", "Order of a move", §7 `create`): the collision test by xpub,
//! (fingerprint, origin path) and (letter, origin path); the undecidable
//! refusal; the set-id refusal; `--bundle-card` as a sibling; the order of
//! a move; the letter-reuse warnings.
//!
//! Every key is a record of a public test seed (see `m13a_common`).

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// A lockless 2-of-3 of the default owners.
fn multi() -> Cr {
    Cr::new(MULTI)
}

/// The same 2-of-3 with other seeds of the same letters (tag `other`).
fn multi_other() -> Cr {
    let mut c = Cr::new(MULTI);
    c.owners = (0..3).map(|j| SeedSpec::tag(j, "other")).collect();
    c
}

/// A minted card's strings as one `--sibling` value.
fn mint(c: &Cr) -> String {
    let o = c.run();
    ok(&o);
    card_strings(&o).join(" ")
}

/// The run's records of every seat, for `--sibling-keys`.
fn records(c: &Cr) -> Vec<String> {
    (0..c.owners.len() as u32).map(|j| c.record(j)).collect()
}

/// Every seat's round set to `r`.
fn rounds(mut c: Cr, r: u32) -> Cr {
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, r);
    }
    c
}

fn no_fp(c: Cr) -> Cr {
    c.with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ])
}

fn sib(mut c: Cr, card: &str) -> Cr {
    c.sibling = vec!["--sibling".into(), card.into()];
    c
}

#[test]
fn m13a_create_flag_sibling() {
    // A sibling on these paths with other seeds: no collision, a move.
    let s = mint(&multi_other());
    let o = sib(multi(), &s).run();
    ok(&o);
    has(&o, "the order of a move from set ");
    // The sibling question is mandatory.
    let mut c = multi();
    c.sibling.clear();
    let o = c.run();
    code(&o, 64);
    has(&o, "the sibling question is mandatory");
    // A value that is no card is refused, not echoed.
    let o = sib(multi(), "notacard-xyz").run();
    code(&o, 2);
    assert!(!all(&o).contains("notacard-xyz"));
    let o = sib(multi(), "mr1notacard").run();
    code(&o, 2);
    has(&o, "`--sibling` value 1: ");
}

#[test]
fn m13a_create_one_card_per_keyset() {
    // The same keys at the same paths: one key set, one card.
    let s = mint(&multi());
    let o = sib(multi(), &s).run();
    code(&o, 2);
    has(&o, "this card's seat @0 collides with set ");
    lacks(&o, "card:");
}

#[test]
fn m13a_create_sibling_collision_refused() {
    let s = mint(&multi());
    let o = sib(multi(), &s).run();
    code(&o, 2);
    has(
        &o,
        "'s seat @0 (the same master fingerprint at the same origin path): one key on two cards; bump the colliding seats' rounds (`--round @j=R`, §3), or, for a move, every seat's (§4)",
    );
    // No override: none of the consent flags admits it.
    let o = sib(multi(), &s)
        .with(&["--same-seed", "--accept-set-end"])
        .run();
    code(&o, 2);
    has(&o, "one key on two cards");
}

#[test]
fn m13a_create_round_bump_rules() {
    let s = mint(&multi());
    // One seat bumped: the others still collide.
    let mut c = sib(multi(), &s);
    c.rounds.insert(0, 1);
    let o = c.run();
    code(&o, 2);
    has(&o, "this card's seat @1 collides with set ");
    // A move: every seat's round bumped.
    let o = sib(rounds(multi(), 1), &s).run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert_eq!(card.header.rounds.as_ref().map(Vec::len), Some(3));
}

#[test]
fn m13a_create_sibling_collision_test() {
    // (1) By (fingerprint, origin path): above. (2) By xpub, with the
    // sibling's keys: a sibling without fingerprints, its keys given.
    let old = no_fp(multi());
    let s = mint(&old);
    let mut c = sib(multi(), &s);
    c.sibling.push("--sibling-keys".into());
    c.sibling.extend(records(&old));
    let o = c.run();
    code(&o, 2);
    has(&o, "'s seat @0 (the same xpub)");
    // (3) By (letter, origin path): the same sibling without its keys.
    let o = sib(multi(), &s).run();
    code(&o, 2);
    has(
        &o,
        "'s seat @0 (the same seed letter at the same origin path)",
    );
    // Other seeds with fingerprints on both cards: no collision.
    let s = mint(&multi_other());
    let o = sib(multi(), &s).run();
    ok(&o);
}

#[test]
fn m13a_create_sibling_collision_whatever_parent_the_records_state() {
    // As (2) of `m13a_create_sibling_collision_test`, the sibling's records
    // stating another parent fingerprint: still one key on two cards.
    let old = no_fp(multi());
    let s = mint(&old);
    for parent in [[0; 4], [0x0b, 0xad, 0xca, 0xfe]] {
        let mut c = sib(multi(), &s);
        c.sibling.push("--sibling-keys".into());
        c.sibling.extend(records(&old).iter().map(|r| {
            let (origin, text) = r.split_once(']').expect("a record");
            let mut x: bitcoin::bip32::Xpub = text.parse().expect("an xpub");
            assert_ne!(x.parent_fingerprint.to_bytes(), parent);
            x.parent_fingerprint = parent.into();
            format!("{origin}]{x}")
        }));
        let o = c.run();
        code(&o, 2);
        has(&o, "'s seat @0 (the same xpub)");
    }
}

#[test]
fn m13a_create_sibling_undecidable_refused() {
    // An md1 sibling with no fingerprints and no keys: no seat map, so
    // nothing decides.
    let o = no_fp(multi()).run();
    ok(&o);
    let md1: Vec<String> = {
        let ls = lines(&o);
        let at = ls.iter().position(|l| l == "(0, 0) md1 card:").unwrap();
        ls[at + 1..]
            .iter()
            .take_while(|l| l.starts_with("  md1"))
            .map(|l| l.trim().to_owned())
            .collect()
    };
    let md1 = md1.join(" ");
    let o = sib(multi(), &md1).run();
    code(&o, 2);
    has(
        &o,
        "cannot tell whether these share keys; pass the sibling's keys with `--sibling-keys`",
    );
    // Its keys decide.
    let mut c = sib(multi(), &md1);
    c.sibling.push("--sibling-keys".into());
    c.sibling.extend(records(&multi()));
    let o = c.run();
    code(&o, 2);
    has(&o, "(the same xpub)");
}

#[test]
fn m13a_create_flag_sibling_keys() {
    let old = no_fp(multi_other());
    let s = mint(&old);
    // Without the keys the letters collide; with them, the xpubs differ.
    let o = sib(multi(), &s).run();
    code(&o, 2);
    has(&o, "this card's seat @0 collides with set ");
    has(
        &o,
        "'s seat @0 (the same seed letter at the same origin path): one key on two cards",
    );
    let mut c = sib(multi(), &s);
    c.sibling.push("--sibling-keys".into());
    c.sibling.extend(records(&old));
    let o = c.run();
    ok(&o);
    // A key at no seat's path of that card is refused.
    let mut c = sib(multi(), &s);
    c.sibling.push("--sibling-keys".into());
    c.sibling.push(rounds(multi(), 2).record(0));
    let o = c.run();
    code(&o, 2);
    has(&o, "which is no seat's origin path on `--sibling` value 1");
    // Keys before any card flag are refused.
    let mut c = multi();
    c.sibling = vec![
        "--sibling-keys".into(),
        records(&old)[0].clone(),
        "--sibling".into(),
        s,
    ];
    let o = c.run();
    code(&o, 64);
    has(
        &o,
        "`--sibling-keys` binds to the `--sibling` or `--bundle-card` before it",
    );
}

/// A sibling with other keys and the same set id: both without
/// fingerprints, its keys given (so no collision).
fn same_id(flag: &str) -> Cr {
    let old = no_fp(multi_other());
    let s = mint(&old);
    let mut c = no_fp(multi());
    c.sibling = vec![flag.into(), s];
    c.sibling.push("--sibling-keys".into());
    c.sibling.extend(records(&old));
    if flag == "--bundle-card" {
        c.sibling.push("--no-other-cards-on-these-paths".into());
    }
    c
}

#[test]
fn m13a_create_sibling_setid_refused() {
    let o = same_id("--sibling").run();
    code(&o, 2);
    has(&o, "is also the `--sibling`'s set id");
    lacks(&o, "card:");
}

#[test]
fn m13a_create_sibling_setid_text() {
    let o = same_id("--sibling").run();
    code(&o, 2);
    has(
        &o,
        "a new key set at the old paths gives the same card; use new rounds (§4)",
    );
}

#[test]
fn m13a_create_seed_change_new_rounds() {
    // New seeds with the same letters at the same rounds give the same
    // card: refused; new rounds give a new one.
    let o = same_id("--sibling").run();
    code(&o, 2);
    has(&o, "use new rounds (§4)");
    let old = no_fp(multi_other());
    let s = mint(&old);
    let mut c = no_fp(rounds(multi(), 1));
    c.sibling = vec!["--sibling".into(), s];
    let o = c.run();
    ok(&o);
}

#[test]
fn m13a_create_bundle_card_is_sibling() {
    let o = same_id("--bundle-card").run();
    code(&o, 2);
    has(
        &o,
        "is this card's own set id: same template, paths, rounds and table: on the same keys this is a collision, on new keys the same card; use new rounds (§4)",
    );
    // The collision test runs on it too.
    let s = mint(&multi());
    let mut c = multi();
    c.sibling = vec![
        "--bundle-card".into(),
        s,
        "--no-other-cards-on-these-paths".into(),
    ];
    let o = c.run();
    code(&o, 2);
    has(&o, "one key on two cards");
}

#[test]
fn m13a_create_flag_bundle_card() {
    let old = rounds(multi(), 1);
    let o = old.run();
    ok(&o);
    let prefix = line_starting(&o, "set id: ")["set id: ".len()..][..8].to_owned();
    let s = card_strings(&o).join(" ");
    let mut c = multi();
    c.sibling = vec![
        "--bundle-card".into(),
        s,
        "--no-other-cards-on-these-paths".into(),
    ];
    let o = c.run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    let entries: Vec<String> = card
        .header
        .bundle
        .clone()
        .unwrap()
        .iter()
        .map(mr_codec::kits::entry_text)
        .collect();
    assert_eq!(entries, [format!("card {prefix}")]);
    has(&o, &format!("  card {prefix}: the owner's mr1 card"));
}

#[test]
fn m13a_create_print_order_of_move() {
    let s = mint(&multi_other());
    let o = sib(multi(), &s).run();
    ok(&o);
    let digest = line_starting(&o, "card digest: ")["card digest: ".len()..].to_owned();
    let ls = lines(&o);
    let at = ls
        .iter()
        .position(|l| l.starts_with("the order of a move from set "))
        .unwrap();
    assert_eq!(ls[at + 1], "  (1) engrave the new card and mint its plates");
    assert_eq!(
        ls[at + 2],
        format!(
            "  (2) put the new card and its plates in every kit, with the kit's new set id and digest lines as its current ones, and its extra plates at their places, and at each kit run `mr verify MR1_CARD --network testnet --digest {digest}` and, at a kit that holds a seed, the `mr verify` line the closing checklist below gives its holder, or, at a kit that holds none (a helper's, or an executor's without letters), `mr verify MR1_CARD --network testnet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`, each with the new card's plates only (never those step (4) keeps for the old set) and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments the kit's new notes give"
        )
    );
    assert!(ls[at + 3].starts_with("  (3) only then sweep the old set into the new one"));
    assert!(ls[at + 4].starts_with(
        "  (4) keep the old card and its plates in every kit (an `upgrade` card with its (0, 0) md1, the re-mint input, retired with it; a replaced seed's ms1 plate included, since the old set's funds need it; a new seed that reuses its letter then puts two seeds of one letter in those kits, which `create` warns of)"
    ));
}

#[test]
fn m13a_create_print_old_set_label() {
    let old = multi_other();
    let o = old.run();
    let id = line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    let s = card_strings(&o).join(" ");
    let o = sib(multi(), &s).run();
    ok(&o);
    has(
        &o,
        &format!("marked \"old set {id}: keep until `mr export` on it finds nothing\""),
    );
}

#[test]
fn m13a_create_sibling_letter_reuse_warn() {
    // The sibling, on other paths, has other seeds of the same letters,
    // with fingerprints: "another seed".
    let o = rounds(multi_other(), 1).run();
    ok(&o);
    let id = line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    let s = card_strings(&o).join(" ");
    let c = multi();
    let plates: Vec<&SeedSpec> = c.owners.iter().collect();
    let o = sib(c.clone(), &s)
        .with(&["--seeds", &seeds_arg(&plates)])
        .run();
    ok(&o);
    has(
        &o,
        &format!(
            "warning: seed 1 has letter A, as set {id}'s seat @0, which is another seed: while that set's plates stay in the kits (§4), an heir holds two seeds of letter A; choose another letter unless the old seed's plates are gone"
        ),
    );
    // In the creator's kit notes, before the block table.
    let ls = lines(&o);
    let n = ls
        .iter()
        .position(|l| l.starts_with("    seed 1 has letter A, as set "))
        .unwrap();
    let block = ls
        .iter()
        .position(|l| l == "    A: abandon … avocado")
        .unwrap();
    assert!(n < block);
    assert_eq!(ls[n + 3], "    A: abandon … avocado");
    // Without --seeds the seat names the seed.
    let o = sib(multi(), &s).run();
    ok(&o);
    has(&o, "warning: the seed of seat @0 has letter A, as set ");
    // The same seeds on the sibling: nothing.
    let s = mint(&rounds(multi(), 1));
    let o = sib(multi(), &s).run();
    ok(&o);
    lacks(&o, "has letter A, as set");
}

#[test]
fn m13a_create_sibling_letter_only_warn() {
    // Neither fingerprint nor xpub decides: the letter-only form.
    let s = mint(&no_fp(rounds(multi_other(), 1)));
    let o = sib(multi(), &s).run();
    ok(&o);
    has(
        &o,
        "'s seat @0: if that seat's seed is not this seed, an heir holding both sets' plates holds two seeds of letter A; choose another letter unless the old seed's plates are gone",
    );
}

// ---- spec PR 42 ------------------------------------------------------------

/// §4 "Order of a move", §7 (spec PR 42 (2)): step (2) prints
/// `THEIR_KIT_PLATES` bare: "… and run `mr verify MR1_CARD --network <net>
/// --digest <digest>` and `mr verify MR1_CARD --network <net> --keys
/// THEIR_KIT_PLATES` at each kit".
#[test]
fn pr42_sibling_order_step2_bare() {
    let s = mint(&multi_other());
    let o = sib(multi(), &s).run();
    ok(&o);
    let digest = line_starting(&o, "card digest: ")["card digest: ".len()..].to_owned();
    has(
        &o,
        &format!(
            "  (2) put the new card and its plates in every kit, with the kit's new set id and digest lines as its current ones, and its extra plates at their places, and at each kit run `mr verify MR1_CARD --network testnet --digest {digest}` and, at a kit that holds a seed, the `mr verify` line the closing checklist below gives its holder, or, at a kit that holds none (a helper's, or an executor's without letters), `mr verify MR1_CARD --network testnet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`, each with the new card's plates only (never those step (4) keeps for the old set) and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments the kit's new notes give"
        ),
    );
    lacks(&o, "\"THEIR_KIT_PLATES\"");
}

/// §7 "Input and output" (spec PR 42 (1)): a card string that is the first
/// value of `--sibling-keys` stays that flag's value, and with another card
/// given the flag's own refusal names it, `--sibling-keys`, not `--keys`.
#[test]
fn pr42_sibling_keys_card_named() {
    let s = mint(&multi_other());
    let first = s.split(' ').next().unwrap().to_owned();
    let mut c = sib(multi(), &s);
    c.sibling.push("--sibling-keys".into());
    c.sibling.push(first.clone());
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys` value 1: key 1: this value is an mr1 or md1 card string: a card is given as the verb's card, not in `--sibling-keys`",
    );
    lacks(&o, "not in `--keys`");
    lacks(&o, &first);
}
