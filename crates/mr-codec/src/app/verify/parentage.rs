//! `mr verify <mr1> --hot-record …` — the **parentage form** (spec §7
//! `verify`, §5c *Minting from the hot child's public record* and *The
//! parent's fingerprint*, §9 Q43): the closing sitting's check of a hot
//! child minted from its public record, with seed L given.
//!
//! In the spec's order: `--against`'s member (0, 0) check (the caller's,
//! first), a `--passphrase` for another seed (spec PR 51), then (1) the
//! `--hot-key` paths, seed L found by its letter, its passphrase (the
//! prompt, twice, or `--passphrase`), the passphrase answer, seed L
//! against the seats of its letter; (2) the
//! record against this card's child entry and the derived child; (3) the
//! floor and history plan rerun with seed L; (4) the index against that
//! plan's floor and search; (5) the checks that need seed L.
//!
//! **Secret**: seed L, its passphrase and the derived child. Every text
//! here is built from public values only: letters, indexes, fingerprints,
//! paths, set ids, seat numbers and addresses.

use std::collections::BTreeSet;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;
use mr_codec::Network;
use mr_codec::card::Card;
use mr_codec::header::{AccountSeed, BundleEntry, Purpose, letter_char};
use mr_codec::history::{self, HistoryCard, HotKeys, HotRequest, TakenBy};
use mr_codec::hotrecord::{self as hr, HotRecord};
use mr_codec::plates::{KeyInput, SeatVerb, show_path};
use mr_codec::seeds::{PassphraseKey, Seed};

use super::VerifyRequest;
use crate::app::common::{Failure, Report};
use crate::app::create::{hotrun, sibling};
use crate::app::io::Io;
use crate::app::keys::Keys;
use crate::app::request::CreateRequest;
use crate::app::seat;

/// The md1 an `upgrade` read (`--against`), as step (1) and step (4) read
/// it: each stored seat's key from its Pubkeys TLV.
struct Against {
    keyed: Vec<(u8, Xpub)>,
}

impl Against {
    fn of(md1: &Descriptor, network: Network) -> Against {
        let input = mr_codec::upgrade::Md1Input {
            descriptor: md1.clone(),
            canonical: true,
            chunked: false,
            split_framed: true,
        };
        // The md1 matched member (0, 0) already; one `admit` refuses is
        // read as keying no seat.
        let keyed = mr_codec::upgrade::admit(&input, network)
            .map(|a| a.keyed)
            .unwrap_or_default();
        Against { keyed }
    }

    fn key(&self, j: u8) -> Option<Xpub> {
        self.keyed.iter().find(|(s, _)| *s == j).map(|(_, x)| *x)
    }
}

/// Whether two xpubs are one key (public key and chain code; the network
/// and depth fields are the encoder's).
fn same_key(a: &Xpub, b: &Xpub) -> bool {
    a.public_key == b.public_key && a.chain_code == b.chain_code
}

/// A real fingerprint: `00000000` decides nothing.
fn real(f: Option<Fingerprint>) -> Option<Fingerprint> {
    f.filter(|f| *f != Fingerprint::default())
}

/// The `--keys` value given for stored seat `j` (build reading): the key
/// bound to it with `@j=`, else the one key at its origin path when no
/// other seat of this card shares that path.
fn given_key<'k>(keys: &'k Keys, paths: &[DerivationPath], j: usize) -> Option<&'k KeyInput> {
    if let Some(&pos) = keys.bindings.get(&(j as u8)) {
        return keys.inputs.get(pos.checked_sub(1)?);
    }
    let p = paths.get(j)?;
    if paths.iter().filter(|q| *q == p).count() != 1 {
        return None;
    }
    let bound: BTreeSet<usize> = keys.bindings.values().copied().collect();
    let at: Vec<&KeyInput> = keys
        .inputs
        .iter()
        .filter(|k| k.path == *p && !bound.contains(&k.position))
        .collect();
    match at[..] {
        [k] => Some(k),
        _ => None,
    }
}

