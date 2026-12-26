//! The library API for creating a wallet and restoring it from its backup
//! (`design/SPEC_mr_codec_api.md`): `create`, `verify`, `export` and
//! `address`, each `mr`'s verb of that name. Each takes the verb's inputs as a
//! request (by value), a network (required: there is no network-less call) and an `Io`,
//! and returns what `mr` prints with its result. Beside them: `create_typed`
//! (`create` with its result as data), `record_plates`, `member_policy`, `input_weights`,
//! `first_receivable_epoch`, `analyze_create_plan`, and
//! (`design/SPEC_mr_codec_api_m0_remaining.md`) `hand_out`, `current`,
//! `longest_lead` and `verify_plate`. Every call takes a network; `current`,
//! `longest_lead`, `verify_plate` and `analyze_create_plan` take no `Io`
//! and return data only. **Stack**: call each on a
//! thread with at least `mr_codec::par::STACK_BYTES` of stack, as `mr` does (mr-sitting: 1 MiB, measured).
//!
//! A call names its network; this compiles:
//!
//! ```no_run
//! use mr_codec::api::{self, CreateRequest, Network, ScriptedIo};
//! let req = CreateRequest::default();
//! let mut io = ScriptedIo::new("");
//! let _ = api::create(req, Network::Signet, &mut io);
//! ```
//!
//! and the same call without it does not (there is no network-less call):
//!
//! ```compile_fail
//! use mr_codec::api::{self, CreateRequest, Network, ScriptedIo};
//! let req = CreateRequest::default();
//! let mut io = ScriptedIo::new("");
//! let _ = api::create(req, &mut io);
//! ```

pub use crate::app::common::{Failure, Printed, Report, Stream};
pub use crate::app::export::ChildArg;
pub use crate::app::io::{Io, MintedCard, NO_HEIR_FILE, ScriptedIo, WatchDescriptor};
pub use crate::app::member::RegistrationPolicy;
pub use crate::app::request::{
    AddressRequest, ChainRequest, CreateRequest, ExportRequest, FirstReceivableEpochRequest,
    GuardRequest, KeyRequest, MemberRequest, SeatCheckRequest, SeedRequest, SeedView, TipRequest,
    VerifyRequest,
};
pub use mr_codec::Network;

pub use crate::app::member::MemberForm;
use zeroize::Zeroizing;

/// What a call returns: the report `mr` prints, and its result.
#[derive(Debug)]
pub struct Outcome<T> {
    /// The lines `mr` prints at the end of the run (`Report::printed`).
    pub report: Report,
    /// `Ok((exit code, value))`, or the failure `mr` prints as `mr: <message>`.
    pub result: Result<(u8, T), Failure>,
}

impl<T> Outcome<T> {
    /// The exit code `mr` exits with.
    pub fn code(&self) -> u8 {
        match &self.result {
            Ok((c, _)) => *c,
            Err(f) => f.code,
        }
    }

    /// Every byte `mr` prints on stdout.
    pub fn stdout(&self) -> String {
        let mut s = String::new();
        for p in self.report.printed() {
            if p.stream == Stream::Stdout {
                s.push_str(&p.text);
                s.push('\n');
            }
        }
        s
    }

    /// Every byte `mr` prints on stderr after the lines its `Io` printed at
    /// once: the report's stderr lines, then `mr: <message>` on a failure.
    /// Holds the seed-print channel's lines (secret): `Zeroizing`.
    pub fn stderr(&self) -> Zeroizing<String> {
        let mut s = Zeroizing::new(String::new());
        for p in self.report.printed() {
            if p.stream == Stream::Stderr {
                s.push_str(&p.text);
                s.push('\n');
            }
        }
        if let Err(f) = &self.result {
            s.push_str("mr: ");
            s.push_str(&f.message);
            s.push('\n');
        }
        s
    }
}

/// Public typed kit, refuge, path and refusal data.
pub mod typed;

/// Public inputs and conditional results for first-card plan analysis.
pub mod plan;

