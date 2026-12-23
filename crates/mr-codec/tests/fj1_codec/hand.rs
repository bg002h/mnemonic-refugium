//! Fold J, slice J1: hand-built cards for the chain-wide checks (spec §5d
//! *Chain-wide checks*), written by the build. Shared by the codec rows
//! (`fj1_codec`) and the CLI rows (`fj1_common`, by `#[path]`), so it
//! names nothing of either.

use md_codec::Descriptor;
use mr_codec::Network;
use mr_codec::card::{self, Card};
use mr_codec::chunked;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{
    AccountSeed, BundleEntry, CardLink, Child, ChildLength, Header, Purpose, SeatMap, SeatRound,
    ShapeHeader, SlotTable,
};

const T: Network = Network::Testnet;

/// A hand-built card for the chain rows, written by the build: each shape
/// `(template in its own @j, its card seats)`, preset `none`; `letters`
/// the written seat map (one 4-bit letter per card seat, A = 0); each
/// shape's Fingerprints TLV entry of card seat `s` is `fp(s)`, none when
/// `fp(s)` is `None`; `axis` and `horizon` shape 0's and the card's.
pub struct Hand<'a> {
    pub link: Option<CardLink>,
    pub letters: Vec<u8>,
    pub s_total: u16,
    pub shapes: Vec<(&'a str, Vec<u8>)>,
    pub rounds: Option<Vec<SeatRound>>,
    pub axis: EpochAxis,
    pub horizon: Option<u8>,
    pub bundle: Option<Vec<mr_codec::header::BundleEntry>>,
}

impl Hand<'_> {
    /// The card, every seat's fingerprint from `fp`.
    pub fn card(&self, fp: &dyn Fn(u8) -> Option<[u8; 4]>) -> Card {
        let addendum = matches!(self.link, Some(CardLink::Addendum { .. }));
        let ds: Vec<Descriptor> = self
            .shapes
            .iter()
            .map(|(t, seats)| {
                let mut d = mr_codec::corpus_m6::keyless(t);
                let fps: Vec<(u8, [u8; 4])> = seats
                    .iter()
                    .enumerate()
                    .filter_map(|(j, &s)| fp(s).map(|f| (j as u8, f)))
                    .collect();
                if !fps.is_empty() {
                    d.tlv.fingerprints = Some(fps);
                }
                card::with_convention_seat_paths(&d, seats, self.rounds.as_deref(), T)
                    .expect("seat paths")
            })
            .collect();
        let units = |d: &Descriptor| mr_codec::walk::unit_walk(d).expect("walk").units.len() as u8;
        let more = self.shapes[1..]
            .iter()
            .zip(&ds[1..])
            .map(|((_, seats), d)| ShapeHeader {
                axis: EpochAxis::none(),
                units: units(d),
                slots: 1,
                table: SlotTable::Preset(0),
                own_wallet: None,
                n: seats.len() as u8,
                mapping: seats.clone(),
            })
            .collect();
        let h = Header {
            axis: self.axis,
            horizon: self.horizon,
            units: units(&ds[0]),
            slots: 1,
            table: SlotTable::Preset(0),
            own_wallet: None,
            seat_map: SeatMap::Written(self.letters.clone()),
            bundle: self.bundle.clone(),
            path_convention: true,
            rounds: self.rounds.clone(),
            more_shapes: more,
            room: self.s_total - self.shapes.len() as u16,
            link: self.link,
            shape0_mapping: addendum.then(|| self.shapes[0].1.clone()),
        };
        let strings = chunked::encode_card_shapes(&h, &ds, T).expect("writes");
        chunked::decode_strings(&strings, T).expect("decodes")
    }
}

