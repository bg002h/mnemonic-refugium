//! Journeys round 3 fix log (phase JF3, errata E53): the library rows of
//! the journeys round 3 fix list. Each batch appends its rows.

use crate::m3_common;
use crate::m9_common;

use std::str::FromStr;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use mr_codec::Network;
use mr_codec::header::{ChildLength, Purpose};
use mr_codec::plates::{join_mk1_groups, read_key};

/// A public testnet xpub (a test seed's, at `m/270028'/1'/0'`).
const TPUB: &str = "tpubDC7PmqTNh61xp4xuiYaAadYX3nzDBAeuGNpc89XMQLnAwquwCxPgrwnPqt3cbfe3aVevVaABgNLETSU2jrBGYNXubxxAc8vJXmCVqNYt92r";

/// A 2-string mk1 plate of [`TPUB`] (its strings).
fn plate() -> Vec<String> {
    let kc = mk_codec::KeyCard::new(
        vec![[1, 2, 3, 4]],
        Some(Fingerprint::from_str("f422b5bc").unwrap()),
        DerivationPath::from_str("m/270028'/1'/0'").unwrap(),
        Xpub::from_str(TPUB).unwrap(),
    );
    let v = mk_codec::encode(&kc).unwrap();
    assert_eq!(v.len(), 2, "{v:?}");
    v
}

