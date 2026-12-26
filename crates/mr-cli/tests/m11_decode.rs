//! M11 rows for `mr decode` (spec §7 `decode`, §2, §3, §6, §7a).

use crate::m11_common;

use m11_common::*;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, OwnMark, Purpose};
use mr_codec::rows::Preset;

const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const OLDER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";

fn decode(card: &[String]) -> std::process::Output {
    let mut a = args("decode", card, &[]);
    a.extend(testnet());
    mr(&a)
}

fn hex(b: &[u8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

#[test]
fn m11_decode_flag_card() {
    // The positional card (one string, or a chunk set) and the global
    // `--network`, before or after the verb.
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let s = fx.strings();
    let o = decode(&s);
    code(&o, 0);
    let o2 = mr(&[
        vec![
            "--network".to_owned(),
            "testnet".to_owned(),
            "decode".to_owned(),
        ],
        s.clone(),
    ]
    .concat());
    code(&o2, 0);
    assert_eq!(out(&o), out(&o2));
    // A chunked card is read as one card from its strings.
    let big = Fx::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    let chunks = big.strings();
    assert!(chunks.len() >= 2, "a fully keyed 5-key card is chunked");
    code(&decode(&chunks), 0);
    // No card is a usage error; a bad card a refusal.
    code(&mr(&["decode"]), 64);
    let o = mr(&["decode", "mr1qqqqqqqq", "--network", "testnet"]);
    code(&o, 2);
    // decode takes no keys (spec §7 synopsis; errata E45 (2)).
    let mut a = args("decode", &s, &["--keys", "[00000000/0']xpub"]);
    a.extend(testnet());
    code(&mr(&a), 64);
}

#[test]
fn m11_decode_output_fields() {
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let card = fx.card();
    let o = decode(&fx.strings());
    code(&o, 0);
    has(
        &o,
        "template: wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
    );
    has(&o, "delta: 52,560 blocks");
    has(&o, "1 epoch ≈ 347 … 383 days");
    has(&o, "anchor: height 1,260,000 (the template's after())");
    has(&o, &format!("set id: {}", card.set_id().to_hex()));
    has(&o, &format!("card digest: {}", card.digest().to_hex()));
    has(&o, "(0, 0) policy id: ");
    has(&o, "units:");
    has(&o, "slots (2):");
    // A header anchor is printed as the card's.
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))")
        .axis(HEIGHT_ANCHORED)
        .rows(&["keep to-deadline:0"]);
    let o = decode(&fx.strings());
    code(&o, 0);
    has(&o, "anchor: height 900,000 (the card's anchor_height)");
}

#[test]
fn m11_decode_print_policy_id_00() {
    let fx = Fx::new(OWNER_HEIR);
    let card = fx.card();
    let id = md_codec::compute_wallet_policy_id(card.descriptor()).unwrap();
    let o = decode(&fx.strings());
    has(&o, &format!("(0, 0) policy id: {}", hex(id.as_bytes())));
    // It is printed beside the set id.
    let text = out(&o);
    let set = text.find("set id:").unwrap();
    let pol = text.find("(0, 0) policy id:").unwrap();
    assert!(pol > set && pol - set < 200, "{text}");
}

#[test]
fn m11_decode_print_digest() {
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let card = fx.card();
    let o = decode(&fx.strings());
    has(&o, &format!("card digest: {}", card.digest().to_hex()));
}

#[test]
fn m11_decode_last_valid_epochs() {
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let card = fx.card();
    let ev = card.evaluator();
    let o = decode(&fx.strings());
    for s in 0..2 {
        let last = ev.last_valid_epoch(s).unwrap();
        // With the thousands separator (review M13a n-1).
        has(
            &o,
            &format!(
                "slot {s} ends at epoch {}",
                mr_codec::tip::fmt_int(i128::from(last))
            ),
        );
    }
    // An epoch-less card: "one epoch, never ends".
    let fx = Fx::new("wsh(multi(2,@0,@1,@2))").axis(NO_AXIS);
    let o = decode(&fx.strings());
    code(&o, 0);
    has(&o, "one epoch, never ends");
    has(
        &o,
        "one epoch (no delta): this set never ends, and funds sent to it are found by scanning its 1 slot",
    );
}

