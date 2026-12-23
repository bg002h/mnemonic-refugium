//! The destroyed items, carriers and gone seats (step G): spec §5f *The
//! triage, in this order*, AT43 with the counted-as-gone lines, AT44 and
//! the destroyed item lines, AT46's destroyed form and AT50.

use std::collections::BTreeSet;

use mr_codec::card::Card;
use mr_codec::lost::{Abs, At, Form, Held, Item, Opening, Rel, SeatRef, SeedAnalysis};
use mr_codec::lost_text;
use mr_codec::seeds::and_list;

use super::{Out, Run};

/// Step G: AT43 per shape, with the counted-as-gone lines (spec §5f *The
/// triage*, item 5): on a run with a `--destroyed` item, when a seat of a
/// card given is gone, each shape of each card that uses a gone seat (the
/// cards' order, then shape order) by the opening of its card's surviving
/// seats at the members (e_s, s), the older-epoch line (step H's) after the
/// first such line that a valid member (e, s), e ≠ e_s, could change, the
/// sweep lines, the successor line when its list is not empty, then the
/// counted-as-gone lines; when no seat is gone, "no seat is left …".
pub(crate) fn at43(run: &Run, out: &mut Out) {
    if run.destroyed.is_empty() {
        return;
    }
    let a = &run.analysis;
    let input = run.input();
    if a.cards.iter().all(|ca| ca.gone.is_empty()) {
        out.push(lost_text::NO_SEAT_GONE);
        return;
    }
    let mut sweeps: Vec<String> = Vec::new();
    for (c, ca) in a.cards.iter().enumerate() {
        if ca.copy {
            continue;
        }
        let survivors = a.survivors(c);
        for (k, seats) in ca.shape_seats.iter().enumerate() {
            if seats.is_disjoint(&ca.gone) {
                continue;
            }
            let shape = shape_name(run, c, k);
            let o = a.opening(&input, c, k, &survivors, At::Es);
            let line = at43_line(&run.cards[c], k, &shape, o.as_ref());
            out.push(line.clone());
            if let Some(o) = &o {
                if o.form == Form::Now {
                    let path = mr_codec::lost::path_key_words(&run.cards[c], k, o.slot, &o.path);
                    sweeps.push(lost_text::at43_sweep(&shape, &path));
                }
            }
            if !out.older_epoch_printed && could_change(run, c, k, &survivors, &shape, &line) {
                super::sweep::older_epoch(run, out, c, k);
            }
        }
    }
    for s in sweeps {
        out.push(s);
    }
    if !a.at43_seats.is_empty() {
        out.push(lost_text::at43_successor(&seats_text(&a.at43_seats)));
    }
    let pos = &a.cards[0];
    let hot = pos.hot.map(|h| (h.seat, h.entry.parent));
    let held_none = run.held == Held::None;
    for &i in pos.gone.iter().filter(|i| Some(**i) != hot.map(|h| h.0)) {
        let Some(seed) = a.seed_of(&input, SeatRef::Seat(i)) else {
            continue;
        };
        let l = super::letter(seed.key.letter);
        let mut why = if seed.root_made && !seed.ms1_named {
            lost_text::gone_why_root(l)
        } else {
            lost_text::GONE_WHY_MS1.to_owned()
        };
        if run.root_letters.is_none() {
            why.push_str(&lost_text::gone_why_root_letters(l));
        }
        let rerun = lost_text::gone_rerun(held_none, &format!("@{i}"));
        let apart = seats_apart(&run.cards[0], i, hot.map(|h| h.0));
        if apart.is_empty() {
            out.push(lost_text::counted_as_gone(i, l, &why, &rerun));
        } else {
            out.push(lost_text::counted_as_gone_seat(
                i,
                l,
                &why,
                &rerun,
                &seats_text(&apart),
                apart.len() > 1,
            ));
        }
    }
    if let Some((h, parent)) = hot {
        if pos.gone.contains(&h) {
            let rerun = lost_text::gone_rerun(held_none, &format!("@{h}"));
            out.push(lost_text::hot_counted_as_gone(
                h,
                super::letter(parent),
                &rerun,
            ));
        }
    }
}

