//! The offline sitting's chain-tip step (mr#278 review s1 I1; Brian 2026-12-06): when the approved
//! policy has an absolute lock, the sitting's first step shows what the desktop's node reported
//! and has the user type today's block height and date. It never changes a lock and never refuses.
use crate::net::Ui;

/// The block height and median block time the approval carries.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Approved {
    pub height: i64,
    pub median_time: i64,
    /// The height and time were typed on the desktop (`"tip_source": "typed"`), not read from its node.
    pub typed: bool,
}

/// Why the typed height and date are not believed yet.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Doubt {
    HeightBelowApproved,
    DateBeforeApproval,
    HeightAndDateDisagree,
}

/// A warning the user must acknowledge by typing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Warning {
    /// The confirmed height is this many blocks past the approved height.
    Stale { blocks: i64 },
    /// This absolute lock opens in fewer than 144 blocks (or is open already).
    Soon { lock: i64 },
}

const DAY: i64 = 86_400;
const NOON: i64 = 43_200;
/// Seconds per block, for the typed height against the typed date (about one block in 10 minutes).
const BLOCK_SECONDS: i64 = 600;
/// The smallest disagreement between height and date that is not a mistyped value.
const TOLERANCE_FLOOR: i64 = 144;
/// A confirmed height this far past the approved one earns the stale warning.
pub(crate) const STALE_BLOCKS: i64 = 10_000;
/// A lock that opens in fewer blocks than this earns the soon warning.
pub(crate) const SOON_BLOCKS: i64 = 144;
/// Bitcoin Core's `LOCKTIME_THRESHOLD`: an `after(N)` at or above it is a unix time, not a height.
const LOCKTIME_THRESHOLD: i64 = 500_000_000;

/// The values of every absolute lock (`after(N)`) the policy text holds, presets included. The
/// policy is the shapes text the desktop approved: `preset NAME` or `template TEXT` lines.
pub(crate) fn absolute_locks(policy: &str) -> Vec<i64> {
    let mut found = std::collections::BTreeSet::new();
    for line in policy.lines() {
        let line = line.trim();
        let template = if let Some(t) = line.strip_prefix("template ") {
            t.to_owned()
        } else if let Some(name) = line.strip_prefix("preset ") {
            match mr_codec::app::create::preset_named(name) {
                Ok((_, t)) => t.to_owned(),
                Err(_) => continue,
            }
        } else {
            continue;
        };
        let mut rest = template.as_str();
        while let Some(at) = rest.find("after(") {
            let before_ok = !rest[..at].ends_with(|c: char| c.is_ascii_alphanumeric());
            let tail = &rest[at + "after(".len()..];
            let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
            if before_ok && tail[digits.len()..].starts_with(')') {
                if let Ok(n) = digits.parse::<i64>() {
                    found.insert(n);
                }
            }
            rest = tail;
        }
    }
    found.into_iter().collect()
}

/// The reasons to ask "is this a typing mistake?" about a typed height and date (`day` counts
/// days since 1970-01-01). The date is read as noon UTC of that day. Height and date are compared
/// with each other only when neither is already below the approval.
pub(crate) fn doubts(a: &Approved, height: i64, day: i64) -> Vec<Doubt> {
    let mut found = Vec::new();
    if height < a.height {
        found.push(Doubt::HeightBelowApproved);
    }
    if day < a.median_time.div_euclid(DAY) {
        found.push(Doubt::DateBeforeApproval);
    }
    if found.is_empty() {
        let expected = (day * DAY + NOON - a.median_time) / BLOCK_SECONDS;
        let tolerance = TOLERANCE_FLOOR.max(expected.max(0) / 5);
        if (height - a.height - expected).abs() > tolerance {
            found.push(Doubt::HeightAndDateDisagree);
        }
    }
    found
}

/// The warnings the confirmed height and date call for.
pub(crate) fn warnings(a: &Approved, height: i64, day: i64, locks: &[i64]) -> Vec<Warning> {
    let mut found = Vec::new();
    if height - a.height >= STALE_BLOCKS {
        found.push(Warning::Stale {
            blocks: height - a.height,
        });
    }
    let now = day * DAY + NOON;
    for &lock in locks {
        let soon = if lock < LOCKTIME_THRESHOLD {
            lock - height < SOON_BLOCKS
        } else {
            lock - now < SOON_BLOCKS * BLOCK_SECONDS
        };
        if soon {
            found.push(Warning::Soon { lock });
        }
    }
    found
}

