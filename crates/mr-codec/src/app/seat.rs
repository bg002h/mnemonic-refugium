use crate::app::common::{Failure, Report, seat_check_usage};
use crate::app::keys::Keys;
use crate::app::request::{KeyRequest, SeatCheckRequest, SeedView};
use mr_codec::card::Card;
use mr_codec::plates::{self, KeyInput, SeatVerb, Slot};
use mr_codec::seating::{self, Confirmation, Filler, Seating, SeatingCard, SeatingInputs};
use mr_codec::seatkey::CutFp;
use mr_codec::seeds::{SeedLanguage, SeedOptions, SeedSet};
use mr_codec::{Error, Network};
use std::collections::{BTreeMap, BTreeSet};

impl SeatCheckRequest {
    /// Resolves the values against the run's cards, each its set id and
    /// seat count ([`mr_codec::seatcheck::resolve`]); a value naming no
    /// card is a warning. `leave_out`: the verb runs without a value
    /// (`export`, `member --for-spend`), which a former-form refusal says.
    pub fn resolve(
        &self,
        cards: &[(String, usize)],
        leave_out: bool,
        r: &mut Report,
    ) -> Result<Vec<mr_codec::seatcheck::CardChecks>, Failure> {
        self.resolve_as(cards, leave_out, false, r)
    }

    /// [`SeatCheckRequest::resolve`] on a chain run (spec §5d *`--seat-check`
    /// in a chain run*): a value without a set id names the positional card
    /// (card 0). `leave_out` as there (`member --for-spend` passes `true`).
    pub fn for_chain(
        &self,
        cards: &[(String, usize)],
        leave_out: bool,
        r: &mut Report,
    ) -> Result<Vec<mr_codec::seatcheck::CardChecks>, Failure> {
        self.resolve_as(cards, leave_out, true, r)
    }

    fn resolve_as(
        &self,
        cards: &[(String, usize)],
        leave_out: bool,
        positional: bool,
        r: &mut Report,
    ) -> Result<Vec<mr_codec::seatcheck::CardChecks>, Failure> {
        use mr_codec::seatcheck::Refusal;
        match mr_codec::seatcheck::resolve(&self.seat_check, cards, leave_out, positional) {
            Ok((v, warnings)) => {
                for w in warnings {
                    r.warn(w);
                }
                Ok(v)
            }
            Err(Refusal::Usage { p, reason }) => Err(seat_check_usage(p, reason)),
            Err(Refusal::Error(e)) => Err(e.into()),
        }
    }

    /// The values for the one card of a run of one card.
    pub fn for_card(
        &self,
        card: &Card,
        leave_out: bool,
        r: &mut Report,
    ) -> Result<mr_codec::seatcheck::CardChecks, Failure> {
        let mut v = self.resolve(
            &[(card.set_id().to_hex(), card.seat_letters.len())],
            leave_out,
            r,
        )?;
        Ok(v.pop().unwrap_or_default())
    }
}

/// What the card gives a seat-key line cut before its fingerprint, by seat
/// (journeys r7 R7-8, R7-9; re-check r1 I-1): on a card with no
/// Fingerprints TLV its seat-key lines carry none and its records take
/// `00000000` ([`CutFp::Printed`]); on any other, a seat's declared
/// fingerprint only where the Pubkeys TLV keys the seat ([`CutFp::Keyed`]:
/// the line's xpub is then checked against the card's), and nothing where
/// it does not, since a fingerprint ties no xpub (journeys r7 R7-1): none
/// is offered at an unkeyed seat.
pub fn card_fingerprints(card: &Card) -> Vec<Option<CutFp>> {
    let n = card.seat_letters.len();
    let tlv = &card.descriptor().tlv;
    match &tlv.fingerprints {
        None => vec![Some(CutFp::Printed(bitcoin::bip32::Fingerprint::from([0u8; 4]))); n],
        Some(fps) => (0..n)
            .map(|i| {
                let f = fps
                    .iter()
                    .find(|(s, _)| usize::from(*s) == i)
                    .map(|(_, f)| bitcoin::bip32::Fingerprint::from(*f))?;
                let key = tlv
                    .pubkeys
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .find(|(s, _)| usize::from(*s) == i)
                    .map(|(_, k)| *k)?;
                Some(CutFp::Keyed(f, key.key))
            })
            .collect(),
    }
}

/// `verify`'s line for each plate and record that filled or confirmed a seat
/// of `seats` (each seat's xpub): "plate k → seat @j, sc:…", with whether a
/// record has one (re-check r1 M-1: the lines are printed before a refusal
/// too, from the seats filled by then). `checks` are each seat's seat
/// checks; without them (a seat has no key in the run, journeys r7 R7-2)
/// the lines carry none.
pub fn plate_lines(
    keys: &Keys,
    seats: impl Iterator<Item = (u8, bitcoin::bip32::Xpub)> + Clone,
    checks: Option<&[String]>,
) -> (Vec<String>, bool) {
    let mut out = Vec::new();
    let mut record_line = false;
    for k in &keys.inputs {
        let hit = seats
            .clone()
            .find(|(_, x)| x.public_key == k.xpub.public_key && x.chain_code == k.xpub.chain_code);
        if let Some((i, _)) = hit {
            record_line |= !k.is_plate();
            match checks
                .and_then(|c| c.get(usize::from(i)))
                .filter(|c| !c.is_empty())
            {
                Some(c) => out.push(format!("{} → seat @{i}, {c}", k.label())),
                None => out.push(format!("{} → seat @{i}", k.label())),
            }
        }
    }
    (out, record_line)
}

/// Spec §7 `verify` (journeys r6 R6-1): printed once on stderr after a seat
/// check on a seed line, or on a record's line of a run given no seed.
pub const KEEP_APART: &str = "your seats' seat checks are printed for comparison where a kit asks for them; never keep them beside your seed: with the seed they test the passphrase";

impl KeyRequest {
    /// Reads the keys; their warnings go to `r`.
    pub fn read(&self, r: &mut Report) -> Result<Keys, Failure> {
        crate::app::keys::read("--keys", &self.keys, self.keys_file.as_deref(), r)
    }

    /// [`KeyRequest::read`] on a run that has read `card`: a seat-key line
    /// given without its fingerprint takes the card's for its seat
    /// (`00000000` on a card with none; journeys r7 R7-8).
    pub fn read_for(&self, card: &Card, r: &mut Report) -> Result<Keys, Failure> {
        let fps = card_fingerprints(card);
        crate::app::keys::read_with(
            "--keys",
            &self.keys,
            self.keys_file.as_deref(),
            false,
            Some(&fps),
            r,
        )
    }

    /// [`KeyRequest::read`] on a `--no-fingerprints` run of `create` (`typed`)
    /// or `upgrade`: a seat-key line given without its fingerprint, as such
    /// a card's lines are printed, takes 00000000 (journeys r7 R7-8).
    pub fn read_no_fingerprints(&self, typed: bool, r: &mut Report) -> Result<Keys, Failure> {
        let zeros = vec![Some(CutFp::Printed(bitcoin::bip32::Fingerprint::from([0u8; 4]))); 256];
        crate::app::keys::read_with(
            "--keys",
            &self.keys,
            self.keys_file.as_deref(),
            typed,
            Some(&zeros),
            r,
        )
    }

