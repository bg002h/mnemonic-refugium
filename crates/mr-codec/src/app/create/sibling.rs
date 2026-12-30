//! `create`'s sibling question (spec §4 "One `mr1` card per key set",
//! "Order of a move", §7 `create`): the cards given with `--sibling` and
//! `--bundle-card`, each with the `--sibling-keys` given after it; the
//! collision test, the set-id refusal, the order of a move, the
//! history-sibling print and the letter-reuse warnings.

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;
use mr_codec::Network;
use mr_codec::card::Card;
use mr_codec::header::{BundleEntry, CardLink, letter_char};
use mr_codec::plates;
use mr_codec::seating::{CreateSeat, SeatingCard};
use mr_codec::seeds::SeedSet;

use super::CreateRequest;
use crate::app::common::{Failure, Report, read_card_any_network};

/// One given card.
pub struct Given {
    /// `--sibling` or `--bundle-card`.
    pub flag: &'static str,
    /// The decoded `mr1` card (`None` for an md1).
    pub card: Option<Card>,
    /// How the prints name it: `set <id>` or `md1 <policy id prefix>`.
    pub name: String,
    /// The set id (hex) of an `mr1` card.
    pub set_id: Option<String>,
    /// Each seat's letter (an `mr1` card's seat map).
    pub letters: Option<Vec<u8>>,
    /// Each seat's declared master fingerprint.
    pub fps: Vec<Option<Fingerprint>>,
    /// Each seat's origin path.
    pub paths: Vec<DerivationPath>,
    /// Each seat's xpub: `--sibling-keys`, else the card's Pubkeys TLV.
    /// Every seat at a path is keyed when the path's keys filled its
    /// undistinguished seats, the seat each took left undecided
    /// (`undecided`).
    pub xpubs: Vec<Option<Xpub>>,
    /// Each seat's identified key, the one source of every per-seat reader
    /// (the hot/cold guardrail and parent confirmation through
    /// [`mr_codec::history::HistoryCard`], the letter warnings, the
    /// cross-card-impossible print): its `--sibling-keys` key identified
    /// with it, else the card's own Pubkeys TLV key for it, which is
    /// identified with its seat by construction (review M13b r7 I-1);
    /// `None` for a seat whose key is unknown or undecided (review M13b r5
    /// m-1: the per-seat readers read only identified keys; the keys that
    /// filled a path's undistinguished seats are [`Given::candidates`]).
    pub identified_keys: Vec<Option<Xpub>>,
    /// Whether seat j's key was given by `--sibling-keys` for one of the
    /// undistinguished seats of its path, not identified as seat j's.
    pub undecided: Vec<bool>,
    /// The xpubs of the card's Pubkeys TLV alone, by seat.
    pub tlv: Vec<Option<Xpub>>,
    /// The master fingerprint of each seat's identified `--sibling-keys`
    /// key, when it carries one (`00000000` is none).
    pub key_fps: Vec<Option<Fingerprint>>,
    /// Each seat's identified `--sibling-keys` key's position among this
    /// card's values, from 0 (T10's order, spec §5e *T10*).
    pub key_order: Vec<Option<usize>>,
    /// Its bundle entry (kind 0 or 1).
    pub entry: BundleEntry,
    /// An md1 card's decoded payload (`upgrade` sets aside the md1 it
    /// upgrades, spec §7).
    pub md1: Option<Descriptor>,
}

impl Given {
    /// Each seat's candidate keys for the hot-child history (review M13b r6
    /// I-1): for a seat whose `--sibling-keys` key is undecided, the keys
    /// that filled its path's undistinguished seats; empty otherwise.
    pub fn candidates(&self) -> Vec<Vec<Xpub>> {
        (0..self.paths.len())
            .map(|j| {
                if !self.undecided[j] {
                    return Vec::new();
                }
                (0..self.paths.len())
                    .filter(|&k| self.undecided[k] && self.paths[k] == self.paths[j])
                    .filter_map(|k| self.xpubs[k])
                    .collect()
            })
            .collect()
    }

    /// Whether it shares an origin path with the new card's seats.
    pub fn shares_paths(&self, seats: &[CreateSeat]) -> bool {
        self.paths
            .iter()
            .any(|p| seats.iter().any(|s| s.path == *p))
    }
}

fn md1_id(d: &Descriptor) -> Result<[u8; 16], Failure> {
    let e = |e: md_codec::Error| {
        Failure::invalid(format!(
            "md1: {}",
            crate::app::common::quiet_chars(&e.to_string())
        ))
    };
    Ok(if d.is_wallet_policy() {
        *md_codec::compute_wallet_policy_id(d).map_err(e)?.as_bytes()
    } else {
        *md_codec::identity::compute_wallet_descriptor_template_id(d)
            .map_err(e)?
            .as_bytes()
    })
}

fn same_key(a: &Xpub, b: &Xpub) -> bool {
    a.public_key == b.public_key && a.chain_code == b.chain_code
}

/// Where the `--sibling-keys` of one given card went ([`seat_keys`]).
struct Seated {
    /// Each seat's key, every placement included.
    placed: Vec<Option<Xpub>>,
    /// Whether seat j's key was identified as seat j's (bound, its Pubkeys
    /// TLV key, its declared fingerprint, or the one open seat left);
    /// `false` for the keys that fill the undistinguished seats of a path.
    identified: Vec<bool>,
    /// The master fingerprint of the key identified with seat j, when it
    /// carries one other than `00000000` (spec §5c check (f), §9 Q43: "each
    /// `--sibling-keys` record once seating has bound it to a seat").
    fps: Vec<Option<Fingerprint>>,
    /// The position of the key identified with seat j among the card's
    /// values, from 0.
    order: Vec<Option<usize>>,
}

/// A master fingerprint that decides something: not absent, not
/// `00000000`, which the build reads as no fingerprint (review M13b r5
/// I-1, reading A; r6 I-2: the collision test, the letter-reuse warnings
/// and the history readers read it so too). A build reading for the spec
/// thread beside E29, whose "a record whose origin fingerprint is
/// `00000000` carries that fingerprint, not none" governs what a card
/// declares, not what these tests read.
pub fn real(f: Option<Fingerprint>) -> Option<Fingerprint> {
    f.filter(|f| *f != Fingerprint::default())
}

/// Seats as a refusal lists them: "@0", "@0 or @1", "@0, @1 or @2" (with
/// `word` "or" or "and").
pub fn seat_list(seats: &[usize], word: &str) -> String {
    let at: Vec<String> = seats.iter().map(|j| format!("@{j}")).collect();
    match at.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {word} {last}", rest.join(", ")),
    }
}

/// The tail of the refusal of a key that contradicts a Pubkeys TLV key.
const TLV_TAIL: &str = "a `--sibling-keys` key must be the card's own key for its seat";

