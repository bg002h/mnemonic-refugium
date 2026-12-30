//! `upgrade`'s part of the `create` run (spec §7 `upgrade`): reading and
//! admitting the md1 card and its witness, the keys by stored seat (the
//! md1's Pubkeys TLV first, then `--keys @i=` under §4's seating rule), and
//! the prints that prove member (0, 0) is the md1's wallet.
//!
//! `upgrade` is `create` over the md1's descriptor in the stored numbering
//! (errata E48): the numbering is the identity, the rounds and paths are
//! the md1's, and every other rule is `create`'s.

use std::collections::{BTreeMap, BTreeSet};

use bitcoin::bip32::{Fingerprint, Xpub};
use mr_codec::card::Card;
use mr_codec::plates::{self, KeyInput, KeySource, SeatVerb, Slot};
use mr_codec::upgrade::{self, Admitted, Md1Input, Witness, ZeroZero};
use mr_codec::{Error, Network};

use crate::app::common::Failure;
use crate::app::keys::Keys;
use crate::app::seat::seats_text;

/// `upgrade`'s own arguments, beside the `create` arguments it shares.
#[derive(Default)]
pub struct UpgradeRaw {
    /// The md1 card's strings.
    pub md1: Vec<String>,
    /// `--witness-md1`: a keyed md1 card's strings, in one value.
    pub witness_md1: Option<String>,
    /// `--witness-descriptor`.
    pub witness_descriptor: Option<String>,
    /// `--funded-address`.
    pub funded_address: Option<String>,
    /// `--index`.
    pub index: Option<u32>,
    /// `--change`.
    pub change: bool,
}

/// The md1 card `upgrade` admitted, with its witness.
pub struct UpgradeIn {
    /// The md1 card as read.
    pub input: Md1Input,
    /// The md1 card admitted.
    pub md1: Admitted,
    /// The witness of the funded seating.
    pub witness: Option<Witness>,
}

impl UpgradeIn {
    /// The seats the md1's Pubkeys TLV keys.
    pub fn keyed(&self, i: u8) -> bool {
        self.md1.keyed_xpub(i).is_some()
    }

    /// Each stored seat's round under the path convention (0 when the
    /// md1's paths are not the convention).
    pub fn rounds(&self) -> BTreeMap<u8, u32> {
        (0..self.md1.n())
            .map(|i| {
                let r = self
                    .md1
                    .convention
                    .as_ref()
                    .and_then(|v| v.get(usize::from(i)).copied())
                    .unwrap_or(0);
                (i, r)
            })
            .collect()
    }
}

