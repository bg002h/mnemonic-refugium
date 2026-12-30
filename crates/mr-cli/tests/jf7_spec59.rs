//! Spec PR 59 (journeys round 7, wrong keys; errata E57 "Spec PR 59 build:
//! R7-1 reconcile" and "R7-2"): R7-2, the seat check made wallet-specific
//! (`sc:` and 32 hex digits, a key half and a wallet half, spec §7
//! `member`), and the R7-1, R7-3 and R7-5 texts where spec PR 59 differs
//! from the build of E57's Importants. Each test is one TRACE row; the
//! function name is the row's name.
//!
//! Every seat check here is computed from the fixtures' keys by
//! `m11_common::sc_at`, apart from mr-codec, never read from `mr`'s output.
//! No test prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use m11_common::*;
use m12_common::{MULTI, export_tip};
use m13a_common as c13;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

// ---- fixtures ------------------------------------------------------------

/// The other family's tag.
const OTHER: &str = "jf7-other-family";

/// The same card as `fx` held by another family: the same template and
/// form, the other family's seeds.
fn family_o(fx: &Fx) -> Fx {
    let mut o = fx.clone();
    o.owners = (0..fx.owners.len() as u8)
        .map(|i| other(i, OTHER))
        .collect();
    o
}

/// The fixture card's set id.
fn sid(fx: &Fx) -> String {
    fx.card().set_id().to_hex()
}

/// `id:@i=x`.
fn val(fx: &Fx, i: u8, x: &str) -> String {
    format!("{}:@{i}={x}", sid(fx))
}

/// A plate of `owner`'s key at seat `i`, without a fingerprint.
fn bare(fx: &Fx, i: u8, owner: &SeedSpec) -> String {
    fx.plate_of(i, owner, false, None)
}

/// The hand-out tip and member (0, 0).
const HAND: [&str; 10] = [
    "--network",
    "testnet",
    "--height",
    "1000000",
    "--time",
    "1900000000",
    "--epoch",
    "0",
    "--slot",
    "0",
];

/// `mr <verb> <fx's card> <HAND> [--index 0] <rest>`.
fn hand(verb: &str, fx: &Fx, rest: &[&str]) -> Vec<String> {
    let mut v: Vec<&str> = HAND.to_vec();
    if verb == "address" {
        v.extend(["--index", "0"]);
    }
    v.extend_from_slice(rest);
    args(verb, &fx.strings(), &v)
}

/// `mr verify <fx's card> --network testnet <rest>`.
fn verify(fx: &Fx, rest: &[&str]) -> Vec<String> {
    let mut v = vec!["--network", "testnet"];
    v.extend_from_slice(rest);
    args("verify", &fx.strings(), &v)
}

/// The last stdout line.
fn last_line(o: &std::process::Output) -> String {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .last()
        .unwrap_or_default()
        .to_owned()
}

// ---- spec texts ----------------------------------------------------------

/// Spec §5c: the key-half refusal.
fn key_half(i: u8, what: &str, have: &str, p: usize, tail: &str) -> String {
    format!(
        "seat @{i}: {what} has {have}, not `--seat-check` value {p}: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's {tail}"
    )
}

/// Spec §5c: the wallet-half refusal, up to its cause list. Since journeys
/// r8 R8-4 (errata E58 Part C) the causes end "or it was copied wrong", a
/// bracket naming the seats no value names may follow, and the text ends
/// [`WALLET_TAIL`]; `jf8_pr64_3_*` pins the whole text.
fn wallet_half(i: u8, have: &str, p: usize) -> String {
    format!(
        "seat @{i}: this run's keys give {have}, not `--seat-check` value {p}: the key half matches, but a key differs at another seat, or the value was made for another wallet of this template, or it was copied wrong"
    )
}

/// The wallet-half refusal's ending.
const WALLET_TAIL: &str = "; compare each seat's value with its holder's, and look for the seat whose key half differs; if none does, do not deposit until each holder's full value matches";

/// The plate's tail.
const PLATE_TAIL: &str = "(and the plate against its label)";

/// `export` and `member --for-spend`'s addition.
const LEAVE: &str = "; or leave the value out: this verb runs without it";

/// Spec §5c: the former-form refusal.
fn former(p: usize) -> String {
    format!(
        "`--seat-check` value {p} is a seat check in a former form (20 hex digits): re-print your kit notes from the kit's re-mint note (`create` or `upgrade` again, which gives the same card), and give the new value"
    )
}

/// Spec §5c: the former-form warning, for a value naming no card given.
fn former_warning(p: usize) -> String {
    format!(
        "`--seat-check` value {p} is a seat check in a former form and names no card given here: re-print that card's kit notes from its kit's re-mint note"
    )
}

