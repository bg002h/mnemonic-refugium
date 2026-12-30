//! Fold I, phase FI-5: seating and per-shape wallet ties (plan
//! `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3 FI-5; spec §3 *Shapes*,
//! "Plate ties" and canonical rule 11 L10106–10110).
//!
//! Every card here is a K = 3 card over three card seats, written by
//! `encode_card_shapes` from payloads built in this file: shape 0 J1 on
//! seats @0, @1; shape 1 a wait-4320 template on seats @0, @2; shape 2 a
//! wait-1000 template on seats @1, @0. Seat @2 is used by shape 1 alone.
//! The expected ties are computed from the shapes' templates as the test
//! built them (md-codec's tie of the payload before it was encoded),
//! never from the decoded card.

use md_codec::Descriptor;
use mr_codec::card::{self, Card};
use mr_codec::chunked;
use mr_codec::corpus_m6 as c6;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{Header, SeatMap, ShapeHeader, SlotTable};
use mr_codec::plates::{self, KeyInput, KeySource, SeatVerb};
use mr_codec::rows::Preset;
use mr_codec::seating::{self, Filler, SeatingCard, SeatingInputs};
use mr_codec::ties::{self, CardKeys, CardTies, Judged, ShapeTie, Verdict, tie_hex};
use mr_codec::{Error, Network};

use bitcoin::bip32::{Fingerprint, Xpub};

const T: Network = Network::Testnet;

/// Shape 0 (and the one-shape control).
const J1: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
/// Shape 1, on card seats @0 and @2.
const WAIT: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))";
/// Shape 2, on card seats @1 and @0.
const LATER: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(1000))))";

// ---- cards ----------------------------------------------------------------

/// A made-up master fingerprint for card seat `s`.
fn fp(s: u8) -> [u8; 4] {
    [0x10 + s, 0x20, 0x30, 0x40]
}

/// `local` keyless, each local seat j at card seat `seats[j]`'s convention
/// path, with the Fingerprints TLV of [`fp`] by card seat, and the Pubkeys
/// TLV entries `keyed` (local seat, key bytes).
fn shape_d(local: &str, seats: &[u8], keyed: &[(u8, [u8; 65])]) -> Descriptor {
    let mut d = c6::keyless(local);
    d.tlv.fingerprints = Some(
        seats
            .iter()
            .enumerate()
            .map(|(j, &s)| (j as u8, fp(s)))
            .collect(),
    );
    if !keyed.is_empty() {
        d.tlv.pubkeys = Some(keyed.to_vec());
    }
    card::with_convention_seat_paths(&d, seats, None, T).expect("seat paths")
}

fn units(d: &Descriptor) -> u8 {
    mr_codec::walk::unit_walk(d).expect("walk").units.len() as u8
}

fn shape_h(d: &Descriptor, mapping: &[u8]) -> ShapeHeader {
    ShapeHeader {
        axis: EpochAxis::none(),
        units: units(d),
        slots: 1,
        table: SlotTable::Preset(Preset::None.id()),
        own_wallet: None,
        n: d.n,
        mapping: mapping.to_vec(),
    }
}

fn card_h(d0: &Descriptor, more: Vec<ShapeHeader>) -> Header {
    Header {
        axis: EpochAxis::none(),
        horizon: None,
        units: units(d0),
        slots: 1,
        table: SlotTable::Preset(Preset::None.id()),
        own_wallet: None,
        seat_map: SeatMap::Identity,
        bundle: None,
        path_convention: true,
        rounds: None,
        more_shapes: more,
        room: 0,
        link: None,
        shape0_mapping: None,
    }
}

/// One synthetic key (chain code ‖ compressed key) for a Pubkeys TLV entry.
fn tlv_key() -> [u8; 65] {
    c6::keyed(J1).tlv.pubkeys.expect("keyed")[0].1
}

/// The three payloads as built; shape 1 keyed at its local seat 1 (card
/// seat @2) when `keyed_seat_2`.
fn payloads(keyed_seat_2: bool) -> Vec<Descriptor> {
    let keyed: Vec<(u8, [u8; 65])> = if keyed_seat_2 {
        vec![(1, tlv_key())]
    } else {
        Vec::new()
    };
    vec![
        shape_d(J1, &[0, 1], &[]),
        shape_d(WAIT, &[0, 2], &keyed),
        shape_d(LATER, &[1, 0], &[]),
    ]
}