/// The seat of each `--sibling-keys` key given for the card `label`
/// (review M13b r4 I-1, r5 I-1; errata E47, E48 (6)). A key goes only to a
/// seat it is identified with:
///
/// - `@i=<key>` binds seat i, whose origin path must be the key's;
/// - an unbound key goes to the seat at its path whose Pubkeys TLV key it
///   is, else the one open seat there whose declared master fingerprint it
///   carries, else, once those are placed, the one open seat left at its
///   path that it may be (an open seat has no key yet and no Pubkeys TLV
///   key, and declares no other fingerprint than the key's);
/// - unbound keys that may each be the key of several open seats at their
///   path fill those seats only when they fill every seat that one of them
///   may be, each key a seat of its own (the seats are then keyed but not
///   identified; an open seat that none of them may be stays unknown);
///   fewer keys are refused as undecidable (give every key of that path,
///   or bind each), and keys that cannot each take a seat of their own
///   among those seats are refused as not all that card's (review M13b r6
///   m-1).
///
/// Refused: a key given twice; a seat the card lacks; a key whose master
/// fingerprint is not the one the card declares for its seat, or matches
/// no open seat's at its path (`00000000` decides nothing); a key that
/// contradicts the card's Pubkeys TLV key for its seat; more keys at a
/// path than the card has seats there. A refusal names keys by their
/// positions, seats by number and paths, never a key's text nor a
/// fingerprint.
fn seat_keys(
    label: &str,
    values: &[String],
    paths: &[DerivationPath],
    fps: &[Option<Fingerprint>],
    tlv: &[Option<Xpub>],
    r: &mut Report,
) -> Result<Seated, Failure> {
    let flag = "`--sibling-keys`";
    let ks = crate::app::keys::read("--sibling-keys", values, None, r)?;
    for (b, key) in ks.inputs.iter().enumerate() {
        if let Some(a) = ks.inputs[..b].iter().find(|a| same_key(&a.xpub, &key.xpub)) {
            return Err(Failure::invalid(format!(
                "{flag}: {} is {} again on {label}: give each seat's key once",
                key.label(),
                a.label()
            )));
        }
    }
    let n = paths.len();
    let mut out: Vec<Option<Xpub>> = vec![None; n];
    let mut by: Vec<Option<String>> = vec![None; n];
    let mut identified = vec![false; n];
    for (&seat, &position) in &ks.bindings {
        let key = &ks.inputs[position - 1];
        let i = usize::from(seat);
        let Some(path) = paths.get(i) else {
            return Err(Failure::invalid(format!(
                "{flag} `@{seat}={}`: {label} has no seat @{seat} (its seats are @0 to @{})",
                key.label(),
                n.saturating_sub(1)
            )));
        };
        if key.path != *path {
            return Err(Failure::invalid(format!(
                "{flag} `@{seat}={}` on {label}: its path is {}, seat @{seat}'s {}",
                key.label(),
                plates::show_path(&key.path),
                plates::show_path(path)
            )));
        }
        if tlv[i].is_some_and(|t| !same_key(&t, &key.xpub)) {
            return Err(Failure::invalid(format!(
                "{flag} `@{seat}={}` on {label}: {label} keys seat @{seat} in its Pubkeys TLV with another key: {TLV_TAIL}",
                key.label()
            )));
        }
        if let (Some(k), Some(d)) = (real(key.fingerprint), real(fps[i])) {
            if k != d {
                return Err(Failure::invalid(format!(
                    "{flag} `@{seat}={}` on {label}: it carries another master fingerprint than {label} declares for seat @{seat}",
                    key.label()
                )));
            }
        }
        out[i] = Some(key.xpub);
        by[i] = Some(key.label());
        identified[i] = true;
    }
    let too_many = |key: &plates::KeyInput, c: usize| {
        Failure::invalid(format!(
            "{flag}: {} is at {}, where {label} has {c} seat{}, each given a key already: give at most one key per seat",
            key.label(),
            plates::show_path(&key.path),
            if c == 1 { "" } else { "s" }
        ))
    };
    let bound: Vec<usize> = ks.bindings.values().copied().collect();
    // The seats of a path, a key's pass 1: its TLV seat, else its declared
    // fingerprint's seat.
    let mut pending: Vec<&plates::KeyInput> = Vec::new();
    for key in ks.inputs.iter().filter(|k| !bound.contains(&k.position)) {
        let at: Vec<usize> = (0..n).filter(|&j| paths[j] == key.path).collect();
        if at.is_empty() {
            return Err(Failure::invalid(format!(
                "{flag}: {} is at {}, which is no seat's origin path on {label}",
                key.label(),
                plates::show_path(&key.path)
            )));
        }
        if at.iter().all(|&j| out[j].is_some()) {
            return Err(too_many(key, at.len()));
        }
        if let Some(&j) = at
            .iter()
            .find(|&&j| out[j].is_none() && tlv[j].is_some_and(|x| same_key(&x, &key.xpub)))
        {
            out[j] = Some(key.xpub);
            by[j] = Some(key.label());
            identified[j] = true;
            continue;
        }
        let Some(k) = real(key.fingerprint) else {
            pending.push(key);
            continue;
        };
        let theirs: Vec<usize> = at
            .iter()
            .copied()
            .filter(|&j| real(fps[j]) == Some(k))
            .collect();
        let open: Vec<usize> = theirs
            .iter()
            .copied()
            .filter(|&j| out[j].is_none())
            .collect();
        match (theirs.first(), &open[..]) {
            (None, _) => pending.push(key),
            (Some(&j), []) => {
                return Err(Failure::invalid(format!(
                    "{flag}: {} carries the master fingerprint {label} declares for seat @{j}, which was given {}: give each seat's key once",
                    key.label(),
                    by[j].clone().unwrap_or_default()
                )));
            }
            (Some(_), &[j]) => {
                if tlv[j].is_some() {
                    return Err(Failure::invalid(format!(
                        "{flag}: {} carries the master fingerprint {label} declares for seat @{j}, which {label} keys in its Pubkeys TLV with another key: {TLV_TAIL}",
                        key.label()
                    )));
                }
                out[j] = Some(key.xpub);
                by[j] = Some(key.label());
                identified[j] = true;
            }
            (Some(_), _) => pending.push(key),
        }
    }
    // Pass 2: the open seats each pending key may be.
    let may = |key: &plates::KeyInput, out: &[Option<Xpub>]| -> Vec<usize> {
        (0..n)
            .filter(|&j| {
                paths[j] == key.path
                    && out[j].is_none()
                    && tlv[j].is_none()
                    && match (real(key.fingerprint), real(fps[j])) {
                        (Some(a), Some(b)) => a == b,
                        _ => true,
                    }
            })
            .collect()
    };
    loop {
        let mut placed = false;
        let mut k = 0;
        while k < pending.len() {
            let key = pending[k];
            let can = may(key, &out);
            match can[..] {
                [] => {
                    let at: Vec<usize> = (0..n)
                        .filter(|&j| paths[j] == key.path && out[j].is_none())
                        .collect();
                    let tlv_at: Vec<usize> =
                        at.iter().copied().filter(|&j| tlv[j].is_some()).collect();
                    return Err(if !tlv_at.is_empty() {
                        Failure::invalid(format!(
                            "{flag}: {} at {}: {label} keys seat {} there in its Pubkeys TLV with another key, and no other seat there is open: {TLV_TAIL}",
                            key.label(),
                            plates::show_path(&key.path),
                            seat_list(&tlv_at, "and")
                        ))
                    } else if !at.is_empty() {
                        Failure::invalid(format!(
                            "{flag}: {} at {} carries a master fingerprint that {label} declares for no open seat there: it is not that card's key",
                            key.label(),
                            plates::show_path(&key.path)
                        ))
                    } else {
                        too_many(key, (0..n).filter(|&j| paths[j] == key.path).count())
                    });
                }
                [j] => {
                    out[j] = Some(key.xpub);
                    by[j] = Some(key.label());
                    identified[j] = true;
                    pending.remove(k);
                    placed = true;
                }
                _ => k += 1,
            }
        }
        if !placed {
            break;
        }
    }
    // What is left may each be several open seats' keys: they must fill
    // every open seat at their path (reading C).
    let mut left: Vec<&DerivationPath> = Vec::new();
    for key in &pending {
        if !left.contains(&&key.path) {
            left.push(&key.path);
        }
    }
    for path in left {
        let keys: Vec<&plates::KeyInput> = pending
            .iter()
            .copied()
            .filter(|k| k.path == *path)
            .collect();
        let all_open = (0..n)
            .filter(|&j| paths[j] == *path && out[j].is_none() && tlv[j].is_none())
            .count();
        if keys.len() > all_open {
            let c = (0..n).filter(|&j| paths[j] == *path).count();
            return Err(too_many(keys[all_open], c));
        }
        // The open seats one of these keys may be (review M13b r6 m-1): an
        // open seat that declares a fingerprint none of them carries is not
        // among them, and stays unknown.
        let mut open: Vec<usize> = keys.iter().flat_map(|k| may(k, &out)).collect();
        open.sort_unstable();
        open.dedup();
        if keys.len() < open.len() {
            return Err(Failure::invalid(format!(
                "{flag}: {} at {} may be the key of seat {} of {label}: neither a Pubkeys TLV key nor a master fingerprint it carries tells which; give every key of that path, or {}",
                keys[0].label(),
                plates::show_path(path),
                seat_list(&open, "or"),
                mr_codec::error::SEAT_KEY_POINTER
            )));
        }
        let options: Vec<Vec<usize>> = keys.iter().map(|k| may(k, &out)).collect();
        // A guard (review M13b r7 n-3): fewer keys are refused just above,
        // and more have no perfect matching, so the length filter never
        // decides today; it keeps "every open seat filled" explicit.
        let Some(m) = matching(&options).filter(|_| keys.len() == open.len()) else {
            let labels: Vec<String> = keys.iter().map(|k| k.label()).collect();
            let labels = match labels.split_last() {
                Some((last, rest)) if !rest.is_empty() => {
                    format!("{} and {last}", rest.join(", "))
                }
                _ => labels.concat(),
            };
            return Err(Failure::invalid(format!(
                "{flag}: {labels} at {} cannot each be the key of a seat of their own on {label}: they may be the keys of seat {} only (a seat that declares a master fingerprint takes only a key that carries it); one of them is not that card's key",
                plates::show_path(path),
                seat_list(&open, "or")
            )));
        };
        for (key, j) in keys.iter().zip(m) {
            out[j] = Some(key.xpub);
        }
    }
    let fps = (0..n)
        .map(|j| {
            let x = out[j].filter(|_| identified[j])?;
            ks.inputs
                .iter()
                .find(|k| same_key(&k.xpub, &x))
                .and_then(|k| real(k.fingerprint))
        })
        .collect();
    let order = (0..n)
        .map(|j| {
            let x = out[j].filter(|_| identified[j])?;
            ks.inputs.iter().position(|k| same_key(&k.xpub, &x))
        })
        .collect();
    Ok(Seated {
        placed: out,
        identified,
        fps,
        order,
    })
}

