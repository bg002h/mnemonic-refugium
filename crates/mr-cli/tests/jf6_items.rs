//! Journeys round 6 fix log (phase JF6, errata E56): the two Importants of
//! the journeys round 6 fix list (`/mnt/project-files/journeys/FIXLIST-r6.md`),
//! R6-1 and R6-2. Each test is one TRACE row; the function name is the row's
//! name.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use bitcoin::bip32::Xpub;
use m11_common::*;
use m12_common::{MULTI, export_tip};
use m13a_common as c13;
use m13b_common as c13b;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

// ---- R6-1: a plate on a card with no fingerprints and no xpubs -------------

/// The no-fingerprints 2-of-3, its plates without origin fingerprints (as
/// `--privacy-preserving` mints them), seat @1's from another family.
fn nofp_foreign() -> (Fx, Vec<String>) {
    let fx = Fx::new(MULTI).no_fingerprints();
    let stranger = other(1, "jf6-other-family");
    let plates = vec![
        fx.plate_of(0, &fx.owners[0].clone(), false, None),
        fx.plate_of(1, &stranger, false, None),
        fx.plate_of(2, &fx.owners[2].clone(), false, None),
    ];
    (fx, plates)
}

/// Seat @1's "filled by" line, with the foreign plate's seat check (review
/// r1 M4).
fn untied(fx: &Fx) -> String {
    filled(1, "plate 2", &fsc(fx, 1))
}

/// Seat `i`'s seat check in a run whose seat @1 holds the other family's
/// key and every other seat its owner's (journeys r7 R7-2: a seat check
/// covers every seat's key).
fn fsc(fx: &Fx, i: u8) -> String {
    fx.sc_with(i, &[(1, stranger_x(fx, 1))])
}

/// No bare "verify: passed" line (spec PR 50: an untied seat's run ends
/// "verify: passed, but …").
fn no_bare_pass(o: &std::process::Output) {
    assert!(
        !out(o)
            .replace("\r\n", "\n")
            .lines()
            .any(|l| l == "verify: passed"),
        "{}",
        all(o)
    );
}

/// The start of `member`'s and `address`'s refusal of untied seat `i`
/// filled by plate `k` (spec PR 50 §7).
fn untied_start(i: u8, k: usize) -> String {
    format!(
        "seat @{i}: filled by plate {k}, but nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes give for set "
    )
}

#[test]
fn jf6_1_nofp_plate_seat_is_not_confirmed_by_verify() {
    // J4 M3: another family's plate of the same template, at seat @1's
    // path, was "confirmed by plate 4" and `verify: passed`.
    let (fx, p) = nofp_foreign();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &p[0], &p[1], &p[2]],
    ));
    code(&o, 0);
    lacks(&o, "seat @1: confirmed by");
    no_bare_pass(&o);
    has(&o, &untied(&fx));
    has(
        &o,
        "verify: passed, but seats @0, @1, @2 are only filled: nothing on this card ties their keys to this wallet; compare their seat checks with their holders'",
    );
    lacks(&o, "verify: read, but");
}

#[test]
fn jf6_1_fingerprinted_card_still_refuses_another_family_plate() {
    // J4 M3: on a card with fingerprints the same plate is refused.
    let fx = Fx::new(MULTI);
    let stranger = other(1, "jf6-other-family");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--keys",
            &fx.plate(0),
            &fx.plate_of(1, &stranger, true, None),
            &fx.plate(2),
        ],
    ));
    code(&o, 1);
    lacks(&o, "verify: passed");
    lacks(&o, "seat @1: confirmed by");
}

#[test]
fn jf6_1_nofp_seed_agreeing_with_its_plate_stays_confirmed() {
    // A seed that derives its seat's plate checks that plate: the seat stays
    // "confirmed by plate k"; the seats only plates fill do not.
    let fx = Fx::new(MULTI).no_fingerprints();
    let p: Vec<String> = (0..3u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    let s = fx.ms1(1);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--keys",
            &p[0],
            &p[1],
            &p[2],
        ],
    ));
    code(&o, 0);
    has(&o, "seat @1: confirmed by seed 1 (plate 2 agrees)");
    has(&o, &filled(0, "plate 1", &fx.sc(0)));
    no_bare_pass(&o);
    has(&o, "verify: passed, but seats @0, @2 are only filled");
}

/// The interim warning `member` and `address` printed for such a seat
/// (errata E56), which spec PR 50 replaced by a refusal.
const UNTIED_WARN: &str = "warning: seat @1 is filled by plate 2";

/// `--seat-check` values for seats `seats`, with seat checks `scs`.
fn checks(seats: &[u8], scs: &[String]) -> Vec<String> {
    seats
        .iter()
        .zip(scs)
        .flat_map(|(i, x)| ["--seat-check".to_owned(), format!("@{i}={x}")])
        .collect()
}

#[test]
fn jf6_1_nofp_plate_seat_address_warns() {
    // J4 M3: `address` handed out another wallet's address with no word.
    let (fx, p) = nofp_foreign();
    let a = args(
        "address",
        &fx.strings(),
        &[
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
            "--index",
            "0",
            "--keys",
            &p[0],
            &p[1],
            &p[2],
        ],
    );
    // Spec PR 50: refused without the seats' `--seat-check` values, then
    // passing with them, with no warning.
    let o = mr(&a);
    code(&o, 2);
    has(&o, &untied_start(1, 2));
    lacks(&o, UNTIED_WARN);
    let mut a = a;
    a.extend(checks(&[0, 1, 2], &[fsc(&fx, 0), fsc(&fx, 1), fsc(&fx, 2)]));
    let o = mr(&a);
    code(&o, 0);
    lacks(&o, UNTIED_WARN);
}

#[test]
fn jf6_1_nofp_plate_seat_member_warns() {
    let (fx, p) = nofp_foreign();
    let a = args(
        "member",
        &fx.strings(),
        &[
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
            "--keys",
            &p[0],
            &p[1],
            &p[2],
        ],
    );
    let o = mr(&a);
    code(&o, 2);
    has(&o, &untied_start(1, 2));
    lacks(&o, UNTIED_WARN);
    lacks(&o, "seat @1: confirmed by");
    let mut a = a;
    a.extend(checks(&[0, 1, 2], &[fsc(&fx, 0), fsc(&fx, 1), fsc(&fx, 2)]));
    let o = mr(&a);
    code(&o, 0);
    lacks(&o, UNTIED_WARN);
    lacks(&o, "seat @1: confirmed by");
}

#[test]
fn jf6_1_create_nofp_warning_names_plates() {
    // J4 M3: the `--no-fingerprints` consequences named seeds only.
    let c = c13::Cr::new(c13::MULTI).with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]);
    let o = c.run();
    code(&o, 0);
    has(
        &o,
        "; nothing on it ties an mk1 plate to this wallet either: another wallet's plate of the same template, at a seat's path, fills that seat, so `mr` reports a seat a plate fills as filled, never confirmed, and `mr member` and `mr address` refuse it without its `--seat-check`, which the kit notes give",
    );
}

// ---- R6-2: create's bind hint on an out-of-order typed template ------------

/// J2 N1's template, typed out of first-appearance order.
const J2N1: &str = "wsh(or_d(multi(2,@1,@2,@0),or_i(and_v(v:pkh(@4),older(52560)),and_v(v:pkh(@3),after(1300000)))))";

#[test]
fn jf6_2_typed_numbering_keys_get_the_numbering_lead() {
    // J2 N1: every key exported at its typed number's path; following the
    // per-key "bind it `@j=`" swapped the two heirs' branches. Spec fold
    // "Seat advice simplified" (§4, ruled "Simplify first", in place of the
    // numbering lead of E56 R6-2): each line names the key and both paths,
    // and the refusal ends once with the typed-order note and the seat-key
    // pointer, naming no rebind, export or reading.
    let mut c = c13::Cr::new(J2N1).roles(&["alice=creator:A,B,C", "heidi=heir:D", "victor=heir:E"]);
    for j in 0..5u32 {
        c.key_path.insert(j, format!("m/270028'/1'/{j}'"));
    }
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("typed @1 (stored @0): record 2 is at m/270028'/1'/1', not at this seat's path m/270028'/1'/0'; "),
        "{e}"
    );
    assert!(e.contains(&format!("the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")), "{e}");
    assert_eq!(e.matches("out of order").count(), 1, "{e}");
    for gone in [
        "bind it",
        "export the key at",
        "export each key",
        "export it at",
        "re-mint",
        "otherwise",
        "whichever",
        "`mr units` labels",
        "is at the path of its typed number",
    ] {
        assert!(!e.contains(gone), "{gone}: {e}");
    }
}

#[test]
fn jf6_2_bind_hint_elsewhere_is_qualified() {
    // J2 N1: elsewhere the clause said when the rebind is right. Spec fold
    // "Seat advice simplified" (§4, ruled "Simplify first"): `create`'s
    // off-path refusal names no rebind; on a template typed in order it
    // ends with the seat-key pointer alone.
    let mut c = c13::Cr::preset("owner-heir");
    let (r0, r1) = (c.record(0), c.record(1));
    c.record_over.insert(0, r1);
    c.record_over.insert(1, r0);
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains(&format!("seat @1: record 2 is at m/270028'/1'/0', not at this seat's path m/270028'/1'/1'; {POINTER}")),
        "{e}"
    );
    for gone in [
        "bind it",
        "export the key at",
        "export each key",
        "export it at",
        "re-mint",
        "otherwise",
        "whichever",
        "`mr units` labels",
        "is at the path of its typed number",
    ] {
        assert!(!e.contains(gone), "{gone}: {e}");
    }
    assert!(!e.contains("out of order"), "{e}");
}

// ---- Review r1 fold (whole-diff-mr-JF6-importants-r1.md) -------------------

/// The 2-of-3 without fingerprints with seat @0 keyed (as `upgrade
/// --no-fingerprints` mints from a partly keyed md1): seat @0's plate and
/// seat @2's carry the card's printed stub (its `WalletPolicyId`), seat @1's
/// is another family's carrying the template-id stub, which every card of
/// the template shares and a keyed card also accepts (§9 Q40). Neither stub
/// ties an unkeyed seat without a fingerprint (review r2 I1).
fn keyed_nofp_foreign() -> (Fx, Vec<String>, Xpub) {
    let fx = Fx::new(MULTI).no_fingerprints().keyed(&[0]);
    let stranger = other(1, "jf6-other-family");
    let x = stranger
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(1), fx.network)
        .expect("xpub");
    let plates = vec![
        fx.plate_of(0, &fx.owners[0].clone(), false, None),
        fx.plate_of(1, &stranger, false, Some(fx.template_stub())),
        fx.plate_of(2, &fx.owners[2].clone(), false, None),
    ];
    (fx, plates, x)
}

/// The "filled by" line of a partly keyed card's seat @1.
fn keyed_untied(sc: &str) -> String {
    filled(1, "plate 2", sc)
}

#[test]
fn jf6_r1_i1_partly_keyed_nofp_template_stub_plate_not_confirmed_by_verify() {
    // Review r1 I1: on a partly keyed card without fingerprints, another
    // family's plate carrying the template-id stub was "confirmed".
    let (fx, p, x) = keyed_nofp_foreign();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &p[0], &p[1], &p[2]],
    ));
    code(&o, 0);
    lacks(&o, "seat @1: confirmed by");
    no_bare_pass(&o);
    has(&o, &keyed_untied(&fx.sc_with(1, &[(1, x)])));
    // A plate carrying the keyed card's own stub (its `WalletPolicyId`)
    // does not tie an unkeyed seat without a fingerprint either: the policy
    // id hashes only that seat's path (review r2 I1).
    lacks(&o, "seat @2: confirmed by");
    has(&o, &filled(2, "plate 3", &fx.sc_with(2, &[(1, x)])));
    has(
        &o,
        "verify: passed, but seats @1, @2 are only filled: nothing on this card ties their keys to this wallet",
    );
}

#[test]
fn jf6_r1_i1_partly_keyed_nofp_address_warns() {
    let (fx, p, x) = keyed_nofp_foreign();
    let a = args(
        "address",
        &fx.strings(),
        &[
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
            "--index",
            "0",
            "--keys",
            &p[0],
            &p[1],
            &p[2],
        ],
    );
    // Spec PR 50: refused, seat @2's own plate (carrying the card's
    // policy-id stub) too (review r2 I1); passing with the values.
    let o = mr(&a);
    code(&o, 2);
    has(&o, &untied_start(1, 2));
    has(&o, &untied_start(2, 3));
    let mut a = a;
    a.extend(checks(
        &[1, 2],
        &[fx.sc_with(1, &[(1, x)]), fx.sc_with(2, &[(1, x)])],
    ));
    let o = mr(&a);
    code(&o, 0);
    lacks(&o, UNTIED_WARN);
}

#[test]
fn jf6_r1_i1_partly_keyed_nofp_member_warns() {
    let (fx, p, x) = keyed_nofp_foreign();
    let a = args(
        "member",
        &fx.strings(),
        &[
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
            "--keys",
            &p[0],
            &p[1],
            &p[2],
        ],
    );
    let o = mr(&a);
    code(&o, 2);
    has(&o, &untied_start(1, 2));
    lacks(&o, "seat @1: confirmed by");
    let mut a = a;
    a.extend(checks(
        &[1, 2],
        &[fx.sc_with(1, &[(1, x)]), fx.sc_with(2, &[(1, x)])],
    ));
    let o = mr(&a);
    code(&o, 0);
    has(&o, &tied(1, "plate 2"));
    lacks(&o, "seat @1: confirmed by");
}

#[test]
fn jf6_r1_i1_upgrade_minted_partly_keyed_card() {
    // Review r1 I1's repro: `upgrade --no-fingerprints` of a partly keyed
    // md1 mints such a card; another family's plate carrying its template
    // stub at seat @1's path, and seat @2's own record.
    let mut u = c13b::Up::new(c13b::MULTI).with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ]);
    u.keyed = vec![0];
    u.md1_fps = false;
    let o = u.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let minted = c13::minted(&o, Network::Testnet);
    let id = md_codec::identity::compute_wallet_descriptor_template_id(minted.descriptor())
        .expect("template id");
    let b = id.as_bytes();
    let stranger = other(1, "jf6-other-family").seed().expect("seed");
    let path = u.path(1);
    let x = stranger.xpub_at(&path, Network::Testnet).expect("xpub");
    let plate = mk_codec::encode(&mk_codec::KeyCard::new(
        vec![[b[0], b[1], b[2], b[3]]],
        None,
        path,
        x,
    ))
    .expect("mk1")
    .join(" ");
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &plate, &u.record(2)],
    ));
    code(&o, 0);
    lacks(&o, "seat @1: confirmed by");
    no_bare_pass(&o);
    let all = [u.xpub(0), x, u.xpub(2)];
    has(
        &o,
        &filled(1, "plate 1", &sc_at(&card_set_id(&card), 1, &all)),
    );
}

#[test]
fn jf6_r1_m1_zero_fingerprint_seat_is_not_confirmed() {
    // Review r1 M1: a seat declared 00000000 on a fingerprinted card was
    // "confirmed" by a foreign record that also carries 00000000.
    let mut c = c13::Cr::new(c13::MULTI);
    let own = c.record(1);
    let at = own.find('/').expect("origin");
    c.record_over.insert(1, format!("[00000000{}", &own[at..]));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@1".to_owned()]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let stranger = other(1, "jf6-other-family").seed().expect("seed");
    let f = c13::record_of(&stranger, &c.path(1), Network::Testnet);
    let at = f.find('/').expect("origin");
    let foreign = format!("[00000000{}", &f[at..]);
    let o = mr(&args(
        "verify",
        &card,
        &[
            "--network",
            "testnet",
            "--keys",
            &c.record(0),
            &foreign,
            &c.record(2),
        ],
    ));
    code(&o, 0);
    lacks(&o, "seat @1: confirmed by");
    no_bare_pass(&o);
    let x = stranger
        .xpub_at(&c.path(1).parse().expect("path"), Network::Testnet)
        .expect("xpub");
    let all = [record_xpub(&c.record(0)), x, record_xpub(&c.record(2))];
    has(
        &o,
        &filled(1, "record 2", &sc_at(&card_set_id(&card), 1, &all)),
    );
    // Errata E57 (journeys r7 R7-1): the fingerprinted seats' records are
    // only filled too: a fingerprint confirms a seed, never a record.
    has(&o, "verify: passed, but seats @0, @1, @2 are only filled");
    has(&o, "seat @0: filled by record 1, sc:");
}

#[test]
fn jf6_r1_m2_numbering_lead_names_the_swap_reading() {
    // Review r1 M2: in the swap reading (two keys bound to each other's
    // typed numbers) following the lead minted a swapped card. Spec fold
    // "Seat advice simplified": no reading is named; the procedure's
    // exports decide.
    let mut c = c13::Cr::new("wsh(multi(2,@1,@0,@2))");
    c.key_path.insert(0, c.path(1));
    c.key_path.insert(1, c.path(0));
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains(&format!("the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")), "{e}");
    for gone in [
        "bind it",
        "export the key at",
        "export each key",
        "export it at",
        "re-mint",
        "otherwise",
        "whichever",
        "`mr units` labels",
        "is at the path of its typed number",
    ] {
        assert!(!e.contains(gone), "{gone}: {e}");
    }
}

#[test]
fn jf6_r1_m3_nofp_create_gate_accepts_reads() {
    // Review r1 M3: on a card without fingerprints `verify` never "passes"
    // with a plate- or record-filled seat, so the closing gate also takes a
    // run that reads with each such seat's seat check compared.
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ])
        .run();
    code(&o, 0);
    // Spec PR 50 supersedes the interim "(or reads, …)": `verify` passes
    // ("verify: passed, but …") with an untied seat.
    has(
        &o,
        "--keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings",
    );
    has(
        &o,
        "seal each heir's bag only after your own run above passes with that bag's mk1 plates in `--keys`",
    );
    lacks(&o, "(or reads, each seat");
}

#[test]
fn jf6_r1_m4_export_prints_the_seat_check_and_warns() {
    // Review r1 M4: `export` said "compare the plate's seat check" but
    // printed none, and gave no warning.
    let (fx, p) = nofp_foreign();
    let o = export_tip(&fx, &["--keys", &p[0], &p[1], &p[2]]);
    code(&o, 0);
    let line = filled(1, "plate 2", &fsc(&fx, 1));
    assert!(out(&o).contains(&line), "{}", all(&o));
    // Spec PR 50: the line, with no warning and no refusal.
    assert!(!err(&o).contains(UNTIED_WARN), "{}", all(&o));
}

#[test]
fn jf6_r1_n1_verify_record_last_line_says_plate_or_record() {
    // Review r1 N1: a record-filled seat's last line named only a plate.
    let fx = Fx::new(MULTI).no_fingerprints();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--keys",
            &fx.record(0),
            &fx.plate_of(1, &fx.owners[1].clone(), false, None),
            &fx.plate_of(2, &fx.owners[2].clone(), false, None),
        ],
    ));
    code(&o, 0);
    has(
        &o,
        "verify: passed, but seats @0, @1, @2 are only filled: nothing on this card ties their keys to this wallet",
    );
}

#[test]
fn jf6_r1_n2_same_key_hint_survives_the_numbering_lead() {
    // Review r1 N2: typed @0's record replaced by typed @1's: "one key fills
    // one seat" stays (kept, spec §4), and the refusal ends with the
    // seat-key pointer.
    let mut c = c13::Cr::new("wsh(multi(2,@1,@0,@2))");
    c.key_path.insert(0, c.path(1));
    c.key_path.insert(1, c.path(0));
    let r1 = c.record(1);
    c.record_over.insert(0, r1);
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("one key fills one seat; give each seat its own key"),
        "{e}"
    );
    assert!(e.contains(&format!("the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")), "{e}");
    assert!(
        !e.contains("each of these keys is at the path of its typed number"),
        "{e}"
    );
}

#[test]
fn jf6_r1_n3_one_key_lead_is_singular() {
    // Review r1 N3: one off-path key at its typed number's path. Spec fold
    // "Seat advice simplified": no lead; its line, then the typed-order
    // note and the seat-key pointer.
    let mut c = c13::Cr::new("wsh(multi(2,@1,@0,@2))");
    c.key_path.insert(1, c.path(0));
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(e.contains("typed @1 (stored @0): record "), "{e}");
    assert!(e.contains(&format!("; the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")), "{e}");
    for gone in [
        "bind it",
        "export the key at",
        "export each key",
        "export it at",
        "re-mint",
        "otherwise",
        "whichever",
        "`mr units` labels",
        "is at the path of its typed number",
    ] {
        assert!(!e.contains(gone), "{gone}: {e}");
    }
}

// ---- Review r2 fold (errata E56) -------------------------------------------

/// Review r2 I1's pair: A is the partly keyed 2-of-3 without fingerprints
/// (seat @0 keyed), B the same with other seeds at seats @1 and @2. The
/// policy id hashes only an unkeyed, fingerprint-less seat's path, so A and
/// B print one stub; the plates are A's @0, B's own @1 (B's stub) and A's
/// @2, with B's @1 xpub.
fn policy_stub_pair() -> (Fx, Vec<String>, Xpub) {
    let a = Fx::new(MULTI).no_fingerprints().keyed(&[0]);
    let mut b = a.clone();
    b.owners[1] = other(1, "r2-wallet-b");
    b.owners[2] = other(2, "r2-wallet-b");
    assert_eq!(a.stub(), b.stub(), "A and B share the policy-id stub");
    assert_ne!(a.stub(), a.template_stub());
    let plates = vec![
        a.plate_of(0, &a.owners[0].clone(), false, None),
        b.plate_of(1, &b.owners[1].clone(), false, None),
        a.plate_of(2, &a.owners[2].clone(), false, None),
    ];
    let x = b.xpub(1);
    (a, plates, x)
}

#[test]
fn jf6_r2_i1_policy_stub_plate_of_another_wallet_is_untied() {
    // Review r2 I1: B's own @1 plate on A was "confirmed by plate 2",
    // `verify: passed`, and `address` gave B's address with no warning.
    let (a, p, x) = policy_stub_pair();
    let keys = ["--keys", &p[0], &p[1], &p[2]];
    let mut v = vec!["--network", "testnet"];
    v.extend(keys);
    let o = mr(&args("verify", &a.strings(), &v));
    code(&o, 0);
    lacks(&o, "seat @1: confirmed by");
    no_bare_pass(&o);
    has(&o, &keyed_untied(&a.sc_with(1, &[(1, x)])));
    let tip = [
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
    let mut ad = tip.to_vec();
    ad.extend(["--index", "0"]);
    ad.extend(keys);
    // Spec PR 50: refused without the values, passing with them.
    let o = mr(&args("address", &a.strings(), &ad));
    code(&o, 2);
    has(&o, &untied_start(1, 2));
    let vals = checks(&[1, 2], &[a.sc_with(1, &[(1, x)]), a.sc_with(2, &[(1, x)])]);
    let vals: Vec<&str> = vals.iter().map(String::as_str).collect();
    ad.extend(vals.iter().copied());
    let o = mr(&args("address", &a.strings(), &ad));
    code(&o, 0);
    let mut me = tip.to_vec();
    me.extend(keys);
    let o = mr(&args("member", &a.strings(), &me));
    code(&o, 2);
    has(&o, &untied_start(1, 2));
    me.extend(vals.iter().copied());
    let o = mr(&args("member", &a.strings(), &me));
    code(&o, 0);
    has(&o, &tied(1, "plate 2"));
    lacks(&o, "seat @1: confirmed by");
}

#[test]
fn jf6_r2_m1_upgrade_seat_without_fingerprint_gate_accepts_reads() {
    // Review r2 M1: `upgrade` kept an md1's missing per-seat fingerprint,
    // so the minted card's `verify` read for that seat; its closing gate
    // said only "passes". Re-pinned by JF8 Part E (spec PR 67 (10), ruled
    // "Refuse mixed md1"): such an md1 is refused before any line, so no
    // card has a seat that reads; a full-TLV md1's gate says "passes".
    let mut u = c13b::Up::new(c13b::MULTI).with(&["--accept-tip"]);
    u.fp_over.insert(1, None);
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "the md1's Fingerprints TLV declares no fingerprint for seat @1: ",
    );
    assert!(out(&o).trim().is_empty(), "{}", out(&o));
    let o = c13b::Up::new(c13b::MULTI).with(&["--accept-tip"]).run();
    code(&o, 0);
    has(
        &o,
        "--keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings",
    );
    lacks(&o, "(or reads, each seat");
}

