//! How the runner sweeps each compromised shape (step H): spec §5f *AT48*,
//! the older-epoch line and AT48's "E and S" line.

use mr_codec::lost::{self, At, Form};
use mr_codec::lost_text;

use super::slots::{self, Reading};
use super::{Out, Run};

/// Step H: AT48 (spec §5f *AT48, how the runner sweeps a compromised
/// shape*; J3-OPEN Q2, option C′; errata E159, E162): for each compromised
/// shape, in the sweep order, one line for each group of slots that read
/// the same for \<U\> (the runner's seats on its card); the `mr member`
/// command in full in the first of them that has one, or on a line of its
/// own when only a "With \<letters\>" clause needs it; then the older-epoch
/// line when a valid member (e, s), e ≠ e_s, could change one of them and
/// the line has not printed yet, then the "E and S" line once a `mr member`
/// command has printed.
pub(crate) fn at48(run: &Run, out: &mut Out) {
    for &(c, k) in &run.analysis.sweep_order {
        let digest = (run.cards.len() > 1).then(|| run.cards[c].digest().to_hex());
        let shape = lost_text::h_shape(k, digest.as_deref());
        let full = lost_text::at48_command(&command(run, c, k, true));
        let above = lost_text::at48_command_above(&shape);
        let read = |e: u64, s: usize| reading(run, c, k, e, s);
        let text = |r: &Reading| at48_line(run, c, k, "", r, "").text;
        let readings = slots::readings(run, c, k, &read);
        let change =
            !out.older_epoch_printed && slots::could_change(run, c, k, &readings, &read, &text);
        let groups = slots::groups(readings, &text);
        let mut printed = false;
        let mut with = false;
        for g in &groups {
            let place = if groups.len() == 1 {
                shape.clone()
            } else {
                lost_text::shape_slots(&shape, &g.slots)
            };
            let how = if printed { &above } else { &full };
            let line = at48_line(run, c, k, &place, &g.reading, how);
            out.push(line.text);
            printed |= line.command;
            with |= g.reading.short.is_some();
        }
        if with && !printed {
            let seeds = run
                .analysis
                .cards
                .get(c)
                .is_some_and(|ca| !ca.runner.is_empty());
            out.push(if seeds {
                lost_text::at48_with_command(&shape, &full)
            } else {
                lost_text::at48_with_command_no_seed(&shape, &command(run, c, k, true))
            });
            printed = true;
        }
        out.member_command_printed |= printed;
        if change {
            older_epoch(run, out, c, k);
        }
        e_and_s(out);
    }
}

/// Step H: the older-epoch line, once, and AT48's "E and S" line, once
/// (spec §5f *Paths*), after a line of shape `shape` of card `card` (step
/// G calls it after an AT43 line that a member at another epoch could
/// change; [`at48`] after an AT48 line): `--for-spend --compromised` when
/// that shape is a compromised shape of its card, else `--for-spend`
/// alone (J3-OPEN-R3 Q1, option B).
pub(crate) fn older_epoch(run: &Run, out: &mut Out, card: usize, shape: usize) {
    if !out.older_epoch_printed {
        let compromised = run
            .analysis
            .cards
            .get(card)
            .is_some_and(|ca| ca.compromised.contains(&shape));
        out.push(lost_text::older_epoch_line(&command(
            run,
            card,
            shape,
            compromised,
        )));
        out.older_epoch_printed = true;
        out.member_command_printed = true;
    }
    e_and_s(out);
}

/// AT48's "E and S" line, once, after the first line that printed the `mr
/// member` command (spec §5f *AT48*; the older-epoch line included).
fn e_and_s(out: &mut Out) {
    if out.member_command_printed && !out.e_and_s_printed {
        out.push(lost_text::E_AND_S);
        out.e_and_s_printed = true;
    }
}