/// `s` in groups of 5 separated by `sep`.
fn group(s: &str, sep: char) -> String {
    let c: Vec<char> = s.chars().collect();
    c.chunks(5)
        .map(|g| g.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(&sep.to_string())
}

fn join(pieces: &[&str]) -> Vec<String> {
    join_mk1_groups(pieces)
}

#[test]
fn jf3_1_join_mk1_groups_rules() {
    // R3-1: an mk1 string's display groups (mk encode's `--group-size`,
    // separators space, `-`, `,`) join the string they follow; a group is
    // bech32 characters only, so it never holds the `1` every string
    // starts with (`mk1`, `ms1`, `mr1`), and never starts a key.
    let p = plate();
    let spaced = format!("{} {}", group(&p[0], ' '), group(&p[1], ' '));
    let pieces: Vec<&str> = spaced.split_whitespace().collect();
    assert_eq!(join(&pieces), p);
    for sep in ['-', ','] {
        let g = [group(&p[0], sep), group(&p[1], sep)];
        assert_eq!(join(&[&g[0], &g[1]]), p, "{sep}");
    }
    // Upper case is kept as typed (BIP 173's one-case rule is mk's).
    let up = group(&p[0].to_ascii_uppercase(), ' ');
    let pieces: Vec<&str> = up.split(' ').collect();
    assert_eq!(join(&pieces), vec![p[0].to_ascii_uppercase()]);
    // Nothing joins a piece that is not a group.
    let ms1 = "ms10entrsqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq";
    let mr1 = "mr1ppy7vqqyzsgfgyppqqxpxpgnxjakqqn88sq";
    let rec = format!("[f422b5bc/270028h/1h/0h]{TPUB}");
    for other in [ms1, mr1, rec.as_str(), "abandon", "@1=qqqqq"] {
        let got = join(&["mk1qp", "gylyp", other]);
        assert_eq!(
            got,
            vec!["mk1qpgylyp".to_owned(), other.to_owned()],
            "{other}"
        );
    }
    // A piece with a character outside the mk1 alphabet that is not a word
    // of a seed phrase is a mistyped group (review JF3-importants-r1 n1).
    assert_eq!(
        join(&["mk1qp", "gylyp", "ab1cd"]),
        vec!["mk1qpgylypab1cd".to_owned()]
    );
    // A first piece that is no mk1 string draws no group.
    assert_eq!(join(&["gylyp", "qqsqs"]), vec!["gylyp", "qqsqs"]);
    assert_eq!(join(&[ms1, "qqsqs"]), vec![ms1, "qqsqs"]);
    // A separator alone is dropped inside a plate.
    assert_eq!(join(&["mk1qp", "-", "gylyp"]), vec!["mk1qpgylyp"]);
}

#[test]
fn jf3_1_read_key_lone_string_named() {
    // R3-1 (J3 N1, J5 M-3): a chunked plate's string given alone drew
    // mk's "chunked-header malformed", cut. It is named.
    let p = plate();
    for (i, s) in p.iter().enumerate() {
        let e = read_key(1, &[s.as_str()]).unwrap_err().to_string();
        assert_eq!(
            e,
            format!(
                "key 1: string {} of a 2-string mk1 plate, given without the plate's other strings: give every string of the plate: in `--keys`, in one quoted value or as values one after another; in `--keys-file`, on the lines that follow it",
                i + 1
            )
        );
    }
    // Both strings, in either order, read.
    read_key(1, &[&p[0], &p[1]]).unwrap();
    read_key(1, &[&p[1], &p[0]]).unwrap();
}

#[test]
fn jf3_3_spend_recipe_destination_texts() {
    // R3-3 (J3 N2): step (3) names the destination the run's shape needs.
    use mr_codec::handout::{RecipeCall, SweepTo, spend_recipe};
    let ev = m3_common::ev_ok(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1312560))))",
        mr_codec::eval::EpochAxis {
            delta_height: Some(1000),
            delta_time: None,
            anchor_height: None,
            anchor_time: None,
        },
        &[],
    );
    let call = RecipeCall {
        network: Network::Regtest,
        head: "mr member CARD".into(),
        tail: "--height 1 --time 2".into(),
        seeds_at: String::new(),
        range: [0, 999],
    };
    let step3 = |to: SweepTo| {
        spend_recipe(
            &ev,
            0,
            0,
            &[],
            false,
            &call,
            to,
            &mr_codec::handout::Signing {
                signers: &std::collections::BTreeSet::new(),
                by_seeds: false,
            },
            &mr_codec::paths::CardSeatMap::new(vec![0, 1]),
        )
        .unwrap()
        .into_iter()
        .find(|l| l.starts_with("(3) "))
        .unwrap()
    };
    for (to, want) in [
        (
            SweepTo::Current,
            "(DESTINATION is the address `mr address` gave; the wallet only watches",
        ),
        (
            SweepTo::Heir,
            "(DESTINATION is an address of a wallet of your own, never this card's: as an heir spending after the owner, sweep with no change out of the card, not to the current epoch, whose paths open to the other keys before yours (§7a); the wallet only watches",
        ),
        (
            SweepTo::Unknown,
            "(DESTINATION is the address `mr address` gave, or, if you are an heir spending after the owner, an address of a wallet of your own, never this card's (§7a); the wallet only watches",
        ),
        (
            SweepTo::Compromised,
            "(DESTINATION is a place the destination rule below names, never an address of this card; the wallet only watches",
        ),
    ] {
        let s = step3(to);
        assert!(s.contains(want), "{to:?}: {s}");
        // The rest of step (3) (errata E52 nits A+B) is unchanged; since spec
        // PR 27 (§9 Q42, "Lead with sendall") the `walletcreatefundedpsbt`
        // alternative follows it and ends the step.
        // Errata E186's two sentences on the second command stand between.
        for part in [
            "without `inputs`, `sendall` sweeps every UTXO of the wallet, other members' too. Each path has two commands",
            "as a second output. Or build the spend by hand with `walletcreatefundedpsbt`",
        ] {
            assert!(s.contains(part), "{s}");
        }
        assert!(s.ends_with("which fails every after() path):"), "{s}");
    }
}

#[test]
fn jf3_3_spend_recipe_destination_kinds() {
    // FIX bc1z warning: on mainnet the line stands directly under step (3)
    // for every destination text; on the other networks it is not printed.
    use mr_codec::handout::{RecipeCall, SweepTo, spend_recipe};
    let ev = m3_common::ev_ok(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1312560))))",
        mr_codec::eval::EpochAxis {
            delta_height: Some(1000),
            delta_time: None,
            anchor_height: None,
            anchor_time: None,
        },
        &[],
    );
    for network in [
        Network::Main,
        Network::Testnet,
        Network::Signet,
        Network::Regtest,
    ] {
        let call = RecipeCall {
            network,
            head: "mr member CARD".into(),
            tail: "--height 1 --time 2".into(),
            seeds_at: String::new(),
            range: [0, 999],
        };
        for to in [
            SweepTo::Current,
            SweepTo::Heir,
            SweepTo::Unknown,
            SweepTo::Compromised,
        ] {
            let l = spend_recipe(
                &ev,
                0,
                0,
                &[],
                false,
                &call,
                to,
                &mr_codec::handout::Signing {
                    signers: &std::collections::BTreeSet::new(),
                    by_seeds: false,
                },
                &mr_codec::paths::CardSeatMap::new(vec![0, 1]),
            )
            .unwrap();
            let at: Vec<usize> = (0..l.len())
                .filter(|&i| l[i].starts_with("  check DESTINATION before you fill it in: "))
                .collect();
            let three = l.iter().position(|x| x.starts_with("(3) ")).unwrap();
            let want = if network == Network::Main {
                vec![three + 1]
            } else {
                vec![]
            };
            assert_eq!(at, want, "{network:?} {to:?}: {l:#?}");
        }
    }
}

