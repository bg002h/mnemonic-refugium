//! Wallet ties: the four bytes by which an mk1 key plate names the wallet it
//! belongs to (mk1 content, version 1; md-codec's
//! [`md_codec::compute_wallet_tie`]).
//!
//! - A card's **ties** are one per shape, of that shape's (0, 0) md1 with
//!   every seat's key filled in ([`CardTies`]). A tie needs every key of the
//!   shape, so a card without its keys has none.
//! - A `mk encode` line carries `--tie` for each shape that uses its seat, and
//!   `--untied` when the run lacks a key of one of them ([`mk_flags`]).
//! - The **verdict** on the key plates of a run ([`Judged::judge`]) is on the wallet
//!   that all keys make together, per shape, never on one plate alone.
//!
//! A tie is a name, not a proof: a plate that carries it was made for that
//! wallet, or by someone who knows its keys. It chooses no seat and confirms
//! none.

use std::collections::{BTreeMap, BTreeSet};

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;

use crate::Error;
use crate::card::Card;
use crate::plates::{KeyInput, KeySource, SeatVerb};

/// The line under `create`'s and `upgrade`'s `mk encode` lines, when at least
/// one of them has `--tie`.
pub const SHORTER_PLATE: &str = "For a shorter plate that names no Refugium: in a line that has --tie, leave out every --tie and the value after it, and add --untied once. A line that already has --untied stays as it is.";

/// What shows whether a card made again is the lost one, its keys too: the
/// digest covers the shapes and the fingerprints, a seat check or a seed the
/// keys. A kit that holds the seed of every seat used lists no seat check.
const REMADE: &str = "If this run makes a lost card again, use the new card only when `mr verify` passes on it with the `--keys` line that this run prints, and with the `--digest` and each `--seat-check` value in the lost card's kit notes; where these notes give no `--seat-check` value, also with `--seeds -` and the seed of every seat that the card uses, each with its passphrase if it has one (`--passphrase-stdin N`, N its position among the seeds typed).";

/// A tie as `mk encode --tie` takes it: 8 lower-case hex digits.
pub fn tie_hex(tie: &[u8; 4]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(&tie[..])
}

/// Ties as the texts list them: joined by ", ".
pub fn ties_text(ties: &[[u8; 4]]) -> String {
    ties.iter().map(tie_hex).collect::<Vec<_>>().join(", ")
}

/// What a `mk encode` line says of the wallet: `--tie T` for each of `ties`,
/// in order, or `--untied` when there is none.
pub fn mk_flags(ties: &[[u8; 4]]) -> String {
    if ties.is_empty() {
        return "--untied".to_owned();
    }
    ties.iter()
        .map(|t| format!("--tie {}", tie_hex(t)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether `line` holds a `mk encode` command for an untied plate.
pub(crate) fn mints_untied(line: &str) -> bool {
    line.contains("mk encode ") && line.contains(" --untied")
}

/// The tie of one shape, or why there is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeTie {
    /// Every key is known: the tie.
    Known([u8; 4]),
    /// The key of this card seat, the shape's first without one, is missing.
    KeyMissing(u8),
    /// The wallet's first address cannot be worked out from public keys.
    NoAddress,
}

impl ShapeTie {
    /// The tie, when it is known.
    pub fn known(self) -> Option<[u8; 4]> {
        match self {
            ShapeTie::Known(t) => Some(t),
            _ => None,
        }
    }
}

/// One shape's tie and the card seats it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeTies {
    /// The tie.
    pub tie: ShapeTie,
    /// The card seats the shape uses (shape 0: 0 … n₀ − 1).
    pub seats: Vec<u8>,
}

/// The ties of a card, shape 0's first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardTies {
    /// One per shape.
    pub shapes: Vec<ShapeTies>,
}

