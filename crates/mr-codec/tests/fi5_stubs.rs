//! Fold I, phase FI-5: seating and per-shape stubs (plan
//! `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3 FI-5; spec §3 *Shapes*,
//! "Plate stubs" L10121–10133 and canonical rule 11 L10106–10110).
//!
//! Every card here is a K = 3 card over three card seats, written by
//! `encode_card_shapes` from payloads built in this file: shape 0 J1 on
//! seats @0, @1; shape 1 a wait-4320 template on seats @0, @2; shape 2 a
//! wait-1000 template on seats @1, @0. Seat @2 is used by shape 1 alone.
//! The expected stubs are computed from the shapes' templates as the test
//! built them (md-codec's identity of the payload before it was encoded),
//! never from the decoded card.

use md_codec::Descriptor;
use mr_codec::card::{self, Card};
use mr_codec::chunked;
use mr_codec::corpus_m6 as c6;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{Header, SeatMap, ShapeHeader, SlotTable};
use mr_codec::plates::{self, CardStubSet, KeyInput, KeySource, SeatVerb};
use mr_codec::rows::Preset;
use mr_codec::seating::{self, Filler, SeatingCard, SeatingInputs};
use mr_codec::{Error, Network};

use bitcoin::bip32::Fingerprint;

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

fn first4(b: &[u8; 16]) -> [u8; 4] {
    [b[0], b[1], b[2], b[3]]
}

/// md-codec's template id of `d`, first 4 bytes.
fn template_stub(d: &Descriptor) -> [u8; 4] {
    first4(
        md_codec::identity::compute_wallet_descriptor_template_id(d)
            .expect("template id")
            .as_bytes(),
    )
}

/// md-codec's `WalletPolicyId` of `d`, first 4 bytes.
fn policy_stub(d: &Descriptor) -> [u8; 4] {
    first4(
        md_codec::identity::compute_wallet_policy_id(d)
            .expect("policy id")
            .as_bytes(),
    )
}

// ---- plates ----------------------------------------------------------------

fn plate(position: usize, seat: u8, sc: &SeatingCard, stubs: Vec<[u8; 4]>) -> KeyInput {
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
        source: KeySource::Plate { stubs },
        fingerprint: Some(Fingerprint::from(fp(seat))),
        path,
        xpub,
    }
}

/// A plate at `seat`'s path whose key is not the card's.
fn other_plate(position: usize, seat: u8, sc: &SeatingCard, stubs: Vec<[u8; 4]>) -> KeyInput {
    let path = sc.paths().expect("paths")[usize::from(seat)].clone();
    let xpub = SeedSpec::tag(seat, "someone-else")
        .seed()
        .unwrap()
        .xpub_at(&path, T)
        .unwrap();
    KeyInput {
        position,
        source: KeySource::Plate { stubs },
        fingerprint: Some(Fingerprint::from(fp(seat))),
        path,
        xpub,
    }
}

// ---- rows ------------------------------------------------------------------

#[test]
fn fi_stubs_per_shape_template_id() {
    // Spec L10121: "shape k's stub is md's template id of P⁺_k, the shape's
    // template at /<0;1>/* as rebuilt". A keyless card: each shape's printed
    // stub is the template id of its payload as built, and no shape has a
    // second accepted form.
    let ds = payloads(false);
    let card = card_of(&ds);
    let set = CardStubSet::of_card(&card).expect("stubs");
    assert_eq!(set.shapes.len(), 3, "one entry per shape");
    for (k, d) in ds.iter().enumerate() {
        let want = template_stub(d);
        assert_eq!(set.shapes[k].stubs.printed, want, "shape {k}");
        assert_eq!(set.shapes[k].stubs.template, None, "shape {k} is keyless");
        // The template alone, as the standalone keyless template has it.
        assert_eq!(want, template_stub(&c6::keyless([J1, WAIT, LATER][k])));
    }
    // Three templates, three stubs.
    let all = set.printed();
    assert_eq!(all.len(), 3);
    assert_ne!(all[0], all[1]);
    assert_ne!(all[1], all[2]);
    assert_ne!(all[0], all[2]);
}

