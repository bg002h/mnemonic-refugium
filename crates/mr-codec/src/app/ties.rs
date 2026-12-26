//! The verdict on the key plates of a run of several cards ([`mr_codec::ties`]):
//! which key each seat of each card given has.

use crate::app::common::Failure;
use bitcoin::bip32::{Fingerprint, Xpub};
use mr_codec::card::Card;
use mr_codec::plates::{KeyInput, SeatVerb};
use mr_codec::seating::{self, SeatFill, SeatingCard, SeatingInputs};
use mr_codec::seeds::{Seed, SeedSet};
use mr_codec::ties::{CardKeys, Judged};
use mr_codec::{Error, Network};

/// The inputs of a run as they were given, before any was taken out for
/// another card.
#[derive(Clone, Copy)]
pub struct Given<'a> {
    /// The keys, plates and records.
    pub keys: &'a [KeyInput],
    /// The seeds.
    pub seeds: Option<&'a [Seed]>,
    /// The verb, which says whether a record is a key.
    pub verb: SeatVerb,
}

/// One seat of a card whose key the run has: its place and its key.
pub struct Held {
    /// The seat.
    pub seat: u8,
    /// Its origin path there.
    pub path: bitcoin::bip32::DerivationPath,
    /// The key.
    pub xpub: Xpub,
}

/// The seats of `sc` that `fills` fills.
pub fn held(sc: &SeatingCard, fills: &[Option<SeatFill>]) -> Result<Vec<Held>, Error> {
    Ok((0u8..)
        .zip(sc.paths()?)
        .zip(fills)
        .filter_map(|((seat, path), f)| {
            Some(Held {
                seat,
                path,
                xpub: f.as_ref()?.xpub,
            })
        })
        .collect())
}

/// Each seat's key on card `c`, which is not the one the run seats: the
/// card's own, else the key `first` holds at the same seat and path, else
/// the one a seating of that card alone finds among the keys and seeds
/// given. A key the run does not have is `None`: a card given beside
/// another need not have its whole kit here.
pub fn keys_of(
    cards: &[Card],
    c: usize,
    network: Network,
    first: &[Held],
    given: Given,
) -> Result<Vec<Option<Xpub>>, Error> {
    let sc = crate::app::common::chain_seating_card(cards, c, network);
    let paths = sc.paths()?;
    let keys: Vec<KeyInput> = given
        .keys
        .iter()
        .filter(|k| (k.is_plate() || given.verb.records_are_keys()) && paths.contains(&k.path))
        .cloned()
        .collect();
    let seeds = given.seeds.map(|v| SeedSet {
        seeds: v
            .iter()
            .filter(|s| {
                cards[c].seat_letters.contains(&s.letter())
                    || sc.hot.is_some_and(|h| h.parent == s.letter())
            })
            .cloned()
            .collect(),
        ..SeedSet::default()
    });
    let mut inputs = SeatingInputs::new(SeatVerb::Export);
    // A record left among the keys is one the verb takes as a key.
    inputs.record_verb = Some(SeatVerb::Verify);
    inputs.keys = &keys;
    inputs.seeds = seeds.as_ref();
    let alone = seating::seat(&sc, &inputs).ok();
    Ok((0u8..)
        .zip(&paths)
        .map(|(i, p)| {
            sc.keyed_xpub(i)
                .or_else(|| {
                    first
                        .iter()
                        .find(|h| h.seat == i && h.path == *p)
                        .map(|h| h.xpub)
                })
                .or_else(|| {
                    let f = alone.as_ref()?.seats.get(usize::from(i))?;
                    f.as_ref().map(|f| f.xpub)
                })
        })
        .collect())
}

/// The key plates of a run against every shape of `cards`, card `at` seated
/// with the keys `first`. `None` when no key plate was given: such a run
/// says nothing on ties.
pub fn judged(
    cards: &[Card],
    at: usize,
    network: Network,
    first: &[Held],
    given: Given,
) -> Result<Option<Judged>, Failure> {
    if !given.keys.iter().any(KeyInput::is_plate) {
        return Ok(None);
    }
    let scs: Vec<SeatingCard> = (0..cards.len())
        .map(|c| crate::app::common::chain_seating_card(cards, c, network))
        .collect();
    let mut out = Judged::new(given.keys, &declared(&scs));
    let mut seen = std::collections::BTreeSet::new();
    let order = std::iter::once(at).chain((0..cards.len()).filter(|c| *c != at));
    for c in order {
        let digest = cards[c].digest().to_hex();
        // A card given twice is one card.
        if !seen.insert(digest.clone()) {
            continue;
        }
        let sc = &scs[c];
        let keys = if c == at {
            let mut keys: Vec<Option<Xpub>> = (0..sc.letters.len())
                .map(|i| sc.keyed_xpub(i as u8))
                .collect();
            for h in first {
                if let Some(k) = keys.get_mut(usize::from(h.seat)) {
                    *k = Some(h.xpub);
                }
            }
            keys
        } else {
            keys_of(cards, c, network, first, given)?
        };
        out.add_card(
            &CardKeys {
                card: c,
                digest: (c != at).then_some(digest),
                shapes: sc.shapes(),
                paths: sc.paths()?,
                keys,
            },
            given.keys,
        )?;
        if sc.chain.parent_missing {
            out.parentless.insert(c);
        }
    }
    Ok(Some(out))
}

/// The shapes for which `mr verify` of `cards[0]`, with every other card
/// given, refuses the key plates among `keys`: [`judged`] and its report, as
/// that run has them. `keys` holds a key for every seat of every card; a
/// record stands for a seed's key.
pub fn refused_shapes(
    cards: &[Card],
    network: Network,
    keys: &[KeyInput],
) -> Result<Vec<mr_codec::chain_text::RefusedShape>, Failure> {
    let sc = crate::app::common::chain_seating_card(cards, 0, network);
    let paths = sc.paths()?;
    let used: std::collections::BTreeSet<u8> =
        sc.shapes().into_iter().flat_map(|(_, s)| s).collect();
    let first: Vec<Held> = used
        .into_iter()
        .filter_map(|seat| {
            let path = paths.get(usize::from(seat))?;
            let k = keys.iter().find(|k| k.path == *path)?;
            Some(Held {
                seat,
                path: path.clone(),
                xpub: k.xpub,
            })
        })
        .collect();
    let verb = SeatVerb::Verify;
    let given = Given {
        keys,
        seeds: None,
        verb,
    };
    let Some(j) = judged(cards, 0, network, &first, given)? else {
        return Ok(Vec::new());
    };
    if j.report(verb, &|_| true, false, false).refusal.is_none() {
        return Ok(Vec::new());
    }
    Ok(j.wrong()
        .into_iter()
        .map(|s| mr_codec::chain_text::RefusedShape {
            name: s.name.clone(),
            seats: s.seats.clone(),
            card: s.of_card.clone(),
        })
        .collect())
}

/// The master fingerprints the cards declare, `00000000` left out.
pub fn declared(scs: &[SeatingCard]) -> Vec<Fingerprint> {
    scs.iter()
        .flat_map(|sc| (0..sc.letters.len()).filter_map(|i| sc.fingerprint(i as u8)))
        .filter(|f| f.to_bytes() != [0u8; 4])
        .collect()
}