/// The tie of the shape with payload `d`, whose own `@j` sits at card seat
/// `seats[j]`: each seat's key is `key`'s, else the payload's own.
pub fn shape_tie(
    d: &Descriptor,
    seats: &[u8],
    key: &dyn Fn(u8) -> Option<Xpub>,
) -> Result<ShapeTie, Error> {
    let own = d.tlv.pubkeys.clone().unwrap_or_default();
    let mut keys: Vec<(u8, md_codec::AccountKey)> = Vec::with_capacity(seats.len());
    for (j, &seat) in seats.iter().enumerate() {
        let j = j as u8;
        let of_card = own.iter().find(|(i, _)| *i == j).map(|(_, b)| *b);
        let Some(b) = key(seat)
            .map(|x| md_codec::AccountKey::from_xpub(&x))
            .or(of_card)
        else {
            return Ok(ShapeTie::KeyMissing(seat));
        };
        keys.push((j, b));
    }
    let mut full = d.clone();
    full.tlv.pubkeys = Some(keys);
    match md_codec::compute_wallet_tie(&full) {
        Ok(t) => Ok(ShapeTie::Known(t)),
        Err(md_codec::Error::WalletTieKeysMissing { idx }) => Ok(ShapeTie::KeyMissing(
            seats.get(usize::from(idx)).copied().unwrap_or(idx),
        )),
        Err(md_codec::Error::WalletTieNoAddress) => Ok(ShapeTie::NoAddress),
        Err(e) => Err(Error::Md(e.to_string())),
    }
}

/// A key as md1 holds it, and as the verdict compares keys: chain code, then
/// public key.
fn key_bytes(x: &Xpub) -> [u8; 65] {
    let mut b = [0u8; 65];
    b[..32].copy_from_slice(x.chain_code.as_bytes());
    b[32..].copy_from_slice(&x.public_key.serialize());
    b
}