#[test]
fn fi_stubs_keyed_shape_wallet_policy_id_and_template_id() {
    // Spec L10121–10124: "or on a keyed shape the `WalletPolicyId` Q40
    // prints for that shape, the template id also accepted". Shape 1 holds
    // a Pubkeys TLV entry (card seat @2): its printed stub is its
    // `WalletPolicyId`, its template id also accepted; the keyless shapes 0
    // and 2 keep the template id alone.
    let ds = payloads(true);
    let card = card_of(&ds);
    let set = CardStubSet::of_card(&card).expect("stubs");
    let s1 = &set.shapes[1].stubs;
    assert_eq!(s1.printed, policy_stub(&ds[1]));
    assert_eq!(s1.template, Some(template_stub(&ds[1])));
    assert_ne!(s1.printed, template_stub(&ds[1]));
    assert!(s1.accepts(&policy_stub(&ds[1])));
    assert!(s1.accepts(&template_stub(&ds[1])));
    for k in [0, 2] {
        assert_eq!(
            set.shapes[k].stubs.printed,
            template_stub(&ds[k]),
            "shape {k}"
        );
        assert_eq!(set.shapes[k].stubs.template, None, "shape {k}");
    }
}

#[test]
fn fi_stubs_plate_minted_with_the_seats_shapes_stubs() {
    // Spec L10126–10127: "a seat's mk1 plate is minted with the distinct
    // stubs of the shapes that use the seat (1 … 255 stubs)".
    let ds = payloads(false);
    let card = card_of(&ds);
    let set = CardStubSet::of_card(&card).expect("stubs");
    let (s0, s1, s2) = (
        template_stub(&ds[0]),
        template_stub(&ds[1]),
        template_stub(&ds[2]),
    );
    // Seat @0 is in all three shapes, @1 in shapes 0 and 2, @2 in shape 1.
    assert_eq!(set.for_seat(0), vec![s0, s1, s2]);
    assert_eq!(set.for_seat(1), vec![s0, s2]);
    assert_eq!(set.for_seat(2), vec![s1]);
    // Distinct: two shapes with one stub give it once.
    let twin = CardStubSet {
        shapes: vec![set.shapes[0].clone(), set.shapes[0].clone()],
    };
    assert_eq!(twin.for_seat(0), vec![s0]);
    // The command carries every one, `--policy-id-stub` each, in order.
    let sc = SeatingCard::of(&card, T);
    let path = sc.paths().unwrap()[0].clone();
    let xpub = SeedSpec::tag(0, "owner")
        .seed()
        .unwrap()
        .xpub_at(&path, T)
        .unwrap();
    let cmd = plates::mint_command(&xpub, None, &path, &set.for_seat(0));
    let flags: Vec<&str> = cmd.matches("--policy-id-stub ").collect();
    assert_eq!(flags.len(), 3, "{cmd}");
    let want = format!(
        "--policy-id-stub {} --policy-id-stub {} --policy-id-stub {}`",
        plates::stub_hex(&s0),
        plates::stub_hex(&s1),
        plates::stub_hex(&s2)
    );
    assert!(cmd.ends_with(&want), "{cmd}");
    // A one-stub seat's line is the single-stub line the build printed.
    let cmd2 = plates::mint_command(&xpub, None, &path, &set.for_seat(2));
    assert!(
        cmd2.ends_with(&format!("--policy-id-stub {}`", plates::stub_hex(&s1))),
        "{cmd2}"
    );
    assert_eq!(cmd2.matches("--policy-id-stub ").count(), 1);
    // The refusal of a record (`export` takes plates only) names the same
    // command, with the stubs of the shapes that use the record's seat.
    for (seat, want) in [(0u8, vec![s0, s1, s2]), (2, vec![s1])] {
        let mut rec = plate(1, seat, &sc, Vec::new());
        rec.source = KeySource::Record;
        let mut inputs = SeatingInputs::new(SeatVerb::Export);
        let keys = [rec];
        inputs.keys = &keys;
        let err = seating::seat(&sc, &inputs).expect_err("a record is not a key in export");
        let Error::RecordNotAKey { mint, .. } = err else {
            panic!("want RecordNotAKey, got {err}");
        };
        let flags = want
            .iter()
            .map(|s| format!("--policy-id-stub {}", plates::stub_hex(s)))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(mint.ends_with(&format!("{flags}`")), "seat {seat}: {mint}");
    }
}

/// The K = 1 control of the keyed-seat row: J1 with card seat @1 keyed, its
/// plates minted with its stub.
fn control() -> (SeatingCard, Vec<[u8; 4]>) {
    let d = shape_d(J1, &[0, 1], &[(1, tlv_key())]);
    let h = card_h(&d, Vec::new());
    let strings = chunked::encode_card_shapes(&h, std::slice::from_ref(&d), T).unwrap();
    let card = chunked::decode_strings(&strings, T).unwrap();
    let sc = SeatingCard::of(&card, T);
    (sc, vec![policy_stub(&d)])
}

