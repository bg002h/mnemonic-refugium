//! The rows of "API M0 remaining" (`design/SPEC_mr_codec_api_m0_remaining.md`;
//! plan `design/IMPLEMENTATION_PLAN_mr_codec_api_m0_remaining.md`): each new
//! `mr_codec::api` call beside what `mr` prints for the same inputs.
//!
//! Every card is built from public test seeds (`m11_common::Fx`, testnet).
//! Every `api` call runs on a thread of `mr_codec::par::STACK_BYTES`. No
//! test pins an exit code number: a code is zero, non-zero, or the code `mr`
//! gives for the same inputs.
//!
//! `oh`, `time_card` and `marked` are copies of the private builders of
//! `m11_current.rs` (L76-L94), on `Fx`'s public fields.

use crate::m11_common;

use m11_common::*;
use mr_codec::api::typed::{ChecklistItem, ChecklistSource, RowNeeds};
use mr_codec::api::{
    self, AddressRequest, ChainRequest, CurrentAnswer, CurrentRequest, GuardRequest, HandOut,
    HandOutMode, HandOutRefusal, HandOutRequest, HandOutRun, HandOutWhat, HandedOut, Io,
    KeyRequest, LeadSource, LeadValue, LongestLead, LongestLeadRequest, MemberForm, MemberRequest,
    Network, PlateCheck, PlateProblem, PlateVerdict, RefusalKind, ScriptedIo, SeatCheckRequest,
    SeatFit, SeatTie, SlotResult, StubVerdict, TipRequest, VerifyRequest, WindowLead,
};
use mr_codec::current::LeadFacts;
use mr_codec::eval::EpochAxis;
use mr_codec::header::OwnMark;
use std::process::Output;

// ---- fixtures ---------------------------------------------------------------

/// Owner @0 at once, heir @1 at a height deadline (1,260,000 + 52,560·e).
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// The same at a time deadline.
const OH_TIME: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
/// Δ_time = 15,778,800 s (half a year).
const TIME_AXIS: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: Some(15_778_800),
    anchor_height: None,
    anchor_time: None,
};
const YEAR: i64 = 31_557_600;
const DAY: i64 = 86_400;
const CAP_WORDS: &str = "the most the heir's default scan covers";

fn oh(rows: &[&str]) -> Fx {
    Fx::new(OH).rows(rows)
}

fn time_card() -> Fx {
    Fx::new(OH_TIME).axis(TIME_AXIS)
}

fn marked(consent: bool, fx: Fx) -> Fx {
    let mut fx = fx;
    let n = fx.rows.len();
    fx.own_wallet = Some(vec![
        OwnMark::Marked {
            open_consent: consent,
        };
        n
    ]);
    fx
}

/// Runs `f` on a thread of `mr_codec::par::STACK_BYTES` (plan rule 5).
fn on_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

/// `mr current <strings> --network <fx's> --height --time <TIP> <rest>`.
fn mr_current_strings(fx: &Fx, strings: &[String], rest: &[&str]) -> Output {
    let mut a = args("current", strings, &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

fn mr_current(fx: &Fx, rest: &[&str]) -> Output {
    mr_current_strings(fx, &fx.strings(), rest)
}

fn tip() -> TipRequest {
    TipRequest {
        height: TIP.0 as u32,
        time: TIP.1 as u32,
        accept_tip: false,
    }
}

/// `--lead <years>y`.
fn years(y: i64) -> LeadValue {
    LeadValue {
        seconds: y * YEAR,
        text: format!("{y}y"),
    }
}

/// `mr current`'s default `--min-lead`: 30 days, text `30`.
fn min_30() -> LeadValue {
    LeadValue {
        seconds: 30 * DAY,
        text: "30".to_owned(),
    }
}

/// The request of `mr current <fx> --lead <lead> [--slot <slot>]` at `TIP`.
fn current_req(fx: &Fx, lead: LeadValue, slot: Option<usize>) -> CurrentRequest {
    CurrentRequest {
        card: fx.strings(),
        chain: ChainRequest::default(),
        shape: None,
        tip: tip(),
        lead,
        min_lead: min_30(),
        min_lead_given: false,
        slot,
        beyond_horizon: false,
    }
}

/// `api::current` on a `STACK_BYTES` thread.
fn api_current(fx: &Fx, req: CurrentRequest) -> Result<CurrentAnswer, api::Failure> {
    let network = fx.network;
    on_stack(move || api::current(req, network))
}

/// `api::longest_lead` for `slot` of `fx` at `TIP`, the default minimum lead.
fn api_longest(fx: &Fx, slot: usize) -> Option<LongestLead> {
    let req = LongestLeadRequest {
        card: fx.strings(),
        chain: ChainRequest::default(),
        shape: None,
        tip: tip(),
        slot,
        min_lead: min_30(),
        min_lead_given: false,
    };
    let network = fx.network;
    on_stack(move || api::longest_lead(req, network)).expect("longest_lead reads the card")
}

/// The text `mr` printed after `mr: ` (its last stderr block).
fn mr_message(o: &Output) -> String {
    let e = err(o);
    let at = e
        .find("mr: ")
        .unwrap_or_else(|| panic!("no `mr: ` in:\n{e}"));
    assert!(
        at == 0 || e[..at].ends_with('\n'),
        "`mr: ` starts no line in:\n{e}"
    );
    e[at + 4..]
        .strip_suffix('\n')
        .expect("ends with a newline")
        .to_owned()
}

/// `mr`'s `warning: ` lines, in order.
fn mr_warnings(o: &Output) -> Vec<String> {
    err(o)
        .lines()
        .filter_map(|l| l.strip_prefix("warning: "))
        .map(str::to_owned)
        .collect()
}

/// `needles` are lines of `hay`, in that order (other lines may lie between).
#[track_caller]
fn lines_in_order(hay: &str, needles: &[String]) {
    let mut it = hay.lines();
    for n in needles {
        assert!(
            it.any(|l| l == n),
            "line {n:?} missing, or out of order, in:\n{hay}"
        );
    }
}

/// The epoch, lines and facts of `a`'s entry `i`, which must be an epoch.
#[track_caller]
fn epoch_of(a: &CurrentAnswer, i: usize) -> (u64, Vec<String>, LeadFacts) {
    match &a.slots[i].result {
        SlotResult::Epoch { epoch, lines, .. } => (*epoch, lines.clone(), a.slots[i].facts),
        other => panic!("slot entry {i} is no epoch: {other:?}"),
    }
}

/// The refusal text and facts of `a`'s entry `i`, which must be a refusal.
#[track_caller]
fn refused_of(a: &CurrentAnswer, i: usize) -> (String, LeadFacts) {
    match &a.slots[i].result {
        SlotResult::Refused { text } => (text.clone(), a.slots[i].facts),
        other => panic!("slot entry {i} is no refusal: {other:?}"),
    }
}

// ---- M0R-1: `api::current` and `api::longest_lead` ---------------------------

#[test]
fn m0r_current_facts_same_outcome() {
    // An epoch within the scan: no lead fact.
    let fx = oh(&[]);
    let o = mr_current(&fx, &["--lead", "2y"]);
    code(&o, 0);
    let a = api_current(&fx, current_req(&fx, years(2), None)).unwrap();
    assert_eq!(a.slots.len(), 1);
    assert_eq!(a.slots[0].slot, 0);
    let (e, lines, facts) = epoch_of(&a, 0);
    let mut want = vec![format!("slot 0: epoch {e}")];
    want.extend(lines);
    lines_in_order(&out(&o), &want);
    assert_eq!(facts, LeadFacts::default());

    // The at-most refusal: `mr`'s text, and the lead as a fact.
    let fx = time_card();
    let o = mr_current(&fx, &["--lead", "10y"]);
    assert_ne!(o.status.code(), Some(0));
    let a = api_current(&fx, current_req(&fx, years(10), None)).unwrap();
    assert_eq!(a.slots.len(), 1);
    let (text, facts) = refused_of(&a, 0);
    assert_eq!(text, mr_message(&o));
    assert!(facts.at_most.is_some(), "{facts:?}");
    assert_eq!(facts.cap, None);

    // The cap line: `mr`'s lines, and the lead achieved as a fact.
    let fx = oh(&[]);
    let o = mr_current(&fx, &["--lead", "12y"]);
    code(&o, 0);
    let a = api_current(&fx, current_req(&fx, years(12), None)).unwrap();
    let (e, lines, facts) = epoch_of(&a, 0);
    assert!(lines.iter().any(|l| l.contains(CAP_WORDS)), "{lines:?}");
    let mut want = vec![format!("slot 0: epoch {e}")];
    want.extend(lines);
    lines_in_order(&out(&o), &want);
    assert!(facts.cap.is_some(), "{facts:?}");
    assert_eq!(facts.at_most, None);
}

#[test]
fn m0r_current_refused_at_most() {
    let fx = time_card();
    let o = mr_current(&fx, &["--lead", "10y"]);
    assert_ne!(o.status.code(), Some(0));
    let a = api_current(&fx, current_req(&fx, years(10), None)).unwrap();
    let (text, facts) = refused_of(&a, 0);
    assert_eq!(text, mr_message(&o));
    assert!(
        text.contains("a lead of at most 2,770 days still reaches epoch 12"),
        "{text}"
    );
    assert_eq!(facts.at_most, Some((2770 * DAY, 12)));
}

#[test]
fn m0r_current_cap_fact() {
    let fx = oh(&[]);
    let o = mr_current(&fx, &["--lead", "12y"]);
    code(&o, 0);
    let a = api_current(&fx, current_req(&fx, years(12), None)).unwrap();
    let (_, lines, facts) = epoch_of(&a, 0);
    // The cap line `mr` prints is one of the slot's lines.
    let cap: Vec<&String> = lines.iter().filter(|l| l.contains(CAP_WORDS)).collect();
    assert_eq!(cap.len(), 1, "{lines:?}");
    assert_eq!(
        cap[0],
        "lead 10.7 years: the most the heir's default scan covers"
    );
    assert!(out(&o).lines().any(|l| l == cap[0]), "{}", out(&o));
    let g = facts.cap.expect("the cap line's lead achieved");
    assert_eq!(i128::from(g) * 10 / i128::from(YEAR), 107);
    // A lead no epoch of the slot meets is answered at e_hi with the same
    // cap line (the other place `current` prints it; whole-diff M0R-1 I-1):
    // the same fact.
    let o = mr_current(&fx, &["--lead", "9999y"]);
    code(&o, 0);
    assert!(out(&o).lines().any(|l| l == cap[0]), "{}", out(&o));
    let a = api_current(&fx, current_req(&fx, years(9999), None)).unwrap();
    let (_, lines, facts) = epoch_of(&a, 0);
    assert!(lines.contains(cap[0]), "{lines:?}");
    assert_eq!(facts.cap, Some(g));
    assert_eq!(facts.at_most, None);
}

#[test]
fn m0r_current_answers_as_mr() {
    let fx = oh(&[]);
    let o = mr_current(&fx, &["--lead", "2y"]);
    code(&o, 0);
    let a = api_current(&fx, current_req(&fx, years(2), None)).unwrap();
    assert_eq!(a.shape, 0);
    assert!(!a.epochless);
    assert!(!a.tip_lines.is_empty());
    let SlotResult::Epoch {
        epoch,
        lines,
        warnings,
        migration,
        open_row,
        migrating,
        ..
    } = &a.slots[0].result
    else {
        panic!("no epoch: {:?}", a.slots[0].result);
    };
    assert!(!open_row);
    assert!(migrating.is_empty());
    // stdout: the tip lines, the slot's answer, its lines, the migration
    // line; `mr` adds only the shape heading.
    let mut want = a.tip_lines.clone();
    want.push(format!("slot 0: epoch {epoch}"));
    want.extend(lines.iter().cloned());
    want.push(migration.clone());
    let heading = fx.card().shape(0).unwrap().label();
    let printed = out(&o);
    let mut got: Vec<&str> = printed.lines().collect();
    let at = got
        .iter()
        .position(|l| *l == heading)
        .expect("the shape heading");
    got.remove(at);
    assert_eq!(got, want);
    // stderr: the run's warnings are `mr`'s `warning: ` lines (this slot
    // adds none of its own).
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(mr_warnings(&o), a.warnings);
    // That run warns of nothing; a `--lead` below `--min-lead` does (the
    // floored lead), and the warning is `mr`'s line.
    let o = mr_current(&fx, &["--lead", "10d"]);
    code(&o, 0);
    let ten_days = LeadValue {
        seconds: 10 * DAY,
        text: "10d".to_owned(),
    };
    let a = api_current(&fx, current_req(&fx, ten_days, None)).unwrap();
    assert_eq!(a.warnings.len(), 1, "{:?}", a.warnings);
    assert!(a.warnings[0].starts_with("--lead 10d is below --min-lead 30"));
    assert_eq!(mr_warnings(&o), a.warnings);
}

#[test]
fn m0r_current_marked_rows_without_slot() {
    let fx = marked(false, oh(&["keep shift:+1"]));
    // Without `slot`: slot 0, then the marked row.
    let o = mr_current(&fx, &["--lead", "5y"]);
    code(&o, 0);
    let a = api_current(&fx, current_req(&fx, years(5), None)).unwrap();
    assert_eq!(a.slots.len(), 2);
    assert_eq!((a.slots[0].slot, a.slots[0].own_wallet), (0, false));
    assert_eq!((a.slots[1].slot, a.slots[1].own_wallet), (1, true));
    let (e0, _, _) = epoch_of(&a, 0);
    let (e1, _, _) = epoch_of(&a, 1);
    has(&o, &format!("slot 0: epoch {e0}\n"));
    has(&o, &format!("wallet at slot 1: epoch {e1}\n"));
    // With `slot`: that slot only, not as a marked row.
    let o = mr_current(&fx, &["--lead", "5y", "--slot", "1"]);
    code(&o, 0);
    let a = api_current(&fx, current_req(&fx, years(5), Some(1))).unwrap();
    assert_eq!(a.slots.len(), 1);
    assert_eq!((a.slots[0].slot, a.slots[0].own_wallet), (1, false));
    let (e, _, _) = epoch_of(&a, 0);
    has(&o, &format!("slot 1: epoch {e}\n"));
    lacks(&o, "wallet at slot");
}

#[test]
fn m0r_current_card_failure_as_mr() {
    let fx = oh(&[]);
    // One character of the card changed (a data character, to another of
    // the bech32 alphabet).
    let mut strings = fx.strings();
    let mut chars: Vec<char> = strings[0].chars().collect();
    let at = chars.len() / 2;
    chars[at] = if chars[at] == 'q' { 'p' } else { 'q' };
    strings[0] = chars.into_iter().collect();
    let o = mr_current_strings(&fx, &strings, &["--lead", "2y"]);
    let mr_code = o.status.code().expect("an exit code");
    assert_ne!(mr_code, 0);
    let mut req = current_req(&fx, years(2), None);
    req.card = strings;
    let f = api_current(&fx, req).expect_err("the card does not read");
    assert_eq!(f.message, mr_message(&o));
    assert_eq!(i32::from(f.code), mr_code);
}

#[test]
fn m0r_longest_lead_refusal_at_most() {
    let fx = time_card();
    assert_eq!(fx.card().header.horizon, None, "the default horizon, 10");
    let o = mr_current(&fx, &["--slot", "0", "--lead", "10y", "--min-lead", "30"]);
    assert_ne!(o.status.code(), Some(0));
    has(&o, "a lead of at most 2,770 days");
    assert_eq!(
        api_longest(&fx, 0),
        Some(LongestLead {
            seconds: 2770 * DAY,
            source: LeadSource::RefusalAtMost,
        })
    );
}

#[test]
fn m0r_longest_lead_cap_line() {
    let fx = Fx::new(OH).rows(&["keep shift:-2"]);
    let o = mr_current(&fx, &["--slot", "1", "--lead", "10y"]);
    code(&o, 0);
    has(
        &o,
        "lead 8.9 years: the most the heir's default scan covers\n",
    );
    // 8.9 years at 365.25 days, rounded down: 3,250 days (280,800,000 s).
    assert_eq!(3250 * DAY, 280_800_000);
    assert_eq!(
        api_longest(&fx, 1),
        Some(LongestLead {
            seconds: 3250 * DAY,
            source: LeadSource::CapLine,
        })
    );
}

#[test]
fn m0r_longest_lead_horizon() {
    let fx = Fx::new(OH);
    // The horizon lead is met within e_hi: an epoch, and no cap line.
    let o = mr_current(&fx, &["--slot", "0", "--lead", "10y"]);
    code(&o, 0);
    has(&o, "slot 0: epoch ");
    lacks(&o, CAP_WORDS);
    assert_eq!(
        api_longest(&fx, 0),
        Some(LongestLead {
            seconds: 10 * YEAR,
            source: LeadSource::Horizon,
        })
    );
    // "The horizon itself" is the card's, not the default (whole-diff
    // M0R-1 I-2): a card whose header says 20 years.
    let mut fx = Fx::new(OH);
    fx.horizon = Some(20);
    assert_eq!(fx.card().header.horizon, Some(20));
    let o = mr_current(&fx, &["--slot", "0", "--lead", "20y"]);
    code(&o, 0);
    has(&o, "slot 0: epoch ");
    lacks(&o, CAP_WORDS);
    assert_eq!(
        api_longest(&fx, 0),
        Some(LongestLead {
            seconds: 20 * YEAR,
            source: LeadSource::Horizon,
        })
    );
}

#[test]
fn m0r_longest_lead_none_within_scan() {
    let fx = oh(&["keep shift:-24"]);
    // The within-scan refusal at the horizon lead: `current` offers no lead.
    let o = mr_current(&fx, &["--slot", "1", "--lead", "10y"]);
    assert_ne!(o.status.code(), Some(0));
    has(&o, "within the heir's scan this slot gives no lead of");
    assert_eq!(api_longest(&fx, 1), None);
}

// ---- M0R-2: `api::hand_out` --------------------------------------------------
//
// `THREE` is `m11_address.rs`'s template; the `G…` and `PLATE…` constants are
// the signet set of `api_parity.rs` (L21-L22, L588-L590), the wallets bacon
// and zebra: public test data, copied because those files' items are private.

/// @1 after 52,560 blocks from each deposit, @2 at a deadline.
const THREE: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),and_v(v:pkh(@2),after(1260000)))))";
const GCARD: &str = "mr1ppgqs30yd2rzqqgl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkjra00f9wjrukv";
const GSC0: &str = "d4b55973d663a7a1:@0=sc:8c9f-1fd4-c9cf-b12d-3f25-c97f-8c2e-fde1";
const GSC1: &str = "d4b55973d663a7a1:@1=sc:a63b-8905-6a60-0b1a-aad8-f6b0-3712-bd7f";
const PLATE0: &str = "mk1qpe88wpqqsqs464za2dx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7gyfjmqank3knfxx mk1qpe88wppgwfe0xylqnymu87dk285xpcr597g4eyzh29tyvrw9ejqgqhkrlw43s0dmzrjhavp078mwhgwft5unnhzkumsmzh2ys08lyfdq";
const PLATE1: &str = "mk1qplq0wpqqsqs464zafwn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7jw49rgyrxvqy6c75 mk1qplq0wpp9fq27ft6c2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv3ls8h9u5futln6j2m7t8pfq";
/// The signet set's tip (`api_parity.rs` `TIP`).
const SIGNET_TIP: (u32, u32) = (324_700, 1_790_985_704);

