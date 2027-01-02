//! The verdict and the plain-item lines (step O): spec §5f *The triage, in
//! this order*, the verdict (AT38, AT39), AT40, the sweep order, AT41,
//! AT42, AT45, AT46, AT49 and AT51.

use std::collections::BTreeSet;

use super::{Out, Run};
use mr_codec::lost::{Form, Item, ListedWallet, Opening, SeatRef};
use mr_codec::lost_text;
use mr_codec::seeds::and_list;

/// A letter as a capital.
fn cap(l: u8) -> char {
    mr_codec::header::letter_char(l)
}

/// The letter of seat `i` of card `c` (the hot seat's: its child letter,
/// as `Card::seat_letters` gives it).
fn seat_letter(run: &Run, c: usize, i: u8) -> char {
    cap(run.cards[c].seat_letters[usize::from(i)])
}

/// The letter a seat ITEM's \<L\> names: the positional card's seat's, or
/// the letter itself.
fn ref_letter(run: &Run, r: SeatRef) -> char {
    match r {
        SeatRef::Seat(i) => seat_letter(run, 0, i),
        SeatRef::Letter(l) => cap(l),
    }
}

/// An item's words (spec §5f *The triage*, \<what\>).
fn words(run: &Run, it: &Item) -> String {
    let letter = it.seat_ref().map_or('A', |r| ref_letter(run, r));
    lost_text::item_words(it, letter)
}

/// The plain items' words, in the order given.
fn plain_words(run: &Run) -> Vec<String> {
    run.plain.iter().map(|it| words(run, it)).collect()
}

/// \<shape\> for shape `k` of card `c`: "shape \<k\>" on a run given one card,
/// "shape \<k\> of card \<d\>" on a run given several (plan decision O-D1:
/// several card values, a copy included).
fn shape(run: &Run, c: usize, k: usize) -> String {
    let d = (run.cards.len() > 1).then(|| run.cards[c].digest().to_hex());
    lost_text::shape_name(k, d.as_deref())
}

/// \<Shape\>: [`shape`] with a capital S.
fn shape_cap(run: &Run, c: usize, k: usize) -> String {
    let d = (run.cards.len() > 1).then(|| run.cards[c].digest().to_hex());
    lost_text::shape_name_cap(k, d.as_deref())
}

/// \<letters\> of an opening on card `c`: its signers' letters, ascending
/// by seat.
fn letters(run: &Run, c: usize, o: &Opening) -> Vec<char> {
    o.signers.iter().map(|&j| seat_letter(run, c, j)).collect()
}

/// The display id of shape `k` of card `c`, as `decode` prints it.
fn display_id(run: &Run, c: usize, k: usize) -> String {
    run.cards[c]
        .shape(k)
        .map(|s| s.display_hex())
        .unwrap_or_default()
}

/// \<ids\> of the shapes `(c, k)`, in the order given, each once (plan
/// decision O-D2).
fn ids_of(run: &Run, shapes: impl IntoIterator<Item = (usize, usize)>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for (c, k) in shapes {
        let id = display_id(run, c, k);
        if !v.contains(&id) {
            v.push(id);
        }
    }
    v
}

/// AT41's and AT46's \<ids\>: every compromised shape's display id, each
/// once, in the cards' order then shape order.
fn compromised_ids(run: &Run) -> Vec<String> {
    let a = &run.analysis;
    ids_of(
        run,
        a.cards
            .iter()
            .enumerate()
            .flat_map(|(c, ca)| ca.compromised.iter().map(move |&k| (c, k))),
    )
}

/// AT41's, AT45's and AT46's \<list\>: the live chain's compromised seats,
/// ascending, each as `@<i>`.
fn seat_list(seats: &BTreeSet<u8>) -> String {
    let v: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    and_list(&v)
}