#[test]
fn fi_card_seating_keyed_seat_only_in_shape_1_pubkeys_tlv() {
    // Spec L10106–10110 (rule 11), L10126–10133 and plan D3 (O5): card seat
    // @2 is used by shape 1 alone and shape 1's Pubkeys TLV keys it. Its
    // mk1 plate is minted with shape 1's stub alone (the spec's plate).
    let ds = payloads(true);
    let card = card_of(&ds);
    let sc = SeatingCard::of(&card, T);
    let s1 = policy_stub(&ds[1]);
    let set = CardStubSet::of_card(&card).expect("stubs");
    assert_eq!(set.for_seat(2), vec![s1], "shape 1's stub alone");
    assert!(sc.keyed_xpub(2).is_some(), "the card keys seat @2");
    assert!(sc.keyed_xpub(0).is_none() && sc.keyed_xpub(1).is_none());

    // The plates of seats @0 and @1 carry the stubs of the shapes that use
    // them; the plate at @2 is the card's key.
    let run = |third: KeyInput, verb: SeatVerb| {
        let keys = [
            plate(1, 0, &sc, set.for_seat(0)),
            plate(2, 1, &sc, set.for_seat(1)),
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
    let (csc, cstubs) = control();
    let ckeys = [
        plate(1, 0, &csc, cstubs.clone()),
        other_plate(2, 1, &csc, cstubs.clone()),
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

#[test]
fn fi_stubs_check_passes_any_stub_of_any_shape() {
    // Spec L10132: "the stub check passes a plate when any stub it carries
    // is any shape's".
    let ds = payloads(true);
    let card = card_of(&ds);
    let set = CardStubSet::of_card(&card).expect("stubs");
    let (s0, s1, s2) = (
        template_stub(&ds[0]),
        policy_stub(&ds[1]),
        template_stub(&ds[2]),
    );
    let t1 = template_stub(&ds[1]);
    let sc = SeatingCard::of(&card, T);
    let check = |stubs: Vec<[u8; 4]>| {
        let keys = [plate(1, 0, &sc, stubs)];
        plates::check_stubs(set.clone(), &keys, SeatVerb::Member, false, false)
    };
    // Any one shape's stub, alone: shape 0's, shape 1's `WalletPolicyId`,
    // its template id (the keyed shape accepts both), shape 2's.
    for stubs in [vec![s0], vec![s1], vec![t1], vec![s2]] {
        assert_eq!(check(stubs.clone()), Ok(vec![]), "{stubs:02x?}");
    }
    // Several stubs, one of them a shape's.
    assert_eq!(check(vec![[9, 9, 9, 9], s2]), Ok(vec![]));
    assert_eq!(check(vec![s0, s1, s2]), Ok(vec![]));
    // None of them: refused, the expected stubs named.
    let err = check(vec![[9, 9, 9, 9], [8, 8, 8, 8]]).expect_err("no shape's stub");
    let Error::StubMismatch { expected, .. } = err else {
        panic!("want StubMismatch, got {err}");
    };
    for s in [s0, s2] {
        assert!(expected.contains(&plates::stub_hex(&s)), "{expected}");
    }
    assert!(expected.contains(&plates::stub_hex(&s1)), "{expected}");
}

#[test]
fn fi_stubs_shape_0_equals_the_md1() {
    // Spec L10133 (guard): "shape 0's stub equals the (0, 0) md1's, so
    // upgraded plates keep matching". A one-shape card, and shape 0 of a
    // K = 3 card: the stub of the (0, 0) md1 `mr` hands out, read back as
    // `mk encode --from-md1` reads it.
    let ds = payloads(false);
    let multi = card_of(&ds);
    let single = {
        let h = card_h(&ds[0], Vec::new());
        let strings = chunked::encode_card_shapes(&h, &ds[..1], T).unwrap();
        chunked::decode_strings(&strings, T).unwrap()
    };
    for card in [&single, &multi] {
        let md1 = card.md1_00().expect("the (0, 0) md1");
        let from_md1 = md_codec::decode_md1_string(&md1.strings[0]).expect("md1 reads");
        assert_eq!(
            plates::card_stub(&from_md1).unwrap(),
            plates::card_stub(card.descriptor()).unwrap()
        );
    }
    // Shape 0 of the K = 3 card is the one-shape card's.
    assert_eq!(
        plates::card_stub(single.descriptor()).unwrap(),
        plates::card_stub(multi.descriptor()).unwrap()
    );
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