/// The `mr member` command AT48 and the older-epoch line print for shape
/// `k` of card `c` (spec §5f *AT48*): card `c`'s strings as given, bare;
/// `--shape <k>` on a card with two or more shapes; `--card` with every
/// other card this run was given (the positional card included when `c`
/// is not it), in the order given.
fn command(run: &Run, c: usize, k: usize, compromised: bool) -> String {
    let shape = (run.cards[c].shape_count() >= 2).then_some(k);
    let chain: Vec<Vec<String>> = run
        .strings
        .iter()
        .enumerate()
        .filter(|(j, _)| *j != c)
        .map(|(_, v)| v.clone())
        .collect();
    lost_text::h_member_command(
        &run.strings[c],
        &run.network.to_string(),
        shape,
        compromised,
        &chain,
    )
}

/// \<U\> read at member (e, s) of shape `k` of card `c` (spec §5f *Paths*:
/// \<U\> is read at (e_s, s)): its openings, and the "With \<letters\>"
/// shortfall there.
fn reading(run: &Run, c: usize, k: usize, e: u64, s: usize) -> Reading {
    let card = &run.cards[c];
    let u = run
        .analysis
        .cards
        .get(c)
        .map(|ca| ca.runner.clone())
        .unwrap_or_default();
    let draw = run.analysis.at48_draw(c);
    Reading {
        slot: s,
        epoch: e,
        openings: lost::openings_list(card, k, &u, At::Member { e, s }, run.tip),
        found: Vec::new(),
        short: lost::shortfall_at(card, k, &u, &draw, e, s, run.tip),
    }
}

/// Whether \<U\> can sweep every slot of shape `k` of card `c` now, as the
/// sweep instructions say it: its first opening at each slot is now.
pub(super) fn can_sweep_now(run: &Run, c: usize, k: usize) -> bool {
    let v = slots::readings(run, c, k, &|e, s| reading(run, c, k, e, s));
    !v.is_empty()
        && v.iter()
            .all(|r| r.openings.first().is_some_and(|o| o.form == Form::Now))
}

/// An AT48 line and whether it holds the `mr member` command.
struct Line {
    text: String,
    command: bool,
}

/// The AT48 line of `place` (a shape, or some slots of it) of shape `k` of
/// card `c` from the reading `r` of its slots (spec §5f *AT48*), `how` its
/// "`mr member …` …" words ([`lost_text::at48_command`], or
/// [`lost_text::at48_command_above`] once the shape's command has printed).
fn at48_line(run: &Run, c: usize, k: usize, place: &str, r: &Reading, how: &str) -> Line {
    let card = &run.cards[c];
    let words = |slot: usize, p: &mr_codec::paths::Path| lost::path_key_words(card, k, slot, p);
    let first = r.openings.first();
    let mut text = match first {
        None => lost_text::at48_cannot(place),
        Some(o) => {
            let path = words(o.slot, &o.path);
            match o.form {
                Form::Now => {
                    return Line {
                        text: lost_text::at48_now(place, &path, how),
                        command: true,
                    };
                }
                Form::Relative(rel) => {
                    lost_text::at48_old_deposits(place, &lost_text::h_relative(rel), &path, how)
                }
                Form::Absolute(_) | Form::Both(_, _) => format!(
                    "{}{}",
                    lost_text::at48_cannot(place),
                    lost_text::at48_opens(&path, &lost_text::opening_text(&o.form), how)
                ),
            }
        }
    };
    for o in r.openings.iter().skip(1) {
        text.push_str(&lost_text::at48_also(
            &words(o.slot, &o.path),
            &lost_text::opening_text(&o.form),
        ));
    }
    let relative = matches!(first.map(|o| o.form), Some(Form::Relative(_)));
    match &r.short {
        Some(x) => text.push_str(&lost_text::at48_with(
            &lost_text::h_letters(&x.alternatives, &card.seat_letters),
            &words(x.slot, &x.path),
            relative,
        )),
        None if first.is_none() => text.push_str(lost_text::AT48_NO_PATH),
        None => {}
    }
    Line {
        text,
        command: first.is_some(),
    }
}
