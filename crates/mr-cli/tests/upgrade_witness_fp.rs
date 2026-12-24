//! `mr upgrade` compares the master fingerprints a witness gives with the
//! ones the new card would declare for the same keys (errata E121). Public
//! test seeds, testnet only.

use crate::jf8_e_pr69::{card_fp, full, text};
use crate::jf8_f_pr70::{DEAD, ZERO, fp_a};
use crate::m11_common::{code, seeds_arg};
use crate::m13b_common::{self, Up, W};

/// Runs `u` with the wallet descriptor `d` as its witness.
fn witnessed(mut u: Up, d: &str) -> std::process::Output {
    u.witness = W::Raw(vec!["--witness-descriptor".into(), d.into()]);
    u.run()
}

/// Asserts the refusal `want`, exit 1, before any card or kit line.
fn refused(o: &std::process::Output, want: &str) {
    code(o, 1);
    let t = text(o);
    assert!(t.contains(want), "{t}");
    assert!(!t.contains("card:"), "no card: {t}");
    assert!(!t.contains("kit "), "no kit: {t}");
}

/// The refusal: the witness's flag, the seats, and the remedy for a wrong
/// witness.
fn want(flag: &str, seats: &str, fix: &str) -> String {
    format!(
        "mr: the witness ({flag}) gives another master fingerprint than this card would declare, for the same key: {seats}. One of the two is wrong, and a signer finds its key by this fingerprint. If the witness's is wrong, {fix}. If the card's may be wrong, see \"If a seat's key is in doubt\" in `mr --help`"
    )
}

/// The remedy on an md1 card that keys every seat.
const DROP: &str = "rerun without the witness: this md1 card carries every key";

/// The remedy where the run needs a witness.
const FUNDED: &str =
    "give a funded address of this wallet in its place: `--funded-address ADDRESS --index I`";

/// The owner-heir md1 without keys, both seats' records given.
fn unkeyed() -> Up {
    Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"])
}

/// [`unkeyed`] with seat @1's fingerprint mistyped `deadbeef` in the md1
/// and in its record, so the binding check passes.
fn unkeyed_mistyped() -> Up {
    let mut u = unkeyed();
    let r = u.record(1);
    u.record_over.insert(1, format!("[deadbeef{}", &r[9..]));
    u.fp_over.insert(1, Some(DEAD));
    u
}

#[test]
fn uwfp_keyed_seat_descriptor_refused() {
    let honest = full().wallet_descriptor(false);
    let mut u = full();
    u.fp_over.insert(0, Some(DEAD));
    refused(
        &witnessed(u.clone(), &honest),
        &want(
            "`--witness-descriptor`",
            "seat @0: deadbeef on the card, 472e815c in the witness",
            DROP,
        ),
    );
    // Both seats, in one refusal.
    u.fp_over.insert(1, Some([0xca, 0xfe, 0xba, 0xbe]));
    refused(
        &witnessed(u, &honest),
        &want(
            "`--witness-descriptor`",
            "seat @0: deadbeef on the card, 472e815c in the witness; seat @1: cafebabe on the card, bb5fc9ca in the witness",
            DROP,
        ),
    );
    // Control: the honest md1 with the same witness.
    let o = witnessed(full(), &honest);
    code(&o, 0);
    assert_eq!(card_fp(&o, 0), Some(fp_a()));
}

#[test]
fn uwfp_unkeyed_seat_descriptor_refused() {
    let honest = unkeyed().wallet_descriptor(false);
    let seats = "seat @1: deadbeef on the card, bb5fc9ca in the witness";
    refused(
        &witnessed(unkeyed_mistyped(), &honest),
        &want("`--witness-descriptor`", seats, FUNDED),
    );
    // The change chain's and the `<0;1>` descriptor say the same.
    for d in [
        unkeyed().wallet_descriptor(true),
        unkeyed().wallet_multipath(),
    ] {
        refused(
            &witnessed(unkeyed_mistyped(), &d),
            &want("`--witness-descriptor`", seats, FUNDED),
        );
    }
    // The remedy for a wrong witness, followed: the run mints.
    let mut u = unkeyed_mistyped();
    u.witness = W::Funded {
        index: 0,
        change: false,
    };
    code(&u.run(), 0);
}

#[test]
fn uwfp_witness_md1_refused() {
    let honest = m13b_common::md1_strings(&unkeyed().keyed_descriptor()).join(" ");
    let mut u = unkeyed_mistyped();
    u.witness = W::Raw(vec!["--witness-md1".into(), honest.clone()]);
    refused(
        &u.run(),
        &want(
            "`--witness-md1`",
            "seat @1: deadbeef on the card, bb5fc9ca in the witness",
            FUNDED,
        ),
    );
    let mut u = unkeyed();
    u.witness = W::Raw(vec!["--witness-md1".into(), honest]);
    code(&u.run(), 0);
}

#[test]
fn uwfp_md1_without_fingerprints_takes_the_records() {
    // The card declares the record's fingerprint: compared all the same.
    let honest = unkeyed().wallet_descriptor(false);
    let mut u = unkeyed_mistyped();
    u.md1_fps = false;
    refused(
        &witnessed(u.clone(), &honest),
        &want(
            "`--witness-descriptor`",
            "seat @1: deadbeef on the card, bb5fc9ca in the witness",
            FUNDED,
        ),
    );
    // A card that declares none has nothing to compare.
    u.extra.push("--no-fingerprints".into());
    u.extra
        .extend(["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"].map(str::to_owned));
    code(&witnessed(u, &honest), 0);
}

#[test]
fn uwfp_seed_proves_the_cards_fingerprint() {
    // Seed A derives seat @0's key and has the card's fingerprint, so the
    // witness's is the wrong one: the right card is minted.
    let d = full()
        .wallet_multipath()
        .replace(&fp_a().to_string(), "deadbeef");
    let u = full();
    let a = seeds_arg(&[&u.owners[0]]);
    let o = witnessed(u.with(&["--seeds", &a]), &d);
    code(&o, 0);
    assert_eq!(card_fp(&o, 0), Some(fp_a()));
    // Without the seed nothing says which is right.
    refused(
        &witnessed(full(), &d),
        &want(
            "`--witness-descriptor`",
            "seat @0: 472e815c on the card, deadbeef in the witness",
            DROP,
        ),
    );
}

#[test]
fn uwfp_nothing_to_compare_mints() {
    let d = full().wallet_multipath();
    let a = fp_a().to_string();
    // `00000000` decides nothing, in the witness or on the card.
    code(&witnessed(full(), &d.replace(&a, "00000000")), 0);
    let mut z = full();
    z.fp_over.insert(0, Some(ZERO));
    code(&witnessed(z, &d), 0);
    // A key written without its origin, and one whose origin is another path
    // (a wallet that knows only the xpub writes the xpub's own fingerprint).
    let origin = format!("[{a}/48'/1'/0'/2']");
    assert!(d.contains(&origin), "{d}");
    code(&witnessed(full(), &d.replace(&origin, "")), 0);
    code(&witnessed(full(), &d.replace(&origin, "[deadbeef]")), 0);
}