/// Step O: the verdict, leading (spec §5f *The triage*, item 4: AT38,
/// AT39), when a plain item is given.
pub(crate) fn verdict(run: &Run, out: &mut Out) {
    if run.plain.is_empty() {
        return;
    }
    let a = &run.analysis;
    let what = lost_text::or_join(&plain_words(run));
    // The compromised shapes `T_c` has an opening on, in the sweep order
    // (those with none are last in it).
    let open: Vec<(usize, usize, &Opening)> = a
        .sweep_order
        .iter()
        .filter_map(|&(c, k)| a.cards[c].thief_openings[k].as_ref().map(|o| (c, k, o)))
        .collect();
    let spend = |c: usize, k: usize, o: &Opening| match &o.form {
        Form::Relative(r) => lost_text::spend_old(&shape(run, c, k), r),
        _ => shape(run, c, k),
    };
    let listed = !a.listed.is_empty();
    if listed {
        listed_verdict(run, &what, out);
    }
    let mut zero = open.iter().filter(|(_, _, o)| o.wait_zero());
    if let Some(&(c, k, o)) = zero.next() {
        let t = lost_text::threshold(&letters(run, c, o));
        out.push(lost_text::at38(
            &what,
            &spend(c, k, o),
            &t,
            &shape(run, c, k),
            listed,
        ));
        if !listed {
            out.push(lost_text::at38_journal());
        }
        also_opens(run, c, k, out);
        for &(c, k, o) in zero {
            let t = lost_text::threshold(&letters(run, c, o));
            out.push(lost_text::at38_also(&what, &spend(c, k, o), &t));
            also_opens(run, c, k, out);
        }
        for &(c, k, o) in open.iter().filter(|(_, _, o)| !o.wait_zero()) {
            out.push(lost_text::at38_opens(
                &shape_cap(run, c, k),
                &lost_text::opening_text(&o.form),
            ));
            also_opens(run, c, k, out);
        }
    } else if let Some(&(c, k, o)) = open.first() {
        let t = lost_text::threshold(&letters(run, c, o));
        let name = shape(run, c, k);
        let opening = lost_text::opening_text(&o.form);
        if super::sweep::can_sweep_now(run, c, k) {
            out.push(lost_text::at38_later(&what, &name, &opening, &t));
        } else {
            out.push(format!(
                "EMERGENCY. Whoever holds {what} can spend {name} {opening} without anyone else: {t}. You cannot sweep all of {name} now with the seeds you hold: follow the sweep instructions for {name} below and move it as soon as they allow, before it opens to them if possible."
            ));
        }
        if !listed {
            out.push(lost_text::at38_journal());
        }
        also_opens(run, c, k, out);
        for &(c, k, o) in &open[1..] {
            out.push(lost_text::at38_opens(
                &shape_cap(run, c, k),
                &lost_text::opening_text(&o.form),
            ));
            also_opens(run, c, k, out);
        }
    } else if listed {
        out.push(lost_text::at39_listed(&what));
    } else {
        out.push(lost_text::at39(&what));
    }
}

/// The thief's other openings on shape `k` of card `c` (errata E158), one
/// line each, after the line of its first.
fn also_opens(run: &Run, c: usize, k: usize, out: &mut Out) {
    for o in &run.analysis.cards[c].thief_later[k] {
        out.push(lost_text::at38_also_opens(
            &shape_cap(run, c, k),
            &lost_text::opening_text(&o.form),
        ));
    }
}

/// AT91, the journal line, and AT92 for the hot child among them (spec §5f
/// *Listed wallets*, errata E160): the wallets the cards list that whoever
/// holds \<what\> spends with no other key, before every shape's line.
fn listed_verdict(run: &Run, what: &str, out: &mut Out) {
    let v: Vec<String> = listed_words(run);
    out.push(lost_text::at91(what, &and_list(&v), v.len() > 1));
    out.push(lost_text::at38_journal());
    for &(c, w) in &run.analysis.listed {
        let ListedWallet::Child(h) = w else { continue };
        let card = &run.cards[c];
        out.push(lost_text::at92(
            &lost_text::listed_wallet(&w),
            &mr_codec::handout::cheap_hot_wallet_scan_command(&h, run.network, run.tip, card),
            &mr_codec::handout::cheap_hot_wallet_glosses(&card.set_id().to_string(), &h),
            &h,
        ));
    }
}

/// The listed wallets' words, in [`mr_codec::lost::Analysis::listed`]'s
/// order.
fn listed_words(run: &Run) -> Vec<String> {
    run.analysis
        .listed
        .iter()
        .map(|(_, w)| lost_text::listed_wallet(w))
        .collect()
}