/// A perfect matching of keys to seats, key k taking one of `options[k]`
/// and no seat taken twice (augmenting paths), or `None`.
fn matching(options: &[Vec<usize>]) -> Option<Vec<usize>> {
    fn grow(
        k: usize,
        options: &[Vec<usize>],
        seen: &mut Vec<usize>,
        owner: &mut Vec<(usize, usize)>,
    ) -> bool {
        for &j in &options[k] {
            if seen.contains(&j) {
                continue;
            }
            seen.push(j);
            let held = owner.iter().position(|&(s, _)| s == j);
            let free = match held {
                None => true,
                Some(h) => {
                    let other = owner[h].1;
                    grow(other, options, seen, owner)
                }
            };
            if free {
                owner.retain(|&(s, _)| s != j);
                owner.push((j, k));
                return true;
            }
        }
        false
    }
    let mut owner: Vec<(usize, usize)> = Vec::new();
    for k in 0..options.len() {
        let mut seen = Vec::new();
        if !grow(k, options, &mut seen, &mut owner) {
            return None;
        }
    }
    (0..options.len())
        .map(|k| owner.iter().find(|&&(_, o)| o == k).map(|&(s, _)| s))
        .collect()
}

/// Reads one card value (its strings separated by spaces) and the keys
/// given after it.
pub(crate) fn read_one(
    flag: &'static str,
    k: usize,
    text: &str,
    keys: &[String],
    network: Network,
    r: &mut Report,
) -> Result<Given, Failure> {
    let is_md1 = text
        .trim_start()
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("md1"));
    // An md1 card's strings are separated by spaces; an `mr1` card's value
    // is read as the positional card is, a string typed in groups being one
    // string (review JF6 s55 r2-A M-1).
    let strings: Vec<String> = if is_md1 {
        text.split_whitespace().map(str::to_owned).collect()
    } else {
        crate::app::common::card_value_strings(text)
    };
    let label = crate::app::common::nth(flag, k + 1);
    let (card, d) = if is_md1 {
        let parts: Vec<&str> = strings.iter().map(String::as_str).collect();
        let decoded = match parts[..] {
            [one] => md_codec::decode_md1_string(one),
            _ => md_codec::chunk::reassemble(&parts),
        };
        let d = decoded.map_err(|e| {
            Failure::invalid(format!(
                "{label}: cannot read this md1 card: {}",
                crate::app::common::quiet_chars(&e.to_string())
            ))
        })?;
        (None, d)
    } else {
        let c = read_card_any_network(&strings, network)
            .map_err(|f| Failure::invalid(format!("{label}: {}", f.message)))?;
        let d = c.descriptor().clone();
        (Some(c), d)
    };
    // An mr1 card's seats are every card seat of every shape (plan D3, O5):
    // its seating view; an md1's are its own.
    let sc = match &card {
        Some(c) => SeatingCard {
            hot: None,
            named: Default::default(),
            network_given: crate::app::common::network_given(),
            rerun: crate::app::common::rerun_form(),
            ..SeatingCard::of(c, network)
        },
        None => SeatingCard {
            descriptor: d.clone(),
            letters: Vec::new(),
            hot: None,
            named: Default::default(),
            network,
            set_id: [0; 8],
            network_given: crate::app::common::network_given(),
            rerun: crate::app::common::rerun_form(),
            seats: mr_codec::card::CardSeats::of_descriptor(&d)?,
            more_shapes: Vec::new(),
            shape0_seats: None,
            chain: Default::default(),
        },
    };
    let paths = sc.paths()?;
    let n = paths.len();
    let fps: Vec<Option<Fingerprint>> = (0..n).map(|i| sc.fingerprint(i as u8)).collect();
    let tlv: Vec<Option<Xpub>> = (0..n).map(|i| sc.keyed_xpub(i as u8)).collect();
    let seated = if keys.is_empty() {
        Seated {
            placed: vec![None; n],
            identified: vec![false; n],
            fps: vec![None; n],
            order: vec![None; n],
        }
    } else {
        seat_keys(&label, keys, &paths, &fps, &tlv, r)?
    };
    let xpubs = (0..n).map(|i| seated.placed[i].or(tlv[i])).collect();
    // A `--sibling-keys` key identified with seat i equals its TLV key, if
    // any (a contradicting key is refused above).
    let identified_keys: Vec<Option<Xpub>> = (0..n)
        .map(|i| seated.placed[i].filter(|_| seated.identified[i]).or(tlv[i]))
        .collect();
    let undecided: Vec<bool> = (0..n)
        .map(|i| seated.placed[i].is_some() && !seated.identified[i])
        .collect();
    let (name, set_id, entry) = match &card {
        Some(c) => {
            let id = c.set_id();
            (
                format!("set {}", id.to_hex()),
                Some(id.to_hex()),
                BundleEntry::Card {
                    set_id_prefix: id.prefix32(),
                },
            )
        }
        None => {
            let id = md1_id(&d)?;
            let prefix = u32::from_be_bytes([id[0], id[1], id[2], id[3]]);
            (
                format!("md1 {prefix:08x}"),
                None,
                BundleEntry::Md1 {
                    policy_id_prefix: prefix,
                },
            )
        }
    };
    let md1 = card.is_none().then_some(d);
    Ok(Given {
        flag,
        letters: card.as_ref().map(|c| c.seat_letters.clone()),
        card,
        name,
        set_id,
        fps,
        paths,
        xpubs,
        identified_keys,
        undecided,
        tlv,
        key_fps: seated.fps,
        key_order: seated.order,
        entry,
        md1,
    })
}

/// Whether given card `g` may be the md1 card being upgraded: an md1 of
/// the same template (template id) and the same resolved origin paths
/// `paths`. Its bundle entry is left out of the early count, and counted
/// again once [`set_aside_upgraded`] has decided (review M13b r2 m-1).
pub fn may_be_upgraded_md1(g: &Given, md1: &Descriptor, paths: &[DerivationPath]) -> bool {
    let Some(d) = &g.md1 else {
        return false;
    };
    let tid = |d: &Descriptor| {
        md_codec::identity::compute_wallet_descriptor_template_id(d)
            .ok()
            .map(|t| *t.as_bytes())
    };
    tid(d).is_some() && tid(d) == tid(md1) && g.paths == paths
}

/// How a given card is the md1 card being upgraded ([`upgraded_md1`]).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Upgraded {
    /// Every seat's key is known and is that seat's: the md1 itself.
    Is,
    /// Its payload is the md1's and no key known for it differs, but a
    /// seat's key is unknown: nothing tells it from another wallet on the
    /// same template and paths (review M13b r3 n-2).
    SamePayload,
    /// It would be set aside, but its `--sibling-keys` fill, unbound,
    /// these seats at one origin path, which its payload does not tell
    /// apart ([`undecided_alike`]): refused (review M13b r10 I-1).
    Undecided(Vec<usize>),
}