/// `mr current`'s answer per slot as data, and the longest lead (API M0R §3).
pub mod epoch;
pub use epoch::{
    CurrentAnswer, CurrentRequest, LeadSource, LeadValue, LongestLead, LongestLeadRequest,
    SlotAnswer, SlotResult, current, longest_lead,
};

/// An address or member with each guardrail refusal typed (API M0R §4).
pub mod handout;
pub use handout::{
    HandOut, HandOutMode, HandOutRefusal, HandOutRequest, HandOutRun, HandOutWhat, HandedOut,
    RefusalKind, WindowLead, hand_out,
};

/// One plate or key record against one card (API M0R spec §5).
pub mod plate;
pub use plate::{PlateCheck, PlateProblem, PlateVerdict, SeatFit, SeatTie, verify_plate};

/// Analyze immutable public declarations without keys, effects or admission.
///
/// Call on a worker with at least [`crate::par::STACK_BYTES`] stack bytes (mr-sitting: 1 MiB, measured).
/// Every known result remains conditional on the supplied declarations.
pub fn analyze_create_plan(req: &plan::PlanRequest, network: Network) -> plan::PlanAnalysis {
    crate::plan_analysis::analyze(req, network)
}

/// The result of creating a card with structured report data.
///
/// Captured data is not a success certificate: always inspect the outcome.
#[derive(Debug)]
pub struct TypedOutcome {
    /// The same result and report returned by the existing create API.
    pub outcome: Outcome<Option<MintedCard>>,
    /// Complete kits captured before the epoch-axis block; empty before that
    /// boundary.
    pub kits: Vec<typed::KitView>,
    /// The selected classified refusal; None on success or any other failure.
    pub failure_kind: Option<typed::FailureKind>,
    /// Checklist item lines, including their two-space, hyphen, space prefix.
    pub closing_checklist: Vec<String>,
    /// Public plate lines belonging to none of the kits, in printed order.
    pub other_plate_lines: Vec<String>,
    /// Each row's hand-out needs; empty before the kits are prepared.
    pub rows: Vec<typed::RowNeeds>,
    /// The request's `--check-all-epochs`.
    pub check_all_epochs: bool,
    /// The closing checklist's items; empty when it did not print.
    pub closing_items: Vec<typed::ChecklistItem>,
}

/// Captures result data while forwarding every call to the caller's `Io`.
struct Capture<'a> {
    inner: &'a mut dyn Io,
    minted: Option<MintedCard>,
    descriptors: Vec<WatchDescriptor>,
    address: Option<String>,
    handout_refusals: Vec<handout::HandOutRefusal>,
    kits: Vec<typed::KitView>,
    failure: Option<typed::FailureKind>,
    closing_checklist: Vec<String>,
    other_plate_lines: Vec<String>,
    /// Whether the run is asked for its rows: set only by `create_typed`.
    wants_rows: bool,
    /// The request's `--check-all-epochs`, copied by `create_typed`.
    check_all_epochs: bool,
    rows: Vec<typed::RowNeeds>,
    closing_items: Vec<typed::ChecklistItem>,
}