/// `YYYY-MM-DD` to days since 1970-01-01; nothing for any other text or a date that is not real.
pub(crate) fn parse_day(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = text.get(r)?;
        t.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| t.parse().ok())?
    };
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days-from-civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let day = era * 146_097 + doe - 719_468;
    // A day that is not in its month (02-30) comes back as another date.
    (day_text(day) == text).then_some(day)
}

/// Days since 1970-01-01 as `YYYY-MM-DD`.
pub(crate) fn day_text(day: i64) -> String {
    mr_codec::tip::format_date(day.saturating_mul(DAY))
}

fn when(unix: i64) -> String {
    let s = unix.rem_euclid(DAY);
    format!(
        "{} {:02}:{:02} UTC",
        mr_codec::tip::format_date(unix),
        s / 3_600,
        s % 3_600 / 60
    )
}

fn int(n: i64) -> String {
    mr_codec::tip::fmt_int(i128::from(n))
}

/// The question for today's block height.
pub(crate) const HEIGHT_ASK: &str =
    "Type today's block height, from a node or block explorer you trust:";
/// The question for today's date.
pub(crate) const DATE_ASK: &str = "Type today's date, UTC, as YYYY-MM-DD:";
/// B3d: the question when what was typed does not fit the approval.
pub(crate) const MISTAKE_ASK: &str =
    "Is this a typing mistake? Type y to type them again, or n to keep them.";
/// B3's instruction.
const B3_ASK: &str =
    "Is this today's block height and date? Press Enter if yes, or e to change them.";
/// B3's `?` text.
const B3_HELP: &str = "A wrong height or date changes when the heir can spend. The sitting never changes an approved lock.";
/// B3w's `?` text ends with this sentence, after today's full text.
const B3W_HELP_END: &str = "Then approve the wallet again on the desktop; no backup exists yet.";

/// The typed acknowledgement a warning asks for.
pub(crate) const ACK: &str = "KEEP APPROVED LOCKS";

fn ask_height(ui: &mut dyn Ui) -> Option<i64> {
    loop {
        ui.say(HEIGHT_ASK);
        let line = ui.ask()?;
        let digits: String = line.trim().chars().filter(|c| *c != ',').collect();
        match digits.parse::<i64>() {
            Ok(n) if n >= 0 && digits.bytes().all(|c| c.is_ascii_digit()) => return Some(n),
            _ => ui.say("Type the block height as digits only, for example 850000."),
        }
    }
}

fn ask_day(ui: &mut dyn Ui) -> Option<i64> {
    loop {
        ui.say(DATE_ASK);
        let line = ui.ask()?;
        match parse_day(line.trim()) {
            Some(d) => return Some(d),
            None => ui.say(
                "Type the date as four digits, two and two with dashes, for example 2030-03-17.",
            ),
        }
    }
}

fn doubt_lines(a: &Approved, height: i64, day: i64, doubts: &[Doubt]) -> Vec<String> {
    let mut lines = vec!["What you typed does not fit the approval:".to_owned()];
    for d in doubts {
        lines.push(match d {
            Doubt::HeightBelowApproved => format!(
                "- the height you typed ({}) is below the approved height ({}).",
                int(height),
                int(a.height)
            ),
            Doubt::DateBeforeApproval => format!(
                "- the date you typed ({}) is before the approval ({}).",
                day_text(day),
                mr_codec::tip::format_date(a.median_time)
            ),
            Doubt::HeightAndDateDisagree => format!(
                "- the height and the date you typed do not fit each other: from {} to {} about {} blocks pass (one block in ten minutes), and you typed {} more blocks.",
                mr_codec::tip::format_date(a.median_time),
                day_text(day),
                int((day * DAY + NOON - a.median_time) / BLOCK_SECONDS),
                int(height - a.height)
            ),
        });
    }
    lines
}