/// Whether given card `g` is the md1 card being upgraded (spec §7
/// `upgrade`: "The md1 being upgraded is not its own sibling"; review M13b
/// m-2, r2 I-2, r3 I-1, r9 I-1): the same descriptor, and every key
/// identified with a seat equal to that seat's key. It is the md1 itself
/// (`Is`) when it is an md1 of the same template and origin paths, every
/// seat's key is known and none differs from its seat's
/// ([`keys_agree`]), no declared fingerprint differs, and either every key
/// is identified with its seat or its decoded payload is the md1's (the
/// md1 itself, or a keyed copy). It has the md1's payload (`SamePayload`)
/// when its decoded payload is the md1's and no key known for it differs
/// (the md1 given back, or another wallet nothing tells apart). Any other
/// given md1 is not set aside: the collision test and the hot/cold
/// guardrail read it. The keys that filled a path's undistinguished seats
/// cannot be told apart by seat, so they are compared with that path's
/// open seats as a multiset (review M13b r4 I-1), and are trusted only on
/// a card whose payload is the md1's: a card of another payload whose
/// keys lie in other seats is a mirror wallet (review M13b r9 I-1). Even
/// there they are trusted only where the payload's declared fingerprints
/// tell those seats apart: otherwise the card is byte for byte another
/// wallet's with those keys in other seats, and it is `Undecided`
/// (review M13b r10 I-1).
fn upgraded_md1(g: &Given, md1: &Descriptor, seats: &[CreateSeat]) -> Option<Upgraded> {
    let paths: Vec<DerivationPath> = seats.iter().map(|s| s.path.clone()).collect();
    let n = seats.len();
    if g.fps.len() != n || g.xpubs.len() != n || g.paths.len() != n {
        return None;
    }
    let agrees = keys_agree(g, seats);
    let same_payload = g.md1.as_ref() == Some(md1);
    let keyed_copy = may_be_upgraded_md1(g, md1, &paths)
        && agrees
        && g.xpubs.iter().all(Option::is_some)
        && (same_payload || !g.undecided.iter().any(|u| *u))
        && seats
            .iter()
            .enumerate()
            .all(|(i, s)| match (g.fps[i], s.fingerprint) {
                (Some(a), Some(b)) => a == b,
                _ => true,
            });
    let how = if keyed_copy {
        Upgraded::Is
    } else if same_payload && agrees {
        Upgraded::SamePayload
    } else {
        return None;
    };
    Some(match undecided_alike(g) {
        Some(group) => Upgraded::Undecided(group),
        None => how,
    })
}

/// The first group of two or more seats at one origin path that given
/// card `g`'s `--sibling-keys` filled unbound (their seat undecided) and
/// whose payload does not tell apart: a seat without a declared
/// fingerprint, or two declaring the same one (review M13b r10 I-1). Where
/// every seat of the group declares its own fingerprint, a card with those
/// keys in other seats declares other fingerprints: another payload.
fn undecided_alike(g: &Given) -> Option<Vec<usize>> {
    let n = g.undecided.len();
    let mut done = vec![false; n];
    for i in 0..n {
        if !g.undecided[i] || done[i] {
            continue;
        }
        let group: Vec<usize> = (i..n)
            .filter(|&j| g.undecided[j] && g.paths.get(j) == g.paths.get(i))
            .collect();
        for &j in &group {
            done[j] = true;
        }
        if group.len() < 2 {
            continue;
        }
        let fps: Vec<Option<Fingerprint>> = group
            .iter()
            .map(|&j| g.fps.get(j).copied().flatten())
            .collect();
        let told = fps
            .iter()
            .enumerate()
            .all(|(a, x)| x.is_some() && fps[a + 1..].iter().all(|y| y != x));
        if !told {
            return Some(group);
        }
    }
    None
}

/// Whether no key known for given card `g` differs from its seat's
/// (review M13b r4 I-1, r9 I-1): each key identified with seat i (bound
/// `@i=`, its Pubkeys TLV key, or placed by its declared fingerprint) is
/// seat i's key, at seat i's path; the keys that filled a path's
/// undistinguished seats, whose seat cannot be told, lie as a multiset
/// within the keys of that path's seats that no identified key holds.
fn keys_agree(g: &Given, seats: &[CreateSeat]) -> bool {
    let n = seats.len();
    if g.identified_keys.len() != n || g.undecided.len() != n {
        return false;
    }
    let per_seat = (0..n).all(|i| match g.identified_keys[i] {
        Some(x) => g.paths[i] == seats[i].path && same_key(&x, &seats[i].xpub),
        None => true,
    });
    if !per_seat {
        return false;
    }
    let undecided: Vec<usize> = (0..n).filter(|&i| g.identified_keys[i].is_none()).collect();
    let mut open: Vec<(&DerivationPath, &Xpub)> = undecided
        .iter()
        .map(|&i| (&seats[i].path, &seats[i].xpub))
        .collect();
    undecided.iter().all(|&i| {
        let Some(x) = &g.xpubs[i] else {
            return true;
        };
        match open
            .iter()
            .position(|(q, y)| **q == g.paths[i] && same_key(x, y))
        {
            Some(k) => {
                open.swap_remove(k);
                true
            }
            None => false,
        }
    })
}

/// What [`set_aside_upgraded`] returns: the cards kept, the notes for
/// those set aside, and the bundle entries of those given as
/// `--bundle-card`.
pub type SetAside = (Vec<Given>, Vec<String>, Vec<BundleEntry>);

/// `upgrade` (spec §7; review M13b m-2, r3 n-2): the given cards less the
/// md1 card being upgraded ([`upgraded_md1`]), whether given as
/// `--sibling` or as `--bundle-card`; with a note for each set aside and
/// the bundle entries of those given as `--bundle-card` (the md1 is not
/// listed either). A card set aside on its payload alone is named as
/// having the md1's payload, not as the md1. A card whose unbound
/// `--sibling-keys` fill seats its payload does not tell apart is refused
/// ([`Upgraded::Undecided`], review M13b r10 I-1): nothing tells it from
/// another wallet's identical card. The note that a card "is the md1 card
/// being upgraded" is therefore said only where every key is identified
/// with its seat, or the payload's own fingerprints tell the seats of the
/// unbound keys apart (review M13b r10 m-2).
pub fn set_aside_upgraded(
    given: Vec<Given>,
    md1: &Descriptor,
    seats: &[CreateSeat],
) -> Result<SetAside, Failure> {
    let mut kept = Vec::with_capacity(given.len());
    let mut notes = Vec::new();
    let mut entries = Vec::new();
    for g in given {
        let Some(how) = upgraded_md1(&g, md1, seats) else {
            kept.push(g);
            continue;
        };
        let what = match how {
            Upgraded::Is => "it is the md1 card being upgraded, not",
            Upgraded::SamePayload => {
                "it has the same payload as the md1 being upgraded and no key known for it differs, so it is not"
            }
            Upgraded::Undecided(group) => {
                let id = g.name.strip_prefix("md1 ").unwrap_or(&g.name);
                return Err(Failure::from(mr_codec::Error::UpgradedMd1SeatsUndecided {
                    flag: g.flag.to_owned(),
                    id: id.to_owned(),
                    seats: seat_list(&group, "and"),
                    path: plates::show_path(&g.paths[group[0]]),
                }));
            }
        };
        if g.flag == "--bundle-card" {
            notes.push(format!(
                "`--bundle-card` {}: {what} its own sibling nor a bundle entry (§7): set aside",
                g.name
            ));
            entries.push(g.entry);
        } else {
            notes.push(format!(
                "`--sibling` {}: {what} its own sibling (§7): set aside",
                g.name
            ));
        }
    }
    Ok((kept, notes, entries))
}

/// `upgrade`'s re-mint (errata E52 R2-25; J5 M-2; spec §7 `upgrade`: "the
/// md1 being upgraded is not its own sibling", read for the mr1 card this
/// run mints): an owner who honestly re-mints a lost card gives the card
/// they still have as `--sibling`. A given `--sibling` whose set id and
/// digest equal those of the card being minted (`set_id`, `digest`, hex)
/// is that card, not another wallet on its keys: it is set aside with a
/// note, not refused as a collision whose remedy is to move every coin.
/// A card of another set id or digest on the same keys still collides.
pub fn set_aside_remint(
    given: Vec<Given>,
    set_id: &str,
    digest: &str,
    r: &mut Report,
) -> Vec<Given> {
    given
        .into_iter()
        .filter(|g| {
            let same = g.flag == "--sibling"
                && g.set_id.as_deref() == Some(set_id)
                && g.card
                    .as_ref()
                    .is_some_and(|c| c.digest().to_hex() == digest);
            if same {
                r.line(format!(
                    "`--sibling` {}: it is this card (same set id and digest): not its own sibling (§7): set aside",
                    g.name
                ));
            }
            !same
        })
        .collect()
}

