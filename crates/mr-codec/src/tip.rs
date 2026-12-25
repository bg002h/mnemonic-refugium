//! The tip: the per-network anchor, the tip check, and dates (spec §7 "The
//! `mr` tool", §6 "Dates are estimates; heights are authoritative"; plan
//! M9).
//!
//! **The tool never reads the machine's clock** (spec §7). Every tip is
//! given by the caller as `--height` and `--time` (the median time past at
//! that height, unix seconds), and every date is computed from it; no code
//! in this workspace reads the system clock or a monotonic clock, or links a
//! date library (test `m9_tip_never_reads_clock` scans every source file).
//!
//! The anchor decides no member and no card byte (spec §7: "it is not frozen
//! per version: each tool release refreshes it to a recent block"). This
//! release's anchors are *defaults* recorded in errata E27 and FOLLOWUPS
//! `mr-tip-anchor-refresh`.

use crate::eval::Tip;
use crate::guard::{Guard, Outcome, Verdict};
use crate::{Error, Network};

/// A (height, time) pair the tip check extrapolates from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    /// Block height.
    pub height: i64,
    /// The block's time (unix seconds).
    pub time: i64,
}

/// The largest disagreement the check lets pass: 180 days (spec §7: "by
/// more than 180 days, the margin the heir's default scan allows for").
pub const TIP_TOLERANCE_SECONDS: i64 = 180 * 86_400;

/// Expected seconds per block for the anchor check (§7), distinct from date estimates.
const ANCHOR_SECONDS_PER_BLOCK: i128 = 600;

/// Seconds per block for every date and duration (spec §6: "Dates and
/// duration conversions use 9 minutes per block").
pub const DATE_SECONDS_PER_BLOCK: i64 = 540;

/// This release's anchor for a network (spec §7: "Each network has its own
/// anchor, regtest has none").
pub fn anchor(network: Network) -> Option<Anchor> {
    match network {
        // Block 840,000 (the fourth halving), 2024-04-20.
        Network::Main => Some(Anchor {
            height: 840_000,
            time: 1_713_571_767,
        }),
        // The signet and testnet3 genesis blocks.
        Network::Signet => Some(Anchor {
            height: 0,
            time: 1_598_918_400,
        }),
        Network::Testnet => Some(Anchor {
            height: 0,
            time: 1_296_688_602,
        }),
        Network::Regtest => None,
    }
}

/// The first value of nLockTime read as a unix time, not a height: Bitcoin
/// Core's `LOCKTIME_THRESHOLD` (`src/script/script.h`; BIP 65, BIP 113).
/// No block height reaches it.
pub const LOCKTIME_THRESHOLD: i64 = 500_000_000;

/// A network's genesis block time, unix seconds: Bitcoin Core
/// `src/kernel/chainparams.cpp`, the `nTime` of `CreateGenesisBlock` in
/// `CMainParams`, `CTestNetParams` (testnet3), `SigNetParams` (the default
/// signet) and `CRegTestParams`. No tip's median time past is before it.
pub fn genesis_time(network: Network) -> i64 {
    match network {
        Network::Main => 1_231_006_505,
        Network::Testnet | Network::Regtest => 1_296_688_602,
        Network::Signet => 1_598_918_400,
    }
}

/// How a verb runs the check (spec §7: `create`, `upgrade`, `current`,
/// `address` and `member` refuse; `export` warns only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipMode {
    /// Refuse on mainnet (off mainnet the check only warns).
    Refuse,
    /// Warn only (`export`).
    WarnOnly,
}

/// The line every verb that takes a tip prints before any deadline verdict
/// (spec §7: "tip = \<height\>, ≈ \<date\>; this must be the current tip").
pub fn tip_line(tip: Tip) -> String {
    format!(
        "tip = {}, ≈ {}; this must be the current tip",
        fmt_int(i128::from(tip.height)),
        format_date(tip.time)
    )
}