#[test]
fn jf6_r2_m2_numbering_lead_names_each_keys_rebind() {
    // Review r2 M2: each key named its `@j=`. Spec fold "Seat advice
    // simplified": no key names a rebind.
    let mut c = c13::Cr::new("wsh(multi(2,@1,@0,@2))");
    c.key_path.insert(0, c.path(1));
    c.key_path.insert(1, c.path(0));
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(!e.contains("otherwise bind it `@1=`"), "{e}");
    assert!(!e.contains("otherwise bind it `@0=`"), "{e}");
    assert!(
        e.ends_with(&format!("{POINTER}\n")) || e.contains(&format!("{POINTER}\n")),
        "{e}"
    );
}

#[test]
fn jf6_r2_n1_one_key_lead_drops_the_rebind() {
    // Review r2 N1: with one off-path key the seat whose path it is at has
    // its own key on its path. Spec fold "Seat advice simplified": no rebind
    // and no lead in any case.
    let mut c = c13::Cr::new("wsh(multi(2,@1,@0,@2))");
    c.key_path.insert(1, c.path(0));
    let o = c.run();
    code(&o, 2);
    let e = err(&o);
    assert!(!e.contains("otherwise bind"), "{e}");
    assert!(
        !e.contains("this key is at the path of its typed number"),
        "{e}"
    );
    assert!(e.contains(&format!("the template is typed out of order, so typed and stored numbers differ (`mr units` prints both); {POINTER}")), "{e}");
}

// ---- Spec PR 50 build (round 6 spec items; errata E56) ---------------------
//
// Spec PR 50's status entry "Journeys round 6 spec items", its Build impact
// (1) to (15). Each test is one TRACE row of the table "Spec PR 50 build".

/// Seat `i`'s key in another family (`nofp_foreign`'s seat @1 plate).
fn stranger_x(fx: &Fx, i: u8) -> Xpub {
    other(i, "jf6-other-family")
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(i), fx.network)
        .expect("xpub")
}

/// A fixture card's set id.
fn set_id(fx: &Fx) -> String {
    fx.card().set_id().to_hex()
}

/// Spec §5c L10089: an untied seat's report line.
/// Re-pinned for journeys r8 R8-2 (errata E58 Part C): the line now names the
/// kit notes or bag sheet value and the set id; this helper gives its text up
/// to the id, which `jf8_pr64_2_untied_report_line_names_the_value` pins whole.
fn filled(i: u8, by: &str, sc: &str) -> String {
    format!(
        "seat @{i}: filled by {by}, {sc} (nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes or bag sheet give for set "
    )
}

/// Spec §5c L10096: a seat a `--seat-check` ties.
fn tied(i: u8, by: &str) -> String {
    format!("seat @{i}: filled by {by}, tied by `--seat-check`")
}

/// Spec §5c L10277: the untied refusal of `member` and `address`.
fn untied_refusal(i: u8, k: usize, id: &str, sc: &str) -> String {
    format!(
        "seat @{i}: filled by plate {k}, but nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes give for set {id}, seat @{i} (for an extra plate, the value on its label); if seat @{i} is your own seed's, give the seed with `--seeds`, which ties it; otherwise, if the kit notes give no seat check for seat @{i} nor for any other seat of set {id}, they predate seat checks: re-print them from the kit's re-mint note (`create` or `upgrade` again, which gives the same card); if they give none for this seat only, compare this plate's seat check, {sc}, with the seat holder's, and give the holder's (for a sealed or executor-mode heir's seat, which prints none: give the record form of the xpub on the heir's seat-key line, brought from the heir's kit, as HEIR_RECORD, with KIT_SEEDS and KIT_PLATES this kit's seeds and plates, to `mr verify MR1_CARD --network testnet --seeds - --keys KIT_PLATES \"HEIR_RECORD\"` (at its seeds prompt, KIT_SEEDS) and read the seat check it prints, or re-mint the kit notes; a line with no fingerprint, on a card made with `--no-fingerprints`, gives the record `[00000000/PATH]XPUB`, 00000000 standing for the missing fingerprint)"
    )
}

/// The heir clause both fallbacks of `verify`'s closing line end with (spec
/// §7 `verify` L15660).
const HEIR_FALLBACK: &str = "for a sealed or executor-mode heir's seat, the seat check printed by `mr verify MR1_CARD --network testnet --seeds - --keys KIT_PLATES \"HEIR_RECORD\"` (at its seeds prompt, KIT_SEEDS; HEIR_RECORD the record form of the xpub on the heir's seat-key line, brought from the heir's kit, and KIT_SEEDS and KIT_PLATES this kit's seeds and plates), or re-minted kit notes; a line with no fingerprint, on a card made with `--no-fingerprints`, gives the record `[00000000/PATH]XPUB`, 00000000 standing for the missing fingerprint)";

/// Spec §7 `verify` L15655: one untied seat.
fn closing_one(i: u8) -> String {
    format!(
        "verify: passed, but seat @{i} is only filled: nothing on this card ties its key to this wallet; compare its seat check with its holder's, and give your kit notes' `--seat-check` value for it, or, for an extra plate, the value on its label (if they give none, the value `mr verify` with that seat's seed prints on its seed line, or on its device record's line (where this card declares no master fingerprint for that seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); {HEIR_FALLBACK}"
    )
}

/// Spec §7 `verify` L15662: several.
fn closing_many(seats: &str) -> String {
    format!(
        "verify: passed, but seats {seats} are only filled: nothing on this card ties their keys to this wallet; compare their seat checks with their holders', and give your kit notes' `--seat-check` values for them, or, for extra plates, the values on their labels (if they give none, the values `mr verify` with those seats' seeds prints on their seed lines, or on their device records' lines (where this card declares no master fingerprint for a seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); {HEIR_FALLBACK}"
    )
}

/// Spec §7 `verify` L15570: the keep-apart note.
const KEEP_APART: &str = "your seats' seat checks are printed for comparison where a kit asks for them; never keep them beside your seed: with the seed they test the passphrase";

/// Spec §7 `member` L16263: a run given seeds.
const SEEDS_NOTE: &str = "this output carries your seeds' keys: never keep it beside your seeds, since with them it tests the passphrase";

/// Spec §7 L13327: the parser form's head.
const SC_INVALID: &str = "invalid value for '--seat-check <[SET_ID:]@I=sc:HEX>' at position";

/// Spec §7 L13328: the reason of a malformed value.
const SC_FORM: &str = "it takes the card's set id and a colon (optional on a run of one card), then @<i>=sc: and the seat check's 32 hex digits, as your kit notes give them";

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

/// `mr <verb> <fx's card> <HAND> [--index 0] <rest>` (`address` gets the
/// index).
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

/// `@i=sc:…`, the value of seat `i` with seat check `sc`.
fn value(i: u8, sc: &str) -> String {
    format!("@{i}={sc}")
}

/// A seat check no seat of any fixture has: a value that differs in its key
/// half and equals no other seat's, so that the refusal is the plain key-half
/// one (journeys r8 R8-4: a value equal to another seat's reads "is seat
/// @j's seat check", pinned by `jf8_pr64_3_*`).
fn nobody_sc() -> String {
    "sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef".to_owned()
}

/// The 1-based command-line position of `v` in `a` (argv[0] the program).
fn position(a: &[String], v: &str) -> usize {
    a.iter().position(|x| x == v).expect("value") + 1
}

/// The `--seat-check` flags of `nofp_foreign`'s plates: each seat's key.
fn foreign_values(fx: &Fx) -> Vec<String> {
    vec![
        value(0, &fsc(fx, 0)),
        value(1, &fsc(fx, 1)),
        value(2, &fsc(fx, 2)),
    ]
}

/// `--seat-check v` for each value.
fn sc_flags(values: &[String]) -> Vec<&str> {
    values
        .iter()
        .flat_map(|v| ["--seat-check", v.as_str()])
        .collect()
}

#[test]
fn jf6_s50_1_verify_foreign_plate_is_filled_and_passes_but() {
    // Spec §5c L10089, §7 `verify` L15655: a foreign plate of the same
    // template on a keyless card without fingerprints is "filled", with its
    // seat check, and `verify` ends "passed, but", exit 0.
    let (fx, p) = nofp_foreign();
    let o = mr(&verify(&fx, &["--keys", &p[0], &p[1], &p[2]]));
    code(&o, 0);
    has(&o, &filled(1, "plate 2", &fsc(&fx, 1)));
    has(&o, &filled(0, "plate 1", &fsc(&fx, 0)));
    lacks(&o, "confirmed by plate");
    lacks(&o, "verify: read");
    has(&o, &closing_many("@0, @1, @2"));
    // No seed and no record given: no keep-apart note.
    lacks(&o, KEEP_APART);
}

#[test]
fn jf6_s50_1_verify_one_untied_seat_closing_singular() {
    // Spec §7 `verify` L15655: seeds agreeing with seats @0, @2's plates
    // leave seat @1 alone untied.
    let (fx, p) = nofp_foreign();
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[2]]);
    let o = mr(&verify(
        &fx,
        &["--seeds", &s, "--keys", &p[0], &p[1], &p[2]],
    ));
    code(&o, 0);
    let text = out(&o);
    assert!(text.trim_end().ends_with(&closing_one(1)), "{}", all(&o));
    has(&o, "seat @0: confirmed by seed 1 (plate 1 agrees)");
}

#[test]
fn jf6_s50_1_address_refuses_untied_seat() {
    // Spec §5c L10276: `address` refuses an untied seat, naming the flag,
    // the plate's seat check only as "this plate's seat check", never in
    // the flag's form.
    let (fx, p) = nofp_foreign();
    let id = set_id(&fx);
    let o = mr(&hand("address", &fx, &["--keys", &p[0], &p[1], &p[2]]));
    code(&o, 2);
    has(&o, &untied_refusal(1, 2, &id, &fsc(&fx, 1)));
    has(&o, &untied_refusal(0, 1, &id, &fsc(&fx, 0)));
    lacks(&o, "address (receive");
    lacks(&o, &format!("{id}:@1="));
    lacks(&o, "--seat-check @");
    // No seed given: no seed line, no keep-apart note.
    lacks(&o, "filled by seed");
    lacks(&o, KEEP_APART);
}

#[test]
fn jf6_s50_1_address_passes_with_the_values() {
    // Spec §7 L13311: a value equal to the seat's seat check ties it.
    let (fx, p) = nofp_foreign();
    let v = foreign_values(&fx);
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    let o = mr(&hand("address", &fx, &rest));
    code(&o, 0);
    crate::m11_common::has_address(&o, "receive", 0, "");
    lacks(&o, "but nothing on this card ties");
}

#[test]
fn jf6_s50_1_address_differing_value_refused_by_position() {
    // Spec §5c L10291: a differing value is refused, by its position,
    // never quoted.
    let (fx, p) = nofp_foreign();
    let mut v = foreign_values(&fx);
    // The seat holder's own key, not the foreign plate's.
    v[1] = value(1, &fx.sc(1));
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    let o = mr(&hand("address", &fx, &rest));
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @1: plate 2 has {}, not `--seat-check` value 2: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (and the plate against its label)",
            fsc(&fx, 1)
        ),
    );
    lacks(&o, &fx.sc(1));
    lacks(&o, "or leave the value out");
}

#[test]
fn jf6_s50_1_member_refuses_then_passes() {
    // Spec §7 `member` L16049: refused without the values, then passing.
    let (fx, p) = nofp_foreign();
    let id = set_id(&fx);
    let o = mr(&hand("member", &fx, &["--keys", &p[0], &p[1], &p[2]]));
    code(&o, 2);
    has(&o, &untied_refusal(1, 2, &id, &fsc(&fx, 1)));
    lacks(&o, "receive: ");
    // A refusal prints no Coldcard line (spec PR 50 (9)).
    let v = foreign_values(&fx);
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    let o = mr(&hand("member", &fx, &rest));
    code(&o, 0);
    has(&o, "receive: ");
    has(&o, &tied(1, "plate 2"));
    lacks(&o, "filled by plate 2, sc:");
}

#[test]
fn jf6_s50_1_accept_unconfirmed_seeds_does_not_lift_the_refusal() {
    // Spec §5c L10276: `--accept-unconfirmed-seeds` stays the seeds'
    // consent alone.
    let (fx, p) = nofp_foreign();
    let o = mr(&hand(
        "member",
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--accept-unconfirmed-seeds"],
    ));
    code(&o, 2);
    has(&o, "filled by plate 2, but nothing on this card ties");
}

#[test]
fn jf6_s50_1_export_prints_the_line_without_refusing() {
    // Spec §5c L10098: `export` prints the filled line, refusing nothing.
    let (fx, p) = nofp_foreign();
    let o = export_tip(&fx, &["--keys", &p[0], &p[1], &p[2]]);
    code(&o, 0);
    assert!(
        out(&o).contains(&filled(1, "plate 2", &fsc(&fx, 1))),
        "{}",
        all(&o)
    );
    // The interim warning is gone (spec PR 50 (1)).
    lacks(&o, "warning: seat @1 is filled by plate 2");
}

#[test]
fn jf6_s50_1_verify_foreign_record_line_and_note() {
    // Spec §7 `verify` L15534, L15569: a record's line "record k → seat
    // @i, sc:…", and with no seed the keep-apart note follows it.
    let fx = Fx::new(MULTI).no_fingerprints();
    let stranger = other(1, "jf6-other-family").seed().expect("seed");
    let x = stranger_x(&fx, 1);
    let rec = format!(
        "[{}/{}]{x}",
        stranger.master_fingerprint(),
        fx.path(1).to_string().trim_start_matches("m/")
    );
    let p0 = fx.plate_of(0, &fx.owners[0].clone(), false, None);
    let p2 = fx.plate_of(2, &fx.owners[2].clone(), false, None);
    let o = mr(&verify(&fx, &["--keys", &p0, &rec, &p2]));
    code(&o, 0);
    let x1 = fx.sc_with(1, &[(1, x)]);
    has(&o, &format!("record 2 → seat @1, {x1}"));
    has(&o, &filled(1, "record 2", &x1));
    assert!(err(&o).contains(KEEP_APART), "{}", all(&o));
    has(&o, &closing_many("@0, @1, @2"));
}

#[test]
fn jf6_s50_1_policy_stub_plate_at_unkeyed_seat_is_filled() {
    // Spec §2, §5c L10085: a plate carrying the `WalletPolicyId` stub at an
    // unkeyed seat of a partly keyed card without fingerprints.
    let (a, p, x) = policy_stub_pair();
    let o = mr(&verify(&a, &["--keys", &p[0], &p[1], &p[2]]));
    code(&o, 0);
    has(&o, &filled(1, "plate 2", &a.sc_with(1, &[(1, x)])));
    has(&o, &filled(2, "plate 3", &a.sc_with(2, &[(1, x)])));
    has(&o, &closing_many("@1, @2"));
}

#[test]
fn jf6_s50_1_zero_fingerprint_seat_is_filled() {
    // Spec §5c L10083: a seat declaring `00000000` on a fingerprinted card.
    let mut c = c13::Cr::new(c13::MULTI);
    let own = c.record(1);
    let at = own.find('/').expect("origin");
    c.record_over.insert(1, format!("[00000000{}", &own[at..]));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@1".to_owned()]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let stranger = other(1, "jf6-other-family").seed().expect("seed");
    let f = c13::record_of(&stranger, &c.path(1), Network::Testnet);
    let at = f.find('/').expect("origin");
    let foreign = format!("[00000000{}", &f[at..]);
    let x: Xpub = f[f.find(']').expect("xpub") + 1..].parse().expect("xpub");
    let o = mr(&args(
        "verify",
        &card,
        &[
            "--network",
            "testnet",
            "--keys",
            &c.record(0),
            &foreign,
            &c.record(2),
        ],
    ));
    code(&o, 0);
    let all = [record_xpub(&c.record(0)), x, record_xpub(&c.record(2))];
    has(
        &o,
        &filled(1, "record 2", &sc_at(&card_set_id(&card), 1, &all)),
    );
    // Errata E57: the fingerprinted seats' records are only filled too.
    has(&o, &closing_many("@0, @1, @2"));
}

#[test]
fn jf6_s50_1_seat_check_malformed_is_usage_error() {
    // Spec §7 L13323: the parser's usage error, exit 2, the value never
    // echoed.
    let (fx, p) = nofp_foreign();
    let a = verify(
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--seat-check", "@1=sc:12zz"],
    );
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        &format!(
            "{SC_INVALID} {} (not echoed): {SC_FORM}",
            position(&a, "@1=sc:12zz")
        ),
    );
    lacks(&o, "12zz");
}

#[test]
fn jf6_s50_1_seat_check_repeat_is_usage_error() {
    // Spec §7 L13324: a second value for one seat of one card, by no id
    // twice, or by the full set id and its prefix: exit 2.
    let (fx, p) = nofp_foreign();
    let id = set_id(&fx);
    let right = value(1, &fsc(&fx, 1));
    let wrong = value(1, &fx.sc(1));
    let a = verify(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--seat-check",
            &right,
            "--seat-check",
            &wrong,
        ],
    );
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        &format!(
            "{SC_INVALID} {} (not echoed): a second value for one seat",
            position(&a, &wrong)
        ),
    );
    let full = format!("{id}:{right}");
    let prefix = format!("{}:{wrong}", &id[..8].to_ascii_uppercase());
    let a = verify(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--seat-check",
            &full,
            "--seat-check",
            &prefix,
        ],
    );
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        &format!(
            "{SC_INVALID} {} (not echoed): a second value for one seat",
            position(&a, &prefix)
        ),
    );
}

#[test]
fn jf6_s50_1_seat_check_no_id_beside_id_is_usage_error() {
    // Spec §7 L13333: a value with no set id beside one with the card's,
    // found once the card is read: exit 2.
    let (fx, p) = nofp_foreign();
    let id = set_id(&fx);
    let bare = value(1, &fsc(&fx, 1));
    let named = format!("{id}:{}", value(1, &fx.sc(1)));
    let a = verify(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--seat-check",
            &bare,
            "--seat-check",
            &named,
        ],
    );
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        &format!(
            "{SC_INVALID} {} (not echoed): a second value for one seat",
            position(&a, &named)
        ),
    );
}

#[test]
fn jf6_s50_1_seat_check_seat_the_card_lacks() {
    // Spec §7 L13336: exit 1 once the card is read.
    let (fx, p) = nofp_foreign();
    let v = value(5, &fx.sc(1));
    let o = mr(&verify(
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--seat-check", &v],
    ));
    code(&o, 2);
    has(&o, "`--seat-check` value 1: the card has no seat @5");
}

#[test]
fn jf6_s50_1_seat_check_nothing_fills_warns() {
    // Spec §7 L13317: a value for a seat nothing fills checks nothing.
    let (fx, p) = nofp_foreign();
    let v = value(2, &fx.sc(2));
    let o = export_tip(&fx, &["--keys", &p[0], &p[1], "--seat-check", &v]);
    has(
        &o,
        "warning: seat @2: nothing fills it, so `--seat-check` value 1 checks nothing",
    );
}

#[test]
fn jf6_s50_1_untied_refusal_prints_seed_lines_and_note() {
    // Spec §5c L10302: the refusal prints the seat check of each seat a
    // given seed fills, then the keep-apart note.
    let (fx, p) = nofp_foreign();
    let id = set_id(&fx);
    let s = fx.ms1(0);
    let rec = fx.record(0);
    let o = mr(&hand(
        "member",
        &fx,
        &["--seeds", &s, "--keys", &rec, &p[1], &p[2]],
    ));
    code(&o, 2);
    has(&o, &untied_refusal(1, 2, &id, &fsc(&fx, 1)));
    has(&o, &untied_refusal(2, 3, &id, &fsc(&fx, 2)));
    has(&o, &format!("seat @0: filled by seed 1, {}", fsc(&fx, 0)));
    has(&o, KEEP_APART);
    has(
        &o,
        "Copying these values back into this command confirms nothing",
    );
}

#[test]
fn jf6_s50_1_verify_bare_passed_with_matching_values() {
    // Spec §7 `verify` L15672: the kit notes' values tie every seat.
    let (fx, p) = nofp_foreign();
    let v = foreign_values(&fx);
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    let o = mr(&verify(&fx, &rest));
    code(&o, 0);
    assert!(
        out(&o).trim_end().ends_with("\nverify: passed"),
        "{}",
        all(&o)
    );
    has(&o, &tied(1, "plate 2"));
    lacks(&o, "only filled");
}

#[test]
fn jf6_s50_1_differing_value_at_a_seed_seat() {
    // Spec §5c L10295: "seed <n> has …".
    let (fx, p) = nofp_foreign();
    let s = fx.ms1(0);
    let rec = fx.record(0);
    let mut v = foreign_values(&fx);
    v[0] = value(0, &nobody_sc());
    let mut rest = vec!["--seeds", &s, "--keys", &rec, &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    let o = mr(&hand("member", &fx, &rest));
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @0: seed 1 has {}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (and the seed's passphrase)",
            fsc(&fx, 0)
        ),
    );
}

#[test]
fn jf6_s50_1_differing_value_at_a_record_in_verify() {
    // Spec §5c L10295: "record <k> has …".
    let fx = Fx::new(MULTI).no_fingerprints();
    let rec = fx.record(0);
    let p1 = fx.plate_of(1, &fx.owners[1].clone(), false, None);
    let p2 = fx.plate_of(2, &fx.owners[2].clone(), false, None);
    let v = value(0, &nobody_sc());
    let o = mr(&verify(
        &fx,
        &["--keys", &rec, &p1, &p2, "--seat-check", &v],
    ));
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @0: record 1 has {}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (and the record against its device)",
            fx.sc(0)
        ),
    );
}

#[test]
fn jf6_s50_1_differing_value_at_a_keyed_seat() {
    // Spec §5c L10297: "the card's xpub has …".
    let fx = Fx::new(MULTI).keyed(&[0]);
    let v = value(0, &nobody_sc());
    let o = mr(&verify(
        &fx,
        &[
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            &fx.plate(2),
            "--seat-check",
            &v,
        ],
    ));
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @0: the card's xpub has {}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (the card keys this seat: the value is wrong)",
            fx.sc(0)
        ),
    );
}