/// Step O: AT40 (spec §5f *The triage*, item 6): the live chain's hot seat
/// is a compromised seat because its parent seed is compromised (\<P\> the
/// live chain's hot entry's parent), or `hot` is named plain (\<P\> the
/// positional card's hot entry's parent); one line (plan decision O-D3).
pub(crate) fn at40(run: &Run, out: &mut Out) {
    let a = &run.analysis;
    let live = a.live_base.and_then(|b| {
        let ca = &a.cards[b];
        ca.hot
            .filter(|h| ca.hot_parent_compromised && a.live_compromised.contains(&h.seat))
            .map(|h| h.entry.parent)
    });
    let plain_hot = run
        .plain
        .contains(&Item::Hot)
        .then(|| a.child.map(|h| h.parent))
        .flatten();
    if let Some(p) = live.or(plain_hot) {
        out.push(lost_text::at40(cap(p)));
    }
}

/// Step O: the sweep order (spec §5f *The triage*, item 7), when a
/// compromised shape or a listed wallet of a compromised seed exists: the
/// listed wallets first; then AT93, where a sweep may go.
pub(crate) fn sweep_order(run: &Run, out: &mut Out) {
    let a = &run.analysis;
    let mut v = listed_words(run);
    v.extend(a.sweep_order.iter().map(|&(c, k)| shape(run, c, k)));
    if v.is_empty() {
        return;
    }
    out.push(lost_text::sweep_order(&and_list(&v)));
    out.push(lost_text::AT93);
}

/// The privacy form (spec §5f *The triage*, item 8), when every plain item
/// is `mk1@<i>`, `card` or `journal`.
fn privacy(run: &Run) -> String {
    let c0 = &run.cards[0];
    let pubkeys = c0.card_seats().xpubs.iter().any(Option::is_some);
    let mut exposed: Vec<String> = Vec::new();
    let mut seats: BTreeSet<u8> = BTreeSet::new();
    for it in &run.plain {
        match it {
            Item::Card if pubkeys => {
                exposed.push(lost_text::EXPOSED_CARD_PUBKEYS.to_owned());
                seats.extend((0..c0.seat_letters.len()).filter_map(|j| u8::try_from(j).ok()));
            }
            Item::Card => exposed.push(lost_text::EXPOSED_CARD.to_owned()),
            Item::Mk1(i) => {
                exposed.push(lost_text::exposed_mk1(*i));
                seats.insert(*i);
            }
            _ => exposed.push(lost_text::EXPOSED_JOURNAL.to_owned()),
        }
    }
    let list = (!seats.is_empty()).then(|| seat_list(&seats));
    lost_text::privacy(
        &and_list(&plain_words(run)),
        &and_list(&exposed),
        list.as_deref(),
    )
}

/// AT42's form for one plain item (spec §5f *The triage*, item 8).
fn at42_form(run: &Run, it: &Item) -> String {
    let a = &run.analysis;
    let input = run.input();
    if let Some(r) = it.seat_ref() {
        if a.seed_of(&input, r)
            .is_some_and(|s| s.missing || s.no_carrier_left)
        {
            return lost_text::at42_no_copy(ref_letter(run, r));
        }
    }
    match it {
        Item::Seed(r) | Item::Ms1(r) => lost_text::at42_plate(ref_letter(run, *r)),
        Item::Signer(r) => lost_text::at42_signer(ref_letter(run, *r)),
        Item::Hot => {
            // An addendum's hot seat is its base card's, also when it ends
            // before that seat.
            let c = mr_codec::lost::hot_card(&run.cards, &run.chain, 0).unwrap_or(0);
            let ca = &a.cards[c];
            let parent = a.child.map(|h| h.parent);
            let p = parent.map_or('A', cap);
            if ca.hot.is_none() {
                let lost = a
                    .seeds
                    .iter()
                    .any(|s| Some(s.key.letter) == parent && (s.compromised || s.no_carrier_left));
                return if lost {
                    lost_text::at42_hot_new_seed(p)
                } else {
                    lost_text::at42_hot_same_child(p)
                };
            }
            if !ca.hot_parent_no_carrier && !ca.hot_parent_compromised {
                lost_text::at42_hot_same_child(p)
            } else {
                lost_text::at42_hot_successor(p)
            }
        }
        Item::Root => lost_text::AT42_ROOT.to_owned(),
        Item::Mk1(_) | Item::Card | Item::Journal => lost_text::AT42_NOTHING_MOVES.to_owned(),
    }
}

