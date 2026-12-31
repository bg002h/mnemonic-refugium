//! Spec §5d *What `create` checks, in order*: a chain run of `create`
//! (`--addendum-to` or `--supersedes`). [`prelude`] runs steps 2 to 9 and
//! hands [`ChainRun`] to `create::run_numbered`, which runs step 10 (today's
//! checks on the new card) with the chain's inputs.

use bitcoin::bip32::{DerivationPath, Fingerprint};
use std::collections::{BTreeMap, BTreeSet};

use mr_codec::Network;
use mr_codec::card::{self, Card};
use mr_codec::chain::{Chain, ChainError};
use mr_codec::chain_text::{self, ChainFlag, NoLetterFor};
use mr_codec::header::{AccountSeed, BundleEntry, CardLink, letter_char};
use mr_codec::seeds::SeedSet;
use mr_codec::template::{self, Keys as TemplateKeys};

use super::shapes::{self, ShapeSpec};
use super::sibling::{self, Given};
use super::{CreateRequest, seedrun};
use crate::app::common::{Failure, Report};
use crate::app::keys::Keys;

/// The card a chain run makes (spec §5d *The three card kinds*, *Two
/// kinds*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `--addendum-to`.
    Addendum,
    /// `--supersedes` without `--room`.
    CarryOver,
    /// `--supersedes` with `--room`.
    Room,
}

/// One card given to the chain run (spec §5d step 2): the `--addendum-to`
/// or `--supersedes` card first, then each `--card` in the order given.
pub(crate) struct ChainCard {
    /// `--addendum-to`, `--supersedes` or `--card`.
    pub flag: &'static str,
    /// Its strings, as `common::card_value_strings` splits the value.
    pub strings: Vec<String>,
    /// The decoded card.
    pub card: Card,
    /// `sibling::read_one`'s `Given` for it (its `flag` the chain flag):
    /// `hotrun::history` resolves `--compromised` and `--hot-on` over these
    /// first (step H, H3), and nothing else reads it.
    pub given: Given,
}

/// What steps 2 to 9 decided, for step 10 (`create::run_numbered`).
pub(crate) struct ChainRun {
    /// The kind of card made.
    pub kind: Kind,
    /// The chain cards given, in the run's order.
    pub cards: Vec<ChainCard>,
    /// `Chain::read` over `cards` (the not-linked refusal already passed).
    pub chain: Chain,
    /// The `--sibling` and `--bundle-card` cards (`sibling::read_all`, step
    /// 2), a `--sibling` equal to a chain card left out (*The sibling
    /// check*).
    pub given: Vec<Given>,
    /// `--keys`, read once (step 8).
    pub keys: Option<Keys>,
    /// `--seeds`, read once (step 8).
    pub seed_set: Option<SeedSet>,
    /// The new card's link fields.
    pub link: CardLink,
    /// The new card's S_total.
    pub s_total: u16,
    /// The new card's shapes, each template in card seats (spec §5d).
    pub shapes: Vec<ShapeSpec>,
    /// The `--shapes` file's text as this step's one read returned it
    /// (`None` where the step reads no shapes file).
    pub shapes_text: Option<String>,
    /// An addendum's shape 0 mapping (fields (j) and (k)).
    pub shape0_mapping: Option<Vec<u8>>,
    /// The new card's m.
    pub m: u8,
    /// Each card seat's letter a card given fixes (kept seats), `None` for
    /// a changed seat, whose letter the run reads.
    pub kept_letters: Vec<Option<u8>>,
    /// Each card seat's round on the new card.
    pub rounds: BTreeMap<u8, u32>,
    /// The changed seats (an addendum's new seats, a carry-over's
    /// `--replace` seats, every seat of a room successor).
    pub changed: BTreeSet<u8>,
    /// The seats the new card's shapes use.
    pub used: BTreeSet<u8>,
    /// The seats a given card's Pubkeys TLV keys at the seat's path on the
    /// new card: (the entry's xpub, the first such card's digest).
    pub keyed: BTreeMap<u8, (bitcoin::bip32::Xpub, String)>,
    /// Whether the new card writes the Fingerprints TLV.
    pub fingerprints: bool,
    /// Whether the new card writes the Pubkeys TLV.
    pub pubkeys: bool,
    /// AT77's lines and AT89's dropped lines, by seat (stdout).
    pub seat_lines: Vec<(u8, String)>,
    /// A successor's changed seats whose letter `--word1` or a seed in
    /// `--seeds` gives (an addendum's: empty): the seat map's entries for the
    /// seats `kept_letters` leaves open.
    pub new_letters: BTreeMap<u8, u8>,
    /// The letter of each seat that takes a new one, from `--seat-map`,
    /// `--word1` or a seed in `--seeds`: an addendum's new seats too.
    pub key_letters: BTreeMap<u8, u8>,
    /// A carry-over's privacy replacements (a `--replace` seat given its old
    /// letter), by seat: the AT15 text a key whose master fingerprint differs
    /// from the seat's on the cards given draws (S-3 item 3).
    pub privacy: BTreeMap<u8, String>,
    /// A successor whose predecessor has a hot entry: step 9's outcome and
    /// what it was decided on (`None` on an addendum and when the
    /// predecessor has no hot entry).
    pub hot: Option<ChainHot>,
    /// The run's `--root-letters` and the root-made seats (spec §5e
    /// *Root-made seats*), decided at step 6.
    pub root_made: RootMade,
    /// The run's `--root-letters` values, as `rootrun::step1` read them
    /// together (W-14 stage 1; `None` without `--root-letters`): what
    /// AT28, the successor's root rehearsal line, G31 and the later-card
    /// line read per root ([`RootMade::letters`] is their union).
    pub root_letters: Option<chain_text::RootLetters>,
    /// The seats that keep a seed `--replace` takes off another seat, by
    /// `--accept-kept-seed` (errata E163), ascending; empty on an addendum.
    pub kept_seed: Vec<u8>,
}

/// The run's `--root-letters` and the root-made card seats of the live chain
/// (spec §5e *Root-made seats: `--root-letters`*), decided at step 6 of
/// *What `create` checks* (after AT87c).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RootMade {
    /// `--root-letters`, the union of its values, each letter once (1 … 15,
    /// B … P); `None` when the run was not given it.
    pub letters: Option<BTreeSet<u8>>,
    /// The root-made card seats: each card seat of the live chain (the live
    /// base card and each live addendum given) whose letter there is in
    /// `letters`, and the hot seat `@<h>` of the live base card when its
    /// parent's letter `<P>` is in `letters` and fills a live seat other than
    /// `@<h>`. Empty without `--root-letters`.
    pub seats: BTreeSet<u8>,
}

/// Step 6's root-made seats (spec §5e *Root-made seats*): AT87c for the
/// lowest letter of `letters` that no seat of any chain card given has
/// (`all`, retired cards included; never a `--sibling`, never the new
/// card's seats), its list every letter a seat of those cards has; then the
/// root-made seats of the live chain.
fn root_made(
    letters: Option<&BTreeSet<u8>>,
    all: &[Card],
    chain: &Chain,
) -> Result<RootMade, Failure> {
    let Some(letters) = letters else {
        return Ok(RootMade::default());
    };
    let on_cards: BTreeSet<u8> = all
        .iter()
        .flat_map(|c| c.seat_letters.iter().copied())
        .collect();
    if let Some(&l) = letters.iter().find(|l| !on_cards.contains(l)) {
        return Err(Failure::invalid(chain_text::at87c(
            l,
            &on_cards.iter().copied().collect::<Vec<u8>>(),
        )));
    }
    let live: Vec<usize> = (0..all.len())
        .filter(|&i| !chain.is_retired(i) && chain.dup_of(i).is_none())
        .collect();
    let mut seats: BTreeSet<u8> = BTreeSet::new();
    for &c in &live {
        for (i, l) in all[c].seat_letters.iter().enumerate() {
            if letters.contains(l) {
                seats.insert(u8::try_from(i).unwrap_or(u8::MAX));
            }
        }
    }
    if let Some((h, parent, _, _)) = hot_of(&all[0]) {
        let p_fills = live.iter().any(|&c| {
            all[c]
                .seat_letters
                .iter()
                .enumerate()
                .any(|(i, l)| usize::from(h) != i && *l == parent)
        });
        if letters.contains(&parent) && p_fills {
            seats.insert(h);
        }
    }
    Ok(RootMade {
        letters: Some(letters.clone()),
        seats,
    })
}

/// AT22's `<kept seats>` (spec §5e *AT22*: "those of them the successor keeps
/// (on its shapes or below its highest card seat, and not in `--replace`, or
/// in `--replace` as a privacy replacement, or, for `@<h>`, whose `@<p>` keeps
/// its seed)"), which AT28, AT29 and the successor's rehearsal line count too
/// (`@<h>` aside, their callers' rule). `root_made` the root-made seats; `m`
/// the new card's seat count and `used` the seats its shapes use;
/// `seed_replaced` the `--replace` seats but `@<h>` whose letter on the new
/// card is not their old one; `replace` every `--replace` seat on the new
/// card; `hot` the successor's hot seat `@<h>` and its parent's seat `@<p>`.
/// A seat on the new card is kept unless it is seed-replaced; `@<h>` is kept
/// unless it is in `--replace` with `@<p>` seed-replaced (spec §5e *A new
/// root at a successor*: "for `@<h>`, in `--replace` with `@<p>` a seed
/// replacement"). Ascending.
pub(crate) fn kept_root_seats(
    root_made: &BTreeSet<u8>,
    m: u8,
    used: &BTreeSet<u8>,
    seed_replaced: &BTreeSet<u8>,
    replace: &BTreeSet<u8>,
    hot: Option<(u8, Option<u8>)>,
) -> BTreeSet<u8> {
    let top = used.iter().copied().max();
    root_made
        .iter()
        .copied()
        .filter(|&i| i < m && (used.contains(&i) || top.is_some_and(|t| i < t)))
        .filter(|&i| match hot {
            Some((h, p)) if h == i => {
                !replace.contains(&h) || !p.is_some_and(|p| seed_replaced.contains(&p))
            }
            _ => !seed_replaced.contains(&i),
        })
        .collect()
}

/// Errata E163: for each seed that a seed replacement takes off a seat
/// (`seed_replaced`, and the `--replace` seats a room successor drops,
/// `dropped`), the other seats of the new card (`used`, but `@<h>`,
/// whose key is the hot child's) that this same seed still fills: kept seats,
/// and `--replace` seats whose new letter is that seed's. Two seats of one
/// letter whose old fingerprints (`old_fp`) are both known and differ hold two
/// seeds (an `upgrade` of a funded wallet): a warning, since the same words
/// with another passphrase look so too. Each seat the seed fills must be named
/// in `--accept-kept-seed`. The accepted seats, ascending.
#[allow(clippy::too_many_arguments)]
fn kept_seeds(
    a: &CreateRequest,
    used: &BTreeSet<u8>,
    seed_replaced: &BTreeSet<u8>,
    replace: &BTreeSet<u8>,
    dropped: &BTreeSet<u8>,
    hot_h: Option<u8>,
    old_letter: impl Fn(u8) -> Option<u8>,
    old_fp: impl Fn(u8) -> Option<Fingerprint>,
    seat_letter: impl Fn(u8) -> Option<u8>,
    r: &mut Report,
) -> Result<Vec<u8>, Failure> {
    let mut accepted: Vec<u32> = Vec::new();
    for (k, v) in a.accept_kept_seed.iter().enumerate() {
        let what = crate::app::common::nth("--accept-kept-seed", k + 1);
        let i = super::typed_j(v)
            .ok_or_else(|| Failure::invalid(format!("{what}: expected @j, a placeholder")))?;
        if !accepted.contains(&i) {
            accepted.push(i);
        }
    }
    // Each replaced seed's letter and fingerprint, with the seats it is taken
    // off: in letter order, then in the order of its first such seat.
    type Taken = Vec<(Option<Fingerprint>, Vec<u8>)>;
    let mut taken: BTreeMap<u8, Taken> = BTreeMap::new();
    for &i in seed_replaced.iter().chain(dropped) {
        if Some(i) == hot_h {
            continue;
        }
        if let Some(l) = old_letter(i) {
            let fp = old_fp(i);
            let seeds = taken.entry(l).or_default();
            match seeds.iter_mut().find(|(f, _)| *f == fp) {
                Some((_, off)) => off.push(i),
                None => seeds.push((fp, vec![i])),
            }
        }
    }
    let mut kept_seed: BTreeSet<u8> = BTreeSet::new();
    let mut other_seed: BTreeMap<u8, u8> = BTreeMap::new();
    let each = taken
        .iter()
        .flat_map(|(&l, seeds)| seeds.iter().map(move |(fp, off)| (l, *fp, off)));
    for (l, fp, off) in each {
        let still: Vec<u8> = used
            .iter()
            .copied()
            .filter(|&k| Some(k) != hot_h && !seed_replaced.contains(&k))
            .filter(|&k| {
                let now = if replace.contains(&k) {
                    seat_letter(k)
                } else {
                    old_letter(k)
                };
                // A seat that takes its own letter again takes the same seed
                // (AT15 refuses any other), so its old fingerprint holds.
                let two_seeds = matches!((fp, old_fp(k)), (Some(a), Some(b)) if a != b);
                if now == Some(l) && two_seeds {
                    other_seed.insert(k, l);
                }
                now == Some(l) && !two_seeds
            })
            .collect();
        let (named, open): (Vec<u8>, Vec<u8>) = still
            .iter()
            .partition(|&&k| accepted.contains(&u32::from(k)));
        if !open.is_empty() {
            let (same, kept): (Vec<u8>, Vec<u8>) =
                open.iter().partition(|&&k| replace.contains(&k));
            return Err(Failure::invalid(chain_text::kept_seed(
                l, off, &kept, &same,
            )));
        }
        if !named.is_empty() {
            r.note(chain_text::kept_seed_accepted(l, &named));
            kept_seed.extend(named);
        }
    }
    for (k, l) in other_seed {
        if !kept_seed.contains(&k) {
            r.note(chain_text::kept_letter_other_seed(l, k));
        }
    }
    for i in accepted {
        if !u8::try_from(i).is_ok_and(|i| kept_seed.contains(&i)) {
            r.note(chain_text::kept_seed_unneeded(i));
        }
    }
    Ok(kept_seed.into_iter().collect())
}