/// The step-(1) and step-(3) ending of a "choose a parent" refusal: for a
/// card given with `--against`, `upgrade`'s (r184 M-2, r185 N-3).
fn choose_parent_tail(upgrade: bool) -> &'static str {
    if upgrade {
        "before any deposit, move this md1's funds with `create`: `upgrade` keeps the md1's hot child, whose parent letter another seed's seat shares"
    } else {
        "before any deposit, choose a parent whose letter no other seed has, mint again and engrave again"
    }
}

/// Spec §7 `verify` (spec PR 51; spec §18 item 11 (a)): a passphrase value
/// for a seed other than seed L (`n` its position or letter), refused before
/// any prompt, naming the `flag` that gave it (`--passphrase` for a value
/// with no `passphrase_flag` entry).
fn other_seed_passphrase(flag: &str, n: &str, lc: char) -> Failure {
    Failure::invalid(format!(
        "`{flag}` names seed {n}, not seed {lc}: the parentage form takes seed {lc}'s passphrase only; give a seed that has a passphrase by its seat's plate or record in `--keys`, not in `--seeds`"
    ))
}

/// End of input at the prompt (spec PR 51).
fn none_given(lc: char) -> Failure {
    Failure::invalid(format!(
        "seed {lc}'s passphrase was asked for on stdin, and none was given"
    ))
}

/// Two answers that differ (spec PR 51).
fn differs(lc: char) -> Failure {
    Failure::no(format!(
        "seed {lc}'s passphrase, typed a second time, differs from the first: give it again"
    ))
}

/// Step (3)'s refusal: `create` with seed L refuses this mint.
fn mint_refused(lc: char, why: &str) -> String {
    format!(
        "with seed {lc}, this mint is refused: {why}; first check seed {lc} and its passphrase as typed here; if they are right, mint again before any deposit with the inputs it names"
    )
}

/// Build readings of PRs 45 and 47, item 9 (step (3)'s lead): a
/// `--hot-on` plan whose child is not this card's entry; unreachable from
/// a card the mint made.
fn hot_on_other_child(planned: &str, entry: &str) -> String {
    format!("`--hot-on` names child {planned}, not this card's child entry {entry}")
}

/// Item 9 (step (4), in step (3)'s lead): the search would pass over this
/// card's index; unreachable from a card the mint made.
fn search_passes_over(len: u32, i: u32) -> String {
    format!("the search passes over child {len}/{i}, whose letter is not free on this card")
}