    /// [`KeyRequest::read`] on a `create` run: a seat-key line given as a key
    /// names its typed number (spec §7, journeys r6 R6-6).
    pub fn read_typed(&self, r: &mut Report) -> Result<Keys, Failure> {
        crate::app::keys::read_as("--keys", &self.keys, self.keys_file.as_deref(), true, r)
    }
}

impl SeedView<'_> {
    /// The seeds as inputs, from 1: each command-line value split at its
    /// commas, trimmed; with the positions after which the command line
    /// itself began a new word, not a comma (errata E53 M-k;
    /// [`SeedOptions::argv_breaks`]).
    fn inputs(&self) -> (Vec<&str>, std::collections::BTreeSet<usize>) {
        let mut inputs: Vec<&str> = Vec::new();
        let mut breaks = std::collections::BTreeSet::new();
        for (k, value) in self.seeds.iter().enumerate() {
            if k > 0 {
                breaks.insert(inputs.len());
            }
            inputs.extend(value.split(',').map(str::trim));
        }
        (inputs, breaks)
    }

    /// How many seeds were given (the inputs after the commas).
    pub fn count(&self) -> usize {
        self.inputs().0.len()
    }

    /// Reads the seeds, if any were given; their prints go to stderr.
    pub fn read(&self, r: &mut Report) -> Result<Option<SeedSet>, Failure> {
        self.read_mapped(r, Failure::from)
    }

    /// `SeedArgs::read`, with the library's refusals mapped by `map` (a
    /// verb's own text for one of them).
    pub fn read_mapped(
        &self,
        r: &mut Report,
        map: impl Fn(Error) -> Failure,
    ) -> Result<Option<SeedSet>, Failure> {
        self.read_with(r, SeedOptions::default(), map)
    }

    /// [`SeedView::read_mapped`] with a writer's options (`create`,
    /// `upgrade`): `base` carries the mode, the passphrases and
    /// `--accept-12-word`; the language flags are this struct's.
    pub fn read_with(
        &self,
        r: &mut Report,
        base: SeedOptions,
        map: impl Fn(Error) -> Failure,
    ) -> Result<Option<SeedSet>, Failure> {
        if self.seeds.is_empty() {
            if let Some((n, _)) = self.seed_language.first() {
                return Err(Failure::usage(format!(
                    "--seed-language {n}=…: no --seeds given"
                )));
            }
            if let Some(n) = self.accept_seed_language.first() {
                return Err(Failure::usage(format!(
                    "--accept-seed-language {n}: no --seeds given"
                )));
            }
            return Ok(None);
        }
        let (inputs, argv_breaks) = self.inputs();
        // A placeholder of `mr`'s printed text pasted unchanged is named
        // (journeys r7 R7-11). A placeholder holding a `_` is none of a seed's
        // words; a bare listed word (`ADDRESS`) is a placeholder only as the
        // one value of the flag, since a seed's words in capitals, unquoted,
        // arrive as one value each and may include one (re-check r2 M-3).
        let lone = inputs.len() == 1;
        if let Some((k, v)) = inputs.iter().enumerate().find(|(_, v)| {
            mr_codec::guard::printed_placeholder(v) && (lone || v.trim().contains('_'))
        }) {
            return Err(Failure::invalid(format!(
                "`--seeds` value {}: {}",
                k + 1,
                mr_codec::guard::placeholder_text(
                    v,
                    "your seed's words or its ms1 plate, one seed per line,"
                )
            )));
        }
        let opts = SeedOptions {
            seed_language: self.seed_language.iter().copied().collect(),
            accept_seed_language: self.accept_seed_language.iter().copied().collect(),
            argv_breaks,
            ..base
        };
        let mut set = mr_codec::seeds::read_seeds(&inputs, &opts).map_err(map)?;
        // The prints may carry the expanded words (spec §5c): they move, never
        // copied, into the report's zeroizing buffer, which prints them to
        // stderr and scrubs them on drop.
        r.take_seed_prints(std::mem::take(&mut set.prints));
        // Item 12 (spec section 18), at item 2's step 8: the warning on a
        // passphrase no plate can hold, once per seed, in seed order.
        for w in mr_codec::seeds::passphrase_warnings(&opts, &set) {
            r.warn_each(w);
        }
        // T22, seed form (spec §5c *Root mode*, the passphrase warning):
        // `create` and `upgrade` given a seed's own non-empty passphrase
        // print it, one per such seed, before going on.
        if opts.mode == mr_codec::seeds::SeedMode::Writer {
            for s in set.seeds.iter().filter(|s| s.has_passphrase()) {
                r.notes.push(mr_codec::error::t22_seed_form(s.position()));
            }
        }
        Ok(Some(set))
    }
}

/// What a verb asks of seating.
pub struct SeatRun<'a> {
    /// The card.
    pub card: &'a Card,
    /// Every card of the run, `cards[0]` the positional one (`card`); a run
    /// of one card passes `std::slice::from_ref(card)`.
    pub cards: &'a [Card],
    /// The network.
    pub network: Network,
    /// The keys.
    pub keys: &'a Keys,
    /// The seeds.
    pub seeds: Option<&'a SeedSet>,
    /// The verb.
    pub verb: SeatVerb,
    /// `--accept-tie-mismatch`.
    pub accept_tie_mismatch: bool,
    /// Every key and seed given, those for another card too: what the
    /// verdict on the key plates reads.
    pub given: crate::app::ties::Given<'a>,
    /// `--accept-unconfirmed-seeds`.
    pub accept_unconfirmed: bool,
    /// The card's `--seat-check` values (`SeatCheckArgs::for_card`).
    pub seat_checks: Option<&'a mr_codec::seatcheck::CardChecks>,
    /// The seats the values naming another card given tie for the run
    /// ([`other_cards_checks`]), applied after the card's own values
    /// ([`apply_ties`]); none on a run of one card, and in `verify`, which
    /// applies them itself.
    pub ties: &'a [Tie],
}

/// A seat of the positional card that a `--seat-check` value naming another
/// card tied in that card's own seating (spec §13 item (1) (i)): the seat's
/// number, its letter and origin path on the card the value names, and the
/// key that card's seat has in the run. It ties the positional card's seat
/// of the same number, letter and origin path that the run fills with the
/// same key ([`apply_ties`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tie {
    /// The seat number.
    pub seat: u8,
    /// The seat's letter on the card the value names.
    pub letter: u8,
    /// The seat's origin path on that card.
    pub path: bitcoin::bip32::DerivationPath,
    /// The key the run gives the seat there.
    pub xpub: bitcoin::bip32::Xpub,
}

/// Applies `ties` to the positional card's `seating` (`sc`, spec §13 item
/// (1) (i)): an untied seat that has a tie's letter and origin path, and
/// that the run fills with the tie's key, is tied for the run, as a value
/// of the positional card ties it (reported "tied by `--seat-check`"; no
/// untied refusal, no "only filled" closing line). A seat of another
/// number, letter or path, or filled with another key, stays as it was.
pub fn apply_ties(seating: &mut Seating, sc: &SeatingCard, ties: &[Tie]) -> Result<(), Failure> {
    if ties.is_empty() {
        return Ok(());
    }
    let paths = sc.paths()?;
    for t in ties {
        let i = usize::from(t.seat);
        let fits = sc.letters.get(i) == Some(&t.letter)
            && paths.get(i) == Some(&t.path)
            && seating
                .seats
                .get(i)
                .and_then(Option::as_ref)
                .is_some_and(|f| same_xpub(&f.xpub, &t.xpub));
        if fits && seating.untied.remove(&t.seat) {
            seating.tied.insert(t.seat);
        }
    }
    Ok(())
}

