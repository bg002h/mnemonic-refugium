//! FIX_xr_nofp_one_letter (architect xr-codec-refusals c3 C-A): on a card
//! without the Fingerprints TLV one letter means one seed (spec §5f *Seats
//! and seeds of an ITEM*), so `create` mints two seats of one letter there
//! only when a given seed or two real master fingerprints show they are
//! one seed; `00000000` decides nothing (§9 Q38).

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;
use crate::m11_common::seeds_arg;
use crate::m13b_common::{MULTI, Paths, TAG, Up};
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::seeds::Seed;

/// The new refusal for seats @0 and @3 of letter B (spec §5c).
const REFUSAL: &str = "mr: seat @0 and seat @3 have letter B, but `create` cannot tell whether they are one seed: no given seed derives both keys, and a record's `00000000` is no fingerprint to compare; a card without fingerprints reads one letter as one seed, so drop `--no-fingerprints`";

/// The refusal in an addendum or a carry-over of a card without the TLV,
/// which writes none whatever the flag (architect xr-nofp-one-letter s1 Q1).
const CHAIN_REFUSAL: &str = "mr: seat @0 and seat @3 have letter B, but `create` cannot tell whether they are one seed: no given seed derives both keys, and a record's `00000000` is no fingerprint to compare; a card without fingerprints reads one letter as one seed, and an addendum or a carry-over of a card without them writes none: give the seed of seat @0 and of seat @3 with `--seeds`, or make a room successor (`--supersedes` with `--room`) without `--no-fingerprints`";

/// `upgrade`'s refusal for seats @1 and @2 of letter C (architect
/// xr-nofp-one-letter s1 Q3).
const UP_REFUSAL: &str = "mr: seat @1 and seat @2 have letter C, but `upgrade` cannot tell whether they are one seed: no given seed derives both keys, and a record's `00000000` is no fingerprint to compare; a card without fingerprints reads one letter as one seed, so drop `--no-fingerprints`";

/// `--no-fingerprints` and the consent for every typed letter.
const NOFP: [&str; 9] = [
    "--no-fingerprints",
    "--accept-typed-letter",
    "@0",
    "--accept-typed-letter",
    "@1",
    "--accept-typed-letter",
    "@2",
    "--accept-typed-letter",
    "@3",
];

/// The two shapes: `wsh(multi(2,@0,@1,@2))` and `wsh(multi(2,@1,@3))`.
fn two_shapes() -> String {
    shapes(&["wsh(multi(2,@0,@1,@2))", "wsh(multi(2,@1,@3))"])
}

/// `record` as typed: with its seed's real fingerprint, or `00000000`.
fn form(record: String, real: bool) -> String {
    if real { record } else { zero_fp(&record) }
}

/// A first card, seat map B,C,F,B: seat @0 is seed('B', 0)'s key, seat @3
/// is `at3`'s key (seed('B', 0) again: one seed; seed('B', 3): two seeds),
/// each record with its real fingerprint or `00000000`; alice's role spells
/// letter B by fingerprint where the two records differ (`B#…`).
fn first_args(at3: &Seed, real0: bool, real3: bool, extra: &[&str]) -> Vec<String> {
    let b0 = seed('B', 0);
    let mut a = s(&["--shapes", &two_shapes(), "--seat-map", "B,C,F,B", "--keys"]);
    a.extend([
        format!("@0={}", form(record_at(&b0, 0, 0), real0)),
        key('C', 1, 0),
        key('F', 2, 0),
        format!("@3={}", form(record_at(at3, 3, 0), real3)),
    ]);
    let spell = |real: bool, sd: &Seed| if real { fp(sd) } else { "00000000".to_owned() };
    let alice = if real0 == real3 {
        "alice=creator:B".to_owned()
    } else {
        format!(
            "alice=creator:B#{},B#{}",
            spell(real0, &b0),
            spell(real3, at3)
        )
    };
    a.extend(roles(&[alice.as_str(), "bob=heir:C", "carol=cosigner:F"]));
    a.extend(s(extra));
    a
}

