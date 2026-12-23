//! `api::verify_plate`: one plate or key record read against one card
//! (API M0R spec §5). It is not `verify`: it reads no seed and no
//! `--seat-check` value.

use crate::api::{Failure, Network, Report};
use crate::plates::{self, KeySource, Slot};
use bitcoin::bip32::Fingerprint;

/// What a plate's policy-id stubs say against the card's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StubVerdict {
    /// A key record: it carries no stub.
    NoStub,
    /// The plate carries one of the card's stubs.
    Matches,
    /// The plate carries none of the card's stubs.
    Mismatch {
        /// The card's stubs, as `mr` shows them.
        expected: String,
        /// The plate's stubs, 8 hex digits each.
        carried: Vec<String>,
        /// The card declares a fingerprint other than `00000000` and the
        /// plate's is none of the card's: `mr` calls it another card's
        /// plate (mr1 §2).
        another_card: bool,
    },
}

/// What the card itself says of the key at a seat it fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatTie {
    /// The card keys this seat (Pubkeys TLV) and its key is this key.
    Confirmed,
    /// The card does not key this seat: nothing on the card says whose key
    /// this is.
    Untied,
    /// The card keys this seat with a different key.
    OtherKey,
}

/// A card seat the key satisfies (mr1 §4), and what the card says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatFit {
    /// The stored seat.
    pub seat: u8,
    /// What the card says of the key at this seat.
    pub tie: SeatTie,
}

/// The first problem found, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlateProblem {
    /// Its origin path is no seat's.
    NoSeatPath,
    /// Its xpub cannot be the key at its origin path on this network
    /// (`plates::xpub_gap`: an xpub of another network, most often): `mr`
    /// sets such a key aside and seats it nowhere.
    KeyGap {
        /// Why, in `mr`'s words.
        why: String,
    },
    /// At its path, no seat declares its fingerprint.
    NoSeatFingerprint,
    /// Given `@i=`, and seat i is absent, or not satisfied, or the card
    /// keys another seat it fits with this key (the seating rule then seats
    /// it there, whatever the binding). A binding among untied seats at one
    /// origin path is decided by the set's other keys (mr1 §4 step (3)) and
    /// is not judged here: `api::verify` refuses it.
    Binding {
        /// The seat the value names.
        seat: u8,
        /// Why the seat refuses it.
        why: String,
    },
    /// The card keys the seat it fits with a different key.
    KeyMismatch {
        /// The seat (the one bound, else the lowest it fits).
        seat: u8,
    },
    /// A plate with none of the card's stubs.
    StubMismatch,
}

/// One key read against the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlateCheck {
    /// An mk1 plate (else a key record).
    pub is_plate: bool,
    /// Its master fingerprint, 8 hex digits, when it carries one.
    pub fingerprint: Option<String>,
    /// Its origin path, as `mr` shows a path.
    pub path: String,
    /// The `@i=` given.
    pub bound: Option<u8>,
    /// Each card seat at this path, with the fingerprint the card declares
    /// for it (8 hex digits).
    pub at_path: Vec<(u8, Option<String>)>,
    /// The card seats the key satisfies (mr1 §4), each with its tie.
    pub seats: Vec<SeatFit>,
    /// Its stubs against the card's.
    pub stub: StubVerdict,
    /// `None`: no problem found; read `seats[..].tie` for what the card
    /// confirms.
    pub problem: Option<PlateProblem>,
    /// What reading the value warned.
    pub warnings: Vec<String>,
}

/// What [`verify_plate`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlateVerdict {
    /// The value does not read as a key: the message `mr` gives for it.
    Unreadable {
        /// The message.
        text: String,
    },
    /// The value read as 0 or as 2 or more keys.
    NotOne {
        /// How many it read as.
        keys: usize,
    },
    /// The value read as one key.
    Read(PlateCheck),
}