#[test]
fn jf3_6_restore_text_child_first() {
    // R3-6 (J6 N2): a child entry's account is restored from the child's
    // words, or from the parent's at the child's BIP-85 path; "from seed
    // L's words" alone gave the parent's own account. The wording is spec
    // §7 "Restoring the cheap hot wallet" as spec PR 24 (master `3c2331b`)
    // merged it, with the purpose and account.
    use mr_codec::export::restore_text;
    assert_eq!(
        restore_text(Purpose::Bip86, 0, 6, Some((ChildLength::Words24, 1))),
        "restore this wallet in any BIP 86 wallet, account 0, from its BIP-85 child's words (the words of child 24/1 of seed G; they have no passphrase of their own), or derive that child from seed G's words, with its passphrase if it has one, at m/83696968'/39'/0'/24'/1'; it needs no card, no registration and no migration"
    );
    assert_eq!(
        restore_text(Purpose::Bip84, 2, 0, Some((ChildLength::Words12, 3))),
        "restore this wallet in any BIP 84 wallet, account 2, from its BIP-85 child's words (the words of child 12/3 of seed A; they have no passphrase of their own), or derive that child from seed A's words, with its passphrase if it has one, at m/83696968'/39'/0'/12'/3'; it needs no card, no registration and no migration"
    );
    // The path is the one `mr` derives the child at.
    let path = mr_codec::bip85::bip39_path(24, 1).unwrap();
    assert_eq!(format!("m/{path}"), "m/83696968'/39'/0'/24'/1'");
    // A seed's own account.
    assert_eq!(
        restore_text(Purpose::Bip84, 0, 0, None),
        "restore this wallet in any BIP 84 wallet, account 0, from seed A's words with its passphrase if it has one; it needs no card, no registration and no migration"
    );
}

// ---- Minors batch N1, review m5: a hot seat's supplying plate ---------------

use crate::m10a_common;

use m10a_common::A_C0K;
use mr_codec::Error;
use mr_codec::corpus_m10a::{KeySpec, SeatCase, SeedSpec};
use mr_codec::plates::SeatVerb;
use mr_codec::seating::{self, HotEntry, SeatingInputs};

const HOT3: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))";

/// A card without fingerprints that keys its hot seat @3 (the child 24/0
/// of seed A), with the seeds of A, B and C given and a plate for seat @3
/// carrying `fp` as its origin fingerprint (the child's own when `None`).
fn hot_plate_case(verb: SeatVerb, flip: bool) -> Result<seating::Seating, Error> {
    let mut case = SeatCase::new(
        HOT3,
        vec![
            SeedSpec::tag(0, A_C0K),
            SeedSpec::tag(1, "b"),
            SeedSpec::tag(2, "c"),
            SeedSpec::child(0, A_C0K, 24, 0),
        ],
        verb,
    );
    case.hot = Some(HotEntry {
        parent: 0,
        length: ChildLength::Words24,
        index: 0,
        child_letter: 10,
    });
    case.fingerprints = false;
    case.keyed = vec![3];
    case.seeds = vec![
        SeedSpec::tag(0, A_C0K),
        SeedSpec::tag(1, "b"),
        SeedSpec::tag(2, "c"),
    ];
    case.keys = vec![KeySpec::plate(3)];
    let card = case.card()?;
    let set = case.seed_set()?;
    let mut keys = case.key_inputs_for(&card)?;
    if flip {
        let mut b = keys[0].fingerprint.expect("plate fingerprint").to_bytes();
        b[3] ^= 1;
        keys[0].fingerprint = Some(Fingerprint::from(b));
    }
    let mut inputs = SeatingInputs::new(verb);
    inputs.seeds = set.as_ref();
    inputs.keys = &keys;
    seating::seat(&card, &inputs)
}