/// The given inputs of a `verify` run that were compared with something, by
/// position.
#[derive(Debug, Default, Clone)]
pub struct Counted {
    /// The keys.
    pub keys: BTreeSet<usize>,
    /// The seeds.
    pub seeds: BTreeSet<usize>,
    /// The `--seat-check` values.
    pub values: BTreeSet<usize>,
}

impl Counted {
    /// The given keys and seeds that fill, or agree with what fills, a seat
    /// some shape of the card uses.
    pub fn at_used_seats(
        sc: &SeatingCard,
        seating: &Seating,
        keys: &[KeyInput],
    ) -> Result<Counted, Failure> {
        let used = |i: usize| !sc.chain.unused.contains(&(i as u8));
        let paths = sc.paths()?;
        let fills = |k: &KeyInput| {
            seating.seats.iter().enumerate().any(|(i, f)| {
                used(i)
                    && paths.get(i) == Some(&k.path)
                    && f.as_ref().is_some_and(|f| same_xpub(&k.xpub, &f.xpub))
            })
        };
        Ok(Counted {
            keys: keys
                .iter()
                .filter(|k| fills(k))
                .map(|k| k.position)
                .collect(),
            seeds: seating
                .seed_seats
                .iter()
                .filter(|x| used(x.seat.into()))
                .map(|x| x.seed)
                .collect(),
            values: BTreeSet::new(),
        })
    }

    /// Whether any was.
    pub fn any(&self) -> bool {
        !(self.keys.is_empty() && self.seeds.is_empty() && self.values.is_empty())
    }

    /// Adds `other`'s.
    pub fn extend(&mut self, other: Counted) {
        self.keys.extend(other.keys);
        self.seeds.extend(other.seeds);
        self.values.extend(other.values);
    }
}

/// What [`other_cards_checks`] compared.
#[derive(Debug, Default)]
pub struct ComparedChecks {
    /// The cards some value was compared with, by run order.
    pub cards: BTreeSet<usize>,
    /// The values, and the keys and seeds at those cards' seats: a seat
    /// check covers the key of every seat the card's shapes use, so a value
    /// that matches compares each of them.
    pub counted: Counted,
    /// The seats, each with its card's place in the run, that carry no xpub
    /// and whose given key or seed such a value covers.
    pub seats: BTreeSet<(usize, u8)>,
}

/// `--seat-check` in a chain run (spec §5d *`--seat-check` in a chain run*,
/// X4): for each card after the positional one whose values `all` (one
/// [`mr_codec::seatcheck::CardChecks`] per card, in run order) are not
/// empty, seats that card as a one-card run would (`Export`, so a missing
/// seat is not refused, with the run's keys whose path is one of its seat
/// paths and the run's seeds of a letter its seats use, none of them
/// printed) and checks its values at its seats: an `Err` refuses the run
/// with its text, a refusal of the values names the value by its position,
/// and each warning is printed. A value checked at another card neither
/// confirms a seat of the positional card nor ties one, except as spec §13
/// item (1) says: each seat such a value tied there is returned as a [`Tie`]
/// for the positional card's seating ([`apply_ties`]). `member` and
/// `address` call this before they seat the positional card, so a value that
/// differs is refused by its half before the positional card's untied
/// refusal. A record is taken as `verb` takes it: a key in `verify`, a
/// confirmer in `member` and `address`. Returned with the ties: what was
/// compared, not only warned about.
pub fn other_cards_checks(
    cards: &[Card],
    all: &[mr_codec::seatcheck::CardChecks],
    network: Network,
    verb: SeatVerb,
    keys_given: &[KeyInput],
    seeds_given: Option<&[mr_codec::seeds::Seed]>,
    r: &mut Report,
) -> Result<(Vec<Tie>, ComparedChecks), Failure> {
    let mut ties = Vec::new();
    let mut compared = ComparedChecks::default();
    for (c, checks_c) in all.iter().enumerate().skip(1) {
        if checks_c.is_empty() {
            continue;
        }
        let sc = crate::app::common::chain_seating_card(cards, c, network);
        let paths = sc.paths()?;
        let keys_c: Vec<KeyInput> = keys_given
            .iter()
            .filter(|k| paths.contains(&k.path))
            .cloned()
            .collect();
        let seeds_c = seeds_given.map(|v| SeedSet {
            seeds: v
                .iter()
                .filter(|x| cards[c].seat_letters.contains(&x.letter()))
                .cloned()
                .collect(),
            ..SeedSet::default()
        });
        let mut inputs = SeatingInputs::new(SeatVerb::Export);
        inputs.record_verb = Some(verb);
        inputs.keys = &keys_c;
        inputs.seeds = seeds_c.as_ref();
        let mut seating =
            seating::seat_reporting(&sc, &inputs).map_err(|f| Failure::from(f.error))?;
        let warnings = seating
            .apply_seat_checks(checks_c, false)
            .map_err(Failure::no)?;
        let values = seating.compared_checks(checks_c);
        if !values.is_empty() {
            compared.cards.insert(c);
            compared
                .counted
                .extend(Counted::at_used_seats(&sc, &seating, &keys_c)?);
            compared.counted.values.extend(values);
            let filled = (0u8..).zip(&seating.seats).filter(|(i, f)| {
                f.is_some() && sc.keyed_xpub(*i).is_none() && !sc.chain.unused.contains(i)
            });
            compared.seats.extend(filled.map(|(i, _)| (c, i)));
        }
        for w in warnings {
            r.warn(w);
        }
        // The seats a value tied at this card (an extra plate's label gives
        // the value of the card that minted it).
        for &i in &seating.tied {
            let (Some(Some(f)), Some(path), Some(&letter)) = (
                seating.seats.get(usize::from(i)),
                paths.get(usize::from(i)),
                cards[c].seat_letters.get(usize::from(i)),
            ) else {
                continue;
            };
            ties.push(Tie {
                seat: i,
                letter,
                path: path.clone(),
                xpub: f.xpub,
            });
        }
    }
    Ok((ties, compared))
}