impl Io for Capture<'_> {
    fn ask(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.inner.ask(question)
    }
    fn ask_until_empty(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.inner.ask_until_empty(question)
    }
    fn ask_secret(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        self.inner.ask_secret(question)
    }
    fn stderr_line(&mut self, line: &str) {
        self.inner.stderr_line(line);
    }
    fn stdout_is_terminal(&self) -> bool {
        self.inner.stdout_is_terminal()
    }
    fn heir_file_check(&mut self, path: &std::path::Path) -> Result<(), Failure> {
        self.inner.heir_file_check(path)
    }
    fn heir_file_write(&mut self, path: &std::path::Path, bytes: &[u8]) -> Result<bool, Failure> {
        self.inner.heir_file_write(path, bytes)
    }
    fn record_minted(&mut self, card: &MintedCard) {
        self.minted = Some(card.clone());
        self.inner.record_minted(card);
    }
    fn record_descriptors(&mut self, descriptors: &[WatchDescriptor]) {
        self.descriptors = descriptors.to_vec();
        self.inner.record_descriptors(descriptors);
    }
    fn record_address(&mut self, address: &str) {
        self.address = Some(address.to_owned());
        self.inner.record_address(address);
    }
    fn record_handout_refusals(&mut self, refusals: &[handout::HandOutRefusal]) {
        self.handout_refusals = refusals.to_vec();
        self.inner.record_handout_refusals(refusals);
    }
    fn record_kits(&mut self, kits: &[typed::KitView]) {
        self.kits = kits.to_vec();
        self.inner.record_kits(kits);
    }
    fn record_failure(&mut self, kind: &typed::FailureKind) {
        self.failure = Some(kind.clone());
        self.inner.record_failure(kind);
    }
    fn record_closing_checklist(&mut self, lines: &[String]) {
        self.closing_checklist = lines.to_vec();
        self.inner.record_closing_checklist(lines);
    }
    fn record_other_plate_lines(&mut self, lines: &[String]) {
        self.other_plate_lines = lines.to_vec();
        self.inner.record_other_plate_lines(lines);
    }
    /// From its own field: the caller's `Io` is not asked.
    fn wants_row_needs(&self) -> bool {
        self.wants_rows
    }
    fn record_row_needs(&mut self, rows: &[typed::RowNeeds]) {
        self.rows = rows.to_vec();
        self.inner.record_row_needs(rows);
    }
    fn record_closing_items(&mut self, items: &[typed::ChecklistItem]) {
        self.closing_items = items.to_vec();
        self.inner.record_closing_items(items);
    }
}

impl Capture<'_> {
    /// Finish a run without retracting any callback that preceded a failure.
    fn finish_typed(self, report: Report, result: Result<u8, Failure>) -> TypedOutcome {
        let failure_kind = if result.is_err() { self.failure } else { None };
        TypedOutcome {
            outcome: finish(report, result, self.minted),
            kits: self.kits,
            failure_kind,
            closing_checklist: self.closing_checklist,
            other_plate_lines: self.other_plate_lines,
            rows: self.rows,
            check_all_epochs: self.check_all_epochs,
            closing_items: self.closing_items,
        }
    }
}

fn capture(io: &mut dyn Io) -> Capture<'_> {
    Capture {
        inner: io,
        minted: None,
        descriptors: Vec::new(),
        address: None,
        handout_refusals: Vec::new(),
        kits: Vec::new(),
        failure: None,
        closing_checklist: Vec::new(),
        other_plate_lines: Vec::new(),
        wants_rows: false,
        check_all_epochs: false,
        rows: Vec::new(),
        closing_items: Vec::new(),
    }
}

/// MD-13: a hex value in the lower case `mr`'s parsers give it.
fn lower(v: &mut Option<String>) {
    if let Some(s) = v.as_mut() {
        s.make_ascii_lowercase();
    }
}

/// As `mr`'s `main`: a usage failure drops the usage-quiet trailer lines.
fn finish<T>(mut report: Report, result: Result<u8, Failure>, value: T) -> Outcome<T> {
    if matches!(&result, Err(f) if f.code == crate::app::exit_codes::USAGE) {
        report.drop_usage_quiet();
    }
    Outcome {
        report,
        result: result.map(|c| (c, value)),
    }
}

/// `mr create`: the card a run mints (`None` when it fails before the mint).
pub fn create(
    req: CreateRequest,
    network: Network,
    io: &mut dyn Io,
) -> Outcome<Option<MintedCard>> {
    let mut cap = capture(io);
    let mut report = Report::default();
    let result = crate::app::create::run(&req, network, &mut report, &mut cap);
    let minted = cap.minted.take();
    finish(report, result, minted)
}

