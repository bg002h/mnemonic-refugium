//! `create`'s hot child (spec §5c "Hot seat and hot wallet", "Hot seed from
//! a BIP-85 child", §7 `create`): `--hot-child`, `--hot`, `--hot-on`,
//! `--retire-child`, `--first-hot-child` and `--compromised` read into the
//! library's history ([`mr_codec::history`]), the questions `create` asks
//! on stdin (the own-card question, a no-seat parent's passphrase, the hot
//! device's name), and the hot child's prints.
//!
//! **Secret**: the child's words and the parent's passphrase. The words go
//! to the report's seed-print channel only; a typed passphrase is compared
//! and dropped, never printed.

use std::collections::BTreeSet;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use mr_codec::Network;
use mr_codec::header::{AccountSeed, BundleEntry, ChildLength, Purpose, letter_char};
use mr_codec::history::{
    self, ChildRef, HistoryCard, HotChildPlan, HotKeys, HotRequest, RetiredBy, Standing, TakenBy,
};
use mr_codec::hot::HotHistory;
use mr_codec::hotrecord::{HotRecord, KnownSeat};
use mr_codec::kits::RoleDecl;
use mr_codec::plates::KeyInput;
use mr_codec::seeds::{Seed, SeedSet};
use zeroize::Zeroizing;

use super::sibling::{self, Given};
use super::{CreateRequest, Numbering};
use crate::app::common::Failure;
use crate::app::io::Io;

/// `--hot-child <letter>:<12|24>`.
pub fn parse_hot_child(text: &str) -> Result<(u8, ChildLength), Failure> {
    let bad = || Failure::invalid("`--hot-child`: expected LETTER:12 or LETTER:24, a letter A … P");
    let (l, len) = text.trim().split_once(':').ok_or_else(bad)?;
    let mut cs = l.trim().chars();
    let letter = match (cs.next(), cs.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {
            c.to_ascii_uppercase() as u8 - b'A'
        }
        _ => return Err(bad()),
    };
    let length = match len.trim() {
        "12" => ChildLength::Words12,
        "24" => ChildLength::Words24,
        _ => return Err(bad()),
    };
    Ok((letter, length))
}

/// A letter flag's value (`--first-hot-child <letter>`), the `k`-th.
fn parse_letter(flag: &str, k: usize, text: &str) -> Result<u8, Failure> {
    let mut cs = text.trim().chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {
            Ok(c.to_ascii_uppercase() as u8 - b'A')
        }
        _ => Err(Failure::invalid(format!(
            "{}: expected a letter A … P",
            crate::app::common::nth(flag, k)
        ))),
    }
}

/// The history inputs of a run (spec §5c): the given `mr1` cards (with
/// each seat's identified key, its `--sibling-keys` key identified with it
/// or its Pubkeys TLV key, review M13b r7 I-1, and the candidate keys of
/// the seats `--sibling-keys` filled undistinguished),
/// `--retire-child`,
/// `--first-hot-child`, `--compromised` and `--hot-on` (full ids or 32-bit
/// prefixes resolved against the given cards).
pub fn history(
    a: &CreateRequest,
    given: &[Given],
    chain_givens: &[&Given],
) -> Result<HotHistory, Failure> {
    let mut h = HotHistory::none();
    for g in given {
        if let Some(ls) = &g.letters {
            h.other_card_letters.extend(ls.iter().copied());
        }
        if let Some(c) = &g.card {
            let mut card = HistoryCard::from_card(c, &g.identified_keys).map_err(Failure::from)?;
            // The keys that filled a path's undistinguished seats (review
            // M13b r6 I-1).
            card.candidates = g.candidates();
            h.cards.push(card);
        }
    }
    for (k, t) in a.retire_child.iter().enumerate() {
        h.retire.push(ChildRef::parse(t.trim()).map_err(|e| {
            Failure::invalid(format!(
                "{}: {}",
                crate::app::common::nth("--retire-child", k + 1),
                crate::app::common::public_text(&e)
            ))
        })?);
    }
    let mut first = BTreeSet::new();
    for (k, t) in a.first_hot_child.iter().enumerate() {
        first.insert(parse_letter("--first-hot-child", k + 1, t)?);
    }
    if first.len() > 1 {
        return Err(Failure::invalid(
            "`--first-hot-child` names two letters: it attests one parent's history, the `--hot-child` parent's",
        ));
    }
    h.first_hot_child = first.into_iter().next();
    let over = || chain_givens.iter().copied().chain(given.iter());
    for (k, t) in a.accept_disproved_card.iter().enumerate() {
        let id = sibling::resolve_id("--accept-disproved-card", k + 1, t, over())?;
        if !h.accept_disproved.contains(&id) {
            h.accept_disproved.push(id);
        }
    }
    for (k, t) in a.compromised.iter().enumerate() {
        h.compromised
            .push(sibling::resolve_id("--compromised", k + 1, t, over())?);
    }
    for (k, t) in a.hot_on.iter().enumerate() {
        h.hot_on
            .push(sibling::resolve_id("--hot-on", k + 1, t, over())?);
    }
    // A successor run (spec §5d *History*): the `--supersedes` card satisfies
    // the mandatory history input for the parent its entry names, so it is a
    // history card with `owner_own` set (`own_card_questions` asks nothing
    // for it); each `--card` card a resolved `--compromised` value names is
    // a history input as a compromised card is. No other chain card is one,
    // and none adds to `other_card_letters`.
    if a.supersedes.is_some() {
        if let Some((first, rest)) = chain_givens.split_first() {
            if let Some(c) = &first.card {
                let mut card =
                    HistoryCard::from_card(c, &first.identified_keys).map_err(Failure::from)?;
                card.candidates = first.candidates();
                card.owner_own = true;
                h.cards.push(card);
            }
            for g in rest {
                let (Some(c), Some(id)) = (&g.card, &g.set_id) else {
                    continue;
                };
                if h.compromised.contains(id) {
                    let mut card =
                        HistoryCard::from_card(c, &g.identified_keys).map_err(Failure::from)?;
                    card.candidates = g.candidates();
                    h.cards.push(card);
                }
            }
        }
    }
    Ok(h)
}

/// The given md1 cards as the hot/cold guardrail's forward order reads
/// them (spec §5c "any card given with `--sibling` or `--bundle-card`";
/// review M13b r8 I-1): each seat cold, with its origin path, its
/// Fingerprints TLV fingerprint, its identified key and its candidate keys.
/// `given` is the run's cards after `upgrade` set aside its own md1, whose
/// hot seat holds the child by construction.
pub fn md1_history(given: &[Given]) -> Vec<HistoryCard> {
    given
        .iter()
        .filter(|g| g.md1.is_some())
        .map(|g| {
            let id = g.name.strip_prefix("md1 ").unwrap_or(&g.name);
            let mut card = HistoryCard::md1(
                id,
                g.paths.clone(),
                g.fps.clone(),
                g.identified_keys.clone(),
            );
            card.candidates = g.candidates();
            card
        })
        .collect()
}

/// The remedy the forward refusals of the hot/cold guardrail across the
/// given cards end with in `create`, where the search may take another
/// child.
const SEARCH_REMEDY: &str = "let the search take another child";

/// The same refusals' remedy in `upgrade` (review M13b r9 n-1): the child
/// is the one the md1's hot seat holds, so no search takes another.
const UPGRADE_REMEDY: &str = "`upgrade` keeps the md1's hot child, so this md1 cannot be upgraded with that card beside it: move that card's funds and give it up, or move this md1's funds with `create`, whose search takes another child";

/// The remedy the `--hot-on` floor refusals (a newer child, or the other
/// length at the same index) end with in `create`, where dropping
/// `--hot-on` lets the search take a new child.
const SEARCH_NEW_REMEDY: &str = "let the search take a new child";

/// The same refusals' remedy in `upgrade` (review M13b r10 n-1): the md1's
/// hot seat holds the `--hot-on` card's child, so no search takes a new
/// one.
const UPGRADE_HOT_ON_REMEDY: &str = "`upgrade` keeps the md1's hot child, so this md1 cannot be upgraded on that device: move its funds with `create`, whose search takes a new child";

/// A refusal of the hot child's plan ([`mr_codec::history::plan_hot_child`])
/// or of the hot/cold guardrail across the given cards
/// ([`mr_codec::history::cross_card_guard_given`]) as the verb says it:
/// in `upgrade`, the forward refusals of the hot child on a given card's
/// cold seat end with [`UPGRADE_REMEDY`] in place of [`SEARCH_REMEDY`]
/// (review M13b r9 n-1), and the `--hot-on` floor refusals with
/// [`UPGRADE_HOT_ON_REMEDY`] in place of [`SEARCH_NEW_REMEDY`] (review
/// M13b r10 n-1). The text is the library's public text
/// ([`crate::app::common::public_text`]): bounded public values only.
pub fn guard_failure(e: mr_codec::Error, upgrade: bool, first_hot_child: Option<u8>) -> Failure {
    use mr_codec::Error as E;
    let (search, remedy) = match e {
        E::HotChildOnSiblingSeat { .. }
        | E::HotChildOnSiblingSeats { .. }
        | E::HotChildOnMd1Seat { .. }
        | E::HotChildOnMd1Seats { .. } => (SEARCH_REMEDY, UPGRADE_REMEDY),
        E::HotOnNewerChild { .. } | E::HotOnSharesIndex { .. } => {
            (SEARCH_NEW_REMEDY, UPGRADE_HOT_ON_REMEDY)
        }
        _ => return Failure::from(e),
    };
    // The class is the error's (errata E105), whatever the remedy text.
    let class = e.exit_class();
    if !upgrade {
        // `--first-hot-child L` attests that seed L never issued a hot
        // child, so the search's remedy `--retire-child L/…` is refused
        // beside it (E51 owner choice 3 keeps that check after the
        // questions): the remedy says to pass it in place of the
        // attestation (errata E52 R2-13).
        let text = crate::app::common::public_text(&e);
        if let Some(l) = first_hot_child.map(letter_char) {
            if text.ends_with('`') && text.contains(&format!(": pass `--retire-child {l}/")) {
                return Failure::with_code(
                    class,
                    format!("{text} in place of `--first-hot-child {l}`"),
                );
            }
        }
        return Failure::from(e);
    }
    let text = crate::app::common::public_text(&e);
    // The `create` remedy may name the flag after it (errata E51
    // "fix-list Minors and Nits"): `upgrade` replaces it whole.
    match text.find(search).map(|i| &text[..i]) {
        Some(head) => Failure::with_code(class, format!("{head}{remedy}")),
        None => Failure::with_code(class, text),
    }
}