/// AT28's `<kept root letters>` (spec §5e *The move check T21 on a later
/// card*): every letter of `--root-letters` that a seat of the new card has
/// (`card_letters`, the new card's seat letters), each once, ascending.
pub(crate) fn kept_root_letters(root_letters: &BTreeSet<u8>, card_letters: &[u8]) -> BTreeSet<u8> {
    card_letters
        .iter()
        .copied()
        .filter(|l| root_letters.contains(l))
        .collect()
}

/// `--seat-map` on a later card (spec §5e *`--seat-map` on a later card*),
/// at step 8 before any letter is read from `--seeds` or `--word1`: today's
/// reading of the map (one item per card seat of the new card, `m` of them;
/// `hot` only at `hot`, the successor's hot seat when its shapes use it, an
/// addendum having none: usage), then the kept-seat refusal: an item at a seat
/// `kept` gives a letter (a seat the cards given give a letter on the live
/// chain and this run does not replace) must be that letter. The letter items
/// at every other seat, by seat: a letter source beside `--seeds` and
/// `--word1`.
fn later_seat_map(
    a: &CreateRequest,
    m: u8,
    hot: Option<u8>,
    kept: &[Option<u8>],
) -> Result<BTreeMap<u8, u8>, Failure> {
    let Some(text) = a.seat_map.as_deref() else {
        return Ok(BTreeMap::new());
    };
    let map = super::seat_map(text, usize::from(m), hot)?;
    let mut out = BTreeMap::new();
    for (k, &item) in map.iter().enumerate() {
        let i = u8::try_from(k).unwrap_or(u8::MAX);
        if item == super::HOT_LETTER {
            continue;
        }
        match kept.get(k).copied().flatten() {
            Some(l) if l != item => {
                return Err(Failure::invalid(chain_text::seat_map_kept_seat(
                    k + 1,
                    i,
                    item,
                    l,
                )));
            }
            Some(_) => {}
            None => {
                out.insert(i, item);
            }
        }
    }
    Ok(out)
}

/// Step 9's outcome on a successor whose predecessor has a hot entry (spec
/// §5d *The hot seat on a successor*; plan step H).
#[derive(Debug, Clone)]
pub(crate) struct ChainHot {
    /// `@<h>`, the predecessor's hot seat.
    pub h: u8,
    /// The predecessor's hot entry.
    pub entry: mr_codec::history::ChildRef,
    /// The entry's child letter `<X>` (the predecessor's seat map at `@<h>`).
    pub child_letter: u8,
    /// `@<p>` and `<P'>` (plan H0).
    pub p_seat: Option<u8>,
    pub p_new: Option<u8>,
    /// The outcome.
    pub outcome: super::hotrun::SuccessorHot,
    /// A `NewChild`'s taken letters (H5b): every letter a card given names,
    /// with the first such card's digest; empty otherwise.
    pub chain_taken: Vec<(u8, mr_codec::identity::CardDigest)>,
    /// AT80's parent-replaced text that step 9 did not print (spec §5e *The
    /// new-root form*): a `--supersedes` run given `--root -` whose `@<p>`
    /// is seed-replaced at the `--seat-map` letter `<P'>` that `--hot-child`
    /// names, with no source for it. Step 10 prints it right after the mask
    /// checks when no root's mask lists `p_new`; `None` otherwise.
    pub at80_deferred: Option<String>,
}

/// The letters a card names: its seat map's, and every bundle entry's (an
/// account entry's letter; a child entry's parent letter and child letter).
fn letters_named(card: &Card) -> BTreeSet<u8> {
    let mut out: BTreeSet<u8> = card.seat_letters.iter().copied().collect();
    for e in card.header.bundle.iter().flatten() {
        if let BundleEntry::Account {
            seed: AccountSeed::Letter { letter, child },
            ..
        } = e
        {
            out.insert(*letter);
            if let Some(c) = child {
                out.insert(c.child_letter);
            }
        }
    }
    out
}

/// Seat `i`'s round on `card`.
fn round_in(card: &Card, i: u8) -> u32 {
    card.header
        .rounds
        .iter()
        .flatten()
        .find(|e| e.seat == i)
        .map_or(0, |e| e.round)
}