/// Create with structured kit, spending and refusal data, preserving the
/// existing create result and both output channels.
///
/// This is not a template-only preview. Requests failing before kit preparation
/// return empty kit data; a later failure retains callbacks already made.
///
/// `rows` holds each row's hand-out needs as the creator's kit notes state
/// them, `check_all_epochs` the request's flag, and `closing_items` the
/// closing checklist's lines with their sources (API M0R spec §6). For
/// `rows` a call pays one more pass of the row sweeps than [`create`] does.
/// A need is what the kit note says, not a record that anyone consented.
pub fn create_typed(req: CreateRequest, network: Network, io: &mut dyn Io) -> TypedOutcome {
    let mut cap = capture(io);
    cap.wants_rows = true;
    cap.check_all_epochs = req.check_all_epochs;
    let mut report = Report::default();
    let result = crate::app::create::run(&req, network, &mut report, &mut cap);
    cap.finish_typed(report, result)
}

/// `mr verify`: exit code 0 when every check passed, 1 when one failed.
/// `set_id` and `digest` are lower-cased first, as `mr`'s parser does (MD-13).
pub fn verify(mut req: VerifyRequest, network: Network, io: &mut dyn Io) -> Outcome<()> {
    lower(&mut req.set_id);
    lower(&mut req.digest);
    let mut cap = capture(io);
    let mut report = Report::default();
    let result = crate::app::verify::run(&req, network, &mut report, &mut cap);
    finish(report, result, ())
}

/// `mr export`: the descriptors it listed (empty when it listed none).
pub fn export(
    req: ExportRequest,
    network: Network,
    io: &mut dyn Io,
) -> Outcome<Vec<WatchDescriptor>> {
    let mut cap = capture(io);
    let mut report = Report::default();
    let result = crate::app::export::run(&req, network, &mut report, &mut cap);
    let descriptors = std::mem::take(&mut cap.descriptors);
    finish(report, result, descriptors)
}

/// What [`record_plates`] makes its plates for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlateUse {
    /// To be made and kept: the plates of a card just made, its kits and its
    /// recovery sheet. Each names the wallet of every shape that uses its
    /// seat, by the keys of the call; a plate of a shape whose keys the call
    /// does not give is untied.
    Cut,
    /// To be read only: a check of a restore. Always untied: a plate made
    /// from a record at hand would name the wallet that the keys at hand
    /// make, and so vouch for another wallet's plate beside it.
    Read,
}