/// An `Io` that counts what it is asked and keeps each
/// `record_handout_refusals` call; everything else is `ScriptedIo`'s.
struct Recorder {
    inner: ScriptedIo,
    asked: usize,
    calls: Vec<Vec<HandOutRefusal>>,
}

type Answer = Result<Option<zeroize::Zeroizing<String>>, api::Failure>;

impl Io for Recorder {
    fn ask(&mut self, question: &str) -> Answer {
        self.asked += 1;
        self.inner.ask(question)
    }
    fn ask_until_empty(&mut self, question: &str) -> Answer {
        self.asked += 1;
        self.inner.ask_until_empty(question)
    }
    fn ask_secret(&mut self, question: &str) -> Answer {
        self.asked += 1;
        self.inner.ask_secret(question)
    }
    fn stderr_line(&mut self, line: &str) {
        self.inner.stderr_line(line);
    }
    fn stdout_is_terminal(&self) -> bool {
        self.inner.stdout_is_terminal()
    }
    fn heir_file_check(&mut self, path: &std::path::Path) -> Result<(), api::Failure> {
        self.inner.heir_file_check(path)
    }
    fn heir_file_write(
        &mut self,
        path: &std::path::Path,
        bytes: &[u8],
    ) -> Result<bool, api::Failure> {
        self.inner.heir_file_write(path, bytes)
    }
    fn record_handout_refusals(&mut self, refusals: &[HandOutRefusal]) {
        self.calls.push(refusals.to_vec());
    }
}

/// What the `Io` of a run saw.
struct Seen {
    /// Every byte printed at once on stderr.
    said: String,
    /// How many questions it was asked.
    asked: usize,
    /// Each `record_handout_refusals` call.
    calls: Vec<Vec<HandOutRefusal>>,
}

/// Runs `call` with a [`Recorder`] on a `STACK_BYTES` thread.
fn with_recorder<T: Send + 'static>(
    call: impl FnOnce(&mut Recorder) -> T + Send + 'static,
) -> (T, Seen) {
    on_stack(move || {
        let mut io = Recorder {
            inner: ScriptedIo::new(""),
            asked: 0,
            calls: Vec::new(),
        };
        let v = call(&mut io);
        let seen = Seen {
            said: io.inner.stderr().to_owned(),
            asked: io.asked,
            calls: io.calls,
        };
        (v, seen)
    })
}

/// `api::hand_out` of what `what` builds (the requests hold seeds, so they
/// are built on the thread, never cloned).
fn hand(
    mode: HandOutMode,
    lead_used_seconds: i64,
    network: mr_codec::Network,
    what: impl FnOnce() -> HandOutWhat + Send + 'static,
) -> (HandOut, Seen) {
    with_recorder(move |io| {
        let req = HandOutRequest {
            mode,
            what: what(),
            lead_used_seconds,
        };
        api::hand_out(req, network, io)
    })
}

#[track_caller]
fn ran(h: HandOut) -> HandOutRun {
    match h {
        HandOut::Ran(r) => r,
        HandOut::NotRun { forbidden } => panic!("not run: {forbidden:?}"),
    }
}

/// The consent flags of `g`, and `--min-lead` when it is not the default.
fn guard_flags(g: &GuardRequest) -> Vec<String> {
    let mut v: Vec<String> = [
        (g.open_slot, "--open-slot"),
        (g.accept_clamped, "--accept-clamped"),
        (g.reorder_slot, "--reorder-slot"),
        (g.lockup_slot, "--lockup-slot"),
        (g.lockup_no_window, "--lockup-no-window"),
        (g.accept_deadline, "--accept-deadline"),
        (g.beyond_horizon, "--beyond-horizon"),
    ]
    .into_iter()
    .filter(|(set, _)| *set)
    .map(|(_, flag)| flag.to_owned())
    .collect();
    if g.min_lead != 30 {
        v.extend(["--min-lead".to_owned(), g.min_lead.to_string()]);
    }
    v
}

/// An address of an `Fx` card at `TIP`, every owner's seed given: the request
/// equal to `m11_address.rs`'s `at`, and the `mr address` run of the same.
#[derive(Clone)]
struct Addr {
    fx: Fx,
    epoch: u64,
    slot: usize,
    index: u32,
    guards: GuardRequest,
    compromised: bool,
}

impl Addr {
    fn at(fx: Fx, epoch: u64, slot: usize) -> Addr {
        Addr {
            fx,
            epoch,
            slot,
            index: 0,
            guards: GuardRequest::default(),
            compromised: false,
        }
    }

    /// With consents (or a minimum lead) set.
    fn with(mut self, f: impl FnOnce(&mut GuardRequest)) -> Addr {
        f(&mut self.guards);
        self
    }

    fn req(&self) -> AddressRequest {
        let mut a = AddressRequest {
            card: self.fx.strings(),
            epoch: self.epoch,
            slot: self.slot,
            index: self.index,
            tip: tip(),
            guards: self.guards.clone(),
            compromised: self.compromised,
            ..Default::default()
        };
        a.seeds.seeds = self.fx.owners.iter().map(ms1_of).collect();
        a
    }

    /// `mr address` with the same inputs.
    fn mr(&self) -> Output {
        let mut a = args("address", &self.fx.strings(), &[]);
        a.extend(["--network".to_owned(), self.fx.network.to_string()]);
        a.extend(tip_args());
        a.extend([
            "--epoch".to_owned(),
            self.epoch.to_string(),
            "--slot".to_owned(),
            self.slot.to_string(),
            "--index".to_owned(),
            self.index.to_string(),
            "--seeds".to_owned(),
        ]);
        a.extend(self.fx.owners.iter().map(ms1_of));
        a.extend(guard_flags(&self.guards));
        if self.compromised {
            a.push("--compromised".to_owned());
        }
        mr(&a)
    }

    /// `api::hand_out` of this address.
    fn hand(&self, mode: HandOutMode, lead_used_seconds: i64) -> (HandOut, Seen) {
        let me = self.clone();
        hand(mode, lead_used_seconds, self.fx.network, move || {
            HandOutWhat::Address(me.req())
        })
    }

    /// A `Receive` run at a lead used of 30 days.
    #[track_caller]
    fn receive(&self) -> (HandOutRun, Seen) {
        let (h, seen) = self.hand(HandOutMode::Receive, 30 * DAY);
        (ran(h), seen)
    }
}

/// The run's failure message; panics when it passed.
#[track_caller]
fn failure_of<T>(o: &api::Outcome<T>) -> String {
    match &o.result {
        Err(f) => f.message.clone(),
        Ok((code, _)) => panic!("the run passed (code {code}):\n{}", o.stdout()),
    }
}

/// The run passed with exit code 0.
#[track_caller]
fn passed<T>(o: &api::Outcome<T>) {
    match &o.result {
        Ok((code, _)) => assert_eq!(*code, 0),
        Err(f) => panic!("the run failed: {}", f.message),
    }
}

/// `o` is `mr`'s run `m` byte for byte: the exit code, stdout, and stderr
/// (what the `Io` printed at once, then the report's).
#[track_caller]
fn same_as_mr<T>(o: &api::Outcome<T>, said: &str, m: &Output) {
    assert_eq!(m.status.code(), Some(i32::from(o.code())), "exit code");
    assert_eq!(out(m), o.stdout(), "stdout");
    assert_eq!(err(m), format!("{said}{}", o.stderr().as_str()), "stderr");
}

/// Two outcomes print the same bytes and exit alike.
#[track_caller]
fn same_bytes<A, B>(a: &api::Outcome<A>, b: &api::Outcome<B>) {
    assert_eq!(a.code(), b.code(), "exit code");
    assert_eq!(a.stdout(), b.stdout(), "stdout");
    assert_eq!(a.stderr().as_str(), b.stderr().as_str(), "stderr");
}

/// The refusals of `guard` among `refusals`.
fn of_guard<'a>(refusals: &'a [HandOutRefusal], guard: &str) -> Vec<&'a HandOutRefusal> {
    refusals.iter().filter(|r| r.guard == guard).collect()
}

/// The one refusal of `guard`, which must have `kind` and `flag`.
#[track_caller]
fn one_of(refusals: &[HandOutRefusal], guard: &str, kind: RefusalKind, flag: &str) {
    let v = of_guard(refusals, guard);
    assert_eq!(
        v.len(),
        1,
        "one refusal of guard {guard:?} in {refusals:#?}"
    );
    assert_eq!((v[0].kind, v[0].flag.as_str()), (kind, flag), "{:#?}", v[0]);
}

/// Slot 1 of `add-wait:144 shift:-2` at epoch 0 with `--lockup-slot
/// --accept-deadline --min-lead <days>`: its lock-up window refuses, and
/// its longest lead is the scan cap's (8.9 years), where slot 0's is the
/// horizon's (the M0R-2 review's I-1: the lead search reads the request's
/// slot and minimum lead).
fn shifted_window(min_lead_days: u32) -> Addr {
    Addr::at(oh(&["add-wait:144 shift:-2"]), 0, 1).with(|g| {
        g.lockup_slot = true;
        g.accept_deadline = true;
        g.min_lead = min_lead_days;
    })
}

fn lockup_row() -> Addr {
    Addr::at(oh(&["add-wait:144 keep"]), 0, 1)
}

/// The lock-up row with its consent, at `--min-lead 2000`: its window is
/// short (`m11_address_flag_lockup_no_window`).
fn short_window() -> Addr {
    lockup_row().with(|g| {
        g.lockup_slot = true;
        g.accept_deadline = true;
        g.min_lead = 2000;
    })
}

/// The reorder fixture of `m11_address.rs` (`m11_address_flag_reorder_slot`).
fn reorder_row() -> Addr {
    Addr::at(Fx::new(THREE).rows(&["keep keep shift:-4"]), 0, 1).with(|g| g.open_slot = true)
}

/// The clamped fixture of `m11_address.rs` (`m11_address_flag_accept_clamped`).
fn clamped_row() -> Addr {
    Addr::at(oh(&["keep shift:-24"]), 0, 1).with(|g| {
        g.open_slot = true;
        g.accept_deadline = true;
    })
}

/// The row whose open lock is also its deadline (`handout.rs`'s
/// `if !open_refused` branch).
fn open_lock_row() -> Addr {
    Addr::at(oh(&["add-wait:5000 open"]), 0, 1)
}