/// One `--keys` value read against `card`: an mk1 plate's strings separated
/// by spaces, or one `[fingerprint/path]xpub` record, with or without
/// `@i=`. Prints nothing.
///
/// A `PlateCheck` whose `problem` is `None` means: no problem by path,
/// fingerprint, the card's key where it has one, and stub; an untied seat is
/// not confirmed; run `api::verify` on the whole set before a deposit.
/// The key's own xpub is checked against its path and this network too
/// ([`PlateProblem::KeyGap`]), and a binding against the seat the card keys
/// with this key ([`PlateProblem::Binding`]).
///
/// It is not `verify`. It reads no `--seat-check` value and no seed, so it
/// ties no seat the card does not key: at a [`SeatTie::Untied`] seat a plate
/// with no problem can still be another seed's key at the same path, on a
/// card without fingerprints. Only [`SeatTie::Confirmed`] says the card
/// holds this key.
///
/// A card that does not read is the call's `Err`, the failure `mr` gives for
/// it. A value that does not read as a key is `Ok(Unreadable)`.
///
/// **Stack**: call on a thread with at least `mr_codec::par::STACK_BYTES` of
/// stack.
///
/// A call names its network; this compiles:
///
/// ```no_run
/// use mr_codec::api::{self, Network};
/// let card = vec!["mr1…".to_owned()];
/// let _ = api::verify_plate(card, "mk1…".to_owned(), Network::Signet);
/// ```
///
/// and the same call without it does not (there is no network-less call):
///
/// ```compile_fail
/// use mr_codec::api::{self, Network};
/// let card = vec!["mr1…".to_owned()];
/// let _ = api::verify_plate(card, "mk1…".to_owned());
/// ```
pub fn verify_plate(
    card: Vec<String>,
    plate: String,
    network: Network,
) -> Result<PlateVerdict, Failure> {
    // The card, as `record_plates` reads it: a failure is `mr`'s, passed on.
    let c = crate::app::common::read_card(&card, network)?;
    let sc = crate::app::common::seating_card(&c, network);
    sc.paths()?;
    let set = sc.stubs()?;
    let slots = crate::app::seat::slots(&sc)?;
    // The value: a refusal is read for its message, not made.
    let mut report = Report::default();
    let read = match crate::app::keys::read("--keys", &[plate], None, &mut report) {
        Ok(read) => read,
        Err(f) => return Ok(PlateVerdict::Unreadable { text: f.message }),
    };
    let [k] = &read.inputs[..] else {
        return Ok(PlateVerdict::NotOne {
            keys: read.inputs.len(),
        });
    };
    let bound = read
        .bindings
        .iter()
        .find(|(_, p)| **p == k.position)
        .map(|(s, _)| *s);
    let at: Vec<&Slot> = slots.iter().filter(|s| s.path == k.path).collect();
    let seats: Vec<SeatFit> = at
        .iter()
        .filter(|s| plates::satisfies(k, s))
        .map(|s| SeatFit {
            seat: s.seat,
            tie: match sc.keyed_xpub(s.seat) {
                None => SeatTie::Untied,
                Some(x)
                    if x.public_key == k.xpub.public_key && x.chain_code == k.xpub.chain_code =>
                {
                    SeatTie::Confirmed
                }
                Some(_) => SeatTie::OtherKey,
            },
        })
        .collect();
    let stub = match &k.source {
        KeySource::Record => StubVerdict::NoStub,
        KeySource::Plate { stubs } if set.matched_by(stubs) => StubVerdict::Matches,
        KeySource::Plate { stubs } => {
            // The rule of `plates::check_stubs_on`: the card's declared
            // fingerprints, `00000000` left out.
            let zero = Fingerprint::from([0u8; 4]);
            let declared: Vec<Fingerprint> = slots
                .iter()
                .filter_map(|s| s.fingerprint)
                .filter(|f| *f != zero)
                .collect();
            StubVerdict::Mismatch {
                expected: set.shown(),
                carried: stubs.iter().map(plates::stub_hex).collect(),
                another_card: k
                    .fingerprint
                    .is_some_and(|f| !declared.is_empty() && !declared.contains(&f)),
            }
        }
    };
    let binding = || -> Option<PlateProblem> {
        let seat = bound?;
        let why = match slots.get(usize::from(seat)) {
            None => format!("this card has no seat @{seat}"),
            Some(slot) => match plates::check_satisfies_in(k, slot, &slots, None) {
                Err(crate::error::Error::BindingNotSatisfying { why, .. }) => why,
                // The key satisfies seat i, the card does not key seat i,
                // and the card keys another seat it fits with this very
                // key: `mr` seats it there and refuses the binding.
                _ => {
                    let tie = |f: &&SeatFit| f.seat == seat && f.tie == SeatTie::Untied;
                    let keyed = seats.iter().find(|f| f.tie == SeatTie::Confirmed);
                    match (seats.iter().find(tie), keyed) {
                        (Some(_), Some(j)) => {
                            format!("the card keys seat @{} with this key", j.seat)
                        }
                        _ => return None,
                    }
                }
            },
        };
        Some(PlateProblem::Binding { seat, why })
    };
    let key_mismatch = || -> Option<PlateProblem> {
        let other = |f: &&SeatFit| f.tie == SeatTie::OtherKey;
        match bound {
            Some(i) => seats.iter().find(|f| f.seat == i).filter(other),
            None => seats.first().filter(|_| seats.iter().all(|f| other(&f))),
        }
        .map(|f| PlateProblem::KeyMismatch { seat: f.seat })
    };
    let problem = if at.is_empty() {
        Some(PlateProblem::NoSeatPath)
    } else if let Some(why) = plates::xpub_gap(&k.xpub, &k.path, network, k.fingerprint) {
        // `plates::seat_keys_in` sets aside a key at a slot's path whose
        // xpub cannot be the key there; `seats` still says what it fits.
        Some(PlateProblem::KeyGap { why })
    } else if seats.is_empty() {
        Some(PlateProblem::NoSeatFingerprint)
    } else {
        binding().or_else(key_mismatch).or_else(|| {
            matches!(stub, StubVerdict::Mismatch { .. }).then_some(PlateProblem::StubMismatch)
        })
    };
    Ok(PlateVerdict::Read(PlateCheck {
        is_plate: k.is_plate(),
        fingerprint: k.fingerprint.map(|f| f.to_string()),
        path: plates::show_path(&k.path),
        bound,
        at_path: at
            .iter()
            .map(|s| (s.seat, s.fingerprint.map(|f| f.to_string())))
            .collect(),
        seats,
        stub,
        problem,
        warnings: report.warnings,
    }))
}