/// The mk1 plate for each of `keys` on `card`, as one value of its strings
/// separated by spaces: for a `[fingerprint/path]xpub` record the plate that
/// a `mk encode` line for it makes, tied or untied by `purpose`; an mk1 plate
/// as given. A key's `@i=` binding is kept. Refuses as `export` reads the
/// card and the keys, a record at no seat path of the card, and a record
/// that satisfies no seat at its path (spec §4); never puts the card's
/// fingerprint on a record. Prints nothing; mints no card.
pub fn record_plates(
    card: Vec<String>,
    keys: Vec<String>,
    network: Network,
    purpose: PlateUse,
) -> Result<Vec<String>, Failure> {
    let mut report = Report::default();
    let c = crate::app::common::read_card(&card, network)?;
    let sc = crate::app::common::seating_card(&c, network);
    let paths = sc.paths()?;
    let slots = crate::app::seat::slots(&sc)?;
    let read = crate::app::keys::read("--keys", &keys, None, &mut report)?;
    let cut = match purpose {
        PlateUse::Cut => Some(cut_ties(&c, &sc, &read)?),
        PlateUse::Read => None,
    };
    let shapes = sc.shapes();
    let mut out = Vec::with_capacity(read.inputs.len());
    for (i, k) in read.inputs.iter().enumerate() {
        let text = if k.is_plate() {
            read.texts[i].join(" ")
        } else if paths.contains(&k.path) {
            let at: Vec<&crate::plates::Slot> = slots.iter().filter(|s| s.path == k.path).collect();
            if !at.iter().any(|s| crate::plates::satisfies(k, s)) {
                let f = k.fingerprint.map(|f| f.to_string()).unwrap_or_default();
                let p = crate::plates::show_path(&k.path);
                let zero = Some(bitcoin::bip32::Fingerprint::from([0u8; 4]));
                let msg = if let Some(z) = at.iter().find(|s| s.fingerprint == zero) {
                    format!(
                        "record {}: at seat @{}'s path {p} it carries fingerprint {f}, and the card declares master fingerprint 00000000 for seat @{}: give it as `[00000000/{}]XPUB`, the record its signer exports at {p} with 00000000 in place of its fingerprint",
                        k.position, z.seat, z.seat, k.path
                    )
                } else if let [one] = &at[..] {
                    format!(
                        "record {}: at seat @{}'s path {p} it carries fingerprint {f}, but the card declares {} for seat @{}: most likely another wallet's record, or the seat's seed exported without its passphrase",
                        k.position,
                        one.seat,
                        one.fingerprint.map(|c| c.to_string()).unwrap_or_default(),
                        one.seat
                    )
                } else {
                    let list: Vec<String> = at
                        .iter()
                        .filter_map(|s| s.fingerprint.map(|c| format!("@{} {c}", s.seat)))
                        .collect();
                    format!(
                        "record {}: it carries fingerprint {f}, which no seat at {p} declares ({}): most likely another wallet's record, or the seat's seed exported without its passphrase",
                        k.position,
                        list.join(", ")
                    )
                };
                return Err(Failure::no(msg));
            }
            let bound = read
                .bindings
                .iter()
                .find(|(_, p)| **p == k.position)
                .map(|(s, _)| *s);
            if let Some(i) = bound {
                match slots.get(i as usize) {
                    None => {
                        return Err(Failure::invalid(format!(
                            "record {}: it is bound to seat @{i}, but this card has no seat @{i}",
                            k.position
                        )));
                    }
                    Some(slot) => {
                        if let Err(crate::error::Error::BindingNotSatisfying { why, .. }) =
                            crate::plates::check_satisfies_in(k, slot, &slots, None)
                        {
                            return Err(Failure::no(format!(
                                "record {}: it is bound to seat @{i}, but it does not satisfy seat @{i} ({why})",
                                k.position
                            )));
                        }
                    }
                }
            }
            let fp = k.fingerprint.filter(|_| sc.has_fingerprints());
            let used = (0u8..)
                .zip(&paths)
                .any(|(i, p)| *p == k.path && shapes.iter().any(|(_, s)| s.contains(&i)));
            if !used {
                return Err(Failure::invalid(format!(
                    "record {}: the key at {} is not used by this card. For a parent-only seat, make its plate with the parent card.",
                    k.position,
                    crate::plates::show_path(&k.path)
                )));
            }
            let named = cut.as_ref().map_or_else(Vec::new, |(ties, fills)| {
                let seats: Vec<u8> = (0u8..)
                    .zip(paths.iter().zip(fills))
                    .filter(|(i, (p, f))| {
                        **p == k.path
                            && bound.is_none_or(|b| b == *i)
                            && f.is_some_and(|x| crate::app::seat::same_xpub(&x, &k.xpub))
                    })
                    .map(|(i, _)| i)
                    .collect();
                ties.for_seats(&seats)
            });
            let kc = mk_codec::KeyCard::new(named, fp, k.path.clone(), k.xpub);
            mk_codec::encode(&kc)
                .map_err(|e| Failure::invalid(format!("record {}: {e}", k.position)))?
                .join(" ")
        } else {
            return Err(Failure::invalid(format!(
                "record {}: it is at no seat path of this card",
                k.position
            )));
        };
        out.push(
            match read.bindings.iter().find(|(_, p)| **p == k.position) {
                Some((seat, _)) => format!("@{seat}={text}"),
                None => text,
            },
        );
    }
    Ok(out)
}