/// Every refusing address fixture of the M0R-2 rows.
fn refusing_addresses() -> Vec<(&'static str, Addr)> {
    vec![
        ("open first", Addr::at(oh(&["add-wait:144 open"]), 0, 1)),
        ("reorder", reorder_row()),
        ("lock-up", lockup_row()),
        ("short window", short_window()),
        (
            "deadline",
            Addr::at(Fx::new(OH), 0, 0).with(|g| g.min_lead = 2000),
        ),
        ("beyond horizon", Addr::at(Fx::new(OH), 20, 0)),
        ("clamped", clamped_row()),
        ("open-lock deadline", open_lock_row()),
    ]
}

/// The fj3 `m_rvr` card `m` at `--shape 1 --epoch 1 --slot 1` with seeds B,
/// C and F (`api_parity.rs` `member_policy_fj3_refused`), as a member request.
fn rvr_member(m: &crate::fj1_common::Made, guards: GuardRequest) -> MemberRequest {
    let mut r = MemberRequest {
        card: m.strings.clone(),
        epoch: 1,
        shape: Some(1),
        slot: 1,
        guards,
        tip: tip(),
        ..Default::default()
    };
    r.seeds.seeds = rvr_seeds();
    r
}

/// The same member as an address request (index 0).
fn rvr_address(m: &crate::fj1_common::Made, guards: GuardRequest) -> AddressRequest {
    let mut r = AddressRequest {
        card: m.strings.clone(),
        epoch: 1,
        shape: Some(1),
        slot: 1,
        guards,
        tip: tip(),
        ..Default::default()
    };
    r.seeds.seeds = rvr_seeds();
    r
}

fn rvr_seeds() -> Vec<String> {
    vec![
        crate::fj1_common::words('B', 0),
        crate::fj1_common::words('C', 1),
        crate::fj1_common::words('F', 2),
    ]
}

/// The window-refusing member of `api_parity_member_policy_refuses_lockup_no_window`.
fn rvr_window_card() -> crate::fj1_common::Made {
    crate::fj3_common::m_rvr(
        "add-deadline-height:0 keep",
        "",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
    )
}

fn rvr_window_guards() -> GuardRequest {
    GuardRequest {
        lockup_slot: true,
        reorder_slot: true,
        ..Default::default()
    }
}