/// Today's full text of a warning (B3w's `?`).
fn warning_full(a: &Approved, w: &Warning) -> String {
    match w {
        Warning::Stale { blocks } => format!(
            "WARNING: THIS APPROVAL IS {} BLOCKS OLD. The wallet's locks were set from block height {}. They stay exactly as approved: this sitting never changes a lock, because a changed lock would make every backup of this wallet wrong. Because time has passed since the approval, the locks now open sooner from today than the desktop showed. If you want the locks counted from today, stop now and approve the wallet again on the desktop; no backup exists yet.",
            int(*blocks),
            int(a.height)
        ),
        Warning::Soon { lock } if *lock < LOCKTIME_THRESHOLD => format!(
            "WARNING: A LOCK IS ABOUT TO OPEN. A path of this wallet is locked until block height {}, fewer than {SOON_BLOCKS} blocks from today's height, or open already. After it opens, the key on that path can spend this wallet's funds. The lock stays as approved. If that is too soon, stop now and approve the wallet again on the desktop; no backup exists yet.",
            int(*lock)
        ),
        Warning::Soon { lock } => format!(
            "WARNING: A LOCK IS ABOUT TO OPEN. A path of this wallet is locked until {}, fewer than {SOON_BLOCKS} blocks of time from today, or open already. After it opens, the key on that path can spend this wallet's funds. The lock stays as approved. If that is too soon, stop now and approve the wallet again on the desktop; no backup exists yet.",
            when(*lock)
        ),
    }
}

/// B3w's one instruction line of a warning.
fn warning_line(w: &Warning) -> String {
    match w {
        Warning::Stale { blocks } => format!(
            "Approval is {} blocks old. To count locks from today, type stop and approve again. Else type {ACK}.",
            int(*blocks)
        ),
        Warning::Soon { lock } if *lock < LOCKTIME_THRESHOLD => format!(
            "Lock at block {} is open or opens within {SOON_BLOCKS} blocks. Too soon? Type stop, else {ACK}.",
            int(*lock)
        ),
        Warning::Soon { lock } => format!(
            "Lock on {} is open or opens within a day. Too soon? Type stop, else {ACK}.",
            mr_codec::tip::format_date(*lock)
        ),
    }
}

/// The step (B3, B3d, B3w; D11): the approval's height and date, Enter to confirm them or `e` to
/// type today's own, then one line per lock warning. `None` at the end of input, and after a typed
/// `stop` at a warning (a typed stop: exit 130, nothing delivered). Nothing is shown or asked when
/// the policy has no absolute lock. It never refuses and never changes a lock.
pub(crate) fn confirm(ui: &mut dyn Ui, a: &Approved, policy: &str) -> Option<()> {
    let locks = absolute_locks(policy);
    if locks.is_empty() {
        return Some(());
    }
    ui.say(&format!(
        "Block {} \u{b7} {}. {}",
        int(a.height),
        mr_codec::tip::format_date(a.median_time),
        if a.typed {
            "Typed on the desktop when you approved."
        } else {
            "From the desktop's node when you approved."
        }
    ));
    let edit = loop {
        ui.say(B3_ASK);
        match ui.ask()?.trim() {
            "" => break false,
            "e" | "E" => break true,
            "?" => ui.say(B3_HELP),
            _ => {}
        }
    };
    let (height, day) = if edit {
        loop {
            let height = ask_height(ui)?;
            let day = ask_day(ui)?;
            let found = doubts(a, height, day);
            if found.is_empty() {
                break (height, day);
            }
            for l in doubt_lines(a, height, day, &found) {
                ui.say(&l);
            }
            let again = loop {
                ui.say(MISTAKE_ASK);
                match ui.ask()?.trim().to_ascii_lowercase().as_str() {
                    "y" | "yes" => break true,
                    "n" | "no" => break false,
                    _ => ui.say("Type y or n."),
                }
            };
            if !again {
                break (height, day);
            }
        }
    } else {
        (a.height, a.median_time.div_euclid(DAY))
    };
    for w in warnings(a, height, day, &locks) {
        loop {
            ui.say(&warning_line(&w));
            let answer = ui.ask()?;
            let answer = answer.trim();
            if answer == ACK {
                break;
            }
            if answer.eq_ignore_ascii_case("stop") {
                return crate::wipe::typed_stop();
            }
            if answer == "?" {
                ui.say(&warning_full(a, &w));
                ui.say(B3W_HELP_END);
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests;