/// The tip check of `network` (spec §7). The verdict's lines start with
/// [`tip_line`]. A height below the anchor's is refused with no override on
/// mainnet ([`Error::TipBelowAnchor`]); a height and time that disagree with
/// the anchor, extrapolated at 10 minutes per block, by more than 180 days
/// give a [`Guard::Tip`] refusal (override `--accept-tip`). Off mainnet both
/// only warn; with no anchor there is nothing to check.
///
/// First, on every network and with no override, a tip no chain can have
/// (errata E51 item 8): a height at or past [`LOCKTIME_THRESHOLD`]
/// ([`Error::TipNotAHeight`]) or a time before the network's genesis block
/// ([`Error::TipBeforeGenesis`]), as a swapped `--height`/`--time` gives.
/// Refused in [`TipMode::Refuse`]; `export` ([`TipMode::WarnOnly`]) warns.
pub fn check_tip(network: Network, tip: Tip, mode: TipMode) -> Result<Verdict, Error> {
    let impossible = impossible_tip(network, tip);
    if let Some(err) = impossible {
        if mode == TipMode::Refuse {
            return Err(err);
        }
        return Ok(Verdict::new(
            Guard::Tip,
            Outcome::Warn,
            vec![tip_line(tip), err.to_string()],
        ));
    }
    if network == Network::Testnet {
        return Ok(check_test_chain(anchor(network), tip));
    }
    check_tip_against(anchor(network), network == Network::Main, tip, mode)
}

/// What the tip check says on testnet3 instead of its mainnet text (errata
/// E52 R2-27; spec §7 L8548-8550 "test chains do not keep 10-minute
/// blocks"): its min-difficulty blocks decouple height from time and its
/// anchor is its genesis block, so no release is "current" and there is
/// nothing to override. Signet keeps the check: its signed blocks are
/// targeted at 10 minutes (the spec's `--time` extrapolation, L5791 and
/// L6037, is built on the release anchor) and the §7a rehearsal is built on
/// its anchor; whether a live signet tip stays within 180 days of that
/// extrapolation was not checked against a node (errata E52 batch A, M3
/// review r1 N-4), so a signet tip may draw the mainnet text.
pub const TEST_CHAIN_NOTE: &str = "test chains do not keep 10-minute blocks: the tip check and the dates are rough; check the tip by hand";

/// The testnet3 tip check: one line when the tip and the anchor,
/// extrapolated at 10 minutes per block, disagree by more than 180 days
/// (the case the mainnet check would warn of), else the tip line alone.
fn check_test_chain(anchor: Option<Anchor>, tip: Tip) -> Verdict {
    let mut lines = vec![tip_line(tip)];
    let off = anchor.map_or(0, |a| {
        let expected = i128::from(a.time)
            + (i128::from(tip.height) - i128::from(a.height)) * ANCHOR_SECONDS_PER_BLOCK;
        (i128::from(tip.time) - expected).abs()
    });
    if off <= i128::from(TIP_TOLERANCE_SECONDS) {
        return Verdict::new(Guard::Tip, Outcome::Pass, lines);
    }
    lines.push(TEST_CHAIN_NOTE.to_owned());
    Verdict::new(Guard::Tip, Outcome::Warn, lines)
}

/// The tip check's suggestion of the flag, at the end of its anchor line.
const ACCEPT_TIP_SUGGESTED: &str = " or `--accept-tip`";

/// The tip check's lines as printed when `--accept-tip` is given: its
/// anchor line says the flag is given rather than suggesting it (errata E51
/// "fix-list Minors and Nits", journeys J2 F10, J5 F16).
pub fn accept_tip_given(lines: Vec<String>, given: bool) -> Vec<String> {
    if !given {
        return lines;
    }
    lines
        .into_iter()
        .map(|l| match l.strip_suffix(ACCEPT_TIP_SUGGESTED) {
            Some(head) => format!("{head} (`--accept-tip` is given)"),
            None => l,
        })
        .collect()
}

/// The tip check's lines for a verb that rejects `--accept-tip` (`export`,
/// which only warns): the anchor line without its suggestion of the flag
/// (errata E52 R2-45).
pub fn without_accept_tip(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .map(|l| match l.strip_suffix(ACCEPT_TIP_SUGGESTED) {
            Some(head) => head.to_owned(),
            None => l,
        })
        .collect()
}