/// `Member(req, form)` of the signet set (`api_parity.rs` `member_policy_r1`).
fn signet_member() -> MemberRequest {
    MemberRequest {
        card: vec![GCARD.to_owned()],
        keys: KeyRequest {
            keys: vec![format!("@0={PLATE0}"), format!("@1={PLATE1}")],
            ..Default::default()
        },
        seat_checks: SeatCheckRequest {
            seat_check: vec![
                mr_codec::seatcheck::parse(GSC0).unwrap(),
                mr_codec::seatcheck::parse(GSC1).unwrap(),
            ],
        },
        tip: TipRequest {
            height: SIGNET_TIP.0,
            time: SIGNET_TIP.1,
            accept_tip: false,
        },
        guards: GuardRequest {
            min_lead: 180,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// `mr member` on the signet set `--as <form>` (`api_parity.rs`
/// `member_policy_argv`).
fn mr_signet_member(form: &str) -> Output {
    let (h, t) = (SIGNET_TIP.0.to_string(), SIGNET_TIP.1.to_string());
    let (p0, p1) = (format!("@0={PLATE0}"), format!("@1={PLATE1}"));
    mr(&[
        "--network",
        "signet",
        "member",
        GCARD,
        "--keys",
        &p0,
        &p1,
        "--seat-check",
        GSC0,
        "--seat-check",
        GSC1,
        "--epoch",
        "0",
        "--slot",
        "0",
        "--height",
        &h,
        "--time",
        &t,
        "--min-lead",
        "180",
        "--as",
        form,
    ])
}

/// Each `text` occurs in `message`, in order; an open refusal is first.
#[track_caller]
fn texts_in_order(name: &str, refusals: &[HandOutRefusal], message: &str) {
    assert!(!refusals.is_empty(), "{name}: no refusal typed:\n{message}");
    let mut from = 0;
    for r in refusals {
        let at = message[from..].find(&r.text).unwrap_or_else(|| {
            panic!(
                "{name}: text of {:?} not in the message from byte {from}:\n{}\n----\n{message}",
                r.guard, r.text
            )
        });
        from += at + r.text.len();
    }
    for (i, r) in refusals.iter().enumerate() {
        assert_eq!(
            r.kind == RefusalKind::OpenMember,
            r.guard == "open",
            "{name}: {r:#?}"
        );
        if r.kind == RefusalKind::OpenMember {
            assert_eq!(i, 0, "{name}: the open refusal is first");
        }
    }
}

/// How many of `refusals` have a text with no "override: " line. One that
/// has the line names its `flag` there; one that has none is the open-lock
/// deadline, whose flag only the field gives.
#[track_caller]
fn flags_as_named(name: &str, refusals: &[HandOutRefusal]) -> usize {
    let mut without = 0;
    for r in refusals {
        let named: Vec<&str> = r
            .text
            .lines()
            .filter_map(|l| l.strip_prefix("override: "))
            .collect();
        match named[..] {
            [flag] => assert_eq!(r.flag, flag, "{name}: {r:#?}"),
            [] => {
                without += 1;
                assert_eq!(
                    (r.kind, r.guard.as_str(), r.flag.as_str()),
                    (RefusalKind::Other, "deadline", "--open-slot"),
                    "{name}: {r:#?}"
                );
                assert!(
                    r.text.contains(mr_codec::handout::OPEN_LOCK_NOTE),
                    "{name}: {r:#?}"
                );
            }
            _ => panic!("{name}: two override lines in {r:#?}"),
        }
    }
    without
}

#[test]
fn m0r_handout_address_parity() {
    let a = Addr::at(Fx::new(OH), 0, 0);
    let (run, seen) = a.receive();
    // `api::address`'s outcome for the same request.
    let me = a.clone();
    let network = a.fx.network;
    let (addr, addr_seen) = with_recorder(move |io| api::address(me.req(), network, io));
    same_bytes(&run.outcome, &addr);
    assert_eq!(seen.said, addr_seen.said);
    // `mr address`'s bytes.
    let o = a.mr();
    code(&o, 0);
    same_as_mr(&run.outcome, &seen.said, &o);
    // The value is the address line's last token, and `api::address`'s.
    let printed = out(&o);
    let line = printed
        .lines()
        .find(|l| l.starts_with("address ("))
        .expect("the address line");
    let token = line.rsplit(' ').next().unwrap().to_owned();
    assert_eq!(addr.result.as_ref().unwrap().1.as_deref(), Some(&*token));
    assert_eq!(
        run.outcome.result.as_ref().unwrap().1,
        Some(HandedOut::Address(token))
    );
    assert!(run.refusals.is_empty());
    assert_eq!(run.window_lead, None);
    assert_eq!(run.index_warning, None);
    // The `Io` was told once, of no refusal (by either call).
    assert_eq!(seen.calls, vec![Vec::<HandOutRefusal>::new()]);
    assert_eq!(addr_seen.calls, vec![Vec::<HandOutRefusal>::new()]);
}

#[test]
fn m0r_handout_texts_in_failure_order() {
    for (name, a) in refusing_addresses() {
        let (run, seen) = a.receive();
        same_as_mr(&run.outcome, &seen.said, &a.mr());
        let message = failure_of(&run.outcome);
        texts_in_order(name, &run.refusals, &message);
        let without = flags_as_named(name, &run.refusals);
        if name == "open-lock deadline" {
            assert_eq!(without, 1, "{name}: {:#?}", run.refusals);
            assert_eq!(run.refusals.last().unwrap().guard, "deadline");
        }
        // The `Io` was told once, of exactly these.
        assert_eq!(seen.calls, vec![run.refusals.clone()], "{name}");
    }
    // A member's refusals likewise.
    let m = rvr_window_card();
    let (h, seen) = hand(
        HandOutMode::Receive,
        30 * DAY,
        mr_codec::Network::Testnet,
        move || HandOutWhat::Member(rvr_member(&m, rvr_window_guards()), MemberForm::Policy),
    );
    let run = ran(h);
    let message = failure_of(&run.outcome);
    texts_in_order("member", &run.refusals, &message);
    assert_eq!(flags_as_named("member", &run.refusals), 0);
    assert_eq!(seen.calls, vec![run.refusals.clone()]);
}

#[test]
fn m0r_handout_kind_open_member() {
    // `m11_address_refusals_open_first`'s card and row.
    let a = Addr::at(oh(&["add-wait:144 open"]), 0, 1);
    let (run, _) = a.receive();
    failure_of(&run.outcome);
    one_of(
        &run.refusals,
        "open",
        RefusalKind::OpenMember,
        "--open-slot",
    );
    assert_eq!(run.refusals[0].guard, "open");
    let (run, _) = a.with(|g| g.open_slot = true).receive();
    assert!(of_guard(&run.refusals, "open").is_empty());
    assert!(
        run.refusals
            .iter()
            .all(|r| r.kind != RefusalKind::OpenMember)
    );
}

#[test]
fn m0r_handout_kind_reorder() {
    let a = reorder_row();
    let (run, _) = a.receive();
    failure_of(&run.outcome);
    one_of(
        &run.refusals,
        "reorder",
        RefusalKind::Reorder,
        "--reorder-slot",
    );
    assert_eq!(run.refusals.len(), 1);
    let (run, _) = a.with(|g| g.reorder_slot = true).receive();
    assert!(run.refusals.is_empty(), "{:#?}", run.refusals);
    passed(&run.outcome);
}

#[test]
fn m0r_handout_kind_missing_stored_consent() {
    let a = lockup_row();
    let (run, _) = a.receive();
    failure_of(&run.outcome);
    one_of(
        &run.refusals,
        "lock-up",
        RefusalKind::MissingStoredConsent,
        "--lockup-slot",
    );
    let (run, _) = a.with(|g| g.lockup_slot = true).receive();
    assert!(of_guard(&run.refusals, "lock-up").is_empty());
    assert!(
        run.refusals
            .iter()
            .all(|r| r.kind != RefusalKind::MissingStoredConsent)
    );
}

#[test]
fn m0r_handout_kind_short_window() {
    let a = short_window();
    let (run, _) = a.receive();
    failure_of(&run.outcome);
    assert_eq!(run.refusals.len(), 1, "{:#?}", run.refusals);
    one_of(
        &run.refusals,
        "lock-up window",
        RefusalKind::ShortWindow,
        "--lockup-no-window",
    );
    assert!(run.window_lead.is_some());
    let (run, _) = a.with(|g| g.lockup_no_window = true).receive();
    assert!(run.refusals.is_empty(), "{:#?}", run.refusals);
    assert_eq!(run.window_lead, None);
    passed(&run.outcome);
}

#[test]
fn m0r_handout_kind_other_keeps_flag() {
    type Consent = fn(&mut GuardRequest);
    let cases: [(Addr, &str, &str, Consent); 3] = [
        (
            Addr::at(Fx::new(OH), 0, 0).with(|g| g.min_lead = 2000),
            "deadline",
            "--accept-deadline",
            |g| g.accept_deadline = true,
        ),
        (
            Addr::at(Fx::new(OH), 20, 0),
            "beyond horizon",
            "--beyond-horizon",
            |g| g.beyond_horizon = true,
        ),
        (clamped_row(), "clamped", "--accept-clamped", |g| {
            g.accept_clamped = true
        }),
    ];
    for (a, guard, flag, consent) in cases {
        let (run, _) = a.receive();
        failure_of(&run.outcome);
        assert_eq!(run.refusals.len(), 1, "{guard}: {:#?}", run.refusals);
        one_of(&run.refusals, guard, RefusalKind::Other, flag);
        assert_eq!(run.window_lead, None);
        let (run, _) = a.with(consent).receive();
        assert!(run.refusals.is_empty(), "{guard}: {:#?}", run.refusals);
        passed(&run.outcome);
    }
}

#[test]
fn m0r_handout_open_lock_deadline_flag() {
    let (run, _) = open_lock_row().receive();
    let message = failure_of(&run.outcome);
    assert_eq!(run.refusals.len(), 4, "{:#?}", run.refusals);
    let last = &run.refusals[3];
    assert_eq!(
        (last.kind, last.guard.as_str(), last.flag.as_str()),
        (RefusalKind::Other, "deadline", "--open-slot")
    );
    assert!(last.text.contains(mr_codec::handout::OPEN_LOCK_NOTE));
    // The text itself does not name the flag as an override: only the field does.
    assert!(!last.text.contains("override: "), "{}", last.text);
    assert!(message.ends_with(&last.text), "{message}");
}

#[test]
fn m0r_handout_failure_without_refusal() {
    let fx = Fx::new(OH);
    let last = fx
        .card()
        .evaluator()
        .last_valid_epoch(0)
        .expect("slot 0 has a last valid epoch");
    let mut compromised = Addr::at(fx.clone(), 0, 0);
    compromised.compromised = true;
    for a in [Addr::at(fx, last + 1, 0), compromised] {
        let o = a.mr();
        assert_ne!(o.status.code(), Some(0));
        let (run, seen) = a.receive();
        assert_eq!(failure_of(&run.outcome), mr_message(&o));
        same_as_mr(&run.outcome, &seen.said, &o);
        assert!(run.refusals.is_empty(), "{:#?}", run.refusals);
        assert_eq!(run.window_lead, None);
        // The run failed before the hand-out checks: the `Io` was not told.
        assert!(seen.calls.is_empty());
    }
}

#[test]
fn m0r_handout_window_lead_longer() {
    let a = short_window();
    let (h, _) = a.hand(HandOutMode::Receive, 30 * DAY);
    let run = ran(h);
    assert_eq!(
        run.window_lead,
        Some(WindowLead::Longer(LongestLead {
            seconds: 315_576_000,
            source: LeadSource::Horizon,
        }))
    );
    // E49's horizon case: `current` at the horizon lead answers an epoch
    // and prints no cap line.
    let o = mr_current(
        &a.fx,
        &["--slot", "1", "--lead", "10y", "--min-lead", "2000"],
    );
    code(&o, 0);
    has(&o, "slot 1: epoch 7\n");
    lacks(&o, CAP_WORDS);
    // The search is the request's slot's: slot 1 of the shifted card ends at
    // the scan cap, slot 0 at the horizon.
    let a = shifted_window(2000);
    let (run, _) = a.receive();
    assert!(
        run.refusals
            .iter()
            .any(|r| r.kind == RefusalKind::ShortWindow),
        "{:#?}",
        run.refusals
    );
    assert_eq!(
        run.window_lead,
        Some(WindowLead::Longer(LongestLead {
            seconds: 280_800_000,
            source: LeadSource::CapLine,
        }))
    );
    let longest = |slot: usize| {
        let req = LongestLeadRequest {
            card: a.fx.strings(),
            chain: ChainRequest::default(),
            shape: None,
            tip: tip(),
            slot,
            min_lead: LeadValue {
                seconds: 2000 * DAY,
                text: "2000d".to_owned(),
            },
            min_lead_given: true,
        };
        on_stack(move || api::longest_lead(req, mr_codec::Network::Testnet))
            .expect("the card reads")
            .expect("a lead")
            .source
    };
    assert_eq!(longest(0), LeadSource::Horizon);
    assert_eq!(longest(1), LeadSource::CapLine);
    let o = mr_current(
        &a.fx,
        &["--slot", "1", "--lead", "10y", "--min-lead", "2000"],
    );
    code(&o, 0);
    has(&o, &format!("lead 8.9 years: {CAP_WORDS}"));
}

#[test]
fn m0r_handout_window_lead_no_longer() {
    let a = short_window();
    for used in [315_576_000, 315_576_000 + DAY] {
        let (h, _) = a.hand(HandOutMode::Receive, used);
        assert_eq!(ran(h).window_lead, Some(WindowLead::NoLonger), "{used}");
    }
    // The search is at the request's minimum lead: the shifted card's slot
    // 1 has a longer lead at 2000 days (`m0r_handout_window_lead_longer`)
    // and none at 3300.
    let a = shifted_window(3300);
    let (run, _) = a.receive();
    assert!(
        run.refusals
            .iter()
            .any(|r| r.kind == RefusalKind::ShortWindow),
        "{:#?}",
        run.refusals
    );
    assert_eq!(run.window_lead, Some(WindowLead::NoLonger));
    let o = mr_current(
        &a.fx,
        &["--slot", "1", "--lead", "10y", "--min-lead", "3300"],
    );
    assert_ne!(o.status.code(), Some(0));
    has(&o, "within the heir's scan this slot gives no lead of");
    // No lock-up window refusal: no window lead, refused or not.
    let (run, _) = lockup_row().receive();
    failure_of(&run.outcome);
    assert!(
        run.refusals
            .iter()
            .all(|r| r.kind != RefusalKind::ShortWindow)
    );
    assert_eq!(run.window_lead, None);
    let (run, _) = Addr::at(Fx::new(OH), 0, 0).receive();
    passed(&run.outcome);
    assert_eq!(run.window_lead, None);
}

/// A card with no epoch axis has the one epoch: no lead gives another, so a
/// lock-up window refusal offers no rerun.
#[test]
fn m0r_handout_window_lead_epochless_none() {
    let relative = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
    let fx = Fx::new(relative).axis(NO_AXIS).rows(&["add-wait:144 keep"]);
    let a = Addr::at(fx, 0, 1).with(|g| {
        g.lockup_slot = true;
        g.accept_deadline = true;
        g.min_lead = 2000;
    });
    for used in [30 * DAY, 315_576_000] {
        let (h, _) = a.hand(HandOutMode::Receive, used);
        let run = ran(h);
        assert!(
            run.refusals
                .iter()
                .any(|r| r.kind == RefusalKind::ShortWindow),
            "{:#?}",
            run.refusals
        );
        assert_eq!(run.window_lead, None, "{used}");
    }
}

/// A caller that chose the minimum lead says so in the request: the texts are
/// those of `mr` with `--min-lead` typed. Unsaid, they name the default.
#[test]
fn m0r_min_lead_given_reaches_the_texts() {
    let chosen = "`--min-lead` 9.1y (the longest is 8.9y): move to a new set, or give the `--min-lead` you meant";
    let unsaid = "`--min-lead` 9.1y (the default) (the longest is 8.9y): move to a new set";
    let fx = oh(&["add-wait:144 shift:-2"]);
    let o = mr_current(
        &fx,
        &["--slot", "1", "--lead", "10y", "--min-lead", "3300d"],
    );
    assert_ne!(o.status.code(), Some(0));
    has(&o, chosen);
    for given in [true, false] {
        let mut req = current_req(&fx, years(10), Some(1));
        req.min_lead = LeadValue {
            seconds: 3300 * DAY,
            text: "3300d".to_owned(),
        };
        req.min_lead_given = given;
        let got = api_current(&fx, req).expect("current");
        let SlotResult::Refused { text } = &got.slots[0].result else {
            panic!("{got:?}")
        };
        assert!(
            text.ends_with(if given { chosen } else { unsaid }),
            "{given}: {text}"
        );
    }
    // An address refused for its deadline, with the lead line after it.
    let a = shifted_window(3300).with(|g| {
        g.accept_deadline = false;
        g.min_lead_given = true;
    });
    let (run, seen) = a.receive();
    same_as_mr(&run.outcome, &seen.said, &a.mr());
    let message = failure_of(&run.outcome);
    assert!(
        message.contains("or give the `--min-lead` you meant"),
        "{message}"
    );
    let (run, _) = a.with(|g| g.min_lead_given = false).receive();
    assert!(failure_of(&run.outcome).contains("(the default)"));
}

#[test]
fn m0r_handout_destination_forbids_four() {
    type Consent = fn(&mut GuardRequest);
    let one: [(&str, Consent); 4] = [
        ("--open-slot", |g| g.open_slot = true),
        ("--accept-clamped", |g| g.accept_clamped = true),
        ("--accept-deadline", |g| g.accept_deadline = true),
        ("--beyond-horizon", |g| g.beyond_horizon = true),
    ];
    let base = Addr::at(Fx::new(OH), 0, 0);
    let mut cases: Vec<(Addr, Vec<&str>)> = one
        .iter()
        .map(|(flag, set)| (base.clone().with(*set), vec![*flag]))
        .collect();
    // All four, and the consents a destination may take beside them.
    cases.push((
        base.clone().with(|g| {
            g.beyond_horizon = true;
            g.accept_deadline = true;
            g.reorder_slot = true;
            g.lockup_slot = true;
            g.lockup_no_window = true;
            g.accept_clamped = true;
            g.open_slot = true;
        }),
        one.iter().map(|(flag, _)| *flag).collect(),
    ));
    for (a, want) in cases {
        let (h, seen) = a.hand(HandOutMode::Destination, 30 * DAY);
        match h {
            HandOut::NotRun { forbidden } => assert_eq!(forbidden, want),
            HandOut::Ran(_) => panic!("ran with {want:?}"),
        }
        assert_eq!(seen.asked, 0);
        assert_eq!(seen.said, "");
        assert!(seen.calls.is_empty());
        // The same request is run in `Receive` mode.
        let (h, _) = a.hand(HandOutMode::Receive, 30 * DAY);
        assert!(matches!(h, HandOut::Ran(_)));
    }
    // A member request is refused the same way.
    let (h, seen) = hand(
        HandOutMode::Destination,
        30 * DAY,
        mr_codec::Network::Signet,
        || {
            let mut m = signet_member();
            m.guards.accept_deadline = true;
            HandOutWhat::Member(m, MemberForm::Descriptor)
        },
    );
    match h {
        HandOut::NotRun { forbidden } => assert_eq!(forbidden, ["--accept-deadline"]),
        HandOut::Ran(_) => panic!("ran"),
    }
    assert_eq!((seen.asked, seen.said.as_str()), (0, ""));
}

#[test]
fn m0r_handout_destination_takes_row_consents() {
    // The lock-up row with its create-time consents.
    let a = lockup_row().with(|g| {
        g.lockup_slot = true;
        g.lockup_no_window = true;
    });
    let (dest, dest_seen) = a.hand(HandOutMode::Destination, 30 * DAY);
    let dest = ran(dest);
    let (recv, recv_seen) = a.receive();
    passed(&dest.outcome);
    same_bytes(&dest.outcome, &recv.outcome);
    assert_eq!(dest_seen.said, recv_seen.said);
    let value = dest.outcome.result.as_ref().unwrap().1.clone();
    assert!(matches!(value, Some(HandedOut::Address(_))), "{value:?}");
    assert_eq!(value, recv.outcome.result.as_ref().unwrap().1);
    assert!(dest.refusals.is_empty());

    // A reorder row with `reorder_slot` (and its lock-up consent). The
    // reorder fixture of `m11_address.rs` is also an open member, which a
    // destination may not consent to, so this is the reorder row of
    // `api_parity_member_policy_refuses_reorder_slot`: fj3's
    // `m_rvr("off keep", …)` at shape 1, member (1, 1).
    let m = crate::fj3_common::m_rvr("off keep", "", &["--reorder-slot", "--lockup-slot"]);
    let guards = |reorder_slot| GuardRequest {
        lockup_slot: true,
        reorder_slot,
        ..Default::default()
    };
    let run_as = |mode, reorder_slot| {
        let m = crate::fj1_common::Made {
            args: m.args.clone(),
            stdout: m.stdout.clone(),
            stderr: m.stderr.clone(),
            strings: m.strings.clone(),
            digest: m.digest.clone(),
            set_id: m.set_id.clone(),
        };
        let (h, seen) = hand(mode, 30 * DAY, mr_codec::Network::Testnet, move || {
            HandOutWhat::Address(rvr_address(&m, guards(reorder_slot)))
        });
        (ran(h), seen)
    };
    // Without the consent it is a reorder refusal, and nothing else.
    let (refused, _) = run_as(HandOutMode::Destination, false);
    failure_of(&refused.outcome);
    assert_eq!(refused.refusals.len(), 1, "{:#?}", refused.refusals);
    one_of(
        &refused.refusals,
        "reorder",
        RefusalKind::Reorder,
        "--reorder-slot",
    );
    let (dest, dest_seen) = run_as(HandOutMode::Destination, true);
    let (recv, recv_seen) = run_as(HandOutMode::Receive, true);
    passed(&dest.outcome);
    same_bytes(&dest.outcome, &recv.outcome);
    assert_eq!(dest_seen.said, recv_seen.said);
    let value = dest.outcome.result.as_ref().unwrap().1.clone();
    assert!(matches!(value, Some(HandedOut::Address(_))), "{value:?}");
    assert_eq!(value, recv.outcome.result.as_ref().unwrap().1);
}

#[test]
fn m0r_handout_member_forms() {
    for (form, name) in [
        (MemberForm::Descriptor, "descriptor"),
        (MemberForm::Md1, "md1"),
    ] {
        let (h, seen) = hand(
            HandOutMode::Receive,
            180 * DAY,
            mr_codec::Network::Signet,
            move || HandOutWhat::Member(signet_member(), form),
        );
        let run = ran(h);
        let o = mr_signet_member(name);
        code(&o, 0);
        same_as_mr(&run.outcome, &seen.said, &o);
        assert_eq!(
            run.outcome.result.as_ref().unwrap().1,
            Some(HandedOut::Printed)
        );
        assert!(run.refusals.is_empty());
        assert_eq!(seen.calls, vec![Vec::<HandOutRefusal>::new()]);
        assert_eq!(run.index_warning, None);
    }
    // `--as policy`: the value `api::member_policy` gives, and `mr`'s bytes.
    let (h, seen) = hand(
        HandOutMode::Receive,
        180 * DAY,
        mr_codec::Network::Signet,
        || HandOutWhat::Member(signet_member(), MemberForm::Policy),
    );
    let run = ran(h);
    let (policy, _) =
        with_recorder(|io| api::member_policy(signet_member(), mr_codec::Network::Signet, io));
    same_bytes(&run.outcome, &policy);
    let p = policy.result.unwrap().1.expect("a registration policy");
    assert_eq!(
        run.outcome.result.as_ref().unwrap().1,
        Some(HandedOut::Policy(p))
    );
    let o = mr_signet_member("policy");
    code(&o, 0);
    same_as_mr(&run.outcome, &seen.said, &o);
}

#[test]
fn m0r_handout_member_refusal_kind() {
    let m = rvr_window_card();
    let strings = m.strings.clone();
    let (h, seen) = hand(
        HandOutMode::Receive,
        30 * DAY,
        mr_codec::Network::Testnet,
        move || HandOutWhat::Member(rvr_member(&m, rvr_window_guards()), MemberForm::Policy),
    );
    let run = ran(h);
    failure_of(&run.outcome);
    assert_eq!(run.refusals.len(), 1, "{:#?}", run.refusals);
    one_of(
        &run.refusals,
        "lock-up window",
        RefusalKind::ShortWindow,
        "--lockup-no-window",
    );
    assert!(
        run.refusals[0]
            .text
            .contains("does not open --min-lead before the @1 path for a deposit at the tip"),
        "{}",
        run.refusals[0].text
    );
    // Pinned to its value. The search's shape and chain are not separated
    // by this row or another: the `m_rvr` card gives the horizon at both
    // shapes and no row has a chain (the M0R-2 review's I-1 found no cheap
    // fixture where either changes the answer).
    assert_eq!(
        run.window_lead,
        Some(WindowLead::Longer(LongestLead {
            seconds: 315_576_000,
            source: LeadSource::Horizon,
        }))
    );
    // `api::member_policy` for the same request: the same outcome as before
    // (it refuses, with `mr member --as policy`'s bytes), and as `hand_out`'s.
    let (policy, policy_seen) = with_recorder(move |io| {
        let mut r = MemberRequest {
            card: strings,
            epoch: 1,
            shape: Some(1),
            slot: 1,
            guards: rvr_window_guards(),
            tip: tip(),
            ..Default::default()
        };
        r.seeds.seeds = rvr_seeds();
        api::member_policy(r, mr_codec::Network::Testnet, io)
    });
    assert!(policy.result.is_err());
    same_bytes(&run.outcome, &policy);
    assert_eq!(seen.said, policy_seen.said);
    let m = rvr_window_card();
    let o = crate::fj3_common::m_seeded(
        "member",
        &m,
        &[
            "--shape",
            "1",
            "--epoch",
            "1",
            "--slot",
            "1",
            "--lockup-slot",
            "--reorder-slot",
            "--as",
            "policy",
        ],
    );
    assert_eq!(o.status.code(), Some(i32::from(policy.code())));
    assert_eq!(out(&o), policy.stdout());
    assert_eq!(mr_message(&o), failure_of(&policy));
}

#[test]
fn m0r_handout_index_warning_threshold() {
    let mut a = Addr::at(Fx::new(OH), 0, 0);
    a.index = 999;
    let o = a.mr();
    code(&o, 0);
    let (run, _) = a.receive();
    assert_eq!(run.index_warning, None);
    lacks(&o, "quick scan reaches");
    a.index = 1000;
    let o = a.mr();
    code(&o, 0);
    let (run, _) = a.receive();
    let t = run.index_warning.expect("index 1000 warns");
    assert!(t.contains("quick scan reaches index 1000"), "{t}");
    assert!(mr_warnings(&o).contains(&t), "{}", err(&o));
    // Set whether or not the run passed.
    let (run, _) = a.with(|g| g.min_lead = 2000).receive();
    failure_of(&run.outcome);
    assert!(run.index_warning.is_some());
}

// ---- M0R-3: `api::verify_plate` ----------------------------------------------

/// The signet card `PLATE0` and `PLATE1` were minted for, and its seat
/// checks (`api_parity.rs` `CARD`, `SC0`, `SC1`).
const SCARD: &str = "mr1ppgpq30xqqzpgyy0l27ejqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmk8ftvxvvlyll7l";
const SSC0: &str = "52f7710efc8c50c5:@0=sc:c0f3-5a95-fdc4-ec4b-442a-5ae6-1848-91e8";
const SSC1: &str = "52f7710efc8c50c5:@1=sc:c6f0-01a3-fdf9-223b-2add-585d-e558-1757";
/// The records of the signet set, bound (`api_parity.rs` `REC0`, `REC1`).
const SREC0: &str = "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ";
const SREC1: &str = "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn";
/// A stub that is no fixture card's.
const OTHER_STUB: [u8; 4] = [1, 2, 3, 4];

/// `api::verify_plate` on a thread of `STACK_BYTES`.
fn verify_plate(
    card: &[String],
    plate: &str,
    network: Network,
) -> Result<PlateVerdict, api::Failure> {
    let (card, plate) = (card.to_vec(), plate.to_owned());
    on_stack(move || api::verify_plate(card, plate, network))
}

/// `value` read as one key against `fx`'s card.
#[track_caller]
fn plate_check(fx: &Fx, value: &str) -> PlateCheck {
    match verify_plate(&fx.strings(), value, fx.network) {
        Ok(PlateVerdict::Read(c)) => c,
        Ok(other) => panic!("not read as one key: {other:?}"),
        Err(f) => panic!("the card does not read: {}", f.message),
    }
}

fn fit(seat: u8, tie: SeatTie) -> SeatFit {
    SeatFit { seat, tie }
}

/// Seat `i`'s owner's master fingerprint, 8 hex digits.
fn owner_fp(fx: &Fx, i: u8) -> String {
    fx.owners[usize::from(i)]
        .seed()
        .expect("seed")
        .master_fingerprint()
        .to_string()
}

/// `text` with its last character changed to another of the mk1 and mr1
/// alphabet.
fn last_changed(text: &str) -> String {
    let mut t = text.to_owned();
    let c = t.pop().expect("a character");
    t.push(if c == 'q' { 'p' } else { 'q' });
    t
}

/// `mr verify <card> --network <fx's> --keys <keys>`.
fn mr_verify_keys(fx: &Fx, keys: &[&str]) -> Output {
    let mut rest = vec!["--network", "testnet", "--keys"];
    assert_eq!(fx.network, Network::Testnet);
    rest.extend(keys);
    mr(&args("verify", &fx.strings(), &rest))
}

/// `api::verify` of `card` with `keys` and `checks`: whether it passed.
fn api_verify_passes(card: Vec<String>, keys: Vec<String>, checks: &[&str], n: Network) -> bool {
    let checks: Vec<String> = checks.iter().map(|c| (*c).to_owned()).collect();
    on_stack(move || {
        let mut a = VerifyRequest::default();
        a.card = card;
        a.keys = KeyRequest {
            keys,
            ..Default::default()
        };
        a.seat_checks = SeatCheckRequest {
            seat_check: checks
                .iter()
                .map(|c| mr_codec::seatcheck::parse(c).unwrap())
                .collect(),
        };
        let mut io = ScriptedIo::new("");
        api::verify(a, n, &mut io).code() == 0
    })
}

/// A plate of `fx`'s seat 0 path that carries `OTHER_STUB`: seat 0's own
/// key and fingerprint (`own`), or another seed's.
fn other_stub_plate(fx: &Fx, own: bool) -> String {
    let owner = if own {
        fx.owners[0].clone()
    } else {
        mr_codec::corpus_m10a::SeedSpec::tag(7, TAG)
    };
    fx.plate_of(0, &owner, true, Some(OTHER_STUB))
}

/// The owner-heir run of `api_parity.rs` (`create_owner_heir`, L93): a copy,
/// on the signet records.
fn m0r_owner_heir() -> api::CreateRequest {
    let mut a = api::CreateRequest::default();
    a.template_preset = Some("owner-heir".into());
    a.preset = Some("classic".into());
    a.height = Some(SIGNET_TIP.0);
    a.time = Some(SIGNET_TIP.1);
    a.keys = KeyRequest {
        keys: vec![SREC0.to_owned(), SREC1.to_owned()],
        ..Default::default()
    };
    a.role = vec!["owner=creator:B".to_owned(), "heir=heir:P".to_owned()];
    a.seat_map = Some("B,P".into());
    a.no_other_cards_on_these_paths = true;
    a
}

#[test]
fn m0r_plate_fits_its_seat() {
    // mr1 §4: a plate at its seat's path with the seat's fingerprint
    // satisfies that seat; `OH` keys no seat, so the seat is untied.
    let fx = Fx::new(OH);
    for i in 0..2u8 {
        let c = plate_check(&fx, &fx.plate(i));
        assert!(c.is_plate);
        assert_eq!(c.fingerprint, Some(owner_fp(&fx, i)));
        assert_eq!(c.path, mr_codec::plates::show_path(&fx.path(i)));
        assert_eq!(c.bound, None);
        assert_eq!(c.at_path, vec![(i, Some(owner_fp(&fx, i)))]);
        assert_eq!(c.seats, vec![fit(i, SeatTie::Untied)]);
        assert_eq!(c.stub, StubVerdict::Matches);
        assert_eq!(c.problem, None);
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
    }
}

#[test]
fn m0r_plate_key_tie() {
    // mr1 §4: only a seat the card keys is confirmed; a key the rule seats
    // at an unkeyed seat fills an untied seat.
    let fx = Fx::new(OH).keyed(&[0]);
    let c = plate_check(&fx, &fx.plate(0));
    assert_eq!(c.seats, vec![fit(0, SeatTie::Confirmed)]);
    assert_eq!(c.problem, None);
    let c = plate_check(&fx, &fx.plate(1));
    assert_eq!(c.seats, vec![fit(1, SeatTie::Untied)]);
    assert_eq!(c.problem, None);
    // Seat 0's origin with owner 1's xpub at seat 0's path.
    let record = fx.record(0);
    let origin = &record[..=record.find(']').expect("an origin")];
    let other = fx.owners[1]
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(0), fx.network)
        .expect("xpub");
    let hand = format!("{origin}{other}");
    let c = plate_check(&fx, &hand);
    assert!(!c.is_plate);
    assert_eq!(c.at_path, vec![(0, Some(owner_fp(&fx, 0)))]);
    assert_eq!(c.seats, vec![fit(0, SeatTie::OtherKey)]);
    assert_eq!(c.problem, Some(PlateProblem::KeyMismatch { seat: 0 }));
    // Bound to its seat, the same.
    let c = plate_check(&fx, &format!("@0={hand}"));
    assert_eq!(c.bound, Some(0));
    assert_eq!(c.problem, Some(PlateProblem::KeyMismatch { seat: 0 }));
    // The tie is by public key and chain code, each alone: seat 0's own
    // xpub with owner 1's chain code, and with owner 1's public key (the
    // M0R-3 review's m-6; no seed gives such a pair, so they are hand-built).
    let own = fx.xpub(0);
    for x in [
        bitcoin::bip32::Xpub {
            chain_code: other.chain_code,
            ..own
        },
        bitcoin::bip32::Xpub {
            public_key: other.public_key,
            ..own
        },
    ] {
        let c = plate_check(&fx, &format!("{origin}{x}"));
        assert_eq!(c.seats, vec![fit(0, SeatTie::OtherKey)], "{x}");
        assert_eq!(c.problem, Some(PlateProblem::KeyMismatch { seat: 0 }));
    }
    assert_eq!(
        plate_check(&fx, &format!("{origin}{own}")).seats,
        vec![fit(0, SeatTie::Confirmed)]
    );
    // `verify` fails that set, and passes the set with seat 0's own record.
    let set = |seat0: String| vec![seat0, fx.plate(1)];
    assert!(api_verify_passes(
        fx.strings(),
        set(record.clone()),
        &[],
        fx.network
    ));
    assert!(!api_verify_passes(fx.strings(), set(hand), &[], fx.network));
}

#[test]
fn m0r_plate_record_no_stub() {
    // API M0R §5.3: a record carries no stub.
    let fx = Fx::new(OH);
    for i in 0..2u8 {
        let c = plate_check(&fx, &fx.record(i));
        assert!(!c.is_plate);
        assert_eq!(c.fingerprint, Some(owner_fp(&fx, i)));
        assert_eq!(c.bound, None);
        assert_eq!(c.seats, vec![fit(i, SeatTie::Untied)]);
        assert_eq!(c.stub, StubVerdict::NoStub);
        assert_eq!(c.problem, None);
        let bound = plate_check(&fx, &format!("@{i}={}", fx.record(i)));
        assert_eq!(bound.bound, Some(i));
        assert_eq!(bound.problem, None);
        assert_eq!(
            PlateCheck {
                bound: None,
                ..bound
            },
            c
        );
    }
}

#[test]
fn m0r_plate_unreadable() {
    // API M0R §5.3: a value `mr` does not read as a key is `Unreadable`,
    // with `mr`'s message.
    let fx = Fx::new(OH);
    let bad = last_changed(&fx.plate(0));
    let m = mr_verify_keys(&fx, &[&bad]);
    assert_ne!(m.status.code(), Some(0));
    assert_eq!(
        verify_plate(&fx.strings(), &bad, fx.network).expect("the card reads"),
        PlateVerdict::Unreadable {
            text: mr_message(&m)
        }
    );
}

#[test]
fn m0r_plate_no_seat_path() {
    // API M0R §5.3: a key at no seat's path.
    let fx = Fx::new(OH);
    let mut shared = Fx::new(OH);
    shared.shared_path = true;
    assert_ne!(shared.path(0), fx.path(0));
    assert_ne!(shared.path(0), fx.path(1));
    let c = plate_check(&fx, &shared.record(0));
    assert_eq!(c.path, mr_codec::plates::show_path(&shared.path(0)));
    assert_eq!(c.at_path, vec![]);
    assert_eq!(c.seats, vec![]);
    assert_eq!(c.problem, Some(PlateProblem::NoSeatPath));
}

#[test]
fn m0r_plate_no_seat_fingerprint() {
    // API M0R §5.3: at its path, no seat declares its fingerprint.
    let fx = Fx::new(OH);
    let (fp0, fp1) = (owner_fp(&fx, 0), owner_fp(&fx, 1));
    assert_ne!(fp0, fp1);
    let record = fx.record(0).replacen(&fp0, &fp1, 1);
    let c = plate_check(&fx, &record);
    assert_eq!(c.fingerprint, Some(fp1));
    assert_eq!(c.at_path, vec![(0, Some(fp0))]);
    assert_eq!(c.seats, vec![]);
    assert_eq!(c.problem, Some(PlateProblem::NoSeatFingerprint));
}

#[test]
fn m0r_plate_binding() {
    // API M0R §5.3: `@i=` at a seat the key does not satisfy, or at no seat.
    let fx = Fx::new(OH);
    let c = plate_check(&fx, &format!("@1={}", fx.record(0)));
    assert_eq!(c.bound, Some(1));
    assert_eq!(c.seats, vec![fit(0, SeatTie::Untied)]);
    // The `why` of `plates::check_satisfies_in` for a key at another path
    // (`plates.rs` L1271-L1281).
    let why = format!(
        "its path is {}, the seat's {}",
        mr_codec::plates::show_path(&fx.path(0)),
        mr_codec::plates::show_path(&fx.path(1))
    );
    assert_eq!(c.problem, Some(PlateProblem::Binding { seat: 1, why }));
    let c = plate_check(&fx, &format!("@9={}", fx.record(0)));
    assert_eq!(c.bound, Some(9));
    assert_eq!(
        c.problem,
        Some(PlateProblem::Binding {
            seat: 9,
            why: "this card has no seat @9".to_owned()
        })
    );
    // `mr` refuses both bindings too.
    for i in [1, 9] {
        let m = mr_verify_keys(&fx, &[&format!("@{i}={}", fx.record(0))]);
        assert_ne!(m.status.code(), Some(0));
    }
}

#[test]
fn m0r_plate_stub_mismatch() {
    // mr1 §2: a plate with none of the card's stubs; one whose fingerprint
    // is none the card declares "is called another card's".
    let fx = Fx::new(OH);
    let expected = mr_codec::plates::CardStubSet::of_card(&fx.card())
        .expect("stubs")
        .shown();
    let carried = vec!["01020304".to_owned()];
    let c = plate_check(&fx, &other_stub_plate(&fx, true));
    assert_eq!(c.seats, vec![fit(0, SeatTie::Untied)]);
    assert_eq!(
        c.stub,
        StubVerdict::Mismatch {
            expected: expected.clone(),
            carried: carried.clone(),
            another_card: false
        }
    );
    assert_eq!(c.problem, Some(PlateProblem::StubMismatch));
    // `mr` shows the same stubs.
    let m = mr_verify_keys(&fx, &[&other_stub_plate(&fx, true), &fx.plate(1)]);
    has(&m, &format!("stub is {expected}; plate 1 carries 01020304"));
    lacks(&m, "looks like another card's plate");
    // Another seed's: none of the card's fingerprints, so no seat fits.
    let c = plate_check(&fx, &other_stub_plate(&fx, false));
    assert_eq!(
        c.stub,
        StubVerdict::Mismatch {
            expected: expected.clone(),
            carried: carried.clone(),
            another_card: true
        }
    );
    assert_eq!(c.seats, vec![]);
    assert_eq!(c.problem, Some(PlateProblem::NoSeatFingerprint));
    let m = mr_verify_keys(&fx, &[&other_stub_plate(&fx, false), &fx.plate(1)]);
    has(&m, "plate 1 looks like another card's plate");
    // Never on a card without the Fingerprints TLV: there the seat fits.
    let bare = Fx::new(OH).no_fingerprints();
    let c = plate_check(&bare, &other_stub_plate(&bare, false));
    assert_eq!(c.at_path, vec![(0, None)]);
    assert_eq!(c.seats, vec![fit(0, SeatTie::Untied)]);
    assert!(
        matches!(
            c.stub,
            StubVerdict::Mismatch {
                another_card: false,
                ..
            }
        ),
        "{:?}",
        c.stub
    );
    assert_eq!(c.problem, Some(PlateProblem::StubMismatch));
    // "`00000000` left out" (the M0R-3 review's m-3): on a card that
    // declares `00000000` for seat 0 and a fingerprint for seat 1, a
    // mismatched plate that carries `00000000` carries none the card
    // declares.
    let card = on_stack(|| {
        let mut r = m0r_owner_heir();
        r.keys.keys[0] = SREC0.replace("9a6a2580", "00000000");
        r.accept_typed_letter = vec!["@0".to_owned()];
        let mut io = ScriptedIo::new("");
        let o = api::create(r, Network::Signet, &mut io);
        match o.result {
            Ok((_, Some(minted))) => minted.strings,
            Ok(_) => panic!("no card minted"),
            Err(f) => panic!("{}", f.message),
        }
    });
    let zero = bitcoin::bip32::Fingerprint::from([0u8; 4]);
    let x: bitcoin::bip32::Xpub = SREC0.split(']').nth(1).unwrap().parse().unwrap();
    let path: bitcoin::bip32::DerivationPath = "m/270028h/1h/0h".parse().unwrap();
    let plate = |fp| {
        let kc = mk_codec::KeyCard::new(vec![OTHER_STUB], Some(fp), path.clone(), x);
        mk_codec::encode(&kc).expect("mk1").join(" ")
    };
    let check = |value: String| match verify_plate(&card, &value, Network::Signet) {
        Ok(PlateVerdict::Read(c)) => c,
        other => panic!("{other:?}"),
    };
    let c = check(plate(zero));
    assert_eq!(
        c.at_path,
        vec![(0, Some("00000000".to_owned()))],
        "the card declares 00000000 for seat 0"
    );
    assert_eq!(c.seats, vec![fit(0, SeatTie::Untied)]);
    assert!(
        matches!(
            c.stub,
            StubVerdict::Mismatch {
                another_card: true,
                ..
            }
        ),
        "{:?}",
        c.stub
    );
    // Seat 1's declared fingerprint is one the card declares.
    let c = check(plate("5d388376".parse().unwrap()));
    assert!(
        matches!(
            c.stub,
            StubVerdict::Mismatch {
                another_card: false,
                ..
            }
        ),
        "{:?}",
        c.stub
    );
}

#[test]
fn m0r_plate_agrees_with_verify() {
    // mr1 §2: "`verify` **fails** on it". No problem on each plate of a set
    // `verify` passes; `StubMismatch` on the plate of a set it fails.
    let card = vec![SCARD.to_owned()];
    for (i, p) in [PLATE0, PLATE1].into_iter().enumerate() {
        match verify_plate(&card, p, Network::Signet).expect("the card reads") {
            PlateVerdict::Read(c) => {
                assert_eq!(c.problem, None);
                assert_eq!(c.stub, StubVerdict::Matches);
                assert_eq!(c.seats, vec![fit(i as u8, SeatTie::Untied)]);
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(api_verify_passes(
        card,
        vec![PLATE0.to_owned(), PLATE1.to_owned()],
        &[SSC0, SSC1],
        Network::Signet
    ));
    let fx = Fx::new(OH);
    let bad = other_stub_plate(&fx, true);
    assert_eq!(
        plate_check(&fx, &bad).problem,
        Some(PlateProblem::StubMismatch)
    );
    assert!(!api_verify_passes(
        fx.strings(),
        vec![bad, fx.plate(1)],
        &[],
        fx.network
    ));
    // The same set with seat 0's own plate passes.
    assert!(api_verify_passes(
        fx.strings(),
        vec![fx.plate(0), fx.plate(1)],
        &[],
        fx.network
    ));
}

#[test]
fn m0r_plate_card_failure() {
    // API M0R §5.3: a card that does not read is `mr`'s failure, the one
    // `api::record_plates` gives for the same card.
    let fx = Fx::new(OH);
    let mut card = fx.strings();
    card[0] = last_changed(&card[0]);
    let f = verify_plate(&card, &fx.plate(0), fx.network).expect_err("the card does not read");
    let (c, k) = (card.clone(), vec![fx.plate(0)]);
    let g = on_stack(move || api::record_plates(c, k, Network::Testnet))
        .expect_err("the card does not read");
    assert_eq!(f.message, g.message);
    assert_eq!(f.code, g.code);
    assert!(f.message.contains("the mr1 checksum does not verify"));
}

#[test]
fn m0r_record_plates_match_create_plates() {
    // API M0R §7: `record_plates` gives the plate each "kit mk1 plate for
    // seat @i" line's printed `mk encode` command mints.
    let (card, lines) = on_stack(|| {
        let mut io = ScriptedIo::new("");
        let t = api::create_typed(m0r_owner_heir(), Network::Signet, &mut io);
        assert_eq!(t.outcome.code(), 0, "{}", t.outcome.stderr().as_str());
        let lines: Vec<String> = t
            .kits
            .iter()
            .flat_map(|k| k.plate_lines.iter().cloned())
            .collect();
        let card = match &t.outcome.result {
            Ok((_, Some(minted))) => minted.strings.clone(),
            _ => panic!("no card minted"),
        };
        (card, lines)
    });
    let records = vec![SREC0.to_owned(), SREC1.to_owned()];
    let plates = on_stack(move || api::record_plates(card, records, Network::Signet))
        .unwrap_or_else(|f| panic!("{}", f.message));
    let mut seen = Vec::new();
    for line in &lines {
        let Some(rest) = line.strip_prefix("kit mk1 plate for seat @") else {
            continue;
        };
        let i: usize = rest[..rest.find(':').expect("a seat")]
            .parse()
            .expect("a seat number");
        let minted = crate::jf8_b_advice::follow(&crate::fj1_common::mk_cmd_of(line), "");
        let ours = plates[i]
            .strip_prefix(&format!("@{i}="))
            .expect("the binding is kept");
        assert_eq!(minted, ours, "seat @{i}");
        seen.push(i);
    }
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1], "one line per seat in:\n{lines:#?}");
}

/// `OH` at one shared origin path, without fingerprints, with the seats
/// `keyed` keyed by the card: a key at that path satisfies both seats.
fn shared_card(keyed: &[u8]) -> Fx {
    let mut fx = Fx::new(OH).no_fingerprints().keyed(keyed);
    fx.shared_path = true;
    fx
}

#[test]
fn m0r_plate_key_gap() {
    // API M0R §5.3 (the M0R-3 review's I-1): a key whose xpub cannot be the
    // key at its path on this network is set aside by `mr`, so it is a
    // problem here.
    let fx = Fx::new(OH);
    let seed = fx.owners[0].seed().expect("seed");
    let main = seed.xpub_at(&fx.path(0), Network::Main).expect("xpub");
    let record = fx.record(0);
    let origin = &record[..=record.find(']').expect("an origin")];
    let plate_on = |fx: &Fx| {
        let kc = mk_codec::KeyCard::new(
            vec![fx.stub()],
            Some(seed.master_fingerprint()),
            fx.path(0),
            main,
        );
        mk_codec::encode(&kc).expect("mk1").join(" ")
    };
    let gap = Some(PlateProblem::KeyGap {
        why: "an xpub of another network than Testnet".to_owned(),
    });
    for value in [
        format!("{origin}{main}"),
        format!("@0={origin}{main}"),
        plate_on(&fx),
    ] {
        let c = plate_check(&fx, &value);
        assert_eq!(c.problem, gap, "{value}");
        // What it fits by path and fingerprint is still told.
        assert_eq!(c.seats, vec![fit(0, SeatTie::Untied)]);
        let m = mr_verify_keys(&fx, &[&value, &fx.plate(1)]);
        assert_ne!(m.status.code(), Some(0), "{value}");
        has(
            &m,
            "an xpub of another network than Testnet: set aside, not seated",
        );
    }
    // The same key in this network's form has no problem.
    assert_eq!(plate_check(&fx, &record).problem, None);
    // On a card that keys the seat: still a problem, and `mr` sets it aside.
    let keyed = Fx::new(OH).keyed(&[0]);
    let value = plate_on(&keyed);
    let c = plate_check(&keyed, &value);
    assert_eq!(c.problem, gap);
    assert_eq!(c.seats, vec![fit(0, SeatTie::Confirmed)]);
    let m = mr_verify_keys(&keyed, &[&value, &keyed.plate(1)]);
    has(
        &m,
        "is the card's key, but an xpub of another network than Testnet: set aside, not seated",
    );
    // Under another seat's fingerprint no seat is fitted, and the gap is
    // still the problem: `KeyGap` comes before `NoSeatFingerprint` (the
    // M0R-3 re-review's m-2).
    let other = fx.record(1);
    let other_fp = &other[1..9];
    let c = plate_check(&fx, &format!("[{other_fp}{}{main}", &origin[9..]));
    assert_eq!(c.seats, vec![]);
    assert_eq!(c.problem, gap);
    // The same record in this network's form: `NoSeatFingerprint`.
    let c = plate_check(&fx, &format!("[{other_fp}{}", &record[9..]));
    assert_eq!(c.seats, vec![]);
    assert_eq!(c.problem, Some(PlateProblem::NoSeatFingerprint));
    // A key at no seat's path: `NoSeatPath` comes first.
    let mut shared = Fx::new(OH);
    shared.shared_path = true;
    let far = seed.xpub_at(&shared.path(0), Network::Main).expect("xpub");
    let far_record = shared.record(0);
    let far_origin = &far_record[..=far_record.find(']').expect("an origin")];
    assert_eq!(
        plate_check(&fx, &format!("{far_origin}{far}")).problem,
        Some(PlateProblem::NoSeatPath)
    );
}

#[test]
fn m0r_plate_binding_keyed_elsewhere() {
    // API M0R §5.3 (the M0R-3 review's I-2): `@i=` at a seat the key
    // satisfies while the card keys another seat with this very key: `mr`
    // seats the key there and refuses the binding, so it is a problem here.
    let fx = shared_card(&[0]);
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let bound = format!("@1={p0}");
    let c = plate_check(&fx, &bound);
    assert_eq!(c.bound, Some(1));
    assert_eq!(
        c.seats,
        vec![fit(0, SeatTie::Confirmed), fit(1, SeatTie::Untied)]
    );
    assert_eq!(
        c.problem,
        Some(PlateProblem::Binding {
            seat: 1,
            why: "the card keys seat @0 with this key".to_owned()
        })
    );
    // `mr verify` refuses the binding alone, beside seat 1's plate, and
    // beside seat 1's plate bound to seat 0.
    for others in [vec![], vec![p1.clone()], vec![format!("@0={p1}")]] {
        let mut keys = vec![bound.as_str()];
        keys.extend(others.iter().map(String::as_str));
        let m = mr_verify_keys(&fx, &keys);
        assert_ne!(m.status.code(), Some(0), "{others:?}");
    }
    // Unbound, and bound to the seat the card keys with it: no problem, and
    // `mr verify` passes the set.
    assert_eq!(plate_check(&fx, &p0).problem, None);
    assert_eq!(plate_check(&fx, &format!("@0={p0}")).problem, None);
    code(&mr_verify_keys(&fx, &[&p0, &p1]), 0);
    code(&mr_verify_keys(&fx, &[&format!("@0={p0}"), &p1]), 0);
    // Seat 1's own plate bound to seat 1 (the card keys seat 0 with another
    // key): no problem.
    let c = plate_check(&fx, &format!("@1={p1}"));
    assert_eq!(
        c.seats,
        vec![fit(0, SeatTie::OtherKey), fit(1, SeatTie::Untied)]
    );
    assert_eq!(c.problem, None);
}

#[test]
fn m0r_plate_key_mismatch_two_seats() {
    // API M0R §5.3 step 5 (the M0R-3 review's I-3): `KeyMismatch` for a key
    // that fits two seats, and its place before `StubMismatch`.
    // One seat keyed with another key, one not keyed: no `KeyMismatch`.
    let one = shared_card(&[0]);
    let c = plate_check(&one, &one.plate(1));
    assert_eq!(
        c.seats,
        vec![fit(0, SeatTie::OtherKey), fit(1, SeatTie::Untied)]
    );
    assert_eq!(c.problem, None);
    // Both seats keyed.
    let both = shared_card(&[0, 1]);
    let p1 = both.plate(1);
    let seats = vec![fit(0, SeatTie::OtherKey), fit(1, SeatTie::Confirmed)];
    let c = plate_check(&both, &p1);
    assert_eq!(c.seats, seats);
    assert_eq!(c.problem, None);
    // Bound: the bound seat's tie decides, not the first seat's.
    let c = plate_check(&both, &format!("@1={p1}"));
    assert_eq!(c.seats, seats);
    assert_eq!(c.problem, None);
    let c = plate_check(&both, &format!("@0={p1}"));
    assert_eq!(c.problem, Some(PlateProblem::KeyMismatch { seat: 0 }));
    // Another seed's plate: every seat is `OtherKey`, the lowest is named.
    let stranger = mr_codec::corpus_m10a::SeedSpec::tag(7, TAG);
    let c = plate_check(&both, &both.plate_of(0, &stranger, true, None));
    assert_eq!(
        c.seats,
        vec![fit(0, SeatTie::OtherKey), fit(1, SeatTie::OtherKey)]
    );
    assert_eq!(c.problem, Some(PlateProblem::KeyMismatch { seat: 0 }));
    // `KeyMismatch` comes before `StubMismatch`.
    let keyed = Fx::new(OH).no_fingerprints().keyed(&[0]);
    let c = plate_check(
        &keyed,
        &keyed.plate_of(0, &keyed.owners[1].clone(), false, Some(OTHER_STUB)),
    );
    assert!(
        matches!(c.stub, StubVerdict::Mismatch { .. }),
        "{:?}",
        c.stub
    );
    assert_eq!(c.seats, vec![fit(0, SeatTie::OtherKey)]);
    assert_eq!(c.problem, Some(PlateProblem::KeyMismatch { seat: 0 }));
}

// ---- M0R-4: the typed additions to `api::create_typed` -----------------------

use crate::m13a_common as c13;
use mr_codec::api::{CreateRequest, TypedOutcome};

/// One `create` run: the request (made anew for each call: it may hold
/// seeds, so it is not `Clone`), its network, what its `Io` is asked, and
/// `mr create`'s argv for the same inputs.
struct CreateRun {
    make: std::sync::Arc<dyn Fn() -> CreateRequest + Send + Sync>,
    network: Network,
    stdin: String,
    argv: Vec<String>,
}

impl CreateRun {
    /// `api::create_typed` of the request, and what its `Io` printed at
    /// once on stderr.
    fn typed(&self) -> (TypedOutcome, String) {
        let (make, network, stdin) = (self.make.clone(), self.network, self.stdin.clone());
        on_stack(move || {
            let mut io = ScriptedIo::new(&stdin);
            let t = api::create_typed(make(), network, &mut io);
            (t, io.stderr().to_owned())
        })
    }

    /// `mr create` with the same inputs.
    fn mr(&self) -> Output {
        crate::seeds_stdin::run(&self.argv, &self.stdin)
    }

    /// The parity step (spec §8): the hand-built request gives `mr
    /// create`'s stdout and stderr byte for byte (stderr: what the `Io`
    /// printed at once, then the report's), and its exit code. The typed
    /// outcome.
    #[track_caller]
    fn checked(&self) -> TypedOutcome {
        let (t, said) = self.typed();
        let m = self.mr();
        assert_eq!(out(&m), t.outcome.stdout(), "stdout");
        // FIX stdio contract D1: `mr` ran off a terminal, so it prints no
        // question label; the scripted terminal's own echo of the questions
        // (each a line ending in a space) is taken out of `said`.
        let said: String = said
            .split_inclusive('\n')
            .filter(|l| !l.ends_with(" \n"))
            .collect();
        assert_eq!(
            err(&m),
            format!("{said}{}", t.outcome.stderr().as_str()),
            "stderr"
        );
        assert_eq!(m.status.code(), Some(i32::from(t.outcome.code())), "code");
        t
    }

    /// A passing run, after the parity step.
    #[track_caller]
    fn passed(&self) -> TypedOutcome {
        let t = self.checked();
        assert_eq!(t.outcome.code(), 0, "{}", t.outcome.stderr().as_str());
        t
    }

    /// The same run with `f` applied to the request and `flags` added to
    /// the argv.
    fn with(
        &self,
        f: impl Fn(&mut CreateRequest) + Send + Sync + 'static,
        flags: &[&str],
    ) -> CreateRun {
        let make = self.make.clone();
        let mut argv = self.argv.clone();
        argv.extend(flags.iter().map(|x| (*x).to_owned()));
        CreateRun {
            make: std::sync::Arc::new(move || {
                let mut r = make();
                f(&mut r);
                r
            }),
            network: self.network,
            stdin: self.stdin.clone(),
            argv,
        }
    }
}

/// The run of an `m13a_common::Cr` on a Δ = 52,560 height axis with one row
/// file: the request built from the same public values its argv carries
/// (`Cr::args`, L204-L252), then `set` for the flags of `flags`.
fn m0r_cr_run(
    template: &'static str,
    name: &str,
    row: &str,
    flags: &[&str],
    set: fn(&mut CreateRequest),
) -> CreateRun {
    let file = scratch(
        &format!("m0r-{name}-{}.rows", std::process::id()),
        &format!("{row}\n"),
    );
    let cr = c13::Cr::new(template)
        .table(&["--slots", &file])
        .with(&["--delta-blocks", "52560"])
        .with(flags);
    let argv = cr.args();
    let make = move || {
        let mut a = CreateRequest::default();
        a.template = Some(template.to_owned());
        a.height = Some(u32::try_from(cr.tip.0).unwrap());
        a.time = Some(u32::try_from(cr.tip.1).unwrap());
        a.keys.keys = (0..cr.owners.len() as u32)
            .map(|j| format!("@{j}={}", cr.record(j)))
            .collect();
        a.slots = Some(std::path::PathBuf::from(&file));
        a.delta_blocks = Some(52_560);
        a.no_other_cards_on_these_paths = true;
        a.seat_map = Some(cr.seat_map());
        a.role = vec![format!("alice=creator:{}", cr.letters())];
        set(&mut a);
        a
    };
    CreateRun {
        make: std::sync::Arc::new(make),
        network: Network::Testnet,
        stdin: String::new(),
        argv,
    }
}

/// The run of `pr49_build.rs` L316-L324: a lock-up row whose order of paths
/// changes at the first receivable epoch.
fn m0r_pr49_reorder() -> CreateRun {
    m0r_cr_run(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))",
        "pr49",
        "add-wait:7000 keep",
        &["--lockup-slot", "--lockup-no-window", "--reorder-slot"],
        |a| {
            a.lockup_slot = true;
            a.lockup_no_window = true;
            a.reorder_slot = true;
        },
    )
}

/// The run of `jf5_items.rs` L1045 (`jf5_n_reorder_slot_is_named_once_in_a_kit_line`):
/// its slot 1 note reads "checked to epoch 18".
fn m0r_checked_18() -> CreateRun {
    m0r_cr_run(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))",
        "jf5",
        "keep keep shift:+1",
        &["--accept-set-end", "--reorder-slot"],
        |a| {
            a.accept_set_end = true;
            a.reorder_slot = true;
        },
    )
}