/// The flag rules of a run without `--hot-child` (spec §5c): the library's
/// (`--retire-child`, `--compromised`), and `--first-hot-child`, which
/// attests a hot child's parent (errata E47).
pub fn no_hot_child(h: &HotHistory) -> Result<(), Failure> {
    history::check_history_flags(None, h)?;
    if let Some(l) = h.first_hot_child {
        let l = letter_char(l);
        return Err(Failure::usage(format!(
            "`--first-hot-child {l}` needs `--hot-child {l}:WORDS` (WORDS: 12 or 24): it attests the history of the hot child's parent"
        )));
    }
    Ok(())
}

/// The letter of each cold seat as far as the run's inputs give it before
/// the letter check (a given seed deriving its key, `--word1`, `--seat-map`),
/// for the search's taken letters. The letter check proper runs after the
/// hot seat is filled.
pub struct ColdLetters<'a> {
    /// The keys by stored seat (`None`: the hot seat).
    pub keys: &'a [Option<KeyInput>],
    /// `--seeds`.
    pub seeds: Option<&'a SeedSet>,
    /// `--seat-map`.
    pub map: Option<&'a [u8]>,
    /// `--word1`, by stored seat.
    pub word1: &'a std::collections::BTreeMap<u8, String>,
    /// The numbering.
    pub nb: &'a Numbering,
    /// The network.
    pub network: Network,
}

impl ColdLetters<'_> {
    /// Each cold seat's letter, when known: (stored seat, letter).
    pub fn letters(&self) -> Vec<(u8, u8)> {
        let mut out = Vec::new();
        for (i, k) in self.keys.iter().enumerate() {
            let Some(k) = k else { continue };
            let i8 = i as u8;
            let by_seed = self.seeds.and_then(|set| {
                set.seeds.iter().find(|s| {
                    s.xpub_at(&k.path, self.network).is_ok_and(|x| {
                        x.public_key == k.xpub.public_key && x.chain_code == k.xpub.chain_code
                    })
                })
            });
            let l = by_seed.map(Seed::letter).or_else(|| {
                self.word1.get(&i8).and_then(|w| {
                    mr_codec::seeds::word1_letter(self.nb.stored_to_typed[&i8], w).ok()
                })
            });
            if let Some(l) = l.or_else(|| self.map.and_then(|m| m.get(i).copied())) {
                out.push((i8, l));
            }
        }
        out
    }
}

/// The run's hot child, planned.
pub struct HotRun {
    /// The hot seat (stored), `None` for a cheap-wallet-only child.
    pub seat: Option<u8>,
    /// The plan (child, floors, prints).
    pub plan: HotChildPlan,
    /// The hot child's public record, in a run from it (spec §5c, §9 Q43).
    pub record: Option<HotRecord>,
    /// Whether the record's hot child was given as its letter `<C>` rather
    /// than its word 1 (spec W1T §T19.1, ST-MR-03).
    pub child_from_letter: bool,
    /// The parent's master fingerprint with its passphrase, for a parent
    /// that fills no seat and has one (spec §5c: into the creator's kit
    /// notes).
    pub parent_fingerprint: Option<Fingerprint>,
    /// The hot device's name.
    pub device: String,
    /// The prints before the child's words.
    pub prints: Vec<String>,
    /// Whether the parent was given with a passphrase (the line beside the
    /// child's words, errata E53 R3-5), or, from a record,
    /// `--hot-parent-passphrase`.
    pub parent_passphrase: bool,
    /// The warnings: `--first-hot-child` beside a given card naming a child
    /// of the parent's letter that the parent disproves, which
    /// `--accept-disproved-card` names (errata E113; without it the run is
    /// refused), and, from a record, a seat of the parent's letter
    /// whose fingerprint is not known (spec PR 47).
    pub warnings: Vec<String>,
}

/// A run's public-record inputs (spec §5c, §9 Q43), as the parser read
/// them (syntax checked).
pub struct RecordIn<'a> {
    /// `--hot-record` values (each with its word 1).
    pub values: &'a [String],
    /// `--hot-key` values.
    pub keys: &'a [String],
    /// `--hot-parent-passphrase yes|no`.
    pub parent_passphrase: bool,
    /// `--hot-parent-fp`.
    pub parent_fp: Option<Fingerprint>,
}

/// The pre-pass over this card's seats but the hot seat (spec §5c *The
/// parent's fingerprint*, spec PR 47): their seat-map refusals, then each
/// such seat's letter and known fingerprint. Given the hot seat's key from
/// the record.
pub type Prepass<'a> = dyn Fn(Option<&KeyInput>) -> Result<Vec<KnownSeat>, Failure> + 'a;

/// What [`plan`] takes.
pub struct HotInput<'a> {
    /// The parent letter and child length.
    pub request: (u8, ChildLength),
    /// The hot seat (stored).
    pub seat: Option<u8>,
    /// The hot seat's origin path (the convention's, or the md1's).
    pub hot_path: Option<DerivationPath>,
    /// `upgrade`: the md1's xpub at the hot seat, when it keys it.
    pub md1_hot_key: Option<bitcoin::bip32::Xpub>,
    /// The seeds.
    pub seeds: Option<&'a SeedSet>,
    /// The cold seats' keys (`None`: the hot seat).
    pub keys: &'a [Option<KeyInput>],
    /// The cold seats' letters (stored seat, letter).
    pub cold_letters: Vec<(u8, u8)>,
    /// The bundle list so far.
    pub bundle: &'a [BundleEntry],
    /// A successor's new hot child only (J1 plan step H, H5b): each letter a
    /// card given to the run names, with the first such card's digest; empty
    /// on every other run.
    pub chain_taken: Vec<(u8, mr_codec::identity::CardDigest)>,
    /// The roles.
    pub roles: &'a [RoleDecl],
    /// The network.
    pub network: Network,
    /// Whether the verb is `upgrade` (its remedies, [`guard_failure`]).
    pub upgrade: bool,
    /// The given cards.
    pub given: &'a [Given],
    /// The public record, in a run from it.
    pub record: Option<RecordIn<'a>>,
    /// The record run's pre-pass ([`Prepass`]).
    pub prepass: Option<&'a Prepass<'a>>,
    /// On a card with two or more shapes, the walk of the shape that holds
    /// the hot seat and the seat's own `@j` there (spec §3 *Shapes*: "The
    /// hot seat is in exactly one shape"), for the hot-seat test; `None`:
    /// the template's walk at the hot seat.
    pub seat_walk: Option<(mr_codec::walk::Walk, u8)>,
}

/// The parent's checks every run makes (spec §5c): the parent letter names
/// one seed on the card, the role rules, then the hot-seat test.
fn parent_checks(inp: &HotInput, l: u8, t: &mr_codec::template::Template) -> Result<(), Failure> {
    // The parent letter names one seed on the card (spec §5c r23 M5, r24
    // M1): two seats of letter L with different fingerprints (records,
    // plates or the md1's TLV), or a role listing `L#…`, refuse `--hot-child
    // L` whether or not both seeds are given.
    let mut seats = vec![mr_codec::hot::SeatKey::default(); inp.keys.len()];
    for (i, k) in inp.keys.iter().enumerate() {
        if let Some(k) = k {
            seats[i].fingerprint = k.fingerprint;
        }
    }
    for (i, letter) in &inp.cold_letters {
        seats[usize::from(*i)].letter = Some(*letter);
    }
    let role_lists_fp = inp.roles.iter().any(|r| {
        r.listed.iter().any(|x| {
            matches!(x, mr_codec::kits::Listed::Seed(s) if s.letter == l && s.fingerprint.is_some())
        })
    });
    mr_codec::hot::hot_parent_letter_check(l, &seats, role_lists_fp)?;
    mr_codec::kits::check_hot_parent_roles(inp.roles, l, inp.seat.is_some())?;
    // The hot-seat test (spec §5c), after the parent checks.
    if let Some(seat) = inp.seat {
        match &inp.seat_walk {
            None => mr_codec::hot::hot_seat_test(&mr_codec::walk::unit_walk(&t.descriptor)?, seat)?,
            // The test on the shape's walk, its refusal naming the card seat.
            Some((walk, local)) => {
                mr_codec::hot::hot_seat_test(walk, *local).map_err(|e| match e {
                    mr_codec::Error::HotSeatTest { rule, .. } => {
                        mr_codec::Error::HotSeatTest { seat, rule }
                    }
                    e => e,
                })?
            }
        }
    }
    Ok(())
}