/// The ties of `card` by the keys of a [`record_plates`] call, and the key
/// each seat has there, from the seating of them all. Keys that do not seat
/// together give none, so their plates are untied.
fn cut_ties(
    card: &crate::card::Card,
    sc: &crate::seating::SeatingCard,
    read: &crate::app::keys::Keys,
) -> Result<(crate::ties::CardTies, Vec<Option<bitcoin::bip32::Xpub>>), Failure> {
    let mut inputs = crate::seating::SeatingInputs::new(crate::plates::SeatVerb::Export);
    // A record is a key here, as in `verify`.
    inputs.record_verb = Some(crate::plates::SeatVerb::Verify);
    inputs.keys = &read.inputs;
    let seated = crate::seating::seat(sc, &inputs).and_then(|mut s| {
        s.apply_bindings(sc, &read.bindings, &read.inputs)?;
        Ok(s)
    });
    let fills: Vec<Option<bitcoin::bip32::Xpub>> = match seated {
        Ok(s) => s.seats.iter().map(|f| f.as_ref().map(|f| f.xpub)).collect(),
        Err(_) => vec![None; sc.letters.len()],
    };
    let ties = crate::ties::CardTies::of_card_with(card, &|i| {
        fills.get(usize::from(i)).copied().flatten()
    })?;
    Ok((ties, fills))
}

/// One spending path of a member, with the weight of an input that spends by
/// it ([`input_weights`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputWeight {
    /// The path: its keys by card seat, its locks at the member's epoch, and
    /// whether it is a `tr()` key path.
    pub path: crate::paths::Path,
    /// The input's largest weight in WU, its outpoint, sequence and scriptSig
    /// included: the value of `weight` in Bitcoin Core's `inputs` (`send`,
    /// `walletcreatefundedpsbt`) or `input_weights` (`fundrawtransaction`).
    pub weight_wu: u64,
}

/// The weight of an input that spends from member (`epoch`, `slot`) of
/// `card`, one entry per spending path (API §3.13), so a caller can fund a
/// spend Core cannot size itself, a taproot one by its script too. For a
/// `thresh` it is the path's largest set of signatures. A Schnorr signature
/// counts 65 bytes, its sighash byte included, and an ECDSA one 72, the
/// largest standard one; with a hash lock its 32-byte preimage counts too.
/// A signer that does not make low-S ECDSA signatures needs 1 weight unit
/// more per signature (4 at a `pkh` or `sh(multi)` member).
/// The input signed can be lighter: each byte a signature is shorter takes 1
/// weight unit off, 4 at a `pkh` or `sh(multi)` member. Bitcoin Core's own
/// ECDSA signatures are a byte shorter, so an `sh(multi)` input with 6 of them
/// is at least 24 below its figure, and the fee paid is higher by as much.
/// The caller picks the path it signs by, or the largest entry when it does
/// not know: a smaller one than the path used pays too little fee.
///
/// `shape` is `mr member`'s `--shape` (`None`: 0). It reads no key and no
/// seed, prints nothing and hands nothing out, so no guardrail runs; it
/// refuses a card, a shape or a member `mr member --for-spend` refuses.
pub fn input_weights(
    card: Vec<String>,
    shape: Option<usize>,
    epoch: u64,
    slot: usize,
    network: Network,
) -> Result<Vec<InputWeight>, Failure> {
    let c = crate::app::common::read_card(&card, network)?;
    let shape = crate::app::common::card_shape(&c, shape)?;
    let ev = shape.evaluator();
    let m = ev.member(epoch, slot)?;
    if let Some(e) = crate::guard::bare_sh_slot(ev, slot) {
        return Err(e.into());
    }
    if !m.valid {
        return Err(crate::Error::InvalidMember { epoch, slot }.into());
    }
    crate::guard::row_check(ev, slot, &[epoch])?;
    let seats = shape.card_seat_map();
    Ok(crate::cost::tree_max_weights(m.tree()?)?
        .into_iter()
        .map(|c| InputWeight {
            path: seats.path_to_card(&c.path),
            weight_wu: c.weight_wu,
        })
        .collect())
}

/// `mr address`: the address it derived (`None` when it refused).
/// `kits_updated` is lower-cased first, as `mr`'s parser does (MD-13).
pub fn address(
    mut req: AddressRequest,
    network: Network,
    io: &mut dyn Io,
) -> Outcome<Option<String>> {
    lower(&mut req.kits_updated);
    let mut cap = capture(io);
    let mut report = Report::default();
    let result = crate::app::address::run(&req, network, &mut report, &mut cap);
    let address = cap.address.take();
    finish(report, result, address)
}