/// Spec §7 `--seat-check`: a value on a run without every seat's key.
fn no_key(p: usize, j: u8) -> String {
    format!("`--seat-check` value {p} checks nothing: seat @{j} has no key in this run")
}

/// Spec §7 `--seat-check`: the dropped count.
fn dropped(d: usize, n: usize) -> String {
    format!("`--seat-check`: {d} of {n} candidate seatings dropped: a value differs")
}

/// Spec §7 `--seat-check`: every candidate dropped.
fn all_dropped(n: usize) -> String {
    format!(
        "`--seat-check`: all {n} candidate seatings dropped: no seating of the given plates gives these values; they were made for another wallet, or a plate is not this wallet's; compare each seat's value with its holder's"
    )
}

/// Spec §7 `--seat-check`: the candidate-free text's forged-key ending.
const FORGED: &str = "; some seating matches every given key half, so a key at another seat may be forged: do not deposit until each holder's full value matches";

/// A former one-key value of `x` (`sc:` and 20 hex digits).
fn one_key(x: &Xpub) -> String {
    use bitcoin::hashes::{Hash, sha256};
    let mut v = b"mr1/sc".to_vec();
    v.extend(x.chain_code.to_bytes());
    v.extend(x.public_key.serialize());
    let h = bitcoin::hex::DisplayHex::to_lower_hex_string(
        &sha256::Hash::hash(&v).to_byte_array()[..10],
    );
    let g: Vec<&str> = (0..5).map(|k| &h[4 * k..4 * k + 4]).collect();
    format!("sc:{}", g.join("-"))
}

// ---- R7-2: the wallet half ---------------------------------------------

#[test]
fn jf7_r72_wrong_family_value_refused_by_wallet_half() {
    // J8 F4: every family's `--no-fingerprints` card of one template has
    // one set id, and family o's plate given with family o's kit value
    // tied the seat on family f's card.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let fo = family_o(&fx);
    assert_eq!(sid(&fx), sid(&fo), "one set id for the template");
    let (p0, p1, p2) = (
        bare(&fx, 0, &fx.owners[0]),
        bare(&fx, 1, &fo.owners[1]),
        bare(&fx, 2, &fx.owners[2]),
    );
    let (v0, v1, v2) = (
        val(&fx, 0, &fx.sc(0)),
        val(&fx, 1, &fo.sc(1)),
        val(&fx, 2, &fx.sc(2)),
    );
    let o = mr(&hand(
        "address",
        &fx,
        &[
            "--keys",
            &p0,
            &p1,
            &p2,
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
            "--seat-check",
            &v2,
        ],
    ));
    code(&o, 1);
    let mixed = [(1, fo.xpub(1))];
    has(&o, &wallet_half(1, &fx.sc_with(1, &mixed), 2));
    has(&o, WALLET_TAIL);
    has(&o, &wallet_half(0, &fx.sc_with(0, &mixed), 1));
    lacks(&o, "its key half differs");
    lacks(&o, "plate 2 has");
    lacks(&o, "address (receive");
    // The card's own kit values tie the seats of the card's own plates.
    let p1 = bare(&fx, 1, &fx.owners[1]);
    let v1 = val(&fx, 1, &fx.sc(1));
    let o = mr(&hand(
        "address",
        &fx,
        &[
            "--keys",
            &p0,
            &p1,
            &p2,
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
            "--seat-check",
            &v2,
        ],
    ));
    code(&o, 0);
    crate::m11_common::has_address(&o, "receive", 0, "");
}

#[test]
fn jf7_r72_foreign_plate_refused_by_key_half_beside_correct_plate() {
    // Spec §5c (review r233 I-1): a correct plate at @0 beside a foreign
    // plate at @1, given correct values for both, refuses @1 by its key
    // half and never calls @0's plate wrong.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let fo = family_o(&fx);
    let (p0, p1, p2) = (
        bare(&fx, 0, &fx.owners[0]),
        bare(&fx, 1, &fo.owners[1]),
        bare(&fx, 2, &fx.owners[2]),
    );
    let vs: Vec<String> = (0..3).map(|i| val(&fx, i, &fx.sc(i))).collect();
    for verb in ["address", "member"] {
        let o = mr(&hand(
            verb,
            &fx,
            &[
                "--keys",
                &p0,
                &p1,
                &p2,
                "--seat-check",
                &vs[0],
                "--seat-check",
                &vs[1],
                "--seat-check",
                &vs[2],
            ],
        ));
        code(&o, 1);
        let have = fx.sc_with(1, &[(1, fo.xpub(1))]);
        has(&o, &key_half(1, "plate 2", &have, 2, PLATE_TAIL));
        lacks(&o, "seat @0: plate 1 has");
        lacks(&o, "seat @2: plate 3 has");
        lacks(&o, "this run's keys give");
        lacks(&o, LEAVE);
    }
}