/// The run of `pr32_guard_horizon.rs` L411 (`pr32_create_kit_note_later_epochs`):
/// slot 1's order of paths changes only at epochs 5-18.
fn m0r_reorder_later() -> CreateRun {
    m0r_cr_run(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4199366)),and_v(v:pkh(@2),after(1260000)))))",
        "pr32",
        "keep keep shift:+1",
        &["--accept-set-end", "--reorder-slot"],
        |a| {
            a.accept_set_end = true;
            a.reorder_slot = true;
        },
    )
}

/// The run of `pr32_guard_horizon.rs` L333
/// (`pr32_create_kit_note_lockup_suffix`): a lock-up row created without
/// `--lockup-no-window`, whose note ends with the short-lock-up-window tail.
fn m0r_lockup_suffix() -> CreateRun {
    m0r_cr_run(
        c13::OH,
        "pr32-lockup",
        "add-wait:1000 keep",
        &["--accept-set-end", "--lockup-slot"],
        |a| {
            a.accept_set_end = true;
            a.lockup_slot = true;
        },
    )
}

/// The owner-heir run (`m0r_owner_heir`) beside its argv (`api_parity.rs`
/// L205-L223, with `--preset classic`).
fn m0r_owner_heir_run() -> CreateRun {
    let (h, t) = (SIGNET_TIP.0.to_string(), SIGNET_TIP.1.to_string());
    CreateRun {
        make: std::sync::Arc::new(m0r_owner_heir),
        network: Network::Signet,
        stdin: String::new(),
        argv: [
            "--network",
            "signet",
            "create",
            "--template-preset",
            "owner-heir",
            "--preset",
            "classic",
            "--height",
            &h,
            "--time",
            &t,
            "--keys",
            SREC0,
            SREC1,
            "--seat-map",
            "B,P",
            "--role",
            "owner=creator:B",
            "--role",
            "heir=heir:P",
            "--no-other-cards-on-these-paths",
        ]
        .iter()
        .map(|x| (*x).to_owned())
        .collect(),
    }
}