/// Step O: AT41, AT42 and the privacy form (spec §5f *The triage*, item
/// 8), for plain items: AT41 (or its empty-\<list\> form, or the privacy
/// form in its place), then one AT42 line per plain item, in the order
/// given.
pub(crate) fn at41_at42(run: &Run, out: &mut Out) {
    if run.plain.is_empty() {
        return;
    }
    let a = &run.analysis;
    if run.plain.iter().all(Item::is_privacy) {
        out.push(privacy(run));
    } else {
        let ids = and_list(&compromised_ids(run));
        if a.live_compromised.is_empty() {
            out.push(lost_text::at41_no_successor(
                &ids,
                &and_list(&plain_words(run)),
            ));
        } else {
            out.push(lost_text::at41(&ids, &seat_list(&a.live_compromised)));
        }
    }
    for it in &run.plain {
        out.push(lost_text::at42(&words(run, it), &at42_form(run, it)));
    }
}

/// AT45's \<ids\> for live chain seat `i`: the display ids, each once, of the
/// shapes on every card given that use a seat in that card's `T_c` filled
/// by the seed of seat `i` (for the hot seat, the shapes that use that
/// card's hot seat, when it is in `T_c`), in the cards' order then shape
/// order.
fn at45_ids(run: &Run, i: u8) -> Vec<String> {
    let a = &run.analysis;
    let hot = a.live_hot.map(|h| h.seat) == Some(i);
    let key = a.live_cards.iter().find_map(|&lc| {
        let card = &run.cards[lc];
        (usize::from(i) < card.seat_letters.len())
            .then(|| mr_codec::lost::seed_key(card, SeatRef::Seat(i)))
            .flatten()
    });
    let mut shapes: Vec<(usize, usize)> = Vec::new();
    for (c, ca) in a.cards.iter().enumerate() {
        if ca.copy {
            continue;
        }
        let filled: BTreeSet<u8> = if hot {
            ca.hot.map(|h| h.seat).into_iter().collect()
        } else {
            key.map(|k| k.fills(&run.cards[c], ca.hot.as_ref()))
                .unwrap_or_default()
        };
        let mine: BTreeSet<u8> = filled.intersection(&ca.thief).copied().collect();
        for (k, used) in ca.shape_seats.iter().enumerate() {
            if !used.is_disjoint(&mine) {
                shapes.push((c, k));
            }
        }
    }
    ids_of(run, shapes)
}

/// Step O: AT45 and AT46's plain line (spec §5f *The triage*, item 9), for
/// plain items: one AT45 line per compromised seat of the live chain,
/// ascending, then AT46's line.
pub(crate) fn at45_at46(run: &Run, out: &mut Out) {
    if run.plain.is_empty() {
        return;
    }
    let a = &run.analysis;
    let input = run.input();
    let date = mr_codec::tip::format_date(run.tip.time);
    for &i in &a.live_compromised {
        let l = a.live_letter(&input, i).map_or('A', cap);
        let ids = and_list(&at45_ids(run, i));
        out.push(lost_text::at45(i, l, &date, &ids));
    }
    let seats = (!a.live_compromised.is_empty()).then(|| seat_list(&a.live_compromised));
    let ids = compromised_ids(run);
    let ids = (!ids.is_empty()).then(|| and_list(&ids));
    out.push(lost_text::at46_plain(
        &and_list(&plain_words(run)),
        seats.as_deref(),
        ids.as_deref(),
    ));
}

/// Step O: AT49 (spec §5f *The triage*, item 11), after any plain item.
pub(crate) fn at49(run: &Run, out: &mut Out) {
    if !run.plain.is_empty() {
        out.push(lost_text::AT49);
    }
}

/// Step O: AT51 (spec §5f *The triage*, item 12), always last: \<what\>
/// every item's words, plain items then `--destroyed` items, each in the
/// order given.
pub(crate) fn at51(run: &Run, out: &mut Out) {
    let v: Vec<String> = run
        .plain
        .iter()
        .chain(run.destroyed.iter())
        .map(|it| words(run, it))
        .collect();
    out.push(lost_text::at51(&and_list(&v)));
}