#[test]
fn jf7_r72_keyed_seat_value_beside_wrong_key_not_called_wrong() {
    // Spec §5c (review r234 M-1): a keyed seat's correct value beside a
    // wrong key at another seat differs in its wallet half alone: the
    // card's xpub is not called wrong.
    let fx = Fx::new(MULTI).untied().no_fingerprints().keyed(&[0]);
    let fo = family_o(&fx);
    let (p1, p2) = (bare(&fx, 1, &fo.owners[1]), bare(&fx, 2, &fx.owners[2]));
    let v0 = format!("@0={}", fx.sc(0));
    let o = mr(&verify(&fx, &["--keys", &p1, &p2, "--seat-check", &v0]));
    code(&o, 1);
    has(&o, &wallet_half(0, &fx.sc_with(0, &[(1, fo.xpub(1))]), 1));
    lacks(&o, "the value is wrong");
    lacks(&o, "the card's xpub has");
}

#[test]
fn jf7_r72_export_try_seatings_drops_differing_candidates() {
    // Spec §7 `--seat-check` (review r233 I-3, r234 N-3): `export` checks
    // the values against each candidate seating and drops the ones they
    // differ at; it refuses only when none is left.
    let mut fx = Fx::new(MULTI).untied().no_fingerprints();
    fx.shared_path = true;
    let fo = family_o(&fx);
    let p: Vec<String> = (0..3)
        .map(|i| bare(&fx, i, &fx.owners[usize::from(i)]))
        .collect();
    let mut base: Vec<String> = vec!["--keys".into()];
    base.extend(p.iter().cloned());
    base.push("--try-seatings".into());
    let run = |extra: &[String]| {
        let mut a = base.clone();
        a.extend(extra.iter().cloned());
        let v: Vec<&str> = a.iter().map(String::as_str).collect();
        export_tip(&fx, &v)
    };
    let values = |f: &Fx| -> Vec<String> {
        (0..3)
            .flat_map(|i| ["--seat-check".to_owned(), val(&fx, i, &f.sc(i))])
            .collect()
    };
    // The correct values: one seating left, the dropped count said.
    let o = run(&values(&fx));
    code(&o, 0);
    assert!(err(&o).contains(&dropped(5, 6)), "{}", all(&o));
    has(&o, "@0=plate 1, @1=plate 2, @2=plate 3");
    lacks(&o, "seating 2 of");
    // Another wallet's values: every candidate dropped, one text that
    // names no candidate, ending in "leave the value out", since every
    // dropped candidate differs in a key half.
    let o = run(&values(&fo));
    code(&o, 1);
    has(&o, &format!("{}{LEAVE}", all_dropped(6)));
    lacks(&o, "its key half differs");
    lacks(&o, "this run's keys give");
    // None: every seating.
    let o = run(&[]);
    code(&o, 0);
    has(&o, "seating 6 of 6");
    lacks(&o, "candidate seatings dropped");
}

#[test]
fn jf7_r72_r1_export_candidates_without_every_key_warn_of_each_value() {
    // Spec §7 `--seat-check` (review whole-diff-mr-JF7-r7-1-2-r1 M-1): a
    // run that holds no key for some seat of the card checks no value of
    // it and ignores each with the warning. `export --try-seatings` of
    // two of three plates on a no-fingerprints card of one shared path
    // seats every candidate with a seat empty; the values were never
    // applied, and nothing said so. Once per value, naming the first
    // seat the first candidate leaves empty.
    let mut fx = Fx::new(MULTI).untied().no_fingerprints();
    fx.shared_path = true;
    let fo = family_o(&fx);
    let p: Vec<String> = (0..2)
        .map(|i| bare(&fx, i, &fx.owners[usize::from(i)]))
        .collect();
    let mut a: Vec<String> = vec!["--keys".into()];
    a.extend(p.iter().cloned());
    a.push("--try-seatings".into());
    for (i, f) in [(1u8, &fo), (2u8, &fx)] {
        a.push("--seat-check".into());
        a.push(val(&fx, i, &f.sc(i)));
    }
    let v: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = export_tip(&fx, &v);
    code(&o, 2);
    for pv in [1usize, 2] {
        let w = format!("`--seat-check` value {pv} checks nothing: seat @");
        assert_eq!(err(&o).matches(&w).count(), 1, "{}", all(&o));
        has(&o, &format!("{w}2 has no key in this run"));
    }
    lacks(&o, "candidate seatings dropped");
}