#[test]
fn jf3_m5_hot_seat_plate_fp_compared_with_child() {
    // Review m5: on a card without fingerprints a plate that supplies the
    // keyed hot seat declares the fingerprint; the hot parent's child
    // derives the key with another one, so the plate's was mistyped
    // (errata E53 R3-2: "else the origin fingerprint of the plate or
    // record that filled the seat"). Refused outside the recovery verbs.
    let ok = hot_plate_case(SeatVerb::Verify, false).expect("a right plate passes");
    assert!(ok.seats[3].is_some());
    let e = hot_plate_case(SeatVerb::Verify, true).expect_err("a mistyped plate is refused");
    assert!(
        matches!(e, Error::DeclaredFingerprintMistyped { seat: 3, .. }),
        "{e}"
    );
    // The recovery verbs warn and keep the seat fingerprint-disputed.
    let s = hot_plate_case(SeatVerb::Export, true).expect("export warns");
    assert!(s.fingerprint_disputed.contains(&3), "{:?}", s.warnings);
    assert!(
        s.warnings.iter().any(|w| w.contains("was mistyped")),
        "{:?}",
        s.warnings
    );
}

// ---- Minors batch N2 -------------------------------------------------------

#[test]
fn jf3_mk_argv_origin_picks_the_run_text() {
    use mr_codec::Error;
    use mr_codec::corpus_m10a::SeedSpec;
    use mr_codec::seeds::{SeedOptions, read_seeds};
    let phrase = SeedSpec::tag(0, "jf3-mk")
        .words()
        .expect("words")
        .to_string();
    let words: Vec<&str> = phrase.split(' ').collect();
    let n = words.len();
    let with = |breaks: &[usize]| {
        let opts = SeedOptions {
            argv_breaks: breaks.iter().copied().collect(),
            ..SeedOptions::default()
        };
        read_seeds(&words, &opts).expect_err("a refusal")
    };
    // No origin known, or every separator a comma: the comma text.
    assert!(matches!(with(&[]), Error::SeedWordsCommaJoined { first: 1, last } if last == n));
    // The command line's own break inside the run: the shell split it.
    let all: Vec<usize> = (1..n).collect();
    assert!(matches!(with(&all), Error::SeedWordsShellSplit { first: 1, last } if last == n));
    assert!(matches!(with(&[5]), Error::SeedWordsShellSplit { first: 1, last } if last == n));
    // A break after the run is not inside it.
    assert!(matches!(with(&[n]), Error::SeedWordsCommaJoined { .. }));
}

#[test]
fn jf3_ml_key_like_seeds_are_named_by_kind() {
    use mr_codec::Error;
    use mr_codec::seeds::{SeedOptions, read_seeds};
    let opts = SeedOptions::default();
    for (s, what) in [
        ("mk1qpzry9x8gf2tvdw0s3jn54khce6mua7l", "an mk1 plate"),
        ("MK1QPZRY9X8GF2TVDW0S3JN54KHCE6MUA7L", "an mk1 plate"),
        (
            "[f422b5bc/270028h/1h/0h]tpubDC7",
            "a `[fingerprint/path]xpub` record",
        ),
        ("@1=mk1qpzry", "an `@i=`-bound key"),
        ("tpubDC7PmqTNh61x", "an extended public key"),
        ("mr1pkj2uqsqs", "an mr1 or md1 card string"),
    ] {
        let e = read_seeds(&[s], &opts).expect_err(s);
        assert!(
            matches!(&e, Error::SeedIsKey { n: 1, what: w, .. } if *w == what),
            "{s}: {e}"
        );
        assert!(!e.to_string().contains(s), "echoed: {e}");
    }
    // Words are still words.
    let e = read_seeds(&["abandon"], &opts).expect_err("one word");
    assert!(matches!(e, Error::SeedWordsInvalid(1, _)), "{e}");
}