/// Why no chain of `network` can have `tip` (errata E51 item 8): a height
/// at or past [`LOCKTIME_THRESHOLD`], or a time before the genesis block.
/// `export`, which only warns, dates nothing from such a tip (review
/// r1-M-1).
pub fn impossible_tip(network: Network, tip: Tip) -> Option<Error> {
    if tip.height >= LOCKTIME_THRESHOLD {
        Some(Error::TipNotAHeight { height: tip.height })
    } else {
        let genesis = genesis_time(network);
        (tip.time < genesis).then_some(Error::TipBeforeGenesis {
            time: tip.time,
            genesis,
        })
    }
}

/// [`check_tip`] against a given anchor, `enforce` true on mainnet.
pub fn check_tip_against(
    anchor: Option<Anchor>,
    enforce: bool,
    tip: Tip,
    mode: TipMode,
) -> Result<Verdict, Error> {
    let mut lines = vec![tip_line(tip)];
    let Some(a) = anchor else {
        return Ok(Verdict::new(Guard::Tip, Outcome::Pass, lines));
    };
    let refuse = enforce && mode == TipMode::Refuse;
    if tip.height < a.height {
        let err = Error::TipBelowAnchor {
            height: tip.height,
            anchor_height: a.height,
        };
        if refuse {
            return Err(err);
        }
        lines.push(err.to_string());
        return Ok(Verdict::new(Guard::Tip, Outcome::Warn, lines));
    }
    // i128 throughout: the inputs are i64 and one product by 600 is formed.
    let expected = i128::from(a.time)
        + (i128::from(tip.height) - i128::from(a.height)) * ANCHOR_SECONDS_PER_BLOCK;
    let off = (i128::from(tip.time) - expected).abs();
    if off <= i128::from(TIP_TOLERANCE_SECONDS) {
        return Ok(Verdict::new(Guard::Tip, Outcome::Pass, lines));
    }
    let age = (i128::from(tip.time) - i128::from(a.time)).div_euclid(86_400);
    lines.push(format!(
        "tip height {} and time {} disagree by {} days with this release's anchor (height {}, \
         {}) extrapolated at 10 minutes per block, more than 180 days",
        fmt_int(i128::from(tip.height)),
        fmt_int(i128::from(tip.time)),
        fmt_int(off / 86_400),
        fmt_int(i128::from(a.height)),
        format_date(a.time)
    ));
    if tip.time < a.time {
        // A time before the anchor's is a mistyped `--time`, not an old
        // release (errata E52 R2-28): the age would read negative.
        lines.push(format!(
            "the tip's time is {} days before this release's anchor ({}): check `--time`",
            fmt_int((i128::from(a.time) - i128::from(tip.time)) / 86_400),
            format_date(a.time)
        ));
    } else if (off / 86_400) * 10 > age {
        // A release's age explains a tenth of the gap at most (errata E53 M-w):
        // a gap that large is a mistyped flag, not an old release.
        lines.push(format!(
            "this release's anchor is {} days old at this tip, which does not explain a gap of \
             {} days: check `--height` and `--time` (`blocks` and `mediantime` in your node's \
             `bitcoin-cli getblockchaininfo`){ACCEPT_TIP_SUGGESTED}",
            fmt_int(age),
            fmt_int(off / 86_400)
        ));
    } else {
        lines.push(format!(
            "this release's anchor is {} days old at this tip: if the tip is right, use a \
             current release{ACCEPT_TIP_SUGGESTED}",
            fmt_int(age)
        ));
    }
    // A refusal leads with the disagreement, not the tip echo (errata E55
    // nits; journey J5 N6), and the remedy follows the disagreement it
    // explains: the echo ends the lines (review r1 N1).
    if refuse && lines.len() > 1 {
        lines.rotate_left(1);
    }
    let mut v = Verdict::new(
        Guard::Tip,
        if refuse {
            Outcome::Refuse
        } else {
            Outcome::Warn
        },
        lines,
    );
    v.on_override =
        vec!["an heir's default scan may not reach members funded with this tip".to_owned()];
    Ok(v)
}

/// The unix time of a height, estimated from the tip at 9 minutes per block
/// (spec §6).
pub fn height_time(height: i64, tip: Tip) -> i64 {
    saturate(height_time_i128(i128::from(height), tip))
}

/// [`height_time`] in `i128`, for heights already on an `i128` axis.
pub fn height_time_i128(height: i128, tip: Tip) -> i128 {
    i128::from(tip.time) + (height - i128::from(tip.height)) * DATE_SECONDS_PER_BLOCK as i128
}