#[test]
fn jf7_r72_export_all_dropped_forged_key_ending() {
    // Spec §7 `--seat-check` (review r235 M-2, r236 M-1, r237 I-1, r238
    // M-1, N-1): a candidate whose given key halves all match differs only
    // in a wallet half, so a key at another seat may be forged: no "leave
    // the value out". Seat @0's plate carries the card's fingerprint;
    // seats @1 and @2 share its path and their plates carry none, @2's
    // another family's.
    let mut fx = Fx::new(MULTI).untied();
    fx.shared_path = true;
    let o2 = other(2, OTHER);
    let x2 = o2
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(2), fx.network)
        .expect("xpub");
    let (p0, p1, p2) = (fx.plate(0), bare(&fx, 1, &fx.owners[1]), bare(&fx, 2, &o2));
    assert_ne!(fx.sc(1), fx.sc_with(1, &[(2, x2)]));
    // A value at a seat the swap moves the plate of: the identity seating
    // differs in its wallet half alone, the swap in a key half.
    let v1 = val(&fx, 1, &fx.sc(1));
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p0,
            &p1,
            &p2,
            "--try-seatings",
            "--seat-check",
            &v1,
        ],
    );
    code(&o, 1);
    has(&o, &format!("{}{FORGED}", all_dropped(2)));
    lacks(&o, LEAVE);
    // A value only at a seat outside the undecided group: both candidates
    // match its key half.
    let v0 = val(&fx, 0, &fx.sc(0));
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p0,
            &p1,
            &p2,
            "--try-seatings",
            "--seat-check",
            &v0,
        ],
    );
    code(&o, 1);
    has(&o, &format!("{}{FORGED}", all_dropped(2)));
    lacks(&o, LEAVE);
}

#[test]
fn jf7_r72_export_single_candidate_refused_by_half() {
    // Spec §7 `--seat-check` (review r235 N-5, r236 M-5, N-5): with a
    // single candidate, the rule's seating or the only one
    // `--try-seatings` finds, `export` refuses with §5c's per-half texts,
    // the key-half one adding "or leave the value out".
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let fo = family_o(&fx);
    let (p0, p1, p2) = (
        bare(&fx, 0, &fx.owners[0]),
        bare(&fx, 1, &fo.owners[1]),
        bare(&fx, 2, &fx.owners[2]),
    );
    let have1 = fx.sc_with(1, &[(1, fo.xpub(1))]);
    let have0 = fx.sc_with(0, &[(1, fo.xpub(1))]);
    let v1 = val(&fx, 1, &fx.sc(1));
    let v0 = val(&fx, 0, &fx.sc(0));
    for extra in [&[][..], &["--try-seatings"][..]] {
        let mut a = vec!["--keys", &p0, &p1, &p2, "--seat-check", &v1];
        a.extend_from_slice(extra);
        let o = export_tip(&fx, &a);
        code(&o, 1);
        has(
            &o,
            &format!("{}{LEAVE}", key_half(1, "plate 2", &have1, 1, PLATE_TAIL)),
        );
        lacks(&o, "candidate seatings dropped");
        let mut a = vec!["--keys", &p0, &p1, &p2, "--seat-check", &v0];
        a.extend_from_slice(extra);
        let o = export_tip(&fx, &a);
        code(&o, 1);
        has(&o, &wallet_half(0, &have0, 1));
        lacks(&o, LEAVE);
        lacks(&o, "candidate seatings dropped");
    }
}

#[test]
fn jf7_r72_verify_partly_keyed_card_alone_prints_no_seat_check() {
    // Spec §7 `member` (review r233 M-1): a `verify` of the card alone
    // holds every key only on a fully keyed card; a value on a run without
    // every seat's key checks nothing.
    let fx = Fx::new(MULTI).untied().keyed(&[0]);
    let o = mr(&verify(&fx, &[]));
    code(&o, 0);
    has(
        &o,
        "no seat check printed: seats @1 and @2 have no key in this run, and a seat check covers every seat's key",
    );
    lacks(&o, "sc:");
    let v0 = format!("@0={}", fx.sc(0));
    let o = mr(&verify(&fx, &["--seat-check", &v0]));
    code(&o, 0);
    has(&o, &no_key(1, 1));
    // A fully keyed card alone: every seat's value.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let o = mr(&verify(&fx, &[]));
    code(&o, 0);
    for i in 0..3 {
        has(&o, &format!("seat @{i} (keyed by the card): {}", fx.sc(i)));
    }
    lacks(&o, "no seat check printed");
}

