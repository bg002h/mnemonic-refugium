//! `mr current <mr1> --height H --time T --lead L [--slot S] [--min-lead L]
//! [--beyond-horizon] [--accept-tip]` (spec §7 `current`): the nearest epoch
//! whose every absolute lock, in slot S, is at least L away. It prints no
//! address and no member, so it takes no `--compromised` and prints no
//! reminder.

use clap::Args;
use mr_codec::Network;
use mr_codec::current::{self, EPOCHLESS, Outcome, Query, TIME_MEMBERS_ENDED};
use mr_codec::guard;
use mr_codec::header::OwnMark;

use crate::common::{CardString, Failure, Report};
use crate::handout::TipArgs;

/// A duration as given (`2y`, `26w`, `30d`, `36h`, or bare days) and in
/// seconds.
#[derive(Debug, Clone)]
pub struct Duration {
    /// The text as written.
    pub text: String,
    /// Seconds.
    pub seconds: i64,
}

/// Parses a duration: a whole or decimal number (`2`, `9.5`; thousands
/// separators allowed in the whole part, in groups of three, so a printed lead such as `2,770 days` can be given
/// back as `2,770d`) and a unit, `y` (365.25 days), `w`, `d` or `h`; a bare
/// number is days.
pub fn parse_duration(s: &str) -> Result<Duration, String> {
    // The `LEAD` of a printed `--lead LEAD` is named (re-check r1 M-3).
    if mr_codec::guard::printed_placeholder(s) {
        return Err(mr_codec::guard::placeholder_text(s, "the duration"));
    }
    let bad = || "a duration such as 2y, 26w, 30d or 36h (a bare number is days)".to_owned();
    let (num, unit) = match s.char_indices().last() {
        Some((i, c)) if c.is_ascii_alphabetic() => (&s[..i], c),
        _ => (s, 'd'),
    };
    let per: i128 = match unit {
        'y' => 31_557_600,
        'w' => 604_800,
        'd' => 86_400,
        'h' => 3_600,
        _ => return Err(bad()),
    };
    // Commas only as thousands separators of the whole part (review M11
    // n-6): `2,770`, `1,000,000`; never `1,2,3` or in the fraction.
    let (whole_part, _) = num.split_once('.').unwrap_or((num, ""));
    if num.contains(',') {
        let groups: Vec<&str> = whole_part.split(',').collect();
        let ok = !num.split_once('.').is_some_and(|(_, f)| f.contains(','))
            && (1..=3).contains(&groups[0].len())
            && groups[1..].iter().all(|g| g.len() == 3);
        if !ok {
            return Err(bad());
        }
    }
    let num = num.replace(',', "");
    let num = num.as_str();
    let (int, frac) = num.split_once('.').unwrap_or((num, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if int.is_empty() || !digits(int) || !digits(frac) || (num.contains('.') && frac.is_empty()) {
        return Err(bad());
    }
    if int.len() > 12 || frac.len() > 6 {
        return Err("too long a duration".to_owned());
    }
    let scale = 10i128.pow(frac.len() as u32);
    let whole: i128 = int.parse().map_err(|_| bad())?;
    let part: i128 = if frac.is_empty() {
        0
    } else {
        frac.parse().map_err(|_| bad())?
    };
    let seconds = (whole * scale + part) * per / scale;
    let seconds = i64::try_from(seconds).map_err(|_| "too long a duration".to_owned())?;
    Ok(Duration {
        text: s.to_owned(),
        seconds,
    })
}

/// `current`'s arguments.
#[derive(Args)]
pub struct CurrentArgs {
    /// The card's strings (one, or each chunk of a chunked card).
    #[arg(required = true, num_args = 1.., value_name = "mr1", value_parser = CardString { mr1_only: true, md1: false })]
    pub card: Vec<String>,
    /// The shape k of a card with two or more shapes (0 … K − 1; default
    /// 0).
    #[arg(long, value_name = "k")]
    pub shape: Option<usize>,
    #[command(flatten)]
    pub tip: TipArgs,
    /// The lead: how far every absolute lock must be from the tip (2y, 26w,
    /// 30d, 36h; a bare number is days; a block counts 9 minutes).
    #[arg(long, value_name = "L", value_parser = parse_duration)]
    pub lead: Duration,
    /// The slot S (default 0; without it, each own-wallet row is answered
    /// too).
    #[arg(long, value_name = "S", value_parser = crate::common::parse_slot)]
    pub slot: Option<usize>,
    /// The minimum lead: never offers a lead below it (default 30 days).
    #[arg(long, value_name = "L", value_parser = parse_duration, default_value = mr_codec::current::DEFAULT_MIN_LEAD_DAYS)]
    pub min_lead: Duration,
    /// Answer an epoch beyond the heir's default scan.
    #[arg(long)]
    pub beyond_horizon: bool,
    #[command(flatten)]
    pub chain: crate::common::ChainArgs,
}

/// A marked row's refusal `text`, labelled with its slot `s` once: a text
/// that starts "slot `s`: " reads "wallet at slot `s`: …", one that names
/// slot `s` elsewhere reads "wallet: …" (the text already names it), and
/// one that names no slot is prefixed "wallet at slot `s`: " (review M12 r2
/// n-r2-1, r3 n-r3-1).
pub(crate) fn wallet_label(text: &str, s: impl std::fmt::Display) -> String {
    let slot = format!("slot {s}");
    if let Some(rest) = text.strip_prefix(&format!("{slot}: ")) {
        return format!("wallet at {slot}: {rest}");
    }
    let names = text.match_indices(&slot).any(|(at, m)| {
        let end = at + m.len();
        !text[..at].ends_with(|c: char| c.is_alphanumeric())
            && !text[end..].starts_with(|c: char| c.is_ascii_digit())
    });
    if names {
        format!("wallet: {text}")
    } else {
        format!("wallet at {slot}: {text}")
    }
}

/// Runs `current`.
pub fn run(a: &CurrentArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    let cards = crate::common::read_chain_cards(&a.card, &a.chain.card, network)?;
    let card = cards[0].clone();
    let ch = crate::common::chain_checks(&cards, crate::common::ChainUse::Warn, r)?;
    // Spec §5d: AT1 or AT2 first on stderr, then a later card's line.
    let mut first: Vec<String> = mr_codec::chain::room_line(&ch, &cards)
        .into_iter()
        .collect();
    if card.header.link.is_some() {
        first.push(mr_codec::chain_text::current_later_card(
            &card.digest().to_hex(),
        ));
    }
    r.first_notes(first);
    for w in &card.warnings {
        r.warn(w.to_string());
    }
    // Spec §3 *Shapes*: `--shape k`, T14 past the last shape.
    let shape = crate::common::card_shape(&card, a.shape)?;
    let printed_shape = crate::common::printed_shape(&card, a.shape);
    let from = r.out.len();
    let mut info: Vec<String> = Vec::new();
    let tip = a.tip.check(network, true, &mut info, r)?;
    r.lines(std::mem::take(&mut info));
    // Plan D9 (c): the shape's heading right after the `tip = …` line.
    let at = r.out[from..]
        .iter()
        .position(|l| l.starts_with("tip = "))
        .map_or(r.out.len(), |i| from + i + 1);
    r.out.insert(at, shape.label());
    // One set-wide e_hi on a set with addenda (spec §7 *Recovery*; J1 plan Q15).
    let ev_set = mr_codec::chain::set_evaluator(&cards, 0, shape.index())?;
    let ev = &ev_set;
    if !ev.axis().has_axis() {
        r.line(EPOCHLESS);
    }
    let marks = shape.own_wallet().cloned().unwrap_or_default();
    let mark = |s: usize| {
        s.checked_sub(1)
            .and_then(|i| marks.get(i))
            .copied()
            .unwrap_or(OwnMark::Unmarked)
    };
    // Without --slot: slot 0 and each marked row (spec §6).
    let slots: Vec<(usize, bool)> = match a.slot {
        Some(s) => vec![(s, false)],
        None => std::iter::once((0, false))
            .chain(
                (1..ev.slot_count())
                    .filter(|&s| matches!(mark(s), OwnMark::Marked { .. }))
                    .map(|s| (s, true)),
            )
            .collect(),
    };
    let horizon = card
        .header
        .horizon
        .map_or(guard::DEFAULT_HORIZON_YEARS, u32::from);
    // A `--lead` below `--min-lead` searches at the minimum (errata E51
    // item 7), said once.
    if let Some(w) = current::floored_lead(
        a.lead.seconds,
        &a.lead.text,
        a.min_lead.seconds,
        &a.min_lead.text,
    ) {
        r.warn(w);
    }
    // On a card that a successor given replaces, no line says to stay on it.
    let retired = mr_codec::chain_text::retired_pair(&ch, &cards);
    let mut answered = 0usize;
    let mut refusals = Vec::new();
    for (s, wallet) in slots {
        let q = Query {
            slot: s,
            tip,
            lead: a.lead.seconds,
            lead_text: &a.lead.text,
            min_lead: a.min_lead.seconds,
            min_lead_text: &a.min_lead.text,
            min_lead_given: crate::common::min_lead_given(),
            min_lead_days: false,
            beyond_horizon: a.beyond_horizon,
            horizon_years: horizon,
        };
        // E45 build follow-up (1): an error ending the run (a slot the
        // card lacks, a row with no spending path) prints after the earlier
        // slots' refusals, never in their place.
        let outcome = match current::answer(ev, &q) {
            Ok(o) => o,
            Err(e) => {
                // A marked row's ending refusal is labelled like its other
                // refusals, its slot named once (review M12 r2 n-r2-1, r3
                // n-r3-1).
                let text = e.to_string();
                // The run's class is the error's, plus REFUSED for the
                // earlier slots' refusals it prints (errata E105, R1).
                let mut code = e.exit_class();
                if !refusals.is_empty() {
                    code = crate::exit_codes::add(code, crate::exit_codes::REFUSED);
                }
                refusals.push(if wallet { wallet_label(&text, s) } else { text });
                return Err(Failure::with_code(code, refusals.join("\n")));
            }
        };
        match outcome {
            Outcome::Answer(ans) => {
                answered += 1;
                r.line(if wallet {
                    format!("wallet at slot {s}: epoch {}", ans.epoch)
                } else {
                    format!("slot {s}: epoch {}", ans.epoch)
                });
                // The paths named by their card seats (J3 Build impact (14)).
                r.lines(ans.lines.iter().map(|l| shape.in_card_seats(l)));
                for w in ans.warnings {
                    r.warn(shape.in_card_seats(&w));
                }
                let consent = matches!(mark(s), OwnMark::Marked { open_consent: true });
                let line = match &retired {
                    Some((d, l)) => mr_codec::chain_text::current_retired(d, l),
                    None => current::migration_line(ev, ans.epoch, s, tip, consent)?,
                };
                let open_row = current::is_open_row(ev, ans.epoch, s, tip, consent)?;
                r.line(line);
                // An open row's funds go to slot 0, which `address` says to
                // keep them off when the row locked a path slot 0 spends
                // (errata E53 M-v; spec §7a): the same lines follow.
                if open_row && retired.is_none() {
                    let strings = crate::common::canonical_card_strings(&a.card);
                    let chain = crate::common::set_peer_strings(&cards, &a.chain.card);
                    let call = mr_codec::handout::CardCall {
                        strings: &strings,
                        network,
                        min_lead: (a.min_lead.seconds
                            != mr_codec::current::DEFAULT_MIN_LEAD_SECONDS)
                            .then_some(a.min_lead.text.as_str()),
                        accept_tip: a.tip.accept_tip,
                        shape: printed_shape,
                        chain: &chain,
                    };
                    r.lines(
                        mr_codec::handout::migrating_lines(ev, ans.epoch, s, tip, &call)?
                            .iter()
                            .map(|l| shape.in_card_seats(l)),
                    );
                }
            }
            Outcome::TimeMembersEnded => r.line(format!("slot {s}: {TIME_MEMBERS_ENDED}")),
            // Without --slot every refusal names its slot (review M11 n-2).
            Outcome::Refused(text) => refusals.push(if wallet {
                wallet_label(&text, s)
            } else if a.slot.is_none() && !text.contains(&format!("slot {s} ")) {
                format!("slot {s}: {text}")
            } else {
                text
            }),
        }
    }
    if !refusals.is_empty() {
        return Err(Failure::refused(refusals.join("\n")));
    }
    if answered == 0 {
        return Err(Failure::no(
            "no slot asked can be answered at this tip (see above)",
        ));
    }
    if printed_shape.is_some() {
        r.prefix_out_from(from, &shape.label(), &format!("shape {}: ", shape.index()));
    }
    Ok(crate::exit_codes::SUCCESS)
}