#[test]
fn jf3_mm_mistyped_group_joins_its_string() {
    // Review JF3-importants-r1 n1: a piece after an mk1 string that is
    // letters and digits but not all mk1 alphabet (`b`, `i`, `o`, `1`)
    // is a mistyped group, joined so the string gets the character error;
    // a string start is never joined.
    let p = plate();
    let g = group(&p[0], ' ');
    let mut pieces: Vec<String> = g.split(' ').map(str::to_owned).collect();
    pieces[3] = pieces[3].replacen(&pieces[3][..1], "b", 1);
    let refs: Vec<&str> = pieces.iter().map(String::as_str).collect();
    let joined = join(&refs);
    assert_eq!(joined.len(), 1, "{joined:?}");
    assert_eq!(joined[0].len(), p[0].len());
    assert_eq!(&joined[0][15..16], "b");
    for start in ["ms1qqqqq", "MR1PKJ2U", "md1qpzry", "mk1qpzry"] {
        let out = join(&[&p[0], start]);
        assert_eq!(out.len(), 2, "{start}");
    }
    // Too long for a group, or not letters and digits: a separate piece.
    assert_eq!(join(&[&p[0], "abcdefghijklmnop"]).len(), 2);
    assert_eq!(join(&[&p[0], "@1=x"]).len(), 2);
}

#[test]
fn jf3_mm_unusable_length_is_the_checksum_refusal() {
    for n in [94usize, 109, 5] {
        let s = format!("mk1{}", "q".repeat(n));
        let e = read_key(1, &[&s]).expect_err("refused");
        assert!(
            matches!(
                e,
                mr_codec::Error::PlateChecksum {
                    position: 1,
                    string: 1,
                    of: 1,
                    uncorrectable: true
                }
            ),
            "{n}: {e}"
        );
    }
}

#[test]
fn jf3_ml_seed_material_under_keys_is_named() {
    let e = read_key(2, &["MS1ENTRSQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQ"]).expect_err("refused");
    let t = e.to_string();
    assert!(
        t.contains(
            "key 2: this value looks like an ms1 string (not echoed): seeds go in `--seeds`"
        ),
        "{t}"
    );
    let e = read_key(1, &["zoo", "zoo", "zoo"]).expect_err("refused");
    assert!(
        e.to_string()
            .contains("looks like seed words (3 words, not echoed)"),
        "{e}"
    );
    // A lone word is read as seed words (re-check r1 I-2).
    let e = read_key(1, &["qzqzqz"]).expect_err("refused");
    assert!(
        e.to_string()
            .contains("looks like seed words (1 word, not echoed)"),
        "{e}"
    );
    // Not seed material: the old text.
    let e = read_key(1, &["qzqz1qz"]).expect_err("refused");
    assert!(
        e.to_string()
            .contains("neither an mk1 plate nor a `[fingerprint/path]xpub` record"),
        "{e}"
    );
}

// ---- Batch N3: epochs, slots and tips (M-u … M-z) and the grouped nits -----

use mr_codec::eval::Tip;
use mr_codec::guard::{OpenPath, epochs_label, open_lines, seats_text};
use mr_codec::paths::Axis;
use mr_codec::tip::{self, TipMode, check_tip};
use std::collections::BTreeSet;

#[test]
fn jf3_mw_tip_gap_beyond_release_age_says_check_flags() {
    // J5 M-5: height 961,000 at time 1,759,300,000 is 311 days off the
    // anchor's extrapolation, though the anchor is 529 days old: a release's
    // age explains a tenth of that at most, so the text says to check
    // `--height` and `--time`, not to use a current release.
    let t = Tip {
        height: 961_000,
        time: 1_759_300_000,
    };
    let v = check_tip(Network::Main, t, TipMode::Refuse).unwrap();
    let text = v.lines.join("\n");
    assert!(
        text.contains(
            "this release's anchor is 529 days old at this tip, which does not explain a gap of 311 days: check `--height` and `--time` (`blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`)"
        ),
        "{text}"
    );
    assert!(!text.contains("use a current release"), "{text}");
}

#[test]
fn jf3_mw_tip_gap_within_release_age_keeps_release_advice() {
    // The anchor 2,200 days old and the tip 200 days off its extrapolation:
    // within a tenth of the age, the old text stands.
    let t = Tip {
        height: 840_000 + 288_000,
        time: 1_713_571_767 + 2_200 * 86_400,
    };
    let v = check_tip(Network::Main, t, TipMode::Refuse).unwrap();
    let text = v.lines.join("\n");
    assert!(
        text.contains(
            "this release's anchor is 2,200 days old at this tip: if the tip is right, use a current release or `--accept-tip`"
        ),
        "{text}"
    );
    assert!(!text.contains("check `--height`"), "{text}");
}

fn open_path(epoch: u64, short: bool) -> OpenPath {
    OpenPath {
        keys: BTreeSet::from([0u8]),
        epoch,
        short,
        earlier: !short,
        axis: Axis::Height,
        deposits: (1_000_000, 1_000_000),
        opens: 1_300_000,
    }
}