/// Every given card, in command-line order.
pub fn read_all(
    a: &CreateRequest,
    network: Network,
    r: &mut Report,
) -> Result<Vec<Given>, Failure> {
    if a.key_owner.iter().any(Option::is_none) {
        return Err(Failure::usage(
            "`--sibling-keys` binds to the `--sibling` or `--bundle-card` before it: give the card first",
        ));
    }
    let order: Vec<(bool, usize)> = if a.card_order.is_empty() {
        // Not recorded (a library caller): siblings, then bundle cards.
        (0..a.sibling.len())
            .map(|k| (false, k))
            .chain((0..a.bundle_card.len()).map(|k| (true, k)))
            .collect()
    } else {
        a.card_order.clone()
    };
    let mut out = Vec::with_capacity(order.len());
    for (pos, (bundle, k)) in order.iter().enumerate() {
        let keys: Vec<String> = a
            .sibling_keys
            .iter()
            .zip(&a.key_owner)
            .filter(|(_, o)| **o == Some(pos))
            .map(|(v, _)| v.clone())
            .collect();
        let (flag, text) = if *bundle {
            ("--bundle-card", &a.bundle_card[*k])
        } else {
            ("--sibling", &a.sibling[*k])
        };
        out.push(read_one(flag, *k, text, &keys, network, r)?);
    }
    // Two md1 cards of one policy id on other origin paths shared one name:
    // the second and later take their paths (errata E53 nit; journey J5
    // N-4).
    let dup: Vec<bool> = (0..out.len())
        .map(|i| {
            out[i].card.is_none()
                && (0..out.len()).any(|j| {
                    j != i
                        && out[j].card.is_none()
                        && out[j].name == out[i].name
                        && out[j].paths != out[i].paths
                })
        })
        .collect();
    for i in 0..out.len() {
        if dup[i] {
            let mut paths: Vec<String> = Vec::new();
            for p in &out[i].paths {
                let t = mr_codec::plates::show_path(p);
                if !paths.contains(&t) {
                    paths.push(t);
                }
            }
            let name = format!("{} at {}", out[i].name, paths.join(", "));
            out[i].name = name;
        }
    }
    // Two different md1 cards still sharing one name (the same template id
    // and the same paths, as two keyless md1s that differ only in their
    // fingerprints do) are told apart by their place among the values of
    // their flag (errata E56 "Nits batch B"; journey J5 N2).
    let same: Vec<bool> = (0..out.len())
        .map(|i| {
            out[i].card.is_none()
                && (0..out.len()).any(|j| {
                    j != i
                        && out[j].card.is_none()
                        && out[j].name == out[i].name
                        && out[j].md1 != out[i].md1
                })
        })
        .collect();
    for i in 0..out.len() {
        if same[i] {
            let k = out[..i].iter().filter(|g| g.flag == out[i].flag).count() + 1;
            out[i].name = format!("{} (the {} value {k})", out[i].name, out[i].flag);
        }
    }
    Ok(out)
}

/// What the new card knows of a seat, for the collision test.
pub struct NewSeat<'a> {
    /// The seat.
    pub seat: &'a CreateSeat,
    /// Its letter.
    pub letter: u8,
    /// Its master fingerprint, when the card declares fingerprints.
    pub fingerprint: Option<Fingerprint>,
    /// Its card seat: its index among the card's seats, which differs from
    /// its index among the `NewSeat`s when an addendum leaves a parent seat
    /// unused (whole-diff r2 I-1).
    pub card_seat: u8,
}

/// The chain run a collision is refused on, whose remedy differs: an
/// addendum and a successor each refuse `--round` (whole-diff r1 N1, r2
/// I-1). A first card's `create` has none.
#[derive(Clone, Copy)]
pub enum RunKind<'a> {
    /// `--addendum-to`, with the card seats it adds (`ChainRun::changed`).
    Addendum {
        /// The card seats no card given has.
        new: &'a std::collections::BTreeSet<u8>,
    },
    /// `--supersedes`.
    Successor,
}

/// Spec §7 `create`: "Two cards collide when any key matches": by xpub,
/// every key known for a given card (its `--sibling-keys` and its Pubkeys
/// TLV) against every new seat, whatever seat it was given for (review
/// M13b r4 I-1); then, for every seat of it at a new seat's origin path,
/// by (fingerprint, origin path) when both declare fingerprints other than
/// `00000000`, its key known or not (an equal master fingerprint at an
/// equal path is an equal xpub; a declared `00000000` is none; review M13b
/// r5 I-1, r6 I-2); then, for a seat whose key is unknown and that is not
/// decided so, by (seed letter, origin path) when both carry seat maps;
/// otherwise refused as undecidable. A collision is refused, with no override, and
/// names the given card's seat the key is identified with, or the
/// undistinguished seats of its path (review M13b r5 m-2).
pub fn collision_check(
    seats: &[NewSeat],
    given: &[Given],
    hot_seat: Option<u8>,
    upgrade: Option<&Descriptor>,
    kind: Option<RunKind>,
) -> Result<(), Failure> {
    let md1_upgraded = upgrade;
    for g in given {
        // `upgrade`: whether this card may be a keyless copy of the md1
        // being upgraded (errata E51 item 16).
        let upgrade = upgrade.map(|md1| keyless_copy(g, md1, seats));
        // Every colliding new seat, with the first given seat it collides
        // with and how, so one refusal names them all (errata E51
        // "fix-list Minors and Nits", journey J1).
        let mut hits: Vec<(usize, usize, &str)> = Vec::new();
        // Every key known for the card, whatever seat it was given for
        // (`--sibling-keys`, and its Pubkeys TLV), against every new seat:
        // "when any key matches" (review M13b r4 I-1).
        for (i, s) in seats.iter().enumerate() {
            let hit = (0..g.paths.len()).find(|&j| {
                [g.xpubs[j], g.tlv.get(j).copied().flatten()]
                    .iter()
                    .flatten()
                    .any(|x| same_key(x, &s.seat.xpub))
            });
            if let Some(j) = hit {
                hits.push((i, j, "the same xpub"));
            }
        }
        for (i, s) in seats.iter().enumerate() {
            if hits.iter().any(|h| h.0 == i) {
                continue;
            }
            for (j, p) in g.paths.iter().enumerate() {
                if *p != s.seat.path {
                    continue;
                }
                let known = g.xpubs[j].is_some();
                // A declared `00000000` on either side is no fingerprint
                // (review M13b r5 I-1, r6 I-2): it decides nothing, and an
                // equal `00000000` pair is not the same fingerprint.
                let (a, b) = (real(s.fingerprint), real(g.fps[j]));
                let how = if a.is_some() && a == b {
                    "the same master fingerprint at the same origin path"
                } else if known || (a.is_some() && b.is_some()) {
                    continue;
                } else if let Some(ls) = &g.letters {
                    if ls.get(j) != Some(&s.letter) {
                        continue;
                    }
                    "the same seed letter at the same origin path"
                } else if hits.is_empty() {
                    return Err(Failure::invalid(format!(
                        "{}'s seat @{j} ({}) and this card's seat @{i} are both at {}: cannot tell whether these share keys; pass the sibling's keys with `--sibling-keys`",
                        g.name,
                        g.flag,
                        plates::show_path(p)
                    )));
                } else {
                    // A collision is already certain: this seat's question
                    // waits for its fix.
                    continue;
                };
                hits.push((i, j, how));
                break;
            }
        }
        if let Some(&(i, j, how)) = hits.first() {
            // A copy of the md1 being upgraded with no fingerprints, its
            // `--sibling-keys` unbound: not "one key on two cards" (errata
            // E55 R5-15 (a); journey J5 M4).
            if let Some(group) = md1_upgraded.and_then(|md1| bare_unbound_copy(g, md1, seats)) {
                let id = g.name.strip_prefix("md1 ").unwrap_or(&g.name);
                return Err(Failure::from(
                    mr_codec::Error::UpgradedMd1BareSeatsUndecided {
                        flag: g.flag.to_owned(),
                        id: id.to_owned(),
                        seats: seat_list(&group, "and"),
                        path: plates::show_path(&g.paths[group[0]]),
                    },
                ));
            }
            let mut f = collision(g, seats[i].card_seat, j, how, hot_seat, upgrade, kind);
            if hits.len() > 1 && upgrade.is_none() {
                let more: Vec<String> = hits[1..]
                    .iter()
                    .map(|h| format!("@{}", seats[h.0].card_seat))
                    .collect();
                // One seat is singular (review r1-N-1).
                let (seats, collide) = if more.len() == 1 {
                    ("seat", "collides")
                } else {
                    ("seats", "collide")
                };
                f.message.push_str(&format!(
                    "; this card's {seats} {} {collide} with it too: bump each colliding seat's round",
                    mr_codec::seeds::and_list(&more)
                ));
            }
            return Err(f);
        }
    }
    Ok(())
}