fn hex(b: &[u8; 8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

/// Reads one card of the chain run (spec §5d step 2).
fn read_chain_card(
    flag: &'static str,
    k: usize,
    text: &str,
    network: Network,
    r: &mut Report,
) -> Result<ChainCard, Failure> {
    let given = sibling::read_one(flag, k, text, &[], network, r)?;
    let card = given
        .card
        .clone()
        .expect("an mr1 card: `CardString { mr1_only }` refused an md1");
    Ok(ChainCard {
        flag,
        strings: crate::app::common::card_value_strings(text),
        card,
        given,
    })
}

/// The cards of a chain run as `Card`s, in the run's order.
pub(crate) fn chain_cards(chain: &Option<ChainRun>) -> Vec<Card> {
    chain
        .iter()
        .flat_map(|c| c.cards.iter().map(|x| x.card.clone()))
        .collect()
}

/// A later card's chain inputs for its re-mint note (J1 plan Q4, K.5):
/// `hot_seat` is the run's hot seat (H5).
pub(crate) fn remint_chain(
    run: &ChainRun,
    a: &CreateRequest,
    hot_seat: Option<u8>,
) -> mr_codec::kits::RemintChain {
    let replace: BTreeSet<u8> = a
        .replace
        .iter()
        .filter_map(|v| super::typed_j(v))
        .filter_map(|i| u8::try_from(i).ok())
        .collect();
    let letter_seats = run
        .kept_letters
        .iter()
        .enumerate()
        .filter(|(i, l)| l.is_none() && Some(*i as u8) != hot_seat)
        .map(|(i, _)| i as u8)
        .collect();
    let unused = if run.kind == Kind::Addendum {
        run.kept_letters
            .iter()
            .enumerate()
            .filter(|(i, l)| l.is_some() && !run.used.contains(&(*i as u8)))
            .map(|(i, _)| i as u8)
            .collect()
    } else {
        Vec::new()
    };
    mr_codec::kits::RemintChain {
        flag: run.cards[0].flag,
        base: run.cards[0].card.digest().to_hex(),
        cards: run.cards[1..]
            .iter()
            .map(|c| c.card.digest().to_hex())
            .collect(),
        no_other_addenda: a.no_other_addenda,
        no_other_retired_cards: a.no_other_retired_cards,
        room: a.room.filter(|_| run.kind == Kind::Room),
        replace: replace.iter().copied().collect(),
        kept_seed: run.kept_seed.clone(),
        letter_seats,
        unused,
        hot_kept: hot_seat.filter(|h| run.kind == Kind::CarryOver && !replace.contains(h)),
    }
}

/// The chain cards' `Given`s, in the run's order (empty without a chain
/// run): the history inputs `hotrun::history` resolves `--compromised` and
/// `--hot-on` over first (plan H3).
pub(crate) fn chain_givens(chain: &Option<ChainRun>) -> Vec<&Given> {
    chain
        .iter()
        .flat_map(|c| c.cards.iter().map(|x| &x.given))
        .collect()
}

/// A block's card seats: its template text in card seats, each `@j` its card
/// seat (the identity numbering of a chain run, spec §5d L20597-20599), the
/// card seat of each own `@j` after `canonical_order(renumber(..))`.
fn block_mapping(spec: &ShapeSpec, network: Network) -> Result<Vec<u8>, Failure> {
    let text = shapes::canonical_order(&shapes::renumber(&spec.template, |j| j));
    let tk = template::parse_template(&text, TemplateKeys::Synthetic, network).map_err(
        crate::app::common::template_failure(
            &text,
            "not a template",
            "a template is a descriptor such as wsh(multi(2,@0,@1,@2))",
        ),
    )?;
    let mut mapping = vec![0u8; tk.typed_to_stored.len()];
    for (card_seat, local) in &tk.typed_to_stored {
        mapping[usize::from(*local)] = *card_seat as u8;
    }
    Ok(mapping)
}

/// A block's slot count (spec §5d step 7: the helpers `run_numbered` uses).
fn block_slots(spec: &ShapeSpec, network: Network, verb: &str) -> Result<u16, Failure> {
    // The count alone: the leaves in the typed order, which the rows are
    // written for.
    let text = shapes::renumber(&spec.template, |j| j);
    let tk = template::parse_template(&text, TemplateKeys::Synthetic, network).map_err(
        crate::app::common::template_failure(
            &text,
            "not a template",
            "a template is a descriptor such as wsh(multi(2,@0,@1,@2))",
        ),
    )?;
    let walk = mr_codec::walk::unit_walk(&tk.descriptor)?;
    let (rows, _, _) = super::slots_of(&spec.slots, &walk, None, verb)?;
    let axis = mr_codec::eval::EpochAxis {
        delta_height: spec
            .delta_blocks
            .or(spec.preset.map(|_| mr_codec::guard::SUGGESTED_DELTA_BLOCKS)),
        delta_time: spec.delta_seconds,
        anchor_height: spec.anchor_height,
        anchor_time: spec.anchor_time,
    };
    let (_, s_count) = mr_codec::rows::writer_table(&walk, axis, rows)?;
    Ok(u16::from(s_count))
}

/// Steps 2 to 9 of *What `create` checks, in order* (spec §5d); `None`
/// when the run gives neither `--addendum-to` nor `--supersedes`.
/// `root_letters` the run's `--root-letters` values (`rootrun::step1`).
pub(crate) fn prelude(
    a: &CreateRequest,
    network: Network,
    r: &mut Report,
    root_letters: Option<chain_text::RootLetters>,
    io: &mut dyn crate::app::io::Io,
) -> Result<Option<ChainRun>, Failure> {
    let (flag, first, cf) = match (&a.addendum_to, &a.supersedes) {
        (Some(t), _) => ("--addendum-to", t, ChainFlag::AddendumTo),
        (None, Some(t)) => ("--supersedes", t, ChainFlag::Supersedes),
        (None, None) => return Ok(None),
    };
    // Step 2: read every card, then the `--sibling` and `--bundle-card` cards.
    let mut cards: Vec<ChainCard> = vec![read_chain_card(flag, 0, first, network, r)?];
    for (k, v) in a.card.iter().enumerate() {
        cards.push(read_chain_card("--card", k, v, network, r)?);
    }
    let given = sibling::read_all(a, network, r)?;
    // Step 3: the chain, AT7, AT6's `create` forms.
    let all: Vec<Card> = cards.iter().map(|c| c.card.clone()).collect();
    let chain = Chain::read(&all).map_err(|e| Failure::invalid(e.to_string()))?;
    if let Some(e) = chain
        .warnings()
        .iter()
        .find(|e| matches!(e, ChainError::TwoSuccessors { .. }))
    {
        return Err(Failure::invalid(e.to_string()));
    }
    let d0 = all[0].digest().to_hex();
    if let Some(CardLink::Addendum { parent_set_id, .. }) = all[0].header.link {
        return Err(Failure::invalid(chain_text::at6_create_addendum(
            cf,
            &d0,
            &hex(&parent_set_id),
        )));
    }
    if chain.is_retired(0) {
        let live = chain
            .live_base_of(0)
            .expect("a retired card has a live card");
        return Err(Failure::invalid(chain_text::at6_create_retired(
            cf,
            &d0,
            &all[live].digest().to_hex(),
        )));
    }
    for g in &given {
        if let (Some(c), "--sibling") = (&g.card, g.flag) {
            if let Some(CardLink::Successor { pred_digest, .. }) = c.header.link {
                if pred_digest == *all[0].digest().as_bytes() {
                    return Err(Failure::invalid(chain_text::at6_create_retired(
                        cf,
                        &d0,
                        &c.digest().to_hex(),
                    )));
                }
            }
        }
    }
    // Step 4: the addenda answer (usage).
    let set0 = *all[0].set_id().as_bytes();
    let addenda: Vec<&Card> = all
        .iter()
        .skip(1)
        .filter(|c| matches!(c.header.link, Some(CardLink::Addendum { parent_set_id, .. }) if parent_set_id == set0))
        .collect();
    if addenda.is_empty() && !a.no_other_addenda {
        return Err(Failure::invalid(chain_text::addenda_answer_needed(cf, &d0)));
    }
    if let Some(first_addendum) = addenda.first() {
        if a.no_other_addenda {
            return Err(Failure::invalid(
                chain_text::no_other_addenda_with_addendum(&first_addendum.digest().to_hex(), &d0),
            ));
        }
    }
    // Step 4b, the retired cards (plan-owned erratum, Fable whole-diff
    // fold J create I-1): on a chain whose live base card is a successor,
    // `--no-other-retired-cards` (usage), then each predecessor given
    // (AT90), followed from the live base card.
    if matches!(all[0].header.link, Some(CardLink::Successor { .. })) {
        if !a.no_other_retired_cards {
            return Err(Failure::invalid(chain_text::retired_cards_answer_needed(
                cf, &d0,
            )));
        }
        let mut i = 0;
        for _ in 0..all.len() {
            let Some(CardLink::Successor { pred_digest, .. }) = all[i].header.link else {
                break;
            };
            match chain.link_of(i) {
                Some(j) => i = j,
                None => {
                    return Err(Failure::invalid(chain_text::at90(
                        &all[i].digest().to_hex(),
                        &hex(&pred_digest),
                    )));
                }
            }
        }
    }
    // Step 5, AT74: the contiguity findings. An addendum or a carry-over
    // refuses either; a room successor refuses a gap and, on an overlap,
    // warns and goes on (spec §5d *The contiguity check*).
    let room_run = flag == "--supersedes" && a.room.is_some();
    let mut overlap_warned = false;
    for e in chain.warnings().iter().filter(|e| {
        matches!(
            e,
            ChainError::SlotGap { .. } | ChainError::SlotOverlap { .. }
        )
    }) {
        match e {
            ChainError::SlotOverlap { .. } if room_run => {
                r.warn(e.room_successor_text());
                overlap_warned = true;
            }
            _ => return Err(Failure::invalid(e.to_string())),
        }
    }
    // Step 6: the chain-wide checks on the cards given.
    if let Some(e) = chain.warnings().iter().find(|e| {
        !matches!(
            e,
            ChainError::SlotGap { .. }
                | ChainError::SlotOverlap { .. }
                | ChainError::TwoSuccessors { .. }
        )
    }) {
        return Err(Failure::invalid(
            if room_run && overlap_warned && matches!(e, ChainError::NewSeatsStart { .. }) {
                e.room_successor_text()
            } else {
                e.to_string()
            },
        ));
    }
    // Step 6, after the chain-wide checks (spec §5e *What `create` checks:
    // the J2 steps*): AT87c, then AT26b on a `--supersedes` run given
    // `--root -`, before any prompt.
    let union = root_letters.as_ref().map(chain_text::RootLetters::union);
    let root_made = root_made(union.as_ref(), &all, &chain)?;
    if let (Some(values), true) = (&root_letters, flag == "--supersedes" && !a.root.is_empty()) {
        r.line(chain_text::at26b(
            values,
            &root_made.seats.iter().copied().collect::<Vec<u8>>(),
        ));
    }
    // G31's root clause (spec §5e *Root-made seats*, "Printed back on every
    // later card"; W-14 stage 1): every later-card run, after AT26b.
    r.line(chain_text::g31_root_values(root_letters.as_ref()));
    if flag == "--supersedes" {
        return successor(
            a,
            network,
            r,
            cards,
            all,
            chain,
            given,
            root_made,
            root_letters,
            io,
        );
    }
    addendum(
        a,
        network,
        r,
        cards,
        all,
        chain,
        given,
        root_made,
        root_letters,
        io,
    )
}

/// What a run's `--seat-map`, `--word1` values and `--seeds` give (spec §5d
/// step 8; §5e *`--seat-map` on a later card*).
struct RunLetters {
    /// `--seat-map`'s letter items at the seats the run changes
    /// ([`later_seat_map`]).
    by_map: BTreeMap<u8, u8>,
    /// `--word1 @i=WORD`: the card seat's letter.
    by_word1: BTreeMap<u8, u8>,
    /// Every letter the run's `--word1` values and seeds give.
    all: BTreeSet<u8>,
}

impl RunLetters {
    fn read(
        a: &CreateRequest,
        seed_set: &Option<SeedSet>,
        by_map: BTreeMap<u8, u8>,
    ) -> Result<RunLetters, Failure> {
        let mut by_word1: BTreeMap<u8, u8> = BTreeMap::new();
        let mut all: BTreeSet<u8> = BTreeSet::new();
        for (k, w) in a.word1.iter().enumerate() {
            let what = crate::app::common::nth("--word1", k + 1);
            let (j, word) = w
                .trim()
                .split_once('=')
                .ok_or_else(|| Failure::invalid(format!("{what}: expected @j=WORD")))?;
            let j: u32 = j
                .trim()
                .trim_start_matches('@')
                .parse()
                .map_err(|_| Failure::invalid(format!("{what}: expected @j=WORD")))?;
            let l = mr_codec::seeds::word1_letter(j, word.trim())?;
            all.insert(l);
            if let Ok(i) = u8::try_from(j) {
                by_word1.insert(i, l);
            }
        }
        if let Some(set) = seed_set {
            for sd in &set.seeds {
                all.insert(sd.letter());
            }
        }
        Ok(RunLetters {
            by_map,
            by_word1,
            all,
        })
    }

    /// Card seat `i`'s letter as the run gives it: its `--seat-map` item,
    /// else its `--word1`, else the seed in `--seeds` that derives the seat's
    /// key (step 10 holds the others to the map's letter, as today).
    fn of_seat(
        &self,
        i: u8,
        keys: &Keys,
        seed_set: &Option<SeedSet>,
        network: Network,
    ) -> Option<u8> {
        if let Some(l) = self.by_map.get(&i) {
            return Some(*l);
        }
        if let Some(l) = self.by_word1.get(&i) {
            return Some(*l);
        }
        let pos = keys.bindings.get(&i)?;
        let k = &keys.inputs[*pos - 1];
        seed_set.as_ref()?.seeds.iter().find_map(|sd| {
            let x = sd.xpub_at(&k.path, network).ok()?;
            (x.public_key == k.xpub.public_key && x.chain_code == k.xpub.chain_code)
                .then(|| sd.letter())
        })
    }
}

/// Every letter any card given names, with the first card that names it
/// (the chain cards, then `--sibling`, then `--bundle-card`).
fn named_letters(all: &[Card], given: &[Given]) -> Vec<(u8, String)> {
    named_digests(all, given)
        .into_iter()
        .map(|(l, d)| (l, d.to_hex()))
        .collect()
}

/// [`named_letters`] with the digests as values.
fn named_digests(all: &[Card], given: &[Given]) -> Vec<(u8, mr_codec::identity::CardDigest)> {
    let mut named: Vec<(u8, mr_codec::identity::CardDigest)> = Vec::new();
    let mut note = |c: &Card| {
        for l in letters_named(c) {
            if !named.iter().any(|(x, _)| *x == l) {
                named.push((l, c.digest()));
            }
        }
    };
    for c in all {
        note(c);
    }
    for g in given.iter().filter(|g| g.flag == "--sibling") {
        if let Some(c) = &g.card {
            note(c);
        }
    }
    for g in given.iter().filter(|g| g.flag == "--bundle-card") {
        if let Some(c) = &g.card {
            note(c);
        }
    }
    named
}

/// The seats below `upto` a live card's Pubkeys TLV keys at the seat's path
/// on the new card (Build impact (23); A-6): (the entry's xpub, that card's
/// digest), of the first such card that states the key's parent
/// fingerprint, or of the first when none does (E157).
fn keyed_seats(
    all: &[Card],
    live: &[usize],
    rounds: &BTreeMap<u8, u32>,
    upto: u8,
    network: Network,
) -> Result<BTreeMap<u8, (bitcoin::bip32::Xpub, String)>, Failure> {
    let mut keyed: BTreeMap<u8, (bitcoin::bip32::Xpub, String)> = BTreeMap::new();
    for i in 0..upto {
        let want = card::convention_path(i, rounds[&i], network)?;
        for &c in live {
            let cs = all[c].card_seats();
            let (Some(Some(x)), Some(p)) =
                (cs.xpubs.get(usize::from(i)), cs.paths.get(usize::from(i)))
            else {
                continue;
            };
            if *p == want {
                let x = bitcoin::bip32::Xpub {
                    network: bitcoin::NetworkKind::from(network.to_bitcoin()),
                    ..*x
                };
                let unknown = x.parent_fingerprint == bitcoin::bip32::Fingerprint::default();
                // The first card's entry, or, where that one states no
                // parent fingerprint, the first that states one (E157).
                if !unknown || !keyed.contains_key(&i) {
                    keyed.insert(i, (x, all[c].digest().to_hex()));
                }
                if !unknown {
                    break;
                }
            }
        }
    }
    Ok(keyed)
}

/// Steps 7 to 9 of an addendum run (spec §5d).
#[allow(clippy::too_many_arguments)]
fn addendum(
    a: &CreateRequest,
    network: Network,
    r: &mut Report,
    cards: Vec<ChainCard>,
    all: Vec<Card>,
    chain: Chain,
    given: Vec<Given>,
    root_made: RootMade,
    root_letters: Option<chain_text::RootLetters>,
    io: &mut dyn crate::app::io::Io,
) -> Result<Option<ChainRun>, Failure> {
    let base = &all[0];
    let carries_fps = base.card_seats().fingerprints.iter().any(Option::is_some);
    // Step 7: AT30, the card's Fingerprints decision, the shapes, AT18.
    if a.no_fingerprints && carries_fps {
        return Err(Failure::invalid(chain_text::AT30));
    }
    let fingerprints = carries_fps;
    let path = a
        .shapes
        .as_ref()
        .expect("`--addendum-to` requires `--shapes`");
    let (specs, shapes_text) = shapes::read(path, io)?;
    let sigma_base = chain.next_free_slot();
    let mut need: u16 = 0;
    for s in &specs {
        need += block_slots(s, network, "create")?;
    }
    let live: Vec<usize> = (0..all.len())
        .filter(|&i| !chain.is_retired(i) && chain.dup_of(i).is_none())
        .collect();
    let chain_shapes: usize = live.iter().map(|&i| all[i].shape_count()).sum();
    // Spec §5e *What `create` checks: the J2 steps*, step 7: AT21 (or AT17,
    // or AT18 when AT21 would offer neither option) when `--root -` is
    // given, then no room (AT18 in full), each before any key, seed or root
    // is read.
    let eight_shapes = chain_shapes + specs.len() > 8;
    let no_room = if eight_shapes {
        Some(chain_text::At18First::EightShapes)
    } else if need > chain.room() {
        Some(chain_text::At18First::Slots {
            need,
            left: chain.room(),
        })
    } else {
        None
    };
    if !a.root.is_empty() || no_room.is_some() {
        let s7 = Step7::read(
            a,
            network,
            &cards,
            &all,
            &chain,
            &given,
            &live,
            &specs,
            &|m, added| step7_letters(a, m, added, fingerprints, network),
        )?;
        if !a.root.is_empty() {
            return Err(Failure::invalid(s7.at21(
                &root_made,
                root_letters.as_ref(),
                no_room,
            )));
        }
        if let Some(first) = no_room {
            return Err(Failure::invalid(s7.at18(
                first,
                &root_made,
                root_letters.as_ref(),
            )));
        }
    }
    // Step 8: the new seats and the kept letters; the `--seat-map` kept-seat
    // refusal (spec §5e); the keys and seeds, once; fresh letters.
    let mappings: Vec<Vec<u8>> = specs
        .iter()
        .map(|s| block_mapping(s, network))
        .collect::<Result<_, _>>()?;
    let used: BTreeSet<u8> = mappings.iter().flatten().copied().collect();
    let next_seat = chain.next_seat();
    let m = used.iter().copied().max().map_or(0, |x| x + 1);
    let n_new = m.saturating_sub(next_seat);
    let new_seats: Vec<u8> = (next_seat..m).collect();
    let kept_letters: Vec<Option<u8>> = (0..m)
        .map(|i| {
            if i < next_seat {
                live.iter()
                    .find_map(|&c| all[c].seat_letters.get(usize::from(i)).copied())
            } else {
                None
            }
        })
        .collect();
    let rounds: BTreeMap<u8, u32> = (0..m)
        .map(|i| {
            let r = if i < next_seat {
                live.iter()
                    .find(|&&c| all[c].seat_letters.len() > usize::from(i))
                    .map_or(0, |&c| round_in(&all[c], i))
            } else {
                0
            };
            (i, r)
        })
        .collect();
    let keyed = keyed_seats(&all, &live, &rounds, next_seat.min(m), network)?;
    let pubkeys = base.card_seats().xpubs.iter().any(Option::is_some);
    // A card given that keys some of its seats only (an `upgrade` of a partly
    // keyed md1): chain-wide check 6 would refuse every addendum on the others
    // (spec §5d), so it is said here, before a key or a seed is read.
    let bare: Vec<u8> = used
        .iter()
        .copied()
        .filter(|i| pubkeys && *i < next_seat && !keyed.contains_key(i))
        .collect();
    if !bare.is_empty() {
        return Err(Failure::invalid(chain_text::addendum_seat_not_keyed(
            &bare,
            &keyed.keys().copied().collect::<Vec<u8>>(),
            &base.digest().to_hex(),
        )));
    }
    // An addendum has no hot seat of its own: `hot` is today's refusal.
    let by_map = later_seat_map(a, m, None, &kept_letters)?;
    let keys = if fingerprints {
        a.keys.read_typed(r)?
    } else {
        a.keys.read_no_fingerprints(true, r)?
    };
    let seed_set = seedrun::read(a, r)?;
    // The new seats' `--seat-map` letters stand in the seat map step 10
    // reads, so `--word1` and the seeds are held to them as today.
    let new_letters: BTreeMap<u8, u8> = by_map.clone();
    // The letters the run gives: `--seat-map`, `--word1` and the seeds.
    let letters = RunLetters::read(a, &seed_set, by_map)?;
    let run_letters = &letters.all;
    let seat_letter = |i: u8| letters.of_seat(i, &keys, &seed_set, network);
    // Every letter any card given names, with the first card that names it
    // (chain cards, then `--sibling`, then `--bundle-card`).
    let named = named_letters(&all, &given);
    let used_letters: BTreeSet<u8> = named.iter().map(|(l, _)| *l).collect();
    let fresh_all: Vec<u8> = (0..16).filter(|l| !used_letters.contains(l)).collect();
    if !new_seats.is_empty() && fresh_all.is_empty() {
        return Err(Failure::invalid(chain_text::at17(
            NoLetterFor::Seat(new_seats[0]),
            &used_letters.iter().copied().collect::<Vec<u8>>(),
        )));
    }
    for &i in &new_seats {
        if let Some(l) = seat_letter(i) {
            if let Some((_, d)) = named.iter().find(|(x, _)| *x == l) {
                let free: Vec<u8> = fresh_all
                    .iter()
                    .copied()
                    .filter(|x| !run_letters.contains(x))
                    .collect();
                return Err(Failure::invalid(chain_text::at15_seat(
                    l,
                    i,
                    d,
                    &offered(&free, root_letters.is_some()),
                )));
            }
        }
    }
    let key_letters: BTreeMap<u8, u8> = new_seats
        .iter()
        .filter_map(|&i| seat_letter(i).map(|l| (i, l)))
        .collect();
    // Step 9 (hot): none on an addendum.
    // Fill `ChainRun` (A-3).
    let s_total = base.header.s_total();
    let link = CardLink::Addendum {
        parent_set_id: *base.set_id().as_bytes(),
        sigma_base: u8::try_from(sigma_base)
            .map_err(|_| Failure::invalid("σ_base is above 255"))?,
        n_new,
    };
    let shape0 = mappings.first().cloned();
    let _ = letter_char;
    Ok(Some(ChainRun {
        kind: Kind::Addendum,
        cards,
        chain,
        given,
        keys: Some(keys),
        seed_set,
        link,
        s_total,
        shapes: specs,
        shapes_text: Some(shapes_text),
        shape0_mapping: shape0,
        m,
        kept_letters,
        rounds,
        changed: new_seats.into_iter().collect(),
        used,
        keyed,
        fingerprints,
        pubkeys,
        seat_lines: Vec::new(),
        new_letters,
        key_letters,
        privacy: BTreeMap::new(),
        hot: None,
        root_made,
        root_letters,
        kept_seed: Vec::new(),
    }))
}

/// Seat `i`'s round on `card` for the rounds rule (spec §5d *Changed seats
/// and rounds*, Build impact (29)): `None` when the card has no round for the
/// seat. On a card with the path convention, the rounds field's entry (0
/// when absent) for a seat the card has; on a card without it, `r` when the
/// seat's origin path is `m/270028'/<coin>'/(32·r + i)'` and none at any
/// other path.
fn round_on(card: &Card, i: u8, network: Network) -> Option<u32> {
    if usize::from(i) >= card.seat_letters.len() {
        return None;
    }
    if card.header.path_convention {
        return Some(round_in(card, i));
    }
    let path = card.card_seats().paths.get(usize::from(i))?;
    let [purpose, coin, last] = path.components.as_slice() else {
        return None;
    };
    if !(purpose.hardened && coin.hardened && last.hardened)
        || purpose.value != mr_codec::layout::PURPOSE_NUMBER
        || coin.value != network.coin_type()
    {
        return None;
    }
    let n = last.value;
    let i = u32::from(i);
    (n >= i && (n - i) % 32 == 0).then(|| (n - i) / 32)
}

/// A carry-over successor's shape: card `card`'s shape `j` as the
/// `ShapeSpec` step 10 reads exactly as it reads a `--shapes` block (spec
/// §5d *Two kinds*: a carry-over changes no field of a shape), with
/// `template` its template in card seats: the epoch axis, the slot table (a
/// preset by its name, else its rows) and the own-wallet rows. `epochs` is
/// true: `--epochs` is refused on a carry-over (step 7(b)) and the card that
/// holds the shape was made with whatever its delta needed.
pub(crate) fn carried_spec(card: &Card, j: usize, template: String) -> Result<ShapeSpec, Failure> {
    let shape = card.shape(j)?;
    let axis = shape.evaluator().axis();
    let slots = match shape.table() {
        mr_codec::header::SlotTable::Preset(id) => {
            super::shapes::Slots::Preset(mr_codec::rows::Preset::from_id(*id)?.name().to_owned())
        }
        mr_codec::header::SlotTable::Rows(r) => super::shapes::Slots::Rows(r.clone()),
    };
    let own_wallet = shape.own_wallet().map_or_else(Vec::new, |m| {
        m.iter()
            .enumerate()
            .filter(|(_, x)| matches!(x, mr_codec::header::OwnMark::Marked { .. }))
            .map(|(i, _)| i + 1)
            .collect()
    });
    Ok(ShapeSpec {
        template,
        preset: None,
        slots,
        epochs: true,
        delta_blocks: axis.delta_height,
        delta_seconds: axis.delta_time,
        anchor_height: axis.anchor_height,
        anchor_time: axis.anchor_time,
        own_wallet,
        name: None,
    })
}

/// AT22's text (spec §5e *AT22*): `kept` its \<kept seats\>, `all` its
/// \<all root seats\>; \<replaced seats\> each seat of `seed_replaced` (the
/// `--replace` seats but `@<h>` whose letter on this card is not their old
/// one) and of `added` (a room successor's added seats) whose letter on this
/// card (`letter`) a `creator` or `heir` role of `roles` lists, ascending
/// (empty: AT22's empty form). `hot_card`: the predecessor has a hot seat.
fn at22_text(
    kept: &BTreeSet<u8>,
    seed_replaced: &BTreeSet<u8>,
    added: std::ops::Range<u8>,
    all: &BTreeSet<u8>,
    hot_card: bool,
    letter: impl Fn(u8) -> Option<u8>,
    roles: &[mr_codec::kits::RoleDecl],
) -> String {
    use mr_codec::kits::Role;
    let replaced: BTreeSet<u8> = seed_replaced
        .iter()
        .copied()
        .chain(added)
        .filter(|&i| {
            letter(i).is_some_and(|l| {
                roles
                    .iter()
                    .any(|x| matches!(x.role, Role::Creator | Role::Heir) && x.lists_letter(l))
            })
        })
        .collect();
    let v = |s: &BTreeSet<u8>| s.iter().copied().collect::<Vec<u8>>();
    chain_text::at22(&v(kept), &v(&replaced), &v(all), hot_card)
}

/// The strings of each card a chain run was given (the `--addendum-to` or
/// `--supersedes` card, then each `--card`, in that order): AT4's \<chain
/// cards\> (spec §5d), which a new-root successor's `mr verify` lines end
/// with (spec §5e *It is that root's first card*); empty for a first card.
pub(crate) fn chain_strings(chain: &Option<ChainRun>) -> Vec<Vec<String>> {
    chain
        .iter()
        .flat_map(|c| c.cards.iter().map(|x| x.strings.clone()))
        .collect()
}

/// Steps 7 to 9 of a successor run (spec §5d; plan step S).
#[allow(clippy::too_many_arguments)]
fn successor(
    a: &CreateRequest,
    network: Network,
    r: &mut Report,
    cards: Vec<ChainCard>,
    all: Vec<Card>,
    chain: Chain,
    given: Vec<Given>,
    root_made: RootMade,
    root_letters: Option<chain_text::RootLetters>,
    io: &mut dyn crate::app::io::Io,
) -> Result<Option<ChainRun>, Failure> {
    let kind = if a.room.is_some() {
        Kind::Room
    } else {
        Kind::CarryOver
    };
    let base = &all[0];
    let d0 = base.digest().to_hex();
    let carries_fps = base.card_seats().fingerprints.iter().any(Option::is_some);
    // AT30 (D-AS4), then the card's Fingerprints decision: a carry-over
    // follows its predecessor, a room successor the flag.
    if a.no_fingerprints && carries_fps {
        return Err(Failure::invalid(chain_text::AT30));
    }
    let fingerprints = match kind {
        Kind::Room => !a.no_fingerprints,
        _ => carries_fps,
    };
    // Step 7: the kind's usage refusals, in the spec's order.
    if kind == Kind::CarryOver {
        if !base.header.path_convention {
            return Err(Failure::invalid(chain_text::no_path_convention(&d0)));
        }
        if let Some(id) = a.shape_flag_order.first() {
            let flag = super::CARRY_OVER_FLAGS
                .iter()
                .find(|(x, _)| x == id)
                .and_then(|(_, f)| *f);
            return Err(Failure::usage(chain_text::carry_over_flag(flag)));
        }
    } else {
        if let Some(id) = a
            .shape_flag_order
            .iter()
            .find(|x| *x == "template" || *x == "template_preset")
        {
            let flag = super::CARRY_OVER_FLAGS
                .iter()
                .find(|(x, _)| x == id)
                .and_then(|(_, f)| *f);
            return Err(Failure::usage(chain_text::room_template(flag)));
        }
        if a.shapes.is_none() {
            return Err(Failure::usage(chain_text::ROOM_WITHOUT_SHAPES));
        }
    }
    if kind == Kind::CarryOver && a.replace.is_empty() {
        return Err(Failure::usage(chain_text::NO_REPLACE));
    }
    let live: Vec<usize> = (0..all.len())
        .filter(|&i| !chain.is_retired(i) && chain.dup_of(i).is_none())
        .collect();
    let seat_count = |c: &Card| u8::try_from(c.seat_letters.len()).unwrap_or(u8::MAX);
    let chain_m: u8 = live.iter().map(|&c| seat_count(&all[c])).max().unwrap_or(0);
    let old_letter = |i: u8| -> Option<u8> {
        live.iter()
            .find_map(|&c| all[c].seat_letters.get(usize::from(i)).copied())
    };
    // Its master fingerprint, where a live card gives one (`00000000` is none).
    let old_fp = |i: u8| -> Option<Fingerprint> {
        live.iter().find_map(|&c| {
            let fps = &all[c].card_seats().fingerprints;
            fps.get(usize::from(i))
                .copied()
                .flatten()
                .filter(|f| *f != Fingerprint::default())
        })
    };
    // `--replace`: card seats, each a seat some card given has (and the
    // chain's live cards keep), once.
    let mut replace: BTreeSet<u8> = BTreeSet::new();
    for (k, v) in a.replace.iter().enumerate() {
        let what = crate::app::common::nth("--replace", k + 1);
        let i = super::typed_j(v)
            .ok_or_else(|| Failure::invalid(format!("{what}: expected @j, a placeholder")))?;
        let on_a_card = all
            .iter()
            .any(|c| usize::try_from(i).is_ok_and(|i| i < c.seat_letters.len()));
        if !on_a_card || i >= u32::from(chain_m) {
            return Err(Failure::invalid(chain_text::replace_no_seat(i)));
        }
        if !replace.insert(i as u8) {
            return Err(Failure::usage(chain_text::replace_twice(i)));
        }
    }
    // The new card's shapes, seats and the dropped-seat lines.
    let mut seat_lines: Vec<(u8, String)> = Vec::new();
    let mut used: BTreeSet<u8> = BTreeSet::new();
    let mut specs: Vec<ShapeSpec> = Vec::new();
    let mut shapes_text: Option<String> = None;
    let m: u8;
    if kind == Kind::Room {
        let path = a
            .shapes
            .as_ref()
            .expect("a room successor without `--shapes` was refused above");
        let (read_specs, text) = shapes::read(path, io)?;
        specs = read_specs;
        shapes_text = Some(text);
        for s in &specs {
            used.extend(block_mapping(s, network)?);
        }
        let top = used.iter().copied().max().unwrap_or(0);
        if let Some(i) = (0..top).find(|i| !used.contains(i)) {
            return Err(Failure::invalid(chain_text::at89_lower_seat(i)));
        }
        m = top + 1;
        for i in m..chain_m {
            let letter = old_letter(i).expect("a seat below the chain's highest has a letter");
            seat_lines.push((i, chain_text::at89_dropped(i, letter)));
        }
    } else {
        // The chain's shapes in σ order: the live base card's, then each
        // live addendum's in σ_base order.
        let sigma = |c: usize| match all[c].header.link {
            Some(CardLink::Addendum { sigma_base, .. }) => sigma_base,
            _ => 0,
        };
        let mut addenda: Vec<usize> = live
            .iter()
            .copied()
            .filter(|&c| matches!(all[c].header.link, Some(CardLink::Addendum { .. })))
            .collect();
        addenda.sort_by_key(|&c| (sigma(c), c));
        for c in std::iter::once(0).chain(addenda) {
            for j in 0..all[c].shape_count() {
                let shape = all[c].shape(j)?;
                let walk = mr_codec::walk::unit_walk(shape.descriptor())?;
                let template = shape.in_card_seats(&mr_codec::describe::template_text(&walk));
                specs.push(carried_spec(&all[c], j, template)?);
                used.extend(shape.seats());
            }
        }
        m = chain_m;
    }
    // A `--replace` seat the new card does not have (a room successor drops
    // it: AT89's dropped line stands) is ignored for the new card: no letter,
    // AT88, AT15 or AT77 (STOP 3, Brian 2026-10-15). Every later use of
    // `replace` is per new-card seat.
    // Only errata E163's two checks read the seats it drops: `kept_seeds`
    // and, in step 9, `hotrun::dropped_hot_parent`.
    let (replace, dropped): (BTreeSet<u8>, BTreeSet<u8>) =
        replace.into_iter().partition(|&i| i < m);
    // The changed seats and their rounds (spec §5d *Changed seats and
    // rounds*): 1 + the highest round the seat has on a card given, else 0.
    let changed: BTreeSet<u8> = match kind {
        Kind::Room => (0..m).collect(),
        _ => replace.clone(),
    };
    let rounds: BTreeMap<u8, u32> = (0..m)
        .map(|i| {
            let round = if changed.contains(&i) {
                all.iter()
                    .filter_map(|c| round_on(c, i, network))
                    .max()
                    .map_or(0, |x| x + 1)
            } else {
                live.iter()
                    .find(|&&c| all[c].seat_letters.len() > usize::from(i))
                    .map_or(0, |&c| round_in(&all[c], i))
            };
            (i, round)
        })
        .collect();
    // Step 8: the kept letters; the `--seat-map` kept-seat refusal (spec
    // §5e); the keys and seeds, once; AT76, AT88; fresh letters.
    let kept_letters: Vec<Option<u8>> = (0..m)
        .map(|i| {
            // A `--replace` seat's kept letter is open on either kind (STOP 2
            // Q2, Brian 2026-10-15): a room successor treats it as a
            // carry-over treats a replaced seat.
            if replace.contains(&i) {
                None
            } else {
                old_letter(i)
            }
        })
        .collect();
    // The predecessor's hot entry and seat (step 9 decides the hot seat: AT76,
    // AT88 and the letter tests skip it).
    let pred_hot = hot_of(base);
    let hot_h = pred_hot.map(|x| x.0);
    // `hot` is taken at `@<h>` when the successor's shapes use it (spec §5e
    // *`--seat-map` on a later card*).
    let map_hot = hot_h.filter(|h| *h < m && (kind != Kind::Room || used.contains(h)));
    let by_map = later_seat_map(a, m, map_hot, &kept_letters)?;
    let keys = if fingerprints {
        a.keys.read_typed(r)?
    } else {
        a.keys.read_no_fingerprints(true, r)?
    };
    let seed_set = seedrun::read(a, r)?;
    let letters = RunLetters::read(a, &seed_set, by_map)?;
    let seat_letter = |i: u8| letters.of_seat(i, &keys, &seed_set, network);
    // The run's roles as far as they parse (step 10 refuses one that does not,
    // with today's text): AT22's <replaced seats> and AT29 read them.
    let run_roles: Vec<mr_codec::kits::RoleDecl> = a
        .role
        .iter()
        .filter_map(|x| mr_codec::kits::parse_role(x).ok())
        .collect();
    // H0 (step 9 decides the hot seat on it): `@<p>`, the seat the hot
    // entry's parent fills, its seed-replaced seat first, and `<P'>`. A seat
    // that a room successor drops is none of them (errata E163).
    let h0: Option<(Option<u8>, Option<u8>)> = pred_hot.map(|(h, parent, _, _)| {
        let p_seats: Vec<u8> = (0..chain_m.min(m))
            .filter(|&i| i != h && old_letter(i) == Some(parent))
            .collect();
        let seed_replaced = p_seats
            .iter()
            .copied()
            .filter(|i| replace.contains(i))
            .find_map(|i| seat_letter(i).filter(|&l| l != parent).map(|l| (i, l)));
        match seed_replaced {
            Some((i, l)) => (Some(i), Some(l)),
            None => (p_seats.first().copied(), None),
        }
    });
    // AT22's <kept seats> (spec §5e *AT22*; F's `kept_root_seats`): the
    // `--replace` seats but `@<h>` whose letter on this card is not their old
    // one are seed replacements.
    let seed_replaced: BTreeSet<u8> = replace
        .iter()
        .copied()
        .filter(|&i| Some(i) != hot_h && seat_letter(i) != old_letter(i))
        .collect();
    let kept_root = kept_root_seats(
        &root_made.seats,
        m,
        &used,
        &seed_replaced,
        &replace,
        hot_h.map(|h| (h, h0.and_then(|x| x.0))),
    );
    // AT29 (spec §5e *AT29*): on a room successor given `--root-letters`, a
    // kept root-made seat but `@<h>` whose letter a role `heir:` lists, or
    // that is `@<p>`, gets AT29 right after its AT76 line.
    let at29_seat = |i: u8, l: u8| {
        kind == Kind::Room
            && root_made.letters.is_some()
            && Some(i) != hot_h
            && kept_root.contains(&i)
            && (Some(i) == h0.and_then(|x| x.0)
                || run_roles
                    .iter()
                    .any(|x| x.role == mr_codec::kits::Role::Heir && x.lists_letter(l)))
    };
    let mut at76_lines: Vec<String> = Vec::new();
    for &i in changed.iter().filter(|&&i| Some(i) != hot_h) {
        let want = mr_codec::hot::derivation_path(&card::convention_path(i, rounds[&i], network)?);
        let at_path = keys
            .bindings
            .get(&i)
            .is_some_and(|pos| keys.inputs[*pos - 1].path == want);
        if !at_path {
            let l = kept_letters[usize::from(i)].or_else(|| seat_letter(i));
            let path = mr_codec::plates::show_path(&want);
            at76_lines.push(chain_text::at76(i, l, &path));
            if let Some(l) = l.filter(|&l| at29_seat(i, l)) {
                at76_lines.push(chain_text::at29_for_roots(
                    i,
                    l,
                    &path,
                    network,
                    root_letters.as_ref(),
                ));
            }
        }
    }
    if kind == Kind::Room && !at76_lines.is_empty() {
        r.note(chain_text::ROOM_LINE);
    }
    for l in at76_lines {
        r.note(l);
    }
    if let Some(&i) = replace
        .iter()
        .find(|&&i| Some(i) != hot_h && seat_letter(i).is_none())
    {
        return Err(Failure::invalid(chain_text::at88(i)));
    }
    let named = named_letters(&all, &given);
    let used_letters: BTreeSet<u8> = named.iter().map(|(l, _)| *l).collect();
    let fresh_all: Vec<u8> = (0..16).filter(|l| !used_letters.contains(l)).collect();
    let free: Vec<u8> = fresh_all
        .iter()
        .copied()
        .filter(|x| !letters.all.contains(x))
        .collect();
    let offer = offered(&free, root_letters.is_some());
    // The seats that need a fresh letter: the seed replacements of either
    // kind (a privacy replacement keeps its letter), a room successor's
    // added seats.
    let needs: Vec<u8> = replace
        .iter()
        .copied()
        .filter(|&i| Some(i) != hot_h && seat_letter(i) != old_letter(i))
        .chain(if kind == Kind::Room { chain_m..m } else { 0..0 })
        .collect::<BTreeSet<u8>>()
        .into_iter()
        .collect();
    if let Some(&first) = needs.first() {
        if fresh_all.is_empty() {
            return Err(Failure::invalid(chain_text::at17(
                NoLetterFor::Seat(first),
                &used_letters.iter().copied().collect::<Vec<u8>>(),
            )));
        }
    }
    for &i in &needs {
        if let Some(l) = seat_letter(i) {
            if let Some((_, d)) = named.iter().find(|(x, _)| *x == l) {
                return Err(Failure::invalid(chain_text::at15_seat(l, i, d, &offer)));
            }
        }
    }
    // Step 8, before its last (spec §5e *AT22*; *What `create` checks: the J2 steps*):
    // a `--supersedes` run given `--root -` that keeps a root-made seat.
    if !a.root.is_empty() && !kept_root.is_empty() {
        return Err(Failure::invalid(at22_text(
            &kept_root,
            &seed_replaced,
            if kind == Kind::Room { chain_m..m } else { 0..0 },
            &root_made.seats,
            hot_h.is_some(),
            seat_letter,
            &run_roles,
        )));
    }
    // Step 8, last: a seed taken off one seat and left at another (errata
    // E163).
    let kept_seed = kept_seeds(
        a,
        &used,
        &seed_replaced,
        &replace,
        &dropped,
        hot_h,
        old_letter,
        old_fp,
        seat_letter,
        r,
    )?;
    // Step 9: the hot seat on a successor whose predecessor has a hot entry.
    let mut hot: Option<ChainHot> = None;
    if let Some((h, parent, length, index)) = pred_hot {
        let entry = mr_codec::history::ChildRef {
            parent,
            length,
            index,
        };
        // H0: `p_seat` and `p_new` (computed above, for AT22 and AT29).
        let (p_seat, p_new) = h0.expect("a hot entry has H0");
        let history = super::hotrun::history(
            a,
            &given,
            &cards.iter().map(|x| &x.given).collect::<Vec<_>>(),
        )?;
        let compromised: Vec<(String, Option<mr_codec::history::ChildRef>)> = history
            .compromised
            .iter()
            .map(|id| {
                let child = history
                    .cards
                    .iter()
                    .find(|c| c.set_id == *id)
                    .and_then(|c| {
                        c.child
                            .as_ref()
                            .map(mr_codec::history::ChildEntry::child_ref)
                    });
                (id.clone(), child)
            })
            .collect();
        let hot_child = a
            .hot_child
            .as_deref()
            .map(super::hotrun::parse_hot_child)
            .transpose()?;
        let has_source = !a.hot_record.is_empty()
            || hot_child.is_some_and(|(x, _)| {
                seed_set
                    .as_ref()
                    .is_some_and(|set| set.seeds.iter().any(|sd| sd.letter() == x))
            });
        let named_l = named_letters(&all, &given);
        let free_list = if free.is_empty() {
            String::new()
        } else {
            chain_text::at16_list(&offer)
        };
        // The round `@<h>` has on the successor if it changes: the texts
        // print the new round's path (AT80, AT83) and the warning its round.
        let round = all
            .iter()
            .filter_map(|c| round_on(c, h, network))
            .max()
            .map_or(0, |x| x + 1);
        let path = mr_codec::plates::show_path(&mr_codec::hot::derivation_path(
            &card::convention_path(h, round, network)?,
        ));
        let pred_set_id = base.set_id().to_hex();
        // Spec §5e *The new-root form*, H-S's new-root source line: in a
        // `--supersedes` run given `--root -`, AT80 does not fire at step 9
        // for `--hot-child <P'>:<len>` when `@<p>` is a seed replacement and
        // `<P'>` is the letter `--seat-map` gives `@<p>`; step 10 fires it,
        // in its parent-replaced form, when no root's mask lists `<P'>`.
        let defer_at80 = !a.root.is_empty()
            && !has_source
            && replace.contains(&h)
            && matches!(
                (p_seat, p_new, hot_child),
                (Some(ps), Some(q), Some((x, _)))
                    if x == q && letters.by_map.get(&ps) == Some(&q)
            );
        // AT81's unkeepable form (spec §5d *AT81*, mr-batch-2 item (11)):
        // the predecessor has no fingerprint other than `00000000` and no
        // key at `@<h>`, the test `plan_from_record` makes on a `--hot-on`
        // card.
        let predecessor_unkeepable = base.card_seats().fingerprints[usize::from(h)]
            .is_none_or(|f| f == bitcoin::bip32::Fingerprint::default())
            && base.card_seats().xpubs[usize::from(h)].is_none();
        let inp = super::hotrun::SuccessorHotIn {
            h,
            entry,
            p_seat,
            p_new,
            room: kind == Kind::Room,
            replaced: &replace,
            shapes_use_h: kind != Kind::Room || used.contains(&h),
            round,
            path,
            pred_digest: &d0,
            pred_set_id: &pred_set_id,
            hot_child,
            has_source: has_source || defer_at80,
            named: &named_l,
            free_list: &free_list,
            free: &free,
            retire: &history.retire,
            compromised: &compromised,
            predecessor_unkeepable,
        };
        let at80_deferred = if defer_at80 {
            super::hotrun::at80_parent_replaced_of(&inp)
        } else {
            None
        };
        // The hot parent's seat in `--replace` and dropped: whoever has that
        // seed still has the hot seat's child, and every other (errata E163).
        let parent_dropped: Vec<u8> = dropped
            .iter()
            .copied()
            .filter(|&i| i != h && old_letter(i) == Some(parent))
            .collect();
        if inp.shapes_use_h
            && inp.p_seat.is_none()
            && !parent_dropped.is_empty()
            && !(replace.contains(&h) && hot_child.is_some_and(|(x, _)| x != parent))
        {
            return Err(super::hotrun::dropped_hot_parent(&inp, &parent_dropped));
        }
        let outcome = super::hotrun::successor_hot(&inp, r)?;
        let chain_taken = match outcome {
            super::hotrun::SuccessorHot::NewChild { .. } => named_digests(&all, &given),
            _ => Vec::new(),
        };
        hot = Some(ChainHot {
            h,
            entry,
            child_letter: base.seat_letters[usize::from(h)],
            p_seat,
            p_new,
            outcome,
            chain_taken,
            at80_deferred,
        });
    }
    // AT77, by seat; a privacy replacement's AT15 text, for the key check.
    // The hot seat's line is step 9's (printed after planning).
    let mut privacy: BTreeMap<u8, String> = BTreeMap::new();
    for &i in replace.iter().filter(|&&i| Some(i) != hot_h) {
        let l = seat_letter(i).expect("AT88 refused a replaced seat with no letter");
        let old = old_letter(i).expect("a replaced seat is on a live card");
        if l == old {
            if let Some((_, d)) = named.iter().find(|(x, _)| *x == l) {
                privacy.insert(i, chain_text::at15_seat(l, i, d, &offer));
            }
            seat_lines.push((i, chain_text::at77_privacy(i, l, rounds[&i])));
        } else {
            seat_lines.push((i, chain_text::at77_seed(i, l, old, rounds[&i])));
        }
    }
    seat_lines.sort_by_key(|(i, _)| *i);
    let mut new_letters: BTreeMap<u8, u8> = (0..m)
        .filter(|&i| kept_letters[usize::from(i)].is_none() && Some(i) != hot_h)
        .filter_map(|i| seat_letter(i).map(|l| (i, l)))
        .collect();
    // A new hot child's seat takes its letter from the hot run: the hot
    // token stands in the seat map until then.
    if let (
        Some(h),
        Some(ChainHot {
            outcome: super::hotrun::SuccessorHot::NewChild { .. },
            ..
        }),
    ) = (hot_h, &hot)
    {
        new_letters.insert(
            h,
            letters.by_map.get(&h).copied().unwrap_or(super::HOT_LETTER),
        );
    }
    let keyed = keyed_seats(&all, &live, &rounds, chain_m.min(m), network)?;
    let pubkeys = base.card_seats().xpubs.iter().any(Option::is_some);
    let s_total = match kind {
        Kind::Room => {
            // Σ S_k + room; a table that fails to read is refused at step 10
            // with today's text, so a failure here only leaves 0.
            let sum: Option<u16> = specs
                .iter()
                .map(|s| block_slots(s, network, "create").ok())
                .sum();
            sum.unwrap_or(0) + a.room.unwrap_or(0)
        }
        _ => base.header.s_total(),
    };
    let link = CardLink::Successor {
        pred_digest: *base.digest().as_bytes(),
        pred_set_id: *base.set_id().as_bytes(),
    };
    Ok(Some(ChainRun {
        kind,
        cards,
        chain,
        given,
        keys: Some(keys),
        seed_set,
        link,
        s_total,
        shapes: specs,
        shapes_text,
        shape0_mapping: None,
        m,
        kept_letters,
        rounds,
        changed,
        used,
        keyed,
        fingerprints,
        pubkeys,
        seat_lines,
        key_letters: new_letters.clone(),
        new_letters,
        privacy,
        hot,
        root_made,
        root_letters,
        kept_seed,
    }))
}

/// A placeholder key for an unused parent seat (an addendum's seat no shape
/// of it uses): it has no key in this run, and nothing prints or checks the
/// one standing in (the role table says "key left out"). Its fingerprint is
/// the one a card given declares for the seat. Where a given seed has that
/// fingerprint, the key standing in is that seed's at the seat's path, so the
/// letter checks see the seat's own seed.
pub(crate) fn placeholder_key(
    ch: &ChainRun,
    i: u8,
    round: u32,
    seeds: Option<&SeedSet>,
    network: Network,
) -> Result<mr_codec::plates::KeyInput, Failure> {
    use bitcoin::bip32::{Xpriv, Xpub};
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let xpriv = Xpriv::new_master(network.to_bitcoin(), &[0x5a; 32])
        .map_err(|e| Failure::invalid(e.to_string()))?;
    let path = mr_codec::hot::derivation_path(&card::convention_path(i, round, network)?);
    let fingerprint = ch.cards.iter().find_map(|c| {
        c.card
            .card_seats()
            .fingerprints
            .get(usize::from(i))
            .copied()
            .flatten()
    });
    let own = seeds
        .into_iter()
        .flat_map(|set| &set.seeds)
        .find(|s| Some(s.master_fingerprint()) == fingerprint);
    let xpub = match own {
        Some(s) => s.xpub_at(&path, network)?,
        None => Xpub::from_priv(&secp, &xpriv),
    };
    Ok(mr_codec::plates::KeyInput {
        position: 0,
        source: mr_codec::plates::KeySource::Record,
        fingerprint,
        path,
        xpub,
    })
}

/// A card's hot entry: its hot seat, the parent's letter, the child's length
/// and index (spec §3: the child entry whose child letter is one seat's).
fn hot_of(c: &Card) -> Option<(u8, u8, mr_codec::header::ChildLength, u32)> {
    let h = mr_codec::history::HistoryCard::from_card(c, &[]).ok()?;
    let e = h.child?;
    Some((
        h.hot_seat()?,
        e.parent,
        e.child.length,
        u32::from(e.child.index),
    ))
}

/// The letters of the seeds of `cards`: each seat's but a hot seat's, and
/// the hot child's parent's. An addendum's hot seat is its set's.
pub(crate) fn seed_letters(cards: &[&Card]) -> BTreeSet<u8> {
    let mut out = BTreeSet::new();
    for c in cards {
        let hot = cards
            .iter()
            .filter(|b| mr_codec::chain::set_key(b) == mr_codec::chain::set_key(c))
            .find_map(|b| hot_of(b));
        out.extend(
            c.seat_letters
                .iter()
                .enumerate()
                .filter(|(i, _)| hot.is_none_or(|h| usize::from(h.0) != *i))
                .map(|(_, l)| *l),
        );
        out.extend(hot.map(|h| h.1));
    }
    out
}

/// The free letters as a text offers them: in a set whose run names a root
/// (`--root-letters`), A only when no other letter is free, since the root
/// has letter A.
fn offered(free: &[u8], root: bool) -> Vec<u8> {
    let other: Vec<u8> = free.iter().copied().filter(|&l| l != 0).collect();
    if root && !other.is_empty() {
        other
    } else {
        free.to_vec()
    }
}

/// Whether `card` declares the fingerprint `f` for its seat `i`, at `path`.
pub(crate) fn declares(card: &Card, i: usize, path: &DerivationPath, f: Fingerprint) -> bool {
    let s = card.card_seats();
    f != Fingerprint::default()
        && s.fingerprints.get(i).copied().flatten() == Some(f)
        && s.paths
            .get(i)
            .is_some_and(|p| mr_codec::hot::derivation_path(p) == *path)
}

/// Whether a seat that some shape of the new card uses has no declared
/// fingerprint (spec §2 *ties*, *Older plates in `create`*): `made` gives a
/// seat's path and fingerprint as the new card has them, and at a seat that
/// stays one of `cards`, the cards given, declares the same.
pub(crate) fn undeclared(
    ch: &ChainRun,
    cards: &[&Card],
    made: &dyn Fn(u8) -> Option<(DerivationPath, Fingerprint)>,
) -> bool {
    !ch.used.iter().all(|i| {
        made(*i).is_some_and(|(path, f)| {
            f != Fingerprint::default()
                && (ch.changed.contains(i)
                    || cards.iter().any(|c| declares(c, usize::from(*i), &path, f)))
        })
    })
}

/// What a later card's kit sheets add (spec §5d *Kit sheets of a later
/// card*; A-5 `chainrun` builds `chain_keys`): the main lists' seats and
/// letters, the copies of the chain cards given, and every key of the chain
/// a kit new to the set may need. `inputs` are the run's keys by card seat
/// (a placeholder's or a Pubkeys entry's `position` is 0: the run does not
/// hold it).
pub(crate) fn later_kits(
    ch: &ChainRun,
    new_card: &Card,
    inputs: &[mr_codec::plates::KeyInput],
    letters: &[u8],
    hot_child: Option<(u8, mr_codec::header::ChildLength, u32)>,
) -> Result<mr_codec::kits::LaterKits, Failure> {
    use mr_codec::chain_text::{ChainKeyName, KeySource};
    use mr_codec::kits::ChainKey;
    let mut cards: Vec<&Card> = ch
        .cards
        .iter()
        .enumerate()
        .filter(|(i, _)| ch.chain.dup_of(*i).is_none())
        .map(|(_, c)| &c.card)
        .collect();
    let copies: Vec<(String, String)> = cards
        .iter()
        .map(|c| (c.digest().to_hex(), c.set_id().to_hex()))
        .collect();
    // Whether one of them replaced another (errata E165).
    let replaced = ch.kind != Kind::Addendum
        || cards.iter().any(|x| match x.header.link {
            Some(CardLink::Successor { pred_set_id, .. }) => {
                cards.iter().any(|c| *c.set_id().as_bytes() == pred_set_id)
            }
            _ => false,
        });
    // Each shape of the later cards given, and which of its keys the card
    // brought: those its own parent does not use.
    let seat_path = |c: &Card, i: u8| {
        let p = c.card_seats().paths.get(usize::from(i))?;
        Some((i, mr_codec::hot::derivation_path(p)))
    };
    let keys_of = |c: &Card, k: usize| -> Vec<(u8, bitcoin::bip32::DerivationPath)> {
        let seats = c.shape(k).map(|s| s.seats()).unwrap_or_default();
        seats.into_iter().filter_map(|i| seat_path(c, i)).collect()
    };
    let parent_of = |c: &Card, of: &[&Card]| -> Option<usize> {
        let parent = match c.header.link {
            Some(CardLink::Addendum { parent_set_id, .. }) => parent_set_id,
            Some(CardLink::Successor { pred_set_id, .. }) => pred_set_id,
            None => return None,
        };
        of.iter()
            .position(|p| *p.set_id().as_bytes() == parent && p.digest() != c.digest())
    };
    // The oldest card first: a kept key's plates were made for it.
    let mut rest = std::mem::take(&mut cards);
    while !rest.is_empty() {
        let at = rest
            .iter()
            .position(|c| parent_of(c, &rest).is_none())
            .unwrap_or(0);
        cards.push(rest.remove(at));
    }
    let mut old_shapes = Vec::new();
    for c in &cards {
        let Some(p) = parent_of(c, &cards).map(|at| cards[at]) else {
            continue;
        };
        let before: Vec<_> = (0..p.shape_count()).flat_map(|k| keys_of(p, k)).collect();
        old_shapes.extend((0..c.shape_count()).map(|k| {
            keys_of(c, k)
                .into_iter()
                .map(|x| {
                    let new = !before.contains(&x);
                    (x.0, x.1, new)
                })
                .collect::<Vec<_>>()
        }));
    }
    let made = new_card.card_seats();
    let undeclared = undeclared(ch, &cards, &|i| {
        let i = usize::from(i);
        let path = mr_codec::hot::derivation_path(made.paths.get(i)?);
        Some((path, made.fingerprints.get(i).copied().flatten()?))
    });
    cards.push(new_card);
    let mut keys: Vec<ChainKey> = Vec::new();
    // The keys that some shape uses whose tie the run cannot work out.
    let mut unknown: BTreeSet<usize> = BTreeSet::new();
    for c in &cards {
        // The keys the run has on this card: the card's own, and the run's
        // at the same seat and path (a placeholder's seat is in no shape of
        // the new card).
        let card_ties = mr_codec::ties::CardTies::of_card_with(c, &|i| {
            let at = c.card_seats().paths.get(usize::from(i))?;
            let k = inputs.get(usize::from(i))?;
            (ch.used.contains(&i) && k.path == mr_codec::hot::derivation_path(at)).then_some(k.xpub)
        })?;
        let hot = hot_of(c);
        let used: BTreeSet<u8> = (0..c.shape_count())
            .filter_map(|k| c.shape(k).ok())
            .flat_map(|s| s.seats())
            .collect();
        for &i in &used {
            let Some(p) = c.card_seats().paths.get(usize::from(i)) else {
                continue;
            };
            let path = mr_codec::hot::derivation_path(p);
            let at = match keys.iter().position(|k| k.name.seat == i && k.path == path) {
                Some(at) => at,
                None => {
                    let (source, hot_of) = match hot.filter(|h| h.0 == i) {
                        Some((_, parent, length, index)) => (
                            KeySource::HotChild {
                                parent,
                                len: length.words() as u8,
                                index,
                            },
                            Some((parent, length, index)),
                        ),
                        None => (KeySource::Seed(c.seat_letters[usize::from(i)]), None),
                    };
                    keys.push(ChainKey {
                        name: ChainKeyName {
                            seat: i,
                            round: round_in(c, i),
                            letter: c.seat_letters[usize::from(i)],
                        },
                        path: path.clone(),
                        fingerprint: None,
                        xpub: None,
                        ties: Vec::new(),
                        first_card: c.digest().to_hex(),
                        source,
                        hot_of,
                    });
                    keys.len() - 1
                }
            };
            let k = &mut keys[at];
            if k.fingerprint.is_none() {
                k.fingerprint = c
                    .card_seats()
                    .fingerprints
                    .get(usize::from(i))
                    .copied()
                    .flatten();
            }
            let of_card = card_ties.for_seat(i);
            if of_card.is_empty() {
                unknown.insert(at);
            }
            for t in of_card {
                if !k.ties.contains(&t) {
                    k.ties.push(t);
                }
            }
        }
    }
    for at in unknown {
        keys[at].ties.clear();
    }
    // The run holds a key where a `--keys` value (position > 0) of the new
    // card is at that key's path.
    for k in &mut keys {
        if let Some(inp) = inputs.get(usize::from(k.name.seat)) {
            if inp.position > 0 && inp.path == k.path {
                k.xpub = Some(inp.xpub);
            }
        }
    }
    Ok(mr_codec::kits::LaterKits {
        main_seats: ch.changed.clone(),
        shapes: (0..new_card.shape_count())
            .filter_map(|k| new_card.shape(k).ok())
            .map(|s| s.seats().into_iter().collect())
            .collect(),
        old_shapes,
        main_letters: ch
            .changed
            .iter()
            .filter_map(|&i| letters.get(usize::from(i)).copied())
            .collect(),
        copies,
        replaced,
        undeclared,
        chain_keys: keys,
        hot_child,
    })
}

/// The kits of an addendum whose printed check is refused (errata E156),
/// `None` where there is none, and on every other card. Each kit's check is
/// judged as `mr verify` judges it ([`crate::app::ties::refused_shapes`]),
/// with the plates that the kit sheets of the chain give it: each key's plate
/// names the wallets of the oldest card that uses the key. A kit whose seeds
/// are all new to the set gets its plates from this run, whose lines name
/// every wallet of the key where the run has its record and those wallets.
/// The run lacks the keys of the seats that the addendum does not use. A key
/// of its own stands for each key, since a plate is only asked whether it
/// names a wallet that the same keys make.
pub(crate) fn refused_kits(
    ch: &ChainRun,
    new_card: &Card,
    later: &mr_codec::kits::LaterKits,
    kits: &mr_codec::kits::Kits,
    roles: &[mr_codec::kits::RoleDecl],
    network: Network,
) -> Result<Option<chain_text::RefusedShapes>, Failure> {
    use bitcoin::bip32::{Xpriv, Xpub};
    use mr_codec::plates::{KeyInput, KeySource};
    if ch.kind != Kind::Addendum {
        return Ok(None);
    }
    let mut cards = vec![new_card.clone()];
    cards.extend(
        ch.cards
            .iter()
            .enumerate()
            .filter(|(i, _)| ch.chain.dup_of(*i).is_none())
            .map(|(_, c)| c.card.clone()),
    );
    // A card's key of the seat `i`, at the seat's path on that card.
    let path_on = |c: &Card, i: u8| {
        let p = c.card_seats().paths.get(usize::from(i))?;
        Some(mr_codec::hot::derivation_path(p))
    };
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let master = Xpriv::new_master(network.to_bitcoin(), &[0x5a; 32])
        .map_err(|e| Failure::invalid(e.to_string()))?;
    let mut keys: Vec<Xpub> = Vec::new();
    for k in &later.chain_keys {
        let own = cards.iter().find_map(|c| {
            let x = c
                .card_seats()
                .xpubs
                .get(usize::from(k.name.seat))?
                .as_ref()?;
            (path_on(c, k.name.seat).as_ref() == Some(&k.path)).then_some(*x)
        });
        keys.push(match own {
            Some(x) => Xpub {
                network: master.network,
                ..x
            },
            // At the key's own path, since a key elsewhere is seated nowhere.
            None => {
                let x = master
                    .derive_priv(&secp, &k.path)
                    .map_err(|e| Failure::invalid(e.to_string()))?;
                Xpub::from_priv(&secp, &x)
            }
        });
    }
    let mut of_cards = Vec::new();
    for c in &cards {
        of_cards.push(mr_codec::ties::CardTies::of_card_with(c, &|i| {
            let p = path_on(c, i)?;
            let at = later
                .chain_keys
                .iter()
                .position(|x| x.name.seat == i && x.path == p)?;
            Some(keys[at])
        })?);
    }
    // Each key's plate as the oldest card's kits have it, and as a line of
    // this run makes it: with the wallets of every card that uses the key.
    let mut kept: Vec<Vec<[u8; 4]>> = Vec::new();
    let mut made: Vec<Vec<[u8; 4]>> = Vec::new();
    for k in &later.chain_keys {
        let seat = k.name.seat;
        let first = cards
            .iter()
            .position(|c| c.digest().to_hex() == k.first_card)
            .expect("the key is of a card of the chain");
        let oldest = of_cards[first].for_seat(seat);
        let mut all: Vec<[u8; 4]> = Vec::new();
        if k.xpub.is_some() && !k.ties.is_empty() {
            for (c, t) in cards.iter().zip(&of_cards) {
                if path_on(c, seat).as_ref() == Some(&k.path) {
                    all.extend(t.for_seat(seat));
                }
            }
        }
        made.push(if all.is_empty() { oldest.clone() } else { all });
        kept.push(oldest);
    }
    let on_a_card = |l: u8| ch.cards.iter().any(|c| c.card.seat_letters.contains(&l));
    let mut refused = Vec::new();
    for kit in &kits.kits {
        let Some(part) = &kit.new_kit else { continue };
        let new_holder = roles
            .iter()
            .filter(|r| r.name == kit.name && r.role == kit.role)
            .any(|r| {
                !r.listed.is_empty()
                    && r.listed.iter().all(|l| match l {
                        mr_codec::kits::Listed::Seed(s) => !on_a_card(s.letter),
                        mr_codec::kits::Listed::Hot => false,
                    })
            });
        let ties = if new_holder { &made } else { &kept };
        // The plates of this addendum's new seats.
        let own = kit.plates();
        let given: Vec<KeyInput> = later
            .chain_keys
            .iter()
            .enumerate()
            .map(|(at, k)| KeyInput {
                position: at + 1,
                source: if part.mk1.contains(&k.name)
                    || (own.contains(&k.name.seat)
                        && path_on(new_card, k.name.seat).as_ref() == Some(&k.path))
                {
                    KeySource::Plate {
                        ties: ties[at].clone(),
                    }
                } else {
                    KeySource::Record
                },
                fingerprint: k.fingerprint,
                path: k.path.clone(),
                xpub: keys[at],
            })
            .collect();
        let shapes = crate::app::ties::refused_shapes(&cards, network, &given)?;
        if !shapes.is_empty() {
            refused.push((kit.label.clone(), shapes));
        }
    }
    Ok((!refused.is_empty()).then_some(chain_text::RefusedShapes { kits: refused }))
}

/// The warning of an addendum whose printed checks are refused (errata
/// E156): why, then the room successor of AT18. A new seat's letter is the
/// new card's, so no seed is read a second time.
pub(crate) fn no_new_seat_warning(
    a: &CreateRequest,
    ch: &ChainRun,
    new_card: &Card,
    network: Network,
    refused: &chain_text::RefusedShapes,
) -> Result<String, Failure> {
    let all: Vec<Card> = ch.cards.iter().map(|c| c.card.clone()).collect();
    let live: Vec<usize> = (0..all.len())
        .filter(|&i| !ch.chain.is_retired(i) && ch.chain.dup_of(i).is_none())
        .collect();
    let s7 = Step7::read(
        a,
        network,
        &ch.cards,
        &all,
        &ch.chain,
        &ch.given,
        &live,
        &ch.shapes,
        &|_, added| {
            let of = |i: &u8| Some((*i, *new_card.seat_letters.get(usize::from(*i))?));
            added.iter().filter_map(of).collect()
        },
    )?;
    // The successor holds every shape of the chain and the addendum's: the
    // slots form, which step 7 let through.
    let first = chain_text::At18First::Slots { need: 0, left: 0 };
    let way = s7.at18_in(first, &ch.root_made, ch.root_letters.as_ref());
    Ok(chain_text::no_new_seat_warning(refused, &way))
}

/// The AT5 lines of a later card's run (A-7), seat and line, in print order:
/// per shape ascending, per seat the shape uses that is not the hot seat,
/// ascending (spec §5d *Kit notes and pages*, AT5). `strings` are the new
/// card's strings.
pub(crate) fn at5_lines(
    run: &ChainRun,
    card: &Card,
    strings: &[String],
    network: Network,
) -> Vec<(u8, String)> {
    let given: Vec<Vec<String>> = run.cards.iter().map(|c| c.strings.clone()).collect();
    let net = network.to_string();
    let hot = hot_seat_of(card);
    let fingerprints = card.card_seats().fingerprints.iter().any(Option::is_some);
    let mut out = Vec::new();
    for k in 0..card.shape_count() {
        let Ok(shape) = card.shape(k) else { continue };
        let mut seats = shape.seats();
        seats.sort_unstable();
        let uses_hot = hot.is_some_and(|h| seats.contains(&h));
        for i in seats.into_iter().filter(|i| Some(*i) != hot) {
            out.push((
                i,
                chain_text::at5(
                    k,
                    i,
                    card.seat_letters[usize::from(i)],
                    strings,
                    &net,
                    (card.shape_count() >= 2).then_some(k),
                    uses_hot,
                    &given,
                    fingerprints,
                ),
            ));
        }
    }
    out
}

/// A card's hot seat (the seat of its hot entry's child letter).
pub(crate) fn hot_seat_of(card: &Card) -> Option<u8> {
    hot_of(card).map(|h| h.0)
}

/// The AT4 lines of a later card's run (A-7): one per shape, ascending.
/// `hot_path` is the hot seat's path on the new card, filled, for a shape
/// that uses the hot seat (`None` on an addendum).
pub(crate) fn at4_lines(
    run: &ChainRun,
    card: &Card,
    strings: &[String],
    network: Network,
    hot_path: Option<&str>,
) -> Vec<String> {
    let given: Vec<Vec<String>> = run.cards.iter().map(|c| c.strings.clone()).collect();
    let net = network.to_string();
    let hot = hot_seat_of(card);
    let fingerprints = card.card_seats().fingerprints.iter().any(Option::is_some);
    (0..card.shape_count())
        .map(|k| {
            let uses_hot = hot.is_some_and(|h| {
                card.shape(k)
                    .map(|s| s.seats().contains(&h))
                    .unwrap_or(false)
            });
            chain_text::at4(
                strings,
                &net,
                (card.shape_count() >= 2).then_some(k),
                &card.digest().to_hex(),
                if uses_hot { hot_path } else { None },
                &given,
                fingerprints,
            )
        })
        .collect()
}

// ---- fold J slice J2: AT21 and AT18 whole (plan step A) -------------------

/// The letters of the seats a run adds, from its number of seats and those
/// seats.
type LettersOf<'a> = &'a dyn Fn(u8, &[u8]) -> BTreeMap<u8, u8>;

/// What step 7 of an addendum run knows when it refuses with AT21 (spec §5e
/// *AT21*) or AT18 (spec §5e *No room*): both texts' inputs, read before
/// step 8. No key, seed or root of the run is read for the run here: a
/// `--keys` or `--seeds` value is read only to name an added seat's letter
/// ([`step7_letters`]), into a report that is never printed, and a value
/// that does not read names nothing (step 8, which would refuse it, never
/// runs: this step refuses).
struct Step7 {
    /// Parts 1 and the command head (spec §5d *The successor command*,
    /// Inputs), without part 1b, which [`Step7::head`] adds.
    head: chain_text::ChainCmdHead,
    /// The live chain's card seats are `0 … next_seat − 1`.
    next_seat: u8,
    /// Each live chain seat's letter as the cards give it (the live base
    /// card's, or, for a seat an addendum added, that addendum's).
    old: Vec<Option<u8>>,
    /// The seats the addendum run adds (`next_seat … m − 1`), ascending.
    added: Vec<u8>,
    /// Each added seat's letter in the run, where its `--seat-map`,
    /// `--word1` or `--seeds` names it.
    run_letter: BTreeMap<u8, u8>,
    /// The run's `--role` values that parse (a value that does not lists
    /// nothing: step 10, which refuses it, never runs).
    roles: Vec<mr_codec::kits::RoleDecl>,
    /// Every letter a card given names, ascending (AT17's \<list\>).
    used: Vec<u8>,
    /// Every fresh letter, ascending (spec §5d *Fresh letters*: no card
    /// given names it).
    fresh: Vec<u8>,
    /// The live base card's hot entry: `@<h>`, `<P>`, `<len>` and `<j>`.
    hot: Option<(u8, u8, u32, u32)>,
    /// `@<p>`: the lowest live seat but `@<h>` whose letter is `<P>`.
    p_seat: Option<u8>,
    /// The printed path of each live seat (and `@<h>`) at the round a room
    /// successor computes (spec §5d *Changed seats and rounds*: 1 + its
    /// highest round on a card given, else 0), and of each added seat at
    /// round 0.
    paths: BTreeMap<u8, String>,
}

impl Step7 {
    /// Reads step 7's inputs (the `--shapes` blocks already passed
    /// `block_slots`, so `block_mapping` parses each again without a new
    /// refusal). `letters` gives the letters of the seats the run adds, from
    /// the number of seats and those seats.
    #[allow(clippy::too_many_arguments)]
    fn read(
        a: &CreateRequest,
        network: Network,
        cards: &[ChainCard],
        all: &[Card],
        chain: &Chain,
        given: &[Given],
        live: &[usize],
        specs: &[ShapeSpec],
        letters: LettersOf<'_>,
    ) -> Result<Step7, Failure> {
        let mut seats: BTreeSet<u8> = BTreeSet::new();
        for s in specs {
            seats.extend(block_mapping(s, network)?);
        }
        let next_seat = chain.next_seat();
        let m = seats.iter().copied().max().map_or(0, |x| x + 1);
        let added: Vec<u8> = (next_seat..m).collect();
        let old: Vec<Option<u8>> = (0..next_seat)
            .map(|i| {
                live.iter()
                    .find_map(|&c| all[c].seat_letters.get(usize::from(i)).copied())
            })
            .collect();
        let run_letter = letters(m, &added);
        let roles: Vec<mr_codec::kits::RoleDecl> = a
            .role
            .iter()
            .filter_map(|s| mr_codec::kits::parse_role(s).ok())
            .collect();
        let used: BTreeSet<u8> = named_letters(all, given).iter().map(|(l, _)| *l).collect();
        let fresh: Vec<u8> = (0..16).filter(|l| !used.contains(l)).collect();
        let hot = hot_of(&all[0]).map(|(h, p, len, j)| (h, p, len.words(), j));
        let p_seat = hot.and_then(|(h, p, _, _)| {
            (0..next_seat).find(|&i| i != h && old[usize::from(i)] == Some(p))
        });
        let show = |i: u8, round: u32| -> Result<String, Failure> {
            Ok(mr_codec::plates::show_path(
                &mr_codec::hot::derivation_path(&card::convention_path(i, round, network)?),
            ))
        };
        let round = |i: u8| {
            all.iter()
                .filter_map(|c| round_on(c, i, network))
                .max()
                .map_or(0, |x| x + 1)
        };
        let mut paths: BTreeMap<u8, String> = BTreeMap::new();
        for i in 0..next_seat {
            paths.insert(i, show(i, round(i))?);
        }
        if let Some((h, _, _, _)) = hot {
            paths.insert(h, show(h, round(h))?);
        }
        for &s in &added {
            paths.insert(s, show(s, 0)?);
        }
        let base_set = *all[0].set_id().as_bytes();
        let head = chain_text::ChainCmdHead {
            card_strings: cards[0].strings.clone(),
            other_cards: cards[1..].iter().map(|c| c.strings.clone()).collect(),
            no_other_addenda: !cards[1..].iter().any(|c| {
                matches!(c.card.header.link, Some(CardLink::Addendum { parent_set_id, .. }) if parent_set_id == base_set)
            }),
            no_other_retired_cards: matches!(
                all[0].header.link,
                Some(CardLink::Successor { .. })
            ),
            network,
            root_letters: None,
        };
        Ok(Step7 {
            head,
            next_seat,
            old,
            added,
            run_letter,
            roles,
            used: used.into_iter().collect(),
            fresh,
            hot,
            p_seat,
            paths,
        })
    }

    /// The command head with part 1b: the run's `--root-letters` values,
    /// when given (spec §5e *The new-root form*, part 1b; W-14 stage 1).
    fn head(&self, root_letters: Option<&chain_text::RootLetters>) -> chain_text::ChainCmdHead {
        let mut head = self.head.clone();
        head.root_letters = root_letters.cloned();
        head
    }

    /// Whether the new root fills added seat `s` (spec §5e *AT21*, Letters:
    /// its letter in the run is listed by a `creator` or `heir` role).
    fn root_fills(&self, s: u8) -> bool {
        self.run_letter.get(&s).is_some_and(|&l| {
            self.roles.iter().any(|r| {
                matches!(
                    r.role,
                    mr_codec::kits::Role::Creator | mr_codec::kits::Role::Heir
                ) && r.lists_letter(l)
            })
        })
    }

    /// A hot clause's input from the live base card's hot entry (spec §5d
    /// *The successor command*, part 5): H-S (`SeatReplaced`, `new_parent`
    /// \<P'\>) or H-R (`Room`), at `@<h>`'s path at the successor's round.
    fn clause(&self, clause: chain_text::HotClause, new_parent: String) -> chain_text::HotClauseIn {
        let (h, p, len, _) = self.hot.expect("a hot clause on a card with a hot seat");
        chain_text::HotClauseIn {
            parent_fills_seat: clause == chain_text::HotClause::Room && self.p_seat.is_some(),
            clause,
            parent: letter_char(p),
            new_parent,
            len,
            path: self.paths[&h].clone(),
            retire_index: None,
        }
    }

    /// AT21, or AT17 when no letter is fresh (spec §5e *AT21*, every form;
    /// J2-PLAN-OPEN Q1 = A's *Eight shapes* `<file>` clause when `no_room`
    /// is the 8-shapes form). The forms of option (2), in this order:
    /// without `--root-letters`; *No seat for a new root* (\<seats\> empty
    /// and no added seat the new root fills); *Letters short*; the room
    /// successor. With `no_room` (AT18 would refuse, *No room*) option (1)
    /// is not printed, and in the *No seat for a new root* case AT18 prints
    /// in place of AT21 (review r1 `front` I1, owner a).
    fn at21(
        &self,
        root_made: &RootMade,
        root_letters: Option<&chain_text::RootLetters>,
        no_room: Option<chain_text::At18First>,
    ) -> String {
        use chain_text::{At18First, At21Added, At21Hot, At21Option2, HotClause};
        let eight_shapes = matches!(no_room, Some(At18First::EightShapes));
        if let (true, Some(&s)) = (self.fresh.is_empty(), self.added.first()) {
            return chain_text::at17(NoLetterFor::Seat(s), &self.used);
        }
        let h = self.hot.map(|x| x.0);
        let seats: Vec<u8> = root_made.seats.iter().copied().collect();
        let option2 = if root_made.letters.is_none() {
            At21Option2::WithoutRootLetters
        } else if seats.is_empty() && !self.added.iter().any(|&s| self.root_fills(s)) {
            if let Some(first) = no_room {
                return self.at18(first, root_made, root_letters);
            }
            At21Option2::NoSeatForNewRoot
        } else {
            // Letters: each seat of <R> but `@<h>`, ascending, then each
            // added seat, ascending, takes the lowest fresh letter, skipping
            // A, that no earlier seat took.
            let mut pool = self.fresh.iter().copied().filter(|&l| l != 0);
            let mut took: BTreeMap<u8, u8> = BTreeMap::new();
            let mut short_seats: Vec<u8> = Vec::new();
            let mut short_added: Vec<u8> = Vec::new();
            for &i in seats.iter().filter(|&&i| Some(i) != h) {
                match pool.next() {
                    Some(l) => {
                        took.insert(i, l);
                    }
                    None => short_seats.push(i),
                }
            }
            for &s in &self.added {
                match pool.next() {
                    Some(l) => {
                        took.insert(s, l);
                    }
                    None => short_added.push(s),
                }
            }
            if !short_seats.is_empty() || !short_added.is_empty() {
                At21Option2::LettersShort {
                    seats,
                    short_seats,
                    short_added,
                    used: self.used.clone(),
                }
            } else {
                // <map>: one item per card seat of the successor (the live
                // chain's seats, then the added seats): `hot` at `@<h>`, a
                // seat of <R>'s or an added seat's letter from the letters
                // step, a kept seat's letter as the cards give it.
                let top = self.next_seat.max(self.added.last().map_or(0, |s| s + 1));
                let map: Vec<Option<u8>> = (0..top)
                    .map(|i| {
                        if Some(i) == h {
                            None
                        } else {
                            Some(took.get(&i).copied().unwrap_or_else(|| {
                                self.old[usize::from(i)].expect("a live seat has a letter")
                            }))
                        }
                    })
                    .collect();
                let added: Vec<At21Added> = self
                    .added
                    .iter()
                    .map(|&s| At21Added {
                        seat: s,
                        letter: took[&s],
                        root_fills: self.root_fills(s),
                    })
                    .collect();
                // `@<h>` is in <seats> only when `@<p>` is (spec §5e
                // *Root-made seats*), so `@<p>` took a letter: <P'>.
                let hot = self.hot.map(|(h, _, _, j)| {
                    match (seats.contains(&h), self.p_seat.and_then(|p| took.get(&p))) {
                        (true, Some(&q)) => At21Hot::InSeats {
                            h,
                            clause: self
                                .clause(HotClause::SeatReplaced, letter_char(q).to_string()),
                        },
                        _ => At21Hot::NotInSeats {
                            h,
                            j,
                            clause: self.clause(HotClause::Room, String::new()),
                        },
                    }
                });
                At21Option2::Room {
                    seats,
                    map,
                    added,
                    hot,
                    eight_shapes,
                }
            }
        };
        chain_text::at21_with_seats(
            &chain_text::At21In {
                head: self.head(root_letters),
                free: self.fresh.clone(),
                hot_seat: h,
                option2,
                no_room: no_room.is_some(),
            },
            &self.old,
            self.hot.map(|h| h.1),
        )
    }

    /// AT18 whole (spec §5e *No room*, lines 1 to 5): line 2's AT76 lines
    /// for each live chain seat but `@<h>` at the room successor's round and
    /// the letter the cards give it, each followed by AT29 when the run was
    /// given `--root-letters` and the seat is root-made and either its
    /// letter is listed by a `heir` role of the run or it is `@<p>`; then
    /// each added seat at round 0, its letter where the run names it; line
    /// 3 on a card with a hot seat (H-R); line 4's room successor.
    fn at18(
        &self,
        first: chain_text::At18First,
        root_made: &RootMade,
        root_letters: Option<&chain_text::RootLetters>,
    ) -> String {
        chain_text::at18(&self.at18_in(first, root_made, root_letters))
    }

    /// AT18's input.
    fn at18_in(
        &self,
        first: chain_text::At18First,
        root_made: &RootMade,
        root_letters: Option<&chain_text::RootLetters>,
    ) -> chain_text::At18In {
        let h = self.hot.map(|x| x.0);
        let heir = |l: u8| {
            self.roles
                .iter()
                .any(|r| r.role == mr_codec::kits::Role::Heir && r.lists_letter(l))
        };
        let mut exports: Vec<chain_text::ExportLine> = Vec::new();
        for i in (0..self.next_seat).filter(|&i| Some(i) != h) {
            let letter = self.old[usize::from(i)];
            exports.push(chain_text::ExportLine {
                seat: i,
                letter,
                path: self.paths[&i].clone(),
                at29: root_made.seats.contains(&i)
                    && letter.is_some_and(|l| heir(l) || Some(i) == self.p_seat),
            });
        }
        for &s in &self.added {
            exports.push(chain_text::ExportLine {
                seat: s,
                letter: self.run_letter.get(&s).copied(),
                path: self.paths[&s].clone(),
                at29: false,
            });
        }
        chain_text::At18In {
            first,
            exports,
            hot: self.hot.map(|(h, _, _, j)| {
                (
                    h,
                    j,
                    self.clause(chain_text::HotClause::Room, String::new()),
                )
            }),
            head: self.head(root_letters),
            added: self.added.clone(),
        }
    }
}

/// Each added seat's letter in an addendum run at step 7 (spec §5e *AT21*,
/// Letters; *No room*, line 2): its `--seat-map` item, else its `--word1`,
/// else the seed in `--seeds` that derives its key in `--keys` (the order
/// of [`RunLetters::of_seat`]). Each source is read without refusing: a
/// value that does not read names no letter, and nothing read here prints
/// (the keys and seeds go into a report that is dropped).
fn step7_letters(
    a: &CreateRequest,
    m: u8,
    added: &[u8],
    fingerprints: bool,
    network: Network,
) -> BTreeMap<u8, u8> {
    let by_map: BTreeMap<u8, u8> = a
        .seat_map
        .as_deref()
        .and_then(|t| super::seat_map(t, usize::from(m), None).ok())
        .map(|v| {
            v.iter()
                .enumerate()
                .filter(|(_, l)| **l != super::HOT_LETTER)
                .filter_map(|(k, l)| u8::try_from(k).ok().map(|k| (k, *l)))
                .collect()
        })
        .unwrap_or_default();
    let mut by_word1: BTreeMap<u8, u8> = BTreeMap::new();
    for w in &a.word1 {
        let Some((j, word)) = w.trim().split_once('=') else {
            continue;
        };
        let Ok(j) = j.trim().trim_start_matches('@').parse::<u32>() else {
            continue;
        };
        if let (Ok(l), Ok(i)) = (
            mr_codec::seeds::word1_letter(j, word.trim()),
            u8::try_from(j),
        ) {
            by_word1.insert(i, l);
        }
    }
    let mut scratch = Report::default();
    let keys = if fingerprints {
        a.keys.read_typed(&mut scratch)
    } else {
        a.keys.read_no_fingerprints(true, &mut scratch)
    }
    .ok();
    let seed_set = seedrun::read(a, &mut scratch).ok().flatten();
    let letters = RunLetters {
        by_map,
        by_word1,
        all: BTreeSet::new(),
    };
    added
        .iter()
        .filter_map(|&s| {
            let l = match &keys {
                Some(k) => letters.of_seat(s, k, &seed_set, network),
                None => letters
                    .by_map
                    .get(&s)
                    .or_else(|| letters.by_word1.get(&s))
                    .copied(),
            };
            l.map(|l| (s, l))
        })
        .collect()
}

// ---- fold J slice J2: the move check T21, the heir plate check (plan step K)

/// The live chain's letter at card seat `i`: the letter of the first live
/// card given (not retired, not a duplicate) that has the seat; `None` for
/// a seat no live card has (one this run's addendum or room successor adds).
fn live_letter(run: &ChainRun, i: u8) -> Option<u8> {
    (0..run.cards.len())
        .filter(|&k| !run.chain.is_retired(k) && run.chain.dup_of(k).is_none())
        .find_map(|k| run.cards[k].card.seat_letters.get(usize::from(i)).copied())
}

/// The `--replace` seats on the new card (`m` of them), as `successor`
/// reads them (a seat a room successor drops is left out).
fn replace_on_card(a: &CreateRequest, run: &ChainRun) -> BTreeSet<u8> {
    a.replace
        .iter()
        .filter_map(|v| super::typed_j(v))
        .filter_map(|i| u8::try_from(i).ok())
        .filter(|&i| i < run.m)
        .collect()
}

/// The seats of a successor that are seed replacements (spec §5d *Which
/// replacement `create` read*): each `--replace` seat on the new card but
/// `@<h>` whose letter on `card` (the new card) is not its live letter.
fn seed_replaced(a: &CreateRequest, run: &ChainRun, card: &Card, h: Option<u8>) -> BTreeSet<u8> {
    replace_on_card(a, run)
        .into_iter()
        .filter(|&i| Some(i) != h)
        .filter(|&i| card.seat_letters.get(usize::from(i)).copied() != live_letter(run, i))
        .collect()
}

/// AT28's named roots and \<root n's letters\> (spec §5e *The move check
/// T21 on a later card*; W-14 stage 1: one command per root plate), or
/// empty when AT28 does not print: the run was given `--root-letters` and
/// the new card `card` keeps a root-made seat other than `@<h>` (on an
/// addendum every root-made seat on the card; on a successor each that
/// AT22's `<kept seats>` counts, [`kept_root_seats`]). Each root of the
/// run's values ([`chain_text::RootLetters::roots`], the bare list root 1),
/// ascending, with every letter of its value that a seat of `card` has
/// ([`kept_root_letters`]), ascending; a root with none is left out.
/// `@<h>` is the hot seat of the `--addendum-to` or `--supersedes` card.
pub(crate) fn t21_letters(
    a: &CreateRequest,
    run: &ChainRun,
    card: &Card,
) -> Vec<chain_text::RootCardLetters> {
    let Some(values) = run.root_letters.as_ref() else {
        return Vec::new();
    };
    let h = hot_seat_of(&run.cards[0].card);
    let kept: BTreeSet<u8> = match run.kind {
        Kind::Addendum => run
            .root_made
            .seats
            .iter()
            .copied()
            .filter(|&i| i < run.m)
            .collect(),
        Kind::CarryOver | Kind::Room => kept_root_seats(
            &run.root_made.seats,
            run.m,
            &run.used,
            &seed_replaced(a, run, card, h),
            &replace_on_card(a, run),
            run.hot.as_ref().map(|x| (x.h, x.p_seat)),
        ),
    };
    if kept.iter().all(|&i| Some(i) == h) {
        return Vec::new();
    }
    values
        .roots()
        .into_iter()
        .map(|(n, letters)| {
            let on_card: Vec<u8> = kept_root_letters(&letters, &card.seat_letters)
                .into_iter()
                .collect();
            (n, on_card)
        })
        .filter(|(_, l)| !l.is_empty())
        .collect()
}

/// The successor's root rehearsal line's roots (spec §5e *The successor's
/// root rehearsal line*; W-14 stage 1): [`t21_letters`] on a `--supersedes`
/// run without `--root -` (`root_mode` false); empty on an addendum, on a
/// new-root successor (which prints today's first-card line for its new
/// root instead) and when AT28 does not print.
pub(crate) fn rehearsal_letters(
    a: &CreateRequest,
    run: &ChainRun,
    card: &Card,
    root_mode: bool,
) -> Vec<chain_text::RootCardLetters> {
    if run.kind == Kind::Addendum || root_mode {
        return Vec::new();
    }
    t21_letters(a, run, card)
}

/// The heir plate checks on a later card (spec §5e *New seats and replaced
/// seats*, "The heir plate check on a later card"), in print order: for
/// each seat of `card` whose seed is new on it (an addendum's new seat, a
/// seat a room successor adds, a seed replacement; never a privacy
/// replacement, never `@<h>`), ascending, and each `heir` role of `roles`
/// that lists its letter, in `--role` order, the line
/// `error::heir_plate_check_chain` (\<chain cards\> AT4's), each distinct
/// line once. A seat whose letter is in `words_printed` (a new-root
/// successor's heir seat whose words it printed: its day-0 heir line stands
/// in for this one, plan step N) is left out.
pub(crate) fn heir_check_lines(
    a: &CreateRequest,
    run: &ChainRun,
    card: &Card,
    roles: &[mr_codec::kits::RoleDecl],
    network: Network,
    words_printed: &BTreeSet<u8>,
) -> Vec<String> {
    let h = hot_seat_of(&run.cards[0].card);
    let new_seeds: BTreeSet<u8> = match run.kind {
        Kind::Addendum => run.changed.clone(),
        Kind::Room => (0..run.m)
            .filter(|&i| Some(i) != h && live_letter(run, i).is_none())
            .chain(seed_replaced(a, run, card, h))
            .collect(),
        Kind::CarryOver => seed_replaced(a, run, card, h),
    };
    let chain: Vec<Vec<String>> = run.cards.iter().map(|c| c.strings.clone()).collect();
    let net = network.to_string();
    let set_id = card.set_id().to_hex();
    let mut out: Vec<String> = Vec::new();
    for i in new_seeds {
        let Some(&l) = card.seat_letters.get(usize::from(i)) else {
            continue;
        };
        if words_printed.contains(&l) {
            continue;
        }
        for role in roles
            .iter()
            .filter(|x| x.role.is_heir_kind() && x.lists_letter(l))
        {
            let label = role.label(roles);
            let line = mr_codec::error::heir_plate_check_chain(&label, &net, &set_id, &chain);
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}