/// An addendum of `parent` (σ_base `sigma`, `n_new` seats) over `shapes`,
/// its seat map `letters`; S_total the parent's; a parent seat's
/// fingerprint the parent's, a new seat's `[0xA0 + s, 0, 0, 1]`.
pub fn addendum_of(
    parent: &Card,
    sigma: u8,
    n_new: u8,
    letters: &[u8],
    shapes: &[(&'static str, &[u8])],
) -> Card {
    let pf: Vec<Option<[u8; 4]>> = parent
        .card_seats()
        .fingerprints
        .iter()
        .map(|f| f.map(|f| f.to_bytes()))
        .collect();
    Hand {
        link: Some(CardLink::Addendum {
            parent_set_id: *parent.set_id().as_bytes(),
            sigma_base: sigma,
            n_new,
        }),
        letters: letters.to_vec(),
        s_total: parent.header.s_total(),
        shapes: shapes.iter().map(|(t, s)| (*t, s.to_vec())).collect(),
        rounds: None,
        axis: EpochAxis::none(),
        horizon: None,
        bundle: None,
    }
    .card(&|s| {
        pf.get(usize::from(s))
            .copied()
            .flatten()
            .or(Some([0xA0 + s, 0, 0, 1]))
    })
}

/// The chain-wide checks' cases over base card `n` (fixture N: seats B, C,
/// F; S_total 18; no hot seat), one per check, each `(the chain's cards,
/// the first finding's exact text)`, the failing card last and named by
/// its digest. Check 4's chain is its own base, a hand-built first card
/// with a hot seat.
pub fn wide_check_cases(n: &Card) -> Vec<(Vec<Card>, String)> {
    let dn = n.digest().to_hex();
    let pf: Vec<Option<[u8; 4]>> = n
        .card_seats()
        .fingerprints
        .iter()
        .map(|f| f.map(|f| f.to_bytes()))
        .collect();
    let fp = |s: u8| pf.get(usize::from(s)).copied().flatten();
    let link = Some(CardLink::Addendum {
        parent_set_id: *n.set_id().as_bytes(),
        sigma_base: 2,
        n_new: 0,
    });
    let one = |letters: Vec<u8>, s_total: u16, rounds: Option<Vec<SeatRound>>| Hand {
        link,
        letters,
        s_total,
        shapes: vec![("wsh(multi(1,@0,@1))", vec![0, 1])],
        rounds,
        axis: EpochAxis::none(),
        horizon: None,
        bundle: None,
    };
    let (b, c, f) = (1u8, 2u8, 5u8);
    let mut out = Vec::new();
    // 1. Nine shapes: N's two and seven on one addendum.
    let seven: [(&'static str, &[u8]); 7] = [
        ("wsh(multi(1,@0,@1))", &[0, 1]),
        ("wsh(multi(1,@0,@1))", &[0, 2]),
        ("wsh(multi(1,@0,@1))", &[1, 2]),
        ("wsh(multi(2,@0,@1))", &[0, 1]),
        ("wsh(multi(2,@0,@1))", &[0, 2]),
        ("wsh(multi(2,@0,@1))", &[1, 2]),
        ("wsh(multi(1,@0,@1,@2))", &[0, 1, 2]),
    ];
    out.push((
        vec![n.clone(), addendum_of(n, 2, 0, &[b, c, f], &seven)],
        "this chain has 9 shapes: a chain holds at most 8".to_owned(),
    ));
    // 2. 33 card seats: N's 3, an addendum adding 29 (@3 … @31) in two
    // shapes, another adding 1 (@31 again).
    let t15 = "wsh(multi(1,@0,@1,@2,@3,@4,@5,@6,@7,@8,@9,@10,@11,@12,@13,@14))";
    let t14 = "wsh(multi(1,@0,@1,@2,@3,@4,@5,@6,@7,@8,@9,@10,@11,@12,@13))";
    let s1: Vec<u8> = (3..18).collect();
    let s2: Vec<u8> = (18..32).collect();
    let mut l32 = vec![b, c, f];
    l32.extend((3..32u8).map(|i| i % 16));
    out.push((
        vec![
            n.clone(),
            addendum_of(n, 2, 29, &l32, &[(t15, &s1), (t14, &s2)]),
            addendum_of(n, 4, 1, &l32, &[("wsh(multi(1,@0,@1))", &[0, 31])]),
        ],
        "this chain has 33 card seats: a chain holds at most 32".to_owned(),
    ));
    // 3. New seats at @5 where the chain's next seat is @3.
    let a = addendum_of(
        n,
        2,
        1,
        &[b, c, f, 3, 4, 6],
        &[("wsh(multi(2,@0,@1))", &[0, 5])],
    );
    let text = format!(
        "card {}'s new seats start at @5, but this chain's next seat is @3",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    // 4. The hot seat in shapes of two cards: a first card with J1's
    // template on @0 (B) and @1 (C, the hot seat: parent F's child 24/0,
    // child letter C), and an addendum whose shape uses @1.
    let hot = Hand {
        link: None,
        letters: vec![b, c],
        s_total: 17,
        shapes: vec![(
            "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))",
            vec![0, 1],
        )],
        rounds: None,
        axis: EpochAxis::none(),
        horizon: None,
        bundle: Some(vec![BundleEntry::Account {
            seed: AccountSeed::Letter {
                letter: f,
                child: Some(Child {
                    length: ChildLength::Words24,
                    index: 0,
                    child_letter: c,
                }),
            },
            purpose: Purpose::Bip84,
            account: 0,
        }]),
    }
    .card(&|s| Some([0x10 + s, 2, 3, 4]));
    let a = addendum_of(&hot, 1, 0, &[b, c], &[("wsh(multi(1,@0,@1))", &[0, 1])]);
    let text = format!(
        "seat @1, the hot seat, is in shape 0 of card {} and in shape 0 of card {}: the hot seat is in one shape of a chain",
        hot.digest().to_hex(),
        a.digest().to_hex()
    );
    out.push((vec![hot, a], text));
    // 5. Two equal shapes across cards: N's shape 1 again.
    let a = addendum_of(
        n,
        2,
        0,
        &[b, c],
        &[("wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))", &[0, 1])],
    );
    let text = format!(
        "shape 1 of card {dn} and shape 0 of card {} are the same shape: a chain holds each shape once",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    // 6. A Fingerprints entry in one card's shape and not another's, and
    // one that differs.
    let a = one(vec![b, c], 18, None).card(&|s| (s == 1).then(|| fp(1).expect("C's")));
    let text = format!(
        "malformed: seat @0's Fingerprints entry is in shape 0 of card {dn} but not in shape 0 of card {}",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    let a = one(vec![b, c], 18, None).card(&|s| if s == 0 { Some([9, 9, 9, 9]) } else { fp(s) });
    let text = format!(
        "malformed: seat @0's Fingerprints entry differs between shape 0 of card {dn} and shape 0 of card {}",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    // 7. A repeated value that differs: a letter, a round, S_total, the
    // horizon. (The purpose number: version 0 writes and reads 270028
    // only, so no card can repeat it differently; its text is pinned by
    // the row through `chain_text::repeats`.)
    let a = one(vec![b, 3], 18, None).card(&fp);
    let text = format!(
        "card {} repeats seat @1's letter differently: D where card {dn} has C",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    let a = one(vec![b, c], 18, Some(vec![SeatRound { seat: 1, round: 1 }])).card(&fp);
    let text = format!(
        "card {} repeats seat @1's round differently: 1 where card {dn} has 0",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    let a = one(vec![b, c], 20, None).card(&fp);
    let text = format!(
        "card {} repeats S_total differently: 20 where card {dn} has 18",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    let a = Hand {
        axis: EpochAxis {
            delta_height: Some(52_560),
            ..EpochAxis::none()
        },
        horizon: Some(20),
        shapes: vec![(
            "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
            vec![0, 1],
        )],
        ..one(vec![b, c], 18, None)
    }
    .card(&fp);
    let text = format!(
        "card {} repeats the horizon differently: 20 where card {dn} has none",
        a.digest().to_hex()
    );
    out.push((vec![n.clone(), a], text));
    out
}