/// Step G: AT44 and the destroyed item lines (spec §5f *The triage*, item
/// 5): under any `--destroyed` item, AT44 with the destroyed items' words,
/// then, in the order given, the line of each `hot`, `mk1@<i>`, `card` and
/// `journal` among them.
pub(crate) fn at44(run: &Run, out: &mut Out) {
    if run.destroyed.is_empty() {
        return;
    }
    out.push(lost_text::at44(&destroyed_words(run)));
    let a = &run.analysis;
    for item in &run.destroyed {
        match item {
            Item::Hot => {
                let h = a.live_hot.or(a.cards[0].hot);
                let Some(h) = h else { continue };
                let parent = a.cards[0].hot.map_or(h.entry.parent, |p| p.entry.parent);
                if a.replaced.contains(&h.seat) {
                    out.push(lost_text::HOT_GONE_SUCCESSOR);
                } else {
                    out.push(lost_text::hot_gone_same_child(super::letter(parent)));
                }
            }
            Item::Mk1(i) => out.push(lost_text::mk1_gone(*i)),
            Item::Card => out.push(lost_text::CARD_GONE),
            Item::Journal => out.push(lost_text::JOURNAL_GONE),
            _ => {}
        }
    }
}

/// Step G: AT46's destroyed form (spec §5f *The triage*, item 9): the seats
/// of the positional card, other than its hot seat, whose seed has no plate
/// left but a carrier, or "none", then, when a seat of it is gone, its gone
/// seats.
pub(crate) fn at46(run: &Run, out: &mut Out) {
    if run.destroyed.is_empty() {
        return;
    }
    let a = &run.analysis;
    let pos = &a.cards[0];
    let hot = pos.hot.map(|h| h.seat);
    let mut signers_only: BTreeSet<u8> = BTreeSet::new();
    for s in a
        .seeds
        .iter()
        .filter(|s| s.no_plate_left && !s.no_carrier_left)
    {
        if let Some(f) = s.fills.first() {
            signers_only.extend(f.iter().copied().filter(|j| Some(*j) != hot));
        }
    }
    let list = if signers_only.is_empty() {
        "none".to_owned()
    } else {
        seats_text(&signers_only)
    };
    let gone = (!pos.gone.is_empty()).then(|| seats_text(&pos.gone));
    out.push(lost_text::at46_destroyed(
        &destroyed_words(run),
        &list,
        gone.as_deref(),
    ));
}

/// Step G: AT50 (spec §5f *The triage*, item 12): for each card seat of the
/// positional card, ascending, the first form that applies: not named, the
/// "assumed safe" line; gone or named plain, no line; else the line of each
/// seed whose lowest seat on the positional card it is ([`seed_line`]).
pub(crate) fn at50(run: &Run, out: &mut Out) {
    let a = &run.analysis;
    let Some(pos) = a.cards.first() else { return };
    let card = &run.cards[0];
    let hot = pos.hot.map(|h| h.seat);
    for i in 0..pos.seat_count {
        if !a.named.contains(&i) {
            if Some(i) == hot {
                out.push(lost_text::at50_hot_safe(i));
            } else if let Some(l) = card.seat_letters.get(usize::from(i)) {
                out.push(lost_text::at50_safe(i, super::letter(*l)));
            }
            continue;
        }
        if pos.gone.contains(&i) || pos.thief.contains(&i) {
            continue;
        }
        // Each seed at its lowest seat on the positional card other than the
        // hot seat; at the hot seat only for a parent that fills no other
        // seat (decision G-D7; J3 plan review r1 OG I-1).
        for seed in a.seeds.iter().filter(|s| {
            let f = s.fills.first();
            f.and_then(|f| f.iter().copied().find(|j| Some(*j) != hot))
                .or_else(|| f.and_then(|f| f.first().copied()))
                == Some(i)
        }) {
            if let Some(line) = seed_line(run, seed) {
                out.push(line);
            }
        }
    }
}