/// Reads and admits the md1 card and its witness (spec §7 `upgrade`):
/// everything here refuses before any line is printed.
pub fn read(raw: &UpgradeRaw, network: Network) -> Result<UpgradeIn, Failure> {
    let strings: Vec<&str> = raw.md1.iter().flat_map(|s| s.split_whitespace()).collect();
    // A card given to a flag as separate strings leaves its other strings
    // among the positional ones (errata E54 R4-7 (a); journey J5 M2).
    let cards = upgrade::md1_card_count(&strings);
    if cards > 1 {
        return Err(Failure::invalid(format!(
            "the md1 card argument holds strings of {cards} md1 cards: a flag (`--witness-md1`) takes one value, so strings of its card that follow it land here; give every string of a flag's card in one quoted value, after the flag"
        )));
    }
    let input = upgrade::read_md1(&strings)?;
    let md1 = upgrade::admit(&input, network)?;
    let witness = if let Some(w) = &raw.witness_md1 {
        let parts: Vec<&str> = w.split_whitespace().collect();
        let x = upgrade::read_md1(&parts).map_err(|e| {
            // A version or a field not read says so itself (the version rule).
            if crate::error::version_text(&e).is_some() {
                return e;
            }
            // A partial card says how many strings it has (errata E54 R4-7).
            let what = match upgrade::md1_chunk_sets(&parts).as_slice() {
                [(_, count, have)] if have.len() < usize::from(*count) => format!(
                    "`--witness-md1` (string{} {} of a {count}-string md1 card: give every string of the card, in one quoted value)",
                    if have.len() == 1 { "" } else { "s" },
                    have.iter()
                        .map(|i| (u16::from(*i) + 1).to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                _ => "`--witness-md1`".to_owned(),
            };
            Error::UpgradeWitnessUnreadable(what)
        })?;
        Some(Witness::Md1(x.descriptor))
    } else if let Some(d) = &raw.witness_descriptor {
        Some(upgrade::read_descriptor_witness(d)?)
    } else if let Some(a) = &raw.funded_address {
        let address = upgrade::parse_address(a, network).ok_or_else(|| {
            // An address of another network says which (errata E51 "fix-list
            // Minors and Nits", journey J5 F15).
            let other = [
                Network::Main,
                Network::Testnet,
                Network::Signet,
                Network::Regtest,
            ]
            .into_iter()
            .find(|n| *n != network && upgrade::parse_address(a, *n).is_some());
            let error = Error::UpgradeWitnessUnreadable(match other {
                Some(n) => format!(
                    "`--funded-address` (an address of {n}, not of {network}: check `--network`)"
                ),
                None => format!("`--funded-address` (not an address of {network})"),
            });
            if other.is_some() {
                Failure::refused(error.to_string())
            } else {
                Failure::from(error)
            }
        })?;
        Some(Witness::Funded {
            address,
            index: raw.index.unwrap_or(0),
            change: raw.change,
        })
    } else {
        None
    };
    let unkeyed: Vec<u8> = (0..md1.n())
        .filter(|i| md1.keyed_xpub(*i).is_none())
        .collect();
    if !unkeyed.is_empty() && witness.is_none() {
        return Err(Error::UpgradeNoWitness(seats_text(&unkeyed)).into());
    }
    Ok(UpgradeIn {
        input,
        md1,
        witness,
    })
}

/// The keys by stored seat (spec §4, §5c (a0), §7 `upgrade`): a seat the
/// md1's Pubkeys TLV keys takes that xpub, and a key given for it must be
/// the same; every other seat takes the key bound to it `@i=`, which must
/// satisfy the md1's slot (its origin path and declared fingerprint), and
/// the bindings must be the ones §4's seating rule gives on the minted
/// card ([`card_slot_fingerprint`]; review M13b r2 I-1). Each binding's
/// satisfaction is checked here always (review M13b r3 m-1); the rule
/// runs here only when every ruled seat's fingerprint on the card is
/// already known; otherwise (a seed gives one) [`rule_on_card`] runs it once the
/// letters are known. The hot seat's key (`--hot`) is returned apart, as
/// in `create`. `fingerprints`: the card carries the Fingerprints TLV (no
/// `--no-fingerprints`).
pub fn seat_keys(
    keys: &Keys,
    up: &UpgradeIn,
    network: Network,
    hot: Option<u8>,
    fingerprints: bool,
    seeds_given: bool,
) -> Result<(Vec<Option<KeyInput>>, Option<KeyInput>), Failure> {
    let md1 = &up.md1;
    let n = md1.n();
    let bound: BTreeSet<usize> = keys.bindings.values().copied().collect();
    if let Some(k) = keys.inputs.iter().find(|k| !bound.contains(&k.position)) {
        // The form, as `create`'s: one `@i=KEY` per seat the md1 does not
        // key, but the hot seat's (errata E52 R2-8, "Minors M1: review r1
        // fold" N-6).
        let form: Vec<String> = (0..n)
            .filter(|&i| !up.keyed(i) && Some(i) != hot)
            .map(|i| format!("@{i}=KEY"))
            .collect();
        let form = if form.is_empty() {
            String::new()
        } else {
            format!(": `--keys {}`", form.join(" "))
        };
        return Err(Failure::invalid(format!(
            "{}: upgrade takes every key as `@i=KEY`, in the md1 card's numbering{form}",
            k.label()
        )));
    }
    if let Some(i) = keys.bindings.keys().find(|i| **i >= n) {
        return Err(Failure::invalid(format!(
            "`--keys @{i}=`: the md1 card has no placeholder `@{i}` (its seats are @0 … @{})",
            n - 1
        )));
    }
    // §4's rule over the seats the md1 does not key (the hot seat's key is
    // the child's, ruled in [`rule_on_card`] once it is derived).
    let ruled: Vec<u8> = (0..n).filter(|&i| !up.keyed(i) && Some(i) != hot).collect();
    for i in &ruled {
        if !keys.bindings.contains_key(i) {
            // KEY named as `create`'s "has no key" names it, the seat's path
            // from the md1 (spec §7 `upgrade`, spec PR 67 (13), review r1
            // N-5: a bare xpub given as asked was refused for want of its
            // origin); at a seat the md1 declares `00000000` for, the record
            // written with `00000000`, the one the binding check takes (spec
            // PR 69 (3)). A seed given in `--seeds` is no key (`upgrade`
            // keeps the md1's keys): said rather than "`mr` never generates a
            // seed" (errata E52 R2-53).
            let path = &md1.paths[usize::from(*i)];
            let key = if md1.fingerprint(*i) == Some(Fingerprint::from([0u8; 4])) {
                format!(
                    "KEY its mk1 plate minted with `--origin-fingerprint 00000000`, or the record `[00000000/{path}]XPUB`, XPUB the xpub its signer exports at {} or its mk1 plate carries, written with 00000000 in place of its fingerprint, as the md1 declares",
                    plates::show_path(path)
                )
            } else {
                format!(
                    "KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {}",
                    plates::show_path(path)
                )
            };
            let why = if seeds_given {
                "; a seed given in `--seeds` checks a key's letter and supplies no key: `upgrade` keeps the md1's keys"
            } else {
                "; `mr` never generates a seed"
            };
            return Err(Failure::invalid(format!(
                "@{i} has no key: the md1 card carries no xpub for it, so give it as `--keys @{i}=KEY`, {key}{why}"
            )));
        }
    }
    let refs: Vec<&KeyInput> = ruled
        .iter()
        .filter_map(|i| keys.bindings.get(i))
        .map(|pos| &keys.inputs[pos - 1])
        .collect();
    let card_fps: Vec<Option<Option<Fingerprint>>> = ruled
        .iter()
        .zip(&refs)
        .map(|(&i, k)| card_slot_fingerprint(up, i, k.fingerprint, fingerprints))
        .collect();
    // Each binding satisfies its slot (its origin path, and the
    // fingerprint the md1 declares) whatever the card's fingerprints; only
    // the rule's comparison waits for them (review M13b r3 m-1).
    let every: Vec<Slot> = (0..md1.n())
        .map(|i| Slot {
            seat: i,
            path: md1.paths[usize::from(i)].clone(),
            fingerprint: md1.fingerprint(i),
        })
        .collect();
    for (&i, k) in ruled.iter().zip(&refs) {
        let slot = Slot {
            seat: i,
            path: md1.paths[usize::from(i)].clone(),
            fingerprint: md1.fingerprint(i),
        };
        // A key that another seat's fingerprint fits names that seat (errata
        // E54 R4-11); one refused at a seat the md1 declares `00000000` for
        // names the record that satisfies it (spec PR 69 (3)).
        plates::check_satisfies_in(k, &slot, &every, Some(&md1.keyed)).map_err(minted)?;
    }
    // Every bound seat is checked, the keyed ones too (spec §7 `upgrade`,
    // spec PR 69 (4), prescription check of PR 67 I-4; §4 *Foreign plates*
    // refuses outside the recovery verbs a key whose fingerprint its seat
    // does not declare): a binding at a keyed seat carrying a fingerprint
    // <F>, present and not `00000000`, other than the <C>, not `00000000`,
    // the md1 declares, is refused. A key there with no fingerprint or
    // `00000000`, and any key at a keyed seat the md1 declares `00000000`
    // for, is checked by its xpub alone, below (review r262 I-3, r263 I-2:
    // §2, Q38). Not through `plates::satisfies`, which refuses a key with
    // no fingerprint at a seat that declares one.
    let zero = Fingerprint::from([0u8; 4]);
    for i in (0..n).filter(|&i| up.keyed(i) && Some(i) != hot) {
        let Some(pos) = keys.bindings.get(&i) else {
            continue;
        };
        let k = &keys.inputs[pos - 1];
        let (Some(c), Some(f)) = (md1.fingerprint(i), k.fingerprint) else {
            continue;
        };
        // A key that is not the md1's is refused by its xpub, below.
        if c == zero
            || f == zero
            || c == f
            || !md1.keyed_xpub(i).is_some_and(|x| same_key(&k.xpub, &x))
        {
            continue;
        }
        // The seat and both fingerprints, then the seat-key pointer (spec §7
        // `upgrade`; spec fold "Seat advice simplified", ruled "Simplify
        // first", in place of md's route and the two branches).
        return Err(minted(Error::BindingNotSatisfying {
            seat: i,
            bound: k.label(),
            why: format!("the md1 card declares fingerprint {c} for it, and this key carries {f}"),
            tail: format!(": {}", mr_codec::error::SEAT_KEY_POINTER),
        }));
    }
    if card_fps.iter().all(Option::is_some) {
        let slots: Vec<Slot> = ruled
            .iter()
            .zip(&card_fps)
            .map(|(&i, f)| Slot {
                seat: i,
                path: md1.paths[usize::from(i)].clone(),
                fingerprint: f.flatten(),
            })
            .collect();
        let bindings: BTreeMap<u8, usize> =
            ruled.iter().enumerate().map(|(k, i)| (*i, k)).collect();
        let groups = plates::sorted_groups(&md1.descriptor)?;
        plates::check_bindings(
            &slots,
            &refs,
            &bindings,
            &groups,
            network,
            SeatVerb::Upgrade,
        )
        .map_err(|e| with_remedy(e, !fingerprints))?;
    }

    let mut out = Vec::with_capacity(usize::from(n));
    let mut hot_key = None;
    for i in 0..n {
        let given = keys
            .bindings
            .get(&i)
            .map(|pos| keys.inputs[pos - 1].clone());
        if Some(i) == hot {
            out.push(None);
            hot_key = given;
            continue;
        }
        if let Some(x) = md1.keyed_xpub(i) {
            if let Some(k) = &given {
                if !same_key(&k.xpub, &x) {
                    // A key that is exactly another seat's says whose it is
                    // (errata E56 "Nits batch B"; journey J5 r5 N2).
                    let right = (0..n).find(|&j| {
                        j != i && md1.keyed_xpub(j).is_some_and(|y| same_key(&k.xpub, &y))
                    });
                    return Err(Failure::invalid(match right {
                        Some(right) => format!(
                            "`@{i}`: the md1 card carries this seat's xpub, and {} is not it: {} is exactly seat @{right}'s key (the md1 card's xpub there): bind it `@{right}=`; `upgrade` keeps the md1's keys",
                            k.label(),
                            k.label()
                        ),
                        // Spec §7 `upgrade` *Keys* (spec fold "Seat advice
                        // simplified"): whose key the md1 holds is what the
                        // procedure's exports show.
                        None => format!(
                            "`@{i}`: the md1 card carries this seat's xpub, and {} is another key: `upgrade` keeps the md1's keys; {}",
                            k.label(),
                            mr_codec::error::SEAT_KEY_POINTER
                        ),
                    }));
                }
            }
            out.push(Some(given.unwrap_or_else(|| KeyInput {
                position: 0,
                source: KeySource::Record,
                fingerprint: md1.fingerprint(i),
                path: md1.paths[usize::from(i)].clone(),
                xpub: x,
            })));
            continue;
        }
        out.push(given);
    }
    Ok((out, hot_key))
}

/// `upgrade`'s seed check (spec §5c *A seed that disproves a declared
/// fingerprint*, §7 `upgrade`; spec PR 70 (1), final review A I-1, review
/// r265 I-1): once the letters are known, a given seed that derives a
/// seat's key (`by_seed`, by stored seat, its position and master
/// fingerprint), at a seat the md1 keys or not, the hot seat left to
/// [`hot_seat_check`], whose fingerprint differs from the one the md1
/// declares there, neither `00000000`, is refused at the lowest such seat,
/// with §5c's text and \<the md route\> filled in: the seed's fingerprint
/// for every seat a given seed disproves, the md1's declared one for every
/// other seat; where a binding at such a seat carries the md1's fingerprint,
/// the text ends naming the record to give in its place (kept by the spec
/// fold "Seat advice simplified": the seed proves its fingerprint).
pub fn seed_check(
    up: &UpgradeIn,
    by_seed: &[Option<(usize, Fingerprint)>],
    hot: Option<u8>,
    keys: &Keys,
    network: Network,
) -> Result<(), Failure> {
    let zero = Fingerprint::from([0u8; 4]);
    // Each disproved seat: (seat, seed, its fingerprint, the declared).
    let mut wrong: Vec<(u8, usize, Fingerprint, Fingerprint)> = Vec::new();
    for (i, b) in by_seed.iter().enumerate() {
        let Ok(i) = u8::try_from(i) else { continue };
        let (Some((n, f)), Some(c)) = (*b, up.md1.fingerprint(i)) else {
            continue;
        };
        if Some(i) == hot || c == zero || f == zero || c == f {
            continue;
        }
        wrong.push((i, n, f, c));
    }
    let Some(&(seat, seed, fingerprint, declared)) = wrong.first() else {
        return Ok(());
    };
    let giving: Vec<String> = wrong
        .iter()
        .map(|(i, _, f, _)| format!("{f} for seat @{i}"))
        .collect();
    let fps: Vec<Fingerprint> = (0..up.md1.n())
        .map(|k| {
            wrong
                .iter()
                .find(|(i, ..)| *i == k)
                .map(|(_, _, f, _)| *f)
                .or_else(|| up.md1.fingerprint(k))
                .unwrap_or(zero)
        })
        .collect();
    let tail: String = wrong
        .iter()
        .filter_map(|&(i, _, f, c)| {
            let pos = keys.bindings.get(&i)?;
            let k = &keys.inputs[pos - 1];
            (k.fingerprint == Some(c)).then(|| {
                format!(
                    "; then give seat @{i}'s key as the record its signer exports, which carries {f}, in place of `@{i}={}`",
                    k.label()
                )
            })
        })
        .collect();
    Err(Error::SeedDisprovesMd1Fingerprint {
        seat,
        seed,
        fingerprint,
        declared,
        giving: giving.join(", "),
        route: upgrade::md_route(&up.md1.keyed, &fps, &up.md1.paths, network),
        tail,
    }
    .into())
}

/// Seat `i`'s fingerprint on the minted card, as far as it is known
/// before the letters (review M13b r2 I-1): `Some(Some(f))` when the md1
/// declares `f` (`upgrade` keeps its Fingerprints TLV), or when the card
/// adds the TLV and the seat's key gives `f` (not `00000000`, which a seed
/// may replace); `Some(None)` when the card carries no fingerprints
/// (`--no-fingerprints`); `None` when a seed may give it, so the rule
/// waits for the letters ([`rule_on_card`]).
fn card_slot_fingerprint(
    up: &UpgradeIn,
    i: u8,
    key: Option<Fingerprint>,
    fingerprints: bool,
) -> Option<Option<Fingerprint>> {
    if up.md1.fingerprints.is_some() {
        return Some(up.md1.fingerprint(i));
    }
    if !fingerprints {
        return Some(None);
    }
    key.filter(|f| f.to_bytes() != [0; 4]).map(Some)
}

/// The remedy a correct "seats differently" refusal names (review M13b r2
/// m-2): on a card without fingerprints the rule seats a shared origin
/// path by canonical order, which the card's fingerprints would not;
/// otherwise the keys cannot be moved, since `upgrade` keeps the md1's.
fn with_remedy(e: Error, no_fingerprints: bool) -> Failure {
    let remedy = if no_fingerprints {
        "this card carries no fingerprints, so the rule seats by canonical order: drop `--no-fingerprints` so each plate is seated by its fingerprint, or `create` a card on a new account"
    } else {
        "`upgrade` keeps the md1's keys: `create` a card on a new account"
    };
    match e {
        Error::RuleSeatsDifferently { .. } => {
            Failure::with_code(e.exit_class(), format!("{e}; {remedy}"))
        }
        e => minted(e),
    }
}

/// A refusal of `upgrade`'s keys against the md1 card: the md1, the keys
/// and their bindings are the one wallet being minted, so a key that
/// disagrees with the md1 is 2, not a comparison's 1 (the exit-code spec's
/// ruling 4, errata E105).
fn minted(e: Error) -> Failure {
    let f = Failure::from(e);
    if f.code == crate::app::exit_codes::NO {
        Failure {
            code: crate::app::exit_codes::INVALID,
            ..f
        }
    } else {
        f
    }
}

/// Whether `upgrade --no-fingerprints` on these keys would be refused by
/// §4's rule: the flag run's two rule checks, [`seat_keys`] and, once the
/// hot seat's key is known (`inputs`, by stored seat), [`rule_on_card`],
/// with no card fingerprints (whether seeds were given only words a
/// refusal's text, so `false` is passed).
/// The "no master fingerprint known" refusal names the flag only where this
/// is false (spec §5c).
pub fn rule_refuses_no_fingerprints(
    up: &UpgradeIn,
    keys: &Keys,
    inputs: Option<&[KeyInput]>,
    hot: Option<u8>,
    network: Network,
) -> bool {
    seat_keys(keys, up, network, hot, false, false).is_err()
        || inputs
            .is_some_and(|v| rule_on_card(up, v, &vec![None; v.len()], hot, true, network).is_err())
}

/// How [`rule_on_card`] names the hot child's key in a refusal.
const HOT_KEY: &str = "the hot child's key";

/// Spec §4's rule on the minted card, over every seat the md1 does not
/// key, the hot seat included (review M13b I-1): `create` and `upgrade`
/// "refuse when the rule would seat any key differently", and the heir's
/// rule has no precedence that fills the hot seat apart; the hot child's
/// plate goes through the rule with the others. The rule runs with the
/// fingerprints the card declares, `card_fps` by stored seat (review M13b
/// r2 I-1): with the Fingerprints TLV an heir's plates carry them (the
/// re-mint print), and step (1) seats each by its own. `inputs` holds
/// every stored seat's key, the hot seat's derived from the child
/// (position 0), which a refusal names "the hot child's key".
/// [`seat_keys`] ran the rule before the child was derived, where every
/// card fingerprint was known; a seating this rule gives also passes that
/// one, so this can only refuse more.
pub fn rule_on_card(
    up: &UpgradeIn,
    inputs: &[KeyInput],
    card_fps: &[Option<Fingerprint>],
    hot: Option<u8>,
    no_fingerprints: bool,
    network: Network,
) -> Result<(), Failure> {
    let md1 = &up.md1;
    let ruled: Vec<u8> = (0..md1.n()).filter(|&i| !up.keyed(i)).collect();
    if ruled.is_empty() {
        return Ok(());
    }
    let slots: Vec<Slot> = ruled
        .iter()
        .map(|&i| Slot {
            seat: i,
            path: md1.paths[usize::from(i)].clone(),
            fingerprint: card_fps[usize::from(i)],
        })
        .collect();
    // The heir's plates: with the TLV added, each carries the card's
    // fingerprint for its seat; the md1's own TLV was checked against the
    // given keys in [`seat_keys`].
    let plates: Vec<KeyInput> = ruled
        .iter()
        .map(|&i| {
            let mut k = inputs[usize::from(i)].clone();
            if md1.fingerprints.is_none() {
                if let Some(f) = card_fps[usize::from(i)] {
                    k.fingerprint = Some(f);
                }
            }
            k
        })
        .collect();
    let refs: Vec<&KeyInput> = plates.iter().collect();
    let bindings: BTreeMap<u8, usize> = ruled.iter().enumerate().map(|(k, i)| (*i, k)).collect();
    let hot_label = hot.map(|h| inputs[usize::from(h)].label());
    let name = |s: String| {
        if Some(&s) == hot_label.as_ref() {
            HOT_KEY.to_owned()
        } else {
            s
        }
    };
    let groups = plates::sorted_groups(&md1.descriptor)?;
    plates::check_bindings(
        &slots,
        &refs,
        &bindings,
        &groups,
        network,
        SeatVerb::Upgrade,
    )
    .map_err(|e| match e {
        Error::RuleSeatsDifferently { seat, bound, rule } => with_remedy(
            Error::RuleSeatsDifferently {
                seat,
                bound: name(bound),
                rule: name(rule),
            },
            no_fingerprints,
        ),
        Error::BindingNotSatisfying {
            seat,
            bound,
            why,
            tail,
        } => minted(Error::BindingNotSatisfying {
            seat,
            bound: name(bound),
            why,
            tail,
        }),
        e => minted(e),
    })?;
    Ok(())
}

/// The hot seat against the md1 (spec §7 `upgrade`: "any other `@1`
/// fails the (0, 0) decode check", errata E48): the key of the child the
/// search took must be the md1's xpub for that seat, when the md1 keys it,
/// and the child's master fingerprint the one the md1 declares, when it
/// declares one other than 00000000; a seat the md1 neither keys nor
/// fingerprints is left to the witness. Where the md1 keys the seat with
/// the child's key, the key proves the child: a derived child's G is
/// refused with §5c's text and \<the md route\> (kept), a record's G, which
/// its key does not prove, with the seat-key pointer; where the md1 does
/// not key it, the "check `--hot-child`" advice (or the record's) ends with
/// the pointer (spec §7 `upgrade` *The hot seat against the md1*; spec fold
/// "Seat advice simplified", review r265 I-2, r266 I-2).
pub fn hot_seat_check(
    up: &UpgradeIn,
    i: u8,
    have: Fingerprint,
    xpub: &Xpub,
    c: &mr_codec::history::ChildRef,
    record: bool,
    network: Network,
) -> Result<(), Failure> {
    let l = mr_codec::header::letter_char(c.parent);
    let who = format!("hot child {} of seed {l}", c.child_text());
    // From a public record (§9 Q43, r177 M-4) the advice names the record.
    let fix = if record {
        format!(
            "`upgrade` keeps the md1's keys, so the hot child must be the one the md1's wallet holds (check that `--hot-record` and `--hot-key` are of the child the md1's wallet holds, made on seed {l}'s signer with its passphrase)"
        )
    } else {
        format!(
            "`upgrade` keeps the md1's keys, so the hot child must be the one the md1's wallet holds (check `--hot-child`, the history inputs and seed {l}'s passphrase)"
        )
    };
    let keyed = up.md1.keyed_xpub(i);
    if let Some(x) = keyed {
        if !same_key(&x, xpub) {
            return Err(Failure::invalid(format!(
                "`@{i}`, the hot seat: the md1 card carries this seat's xpub, and it is not {who}'s key at this seat's path: {fix}"
            )));
        }
    }
    let Some(fp) = up.md1.fingerprint(i) else {
        return Ok(());
    };
    if fp.to_bytes() == [0; 4] || fp == have {
        return Ok(());
    }
    let pointer = mr_codec::error::SEAT_KEY_POINTER;
    if keyed.is_none() {
        return Err(Failure::invalid(format!(
            "`@{i}`, the hot seat: the md1 card declares master fingerprint {fp}, and {who} has {have}: {fix}; {pointer}"
        )));
    }
    if record {
        return Err(Failure::invalid(format!(
            "seat @{i}, the hot seat: the records of {who}, whose key is the md1's, carry master fingerprint {have}, but the md1 card declares {fp} for it: {pointer}"
        )));
    }
    let zero = Fingerprint::from([0u8; 4]);
    let fps: Vec<Fingerprint> = (0..up.md1.n())
        .map(|k| {
            if k == i {
                have
            } else {
                up.md1.fingerprint(k).unwrap_or(zero)
            }
        })
        .collect();
    Err(Failure::invalid(format!(
        "seat @{i}, the hot seat: {who}, which derives its key, has master fingerprint {have}, but the md1 card declares {fp} for it: the md1 was encoded with a wrong one, and signers match keys by master fingerprint, so a card declaring {fp} would fail at every signer: re-encode it, giving {have} for seat @{i} and every other seat its declared fingerprint: {}",
        upgrade::md_route(&up.md1.keyed, &fps, &up.md1.paths, network)
    )))
}

/// Whether two xpubs are one key (its public key and chain code; depth and
/// parent fingerprint are not part of an md1's Pubkeys TLV).
pub fn same_key(a: &Xpub, b: &Xpub) -> bool {
    a.public_key == b.public_key && a.chain_code == b.chain_code
}

/// The (0, 0) proof and its prints (spec §7 `upgrade`), before any line
/// of the card is printed: member (0, 0) decodes to the md1's descriptor,
/// the witness (or, on a fully keyed md1, the md1's own addresses) shows
/// the rule's seating and no other fingerprint for a seat's key (`proven`:
/// the seats whose fingerprint a seed proves), and P equals the md1's bits
/// or the difference is said. Returns the lines and the warnings.
pub fn proof(
    up: &UpgradeIn,
    c: &Card,
    xpubs: &[Xpub],
    labels: &[String],
    proven: &[bool],
    fingerprints_added: bool,
    network: Network,
) -> Result<(Vec<String>, Vec<String>), Failure> {
    let mut warnings = Vec::new();
    let zz: ZeroZero = upgrade::check_00(&up.md1.descriptor, c, fingerprints_added)?;
    let mut out = vec![format!(
        "(0, 0) check: member (0, 0) decodes to the md1 card's descriptor, template id {}",
        zz.template_id
    )];
    out.push(if zz.md1_policy_id == zz.card_policy_id {
        format!("policy id: {}, unchanged", zz.card_policy_id)
    } else {
        format!(
            "policy id: {} on the md1 card, {} on this card (the Fingerprints TLV added; no address changes)",
            zz.md1_policy_id, zz.card_policy_id
        )
    });
    if up.md1.fully_keyed() {
        upgrade::reproduce_addresses(&up.md1.descriptor, c, xpubs, network)?;
        out.push(
            "member (0, 0) derives the md1 card's own addresses (receive and change, index 0)"
                .to_owned(),
        );
    }
    if let Some(w) = &up.witness {
        upgrade::check_witness(c, xpubs, labels, &up.md1, w, network)?;
        let fps = upgrade::check_witness_fingerprints(c, xpubs, proven, &up.md1, w)?;
        let flag = w.name();
        out.push(format!(
            "witness: {flag} shows member (0, 0) under the seating rule's bindings"
        ));
        for (i, f) in &fps.unchecked {
            out.push(format!(
                "seat @{i}: master fingerprint {f} was not checked: the witness ({flag}) shows none for this key, so only the check by the seat's holder can find a wrong one"
            ));
        }
        for (i, f, g) in &fps.disproved {
            warnings.push(format!(
                "seat @{i}: the witness ({flag}) gives master fingerprint {g} for its key, but the seeds given here show that it is {f}, as this card declares: the wallet that gave the witness holds a wrong one, and a signer finds its key by it; correct it there"
            ));
        }
    }
    let why = upgrade::p_differs(&up.input, &up.md1, fingerprints_added);
    out.push(if why.is_empty() {
        "P equals the md1 card's payload bits".to_owned()
    } else {
        format!(
            "P differs from the md1 card's payload bits: {}",
            why.join("; ")
        )
    });
    Ok((out, warnings))
}

/// Spec §7 `upgrade` (r21 M4): printed when `upgrade` adds the
/// Fingerprints TLV.
pub const REMINT: &str = "re-mint every mk1 plate with its origin fingerprint: this card declares fingerprints, and a plate without one fails `verify --keys` (§4)";

/// [`REMINT`] when every key given is an mk1 plate that carries its own
/// origin fingerprint (errata E53 nit, journey J5 N-3; Minors review r1,
/// M7: a record is not evidence of a plate).
pub const REMINT_KEYED: &str = "this card now declares fingerprints (the md1 declared none) and every key given is an mk1 plate that carries its own: those plates verify";

/// What the exact sweep names (spec §6, §7a; review M13b m-6): the minted
/// card's strings, the network, and whether the card has a seat it does
/// not key.
pub struct SweepCard<'a> {
    /// The card's strings.
    pub strings: &'a [String],
    /// The network.
    pub network: Network,
    /// A seat the card's Pubkeys TLV does not key: `address` and `member`
    /// then need the keys (errata E48 (b)).
    pub unkeyed: bool,
    /// The `--seat-check <id>:@<i>=sc:<x>` flags of the untied-possible
    /// seats the run's own seeds do not fill (spec §6, journeys r6 R6-1).
    pub checks: Vec<String>,
    /// Whether the run was given seeds: the lines add `--seeds SEEDS`.
    pub seeds: bool,
    /// The unkeyed seats the run's seeds fill that the card gives no
    /// fingerprint other than `00000000`: one `"SEAT_RECORD_n"` each.
    pub records: usize,
}

/// Spec §6: `upgrade` prints (0, 0)'s deadlines with dates and, when one is
/// before the tip or less than `--min-lead` after it (r51 M-1), says that
/// every coin at (0, 0) is spendable by the heir path, and prints the
/// exact sweep (§7a): the minted card, the tip given and `--network`, with
/// the receiving epoch `E` and the index `I` left to the user, and the keys
/// `MK1_PLATES` too when the card has a seat it does not
/// key (a fully keyed card needs none, errata E48 (b)); step (3) is `--as
/// descriptor` (E48 (c)). The card is issued all the same (review M13b
/// m-6; errata E48 (10)). `min_lead` is the lead in force, in days (errata
/// E48 wording).
pub fn deadline_lines(
    ev: &mr_codec::eval::Evaluator,
    tip: mr_codec::eval::Tip,
    min_lead: u32,
    card: &SweepCard,
) -> Result<Vec<String>, Failure> {
    let lead = mr_codec::eval::Lead::from_days(min_lead);
    let v = mr_codec::guard::deadline_verdict(ev, 0, 0, tip, lead, false)?;
    let mut out = Vec::new();
    let sweep = upgrade::sweep_00(ev, tip, lead)?;
    if v.lines.is_empty() {
        out.push("(0, 0) deadlines: none (member (0, 0) has no absolute lock)".to_owned());
    } else {
        out.push("(0, 0) deadlines:".to_owned());
        // A height deadline at the tip counts as past (errata E48 (a)): the
        // guardrail's "already past" would contradict the sweep message below
        // (errata E52 R2-50, E90), under every lead.
        let at_tip = format!(
            "deadline: height {} (",
            mr_codec::tip::fmt_int(i128::from(tip.height))
        );
        out.extend(
            v.lines
                .iter()
                .map(|l| match l.strip_suffix(": already past") {
                    Some(head) if sweep.as_deref() == Some("now") && head.starts_with(&at_tip) => {
                        format!("  {head}: past (spends in the next block)")
                    }
                    _ => format!("  {l}"),
                }),
        );
    }
    if let Some(when) = sweep {
        out.push(format!(
            "every coin at (0, 0) is spendable by the heir path {when}, and the old coordinator wallet may still receive there: sweep them into this card by §7a's steps; the card is issued all the same"
        ));
        // `--network` on every network, `main` included (E51 items 9, 10,
        // 11 choice (c), review r2-N-3); the keys by a placeholder in
        // capitals (E51 "printed placeholders in capitals", spec §6 L8128's
        // `<mk1…>`; review r2-M-1 of items 12, 15, 16).
        let on = format!("{} --network {}", card.strings.join(" "), card.network);
        let at = format!("--height {} --time {}", tip.height, tip.time);
        // Spec §6 (journeys r6 R6-1): the seeds the run was given, the
        // device records of the seats they fill that nothing on the card
        // confirms, and the `--seat-check` values.
        let seeds = if card.seeds { " --seeds -" } else { "" };
        let at_seeds = if card.seeds {
            format!(
                " (at its seeds prompt, SEEDS; {})",
                mr_codec::kits::PASSPHRASE_CLAUSE
            )
        } else {
            String::new()
        };
        let mut keys = if card.unkeyed {
            " --keys MK1_PLATES".to_owned()
        } else {
            String::new()
        };
        if card.records > 0 {
            if keys.is_empty() {
                keys.push_str(" --keys");
            }
            for n in 1..=card.records {
                keys.push_str(&format!(" \"SEAT_RECORD_{n}\""));
            }
        }
        let checks: String = card.checks.iter().flat_map(|c| [" ", c.as_str()]).collect();
        let keys = format!("{seeds}{keys}{checks}");
        out.push("the sweep (§7a):".to_owned());
        out.push(format!(
            "  (1) `mr current {on} {at} --lead {min_lead} --slot 0 --min-lead {min_lead}` gives the receiving epoch E"
        ));
        out.push(format!(
            "  (2) `mr address {on} --epoch E --slot 0 --index I {at}{keys}`{at_seeds} gives the destination"
        ));
        out.push(format!(
            "  (3) `mr member {on} --epoch 0 --slot 0 --for-spend --as descriptor {at}{keys}`{at_seeds} gives the source: spend every coin at (0, 0) to the destination"
        ));
        if card.records > 0 {
            out.push("  SEAT_RECORD_1 and so on: the device record of each unkeyed seat your seeds fill that the card gives no fingerprint other than `00000000`, which confirms it (§5c)".to_owned());
        }
    }
    Ok(out)
}