#[test]
fn jf3_mx_open_print_groups_by_reason() {
    // J5 M-6: the epochs that differ in why they are open were printed
    // under the first epoch's reason. One line per (keys, reason).
    let tip = Tip {
        height: 1_000_000,
        time: 1_900_000_000,
    };
    let found = [
        open_path(0, true),
        open_path(1, true),
        open_path(5, false),
        open_path(6, false),
    ];
    let lines = open_lines(&found, tip);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].contains("within the short-delay threshold of the deposit")
            && lines[0].ends_with(": epochs 0-1"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains("earlier than at slot 0 by more than the short-delay threshold")
            && lines[1].ends_with(": epochs 5-6"),
        "{}",
        lines[1]
    );
    // One epoch is one epoch.
    let lines = open_lines(&[open_path(3, true)], tip);
    assert!(lines[0].ends_with(": epoch 3"), "{}", lines[0]);
}

#[test]
fn jf3_nit_plural_labels() {
    // J1 N12, J4 N3, J5 N-1: "1 epochs", "epochs 2", "seats @0".
    assert_eq!(epochs_label(&[2]), "epoch 2");
    assert_eq!(epochs_label(&[2, 2]), "epoch 2");
    assert_eq!(epochs_label(&[0, 1, 2, 7]), "epochs 0-2, 7");
    assert_eq!(epochs_label(&[4, 5]), "epochs 4-5");
    assert_eq!(seats_text(&["@0".to_owned()]), "seat @0");
    assert_eq!(
        seats_text(&["@0".to_owned(), "@1".to_owned()]),
        "seats @0, @1"
    );
}

#[test]
fn jf3_nit_far_heights_are_not_dated() {
    // J2 N11, J4 N8: height 499,988,960 is ≈ the year 10565 at nine
    // minutes a block; a date that far out is no date.
    let t = Tip {
        height: 1_000_000,
        time: 1_900_000_000,
    };
    assert_eq!(tip::height_date(499_988_960, t), "after the year 9999");
    assert_eq!(
        tip::format_date_i128(300_000_000_000),
        "after the year 9999"
    );
    // Ordinary dates are unchanged.
    assert_eq!(tip::format_date(1_759_300_000), "2025-10-01");
    assert_eq!(tip::height_date(1_260_000, t), "2034-08-28");
}

#[test]
fn jf3_my_epoch0_invalid_names_the_lock() {
    // J2 N6: "slot 1 has no valid epoch: its member at epoch 0 is invalid"
    // named neither the lock nor its bound.
    let e = mr_codec::Error::Epoch0Invalid {
        slot: 1,
        cause: ": its `after(2,175,251,200)` is a time above 2,147,483,647".into(),
    };
    assert_eq!(
        e.to_string(),
        "slot 1 has no valid epoch: its member at epoch 0 is invalid: its `after(2,175,251,200)` is a time above 2,147,483,647 (spec §5)"
    );
}

#[test]
fn jf3_nit_record_parse_texts_name_the_fault() {
    // J1 N8: "…record: the xpub" and "…record: the path" named nothing.
    let bad_path = format!("[f422b5bc/499x/1h/0h]{TPUB}");
    let e = read_key(1, &[&bad_path]).expect_err("refused").to_string();
    assert!(
        e.contains("the path is not a BIP 32 path: write steps as numbers, each with `'` or `h` when hardened, separated by `/`"),
        "{e}"
    );
    let bad_xpub = format!(
        "[f422b5bc/270028h/1h/0h]{}",
        TPUB.replacen("tpubDC7", "tpubDC8", 1)
    );
    let e = read_key(1, &[&bad_xpub]).expect_err("refused").to_string();
    assert!(
        e.contains("the xpub does not read as an xpub (a character is mistyped, so its checksum fails): copy it again from the signer"),
        "{e}"
    );
}

#[test]
fn jf3_nit_stripped_quote_record_names_the_shell_first() {
    // J4 N4: a record whose `'`s a shell stripped, with the key's last
    // step hardened, was told "export the key at m/499/1/0" before the
    // shell hint.
    let stripped = format!("[f422b5bc/499/1/0]{TPUB}");
    let e = read_key(1, &[&stripped]).expect_err("refused").to_string();
    assert!(e.contains("if a shell stripped its `'`s"), "{e}");
    assert!(!e.contains("export the key at"), "{e}");
}