/// Compares `keys` and `seeds`, inputs of a chain run that only card `c`
/// uses at seats it keys, with that card's xpubs, as `verify` of that card
/// alone does (spec §5d *Seating in a chain run*): its refusals, each text
/// led by "card \<n\>: " (`c` + 1, as a card that does not decode is named).
/// A seat of the card given no key or seed is no finding: the run need not
/// hold that card's whole kit. The lines of what is set aside there are
/// printed, led the same way. Returns the positions of the seeds that are
/// the card's at some seat ([`is_at_a_seat`]): a seed set aside there is
/// compared with nothing.
pub fn compare_as_alone(
    cards: &[Card],
    c: usize,
    network: Network,
    keys: &Keys,
    mut seeds: Option<SeedSet>,
    r: &mut Report,
) -> Result<BTreeSet<usize>, Failure> {
    let named = |t: String| format!("card {}: {t}", c + 1);
    let refuse = |mut f: Failure| {
        f.message = named(f.message);
        f
    };
    language_fold(&mut seeds, &[&cards[c]], network, keys, SeatVerb::Verify, r).map_err(refuse)?;
    let sc = crate::app::common::chain_seating_card(cards, c, network);
    let slots = slots(&sc)?;
    let run = SeatRun {
        card: &cards[c],
        cards,
        network,
        keys,
        seeds: seeds.as_ref(),
        verb: SeatVerb::Verify,
        accept_tie_mismatch: false,
        given: crate::app::ties::Given {
            keys: &keys.inputs,
            seeds: None,
            verb: SeatVerb::Verify,
        },
        accept_unconfirmed: false,
        seat_checks: None,
        ties: &[],
    };
    if let Some(f) = plate_without_fingerprint(&sc, &slots, &run) {
        return Err(refuse(f));
    }
    let mut inputs = SeatingInputs::new(SeatVerb::Verify);
    inputs.seeds = seeds.as_ref();
    inputs.keys = &keys.inputs;
    inputs.bindings = Some(&keys.bindings);
    let (warnings, set_aside, refusal) = match seating::seat_reporting(&sc, &inputs) {
        Ok(x) => {
            check_bindings(&sc, &x, &keys.bindings, &keys.inputs, &slots).map_err(refuse)?;
            (x.warnings, x.set_aside, None)
        }
        // Seating refuses a missing seat last, after every comparison but
        // the bindings'.
        Err(f) if matches!(f.error, Error::SeatMissing { .. }) => {
            check_keyed_bindings(&sc, &keys.bindings, &keys.inputs, slots.len()).map_err(refuse)?;
            (f.warnings, f.set_aside, None)
        }
        Err(f) => (f.warnings, f.set_aside, Some(verify_text(f.error))),
    };
    for w in warnings {
        r.warn(named(w));
    }
    for l in set_aside {
        r.line(named(l));
    }
    if let Some(f) = refusal {
        return Err(refuse(f));
    }
    let mut met = BTreeSet::new();
    for s in seeds.iter().flat_map(|s| &s.seeds) {
        if is_at_a_seat(&sc, network, s)? {
            met.insert(s.position());
        }
    }
    Ok(met)
}

/// Whether `seed`, or the hot child it is the parent of, derives the xpub
/// the card carries for a seat or, where it carries none, has the master
/// fingerprint the card declares there.
fn is_at_a_seat(
    sc: &SeatingCard,
    network: Network,
    seed: &mr_codec::seeds::Seed,
) -> Result<bool, Failure> {
    is_at_one_of(sc, network, seed, &slots(sc)?)
}