/// Published test seeds, records and shapes file of
/// `crates/mr-codec/tests/api.rs` (`TYPED_Q_A`, `TYPED_Q_H`, `TYPED_Q_K0`,
/// `TYPED_Q_K1`, `TYPED_QMS`), signet.
const M0R_Q_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const M0R_Q_H: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const M0R_Q_K0: &str = "@0=[73c5da0a/270028'/1'/0']tpubDCmd3DF5NCwVU66Y91PuGZPQTX2syRoWJ7uKava8bwmUEQii1FbxG3A15or8SqKqRL46RRd2jdy95CkoUNXFZ5e7bqHh4nMQvefXGQ8hC39";
const M0R_Q_K1: &str = "@1=[b8688df1/270028'/1'/1']tpubDDBaBg1mkcLSAHWW7W3VH5hHaXpugFPDdvbYM1hXFgsyxsw8HJsuDWaTGkk8JthcLHojk6CZwxoMWq2KfNRcgsctVFjXeh4BoVv4h3YveNa";
const M0R_QMS: &str = "name Family\ntemplate wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\nslots none\ndelta-blocks 52560\n\nname Bob's\ntemplate wsh(and_v(v:pk(@1),after(1260000)))\nslots none\ndelta-blocks 52560\n";

/// The two-shape run: a copy of `crates/mr-codec/tests/api.rs` `typed_qms`
/// (L133) over `typed_qoh`, with its shapes file.
fn m0r_two_shapes() -> CreateRun {
    let file = scratch(&format!("m0r-qms-{}.shapes", std::process::id()), M0R_QMS);
    let argv = [
        "--network",
        "signet",
        "create",
        "--shapes",
        &file,
        "--height",
        "973352",
        "--time",
        "1793000000",
        "--no-other-cards-on-these-paths",
        "--keys",
        M0R_Q_K0,
        M0R_Q_K1,
        "--seeds",
        M0R_Q_A,
        M0R_Q_H,
        "--accept-12-word",
        "1",
        "--accept-12-word",
        "2",
        "--role",
        "alice=creator:A",
        "--role",
        "bob=cosigner:H",
    ]
    .iter()
    .map(|x| (*x).to_owned())
    .collect();
    let make = move || {
        let mut r = CreateRequest::default();
        r.shapes = Some(std::path::PathBuf::from(&file));
        r.height = Some(973_352);
        r.time = Some(1_793_000_000);
        r.no_other_cards_on_these_paths = true;
        r.keys.keys = vec![M0R_Q_K0.to_owned(), M0R_Q_K1.to_owned()];
        r.seeds.seeds = vec![M0R_Q_A.to_owned(), M0R_Q_H.to_owned()];
        r.accept_12_word = vec![1, 2];
        r.role = vec!["alice=creator:A".to_owned(), "bob=cosigner:H".to_owned()];
        r
    };
    CreateRun {
        make: std::sync::Arc::new(make),
        network: Network::Signet,
        stdin: String::new(),
        argv,
    }
}