/// Spec §7 `verify`, the parentage form, after `--against`'s (0, 0) check.
pub(super) fn run(
    a: &VerifyRequest,
    card: &Card,
    md1: Option<&Descriptor>,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<u8, Failure> {
    let upgrade = md1.is_some();
    let against = md1.map(|d| Against::of(d, network));
    // The history inputs as the mint was given them.
    let mut ca = CreateRequest::default();
    ca.sibling = a.sibling.clone();
    ca.bundle_card = a.bundle_card.clone();
    ca.sibling_keys = a.sibling_keys.clone();
    ca.card_order = a.card_order.clone();
    ca.key_owner = a.key_owner.clone();
    ca.retire_child = a.retire_child.clone();
    ca.compromised = a.compromised.clone();
    ca.first_hot_child = a.first_hot_child.clone();
    ca.hot_on = a.hot_on.clone();
    let given = sibling::read_all(&ca, network, r)?;
    let mut hist = hotrun::history(&ca, &given, &[])?;
    hist.md1_cards = hotrun::md1_history(&given);

    // This card, as the hot-child rules read it.
    let this = HistoryCard::from_card(card, &[])?;
    let Some(entry) = this.child else {
        return Err(Failure::invalid(
            "this card has no child entry: the parentage form checks the hot child a card names",
        ));
    };
    let hot = this.hot_seat();
    let n = this.seat_letters.len();
    let sc = crate::app::common::seating_card(card, network);
    let paths = this.paths.clone();

    // The record's value (syntax checked by the parser).
    let value = a.hot_record.as_deref().unwrap_or_default();
    let (rc, word) = hr::split_value(value, false)
        .map_err(|why| Failure::invalid(format!("`--hot-record`: {why}")))?;
    let l = entry.parent;
    let lc = letter_char(l);

    // `--passphrase` (spec PR 51, build readings of PRs 45 and 47, item
    // 1): seed L's only, refused for another seed before step (1) and so
    // before any prompt. One by letter is refused here; one by position
    // once `--seeds` is read, just below, which says whose it is.
    let passes = crate::app::create::seedrun::parse_passphrases(&a.passphrase)?;
    // The flag that gave entry `i` (spec §18 item 8); none is `--passphrase`.
    let flag_of = |i: usize| a.passphrase_flag.get(i).copied().unwrap_or("--passphrase");
    for (i, (k, _)) in passes.iter().enumerate() {
        if let PassphraseKey::Letter(x) = k {
            if *x != l {
                return Err(other_seed_passphrase(
                    flag_of(i),
                    &letter_char(*x).to_string(),
                    lc,
                ));
            }
        }
    }

    // `--seeds` is read here, so that a position is known to be seed L's
    // or not: the position form is refused before step (1) as the letter
    // form is (spec §7 `verify`: "the other refusals before step (1)"; review
    // whole-diff-mr-pr51 r1 M-1).
    let keys = a.keys.read_for(card, r)?;
    let mut seeds = a.seeds.read(r)?;
    seat::language_fold(&mut seeds, &[card], network, &keys, SeatVerb::Verify, r)?;
    let mut set = seeds.unwrap_or_default();
    for (i, (k, _)) in passes.iter().enumerate() {
        if let PassphraseKey::Position(n) = k {
            if set.at_position(*n).map(Seed::letter) != Some(l) {
                return Err(other_seed_passphrase(flag_of(i), &n.to_string(), lc));
            }
        }
    }

    // (1) The `--hot-key` paths: the four accounts, this card's hot seat,
    // and each `--hot-on` card's hot seat that carries no fingerprint.
    let mut required: Vec<(DerivationPath, hr::PathNeed)> = hr::account_paths(network)
        .into_iter()
        .map(|p| (p, hr::PathNeed::Account))
        .collect();
    if let Some(p) = hot.and_then(|h| paths.get(usize::from(h))) {
        if !required.iter().any(|(q, _)| q == p) {
            required.push((p.clone(), hr::PathNeed::HotSeat));
        }
    }
    for id in &hist.hot_on {
        let Some(c) = hist.cards.iter().find(|c| c.set_id == *id) else {
            continue;
        };
        let Some(seat) = c.hot_seat().map(usize::from) else {
            continue;
        };
        if real(c.fingerprints.get(seat).copied().flatten()).is_some() {
            continue;
        }
        if let Some(p) = c.paths.get(seat) {
            if !required.iter().any(|(q, _)| q == p) {
                required.push((p.clone(), hr::PathNeed::HotOn(id.clone())));
            }
        }
    }
    let mut parsed = Vec::with_capacity(a.hot_key.len());
    for (k, v) in a.hot_key.iter().enumerate() {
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
    let record_keys = hr::check_paths(&parsed, &required, false)?;
    let rfp = hr::one_fingerprint(&parsed)?;

    let of_l = set.with_letter(l);
    let mut parent: Seed = match of_l[..] {
        [p] => p.clone(),
        _ => {
            return Err(Failure::invalid(format!(
                "seed {lc}, the hot child's parent, must be given once in `--seeds`: the child's own words prove no parentage"
            )));
        }
    };
    let said_yes = a.hot_parent_passphrase.as_deref() == Some("yes");
    // Each seat's known fingerprint: the card's Fingerprints TLV, else the
    // given `--keys` value's.
    let seat_fp = |j: usize| -> Option<Fingerprint> {
        real(this.fingerprints.get(j).copied().flatten())
            .or_else(|| real(given_key(&keys, &paths, j).and_then(|k| k.fingerprint)))
    };
    // Whether `p` fills a seat of this card but the hot seat: a seat's key
    // it derives, or a seat's fingerprint that is its own.
    let fills = |p: &Seed| {
        (0..n).filter(|&j| Some(j as u8) != hot).any(|j| {
            seat_fp(j) == Some(p.master_fingerprint())
                || given_key(&keys, &paths, j)
                    .map(|k| k.xpub)
                    .or_else(|| sc.keyed_xpub(j as u8))
                    .or_else(|| against.as_ref().and_then(|m| m.key(j as u8)))
                    .is_some_and(|k| {
                        p.xpub_at(&paths[j], network)
                            .is_ok_and(|x| same_key(&x, &k))
                    })
        })
    };
    // Seed L's passphrase: the prompt, last before the answer is needed
    // (after the refusals above and step (1)'s seed L check, before its
    // `--hot-parent-passphrase` and fingerprint checks), or `--passphrase`.
    let old = parent.clone();
    // Whether the value came from a flag (item 11 (e)).
    let given_by_flag = passes.len() == 1 && flag_of(0) != "--passphrase";
    match &passes[..] {
        [] if said_yes => {
            let first = io
                .ask_secret(&format!(
                    "seed {lc}'s passphrase, the hot child's parent's:"
                ))?
                .ok_or_else(|| none_given(lc))?;
            let second = io
                .ask_secret(&format!("seed {lc}'s passphrase, typed a second time:"))?
                .ok_or_else(|| none_given(lc))?;
            parent = parent.with_passphrase(&first)?;
            if !parent.passphrase_gives(&second) {
                return Err(differs(lc));
            }
        }
        [] => {}
        [(_, pw)] => {
            parent = parent.with_passphrase(pw)?;
            // A value is read once (spec §18 item 11 (c)): none is asked
            // again, a parent that fills no seat included. Item 12's
            // warning, for a value a flag gave, comes first (item 11 (b)).
            if flag_of(0) != "--passphrase" {
                if let Some(w) = mr_codec::seeds::passphrase_warning(parent.position(), pw) {
                    r.warn_each(w);
                }
            }
        }
        _ => {
            return Err(mr_codec::Error::PassphraseTwice(parent.position()).into());
        }
    }
    if let Some(at) = set.seeds.iter().position(|x| x.same_seed(&old)) {
        set.seeds[at] = parent.clone();
    }
    if said_yes != parent.has_passphrase() {
        return Err(Failure::no(format!(
            "`--hot-parent-passphrase {}` does not match seed {lc} as given here ({} a passphrase): give seed {lc} as the child was made from it",
            if said_yes { "yes" } else { "no" },
            if parent.has_passphrase() {
                "with"
            } else {
                "without"
            }
        )));
    }
    let pfp = parent.master_fingerprint();
    let seats_l: Vec<usize> = (0..n)
        .filter(|&j| Some(j as u8) != hot && this.seat_letters[j] == l)
        .collect();
    for &j in &seats_l {
        if let Some(f) = seat_fp(j) {
            if f != pfp {
                return Err(Failure::no(format!(
                    "seed {lc} as given here has master fingerprint {pfp}, not {f}, which seat @{j} carries: first check seed {lc} and its passphrase as typed here; if they are right, another seed of letter {lc} fills seat @{j}, and the hot entry names its parent by letter: {}",
                    choose_parent_tail(upgrade)
                )));
            }
        }
    }
    // A given card's seat of letter L whose real fingerprint is not seed
    // L's as given here, without a passphrase: if that is seed L, its
    // passphrase is missing, as seed-mode `create` warns (errata E55 R5-7;
    // journeys r7 R7-19). A warning: a given card may hold another seed of
    // that letter. Not when seed L as given fills a seat of this card:
    // this card then proves it is seed L, so the given card's seat is
    // another seed, as seed-mode `create` skips a seed that fills a seat
    // (whole-round review r1 B M2).
    // The same comparison for a parent given with a passphrase (spec §7
    // `verify`, parentage form; spec PR 69 (6), whole-round review JF8 r1 A
    // I-1): a typo passphrase whose child the card holds passed, and its
    // fingerprint was printed as the one to keep. A warning, as for the
    // missing passphrase: the seat may be another seed's of letter L.
    let mut fp_warned = false;
    if !fills(&parent) {
        for g in &given {
            let Some(letters) = &g.letters else { continue };
            for (j, gl) in letters.iter().enumerate() {
                let Some(b) = sibling::real(g.fps.get(j).copied().flatten()) else {
                    continue;
                };
                if *gl == l && b != pfp {
                    fp_warned = true;
                    r.warn(if parent.has_passphrase() {
                        format!(
                            "seed {lc} as given here, with the passphrase given, has master fingerprint {pfp}, but {}'s seat @{j} has letter {lc} with fingerprint {b}: if that is seed {lc}, the passphrase {} here is wrong, and the fingerprint this run prints for seed {lc} is not the one to keep; run this check again {}",
                            g.name,
                            if given_by_flag { "given" } else { "typed" },
                            if given_by_flag {
                                format!("with seed {lc}'s right passphrase")
                            } else {
                                format!("and type seed {lc}'s passphrase again")
                            }
                        )
                    } else {
                        format!(
                            "seed {lc} as given here, with no passphrase, has master fingerprint {pfp}, but {}'s seat @{j} has letter {lc} with fingerprint {b}: if that is seed {lc}, its passphrase is missing, and the fingerprint this run prints for seed {lc} is not the one to keep; give seed {lc} with its passphrase",
                            g.name
                        )
                    });
                }
            }
        }
    }
    let field = a
        .hot_parent_fp
        .as_deref()
        .map(hr::parse_parent_fp)
        .transpose()
        .map_err(|why| Failure::invalid(format!("`--hot-parent-fp`: {why}")))?;
    if let Some(fp) = field {
        if fp != pfp {
            let carried = seats_l.iter().find(|&&j| seat_fp(j) == Some(pfp));
            return Err(Failure::no(match carried {
                Some(j) => format!(
                    "`--hot-parent-fp {fp}` was mistyped here: seed {lc} as given has master fingerprint {pfp}, which seat @{j} carries: rerun this check with `--hot-parent-fp {pfp}` or without it"
                ),
                None => format!(
                    "seed {lc} as given here has master fingerprint {pfp}, not `--hot-parent-fp {fp}`: first check seed {lc} and its passphrase as typed here; if they are right, the field was mistyped here or at the mint, and the card does not carry it: rerun this check with `--hot-parent-fp {pfp}` or without it"
                ),
            }));
        }
    }
    for &j in &seats_l {
        if seat_fp(j).is_some() {
            continue;
        }
        let key = given_key(&keys, &paths, j)
            .map(|k| k.xpub)
            .or_else(|| sc.keyed_xpub(j as u8))
            .or_else(|| against.as_ref().and_then(|m| m.key(j as u8)));
        let Some(key) = key else {
            return Err(Failure::invalid(format!(
                "seat @{j} has letter {lc} and no fingerprint: give its plate or record in `--keys`{}, so that seed {lc} can be checked against it",
                if upgrade {
                    ", or its md1 with `--against`"
                } else {
                    ""
                }
            )));
        };
        let derived = parent.xpub_at(&paths[j], network)?;
        if !same_key(&derived, &key) {
            return Err(Failure::no(format!(
                "seat @{j} has letter {lc}, but seed {lc}'s key at {} is not its key: another seed of letter {lc}, or seed {lc} with another passphrase, fills it, and the hot entry names its parent by letter: {}",
                show_path(&paths[j]),
                choose_parent_tail(upgrade)
            )));
        }
    }

    // (2) The record is this card's child entry, and the child derived
    // from seed L matches the card and the record.
    let ce = entry.child_ref();
    if rc != ce {
        return Err(Failure::no(format!(
            "the record names child {}, but this card's child entry is {}: give the record this card was minted from",
            rc.text(),
            ce.text()
        )));
    }
    let child = parent.bip85_child(ce.length, ce.index)?;
    let cfp = child.master_fingerprint();
    let word_letter = match word {
        Some(hr::HotChild::Letter(x)) => Some(x),
        Some(hr::HotChild::Word(w)) => Some(hr::word_letter(1, w)?),
        None => None,
    };
    let mut part: Option<String> = None;
    let mut differs = |what: String| {
        if part.is_none() {
            part = Some(what);
        }
    };
    if child.letter() != entry.child.child_letter
        || word_letter.is_some_and(|x| x != child.letter())
    {
        differs("letter".to_owned());
    }
    let hot_fp = hot.and_then(|h| real(this.fingerprints.get(usize::from(h)).copied().flatten()));
    if cfp != rfp || hot_fp.is_some_and(|f| f != cfp) {
        differs("master fingerprint".to_owned());
    }
    if let Some(h) = hot {
        let p = &paths[usize::from(h)];
        let derived = child.xpub_at(p, network)?;
        let mut keys_there: Vec<Xpub> = record_keys
            .iter()
            .filter(|(q, _)| q == p)
            .map(|(_, x)| *x)
            .collect();
        keys_there.extend(sc.keyed_xpub(h));
        if let Some(k) = given_key(&keys, &paths, usize::from(h)).filter(|k| k.is_plate()) {
            keys_there.push(k.xpub);
        }
        if keys_there.iter().any(|x| !same_key(x, &derived)) {
            differs("key at the hot seat's path".to_owned());
        }
    }
    for (p, purpose) in hr::account_paths(network).iter().zip([86u32, 84, 49, 44]) {
        let derived = child.xpub_at(p, network)?;
        let rec = record_keys.iter().find(|(q, _)| q == p).map(|(_, x)| *x);
        if rec.is_some_and(|x| !same_key(&x, &derived)) {
            differs(format!("BIP {purpose} account"));
        }
    }
    if let Some(part) = part {
        let ct = ce.child_text();
        if rfp == pfp {
            // A verdict on a well-formed card and record (final review I1): 1.
            return Err(Failure::no(format!(
                "the record's keys are seed {lc}'s own, not its child's: load child {ct} on the signer before exporting its keys, and never in place of a seed that is not backed up, then mint again and engrave again"
            )));
        }
        // A parent given with a passphrase beside a given card whose seat
        // of letter L carries another master fingerprint: the given card
        // already shows that the typed passphrase is not seed L's (spec §7
        // `verify`, journeys r7 J6 N2, r8 R8-15(b)); it needs no second
        // derivation.
        let lead = if parent.has_passphrase() {
            given
                .iter()
                .find_map(|g| {
                    let letters = g.letters.as_ref()?;
                    letters.iter().enumerate().find_map(|(j, gl)| {
                        let b = sibling::real(g.fps.get(j).copied().flatten())?;
                        (*gl == l && b != pfp).then(|| {
                            format!(
                                "seed {lc} as given here has master fingerprint {pfp}, but {}'s seat @{j} has letter {lc} with fingerprint {b}: if that is seed {lc}, the passphrase {} here is wrong; {}; ",
                                g.name,
                                if given_by_flag { "given" } else { "typed" },
                                if given_by_flag {
                                    format!("run this check again with seed {lc}'s right passphrase")
                                } else {
                                    "type it again".to_owned()
                                }
                            )
                        })
                    })
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        return Err(Failure::no(format!(
            "{lead}hot child {ct} of seed {lc} does not match this card and its record: its {part} differs: first check seed {lc} and its passphrase as typed here; if they are right, the child was made from another seed, at another index or with another passphrase: before any deposit, make child {ct} again on seed {lc}'s signer, mint again and engrave again"
        )));
    }

    // (3) The floor and history plan, as `create` with seed L would run
    // it: the own-card questions on stdin, then the plan.
    // A refusal the mint would make keeps its class (a question stdin did
    // not answer is 2, a guardrail 8); a verdict that this mint must not be
    // funded, the card and record well formed, is 1 (final review I1).
    let refused = |f: Failure| Failure::with_code(f.code, mint_refused(lc, &f.message));
    let verdict = |f: Failure| Failure::no(mint_refused(lc, &f.message));
    let prints = hotrun::own_card_questions(&parent, &mut hist, io).map_err(refused)?;
    let mut taken: Vec<(u8, TakenBy)> = (0..n)
        .filter(|&j| Some(j as u8) != hot)
        .map(|j| (this.seat_letters[j], TakenBy::Seat(j as u8)))
        .collect();
    for e in card.header.bundle.iter().flatten() {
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
    // Check (h) with seed L: the child's letter is free on this card.
    let as_record = HotRecord {
        child: ce,
        child_letter: child.letter(),
        fingerprint: cfp,
        keys: record_keys.clone(),
        tried: Vec::new(),
        parent_passphrase: said_yes,
        parent_fp: field,
    };
    let taken_text: Vec<(u8, String)> = taken.iter().map(|(x, by)| (*x, by.text())).collect();
    hr::check_letter(&as_record, &taken_text, upgrade).map_err(|e| verdict(e.into()))?;
    let req = HotRequest {
        parent: &parent,
        length: ce.length,
        taken,
        hot_seat: hot.is_some(),
    };
    let plan = history::plan_hot_child(&req, &hist)
        .map_err(|e| refused(hotrun::guard_failure(e, upgrade, hist.first_hot_child)))?;
    r.lines(prints);
    if !hist.hot_on.is_empty() {
        // A `--hot-on` mint takes the named card's child; step (3)'s
        // `--hot-on` checks hold it at the history floor.
        if plan.child != ce {
            return Err(verdict(Failure::no(hot_on_other_child(
                &plan.child.text(),
                &ce.text(),
            ))));
        }
    } else {
        // (4) The index against the plan's floor and search.
        let i = ce.index;
        if let Some(f) = plan.floors.floor.filter(|f| i <= *f) {
            let skip = history::skip_print(l, f, &plan.floors);
            let cause = skip
                .split_once(" skipped: ")
                .map(|(_, c)| c.to_owned())
                .unwrap_or_else(|| "the floor".to_owned());
            return Err(Failure::no(format!(
                "hot child {} of seed {lc} is at or below seed {lc}'s floor {f} ({cause}): it may be a child issued or retired before; before any deposit, mint again with a child above index {f}",
                ce.child_text()
            )));
        }
        let j = plan.child.index;
        let len = ce.length.words();
        match j.cmp(&i) {
            std::cmp::Ordering::Less => {
                if upgrade && hot.is_some() {
                    return Err(Failure::no(format!(
                        "with seed {lc}, `upgrade` would take child {len}/{j}, not the md1's hot child {len}/{i}: an `upgrade` from seed {lc} refuses this md1 too: move its funds with `create`"
                    )));
                }
                r.line(format!(
                    "with seed {lc}, the search would have taken child {len}/{j}, not {len}/{i}: indexes {j} to {} of seed {lc}, both lengths, are used up, as indexes passed over always are (§5c); nothing to do",
                    i - 1
                ));
            }
            // Above the floor and its letter free, child i is the search's
            // first candidate unless its letter is seed L's own.
            std::cmp::Ordering::Greater => {
                return Err(verdict(Failure::no(search_passes_over(len, i))));
            }
            std::cmp::Ordering::Equal => {}
        }
    }

    // (5) The checks that need seed L, in `create`'s texts.
    let seat_keys: Vec<mr_codec::hot::SeatKey> = (0..n)
        .map(|j| mr_codec::hot::SeatKey {
            letter: Some(this.seat_letters[j]),
            fingerprint: seat_fp(j),
            xpub: given_key(&keys, &paths, j)
                .map(|k| k.xpub)
                .or_else(|| sc.keyed_xpub(j as u8))
                .or_else(|| against.as_ref().and_then(|m| m.key(j as u8))),
        })
        .collect();
    let mut lines =
        mr_codec::hot::child_on_cold_seat(Some(&set), &seat_keys, &paths, hot, network)?;
    mr_codec::hot::hot_child_parent(&set, l, ce.length)?;
    let cold_seeds: Vec<&Seed> = set
        .seeds
        .iter()
        .filter(|x| x.child_of().is_none())
        .collect();
    let seeds_by_seat: Vec<Option<&Seed>> = (0..n)
        .map(|j| {
            if Some(j as u8) == hot {
                return None;
            }
            let key = seat_keys[j].xpub?;
            cold_seeds.iter().copied().find(|x| {
                x.xpub_at(&paths[j], network)
                    .is_ok_and(|k| same_key(&k, &key))
            })
        })
        .collect();
    lines.extend(
        history::cross_card_guard_given(
            &seat_keys,
            &seeds_by_seat,
            &cold_seeds,
            hot,
            Some((HotKeys::Seed(&child), &ce)),
            &hist,
        )
        .map_err(|e| hotrun::guard_failure(e, upgrade, hist.first_hot_child))?,
    );
    r.lines(lines);

    // The pass.
    let addr = mr_codec::export::account(&child, Purpose::Bip86, 0, network)?.first_address;
    let ct = ce.child_text();
    r.line(format!(
        "hot child {ct} is seed {lc}'s child: its letter, master fingerprint {cfp}{} four accounts match; BIP 86 first address {addr}",
        if hot.is_some() {
            ", hot seat key and"
        } else {
            " and"
        }
    ));
    let fills_seat = (0..n).any(|j| {
        Some(j as u8) != hot
            && seat_keys[j].xpub.is_some_and(|k| {
                parent
                    .xpub_at(&paths[j], network)
                    .is_ok_and(|x| same_key(&x, &k))
            })
            || Some(j as u8) != hot && seat_fp(j) == Some(pfp)
    });
    if !fills_seat {
        // "seed L (no passphrase)" for a parent given with none, and "do not
        // add it" while this run's warning stands (spec §7 `verify`,
        // journeys r7 J6 N1, r8 R8-14, review r245 N-2).
        let who = if parent.has_passphrase() {
            format!("seed {lc}, with its passphrase,")
        } else {
            format!("seed {lc} (no passphrase)")
        };
        let keep = if fp_warned {
            "do not add it to the creator's kit notes until the warning above is resolved"
        } else {
            "add this line to the creator's kit notes"
        };
        r.line(format!("{who} has master fingerprint {pfp}: {keep}"));
    }
    r.line(format!("verify: passed for hot child {ct}'s parentage"));
    Ok(crate::app::exit_codes::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pr51_item9_hot_on_names_other_child_text() {
        // Build readings of PRs 45 and 47, item 9, adopted as built (§7
        // `verify`), in step (3)'s lead.
        assert_eq!(
            mint_refused('A', &hot_on_other_child("A/24/3", "A/24/2")),
            "with seed A, this mint is refused: `--hot-on` names child A/24/3, not this card's child entry A/24/2; first check seed A and its passphrase as typed here; if they are right, mint again before any deposit with the inputs it names"
        );
    }

    #[test]
    fn pr51_item9_search_passes_over_text() {
        // Item 9: step (4)'s text, in step (3)'s lead.
        assert_eq!(
            mint_refused('A', &search_passes_over(24, 5)),
            "with seed A, this mint is refused: the search passes over child 24/5, whose letter is not free on this card; first check seed A and its passphrase as typed here; if they are right, mint again before any deposit with the inputs it names"
        );
    }
}