impl CardTies {
    /// The ties of the shapes given as (payload, card seats used), shape 0
    /// first, with the seats' keys from `key`.
    pub fn of_shapes(
        shapes: &[(&Descriptor, Vec<u8>)],
        key: &dyn Fn(u8) -> Option<Xpub>,
    ) -> Result<CardTies, Error> {
        let shapes = shapes
            .iter()
            .map(|(d, seats)| {
                Ok(ShapeTies {
                    tie: shape_tie(d, seats, key)?,
                    seats: seats.clone(),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        Ok(CardTies { shapes })
    }

    /// The ties of `card` by the keys it holds itself: what `decode` prints.
    pub fn of_card(card: &Card) -> Result<CardTies, Error> {
        CardTies::of_card_with(card, &|_| None)
    }

    /// The ties of `card` with the seats' keys from `key`, else the card's
    /// own.
    pub fn of_card_with(card: &Card, key: &dyn Fn(u8) -> Option<Xpub>) -> Result<CardTies, Error> {
        let shapes = (0..card.shape_count())
            .map(|k| card.shape(k).map(|s| (s.descriptor(), s.seats())))
            .collect::<Result<Vec<_>, Error>>()?;
        CardTies::of_shapes(&shapes, key)
    }

    /// The ties of a plate for any of the card seats `seats`: those of every
    /// shape that uses one, each once, in shape order. Empty, so an untied
    /// plate, when the tie of one of these shapes is not known, or no shape
    /// uses the seats.
    pub fn for_seats(&self, seats: &[u8]) -> Vec<[u8; 4]> {
        let mut out: Vec<[u8; 4]> = Vec::new();
        for s in &self.shapes {
            if !seats.iter().any(|i| s.seats.contains(i)) {
                continue;
            }
            let Some(t) = s.tie.known() else {
                return Vec::new();
            };
            if !out.contains(&t) {
                out.push(t);
            }
        }
        out
    }

    /// [`CardTies::for_seats`] of one card seat.
    pub fn for_seat(&self, seat: u8) -> Vec<[u8; 4]> {
        self.for_seats(&[seat])
    }

    /// The `wallet tie:` line of `create`, `upgrade` and `decode`. `untied`:
    /// whether the same run also prints a `mk encode` line with `--untied`.
    pub fn line(&self, untied: bool) -> String {
        let known: BTreeSet<[u8; 4]> = self.shapes.iter().filter_map(|s| s.tie.known()).collect();
        let all = self.shapes.iter().all(|s| s.tie.known().is_some());
        if known.is_empty() {
            return "wallet tie: not known, it needs every seat's key".to_owned();
        }
        if let (true, 1, Some(t)) = (all, known.len(), known.first()) {
            let t = tie_hex(t);
            return if untied {
                format!("wallet tie: {t} (the --tie {t} of each mk encode line that carries one)")
            } else {
                format!("wallet tie: {t} (the --tie {t} of every mk encode line)")
            };
        }
        let parts: Vec<String> = self
            .shapes
            .iter()
            .enumerate()
            .map(|(k, s)| match s.tie.known() {
                Some(t) => format!("{} (shape {k}'s)", tie_hex(&t)),
                None => format!("not known (shape {k}'s: it needs every seat's key)"),
            })
            .collect();
        format!(
            "wallet tie: {}; {}",
            parts.join(", "),
            if all {
                "each mk encode line carries the --tie of every shape that uses its seat"
            } else {
                "a mk encode line carries --tie only when the tie of every shape that uses its seat is known, else --untied"
            }
        )
    }
}

/// One shape as [`Judged::judge`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgedShape {
    /// The card's place in the run (0: the positional card, or the new one).
    pub card: usize,
    /// How a text names the shape ("shape 1", "shape 1 of card \<digest\>").
    pub name: String,
    /// The card seats it uses, as its card lists them.
    pub seats: Vec<u8>,
    /// The tie its seats' keys make.
    pub tie: ShapeTie,
    /// The keys known at its seats.
    keys: BTreeSet<[u8; 65]>,
    /// Whether the card itself holds the key of each of its seats.
    keyed: bool,
    /// The key plates at its own seats, by position.
    pub plates: BTreeSet<usize>,
    /// The digest of its card, when it is not the first of the run.
    pub of_card: Option<String>,
}

/// A key plate as it was read: its position, the wallets it names and its
/// fingerprint when no card given declares it at any seat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgedPlate {
    /// Its position among the keys.
    pub position: usize,
    /// The ties it carries.
    pub ties: Vec<[u8; 4]>,
    /// Its fingerprint, when its card declares fingerprints and this is none
    /// of them.
    pub foreign: Option<Fingerprint>,
}

/// What the key plates of a run say of one shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// This many of its plates name its tie: right.
    Right(usize),
    /// No plate names it, and all its keys lie in shapes that are right and
    /// share a key: right, its plates were cut before it existed.
    Group,
    /// No plate names it, and the card itself holds every key: the comparison
    /// of a plate's key with the card's has decided, not a tie.
    Keyed,
    /// No plate names it, in a run that makes a later card. Three things hold:
    /// each of its plates that names a wallet is of a seat that stays and
    /// carries the fingerprint that a card given declares there (a card older
    /// than the shape can have made that plate); every seat that the new
    /// card uses has a declared fingerprint ([`Judged::declared`]); and each
    /// wallet that these plates name is one of a card given, or can be one of
    /// a card that uses the plate's seat, because a key of it is missing.
    Older,
    /// No plate names it, and at least one names another wallet.
    Wrong,
    /// Its plates name no wallet.
    Untied,
    /// A key is missing (or its first address cannot be worked out), and a
    /// plate at its seats names a wallet: nothing to compare with.
    NotKnown,
    /// No key plate stands at its seats.
    NoPlate,
}

/// A run's shapes and key plates, for the verdict on them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Judged {
    /// Every shape of every card given, retired ones included.
    pub shapes: Vec<JudgedShape>,
    /// The key plates.
    pub plates: Vec<JudgedPlate>,
    /// The cards that are an addendum whose parent card is not given.
    pub parentless: BTreeSet<usize>,
    /// `create` of a later card: the shapes of the new card (places in
    /// `shapes`) whose wallet no older plate can name: every shape of an
    /// addendum, and each shape of a successor that uses a changed seat.
    pub renewed: BTreeSet<usize>,
    /// `create` of a later card: whether every seat that a shape of the new
    /// card uses has a declared fingerprint: the new card declares it, and at
    /// a seat that stays a card given declares the same.
    pub declared: bool,
    /// `create` of a later card: the plates at seats that stay, by position,
    /// each with whether a card given declares the plate's own fingerprint
    /// for its seat.
    pub kept: BTreeMap<usize, bool>,
}