#[test]
fn jf7_r72_former_form_values_refused_never_compared() {
    // Spec §5c (review r234 M-4, r235 M-3, r236 M-4): a value of 20 hex
    // digits, the one-key value or review r233's 40-bit halves, is refused
    // when it names a given card, never compared, at any seat; one naming
    // no card given is warned of and ignored.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let plates: Vec<String> = (0..3)
        .map(|i| bare(&fx, i, &fx.owners[usize::from(i)]))
        .collect();
    let forty = "sc:fe28-2294-e114-6d9d-5596";
    for v in [
        format!("@1={}", one_key(&fx.xpub(1))),
        val(&fx, 1, forty),
        val(&fx, 1, &one_key(&fx.xpub(1)).replace('-', "")),
    ] {
        for verb in ["address", "member"] {
            let o = mr(&hand(
                verb,
                &fx,
                &[
                    "--keys",
                    &plates[0],
                    &plates[1],
                    &plates[2],
                    "--seat-check",
                    &v,
                ],
            ));
            code(&o, 2);
            has(&o, &former(1));
            lacks(&o, LEAVE);
            lacks(&o, "its key half differs");
        }
        let o = mr(&verify(
            &fx,
            &[
                "--keys",
                &plates[0],
                &plates[1],
                &plates[2],
                "--seat-check",
                &v,
            ],
        ));
        code(&o, 2);
        has(&o, &former(1));
        // The recovery verbs add "or leave the value out".
        let o = export_tip(
            &fx,
            &[
                "--keys",
                &plates[0],
                &plates[1],
                &plates[2],
                "--seat-check",
                &v,
            ],
        );
        code(&o, 2);
        has(&o, &format!("{}{LEAVE}", former(1)));
        let o = mr(&hand(
            "member",
            &fx,
            &[
                "--keys",
                &plates[0],
                &plates[1],
                &plates[2],
                "--for-spend",
                "--seat-check",
                &v,
            ],
        ));
        code(&o, 2);
        has(&o, &format!("{}{LEAVE}", former(1)));
    }
    // At a seat nothing fills, and at a seat past the card's last.
    for v in [val(&fx, 1, forty), val(&fx, 7, forty)] {
        let o = mr(&verify(&fx, &["--seat-check", &v]));
        code(&o, 2);
        has(&o, &former(1));
        lacks(&o, "the card has no seat");
        lacks(&o, "nothing fills it");
    }
    // Naming no card given: warned of and ignored.
    let v = format!("0123456789abcdef:@1={forty}");
    let o = mr(&verify(&fx, &["--seat-check", &v]));
    code(&o, 0);
    has(&o, &former_warning(1));
    lacks(&o, "names no card given here, so it checks nothing");
}

#[test]
fn jf7_r72_seat_check_value_is_32_hex() {
    // Spec §7 `--seat-check`: exactly 32 hex digits, in eight groups of
    // four or with no `-`, either case; any other length but 20 is the
    // parser's usage error, whose text names 32 digits.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let x = fx.sc(1);
    for v in [
        format!("@1={x}"),
        format!("@1={}", x.replace('-', "")),
        format!("@1={}", x.to_uppercase().replace("SC:", "sc:")),
    ] {
        let o = mr(&verify(&fx, &["--seat-check", &v]));
        code(&o, 0);
        has(&o, "verify: passed");
    }
    for v in [
        format!("@1={}", &x[..x.len() - 5]),
        format!("@1={x}-0000"),
        "@1=sc:0000-0000-0000-0000-0000-0000".to_owned(),
    ] {
        let o = mr(&verify(&fx, &["--seat-check", &v]));
        code(&o, 2);
        has(
            &o,
            "then @<i>=sc: and the seat check's 32 hex digits, as your kit notes give them",
        );
    }
}

/// Spec §5c: the untied refusal, to the end of the heir clause's command.
fn untied_refusal(i: u8, k: usize, id: &str, x: &str) -> String {
    format!(
        "seat @{i}: filled by plate {k}, but nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes give for set {id}, seat @{i} (for an extra plate, the value on its label); if seat @{i} is your own seed's, give the seed with `--seeds`, which ties it; otherwise, if the kit notes give no seat check for seat @{i} nor for any other seat of set {id}, they predate seat checks: re-print them from the kit's re-mint note (`create` or `upgrade` again, which gives the same card); if they give none for this seat only, compare this plate's seat check, {x}, with the seat holder's, and give the holder's (for a sealed or executor-mode heir's seat, which prints none: give the record form of the xpub on the heir's seat-key line, brought from the heir's kit, as HEIR_RECORD, with KIT_SEEDS and KIT_PLATES this kit's seeds and plates, to `mr verify MR1_CARD --network testnet --seeds - --keys KIT_PLATES \"HEIR_RECORD\"` (at its seeds prompt, KIT_SEEDS) and read the seat check it prints, or re-mint the kit notes"
    )
}

#[test]
fn jf7_r72_untied_refusal_names_reprint_and_own_seed() {
    // Spec §5c (review r233 M-3, r235 M-4, r236 M-2, r237 M-1): a kit of a
    // card with fingerprints printed before seat checks for all carries no
    // value: `member` and `address` refuse each plate seat, the refusal
    // naming the own-seed clause, then the re-print.
    let fx = Fx::new(MULTI).untied();
    let id = sid(&fx);
    let plates: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    for verb in ["address", "member"] {
        let o = mr(&hand(
            verb,
            &fx,
            &["--keys", &plates[0], &plates[1], &plates[2]],
        ));
        code(&o, 2);
        for i in 0..3u8 {
            has(&o, &untied_refusal(i, usize::from(i) + 1, &id, &fx.sc(i)));
        }
    }
}