#[test]
fn jf6_s50_1_matching_value_at_unconfirmed_seed_seat_q31_stands() {
    // Spec §7 L13315 said a matching value at a seed's seat does not
    // confirm the seed. Superseded by journeys r8 R8-5 (spec PR 64 (4), errata
    // E58 Part C): a value that matches in both halves covers every seat's
    // key, so it confirms each seat a given seed fills that nothing else
    // confirms, reported "confirmed by `--seat-check` value <p>"; a plate's
    // seat still needs its own value, and with no value the seed stays
    // unconfirmed (Q31 stands: `jf8_pr64_4_no_value_still_refused`).
    let (fx, p) = nofp_foreign();
    let s = fx.ms1(0);
    let v = foreign_values(&fx);
    let mut rest = vec!["--seeds", &s, "--keys", &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    let o = mr(&hand("member", &fx, &rest));
    code(&o, 0);
    has(&o, "seat @0: confirmed by `--seat-check` value 1");
    lacks(&o, "is unconfirmed");
}

#[test]
fn jf6_s50_1_verify_seed_lines_end_with_the_seat_check() {
    // Spec §7 `verify` L15551: a card with fingerprints, one without, and a
    // seat declaring `00000000`; the note on stderr.
    let fx = Fx::new(MULTI);
    let s = fx.ms1(0);
    let o = mr(&verify(
        &fx,
        &["--seeds", &s, "--keys", &fx.plate(1), &fx.plate(2)],
    ));
    code(&o, 0);
    has(&o, &format!("seed 1 → seat @0, {}", fx.sc(0)));
    assert!(err(&o).contains(KEEP_APART), "{}", all(&o));
    assert!(!out(&o).contains(KEEP_APART), "{}", all(&o));
    // Without fingerprints: the seed agrees with its seat's plate.
    let fx = Fx::new(MULTI).no_fingerprints();
    let p: Vec<String> = (0..3u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    let s = fx.ms1(1);
    let o = mr(&verify(
        &fx,
        &["--seeds", &s, "--keys", &p[0], &p[1], &p[2]],
    ));
    code(&o, 0);
    has(
        &o,
        &format!("seed 1 → seat @1 (agrees with plate 2), {}", fx.sc(1)),
    );
    // A seat declaring `00000000`.
    let mut c = c13::Cr::new(c13::MULTI);
    let own = c.record(1);
    let at = own.find('/').expect("origin");
    let zero = format!("[00000000{}", &own[at..]);
    c.record_over.insert(1, zero.clone());
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@1".to_owned()]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let s = ms1_of(&c.owners[1]);
    let x: Xpub = own[own.find(']').expect("xpub") + 1..]
        .parse()
        .expect("xpub");
    let o = mr(&args(
        "verify",
        &card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--keys",
            &c.record(0),
            &zero,
            &c.record(2),
        ],
    ));
    has(
        &o,
        &format!(
            "seed 1 → seat @1 (agrees with record 2), {}",
            sc_at(
                &card_set_id(&card),
                1,
                &[record_xpub(&c.record(0)), x, record_xpub(&c.record(2))]
            )
        ),
    );
}

#[test]
fn jf6_s50_1_verify_seed_line_before_a_failure() {
    // Spec §7 `verify` L15553: the seed lines are printed before a failure
    // after seating ("not confirmed").
    let fx = Fx::new(MULTI).no_fingerprints();
    let p1 = fx.plate_of(1, &fx.owners[1].clone(), false, None);
    let p2 = fx.plate_of(2, &fx.owners[2].clone(), false, None);
    let s = fx.ms1(0);
    let o = mr(&verify(&fx, &["--seeds", &s, "--keys", &p1, &p2]));
    code(&o, 2);
    has(&o, "seat @0 is not confirmed");
    has(&o, &format!("seed 1 → seat @0, {}", fx.sc(0)));
}

#[test]
fn jf6_s50_1_verify_no_seed_line_for_a_refused_seed() {
    // Spec §7 `verify` L15554: a seed refused at its seat gets no line.
    let fx = Fx::new(MULTI).no_fingerprints();
    let p: Vec<String> = (0..3u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    let s = ms1_of(&other(0, "jf6-wrong-a"));
    let o = mr(&verify(
        &fx,
        &["--seeds", &s, "--keys", &p[0], &p[1], &p[2]],
    ));
    code(&o, 1);
    lacks(&o, "seed 1 → seat");
    lacks(&o, KEEP_APART);
}

#[test]
fn jf6_s50_1_member_with_seeds_prints_the_seeds_note() {
    // Spec §7 `member` L16262: every `--as` form and `--for-spend`, on
    // stderr; none without seeds.
    let fx = Fx::new(MULTI);
    let s = seeds_arg(&[&fx.owners[0], &fx.owners[1], &fx.owners[2]]);
    for form in [
        vec!["--as", "policy"],
        vec!["--as", "descriptor"],
        vec!["--for-spend"],
    ] {
        let mut rest = vec!["--seeds", s.as_str()];
        rest.extend(form.iter().copied());
        let o = mr(&hand("member", &fx, &rest));
        code(&o, 0);
        assert!(err(&o).contains(SEEDS_NOTE), "{form:?}: {}", all(&o));
        assert!(!out(&o).contains(SEEDS_NOTE), "{form:?}: {}", all(&o));
    }
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    // Errata E57: plates alone take their kit-note values.
    let (v0, v1, v2) = (fx.seat_check(0), fx.seat_check(1), fx.seat_check(2));
    let o = mr(&hand(
        "member",
        &fx,
        &[
            "--keys",
            &p0,
            &p1,
            &p2,
            "--as",
            "policy",
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
            "--seat-check",
            &v2,
        ],
    ));
    code(&o, 0);
    lacks(&o, SEEDS_NOTE);
}

#[test]
fn jf6_s50_1_seat_check_by_prefix_any_case() {
    // Spec §7 L13299: an 8-hex prefix, either case, groups or none.
    let (fx, p) = nofp_foreign();
    let id = set_id(&fx);
    let x1 = fsc(&fx, 1);
    let bare = x1
        .trim_start_matches("sc:")
        .replace('-', "")
        .to_ascii_uppercase();
    let v1 = format!("{}:@1=sc:{bare}", id[..8].to_ascii_uppercase());
    let v0 = value(0, &fsc(&fx, 0));
    let v2 = format!("{id}:{}", value(2, &fsc(&fx, 2)));
    let o = mr(&verify(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
            "--seat-check",
            &v2,
        ],
    ));
    code(&o, 0);
    assert!(
        out(&o).trim_end().ends_with("\nverify: passed"),
        "{}",
        all(&o)
    );
}

/// A second keyless card without fingerprints, of the owner-heir template,
/// and its plates without origin fingerprints.
fn second_card() -> (Fx, Vec<String>) {
    let fx = Fx::new(m12_common::OH).no_fingerprints();
    let p = (0..2u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    (fx, p)
}

#[test]
fn jf6_s50_1_export_two_cards_values_by_set_id() {
    // Spec §7 L13308: a value without a set id on a run of several cards
    // is a usage error; one naming no given card checks nothing; each
    // card's values by its set id.
    let (a, pa) = nofp_foreign();
    let (b, pb) = second_card();
    let b_card = b.strings().join(" ");
    let run = |extra: &[&str]| {
        let mut rest = vec!["--card", b_card.as_str(), "--keys"];
        rest.extend(pa.iter().map(String::as_str));
        rest.extend(pb.iter().map(String::as_str));
        rest.extend_from_slice(extra);
        let mut r: Vec<String> = tip_args();
        r.extend(rest.iter().map(|s| (*s).to_owned()));
        let mut v = args("export", &a.strings(), &["--network", "testnet"]);
        v.extend(r);
        v
    };
    let bare = value(1, &fsc(&a, 1));
    let v = run(&["--seat-check", &bare]);
    let o = mr(&v);
    code(&o, 2);
    has(
        &o,
        &format!(
            "{SC_INVALID} {} (not echoed): give each value its card's set id, since this run has several cards",
            position(&v, &bare)
        ),
    );
    let none = format!("0123456789abcdef:{bare}");
    let o = mr(&run(&["--seat-check", &none]));
    has(
        &o,
        "warning: `--seat-check` value 1 names no card given here, so it checks nothing",
    );
    let va = format!("{}:{bare}", set_id(&a));
    let vb = format!("{}:{}", set_id(&b), value(0, &b.sc(0)));
    let o = mr(&run(&["--seat-check", &va, "--seat-check", &vb]));
    code(&o, 0);
    has(&o, &tied(1, "plate 2"));
    has(&o, &tied(0, "plate 4"));
}

#[test]
fn jf6_s50_1_export_and_for_spend_take_the_value() {
    // Spec §7 L13339: `export` and `member --for-spend` take a matching
    // value and refuse a differing one, adding "or leave the value out".
    let (fx, p) = nofp_foreign();
    let right = value(1, &fsc(&fx, 1));
    let wrong = value(1, &fx.sc(1));
    let tail = "; or leave the value out: this verb runs without it";
    let o = export_tip(
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--seat-check", &right],
    );
    code(&o, 0);
    has(&o, &tied(1, "plate 2"));
    let o = export_tip(
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--seat-check", &wrong],
    );
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @1: plate 2 has {}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (and the plate against its label){tail}",
            fsc(&fx, 1)
        ),
    );
    // `member --for-spend`: the line without refusing, then a value.
    let o = mr(&hand(
        "member",
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--for-spend"],
    ));
    code(&o, 0);
    has(&o, &filled(1, "plate 2", &fsc(&fx, 1)));
    let o = mr(&hand(
        "member",
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--for-spend",
            "--seat-check",
            &right,
        ],
    ));
    code(&o, 0);
    has(&o, &tied(1, "plate 2"));
    let o = mr(&hand(
        "member",
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--for-spend",
            "--seat-check",
            &wrong,
        ],
    ));
    code(&o, 1);
    has(&o, tail);
}

#[test]
fn jf6_s50_1_vec_registrability() {
    // Spec §7 `member` L16228 (r43 M-3's vector): both seats' plates with no
    // master fingerprint give no registrable policy, the refusal coming
    // after the untied refusal, which the values lift.
    let fx = Fx::new(m12_common::OH).no_fingerprints();
    let p: Vec<String> = (0..2u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    let o = mr(&hand(
        "member",
        &fx,
        &["--keys", &p[0], &p[1], "--as", "policy"],
    ));
    code(&o, 2);
    has(&o, "filled by plate 1, but nothing on this card ties");
    let v = [value(0, &fx.sc(0)), value(1, &fx.sc(1))];
    let mut rest = vec!["--keys", &p[0], &p[1], "--as", "policy"];
    rest.extend(sc_flags(&v));
    let o = mr(&hand("member", &fx, &rest));
    code(&o, 2);
    has(&o, "this policy cannot be registered on a signer");
    // With each seat's master fingerprint known: registered.
    let q: Vec<String> = (0..2u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), true, None))
        .collect();
    let mut rest = vec!["--keys", &q[0], &q[1], "--as", "policy"];
    rest.extend(sc_flags(&v));
    let o = mr(&hand("member", &fx, &rest));
    code(&o, 0);
}

#[test]
fn jf6_s50_1_vec_r21_i1() {
    // Spec §5c L9900: the heir kit's `verify` on the 2-of-3 plus heir H
    // without fingerprints: "not confirmed", then with H's record "passed,
    // but seats @0, @1, @2 are only filled", then with the values "passed".
    let fx =
        Fx::new("wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))").no_fingerprints();
    let p: Vec<String> = (0..3u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    let s = fx.ms1(3);
    let o = mr(&verify(
        &fx,
        &["--seeds", &s, "--keys", &p[0], &p[1], &p[2]],
    ));
    code(&o, 2);
    has(&o, "seat @3 is not confirmed");
    let rec = fx.record(3);
    let o = mr(&verify(
        &fx,
        &["--seeds", &s, "--keys", &p[0], &p[1], &p[2], &rec],
    ));
    code(&o, 0);
    has(&o, &closing_many("@0, @1, @2"));
    let v: Vec<String> = (0..3u8).map(|i| value(i, &fx.sc(i))).collect();
    let mut rest = vec!["--seeds", &s, "--keys", &p[0], &p[1], &p[2], &rec];
    rest.extend(sc_flags(&v));
    let o = mr(&verify(&fx, &rest));
    code(&o, 0);
    assert!(
        out(&o).trim_end().ends_with("\nverify: passed"),
        "{}",
        all(&o)
    );
}

#[test]
fn jf6_s50_1_vec_stranger_seed() {
    // Spec §5c L9566: run without A′ on the r21 I3 card without
    // fingerprints, `verify` with seats H and K's device records ends
    // "verify: passed, but seat @0 is only filled".
    let fx = m12_common::r21_fx(false);
    let child = &fx.owners[1];
    let h = &fx.owners[2];
    let s = m12_common::seeds_of(&[h, child]);
    let a_plate = fx.plate_of(0, &fx.owners[0].clone(), false, None);
    let o = mr(&verify(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &a_plate,
            &fx.record(1),
            &fx.record(2),
        ],
    ));
    code(&o, 0);
    has(&o, &closing_one(0));
}

#[test]
fn jf6_s50_1_extra_plate_rehearsal_passes_but() {
    // Spec §6 "Unengraved sets": the per-seed extra-plate rehearsal on a
    // card without fingerprints passes every extra plate; the seats only
    // plates fill end it "passed, but".
    let fx = Fx::new(MULTI).no_fingerprints();
    let p: Vec<String> = (0..3u8)
        .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, None))
        .collect();
    let s = seeds_arg(&[&fx.owners[1], &fx.owners[2]]);
    let o = mr(&verify(
        &fx,
        &["--seeds", &s, "--keys", &p[0], &p[1], &p[2]],
    ));
    code(&o, 0);
    has(&o, &closing_one(0));
}

#[test]
fn m11_verify_flag_seat_check() {
    // Spec §7 `verify` L15523: `--seat-check` (Kind F).
    let (fx, p) = nofp_foreign();
    let v = foreign_values(&fx);
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    let o = mr(&verify(&fx, &rest));
    code(&o, 0);
    has(&o, &tied(0, "plate 1"));
}

#[test]
fn m11_member_flag_seat_check() {
    // Spec §7 `member` L16007 (Kind F).
    let (fx, p) = nofp_foreign();
    let v = foreign_values(&fx);
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    code(&mr(&hand("member", &fx, &rest)), 0);
}

#[test]
fn m11_address_flag_seat_check() {
    // Spec §7 `address` L16365 (Kind F).
    let (fx, p) = nofp_foreign();
    let v = foreign_values(&fx);
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(sc_flags(&v));
    code(&mr(&hand("address", &fx, &rest)), 0);
}

#[test]
fn m12_export_flag_seat_check() {
    // Spec §7 `export` L16592 (Kind F).
    let (fx, p) = nofp_foreign();
    let v = value(1, &fsc(&fx, 1));
    let o = export_tip(&fx, &["--keys", &p[0], &p[1], &p[2], "--seat-check", &v]);
    code(&o, 0);
    has(&o, &tied(1, "plate 2"));
}

/// The typed letters a `--no-fingerprints` 2-of-3 `create` consents to.
const TYPED_3: [&str; 7] = [
    "--no-fingerprints",
    "--accept-typed-letter",
    "@0",
    "--accept-typed-letter",
    "@1",
    "--accept-typed-letter",
    "@2",
];

/// The xpub of a device record `[fp/path]xpub`.
fn record_xpub(rec: &str) -> Xpub {
    rec[rec.find(']').expect("xpub") + 1..]
        .parse()
        .expect("xpub")
}

/// The lines of kit `name`'s block in a `create` print, its head included.
fn kit_block(o: &std::process::Output, name: &str) -> Vec<String> {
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
    v
}

/// Spec §5c L10151: a kit note's value line.
fn kit_value(id: &str, i: u8, x: &[Xpub]) -> String {
    format!(
        "set {id}, seat @{i}'s seat check: `--seat-check {id}:@{i}={}` (give it to every `mr member`, `mr address`, `mr verify` and `mr export`; compare it with the seat holder's before the first deposit)",
        sc_at(id, i, x)
    )
}

/// A `create` run's set id.
fn created_id(o: &std::process::Output) -> String {
    c13::line_starting(o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned()
}

/// The `--no-fingerprints` 2-of-3 of alice (creator, A), bob (co-signer,
/// B) and carol (heir, C, sealed).
fn nofp_kits() -> c13::Cr {
    c13::Cr::new(c13::MULTI).with(&TYPED_3).roles(&[
        "alice=creator:A",
        "bob=cosigner:B",
        "carol=heir:C",
    ])
}

#[test]
fn jf6_s50_1_create_nofp_clause_names_the_flag() {
    // Spec §5c L10122: the plates clause, in place, naming the refusal and
    // the flag.
    let o = c13::Cr::new(c13::MULTI).with(&TYPED_3).run();
    code(&o, 0);
    has(
        &o,
        "or pass `--accept-unconfirmed-seeds`; nothing on it ties an mk1 plate to this wallet either: another wallet's plate of the same template, at a seat's path, fills that seat, so `mr` reports a seat a plate fills as filled, never confirmed, and `mr member` and `mr address` refuse it without its `--seat-check`, which the kit notes give: compare each plate's seat check with its holder's; an heir's or co-signer's own seat is then confirmed only by their device record; the hot seat is found only through the bundle entry from its parent, or by letter from the child's own plate, and confirmed only by a plate, record or witness; and `upgrade` cannot seat two seeds that share a letter",
    );
}

#[test]
fn jf6_s50_1_upgrade_nofp_clause_keyed_all_and_some() {
    // Spec §5c L10141: left out on a card keying every seat; on one keying
    // some, "… an mk1 plate at a seat it does not key: …".
    let mut u = c13b::Up::new(c13b::MULTI).fully_keyed().with(&TYPED_3);
    u.md1_fps = false;
    let o = u.run();
    code(&o, 0);
    lacks(&o, "ties an mk1 plate");
    lacks(&o, "an mk1 plate at a seat it does not key");
    let mut u = c13b::Up::new(c13b::MULTI).with(&TYPED_3);
    u.keyed = vec![0];
    u.md1_fps = false;
    let o = u.run();
    code(&o, 0);
    has(
        &o,
        "; nothing on it ties to this wallet an mk1 plate at a seat it does not key: another wallet's plate of the same template, at a seat's path, fills that seat, so `mr` reports",
    );
}

#[test]
fn jf6_s50_1_kit_notes_give_the_values() {
    // Spec §5c L10145: each kit that holds the card gets the values of the
    // untied-possible seats it holds no seed for; a sealed heir's on the
    // bag sheet.
    let c = nofp_kits();
    let o = c.run();
    code(&o, 0);
    let id = created_id(&o);
    let x: Vec<Xpub> = (0..3).map(|j| record_xpub(&c.record(j))).collect();
    let alice = kit_block(&o, "alice").join("\n");
    assert!(alice.contains(&kit_value(&id, 1, &x)), "{alice}");
    assert!(alice.contains(&kit_value(&id, 2, &x)), "{alice}");
    assert!(!alice.contains("seat @0's seat check"), "{alice}");
    let bob = kit_block(&o, "bob").join("\n");
    assert!(bob.contains(&kit_value(&id, 0, &x)), "{bob}");
    assert!(bob.contains(&kit_value(&id, 2, &x)), "{bob}");
    assert!(!bob.contains("seat @1's seat check"), "{bob}");
    let carol = kit_block(&o, "carol");
    let sheet: Vec<&String> = carol
        .iter()
        .filter(|l| l.starts_with("  sheet in the bag: "))
        .collect();
    let notes: Vec<&String> = carol.iter().filter(|l| l.starts_with("    ")).collect();
    for i in [0u8, 1] {
        let want = format!("  sheet in the bag: {}", kit_value(&id, i, &x));
        assert!(sheet.iter().any(|l| **l == want), "{carol:?}");
    }
    assert!(
        !notes
            .iter()
            .any(|l| l.contains("seat check: `--seat-check")),
        "{carol:?}"
    );
    assert!(
        !sheet.iter().any(|l| l.contains("seat @2's seat check")),
        "{carol:?}"
    );
}

#[test]
fn jf6_s50_1_kit_notes_value_at_zero_fingerprint_seat() {
    // Spec PR 50 Build impact (13)(a): one value at a `00000000` seat of a
    // fingerprinted card, none at the fingerprinted seats.
    let mut c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,C", "bob=cosigner:B"]);
    let own = c.record(1);
    let at = own.find('/').expect("origin");
    c.record_over.insert(1, format!("[00000000{}", &own[at..]));
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@1".to_owned()]);
    let o = c.run();
    code(&o, 0);
    let id = created_id(&o);
    let alice = kit_block(&o, "alice").join("\n");
    assert!(
        alice.contains(&kit_value(
            &id,
            1,
            &(0..3)
                .map(|j| record_xpub(&c.record(j)))
                .collect::<Vec<_>>()
        )),
        "{alice}"
    );
    assert!(!alice.contains("seat @0's seat check"), "{alice}");
    assert!(!alice.contains("seat @2's seat check"), "{alice}");
    // Errata E57: bob's notes give the fingerprinted seats' values too.
    let bob = kit_block(&o, "bob").join("\n");
    assert!(bob.contains("seat @0's seat check"), "{bob}");
    assert!(bob.contains("seat @2's seat check"), "{bob}");
}

#[test]
fn jf6_s50_1_kit_notes_no_value_for_a_held_hot_seat() {
    // Spec §5c L10149: a hot seat counts as held when the kit holds its
    // parent.
    let o = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560", "--no-fingerprints"])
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
        ])
        .run_in("Alice's phone\n");
    code(&o, 0);
    let alice = kit_block(&o, "alice").join("\n");
    assert!(!alice.contains("seat @0's seat check"), "{alice}");
    assert!(alice.contains("seat @1's seat check"), "{alice}");
    let bob = kit_block(&o, "bob").join("\n");
    assert!(bob.contains("sheet in the bag: set "), "{bob}");
    assert!(bob.contains("seat @0's seat check"), "{bob}");
}

/// Spec §5c L10165: the closing checklist's seat-check step.
const SEAT_CHECK_STEP: &str = "  - before the first deposit, compare the seat check of every seat a plate fills with that seat's holder's (`mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS), given a key for every seat, prints each plate's; a holder reads their own on their seed's line of the `mr verify` run with their own seed that their kit names, or, for a seed with a passphrase left out of that run, on their device record's line (\"record K → seat @I, sc:X\"); never keep your own seat's value beside your seed: with the seed it tests the passphrase)";

/// Spec §6, fold I FI-8 (§7 `create` *Root mode: day-0 checks*): the
/// signer-screen line, once per shape (one shape here), last in a run
/// without `--root`.
fn signer_last(o: &std::process::Output, network: mr_codec::Network) -> String {
    let label = c13::minted(o, network).shape(0).expect("shape 0").label();
    format!(
        "  - before the first deposit to {label}, register shape 0's policy on a signer and check its first `mr address --shape 0` on the screen"
    )
}

#[test]
fn jf6_s50_1_checklist_step_heir_line_signer_last() {
    // Spec §5c L10165, §6: the step, one line per sealed heir, and the
    // signer-screen line once, last.
    let o = nofp_kits().run();
    code(&o, 0);
    let ls = c13::lines(&o);
    let at = ls
        .iter()
        .position(|l| l == "closing checklist:")
        .expect("checklist");
    let list: Vec<&String> = ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .collect();
    let n = list.len();
    assert_eq!(
        *list[n - 1],
        signer_last(&o, mr_codec::Network::Testnet),
        "{list:#?}"
    );
    assert_eq!(list[n - 3], SEAT_CHECK_STEP, "{list:#?}");
    assert_eq!(
        list[n - 2],
        "  - heir carol's cardless `--seat-lines` run prints no seat check: its pass ties their seed to the key this run was given, which their seat-key line holds, and your kit notes' `--seat-check` value ties the plate to that key: give that value to your `mr verify --keys` run, and hear that heir carol's run passed before the first deposit",
        "{list:#?}"
    );
    assert_eq!(
        list.iter()
            .filter(|l| l.contains("check its first `mr address --shape 0`"))
            .count(),
        1,
        "{list:#?}"
    );
    lacks(&o, "the last step before the first deposit");
    lacks(&o, "(or reads, each seat it reports as");
}

#[test]
fn jf6_s50_1_fingerprinted_card_has_the_seat_check_step() {
    // Spec §5c L10145, amended by errata E57 (journeys r7 R7-1): on a
    // fingerprinted card every unkeyed seat is untied-possible, so the
    // step, the heir line and the values are printed; the signer line
    // stays last. (Was `jf6_s50_1_fingerprinted_card_has_no_seat_check_step`.)
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"])
        .run();
    code(&o, 0);
    has(&o, "compare the seat check of every seat a plate fills");
    has(&o, "cardless `--seat-lines` run prints no seat check");
    has(&o, "seat check: `--seat-check");
    let ls = c13::lines(&o);
    let last = ls
        .iter()
        .rev()
        .find(|l| l.starts_with("  - "))
        .expect("checklist");
    assert_eq!(*last, signer_last(&o, mr_codec::Network::Testnet));
}

#[test]
fn jf6_s50_1_upgrade_sweep_print_carries_the_values() {
    // Spec §6 L12608: the sweep print's `mr address` and `mr member
    // --for-spend` lines carry the values; none for a seat the run's seeds
    // fill, which `--seeds SEEDS` fills, with the device record of such a
    // seat that has no fingerprint other than `00000000`.
    let mut u = c13b::Up::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(900000))))").with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
    ]);
    u.md1_fps = false;
    let o = u.run();
    code(&o, 0);
    let id = created_id(&o);
    let all = [u.xpub(0), u.xpub(1)];
    let v0 = format!("--seat-check {id}:@0={}", sc_at(&id, 0, &all));
    let v1 = format!("--seat-check {id}:@1={}", sc_at(&id, 1, &all));
    let two = c13::line_starting(&o, "  (2) `mr address ");
    let three = c13::line_starting(&o, "  (3) `mr member ");
    for l in [&two, &three] {
        assert!(l.contains(&v0) && l.contains(&v1), "{l}");
        assert!(!l.contains("--seeds"), "{l}");
    }
    // Step one selects the receive epoch. Epoch zero is for the old member only.
    let one = c13::line_starting(&o, "  (1) `mr current ");
    let args: Vec<_> = one
        .split('`')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .skip(1)
        .collect();
    let current = mr(&args);
    code(&current, 0);
    let slot = c13::line_starting(&current, "slot 0: epoch ");
    let epoch = slot
        .strip_prefix("slot 0: epoch ")
        .unwrap()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let plates = format!("{} {}", u.plate(0, false), u.plate(1, false));
    for line in [&two, &three] {
        let command = line
            .split('`')
            .nth(1)
            .expect("printed sweep command")
            .replace("MK1_PLATES", &plates)
            .replace("--epoch E", &format!("--epoch {epoch}"))
            .replace("--index I", "--index 0");
        let args: Vec<_> = command
            .strip_prefix("mr ")
            .unwrap()
            .split_whitespace()
            .collect();
        let checked = mr(&args);
        code(&checked, 0);
    }
    // With seed A given: no value for seat @0, `--seeds SEEDS`, and its
    // record.
    let s = seeds_arg(&[&u.owners[0]]);
    let u = u.with(&["--seeds", &s]);
    let o = u.run();
    code(&o, 0);
    let id = created_id(&o);
    let v1 = format!(
        "--seat-check {id}:@1={}",
        sc_at(&id, 1, &[u.xpub(0), u.xpub(1)])
    );
    let two = c13::line_starting(&o, "  (2) `mr address ");
    let three = c13::line_starting(&o, "  (3) `mr member ");
    for l in [&two, &three] {
        assert!(!l.contains(&format!("{id}:@0=")), "{l}");
        assert!(l.contains(&v1), "{l}");
        assert!(
            l.contains(" --seeds - --keys MK1_PLATES \"SEAT_RECORD_1\""),
            "{l}"
        );
    }
    has(
        &o,
        "SEAT_RECORD_1 and so on: the device record of each unkeyed seat your seeds fill that the card gives no fingerprint other than `00000000`, which confirms it (§5c)",
    );
}