#[test]
fn m11_decode_slot_table_words() {
    let fx = Fx::new(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))",
    )
    .rows(&[
        "keep off shift:+1",
        "keep scale:-1 keep",
        "add-wait:4032 keep keep",
    ]);
    let o = decode(&fx.strings());
    code(&o, 0);
    // Each slot's row, each operation in words.
    has(&o, "slot 1: keep off shift:+1");
    has(&o, "unit 1 off: this branch is removed");
    has(&o, "unit 2 shift:+1: every after() moves +1 epoch");
    has(&o, "unit 1 scale:-1: every older() is halved");
    has(&o, "unit 0 add-wait:4032: adds older(4032)");
    // Lock values at epoch 0, removed branches, dropped keys.
    has(&o, "locks at epoch 0: after(1312560)");
    has(&o, "removes: unit 1");
    has(&o, "drops: @1");
    // Open and lock-up, own wallet.
    has(&o, "lock-up: yes");
    has(&o, "own wallet: no");
    has(&o, "open: no");
    // A row that opens a lock.
    let fx = Fx::new(OLDER_HEIR).rows(&["keep open"]);
    let o = decode(&fx.strings());
    has(&o, "unit 1 open: every lock at its kind's minimum");
    has(&o, "open: yes");
}

#[test]
fn m11_decode_print_implied_map() {
    // The seat-letter flag: an implied map.
    let fx = Fx::new("wsh(multi(2,@0,@1,@2))");
    let o = decode(&fx.strings());
    has(&o, "seat map: seat = letter: A = `@0`, B = `@1`, C = `@2`");
    // A written map is printed as written.
    let mut fx = Fx::new("wsh(multi(2,@0,@1,@2))");
    fx.letters = Some(vec![0, 2, 1]);
    let o = decode(&fx.strings());
    code(&o, 0);
    has(&o, "seat map (written): `@0` = A, `@1` = C, `@2` = B");
    lacks(&o, "seat = letter");
}

#[test]
fn m11_decode_print_consent_bits() {
    let mut fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1", "keep shift:+2"]);
    fx.own_wallet = Some(vec![
        OwnMark::Marked { open_consent: true },
        OwnMark::Marked {
            open_consent: false,
        },
    ]);
    let o = decode(&fx.strings());
    code(&o, 0);
    has(&o, "own wallet: yes (open-consent bit set)");
    has(&o, "own wallet: yes (open-consent bit clear)");
    // §3's warning for a bit this release finds unneeded.
    has(
        &o,
        "consent bit set on row 1, which this release finds never open",
    );
}

#[test]
fn m11_decode_print_horizon_bundle() {
    let mut fx = Fx::new(OWNER_HEIR);
    let o = decode(&fx.strings());
    has(
        &o,
        "horizon: 10 years (the default: the card has no horizon field)",
    );
    fx.horizon = Some(25);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Held,
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    let o = decode(&fx.strings());
    code(&o, 0);
    has(&o, "horizon: 25 years");
    has(
        &o,
        "also scan: BIP 84 account 0 of every seed you hold (at most 16)",
    );
}

fn bundle_fx() -> Fx {
    let mut fx = Fx::new(OWNER_HEIR);
    fx.bundle = Some(vec![
        BundleEntry::Card {
            set_id_prefix: 0x3f2a_0b1c,
        },
        BundleEntry::Md1 {
            policy_id_prefix: 0x0123_4567,
        },
        BundleEntry::Account {
            seed: AccountSeed::Held,
            purpose: Purpose::Bip84,
            account: 0,
        },
        BundleEntry::Account {
            seed: AccountSeed::Letter {
                letter: 0,
                child: None,
            },
            purpose: Purpose::Bip86,
            account: 1,
        },
        BundleEntry::Account {
            seed: AccountSeed::Letter {
                letter: 0,
                child: Some(Child {
                    length: ChildLength::Words24,
                    index: 0,
                    child_letter: 10,
                }),
            },
            purpose: Purpose::Bip86,
            account: 0,
        },
    ]);
    fx
}

#[test]
fn m11_decode_print_bundle_checklist() {
    let o = decode(&bundle_fx().strings());
    code(&o, 0);
    has(&o, "also scan: `mr1` set 3f2a0b1c…");
    has(&o, "the md1 wallet whose policy id starts 01234567");
    has(&o, "BIP 84 account 0 of every seed you hold (at most 16)");
    has(&o, "BIP 86 account 1 of seed A");
    has(
        &o,
        "BIP 86 account 0 (and BIP 44, 49, 84) of child 24/0 of seed A (letter K), at `m/83696968'/39'/0'/24'/0'` of seed A (with seed A's passphrase, if any; the child has none of its own)",
    );
}

#[test]
fn m11_decode_print_bundle_newer_cards() {
    let o = decode(&bundle_fx().strings());
    let text = all(&o);
    let close = "cards made after this one cannot appear in this list: look for newer cards too";
    assert!(text.contains(close), "{text}");
    // It closes the checklist.
    assert!(text.find(close).unwrap() > text.find("also scan:").unwrap());
    // A card with no bundle list prints no checklist.
    let o = decode(&Fx::new(OWNER_HEIR).strings());
    lacks(&o, close);
}