/// A kit note's `--seat-check` line for seat `i` of set `id`.
fn kit_value_line(id: &str, i: u8, x: &str) -> String {
    format!("set {id}, seat @{i}'s seat check: `--seat-check {id}:@{i}={x}`")
}

/// The lines of kit `name`'s block in a `create` print, its head included.
fn kit_block(o: &std::process::Output, name: &str) -> String {
    let text = out(o).replace("\r\n", "\n");
    let head = format!("kit {name} (");
    let mut v = Vec::new();
    let mut inside = false;
    for l in text.lines() {
        if l.starts_with(&head) {
            inside = true;
        } else if inside && !l.starts_with(' ') {
            break;
        }
        if inside {
            v.push(l.to_owned());
        }
    }
    assert!(!v.is_empty(), "no kit {name}: {text}");
    v.join("\n")
}

/// A `create` run's printed set id.
fn printed_id(o: &std::process::Output) -> String {
    c13::line_starting(o, "set id: ")["set id: ".len()..].to_owned()
}

/// A `create` run's seat keys, by stored seat.
fn cr_keys(cr: &c13::Cr) -> Vec<Xpub> {
    (0..cr.owners.len() as u32)
        .map(|j| {
            let p: DerivationPath = cr.path(j).parse().expect("path");
            cr.owners[j as usize]
                .seed()
                .expect("seed")
                .xpub_at(&p, Network::Testnet)
                .expect("xpub")
        })
        .collect()
}

#[test]
fn jf7_r72_kit_notes_values_cover_every_seat() {
    // Spec §5c, §7 `member`: each kit-note value is the seat's seat check
    // over every seat's key under the set id; a re-print from the re-mint
    // note gives the same card (its digest) and the same values.
    let cr =
        c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"]);
    let o = cr.run();
    c13::ok(&o);
    let id = printed_id(&o);
    let keys = cr_keys(&cr);
    let alice = kit_block(&o, "alice");
    for i in [1u8, 2] {
        let line = kit_value_line(&id, i, &sc_at(&id, i, &keys));
        assert!(alice.contains(&line), "{line}\n{alice}");
    }
    let bob = kit_block(&o, "bob");
    assert!(
        bob.contains(&kit_value_line(&id, 0, &sc_at(&id, 0, &keys))),
        "{bob}"
    );
    let again = cr.run();
    c13::ok(&again);
    assert_eq!(
        c13::line_starting(&o, "card digest: "),
        c13::line_starting(&again, "card digest: ")
    );
    assert_eq!(kit_block(&o, "alice"), kit_block(&again, "alice"));
}

/// Spec §1a (journeys r7 R7-2, review r233 M-5): the note of a kit whose
/// values, with the keys it holds, test its seed's passphrase.
const SC_PASSPHRASE_NOTE: &str = "this kit's `--seat-check` values, with the keys this kit holds, let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";

#[test]
fn jf7_r72_seed_kit_of_no_fingerprints_card_gets_passphrase_note() {
    // Spec §1a: a kit that holds a seed, whose notes carry a value, which
    // holds the other seats' keys and has no card note above, gets the
    // note; on a card with fingerprints the card note names the test.
    let cr = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"])
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ]);
    let o = cr.run();
    c13::ok(&o);
    for name in ["alice", "bob", "carol"] {
        let k = kit_block(&o, name);
        assert!(k.contains(SC_PASSPHRASE_NOTE), "{name}: {k}");
    }
    let cr =
        c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"]);
    let o = cr.run();
    c13::ok(&o);
    lacks(&o, SC_PASSPHRASE_NOTE);
}

#[test]
fn jf7_r72_checklist_and_verify_ending_give_every_seat_key() {
    // Spec §5c, §7 `verify` (review r233 M-3): the texts that send a user
    // to read a seat check say to give every seat's key.
    let cr =
        c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"]);
    let o = cr.run();
    c13::ok(&o);
    has(
        &o,
        "before the first deposit, compare the seat check of every seat a plate fills with that seat's holder's (`mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), given a key for every seat, prints each plate's;",
    );
    let fx = Fx::new(MULTI).untied();
    let plates: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    let o = mr(&verify(
        &fx,
        &["--keys", &plates[0], &plates[1], &plates[2]],
    ));
    code(&o, 0);
    assert!(
        last_line(&o).contains("for a sealed or executor-mode heir's seat, the seat check printed by `mr verify MR1_CARD --network testnet --seeds - --keys KIT_PLATES \"HEIR_RECORD\"` (at its seeds prompt, KIT_SEEDS; HEIR_RECORD the record form of the xpub on the heir's seat-key line, brought from the heir's kit, and KIT_SEEDS and KIT_PLATES this kit's seeds and plates), or re-minted kit notes"),
        "{}",
        all(&o)
    );
}