/// `first_args` with `--no-fingerprints`, every consent, then `extra`.
fn nofp_args(at3: &Seed, real0: bool, real3: bool, extra: &[&str]) -> Vec<String> {
    let mut x = NOFP.to_vec();
    x.extend_from_slice(extra);
    first_args(at3, real0, real3, &x)
}

/// Card PC: one seed, seed('B', 0), at seats @0 and @3, both records
/// `00000000`, no Fingerprints TLV, the seed given: it mints.
fn pc() -> Made {
    let w = words('B', 0);
    create(&nofp_args(&seed('B', 0), false, false, &["--seeds", &w]))
}

/// The C-A card: seats @0 and @3 two different seeds of letter B, both
/// records `00000000`, `--no-fingerprints`, no seed given.
#[test]
fn fj3_nofp_letter_two_seeds_refused() {
    let o = create_output(&nofp_args(&seed('B', 3), false, false, &[]));
    exit(&o, 2);
    has_line(&err(&o), REFUSAL);
}

/// One seed at both seats, both records `00000000`, no seed given: nothing
/// shows they are one seed, so the card is refused as the two-seed card is.
#[test]
fn fj3_nofp_letter_one_seed_refused() {
    let o = create_output(&nofp_args(&seed('B', 0), false, false, &[]));
    exit(&o, 2);
    has_line(&err(&o), REFUSAL);
}

/// One seed, seat @0's record with its real fingerprint and seat @3's
/// `00000000`: one real fingerprint compares nothing.
#[test]
fn fj3_nofp_letter_real_and_zero_refused() {
    let o = create_output(&nofp_args(&seed('B', 0), true, false, &[]));
    exit(&o, 2);
    has_line(&err(&o), REFUSAL);
}

/// Two seats, both `00000000`, seat @0's seed given: it derives seat @0's
/// key only, so seat @3 is still not compared. Seat @0 now carries its
/// seed's fingerprint, so alice's role is spelled `B#<fp>,B#00000000`, as
/// `create` asks.
#[test]
fn fj3_nofp_letter_one_seat_seed_given_refused() {
    let w = words('B', 0);
    let mut a = nofp_args(&seed('B', 3), false, false, &["--seeds", &w]);
    let i = a.iter().position(|x| x == "alice=creator:B").expect("role");
    a[i] = format!("alice=creator:B#{},B#00000000", fp(&seed('B', 0)));
    let o = create_output(&a);
    exit(&o, 2);
    has_line(&err(&o), REFUSAL);
}

/// Without `--accept-typed-letter @0 @3` the refusal is still this one,
/// not the typed-letter consent (it is checked first, beside the refusal of
/// two different seeds).
#[test]
fn fj3_nofp_letter_before_typed_letter() {
    let o = create_output(&first_args(
        &seed('B', 3),
        false,
        false,
        &[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ],
    ));
    exit(&o, 2);
    has_line(&err(&o), REFUSAL);
    lacks(&err(&o), "letters typed, not checked against a seed");
}

/// Control: the seed given derives both keys, so the card mints.
#[test]
fn fj3_nofp_letter_seed_shows_one_seed() {
    let m = pc();
    assert!(
        m.card()
            .card_seats()
            .fingerprints
            .iter()
            .all(Option::is_none)
    );
}

/// Control: two equal real fingerprints show one seed, so the card mints.
#[test]
fn fj3_nofp_letter_real_fps_show_one_seed() {
    let o = create_output(&nofp_args(&seed('B', 0), true, true, &[]));
    exit(&o, 0);
}