/// AT50's line for `seed` at its lowest seat (spec §5f item 12, its third
/// to fifth forms, the seed's letter as \<L\>, plan decision G-D7; none
/// for a seed with no carrier left, whose seat is then the hot seat its
/// device keeps: candidate question G-Q1, option A).
fn seed_line(run: &Run, seed: &SeedAnalysis) -> Option<String> {
    let l = super::letter(seed.key.letter);
    if seed.no_carrier_left {
        return None;
    }
    if seed.no_plate_left {
        return Some(if seed.held {
            lost_text::at50_only_your_signer(l)
        } else if seed.root_made && !seed.ms1_named {
            lost_text::at50_holder_root(l)
        } else {
            lost_text::at50_holder(l)
        });
    }
    if !seed.signer_destroyed {
        return None;
    }
    let source = if seed.root_made {
        let input = run.input();
        let own_destroyed = run.destroyed.iter().any(|it| match it {
            Item::Ms1(r) => run
                .analysis
                .seed_of(&input, *r)
                .is_some_and(|s| s.key == seed.key),
            _ => false,
        });
        if own_destroyed {
            lost_text::AT50_SOURCE_ROOT.to_owned()
        } else {
            format!(
                "{}{}",
                lost_text::AT50_SOURCE_ROOT,
                lost_text::AT50_SOURCE_OWN_MS1
            )
        }
    } else {
        lost_text::at50_source_ms1(l)
    };
    Some(lost_text::at50_signer_gone(l, &source))
}

/// \<shape\> (spec §5f *The triage*): "shape \<k\>" on a run given one
/// card, "shape \<k\> of card \<d\>" on a run given several.
fn shape_name(run: &Run, c: usize, k: usize) -> String {
    if run.cards.len() > 1 {
        lost_text::gone_shape(k, Some(&run.cards[c].digest().to_hex()))
    } else {
        lost_text::gone_shape(k, None)
    }
}

/// The other card seats of the positional card `pos` with seat @`i`'s
/// letter that `--held @<i>` does not hold (spec §5f *Seats and seeds of an
/// ITEM* and item 5, the counted-as-gone line's seat form): the two seats'
/// records declare different fingerprints, or either declares `00000000`.
/// The hot seat `hot` is never one.
fn seats_apart(pos: &Card, i: u8, hot: Option<u8>) -> BTreeSet<u8> {
    let fps = &pos.card_seats().fingerprints;
    let fp = |j: u8| fps.get(usize::from(j)).copied().flatten();
    let zero = Some(bitcoin::bip32::Fingerprint::default());
    let Some(&l) = pos.seat_letters.get(usize::from(i)) else {
        return BTreeSet::new();
    };
    let a = fp(i);
    (0..pos.seat_letters.len())
        .filter_map(|j| u8::try_from(j).ok())
        .filter(|&j| j != i && Some(j) != hot && pos.seat_letters[usize::from(j)] == l)
        .filter(|&j| {
            let b = fp(j);
            a == zero || b == zero || matches!((a, b), (Some(x), Some(y)) if x != y)
        })
        .collect()
}

/// Seats as "@0, @1 and @2", ascending.
fn seats_text(seats: &BTreeSet<u8>) -> String {
    let v: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    and_list(&v)
}

/// The `--destroyed` items' words, in the order given, joined as a list
/// (AT44's and AT46's \<what\>).
fn destroyed_words(run: &Run) -> String {
    let pos = &run.cards[0];
    let v: Vec<String> = run
        .destroyed
        .iter()
        .map(|it| {
            let l = it
                .seat_ref()
                .and_then(|r| mr_codec::lost::seed_key(pos, r))
                .map_or('?', |k| super::letter(k.letter));
            lost_text::gone_item_words(it, l)
        })
        .collect();
    and_list(&v)
}