// ---- (2) R6-5: the re-mint note's values -----------------------------------

/// The first re-mint note of a `create` or `upgrade` print.
fn remint(o: &std::process::Output) -> String {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("no re-mint note: {}", all(o)))
        .to_owned()
}

/// The hot owner-heir card of jf5 (seat @0 the hot child of seed A).
fn hot_card() -> c13::Cr {
    c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"])
}

/// The hot device's name, `create`'s question.
const DEVICE: &str = "Alice's phone\n";

#[test]
fn jf6_s50_2_remint_note_gives_the_horizon() {
    // Spec §7 kit notes L14674: "`--horizon <N>`", or "(no `--horizon`: 10
    // years, the default)".
    let o = c13::Cr::new(c13::OH)
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 0);
    let n = remint(&o);
    assert!(
        n.contains("keep with this kit the horizon in years (no `--horizon`: 10 years, the default), the key of every cold seat"),
        "{n}"
    );
    let o = c13::Cr::new(c13::OH)
        .with(&["--delta-blocks", "52560", "--horizon", "15"])
        .run();
    code(&o, 0);
    let n = remint(&o);
    assert!(
        n.contains(
            "keep with this kit the horizon in years (`--horizon 15`), the key of every cold seat"
        ),
        "{n}"
    );
    let o = c13b::Up::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(900000))))")
        .with(&["--horizon", "15"])
        .run();
    code(&o, 0);
    let n = remint(&o);
    assert!(n.contains("the horizon in years (`--horizon 15`), the key of every cold seat that md1 does not key"), "{n}");
}

#[test]
fn jf6_s50_2_remint_note_gives_the_hot_childs_history_input() {
    // Spec §7 kit notes L14705: "hot child <len>/<i> of seed <L>: re-mint
    // with <input>"; a hot-child-only bundle prints no bundle item.
    let o = hot_card().with(&["--first-hot-child", "A"]).run_in(DEVICE);
    code(&o, 0);
    let n = remint(&o);
    assert!(
        n.contains("`--hot-child A:24` with `--hot @0`, hot child 24/"),
        "{n}"
    );
    assert!(
        n.contains(" of seed A: re-mint with `--first-hot-child A`, "),
        "{n}"
    );
    assert!(!n.contains("the bundle ("), "{n}");
}

#[test]
fn jf6_s50_2_first_hot_child_lines_except_the_remint() {
    // Spec §5c L10896, L10901: both "never … `--first-hot-child`" lines add
    // "except to re-mint set <id> from its re-mint note".
    let o = hot_card().with(&["--first-hot-child", "A"]).run_in(DEVICE);
    code(&o, 0);
    let id = created_id(&o);
    has(
        &o,
        &format!(
            "never pass `--first-hot-child A` again, except to re-mint set {id} from its re-mint note"
        ),
    );
    has(
        &o,
        &format!(
            "never repeat `--first-hot-child`, except to re-mint set {id} from its re-mint note"
        ),
    );
}

#[test]
fn jf6_s50_2_remint_note_gives_the_tip_and_release() {
    // Spec §7 kit notes L14712: the run's tip and the release.
    let o = c13::Cr::new(c13::MULTI).run();
    code(&o, 0);
    let n = remint(&o);
    let want = format!(
        "`--height 1000000 --time 1900000000`, this run's tip, with `mr` {}: re-mint at that tip with that release, kept with this kit; a later release may refuse that tip, a mainnet tip below its anchor with no override",
        env!("CARGO_PKG_VERSION")
    );
    assert!(n.contains(&want), "{n}");
}

#[test]
fn jf6_s50_2_remint_note_bundle_by_its_flags() {
    // Spec §7 kit notes L14702: the bundle by the flags of its entries.
    let o = c13::Cr::new(c13::MULTI)
        .with(&["--bundle-account", "A:84:0"])
        .run();
    code(&o, 0);
    let n = remint(&o);
    assert!(
        n.contains("the bundle (1 entry: `--bundle-account A:84:0`)"),
        "{n}"
    );
}

#[test]
fn jf6_s50_2_remint_note_heir_holds_hot_path_only_where_needed() {
    // Spec §7 kit notes L14728: one the run warned "is not needed here" is
    // left out.
    let o = hot_card()
        .with(&["--first-hot-child", "A", "--heir-holds-hot-path"])
        .run_in(DEVICE);
    code(&o, 0);
    has(&o, "`--heir-holds-hot-path` is not needed here");
    let n = remint(&o);
    assert!(!n.contains("`--heir-holds-hot-path`"), "{n}");
}

#[test]
fn jf6_s50_2_remint_from_the_note_gives_the_same_digest() {
    // Build impact (2): a re-mint of a `--horizon 15` hot card from its
    // note's inputs, at the note's tip, gives the same digest.
    let c = hot_card().with(&["--first-hot-child", "A", "--horizon", "15"]);
    let a = c.run_in(DEVICE);
    code(&a, 0);
    let b = c.run_in(DEVICE);
    code(&b, 0);
    assert_eq!(
        c13::line_starting(&a, "card digest: "),
        c13::line_starting(&b, "card digest: ")
    );
    let n = remint(&a);
    assert!(n.contains("(`--horizon 15`)"), "{n}");
}

// ---- (3) R6-6: a seat-key line given as a key ------------------------------

/// The first seat-key line of kit `name`.
fn seat_key_line(o: &std::process::Output, name: &str) -> String {
    kit_block(o, name)
        .iter()
        .map(|l| l.trim())
        .find(|l| l.starts_with("seat key: "))
        .unwrap_or_else(|| panic!("no seat-key line: {}", all(o)))
        .to_owned()
}

/// The record a seat-key line spells, `[<fp>/<path>]<xpub>` (`00000000`
/// where the line gives no fingerprint).
fn line_record(line: &str) -> String {
    let path = line
        .split("origin path m/")
        .nth(1)
        .and_then(|r| r.split(',').next())
        .expect("path");
    let xpub = line
        .split(", xpub ")
        .nth(1)
        .map(|r| r.split(',').next().unwrap_or(r).trim())
        .expect("xpub");
    let fp = line
        .split(", fingerprint ")
        .nth(1)
        .map_or("00000000", |r| r.trim());
    format!("[{fp}/{path}]{xpub}")
}

#[test]
fn jf6_s50_3_seat_key_line_refused_by_name() {
    // Spec §7 L13255: a key value that begins "seat key:" is refused by
    // name, showing the record; @<j> the line's seat outside `create`.
    let o = nofp_kits().run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let line = seat_key_line(&o, "carol");
    let o = mr(&args(
        "verify",
        &card,
        &["--network", "testnet", "--keys", &line],
    ));
    code(&o, 2);
    has(
        &o,
        &format!(
            "key 1: this is a seat-key line from a kit's notes, not a key: give it as the record \"@2={}\"",
            line_record(&line)
        ),
    );
    lacks(&o, "seed words");
}

#[test]
fn jf6_s50_3_seat_key_line_in_create_names_the_typed_number() {
    // Spec §7 L13262: in `create`, the line's typed number.
    let mut c = c13::Cr::new("wsh(multi(2,@1,@0,@2))")
        .with(&TYPED_3)
        .roles(&["alice=creator:A,C", "bob=heir:B"]);
    let o = c.run();
    code(&o, 0);
    let line = seat_key_line(&o, "bob");
    assert!(line.contains("(typed @1, letter B)"), "{line}");
    c.unbound.push(1);
    c.record_over.insert(1, line.clone());
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "this is a seat-key line from a kit's notes, not a key: give it as the record \"@1={}\"",
            line_record(&line)
        ),
    );
}

#[test]
fn jf6_s50_3_sealed_sheet_names_the_seat_key_lines_and_the_record_remints() {
    // Spec §7 kit notes L14647: a sealed heir's sheet whose kit's seeds
    // fill a cold seat; the record its line spells re-mints the card.
    let c = nofp_kits();
    let o = c.run();
    code(&o, 0);
    let carol = kit_block(&o, "carol").join("\n");
    assert!(
        carol.contains("from the kit that holds it, never stored with this one; this kit's own seats' keys are its seat-key lines, given in `--keys` as these records: `\"@2=[00000000/270028'/1'/2']XPUB\"`, each XPUB the xpub on this kit's seat-key line for that seat, outside this bag (`00000000` stands for the fingerprint this card does not carry))"),
        "{carol}"
    );
    let alice = kit_block(&o, "alice").join("\n");
    assert!(!alice.contains("this kit's own seats' keys"), "{alice}");
    let line = seat_key_line(&o, "carol");
    let mut c2 = c.clone();
    c2.record_over.insert(2, line_record(&line));
    let o2 = c2.run();
    code(&o2, 0);
    assert_eq!(created_id(&o2), created_id(&o));
}

// ---- (4) R6-8: the heir-spends-today refusal's seat-map clause -------------

#[test]
fn jf6_s50_4_heir_spends_today_names_the_seat_map() {
    // Spec §5c (R6-8): "(seat @<i> has letter <L>, heir <name>'s, by
    // `--seat-map <map>`: …)".
    let mut c = c13::Cr::new(c13::OH)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    c.letter_over.insert(0, 'B');
    c.letter_over.insert(1, 'A');
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "the heir never holds a path that spends today (seat @0 has letter B, heir bob's, by `--seat-map B,A`: if the letters are in the wrong order, fix `--seat-map`; if not, give the heir no path that spends today)",
    );
    // Two seats.
    let o = c13::Cr::new("wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),after(1260000))))")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:C", "bob=heir:A,B"])
        .run();
    code(&o, 2);
    has(
        &o,
        "(seats @0, @1 have letters A, B, heir bob's, by `--seat-map A,B,C`: if the letters are in the wrong order, fix `--seat-map`; if not, give the heir no path that spends today)",
    );
    // With seeds, the letters are the seeds': no clause.
    let o = c13::Cr::new(c13::OH)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:B", "bob=heir:A"])
        .seeds_of(&[0, 1])
        .run();
    code(&o, 2);
    has(&o, "kit spends today");
    lacks(&o, "by `--seat-map");
}

// ---- (5) R6-10: the child's passphrase and path ----------------------------

/// Spec §7 `export` L16642: the parenthesis of `--child`'s two refusals.
const CHILD_PATH: &str = "(a child derived without the parent's passphrase, or with a wrong one, is another seed: re-derive child 24/0 from seed A with its passphrase, if it has one, at m/83696968'/39'/0'/24'/0')";

#[test]
fn jf6_s50_5_export_child_refusals_name_the_passphrase_and_path() {
    let fx = m12_common::hot_fx();
    let p = m12_common::plates(&fx);
    // A seed of another letter than the entry's child letter K.
    let s = ms1_of(&SeedSpec::tag(1, "jf6-not-k"));
    let o = export_tip(
        &fx,
        &[
            "--seeds", &s, "--child", "1=A/24/0", "--keys", &p[0], &p[1], &p[2],
        ],
    );
    code(&o, 1);
    has(&o, &format!("seed 1 is not that child {CHILD_PATH}"));
    // Letter K, another fingerprint than the hot seat's.
    let s = ms1_of(&SeedSpec::tag(10, "jf6-wrong-k"));
    let o = export_tip(
        &fx,
        &[
            "--seeds", &s, "--child", "1=A/24/0", "--keys", &p[0], &p[1], &p[2],
        ],
    );
    code(&o, 1);
    has(
        &o,
        &format!(
            "seed 1 is not the hot child of set {} {CHILD_PATH}",
            set_id(&fx)
        ),
    );
}

#[test]
fn jf6_s50_5_sweep_gloss_names_the_passphrase_and_path() {
    // Spec §5c L10852: HOT_CHILD_WORDS re-derived "with its passphrase, if
    // it has one, by BIP 85 at m/83696968'/39'/0'/<len>'/<i>'".
    let fx = m12_common::hot_fx();
    let s = m12_common::seeds(&fx, &[0, 1, 2]);
    let o = mr(&hand(
        "member",
        &fx,
        &["--seeds", &s, "--for-spend", "--compromised"],
    ));
    code(&o, 0);
    has(
        &o,
        "HOT_CHILD_WORDS the lost child's own words, re-derived from seed A with its passphrase, if it has one, by BIP 85 at m/83696968'/39'/0'/24'/0' on a clean signer, never taken from the lost device's backup (§7a)",
    );
}

// ---- (6) R6-14: the keep line compares canonical strings -------------------

#[test]
fn jf6_s50_6_path_convention_md1_takes_the_general_line() {
    // Spec §6 L12760: a path-convention md1 prints byte-identical, and the
    // general line stands alone.
    let mut up = c13b::Up::new(c13b::OH);
    up.paths = c13b::Paths::Convention(Default::default());
    let o = up.run();
    code(&o, 0);
    let id = created_id(&o);
    let want = format!(
        "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, marked {}",
        mr_codec::guard::upgrade_md1_marking(&id)
    );
    assert!(c13::lines(&o).contains(&want), "{}", all(&o));
    lacks(&o, "it differs from your md1 card only in its bits");
}

// ---- (7) R6-15: an open heir's kit names the recovery pair -----------------

#[test]
fn jf6_s50_7_open_heir_kit_names_verify_then_export() {
    let o = c13::Cr::new(c13::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&["--delta-blocks", "52560", "--heir-card", "bob=open"])
        .run();
    code(&o, 0);
    let digest = c13::line_starting(&o, "card digest: ")
        .trim_start_matches("card digest: ")
        .to_owned();
    let bob = kit_block(&o, "bob").join("\n");
    assert!(
        bob.contains(&format!(
            "to find this set's funds, run `mr verify MR1_CARD --network testnet --digest {digest}` first, then `mr export MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and THEIR_KIT_MK1_PLATES this kit's card and mk1 plates, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag, and HEIGHT and TIME the chain tip's height and time when you run it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"
        )),
        "{bob}"
    );
}

// ---- (8) J2 N2: no per-member Jade line above 15 keys ----------------------

#[test]
fn jf6_s50_8_no_jade_member_line_above_fifteen_keys() {
    let mut s = "pk(@15)".to_owned();
    for i in (0..15).rev() {
        s = format!("or_d(pk(@{i}),{s})");
    }
    let o = c13::Cr::new(&format!("wsh({s})")).run();
    code(&o, 0);
    has(&o, "Jade cannot register this set (more than 15 keys)");
    lacks(&o, "Jade cannot register member");
    lacks(&o, "Jade cannot register any member");
}

// ---- (9) J7 N-3: the trailers only with output -----------------------------

#[test]
fn jf6_s50_9_refused_runs_print_no_signer_or_coldcard_line() {
    let fx = Fx::new(MULTI);
    let p = m12_common::plates(&fx);
    let o = mr(&hand(
        "address",
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--compromised"],
    ));
    code(&o, 2);
    lacks(&o, mr_codec::handout::CHECK_ON_SIGNER);
    let o = mr(&hand(
        "member",
        &fx,
        &["--keys", &p[0], &p[1], &p[2], "--compromised"],
    ));
    code(&o, 8);
    lacks(&o, mr_codec::handout::COLDCARD_FIRST_MATCH);
    // A run that prints its output keeps them (with the kit-note values,
    // errata E57).
    let (v0, v1, v2) = (fx.seat_check(0), fx.seat_check(1), fx.seat_check(2));
    let vs = [
        "--seat-check",
        &v0,
        "--seat-check",
        &v1,
        "--seat-check",
        &v2,
    ];
    let mut rest = vec!["--keys", &p[0], &p[1], &p[2]];
    rest.extend(vs);
    let o = mr(&hand("address", &fx, &rest));
    code(&o, 0);
    has(&o, mr_codec::handout::CHECK_ON_SIGNER);
    let o = mr(&hand("member", &fx, &rest));
    code(&o, 0);
    has(&o, mr_codec::handout::COLDCARD_FIRST_MATCH);
}

// ---- (10) J5 N1: the lock-up tail with `--reorder-slot` named --------------

#[test]
fn jf6_s50_10_lockup_tail_with_reorder_slot_named() {
    const LONG_SLEEP: &str =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))";
    let f = scratch("jf6_s50_lockup_reorder", "add-wait:1000 keep shift:+1\n");
    let o = c13::Cr::new(LONG_SLEEP)
        .table(&["--slots", &f])
        .with(&[
            "--delta-blocks",
            "52560",
            "--accept-set-end",
            "--reorder-slot",
            "--lockup-slot",
        ])
        .run();
    code(&o, 0);
    let notes = out(&o).replace("\r\n", "\n");
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert!(l.contains("`--reorder-slot`"), "{l}");
    assert!(
        l.ends_with(
            "; a later epoch is checked at hand-out, which may then refuse for a short lock-up window; the `mr1` specification's §7a step (2) says what to do"
        ),
        "{l}"
    );
}

// ---- (11) J5 N4: no shared-path warning for different fingerprints --------

#[test]
fn jf6_s50_11_shared_path_with_three_fingerprints_warns_nowhere() {
    let mut fx = Fx::new(MULTI);
    fx.shared_path = true;
    let p = m12_common::plates(&fx);
    let runs = [
        args("decode", &fx.strings(), &["--network", "testnet"]),
        verify(&fx, &["--keys", &p[0], &p[1], &p[2]]),
        hand("member", &fx, &["--keys", &p[0], &p[1], &p[2]]),
        hand("address", &fx, &["--keys", &p[0], &p[1], &p[2]]),
    ];
    for a in runs {
        let o = mr(&a);
        assert!(
            !all(&o).contains("share the origin path"),
            "{a:?}: {}",
            all(&o)
        );
    }
    let o = export_tip(&fx, &["--keys", &p[0], &p[1], &p[2]]);
    lacks(&o, "share the origin path");
}

// ---- (12) J3 N-D: `ms decode -`, the plate read on stdin (fold I item (10)) --
// (PR 50 (12) quoted the plate on the command line, `ms decode "MS1_PLATE"`;
// ms-cli has refused that since 0.17.0. The row it began, retired in TRACE
// at FI-9, is split into the two rows below.)

#[test]
fn jf6_s50_12_ms1_restore_note_reads_the_plate_on_stdin() {
    let o = c13::Cr::new(c13::MULTI).seeds_of(&[0, 1, 2]).run();
    code(&o, 0);
    has(
        &o,
        "decode the plate to its words offline (on the offline computer, in a shell started with history off, `ms decode -`, then type the plate's string and end with Ctrl-D on a line of its own (end of input); never the string on the command line, which ms-cli has refused since 0.17.0 after the shell has saved it; or by hand, below)",
    );
    has(
        &o,
        "(then decode with `ms decode --language LANGUAGE -`, type the plate's string and end with Ctrl-D, LANGUAGE the language those notes give)",
    );
    lacks(&o, "MS1_PLATE");
    lacks(&o, "in one pair of quotes");
    lacks(&o, "(`ms decode`, or by hand, below)");
}

#[test]
fn jf6_s50_12_recipe_step_four_reads_the_plate_on_stdin() {
    let fx = Fx::new(MULTI);
    let s = m12_common::seeds(&fx, &[0, 1, 2]);
    let o = mr(&hand("member", &fx, &["--seeds", &s, "--for-spend"]));
    code(&o, 0);
    has(
        &o,
        "restore it on the signer from its words: on the offline computer, in a shell started with history off, `ms decode -`, type the plate's string and end with Ctrl-D, never the string on the command line; never a root plate",
    );
    lacks(&o, "MS1_PLATE");
    lacks(&o, "in one pair of quotes");
}

// ---- (13) J7 §4: the creator's bag step and an executor's only plate -------

#[test]
fn jf6_s50_13a_bag_step_for_a_broken_or_lost_bag() {
    let c = nofp_kits();
    let o = c.run();
    code(&o, 0);
    let id = created_id(&o);
    // Re-pinned by JF8 Part E (spec PR 67 (14), (15)): the (0, 0) stub
    // filled in, no STUB; the copied plates after "; or"; no FP clause on a
    // card without fingerprints.
    let stub = crate::jf8_e_pr67::stub_of(&c13::card_strings(&o));
    let alice = kit_block(&o, "alice").join("\n");
    assert!(
        alice.contains(&format!(
            "heir carol's bag: seal it after your `mr verify` runs, write its serial here (________), and check the seal whenever you see that kit; if the seal is broken or the bag is lost, whoever opened or holds it can see every address and balance of this set, though it spends nothing: make a new bag (the card from your kit; the mk1 plates of the seats your seeds fill minted again from your seeds at an offline sitting with `mk encode --xpub XPUB --privacy-preserving --origin-path \"PATH\" --policy-id-stub {stub}`, XPUB and PATH from the `[fingerprint/path]xpub` record each seed's signer exports at its seat's path (the hot seat's from the hot child's record at that path, as `--hot-key` takes it); or the plates copied from a helper's or co-signer's kit or an extra plate, never from another heir's sealed bag; a co-signer's seat's plate from that co-signer's own sitting; a new re-mint sheet, with the values the kit notes give that heir's kit (each untied-possible seat it holds no seed for, as `--seat-check {id}:@I=sc:X`), X as `mr verify --keys` prints it for the new plates, compared with the seat holder's), run `mr verify` on them, seal it, write its serial here, and if later deposits must stay hidden, move the funds to a new set (§7a)"
        )),
        "{alice}"
    );
    // No `mk encode` line for the bag's plates in the creator's kit: the
    // bag step's command is the placeholder form (spec PR 63 (4)(a)).
    // Every `mk encode --xpub` in it is the placeholder form, whatever the
    // network (JF8 B review r1 N-3).
    assert!(
        alice
            .match_indices("mk encode --xpub ")
            .all(|(i, m)| alice[i + m.len()..].starts_with("XPUB")),
        "{alice}"
    );
}

#[test]
fn jf6_s50_13b_executor_holds_the_only_plate() {
    // Spec §5c L9159: owner-heir in executor mode.
    for nofp in [false, true] {
        let mut c = c13::Cr::new(c13::OH)
            .roles(&["alice=creator:A", "bob=heir:B", "carol=helper"])
            .with(&[
                "--delta-blocks",
                "52560",
                "--heir-card",
                "bob=executor:carol",
            ]);
        if nofp {
            c = c.with(&[
                "--no-fingerprints",
                "--accept-typed-letter",
                "@0",
                "--accept-typed-letter",
                "@1",
            ]);
        }
        let o = c.run();
        code(&o, 0);
        let cmd = c13::line_starting(&o, "kit mk1 plate for seat @0: ");
        let cmd = cmd
            .trim_start_matches("kit mk1 plate for seat @0: ")
            .trim_end_matches(" (kit carol)")
            .to_owned();
        let alice = kit_block(&o, "alice").join("\n");
        assert!(
            alice.contains(&format!(
                "executor carol's kit holds the only mk1 plate of seat @0: if that kit is lost, mint another with {cmd} and give it to executor carol"
            )),
            "{alice}"
        );
        let note = "this kit's notes carry seat @0's key (its `mk encode` line) beside its seed, which lets a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";
        assert_eq!(alice.contains(note), nofp, "{alice}");
    }
}

// ---- (14) J4 §5: a wrong minted letter on a card without fingerprints -----

#[test]
fn jf6_s50_14_nofp_kit_note_on_a_wrong_letter() {
    let note = "this card carries no fingerprints, so `mr` seats your seed by the letter the card gives your seat alone: if `mr verify` with your seed says of your seat \"no seed and no plate given\", of your seed \"fills no seat of this card\", \"derives no seat's key\" or \"give different keys\", or \"no given seed fills a seat of this card\", the card may give your seat a wrong letter: tell the creator, who mints this set's cards again in order from its first card, with the right letter in `--seat-map` and in its holder's `--role`, each later card from its own inputs with the cards minted before it in place of the old ones, and replaces every card in every kit with its new digest line (the set id, plates and seat checks stay the same); until then, recover with your seat's mk1 plate from another kit that holds one";
    let o = nofp_kits().run();
    code(&o, 0);
    assert!(kit_block(&o, "bob").join("\n").contains(note));
    assert!(kit_block(&o, "carol").join("\n").contains(note));
    assert!(!kit_block(&o, "alice").join("\n").contains(note));
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"])
        .run();
    code(&o, 0);
    lacks(
        &o,
        "this card carries no fingerprints, so `mr` seats your seed",
    );
}