fn f217_chunks(name: &str) -> Vec<String> {
    vector(name)["chunks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn m11_decode_admission_warning() {
    // A card whose (0, 0) md1 md-codec's mint policy refuses: printed with a
    // warning naming the rule, and decode succeeds.
    let o = decode(&f217_chunks("m6_pay_vec_f217_decode"));
    code(&o, 0);
    has(&o, "md-codec's mint policy would refuse this md1 today");
    has(
        &o,
        "it is printed unadmitted because the card already exists",
    );
}

#[test]
fn m11_decode_vec_f217() {
    let v = vector("m6_pay_vec_f217_decode");
    let o = decode(&f217_chunks("m6_pay_vec_f217_decode"));
    code(&o, 0);
    let md1 = &v["decode"]["testnet"]["md1_00"];
    for s in md1["strings"].as_array().unwrap() {
        has(&o, s.as_str().unwrap());
    }
    has(&o, md1["warning"].as_str().unwrap());
}

#[test]
fn m11_decode_vec_f217_md1_chunked() {
    // The three-key F-217 shape: its (0, 0) md1 is over 80 symbols, so
    // `decode` and `member --as md1` print it as md1 chunks, each exactly
    // the library vector's, with the mint warning.
    let v = vector("m6_pay_vec_f217_md1_chunked");
    let chunks = f217_chunks("m6_pay_vec_f217_md1_chunked");
    let md1 = &v["decode"]["testnet"]["md1_00"];
    let want: Vec<&str> = md1["strings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect();
    assert!(want.len() > 1, "chunked");
    let indented = |o: &std::process::Output| -> Vec<String> {
        out(o)
            .replace("\r\n", "\n")
            .lines()
            .filter_map(|l| l.strip_prefix("  "))
            .filter(|l| l.starts_with("md1"))
            .map(str::to_owned)
            .collect()
    };
    let o = decode(&chunks);
    code(&o, 0);
    assert_eq!(indented(&o), want);
    has(&o, md1["warning"].as_str().unwrap());
    // member: seat @2's record (its own origin) confirms; the card keys
    // every seat.
    let record = mr_codec::corpus_m6::fake_origin_key(3, "cafebabe");
    let mut a = vec!["member".to_owned()];
    a.extend(chunks);
    a.extend(testnet());
    a.extend(tip_args());
    a.extend(
        [
            "--epoch", "0", "--slot", "0", "--as", "md1", "--keys", &record,
        ]
        .map(String::from),
    );
    let o = mr(&a);
    code(&o, 0);
    has(&o, "md1 card:");
    assert_eq!(indented(&o), want);
    has(&o, md1["warning"].as_str().unwrap());
}

#[test]
fn m11_decode_print_deadlines() {
    // §7a "Track deadlines by hand": per member, the deadline (absolute) or
    // the wait (relative).
    let fx = Fx::new(OWNER_HEIR).rows(&["keep shift:+1"]);
    let o = decode(&fx.strings());
    has(&o, "slot 0 at epoch 0: deadline height 1,260,000");
    has(&o, "slot 1 at epoch 0: deadline height 1,312,560");
    let fx = Fx::new(OLDER_HEIR);
    let o = decode(&fx.strings());
    code(&o, 0);
    has(
        &o,
        "slot 0 at epoch 0: the @1 path: deadline = each UTXO's confirmation + 52,560 blocks (328 to 402 days)",
    );
    // A classic preset card decodes too.
    let mut fx = Fx::new(OWNER_HEIR);
    fx.preset = Some(Preset::Classic);
    code(&decode(&fx.strings()), 0);
}

/// Spec §17 row 9 leaves a time `older()`'s deadline line as it was: its
/// seconds (512 s units) and the days they make. older(4198304) is
/// 4,000 x 512 s = 2,048,000 s, 23.7 days, rounded down to 23.
#[test]
fn e88_s2_decode_time_older_deadline_seconds() {
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4198304))))");
    let o = decode(&fx.strings());
    code(&o, 0);
    has(
        &o,
        "slot 0 at epoch 0: the @1 path: deadline = each UTXO's confirmation + 2,048,000 seconds (≈ 23 days)",
    );
}

#[test]
fn m11_decode_print_tie_and_md1_00() {
    // A card without its keys names no wallet; one with all of them its own.
    let bare = Fx::new(OWNER_HEIR);
    let keyed = Fx::new(OWNER_HEIR).fully_keyed();
    let t = hex(&keyed.tie());
    for (fx, line) in [
        (
            &bare,
            "wallet tie: not known, it needs every seat's key".to_owned(),
        ),
        (
            &keyed,
            format!("wallet tie: {t} (the --tie {t} of every mk encode line)"),
        ),
    ] {
        let o = decode(&fx.strings());
        code(&o, 0);
        assert!(
            crate::m11_common::out(&o).lines().any(|l| l == line),
            "{line}"
        );
        has(&o, "(0, 0) md1 card:");
        for s in fx.card().md1_00().unwrap().strings {
            has(&o, &s);
        }
    }
}