/// A warning for each given card that follows a card not given: its seats may
/// use keys that only the older card shows, and the collision test reads only
/// the cards given (spec §7 *Siblings*). `chain`: the run's chain cards.
pub fn unseen_cards(given: &[Given], chain: &[&Card], verb: &str) -> Vec<String> {
    let all: Vec<&Card> = given
        .iter()
        .filter_map(|g| g.card.as_ref())
        .chain(chain.iter().copied())
        .collect();
    let mut out: Vec<String> = Vec::new();
    for g in given {
        let what = match g.card.as_ref().and_then(|c| c.header.link.as_ref()) {
            Some(CardLink::Successor {
                pred_digest,
                pred_set_id,
            }) if !all.iter().any(|c| c.digest().as_bytes() == pred_digest) => format!(
                "this card replaced card {} (set {}), which is not given",
                crate::app::common::hex(pred_digest),
                crate::app::common::hex(pred_set_id)
            ),
            Some(CardLink::Addendum { parent_set_id, .. })
                if !all.iter().any(|c| {
                    !matches!(c.header.link, Some(CardLink::Addendum { .. }))
                        && c.set_id().as_bytes() == parent_set_id
                }) =>
            {
                format!(
                    "this card is an addendum of set {}, whose first card is not given",
                    crate::app::common::hex(parent_set_id)
                )
            }
            _ => continue,
        };
        let l = format!(
            "`{}` {}: {what}, so `{verb}` cannot see whether this card uses a key of that one again. If you have it, give it with `--sibling` too, and each card that it replaced",
            g.flag, g.name
        );
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out
}

/// Whether given card `g` may be a keyless copy of the md1 being upgraded
/// (errata E51 item 16; J5 F4): an md1 of its template and origin paths
/// ([`may_be_upgraded_md1`]), declaring every seat's fingerprint, each the
/// new seat's, with a seat whose key is unknown (a copy whose keys are all
/// known is set aside by [`set_aside_upgraded`] or differs).
fn keyless_copy(g: &Given, md1: &Descriptor, seats: &[NewSeat]) -> bool {
    let paths: Vec<DerivationPath> = seats.iter().map(|s| s.seat.path.clone()).collect();
    may_be_upgraded_md1(g, md1, &paths)
        && g.xpubs.iter().any(Option::is_none)
        && g.fps.len() == seats.len()
        && seats
            .iter()
            .zip(&g.fps)
            .all(|(s, f)| real(*f).is_some() && real(*f) == real(s.fingerprint))
}

/// The first group of seats given card `g`'s unbound `--sibling-keys` fill
/// at one origin path, when `g` is an md1 of the template and origin paths
/// of the md1 being upgraded that declares no fingerprint (errata E55 R5-15
/// (a)): `None` otherwise.
fn bare_unbound_copy(g: &Given, md1: &Descriptor, seats: &[NewSeat]) -> Option<Vec<usize>> {
    let paths: Vec<DerivationPath> = seats.iter().map(|s| s.seat.path.clone()).collect();
    if !may_be_upgraded_md1(g, md1, &paths) || g.fps.iter().any(|f| real(*f).is_some()) {
        return None;
    }
    // Only when every key it was given is one of the md1's own: a foreign key
    // among them is a real collision of two wallets.
    let own = g
        .xpubs
        .iter()
        .flatten()
        .all(|x| seats.iter().any(|s| same_key(x, &s.seat.xpub)));
    if !own {
        return None;
    }
    undecided_alike(g)
}

/// The refusal of new card seat `i` colliding with given card `g`'s seat `j`
/// (or, when `j`'s key is undecided, with one of the undecided seats of
/// its path). `upgrade` is `None` for `create`, else whether `g` may be a
/// keyless copy of the md1 being upgraded ([`keyless_copy`]).
fn collision(
    g: &Given,
    i: u8,
    j: usize,
    how: &str,
    hot_seat: Option<u8>,
    upgrade: Option<bool>,
    kind: Option<RunKind>,
) -> Failure {
    let theirs = if g.undecided.get(j).copied().unwrap_or(false) {
        let at: Vec<usize> = (0..g.paths.len())
            .filter(|&k| g.paths[k] == g.paths[j] && g.undecided[k])
            .collect();
        seat_list(&at, "or")
    } else {
        format!("@{j}")
    };
    // Spec §5c (stress-2 I2): a new round of a child is still that
    // device's key.
    let hot = if Some(i) == hot_seat {
        "; if the hot device was lost, a new round does not help: drop `--hot-on` and let the search take a child above the floor (§7a)"
    } else {
        ""
    };
    // A keyless copy of the md1 being upgraded is that md1, not another
    // wallet: drop it, or key it so it is set aside (errata E51 item 16).
    if upgrade == Some(true) {
        return Failure::invalid(format!(
            "this card's seat @{i} collides with {}'s seat {theirs} ({how}): {} has the md1 being upgraded's template, origin paths and fingerprints, but not every seat's xpub: if it is a copy of that md1, it is not its own sibling: drop it from `{}`, or give its keys with `--sibling-keys` so `upgrade` sets it aside; if it is another wallet on these keys, the fix is `create` on a new account (§4, §7)",
            g.name, g.name, g.flag
        ));
    }
    // `upgrade` keeps the md1's keys: no round moves them (errata E48).
    if upgrade.is_some() {
        return Failure::invalid(format!(
            "this card's seat @{i} collides with {}'s seat {theirs} ({how}): one key on two cards; `upgrade` keeps the md1's keys, so the fix is `create` on a new account (§4, §7)",
            g.name
        ));
    }
    // `--round` is an argument conflict with `--supersedes` (exit 2): on a
    // successor run a new round is `--replace @<j>` (whole-diff r1 N1). It
    // conflicts with `--addendum-to` too, and so does `--replace`: an
    // addendum's remedy is a successor, or another seed for a new seat
    // (whole-diff r2 I-1).
    let remedy = match kind {
        None => "bump the colliding seats' rounds (`--round @j=R`, §3), or, for a move, every seat's (§4)".to_owned(),
        Some(RunKind::Successor) => "bump the colliding seats' rounds (`--replace @<j>`, §3), or, for a move, every seat's (§4)".to_owned(),
        Some(RunKind::Addendum { new }) if new.contains(&i) => format!(
            "an addendum cannot change a seat's round: for a new seat, give it another seed (`--word1 @{i}=WORD1`), or, for a move, every seat's (§4)"
        ),
        Some(RunKind::Addendum { .. }) => format!(
            "an addendum cannot change a seat's round: for a seat of the parent card, give it a new round on a successor of the live card (`mr create --supersedes <live card> --replace @{i}`, §5d), then make this addendum on that successor"
        ),
    };
    Failure::invalid(format!(
        "this card's seat @{i} collides with {}'s seat {theirs} ({how}): one key on two cards; {remedy}{hot}",
        g.name
    ))
}

/// Spec §4, §7 `create`: a card whose set id equals a given card's, with no
/// override.
pub fn set_id_check(set_id: &str, given: &[Given]) -> Result<(), Failure> {
    for g in given {
        if g.set_id.as_deref() != Some(set_id) {
            continue;
        }
        return Err(Failure::invalid(if g.flag == "--bundle-card" {
            format!(
                "`--bundle-card` set {set_id} is this card's own set id: same template, paths, rounds and table: on the same keys this is a collision, on new keys the same card; use new rounds (§4)"
            )
        } else {
            format!(
                "set {set_id} is also the `--sibling`'s set id: a new key set at the old paths gives the same card; use new rounds (§4)"
            )
        }));
    }
    Ok(())
}

/// Spec §5c *Moves, re-mints and labels* (r109 I-1, r137 N-2, r138 N-2,
/// r139 M-2, r141 M-1): the heir clause `create` adds to the order of a
/// move and to the hot-child history print, after [`every_kit_move`], when
/// the run has a sealed or executor-mode heir; one wording for both prints.
pub const CLOSED_HEIR_MOVE: &str = "at a sealed heir's kit the creator does the step that puts the card in every kit and re-seals; at an executor-mode heir's kit, the executor's kit takes the card; at each such heir's kit, write the new seat-key lines (spec §5c *Heir card modes*)";

/// Spec §5c *Moves, re-mints and labels* (r141 M-1): the every-kit clause
/// `create` adds, in every move run, to the order of a move and to the
/// hot-child history print, for the old card `g`. An mr1 set is marked `'old
/// set <set id>'`; an md1 card has no set id and its name carries origin-path
/// apostrophes, so it is marked `"old md1 …"` (errata E55 R5-15 (b); journey
/// J5 M4).
pub fn every_kit_move(g: &Given) -> String {
    // An md1 kit has no set-id or digest lines to mark: its old card is
    // marked itself (errata E56 "Nits batch B"; journey J5 N2).
    if is_md1(g) {
        return format!(
            "at every kit, write the new set id and digest lines, and mark the old md1 card \"old {}\" while the old card stays",
            old_set_id(g)
        );
    }
    format!(
        "at every kit, write the new set id and digest lines, and mark the old ones 'old set {}' while the old card stays",
        old_set_id(g)
    )
}

/// The old set's id as the prints name it (its name when it has none).
pub fn old_set_id(g: &Given) -> String {
    g.set_id.clone().unwrap_or_else(|| g.name.clone())
}

/// Whether the given card is an md1 (no mr1 card: no digest, no `mr export`).
fn is_md1(g: &Given) -> bool {
    g.card.is_none()
}

/// Spec §4 "Order of a move", printed for a sibling on these origin paths.
pub fn order_of_move(g: &Given, digest: &str, network: Network) -> Vec<String> {
    let id = old_set_id(g);
    // Commands that run as printed once filled in (review r1-M-2).
    let v = format!(
        "`mr verify {} --network {network}",
        mr_codec::guard::CARD_PLACEHOLDER
    );
    // An md1 has no `mr export`: its scan is of its descriptor (errata E54
    // R4-23; journey J5 M5).
    let (marked, until) = if is_md1(g) {
        (
            format!("old {id}: keep until a scan of its descriptor finds nothing"),
            "until a scan of its descriptor finds nothing (`mr export` reads an mr1 card, not an md1)".to_owned(),
        )
    } else {
        (
            format!("old set {id}: keep until `mr export` on it finds nothing"),
            "until `mr export` on it finds nothing".to_owned(),
        )
    };
    vec![
        format!("the order of a move from {}:", g.name),
        "  (1) engrave the new card and mint its plates".to_owned(),
        format!(
            "  (2) put the new card and its plates in every kit, with the kit's new set id and digest lines as its current ones, and its extra plates at their places, and at each kit run {v} --digest {digest}` and, at a kit that holds a seed, the `mr verify` line the closing checklist below gives its holder, or, at a kit that holds none (a helper's, or an executor's without letters), {v} --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`, each with the new card's plates only (never those step (4) keeps for the old set) and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments the kit's new notes give"
        ),
        "  (3) only then sweep the old set into the new one (§7a), taking the destination from `mr address` on the new card".to_owned(),
        // Spec §4 step (4): an `upgrade` card keeps its (0, 0) md1 with it
        // (journeys r5 review r164 N-1; the PR 43 build review r1 M-3).
        format!(
            "  (4) keep the old card and its plates in every kit (an `upgrade` card with its (0, 0) md1, the re-mint input, retired with it; a replaced seed's ms1 plate included, since the old set's funds need it; a new seed that reuses its letter then puts two seeds of one letter in those kits, which `create` warns of), and its extra plates at their places, marked \"{marked}\", {until}"
        ),
    ]
}

/// What §5c's compromised line needs of the run (journeys r5 R5-6(b)): the
/// hot child's parent (`--hot-child <L>`), the network and the tip.
#[derive(Debug, Clone, Copy)]
pub struct Compromised {
    /// The run's hot child's parent letter.
    pub parent: Option<u8>,
    /// The run's network.
    pub network: mr_codec::Network,
    /// The run's tip.
    pub tip: mr_codec::eval::Tip,
}

/// The cheap hot wallets named so far in this run: two compromised sets that
/// share one hot child (one device) name its wallet once (errata E55 R5-6
/// (c); journey J6 F4). The scan's text is spec PR 43's ([`history_print`]).
#[derive(Debug, Clone, Default)]
pub struct CheapCtx {
    /// The entries (`A/24/0:86:0`) named so far.
    pub named: Vec<String>,
}

/// Spec §7 `create`: a sibling on other origin paths (hot-child history),
/// or one given with `--compromised`. A card whose child entry the hot
/// child's parent disproves (`floors`) is not that parent's history: its
/// head says so, in place of "given as seed L's hot-child history" (errata
/// E53 R3-5, journey J6 N1). A compromised card gets §5c's compromised
/// line, by what it holds of the run's parent `parent`'s child (§7a's three
/// cases; journeys r4 R4-18, r5 J6, R5-6): its hot seat filled by that
/// child, a cheap-wallet-only child entry, or no child entry of `parent`;
/// the first two with the cheap hot wallet's `--child` scan, the run's
/// `network` and `tip` filled in.
pub fn history_print(
    g: &Given,
    compromised: Option<Compromised>,
    floors: Option<&mr_codec::history::Floors>,
    cheap: &mut CheapCtx,
) -> String {
    let id = old_set_id(g);
    // An md1 is named by its own id, not "set …" (errata E54 R4-23).
    let md1 = is_md1(g);
    let set = if md1 {
        String::new()
    } else {
        "set ".to_owned()
    };
    if let Some(cx) = compromised {
        // The child entry of the run's parent, and whether a seat of the
        // card carries its child's letter (the hot seat that child fills).
        let entry = g.card.as_ref().and_then(|c| {
            let hot =
                mr_codec::handout::child_entries(c.header.bundle.as_deref().unwrap_or_default())
                    .into_iter()
                    .find(|h| Some(h.parent) == cx.parent)?;
            let fills = c.seat_letters.contains(&hot.child_letter);
            Some((hot, fills))
        });
        // Named once per entry: sets that share a device share the wallet
        // (errata E55 R5-6 (c)); a later card's line drops the scan clause.
        let mut scan = |hot: &mr_codec::seating::HotEntry| {
            let card = g.card.as_ref()?;
            let w = mr_codec::handout::cheap_hot_wallet_entry(hot);
            if cheap.named.contains(&w) {
                return None;
            }
            cheap.named.push(w.clone());
            Some(format!(
                "; the thief can drain the cheap hot wallet {w} at once: see what it holds with `{}` (at its seeds prompt, HOT_CHILD_WORDS), {}",
                mr_codec::handout::cheap_hot_wallet_scan_command(hot, cx.network, cx.tip, card),
                mr_codec::handout::cheap_hot_wallet_glosses(&id, hot)
            ))
        };
        return match entry {
            Some((hot, true)) => format!(
                "{set}{id} is compromised: move every funded member by §7a (deadline: its hot path's opening, or now when that path is open already){}",
                scan(&hot).map_or(String::new(), |c| format!(
                    "{c}, and sweep it first (§7a step (2))"
                ))
            ),
            Some((hot, false)) => format!(
                "{set}{id}'s hot child is compromised: its members stay yours, since the child spends none of them; sweep its cheap hot wallet (§7a steps (2) and (3)){}",
                scan(&hot).unwrap_or_default()
            ),
            None => format!(
                "{set}{id} is compromised: move every funded member by §7a soon, by a path that does not need the lost child, and by its deadlines at the latest (it has no hot path of that child, so no race)"
            ),
        };
    }
    let disproved = floors.and_then(|f| {
        f.cards.iter().find(|c| {
            Some(&c.set_id) == g.set_id.as_ref()
                && c.standing == mr_codec::history::Standing::Disproved
        })
    });
    let parent = g.card.as_ref().and_then(|c| {
        c.header.bundle.iter().flatten().find_map(|e| match e {
            BundleEntry::Account {
                seed:
                    mr_codec::header::AccountSeed::Letter {
                        letter,
                        child: Some(_),
                    },
                ..
            } => Some(*letter),
            _ => None,
        })
    });
    let head = match (parent, disproved) {
        (_, Some(c)) => format!(
            "{set}{id} given on other origin paths; its child entry {} is not this seed's child, so it is not seed {}'s hot-child history",
            c.child.text(),
            letter_char(c.child.parent)
        ),
        (Some(l), None) => format!(
            "{set}{id} given as seed {}'s hot-child history",
            letter_char(l)
        ),
        (None, None) => format!("{set}{id} given on other origin paths"),
    };
    if md1 {
        return format!(
            "{head}. If you are moving from it, follow the order of a move: engrave, then every kit with `verify --keys`, then sweep, then keep its card, its plates and its extra plates until a scan of its descriptor finds nothing (`mr export` reads an mr1 card, not an md1)"
        );
    }
    format!(
        "{head}. If you are moving from it, follow the order of a move: engrave, then every kit with `verify --digest` and `verify --keys`, then sweep, then keep its card, its plates and its extra plates until `mr export` on it finds nothing"
    )
}

/// Spec §7 `create` (r38 M-6): the letter-reuse lines, for each seat of
/// this card (the hot seat excepted) whose letter is a seat letter of a
/// given card: by master fingerprint (a declared `00000000` decides
/// nothing, review M13b r6 I-2), else by that seat's identified key (a
/// `--sibling-keys` xpub identified with it, else its Pubkeys TLV key,
/// review M13b r7 I-1), derived from this card's seed at the given card's path,
/// "another seed"; when neither decides, the letter-only form. The seed is named by its
/// `--seeds` position when given, else by this card's seat. Each given seed
/// that fills no seat of this card (a hot child's parent; the derived child
/// excepted) is checked too, "for each seed of this card", with a hint that
/// its passphrase may be missing or wrong (journey J6 F1; errata E50).
pub fn letter_reuse(
    seats: &[NewSeat],
    hot_seat: Option<u8>,
    hot_child: Option<(u8, String)>,
    seeds: Option<&SeedSet>,
    given: &[Given],
    network: Network,
) -> Result<Vec<String>, Failure> {
    let mut out = Vec::new();
    for g in given {
        let Some(letters) = &g.letters else {
            continue;
        };
        let id = g.set_id.clone().unwrap_or_default();
        for s in seats.iter() {
            if Some(s.card_seat) == hot_seat {
                continue;
            }
            let seed = seeds.and_then(|set| {
                set.seeds.iter().find(|x| {
                    x.child_of().is_none()
                        && x.xpub_at(&s.seat.path, network)
                            .is_ok_and(|k| same_key(&k, &s.seat.xpub))
                })
            });
            let who = match seed {
                Some(x) => format!("seed {}", x.position()),
                // Stored: mapped once where it prints (a warning, a kit note).
                None => format!("the seed of seat @{}", s.card_seat),
            };
            for (j, l) in letters.iter().enumerate() {
                if *l != s.letter {
                    continue;
                }
                // A declared `00000000` is no fingerprint (review M13b r6
                // I-2).
                let fp = real(s.fingerprint)
                    .or(real(s.seat.fingerprint))
                    .or_else(|| seed.map(|x| x.master_fingerprint()));
                let other = match (fp, real(g.fps[j])) {
                    (Some(a), Some(b)) => Some(a != b),
                    _ => match (seed, g.identified_keys[j]) {
                        (Some(x), Some(k)) => Some(
                            !x.xpub_at(&g.paths[j], network)
                                .is_ok_and(|d| same_key(&d, &k)),
                        ),
                        _ => None,
                    },
                };
                let l = letter_char(*l);
                match other {
                    Some(true) => out.push(format!(
                        "{who} has letter {l}, as set {id}'s seat @{j}, which is another seed: while that set's plates stay in the kits (§4), an heir holds two seeds of letter {l}; choose another letter unless the old seed's plates are gone"
                    )),
                    Some(false) => {}
                    None => out.push(format!(
                        "{who} has letter {l}, as set {id}'s seat @{j}: if that seat's seed is not this seed, an heir holding both sets' plates holds two seeds of letter {l}; choose another letter unless the old seed's plates are gone"
                    )),
                }
            }
        }
        // Spec §7 `create`: "for each seed of this card", so also each given
        // seed that fills no seat, a hot child's parent first among them
        // (the derived child excepted, §5c warns for it): nothing on this
        // card checks such a seed, so a sibling's seat of its letter is the
        // only check of its passphrase (journey J6 F1; errata E50).
        let Some(set) = seeds else {
            continue;
        };
        for x in set.seeds.iter().filter(|x| x.child_of().is_none()) {
            let fills = seats.iter().any(|s| {
                x.xpub_at(&s.seat.path, network)
                    .is_ok_and(|k| same_key(&k, &s.seat.xpub))
            });
            if fills {
                continue;
            }
            let n = x.position();
            let hint = format!(
                "seed {n} fills no seat of this card: if it is that seat's seed, its passphrase is missing or wrong (give `--passphrase {n}=-`)"
            );
            for (j, l) in letters.iter().enumerate() {
                if *l != x.letter() {
                    continue;
                }
                let other = match real(g.fps[j]) {
                    Some(b) => Some(x.master_fingerprint() != b),
                    None => g.identified_keys[j].map(|k| {
                        !x.xpub_at(&g.paths[j], network)
                            .is_ok_and(|d| same_key(&d, &k))
                    }),
                };
                let l = letter_char(*l);
                // The hot child's parent given without the passphrase a given
                // card proves it has: lead with the hot child, whose words
                // that seed would give wrongly (errata E55 R5-7; journey J6
                // F2). The spec's own line for a seed that fills no seat
                // (E50 reading 7) follows it, unchanged. The run exits 0,
                // so the warning names the exposure and the rerun, never
                // "stop" (spec PR 49 (6)).
                // Given with a passphrase the card disproves, the same lead
                // names the typed passphrase as the likely cause (journeys r8
                // R8-15(a), J6 M2; review JF8-D r1 I-1).
                if let (Some(true), Some((parent, child))) = (other, &hot_child) {
                    if *parent == x.letter() {
                        let given = x.has_passphrase().then(|| x.master_fingerprint());
                        out.push(hot_parent_lead(child, n, given, &id, j, l, real(g.fps[j])));
                    }
                }
                match other {
                    Some(true) => out.push(format!(
                        "seed {n} has letter {l}, as set {id}'s seat @{j}, which is another seed: while that set's plates stay in the kits (§4), an heir holds two seeds of letter {l}; choose another letter unless the old seed's plates are gone; {hint}"
                    )),
                    Some(false) => {}
                    None => out.push(format!(
                        "seed {n} has letter {l}, as set {id}'s seat @{j}: if that seat's seed is not this seed, an heir holding both sets' plates holds two seeds of letter {l}; choose another letter unless the old seed's plates are gone; {hint}"
                    )),
                }
            }
        }
    }
    out.dedup();
    Ok(out)
}

/// Whether `line` is [`hot_parent_lead`]'s warning (either form): the
/// creator's kit note then leaves the parent's fingerprint line out (spec
/// §5c, spec PR 69 (6)).
pub fn is_hot_parent_lead(line: &str) -> bool {
    line.starts_with("hot child ") && line.contains(" is derived from seed ")
}

/// The hot-child lead of a given card's seat of the hot parent's letter
/// that disproves the parent as given (spec §7 `create`, the sibling
/// letter check), both forms in one place: `given` is `None` for a parent
/// given with no passphrase (errata E55 R5-7, the spec's pinned text), and
/// the parent's master fingerprint with the passphrase given here
/// otherwise (journeys r8 R8-15(a); review JF8-D r1 I-1: a mistyped
/// passphrase minted the typo's child with no word of it). `seat_fp` is
/// the seat's fingerprint, `None` when an identified key decides. A
/// warning: the run goes on (spec PR 49 (6)), and it never echoes the
/// passphrase.
fn hot_parent_lead(
    child: &str,
    n: usize,
    given: Option<Fingerprint>,
    id: &str,
    j: usize,
    l: char,
    seat_fp: Option<Fingerprint>,
) -> String {
    match given {
        None => {
            let proof = match seat_fp {
                Some(b) => format!("with fingerprint {b}"),
                None => format!("and a key seed {n} does not derive"),
            };
            format!(
                "hot child {child} is derived from seed {n} with no passphrase, but set {id}'s seat @{j} has letter {l} {proof}: if that is seed {n}, its passphrase is missing, and this child is the child of seed {n} with no passphrase, which its words, as printed, spend: anyone holding seed {n}'s words or plate can now derive this child without the passphrase; rerunning with `--passphrase {n}=-` gives the child of seed {n} with its passphrase, a child the passphrase guards"
            )
        }
        Some(fp) => {
            let proof = match seat_fp {
                Some(b) => format!("with fingerprint {b}"),
                None => format!("and a key seed {n}, with that passphrase, does not derive"),
            };
            format!(
                "hot child {child} is derived from seed {n} with the passphrase given here (master fingerprint {fp}), but set {id}'s seat @{j} has letter {l} {proof}: if that is seed {n}, the passphrase given is wrong, and this child is another seed's: rerun with the right passphrase"
            )
        }
    }
}

/// A set id as `--hot-on` and `--compromised` take it (spec §5c: "the full
/// set id or the 32-bit prefix"), the `k`-th value of `flag`, resolved
/// against the given `mr1` cards: the full id of the one card it names; a
/// value no given card has is returned in lower case (the history rules
/// refuse it as not given) when it is an id's form, 16 or 8 hex digits,
/// and refused unechoed otherwise (errata E47); a prefix two given cards
/// share is refused.
pub fn resolve_id<'a>(
    flag: &str,
    k: usize,
    text: &str,
    given: impl IntoIterator<Item = &'a Given>,
) -> Result<String, Failure> {
    let t = text.trim().to_ascii_lowercase();
    if !matches!(t.len(), 8 | 16) || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Failure::invalid(format!(
            "{}: not a set id (16 hex digits) or its 32-bit prefix (8)",
            crate::app::common::nth(flag, k)
        )));
    }
    let hits: Vec<&String> = given
        .into_iter()
        .filter_map(|g| g.set_id.as_ref())
        .filter(|id| **id == t || (t.len() == 8 && id.starts_with(&t)))
        .collect();
    match hits[..] {
        [] => Ok(t),
        [one] => Ok(one.clone()),
        _ if hits.iter().all(|h| *h == hits[0]) => Ok(hits[0].clone()),
        _ => Err(Failure::invalid(format!(
            "`{flag} {t}`: two given cards have this 32-bit prefix; give the full set id"
        ))),
    }
}