/// An `i128` clamped into `i64`.
pub fn saturate(v: i128) -> i64 {
    i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX })
}

/// A unix time as a UTC date, `YYYY-MM-DD` (proleptic Gregorian; pure
/// integer arithmetic, no clock).
pub fn format_date(unix: i64) -> String {
    format_date_i128(i128::from(unix))
}

/// [`format_date`] for any `i128` time (a date far outside `i64` years is
/// still printed, never a panic).
pub fn format_date_i128(unix: i128) -> String {
    // Howard Hinnant's days-to-civil, in i128.
    let z = unix.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i128::from(m <= 2);
    if y > 9999 {
        // A date that far out is no date (errata E53 nit): four digits end here.
        return PAST_9999.to_owned();
    }
    format!("{y:04}-{m:02}-{d:02}")
}

/// The date of a height, estimated from the tip at 9 minutes per block.
pub fn height_date(height: i64, tip: Tip) -> String {
    format_date_i128(height_time_i128(i128::from(height), tip))
}

/// Seconds per block at the early edge of a date band (spec §6 *Dates are
/// estimates*: 9.5 minutes per block).
pub const BAND_EARLY_SECONDS_PER_BLOCK: i128 = 570;

/// Seconds per block at the late edge of a date band (10.5 minutes per
/// block).
pub const BAND_LATE_SECONDS_PER_BLOCK: i128 = 630;

/// The band of a height's date (spec §6 *Dates are estimates*, W-14 stage
/// 2): the early and late dates, `YYYY-MM-DD`, at the tip's time plus (H -
/// the tip's height) x 570 s and x 630 s; an edge past the year 9999 reads
/// "after the year 9999" ([`format_date_i128`]).
pub fn height_band(height: i64, tip: Tip) -> (String, String) {
    height_band_i128(i128::from(height), tip)
}

/// [`height_band`] for a height on an `i128` axis.
pub fn height_band_i128(height: i128, tip: Tip) -> (String, String) {
    let at = |per: i128| {
        format_date_i128(i128::from(tip.time) + (height - i128::from(tip.height)) * per)
    };
    (
        at(BAND_EARLY_SECONDS_PER_BLOCK),
        at(BAND_LATE_SECONDS_PER_BLOCK),
    )
}

/// A band as the sites print it: "estimated between \<e\> and \<l\>", or
/// "estimated after the year 9999" when both edges are past it (spec §11.2
/// *The date band, site by site*, notation).
pub fn band_text(height: i128, tip: Tip) -> String {
    band_phrase("estimated", height, tip)
}

/// [`band_text`] with another lead word ("estimated to open", form P).
pub fn band_phrase(lead: &str, height: i128, tip: Tip) -> String {
    let (e, l) = height_band_i128(height, tip);
    if e == PAST_9999 && l == PAST_9999 {
        format!("{lead} {PAST_9999}")
    } else {
        format!("{lead} between {e} and {l}")
    }
}

/// What a date past the year 9999 reads ([`format_date_i128`]).
const PAST_9999: &str = "after the year 9999";

/// `n` and its noun, singular for 1 (`1 block`, `4,320 blocks`).
pub fn count_noun(n: i128, noun: &str) -> String {
    format!("{} {noun}{}", fmt_int(n), if n == 1 { "" } else { "s" })
}

/// What a height is, for the parentheses after it (errata E52 R2-30): the
/// lock of an open row (`open`, a [`crate::paths::LockOrigin::Open`] lock;
/// review r1 M-5: keyed on the row, not on a height of 1 or less, which a
/// template may also write) is "any time, an open row" (a date for it would
/// predate the chain); a height the tip has reached is
/// "reached" (a date extrapolated backward from the tip moves with the
/// tip); a later height is its date band, "estimated between 2034-11-27 and
/// 2035-05-26" (W-14 stage 2; before it one date at 9 minutes per block,
/// "≈ 2034-08-28").
pub fn height_when(height: i64, tip: Tip, open: bool) -> String {
    if open {
        "any time, an open row".to_owned()
    } else if height <= tip.height {
        "reached".to_owned()
    } else {
        band_text(i128::from(height), tip)
    }
}

/// An integer with thousands separators (`1,260,000`).
pub fn fmt_int(n: i128) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}
