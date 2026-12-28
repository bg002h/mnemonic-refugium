//! The destroyed items, carriers and gone seats (step G): spec §5f *The
//! triage, in this order*, AT43 with the counted-as-gone lines, AT44 and
//! the destroyed item lines, AT46's destroyed form and AT50.

use std::collections::BTreeSet;

use mr_codec::card::Card;
use mr_codec::lost::{self, Abs, At, Form, Held, Item, Opening, Rel, SeatRef, SeedAnalysis};
use mr_codec::lost_text;
use mr_codec::seeds::and_list;

use super::slots::{self, Reading};
use super::{Out, Run};

/// Step G: AT43 per shape, with the counted-as-gone lines (spec §5f *The
/// triage*, item 5): on a run with a `--destroyed` item or a missing seat,
/// each shape of each card that uses a gone or missing seat (the cards'
/// order, then shape order), slot group by slot group, by the openings of
/// its card's surviving seats at the members (e_s, s), the older-epoch line
/// (step H's) after the first such shape that a valid member (e, s), e ≠
/// e_s, could change, the sweep lines, the successor line when its list is
/// not empty, then the counted-as-gone and counted-as-missing lines; when no
/// seat is gone or missing, "no seat is left …".
pub(crate) fn at43(run: &Run, out: &mut Out) {
    let a = &run.analysis;
    let none_missing = a.cards.iter().all(|ca| ca.missing.is_empty());
    if run.destroyed.is_empty() && none_missing {
        return;
    }
    if none_missing && a.cards.iter().all(|ca| ca.gone.is_empty()) {
        out.push(lost_text::NO_SEAT_GONE);
        return;
    }
    let mut sweeps: Vec<String> = Vec::new();
    for (c, ca) in a.cards.iter().enumerate() {
        if ca.copy {
            continue;
        }
        let survivors = a.survivors(c);
        let card = &run.cards[c];
        for (k, seats) in ca.shape_seats.iter().enumerate() {
            if seats.is_disjoint(&ca.gone) && seats.is_disjoint(&ca.missing) {
                continue;
            }
            let finds = finds(run, c, seats);
            let tries = tries(finds.len());
            let of = |set: &BTreeSet<u8>, e: u64, s: usize| {
                lost::openings_list(card, k, set, At::Member { e, s }, run.tip)
            };
            let forms = |v: &[Opening]| v.iter().map(|o| o.form).collect::<Vec<Form>>();
            let read = |e: u64, s: usize| {
                let openings = of(&survivors, e, s);
                let now = forms(&openings);
                Reading {
                    slot: s,
                    epoch: e,
                    found: tries
                        .iter()
                        .map(|t| {
                            let more = t.iter().flat_map(|&i| finds[i].seats.iter());
                            forms(&of(&survivors.iter().chain(more).copied().collect(), e, s))
                                != now
                        })
                        .collect(),
                    openings,
                    short: None,
                }
            };
            let lines = |place: &str, r: &Reading| {
                let left = at43_lines(card, k, place, &r.openings);
                unless_found(&finds, &tries, place, r, left)
            };
            let text = |r: &Reading| lines("", r).join("\n");
            let shape = shape_name(run, c, k);
            let readings = slots::readings(run, c, k, &read);
            let change = slots::could_change(run, c, k, &readings, &read, &text);
            let groups = slots::groups(readings, &text);
            if groups.is_empty() {
                out.push(lost_text::at43_never(&shape));
            }
            for g in &groups {
                let place = if groups.len() == 1 {
                    shape.clone()
                } else {
                    lost_text::shape_slots(&shape, &g.slots)
                };
                for l in lines(&place, &g.reading) {
                    out.push(l);
                }
                if let Some(o) = g.reading.openings.first().filter(|o| o.form == Form::Now) {
                    let path = lost::path_key_words(card, k, o.slot, &o.path);
                    sweeps.push(lost_text::at43_sweep(&place, &path));
                }
            }
            if !out.older_epoch_printed && change {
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
    counted_as_gone(run, out);
    counted_as_missing(run, out);
}

/// A missing seed that a copy may still turn up of (errata E161).
struct Find {
    /// How AT43 names it.
    words: String,
    /// The seats of the shape its copy fills.
    seats: BTreeSet<u8>,
}

/// The missing seeds whose copies fill missing seats among `seats`, a
/// shape's of card `c` (errata E161), in the order of the lowest seat each
/// fills: a cold seat's seed; the hot seat's child; and the child's parent,
/// when that is missing itself, before the child.
fn finds(run: &Run, c: usize, seats: &BTreeSet<u8>) -> Vec<Find> {
    let a = &run.analysis;
    let ca = &a.cards[c];
    let mut out: Vec<Find> = Vec::new();
    let mut add = |words: String, i: u8| match out.iter_mut().find(|x| x.words == words) {
        Some(x) => {
            x.seats.insert(i);
        }
        None => out.push(Find {
            words,
            seats: BTreeSet::from([i]),
        }),
    };
    for &i in seats.intersection(&ca.missing) {
        let l = super::letter(run.cards[c].seat_letters[usize::from(i)]);
        match ca.hot.filter(|h| h.seat == i) {
            Some(h) => {
                let parent = h.entry.parent;
                if a.seeds.iter().any(|s| s.missing && s.key.letter == parent) {
                    add(super::letter(parent).to_string(), i);
                }
                add(lost_text::hot_child_words(l, super::letter(parent)), i);
            }
            None => add(l.to_string(), i),
        }
    }
    out
}

/// The most missing seeds of a shape of which AT43 tries every set.
const MOST_FINDS: usize = 4;
/// The most sets of two or more seeds AT43 lists.
const MOST_SETS: usize = 3;

/// The sets of `n` missing seeds AT43 tries (errata E161), the smaller
/// first, then in order: every one, or, past [`MOST_FINDS`], all `n`
/// together alone.
fn tries(n: usize) -> Vec<Vec<usize>> {
    if n > MOST_FINDS {
        return vec![(0..n).collect()];
    }
    let mut v: Vec<Vec<usize>> = (1..1usize << n)
        .map(|bits| (0..n).filter(|i| (bits >> i) & 1 == 1).collect())
        .collect();
    v.sort_by_key(|x| (x.len(), x.clone()));
    v
}

/// `left`, AT43's lines of `place` read as `r`: when some missing copies
/// would open the place otherwise (errata E161), the first line after
/// "unless \<copies\>, ", or, when nothing left opens the place, the line
/// that says so.
fn unless_found(
    finds: &[Find],
    tries: &[Vec<usize>],
    place: &str,
    r: &Reading,
    mut left: Vec<String>,
) -> Vec<String> {
    // The smallest sets that change the lines: none holds another.
    let mut sets: Vec<&Vec<usize>> = Vec::new();
    for (t, &other) in tries.iter().zip(&r.found) {
        if other && !sets.iter().any(|x| x.iter().all(|i| t.contains(i))) {
            sets.push(t);
        }
    }
    if sets.is_empty() {
        return left;
    }
    let words: Vec<Vec<String>> = sets
        .iter()
        .map(|x| x.iter().map(|&i| finds[i].words.clone()).collect())
        .collect();
    let several = words.iter().filter(|x| x.len() > 1).count();
    let found = if finds.len() > MOST_FINDS || several > MOST_SETS {
        let all: Vec<String> = finds.iter().map(|x| x.words.clone()).collect();
        lost_text::enough_copies(&all)
    } else {
        lost_text::found_copies(&words)
    };
    if r.openings.is_empty() {
        let one = matches!(words.as_slice(), [x] if x.len() == 1);
        return vec![lost_text::at43_never_unless(place, &found, one)];
    }
    if let Some(first) = left.first_mut() {
        *first = lost_text::at43_unless(&found, first);
    }
    left
}

/// Step G: the counted-as-gone lines (spec §5f *The triage*, item 5): each
/// gone seat of the positional card, ascending, then its gone hot seat.
fn counted_as_gone(run: &Run, out: &mut Out) {
    let a = &run.analysis;
    let input = run.input();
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

/// Step G: the counted-as-missing lines (errata E161): each missing seat of
/// the positional card, ascending, its hot seat last.
fn counted_as_missing(run: &Run, out: &mut Out) {
    let a = &run.analysis;
    let pos = &a.cards[0];
    let hot = pos.hot.map(|h| h.seat);
    let held_none = run.held == Held::None;
    for &i in pos.missing.iter().filter(|i| Some(**i) != hot) {
        let l = super::letter(run.cards[0].seat_letters[usize::from(i)]);
        let root = a
            .seed_of(&run.input(), SeatRef::Seat(i))
            .is_some_and(|s| s.root_made && !s.ms1_named);
        let mut why = if root {
            lost_text::missing_why_root(l)
        } else {
            lost_text::MISSING_WHY.to_owned()
        };
        if run.root_letters.is_none() {
            why.push_str(&lost_text::gone_why_root_letters(l));
        }
        let rerun = lost_text::gone_rerun(held_none, &format!("@{i}"));
        let apart = seats_apart(&run.cards[0], i, hot);
        out.push(if apart.is_empty() {
            lost_text::counted_as_missing(i, l, &why, &rerun)
        } else {
            lost_text::counted_as_missing_seat(
                i,
                l,
                &why,
                &rerun,
                &seats_text(&apart),
                apart.len() > 1,
            )
        });
    }
    if let Some(h) = pos.hot.filter(|h| pos.missing.contains(&h.seat)) {
        let rerun = lost_text::gone_rerun(held_none, &format!("@{}", h.seat));
        out.push(lost_text::hot_counted_as_missing(
            h.seat,
            super::letter(h.entry.parent),
            &rerun,
        ));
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
                let Some(h) = h else {
                    if let Some(l) = hot_gone_no_seat(run) {
                        out.push(l);
                    }
                    continue;
                };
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

/// The `--destroyed hot` line on a card with a hot child but no hot seat
/// (errata E160): its parent's same child, unless the parent's seed is
/// compromised or has no carrier left.
fn hot_gone_no_seat(run: &Run) -> Option<String> {
    let parent = run.analysis.child?.parent;
    let l = super::letter(parent);
    let lost = run
        .analysis
        .seeds
        .iter()
        .any(|s| s.key.letter == parent && (s.compromised || s.no_carrier_left));
    Some(if lost {
        lost_text::hot_gone_new_seed(l)
    } else {
        lost_text::hot_gone_same_child(l)
    })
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
        .filter(|s| s.no_plate_left && !s.no_carrier_left && !s.missing)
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
    let missing = (!pos.missing.is_empty()).then(|| seats_text(&pos.missing));
    out.push(lost_text::at46_destroyed(
        &destroyed_words(run),
        &list,
        gone.as_deref(),
        missing.as_deref(),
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
                .and_then(|r| lost::seed_key(pos, r))
                .map_or('?', |k| super::letter(k.letter));
            lost_text::gone_item_words(it, l)
        })
        .collect();
    and_list(&v)
}

/// AT43's lines of the place `place` (a shape, or some slots of it) of shape
/// `k` of `card` from the surviving seats' openings `openings` (spec §5f
/// item 5): the first opening's line, then one line for each other opening
/// (errata E158); "never spendable again" when there is none.
fn at43_lines(card: &Card, k: usize, place: &str, openings: &[Opening]) -> Vec<String> {
    let Some((first, later)) = openings.split_first() else {
        return vec![lost_text::at43_never(place)];
    };
    let mut v = vec![at43_line(card, k, place, first)];
    v.extend(later.iter().map(|o| {
        lost_text::at43_also(
            place,
            &lost_text::opening_text(&o.form),
            &signer_letters(card, o),
            &lost::path_key_words(card, k, o.slot, &o.path),
        )
    }));
    v
}

/// \<letters\> of an opening: its signers' letters, ascending by seat,
/// joined as a list.
fn signer_letters(card: &Card, o: &Opening) -> String {
    let letters: Vec<String> = o
        .signers
        .iter()
        .map(|j| {
            card.seat_letters
                .get(usize::from(*j))
                .map_or_else(|| format!("@{j}"), |l| super::letter(*l).to_string())
        })
        .collect();
    and_list(&letters)
}

/// AT43's line of `place` from the opening `o` (spec §5f item 5):
/// \<letters\> [`signer_letters`]; \<path\>
/// [`mr_codec::lost::path_key_words`].
fn at43_line(card: &Card, k: usize, shape: &str, o: &Opening) -> String {
    let letters = signer_letters(card, o);
    let path = lost::path_key_words(card, k, o.slot, &o.path);
    let until = |a: Abs| match a {
        Abs::Height(h) => lost_text::at43_until_height(h),
        Abs::Time(t) => lost_text::at43_until_time(t),
    };
    let after = |r: Rel| match r {
        Rel::Blocks(n) => lost_text::at43_after_blocks(n),
        Rel::Time { .. } => lost_text::rel_text(&r),
    };
    match o.form {
        Form::Now => lost_text::at43_now(shape, &letters, &path),
        Form::Absolute(a) => lost_text::at43_frozen(shape, &until(a), &letters, &path),
        Form::Relative(r) => lost_text::at43_relative(shape, &letters, &after(r), &path),
        Form::Both(a, r) => lost_text::at43_both(shape, &until(a), &letters, &after(r), &path),
    }
}