// ---- Minors review r1: the fold of the whole-diff review of N1-N3 -----------

#[test]
fn jf3_r1_mz_reorder_verdict_is_computed_once() {
    // M6: `create` asked for a row's reorder verdict twice (the guardrails
    // and the kit notes), each a pass over every epoch of the row; the
    // verdict is a pure function of the evaluator, the slot, `marked`, the
    // verb, the tip and the lead, so the second ask is the first's answer.
    // Other arguments are other asks.
    use m9_common::{OWNER_HEIR, ctx, ev, hx, tip};
    use mr_codec::guard::{self, Verb};
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    assert_eq!(e.reorder_memo_len(), 0);
    let c = ctx(tip(900_000), Verb::Create);
    let a = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 1);
    let b = guard::reorder_verdict(&e, 1, &c, false).unwrap();
    assert_eq!(a, b);
    assert_eq!(e.reorder_memo_len(), 1, "the second ask is not computed");
    // A clone has the same rows and shares the answers.
    let f = e.clone();
    assert_eq!(guard::reorder_verdict(&f, 1, &c, false).unwrap(), a);
    assert_eq!(e.reorder_memo_len(), 1);
    // Another mark, verb, tip is another ask (never a stale answer).
    guard::reorder_verdict(&e, 1, &c, true).unwrap();
    assert_eq!(e.reorder_memo_len(), 2);
    let up = ctx(tip(900_000), Verb::Upgrade);
    guard::reorder_verdict(&e, 1, &up, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 3);
    let later = ctx(tip(901_000), Verb::Create);
    guard::reorder_verdict(&e, 1, &later, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 4);
}

#[test]
fn jf3_r1_mn_string_refusals_count_from_zero_and_say_so() {
    // M4: the chunk-set refusals numbered strings from 1 while every other
    // string refusal counts from 0, as `mr repair` does. One convention,
    // said once beside a string above 0.
    use mr_codec::Error;
    let note = "(strings count from 0, as in `mr repair`)";
    let e = Error::ChunkSetIdMismatch {
        first_index: 0,
        index: 1,
        expected: 0x1395c,
        got: 0x2395c,
        expected_count: 4,
        got_count: 4,
    };
    let t = e.to_string();
    assert!(
        t.starts_with(&format!(
            "string 1 {note} is of the chunk set that begins `mr1p"
        )),
        "{t}"
    );
    assert!(
        t.contains(", but string 0 of the set that begins `mr1p"),
        "{t}"
    );
    assert!(
        !t.contains("string 2") && !t.contains("string 1 of the set"),
        "{t}"
    );
    let t = Error::ChunkCountMismatch {
        first_index: 0,
        index: 3,
        expected: 4,
        got: 5,
    }
    .to_string();
    assert_eq!(
        t,
        format!("string 3 {note} says the card has 5 chunks, but string 0 says 4")
    );
    let t = Error::NotAChunk(2).to_string();
    assert!(
        t.starts_with(&format!("string 2 {note} is a single-string card")),
        "{t}"
    );
    // String 0 needs no note.
    let t = Error::NotAChunk(0).to_string();
    assert!(t.starts_with("string 0 is a single-string card"), "{t}");
}

#[test]
fn jf3_r1_nit_is_open_row_is_the_migration_lines_condition() {
    // Nit 4: `current` found an open row by matching the migration line's
    // text. The condition is a function the line is built from.
    use m9_common::{OWNER_HEIR, ev, hx, tip};
    use mr_codec::current::{is_open_row, migration_line};
    let e = ev(OWNER_HEIR, hx(52_560), &["keep open"]);
    let t = tip(1_000_000);
    for (s, consent) in [(0, false), (1, false), (1, true)] {
        let open = is_open_row(&e, 1, s, t, consent).unwrap();
        let line = migration_line(&e, 1, s, t, consent).unwrap();
        assert_eq!(
            open,
            line.contains("is an open row at epoch"),
            "{s} {consent}: {line}"
        );
    }
    assert!(is_open_row(&e, 1, 1, t, false).unwrap());
    assert!(
        !is_open_row(&e, 1, 1, t, true).unwrap(),
        "a consented row is not open"
    );
    assert!(
        !is_open_row(&e, 1, 0, t, false).unwrap(),
        "slot 0 is never an open row"
    );
    // A row that is not open at the tip.
    let k = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    assert!(!is_open_row(&k, 1, 1, t, false).unwrap());
}