fn card_of(ds: &[Descriptor]) -> Card {
    let h = card_h(
        &ds[0],
        vec![shape_h(&ds[1], &[0, 2]), shape_h(&ds[2], &[1, 0])],
    );
    let strings = chunked::encode_card_shapes(&h, ds, T).expect("the card writes");
    chunked::decode_strings(&strings, T).expect("the card decodes")
}

// ---- plates ----------------------------------------------------------------

fn plate(position: usize, seat: u8, sc: &SeatingCard, ties: Vec<[u8; 4]>) -> KeyInput {
    let path = sc.paths().expect("paths")[usize::from(seat)].clone();
    let xpub = match sc.keyed_xpub(seat) {
        Some(x) => x,
        None => SeedSpec::tag(seat, "owner")
            .seed()
            .unwrap()
            .xpub_at(&path, T)
            .unwrap(),
    };
    KeyInput {
        position,
        source: KeySource::Plate { ties },
        fingerprint: Some(Fingerprint::from(fp(seat))),
        path,
        xpub,
    }
}

/// A plate at `seat`'s path whose key is not the card's.
fn other_plate(position: usize, seat: u8, sc: &SeatingCard, ties: Vec<[u8; 4]>) -> KeyInput {
    let path = sc.paths().expect("paths")[usize::from(seat)].clone();
    let xpub = SeedSpec::tag(seat, "someone-else")
        .seed()
        .unwrap()
        .xpub_at(&path, T)
        .unwrap();
    KeyInput {
        position,
        source: KeySource::Plate { ties },
        fingerprint: Some(Fingerprint::from(fp(seat))),
        path,
        xpub,
    }
}

// ---- rows ------------------------------------------------------------------

// ---- ties ------------------------------------------------------------------

/// The seats of the three shapes, by card seat.
const SEATS: [&[u8]; 3] = [&[0, 1], &[0, 2], &[1, 0]];

/// The key of `seat`: the card's own, else its owner's.
fn seat_key(sc: &SeatingCard, seat: u8) -> Xpub {
    sc.keyed_xpub(seat).unwrap_or_else(|| {
        let path = sc.paths().expect("paths")[usize::from(seat)].clone();
        SeedSpec::tag(seat, "owner")
            .seed()
            .unwrap()
            .xpub_at(&path, T)
            .unwrap()
    })
}

/// md-codec's tie of `d` with every seat's key filled in from `key`.
fn md_tie(d: &Descriptor, seats: &[u8], key: impl Fn(u8) -> Xpub) -> [u8; 4] {
    let mut full = d.clone();
    full.tlv.pubkeys = Some(
        seats
            .iter()
            .enumerate()
            .map(|(j, &s)| {
                let x = key(s);
                let mut b = [0u8; 65];
                b[..32].copy_from_slice(x.chain_code.as_bytes());
                b[32..].copy_from_slice(&x.public_key.serialize());
                (j as u8, b)
            })
            .collect(),
    );
    md_codec::compute_wallet_tie(&full).expect("a tie")
}

/// `ds`'s expected ties, one per shape.
fn md_ties(ds: &[Descriptor], sc: &SeatingCard) -> Vec<[u8; 4]> {
    ds.iter()
        .zip(SEATS)
        .map(|(d, seats)| md_tie(d, seats, |s| seat_key(sc, s)))
        .collect()
}

#[test]
fn fi_ties_per_shape() {
    // One tie per shape: md-codec's tie of the shape's payload as built, with
    // every seat's key. A keyless card alone has none, and a shape one key of
    // which is missing neither.
    let ds = payloads(false);
    let card = card_of(&ds);
    let sc = SeatingCard::of(&card, T);
    let want = md_ties(&ds, &sc);
    let ties = CardTies::of_card_with(&card, &|s| Some(seat_key(&sc, s))).expect("ties");
    let got: Vec<_> = ties.shapes.iter().map(|s| s.tie.known().unwrap()).collect();
    assert_eq!(got, want);
    assert!(want[0] != want[1] && want[1] != want[2] && want[0] != want[2]);
    let alone = CardTies::of_card(&card).expect("ties");
    assert_eq!(
        alone.shapes.iter().map(|s| s.tie).collect::<Vec<_>>(),
        vec![
            ShapeTie::KeyMissing(0),
            ShapeTie::KeyMissing(0),
            ShapeTie::KeyMissing(1)
        ]
    );
    let no2 = CardTies::of_card_with(&card, &|s| (s != 2).then(|| seat_key(&sc, s))).unwrap();
    assert_eq!(no2.shapes[0].tie, ShapeTie::Known(want[0]));
    assert_eq!(no2.shapes[1].tie, ShapeTie::KeyMissing(2));
    assert_eq!(no2.shapes[2].tie, ShapeTie::Known(want[2]));
    assert_eq!(no2.for_seat(1), vec![want[0], want[2]]);
    assert_eq!(no2.for_seat(0), Vec::<[u8; 4]>::new());
    // The tie is of the template with its keys: the paths and fingerprints
    // that the card writes beside them change nothing.
    let mut bare = c6::keyless(J1);
    bare.tlv.fingerprints = None;
    assert_eq!(md_tie(&bare, SEATS[0], |s| seat_key(&sc, s)), want[0]);
}