#[test]
fn jf7_r72_member_policy_and_verify_print_wallet_seat_checks() {
    // Spec §7 `member`: `member --as policy` prints each seat's seat check
    // (the card-only seat's too), equal to the one `verify --keys` prints
    // for its plate and for a device record.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[1]]);
    let o = mr(&hand("member", &fx, &["--seeds", &s, "--as", "policy"]));
    code(&o, 0);
    for i in 0..3 {
        has(&o, &format!("; seat check {}", fx.sc(i)));
    }
    has(&o, &format!("compare its seat check {}", fx.sc(2)));
    let o = mr(&verify(&fx, &["--keys", &fx.plate(2), &fx.record(1)]));
    code(&o, 0);
    has(&o, &format!("plate 1 → seat @2, {}", fx.sc(2)));
    has(&o, &format!("record 2 → seat @1, {}", fx.sc(1)));
}

// ---- R7-1, R7-3, R7-5: spec PR 59's texts --------------------------------

/// The seat-holder clause of the fingerprint-mismatch refusal.
#[test]
fn jf7_r71_fingerprint_mismatch_refusal_spec_text() {
    // Spec §4 *Foreign plates* (journeys r7 R7-1, review r233 M-2, r235
    // M-1; spec fold "Seat advice simplified", review r275 I-2): the likely
    // causes, the plate's seat check as data and the seat-key pointer; no
    // re-mint, no comparison to follow.
    let mut fx = Fx::new(MULTI).untied();
    fx.owners[1] = SeedSpec::with_passphrase(1, TAG, "jf7-bob-passphrase");
    let bare_seed = SeedSpec::tag(1, TAG).seed().expect("seed");
    let bx = bare_seed.xpub_at(&fx.path(1), fx.network).expect("xpub");
    let bf: Fingerprint = bare_seed.master_fingerprint();
    let cf: Fingerprint = fx.owners[1].seed().expect("seed").master_fingerprint();
    let kc = mk_codec::KeyCard::new(vec![fx.tie()], Some(bf), fx.path(1), bx);
    let wrong = mk_codec::encode(&kc).expect("mk1").join(" ");
    let path = mr_codec::plates::show_path(&fx.path(1));
    let head = format!(
        "plate 2 at seat @1's path {path} carries fingerprint {bf}, but the card declares {cf} for seat @1: most likely another wallet's plate, or the seat's seed exported without its passphrase; "
    );
    let x = fx.sc_with(1, &[(1, bx)]);
    let (p0, p2) = (fx.plate(0), fx.plate(2));
    for o in [
        mr(&verify(&fx, &["--keys", &p0, &wrong, &p2])),
        mr(&hand("address", &fx, &["--keys", &p0, &wrong, &p2])),
    ] {
        code(&o, 1);
        has(
            &o,
            &format!("{head}its seat check at seat @1 is {x}; {POINTER}"),
        );
        lacks(&o, "re-mint it");
        lacks(&o, "--origin-fingerprint");
        lacks(&o, "compare");
    }
    // Without seat @2's key: the value needs every seat's key.
    let o = mr(&verify(&fx, &["--keys", &p0, &wrong]));
    code(&o, 1);
    has(
        &o,
        &format!(
            "{head}its seat check needs every seat's key: rerun with seat @2's plate or seed; {POINTER}"
        ),
    );
}

#[test]
fn jf7_r71_fingerprintless_plate_texts() {
    // Spec §4 (journeys r7 R7-1; spec fold "Seat advice simplified", review
    // r275 I-2): a plate without an origin fingerprint on a card that
    // declares fingerprints, in `verify --keys` and in the seating
    // refusal: its seat check at the seat as data, then the seat-key
    // pointer; never a remedy of its own.
    let fx = Fx::new(MULTI).untied();
    let st = other(1, OTHER);
    let b = bare(&fx, 1, &st);
    let bx = st
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(1), fx.network)
        .expect("xpub");
    let x = fx.sc_with(1, &[(1, bx)]);
    let o = mr(&verify(&fx, &["--keys", &fx.plate(0), &b, &fx.plate(2)]));
    code(&o, 1);
    has(
        &o,
        &format!(
            "plate 2 carries no origin fingerprint, and this card declares fingerprints: md cannot seat it, and it may be another wallet's plate; its seat check at seat @1 is {x}; {POINTER}"
        ),
    );
    lacks(&o, "re-mint");
    lacks(&o, "ask the seat's holder");
    let cf = fx.owners[1].seed().expect("seed").master_fingerprint();
    let path = mr_codec::plates::show_path(&fx.path(1));
    let o = mr(&hand(
        "address",
        &fx,
        &["--keys", &fx.plate(0), &b, &fx.plate(2)],
    ));
    code(&o, 1);
    has(
        &o,
        &format!(
            "plate 2 at seat @1's path {path} carries no origin fingerprint, and the card declares {cf} for seat @1: md cannot seat it, and it may be another wallet's plate; its seat check at seat @1 is {x}; {POINTER}"
        ),
    );
    lacks(&o, "re-mint");
    lacks(&o, "ask the seat's holder");
}