/// [`is_at_a_seat`], of `among` the card's slots.
pub fn is_at_one_of(
    sc: &SeatingCard,
    network: Network,
    seed: &mr_codec::seeds::Seed,
    among: &[Slot],
) -> Result<bool, Failure> {
    let child = match sc.hot {
        Some(h) if h.parent == seed.letter() => Some(seed.bip85_child(h.length, h.index)?),
        _ => None,
    };
    for sl in among {
        for s in std::iter::once(seed).chain(&child) {
            let is_its = match sc.keyed_xpub(sl.seat) {
                Some(x) => same_xpub(&x, &s.xpub_at(&sl.path, network)?),
                None => sl
                    .fingerprint
                    .is_some_and(|f| f.to_bytes() != [0u8; 4] && f == s.master_fingerprint()),
            };
            if is_its {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether the card's Pubkeys TLV keys every seat (spec thread's answer to
/// errata E48 (b)): `member`, `address` and `export` then need neither
/// `--keys` nor `--seeds`.
pub fn fully_keyed(card: &Card, network: Network) -> bool {
    let sc = crate::app::common::seating_card(card, network);
    (0..card.descriptor().n).all(|i| sc.keyed_xpub(i).is_some())
}

/// Whether neither `--keys`, `--keys-file` nor `--seeds` is given.
pub fn no_keys(keys: &KeyRequest, seeds: &SeedView<'_>) -> bool {
    keys.keys.is_empty() && keys.keys_file.is_none() && seeds.seeds.is_empty()
}

/// The card's slots: each seat's origin path and declared fingerprint.
pub fn slots(sc: &SeatingCard) -> Result<Vec<Slot>, Failure> {
    Ok(sc
        .paths()?
        .into_iter()
        .enumerate()
        .map(|(i, path)| Slot {
            seat: i as u8,
            path,
            fingerprint: sc.fingerprint(i as u8),
        })
        .collect())
}

/// Spec §1a's recovery search for `0x00` plates read in the wrong list
/// (L3159-3168; errata E53 R3-7, journey J7 I-1), run before seating over
/// every given card: the seat fingerprints known are each card's declared
/// ones and the origin fingerprint of each given plate or record at a
/// seat's path. A `0x00` plate given without `--seed-language` whose
/// English reading has none of them, while its reading in another list
/// has one, is refused in `verify`, `member` and `address` with the hint
/// (it would otherwise be refused as a wrong seed or passphrase). In
/// `export` and `member --for-spend` the hint is a warning, with spec §1a's
/// consent warning, and the seed is read in that list for the run (seated,
/// scanned), unless two lists match or the reading is another given seed;
/// the lists so read are returned (`--seed-language` for the reruns the
/// run prints). Only the list's name is printed, never a word.
pub fn language_fold(
    seeds: &mut Option<SeedSet>,
    cards: &[&Card],
    network: Network,
    keys: &Keys,
    verb: SeatVerb,
    r: &mut Report,
) -> Result<Vec<(usize, SeedLanguage)>, Failure> {
    let Some(set) = seeds.as_mut() else {
        return Ok(Vec::new());
    };
    let mut fps = Vec::new();
    for card in cards {
        let sc = crate::app::common::seating_card(card, network);
        for (i, p) in sc.paths()?.iter().enumerate() {
            let i = i as u8;
            fps.extend(sc.fingerprint(i).map(|f| (i, f)));
            fps.extend(
                keys.inputs
                    .iter()
                    .filter(|k| &k.path == p)
                    .filter_map(|k| k.fingerprint.map(|f| (i, f))),
            );
        }
    }
    let matches = mr_codec::seeds::language_matches(set, &fps);
    let Some(first) = matches.first() else {
        return Ok(Vec::new());
    };
    if !verb.is_recovery() {
        // Every list that matches is named, not the first alone (errata
        // E53 batch N1, review m6).
        return Err(Error::SeedLanguageHint {
            seed: first.seed,
            seat: first.seat,
            language: first.language.display().to_owned(),
            token: first.language.token().to_owned(),
            also: matches.iter().skip(1).map(|m| m.hint()).collect(),
        }
        .into());
    }
    let mut read = Vec::new();
    for m in &matches {
        let langs: Vec<SeedLanguage> = matches
            .iter()
            .filter(|x| x.seed == m.seed)
            .map(|x| x.language)
            .fold(Vec::new(), |mut v, l| {
                if !v.contains(&l) {
                    v.push(l);
                }
                v
            });
        if read.iter().any(|(n, _)| *n == m.seed) {
            r.warn(m.hint());
            continue;
        }
        let Some(k) = set
            .seeds
            .iter()
            .position(|s| s.positions().contains(&m.seed))
        else {
            continue;
        };
        let other = set.seeds[k].in_language(m.language)?;
        let given = set.seeds.iter().any(|s| s.same_seed(&other));
        if langs.len() > 1 || given {
            r.warn(m.hint());
            continue;
        }
        r.warn(format!(
            "{}; this run reads seed {} as {} (its seat is filled and scanned so)",
            m.hint(),
            m.seed,
            m.language.display()
        ));
        r.warn(mr_codec::seeds::consent_warning(m.seed, m.language));
        set.seeds[k] = other;
        read.push((m.seed, m.language));
    }
    Ok(read)
}

/// Spec §7 `verify`'s text for precedence (e): "card letter `<M>` for seat
/// `<i>` is wrong: seed `<n>`, letter `<I>`, has its fingerprint;
/// re-engrave the card before any deposit".
fn verify_text(e: Error) -> Failure {
    match e {
        Error::FingerprintOverLetter {
            seat,
            card_letter,
            seed,
            seed_letter,
        } => Failure::no(format!(
            "card letter {card_letter} for seat {seat} is wrong: seed {seed}, letter {seed_letter}, has its fingerprint; re-engrave the card before any deposit"
        )),
        e => e.into(),
    }
}

/// Whether a plate without an origin fingerprint is surplus: every seat at
/// its path declares a fingerprint (at least one does) that another key given
/// carries, so the plate asks no seat for itself and is not to be re-minted
/// (errata E54 "Minors review fold r1" N2).
fn surplus_without_fingerprint(
    slots: &[mr_codec::plates::Slot],
    keys: &[KeyInput],
    plate: &KeyInput,
) -> bool {
    let at: Vec<_> = slots.iter().filter(|sl| sl.path == plate.path).collect();
    !at.is_empty()
        && at.iter().all(|sl| {
            sl.fingerprint.is_some()
                && keys.iter().any(|o| {
                    !std::ptr::eq(o, plate)
                        && o.path == plate.path
                        && o.fingerprint == sl.fingerprint
                })
        })
}

/// The seat check of `x` placed at seat `seat` before seating (spec §4's
/// fingerprint-less plate text in `verify --keys`; spec fold "Seat advice
/// simplified", review r275 I-2), from the inputs of the seating rule's own
/// ([`seating`]'s): each other seat's key is the card's xpub, else the one
/// given key at that seat's path where no other seat shares it, else the
/// key a given seed of the seat's fingerprint (or, without one, its letter)
/// derives there; `Err` lists the seats the run holds no key for.
fn plate_seat_check(
    sc: &SeatingCard,
    slots: &[Slot],
    s: &SeatRun,
    seat: u8,
    x: &bitcoin::bip32::Xpub,
) -> Result<String, Vec<u8>> {
    let zero = bitcoin::bip32::Fingerprint::from([0u8; 4]);
    let mut keys: Vec<Option<bitcoin::bip32::Xpub>> = Vec::with_capacity(slots.len());
    for sl in slots {
        if sl.seat == seat {
            keys.push(Some(*x));
            continue;
        }
        let key = sc.keyed_xpub(sl.seat).or_else(|| {
            // A given key at the seat's path carrying the fingerprint the
            // seat declares (not `00000000`), as the rule's step (1) seats it.
            let mut by_fp = s.keys.inputs.iter().filter(|k| {
                k.path == sl.path
                    && k.fingerprint.is_some()
                    && k.fingerprint == sl.fingerprint
                    && sl.fingerprint.is_some_and(|f| f.to_bytes() != [0u8; 4])
            });
            match (by_fp.next(), by_fp.next()) {
                (Some(k), None) => Some(k.xpub),
                _ => None,
            }
        });
        let key = key.or_else(|| {
            let shared = slots.iter().filter(|o| o.path == sl.path).count() > 1;
            let at: Vec<&KeyInput> = s.keys.inputs.iter().filter(|k| k.path == sl.path).collect();
            match (shared, at.as_slice()) {
                (false, [one]) => Some(one.xpub),
                _ => None,
            }
        });
        let key = key.or_else(|| {
            s.seeds?.seeds.iter().find_map(|seed| {
                let mine = match sl.fingerprint {
                    Some(f) if f != zero => seed.master_fingerprint() == f,
                    _ => sc.letters.get(usize::from(sl.seat)) == Some(&seed.letter()),
                };
                if mine {
                    seed.xpub_at(&sl.path, s.network).ok()
                } else {
                    None
                }
            })
        });
        keys.push(key);
    }
    let missing: Vec<u8> = slots
        .iter()
        .zip(&keys)
        .filter(|(_, k)| k.is_none())
        .map(|(sl, _)| sl.seat)
        .collect();
    if !missing.is_empty() {
        return Err(missing);
    }
    let all: Vec<bitcoin::bip32::Xpub> = keys.into_iter().flatten().collect();
    Ok(mr_codec::render::seat_check_xpubs(&sc.set_id, seat, &all))
}

/// `verify`'s refusal of a plate without an origin fingerprint on a card
/// that declares fingerprints (spec §4), if `s` holds one.
fn plate_without_fingerprint(sc: &SeatingCard, slots: &[Slot], s: &SeatRun) -> Option<Failure> {
    if !sc.has_fingerprints() {
        return None;
    }
    let k = s.keys.inputs.iter().find(|k| {
        k.is_plate()
            && k.fingerprint.is_none()
            && !surplus_without_fingerprint(slots, &s.keys.inputs, k)
    })?;
    // Never the card's fingerprint copied onto it: that would launder
    // another wallet's key (spec §4, journeys r7 R7-1); the plate's seat
    // check at each seat at its path that declares a fingerprint no given
    // key carries, as data, then the seat-key pointer (spec fold "Seat
    // advice simplified", review r275 I-2).
    let real = |f: &bitcoin::bip32::Fingerprint| f.to_bytes() != [0u8; 4];
    let open: Vec<u8> = slots
        .iter()
        .filter(|sl| {
            sl.path == k.path
                && sl.fingerprint.as_ref().is_some_and(real)
                && !s
                    .keys
                    .inputs
                    .iter()
                    .any(|o| o.path == k.path && o.fingerprint == sl.fingerprint)
        })
        .map(|sl| sl.seat)
        .collect();
    let check = |seat: u8, x: &bitcoin::bip32::Xpub| plate_seat_check(sc, slots, s, seat, x);
    let values = if open.is_empty() {
        String::new()
    } else {
        format!("; {}", plates::compare_texts(&check, &open, &k.xpub))
    };
    Some(Failure::no(format!(
        "{} carries no origin fingerprint, and this card declares fingerprints: md cannot seat it, and it may be another wallet's plate{values}; {}",
        k.label(),
        mr_codec::error::SEAT_KEY_POINTER
    )))
}

/// Runs seating (spec §5c) with the CLI's own checks around it:
/// - the wrong-network note (spec §7), printed whatever seating decides;
/// - `verify`: a plate without an origin fingerprint on a card that
///   declares fingerprints fails (spec §4);
/// - the `@i=` bindings, checked against the seating in the stored
///   numbering: a binding the seating does not agree with fails (spec §4:
///   `member` and `address` "accept `@i=` only to confirm it"; `verify`
///   reads them the same way).
pub fn run(s: &SeatRun, r: &mut Report) -> Result<(SeatingCard, Seating), Failure> {
    let (sc, seating, wrong) = run_judged(s, r)?;
    match wrong {
        Some(f) => Err(f),
        None => Ok((sc, seating)),
    }
}

/// [`run`], and why it is refused when the keys make a wallet that no key
/// plate names: `verify` compares the `--against` md1 and the seat checks
/// first, whose refusals name the seat.
pub fn run_judged(
    s: &SeatRun,
    r: &mut Report,
) -> Result<(SeatingCard, Seating, Option<Failure>), Failure> {
    let sc = crate::app::common::chain_seating_card(s.cards, 0, s.network);
    let slots = slots(&sc)?;
    let stray: Vec<&KeyInput> = s
        .keys
        .inputs
        .iter()
        .filter(|k| !slots.iter().any(|sl| sl.path == k.path))
        .collect();
    // Keys at a seat's path are on the run's network: a note on the others
    // then keeps `--network` as it is (errata E56 R6-3).
    let seated = s.keys.inputs.len() - stray.len();
    let note = plates::network_note(
        &slots,
        &stray,
        seated,
        s.network,
        crate::app::common::network_given(),
        crate::app::common::rerun_form(),
    );
    // Every verb whose run prints the rerun line (`verify`, `member`, `member
    // --for-spend` and `address`, which all print it here) prints it once
    // for every plate: its seats' notes, refusal and warnings on the same
    // stream (stderr) drop their rerun tail (spec §7 `--network`, spec PR 63
    // (9)(a); spec PR 67 (4), ST-B2: one rule for every verb that prints the
    // run's line).
    let drop_tail = note.as_deref().is_some_and(plates::is_rerun_note);
    let tail = |t: String| {
        if drop_tail {
            plates::without_rerun(&t)
        } else {
            t
        }
    };
    if let Some(note) = note {
        r.warn(note);
    }
    if s.verb == SeatVerb::Verify {
        if let Some(f) = plate_without_fingerprint(&sc, &slots, s) {
            return Err(f);
        }
    }
    // A binding to a seat the card does not have comes first, before any
    // seat is found missing (errata E53 nit; journey J4 N7).
    if let Some(&seat) = s
        .keys
        .bindings
        .keys()
        .find(|&&seat| usize::from(seat) >= slots.len())
    {
        return Err(Failure::invalid(format!(
            "`@{seat}=` is refused: this card has {} seats",
            slots.len()
        )));
    }
    // A key bound `@i=` at another seat's path is named before any seat is
    // found missing, in every verb (journeys r7 R7-13: `verify`, `member`
    // and `address` said "no seed and no plate given" for seat i).
    off_path_bindings(&s.keys.bindings, &s.keys.inputs, &slots)?;
    let mut inputs = SeatingInputs::new(s.verb);
    inputs.seeds = s.seeds;
    inputs.keys = &s.keys.inputs;
    inputs.accept_unconfirmed = s.accept_unconfirmed;
    inputs.seat_checks = s.seat_checks;
    inputs.bindings = Some(&s.keys.bindings);
    let mut seating = match seating::seat_reporting(&sc, &inputs) {
        Ok(x) => x,
        Err(f) => {
            // The seating's warnings come before its refusal, which they
            // may explain ("… or its passphrase is wrong"; errata E50).
            for w in f.warnings {
                r.warn(tail(w));
            }
            // `verify` names a wrong key bound at a keyed seat before a seat
            // given nothing, as it does with every seat filled.
            if s.verb == SeatVerb::Verify && matches!(f.error, Error::SeatMissing { .. }) {
                check_keyed_bindings(&sc, &s.keys.bindings, &s.keys.inputs, slots.len())?;
            }
            // The plates and records set aside before the refusal explain
            // it as they do a success (errata E53 batch N1, M-b).
            for l in f.set_aside {
                r.line(l);
            }
            // `verify` lists the plates and records that filled a seat before
            // the refusal too (re-check r1 M-1).
            if s.verb == SeatVerb::Verify {
                let checks =
                    mr_codec::render::seat_checks_used(&sc.set_id, &f.seats, &sc.chain.unused);
                let (lines, _) = plate_lines(
                    s.keys,
                    f.seats
                        .iter()
                        .enumerate()
                        .filter_map(|(i, x)| x.map(|x| (i as u8, x))),
                    checks.as_deref(),
                );
                r.lines(lines);
                if checks.is_none() {
                    let keyless: Vec<u8> = (0..f.seats.len() as u8)
                        .filter(|i| f.seats[usize::from(*i)].is_none())
                        .collect();
                    if keyless.len() < f.seats.len() {
                        r.note(mr_codec::render::no_seat_check_line(&keyless));
                    }
                }
            }
            // A seat left empty while a plate given sits at its path under
            // the other coin type: the refusal names the network and its
            // flag (errata E51 item 10; journeys J3 F7, J7 F11).
            if let Error::SeatMissing {
                seat,
                letter,
                also,
                also_notes,
                lead,
                notes,
                ..
            } = &f.error
            {
                let other = stray.iter().find(|k| {
                    plates::other_coin_path(&k.path)
                        .is_some_and(|q| slots.iter().any(|sl| sl.seat == *seat && sl.path == q))
                });
                if let Some(k) = other {
                    // With other keys at the run's network a rerun would break
                    // them: the odd key is re-exported instead (errata E56
                    // R6-3).
                    let remedy = if seated > 0 {
                        let want = slots
                            .iter()
                            .find(|sl| sl.seat == *seat)
                            .map(|sl| plates::show_path(&sl.path))
                            .unwrap_or_default();
                        let odd = stray
                            .iter()
                            .filter(|k| {
                                plates::other_coin_path(&k.path)
                                    .is_some_and(|q| slots.iter().any(|sl| sl.path == q))
                            })
                            .count();
                        format!(
                            "{}, and export this seat's key again at {want}{}",
                            plates::coin_odd_remedy(s.network),
                            if plates::names_both_remedies(
                                crate::app::common::network_given(),
                                odd,
                                seated,
                            ) {
                                plates::coin_rerun_alternative(
                                    s.network,
                                    crate::app::common::rerun_form(),
                                )
                            } else {
                                String::new()
                            }
                        )
                    } else {
                        plates::coin_remedy(
                            plates::coin_of(&k.path),
                            crate::app::common::rerun_form(),
                        )
                        .to_owned()
                    };
                    // The round lead, the seat's own notes and the other
                    // missing seats stay (review JF6 s55 r1 D M-2, C N-1; r2-B
                    // M-2).
                    // The seat's note on this very key says the head's
                    // sentence again: it is left out (re-check of the r2
                    // fold, M-1). With notes, the head reads "of this set",
                    // as the library's text does (N-2).
                    let head = format!(
                        "{} at {} is this seat's path",
                        k.label(),
                        plates::show_path(&k.path)
                    );
                    let others: Vec<&String> =
                        notes.iter().filter(|n| !n.starts_with(&head)).collect();
                    let own = if others.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " ({})",
                            others
                                .iter()
                                .map(|n| n.as_str())
                                .collect::<Vec<_>>()
                                .join("; ")
                        )
                    };
                    let given = if others.is_empty() {
                        "no seed and no plate given"
                    } else {
                        "no seed and no plate of this set given"
                    };
                    return Err(Failure::invalid(tail(format!(
                        "{lead}seat @{seat}, letter {letter}: {given}; {head} {remedy}{own}{}",
                        mr_codec::error::missing_too_text(also, also_notes)
                    ))));
                }
            }
            return Err(if s.verb == SeatVerb::Verify {
                verify_text(f.error)
            } else {
                f.error.into()
            });
        }
    };
    // A seating that succeeds keeps its notes for the verb's own refusals
    // (`member --for-spend`'s missing seat, `Seating::filled_descriptor`):
    // they drop the rerun tail too (spec PR 67 (4)).
    if drop_tail {
        for t in seating
            .warnings
            .iter_mut()
            .chain(seating.earlier_notes.iter_mut())
            .chain(seating.candidate_notes.iter_mut())
            .chain(seating.set_aside.iter_mut())
        {
            *t = plates::without_rerun(t);
        }
    }
    if s.verb == SeatVerb::ForSpend {
        // The bindings' rules are the library's (FOLLOWUPS
        // `mr-m12-forspend-bindings-library`), shared with `export`.
        for w in seating.apply_bindings(&sc, &s.keys.bindings, &s.keys.inputs)? {
            r.warn(w);
        }
        let undecided: Vec<u8> = (0..seating.seats.len() as u8)
            .filter(|i| {
                seating.seats[usize::from(*i)].is_none()
                    && (seating.candidates.contains_key(i)
                        || seating.undecided.iter().any(|g| g.seats.contains(i)))
            })
            .collect();
        if !undecided.is_empty() {
            return Err(Failure::invalid(format!(
                "{} undecided: the plates at their origin path carry no fingerprint to tell them apart, and `member --for-spend` does not trust canonical order; it needs an explicit `@i=` binding for each (§4)",
                seats_are(&undecided)
            )));
        }
        if let Some(p) = seating::one_key_at_two_seats(&sc, &seating.seats) {
            return Err(Failure::invalid(seating::one_key_text(p)));
        }
    }
    for w in &seating.warnings {
        r.warn(w.clone());
    }
    if s.verb != SeatVerb::ForSpend {
        check_bindings(&sc, &seating, &s.keys.bindings, &s.keys.inputs, &slots)?;
    }
    // Spec §5c, §7 (journeys r6 R6-1): the `--seat-check` values, then
    // `member`'s and `address`'s refusal of an untied seat.
    if let Some(checks) = s.seat_checks {
        let leave_out = matches!(s.verb, SeatVerb::ForSpend | SeatVerb::Export);
        for w in seating
            .apply_seat_checks(checks, leave_out)
            .map_err(Failure::no)?
        {
            r.warn(w);
        }
    }
    // The verdict on the key plates is on the wallet that all keys make, so
    // it comes once every seat is seated. A value that differs is refused
    // before it: that text names the seat, and says that a wrong seed or
    // passphrase does it.
    if let Some(f) = judge_plates(&sc, &mut seating, s, r)? {
        return Ok((sc, seating, Some(f)));
    }
    apply_ties(&mut seating, &sc, s.ties)?;
    if matches!(s.verb, SeatVerb::Member | SeatVerb::Address)
        && (!seating.untied.is_empty() || seating.deferred_unconfirmed.is_some())
    {
        return Err(untied_refusal(s.card, s.network, &seating));
    }
    Ok((sc, seating, None))
}

/// The verdict on the run's key plates ([`mr_codec::ties`]), over every shape
/// of every card given: its notes and warnings are printed, its lines are
/// the seat report's last ([`Seating::tie_lines`]), and a refusal of a card
/// that is not the first is led by its place, "card \<n\>: ". A wallet that
/// no plate names is given back, for a caller that has a refusal to say
/// before it.
fn judge_plates(
    sc: &SeatingCard,
    seating: &mut Seating,
    s: &SeatRun,
    r: &mut Report,
) -> Result<Option<Failure>, Failure> {
    let first = crate::app::ties::held(sc, &seating.seats)?;
    let Some(judged) = crate::app::ties::judged(s.cards, 0, s.network, &first, s.given)? else {
        return Ok(None);
    };
    let said = judged.report(s.verb, &|_| true, s.accept_tie_mismatch, false);
    for n in said.notes {
        r.note(n);
    }
    if let Some(e) = said.refusal {
        let (card, given_back) = match &e {
            Error::TieMismatch { card, .. } => (*card, true),
            Error::AddendumParentWanted { card } => (*card, false),
            _ => (0, false),
        };
        let mut f = Failure::from(e);
        if card > 0 {
            f.message = format!("card {}: {}", card + 1, f.message);
        }
        return if given_back { Ok(Some(f)) } else { Err(f) };
    }
    for w in said.warnings {
        r.warn(w);
    }
    seating.tie_lines = said.lines;
    Ok(None)
}

/// `member`'s and `address`'s refusal of an untied seat (spec §5c,
/// journeys r6 R6-1): one line per such seat, never with the plate's value
/// in the flag's form, then the seat check of each seat a given seed
/// fills, and, after such a line, [`KEEP_APART`] on stderr.
///
/// Its text says "this plate's seat check": in `member` and `address` a
/// `Filler::Key` is always a plate, since records there only confirm a
/// seed's seat and never fill one (spec §5c). A verb whose records fill
/// seats must not reuse it as it stands.
fn untied_refusal(card: &Card, network: Network, seating: &Seating) -> Failure {
    let id = card.set_id().to_hex();
    let on = network.off_main_flag();
    let checks = seating.seat_checks();
    let mut lines: Vec<String> = seating
        .untied
        .iter()
        .map(|&i| {
            let x = checks
                .as_ref()
                .and_then(|c| c.get(usize::from(i)))
                .cloned()
                .unwrap_or_default();
            format!(
                "seat @{i}: filled by {}, but nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes give for set {id}, seat @{i} (for an extra plate, the value on its label); if seat @{i} is your own seed's, give the seed with `--seeds`, which ties it; otherwise, if the kit notes give no seat check for seat @{i} nor for any other seat of set {id}, they predate seat checks: re-print them from the kit's re-mint note (`create` or `upgrade` again, which gives the same card); if they give none for this seat only, compare this plate's seat check, {x}, with the seat holder's, and give the holder's (for a sealed or executor-mode heir's seat, which prints none: give the record form of the xpub on the heir's seat-key line, brought from the heir's kit, as HEIR_RECORD, with KIT_SEEDS and KIT_PLATES this kit's seeds and plates, to `mr verify MR1_CARD{on} --seeds - --keys KIT_PLATES \"HEIR_RECORD\"` (at its seeds prompt, KIT_SEEDS) and read the seat check it prints, or re-mint the kit notes; a line with no fingerprint, on a card made with `--no-fingerprints`, gives the record `[00000000/PATH]XPUB`, 00000000 standing for the missing fingerprint)",
                seating.untied_filler(i),
            )
        })
        .collect();
    // A run with an unconfirmed seed-filled seat too refuses once: the
    // untied lines first, then the unconfirmed seeds' text, which names the
    // kit notes' `--seat-check` values (spec §5c, journeys r7 J1 N-4,
    // journeys r8 R8-5); `--accept-unconfirmed-seeds` lifts only that half.
    if let Some(seats) = &seating.deferred_unconfirmed {
        lines.push(
            mr_codec::Error::SeatsUnconfirmed {
                seats: seats.clone(),
            }
            .to_string(),
        );
    }
    let seeds = seating.seed_fill_lines();
    let any = !seeds.is_empty();
    lines.extend(seeds);
    if any {
        lines.push("Copying these values back into this command confirms nothing. Compare them with the independent checks in your kit.".to_owned());
        lines.push(KEEP_APART.to_owned());
    }
    Failure::invalid(lines.join("\n"))
}

/// Each `@i=` binding must name the key the seating put at seat i (or one
/// that confirms it). At a seat the card's Pubkeys TLV keys, a bound key
/// at the seat's path that is the card's xpub there (the same public key
/// and chain code) confirms it, whatever filled the seat's full xpub, and
/// any other key is refused with spec §7's mismatch text (L6237-6241:
/// "a binding only confirms it"; errata E53 R3-4, journey J5 I-1): the
/// `--keys` line `create` and `upgrade` print for `mr verify` passes it.
/// A key bound to a seat at another path: the path is the reason, as
/// `export` and `member --for-spend` say it (errata E51 "fix-list Minors and
/// Nits"; journey J4 F10). Every such binding is named, each with the seat
/// its key belongs to (errata E53 batch N1, M-g; journey J1 N6).
fn off_path_bindings(
    bindings: &BTreeMap<u8, usize>,
    keys: &[KeyInput],
    slots: &[Slot],
) -> Result<(), Failure> {
    let seat_paths: Vec<_> = slots.iter().map(|sl| sl.path.clone()).collect();
    let off: Vec<(u8, String)> = bindings
        .iter()
        .filter_map(|(&seat, &pos)| {
            let slot = slots.iter().find(|sl| sl.seat == seat)?;
            let key = keys.iter().find(|k| k.position == pos)?;
            (key.path != slot.path).then(|| {
                (
                    seat,
                    plates::path_reason(key, seat, &slot.path, &seat_paths),
                )
            })
        })
        .collect();
    if !off.is_empty() {
        return Err(plates::binding_path_error(&off, off[0].0).into());
    }
    Ok(())
}

/// Whether the card keys `seat`; a key bound there that is not the card's
/// xpub is refused.
fn keyed_binding(sc: &SeatingCard, seat: u8, key: &KeyInput, n: usize) -> Result<bool, Error> {
    let Some(tlv) = sc.keyed_xpub(seat) else {
        return Ok(false);
    };
    if same_xpub(&key.xpub, &tlv) {
        return Ok(true);
    }
    let input = key.label();
    // Exactly another keyed seat's key: that seat is named (errata E54
    // R4-11).
    let other = (0..n as u8)
        .find(|&j| j != seat && sc.keyed_xpub(j).is_some_and(|x| same_xpub(&x, &key.xpub)));
    Err(match other {
        Some(right) => Error::KeyedSeatOtherSeat { seat, input, right },
        None => Error::KeyedSeatMismatch { seat, input },
    })
}

/// [`check_bindings`] at the keyed seats alone, for a seating refused for a
/// missing seat: on an origin path several seats share, seating leaves a
/// bound key that is no seat's to this check.
fn check_keyed_bindings(
    sc: &SeatingCard,
    bindings: &BTreeMap<u8, usize>,
    keys: &[KeyInput],
    n: usize,
) -> Result<(), Failure> {
    for (&seat, &pos) in bindings {
        if let Some(key) = keys.iter().find(|k| k.position == pos) {
            keyed_binding(sc, seat, key, n)?;
        }
    }
    Ok(())
}

fn check_bindings(
    sc: &SeatingCard,
    seating: &Seating,
    bindings: &BTreeMap<u8, usize>,
    keys: &[KeyInput],
    slots: &[Slot],
) -> Result<(), Failure> {
    off_path_bindings(bindings, keys, slots)?;
    for (&seat, &pos) in bindings {
        let key = keys
            .iter()
            .find(|k| k.position == pos)
            .expect("a bound key is never removed (X5.1)");
        let label = key.label();
        let Some(slot) = seating.seats.get(usize::from(seat)) else {
            return Err(Error::BindingRefused {
                seat,
                reason: format!("this card has {} seats", seating.seats.len()),
            }
            .into());
        };
        if keyed_binding(sc, seat, key, slots.len())? {
            continue;
        }
        let agrees = slot.as_ref().is_some_and(|f| {
            f.filler == Filler::Key(pos)
                || f.confirmations.contains(&Confirmation::Plate(pos))
                || f.confirmations.contains(&Confirmation::Record(pos))
        });
        if !agrees {
            let rule = slot
                .as_ref()
                .map_or_else(|| "nothing".to_owned(), |f| filler_text(f.filler, keys));
            return Err(Error::BindingDiffers {
                seat,
                bound: label,
                rule,
            }
            .into());
        }
    }
    Ok(())
}

/// A filler as the texts name it: "plate 2", "record 1", "seed 3", "child
/// 24/0 of seed 1", "the card's xpub".
pub fn filler_text(f: Filler, keys: &[KeyInput]) -> String {
    match f {
        Filler::Key(k) => keys
            .iter()
            .find(|x| x.position == k)
            .map_or_else(|| format!("key {k}"), KeyInput::label),
        other => other.text(),
    }
}

/// The seats a seed (or a seed's child) filled that nothing confirms.
pub fn unconfirmed_seed_seats(seating: &Seating) -> Vec<u8> {
    seating
        .seats
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let f = f.as_ref()?;
            let by_seed = matches!(f.filler, Filler::Seed(_) | Filler::Child { .. });
            (by_seed && !f.confirmed() && !seating.unused.contains(&(i as u8))).then_some(i as u8)
        })
        .collect()
}