/// One card of a run for [`Judged::add_card`].
pub struct CardKeys<'a> {
    /// Its place in the run.
    pub card: usize,
    /// Its digest, named for every card but the first.
    pub digest: Option<String>,
    /// Its shapes: payload and card seats, shape 0 first.
    pub shapes: Vec<(&'a Descriptor, Vec<u8>)>,
    /// Each card seat's origin path.
    pub paths: Vec<DerivationPath>,
    /// Each card seat's key, where the run or the card has it.
    pub keys: Vec<Option<Xpub>>,
}

impl Judged {
    /// The key plates among `keys`; `declared` are the master fingerprints
    /// the cards declare (`00000000` left out).
    pub fn new(keys: &[KeyInput], declared: &[Fingerprint]) -> Judged {
        Judged {
            plates: keys
                .iter()
                .filter_map(|k| match &k.source {
                    KeySource::Plate { ties } => Some(JudgedPlate {
                        position: k.position,
                        ties: ties.clone(),
                        foreign: k
                            .fingerprint
                            .filter(|f| !declared.is_empty() && !declared.contains(f)),
                    }),
                    KeySource::Record => None,
                })
                .collect(),
            ..Judged::default()
        }
    }

    /// Adds the shapes of one card. A plate of `keys` counts for a shape when
    /// it is the key of one of the shape's own seats, at that seat's path.
    pub fn add_card(&mut self, c: &CardKeys, keys: &[KeyInput]) -> Result<(), Error> {
        let at = |i: u8| c.keys.get(usize::from(i)).copied().flatten();
        for (k, (d, seats)) in c.shapes.iter().enumerate() {
            let plates = keys
                .iter()
                .filter(|p| p.is_plate())
                .filter(|p| {
                    seats.iter().any(|&i| {
                        c.paths.get(usize::from(i)) == Some(&p.path)
                            && at(i).is_none_or(|x| key_bytes(&x) == key_bytes(&p.xpub))
                    })
                })
                .map(|p| p.position)
                .collect();
            self.shapes.push(JudgedShape {
                card: c.card,
                name: match &c.digest {
                    Some(d) => format!("shape {k} of card {d}"),
                    None => format!("shape {k}"),
                },
                seats: seats.clone(),
                tie: shape_tie(d, seats, &at)?,
                keys: seats
                    .iter()
                    .filter_map(|&i| at(i))
                    .map(|x| key_bytes(&x))
                    .collect(),
                keyed: (0..seats.len()).all(|j| {
                    d.tlv
                        .pubkeys
                        .iter()
                        .flatten()
                        .any(|(i, _)| usize::from(*i) == j)
                }),
                plates,
                of_card: c.digest.clone(),
            });
        }
        Ok(())
    }

    fn ties_of(&self, position: usize) -> &[[u8; 4]] {
        self.plates
            .iter()
            .find(|p| p.position == position)
            .map_or(&[], |p| &p.ties)
    }

    /// The verdict on each shape, in the order they were added.
    pub fn judge(&self) -> Vec<Verdict> {
        let named = |s: &JudgedShape| {
            let Some(t) = s.tie.known() else { return 0 };
            s.plates
                .iter()
                .filter(|p| self.ties_of(**p).contains(&t))
                .count()
        };
        // The keys of the shapes a plate names, joined where two share one.
        let mut groups: Vec<BTreeSet<[u8; 65]>> = Vec::new();
        for s in self.shapes.iter().filter(|s| named(s) > 0) {
            let (joined, rest): (Vec<_>, Vec<_>) =
                groups.into_iter().partition(|g| !g.is_disjoint(&s.keys));
            groups = rest;
            let mut all = s.keys.clone();
            all.extend(joined.into_iter().flatten());
            groups.push(all);
        }
        self.shapes
            .iter()
            .enumerate()
            .map(|(n, s)| {
                let k = named(s);
                if k > 0 {
                    return Verdict::Right(k);
                }
                let known = s.tie.known().is_some();
                if known && groups.iter().any(|g| s.keys.is_subset(g)) {
                    return Verdict::Group;
                }
                if s.plates.is_empty() {
                    return Verdict::NoPlate;
                }
                if known && s.keyed {
                    return Verdict::Keyed;
                }
                if s.plates.iter().all(|p| self.ties_of(*p).is_empty()) {
                    return Verdict::Untied;
                }
                if known && self.older(n, s, true) && self.unexplained(s).is_empty() {
                    Verdict::Older
                } else if known {
                    Verdict::Wrong
                } else {
                    Verdict::NotKnown
                }
            })
            .collect()
    }