/// AT43's line of shape `k` of `card` from the surviving seats' opening `o`
/// (spec §5f item 5): \<letters\> the opening's signers' letters, joined as
/// a list; \<path\> [`mr_codec::lost::path_key_words`].
fn at43_line(card: &Card, k: usize, shape: &str, o: Option<&Opening>) -> String {
    let Some(o) = o else {
        return lost_text::at43_never(shape);
    };
    let letters: Vec<String> = o
        .signers
        .iter()
        .map(|j| {
            card.seat_letters
                .get(usize::from(*j))
                .map_or_else(|| format!("@{j}"), |l| super::letter(*l).to_string())
        })
        .collect();
    let letters = and_list(&letters);
    let path = mr_codec::lost::path_key_words(card, k, o.slot, &o.path);
    let until = |a: Abs| match a {
        Abs::Height(h) => lost_text::at43_until_height(h),
        Abs::Time(t) => lost_text::at43_until_time(t),
    };
    let after = |r: Rel| match r {
        Rel::Blocks(n) => lost_text::at43_after_blocks(n),
        Rel::Time { days, .. } => lost_text::at43_after_days(days),
    };
    match o.form {
        Form::Now => lost_text::at43_now(shape, &letters, &path),
        Form::Absolute(a) => lost_text::at43_frozen(shape, &until(a), &letters, &path),
        Form::Relative(r) => lost_text::at43_relative(shape, &letters, &after(r), &path),
        Form::Both(a, r) => lost_text::at43_both(shape, &until(a), &letters, &after(r), &path),
    }
}

/// *Paths*' order of two openings: the least wait, then no relative lock
/// first, then the lower slot, then the path's order.
fn order(o: &Opening) -> (i64, bool, usize, usize) {
    (o.wait, o.has_relative(), o.slot, o.path_index)
}

/// The least of `v` by [`order`].
fn least(v: impl IntoIterator<Item = Option<Opening>>) -> Option<Opening> {
    v.into_iter().flatten().min_by_key(order)
}

/// Whether two openings read the same at every member between them: both
/// none, or the same path (slot and place) with the same form.
fn same(a: &Option<Opening>, b: &Option<Opening>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.slot == y.slot && x.path_index == y.path_index && x.form == y.form,
        _ => false,
    }
}

/// Whether a valid member (e, s), e ≠ e_s, could change AT43's line `line`
/// of shape `k` of card `c` (spec §5f *Paths*: that line, computed with (e,
/// s) in place of (e_s, s), would read otherwise; J3-OPEN-R1 Q4, option A).
/// Plan decision G-D4: each lock value is non-decreasing in e (spec §5), so
/// a path's wait is too, and when the opening read with (0, s) (or (E_s,
/// s)) in place of (e_s, s) is the same path with the same form as at (e_s,
/// s), every member between reads the same; otherwise the line is computed
/// at that end and, when it reads the same, at every member of the range.
fn could_change(
    run: &Run,
    c: usize,
    k: usize,
    survivors: &BTreeSet<u8>,
    shape: &str,
    line: &str,
) -> bool {
    let a = &run.analysis;
    let input = run.input();
    let Ok(sh) = run.cards[c].shape(k) else {
        return false;
    };
    let slots = sh.evaluator().slot_count();
    let eps: Vec<_> = (0..slots).map(|s| a.slot_epochs(&input, c, k, s)).collect();
    let at = |e: u64, s: usize| a.opening(&input, c, k, survivors, At::Member { e, s });
    let per: Vec<Option<Opening>> = (0..slots)
        .map(|s| eps[s].and_then(|x| at(x.e_s, s)))
        .collect();
    let base = least(per.iter().cloned());
    let with = |s: usize, o: Option<Opening>| -> Option<Opening> {
        least(
            per.iter()
                .enumerate()
                .filter(|(t, _)| *t != s)
                .map(|(_, x)| x.clone())
                .chain(std::iter::once(o)),
        )
    };
    let reads = |o: &Option<Opening>| at43_line(&run.cards[c], k, shape, o.as_ref());
    for (s, x) in eps.iter().enumerate() {
        let Some(x) = x else { continue };
        let mut ranges: Vec<(u64, u64, u64)> = Vec::new();
        if x.e_s > 0 {
            ranges.push((0, x.e_s - 1, 0));
        }
        if x.e_s < x.last {
            ranges.push((x.e_s + 1, x.last, x.last));
        }
        for (lo, hi, end) in ranges {
            let o = with(s, at(end, s));
            if same(&o, &base) {
                continue;
            }
            if reads(&o) != line {
                return true;
            }
            if (lo..=hi).any(|e| reads(&with(s, at(e, s))) != line) {
                return true;
            }
        }
    }
    false
}