// ---- (15) J6 §4: the skipped children --------------------------------------

#[test]
fn jf6_s50_15_create_prints_each_skipped_child() {
    // A parent whose child 0 takes seat @1's letter.
    let a = SeedSpec::tag(0, c13::TAG);
    let l0 = a
        .seed()
        .expect("seed")
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .expect("child")
        .letter();
    let mut c = hot_card().with(&["--first-hot-child", "A"]);
    let by = if l0 == 0 {
        "the parent's own".to_owned()
    } else {
        c.owners[1] = SeedSpec::tag(l0, c13::TAG);
        let l = (b'A' + l0) as char;
        c.roles = Some(vec!["alice=creator:A".into(), format!("bob=heir:{l}")]);
        "seat @1's".to_owned()
    };
    // `seeds_of` took the owners before the swap: give them again.
    c.extra
        .retain(|x| !x.starts_with("ms1") && !x.contains(','));
    let pos = c.extra.iter().position(|x| x == "--seeds").expect("seeds");
    c.extra.remove(pos);
    c = c.seeds_of(&[0, 1]);
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let l = (b'A' + l0) as char;
    let want = format!("child 24/0 of seed A skipped: its letter {l} is {by}");
    assert!(out(&o).lines().any(|x| x == want), "{}", all(&o));
}

// ---- Spec PR 50 build review r1 fold ----------------------------------------
//
// `agent-reports/whole-diff-mr-JF6-s50-r1.md` (I-1, M-1, M-2, N-1) and the
// spec thread's rulings (1)-(3) on that build. Each test is one TRACE row of
// the table "Spec PR 50 build review r1 fold".

/// The no-fingerprints 2-of-3 whose seats share one origin path (an
/// `upgrade`-issued card's md1 paths): its plates, without origin
/// fingerprints, are an undecided group; seat @1's is another family's.
fn shared_foreign() -> (Fx, Vec<String>) {
    let mut fx = Fx::new(MULTI).no_fingerprints();
    fx.shared_path = true;
    let stranger = other(1, "jf6-other-family");
    let plates = vec![
        fx.plate_of(0, &fx.owners[0].clone(), false, None),
        fx.plate_of(1, &stranger, false, None),
        fx.plate_of(2, &fx.owners[2].clone(), false, None),
    ];
    (fx, plates)
}

/// `@0=P0 @1=F1 @2=P2`.
fn bound(p: &[String]) -> Vec<String> {
    p.iter()
        .enumerate()
        .map(|(i, x)| format!("@{i}={x}"))
        .collect()
}

/// Each seat's "filled by" line on `shared_foreign`'s card, bound in order.
fn shared_filled(fx: &Fx) -> Vec<String> {
    vec![
        filled(0, "plate 1", &fsc(fx, 0)),
        filled(1, "plate 2", &fsc(fx, 1)),
        filled(2, "plate 3", &fsc(fx, 2)),
    ]
}

#[test]
fn jf6_s50r1_i1_for_spend_bindings_are_filled_never_confirmed() {
    // Review r1 I-1: `member --for-spend` with `@i=` bindings on an
    // undecided group of untied seats reported "confirmed by plate k".
    let (fx, p) = shared_foreign();
    let b = bound(&p);
    let o = mr(&hand(
        "member",
        &fx,
        &["--keys", &b[0], &b[1], &b[2], "--for-spend"],
    ));
    code(&o, 0);
    for l in shared_filled(&fx) {
        has(&o, &l);
    }
    lacks(&o, "confirmed by");
}

#[test]
fn jf6_s50r1_i1_export_bindings_are_filled_never_confirmed() {
    let (fx, p) = shared_foreign();
    let b = bound(&p);
    let o = export_tip(&fx, &["--keys", &b[0], &b[1], &b[2]]);
    code(&o, 0);
    has(&o, "bound: @0=plate 1, @1=plate 2, @2=plate 3");
    for l in shared_filled(&fx) {
        has(&o, &l);
    }
    lacks(&o, "confirmed by");
}

#[test]
fn jf6_s50r1_i1_seat_check_at_a_bound_seat_ties_or_refuses() {
    // A matching value at a bound seat ties it; a differing one is refused,
    // in both verbs.
    let (fx, p) = shared_foreign();
    let b = bound(&p);
    let right = value(1, &fsc(&fx, 1));
    let wrong = value(1, &fx.sc(1));
    let tail = "; or leave the value out: this verb runs without it";
    for v in [&right, &wrong] {
        let ok = v == &right;
        let runs = [
            mr(&hand(
                "member",
                &fx,
                &[
                    "--keys",
                    &b[0],
                    &b[1],
                    &b[2],
                    "--for-spend",
                    "--seat-check",
                    v,
                ],
            )),
            export_tip(&fx, &["--keys", &b[0], &b[1], &b[2], "--seat-check", v]),
        ];
        for o in runs {
            if ok {
                code(&o, 0);
                has(&o, &tied(1, "plate 2"));
                has(&o, &filled(0, "plate 1", &fsc(&fx, 0)));
                lacks(&o, "confirmed by");
            } else {
                code(&o, 1);
                has(
                    &o,
                    &format!(
                        "seat @1: plate 2 has {}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (and the plate against its label){tail}",
                        fsc(&fx, 1)
                    ),
                );
            }
        }
    }
}

#[test]
fn jf6_s50r1_i1_binding_over_a_seed_seat_is_filled() {
    // A bound plate that replaces a given seed's fill is untied: the seed no
    // longer derives the seat's key.
    // Seat @0: its owner's plate and another family's with another stub,
    // set aside as surplus; the seed agrees with the owner's plate, and the
    // binding seats the other.
    let (fx, p) = nofp_foreign();
    let stranger = other(0, "jf6-other-family");
    let f0 = fx.plate_of(0, &stranger, false, Some([1, 2, 3, 4]));
    let f0x = stranger
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(0), fx.network)
        .expect("xpub");
    let k0 = format!("@0={f0}");
    let s = fx.ms1(0);
    let o = export_tip(&fx, &["--seeds", &s, "--keys", &p[0], &k0, &p[1], &p[2]]);
    has(&o, "bound: @0=plate 2");
    has(
        &o,
        &filled(
            0,
            "plate 2",
            &fx.sc_with(0, &[(0, f0x), (1, stranger_x(&fx, 1))]),
        ),
    );
    lacks(&o, "seat @0: confirmed by");
}

#[test]
fn jf6_s50r1_i1_member_and_address_with_bindings_refuse_untied() {
    // `member` and `address` without `--for-spend`: bindings never seat an
    // untied seat past its refusal, and nothing reads "confirmed".
    let (fx, p) = shared_foreign();
    let b = bound(&p);
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--keys", &b[0], &b[1], &b[2]]));
        code(&o, 1);
        lacks(&o, "confirmed by");
        lacks(&o, "tb1");
    }
}

#[test]
fn jf6_s50r1_m1_verify_without_keys_checks_keyed_seats_values() {
    // Review r1 M-1: `verify` with no keys or seeds checks a value at a seat
    // the card keys against the card's xpub, as `export` does.
    let fx = Fx::new(MULTI).fully_keyed();
    let wrong = value(0, &nobody_sc());
    let o = mr(&verify(&fx, &["--seat-check", &wrong]));
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @0: the card's xpub has {}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (the card keys this seat: the value is wrong)",
            fx.sc(0)
        ),
    );
    lacks(&o, "nothing fills it");
    lacks(&o, "verify: passed");
    let right = value(0, &fx.sc(0));
    let o = mr(&verify(&fx, &["--seat-check", &right]));
    code(&o, 0);
    lacks(&o, "nothing fills it");
    has(&o, "verify: passed");
    // An unkeyed seat still checks nothing.
    let (fx, _) = nofp_foreign();
    let v = value(1, &fsc(&fx, 1));
    let o = mr(&verify(&fx, &["--seat-check", &v]));
    code(&o, 0);
    has(
        &o,
        "seat @1: nothing fills it, so `--seat-check` value 1 checks nothing",
    );
}

#[test]
fn jf6_s50r1_m2_try_seatings_prints_each_undecided_plates_check() {
    // Review r1 M-2: each undecided plate is printed, and a value at an
    // undecided seat is said to be at one. Amended by spec PR 59 (journeys
    // r7 R7-2, review r233 I-3): an undecided plate has a seat check only
    // once a seating places it, so its line gives none, and the values are
    // checked against each candidate seating, the differing ones dropped.
    let (fx, p) = shared_foreign();
    let v = value(1, &fsc(&fx, 1));
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--try-seatings",
            "--seat-check",
            &v,
        ],
    );
    code(&o, 0);
    let tail = "undecided (nothing on this card ties this key to this wallet)";
    for k in 1..=3 {
        has(&o, &format!("plate {k}: {tail}"));
    }
    lacks(&o, "plate 2: sc:");
    assert!(
        err(&o).contains("`--seat-check`: 5 of 6 candidate seatings dropped: a value differs"),
        "{}",
        all(&o)
    );
    lacks(&o, "checks nothing");
    // Without `--try-seatings` the lines print too.
    let o = export_tip(&fx, &["--keys", &p[0], &p[1], &p[2]]);
    has(&o, &format!("plate 2: {tail}"));
}

#[test]
fn jf6_s50r1_n1_seat_check_leading_zero_is_usage_error() {
    // Review r1 N-1: `@<i>` takes no leading zero.
    let (fx, _) = nofp_foreign();
    let v = format!("@01={}", fsc(&fx, 1));
    let o = mr(&verify(&fx, &["--seat-check", &v]));
    code(&o, 2);
    has(&o, SC_INVALID);
    has(&o, SC_FORM);
    assert!(!all(&o).contains(&v), "{}", all(&o));
    // `@0=` stays valid.
    let v = value(0, &fsc(&fx, 0));
    code(&mr(&verify(&fx, &["--seat-check", &v])), 0);
}

/// Spec §6 Jade: the closing checklist's registrations line.
const JADE_16_LINE: &str = "a Jade holds at most 16 registrations";

#[test]
fn jf6_s50r1_r1_tr_over_fifteen_keys_three_warnings_no_jade_16() {
    // The spec thread's ruling (1) on choice 32: a `tr()` set over 15 keys
    // with a tap leaf and a bare NUMS key prints all three warnings and no
    // registrations line.
    let keys: Vec<String> = (0..16).map(|i| format!("@{i}")).collect();
    let t = format!(
        "tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,multi_a(2,{}))",
        keys.join(",")
    );
    let o = c13::Cr::new(&t).run();
    code(&o, 0);
    has(&o, "Jade cannot register this set (more than 15 keys)");
    has(
        &o,
        "a bare NUMS internal key is not a BIP 388 key: Ledger and BitBox02 cannot register this policy; use `UNSPENDABLE(liana)`",
    );
    has(
        &o,
        "Jade cannot sign this set's tap leaves: use Jade only with a `wsh()` set",
    );
    lacks(&o, JADE_16_LINE);
}

#[test]
fn jf6_s50r1_r1_wsh_over_fifteen_keys_no_jade_16() {
    let keys: Vec<String> = (0..16).map(|i| format!("@{i}")).collect();
    let o = c13::Cr::new(&format!("wsh(multi(2,{}))", keys.join(","))).run();
    code(&o, 0);
    has(&o, "Jade cannot register this set (more than 15 keys)");
    lacks(&o, "Jade cannot register any member of this set");
    lacks(&o, JADE_16_LINE);
}

/// `up`'s arguments with its md1 given as `md encode --force-chunked`
/// mints it: md-codec's `split`, a chunk set of one string.
fn force_chunked(up: &c13b::Up) -> Vec<String> {
    let canonical = up.md1();
    assert_eq!(canonical.len(), 1, "{canonical:?}");
    let chunked = md_codec::chunk::split(&up.descriptor()).expect("chunks");
    assert_eq!(chunked.len(), 1, "{chunked:?}");
    assert_ne!(chunked, canonical);
    let mut a = up.args();
    a.splice(1..2, chunked);
    a
}

/// Spec §6 (build readings of PR 50, item 2): the keep line's chunking.
const THE_CHUNKING: &str = "it differs from your md1 card only in its bits (the chunking): either engraving re-mints the same card";

#[test]
fn jf6_s50r1_r2_force_chunked_md1_reads_the_chunking() {
    // The spec thread's ruling (2), spec PR 53: a short md1 given as `md
    // encode --force-chunked` mints it has the printed one-string md1's
    // bits and other strings. A Fingerprints TLV on every seat.
    let up = c13b::Up::new(c13b::OH);
    let o = mr(&force_chunked(&up));
    code(&o, 0);
    has(&o, THE_CHUNKING);
    lacks(&o, "its chunking");
    // The canonical string takes the general line alone.
    let o = up.run();
    code(&o, 0);
    lacks(&o, "it differs from your md1 card only in its bits");
}

#[test]
fn jf6_s50r1_r2_force_chunked_path_convention_md1_reads_the_chunking() {
    // The path convention written out keeps no path cause: P⁺ writes the
    // paths out the same way.
    let mut up = c13b::Up::new(c13b::OH);
    up.paths = c13b::Paths::Convention(Default::default());
    let o = mr(&force_chunked(&up));
    code(&o, 0);
    has(&o, THE_CHUNKING);
    // Unchunked: the general line (PR 50's Build impact (6)).
    let o = up.run();
    code(&o, 0);
    lacks(&o, "it differs from your md1 card only in its bits");
}

/// A creator holding the seeds of `n` seats, heir bob in executor mode on
/// the next seat with `helpers` helpers (the first, carol, his executor),
/// on a `--no-fingerprints` card unless `fps`: the run and its creator's
/// kit.
fn executor_run(n: usize, helpers: &[&str], fps: bool) -> (std::process::Output, Vec<String>) {
    let seats: Vec<String> = (0..n).map(|i| format!("@{i}")).collect();
    let t = format!(
        "wsh(or_d(multi(1,{}),and_v(v:pkh(@{n}),after(1260000))))",
        seats.join(",")
    );
    let letters: Vec<String> = (0..n)
        .map(|i| ((b'A' + i as u8) as char).to_string())
        .collect();
    let creator = format!("alice=creator:{}", letters.join(","));
    let heir = format!("bob=heir:{}", (b'A' + n as u8) as char);
    let mut roles = vec![creator, heir];
    roles.extend(helpers.iter().map(|h| format!("{h}=helper")));
    let roles: Vec<&str> = roles.iter().map(String::as_str).collect();
    let mut c = c13::Cr::new(&t).roles(&roles).with(&[
        "--delta-blocks",
        "52560",
        "--heir-card",
        "bob=executor:carol",
    ]);
    if !fps {
        c = c.with(&["--no-fingerprints"]);
        for i in 0..=n {
            c = c.with(&["--accept-typed-letter", &format!("@{i}")]);
        }
    }
    let o = c.run();
    code(&o, 0);
    let alice = kit_block(&o, "alice");
    (o, alice)
}

/// The `mk encode` line `create` prints for seat `i`'s plate in carol's kit.
fn carol_cmd(o: &std::process::Output, i: usize) -> String {
    let head = format!("kit mk1 plate for seat @{i}: ");
    c13::line_starting(o, &head)
        .trim_start_matches(head.as_str())
        .trim_end_matches(" (kit carol)")
        .to_owned()
}

/// The index of the line `want` in `kit` (trimmed).
fn line_at(kit: &[String], want: &str) -> usize {
    kit.iter()
        .position(|l| l.trim() == want)
        .unwrap_or_else(|| panic!("{want}\n{}", kit.join("\n")))
}

const PASSPHRASE_TAIL: &str = "which lets a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";

/// The executor lines of seats `0..n`, in seat order, then §1a's note
/// `note` once, right after them.
fn executor_lines_then(n: usize, note: &str) {
    let (o, alice) = executor_run(n, &["carol"], false);
    let mut prev = None;
    for i in 0..n {
        let at = line_at(
            &alice,
            &format!(
                "executor carol's kit holds the only mk1 plate of seat @{i}: if that kit is lost, mint another with {} and give it to executor carol",
                carol_cmd(&o, i)
            ),
        );
        if let Some(p) = prev {
            assert_eq!(at, p + 1, "{}", alice.join("\n"));
        }
        prev = Some(at);
    }
    let cmds: std::collections::BTreeSet<String> = (0..n).map(|i| carol_cmd(&o, i)).collect();
    assert_eq!(cmds.len(), n);
    let n_notes = alice.iter().filter(|l| l.contains(PASSPHRASE_TAIL)).count();
    assert_eq!(n_notes, 1, "{}", alice.join("\n"));
    assert_eq!(
        line_at(
            &alice,
            &format!("this kit's notes carry {note}, {PASSPHRASE_TAIL}")
        ),
        prev.unwrap() + 1,
        "{}",
        alice.join("\n")
    );
}

#[test]
fn jf6_s50r1_r3_executor_only_one_seat_note() {
    executor_lines_then(1, "seat @0's key (its `mk encode` line) beside its seed");
}

#[test]
fn jf6_s50r1_r3_executor_only_two_seats_one_line_each_then_the_note() {
    // The spec thread's ruling (3), spec PR 53: one line per seat, in seat
    // order, each with its own `mk encode` line; §1a's several-seat note.
    executor_lines_then(
        2,
        "the keys of seats @0 and @1 (their `mk encode` lines) beside the seeds that fill them",
    );
    // On a card with fingerprints: the lines, and no note.
    let (_, alice) = executor_run(2, &["carol"], true);
    assert!(
        alice
            .iter()
            .any(|l| l.contains("holds the only mk1 plate of seat @1"))
    );
    assert!(
        !alice.iter().any(|l| l.contains(PASSPHRASE_TAIL)),
        "{}",
        alice.join("\n")
    );
}

#[test]
fn jf6_s50r1_r3_executor_only_three_seats_one_line_each_then_the_note() {
    executor_lines_then(
        3,
        "the keys of seats @0, @1 and @2 (their `mk encode` lines) beside the seeds that fill them",
    );
}

#[test]
fn jf6_s50r1_r3_second_helper_no_line_and_no_note() {
    // A second helper's kit holds a plate of every seat: no seat's only
    // plate is the executor's.
    let (_, alice) = executor_run(2, &["carol", "dave"], false);
    assert!(
        !alice.iter().any(|l| l.contains("holds the only mk1 plate")),
        "{}",
        alice.join("\n")
    );
    assert!(
        !alice.iter().any(|l| l.contains(PASSPHRASE_TAIL)),
        "{}",
        alice.join("\n")
    );
}

// ---- Minors batch A (errata E56 "Minors batch A") ---------------------------
//
// The Minors R6-3, R6-4, R6-7, R6-9, R6-11, R6-12 and R6-13 of the journeys
// round 6 fix list, and the leftovers of the whole-diff review
// `agent-reports/whole-diff-mr-JF6-s50-r2.md`. Each test is one TRACE row of
// the table "Minors batch A".

/// The owner-heir card with a height deadline, the heir's key at seat @1.
const OH6: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// `a` as `mr` runs it, `--network testnet` included.
fn run_a(a: &[String]) -> std::process::Output {
    mr(a)
}

const TEST_NET_REMEDY: &str =
    "rerun with `--network signet`, `--network testnet` or `--network regtest`";

/// "keep `--network` as it is", the tail of the mixed-networks texts.
const KEEP_NETWORK: &str = "keep `--network` as it is";

// R6-3 ------------------------------------------------------------------------

#[test]
fn jf6_r6_3_create_mixed_networks_names_the_odd_key() {
    // J1 M-1, J6 F4: one key on the other coin type, the others on the run's
    // network: no "every key is at its seat's path on …" lead (a rerun with
    // `--network` would break the keys that fit); the odd key's line says so.
    let mut c = c13::Cr::preset("owner-heir");
    c.tip = (900_000, 1_749_571_767);
    let odd = c.path(1).replacen("/1'/", "/0'/", 1);
    c.key_path.insert(1, odd);
    let o = run_a(&c.args());
    code(&o, 2);
    let e = err(&o);
    assert!(!e.contains("every key is at its seat's path"), "{e}");
    assert!(!e.contains("rerun with `--network main`"), "{e}");
    assert!(
        e.contains(&format!(
            "seat @1: record 2 is at m/270028'/0'/1', not at this seat's path m/270028'/1'/1'; it is this seat's path on mainnet, while the other keys are on a test network: {KEEP_NETWORK}; {POINTER}"
        )),
        "{e}"
    );
    // The other way round: a mainnet run, one record on a test network's path.
    let mut m = c13::Cr::preset("owner-heir");
    m.network = Network::Main;
    m.tip = (900_000, 1_749_571_767);
    let odd = m.path(1).replacen("/0'/", "/1'/", 1);
    m.key_path.insert(1, odd);
    let o = run_a(&m.args());
    code(&o, 2);
    let e = err(&o);
    assert!(!e.contains("every key is at its seat's path"), "{e}");
    assert!(!e.contains(TEST_NET_REMEDY), "{e}");
    assert!(
        e.contains(&format!(
            "it is this seat's path on a test network, while the other keys are on mainnet: {KEEP_NETWORK}"
        )),
        "{e}"
    );
}

#[test]
fn jf6_r6_3_create_every_key_off_keeps_the_lead() {
    // Guard (R5-5, `jf5_5_create_other_coin_keys_say_rerun_with_network`): no
    // key at the run's network keeps the lead and its `--network` remedy.
    let mut c = c13::Cr::preset("owner-heir");
    c.tip = (900_000, 1_749_571_767);
    let mut a = c.args();
    let k = a.iter().position(|x| x == "--network").unwrap();
    a.drain(k..k + 2);
    let o = run_a(&a);
    code(&o, 2);
    // mr-batch-2 item 8 (spec §4 *Admission*): the lead names each branch's
    // tip and the re-export.
    has(
        &o,
        &format!(
            "every key is at its seat's path on a test network: if this card is for one, {TEST_NET_REMEDY} and that network's tip in `--height` and `--time`; if not, export each key again at the seat's path this line names for it; "
        ),
    );
    lacks(&o, KEEP_NETWORK);
}

/// The OH card on testnet and the plate of seat @1 on mainnet.
fn mixed_plates() -> (Fx, String, String) {
    let fx = Fx::new(OH6);
    let main = Fx::new(OH6).network(Network::Main);
    let (p0, odd) = (fx.plate(0), main.plate(1));
    (fx, p0, odd)
}

#[test]
fn jf6_r6_3_verify_mixed_plates_name_the_odd_key() {
    // J1 M-1: plate 1 seats @0 on testnet, plate 2 is seat @1's on mainnet:
    // "these plates are for mainnet; rerun with `--network main`" said
    // "these plates" of one plate and would have broken plate 1.
    let (fx, p0, odd) = mixed_plates();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &p0, &odd],
    ));
    code(&o, 2);
    let e = err(&o);
    let all = all(&o);
    assert!(
        e.contains(&format!(
            "warning: this plate is for mainnet, while the other keys are on a test network: {KEEP_NETWORK}, and export it again at the seat's path on a test network"
        )),
        "{all}"
    );
    assert!(!all.contains("these plates are for"), "{all}");
    assert!(!all.contains("rerun with `--network main`"), "{all}");
    // Spec PR 63 (9)(a): the set-aside line is folded into seat @1's note,
    // which names the plate.
    assert!(
        !all.contains("plate at m/270028'/0'/1': no seat of this card"),
        "{all}"
    );
    assert!(
        all.contains(&format!(
            "mr: seat @1, letter B: no seed and no plate given; plate 2 at m/270028'/0'/1' is this seat's path on mainnet, while the other keys are on a test network: {KEEP_NETWORK}, and export this seat's key again at m/270028'/1'/1'"
        )),
        "{all}"
    );
}

#[test]
fn jf6_r6_3_export_mixed_plates_name_the_odd_key() {
    // The library's own seating (`export`) names the odd key the same way.
    let (fx, p0, odd) = mixed_plates();
    let o = export_tip(&fx, &["--keys", &p0, &odd]);
    let all = all(&o);
    assert!(
        all.contains(&format!(
            "this plate is for mainnet, while the other keys are on a test network: {KEEP_NETWORK}, and export it again at the seat's path on a test network"
        )),
        "{all}"
    );
    assert!(!all.contains("these plates are for"), "{all}");
    assert!(!all.contains("rerun with `--network main`"), "{all}");
}

