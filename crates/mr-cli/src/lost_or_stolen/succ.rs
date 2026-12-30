//! The successor command (step S): spec §5f *AT47, the successor command*.

use std::collections::{BTreeMap, BTreeSet};

use mr_codec::Network;
use mr_codec::card::Card;
use mr_codec::chain_text::{self, ChainCmdHead, HotClause, HotClauseIn, SuccessorCmd};
use mr_codec::header::{AccountSeed, BundleEntry, CardLink, letter_char};
use mr_codec::lost::Item;
use mr_codec::lost_text;

use super::{Out, Run};

/// Step S: AT47 (spec §5f *AT47, the successor command*). Nothing when
/// \<R\> (`Analysis::replaced`) is empty; else "next:", then the first
/// form that applies: AT7's text (step 6 warned AT7); chain-wide check 3's
/// line; the addendum line (the positional card is an addendum whose base
/// card is not given); AT17 (the letters step is short); else lines 2 to
/// 10, each when its condition holds.
pub(crate) fn at47(run: &Run, out: &mut Out) {
    let a = &run.analysis;
    if a.replaced.is_empty() {
        return;
    }
    out.push(lost_text::AT47_NEXT);
    if let Some(t) = &run.at7 {
        out.push(t.clone());
        return;
    }
    if run.check3 {
        out.push(lost_text::AT47_CHECK3);
        return;
    }
    let Some(base) = a.live_base else {
        // `Analysis::live_base` is `None` only for an addendum given
        // without its base card (step L).
        if let Some(CardLink::Addendum { parent_set_id, .. }) = run.cards[0].header.link {
            out.push(lost_text::at47_addendum_alone(
                &run.cards[0].digest().to_hex(),
                &bitcoin::hex::DisplayHex::to_lower_hex_string(&parent_set_id[..]),
            ));
        }
        return;
    };
    let cards = &run.cards;
    // The live base card's predecessors, each given (§5d step 4b; fold J
    // Fable fix r1 I-1): a missing one prints no command.
    let mut i = base;
    for _ in 0..cards.len() {
        let Some(CardLink::Successor { pred_digest, .. }) = cards[i].header.link else {
            break;
        };
        match run.chain.link_of(i) {
            Some(j) => i = j,
            None => {
                out.push(lost_text::at47_retired_missing(
                    &cards[i].digest().to_hex(),
                    &bitcoin::hex::DisplayHex::to_lower_hex_string(&pred_digest[..]),
                ));
                return;
            }
        }
    }
    let input = run.input();
    let live = &cards[base];
    let next_seat = run.chain.next_seat();
    let letter_at = |i: u8| a.live_letter(&input, i);
    // The kind (spec §5f *AT47*, the kind; §5d).
    let room = !live.header.path_convention;
    // <R> but `@<h>`, ascending.
    let hot = a.live_hot;
    let h = hot.map(|x| x.seat);
    let seats: Vec<u8> = a
        .replaced
        .iter()
        .copied()
        .filter(|&i| Some(i) != h)
        .collect();
    // The hot clause and the parent's fate (spec §5f *AT47*, the parent's
    // fate; §5d part 5): `@<p>` the lowest live chain seat but `@<h>` with
    // the parent's letter.
    let p_seat = hot.and_then(|x| {
        (0..next_seat).find(|&i| Some(i) != h && letter_at(i) == Some(x.entry.parent))
    });
    let clause: Option<HotClause> = hot.and_then(|x| {
        if a.replaced.contains(&x.seat) {
            Some(match p_seat {
                Some(p) if a.replaced.contains(&p) => HotClause::SeatReplaced,
                Some(_) => HotClause::Kept,
                None => {
                    let gone = a
                        .seeds
                        .iter()
                        .find(|s| s.key.letter == x.entry.parent)
                        .is_some_and(|s| s.compromised || s.no_carrier_left);
                    if gone {
                        HotClause::NewParent
                    } else {
                        HotClause::Kept
                    }
                }
            })
        } else if room {
            Some(HotClause::Room)
        } else {
            None
        }
    });
    let new_parent = clause == Some(HotClause::NewParent);
    // Letters (spec §5f *AT47*, Letters): the free letters, then the A skip
    // when the root line's conditions (i) and (ii) hold and B … P give
    // every letter the step needs (condition (iii)).
    let used: BTreeSet<u8> = cards
        .iter()
        .chain(run.siblings.iter())
        .flat_map(letters_named)
        .collect();
    let fresh: Vec<u8> = (0..16u8).filter(|l| !used.contains(l)).collect();
    // The successor's new hot child needs a fresh letter too when `@<h>` is
    // in <R> (J3 plan review r1 S I-1; §5d *Fresh letters*).
    let hot_replaced = h.is_some_and(|h| a.replaced.contains(&h));
    let need = seats.len() + usize::from(new_parent) + usize::from(hot_replaced);
    let root_named = run.plain.contains(&Item::Root) || run.destroyed.contains(&Item::Root);
    let root_made: BTreeSet<u8> = a
        .live_cards
        .iter()
        .flat_map(|&c| a.cards[c].root_made.iter().copied())
        .collect();
    let list: Vec<u8> = seats
        .iter()
        .copied()
        .filter(|i| root_made.contains(i))
        .collect();
    let conditions = root_named && root_made.is_subset(&a.replaced) && !list.is_empty();
    // A root has letter A: where the run names one, A is the last choice.
    let skip_a = (conditions || run.root_letters.is_some())
        && fresh.iter().filter(|&&l| l != 0).count() >= need;
    let pool: Vec<u8> = fresh
        .iter()
        .copied()
        .filter(|&l| !skip_a || l != 0)
        .collect();
    let took: BTreeMap<u8, u8> = seats.iter().copied().zip(pool.iter().copied()).collect();
    let short: Vec<u8> = seats.iter().copied().skip(pool.len()).collect();
    let p_new: Option<u8> = match clause {
        Some(HotClause::NewParent) => pool.get(seats.len()).copied(),
        Some(HotClause::SeatReplaced) => p_seat.and_then(|p| took.get(&p).copied()),
        _ => None,
    };
    if pool.len() < need {
        let used: Vec<u8> = used.into_iter().collect();
        out.push(chain_text::at17_for(
            &chain_text::at47_short_what(&short, new_parent && p_new.is_none(), hot_replaced),
            &used,
        ));
        return;
    }
    // Line 2.
    if room {
        out.push(lost_text::AT47_NO_PATH_CONVENTION);
    }
    // Line 2a (J3-PLAN-OPEN Q7, C+): line 3 or 4 prints and no `--sibling`
    // was given.
    if (!seats.is_empty() || new_parent) && run.siblings.is_empty() {
        out.push(lost_text::AT47_SIBLING_HINT);
    }
    // Lines 3 to 5.
    for &i in &seats {
        out.push(lost_text::at47_seat(i, took[&i]));
    }
    if let (true, Some(q)) = (new_parent, p_new) {
        out.push(lost_text::at47_new_parent(q));
    }
    if !seats.is_empty() || new_parent {
        out.push(lost_text::AT47_LOAD);
    }
    // Line 6: AT76, at each seat's round over the cards given.
    let path = |i: u8| seat_path(i, new_round(cards, i, run.network), run.network);
    let exports: Vec<u8> = if room {
        (0..next_seat).filter(|&i| Some(i) != h).collect()
    } else {
        seats.clone()
    };
    for i in exports {
        let l = took.get(&i).copied().or_else(|| letter_at(i));
        out.push(chain_text::at76(i, l, &path(i)));
    }
    // Line 7, the hot line, and part 5's input.
    let hot_in = match (hot, clause) {
        (Some(x), Some(c)) => {
            let hc = HotClauseIn {
                clause: c,
                parent: letter_char(x.entry.parent),
                new_parent: p_new.map_or_else(String::new, |q| letter_char(q).to_string()),
                len: x.entry.length.words(),
                parent_fills_seat: p_seat.is_some(),
                path: path(x.seat),
                retire_index: (c == HotClause::Kept).then(|| "I".to_owned()),
            };
            out.push(chain_text::at47_hot_line(
                x.seat,
                x.entry.index,
                p_seat,
                &hc,
            ));
            Some((x.seat, hc))
        }
        _ => None,
    };
    // Line 8, the command: <card strings> the live base card's; <chain
    // flags> every other card given (a copy of a card given once, at its
    // first copy), in the order given; part 1b the run's `--root-letters`
    // values, one per value (W-14 stage 1).
    let others: Vec<usize> = (0..cards.len())
        .filter(|&c| c != base && run.chain.dup_of(c).is_none())
        .collect();
    let base_set = *live.set_id().as_bytes();
    let head = ChainCmdHead {
        card_strings: run.strings[base].clone(),
        other_cards: others.iter().map(|&c| run.strings[c].clone()).collect(),
        no_other_addenda: !others.iter().any(|&c| {
            matches!(cards[c].header.link, Some(CardLink::Addendum { parent_set_id, .. }) if parent_set_id == base_set)
        }),
        no_other_retired_cards: matches!(live.header.link, Some(CardLink::Successor { .. })),
        network: run.network,
        root_letters: run.root_letters.clone(),
    };
    out.push(chain_text::at47_command_line(&SuccessorCmd {
        head,
        room,
        new_root_map: None,
        replaced: seats.clone(),
        added: Vec::new(),
        hot: hot_in,
    }));
    // Line 9, the root line: conditions (i) and (ii), and (iii) the letters
    // step gave its letters without A.
    if conditions && skip_a {
        let letters: Vec<u8> = list.iter().map(|i| took[i]).collect();
        let map: Vec<Option<u8>> = (0..next_seat)
            .map(|i| {
                if Some(i) == h {
                    None
                } else {
                    took.get(&i).copied().or_else(|| letter_at(i))
                }
            })
            .collect();
        let hot_parent = p_seat.filter(|p| list.contains(p)).and(p_new);
        out.push(chain_text::at47_root_line(
            &list, &letters, &map, hot_parent,
        ));
    }
    // Line 10.
    if run.root_letters.is_none() {
        out.push(lost_text::AT47_ROOT_LETTERS_HINT);
    }
}