/// The card's first receivable epoch on the shape at the tip, at slot 0
/// (`Evaluator::try_first_receivable_epoch` at `min_lead`, spec §5), the
/// epoch `mr create` prints as the earliest it will hand out; where the
/// shape's deadlines are its `after()` locks, the earliest epoch
/// `mr address` hands out at slot 0 without `--accept-deadline`. `None`
/// when it refused or when no epoch is receivable; it refuses as `mr
/// address` does on the card, the chain, the shape and the tip; when no epoch is receivable it is
/// `Ok((0, None))`, code 0 and no `mr:` line (errata E89). It
/// takes no `--kits-updated`: `mr address` refuses a retired or later
/// card at the hand-out.
pub fn first_receivable_epoch(
    req: FirstReceivableEpochRequest,
    network: Network,
    io: &mut dyn Io,
) -> Outcome<Option<u64>> {
    let _ = io;
    let mut report = Report::default();
    match crate::app::address::first_receivable_epoch(&req, network, &mut report) {
        Ok(e) => finish(report, Ok(0), e),
        Err(f) => finish(report, Err(f), None),
    }
}

/// `mr member --as policy` (without `--for-spend`): the registration policy it
/// prints, as `Bip388Policy::for_registration` gives it. `None` when it
/// refused; it refuses where `mr member --as policy` refuses, with the same
/// code and text, and its report holds what `mr member --as policy` prints.
/// `kits_updated` is lower-cased first, as `mr`'s parser does (MD-13).
pub fn member_policy(
    mut req: MemberRequest,
    network: Network,
    io: &mut dyn Io,
) -> Outcome<Option<RegistrationPolicy>> {
    lower(&mut req.kits_updated);
    let mut report = Report::default();
    match crate::app::member::run(&req, MemberForm::Policy, false, network, &mut report, io) {
        Ok((code, value)) => finish(report, Ok(code), value),
        Err(f) => finish(report, Err(f), None),
    }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    #[test]
    fn typed_capture_retains_callbacks_after_later_failure() {
        let kit = typed::KitView {
            name: "alice".into(),
            role: typed::RoleKind::Creator,
            ms1_plates: vec!['A'],
            mk1_plates: vec![0],
            root_plates: vec![],
            card_mode: None,
            lines: vec!["  ms1 plate of A".into()],
            plate_lines: vec!["kit alice, ms1 plate of A: engrave letter A".into()],
            notes: vec!["    a public note".into()],
            refuges: vec![],
        };
        let mut inner = ScriptedIo::new("");
        let mut cap = capture(&mut inner);
        cap.record_kits(std::slice::from_ref(&kit));
        cap.record_other_plate_lines(&["an extra plate".into()]);
        cap.record_closing_checklist(&["  - keep the card".into()]);
        let row = typed::RowNeeds {
            shape: 0,
            shape_tagged: false,
            slot: 1,
            needs: vec!["--open-slot"],
            reorder_later: None,
            checked_to: Some(5),
            window_may_refuse_later: false,
            line: "slot 1: a line".into(),
        };
        let item = typed::ChecklistItem {
            source: typed::ChecklistSource::SignerScreen,
            shape: Some(0),
            text: "keep the card".into(),
        };
        // A `capture` not made by `create_typed` does not ask for the rows.
        assert!(!cap.wants_row_needs());
        cap.record_row_needs(std::slice::from_ref(&row));
        cap.record_closing_items(std::slice::from_ref(&item));
        let mut report = Report::default();
        report.line("earlier output");
        let out = cap.finish_typed(report, Err(Failure::invalid("later failure")));
        assert_eq!(out.kits, vec![kit]);
        assert_eq!(out.other_plate_lines, ["an extra plate"]);
        assert_eq!(out.closing_checklist, ["  - keep the card"]);
        assert_eq!(out.rows, vec![row]);
        assert_eq!(out.closing_items, vec![item]);
        assert!(!out.check_all_epochs);
        assert_eq!(out.failure_kind, None);
        assert_eq!(out.outcome.stdout(), "earlier output\n");
        assert_eq!(out.outcome.result.unwrap_err().message, "later failure");
    }
}