#[test]
fn fi_ties_keyed_shape_takes_its_own_keys() {
    // Shape 1 holds a Pubkeys TLV entry (card seat @2): its tie takes that
    // key, so the run needs seat @0's alone.
    let ds = payloads(true);
    let card = card_of(&ds);
    let sc = SeatingCard::of(&card, T);
    let want = md_ties(&ds, &sc);
    let ties = CardTies::of_card_with(&card, &|s| (s == 0).then(|| seat_key(&sc, s))).unwrap();
    assert_eq!(ties.shapes[1].tie, ShapeTie::Known(want[1]));
    assert_eq!(ties.shapes[0].tie, ShapeTie::KeyMissing(1));
    assert_eq!(ties.for_seat(2), vec![want[1]]);
    assert_eq!(ties.for_seat(1), Vec::<[u8; 4]>::new());
    // Another key at @2 makes another wallet.
    let other = payloads(false);
    let x = SeatingCard::of(&card_of(&other), T);
    assert_ne!(md_ties(&other, &x)[1], want[1]);
}

#[test]
fn fi_ties_plate_minted_with_the_seats_shapes_ties() {
    // A seat's mk1 plate names the wallet of each shape that uses the seat.
    let ds = payloads(false);
    let card = card_of(&ds);
    let sc = SeatingCard::of(&card, T);
    let ties = CardTies::of_card_with(&card, &|s| Some(seat_key(&sc, s))).expect("ties");
    let [t0, t1, t2] = md_ties(&ds, &sc)[..] else {
        panic!("three ties");
    };
    // Seat @0 is in all three shapes, @1 in shapes 0 and 2, @2 in shape 1.
    assert_eq!(ties.for_seat(0), vec![t0, t1, t2]);
    assert_eq!(ties.for_seat(1), vec![t0, t2]);
    assert_eq!(ties.for_seat(2), vec![t1]);
    // Two shapes with one tie give it once.
    let twin = CardTies {
        shapes: vec![ties.shapes[0].clone(), ties.shapes[0].clone()],
    };
    assert_eq!(twin.for_seat(0), vec![t0]);
    // The command carries every one, `--tie` each, in order.
    let path = sc.paths().unwrap()[0].clone();
    let xpub = seat_key(&sc, 0);
    let cmd = plates::mint_command(&xpub, None, &path, &ties.for_seat(0));
    assert!(
        cmd.ends_with(&format!(
            " --tie {} --tie {} --tie {}`",
            tie_hex(&t0),
            tie_hex(&t1),
            tie_hex(&t2)
        )),
        "{cmd}"
    );
    assert_eq!(cmd.matches("--tie ").count(), 3, "{cmd}");
    let cmd = plates::mint_command(&xpub, None, &path, &[]);
    assert!(cmd.ends_with(" --untied`"), "{cmd}");
    // The refusal of a record (`export` takes plates only) names an untied
    // plate: what the run knows of the wallet is not what it was made for.
    for seat in [0u8, 2] {
        let mut rec = plate(1, seat, &sc, Vec::new());
        rec.source = KeySource::Record;
        let mut inputs = SeatingInputs::new(SeatVerb::Export);
        let keys = [rec];
        inputs.keys = &keys;
        let err = seating::seat(&sc, &inputs).expect_err("a record is not a key in export");
        let Error::RecordNotAKey { mint, .. } = err else {
            panic!("want RecordNotAKey, got {err}");
        };
        assert!(mint.ends_with(" --untied`"), "seat {seat}: {mint}");
        assert!(!mint.contains("--tie "), "seat {seat}: {mint}");
    }
}