/// A published root (`crates/mr-codec/tests/api.rs` `TYPED_ROOT1`).
const M0R_ROOT1: &str = "anxiety ability own sphere oyster original advance lottery borrow vehicle wrong damage above vault spread sphere defense adult genius match reflect round crucial blanket";
/// An epoch-less template (`typed_root`'s "RN" case).
const M0R_ROOT_TEMPLATE: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";

/// The seed grown from `words` for `letter` (a copy of `typed_child`, L209).
fn m0r_child(words: &str, letter: char) -> mr_codec::seeds::Seed {
    let entropy = mr_codec::root::read_root(1, words).unwrap();
    let master = mr_codec::root::root_master(&entropy, "").unwrap();
    let child = mr_codec::bip85::grown(
        &master,
        mr_codec::root::coin(Network::Signet),
        letter as u8 - b'A',
    )
    .unwrap();
    mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &mr_codec::root::words_entropy(&child.words).unwrap(),
        "",
    )
    .unwrap()
}

/// The `--root` run: a copy of `typed_root("RN", None)` (L241) with
/// `typed_root_input("RN")` (L226) as what its `Io` is asked.
fn m0r_root() -> CreateRun {
    let keys: Vec<String> = "BD"
        .chars()
        .enumerate()
        .map(|(seat, letter)| {
            let seed = m0r_child(M0R_ROOT1, letter);
            let path = format!("m/270028'/1'/{seat}'");
            let xpub = seed
                .xpub_at(&path.parse().unwrap(), Network::Signet)
                .unwrap();
            format!(
                "@{seat}=[{}/{}]{xpub}",
                seed.master_fingerprint(),
                &path[2..]
            )
        })
        .collect();
    let mut argv: Vec<String> = [
        "--network",
        "signet",
        "create",
        M0R_ROOT_TEMPLATE,
        "--preset",
        "none",
        "--height",
        "1000000",
        "--time",
        "1900000000",
        "--no-other-cards-on-these-paths",
        "--root",
        "-",
        "--root-first-card",
        "--seat-map",
        "B,D",
        "--role",
        "alice=creator:B,D",
        "--role",
        "bob=heir:D",
        "--keys",
    ]
    .iter()
    .map(|x| (*x).to_owned())
    .collect();
    argv.extend(keys.iter().cloned());
    let make = move || {
        let mut r = CreateRequest::default();
        r.template = Some(M0R_ROOT_TEMPLATE.to_owned());
        r.preset = Some("none".into());
        r.height = Some(1_000_000);
        r.time = Some(1_900_000_000);
        r.no_other_cards_on_these_paths = true;
        r.root_first_card = true;
        r.root = vec!["-".to_owned()];
        r.seat_map = Some("B,D".into());
        r.role = vec!["alice=creator:B,D".to_owned(), "bob=heir:D".to_owned()];
        r.keys.keys = keys.clone();
        r
    };
    CreateRun {
        make: std::sync::Arc::new(make),
        network: Network::Signet,
        stdin: format!("{M0R_ROOT1}\n\n\n\n"),
        argv,
    }
}

/// An `Io` that keeps what `create` records of its rows and checklist;
/// everything else is `ScriptedIo`'s.
struct CreateSpy {
    inner: ScriptedIo,
    /// What `wants_row_needs` answers.
    wants: bool,
    /// Panic when `record_row_needs` is called.
    no_rows: bool,
    rows: Vec<Vec<RowNeeds>>,
    lines: Vec<Vec<String>>,
    items: Vec<Vec<ChecklistItem>>,
}

impl CreateSpy {
    fn new(stdin: &str, wants: bool, no_rows: bool) -> CreateSpy {
        CreateSpy {
            inner: ScriptedIo::new(stdin),
            wants,
            no_rows,
            rows: Vec::new(),
            lines: Vec::new(),
            items: Vec::new(),
        }
    }
}

impl Io for CreateSpy {
    fn ask(&mut self, question: &str) -> Answer {
        self.inner.ask(question)
    }
    fn ask_until_empty(&mut self, question: &str) -> Answer {
        self.inner.ask_until_empty(question)
    }
    fn ask_secret(&mut self, question: &str) -> Answer {
        self.inner.ask_secret(question)
    }
    fn stderr_line(&mut self, line: &str) {
        self.inner.stderr_line(line);
    }
    fn stdout_is_terminal(&self) -> bool {
        self.inner.stdout_is_terminal()
    }
    fn heir_file_check(&mut self, path: &std::path::Path) -> Result<(), api::Failure> {
        self.inner.heir_file_check(path)
    }
    fn heir_file_write(
        &mut self,
        path: &std::path::Path,
        bytes: &[u8],
    ) -> Result<bool, api::Failure> {
        self.inner.heir_file_write(path, bytes)
    }
    fn record_closing_checklist(&mut self, lines: &[String]) {
        self.lines.push(lines.to_vec());
    }
    fn wants_row_needs(&self) -> bool {
        self.wants
    }
    fn record_row_needs(&mut self, rows: &[RowNeeds]) {
        assert!(!self.no_rows, "`record_row_needs` was called");
        self.rows.push(rows.to_vec());
    }
    fn record_closing_items(&mut self, items: &[ChecklistItem]) {
        self.items.push(items.to_vec());
    }
}

/// The three runs of the checklist rows: the owner-heir run, the two-shape
/// run and the `--root` run, each with its shape count and whether its card
/// has an epoch axis.
fn m0r_three_runs() -> Vec<(&'static str, CreateRun, usize, bool)> {
    vec![
        ("owner-heir", m0r_owner_heir_run(), 1, true),
        ("two shapes", m0r_two_shapes(), 2, true),
        ("root", m0r_root(), 1, false),
    ]
}

/// The creator's kit of a typed run.
#[track_caller]
fn creator_kit(t: &TypedOutcome) -> &mr_codec::api::typed::KitView {
    t.kits
        .iter()
        .find(|k| k.role == mr_codec::api::typed::RoleKind::Creator)
        .expect("a creator's kit")
}

/// The creator's kit-note lines that state a row's hand-out needs, less
/// their indent (which is spaces, and not empty).
#[track_caller]
fn needs_notes(t: &TypedOutcome) -> Vec<String> {
    creator_kit(t)
        .notes
        .iter()
        .filter(|n| n.contains(": a hand-out needs "))
        .map(|n| {
            let line = n.trim_start_matches(' ');
            assert_ne!(line.len(), n.len(), "a kit note is indented: {n:?}");
            line.to_owned()
        })
        .collect()
}