#[test]
fn jf7_r71_disputed_seat_tied_by_value() {
    // Spec §5c (review r233 N-3): a matching `--seat-check` ties a
    // fingerprint-disputed seat, which then reads "tied by `--seat-check`
    // (fingerprint-disputed)".
    let fx = Fx::new(MULTI).untied();
    let st = other(1, OTHER).seed().expect("seed");
    let sx = st.xpub_at(&fx.path(1), fx.network).expect("xpub");
    let kc = mk_codec::KeyCard::new(Vec::new(), Some(st.master_fingerprint()), fx.path(1), sx);
    let p1 = mk_codec::encode(&kc).expect("mk1").join(" ");
    let v = val(&fx, 1, &fx.sc_with(1, &[(1, sx)]));
    let (p0, p2) = (fx.plate(0), fx.plate(2));
    let want = "seat @1: filled by plate 2, tied by `--seat-check` (fingerprint-disputed)";
    let o = export_tip(&fx, &["--keys", &p0, &p1, &p2, "--seat-check", &v]);
    code(&o, 0);
    has(&o, want);
    let o = mr(&hand(
        "member",
        &fx,
        &["--keys", &p0, &p1, &p2, "--for-spend", "--seat-check", &v],
    ));
    code(&o, 0);
    has(&o, want);
}

/// Spec §7 `verify` (journeys r7 R7-5): the template-only text.
const TEMPLATE_ONLY: &str = "the md1 card was compared by template and origin paths only: no seat has a fingerprint or xpub on both sides, so any wallet of this template matches";

#[test]
fn jf7_r71_against_template_only_warns_before_untied_line() {
    // Spec §7 `verify` (journeys r7 R7-5): with an untied seat's line due
    // too, that line stays last and the template-only text is a warning
    // before it.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let theirs = family_o(&Fx::new(MULTI).untied());
    let md1 = theirs.card().md1_00().expect("md1").strings.join(" ");
    let plates: Vec<String> = (0..3)
        .map(|i| bare(&fx, i, &fx.owners[usize::from(i)]))
        .collect();
    let o = mr(&verify(
        &fx,
        &[
            "--keys",
            &plates[0],
            &plates[1],
            &plates[2],
            "--against",
            &md1,
        ],
    ));
    code(&o, 0);
    assert!(
        err(&o).contains(&format!("warning: {TEMPLATE_ONLY}")),
        "{}",
        all(&o)
    );
    assert!(
        last_line(&o).starts_with("verify: passed, but seats @0, @1, @2 are only filled"),
        "{}",
        all(&o)
    );
}

#[test]
fn jf7_r71_against_fingerprint_only_line() {
    // Spec §7 `verify` (review r233 M-4; J8 `AG.UFP.forge`): a forged md1
    // with the card's fingerprints and another wallet's xpubs, compared
    // with a card that carries no xpub, by fingerprint alone.
    let fx = Fx::new(MULTI).untied();
    let mut theirs = family_o(&fx).fully_keyed();
    theirs.fingerprints = true;
    let (mut d, _) = theirs.descriptor();
    let (ours, _) = fx.descriptor();
    d.tlv.fingerprints = ours.tlv.fingerprints.clone();
    let md1 = mr_codec::card::md1_card(&d).expect("md1").strings.join(" ");
    let o = mr(&verify(&fx, &["--against", &md1]));
    code(&o, 0);
    assert_eq!(
        last_line(&o),
        "verify: passed, but the md1 card was compared at seats @0, @1 and @2 by fingerprint only: the md1 card's xpubs there are not checked, since this card carries none; compare those seats' seat checks with their holders'",
        "{}",
        all(&o)
    );
    // Two cards with no xpub that compare a fingerprint: no word of the md1
    // card's xpubs; no plate, record or seed was compared.
    let md1 = fx.card().md1_00().expect("md1").strings.join(" ");
    let o = mr(&verify(&fx, &["--against", &md1]));
    code(&o, 0);
    let want = format!("{} seats @0, @1, @2: ", crate::fj1_common::NO_KEY_AT);
    assert!(last_line(&o).starts_with(&want), "{}", all(&o));
}