/// Control: two different real fingerprints keep the refusal of two
/// different seeds, unchanged.
#[test]
fn fj3_nofp_letter_real_fps_differ_unchanged() {
    let o = create_output(&nofp_args(&seed('B', 3), true, true, &[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seat @0 and seat @3 are two different seeds with letter B: make a new seed for one of them with a free letter; an heir holding both could not tell them apart",
    );
}

/// The remedy: the C-A card's command without `--no-fingerprints` mints,
/// and the card carries `00000000` for seats @0 and @3.
#[test]
fn fj3_nofp_letter_remedy_tlv_mints() {
    let m = create(&first_args(
        &seed('B', 3),
        false,
        false,
        &["--accept-typed-letter", "@0", "--accept-typed-letter", "@3"],
    ));
    let card = m.card();
    let f = &card.card_seats().fingerprints;
    let zero = Some("00000000".to_owned());
    assert_eq!(
        (f[0].map(|x| x.to_string()), f[3].map(|x| x.to_string())),
        (zero.clone(), zero)
    );
}

/// A room successor of PC with `--no-fingerprints`, no seed given, both
/// records `00000000`: refused, the remedy the first card's.
#[test]
fn fj3_nofp_letter_room_refused() {
    let o = create_output(&room_args(&pc(), &["--no-fingerprints"]));
    exit(&o, 2);
    has_line(&err(&o), REFUSAL);
}

/// The room successor without `--no-fingerprints` carries the TLV and mints.
#[test]
fn fj3_nofp_letter_room_remedy_mints() {
    let m = create(&room_args(&pc(), &[]));
    assert!(
        m.card()
            .card_seats()
            .fingerprints
            .iter()
            .all(Option::is_some)
    );
}

/// A carry-over successor of PC (seat @2 replaced by seed H), no seed
/// given: it writes no TLV, and seats @0 and @3 are not compared.
#[test]
fn fj3_nofp_letter_carry_over_refused() {
    let o = create_output(&carry_args(&pc(), &[]));
    exit(&o, 2);
    has_line(&err(&o), CHAIN_REFUSAL);
}

/// Control: the carry-over with seed('B', 0) given mints.
#[test]
fn fj3_nofp_letter_carry_over_seed_mints() {
    let w = words('B', 0);
    let o = create_output(&carry_args(&pc(), &["--seeds", &w]));
    exit(&o, 0);
}

/// An addendum of PC with shape `wsh(multi(2,@0,@3))`, no seed given: it
/// writes no TLV, and seats @0 and @3 are not compared.
#[test]
fn fj3_nofp_letter_addendum_refused() {
    let o = create_output(&addendum_args(&pc(), &[]));
    exit(&o, 2);
    has_line(&err(&o), CHAIN_REFUSAL);
}

/// The same addendum given `--no-fingerprints` (admitted after a card
/// without the TLV, a no-op there): the same refusal, whose remedy is not
/// "drop `--no-fingerprints`".
#[test]
fn fj3_nofp_letter_addendum_flag_same_remedy() {
    let o = create_output(&addendum_args(&pc(), &["--no-fingerprints"]));
    exit(&o, 2);
    has_line(&err(&o), CHAIN_REFUSAL);
}

/// An addendum of `parent` with shape `wsh(multi(2,@0,@3))`, seats @0 and
/// @3 seed('B', 0)'s keys with `00000000`, then `extra`.
fn addendum_args(parent: &Made, extra: &[&str]) -> Vec<String> {
    let p = parent;
    let b0 = seed('B', 0);
    let mut a = s(&[
        "--addendum-to",
        &p.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--same-seed",
        "--keys",
    ]);
    a.extend([
        format!("@0={}", zero_fp(&record_at(&b0, 0, 0))),
        format!("@3={}", zero_fp(&record_at(&b0, 3, 0))),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    a.extend(s(extra));
    a
}

/// A room successor of `parent`, every seat at round 1, seats @0 and @3
/// seed('B', 0)'s keys with `00000000`, then `extra`.
fn room_args(parent: &Made, extra: &[&str]) -> Vec<String> {
    let b0 = seed('B', 0);
    let mut v = s(&[
        "--supersedes",
        &parent.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &two_shapes(),
        "--keys",
    ]);
    v.extend([
        format!("@0={}", zero_fp(&record_at(&b0, 0, 1))),
        key('C', 1, 1),
        key('F', 2, 1),
        format!("@3={}", zero_fp(&record_at(&b0, 3, 1))),
    ]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    v.extend(s(extra));
    v
}

/// A carry-over successor of `parent` replacing seat @2 with seed H at
/// round 1, seats @0 and @3 seed('B', 0)'s keys with `00000000`, then
/// `extra`.
fn carry_args(parent: &Made, extra: &[&str]) -> Vec<String> {
    let b0 = seed('B', 0);
    let mut v = s(&[
        "--supersedes",
        &parent.value(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('H', 2)),
        "--keys",
    ]);
    v.extend([
        format!("@0={}", zero_fp(&record_at(&b0, 0, 0))),
        key('C', 1, 0),
        key('H', 2, 1),
        format!("@3={}", zero_fp(&record_at(&b0, 3, 0))),
    ]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:H",
    ]));
    v.extend(s(extra));
    v
}

/// An md1 without the Fingerprints TLV, `wsh(multi(2,@0,@1,@2))` at per-seat
/// paths, seat @0 seed A, seats @1 and @2 seeds `c1` and `c2` of letter C,
/// every record `00000000`, every typed letter consented, `--same-seed`,
/// then `extra`.
fn up_nofp(c1: &str, c2: &str, extra: &[&str]) -> Up {
    let mut u = Up::new(MULTI);
    u.owners = vec![
        SeedSpec::tag(0, TAG),
        SeedSpec::tag(2, c1),
        SeedSpec::tag(2, c2),
    ];
    u.paths = Paths::PerSeat;
    u.md1_fps = false;
    u.record_fingerprints = false;
    u.roles = Some(if c1 == c2 {
        vec!["alice=creator:A,C".into()]
    } else {
        vec!["alice=creator:A,C".into(), "bob=cosigner:C".into()]
    });
    u.extra = s(&[
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
        "--same-seed",
    ]);
    u.extra.extend(s(extra));
    u
}

/// `upgrade --no-fingerprints` over two seeds of letter C, both records
/// `00000000`: refused (architect xr-nofp-one-letter s1 Q3).
#[test]
fn fj3_nofp_letter_upgrade_two_seeds_refused() {
    let o = up_nofp("m13b-c1", "m13b-c2", &["--no-fingerprints"]).run();
    exit(&o, 2);
    has_line(&err(&o), UP_REFUSAL);
}

/// `upgrade --no-fingerprints` over one seed of letter C at seats @1 and
/// @2, both records `00000000`, no `--seeds`: refused, the card cannot tell.
#[test]
fn fj3_nofp_letter_upgrade_one_seed_refused() {
    let o = up_nofp("m13b-c1", "m13b-c1", &["--no-fingerprints"]).run();
    exit(&o, 2);
    has_line(&err(&o), UP_REFUSAL);
}

/// The remedy: the same two-seed `upgrade` without `--no-fingerprints`
/// mints, its Fingerprints TLV declaring `00000000` at seats @1 and @2.
#[test]
fn fj3_nofp_letter_upgrade_remedy_mints() {
    let o = up_nofp("m13b-c1", "m13b-c2", &[]).run();
    exit(&o, 0);
}

/// Control: two seeds of letter C whose records carry their real
/// fingerprints keep `upgrade`'s own refusal.
#[test]
fn fj3_nofp_letter_upgrade_real_fps_unchanged() {
    let mut u = up_nofp("m13b-c1", "m13b-c2", &["--no-fingerprints"]);
    u.record_fingerprints = true;
    let o = u.run();
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seats @1, @2 have different seeds of letter C: `upgrade` with `--no-fingerprints` cannot seat two seeds that share a letter; keep the Fingerprints TLV",
    );
}

/// Control: the one-seed `upgrade --no-fingerprints` with that seed given
/// (`--seeds`) mints: the seed derives both seats' keys.
#[test]
fn fj3_nofp_letter_upgrade_seed_shows_one_seed() {
    let c = SeedSpec::tag(2, "m13b-c1");
    let sa = seeds_arg(&[&c]);
    let o = up_nofp("m13b-c1", "m13b-c1", &["--no-fingerprints", "--seeds", &sa]).run();
    exit(&o, 0);
}

/// A template of 16 tap leaves, each `pk(@k)` under 16 `older()` locks.
fn big() -> String {
    let mut leaves = Vec::new();
    for k in 0..16 {
        let mut inner = format!("pk(@{k})");
        for m in 0..16 {
            inner = format!("and_v(v:older({}),{inner})", 60000 + k * 100 + m);
        }
        leaves.push(inner);
    }
    fn tree(v: &[String]) -> String {
        if v.len() == 1 {
            return v[0].clone();
        }
        let mid = v.len() / 2;
        format!("{{{},{}}}", tree(&v[..mid]), tree(&v[mid..]))
    }
    format!("tr(UNSPENDABLE(liana),{})", tree(&leaves))
}

/// 31 set-wait rows over 16 units (a file of its own per call).
fn big_rows() -> String {
    let rows: Vec<String> = (1..=31)
        .map(|s| vec![format!("set-wait:{}", 1000 + s); 16].join(" "))
        .collect();
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    crate::m11_common::scratch(
        &format!("fj3-nofp-big-{}-{k}.rows", std::process::id()),
        &rows.join("\n"),
    )
}

/// A 16-seat tap card with the Fingerprints TLV, over the chunked capacity
/// by 42 bytes; seats @0 and @3 are one seed of letter B, both records
/// `00000000`, every other seat a seed of its own letter. `seeds` gives
/// that seed.
fn capacity_cell(seeds: bool) -> std::process::Output {
    use crate::m13a_common::Cr;
    let f = big_rows();
    let mut c = Cr::new(&big()).table(&["--slots", &f]);
    c.owners[0] = SeedSpec::tag(1, crate::m13a_common::TAG);
    c.owners[3] = SeedSpec::tag(1, crate::m13a_common::TAG);
    c.owners[1] = SeedSpec::tag(0, crate::m13a_common::TAG);
    for j in [0u32, 3] {
        let r = zero_fp(&c.record(j));
        c.record_over.insert(j, r);
    }
    let mut c = c.with(&["--accept-typed-letter", "@0", "--accept-typed-letter", "@3"]);
    if seeds {
        c = c.seeds_of(&[0]);
    }
    c.run()
}

/// The capacity refusal of a card with the TLV whose seats @0 and @3 of
/// letter B no given seed shows are one seed: `--no-fingerprints` is no
/// lever there (without the TLV the card would be refused for those seats),
/// so the refusal names the slot table only. With the seed given the flag
/// is a lever again.
#[test]
fn fj3_nofp_letter_capacity_lever_withheld() {
    let o = capacity_cell(false);
    exit(&o, 2);
    let e = err(&o);
    holds(
        &e,
        "shrink the slot table (fewer rows or the `classic` preset)",
    );
    assert!(
        !e.contains("`--no-fingerprints`"),
        "capacity refusal names the flag:\n{e}"
    );
    let o = capacity_cell(true);
    exit(&o, 2);
    holds(&err(&o), "`--no-fingerprints`");
}

/// One real fingerprint and one `00000000` on seats of one letter compare
/// nothing: the flag is no lever (the row `capacity_lever_withheld` has both zero).
#[test]
fn fj3_nofp_letter_capacity_lever_withheld_real_and_zero() {
    use crate::m13a_common::Cr;
    let f = big_rows();
    let mut c = Cr::new(&big()).table(&["--slots", &f]);
    c.owners[0] = SeedSpec::tag(1, crate::m13a_common::TAG);
    c.owners[3] = SeedSpec::tag(1, crate::m13a_common::TAG);
    c.owners[1] = SeedSpec::tag(0, crate::m13a_common::TAG);
    let r = zero_fp(&c.record(3));
    c.record_over.insert(3, r);
    let o = c.with(&["--accept-typed-letter", "@3"]).run();
    exit(&o, 2);
    let e = err(&o);
    assert!(!e.contains("`--no-fingerprints`"), "names the flag:\n{e}");
}

/// Control: the same over-capacity card with the TLV, but only seat @3
/// declares `00000000` and its letter is shared with no other seat, so no
/// two seats of one letter are unshown and `--no-fingerprints` stays a
/// lever. It passes on the base too.
#[test]
fn fj3_nofp_letter_capacity_lever_kept_distinct_letters() {
    use crate::m13a_common::Cr;
    let f = big_rows();
    let mut c = Cr::new(&big()).table(&["--slots", &f]);
    let r = zero_fp(&c.record(3));
    c.record_over.insert(3, r);
    let o = c.with(&["--accept-typed-letter", "@3"]).run();
    exit(&o, 2);
    holds(&err(&o), "`--no-fingerprints`");
}

/// Seat @0 is seed('B', 0) with its real record; seat @3 is the same seed's
/// key as an mk1 plate made `--privacy-preserving`, so it has no
/// fingerprint, on a card with the TLV: the refusal does not offer
/// `--no-fingerprints`, which the new letter refusal would turn back.
#[test]
fn fj3_nofp_letter_no_fp_plate_no_flag_lever() {
    let rec = record_at(&seed('B', 0), 3, 0);
    let (_, rest) = rec.strip_prefix('[').unwrap().split_once('/').unwrap();
    let (path, xpub) = rest.split_once(']').unwrap();
    let kc = mk_codec::KeyCard::new(
        vec![[1, 2, 3, 4]],
        None,
        path.parse::<bitcoin::bip32::DerivationPath>()
            .expect("path"),
        xpub.parse::<bitcoin::bip32::Xpub>().expect("xpub"),
    );
    let plate = mk_codec::encode(&kc).expect("mk1").join(" ");
    let mut a = first_args(
        &seed('B', 0),
        true,
        true,
        &[
            "--accept-stub-mismatch",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@3",
        ],
    );
    let i = a.iter().position(|x| x.starts_with("@3=")).expect("key");
    a[i] = format!("@3={plate}");
    let o = create_output(&a);
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seat 3: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
}

/// `built` stage only (it needs mr#172's `lost-or-stolen` fold in the
/// tree): the remedy card of the C-A cell, with the TLV carrying
/// `00000000` at seats @0 and @3, is read truly by `lost-or-stolen`: with
/// seat @3's plate and signer destroyed and only seat @0 held, shape 1 is
/// lost.
#[test]
fn fj3_nofp_letter_remedy_card_lost_shape_one() {
    let m = create(&first_args(
        &seed('B', 3),
        false,
        false,
        &["--accept-typed-letter", "@0", "--accept-typed-letter", "@3"],
    ));
    let o = los_on(&[&m], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    exit(&o, 0);
    holds(&out(&o), "shape 1: never spendable again");
}

/// The remedy "or pass `--no-fingerprints`" is withheld at a seat with no
/// master fingerprint when the flag would meet the no-TLV letter refusal at
/// another pair of one letter (merge review I-2). A first card, seat map
/// B,C,F,B: seed B's key at @0 with its real fingerprint and at @3 as a
/// `00000000` record, no seed given, seat @2 an mk1 plate without origin
/// fingerprint.
#[test]
fn fj3_nofp_letter_no_fp_known_lever_withheld_where_letter_refusal_follows() {
    let mut a = first_args(
        &seed('B', 0),
        true,
        false,
        &[
            "--accept-stub-mismatch",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@3",
        ],
    );
    let rec = record_at(&seed('F', 0), 2, 0);
    let (_, rest) = rec.strip_prefix('[').unwrap().split_once('/').unwrap();
    let (path, xpub) = rest.split_once(']').unwrap();
    let kc = mk_codec::KeyCard::new(
        vec![[1, 2, 3, 4]],
        None,
        path.parse::<bitcoin::bip32::DerivationPath>()
            .expect("path"),
        xpub.parse::<bitcoin::bip32::Xpub>().expect("xpub"),
    );
    let plate = mk_codec::encode(&kc).expect("mk1").join(" ");
    let i = a.iter().position(|x| x.starts_with("@2=")).expect("key");
    a[i] = format!("@2={plate}");
    let o = create_output(&a);
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seat 2: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
}

/// The same through `upgrade` (an md1 without the Fingerprints TLV): seats
/// @1 and @2 of letter C are `00000000` records, seat @0 an mk1 plate
/// without origin fingerprint.
#[test]
fn fj3_nofp_letter_upgrade_no_fp_known_lever_withheld_where_letter_refusal_follows() {
    let mut u = up_nofp("m13b-c1", "m13b-c2", &[]);
    let p = u.plate(0, false);
    u.record_over.insert(0, p);
    let o = u.run();
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seat 0: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
}

/// The same `upgrade` with the records of seats @1 and @2 carrying their
/// seeds' real, different fingerprints (fold review I-1, run 8e): with the
/// flag `upgrade` refuses two seeds sharing a letter, so the remedy is
/// withheld.
#[test]
fn fj3_nofp_letter_upgrade_no_fp_known_lever_withheld_where_shared_letter_refusal_follows() {
    let mut u = up_nofp("m13b-c1", "m13b-c2", &[]);
    u.record_fingerprints = true;
    let p = u.plate(0, false);
    u.record_over.insert(0, p);
    let o = u.run();
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seat 0: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
}

/// An md1 without the Fingerprints TLV, `wsh(or_d(pk(@0),and_v(v:pkh(@1),
/// after(1260000))))`, both seats at `m/48'/1'/0'/2'`, seat @0 seed `zzp<t>`
/// as an mk1 plate without origin fingerprint, seat @1 seed `zzq0`'s record.
fn up_rule(t: u32) -> Up {
    let mut u = Up::new(crate::m13b_common::OH);
    u.paths = Paths::Shared;
    u.md1_fps = false;
    u.owners[0] = SeedSpec::tag(0, &format!("zzp{t}"));
    u.owners[1] = SeedSpec::tag(1, "zzq0");
    let p = u.plate(0, false);
    u.record_over.insert(0, p);
    u
}

/// The consents `upgrade --no-fingerprints` of [`up_rule`] needs.
const RULE_NOFP: [&str; 5] = [
    "--no-fingerprints",
    "--accept-typed-letter",
    "@0",
    "--accept-typed-letter",
    "@1",
];

/// [`up_rule`] with parent `zzp0`, whose two keys §4's rule seats the other
/// way round by canonical order: with the flag `upgrade` refuses "the
/// heir's seating rule seats …", so the remedy is withheld.
#[test]
fn fj3_nofp_letter_upgrade_no_fp_known_lever_withheld_where_rule_refusal_follows() {
    let u = up_rule(0);
    let f = u.clone().with(&RULE_NOFP).run();
    exit(&f, 2);
    holds(
        &err(&f),
        "mr: the heir's seating rule seats record 2 at @0, not plate 1",
    );
    let o = u.run();
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seat 0: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
}

/// Control: with `zzp1` the rule seats both keys as bound; the remedy is
/// printed and, followed, mints.
#[test]
fn fj3_nofp_letter_upgrade_no_fp_known_lever_kept_where_rule_seats_as_bound() {
    let u = up_rule(1);
    let o = u.run();
    exit(&o, 8);
    has_line(
        &err(&o),
        "mr: seat 0: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint, or pass `--no-fingerprints`",
    );
    let f = u.with(&RULE_NOFP).run();
    exit(&f, 0);
}

/// The same md1, seat @0 the hot child of `zzp0` (`--hot @0`), seat @1 seed
/// `zzq0` as an mk1 plate without origin fingerprint: with the flag §4's
/// rule on the minted card seats the plate at @0, so the remedy is withheld.
#[test]
fn fj3_nofp_letter_upgrade_hot_no_fp_known_lever_withheld_where_rule_refusal_follows() {
    let mut u = Up::new(crate::m13b_common::OH);
    u.paths = Paths::Shared;
    u.md1_fps = false;
    u.owners[1] = SeedSpec::tag(1, "zzq0");
    let mut u = u
        .hot(0, SeedSpec::tag(0, "zzp0"))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    let p = u.plate(1, false);
    u.record_over.insert(1, p);
    let dev = "Alice's phone\n";
    let f = u
        .clone()
        .with(&["--no-fingerprints", "--accept-typed-letter", "@1"])
        .run_in(dev);
    exit(&f, 2);
    holds(
        &err(&f),
        "mr: the heir's seating rule seats plate 1 at @0, not the hot child's key",
    );
    let o = u.run_in(dev);
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: seat 1: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
}