    /// The plates of `s` that name a wallet, by position.
    fn naming<'a>(&'a self, s: &'a JudgedShape) -> impl Iterator<Item = usize> + 'a {
        s.plates
            .iter()
            .copied()
            .filter(|p| !self.ties_of(*p).is_empty())
    }

    /// These plates as a text names them, and whether there is one only.
    fn naming_text(&self, s: &JudgedShape) -> (String, bool) {
        let p: Vec<usize> = self.naming(s).collect();
        match p.as_slice() {
            [one] => (format!("plate {one}"), true),
            _ => (format!("plates {}", crate::seeds::and_list(&p)), false),
        }
    }

    /// Whether each plate of `s`, shape `n`, that names a wallet is of a seat
    /// that stays. With `declared`, in any shape: and carries the fingerprint
    /// that a card given declares there, and every seat of the new card has a
    /// declared one. Without it, in a shape whose wallet this run makes.
    fn older(&self, n: usize, s: &JudgedShape, declared: bool) -> bool {
        (if declared {
            self.declared
        } else {
            self.renewed.contains(&n)
        }) && self
            .naming(s)
            .all(|p| self.kept.get(&p).is_some_and(|d| *d || !declared))
    }

    /// The wallets that the plates of `s` name and that no other card of this
    /// run makes or can make, each once. A card can make them where it uses
    /// the plate's seat in a shape whose wallet is not known, because a key
    /// of it is missing.
    fn unexplained(&self, s: &JudgedShape) -> Vec<[u8; 4]> {
        let known: BTreeSet<[u8; 4]> = self.shapes.iter().filter_map(|x| x.tie.known()).collect();
        let can = |p: usize| {
            self.shapes.iter().any(|x| {
                x.card != s.card
                    && matches!(x.tie, ShapeTie::KeyMissing(_))
                    && x.plates.contains(&p)
            })
        };
        let mut out: Vec<[u8; 4]> = Vec::new();
        for t in self
            .naming(s)
            .filter(|p| !can(*p))
            .flat_map(|p| self.ties_of(p))
        {
            if !known.contains(t) && !out.contains(t) {
                out.push(*t);
            }
        }
        out
    }

    /// The shapes whose own wallet no plate names, though one of their plates
    /// names another: what [`Judged::report`] refuses.
    pub fn wrong(&self) -> Vec<&JudgedShape> {
        self.shapes
            .iter()
            .zip(self.judge())
            .filter(|(_, v)| *v == Verdict::Wrong)
            .map(|(s, _)| s)
            .collect()
    }

    /// The plates that name wallets, and none that these keys make.
    fn stray(&self) -> Vec<&JudgedPlate> {
        let ties: BTreeSet<[u8; 4]> = self.shapes.iter().filter_map(|s| s.tie.known()).collect();
        self.plates
            .iter()
            .filter(|p| !p.ties.is_empty() && !p.ties.iter().any(|t| ties.contains(t)))
            .collect()
    }

    /// The note on a shape whose wallet could not be worked out where a plate
    /// stands that names one: it may be that wallet, or another.
    fn not_compared(&self, s: &JudgedShape) -> Option<String> {
        let why = match s.tie {
            ShapeTie::Known(_) => return None,
            ShapeTie::KeyMissing(seat) => {
                let of = match &s.of_card {
                    Some(d) => format!(" of card {d}"),
                    None => String::new(),
                };
                format!("the key of seat @{seat}{of} is missing")
            }
            ShapeTie::NoAddress => "its addresses cannot be worked out from public keys".to_owned(),
        };
        self.stray()
            .iter()
            .any(|p| s.plates.contains(&p.position))
            .then(|| format!("note: the wallet that the key plates name was not compared: {why}"))
    }