#[test]
fn jf6_r6_3_only_odd_keys_keep_the_spec_note() {
    // Guard (spec §7 L14059): when every key given is the other network's,
    // "these plates are for <network>; rerun with `--network …`" stands.
    let (fx, _, odd) = mixed_plates();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &odd],
    ));
    has(
        &o,
        "warning: these plates are for mainnet; rerun with `--network main`",
    );
    lacks(&o, KEEP_NETWORK);
}

// R6-4 ------------------------------------------------------------------------

/// The plate of seat @0 on testnet, `--seeds` for seat @1, on a run with no
/// `--network` (mainnet): the likeliest heir slip (J3 N-A).
fn slip_run(verb: &str) -> std::process::Output {
    let fx = Fx::new(OH6);
    let (s1, p0) = (fx.ms1(1), fx.plate(0));
    let mut a = args(verb, &fx.strings(), &[]);
    a.extend(tip_args());
    if verb == "member" {
        a.extend(["--epoch", "1", "--slot", "0", "--for-spend"].map(String::from));
    }
    a.extend(["--seeds", &s1, "--keys", &p0].map(String::from));
    mr(&a)
}

const COIN_NOTE_0: &str = "plate 1 at m/270028'/1'/0' is this seat's path on a test network: rerun with `--network signet`, `--network testnet` or `--network regtest`";

#[test]
fn jf6_r6_4_export_names_the_network_not_an_earlier_set() {
    let o = slip_run("export");
    let all = all(&o);
    assert!(all.contains(COIN_NOTE_0), "{all}");
    assert!(!all.contains("perhaps a plate of an earlier set"), "{all}");
}

#[test]
fn jf6_r6_4_for_spend_names_the_network_not_an_earlier_set() {
    let o = slip_run("member");
    code(&o, 2);
    let all = all(&o);
    // Re-pinned by JF8 Part E (spec PR 67 (4), ST-B2): `member --for-spend`
    // prints the rerun line, so the seat's note names the network once,
    // without its rerun tail.
    let place = COIN_NOTE_0.split(": rerun with ").next().expect("note");
    assert!(all.contains(place), "{all}");
    assert_eq!(
        all.matches("rerun with `--network signet`").count(),
        1,
        "{all}"
    );
    assert!(!all.contains("perhaps a plate of an earlier set"), "{all}");
}

#[test]
fn jf6_r6_4_verify_text_is_unchanged() {
    // Guard: `verify`'s per-seat refusal, the text the other verbs now share.
    let fx = Fx::new(OH6);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--seeds", &fx.ms1(1), "--keys", &fx.plate(0)],
    ));
    code(&o, 2);
    // Spec PR 63 (9)(a): beside `verify`'s rerun line the seat's note
    // drops its rerun tail.
    has(
        &o,
        "seat @0, letter A: no seed and no plate given; plate 1 at m/270028'/1'/0' is this seat's path on a test network\n",
    );
}

// R6-7 ------------------------------------------------------------------------

const ALPHABET: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// `s` with the character at `at` replaced by the next data character.
fn bump(s: &str, at: usize) -> String {
    let mut v: Vec<char> = s.chars().collect();
    let k = ALPHABET.find(v[at]).expect("data character");
    v[at] = ALPHABET.chars().nth((k + 1) % 32).unwrap();
    v.into_iter().collect()
}

/// `s` in groups of `n` characters, one shell word each.
fn words_of(s: &str, n: usize) -> Vec<String> {
    s.as_bytes()
        .chunks(n)
        .map(|c| std::str::from_utf8(c).unwrap().to_owned())
        .collect()
}

/// The two ways a string 1 is beyond correction: a character left out (the
/// commonest typing error), and five substituted.
fn damaged_ones(s1: &str) -> Vec<(&'static str, String)> {
    let mut left_out = s1.to_owned();
    left_out.remove(30);
    let five = [14usize, 22, 30, 40, 50]
        .iter()
        .fold(s1.to_owned(), |t, &at| bump(&t, at));
    vec![("one deletion", left_out), ("five substitutions", five)]
}

const STRING_ONE_NAMED: &str = "key 1, string 1 of 2: the mk1 checksum does not verify";

#[test]
fn jf6_r6_7_damaged_string_one_unquoted_groups_is_named_by_its_checksum() {
    // J7 M-1: unquoted in groups of 1 or 2, a string 1 beyond correction
    // swallowed string 2's `mk`, `1q`, … groups ("invalid HRP"); a `1` is
    // never a data character, so a value run spelling `mk1` starts string 2.
    let fx = Fx::new(OH6);
    let p0 = fx.plate(0);
    let (s1, s2) = p0.split_once(' ').expect("two strings");
    let p1 = fx.plate(1);
    for n in [1usize, 2] {
        for (name, damaged) in damaged_ones(s1) {
            let mut keys = words_of(&damaged, n);
            keys.extend(words_of(s2, n));
            keys.push(p1.clone());
            let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
            a.extend(keys);
            let o = mr(&a);
            code(&o, 2);
            let e = err(&o);
            assert!(e.contains(STRING_ONE_NAMED), "groups of {n}, {name}: {e}");
            assert!(!e.contains("invalid HRP"), "groups of {n}, {name}: {e}");
        }
    }
}

#[test]
fn jf6_r6_7_damaged_string_one_bound_groups_is_named_by_its_checksum() {
    // The bound form `@0=m k 1 q …`, and a second string 2 that also
    // verifies: the same text.
    let fx = Fx::new(OH6);
    let p0 = fx.plate(0);
    let (s1, s2) = p0.split_once(' ').expect("two strings");
    let p1 = fx.plate(1);
    for n in [1usize, 2] {
        for (name, damaged) in damaged_ones(s1) {
            let mut keys = words_of(&damaged, n);
            keys[0] = format!("@0={}", keys[0]);
            keys.extend(words_of(s2, n));
            keys.push(format!("@1={p1}"));
            let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
            a.extend(keys);
            let o = mr(&a);
            code(&o, 2);
            let e = err(&o);
            assert!(e.contains(STRING_ONE_NAMED), "groups of {n}, {name}: {e}");
            assert!(!e.contains("invalid HRP"), "groups of {n}, {name}: {e}");
        }
    }
}

#[test]
fn jf6_r6_7_intact_grouped_plates_still_read() {
    // Guard (R5-9): the lookahead starts string 2 only at `mk1`; an intact
    // plate in groups of 1 or 2, unquoted and bound, still passes.
    let fx = Fx::new(OH6);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    for n in [1usize, 2, 3, 4] {
        let mut keys: Vec<String> = Vec::new();
        for s in p0.split(' ') {
            keys.extend(words_of(s, n));
        }
        keys[0] = format!("@0={}", keys[0]);
        keys.push(format!("@1={p1}"));
        let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
        a.extend(keys);
        let o = mr(&a);
        assert_eq!(o.status.code(), Some(0), "groups of {n}: {}", all(&o));
    }
}

// R6-9 ------------------------------------------------------------------------

#[test]
fn jf6_r6_9_malformed_hot_family_values_exit_one() {
    // OWNER CHOICE (errata E56 R6-9): these values pass clap and are refused
    // by `mr` itself, which the manual's exit table files under 1 and spec
    // §7 "Input and output" (the closed list of exit 2) does not name; the
    // code stays, the manual's usage-error row is narrowed. A guard: it fails
    // on the day someone moves one of them to exit 2 without the spec.
    let base = |extra: &[&str]| {
        let c = c13::Cr::preset("owner-heir")
            .with(&["--delta-blocks", "52560"])
            .roles(&["alice=creator:A", "bob=heir:B"])
            .hot_seat(0)
            .seeds_of(&[0, 1])
            .with(&["--hot", "@0", "--hot-child", "A:24"])
            .with(extra);
        c.run_in("Alice's phone\n")
    };
    for (extra, flag) in [
        (
            &["--first-hot-child", "Z"][..],
            "`--first-hot-child` value 1",
        ),
        (
            &["--retire-child", "A/18/0"][..],
            "`--retire-child` value 1",
        ),
        (&["--hot-on", "12345"][..], "`--hot-on`"),
        (&["--compromised", "xyz"][..], "`--compromised`"),
        // Spec PR 55 (journeys round 6 fix-list items, item 1; review r223
        // M-5): the one value of the six the row did not test.
        (&["--bundle-account", "C:85:0"][..], "`--bundle-account`"),
    ] {
        let o = base(extra);
        assert_eq!(o.status.code(), Some(2), "{extra:?}: {}", all(&o));
        assert!(err(&o).contains(flag), "{extra:?}: {}", err(&o));
    }
    let c = c13::Cr::preset("owner-heir")
        .roles(&["alice=creator:A", "bob=heir:B"])
        .seeds_of(&[0, 1])
        .with(&["--hot-child", "Z:24"]);
    let o = c.run_in("");
    assert_eq!(o.status.code(), Some(2), "{}", all(&o));
    has(&o, "`--hot-child`: expected LETTER:12 or LETTER:24");
}

// R6-11 -----------------------------------------------------------------------

const OH_TIME: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";

fn time_fx() -> Fx {
    Fx::new(OH_TIME).axis(mr_codec::eval::EpochAxis {
        delta_height: None,
        delta_time: Some(15_778_800),
        anchor_height: None,
        anchor_time: None,
    })
}

/// `address` or `member` of member (12, 0) of the time card at time `t`.
fn time_hand(verb: &str, epoch: &str, t: &str) -> std::process::Output {
    let fx = time_fx();
    let s = format!("{},{}", fx.ms1(0), fx.ms1(1));
    let mut a = args(
        verb,
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--height",
            "1000000",
            "--time",
            t,
            "--epoch",
            epoch,
            "--slot",
            "0",
            "--seeds",
            &s,
        ],
    );
    if verb == "address" {
        a.extend(["--index", "0"].map(String::from));
    }
    mr(&a)
}

#[test]
fn jf6_r6_11_ended_slot_refusal_names_no_current_line() {
    // J5 M1: the slot has ended (its last epoch's deadline is before the tip
    // or closer than `--min-lead`): `mr current` refuses the same slot, so
    // the refusal prints `current`'s own ended-slot text instead.
    let past = mr_codec::tip::format_date(2_139_345_600);
    for verb in ["address", "member"] {
        let o = time_hand(verb, "12", "2150000000");
        code(&o, 8);
        let e = err(&o);
        // Re-pinned by JF8 Part E (spec PR 67 (11)): the line reads "`mr
        // current` offers no epoch …"; no `mr current` command is printed.
        assert!(!e.contains("from `mr current "), "{verb}: {e}");
        assert!(
            !e.contains("FIXED or ETERNAL is not stored on this card:"),
            "{verb}: {e}"
        );
        assert!(
            // Re-pinned by JF8 Part E (spec PR 67 (11), ST-B9).
            e.contains("`mr current` offers no epoch of slot 0: every time lock of this set is before the tip; the set's time members ended 2038-01-19, §5; move the funds to a new set on new origin paths"),
            "{verb}: {e}"
        );
        // Closer than --min-lead: the slot ends within it.
        let o = time_hand(verb, "12", "2139000000");
        code(&o, 8);
        let e = err(&o);
        // Re-pinned by JF8 Part E (spec PR 67 (11)): the line reads "`mr
        // current` offers no epoch …"; no `mr current` command is printed.
        assert!(!e.contains("from `mr current "), "{verb}: {e}");
        assert!(
            e.contains(&format!(
                "`mr current` offers no epoch of slot 0: this slot ends at {past}; move to a new set on new origin paths, §4"
            )),
            "{verb}: {e}"
        );
    }
}

#[test]
fn jf6_r6_11_receivable_slot_keeps_the_current_line() {
    // Guard (R4-22): a refused epoch of a slot with a receivable epoch left
    // still points to `mr current`, which answers.
    for verb in ["address", "member"] {
        let o = time_hand(verb, "0", "1960000000");
        code(&o, 8);
        let query = crate::advice_runs::printed_current(&o, "30d", None);
        has(&query, "slot 0: epoch 1");
        let e = err(&o);
        assert!(e.contains("deadline: time "), "{verb}: {e}");
        assert!(
            e.contains("to hand out a member of this slot, take its epoch from `mr current "),
            "{verb}: {e}"
        );
        // Re-pinned by JF8 Part E (spec PR 67 (11), review r260 N-3).
        assert!(!e.contains("offers no epoch"), "{verb}: {e}");
        assert!(!e.contains("can be handed out"), "{verb}: {e}");
    }
}

// R6-12 -----------------------------------------------------------------------

const TWO_OF_THREE_HEIR6: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))";

/// Seed of seat `seed`, the plates of the others, `member --for-spend`.
fn recipe_of(seed: u8) -> String {
    let fx = Fx::new(TWO_OF_THREE_HEIR6);
    let mut a = args(
        "member",
        &fx.strings(),
        &["--network", "testnet", "--epoch", "0", "--slot", "0"],
    );
    a.extend(tip_args());
    a.extend(["--seeds".to_owned(), fx.ms1(seed), "--keys".to_owned()]);
    a.extend((0..4).filter(|i| *i != seed).map(|i| fx.plate(i)));
    a.push("--for-spend".to_owned());
    let o = mr(&a);
    code(&o, 0);
    err(&o).replace("\r\n", "\n")
}

#[test]
fn jf6_r6_12_partial_signer_is_told_to_build_the_psbt_and_cosign() {
    // J4 M2: a co-signer's own path was labelled "skip it, or add the keys it
    // needs"; he cannot add keys to this run, he builds the PSBT here and the
    // other signers sign it in step (4).
    let e = recipe_of(1);
    let line = e
        .lines()
        .find(|l| l.starts_with("  the 2 of @0, @1, @2 path: "))
        .unwrap_or_else(|| panic!("{e}"));
    assert!(
        line.ends_with(
            "(your seeds give 1 of the 2 signatures it needs; the rest: @0 or @2; build its PSBT here and have the other signers sign it in step (4))"
        ),
        "{line}"
    );
}

#[test]
fn jf6_r6_12_a_path_the_run_gives_no_signature_to_keeps_skip_it() {
    // Guard: the heir's @3 path, which a co-signer's seed gives no signature
    // to, keeps "skip it, or add the keys it needs".
    let e = recipe_of(1);
    let line = e
        .lines()
        .find(|l| l.starts_with("  the @3 path: "))
        .unwrap_or_else(|| panic!("{e}"));
    assert!(
        line.ends_with(
            "(nothing you gave signs it: it needs @3; skip it, or add the keys it needs)"
        ),
        "{line}"
    );
}

// R6-13 -----------------------------------------------------------------------

/// Seat `i`'s record at `path`.
fn record_at6(fx: &Fx, i: u8, path: &str) -> String {
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    let p: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&p, fx.network).expect("xpub");
    format!(
        "[{}/{}]{xpub}",
        seed.master_fingerprint(),
        path.trim_start_matches("m/")
    )
}

#[test]
fn jf6_r6_13_prerelease_record_in_member_and_address_says_plate() {
    // J4 M1: the 499' record note said "give that record" where a record
    // never supplies a key; it says what the earlier-set note says.
    let fx = Fx::new(OH6);
    let (p0, rec) = (fx.plate(0), record_at6(&fx, 1, "m/499'/1'/1'"));
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--keys", &p0, &rec]));
        code(&o, 2);
        let e = err(&o);
        assert!(
            e.contains("record 2 is a record of a pre-release build (purpose 499'): its path m/499'/1'/1' is seat @1's, but this release's paths begin 270028'; re-mint this seat's plate with the `mk encode` line `mr create` prints for this seat (m/270028'/1'/1'), and give that plate (a record only confirms a seed here)"),
            "{verb}: {e}"
        );
        assert!(!e.contains("give that record"), "{verb}: {e}");
    }
}

#[test]
fn jf6_r6_13_prerelease_record_in_verify_keeps_the_record_text() {
    // Guard (`jf5_q3r1_m6_record_at_499_is_told_to_export_again`): `verify`
    // takes a record as a key.
    let fx = Fx::new(OH6);
    let (p0, rec) = (fx.plate(0), record_at6(&fx, 1, "m/499'/1'/1'"));
    let o = mr(&verify(&fx, &["--keys", &p0, &rec]));
    code(&o, 2);
    has(
        &o,
        "export the key again at m/270028'/1'/1' and give that record",
    );
}

// Review JF6 s50 r2 -------------------------------------------------------------

#[test]
fn jf6_s50r2_m1_undecided_seat_check_has_no_compare_tail_without_plate_lines() {
    // Review r2 M-1: the warning says to compare with the undecided plates'
    // seat checks only when those lines are printed. Amended by errata E57
    // (journeys r7 R7-1): on a card whose seats declare fingerprints the
    // seats are untied-possible too, so the lines are printed. Amended by
    // spec PR 59 (journeys r7 R7-2): the lines give no seat check, and a
    // value at an undecided seat is checked against each candidate seating,
    // not warned of.
    let mut fx = Fx::new(MULTI);
    fx.shared_path = true;
    let owners = fx.owners.clone();
    let p: Vec<String> = (0..3u8)
        .map(|i| fx.plate_of(i, &owners[usize::from(i)], false, None))
        .collect();
    let v = value(1, &fx.sc(1));
    let o = export_tip(
        &fx,
        &[
            "--keys",
            &p[0],
            &p[1],
            &p[2],
            "--try-seatings",
            "--seat-check",
            &v,
        ],
    );
    code(&o, 0);
    let e = err(&o);
    assert!(
        out(&o).contains("undecided (nothing on this card ties this key to this wallet)"),
        "{}",
        all(&o)
    );
    assert!(
        e.contains("`--seat-check`: 5 of 6 candidate seatings dropped: a value differs"),
        "{e}"
    );
    assert!(!e.contains("checks nothing"), "{e}");
}

// ---- Nits batch B (errata E56 "Nits batch B") -------------------------------
//
// The Nits of the journeys round 6 fix list that the spec PR 50 build and
// Minors batch A left open (J1 N-1, N-2, J3 N-C, J4 N1, N2, J5 N2, N3, the
// carried r5 N1, N2, J6 F6, J7 N-1, N-2, N-4, N-5, N-6) and the manual's
// usage-line item. Each test is one TRACE row of the table "Nits batch B".

/// `mr <verb> <card> …` with the tip, `--epoch 0 --slot 0` and `--index 0`
/// as the verb needs, on testnet.
fn run_nb(verb: &str, card: &[String], tail: &[&str]) -> std::process::Output {
    let mut v = vec!["--network".to_owned(), "testnet".to_owned()];
    if verb == "member" || verb == "address" {
        v.extend(["--epoch", "0", "--slot", "0"].map(str::to_owned));
        v.extend(tip_args());
    }
    if verb == "address" {
        v.extend(["--index", "0"].map(str::to_owned));
    }
    v.extend(tail.iter().map(|s| (*s).to_owned()));
    let r: Vec<&str> = v.iter().map(String::as_str).collect();
    mr(&args(verb, card, &r))
}