/// The letters not free on the new card: the cold seats and the lettered
/// entries (spec §5c).
fn taken_letters(inp: &HotInput) -> Vec<(u8, TakenBy)> {
    let mut taken: Vec<(u8, TakenBy)> = inp
        .cold_letters
        .iter()
        .map(|(i, l)| (*l, TakenBy::Seat(*i)))
        .collect();
    for e in inp.bundle {
        if let BundleEntry::Account {
            seed:
                AccountSeed::Letter {
                    letter,
                    child: None,
                },
            ..
        } = e
        {
            taken.push((*letter, TakenBy::Entry(*e)));
        }
    }
    for (l, d) in &inp.chain_taken {
        if !taken.iter().any(|(x, _)| x == l) {
            taken.push((*l, TakenBy::Card(*d)));
        }
    }
    taken
}

/// Spec §5c: the parent (given, one seed of its letter, a cold seed), its
/// role rules, a no-seat parent's passphrase asked a second time, then
/// the hot-seat test (the caller's, before this), the own-card question for
/// each unconfirmed card naming the parent, and the history plan. A run
/// from the hot child's public record takes [`plan_from_record`]'s route.
pub fn plan(
    inp: &HotInput,
    hist: &mut HotHistory,
    t: &mr_codec::template::Template,
    io: &mut dyn Io,
) -> Result<HotRun, Failure> {
    if let Some(rec) = &inp.record {
        return plan_from_record(inp, rec, hist, t, io);
    }
    let (l, length) = inp.request;
    let empty = SeedSet::default();
    let set = inp.seeds.unwrap_or(&empty);
    let parent = mr_codec::hot::hot_child_parent(set, l, length)?.clone();
    parent_checks(inp, l, t)?;
    // A parent that fills no seat is confirmed by nothing on the card.
    let fills_seat = inp.keys.iter().flatten().any(|k| {
        parent
            .xpub_at(&k.path, inp.network)
            .is_ok_and(|x| x.public_key == k.xpub.public_key && x.chain_code == k.xpub.chain_code)
    });
    let mut parent_fingerprint = None;
    if !fills_seat && parent.has_passphrase() {
        let pc = letter_char(l);
        let typed = io.ask_secret(&format!(
            "seed {pc}, the hot child's parent, fills no seat, so nothing on the card checks its passphrase: type it again:"
        ))?
        .ok_or_else(|| {
            Failure::invalid(format!(
                "seed {pc} fills no seat and has a passphrase: `create` asks for it a second time on stdin, and none was given"
            ))
        })?;
        if !parent.passphrase_gives(&typed) {
            return Err(Failure::no(format!(
                "seed {pc}'s passphrase, typed a second time, differs from the one given: nothing on the card would catch it, and the hot child depends on it; give the passphrase again"
            )));
        }
        parent_fingerprint = Some(parent.master_fingerprint());
    }
    let prints = own_card_questions(&parent, hist, io)?;
    let req = HotRequest {
        parent: &parent,
        length,
        taken: taken_letters(inp),
        hot_seat: inp.seat.is_some(),
    };
    let plan = history::plan_hot_child(&req, hist)
        .map_err(|e| guard_failure(e, inp.upgrade, hist.first_hot_child))?;
    let mut out = plan.prints.clone();
    out.extend(prints);
    // `--first-hot-child L` beside a given card whose child entry names a
    // child of L this seed does not derive: the plan refused it unless
    // `--accept-disproved-card` names the card (errata E113, owner ruling
    // 2026-11-25); an accepted card is said on stderr.
    let n = parent.position();
    if plan.first_hot_child {
        if let Some(c) = plan.floors.cards.iter().find(|c| {
            c.standing == Standing::Disproved && !hist.accept_disproved.contains(&c.set_id)
        }) {
            return Err(Failure::from(
                mr_codec::Error::FirstHotChildBesideDisprovedCard {
                    letter: letter_char(l),
                    id: c.set_id.clone(),
                    entry: c.child.text(),
                    seed: n,
                    passphrase: parent.has_passphrase(),
                },
            ));
        }
    }
    accepted_disproved(&plan, hist, l)?;
    let warnings: Vec<String> = if plan.first_hot_child {
        plan.floors
            .cards
            .iter()
            .filter(|c| c.standing == Standing::Disproved)
            .map(|c| {
                format!(
                    "`--first-hot-child {}` with `--accept-disproved-card {}`: set {}'s child entry {} is not seed {n}'s child: if that card is yours, seed {n} is not its parent or {} (a BIP-85 child depends on its parent's passphrase), and this run makes a child of another seed than that card's, as accepted",
                    letter_char(l),
                    c.set_id,
                    c.set_id,
                    c.child.text(),
                    if parent.has_passphrase() {
                        "the passphrase given for it is wrong"
                    } else {
                        "its passphrase is missing"
                    }
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    finish(
        inp,
        plan,
        None,
        false,
        out,
        warnings,
        parent_fingerprint,
        parent.has_passphrase(),
        io,
    )
}

/// Each `--accept-disproved-card` value names a given card that this
/// run's parent `l` disproves (errata E113); a public record disproves
/// none (§9 Q43), so there every value is refused.
fn accepted_disproved(plan: &HotChildPlan, hist: &HotHistory, l: u8) -> Result<(), Failure> {
    let disproved = |id: &String| {
        plan.floors
            .cards
            .iter()
            .any(|c| c.set_id == *id && c.standing == Standing::Disproved)
    };
    if let Some(id) = hist.accept_disproved.iter().find(|id| !disproved(id)) {
        return Err(Failure::from(
            mr_codec::Error::AcceptDisprovedCardNotDisproved {
                id: id.clone(),
                letter: letter_char(l),
            },
        ));
    }
    Ok(())
}

/// The own-card question of a run with seed L (spec §5c "Parent
/// confirmation for (i)"): for each unconfirmed card naming the parent,
/// not given with `--compromised`, asked on stdin; a yes makes it the
/// owner's own, a no is printed. Returns the prints.
pub fn own_card_questions(
    parent: &Seed,
    hist: &mut HotHistory,
    io: &mut dyn Io,
) -> Result<Vec<String>, Failure> {
    let l = parent.letter();
    let mut prints = Vec::new();
    for k in 0..hist.cards.len() {
        let card = &hist.cards[k];
        let Some(entry) = card.child.filter(|c| c.parent == l) else {
            continue;
        };
        // A successor's `--supersedes` card is its own card (plan H3).
        if card.owner_own || hist.compromised.iter().any(|id| *id == card.set_id) {
            continue;
        }
        if history::confirm(parent, card)? != Standing::Unconfirmed {
            continue;
        }
        let c = entry.child_ref();
        let id = card.set_id.clone();
        let pc = letter_char(l);
        let answer = io.ask(&format!(
            "is set {id} your own card, with child {} of this seed {pc}? Answer yes only if this card's hot child was derived from the seed {pc} you gave here, with this passphrase; yes makes it count as seed {pc}'s history [yes/no]:",
            c.child_text()
        ))?;
        let yes = answer
            .as_deref()
            .is_some_and(|x| x.trim().eq_ignore_ascii_case("yes"));
        if yes {
            hist.cards[k].owner_own = true;
        } else {
            // Keys that filled the hot seat's path undistinguished confirm
            // nothing until bound (review M13b r6 I-1).
            // Spec §5c *Hot/cold guardrail* (spec fold "Seat advice
            // simplified", review r274 I-4): a binding typed by guess could
            // confirm another card's cold seat.
            let remedy = if card.hot_seat_undecided() {
                format!(
                    "its `--sibling-keys` fill its hot seat's origin path without telling which seat each is: {}",
                    mr_codec::error::SEAT_KEY_POINTER
                )
            } else {
                "pass its `--sibling-keys` to confirm".to_owned()
            };
            prints.push(format!(
                "set {id}'s hot parent {pc} is unconfirmed as this seed: its index {} is used as a floor; {remedy}. This card does not count as seed {pc}'s history: give your own newest card or `--retire-child`, or `--first-hot-child` only if seed {pc} truly never issued a hot child",
                c.index
            ));
        }
    }
    Ok(prints)
}

/// The end of every plan (spec §5c): the `--hot-on` floor lines, the
/// retired line and the hot device's name.
#[allow(clippy::too_many_arguments)]
fn finish(
    inp: &HotInput,
    plan: HotChildPlan,
    record: Option<HotRecord>,
    child_from_letter: bool,
    mut out: Vec<String>,
    warnings: Vec<String>,
    parent_fingerprint: Option<Fingerprint>,
    parent_passphrase: bool,
    io: &mut dyn Io,
) -> Result<HotRun, Failure> {
    let l = plan.child.parent;
    let pc = letter_char(l);
    let ct = plan.child.child_text();
    for id in &plan.hot_on {
        out.push(format!(
            "set {id}'s child {ct} is used as the floor: if you hold a newer card with a child of seed {pc}, give it too; if your kit notes name a newer child of seed {pc} whose card you lack, pass `--retire-child` for it; otherwise this set's index is stale"
        ));
    }
    out.push(retired_line(l, &plan));
    // With `--hot-on` the child is already on a device: no name is asked
    // (spec §5c "One device, one child", spec PR 63 (10)(b)).
    if !plan.hot_on.is_empty() {
        return Ok(HotRun {
            seat: inp.seat,
            plan,
            record,
            child_from_letter,
            parent_fingerprint,
            device: String::new(),
            prints: out,
            parent_passphrase,
            warnings,
        });
    }
    // The device's name (spec §5c "One device, one child").
    let device = io.ask(&format!(
        "name of the device that will hold child {ct} of seed {pc} (a free label such as \"Alice's phone\", never on the card):"
    ))?
    .map(|d| d.trim().to_owned())
    .filter(|d| !d.is_empty())
    .ok_or_else(|| {
        Failure::invalid(format!(
            "`create` asks for the name of the device that will hold child {ct} of seed {pc} (a free label such as \"Alice's phone\") on stdin, and none was given"
        ))
    })?;
    // The name is printed on stdout: one that is key-shaped, or over 5
    // words or 40 characters, or with a word over 12 characters, is
    // refused, unechoed (review M13a r4 r4-m-1, r7 r7-m-1, r8 r8-m-1). It
    // arrives on stdin as the last question, so it is
    // checked as soon as it is read (r7-m-2).
    if let Some(why) = crate::app::common::label_secret(&device) {
        return Err(Failure::invalid(format!(
            "the device's name {why}; a name is a free label, printed with the child: give another"
        )));
    }
    Ok(HotRun {
        seat: inp.seat,
        plan,
        record,
        child_from_letter,
        parent_fingerprint,
        device,
        prints: out,
        parent_passphrase,
        warnings,
    })
}

/// The given cards' seats but their hot seats (spec §5c check (f), *The
/// parent's fingerprint*): each seat's letter (an `mr1` card's) and its
/// known master fingerprint (the card's Fingerprints TLV, else the
/// `--sibling-keys` record identified with it; `00000000` is none).
fn given_seats(given: &[Given], hist: &HotHistory) -> Vec<KnownSeat> {
    let mut out = Vec::new();
    for g in given {
        let hot = g.set_id.as_ref().and_then(|id| {
            hist.cards
                .iter()
                .find(|c| c.set_id == *id)
                .and_then(HistoryCard::hot_seat)
        });
        for j in 0..g.paths.len() {
            if Some(j as u8) == hot {
                continue;
            }
            out.push(KnownSeat {
                card: Some(g.name.clone()),
                seat: j as u8,
                typed: None,
                letter: g.letters.as_ref().and_then(|ls| ls.get(j).copied()),
                fingerprint: sibling::real(g.fps[j])
                    .or_else(|| g.key_fps.get(j).copied().flatten()),
                md1: None,
            });
        }
    }
    out
}

/// Spec §5c *Minting from the hot child's public record* (§9 Q43): seed L
/// is not given; the record takes its place, checked online in the
/// spec's order: the run giving both refused (the passphrase refusal is
/// retired, spec PR 51), the parent's checks, then (b) the hot child's value, (c) the tried
/// children, (d) the paths, (e) one fingerprint and the parent's
/// fingerprint, (f) not another seed's keys, (g) the fingerprint
/// cross-check, (h) the letter and (i) the floor (or the `--hot-on`
/// rules, in the plan); the own-card question in its record text; the
/// plan, with no search.
fn plan_from_record(
    inp: &HotInput,
    rin: &RecordIn,
    hist: &mut HotHistory,
    t: &mr_codec::template::Template,
    io: &mut dyn Io,
) -> Result<HotRun, Failure> {
    use mr_codec::hotrecord as hr;
    let (l, length) = inp.request;
    let lc = letter_char(l);
    if inp.seeds.is_some_and(|set| {
        set.seeds
            .iter()
            .any(|s| s.child_of().is_none() && s.letter() == l)
    }) {
        return Err(Failure::invalid(format!(
            "`--hot-record` takes the place of seed {lc}: give seed {lc} in `--seeds` or its hot child's public record, not both"
        )));
    }
    // Passphrased parents: the refusal of `--hot-parent-passphrase yes` is
    // retired (spec PR 51, build readings of PRs 45 and 47, item 1): the
    // parentage form takes seed L's passphrase at the sitting.
    parent_checks(inp, l, t)?;
    // (b) The hot child's value, each value's letter from its word 1.
    let mut values: Vec<(ChildRef, u8, bool)> = Vec::with_capacity(rin.values.len());
    for (k, v) in rin.values.iter().enumerate() {
        let (c, w) = hr::split_value(v, true).map_err(|why| {
            Failure::invalid(format!(
                "{}: {why}",
                crate::app::common::nth("--hot-record", k + 1)
            ))
        })?;
        let (letter, from_letter) = match w {
            Some(hr::HotChild::Letter(x)) => (x, true),
            Some(hr::HotChild::Word(w)) => (hr::word_letter(k + 1, w)?, false),
            None => (hr::word_letter(k + 1, "")?, false),
        };
        values.push((c, letter, from_letter));
    }
    let refs: Vec<ChildRef> = values.iter().map(|(c, _, _)| *c).collect();
    let at = hr::pick_hot(&refs, l, length)?;
    let (child, child_letter, child_from_letter) = values[at];
    let tried: Vec<(ChildRef, u8)> = values
        .iter()
        .enumerate()
        .filter(|(k, _)| *k != at)
        .map(|(_, v)| (v.0, v.1))
        .collect();
    let mut record = HotRecord {
        child,
        child_letter,
        fingerprint: Fingerprint::default(),
        keys: Vec::new(),
        tried: tried.iter().map(|(c, _)| *c).collect(),
        parent_passphrase: rin.parent_passphrase,
        parent_fp: rin.parent_fp,
    };
    // (c) The tried children, against the online floor (every given card
    // naming L counts).
    let taken = taken_letters(inp);
    let taken_set: BTreeSet<u8> = taken.iter().map(|(x, _)| *x).collect();
    let f0 = history::floors_record(&record, hist)?;
    hr::check_tried(&child, &tried, f0.floor, &taken_set, inp.upgrade)?;
    // (d) The paths.
    let mut required: Vec<(DerivationPath, hr::PathNeed)> = hr::account_paths(inp.network)
        .into_iter()
        .map(|p| (p, hr::PathNeed::Account))
        .collect();
    if let Some(p) = &inp.hot_path {
        if !required.iter().any(|(q, _)| q == p) {
            required.push((p.clone(), hr::PathNeed::HotSeat));
        }
    }
    for id in &hist.hot_on {
        let Some(card) = hist.cards.iter().find(|c| c.set_id == *id) else {
            continue;
        };
        let Some(seat) = card.hot_seat().map(usize::from) else {
            continue;
        };
        let fp = card.fingerprints.get(seat).copied().flatten();
        if fp.is_some_and(|f| f != Fingerprint::default()) {
            continue;
        }
        // A room successor's kept hot child that the card it replaces
        // cannot confirm from a record: no real fingerprint (above) and no
        // key at its hot seat (J1 plan Q17 = C; owner ruling 2026-10-15:
        // the remedy runs as printed). Refused before its path is asked of
        // `--hot-key`, which could confirm nothing here.
        if let (true, None, Some(entry)) = (
            hist.successor_keeps.as_deref() == Some(id.as_str()),
            card.xpubs.get(seat).copied().flatten(),
            card.child,
        ) {
            return Err(Failure::invalid(
                mr_codec::chain_text::kept_child_record_unconfirmed(
                    card.hot_seat().expect("a hot seat, above"),
                    letter_char(entry.parent),
                    &entry.child_ref().text(),
                    id,
                ),
            ));
        }
        if let Some(p) = card.paths.get(seat) {
            if !required.iter().any(|(q, _)| q == p) {
                required.push((p.clone(), hr::PathNeed::HotOn(id.clone())));
            }
        }
    }
    let mut parsed = Vec::with_capacity(rin.keys.len());
    for (k, v) in rin.keys.iter().enumerate() {
        parsed.push(
            mr_codec::plates::parse_record(k + 1, v.trim()).map_err(|e| match &e {
                mr_codec::Error::KeyInput { .. } => Failure::invalid(format!(
                    "`--hot-key` {}",
                    crate::app::common::public_text(&e).replacen("key ", "record ", 1)
                )),
                _ => Failure::from(e),
            })?,
        );
    }
    record.keys = hr::check_paths(&parsed, &required, true)?;
    // Spec §5c check (d) (errata E87, xr item U): in `create`, a record whose
    // xpub is of the other network's kind is refused here; `upgrade` has
    // refused it with its other keys (`upgrade_other_network`, errata E116).
    if !inp.upgrade {
        let kind = bitcoin::NetworkKind::from(inp.network.to_bitcoin());
        let wrong: Vec<String> = parsed
            .iter()
            .enumerate()
            .filter(|(_, k)| k.xpub.network != kind)
            .map(|(n, k)| {
                format!(
                    "`--hot-key` record {}'s xpub is for {}",
                    n + 1,
                    if k.xpub.network == bitcoin::NetworkKind::Main {
                        "mainnet"
                    } else {
                        "signet, testnet and regtest"
                    }
                )
            })
            .collect();
        if !wrong.is_empty() {
            return Err(Failure::refused(format!(
                "{}, but `--network` is {}: export the hot child's records again with its signer set to {}, then rerun",
                wrong.join("; "),
                inp.network,
                if kind == bitcoin::NetworkKind::Main {
                    "mainnet (xpubs, at the same paths)"
                } else {
                    "a test network (tpubs, at the same paths)"
                }
            )));
        }
    }
    // (e) One fingerprint, then the parent's fingerprint after the
    // seat-map refusals among this card's other seats (the pre-pass).
    record.fingerprint = hr::one_fingerprint(&parsed)?;
    let hot_key = inp.hot_path.as_ref().and_then(|p| {
        parsed.iter().find(|k| k.path == *p).map(|k| KeyInput {
            fingerprint: Some(record.fingerprint),
            ..k.clone()
        })
    });
    let this = match inp.prepass {
        Some(f) => f(hot_key.as_ref())?,
        None => Vec::new(),
    };
    let others = given_seats(inp.given, hist);
    let mut warnings = hr::parent_fp_check(l, rin.parent_fp, &this, &others, inp.upgrade)?;
    // A given card's seat of the parent's letter whose real fingerprint is
    // not the one given for a parent without a passphrase: if that is the
    // parent, its passphrase is missing, as seed-mode `create` warns (errata
    // E55 R5-7; journeys r7 R7-19). A warning: a given card may hold another
    // seed of that letter. Not when this card has a seat of that letter with
    // that fingerprint: this card then proves the parent is that seat's seed
    // as given, so the given card's seat is another seed, as seed-mode
    // `create` skips a seed that fills a seat (whole-round review r1 B M2).
    let proven = rin.parent_fp.is_some_and(|fp| {
        this.iter()
            .any(|s| s.letter == Some(l) && s.fingerprint == Some(fp))
    });
    if let (Some(fp), false, false) = (rin.parent_fp, rin.parent_passphrase, proven) {
        let lc = mr_codec::header::letter_char(l);
        for s in others.iter().filter(|s| s.letter == Some(l)) {
            let Some(b) = s
                .fingerprint
                .filter(|f| *f != Fingerprint::default() && *f != fp)
            else {
                continue;
            };
            warnings.push(format!(
                "hot child {}/{} is derived from seed {lc} with no passphrase (master fingerprint {fp}, `--hot-parent-fp`), but {}'s seat @{} has letter {lc} with fingerprint {b}: if that is seed {lc}, its passphrase is missing, and this child is the child of seed {lc} with no passphrase, which its words spend: anyone holding seed {lc}'s words or plate can derive it without the passphrase; derive the child from seed {lc} with its passphrase and mint again",
                child.length.words(),
                child.index,
                s.card.as_deref().unwrap_or("a given card"),
                s.seat
            ));
        }
    }
    // (f) Not another seed's keys.
    let seeds: Vec<(usize, Fingerprint)> = inp
        .seeds
        .iter()
        .flat_map(|set| set.seeds.iter())
        .filter(|s| s.child_of().is_none())
        .map(|s| (s.position(), s.master_fingerprint()))
        .collect();
    // `upgrade`: whether the md1 keys the hot seat with the records' key
    // (check (f)'s md1 forms; spec fold "Seat advice simplified").
    let hot_keyed = inp.md1_hot_key.is_some_and(|x| {
        inp.hot_path
            .as_ref()
            .and_then(|p| record.key_at(p))
            .is_some_and(|k| k.public_key == x.public_key && k.chain_code == x.chain_code)
    });
    hr::check_not_other_keys(&record, &this, &others, &seeds, inp.upgrade, hot_keyed)?;
    // (g) The fingerprint cross-check.
    hr::cross_check(&record, hist, inp.upgrade)?;
    // (h) The letter.
    let taken_text: Vec<(u8, String)> = taken.iter().map(|(x, by)| (*x, by.text())).collect();
    hr::check_letter(&record, &taken_text, inp.upgrade)?;
    // (i) The floor, without `--hot-on`.
    if hist.hot_on.is_empty() {
        hr::check_floor(&record, &f0, inp.upgrade)?;
    }
    // The own-card question in its record text (spec §5c *Online floor and
    // history*).
    let mut prints = Vec::new();
    for k in 0..hist.cards.len() {
        let card = &hist.cards[k];
        let Some(entry) = card.child.filter(|c| c.parent == l) else {
            continue;
        };
        if hist.compromised.iter().any(|id| *id == card.set_id) {
            continue;
        }
        if history::confirm_record(&record, card) != Standing::Unconfirmed {
            continue;
        }
        let c = entry.child_ref();
        let id = card.set_id.clone();
        let answer = io.ask(&format!(
            "is set {id} your own card, with child {} of seed {lc}? Answer yes only if this card's hot child was derived from your seed {lc}, with the passphrase you used for this hot child; yes makes it count as seed {lc}'s history [yes/no]:",
            c.child_text()
        ))?;
        let yes = answer
            .as_deref()
            .is_some_and(|x| x.trim().eq_ignore_ascii_case("yes"));
        if yes {
            hist.cards[k].owner_own = true;
        } else {
            prints.push(format!(
                "set {id}'s hot parent {lc} is unchecked here: its index {} is used as a floor; the closing sitting checks it with seed {lc}. This card does not count as seed {lc}'s history: give your own newest card or `--retire-child`, or `--first-hot-child` only if seed {lc} truly never issued a hot child",
                c.index
            ));
        }
    }
    let req = history::RecordRequest {
        record: &record,
        taken,
        hot_seat: inp.seat.is_some(),
    };
    let plan = history::plan_record(&req, hist)
        .map_err(|e| guard_failure(e, inp.upgrade, hist.first_hot_child))?;
    accepted_disproved(&plan, hist, record.child.parent)?;
    let mut out = plan.prints.clone();
    out.extend(prints);
    warnings.retain(|w| !w.is_empty());
    let pp = record.parent_passphrase;
    finish(
        inp,
        plan,
        Some(record),
        child_from_letter,
        out,
        warnings,
        None,
        pp,
        io,
    )
}

/// Spec §5c: "Every `create` also prints the children its inputs retire"
/// (errata E47 text).
fn retired_line(l: u8, plan: &HotChildPlan) -> String {
    let pc = letter_char(l);
    if plan.floors.retired.is_empty() {
        return format!("children of seed {pc} retired by this create's inputs: none");
    }
    // One entry per child, its reasons together (errata E52 R2-47): a card
    // given both as `--sibling` and as `--bundle-card` is two history
    // inputs and two shared-device sets name one child, which is named once
    // (review r1-N-4).
    let mut children: Vec<(String, bool, Vec<String>)> = Vec::new();
    for x in &plan.floors.retired {
        let text = x.child.text();
        let at = match children.iter().position(|(c, _, _)| *c == text) {
            Some(at) => at,
            None => {
                children.push((text, false, Vec::new()));
                children.len() - 1
            }
        };
        match &x.by {
            RetiredBy::Flag => children[at].1 = true,
            RetiredBy::Compromised(id) => {
                if !children[at].2.contains(id) {
                    children[at].2.push(id.to_string());
                }
            }
        }
    }
    let v: Vec<String> = children
        .into_iter()
        .map(|(child, flag, ids)| {
            let mut why = Vec::new();
            if flag {
                why.push("named by `--retire-child`".to_owned());
            }
            match ids.as_slice() {
                [] => {}
                [id] => why.push(format!("the hot child of compromised set {id}")),
                ids => why.push(format!(
                    "the hot child of compromised sets {}",
                    ids.join(", ")
                )),
            }
            format!("{child} ({})", why.join("; "))
        })
        .collect();
    format!(
        "children of seed {pc} retired by this create's inputs: {}",
        v.join(", ")
    )
}

impl HotRun {
    /// The child's seed, in a run that derives it (`None` from a record).
    pub fn seed(&self) -> Option<&Seed> {
        self.plan.seed.as_ref()
    }

    /// The child as the cross-card guardrail reads it: its seed, or its
    /// public record.
    pub fn keys(&self) -> HotKeys<'_> {
        match (&self.record, self.seed()) {
            (Some(r), _) => HotKeys::Record(r),
            (None, Some(s)) => HotKeys::Seed(s),
            (None, None) => unreachable!("a hot child has a seed or a record"),
        }
    }

    /// The child's letter.
    pub fn child_letter(&self) -> u8 {
        self.plan.child_letter
    }

    /// The child's master fingerprint.
    pub fn child_fp(&self) -> Fingerprint {
        self.keys().master_fingerprint()
    }

    /// The child's key at `path`: derived, or the record's (check (d)
    /// required every path a run reads).
    pub fn key_at(&self, path: &DerivationPath, network: Network) -> Result<Xpub, Failure> {
        match (&self.record, self.seed()) {
            (Some(r), _) => r.key_at(path).ok_or_else(|| {
                Failure::invalid(format!(
                    "`--hot-key` has no record at {}: give the hot child's record there",
                    mr_codec::plates::show_path(path)
                ))
            }),
            (None, Some(s)) => Ok(s.xpub_at(path, network)?),
            (None, None) => unreachable!("a hot child has a seed or a record"),
        }
    }

    /// Its BIP-85 path.
    pub fn path(&self) -> Result<DerivationPath, Failure> {
        Ok(mr_codec::bip85::bip39_path(
            self.plan.child.length.words(),
            self.plan.child.index,
        )?)
    }

    /// The kit builder's hot child.
    pub fn kit_hot(&self) -> mr_codec::kits::KitHot {
        mr_codec::kits::KitHot {
            seat: self.seat,
            parent: self.plan.child.parent,
            length: self.plan.child.length,
            index: self.plan.child.index,
            child_letter: self.child_letter(),
            parent_fingerprint: self.parent_fingerprint,
            parent_passphrase: self.parent_passphrase,
        }
    }

    /// Spec §5c: the reservation of indexes 0 … 15, printed before the
    /// words (r24 M5, r25 M1, §1a).
    pub fn reservation(&self) -> String {
        let l = letter_char(self.plan.child.parent);
        format!(
            "child {} of seed {l} must not already be in use by another wallet or node: indexes 0 … 15 of seed {l}'s BIP-39 children are reserved for this hot seat, and any other use takes index 16 or higher; if one of them is in use, stop and give another parent, or, if that child's letter is free on the card, back it up as its own seed with its own entry and give it in `--seeds` (with `--accept-12-word N` for a 12-word child), so its letter is taken and the search passes its index; if its letter is already taken on the card, it cannot be named by letter: sweep that wallet to a new child at index 16 or higher whose letter is free, and back that one up",
            self.plan.child.child_text()
        )
    }

    /// The prints around the words (spec §5c, §7 `create`), stdout; the
    /// words themselves are [`HotRun::words`]. From a record (§9 Q43) the
    /// hot-child line names the signer, which made the child, and is
    /// followed by the "not checked" line.
    pub fn beside_words(&self, set_id: &str) -> Result<Vec<String>, Failure> {
        let l = letter_char(self.plan.child.parent);
        let c = self.plan.child.child_text();
        let mut out = Vec::new();
        if self.plan.first_hot_child {
            out.push(format!(
                "if you make another set with a hot child of seed {l} now, give it this card (set {set_id}) as `--sibling` or `--bundle-card`; never repeat `--first-hot-child`, except to re-mint set {set_id} from its re-mint note"
            ));
        }
        out.push(self.reservation());
        // Under `--hot-on` no words are printed (spec PR 63 (10)(b)): the
        // seed form's "(the words are printed on stderr)" is left out, a
        // spec-thread item (errata E58, Part B).
        let tail = if self.record.is_some() {
            format!(" (made on seed {l}'s signer: this run has no words)")
        } else if self.plan.hot_on.is_empty() {
            " (the words are printed on stderr)".to_owned()
        } else {
            String::new()
        };
        out.push(format!(
            "hot child: child {c} of seed {l}, path {}, letter {}, {} words with no passphrase of their own, for the hot device{tail}",
            mr_codec::plates::show_path(&self.path()?),
            letter_char(self.child_letter()),
            self.plan.child.length.words()
        ));
        if self.record.is_some() {
            out.push(format!(
                "hot child {c} of seed {l} taken from its public record, not checked against seed {l}: run the closing checklist's parentage check before the first deposit"
            ));
        }
        // The hot seat's letter comes from the typed word alone; with
        // `--hot-on` the named card's entry checks it online, so the line is
        // left out there (spec §5c, spec PR 63 (10)(c)).
        if self.record.is_some() && self.plan.hot_on.is_empty() {
            out.push(format!(
                "hot child {c}'s letter {} comes from the {} given in `--hot-record` alone, which no online check can confirm: the closing sitting's `mr verify --hot-record` with seed {l} checks it",
                letter_char(self.child_letter()),
                if self.child_from_letter { "letter" } else { "word" }
            ));
        }
        out.push(format!("use child {c} of seed {l} for nothing else"));
        // The spec's line only for a parent given with a passphrase; one
        // given without is named so (errata E53 R3-5, journey J6 N1). From
        // a record, `--hot-parent-passphrase` says which (§7 `create`).
        out.push(match (self.record.is_some(), self.parent_passphrase) {
            (false, true) => format!(
                "this child is derived from seed {l} with its passphrase: the same seed with another passphrase gives another child"
            ),
            (false, false) => format!(
                "this child is derived from seed {l} with no passphrase: if seed {l} has one, anyone holding seed {l}'s words or plate can derive this child without it: rerun with `--passphrase` for the child of seed {l} with its passphrase, a child the passphrase guards; the same seed with a passphrase gives another child"
            ),
            (true, true) => format!(
                "this child was made from seed {l} with its passphrase: the same seed with another passphrase gives another child"
            ),
            (true, false) => format!(
                "this child was made from seed {l} with no passphrase: if seed {l} has one, stop and make the child again with it; the same seed with a passphrase gives another child"
            ),
        });
        // With `--hot-on` the child is already on the device of the named
        // cards: the note in place of the load line (spec §5c "One device,
        // one child", spec PR 63 (10)(b)).
        out.push(if self.plan.hot_on.is_empty() {
            format!(
                "load child {c} of seed {l} on a new or empty device, and on no other unless its own seed is backed up and it holds no other `mr` hot child; to serve several sets from one device, use `--hot-on`"
            )
        } else {
            self.plan.hot_on_note(set_id)
        });
        out.extend(self.plan.screen_prints(set_id, &self.device));
        Ok(out)
    }

    /// The child's words (secret, the seed-print channel); none from a
    /// record (§9 Q43: the run has no words), and none under `--hot-on`.
    pub fn words(&self) -> Result<Zeroizing<Vec<String>>, Failure> {
        let mut v = Zeroizing::new(Vec::new());
        // With `--hot-on` the child is already loaded: no words (spec §5c,
        // spec PR 63 (10)(b)).
        if !self.plan.hot_on.is_empty() {
            return Ok(v);
        }
        let Some(child) = self.seed() else {
            return Ok(v);
        };
        let l = letter_char(self.plan.child.parent);
        let words = child.words_text();
        v.push(format!(
            "hot child {} of seed {l} ({}), for the hot device: {}",
            self.plan.child.child_text(),
            mr_codec::plates::show_path(&self.path()?),
            words.as_str()
        ));
        Ok(v)
    }

    /// The child's account at `p`, derived or from its record.
    fn account(&self, p: Purpose, network: Network) -> Result<mr_codec::export::Account, Failure> {
        match (&self.record, self.seed()) {
            (Some(r), _) => {
                let path = mr_codec::hotrecord::account_paths(network)
                    .into_iter()
                    .find(|q| {
                        q.into_iter().next()
                            == Some(&bitcoin::bip32::ChildNumber::Hardened { index: p.number() })
                    })
                    .expect("four account paths");
                let x = r.key_at(&path).ok_or_else(|| {
                    Failure::invalid(format!(
                        "`--hot-key` has no record at {}: give the hot child's record there",
                        mr_codec::plates::show_path(&path)
                    ))
                })?;
                Ok(mr_codec::export::account_of(
                    self.child_fp(),
                    &x,
                    p,
                    0,
                    network,
                )?)
            }
            (None, Some(s)) => Ok(mr_codec::export::account(s, p, 0, network)?),
            (None, None) => unreachable!("a hot child has a seed or a record"),
        }
    }

    /// Spec §7 `create`: the cheap hot wallet's descriptor, the first
    /// receive address of account 0 at BIP 86, 84, 49 and 44, and the
    /// child's master fingerprint; with the closing checklist's required
    /// step.
    pub fn cheap_wallet(&self, network: Network) -> Result<(Vec<String>, String), Failure> {
        let mut addr = Vec::new();
        let mut out = Vec::new();
        for p in [
            Purpose::Bip86,
            Purpose::Bip84,
            Purpose::Bip49,
            Purpose::Bip44,
        ] {
            let acc = self.account(p, network)?;
            if p == Purpose::Bip86 {
                out.push(format!(
                    "cheap hot wallet {}: {}",
                    self.kit_hot().entry_text(),
                    acc.descriptors[0]
                ));
            }
            addr.push((p.number(), acc.first_address));
        }
        let fp = self.child_fp();
        out.push(format!(
            "  first receive address of account 0: {}",
            addr.iter()
                .map(|(n, a)| format!("{a} (BIP {n})"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        out.push(format!("  the hot child's master fingerprint: {fp}"));
        let check = format!(
            "before the first deposit to the cheap hot wallet, check that the hot device's first receive address is one of {} (BIP 86), {} (BIP 84), {} (BIP 49) or {} (BIP 44), and, if the app shows it, that its master fingerprint is {fp}; a match with any of the four is fine, since `export` scans account 0 at all four purposes (§3); no match means another account or another seed: fix that before any deposit, since `export` scans no other account",
            addr[0].1, addr[1].1, addr[2].1, addr[3].1
        );
        Ok((out, check))
    }

    /// The BIP 86 first receive address (the parentage step's).
    pub fn first_address_86(&self, network: Network) -> Result<String, Failure> {
        Ok(self.account(Purpose::Bip86, network)?.first_address)
    }

    /// Spec §5c: the hot child's letter on a given card's seat held by
    /// another seed (decided by a fingerprint other than `00000000` or by
    /// the seat's identified key, a `--sibling-keys` key identified with it
    /// or its Pubkeys TLV key, review M13b r7 I-1): a warning.
    /// The undecided form is the cross-card guard's letter-only line.
    pub fn sibling_letter_warnings(&self, given: &[Given]) -> Vec<String> {
        let x = self.keys();
        let mut out = Vec::new();
        for g in given {
            let (Some(ls), Some(id)) = (&g.letters, &g.set_id) else {
                continue;
            };
            if self.plan.hot_on.contains(id) {
                continue;
            }
            for (j, l) in ls.iter().enumerate() {
                if *l != x.letter() {
                    continue;
                }
                // A declared `00000000` decides nothing (review M13b r6 I-2).
                let other =
                    match (sibling::real(g.fps[j]), g.identified_keys[j]) {
                        (Some(f), _) => Some(f != x.master_fingerprint()),
                        (None, Some(k)) => x.key_at(&g.paths[j]).ok().flatten().map(|d| {
                            !(d.public_key == k.public_key && d.chain_code == k.chain_code)
                        }),
                        _ => None,
                    };
                if other == Some(true) {
                    let kc = letter_char(x.letter());
                    out.push(format!(
                        "hot child {} has letter {kc}, which set {id} uses for seat @{j} with another seed: an heir holding both may hold two seeds of letter {kc}; letters should stay distinct across every seed the heir holds together",
                        self.plan.child.child_text()
                    ));
                }
            }
        }
        out
    }

    /// Spec §7 `create`, the closing checklist (§9 Q43, r174 I-2, M-6): a
    /// run from a public record's required parentage step, the sitting's
    /// command with the record's values and this run's history values
    /// filled in (each `--hot-key` record double-quoted; the tried values
    /// and word 1 left out). `upgrade` with `--hot` (`upgrade` true)
    /// carries `--against MD1_CARD`.
    pub fn parentage_step(
        &self,
        a: &CreateRequest,
        network: Network,
        upgrade: bool,
        had_cards: bool,
    ) -> Result<Option<String>, Failure> {
        let Some(r) = &self.record else {
            return Ok(None);
        };
        let c = r.child;
        let l = letter_char(c.parent);
        let ct = c.child_text();
        let mut cmd = format!("`mr verify MR1_CARD --network {network}");
        if upgrade {
            cmd.push_str(" --against MD1_CARD");
        }
        cmd.push_str(&format!(
            " --seeds - --keys \"KEY_1\" \"KEY_2\" --hot-record {}",
            c.text()
        ));
        cmd.push_str(" --hot-key");
        for (p, x) in &r.keys {
            cmd.push_str(&format!(" \"[{}/{p}]{x}\"", r.fingerprint));
        }
        cmd.push_str(&format!(
            " --hot-parent-passphrase {}",
            if r.parent_passphrase { "yes" } else { "no" }
        ));
        if let Some(fp) = r.parent_fp {
            cmd.push_str(&format!(" --hot-parent-fp {fp}"));
        }
        if had_cards {
            cmd.push_str(" SIBLING_CARDS");
        }
        for v in &a.retire_child {
            cmd.push_str(&format!(" --retire-child {}", v.trim()));
        }
        for v in &self.plan.compromised {
            cmd.push_str(&format!(" --compromised {v}"));
        }
        for v in &a.first_hot_child {
            cmd.push_str(&format!(" --first-hot-child {}", v.trim()));
        }
        for v in &self.plan.hot_on {
            cmd.push_str(&format!(" --hot-on {v}"));
        }
        cmd.push('`');
        let fp = self.child_fp();
        let addr = self.first_address_86(network)?;
        let mut gloss = "MR1_CARD this card; ".to_owned();
        if upgrade {
            gloss.push_str("MD1_CARD the md1 card this card upgraded; ");
        }
        gloss.push_str(&format!(
            "SEEDS_YOU_HOLD, typed at its seeds prompt, seed {l} and every other seed your role lists that has no passphrase of its own, one seed per line, a seed with its own passphrase given by its seat's plate or record in `--keys`; KEY_1, KEY_2 and so on the plate or record of each seat your kit holds one for, the hot seat's mk1 plate included, one quoted value each"
        ));
        if had_cards {
            gloss.push_str("; SIBLING_CARDS this run's `--sibling` and `--bundle-card` cards, each after its flag and with its `--sibling-keys`");
        }
        if r.parent_passphrase {
            // The prompt first (spec PR 51, item 1; review r206 M-4, r207
            // M-4): it keeps the passphrase off the command line.
            gloss.push_str(&format!(
                "; give seed {l}'s passphrase when `mr` asks for it, twice; if it begins or ends with a space, add `--passphrase-exact`"
            ));
        }
        Ok(Some(format!(
            "before the first deposit, check hot child {ct}'s parentage with seed {l} at a sitting (child fingerprint {fp}, BIP 86 first address {addr}): {cmd} ({gloss})"
        )))
    }
}

/// Spec §5c "Seed count" (r19 M6): the seeds an heir gives `export`
/// together, the hot child counted; the per-group advice above 16
/// (errata E47 text).
pub fn seed_count_lines(count: usize) -> Vec<String> {
    let mut out = vec![format!(
        "seed count: {count} seeds, the hot child included, toward the 16 an heir gives `export` at once"
    )];
    if count > 16 {
        out.push(
            "more than 16 seeds: an heir holding more runs `export` once per group of at most 16 seeds"
                .to_owned(),
        );
    }
    out
}

/// Spec §5d *The hot seat on a successor*: what a `--supersedes` run reads
/// for step 9 of *What `create` checks, in order* (built by `chainrun` on a
/// predecessor whose bundle list has a hot entry).
pub struct SuccessorHotIn<'a> {
    /// `@<h>`, the predecessor's hot seat (card seat).
    pub h: u8,
    /// `<P>/<len>/<j>`, the predecessor's hot entry.
    pub entry: ChildRef,
    /// `@<p>`: the seat `<P>` fills on the predecessor (H0), `None` when it
    /// fills none that the successor has.
    pub p_seat: Option<u8>,
    /// `<P'>`: `@<p>`'s new letter when `@<p>` is seed-replaced.
    pub p_new: Option<u8>,
    /// A room successor (`--room` given).
    pub room: bool,
    /// The `--replace` seats (card seats).
    pub replaced: &'a BTreeSet<u8>,
    /// Whether the successor's shapes use `@<h>` (a carry-over: always).
    pub shapes_use_h: bool,
    /// `@<h>`'s round on the successor.
    pub round: u32,
    /// `@<h>`'s path at that round, printed.
    pub path: String,
    /// The predecessor's digest and set id (hex).
    pub pred_digest: &'a str,
    pub pred_set_id: &'a str,
    /// The run's `--hot-child`, parsed.
    pub hot_child: Option<(u8, ChildLength)>,
    /// A source for it: a seed of its letter in `--seeds`, or `--hot-record`.
    pub has_source: bool,
    /// Each letter a card given to the run names, with the digest of the
    /// first card, in the order given, that names it.
    pub named: &'a [(u8, String)],
    /// AT16's list form for this run: `""` exactly when `free` is empty.
    pub free_list: &'a str,
    /// `(0..16) − used −` the letters the run's `--seeds` and `--word1`
    /// give, ascending.
    pub free: &'a [u8],
    /// `--retire-child`, parsed, in the order given.
    pub retire: &'a [ChildRef],
    /// `--compromised`, resolved, in the order given: each card's set id and
    /// its hot entry's child, when it has one.
    pub compromised: &'a [(String, Option<ChildRef>)],
    /// The predecessor has no fingerprint other than `00000000` and no key
    /// at `@<h>` (spec §5d *AT81*, mr-batch-2 item (11)): step 6 prints
    /// [`mr_codec::chain_text::at81_unkeepable`] in place of AT81.
    pub predecessor_unkeepable: bool,
}

/// Step 9's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuccessorHot {
    /// The successor's shapes do not use `@<h>`: no hot seat, no child entry.
    Dropped,
    /// A carry-over keeping `@<h>`: its key carried, the entry repeated.
    Kept,
    /// `@<h>` in `--replace`: a new hot child of `parent`, the first child of
    /// a new parent when `first`.
    NewChild { parent: u8, first: bool },
    /// A room successor keeping `@<h>`: the same child at a new round.
    SameChild,
}

/// Errata E163: `dropped`, seats that `--replace` names and a room successor
/// drops, had the hot entry's parent, and the hot seat stays with a child of
/// it. AT17 where no letter is free for a new parent.
pub fn dropped_hot_parent(i: &SuccessorHotIn, dropped: &[u8]) -> Failure {
    use mr_codec::chain_text::{HotClause, HotClauseIn, NoLetterFor, at17, dropped_hot_parent};
    if i.free.is_empty() {
        let mut used: Vec<u8> = i.named.iter().map(|(l, _)| *l).collect();
        used.sort_unstable();
        used.dedup();
        return Failure::invalid(at17(NoLetterFor::HotParent, &used));
    }
    let hn = HotClauseIn {
        clause: HotClause::NewParent,
        parent: letter_char(i.entry.parent),
        new_parent: "LETTER".to_owned(),
        len: i
            .hot_child
            .map_or(i.entry.length.words(), |(_, l)| l.words()),
        parent_fills_seat: false,
        path: i.path.clone(),
        retire_index: None,
    };
    Failure::invalid(dropped_hot_parent(i.h, dropped, &hn, i.free_list))
}

/// Step 9 (spec §5d *The hot seat on a successor*; J1 plan H4): its
/// refusals in the plan's order, each `Failure::fail`.
pub fn successor_hot(
    i: &SuccessorHotIn,
    r: &mut crate::app::common::Report,
) -> Result<SuccessorHot, Failure> {
    use mr_codec::chain_text::{
        At82Reason, At85Input, HotClause, HotClauseIn, NoLetterFor, at15_hot_parent, at17,
        at80_parent_kept, at80_parent_replaced, at80_seatless, at80_seatless_fresh, at81, at82,
        at83, at84, at85_below, at85_own, kept_hot_child_warning,
    };
    // 0.
    if !i.shapes_use_h {
        return Ok(SuccessorHot::Dropped);
    }
    let h = i.h;
    let in_r = i.replaced.contains(&h);
    let p = letter_char(i.entry.parent);
    let len = i
        .hot_child
        .map_or(i.entry.length.words(), |(_, l)| l.words());
    let clause = |clause: HotClause, new_parent: String, parent_fills_seat: bool| HotClauseIn {
        clause,
        parent: p,
        new_parent,
        len,
        parent_fills_seat,
        path: i.path.clone(),
        retire_index: None,
    };
    let used: Vec<u8> = {
        let mut u: Vec<u8> = i.named.iter().map(|(l, _)| *l).collect();
        u.sort_unstable();
        u.dedup();
        u
    };
    // 1. AT84.
    if !i.room && !in_r && i.hot_child.is_some() {
        return Err(Failure::invalid(at84(h, p)));
    }
    // 2. AT83.
    if let (false, Some(q), Some(p_seat)) = (in_r, i.p_new, i.p_seat) {
        let hs = clause(HotClause::SeatReplaced, letter_char(q).to_string(), false);
        return Err(Failure::invalid(at83(p_seat, h, &hs)));
    }
    // 3. AT82.
    if let Some((x, glen)) = i.hot_child {
        let reason = match (in_r, i.p_seat, i.p_new) {
            (true, Some(p_seat), None) if x != i.entry.parent => {
                Some(At82Reason::ParentKept { parent: p, p_seat })
            }
            (true, Some(p_seat), Some(q)) if x != q => Some(At82Reason::ParentReplaced {
                new_parent: letter_char(q),
                parent: p,
                p_seat,
            }),
            (false, _, _) if x != i.entry.parent || glen != i.entry.length => {
                Some(At82Reason::SameChild {
                    parent: p,
                    len: i.entry.length.words(),
                    index: i.entry.index,
                })
            }
            _ => None,
        };
        if let Some(reason) = reason {
            return Err(Failure::invalid(at82(
                letter_char(x),
                glen.words(),
                h,
                &reason,
            )));
        }
    }
    // 4. AT15's second form, or AT17.
    if let (true, None, Some((x, _))) = (in_r, i.p_seat, i.hot_child) {
        if x != i.entry.parent {
            if let Some((_, d)) = i.named.iter().find(|(l, _)| *l == x) {
                return Err(Failure::invalid(if i.free.is_empty() {
                    at17(NoLetterFor::HotParent, &used)
                } else {
                    at15_hot_parent(x, d, i.free)
                }));
            }
        }
    }
    // 4b. AT17 for the new child.
    if in_r && i.free.is_empty() {
        return Err(Failure::invalid(at17(NoLetterFor::HotChild, &used)));
    }
    // 5. AT80.
    if in_r && (i.hot_child.is_none() || !i.has_source) {
        match (i.p_seat, i.p_new) {
            (Some(_), None) => {
                let hk = clause(HotClause::Kept, String::new(), true);
                return Err(Failure::invalid(at80_parent_kept(h, &hk)));
            }
            (Some(p_seat), Some(q)) => {
                let hs = clause(HotClause::SeatReplaced, letter_char(q).to_string(), false);
                return Err(Failure::invalid(at80_parent_replaced(h, p_seat, &hs)));
            }
            (None, _) => match i.hot_child {
                Some((x, _)) if x != i.entry.parent => {
                    let hn = clause(HotClause::NewParent, letter_char(x).to_string(), false);
                    return Err(Failure::invalid(at80_seatless_fresh(h, &hn)));
                }
                _ => {
                    let hk = clause(HotClause::Kept, String::new(), false);
                    let hn = clause(HotClause::NewParent, "LETTER".to_owned(), false);
                    return Err(Failure::invalid(at80_seatless(h, &hk, &hn, i.free_list)));
                }
            },
        }
    }
    // 6. AT81.
    if i.room && !in_r && i.hot_child.is_none() {
        let hr = clause(HotClause::Room, String::new(), i.p_seat.is_some());
        if i.predecessor_unkeepable {
            return Err(Failure::invalid(mr_codec::chain_text::at81_unkeepable(
                h,
                hr.parent,
                hr.len,
                i.entry.index,
                i.pred_set_id,
            )));
        }
        return Err(Failure::invalid(at81(h, i.entry.index, &hr)));
    }
    // 7. AT85.
    if i.room && !in_r {
        let mut retired: Vec<(ChildRef, At85Input)> = Vec::new();
        for c in i.retire.iter().filter(|c| c.parent == i.entry.parent) {
            retired.push((*c, At85Input::RetireChild(c.text())));
        }
        for (id, child) in i.compromised {
            if let Some(c) = child.filter(|c| c.parent == i.entry.parent) {
                retired.push((c, At85Input::Compromised(id.clone())));
            }
        }
        let mut lowest: Option<&(ChildRef, At85Input)> = None;
        for x in retired.iter().filter(|(c, _)| c.index >= i.entry.index) {
            if lowest.is_none_or(|l| x.0.index < l.0.index) {
                lowest = Some(x);
            }
        }
        if let Some((c, input)) = lowest {
            return Err(Failure::invalid(if *c == i.entry {
                at85_own(h, p, &i.entry.text(), input)
            } else {
                at85_below(h, p, &i.entry.text(), &c.text(), input)
            }));
        }
    }
    // 8. The kept-hot-child warning.
    if i.room && !in_r && i.retire.is_empty() && i.compromised.is_empty() {
        r.warn(kept_hot_child_warning(
            h,
            &i.entry.text(),
            i.round,
            i.pred_digest,
            i.pred_set_id,
        ));
    }
    // 9.
    Ok(if in_r {
        let parent = i.hot_child.map_or(i.entry.parent, |(x, _)| x);
        SuccessorHot::NewChild {
            parent,
            first: i.p_new.is_some() || (i.p_seat.is_none() && parent != i.entry.parent),
        }
    } else if i.room {
        SuccessorHot::SameChild
    } else {
        SuccessorHot::Kept
    })
}

/// AT77's hot line (spec §5d L20828-20838; plan H6), printed at `@h`'s place
/// in ascending seat order once the hot child is planned: `new` and
/// `new_letter` the planned child, `round` the hot seat's round. `Kept` and
/// `Dropped` print none.
pub(crate) fn at77_hot_line(
    hot: &super::chainrun::ChainHot,
    new: &ChildRef,
    new_letter: u8,
    round: u32,
) -> Option<String> {
    use mr_codec::chain_text::{at77_hot_kept, at77_hot_new_parent, at77_hot_same_parent};
    let old = &hot.entry;
    let (p, x) = (letter_char(old.parent), letter_char(hot.child_letter));
    match hot.outcome {
        SuccessorHot::NewChild { .. } if new.parent == old.parent => Some(at77_hot_same_parent(
            hot.h,
            &new.child_text(),
            p,
            letter_char(new_letter),
            &old.child_text(),
            x,
            round,
        )),
        SuccessorHot::NewChild { .. } => Some(at77_hot_new_parent(
            hot.h,
            &new.child_text(),
            letter_char(new.parent),
            letter_char(new_letter),
            &old.child_text(),
            p,
            x,
            round,
            hot.p_seat.filter(|_| hot.p_new.is_some()),
        )),
        SuccessorHot::SameChild => Some(at77_hot_kept(hot.h, &old.child_text(), p, x, round)),
        _ => None,
    }
}

/// AT80's parent-replaced form for `i` (spec §5d *The hot seat on a
/// successor*, step 9's AT80 with `@<p>` seed-replaced by `<P'>`), as
/// [`successor_hot`] prints it, H-S's §5d source line included; `None` when
/// `@<p>` is not seed-replaced. A `--supersedes` run given `--root -` holds
/// it back to step 10 (spec §5e *The new-root form*, H-S's new-root source
/// line).
pub(crate) fn at80_parent_replaced_of(i: &SuccessorHotIn) -> Option<String> {
    use mr_codec::chain_text::{HotClause, HotClauseIn, at80_parent_replaced};
    let (Some(p_seat), Some(q)) = (i.p_seat, i.p_new) else {
        return None;
    };
    let hs = HotClauseIn {
        clause: HotClause::SeatReplaced,
        parent: letter_char(i.entry.parent),
        new_parent: letter_char(q).to_string(),
        len: i
            .hot_child
            .map_or(i.entry.length.words(), |(_, l)| l.words()),
        parent_fills_seat: false,
        path: i.path.clone(),
        retire_index: None,
    };
    Some(at80_parent_replaced(i.h, p_seat, &hs))
}

#[test]
fn history_orders_given_cards_before_the_superseded_one() {
    // Identical public fixture in both roles isolates ordering from the
    // contents. Only the superseded card is marked owner_own.
    let text = "mr1pqtz7g65x9ql27ejqpqggqpsfs2ye5hdsqyeeuqdlnd53qja4rke";
    let read = |flag| {
        sibling::read_one(flag, 0, text, &[], Network::Main, &mut Default::default()).unwrap()
    };
    let mut a = CreateRequest::default();
    a.supersedes = Some(text.to_owned());
    let h = history(&a, &[read("--sibling")], &[&read("--supersedes")]).unwrap();
    assert_eq!(
        h.cards.iter().map(|c| c.owner_own).collect::<Vec<_>>(),
        [false, true]
    );
}