    /// AT10: the first addendum given without its parent card of which no
    /// plate names a shape, where a plate at one of its seats names a wallet,
    /// or a plate anywhere names one that no card given makes (the parent's
    /// plate of a seat that the addendum does not use).
    pub fn parent_wanted(&self) -> Option<usize> {
        let verdicts = self.judge();
        self.parentless.iter().copied().find(|c| {
            let own = || {
                self.shapes
                    .iter()
                    .zip(&verdicts)
                    .filter(|(s, _)| s.card == *c)
            };
            if own().any(|(_, v)| matches!(v, Verdict::Right(_))) {
                return false;
            }
            own().any(|(s, v)| {
                *v == Verdict::Wrong
                    || *v == Verdict::Keyed && s.plates.iter().any(|p| !self.ties_of(*p).is_empty())
            }) || own().all(|(s, _)| s.tie.known().is_some())
                && !own().all(|(_, v)| *v == Verdict::Group)
                && !self.stray().is_empty()
        })
    }

    /// "plate 1 names 7cb27ebf; plate 2 names no wallet", for the plates of
    /// one shape.
    fn plates_text(&self, s: &JudgedShape) -> String {
        s.plates
            .iter()
            .map(|p| {
                let ties = self.ties_of(*p);
                if ties.is_empty() {
                    format!("plate {p} names no wallet")
                } else {
                    format!("plate {p} names {}", ties_text(ties))
                }
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The text of a shape whose plates name other wallets only: what every
    /// verb says, then each plate that looks like another card's.
    fn wrong_text(&self, s: &JudgedShape) -> Option<String> {
        let t = tie_hex(&s.tie.known()?);
        let mut out = format!(
            "key plates of another wallet may be among these: the keys make {t}, and no plate names it: {}. Do not make a plate again with {t}: it is the name of whatever these keys make, right or wrong. Compare each plate with the person who holds its seed.",
            self.plates_text(s)
        );
        for p in self
            .plates
            .iter()
            .filter(|p| s.plates.contains(&p.position))
        {
            if let (Some(f), false) = (p.foreign, p.ties.is_empty()) {
                out.push_str(&format!(
                    " Plate {} looks like another card's plate (names {}, fp {f}): check that you hold this card's kit.",
                    p.position,
                    ties_text(&p.ties)
                ));
            }
        }
        Some(out)
    }

    /// What a run of `verb` says on the ties, for the shapes of the cards
    /// `focus` takes; the other cards' shapes count for the verdict only.
    ///
    /// Refused ([`TieReport::refusal`]): an addendum whose plates were made
    /// for its parent card ([`Error::AddendumParentWanted`]), in every verb;
    /// and, in the verbs that refuse, a shape that is wrong
    /// ([`Error::TieMismatch`]) unless `accept` (`--accept-tie-mismatch`) or
    /// `witness` (a funded witness) makes it a warning; `verify` takes
    /// neither.
    pub fn report(
        &self,
        verb: SeatVerb,
        focus: &dyn Fn(usize) -> bool,
        accept: bool,
        witness: bool,
    ) -> TieReport {
        fn push(v: &mut Vec<String>, l: String) {
            if !v.contains(&l) {
                v.push(l);
            }
        }
        let verdicts = self.judge();
        let judged = || self.shapes.iter().zip(&verdicts);
        let mut out = TieReport::default();
        let strays = self.stray();
        for s in self.shapes.iter().filter(|s| focus(s.card)) {
            if let Some(note) = self.not_compared(s) {
                push(&mut out.notes, note);
            }
        }
        if let Some(card) = self.parent_wanted().filter(|c| focus(*c)) {
            out.refusal = Some(Error::AddendumParentWanted { card });
            return out;
        }
        for (n, (s, _)) in judged()
            .enumerate()
            .filter(|(_, (s, v))| focus(s.card) && **v == Verdict::Wrong)
        {
            let Some(mut text) = self.wrong_text(s) else {
                continue;
            };
            if self.older(n, s, true) {
                let (plates, one) = self.naming_text(s);
                let names: Vec<String> = self.unexplained(s).iter().map(tie_hex).collect();
                text.push_str(&format!(
                    " Of these, {plates} {}, but with the keys of this run no card given makes {}. Either a card of this set that is not given does: give it with `--card`, unless this run makes a card again that is older than it. Or another key or a shape of this run is wrong, and such a name is right for a card given, or for the card that this run makes again. {REMADE}",
                    if one {
                        "holds the right key of a seat that stays"
                    } else {
                        "hold the right keys of seats that stay"
                    },
                    crate::seeds::and_list(&names)
                ));
            } else if self.older(n, s, false) {
                text.push_str(&format!(
                    " This run makes that wallet, so a right plate of a seat that stays names an older card's wallet too: `mr` cannot tell the two apart, because a master fingerprint is missing for at least one seat of the new card, on a card or on a plate. {REMADE}"
                ));
            }
            let refuses = verb != SeatVerb::Export;
            let consent = verb != SeatVerb::Verify && (accept || witness);
            if refuses && !consent {
                out.refusal = Some(Error::TieMismatch {
                    card: s.card,
                    text,
                    advice: accept_advice(verb),
                });
                return out;
            }
            let why = if !refuses {
                ""
            } else if witness {
                " The funded witness confirms the keys."
            } else {
                " Accepted by --accept-tie-mismatch. Compare the first two addresses with ones you know before you trust it."
            };
            push(&mut out.warnings, format!("{text}{why}"));
        }
        let mut told = BTreeSet::new();
        for (n, (s, _)) in judged()
            .enumerate()
            .filter(|(_, (s, v))| focus(s.card) && **v == Verdict::Older)
        {
            // A shape that the new card carries on is one wallet with the
            // older card's: one note, the new card's.
            if !told.insert(s.tie.known()) {
                continue;
            }
            let (plates, one) = self.naming_text(s);
            let (are, taken) = if one {
                (
                    "is of a seat that stays, and it carries",
                    "it is taken. It shows",
                )
            } else {
                (
                    "are of seats that stay, and each carries",
                    "they are taken. They show",
                )
            };
            let note = format!(
                "note: no key plate names the wallet of {}{}: {plates} {are} the fingerprint that a card given here declares for its seat, so {taken} nothing about the rest of this run. {REMADE}",
                s.name,
                if self.renewed.contains(&n) {
                    ", which this run makes"
                } else {
                    ""
                }
            );
            push(&mut out.notes, note);
        }
        for (s, v) in judged().filter(|(s, _)| focus(s.card)) {
            let (Verdict::Right(k), Some(t)) = (v, s.tie.known()) else {
                continue;
            };
            push(
                &mut out.lines,
                format!(
                    "the key plates name this wallet: {} ({k} of {})",
                    tie_hex(&t),
                    s.plates.len()
                ),
            );
        }
        // Untied: one line when it holds for every shape that has a plate.
        let with_plate =
            || judged().filter(|(s, v)| focus(s.card) && !matches!(v, Verdict::NoPlate));
        let all = with_plate().all(|(_, v)| *v == Verdict::Untied);
        for (s, _) in with_plate().filter(|(_, v)| **v == Verdict::Untied) {
            let head = if all {
                "the key plates name no wallet: ".to_owned()
            } else {
                format!("the key plates of {} name no wallet: ", s.name)
            };
            push(
                &mut out.lines,
                format!("{head}nothing on them shows that they are this Refugium's"),
            );
        }
        for p in strays {
            let beside_right = judged().any(|(s, v)| {
                focus(s.card)
                    && matches!(v, Verdict::Right(_) | Verdict::Group | Verdict::Keyed)
                    && s.plates.contains(&p.position)
            });
            // The note on older plates has spoken of this one.
            let noted = judged().any(|(s, v)| {
                focus(s.card) && *v == Verdict::Older && s.plates.contains(&p.position)
            });
            if beside_right && !noted {
                out.strays.push(p.position);
                push(
                    &mut out.warnings,
                    format!(
                        "key plate {} names another wallet ({}), not one that these keys make. Compare the first two addresses with ones you know before you trust it.",
                        p.position,
                        ties_text(&p.ties)
                    ),
                );
            }
        }
        out
    }
}

/// How each line of [`TieReport::lines`] begins. Each speaks for one wallet
/// of the card, or for all of them, and not for the one that a run is about:
/// no label of a shape is put before it.
pub const VERDICT_LEAD: &str = "the key plates ";

/// What a run says on the ties of its key plates.
#[derive(Debug, Default)]
pub struct TieReport {
    /// The report's lines.
    pub lines: Vec<String>,
    /// The warnings.
    pub warnings: Vec<String>,
    /// The positions of the plates that [`TieReport::warnings`] says name
    /// another wallet, beside plates that name this one.
    pub strays: Vec<usize>,
    /// The notes, each with its "note: ".
    pub notes: Vec<String>,
    /// Why the run is refused: said after the notes, in place of the rest.
    pub refusal: Option<Error>,
}

/// How a refusing verb goes on after [`Judged::report`]'s text; empty in
/// `verify`, which has no override.
fn accept_advice(verb: SeatVerb) -> String {
    if verb == SeatVerb::Verify {
        return String::new();
    }
    format!(
        " If you know that these keys belong together, pass --accept-tie-mismatch to mr {}, and compare the first two addresses before you trust it{}",
        verb.name(),
        if verb == SeatVerb::Upgrade {
            "; or confirm the keys with --funded-address ADDRESS --index I."
        } else {
            "."
        }
    )
}

/// What the key plates of one card say, all shapes taken together: a
/// restore's verdict (`mr-sitting`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// Every shape that has a plate was compared, and nothing stands against
    /// the wallet that the keys make.
    Fine,
    /// Some shape that has a plate was not compared: a key of it is missing,
    /// or its wallet has no address to work a tie out from. No verdict, and
    /// not a good one.
    NotCompared {
        /// What to say of it, where a plate there names a wallet.
        note: Option<String>,
    },
    /// The plates of some shape, whose keys are all there, name no wallet.
    Untied,
    /// Some shape's keys make a wallet that none of its plates names, though
    /// one names another.
    Wrong,
}

impl Judged {
    /// [`Said`] over every shape: the worst of them.
    pub fn said(&self) -> Said {
        let verdicts = self.judge();
        let known = |s: &JudgedShape| s.tie.known().is_some();
        if verdicts.contains(&Verdict::Wrong) {
            Said::Wrong
        } else if self
            .shapes
            .iter()
            .zip(&verdicts)
            .any(|(s, v)| known(s) && *v == Verdict::Untied)
        {
            Said::Untied
        } else if self
            .shapes
            .iter()
            .any(|s| !known(s) && !s.plates.is_empty())
        {
            Said::NotCompared {
                note: self.shapes.iter().find_map(|s| self.not_compared(s)),
            }
        } else {
            Said::Fine
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mints_untied;
    use bitcoin::bip32::{Xpriv, Xpub};

    /// TRACE `wallet_tie_line_sees_untied_plate_with_coin_flag`: the wallet-tie
    /// line finds a `mk encode` line for an untied plate by the command and
    /// `--untied`, whatever stands after that word.
    #[test]
    fn wallet_tie_line_sees_untied_plate_with_coin_flag() {
        let secp = bitcoin::secp256k1::Secp256k1::new();
        // BIP-32's published test vector 1.
        let seed: [u8; 16] = std::array::from_fn(|i| i as u8);
        let master = Xpriv::new_master(bitcoin::NetworkKind::Test, &seed).expect("key");
        let xpub = Xpub::from_priv(&secp, &master);
        let line = |path: &str, ties: &[[u8; 4]]| {
            let path = path.parse().expect("path");
            let cmd = crate::plates::mint_command(&xpub, None, &path, ties);
            format!("kit mk1 plate for seat @0: {cmd} (kit bob)")
        };
        let flagged = line("m/48'/0'/0'/2'", &[]);
        assert!(
            flagged.contains(" --untied --accept-coin-type-mismatch`"),
            "{flagged}"
        );
        assert!(mints_untied(&flagged), "{flagged}");
        let plain = line("m/48'/1'/0'/2'", &[]);
        assert!(mints_untied(&plain), "{plain}");
        for path in ["m/48'/0'/0'/2'", "m/48'/1'/0'/2'"] {
            let tied = line(path, &[[1, 2, 3, 4]]);
            assert!(!mints_untied(&tied), "{tied}");
        }
        // A sentence about the flag is no command.
        assert!(!mints_untied(super::SHORTER_PLATE));
    }
}