/// The flags a kit-note line names as needed now: the backticked words
/// between "a hand-out needs " and ", which the card does not record".
fn flags_named(line: &str) -> Vec<String> {
    let Some(at) = line.find("a hand-out needs `") else {
        return Vec::new();
    };
    let rest = &line[at..];
    let end = rest
        .find(", which the card does not record")
        .expect("the clause's end");
    rest[..end]
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Every entry of `rows` against its line: the line is a kit note of the
/// creator's, in order, and the fields say what the line says.
#[track_caller]
fn rows_say_their_lines(t: &TypedOutcome) {
    let lines: Vec<String> = t.rows.iter().map(|r| r.line.clone()).collect();
    assert_eq!(lines, needs_notes(t));
    for r in &t.rows {
        let l = &r.line;
        let head = if r.shape_tagged {
            format!("shape {}: slot {}: a hand-out needs ", r.shape, r.slot)
        } else {
            format!("slot {}: a hand-out needs ", r.slot)
        };
        assert!(l.starts_with(&head), "{l}");
        assert_eq!(r.needs, flags_named(l), "{l}");
        assert_eq!(
            r.reorder_later.is_some(),
            l.contains(" the order of paths changes, and a hand-out there needs"),
            "{l}"
        );
        assert_eq!(
            r.checked_to
                .map(|c| format!(", checked to epoch {c}; a later epoch")),
            l.find(", checked to epoch ").map(|at| {
                let rest = &l[at..];
                rest[..rest.find(" is checked").expect("the tail")].to_owned()
            }),
            "{l}"
        );
        assert_eq!(
            r.window_may_refuse_later,
            l.contains("refuse for a short lock-up window"),
            "{l}"
        );
    }
}

#[test]
fn m0r_create_rows_are_kit_note_lines() {
    // mr1 §7 `create`: "the hand-out consents that row needs", per row, in
    // the creator's kit notes.
    let t = m0r_pr49_reorder().passed();
    assert_eq!(t.rows.len(), 2, "{:#?}", t.rows);
    rows_say_their_lines(&t);
    assert_eq!(
        t.rows.iter().map(|r| r.slot).collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert_eq!(t.rows[0].needs, Vec::<&str>::new());
    assert_eq!(t.rows[0].line, "slot 0: a hand-out needs no consent");
    assert_eq!(
        t.rows[1].needs,
        vec!["--lockup-slot", "--lockup-no-window", "--reorder-slot"]
    );
    assert_eq!(
        t.rows[1].line,
        "slot 1: a hand-out needs `--lockup-slot`, `--lockup-no-window`, `--reorder-slot`, which the card does not record, checked to epoch 23; a later epoch is checked at hand-out"
    );
    // The caller's `Io` is given the same rows, once, after being told of
    // the kits; `create_typed` does not ask it whether it wants them.
    let run = m0r_pr49_reorder();
    let (make, network) = (run.make.clone(), run.network);
    let (typed_rows, seen) = on_stack(move || {
        let mut io = CreateSpy::new("", false, false);
        let t = api::create_typed(make(), network, &mut io);
        (t.rows, io.rows)
    });
    assert_eq!(typed_rows, t.rows);
    assert_eq!(seen, vec![t.rows.clone()]);
}

#[test]
fn m0r_create_rows_checked_to() {
    // mr1 §7 `create`: "checked to epoch <c>; a later epoch is checked at
    // hand-out".
    let t = m0r_checked_18().passed();
    rows_say_their_lines(&t);
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.rows[1].checked_to, Some(18));
    assert_eq!(
        t.rows[1].line,
        "slot 1: a hand-out needs `--reorder-slot`, which the card does not record, checked to epoch 18; a later epoch is checked at hand-out"
    );
    // The cap did not stop slot 0.
    assert_eq!(t.rows[0].checked_to, None);
    assert_eq!(t.rows[0].line, "slot 0: a hand-out needs no consent");
    assert!(t.rows.iter().all(|r| !r.window_may_refuse_later));
    // A lock-up row whose window `create` passed: the tail that a later
    // epoch may refuse for a short lock-up window (the M0R-4 review's m-1).
    let t = m0r_lockup_suffix().passed();
    rows_say_their_lines(&t);
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.rows[1].needs, vec!["--lockup-slot"]);
    assert_eq!(t.rows[1].checked_to, Some(18));
    assert!(t.rows[1].window_may_refuse_later);
    assert!(
        t.rows[1].line.ends_with(
            ", checked to epoch 18; a later epoch is checked at hand-out, which may then need `--reorder-slot`, or refuse for a short lock-up window; the `mr1` specification's §7a step (2) says what to do"
        ),
        "{}",
        t.rows[1].line
    );
    assert!(!t.rows[0].window_may_refuse_later);
}

#[test]
fn m0r_create_rows_reorder_later() {
    // mr1 §7 `create`: "at epochs <ranges> the order of paths changes".
    let t = m0r_reorder_later().passed();
    rows_say_their_lines(&t);
    assert_eq!(t.rows.len(), 2);
    assert_eq!(
        t.rows[1].reorder_later,
        Some((5..=18).collect::<Vec<u64>>())
    );
    assert_eq!(t.rows[1].needs, Vec::<&str>::new());
    assert_eq!(
        t.rows[1].line,
        "slot 1: a hand-out needs no consent at present; at epochs 5-18 the order of paths changes, and a hand-out there needs `--reorder-slot`, checked to epoch 18; a later epoch is checked at hand-out, which may then need `--reorder-slot`"
    );
    assert_eq!(t.rows[0].reorder_later, None);
    // A row that needs `--reorder-slot` now has no such clause.
    let now = m0r_checked_18().passed();
    assert_eq!(now.rows[1].needs, vec!["--reorder-slot"]);
    assert_eq!(now.rows[1].reorder_later, None);
}

#[test]
fn m0r_create_rows_shapes() {
    // API M0R §6.1: on a card of several shapes each line begins
    // `shape <k>: `.
    let t = m0r_two_shapes().passed();
    rows_say_their_lines(&t);
    assert_eq!(
        t.rows
            .iter()
            .map(|r| (r.shape, r.shape_tagged, r.slot))
            .collect::<Vec<_>>(),
        vec![(0, true, 0), (1, true, 0)]
    );
    for r in &t.rows {
        assert!(
            r.line.starts_with(&format!("shape {}: ", r.shape)),
            "{}",
            r.line
        );
    }
    let one = m0r_pr49_reorder().passed();
    assert!(!one.rows.is_empty());
    for r in &one.rows {
        assert_eq!((r.shape, r.shape_tagged), (0, false));
        assert!(r.line.starts_with("slot "), "{}", r.line);
    }
}

#[test]
fn m0r_create_rows_empty_on_early_refusal() {
    // API M0R §6.1: a request refused before the kits are prepared has no
    // rows and no items, and `api::create`'s refusal.
    let make = || {
        let mut r = m0r_owner_heir();
        r.preset = Some("nonesuch".into());
        r
    };
    let (typed, plain) = on_stack(move || {
        let mut io = ScriptedIo::new("");
        let typed = api::create_typed(make(), Network::Signet, &mut io);
        let mut io = ScriptedIo::new("");
        let plain = api::create(make(), Network::Signet, &mut io);
        (typed, plain)
    });
    assert!(typed.rows.is_empty());
    assert!(typed.closing_items.is_empty());
    assert!(typed.kits.is_empty());
    assert!(typed.outcome.result.is_err());
    assert_eq!(failure_of(&typed.outcome), failure_of(&plain));
    same_bytes(&typed.outcome, &plain);
}

#[test]
fn m0r_create_check_all_epochs() {
    // mr1 §6: "`--check-all-epochs` restores the sweep to every row's E_s".
    let run = m0r_checked_18();
    let t = run.passed();
    assert!(!t.check_all_epochs);
    assert!(t.rows.iter().any(|r| r.checked_to == Some(18)));
    let all = run
        .with(|a| a.check_all_epochs = true, &["--check-all-epochs"])
        .passed();
    assert!(all.check_all_epochs);
    rows_say_their_lines(&all);
    assert_eq!(all.rows.len(), 2);
    assert!(all.rows.iter().all(|r| r.checked_to.is_none()));
    assert_eq!(all.rows[1].needs, vec!["--reorder-slot"]);
}

#[test]
fn m0r_create_closing_items_are_the_lines() {
    // mr1 §7 `create` *The closing checklist*: each item is one printed
    // line, in order.
    for (name, run, _, _) in m0r_three_runs() {
        let t = run.passed();
        assert!(!t.closing_checklist.is_empty(), "{name}");
        assert_eq!(
            t.closing_items
                .iter()
                .map(|i| format!("  - {}", i.text))
                .collect::<Vec<_>>(),
            t.closing_checklist,
            "{name}"
        );
        // The lines are the report's, after "closing checklist:".
        let stdout = t.outcome.stdout();
        let at = stdout.find("closing checklist:\n").expect("the checklist");
        let printed: Vec<&str> = stdout[at..]
            .lines()
            .skip(1)
            .take(t.closing_items.len())
            .collect();
        assert_eq!(printed, t.closing_checklist, "{name}");
        // The caller's `Io` is given the items once, right after the lines.
        let (make, network, stdin) = (run.make.clone(), run.network, run.stdin.clone());
        let (lines, items) = on_stack(move || {
            let mut io = CreateSpy::new(&stdin, false, false);
            let _ = api::create_typed(make(), network, &mut io);
            (io.lines, io.items)
        });
        assert_eq!(lines, vec![t.closing_checklist.clone()], "{name}");
        assert_eq!(items, vec![t.closing_items.clone()], "{name}");
    }
}

#[test]
fn m0r_create_closing_items_sources() {
    // API M0R §6.3: each item's source.
    use ChecklistSource as S;
    for (name, run, shapes, has_axis) in m0r_three_runs() {
        let t = run.passed();
        let items = &t.closing_items;
        let count = |s: S| items.iter().filter(|i| i.source == s).count();
        let root = name == "root";
        // One signer-screen item per shape, in order, after every other
        // item but the destroy line.
        let screens: Vec<Option<usize>> = items
            .iter()
            .filter(|i| i.source == S::SignerScreen)
            .map(|i| i.shape)
            .collect();
        assert_eq!(screens, (0..shapes).map(Some).collect::<Vec<_>>(), "{name}");
        let tail = shapes + usize::from(root);
        let (before, after) = items.split_at(items.len() - tail);
        assert!(
            before
                .iter()
                .all(|i| i.source != S::SignerScreen && i.source != S::DestroyRoot),
            "{name}"
        );
        assert!(
            after[..shapes].iter().all(|i| i.source == S::SignerScreen),
            "{name}"
        );
        for (k, i) in after[..shapes].iter().enumerate() {
            assert!(
                i.text
                    .starts_with(&format!("before the first deposit to shape {k} (id ")),
                "{name}: {}",
                i.text
            );
        }
        // The destroy line: only on the `--root` run, and last.
        assert_eq!(count(S::DestroyRoot), usize::from(root), "{name}");
        if root {
            let last = items.last().expect("an item");
            assert_eq!(last.source, S::DestroyRoot);
            assert!(
                last.text.starts_with("destroy nothing until"),
                "{}",
                last.text
            );
        }
        assert_eq!(count(S::RootCheck) > 0, root, "{name}");
        // The fixed lines.
        assert_eq!(count(S::ColdcardFirstMatch), 1, "{name}");
        assert_eq!(count(S::MigrateOnSpend), usize::from(has_axis), "{name}");
        assert_eq!(count(S::Jade16), 1, "{name}");
        for i in items {
            match i.source {
                S::ColdcardFirstMatch => {
                    assert_eq!(i.text, mr_codec::handout::COLDCARD_FIRST_MATCH);
                }
                S::MigrateOnSpend => assert_eq!(i.text, mr_codec::handout::MIGRATE_ON_SPEND),
                S::Jade16 => assert!(
                    i.text.starts_with("a Jade holds at most 16 registrations"),
                    "{}",
                    i.text
                ),
                S::HeirSeatLine => assert!(
                    i.text
                        .contains("cardless `--seat-lines` run prints no seat check"),
                    "{}",
                    i.text
                ),
                S::SeatCheckStep => assert!(
                    i.text
                        .starts_with("before the first deposit, compare the seat check"),
                    "{}",
                    i.text
                ),
                _ => {}
            }
            // Every item but a signer-screen one names no shape.
            assert_eq!(i.shape.is_some(), i.source == S::SignerScreen, "{name}");
        }
        // These runs: the set's own lines come first; one seat-check step;
        // a line per sealed heir; no seed-language consent, no hot check.
        assert_eq!(items[0].source, S::UnengravedSet, "{name}");
        assert_eq!(count(S::SeatCheckStep), 1, "{name}");
        assert_eq!(
            count(S::HeirSeatLine),
            usize::from(name != "two shapes"),
            "{name}"
        );
        assert_eq!(count(S::SeedLanguageConsent), 0, "{name}");
        assert_eq!(count(S::HotCheck), 0, "{name}");
        // The order of mr1 §7 *The closing checklist*: the sources never go
        // back.
        let rank = |s: S| match s {
            S::UnengravedSet => 0,
            S::RootCheck => 1,
            S::SeedLanguageConsent => 2,
            S::Jade16 => 3,
            S::ColdcardFirstMatch => 4,
            S::MigrateOnSpend => 5,
            S::HotCheck => 6,
            S::SeatCheckStep => 7,
            S::HeirSeatLine => 8,
            S::SignerScreen => 9,
            S::DestroyRoot => 10,
            _ => panic!("a source this row does not know: {s:?}"),
        };
        assert!(
            items
                .windows(2)
                .all(|w| rank(w[0].source) <= rank(w[1].source)),
            "{name}: {:?}",
            items.iter().map(|i| i.source).collect::<Vec<_>>()
        );
    }
}

#[test]
fn m0r_create_typed_outcome_as_create() {
    // API M0R §6.4: `create_typed`'s outcome is `create`'s, and `create`
    // runs no row sweep it did not run: its `Io` is never given the rows,
    // whatever that `Io` answers to `wants_row_needs`.
    for (name, run, _, _) in m0r_three_runs() {
        let t = run.passed();
        let (make, network, stdin) = (run.make.clone(), run.network, run.stdin.clone());
        let (plain, lines) = on_stack(move || {
            let mut io = CreateSpy::new(&stdin, true, true);
            let plain = api::create(make(), network, &mut io);
            (plain, io.lines)
        });
        same_bytes(&t.outcome, &plain);
        assert_eq!(plain.code(), 0, "{name}");
        // `create` still tells its `Io` of the checklist's lines.
        assert_eq!(lines, vec![t.closing_checklist.clone()], "{name}");
    }
}

#[test]
fn m0r_current_only_marked_sibling_and_default_are_reported() {
    let mut fx = oh(&["keep shift:+1", "keep shift:+2"]);
    fx.own_wallet = Some(vec![
        OwnMark::Unmarked,
        OwnMark::Marked {
            open_consent: false,
        },
    ]);
    let mut req = current_req(&fx, years(5), None);
    req.shape = Some(0);
    let answer = api_current(&fx, req).unwrap();
    assert_eq!(answer.shape, 0);
    assert!(answer.notes.is_empty());
    assert_eq!(
        answer
            .slots
            .iter()
            .map(|s| (s.slot, s.own_wallet))
            .collect::<Vec<_>>(),
        [(0, false), (2, true)]
    );
}

#[test]
fn m0r_current_time_members_end_at_the_2038_boundary() {
    // Same post-2038 tip and time-only policy as m11_current_vec_tip_2038_time_card.
    let fx = time_card();
    let mut req = current_req(&fx, years(1), None);
    req.tip.height = 1_500_000;
    req.tip.time = 2_200_000_000;
    let a = api_current(&fx, req).unwrap();
    assert_eq!(a.slots.len(), 1);
    assert_eq!(a.slots[0].result, SlotResult::TimeMembersEnded);
}