/// The letters `card` names (spec §5d *Fresh letters*: in a seat map or a
/// bundle-list entry): its seat map's, and each bundle entry's (an account
/// entry's letter; a child entry's parent letter and child letter).
fn letters_named(card: &Card) -> BTreeSet<u8> {
    let mut out: BTreeSet<u8> = card.seat_letters.iter().copied().collect();
    for e in card.header.bundle.iter().flatten() {
        if let BundleEntry::Account {
            seed: AccountSeed::Letter { letter, child },
            ..
        } = e
        {
            out.insert(*letter);
            if let Some(c) = child {
                out.insert(c.child_letter);
            }
        }
    }
    out
}

/// Seat `i`'s round on `card` (spec §5d *Changed seats and rounds*, as
/// `create`'s `chainrun::round_on` reads it): on a card with the path
/// convention, its rounds field's entry (0 when absent) for a seat the
/// card has; on a card without it, `r` when the seat's origin path is
/// `m/270028'/<coin>'/(32·r + i)'`, and none at any other path.
fn round_on(card: &Card, i: u8, network: Network) -> Option<u32> {
    if usize::from(i) >= card.seat_letters.len() {
        return None;
    }
    if card.header.path_convention {
        return Some(
            card.header
                .rounds
                .iter()
                .flatten()
                .find(|e| e.seat == i)
                .map_or(0, |e| e.round),
        );
    }
    let path = card.card_seats().paths.get(usize::from(i))?;
    let [purpose, coin, last] = path.components.as_slice() else {
        return None;
    };
    if !(purpose.hardened && coin.hardened && last.hardened)
        || purpose.value != mr_codec::layout::PURPOSE_NUMBER
        || coin.value != network.coin_type()
    {
        return None;
    }
    let n = last.value;
    let i = u32::from(i);
    (n >= i && (n - i) % 32 == 0).then(|| (n - i) / 32)
}

/// Seat `i`'s round on the successor (spec §5d *Changed seats and
/// rounds*): 1 + the highest round it has on any card given, else 0.
fn new_round(cards: &[Card], i: u8, network: Network) -> u32 {
    cards
        .iter()
        .filter_map(|c| round_on(c, i, network))
        .max()
        .map_or(0, |r| r + 1)
}

/// Seat `i`'s path at `round`, printed filled: `m/270028'/<coin>'/(32·r +
/// i)'` (spec §3; §5d *Keys and AT76*), as `plates::show_path` prints
/// `card::convention_path(i, round, network)`.
fn seat_path(i: u8, round: u32, network: Network) -> String {
    format!(
        "m/{}'/{}'/{}'",
        mr_codec::layout::PURPOSE_NUMBER,
        network.coin_type(),
        32 * u64::from(round) + u64::from(i)
    )
}