#[test]
fn fi_ties_plate_may_name_any_shape() {
    // A plate at a seat of several shapes is right for each shape it names;
    // the verdict is each shape's own.
    let ds = payloads(false);
    let card = card_of(&ds);
    let sc = SeatingCard::of(&card, T);
    let [t0, t1, t2] = md_ties(&ds, &sc)[..] else {
        panic!("three ties");
    };
    let odd = [9, 9, 9, 9];
    let judge = |ties: [Vec<[u8; 4]>; 3]| {
        let keys: Vec<KeyInput> = ties
            .into_iter()
            .enumerate()
            .map(|(i, t)| plate(i + 1, i as u8, &sc, t))
            .collect();
        let mut j = Judged::new(&keys, &[]);
        j.add_card(
            &CardKeys {
                card: 0,
                digest: None,
                shapes: ds.iter().zip(SEATS).map(|(d, s)| (d, s.to_vec())).collect(),
                paths: sc.paths().unwrap().to_vec(),
                keys: (0..3).map(|s| Some(seat_key(&sc, s))).collect(),
            },
            &keys,
        )
        .expect("the ties");
        j.judge()
    };
    use Verdict::{Group, Right, Untied, Wrong};
    assert_eq!(
        judge([vec![t0, t1, t2], vec![t0, t2], vec![t1]]),
        vec![Right(2), Right(2), Right(2)]
    );
    // Shape 1's plates name shape 0's wallet and none: seat @2 is in no shape
    // that is right, so shape 1 is wrong, by the plate at @0.
    assert_eq!(
        judge([vec![t0], vec![t0], vec![]]),
        vec![Right(2), Wrong, Group]
    );
    assert_eq!(
        judge([vec![t0, t1], vec![odd], vec![]]),
        vec![Right(1), Right(1), Group]
    );
    assert_eq!(judge([vec![], vec![], vec![]]), vec![Untied; 3]);
    assert_eq!(
        judge([vec![], vec![], vec![odd]]),
        vec![Untied, Wrong, Untied]
    );
}

#[test]
fn fi_ties_shape_0_equals_the_md1() {
    // Shape 0's tie equals that of the (0, 0) md1 `mr` hands out, read back
    // with the keys, on a one-shape card and on a K = 3 card.
    let ds = payloads(false);
    let multi = card_of(&ds);
    let single = {
        let h = card_h(&ds[0], Vec::new());
        let strings = chunked::encode_card_shapes(&h, &ds[..1], T).unwrap();
        chunked::decode_strings(&strings, T).unwrap()
    };
    let mut got = Vec::new();
    for card in [&single, &multi] {
        let sc = SeatingCard::of(card, T);
        let key = |s: u8| seat_key(&sc, s);
        let md1 = card.md1_00().expect("the (0, 0) md1");
        let from_md1 = md_codec::decode_md1_string(&md1.strings[0]).expect("md1 reads");
        let ties = CardTies::of_card_with(card, &|s| Some(key(s))).expect("ties");
        assert_eq!(
            ties.shapes[0].tie,
            ShapeTie::Known(md_tie(&from_md1, SEATS[0], key))
        );
        got.push(ties.shapes[0].tie);
    }
    assert_eq!(got[0], got[1]);
}
/// The K = 1 control of the keyed-seat row: J1 with card seat @1 keyed.
fn control() -> SeatingCard {
    let d = shape_d(J1, &[0, 1], &[(1, tlv_key())]);
    let h = card_h(&d, Vec::new());
    let strings = chunked::encode_card_shapes(&h, std::slice::from_ref(&d), T).unwrap();
    SeatingCard::of(&chunked::decode_strings(&strings, T).unwrap(), T)
}

