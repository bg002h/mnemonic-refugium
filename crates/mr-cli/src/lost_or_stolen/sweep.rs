//! A compromised shape the runner cannot sweep in full now (step H): spec
//! §5f *AT48*, the older-epoch line and AT48's "E and S" line.

use mr_codec::lost::{self, At, Form, Opening, Shortfall};
use mr_codec::lost_text;

use super::{Out, Run};

/// Step H: AT48 (spec §5f *AT48, a compromised shape the runner cannot
/// sweep in full now*; J3-OPEN Q2, option C′): for each compromised shape,
/// in the sweep order, on which \<U\> (the runner's seats on its card) has
/// no opening that is now, one line; after it, the older-epoch line when a
/// valid member (e, s), e ≠ e_s, could change it and the line has not
/// printed yet, then the "E and S" line once a `mr member` command has
/// printed.
pub(crate) fn at48(run: &Run, out: &mut Out) {
    for &(c, k) in &run.analysis.sweep_order {
        let base = es_pieces(run, c, k);
        let Some(line) = at48_line(run, c, k, &base) else {
            continue;
        };
        out.push(line.text.clone());
        if line.command {
            out.member_command_printed = true;
        }
        if !out.older_epoch_printed && could_change(run, c, k, &base, &line.text) {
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

/// One slot's part of an AT48 line: the slot, its member's epoch, \<U\>'s
/// opening on the shape at that member, and the "With \<letters\>"
/// shortfall there.
#[derive(Clone)]
struct Piece {
    slot: usize,
    epoch: u64,
    opening: Option<Opening>,
    short: Option<Shortfall>,
}

/// Slot `s`'s [`Piece`] at member (e, s).
fn piece(run: &Run, c: usize, k: usize, e: u64, s: usize) -> Piece {
    let card = &run.cards[c];
    let u = run
        .analysis
        .cards
        .get(c)
        .map(|ca| ca.runner.clone())
        .unwrap_or_default();
    let draw = run.analysis.at48_draw(c);
    Piece {
        slot: s,
        epoch: e,
        opening: lost::openings(card, k, &u, At::Member { e, s }, run.tip),
        short: lost::shortfall_at(card, k, &u, &draw, e, s, run.tip),
    }
}

/// The pieces at the members (e_s, s), s each slot of shape `k` of card
/// `c` with a valid member (spec §5f *Paths*: \<U\> is read there).
fn es_pieces(run: &Run, c: usize, k: usize) -> Vec<Piece> {
    let card = &run.cards[c];
    let Ok(shape) = card.shape(k) else {
        return Vec::new();
    };
    (0..shape.evaluator().slot_count())
        .filter_map(|s| lost::slot_epochs(card, k, s, run.tip).map(|x| piece(run, c, k, x.e_s, s)))
        .collect()
}

fn first_opening(pieces: &[Piece]) -> Option<&Opening> {
    pieces
        .iter()
        .filter_map(|p| p.opening.as_ref())
        .min_by_key(|o| (o.wait, o.has_relative(), o.slot, o.path_index))
}

/// Use the same opening as the detailed sweep instructions.
pub(super) fn can_sweep_now(run: &Run, c: usize, k: usize) -> bool {
    first_opening(&es_pieces(run, c, k)).is_some_and(|o| o.form == Form::Now)
}

/// An AT48 line and whether it printed the `mr member` command.
struct Line {
    text: String,
    command: bool,
}

/// The AT48 line of shape `k` of card `c` from its slots' pieces, `None`
/// when \<U\>'s opening on the shape is now (spec §5f *AT48*). \<U\>'s
/// opening is the least of the pieces' (*Paths*' ties: the least wait, no
/// relative lock first, the lower slot, the path's order); the shortfall
/// the one needing the fewest seats (ties: the lower slot).
fn at48_line(run: &Run, c: usize, k: usize, pieces: &[Piece]) -> Option<Line> {
    let card = &run.cards[c];
    let opening = first_opening(pieces);
    if opening.is_some_and(|o| o.form == Form::Now) {
        return None;
    }
    let short = pieces
        .iter()
        .filter_map(|p| p.short.as_ref())
        .min_by_key(|x| (x.alternatives.first().map_or(0, |a| a.len()), x.slot));
    let letters = &card.seat_letters;
    let words = |slot: usize, p: &mr_codec::paths::Path| lost::path_key_words(card, k, slot, p);
    let digest = (run.cards.len() > 1).then(|| card.digest().to_hex());
    let name = lost_text::h_shape(k, digest.as_deref());
    let mut command_printed = false;
    let first = matches!(opening.map(|o| o.form), Some(Form::Relative(_)));
    let mut text = match opening {
        Some(o) if first => {
            let Form::Relative(r) = o.form else {
                return None;
            };
            command_printed = true;
            lost_text::at48_old_deposits(
                &name,
                &lost_text::h_relative(r),
                &words(o.slot, &o.path),
                &command(run, c, k, true),
            )
        }
        _ => lost_text::at48_cannot(&name),
    };
    if let Some(o) = opening.filter(|_| !first) {
        let when = match o.form {
            Form::Absolute(a) => lost_text::h_opening(a, None),
            Form::Both(a, r) => lost_text::h_opening(a, Some(r)),
            Form::Now | Form::Relative(_) => return None,
        };
        command_printed = true;
        text.push_str(&lost_text::at48_opens(
            &words(o.slot, &o.path),
            &when,
            &command(run, c, k, true),
        ));
    }
    match short {
        Some(x) => text.push_str(&lost_text::at48_with(
            &lost_text::h_letters(&x.alternatives, letters),
            &words(x.slot, &x.path),
            first,
        )),
        None if opening.is_none() => text.push_str(lost_text::AT48_NO_PATH),
        None => {}
    }
    Some(Line {
        text,
        command: command_printed,
    })
}

/// Whether a valid member (e, s), e ≠ e_s, could change the AT48 line
/// `line` of shape `k` of card `c` (spec §5f *Paths*; J3-OPEN-R1 Q4,
/// option A): the line computed with (e, s) in place of (e_s, s) reads
/// otherwise or does not print. Each slot's epochs are tried from e_s − 1
/// down to 0, then from e_s + 1 up to E_s; the first that changes the
/// line answers.
fn could_change(run: &Run, c: usize, k: usize, base: &[Piece], line: &str) -> bool {
    let card = &run.cards[c];
    for (i, p) in base.iter().enumerate() {
        let Some(se) = lost::slot_epochs(card, k, p.slot, run.tip) else {
            continue;
        };
        for e in (0..p.epoch).rev().chain(p.epoch + 1..=se.last) {
            let mut v = base.to_vec();
            v[i] = piece(run, c, k, e, p.slot);
            if at48_line(run, c, k, &v).map(|x| x.text).as_deref() != Some(line) {
                return true;
            }
        }
    }
    false
}