/// "seat @1 is" or "seats @1, @2 are" (errata E51 "fix-list Minors and
/// Nits").
pub fn seats_are(v: &[u8]) -> String {
    if v.len() == 1 {
        format!("seat {} is", seats_text(v))
    } else {
        format!("seats {} are", seats_text(v))
    }
}

/// `@0, @2`.
pub fn seats_text(v: &[u8]) -> String {
    v.iter()
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether two extended public keys are the same key.
pub fn same_xpub(a: &bitcoin::bip32::Xpub, b: &bitcoin::bip32::Xpub) -> bool {
    a.public_key == b.public_key && a.chain_code == b.chain_code
}

/// Name an unchecked key by position only. A path shared with any active
/// seat of the positional card stays under the normal seating diagnostics.
pub(super) fn warn_other_card_keys(
    cards: &[Card],
    network: Network,
    keys: &[KeyInput],
    compared: &ComparedChecks,
    verb: &str,
    r: &mut Report,
) {
    if cards.len() < 2 || keys.is_empty() {
        return;
    }
    let used_paths = |index| {
        let sc = crate::app::common::chain_seating_card(cards, index, network);
        let paths = sc.paths().ok()?;
        Some(
            paths
                .into_iter()
                .enumerate()
                .filter_map(|(i, path)| (!sc.chain.unused.contains(&(i as u8))).then_some(path))
                .collect::<BTreeSet<_>>(),
        )
    };
    let Some(first) = used_paths(0) else { return };
    let others: BTreeSet<_> = (1..cards.len()).filter_map(used_paths).flatten().collect();
    for k in keys {
        if !first.contains(&k.path)
            && others.contains(&k.path)
            && !compared.counted.keys.contains(&k.position)
        {
            r.warn(format!("{}: no seat used by this {verb} takes this key, so it was not checked. Run `mr verify` with the card that uses it and this key.", k.label()));
        }
    }
}