#[test]
fn fi_card_seating_keyed_seat_only_in_shape_1_pubkeys_tlv() {
    // Spec L10106–10110 (rule 11), L10126–10133 and plan D3 (O5): card seat
    // @2 is used by shape 1 alone and shape 1's Pubkeys TLV keys it. Its
    // mk1 plate is minted with shape 1's stub alone (the spec's plate).
    let ds = payloads(true);
    let card = card_of(&ds);
    let sc = SeatingCard::of(&card, T);

    let want = md_ties(&ds, &sc);
    let s1 = want[1];
    let ties = CardTies::of_card_with(&card, &|s| Some(seat_key(&sc, s))).expect("ties");
    assert_eq!(ties.for_seat(2), vec![s1], "shape 1's tie alone");
    assert!(sc.keyed_xpub(2).is_some(), "the card keys seat @2");
    assert!(sc.keyed_xpub(0).is_none() && sc.keyed_xpub(1).is_none());

    // The plates of seats @0 and @1 name the wallets of the shapes that use
    // them; the plate at @2 is the card's key.
    let run = |third: KeyInput, verb: SeatVerb| {
        let keys = [
            plate(1, 0, &sc, ties.for_seat(0)),
            plate(2, 1, &sc, ties.for_seat(1)),
            third,
        ];
        let mut inputs = SeatingInputs::new(verb);
        inputs.keys = &keys;
        seating::seat(&sc, &inputs)
    };
    let seated = run(plate(3, 2, &sc, vec![s1]), SeatVerb::Verify)
        .unwrap_or_else(|e| panic!("the matching plate is seated: {e}"));
    let f = seated.seats[2].as_ref().expect("seat @2 filled");
    assert_eq!(f.filler, Filler::PubkeysTlv, "seated by step (a0)");
    assert_eq!(f.xpub, sc.keyed_xpub(2).unwrap(), "from the card's xpub");
    assert!(
        seated.warnings.iter().all(|w| !w.contains("stub")),
        "{:?}",
        seated.warnings
    );

    // A plate at @2 with another xpub is refused as a shape-0 keyed seat's
    // would be: the same refusal, seat @2.
    let err = run(other_plate(3, 2, &sc, vec![s1]), SeatVerb::Verify)
        .expect_err("another key at a keyed seat");
    assert_eq!(
        err,
        Error::KeyedSeatMismatch {
            seat: 2,
            input: "plate 3".into()
        }
    );
    let csc = control();
    let ckeys = [
        plate(1, 0, &csc, Vec::new()),
        other_plate(2, 1, &csc, Vec::new()),
    ];
    let mut cin = SeatingInputs::new(SeatVerb::Verify);
    cin.keys = &ckeys;
    let cerr = seating::seat(&csc, &cin).expect_err("the control refuses too");
    assert_eq!(
        cerr,
        Error::KeyedSeatMismatch {
            seat: 1,
            input: "plate 2".into()
        }
    );
    assert_eq!(
        err.to_string(),
        cerr.to_string()
            .replace("seat 1:", "seat 2:")
            .replace("plate 2", "plate 3")
    );
}