// ---- JF3 Minors review fold r2 (`agent-reports/whole-diff-mr-JF3-minors-r2.md`)

#[test]
fn jf3_r2_library_remedies_print_capital_placeholders() {
    // The remedies that still printed `<...>` (a redirection in every
    // shell): the `--next` target grammar and the role letter list.
    use mr_codec::export::{parse_next, resolve_prefix};
    use mr_codec::kits;
    let t = parse_next("1:zz").unwrap_err().to_string();
    assert!(
        t.contains("a target is an entry (`held:PURPOSE:N`, `L:PURPOSE:N`, `L/WORDS/I:PURPOSE:N`; L one of A … P, WORDS 12 or 24, I the child's index, PURPOSE one of 44, 49, 84, 86) or a member (`[PREFIX:]E/S`, the prefix 8 to 16 lower-case hex digits, a card digest having 16)"),
        "{t}"
    );
    let two = vec!["a".repeat(16), "b".repeat(16)];
    let t = resolve_prefix(None, &two).unwrap_err().to_string();
    assert!(t.contains("`--next K:PREFIX:E/S`"), "{t}");
    let t = kits::parse_role("alice=creator:AB")
        .unwrap_err()
        .to_string();
    assert!(
        t.contains("`AB` is not a letter A … P, `LETTER#FINGERPRINT` or `hot`"),
        "{t}"
    );
    for t in [
        parse_next("1:zz").unwrap_err().to_string(),
        resolve_prefix(None, &two).unwrap_err().to_string(),
        t,
    ] {
        assert!(!t.contains('<') && !t.contains('>'), "{t}");
    }
}

#[test]
fn jf3_r2_memo_tells_tip_time_and_lead_apart() {
    // N4: the memo key holds tip.time and the lead too; each is another ask.
    use m9_common::{OWNER_HEIR, ctx, ev, hx, tip, tip_at};
    use mr_codec::eval::Lead;
    use mr_codec::guard::{self, Verb};
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let base = ctx(tip(900_000), Verb::Create);
    guard::reorder_verdict(&e, 1, &base, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 1);
    let mut later = base;
    later.tip = tip_at(900_000, base.tip.time + 600);
    guard::reorder_verdict(&e, 1, &later, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 2, "tip.time is part of the ask");
    let mut blocks = base;
    blocks.lead = Lead {
        blocks: base.lead.blocks + 1,
        seconds: base.lead.seconds,
    };
    guard::reorder_verdict(&e, 1, &blocks, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 3, "lead.blocks is part of the ask");
    let mut secs = base;
    secs.lead = Lead {
        blocks: base.lead.blocks,
        seconds: base.lead.seconds + 1,
    };
    guard::reorder_verdict(&e, 1, &secs, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 4, "lead.seconds is part of the ask");
    // The same asks again are answered, not added.
    guard::reorder_verdict(&e, 1, &later, false).unwrap();
    guard::reorder_verdict(&e, 1, &secs, false).unwrap();
    assert_eq!(e.reorder_memo_len(), 4);
}

#[test]
fn jf3_r2_evaluator_debug_does_not_show_the_memo() {
    // N5: `{:?}` of an evaluator (or of a card holding one) depended on the
    // call history through the memo's contents; it prints the evaluator.
    use m9_common::{OWNER_HEIR, ctx, ev, hx, tip};
    use mr_codec::guard::{self, Verb};
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    let before = format!("{e:?}");
    guard::reorder_verdict(&e, 1, &ctx(tip(900_000), Verb::Create), false).unwrap();
    assert_eq!(e.reorder_memo_len(), 1);
    assert_eq!(format!("{e:?}"), before, "the memo is not printed");
    assert!(before.starts_with("Evaluator {"), "{before}");
}

/// mr-3 (architect-secmn-stops-mr1-rest-1207 R4; sfdoc-shell-split-argv-advice):
/// the split-words refusal advises no command line; it names values only.
#[test]
fn secmn_shell_split_text_names_values_not_argv() {
    let e = Error::SeedWordsShellSplit { first: 1, last: 12 };
    assert_eq!(
        e.to_string(),
        "seeds 1 to 12 are one word each, every one a BIP-39 list word, and arrived as separate values: one seed's words were split; give each seed's words as one value, separating its words with spaces, and seeds with commas"
    );
}