/// A plate of seat `i` of `c` at `path` on `card`'s stub, with fingerprint
/// `fp` (hex) when given.
fn plate_nb(card: &[String], c: &c13::Cr, i: u32, path: &str, fp: Option<&str>) -> String {
    use std::str::FromStr;
    let cd = mr_codec::chunked::decode_strings(card, Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let seed = c.owners[i as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let fp = fp.map(|f| bitcoin::bip32::Fingerprint::from_str(f).expect("fp"));
    let kc = mk_codec::KeyCard::new(vec![stub], fp, path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// The owner-heir card with both seats at round 1, and the round-0 plates
/// of both on its stub.
fn both_earlier() -> (Vec<String>, String, String) {
    let old = c13::Cr::preset("owner-heir");
    let mut new = c13::Cr::preset("owner-heir");
    new.rounds.insert(0, 1);
    new.rounds.insert(1, 1);
    let o = new.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let p0 = plate_nb(&card, &old, 0, &old.path(0), Some(&old.record(0)[1..9]));
    let p1 = plate_nb(&card, &old, 1, &old.path(1), Some(&old.record(1)[1..9]));
    (card, p0, p1)
}

#[test]
fn jf6_n_j1_n1_missing_seat_notes_stay_with_their_seat() {
    // J1 N-1: seat @1's earlier-set note sat inside seat @0's sentence.
    let (card, p0, p1) = both_earlier();
    for verb in ["address", "member"] {
        let o = run_nb(verb, &card, &["--keys", &p0, &p1]);
        code(&o, 2);
        let e = err(&o);
        let (head, tail) = e.split_once("missing too").expect("missing too");
        assert!(head.contains("plate 1 is a plate of an earlier set"), "{e}");
        assert!(
            !head.contains("plate 2 is a plate of an earlier set"),
            "{e}"
        );
        assert!(
            tail.starts_with("; plate 2 is a plate of an earlier set: its path m/270028'/1'/1' is seat @1's in round 0"),
            "{e}"
        );
        assert!(head.ends_with("(seat @1 (letter B) is "), "{e}");
    }
}

#[test]
fn jf6_n_j1_n2_dropped_character_names_the_typed_length() {
    // J1 N-2: a string with a character left out: `verify` pointed at
    // `mr repair`, which cannot fix it, and gave no length to count against.
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    let mut card = c13::card_strings(&o);
    let last = card.len() - 1;
    let s = card[last].clone();
    card[last] = format!("{}{}", &s[..20], &s[21..]);
    let n = card[last].chars().count();
    let o = run_nb("verify", &card, &[]);
    code(&o, 2);
    has(
        &o,
        &format!(
            "the string has {n} characters, `mr1` included: a character left out or added fails the checksum and `mr repair` cannot correct it, so count the engraved characters and compare them with {n}, and with the card length on your kit notes' digest line, where it has one (the `card length` line `mr create` or `mr upgrade` printed)"
        ),
    );
}

#[test]
fn jf6_n_j3_nc_seat_map_names_the_hot_child_not_seed_zero() {
    // J3 N-C: "seed 0, which derives its key": a hot child has no input
    // position.
    let o = hot_card()
        .with(&["--first-hot-child", "A", "--seat-map", "D,B"])
        .run_in(DEVICE);
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("seat 0: `--seat-map` says letter D, but child 24/0 of seed 1, which derives its key, has letter "),
        "{e}"
    );
    assert!(!e.contains("seed 0"), "{e}");
}

#[test]
fn jf6_n_j4_n1_for_spend_unchecked_seed_gets_the_address_style_warning() {
    // J4 N1: `member --for-spend` with a seed nothing on a no-fingerprints
    // card checks printed a bare "seat @1: unconfirmed".
    let fx = Fx::new(MULTI).no_fingerprints();
    let (s1, p0, p2) = (fx.ms1(1), fx.plate(0), fx.plate(2));
    let o = mr(&hand(
        "member",
        &fx,
        &["--for-spend", "--seeds", &s1, "--keys", &p0, &p2],
    ));
    code(&o, 0);
    has(&o, "seat @1: unconfirmed");
    has(
        &o,
        "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS)",
    );
}

#[test]
fn jf6_n_j4_n2_seat_lines_file_without_a_line_says_why() {
    // J4 N2: an existing file with no "seat key:" line gave a bare "no
    // seat-key line given".
    let fx = Fx::new(MULTI);
    let f = scratch(
        "jf6_n_kit_without_lines.txt",
        "this kit has notes\nbut no seat key\n",
    );
    let o = mr(&args(
        "verify",
        &[],
        &[
            "--network",
            "testnet",
            "--seeds",
            &fx.ms1(1),
            "--seat-lines",
            &f,
        ],
    ));
    code(&o, 2);
    has(
        &o,
        "no seat-key line given: the file `--seat-lines` names holds no line that begins \"seat key:\"; only a sealed or executor-mode heir's kit notes carry them: with the card, check a seed with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THEIR_SEEDS)",
    );
}

#[test]
fn jf6_n_j5_n2_two_keyless_md1s_on_one_path_get_two_names() {
    // J5 N2: two keyless md1s on one path that differ in their fingerprints
    // shared one name, also the upgraded md1's template id.
    let mut a = c13b::Up::new(c13::OH);
    a.paths = c13b::Paths::Shared;
    let mut b = a.clone();
    b.md1_fps = false;
    let mut c = c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"]);
    c.sibling = vec![
        "--sibling".into(),
        a.md1().join(" "),
        "--sibling".into(),
        b.md1().join(" "),
    ];
    let o = c.run();
    code(&o, 0);
    let t = all(&o).replace("\r\n", "\n");
    let named: std::collections::BTreeSet<&str> = t
        .lines()
        .filter(|l| l.starts_with("md1 ") && l.contains(" given on other origin paths"))
        .filter_map(|l| l.split(" given on other origin paths").next())
        .collect();
    assert_eq!(named.len(), 2, "two names expected in:\n{t}");
    assert!(
        named.iter().any(|n| n.ends_with("(the --sibling value 1)"))
            && named.iter().any(|n| n.ends_with("(the --sibling value 2)")),
        "{named:?}"
    );
}

#[test]
fn jf6_n_j5_n2_md1_mark_names_the_md1_card_not_set_lines() {
    // J5 N2: "mark the old ones" of an md1 kit, which has no set-id or
    // digest lines to mark.
    let mut a = c13b::Up::new(c13::OH);
    a.paths = c13b::Paths::Shared;
    let mut c = c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"]);
    c.sibling = vec!["--sibling".into(), a.md1().join(" ")];
    let o = c.run();
    code(&o, 0);
    let t = all(&o).replace("\r\n", "\n");
    let line = t
        .lines()
        .find(|l| l.contains("write the new set id and digest lines"))
        .expect("the every-kit line");
    assert!(!line.contains("mark the old ones"), "{line}");
    assert!(
        line.contains(
            "write the new set id and digest lines, and mark the old md1 card \"old md1 "
        ),
        "{line}"
    );
    assert!(line.ends_with("\" while the old card stays"), "{line}");
}

#[test]
fn jf6_n_j5_n3_export_epochs_with_time_is_a_usage_error() {
    // J5 N3: `export --epochs a..b --time T` ignored `--time` (rc 0).
    let fx = Fx::new(MULTI);
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    for mode in [["--epochs", "0..1"], ["--exhaustive", "--exhaustive"]] {
        let mut rest = vec![
            "--network",
            "testnet",
            "--keys",
            &p0,
            &p1,
            &p2,
            "--time",
            "1",
        ];
        rest.extend_from_slice(if mode[0] == "--epochs" {
            &mode
        } else {
            &mode[..1]
        });
        let o = mr(&args("export", &fx.strings(), &rest));
        code(&o, 64);
        has(&o, "--time");
    }
}

/// A keyed 2-of-3 whose seats share one origin path, and seat @1's plate.
fn shared_keyed() -> (Fx, Vec<String>) {
    let mut fx = Fx::new(MULTI);
    fx.shared_path = true;
    let fx = fx.keyed(&[0, 1, 2]);
    let p = vec![fx.plate(0), fx.plate(1), fx.plate(2)];
    (fx, p)
}

#[test]
fn jf6_n_j5_r5n1_export_keyed_swap_says_whose_key_it_is() {
    // J5 r5 N1: `export` on a keyed card with `@0=<plate of @1>` said "set
    // aside"; `verify` says plate 1 is exactly seat @1's key.
    let (fx, p) = shared_keyed();
    let b0 = format!("@0={}", p[1]);
    // The plate is given once: given twice, as bound and unbound, it is the
    // same key twice, which every card refuses (journeys r8 R8-22).
    let o = export_tip(&fx, &["--keys", &b0, &p[2]]);
    has(
        &o,
        "seat 0: the card carries its xpub, and plate 1 is not it: plate 1 is exactly seat @1's key (the card's xpub there): bind it `@1=`: set aside, not seated",
    );
    lacks(&o, "plate 1 derives another");
}

#[test]
fn jf6_n_j5_r5n2_upgrade_keyed_swap_says_whose_key_it_is() {
    // J5 r5 N2: `upgrade` keyed `@0=<plate of @1>` did not say that plate 1
    // is seat @1's key.
    let mut u = c13b::Up::new(c13::OH);
    u.paths = c13b::Paths::Shared;
    u.keyed = vec![0, 1];
    u.keys_for_keyed = vec![0];
    let r1 = u.record(1);
    u.record_over.insert(0, r1);
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "the md1 card carries this seat's xpub, and record 1 is not it: record 1 is exactly seat @1's key (the md1 card's xpub there): bind it `@1=`; `upgrade` keeps the md1's keys",
    );
}

#[test]
fn jf6_n_j6_f6_history_flag_values_are_refused_before_the_passphrase() {
    // J6 F6: `create` asked for the passphrase (stdin) before refusing a
    // mistyped `--hot-on` or `--compromised`.
    for (flag, value, want) in [
        (
            "--compromised",
            "deadbeef",
            "`--compromised deadbeef` names a card that is not given",
        ),
        (
            "--hot-on",
            "deadbeef",
            "`--hot-on deadbeef` names a card that is not given",
        ),
        (
            "--hot-on",
            "12345",
            "not a set id (16 hex digits) or its 32-bit prefix (8)",
        ),
    ] {
        let o = hot_card()
            .with(&["--passphrase", "1=-", flag, value])
            .run_in("pw\npw\n");
        code(&o, 2);
        let e = err(&o);
        assert!(e.contains(want), "{flag} {value}: {e}");
        assert!(!e.contains("type it again"), "{e}");
    }
}

#[test]
fn jf6_n_j6_hot_without_the_at_reads_as_the_seat() {
    // J6 (manual item): `--hot 0` is `--hot @0` (spec §7 `create`: the flags
    // whose value is one seat take it without its "@"); the manual says so.
    let a = hot_card().with(&["--first-hot-child", "A"]).args();
    let k = a.iter().position(|x| x == "--hot").expect("--hot");
    let mut bare = a.clone();
    bare[k + 1] = "0".into();
    let (x, y) = (
        c13::run_with_stdin(&a, DEVICE),
        c13::run_with_stdin(&bare, DEVICE),
    );
    code(&x, 0);
    code(&y, 0);
    assert_eq!(out(&x), out(&y));
}

#[test]
fn jf6_n_j7_n1_repair_numbering_note_does_not_name_repair() {
    // J7 N-1: inside `mr repair`: "(strings count from 0, as in `mr repair`)".
    let o = c13::Cr::preset("3of5-2heirs")
        .with(&["--delta-blocks", "52560"])
        .run();
    let mut card = c13::card_strings(&o);
    assert!(card.len() >= 2, "a chunked card");
    let s = card[1].clone();
    card[1] = format!("{}{}", &s[..20], &s[21..]);
    let o = mr(&args("repair", &card, &["--network", "testnet"]));
    let e = err(&o);
    assert!(e.contains("string 1 (strings count from 0)"), "{e}");
    assert!(!e.contains("as in `mr repair`"), "{e}");
    // The other verbs keep the pointer.
    let o = run_nb("verify", &card, &[]);
    has(&o, "string 1 (strings count from 0, as in `mr repair`)");
}

#[test]
fn jf6_n_j7_n2_export_seed_against_its_plate_says_it_signs_nothing() {
    // J7 N-2: `export`'s warning lacked `--for-spend`'s "wrong seed or
    // wrong passphrase?" clause.
    let fx = Fx::new(MULTI);
    let wrong = ms1_of(&other(1, "jf6-n-passphrase"));
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let o = export_tip(&fx, &["--seeds", &wrong, "--keys", &p0, &p1, &p2]);
    has(
        &o,
        "give different keys: the plate fills the seat; seed 1 signs nothing here: a wrong seed or a wrong passphrase?",
    );
}

#[test]
fn jf6_n_j7_n4_missing_seat_remedy_names_the_executor_kit() {
    // J7 N-4: "kits that do not hold seat @0's seed hold its mk1 plate" is
    // false for an executor-mode heir's kit.
    let fx = Fx::new(MULTI);
    let (p1, p2) = (fx.plate(1), fx.plate(2));
    let o = export_tip(&fx, &["--keys", &p1, &p2]);
    code(&o, 2);
    has(
        &o,
        "ask for a copy (an executor-mode heir's kit holds none: its executor's kit does)",
    );
}

#[test]
fn jf6_n_j7_n5_mixed_case_string_names_the_next_step() {
    // J7 N-5: the mixed-case refusal had no next step.
    let o = c13::Cr::preset("owner-heir").run();
    let mut card = c13::card_strings(&o);
    let s = card[0].clone();
    let at = 3 + s[3..]
        .find(|c: char| c.is_ascii_alphabetic())
        .expect("a letter");
    card[0] = format!("{}{}{}", &s[..at], s[at..=at].to_uppercase(), &s[at + 1..]);
    let o = run_nb("verify", &card, &[]);
    code(&o, 2);
    has(
        &o,
        "the string mixes upper and lower case (BIP 173 forbids mixed case): type it again in one case (all lower case, as `mr create` prints it)",
    );
}

#[test]
fn jf6_n_j7_n6_repair_of_the_truncated_purpose_says_to_remint() {
    // J7 N-6: `repair` of the truncated-purpose vector still said "check it
    // character by character".
    let o = mr(&[
        "repair",
        "mr1pq2zpq84ga6e53g7svadfm",
        "--network",
        "testnet",
    ]);
    let e = err(&o);
    assert!(
        e.contains("the card header ends inside its purpose number field"),
        "{e}"
    );
    assert!(e.contains("re-mint it with this release"), "{e}");
    assert!(!e.contains("character by character"), "{e}");
}

#[test]
fn jf6_n_usage_line_lists_no_flag_the_run_gave() {
    // The manual's usage-line item: a missing-argument error listed
    // `--network <NETWORK> --seeds <seeds>...` as required.
    let o = mr(&["verify", "--network", "testnet", "--seeds", "x"]);
    code(&o, 64);
    let e = err(&o);
    assert!(e.contains("Usage: mr verify [OPTIONS] [mr1]..."), "{e}");
    assert!(!e.contains("--network <NETWORK>"), "{e}");
    assert!(!e.contains("--seeds <seeds>"), "{e}");
}

// ---- Spec PR 55 build (journeys round 6 fix-list items 3, 4 and 7) --------
//
// Spec PR 55's Build impact (`design/SPEC_refugium_mr1.md`, "Journeys round
// 6 fix-list items (E56 choices 39, 45, 46 and 48)"). Each test is one TRACE
// row of the table "Spec PR 55 build".

/// The words after "card length: " for `strings`, as spec §3 *Card length*
/// gives them, computed here from the strings themselves.
fn length_words(strings: &[String]) -> String {
    let lens: Vec<usize> = strings.iter().map(|s| s.chars().count()).collect();
    let n: usize = lens.iter().sum();
    let grouped = {
        let d = n.to_string();
        let mut g = String::new();
        for (i, c) in d.chars().enumerate() {
            if i > 0 && (d.len() - i) % 3 == 0 {
                g.push(',');
            }
            g.push(c);
        }
        g
    };
    if lens.len() == 1 {
        return format!("{grouped} characters, `mr1` included, in 1 string");
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for l in &lens {
        match runs.last_mut() {
            Some((c, len)) if len == l => *c += 1,
            _ => runs.push((1, *l)),
        }
    }
    let runs: Vec<String> = runs.iter().map(|(c, l)| format!("{c} of {l}")).collect();
    let list = match runs.as_slice() {
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
        [] => String::new(),
    };
    format!(
        "{grouped} characters, `mr1` included, in {} chunks: {list}",
        lens.len()
    )
}

/// Every kit digest line of a `create` or `upgrade` run (both forms).
fn digest_lines(o: &std::process::Output) -> Vec<String> {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::trim)
        .filter(|l| {
            l.starts_with("card digest ")
                && (l.contains(": this kit must hold the engraving")
                    || l.contains(": the card with this digest is with executor"))
        })
        .map(str::to_owned)
        .collect()
}

/// The run's "card length: " line, whole.
fn length_line(o: &std::process::Output) -> String {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .find(|l| l.starts_with("card length: "))
        .unwrap_or_else(|| panic!("no card length line:\n{}", all(o)))
        .to_owned()
}

/// Checks a run's card length line and every kit's digest line against its
/// card's strings; returns the words.
#[track_caller]
fn check_lengths(o: &std::process::Output, kits: usize) -> String {
    let card = c13::card_strings(o);
    let words = length_words(&card);
    assert_eq!(
        length_line(o),
        format!("card length: {words}"),
        "{}",
        all(o)
    );
    let d = digest_lines(o);
    assert_eq!(d.len(), kits, "{}", all(o));
    for l in &d {
        assert!(
            l.ends_with(&format!("; card length: {words}")),
            "{l}\n{}",
            all(o)
        );
    }
    words
}

#[test]
fn jf6_s55_3_one_string_card_length_and_kit_lines() {
    // Item 3: "card length: <n> characters, `mr1` included, in 1 string" (was
    // "<n> symbols in 1 string"), and every kit's digest line ends with it.
    let o = c13::Cr::preset("owner-heir")
        .roles(&["alice=creator:A,B", "bob=heir:B", "carol=helper"])
        .run();
    code(&o, 0);
    let w = check_lengths(&o, 3);
    assert!(
        w.ends_with(" characters, `mr1` included, in 1 string"),
        "{w}"
    );
}

#[test]
fn jf6_s55_3_chunked_card_length_gives_the_runs() {
    // Item 3: a chunked card's line gains ": <runs>", each chunk's length in
    // chunk-index order.
    let o = c13::Cr::preset("3of5-2heirs").run();
    code(&o, 0);
    let w = check_lengths(&o, 1);
    let card = c13::card_strings(&o);
    assert!(card.len() >= 2, "{}", all(&o));
    assert!(w.contains(&format!(" in {} chunks: ", card.len())), "{w}");
}

#[test]
fn jf6_s55_3_executor_heir_digest_line_carries_the_length() {
    // Item 3: the executor-mode form of the digest line ends with the
    // length too.
    let o = c13::Cr::new(c13b::MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    code(&o, 0);
    let w = check_lengths(&o, 3);
    assert!(
        digest_lines(&o)
            .iter()
            .any(|l| l.contains("is with executor carol")
                && l.ends_with(&format!("on it first; card length: {w}"))),
        "{}",
        all(&o)
    );
}

#[test]
fn jf6_s55_3_upgrade_prints_the_length_and_kits_carry_it() {
    // Item 3: `upgrade` prints the line, and its kits carry it.
    let o = c13b::Up::new(c13b::OH).run();
    code(&o, 0);
    check_lengths(&o, 1);
}

/// `s` with its character at `at` left out.
fn drop_at(s: &str, at: usize) -> String {
    format!("{}{}", &s[..at], &s[at + 1..])
}

/// The pointer both refusals end with (spec §3 *Card length*).
const LENGTH_POINTER: &str = "the card length on your kit notes' digest line, where it has one (the `card length` line `mr create` or `mr upgrade` printed)";

#[test]
fn jf6_s55_3_chunked_dropped_character_names_that_strings_length() {
    // Item 3: a chunked card's string with a character left out is refused
    // with that string's length, "compare them with <N>, and with" the kit
    // line; the kit's runs give the engraved length at that chunk's place.
    let o = c13::Cr::preset("3of5-2heirs").run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let words = length_line(&o);
    let mut typed = card.clone();
    typed[0] = drop_at(&card[0], 20);
    let n = typed[0].chars().count();
    let r = run_nb("verify", &typed, &[]);
    code(&r, 2);
    has(
        &r,
        &format!(
            "the string has {n} characters, `mr1` included: a character left out or added fails the checksum and `mr repair` cannot correct it, so count the engraved characters and compare them with {n}, and with {LENGTH_POINTER}"
        ),
    );
    // Chunk 0 is the first run's length: one more than typed.
    let runs = words.split_once("chunks: ").expect("runs").1;
    let first = runs.split(" and ").next().expect("run");
    assert!(first.ends_with(&format!(" of {}", n + 1)), "{words}");
}

#[test]
fn jf6_s55_3_repair_of_a_dropped_character_names_the_length() {
    // Item 3: `repair`'s uncorrectable refusal gains the string's length and
    // the pointer, one string and a chunked set alike.
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let s = drop_at(&card[0], 20);
    let n = s.chars().count();
    let r = mr(&["repair", &s, "--network", "testnet"]);
    code(&r, 2);
    has(
        &r,
        &format!(
            "count its characters and check each against the engraving; the string has {n} characters, `mr1` included: compare them with {LENGTH_POINTER}"
        ),
    );
    let o = c13::Cr::preset("3of5-2heirs").run();
    code(&o, 0);
    let mut card = c13::card_strings(&o);
    card[1] = drop_at(&card[1], 20);
    let n = card[1].chars().count();
    let mut a = vec!["repair".to_owned()];
    a.extend(card.iter().cloned());
    a.extend(["--network".to_owned(), "testnet".to_owned()]);
    let r = mr(&a);
    code(&r, 2);
    has(
        &r,
        &format!(
            "; the string has {n} characters, `mr1` included: compare them with {LENGTH_POINTER}"
        ),
    );
}

// Item 4: the lead -----------------------------------------------------------

/// The owner-heir card at round 1 and its builder.
fn round1() -> (Vec<String>, c13::Cr) {
    let mut new = c13::Cr::preset("owner-heir");
    new.rounds.insert(0, 1);
    new.rounds.insert(1, 1);
    let o = new.run();
    code(&o, 0);
    (c13::card_strings(&o), new)
}

/// Seat `i`'s round-0 record (with its fingerprint) for the owner-heir card.
fn record0(i: u32) -> String {
    c13::Cr::preset("owner-heir").record(i)
}

/// `member` and `address` of `card` with `keys`, each refused (exit 1);
/// their stderr.
fn refusals(card: &[String], keys: &[&str]) -> Vec<String> {
    ["address", "member"]
        .iter()
        .map(|verb| {
            let mut t = vec!["--keys"];
            t.extend(keys);
            let o = run_nb(verb, card, &t);
            code(&o, 2);
            err(&o)
        })
        .collect()
}

#[test]
fn jf6_s55_4_two_seats_of_round_zero_lead_with_the_round() {
    // Item 4: two missing seats, each with a plate of round 0, the card's
    // seats at round 1.
    let (card, p0, p1) = both_earlier();
    for e in refusals(&card, &[&p0, &p1]) {
        assert!(
            e.contains("plate 1 and plate 2 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's plates of those seats; seat @0, letter A: no seed and no plate of this set given (plate 1 is a plate of an earlier set"),
            "{e}"
        );
        // The notes are kept as they are.
        assert!(
            e.contains("; plate 2 is a plate of an earlier set: its path"),
            "{e}"
        );
    }
}

#[test]
fn jf6_s55_4_one_seat_of_round_zero_gets_no_lead() {
    // Item 4: one such seat: its note says the same once.
    let (card, new) = round1();
    let (_, p0, _) = both_earlier();
    let fp = new.record(1)[1..9].to_owned();
    let p1 = plate_nb(&card, &new, 1, &new.path(1), Some(&fp));
    for e in refusals(&card, &[&p0, &p1]) {
        assert!(e.contains("plate 1 is a plate of an earlier set"), "{e}");
        assert!(!e.contains("are round 0's"), "{e}");
    }
}

#[test]
fn jf6_s55_4_a_seat_with_a_plate_and_a_record_is_named_once() {
    // Item 4: seat @0 with a plate and a record of round 0, seat @1 with a
    // plate: both keys of seat @0 are named, the seat once.
    let (card, p0, p1) = both_earlier();
    let r0 = record0(0);
    for e in refusals(&card, &[&p0, &r0, &p1]) {
        assert!(
            e.contains("plate 1, record 2 and plate 3 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's plates of those seats; seat @0"),
            "{e}"
        );
    }
}

#[test]
fn jf6_s55_4_records_in_member_and_address_ask_for_plates() {
    // Item 4: <kind> is "plates" in `member` and `address`, where a record
    // supplies no key.
    let (card, _) = round1();
    let (r0, r1) = (record0(0), record0(1));
    for e in refusals(&card, &[&r0, &r1]) {
        assert!(
            e.contains("record 1 and record 2 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's plates of those seats; seat @0"),
            "{e}"
        );
    }
}

#[test]
fn jf6_s55_4_another_kind_of_note_or_none_gets_no_lead() {
    // Item 4: a seat whose note is of another kind (its fingerprint at a path
    // of no round of its seat index), or a seat with no note: no lead.
    let (card, p0, p1) = both_earlier();
    let old = c13::Cr::preset("owner-heir");
    let fp = old.record(0)[1..9].to_owned();
    let other = plate_nb(&card, &old, 0, "m/270028'/1'/7'", Some(&fp));
    for e in refusals(&card, &[&other, &p1]) {
        assert!(e.contains("carries seat @0's fingerprint"), "{e}");
        assert!(!e.contains("are round 0's"), "{e}");
    }
    for e in refusals(&card, &[&p1]) {
        assert!(!e.contains("are round 0's"), "{e}");
    }
    let _ = p0;
}

/// A card with a hot seat @0 alone in its branch and three other seats, at
/// round 1.
fn hot_round1() -> (Vec<String>, c13::Cr) {
    let mut c = c13::Cr::new("wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2,@3),after(1260000))))")
        .with(&["--delta-blocks", "52560"])
        .hot_seat(0)
        .seeds_of(&[0, 1, 2, 3])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    for j in 1..4 {
        c.rounds.insert(j, 1);
    }
    let o = c.run_in(DEVICE);
    code(&o, 0);
    (c13::card_strings(&o), c)
}

#[test]
fn jf6_s55_4_the_hot_seat_is_never_in_the_lead() {
    // Item 4: a missing hot seat beside two seats with plates of round 0:
    // the lead names the two alone; beside one such seat, no lead.
    let (card, c) = hot_round1();
    let old = {
        let mut o = c.clone();
        o.rounds.clear();
        o
    };
    let fp = |j: u32| c.record(j)[1..9].to_owned();
    let p = |j: u32| plate_nb(&card, &old, j, &old.path(j), Some(&fp(j)));
    let now = |j: u32| plate_nb(&card, &c, j, &c.path(j), Some(&fp(j)));
    let (p1, p2, n2, n3) = (p(1), p(2), now(2), now(3));
    for e in refusals(&card, &[&p1, &p2, &n3]) {
        assert!(
            e.contains("plate 1 and plate 2 are round 0's, and this card's seats @1 and @2 are at round 1: give this set's plates of those seats; seat @0"),
            "{e}"
        );
        assert!(e.contains("the hot seat is "), "{e}");
    }
    for e in refusals(&card, &[&p1, &n2, &n3]) {
        assert!(e.contains("the hot seat is "), "{e}");
        assert!(!e.contains("are round 0's"), "{e}");
    }
}

// Item 7: the truncated purpose number --------------------------------------

/// The vector `m6_pay_vec_purpose_truncated_refused`'s string.
const TRUNCATED: &str = "mr1pq2zpq84ga6e53g7svadfm";

#[test]
fn jf6_s55_7_decode_and_verify_of_the_truncated_purpose_say_to_remint() {
    // Item 7: every verb reads "the card header ends inside its purpose
    // number field; " and the re-mint sentence.
    let want = format!(
        "the card header ends inside its purpose number field; {}",
        mr_codec::error::PRE_RELEASE_REMINT
    );
    for verb in ["decode", "verify"] {
        let o = mr(&[verb, TRUNCATED, "--network", "testnet"]);
        assert_ne!(o.status.code(), Some(0), "{verb}: {}", all(&o));
        assert!(err(&o).contains(&want), "{verb}: {}", all(&o));
    }
}

#[test]
fn jf6_s55_7_repair_says_the_remint_sentence_once() {
    // Item 7: `repair` takes the pre-release arm: the sentence once, from
    // the refusal, and the warning ends after it.
    // A clean string that is no card prints nothing and exits 2: the line
    // is the refusal (errata E105, decision 6 as ruled 2026-11-26).
    let o = mr(&["repair", TRUNCATED, "--network", "testnet"]);
    let e = err(&o);
    code(&o, 2);
    assert_eq!(out(&o), "");
    assert_eq!(e.matches("re-mint it with this release").count(), 1, "{e}");
    let w = e
        .replace("\r\n", "\n")
        .lines()
        .find(|l| l.starts_with("mr: the string passes the checksum but is not a card"))
        .unwrap_or_else(|| panic!("{e}"))
        .to_owned();
    assert!(
        w.ends_with(&format!(
            "(the card header ends inside its purpose number field; {})",
            mr_codec::error::PRE_RELEASE_REMINT
        )),
        "{w}"
    );
}

// ---- A+B review fold (`agent-reports/whole-diff-mr-JF6-minors-r1.md`) -------
//
// The Sonnet review of round 6 Minors batch A and Nits batch B, C=0 I=0 M=3
// N=5. Each test is one TRACE row of the table "A+B review fold".

#[test]
fn jf6_m_ab_m1_chunked_dropped_character_has_its_chunks_length() {
    // M-1: a chunked card's string with a character left out was refused
    // with its own length and a pointer to a whole-card total. Since spec PR
    // 55 the run's line and the kit's digest line give each chunk's length:
    // chunk 1's is one more than the typed string. A guard.
    let o = c13::Cr::preset("3of5-2heirs")
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    assert_eq!(card.len(), 2, "{}", all(&o));
    let words = length_line(&o);
    let mut typed = card.clone();
    typed[1] = drop_at(&card[1], 30);
    let n = typed[1].chars().count();
    let r = mr(&args("decode", &typed, &["--network", "testnet"]));
    code(&r, 2);
    has(
        &r,
        &format!("compare them with {n}, and with {LENGTH_POINTER}"),
    );
    // Chunk 1's place in the runs ("1 of 85 and 1 of 83"): typed + 1.
    let runs = words.split_once("chunks: ").expect("runs").1;
    let at_1 = if runs.starts_with("2 of ") {
        runs.trim_start_matches("2 of ").to_owned()
    } else {
        runs.split(" and ")
            .nth(1)
            .expect("run")
            .trim_start_matches("1 of ")
            .to_owned()
    };
    assert_eq!(at_1, (n + 1).to_string(), "{words}");
}

/// String 1 of `s1` damaged in its header: five substitutions at the
/// review's positions, and one deletion at each position of the header.
fn header_damaged(s1: &str) -> Vec<(String, String)> {
    let mut v = vec![(
        "five substitutions at 4, 11, 18, 30, 40".to_owned(),
        [4usize, 11, 18, 30, 40]
            .iter()
            .fold(s1.to_owned(), |t, &at| bump(&t, at)),
    )];
    for at in 3..=13 {
        let mut d = s1.to_owned();
        d.remove(at);
        v.push((format!("deletion at {at}"), d));
    }
    v
}

#[test]
fn jf6_m_ab_m3_header_damaged_string_one_unquoted_counts_both_strings() {
    // M-3: with string 1's header damaged, the unquoted groups read "string 1
    // of 1" where the quoted plate reads "of 2": string 2, a later chunk,
    // was taken for a key of its own.
    let fx = Fx::new(OH6);
    let p0 = fx.plate(0);
    let (s1, s2) = p0.split_once(' ').expect("two strings");
    let p1 = fx.plate(1);
    for (name, damaged) in header_damaged(s1) {
        for n in [1usize, 2] {
            for bound in [false, true] {
                let mut keys = words_of(&damaged, n);
                if bound {
                    keys[0] = format!("@0={}", keys[0]);
                }
                keys.extend(words_of(s2, n));
                keys.push(if bound {
                    format!("@1={p1}")
                } else {
                    p1.clone()
                });
                let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
                a.extend(keys);
                let o = mr(&a);
                code(&o, 2);
                let e = err(&o);
                assert!(
                    e.contains(", string 1 of 2: the mk1 checksum does not verify"),
                    "{name}, groups of {n}, bound {bound}: {e}"
                );
                assert!(!e.contains("string 1 of 1"), "{name}: {e}");
            }
        }
        // Quoted, the same count.
        let quoted = format!("{damaged} {s2}");
        let o = mr(&args(
            "verify",
            &fx.strings(),
            &["--network", "testnet", "--keys", &quoted, &p1],
        ));
        code(&o, 2);
        assert!(
            err(&o).contains(", string 1 of 2: the mk1 checksum does not verify"),
            "{name}, quoted: {}",
            err(&o)
        );
    }
}

/// The alternative remedy when the run's network may be the wrong one
/// (review N-1).
const OR_TEST_NET: &str = "; or, if this wallet is on a test network, rerun with `--network signet`, `--network testnet` or `--network regtest` and export the other keys again there";

#[test]
fn jf6_m_ab_n1_verify_names_both_remedies_when_the_network_is_in_doubt() {
    // N-1: `--network` not given (mainnet by default), one testnet plate
    // seated as odd beside one mainnet plate: both remedies.
    let fx = Fx::new(OH6);
    let main = Fx::new(OH6).network(Network::Main);
    let (t0, m1) = (fx.plate(0), main.plate(1));
    let o = mr(&args("verify", &fx.strings(), &["--keys", &t0, &m1]));
    let e = err(&o);
    assert!(
        e.contains(&format!(
            "this plate is for a test network, while the other keys are on mainnet: {KEEP_NETWORK}, and export it again at the seat's path on mainnet{OR_TEST_NET}"
        )),
        "{}",
        all(&o)
    );
    // `--network main` given, but the odd keys outnumber the seated one.
    let fx = Fx::new(MULTI);
    let main = Fx::new(MULTI).network(Network::Main);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "main",
            "--keys",
            &fx.plate(0),
            &fx.plate(1),
            &main.plate(2),
        ],
    ));
    let e = err(&o);
    assert!(
        e.contains(&format!(
            "these plates are for a test network, while the other keys are on mainnet: {KEEP_NETWORK}, and export them again at the seat's path on mainnet{OR_TEST_NET}"
        )),
        "{}",
        all(&o)
    );
    // Given, and no more odd keys than seated ones: one remedy.
    let (fx, p0, odd) = mixed_plates();
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--keys", &p0, &odd],
    ));
    lacks(&o, "; or, if this wallet is");
}