/// Spec §2 *ties*, `create` of a later card: the new card's shape, at seats
/// @0 and @2, is a wallet that this run makes, and the plates name another
/// one. The older card's shapes are at @0 and @1, and (`two`) at @2 and @1,
/// with or without the key of @1 in the run.
#[test]
fn e175_judge_older_plates() {
    let ds = payloads(false);
    let sc = SeatingCard::of(&card_of(&ds), T);
    let key = |s: u8| Some(seat_key(&sc, s));
    let known = ties::shape_tie(&ds[0], &[0, 1], &key)
        .expect("a tie")
        .known()
        .expect("every key");
    let no_card = [9u8, 9, 9, 9];
    let judged =
        |name: [u8; 4], key1: bool, two: bool, renewed: Option<bool>, kept: &[(usize, bool)]| {
            let keys = [plate(1, 0, &sc, vec![name]), plate(2, 2, &sc, vec![name])];
            let mut j = Judged::new(&keys, &[]);
            let paths = sc.paths().expect("paths");
            let mut add = |card: usize, shapes: Vec<(&Descriptor, Vec<u8>)>, with: &[u8]| {
                let c = CardKeys {
                    card,
                    digest: (card > 0).then(|| "0123456789abcdef".to_owned()),
                    shapes,
                    paths: paths.clone(),
                    keys: (0..3)
                        .map(|s| with.contains(&s).then(|| seat_key(&sc, s)))
                        .collect(),
                };
                j.add_card(&c, &keys).expect("the shape");
            };
            add(0, vec![(&ds[1], vec![0, 2])], &[0, 1, 2]);
            let mut older = vec![(&ds[0], vec![0, 1])];
            if two {
                older.push((&ds[0], vec![2, 1]));
            }
            add(1, older, if key1 { &[0, 1, 2] } else { &[0, 2] });
            j.renewed.extend(renewed.map(|_| 0));
            j.declared = renewed == Some(true);
            j.kept.extend(kept.iter().copied());
            let r = j.report(SeatVerb::Create, &|c| c == 0, false, false);
            (j.judge()[0], r)
        };
    let verdict = |name, key1, renewed, kept: &[_]| judged(name, key1, true, renewed, kept);
    let both = [(1, true), (2, true)];
    // The older card's wallet, or one that may be: taken.
    for (name, key1) in [(known, true), (known, false), (no_card, false)] {
        let (v, r) = verdict(name, key1, Some(true), &both);
        assert_eq!(v, Verdict::Older);
        assert!(r.refusal.is_none());
        assert!(
            r.notes
                .iter()
                .any(|n| n.starts_with("note: no key plate names the wallet of shape 0, "))
        );
    }
    let refused = |v: Verdict, r: ties::TieReport| {
        assert_eq!(v, Verdict::Wrong);
        assert!(r.notes.iter().all(|n| !n.contains("taken")));
        r.refusal.expect("refused").to_string()
    };
    let (cannot, no_such) = ("cannot tell the two apart", "no card given makes 09090909");
    // Every older wallet is known, and it is none of them.
    let (v, r) = verdict(no_card, true, Some(true), &both);
    let t = refused(v, r);
    assert!(t.contains(no_such) && !t.contains(cannot), "{t}");
    // A wallet of the older card is not known, but it does not use @2, so no
    // plate of @2 can name it.
    let (v, r) = judged(no_card, false, false, Some(true), &both);
    let t = refused(v, r);
    assert!(t.contains(no_such) && !t.contains(cannot), "{t}");
    // One plate, or some seat of the new card, without a declared
    // fingerprint: it says why.
    for (declared, kept) in [(true, [(1, true), (2, false)]), (false, both)] {
        let (v, r) = verdict(no_card, false, Some(declared), &kept);
        let t = refused(v, r);
        assert!(t.contains(cannot) && !t.contains(no_such), "{t}");
    }
    // A plate at a changed seat, or no declared fingerprints and a shape of the
    // same wallet as before.
    for (renewed, kept) in [(Some(true), &both[..1]), (None, &both[..]), (None, &[][..])] {
        let (v, r) = verdict(no_card, false, renewed, kept);
        let t = refused(v, r);
        assert!(!t.contains(cannot) && !t.contains(no_such), "{t}");
    }
}

// ---- support: seating reads every shape's sorted groups ---------------------

/// Plan D3 / FI-5: `SeatingCard::sorted_groups` maps each shape's sorted
/// groups (spec §4: "a sorted group whose placeholders occur nowhere else")
/// to card seats, and a group counts when none of its seats is used in
/// another shape outside an equal group. Not a TRACE row (the plan's FI-5
/// rows are the seven above).
#[test]
fn sorted_groups_over_every_shape_support() {
    let sorted3 = "wsh(sortedmulti(2,@0,@1,@2))";
    let groups = |t1: &str, seats1: &[u8]| {
        let d0 = shape_d(sorted3, &[0, 1, 2], &[]);
        let d1 = shape_d(t1, seats1, &[]);
        let h = card_h(&d0, vec![shape_h(&d1, seats1)]);
        let strings = chunked::encode_card_shapes(&h, &[d0, d1], T).expect("writes");
        let card = chunked::decode_strings(&strings, T).expect("decodes");
        SeatingCard::of(&card, T)
            .sorted_groups()
            .expect("groups")
            .into_iter()
            .map(|g| g.into_iter().collect::<Vec<u8>>())
            .collect::<Vec<_>>()
    };
    // Shape 1 on seats of its own: shape 0's group stands.
    assert_eq!(groups("wsh(multi(2,@0,@1))", &[3, 4]), vec![vec![0, 1, 2]]);
    // Shape 1 uses seat @0 outside a group: shape 0's does not.
    assert_eq!(
        groups("wsh(multi(2,@0,@1))", &[0, 3]),
        Vec::<Vec<u8>>::new()
    );
    // The same group in both shapes: once.
    assert_eq!(
        groups("wsh(sortedmulti(1,@0,@1,@2))", &[0, 1, 2]),
        vec![vec![0, 1, 2]]
    );
    // Another group on seat @0: neither stands.
    assert_eq!(
        groups("wsh(sortedmulti(2,@0,@1))", &[0, 3]),
        Vec::<Vec<u8>>::new()
    );
    // A group of shape 1 alone, in card seats.
    assert_eq!(
        groups("wsh(sortedmulti(2,@0,@1))", &[3, 4]),
        vec![vec![0, 1, 2], vec![3, 4]]
    );
}