#[test]
fn jf6_m_ab_n1_create_names_both_remedies_when_the_network_is_in_doubt() {
    // N-1: `create` with three of four keys on mainnet's paths and
    // `--network testnet` given: the odd keys outnumber the seated one.
    let mut c = c13::Cr::preset("2of3-heir");
    c.tip = (900_000, 1_749_571_767);
    for j in 0..3 {
        let odd = c.path(j).replacen("/1'/", "/0'/", 1);
        c.key_path.insert(j, odd);
    }
    let o = run_a(&c.args());
    code(&o, 2);
    has(
        &o,
        &format!(
            "it is this seat's path on mainnet, while the other keys are on a test network: {KEEP_NETWORK}; or, if this wallet is on mainnet, rerun with `--network main` and a mainnet tip in `--height` and `--time`, and export the other keys again there"
        ),
    );
    // One odd key of two, `--network` given: one remedy.
    let mut c = c13::Cr::preset("owner-heir");
    c.tip = (900_000, 1_749_571_767);
    let odd = c.path(1).replacen("/1'/", "/0'/", 1);
    c.key_path.insert(1, odd);
    let o = run_a(&c.args());
    code(&o, 2);
    lacks(&o, "; or, if this wallet is");
}

#[test]
fn jf6_m_ab_n5_hot_on_a_given_cards_digest_is_refused_before_the_passphrase() {
    // N-5: `check_flag_ids`'s digest-of-a-given-card arm, before the
    // passphrase is asked.
    let first = hot_card().with(&["--first-hot-child", "A"]).run_in(DEVICE);
    code(&first, 0);
    let card = c13::card_strings(&first);
    let set = c13::line_starting(&first, "set id: ")["set id: ".len()..].to_owned();
    let digest = c13::line_starting(&first, "card digest: ")["card digest: ".len()..].to_owned();
    let prefix = &digest[..16];
    for flag in ["--hot-on", "--compromised"] {
        let mut c = hot_card().with(&["--passphrase", "1=-", flag, prefix]);
        c.sibling = vec!["--sibling".into(), card.join(" ")];
        let o = c.run_in("pw\npw\n");
        code(&o, 2);
        let e = err(&o);
        assert!(
            e.contains(&format!(
                "`{flag} {prefix}` is the card digest of the given set {set}: `{flag}` takes the set id"
            )),
            "{flag}: {e}"
        );
        assert!(!e.contains("type it again"), "{flag}: {e}");
    }
}

// ---- Spec PR 55 build, review r1 fold (`agent-reports/whole-diff-mr-JF6-s55-r1-A.md`)

/// `s` in groups of 4 after its `mr1`, joined by `sep`, as engraved.
fn grouped(s: &str, sep: &str) -> String {
    let (head, data) = s.split_at(3);
    let groups: Vec<String> = data
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).unwrap().to_owned())
        .collect();
    format!("{head}{}", groups.join(sep))
}

/// The refusal's count for a string of `n` characters typed in groups.
fn counted(n: usize) -> String {
    format!("the string has {n} characters, `mr1` included")
}

#[test]
fn jf6_s55_i1_grouped_chunk_counts_its_characters_only() {
    // Review I-1: chunk 0 of the 3of5-2heirs card with a character left out,
    // typed in groups of 4 with spaces or hyphens: `decode` counted the
    // separators (104, 105 for 84).
    let o = c13::Cr::preset("3of5-2heirs")
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let short = drop_at(&card[0], 30);
    let n = short.chars().count();
    for sep in [" ", "-"] {
        let mut typed = card.clone();
        typed[0] = grouped(&short, sep);
        let r = mr(&args("decode", &typed, &["--network", "testnet"]));
        code(&r, 2);
        has(&r, &counted(n));
        has(&r, &format!("compare them with {n}, and with"));
        let mut a = vec!["repair".to_owned()];
        a.extend(typed.iter().cloned());
        a.extend(["--network".to_owned(), "testnet".to_owned()]);
        let r = mr(&a);
        code(&r, 2);
        has(&r, &counted(n));
    }
}

#[test]
fn jf6_s55_i1_grouped_single_string_counts_its_characters_only() {
    // Review I-1: a single-string card the same way, `decode`, `verify` and
    // `repair`.
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let short = drop_at(&card[0], 30);
    let n = short.chars().count();
    for sep in [" ", "-"] {
        let typed = vec![grouped(&short, sep)];
        for verb in ["decode", "verify"] {
            let r = mr(&args(verb, &typed, &["--network", "testnet"]));
            code(&r, 2);
            has(&r, &counted(n));
        }
        let r = mr(&["repair", &typed[0], "--network", "testnet"]);
        code(&r, 2);
        has(&r, &counted(n));
    }
}

#[test]
fn jf6_s55_r1_verify_records_only_ask_for_records() {
    // Review C M-2: in `verify`, where a record is a key, two records of
    // round 0: <kind> "records".
    let (card, _) = round1();
    let (r0, r1) = (record0(0), record0(1));
    let o = run_nb("verify", &card, &["--keys", &r0, &r1]);
    has(
        &o,
        "record 1 and record 2 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's records of those seats; ",
    );
}

#[test]
fn jf6_s55_r1_verify_plate_and_record_ask_for_keys() {
    // Review C M-2: in `verify`, a plate and a record: <kind> "keys".
    let (card, p0, _) = both_earlier();
    let r1 = record0(1);
    let o = run_nb("verify", &card, &["--keys", &p0, &r1]);
    has(
        &o,
        "plate 1 and record 2 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's keys of those seats; ",
    );
}

#[test]
fn jf6_s55_r1_for_spend_two_round_zero_plates_lead() {
    // Review C N-2: `member --for-spend`, which seats without refusing and
    // refuses when it fills the descriptor, leads the same way.
    let (card, p0, p1) = both_earlier();
    let o = run_nb("member", &card, &["--for-spend", "--keys", &p0, &p1]);
    has(
        &o,
        "plate 1 and plate 2 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's plates of those seats; ",
    );
}

#[test]
fn jf6_s55_r1_mixed_seat_counts_its_round_key_only() {
    // E56 "Spec PR 55 build" reading: seat @0 with a plate of round 0 and a
    // key of another kind (its fingerprint at a path of no round), seat @1
    // with a plate of round 0: the lead names the round keys alone.
    let (card, p0, p1) = both_earlier();
    let old = c13::Cr::preset("owner-heir");
    let fp = old.record(0)[1..9].to_owned();
    let other = plate_nb(&card, &old, 0, "m/270028'/1'/7'", Some(&fp));
    for e in refusals(&card, &[&p0, &other, &p1]) {
        assert!(e.contains("carries seat @0's fingerprint"), "{e}");
        assert!(
            e.contains("plate 1 and plate 3 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's plates of those seats; "),
            "{e}"
        );
    }
}

#[test]
fn jf6_s55_r1_upgrade_manual_example_length() {
    // Review A N-1: the manual's `upgrade` example, "card length: 79
    // characters, `mr1` included, in 1 string", is the owner-heir md1's.
    let o = c13b::Up::new(c13b::OH).run();
    code(&o, 0);
    assert_eq!(
        length_line(&o),
        "card length: 79 characters, `mr1` included, in 1 string"
    );
}

#[test]
fn jf6_s55_i1_units_counts_the_oh_cards_characters_only() {
    // Review r1 I-1, the second reviewer's case: the oh card (73
    // characters since fold I's shape table; 70 before), one character
    // left out, in groups of 4: `units` and `decode` said 85 for 69.
    let o = c13::Cr::new(c13::OH)
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    assert_eq!(card.len(), 1);
    let short = drop_at(&card[0], 30);
    assert_eq!(short.chars().count(), 72);
    let typed = vec![grouped(&short, " ")];
    for verb in ["units", "decode"] {
        let r = mr(&args(verb, &typed, &["--network", "testnet"]));
        code(&r, 2);
        has(&r, &counted(72));
    }
}

#[test]
fn jf6_s55_r1_b_m2_export_card_refusal_names_the_card() {
    // Review r1 B M-2: `export --card` with a card that fails its checksum
    // did not say which card.
    let fx = Fx::new(OH6);
    let bad = drop_at(&fx.strings()[0], 30);
    let mut rest: Vec<String> = vec!["--keys".into()];
    rest.extend(m12_common::plates(&fx));
    rest.extend(["--card".into(), bad]);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&fx, &r);
    code(&o, 2);
    has(&o, "card 2: the mr1 checksum does not verify");
}

#[test]
fn jf6_s55_r1_d_m2_other_network_refusal_keeps_the_lead() {
    // Review r1 D M-2, C N-1: `member` and `address`, seats @0 and @1 missing
    // with a plate of round 0 each, and a key of seat @0's path under the
    // other coin type: the other-network refusal keeps the lead and the
    // other missing seat.
    let (card, p0, p1) = both_earlier();
    let new = round1().1;
    let fp = new.record(0)[1..9].to_owned();
    let odd = plate_nb(&card, &new, 0, "m/270028'/0'/32'", Some(&fp));
    for e in refusals(&card, &[&p0, &p1, &odd]) {
        assert!(
            e.contains("plate 1 and plate 2 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's plates of those seats; seat @0, letter A: no seed and no plate of this set given; plate 3 at m/270028'/0'/32' is this seat's path"),
            "{e}"
        );
        assert!(e.contains("(seat @1 (letter B) is missing too"), "{e}");
    }
}

// ---- A+B fold review r1 fold (`agent-reports/whole-diff-mr-JF6-fold-ab-r1.md`)

#[test]
fn jf6_m_ab_r1_m1_damaged_string_does_not_draw_in_another_plates_chunk() {
    // Review M-1: plate A's string 1 beyond correction with its header
    // intact (chunk 0 of A's set), then plate B's string 2 and string 1:
    // B's string 2 is not A's, so key 1 is A's one string and B stays one
    // key.
    let fx = Fx::new(OH6);
    let a = fx.plate(0);
    let b = fx.plate(1);
    let (a1, _) = a.split_once(' ').expect("two strings");
    let (b1, b2) = b.split_once(' ').expect("two strings");
    let damaged = [14usize, 22, 30, 40, 50, 60]
        .iter()
        .fold(a1.to_owned(), |t, &at| bump(&t, at));
    for n in [0usize, 1, 2] {
        let mut keys: Vec<String> = Vec::new();
        for s in [damaged.as_str(), b2, b1] {
            if n == 0 {
                keys.push(s.to_owned());
            } else {
                keys.extend(words_of(s, n));
            }
        }
        let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
        a.extend(keys);
        let o = mr(&a);
        code(&o, 2);
        let e = err(&o);
        assert!(
            e.contains("key 1, string 1 of 1: the mk1 checksum does not verify"),
            "groups of {n}: {e}"
        );
    }
}

/// Plate of `fx`'s seat 0 with `extra` stubs beside the card's: more strings.
fn long_plate(fx: &Fx, extra: u8) -> Vec<String> {
    let cd = mr_codec::chunked::decode_strings(&fx.strings(), Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let mut stubs = vec![stub];
    stubs.extend((1..=extra).map(|i| [i, i, i, i]));
    let seed = fx.owners[0].seed().expect("seed");
    let path = fx.path(0);
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(stubs, Some(seed.master_fingerprint()), path, xpub);
    mk_codec::encode(&kc).expect("mk1")
}

#[test]
fn jf6_m_ab_r1_m2_header_damaged_long_plate_counts_every_string() {
    // Review M-2: a plate of 3 or more strings, string 1 with a character
    // left out in its header: unquoted, its later strings started keys of
    // their own ("string 1 of 2" for a 4-string plate).
    let fx = Fx::new(OH6);
    let strings = long_plate(&fx, 24);
    let k = strings.len();
    // Four strings, as the manual's example and the review's probe.
    assert_eq!(k, 4, "{k} strings");
    let mut damaged = strings.clone();
    damaged[0].remove(5);
    let want = format!("key 1, string 1 of {k}: the mk1 checksum does not verify");
    let p1 = fx.plate(1);
    let quoted = damaged.join(" ");
    let mut forms: Vec<(String, Vec<String>)> = vec![
        ("quoted".into(), vec![quoted]),
        ("unquoted".into(), damaged.clone()),
    ];
    for n in [1usize, 2] {
        forms.push((
            format!("groups of {n}"),
            damaged.iter().flat_map(|s| words_of(s, n)).collect(),
        ));
    }
    for (name, mut keys) in forms {
        keys.push(p1.clone());
        let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
        a.extend(keys);
        let o = mr(&a);
        code(&o, 2);
        assert!(err(&o).contains(&want), "{name}: {}", err(&o));
    }
}

// ---- A+B fold review r2 fold (`agent-reports/whole-diff-mr-JF6-fold-ab-r2.md`)

#[test]
fn jf6_m_ab_r2_m1_damaged_single_string_header_blocks_the_join() {
    // Review r2 M-1: `joins_damaged`'s arm for a damaged string whose header
    // reads as a single string (no mk1 plate is one string, so only damage
    // reads so: `q` at position 4 of this plate's string 1). It names no
    // chunk set, so plate B's string 2 after it is not drawn in.
    let fx = Fx::new(OH6);
    let a = fx.plate(0);
    let b = fx.plate(1);
    let (a1, _) = a.split_once(' ').expect("two strings");
    let (b1, b2) = b.split_once(' ').expect("two strings");
    let mut v: Vec<char> = a1.chars().collect();
    v[4] = 'q';
    let single: String = v.into_iter().collect();
    assert_ne!(single, a1, "position 4 already reads q");
    let damaged = [30usize, 40, 50, 60]
        .iter()
        .fold(single, |t, &at| bump(&t, at));
    for n in [0usize, 1, 2] {
        let mut keys: Vec<String> = Vec::new();
        for s in [damaged.as_str(), b2, b1] {
            if n == 0 {
                keys.push(s.to_owned());
            } else {
                keys.extend(words_of(s, n));
            }
        }
        let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
        a.extend(keys);
        let o = mr(&a);
        code(&o, 2);
        let e = err(&o);
        assert!(
            e.contains("key 1, string 1 of 1: the mk1 checksum does not verify"),
            "groups of {n}: {e}"
        );
    }
}

// ---- PR 55 build review r2 fold (the cloud re-check of fc9647d) ------------

#[test]
fn jf6_s55_r2_a_m1_export_card_in_space_groups_reads_as_typed_whole() {
    // Review r2-A M-1: `--card` split its value at spaces, so a card typed in
    // space groups was refused as "groups split by the shell".
    let fx = Fx::new(OH6);
    let card = fx.strings();
    let good = grouped(&card[0], " ");
    let mut rest: Vec<String> = vec!["--keys".into()];
    rest.extend(m12_common::plates(&fx));
    rest.extend(["--card".into(), good]);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&fx, &r);
    code(&o, 0);
    has(&o, "card 2 is card 1 (the same digest): scanned once");
    let short = drop_at(&card[0], 30);
    let n = short.chars().count();
    let mut rest: Vec<String> = vec!["--keys".into()];
    rest.extend(m12_common::plates(&fx));
    rest.extend(["--card".into(), grouped(&short, " ")]);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&fx, &r);
    code(&o, 2);
    has(&o, "card 2: the mr1 checksum does not verify");
    has(&o, &counted(n));
}

#[test]
fn jf6_s55_r2_a_m1_create_sibling_in_space_groups_reads_as_typed_whole() {
    // Review r2-A M-1: `--sibling` the same way.
    let first = hot_card().with(&["--first-hot-child", "A"]).run_in(DEVICE);
    code(&first, 0);
    let card = c13::card_strings(&first);
    assert_eq!(card.len(), 1);
    // Seat @1 at round 1, so it does not collide with the sibling's.
    let mut c = hot_card();
    c.rounds.insert(1, 1);
    c.sibling = vec!["--sibling".into(), grouped(&card[0], " ")];
    let o = c.run_in(DEVICE);
    code(&o, 0);
    let short = drop_at(&card[0], 30);
    let n = short.chars().count();
    let mut c = hot_card();
    c.rounds.insert(1, 1);
    c.sibling = vec!["--sibling".into(), grouped(&short, " ")];
    let o = c.run_in(DEVICE);
    code(&o, 2);
    has(&o, &counted(n));
    lacks(&o, "split by the shell");
}

#[test]
fn jf6_s55_r2_a_n2_export_tlv_handout_refusal_names_the_card() {
    // Review r2-A N-2: on a run with `--card`, the refusal of a card keyed by
    // its TLV with no `--network` is named "card <n>: ".
    let keyed = Fx::new(OH6).fully_keyed().network(Network::Signet);
    let other = Fx::new(OH6).network(Network::Signet);
    let mut a = args("export", &keyed.strings(), &[]);
    a.extend(tip_args());
    a.extend(["--card".to_owned(), other.strings().join(" ")]);
    let o = mr(&a);
    code(&o, 8);
    has(&o, "card 1: this card keys seats @0, @1 by xpub");
}

#[test]
fn jf6_s55_r2_b_m2_other_network_refusal_keeps_the_seats_own_notes() {
    // Review r2-B M-2: the other-network rewrite of the missing-seat refusal
    // dropped the first seat's own notes; they follow its remedy.
    let (card, p0, p1) = both_earlier();
    let new = round1().1;
    let fp = new.record(0)[1..9].to_owned();
    let odd = plate_nb(&card, &new, 0, "m/270028'/0'/32'", Some(&fp));
    for e in refusals(&card, &[&p0, &p1, &odd]) {
        let (head, _) = e
            .split_once("(seat @1 (letter B) is missing too")
            .expect("tail");
        assert!(
            head.contains("is this seat's path")
                && head.contains("(plate 1 is a plate of an earlier set"),
            "{e}"
        );
    }
}

// ---- Spec PR 55 review r2 fold, its re-check (`agent-reports/whole-diff-mr-JF6-s55-r2-fold-r1.md`)

#[test]
fn jf6_s55_r2_f_m1_other_network_sentence_is_said_once() {
    // Re-check M-1: the seat's own note on the other network's key repeated
    // the rewrite's own sentence.
    let (card, p0, p1) = both_earlier();
    let new = round1().1;
    let fp = new.record(0)[1..9].to_owned();
    let odd = plate_nb(&card, &new, 0, "m/270028'/0'/32'", Some(&fp));
    for e in refusals(&card, &[&p0, &p1, &odd]) {
        assert_eq!(
            e.matches("plate 3 at m/270028'/0'/32' is this seat's path")
                .count(),
            1,
            "{e}"
        );
        // The library's wording when notes name an earlier set's key.
        assert!(
            e.contains("seat @0, letter A: no seed and no plate of this set given; plate 3"),
            "{e}"
        );
    }
}

#[test]
fn jf6_s55_r2_f_m2_mr1_and_a_hyphen_is_not_called_mr1_alone() {
    // Re-check M-2: `mr1-` as a flag value read as "`mr1` alone: a space
    // after mr1 splits the string"; no space was typed.
    let fx = Fx::new(OH6);
    let mut rest: Vec<String> = vec!["--keys".into()];
    rest.extend(m12_common::plates(&fx));
    rest.extend(["--card".into(), "mr1-".into()]);
    let r: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&fx, &r);
    code(&o, 2);
    has(&o, "the string has 0 symbols after mr1");
    lacks(&o, "a space after mr1");
    let mut c = hot_card();
    c.sibling = vec!["--sibling".into(), "mr1-".into()];
    let o = c.run_in(DEVICE);
    code(&o, 2);
    has(&o, "the string has 0 symbols after mr1");
    lacks(&o, "a space after mr1");
}

#[test]
fn keyed_seat_reports_unbound_record_disagreement() {
    let mut fx = Fx::new(MULTI).keyed(&[0, 1, 2]);
    fx.owners.swap(0, 1);
    let wrong = fx.record(0);
    fx.owners.swap(0, 1);
    for verb in ["member", "address"] {
        let o = mr(&hand(verb, &fx, &["--keys", &wrong]));
        assert!(
            err(&o).contains("the card carries its xpub and record 1 derives another"),
            "{verb}: {}",
            all(&o)
        );
    }
}
