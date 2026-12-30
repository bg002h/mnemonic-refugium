//! Fold J slice J3: every text `mr lost-or-stolen` prints (spec §5f), as
//! pure functions and constants, each citing its spec paragraph; no "mr: "
//! and no "warning: " in front. Each GREEN step of the J3 plan appends its
//! own section (a `// ---- step X: … ----` comment).

// ---- step H: AT48's <letters> (J3-PLAN-OPEN Q8; edit H4 replaces step 1's stub) ----

use crate::hot::blocks_wait_text;

/// §5f *AT48*, \<letters\>: "the fewest such seats that, with \<U\>, sign a
/// path whose opening is now, in card seats": each set's letters joined as
/// a list (§5d's join), and several sets of that fewest size, in ascending
/// order of their card seats, joined by " or " (J3-PLAN-OPEN Q8, A;
/// `letters` the card's seat map); 10 or more sets: the first 8, then " or
/// one of \<k\> other sets of \<d\> seats" (" or one of \<k\> other
/// seats" when \<d\> is 1), \<k\> "at least 4,088" when
/// [`crate::paths::MAX_KEY_SETS`] sets are given.
pub fn h_letters(alternatives: &[std::collections::BTreeSet<u8>], letters: &[u8]) -> String {
    let f = alternatives.len();
    let shown = if f >= 10 {
        &alternatives[..8]
    } else {
        alternatives
    };
    let mut text = shown
        .iter()
        .map(|v| {
            let w: Vec<char> = v
                .iter()
                .map(|i| {
                    letters
                        .get(usize::from(*i))
                        .map_or('?', |x| crate::header::letter_char(*x))
                })
                .collect();
            crate::seeds::and_list(&w)
        })
        .collect::<Vec<String>>()
        .join(" or ");
    if f >= 10 {
        let max = crate::paths::MAX_KEY_SETS;
        let k = if f == max {
            format!("at least {}", crate::tip::fmt_int((max - 8) as i128))
        } else {
            crate::tip::fmt_int((f - 8) as i128)
        };
        match alternatives[0].len() {
            1 => text.push_str(&format!(" or one of {k} other seats")),
            d => text.push_str(&format!(" or one of {k} other sets of {d} seats")),
        }
    }
    text
}

// ---- step V: the verb's refusals, the retired-card warnings, AT36, AT37 ----

/// §5f *What `mr lost-or-stolen` checks, in order*, step 2: a `--held`
/// value that is neither `none` nor a list of `@<i>`; `k` its position
/// among the `--held` values as typed, from 1, over every `--held` flag. The
/// value is never printed.
pub fn held_value(k: usize) -> String {
    format!(
        "`--held` value {k} (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it"
    )
}

/// §5f step 2: `none` with another `--held` value, a second `none`
/// included.
pub const HELD_NONE_ALONE: &str =
    "`--held none` names no seat: give it alone, or only the seats you hold";

/// §5f step 2: no positional value beginning `mr1`.
pub const NO_CARD: &str = "give the card's strings: `mr lost-or-stolen MR1_CARD … ITEM …`, with every other card of this set as `--card`";

/// Where a value that is no ITEM was typed: the `k`-th plain ITEM value
/// (a positional value that is no `mr1` string) or the `k`-th `--destroyed`
/// value, each counted from 1 in the order given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemPos {
    /// The `k`-th plain ITEM value.
    Plain(usize),
    /// The `k`-th `--destroyed` value.
    Destroyed(usize),
}

/// §5f step 2: a value that is no ITEM, plain or as a `--destroyed` value,
/// named by its position. The value is never printed: it may be a pasted
/// ms1 string or seed words, and §7's output allowlist (E47) quotes only a
/// value that parsed as a bounded public typed value.
pub fn not_an_item(at: ItemPos) -> String {
    let named = match at {
        ItemPos::Plain(k) => format!("`ITEM` value {k}"),
        ItemPos::Destroyed(k) => format!("`--destroyed` value {k}"),
    };
    format!(
        "{named} (not echoed) is not an item: name `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card` or `journal` (<i> a seat number, as `@2`), or the hot seat's parent by its letter as `@<L>`, `ms1@<L>` or `signer@<L>`"
    )
}

/// §5f step 2, AT35: `--destroyed @<i>`.
pub fn at35_seat(i: u8) -> String {
    format!(
        "`--destroyed @{i}`: name what was destroyed: `ms1@{i}` (its seed plate) or `signer@{i}` (a signer holding it); seat @{i} lives on while any plate or signer of it survives"
    )
}

/// §5f step 2, AT35: `--destroyed @<L>` (`letter` a capital).
pub fn at35_letter(letter: char) -> String {
    format!(
        "`--destroyed @{letter}`: name what was destroyed: `ms1@{letter}` (its seed plate) or `signer@{letter}` (a signer holding it); seed {letter} lives on while any plate or signer of it survives"
    )
}

/// §5f step 2: one item both plain and with `--destroyed`.
pub fn both_forms(item: &str) -> String {
    format!(
        "`{item}` is named both plain and with `--destroyed`: name it once, plain unless you know it was destroyed"
    )
}

/// §5f step 2: no ITEM at all.
pub const NO_ITEM: &str = "name what is lost, stolen, compromised or destroyed: one or more of `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card`, `journal`, plain, or with `--destroyed` only if you know it was destroyed";

/// §5f step 4, AT33's seat for a cold seat: "`@<i> letter <L>`".
pub fn at33_cold_seat(i: u8, letter: char) -> String {
    format!("@{i} letter {letter}")
}

/// §5f step 4, AT33's seat for the hot seat.
pub fn at33_hot_seat(h: u8) -> String {
    format!("@{h} hot (its device, its own ms1 plate, or its parent seed)")
}

/// §5f step 4, AT33: `--held` absent; `seats` the positional card's seats
/// ([`at33_cold_seat`], [`at33_hot_seat`]) joined as a list.
pub fn at33(seats: &str) -> String {
    format!(
        "say which seats' seeds you hold now, as a plate or on a signer of yours: `--held @<i>,@<j>` (this card's seats: {seats}), or `--held none`"
    )
}

/// §5f step 5, AT34: `root` named without `--root-letters` (W-14 stage 1).
pub const AT34: &str = "`root` needs `--root-letters`: give the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, as `--root-letters B,C,D` for one root), or copy them from the journal's setup page; without them `mr` cannot tell which seats the root made";

/// `mr lost-or-stolen --root-letters`' help, both forms (spec §5f
/// *`--root-letters <value>`*; W-14 stage 1), its `\"` read as `"`.
pub const ROOT_LETTERS_HELP: &str = "The letters this set's roots made: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value `<n>:<letters>` per root, or the bare list when the set has one root; letters B to P, comma-separated); needed when `root` is named";

/// §5f *The chain*: the retired-card warning for a seat ITEM or a `--held`
/// seat (`item` the item, or `--held @<i>`), printed after "warning: ".
pub fn retired_seat(
    d: &str,
    item: &str,
    i: u8,
    letter: char,
    live_letter: char,
    live_d: &str,
) -> String {
    format!(
        "card {d} is retired: `{item}` names its seat @{i}'s seed, {letter}; the live chain's seat @{i} is now {live_letter}: if what you name is {live_letter}'s, run this again with the live card {live_d} as the card and this one with `--card`"
    )
}

/// §5f *The chain*: the retired-card warning for `hot`; `child` and
/// `live_child` as "`<P>/<len>/<j>`", `x` and `live_x` the child letters.
pub fn retired_hot(
    d: &str,
    child: &str,
    x: char,
    live_child: &str,
    live_x: char,
    live_d: &str,
) -> String {
    format!(
        "card {d} is retired: `hot` names its hot child {child} (letter {x}); the live chain's hot child is now {live_child} (letter {live_x}): if the device held {live_x}, run this again with the live card {live_d} as the card and this one with `--card`"
    )
}

/// §5f *The chain*: the live card is the card, and a retired card given has
/// another seed at the seat. (It does not hold "is retired": that is
/// [`retired_seat`]'s, the other direction.)
pub fn older_seat(item: &str, i: u8, letter: char, old: char, old_d: &str) -> String {
    format!(
        "`{item}` names the seed that seat @{i} has now, {letter}.{}",
        on_older_seat(i, old, old_d)
    )
}

/// What [`older_seat`] ends with, and what follows [`no_such_seat`] when the
/// card, which is not retired, does not have the seat at all.
pub fn on_older_seat(i: u8, old: char, old_d: &str) -> String {
    format!(
        " On the replaced card {old_d} seat @{i} was {old}: if what you name is {old}'s, run this again with card {old_d} as the card and this one with `--card`"
    )
}

/// What follows [`no_such_seat`] when an addendum given, not replaced, has
/// the seat.
pub fn on_addendum_seat(i: u8, letter: char, d: &str) -> String {
    format!(
        " On card {d}, an addendum given here, seat @{i} is {letter}: if what you name is {letter}'s, run this again with card {d} as the card and this one with `--card`"
    )
}

/// The same for `hot`; `child` and `old_child` as "`<P>/<len>/<j>`".
pub fn older_hot(child: &str, x: char, old_child: &str, old_x: char, old_d: &str) -> String {
    format!(
        "`hot` names the hot child that this set has now, {child} (letter {x}).{}",
        on_older_hot("it", old_child, old_x, old_d)
    )
}

/// What [`older_hot`] ends with (`what` "it"), and what follows [`AT79`] on
/// a card that is not retired (`what` "the hot child").
pub fn on_older_hot(what: &str, old_child: &str, old_x: char, old_d: &str) -> String {
    format!(
        " On the replaced card {old_d} {what} was {old_child} (letter {old_x}): if the device held {old_x}, run this again with card {old_d} as the card and this one with `--card`"
    )
}

/// §5f step 7, first bullet (J3-OPEN Q6): an item that needs the base
/// card of an addendum given without it.
pub fn addendum_alone(item: &str, d: &str, parent_set_id: &str) -> String {
    format!(
        "`{item}`: card {d} is an addendum of set {parent_set_id}, and its base card is not given: the base card holds this chain's hot seat, if it has one, and every shape of the seats it shares with this card, so `mr` cannot judge `{item}` from this card alone: give the base card and every other card of this set with `--card`, and run again"
    )
}

/// §5f step 7: a seat ITEM, an `mk1@<i>` item (J3-PLAN-OPEN Q2, B) or a
/// `--held` seat naming no card seat; `seats` the card's seats ascending,
/// joined as a list.
pub fn no_such_seat(item: &str, d: &str, i: u8, seats: &str) -> String {
    format!("`{item}`: card {d} has no seat @{i}; its seats are {seats}")
}

/// §5f step 7, AT79: `hot` on a card with no hot seat.
pub const AT79: &str = "`hot`: this card has no hot seat; name the signer by the seat whose seed it held, as `signer@<i>`";

/// §5f step 7: a seat ITEM naming the hot seat (review r5 M-3).
pub fn hot_seat_item(item: &str, h: u8) -> String {
    format!(
        "`{item}`: seat @{h} is the hot seat: name the hot device, any device or backup synced with it, or the hot child's own ms1 plate as `hot`, and its parent seed by its parent's carriers"
    )
}

/// §5f step 7, AT86: a letter no seat has and that is not the hot parent's.
pub fn at86_no_seat(item: &str, letter: char) -> String {
    format!(
        "`{item}`: letter {letter} fills no seat of this card and is not the hot seat's parent; name a seat as `@<i>`, `ms1@<i>` or `signer@<i>`, or the hot device as `hot`"
    )
}

/// §5f step 7, AT86 (errata E160): a letter that fills no seat of the
/// positional card but is \<what\> ([`at86_place`]) on card `d`, given with
/// `--card`; `name` the item's word on that card.
pub fn at86_elsewhere(item: &str, letter: char, what: &str, d: &str, name: &str) -> String {
    format!(
        "`{item}`: letter {letter} fills no seat of this card, but it is {what} on card {d}, so coins there may still need it or be at risk from it: run this again with card {d} first, naming it `{name}`, with each other item and `--held` by that card's seats and every other card with `--card`. If you named anything that card {d} does not have, make a second run with this card first, without `{item}`, and do what both runs say, but send no sweep to a card that is in the sweep order of either run, and make one successor only: it replaces every seat that either run says to replace"
    )
}

/// [`at86_elsewhere`]'s \<what\>.
pub fn at86_place(place: crate::lost::Place) -> String {
    use crate::lost::Place;
    match place {
        Place::Cold(i) => format!("seat @{i}'s"),
        Place::Hot(h) => format!("the hot seat @{h}'s child's"),
        Place::HotParent(h) => format!("the hot seat @{h}'s parent's"),
    }
}

/// §5f step 7, AT86 (errata E160): what follows [`at86_no_seat`] and
/// [`at86_listed`] when card `d` replaced card `p`, not given.
pub fn at86_replaced(letter: char, d: &str, p: &str) -> String {
    format!(
        "; card {d} replaced card {p}, which is not given: {letter} may be a seat's letter, or the hot seat's parent's, on it or on an older card of this set. Run this again with card {p} and every older card of this set as well, each with `--card`"
    )
}

/// §5f step 7, AT86 (errata E160): a letter no seat has, of a seed the
/// cards' bundle lists name (`listed`, not empty).
pub fn at86_listed(item: &str, letter: char, listed: &[crate::lost::ListedWallet]) -> String {
    let v: Vec<String> = listed.iter().map(listed_wallet).collect();
    let (them, need) = if v.len() > 1 {
        ("them", "they need")
    } else {
        ("it", "it needs")
    };
    format!(
        "`{item}`: letter {letter} fills no seat of this card, but the cards given list {}: whoever holds seed {letter} can spend {them} now, {need} no other key. Unless you know that nobody else can have it, sweep {them} at once, with a signer or wallet program that was never at the scene, to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names; no shape of a card given uses seed {letter}: if you named anything else, run this again without `{item}`",
        crate::seeds::and_list(&v)
    )
}

/// §5f step 7, AT86: a letter a cold seat `@<i>` has (the hot parent's
/// when it fills that seat too).
pub fn at86_cold_seat(item: &str, letter: char, i: u8) -> String {
    format!(
        "`{item}`: letter {letter} is seat @{i}'s: name it as `@{i}`, `ms1@{i}` or `signer@{i}`"
    )
}

/// §5f step 7, AT86: the hot child's letter (review r5 M-3).
pub fn at86_hot_child(item: &str, letter: char, h: u8) -> String {
    format!(
        "`{item}`: letter {letter} is the hot seat @{h}'s child: name the hot device, or any device or backup synced with it, as `hot`"
    )
}

/// §5f step 7, AT87: a `--root-letters` letter no card seat of the cards
/// given has; `letters` every letter they have, ascending, joined as a
/// list.
pub fn at87(letter: char, letters: &str) -> String {
    format!(
        "`--root-letters`: letter {letter} fills no seat of the cards given (their letters: {letters}); copy the values again (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed), or from the journal's setup page; if {letter} is in them, give every card of this set with `--card`, retired cards included"
    )
}

/// §5f *The triage*, item 2, AT36: the chain's room over the cards given
/// is above 0.
pub const AT36: &str = "this verdict covers only the cards given; this set may have addenda: give every card with `--card`";

/// §5f *The triage*, item 2, after AT36: a `--sibling` card was given.
pub const SIBLINGS_NOT_JUDGED: &str = "the `--sibling` cards are not judged: this run takes only their letters out of the free ones. If a seed or device that you name may also be on one of them, run `mr lost-or-stolen` again with that card as the card, and name the same things by that card's seats";

/// §5f *The triage*, item 3, AT37: `seats` each held seat as `@<i>`,
/// ascending, joined as a list.
pub fn at37(seats: &str) -> String {
    format!("you hold seats {seats}")
}

/// §5f *The triage*, item 3, AT37 for `--held none`.
pub const AT37_NONE: &str = "you hold no seat of this card";

// ---- step O: the verdict and the plain-item lines ----

/// §5f *The triage*, \<what\>: one item's words. `letter` is the seed's
/// letter (a capital) for `@<i>`, `ms1@<i>`, `signer@<i>` and their letter
/// forms, and is not read for any other item.
pub fn item_words(item: &crate::lost::Item, letter: char) -> String {
    use crate::lost::Item;
    match item {
        Item::Root => "the root plate".to_owned(),
        Item::Seed(_) => format!("seed {letter}"),
        Item::Ms1(_) => format!("the ms1 plate of {letter}"),
        Item::Signer(_) => format!("the signer holding {letter}"),
        Item::Hot => "the hot device".to_owned(),
        Item::Mk1(i) => format!("an mk1 plate of seat @{i}"),
        Item::Card => "a card copy".to_owned(),
        Item::Journal => "the journal".to_owned(),
    }
}

/// §5f *The triage*: \<what\> in AT38 and AT39, the items' words joined by
/// " or ".
pub fn or_join(words: &[String]) -> String {
    words.join(" or ")
}

/// §5f *The triage*, \<shape\>: "shape \<k\>" on a run given one card, "shape
/// \<k\> of card \<d\>" on a run given several (`digest` the card's digest).
pub fn shape_name(k: usize, digest: Option<&str>) -> String {
    match digest {
        Some(d) => format!("shape {k} of card {d}"),
        None => format!("shape {k}"),
    }
}

/// §5f *The triage*, item 4: \<Shape\>, \<shape\> with a capital S.
pub fn shape_name_cap(k: usize, digest: Option<&str>) -> String {
    match digest {
        Some(d) => format!("Shape {k} of card {d}"),
        None => format!("Shape {k}"),
    }
}

/// §5f *Paths*: an opening's absolute part without "at ": "height \<h\>"
/// (the height as the tip line writes one), or "time \<t\> (≈ \<date\>)".
pub fn abs_text(abs: &crate::lost::Abs) -> String {
    use crate::lost::Abs;
    match abs {
        Abs::Height(h) => format!("height {}", crate::tip::fmt_int(i128::from(*h))),
        Abs::Time(t) => format!(
            "time {} (≈ {})",
            crate::tip::fmt_int(i128::from(*t)),
            crate::tip::format_date(*t)
        ),
    }
}

/// §5f *Paths*: an opening's relative part: "\<n\> blocks after each
/// deposit", or "\<d\> days after each deposit" for a time lock.
pub fn rel_text(rel: &crate::lost::Rel) -> String {
    use crate::lost::Rel;
    match rel {
        Rel::Blocks(n) => format!("{} after each deposit", blocks_wait_text(i128::from(*n))),
        Rel::Time { .. } => format!("{} after each deposit", h_relative(*rel)),
    }
}

/// §5f *Paths*: an opening's **until** form ("height \<h\>", "\<n\> blocks
/// after each deposit", "height \<h\>, and \<n\> blocks after each deposit";
/// "now" for an opening that is now).
pub fn until_text(form: &crate::lost::Form) -> String {
    use crate::lost::Form;
    match form {
        Form::Now => "now".to_owned(),
        Form::Relative(r) => rel_text(r),
        Form::Absolute(a) => abs_text(a),
        Form::Both(a, r) => format!("{}, and {}", abs_text(a), rel_text(r)),
    }
}

/// §5f *Paths*: an **opening** ("now", "at height \<h\>", "\<n\> blocks after
/// each deposit", "at height \<h\>, and \<n\> blocks after each deposit", and
/// their time-axis forms).
pub fn opening_text(form: &crate::lost::Form) -> String {
    use crate::lost::Form;
    match form {
        Form::Absolute(_) | Form::Both(_, _) => format!("at {}", until_text(form)),
        Form::Now | Form::Relative(_) => until_text(form),
    }
}

/// §5f *The triage*, item 4, AT38's \<spend\> for an opening now to old
/// deposits: "every deposit to \<shape\> older than \<n\> blocks" (a time
/// lock: "older than \<d\> days").
pub fn spend_old(shape: &str, rel: &crate::lost::Rel) -> String {
    use crate::lost::Rel;
    match rel {
        Rel::Blocks(n) => format!(
            "every deposit to {shape} older than {}",
            blocks_wait_text(i128::from(*n))
        ),
        Rel::Time { .. } => format!("every deposit to {shape} older than {}", h_relative(*rel)),
    }
}

/// §5f *The triage*, item 4, AT38: "\<letters\> together meet its
/// threshold", or "\<L\> alone meets its threshold" for one letter
/// (`letters` capitals, ascending by seat).
pub fn threshold(letters: &[char]) -> String {
    match letters {
        [one] => format!("{one} alone meets its threshold"),
        _ => format!(
            "{} together meet its threshold",
            crate::seeds::and_list(letters)
        ),
    }
}

/// §5f *The triage*, item 4, AT38's first line (`threshold` from
/// [`threshold`]); `after_listed` when AT91's listed wallets go first.
pub fn at38(what: &str, spend: &str, threshold: &str, shape: &str, after_listed: bool) -> String {
    let turn = if after_listed { "next" } else { "first" };
    format!(
        "EMERGENCY. Whoever holds {what} can spend {spend} now without anyone else: {threshold}. Sweep {shape} {turn}."
    )
}

/// §5f *Listed wallets* (errata E160): a wallet a card's bundle list
/// names, in words: "BIP 84 account 0 of seed C", or "the hot wallet that
/// is child 24/0 of seed B".
pub fn listed_wallet(w: &crate::lost::ListedWallet) -> String {
    use crate::lost::ListedWallet;
    match w {
        ListedWallet::Account {
            purpose,
            account,
            letter,
        } => format!(
            "BIP {} account {account} of seed {}",
            purpose.number(),
            crate::header::letter_char(*letter)
        ),
        ListedWallet::Child(h) => format!("the hot wallet that is {}", child_of(h)),
    }
}

/// §5d *The order of a successor*: a seed that the new card does not use any
/// more, and the wallets of the replaced set's bundle list that it spends
/// alone, joined as a list (a hot wallet that [`removed_child`] names is not
/// among them).
pub fn removed_seed(l: char, wallets: &str, several: bool) -> String {
    let (its, they) = if several {
        ("their", "they hold")
    } else {
        ("its", "it holds")
    };
    format!(
        "this card does not use seed {l} any more, and whoever has it spends {wallets} with no other key. None of the numbered steps that this run prints moves {its} coins. If seed {l} was stolen, or someone else may know it, move them now, to an address that seed {l} does not sign for. If not, keep a plate that gives seed {l} back (its ms1 plate, or its root's) as long as {they} coins"
    )
}

/// The same for a hot child of the replaced card, or of an older one, that is
/// not on the new card: `wallet` from [`listed_wallet`]; `parent_gone`: the new card does
/// not use the child's parent seed any more, whose holder spends it too.
pub fn removed_child(h: &crate::seating::HotEntry, wallet: &str, parent_gone: bool) -> String {
    let (child, p) = (child_of(h), crate::header::letter_char(h.parent));
    let steps = "None of the numbered steps that this run prints moves its coins.";
    if parent_gone {
        format!(
            "{child} is not this card's hot child any more, and this card does not use seed {p} any more: whoever has the old device, or seed {p}, spends {wallet} with no other key. {steps} If that device was stolen or lost, or if seed {p} was stolen or someone else may know it, move them now, to an address that neither of them signs for. If not, keep the device, or a plate that gives seed {p} back (its ms1 plate, or its root's), as long as it holds coins"
        )
    } else {
        format!(
            "{child} is not this card's hot child any more, and whoever has the old device spends {wallet} with no other key. {steps} If that device was stolen or lost, move them now, to an address that it does not sign for. If not, keep it, or a plate that gives seed {p} back, as long as it holds coins"
        )
    }
}

/// "child \<len\>/\<i\> of seed \<P\>".
fn child_of(h: &crate::seating::HotEntry) -> String {
    format!(
        "child {}/{} of seed {}",
        h.length.words(),
        h.index,
        crate::header::letter_char(h.parent)
    )
}

/// §5f *The triage*, item 4, AT91 (errata E160), before every shape's line:
/// `wallets` the listed wallets joined as a list, `several` when it holds
/// more than one.
pub fn at91(what: &str, wallets: &str, several: bool) -> String {
    let (need, them, their) = if several {
        ("they need", "them", "their")
    } else {
        ("it needs", "it", "its")
    };
    format!(
        "EMERGENCY. Whoever holds {what} can spend {wallets} now without anyone else: {need} no other key. Sweep {them} first, with a signer or wallet program that holds {their} seed and was never at the scene, to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names, and take no address of {them} again. If you do not hold {their} seed, tell its holder at once."
    )
}

/// §5f *The triage*, item 4, AT92 (errata E160): what a listed hot child
/// holds; `wallet` from [`listed_wallet`], `command` and `glosses` from
/// `handout::cheap_hot_wallet_scan_command` and `cheap_hot_wallet_glosses`.
pub fn at92(wallet: &str, command: &str, glosses: &str, h: &crate::seating::HotEntry) -> String {
    format!(
        "see what {wallet} holds with `{command}` (at its seeds prompt, HOT_CHILD_WORDS), {glosses}. For a new hot wallet let the phone make its own new seed for now, and never use {} again.",
        child_of(h)
    )
}

/// §5f *The triage*, item 4 (errata E158): another opening of `T_c` on a
/// shape, after the line of its first (`shape_cap`, `opening` as
/// [`at38_opens`]'s).
pub fn at38_also_opens(shape_cap: &str, opening: &str) -> String {
    format!(
        "{shape_cap} also opens to them {opening}, for each deposit for which that comes sooner."
    )
}

/// §5f *The triage*, item 4, AT38's journal line (errata E103; owner
/// ruling 2026-11-24), the line after each EMERGENCY verdict line.
pub fn at38_journal() -> String {
    "If you do not sweep today, write in your journal why, and when you will.".to_owned()
}

/// §5f *The triage*, item 4, AT38: each further shape on which `T_c`'s
/// opening has wait 0.
pub fn at38_also(what: &str, spend: &str, threshold: &str) -> String {
    format!("Whoever holds {what} can also spend {spend} now: {threshold}.")
}

/// §5f *The triage*, item 4, AT38: each other compromised shape on which
/// `T_c` has an opening (`shape_cap` from [`shape_name_cap`], `opening`
/// from [`opening_text`]).
pub fn at38_opens(shape_cap: &str, opening: &str) -> String {
    format!("{shape_cap} opens to them {opening}.")
}

/// §5f *The triage*, item 4, AT38's later form (errata E103), for the
/// sweep order's first shape on which `T_c` has an opening when none has
/// wait 0 (`opening` from [`opening_text`], `threshold` from
/// [`threshold`]).
pub fn at38_later(what: &str, shape: &str, opening: &str, threshold: &str) -> String {
    format!(
        "EMERGENCY. Whoever holds {what} can spend {shape} {opening} without anyone else: {threshold}. Sweep {shape} now, before it opens to them."
    )
}

/// §5f *The triage*, item 4, AT39 when `T_c` has no opening on any shape.
pub fn at39(what: &str) -> String {
    format!("Not an emergency today. Whoever holds {what} cannot spend any shape alone.")
}

/// §5f *The triage*, item 4, AT39 after AT91 (errata E160).
pub fn at39_listed(what: &str) -> String {
    format!("Whoever holds {what} cannot spend any shape alone.")
}

/// §5f *The triage*, item 6, AT40 (`parent` the hot entry's parent
/// letter).
pub fn at40(parent: char) -> String {
    format!("your hot wallet's seed is a child of {parent}: sweep it first; it needs no other key")
}

/// §5f *The triage*, item 7: the sweep order (`shapes` each compromised
/// shape, in the sweep order, joined as a list).
pub fn sweep_order(shapes: &str) -> String {
    format!("sweep order: {shapes}")
}

/// §5f *The triage*, item 7, AT93 (errata E162), right after the sweep
/// order.
pub const AT93: &str = "send every sweep to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names, never to an address of a wallet in this sweep order or of a card with a shape in it";

/// §5f *The triage*, item 8, AT41 (`ids` and `seats` joined as lists; the
/// clause "take no address from shapes \<ids\>, " left out for an empty
/// \<ids\>).
pub fn at41(ids: &str, seats: &str) -> String {
    let stop = if ids.is_empty() {
        String::new()
    } else {
        format!("take no address from shapes {ids}, ")
    };
    format!(
        "Treat as stolen (recommended): {stop}label every copy of every card of this set (below), sweep in the order above, then make a successor replacing seats {seats}"
    )
}

/// §5f *The triage*, item 8, AT41 when its \<list\> is empty (review r1
/// I-3; the clause "take no address from shapes \<ids\> and " left out for
/// an empty \<ids\>).
pub fn at41_no_successor(ids: &str, what: &str) -> String {
    let stop = if ids.is_empty() {
        String::new()
    } else {
        format!("take no address from shapes {ids} and ")
    };
    format!(
        "Treat as stolen (recommended): {stop}sweep in the order above; no seat of the live chain uses {what}, so no successor is needed"
    )
}

/// §5f *The triage*, item 8, AT42: "If you are certain no one has
/// \<what\>: " followed by `then` (one of the AT42 forms below).
pub fn at42(what: &str, then: &str) -> String {
    format!("If you are certain no one has {what}: {then}")
}

/// §5f item 8, AT42's form for `ms1@<i>` or `@<i>` (and their letter
/// forms).
pub fn at42_plate(letter: char) -> String {
    format!(
        "engrave a new ms1 plate of {letter} from a signer that shows its words, or make a successor when convenient"
    )
}

/// §5f item 8, AT42's form for `signer@<i>` (and `signer@<L>`).
pub fn at42_signer(letter: char) -> String {
    format!(
        "restore a new signer from {letter}'s ms1 plate, or, if a root made {letter} (your kit notes' line \"root <n>: … it has grown letters …\" or \"root <n> made letters …\" lists {letter}), from the root plate on the offline computer: see `mr procedure restoring-from-the-root-plate`"
    )
}

/// §5f item 8, AT42's form for `hot` when \<P\>'s seed has a carrier left
/// and is not compromised.
pub fn at42_hot_same_child(parent: char) -> String {
    format!("set up the hot wallet again on a new device from {parent}'s same child")
}

/// §5f item 8, AT42's form for `hot` otherwise (review r1 I-2;
/// J3-OPEN-R1 Q1, option A).
pub fn at42_hot_successor(parent: char) -> String {
    format!(
        "set up the hot wallet on a new device from the successor's new hot child (below), never {parent}'s same child"
    )
}

/// §5f item 8, AT42's form for `ms1@<i>`, `@<i>` or `signer@<i>` (and their
/// letter forms) when the seed is missing or has no carrier left (errata
/// E161).
pub fn at42_no_copy(letter: char) -> String {
    format!(
        "no plate or signer of {letter} that `mr` knows of is left to make a new copy from: look for one, and until you have it send nothing more to a shape that uses {letter}; if you find none, make a successor without {letter}"
    )
}

/// §5f item 8, AT42's form for `hot` on a card with a hot child but no hot
/// seat, when \<P\>'s seed is compromised or has no carrier left (errata
/// E160).
pub fn at42_hot_new_seed(parent: char) -> String {
    format!("set up a new hot wallet on a new device from a new seed, never {parent}'s same child")
}

/// §5f item 8, AT42's form for `root`.
pub const AT42_ROOT: &str = "keep the root plate as lost only if you saw it destroyed: then run again with `--destroyed root`, and act now";

/// §5f item 8, AT42's form for `mk1@<i>`, `card` or `journal`.
pub const AT42_NOTHING_MOVES: &str = "nothing moves; write it in the journal";

/// §5f item 8, the privacy form's \<exposed\> for `card` on a card without
/// the Pubkeys TLV.
pub const EXPOSED_CARD: &str = "the templates";

/// §5f item 8, the privacy form's \<exposed\> for `card` on a card carrying
/// the Pubkeys TLV.
pub const EXPOSED_CARD_PUBKEYS: &str =
    "the templates and every seat's xpub, so every address and balance";

/// §5f item 8, the privacy form's \<exposed\> for `mk1@<i>`.
pub fn exposed_mk1(i: u8) -> String {
    format!("seat @{i}'s xpub, and with a card every address and balance of the shapes that use it")
}

/// §5f item 8, the privacy form's \<exposed\> for `journal`.
pub const EXPOSED_JOURNAL: &str = "your kits and funds as you wrote them";

/// §5f item 8, the privacy form, in AT41's place when every plain item is
/// `mk1@<i>`, `card` or `journal`; `seats` the exposed seats joined as a
/// list, `None` for "none" (the sentence "Optionally …" then left out).
pub fn privacy(what: &str, exposed: &str, seats: Option<&str>) -> String {
    let head = format!(
        "This is privacy only: whoever holds {what} sees {exposed}; no key that spends is exposed."
    );
    match seats {
        Some(s) => format!(
            "{head} Optionally make a successor with new rounds for seats {s}: see `mr procedure a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen`"
        ),
        None => head,
    }
}

/// §5f *The triage*, item 9, AT45 (`date` YYYY-MM-DD, `ids` joined as a
/// list).
pub fn at45(i: u8, letter: char, date: &str, ids: &str) -> String {
    format!("COMPROMISED SEAT @{i} (letter {letter}) {date}: take no address from shapes {ids}")
}

/// §5f *The triage*, item 9, AT46's line for plain items: the clause "
/// seats \<list\> compromised;" left out for an empty \<list\> (`seats`
/// `None`; review r1 I-3), and "; shapes \<ids\> stopped" left out for an
/// empty \<ids\> (`ids` `None`; review r2 I-4).
pub fn at46_plain(what: &str, seats: Option<&str>, ids: Option<&str>) -> String {
    let mut s = format!(
        "journal: DATE: {what} reported missing or taken; treated as stolen (or: not treated as stolen, because REASON)"
    );
    if let Some(l) = seats {
        s.push_str(&format!("; seats {l} compromised"));
    }
    if let Some(i) = ids {
        s.push_str(&format!("; shapes {i} stopped"));
    }
    s
}

/// §5f *The triage*, item 11, AT49 (walk J-A5).
pub const AT49: &str = "Everything stored with a stolen item is suspect: name too, plain, every plate or signer that was at the same place. Never load a replacement seed on a signer that was there: set it aside, powered off, for inspection";

/// §5f *The triage*, item 12, AT51 (`what` every item's words, plain and
/// destroyed, joined as a list).
pub fn at51(what: &str) -> String {
    format!(
        "Was anything else stored with {what}? Name it too: plain if it is missing or may have been taken, with `--destroyed` if you know it was destroyed: `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card`, `journal`. Anything you do not name is assumed safe"
    )
}

// ---- step G: the destroyed items, carriers and gone seats (§5f *The triage*, items 5, 9 and 12) ----

/// §5f *The triage*: \<shape\>, "shape \<k\>" on a run given one card,
/// "shape \<k\> of card \<d\>" on a run given several (`digest` the card's
/// digest, `Some` on a run given several cards).
pub fn gone_shape(k: usize, digest: Option<&str>) -> String {
    match digest {
        Some(d) => format!("shape {k} of card {d}"),
        None => format!("shape {k}"),
    }
}

/// §5f *The triage*: an item's words in \<what\> (AT44, AT46's destroyed
/// form): `root` "the root plate", `@<i>` "seed \<L\>", `ms1@<i>` "the ms1
/// plate of \<L\>", `signer@<i>` "the signer holding \<L\>", `hot` "the hot
/// device", `mk1@<i>` "an mk1 plate of seat @\<i\>", `card` "a card copy",
/// `journal` "the journal"; `letter` the seed's letter (a seat item's, or a
/// letter item's own), read only by the seat and letter forms.
pub fn gone_item_words(item: &crate::lost::Item, letter: char) -> String {
    use crate::lost::Item;
    match item {
        Item::Root => "the root plate".to_owned(),
        Item::Seed(_) => format!("seed {letter}"),
        Item::Ms1(_) => format!("the ms1 plate of {letter}"),
        Item::Signer(_) => format!("the signer holding {letter}"),
        Item::Hot => "the hot device".to_owned(),
        Item::Mk1(i) => format!("an mk1 plate of seat @{i}"),
        Item::Card => "a card copy".to_owned(),
        Item::Journal => "the journal".to_owned(),
    }
}

/// §5f *The triage*, item 5, AT43: the until form of an absolute part on
/// the height axis, "height \<h\>" (thousands separators).
pub fn at43_until_height(h: i64) -> String {
    format!("height {}", crate::tip::fmt_int(i128::from(h)))
}

/// §5f item 5, AT43: the until form on the time axis, "time \<t\> (≈
/// \<date\>)" (\<t\> with thousands separators, \<date\> its UTC date).
pub fn at43_until_time(t: i64) -> String {
    format!(
        "time {} (≈ {})",
        crate::tip::fmt_int(i128::from(t)),
        crate::tip::format_date(t)
    )
}

/// §5f item 5, AT43: a relative part in blocks, "\<n\> blocks after each
/// deposit" (\<n\> bare, as TRACE's rows print it).
pub fn at43_after_blocks(n: i64) -> String {
    format!("{} after each deposit", blocks_wait_text(i128::from(n)))
}

/// §5f item 5, AT43: a relative time lock, "\<d\> days after each deposit"
/// (`v · 512 s` rounded down to days).
pub fn at43_after_days(d: i64) -> String {
    format!("{d} days after each deposit")
}

/// §5f item 5, AT43's first form: "\<shape\>: still spendable now by
/// \<letters\> (its \<path\> path)".
pub fn at43_now(shape: &str, letters: &str, path: &str) -> String {
    format!("{shape}: still spendable now by {letters} (its {path} path)")
}

/// §5f item 5, AT43: "\<shape\>: frozen until \<until\>, then spendable by
/// \<letters\> (its \<path\> path)" (`until` [`at43_until_height`] or
/// [`at43_until_time`]).
pub fn at43_frozen(shape: &str, until: &str, letters: &str, path: &str) -> String {
    format!("{shape}: frozen until {until}, then spendable by {letters} (its {path} path)")
}

/// §5f item 5, AT43: "\<shape\>: spendable by \<letters\> \<after\> (its
/// \<path\> path)" (`after` [`at43_after_blocks`] or [`at43_after_days`]).
pub fn at43_relative(shape: &str, letters: &str, after: &str, path: &str) -> String {
    format!("{shape}: spendable by {letters} {after} (its {path} path)")
}

/// §5f item 5, AT43, a path with both: "\<shape\>: frozen until \<until\>,
/// then spendable by \<letters\> \<after\> (its \<path\> path)".
pub fn at43_both(shape: &str, until: &str, letters: &str, after: &str, path: &str) -> String {
    format!("{shape}: frozen until {until}, then spendable by {letters} {after} (its {path} path)")
}

/// §5f item 5, AT43: "\<shape\>: never spendable again: its funds are lost".
pub fn at43_never(shape: &str) -> String {
    format!("{shape}: never spendable again: its funds are lost")
}

/// §5f *Paths* (errata E159): some slots of a shape, "\<shape\>, slot
/// \<s\>" or "\<shape\>, slots \<s\> and \<s\>" (`slots` ascending).
pub fn shape_slots(shape: &str, slots: &[usize]) -> String {
    match slots {
        [one] => format!("{shape}, slot {one}"),
        _ => format!("{shape}, slots {}", crate::seeds::and_list(slots)),
    }
}

/// §5f item 5, AT43 (errata E158): another opening of the surviving seats,
/// after the line of their first (`opening` from [`opening_text`]).
pub fn at43_also(shape: &str, opening: &str, letters: &str, path: &str) -> String {
    format!(
        "{shape}: also opens {opening}, by {letters} (its {path} path), for each deposit for which that comes sooner"
    )
}

/// "a missing copy of B or C is found", "missing copies of B and C are
/// found", or the two joined by "or" (errata E161): `sets` the smallest
/// sets of missing seeds, each seed's words, each of which is enough.
pub fn found_copies(sets: &[Vec<String>]) -> String {
    let one: Vec<&str> = sets
        .iter()
        .filter(|x| x.len() == 1)
        .map(|x| x[0].as_str())
        .collect();
    let several: Vec<String> = sets
        .iter()
        .filter(|x| x.len() > 1)
        .map(|x| crate::seeds::and_list(x))
        .collect();
    let mut out: Vec<String> = Vec::new();
    if let Some(list) = k_or_list(&one) {
        out.push(format!("a missing copy of {list} is found"));
    }
    if !several.is_empty() {
        out.push(format!(
            "missing copies of {} are found",
            several.join(", or of ")
        ));
    }
    out.join(" or ")
}

/// [`found_copies`] when the sets are too many to list: `all` every missing
/// seed's words.
pub fn enough_copies(all: &[String]) -> String {
    format!(
        "enough missing copies of {} are found",
        crate::seeds::and_list(all)
    )
}

/// §5f item 5, AT43 (errata E161): `line`, a first form's, on a shape that
/// missing copies would open otherwise once `found` ([`found_copies`]).
pub fn at43_unless(found: &str, line: &str) -> String {
    format!("unless {found}, {line}")
}

/// §5f item 5, AT43 (errata E161), in [`at43_never`]'s place when missing
/// copies would open the shape once `found` ([`found_copies`]); `one` when
/// `found` names one seed.
pub fn at43_never_unless(shape: &str, found: &str, one: bool) -> String {
    let them = if one { "it" } else { "them" };
    format!(
        "unless {found}, the seeds you have left can never spend {shape} again: look for {them} now, and send nothing more to {shape}"
    )
}

/// §5f item 5 (errata E161): how AT43 names the hot child as a missing
/// seed: `letter` its letter, `parent` its parent's.
pub fn hot_child_words(letter: char, parent: char) -> String {
    format!("{letter} ({parent}'s hot child)")
}

/// §5f item 5, AT43: "sweep \<shape\> now by its \<path\> path", for each
/// shape that printed the first form.
pub fn at43_sweep(shape: &str, path: &str) -> String {
    format!("sweep {shape} now by its {path} path")
}

/// §5f item 5, AT43: "then make a successor replacing seats \<list\>"
/// (`list` the seats, ascending, joined as a list; printed only when not
/// empty, review r1 I-3).
pub fn at43_successor(list: &str) -> String {
    format!("then make a successor replacing seats {list}")
}

/// §5f item 5, the counted-as-gone line's \<why\> for a root-made seed
/// whose own ms1 plate no `ms1@` item named (J3-OPEN Q4, option D).
pub fn gone_why_root(letter: char) -> String {
    format!(
        "its root plate and a signer holding it are destroyed, and `mr` cannot see whether a kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists {letter} does)"
    )
}

/// §5f item 5, the counted-as-gone line's \<why\> for any other seed.
pub const GONE_WHY_MS1: &str = "its ms1 plate and a signer holding it are destroyed";

/// §5f item 5, what follows \<why\> when the run was given no
/// `--root-letters` (review r1 I-6).
pub fn gone_why_root_letters(letter: char) -> String {
    format!(
        "; if a root made {letter}, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed"
    )
}

/// §5f item 5, the counted-as-gone line's \<rerun\>: "with `--held
/// <seat>` in place of `--held none`" when the run's `--held` is `none`,
/// else "adding `--held <seat>`" (`seat` "@\<i\>" or "@\<h\>").
pub fn gone_rerun(held_none: bool, seat: &str) -> String {
    if held_none {
        format!("with `--held {seat}` in place of `--held none`")
    } else {
        format!("adding `--held {seat}`")
    }
}

/// §5f item 5 (J3-OPEN Q4): a gone card seat of the positional card,
/// "seat @\<i\> (letter \<L\>): counted as gone: \<why\>; whoever still
/// holds \<L\>, on a signer or its own ms1 plate, runs this again
/// \<rerun\>, and \<L\> is not gone" (`why` with its `--root-letters`
/// clause when the run has one).
pub fn counted_as_gone(i: u8, letter: char, why: &str, rerun: &str) -> String {
    format!(
        "seat @{i} (letter {letter}): counted as gone: {why}; whoever still holds {letter}, on a signer or its own ms1 plate, runs this again {rerun}, and {letter} is not gone"
    )
}

/// §5f item 5, the counted-as-gone line's seat form (whole-diff s1 I-2),
/// printed in place of [`counted_as_gone`] when another card seat of the
/// positional card has letter \<L\> and `--held @<i>` would not hold it:
/// "seat @\<i\> (letter \<L\>): counted as gone: \<why\>; whoever still
/// holds seat @\<i\>'s own seed, on a signer or its own ms1 plate, runs
/// this again \<rerun\>, and seat @\<i\> is not gone (\<others\> also
/// \<has\> letter \<L\> but may hold another seed: holding that one does
/// not count)", `others` "@\<j\>" or "@\<j\> and @\<k\>" (one seat: "seat
/// @\<j\> also has", several: "seats … also have").
pub fn counted_as_gone_seat(
    i: u8,
    letter: char,
    why: &str,
    rerun: &str,
    others: &str,
    several: bool,
) -> String {
    let (seats, has) = if several {
        ("seats", "have")
    } else {
        ("seat", "has")
    };
    format!(
        "seat @{i} (letter {letter}): counted as gone: {why}; whoever still holds seat @{i}'s own seed, on a signer or its own ms1 plate, runs this again {rerun}, and seat @{i} is not gone ({seats} {others} also {has} letter {letter} but may hold another seed: holding that one does not count)"
    )
}

/// §5f item 5 (review r1 I-1): a gone hot seat, "seat @\<h\> (hot): counted
/// as gone: its parent \<P\>'s plates and a signer holding it, and the hot
/// device, are destroyed; whoever still holds the hot child's own ms1 plate
/// runs this again \<rerun\>, and the hot seat is not gone".
pub fn hot_counted_as_gone(h: u8, parent: char, rerun: &str) -> String {
    format!(
        "seat @{h} (hot): counted as gone: its parent {parent}'s plates and a signer holding it, and the hot device, are destroyed; whoever still holds the hot child's own ms1 plate runs this again {rerun}, and the hot seat is not gone"
    )
}

/// §5f item 5, the counted-as-missing line's \<why\> (errata E161), before
/// its `--root-letters` clause ([`gone_why_root_letters`]).
pub const MISSING_WHY: &str =
    "every plate of it and a signer holding it are named here as lost, stolen or destroyed";

/// [`MISSING_WHY`] for a root-made seed whose own ms1 plate no `ms1@` item
/// named.
pub fn missing_why_root(letter: char) -> String {
    format!(
        "its root plate and a signer holding it are named here as lost, stolen or destroyed, and `mr` cannot see whether a kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists {letter} does)"
    )
}

/// §5f item 5 (errata E161): a missing card seat of the positional card,
/// as [`counted_as_gone`].
pub fn counted_as_missing(i: u8, letter: char, why: &str, rerun: &str) -> String {
    format!(
        "seat @{i} (letter {letter}): counted as missing: {why}; whoever still holds {letter}, on a signer or its own ms1 plate, runs this again {rerun}, and {letter} is not missing"
    )
}

/// §5f item 5 (errata E161): [`counted_as_missing`]'s seat form, as
/// [`counted_as_gone_seat`].
pub fn counted_as_missing_seat(
    i: u8,
    letter: char,
    why: &str,
    rerun: &str,
    others: &str,
    several: bool,
) -> String {
    let (seats, has) = if several {
        ("seats", "have")
    } else {
        ("seat", "has")
    };
    format!(
        "seat @{i} (letter {letter}): counted as missing: {why}; whoever still holds seat @{i}'s own seed, on a signer or its own ms1 plate, runs this again {rerun}, and seat @{i} is not missing ({seats} {others} also {has} letter {letter} but may hold another seed: holding that one does not count)"
    )
}

/// §5f item 5 (errata E161): a missing hot seat, as
/// [`hot_counted_as_gone`].
pub fn hot_counted_as_missing(h: u8, parent: char, rerun: &str) -> String {
    format!(
        "seat @{h} (hot): counted as missing: every plate of its parent {parent}, a signer holding it, and the hot device are named here as lost, stolen or destroyed; whoever still holds the hot child's own ms1 plate runs this again {rerun}, and the hot seat is not missing"
    )
}

/// §5f item 5: a `--destroyed` item is given and no seat is gone or
/// missing.
pub const NO_SEAT_GONE: &str =
    "no seat is left without a plate or signer: every shape spends as before";

/// §5f item 5, AT44: under any `--destroyed` item (`what` the
/// `--destroyed` items' words, joined as a list).
pub fn at44(what: &str) -> String {
    format!(
        "`--destroyed`: if anyone could have reached {what} before it was destroyed, run again without `--destroyed`"
    )
}

/// §5f item 5, `--destroyed hot` when `@<h>` is not in \<R\> (`parent`
/// \<P\>, the hot entry's parent letter).
pub fn hot_gone_same_child(parent: char) -> String {
    format!(
        "the hot device is gone: set up the hot wallet again on a new device from {parent}'s same child"
    )
}

/// §5f item 5, `--destroyed hot` when `@<h>` is in \<R\> (review r1 I-2).
pub const HOT_GONE_SUCCESSOR: &str =
    "the hot device is gone: the successor's new hot child replaces it (below)";

/// §5f item 5, `--destroyed hot` on a card with a hot child but no hot seat,
/// when \<P\>'s seed is compromised or has no carrier left (errata E160).
pub fn hot_gone_new_seed(parent: char) -> String {
    format!(
        "the hot device is gone: set up a new hot wallet on a new device from a new seed, never {parent}'s same child"
    )
}

/// §5f item 5, `--destroyed mk1@<i>`.
pub fn mk1_gone(i: u8) -> String {
    format!("`mk1@{i}`: make a copy from another kit")
}

/// §5f item 5, `--destroyed card`.
pub const CARD_GONE: &str = "`card`: make a copy from another kit";

/// §5f item 5, `--destroyed journal`.
pub const JOURNAL_GONE: &str = "`journal`: rewrite it from your kit notes and cards";

/// §5f item 9, AT46's destroyed form: "journal: DATE: \<what\> destroyed;
/// seats \<list\> left only on signers" (`list` the seats, or "none"),
/// followed, when a seat is gone (`gone` `Some`), by "; seats \<list\> left
/// with no plate or signer", and, when one is missing (`missing` `Some`,
/// errata E161), by "; seats \<list\> with every copy lost, stolen or
/// destroyed".
pub fn at46_destroyed(what: &str, list: &str, gone: Option<&str>, missing: Option<&str>) -> String {
    let mut s = format!("journal: DATE: {what} destroyed; seats {list} left only on signers");
    if let Some(g) = gone {
        s.push_str(&format!("; seats {g} left with no plate or signer"));
    }
    if let Some(m) = missing {
        s.push_str(&format!(
            "; seats {m} with every copy lost, stolen or destroyed"
        ));
    }
    s
}

/// §5f item 12, AT50: a cold seat not named.
pub fn at50_safe(i: u8, letter: char) -> String {
    format!("seat @{i} (letter {letter}): assumed safe, since you did not name it")
}

/// §5f item 12, AT50: the hot seat not named.
pub fn at50_hot_safe(h: u8) -> String {
    format!("seat @{h} (hot): assumed safe, since you did not name it")
}

/// §5f item 12, AT50 (review r1 M5): no plate left, a seat it fills, other
/// than the hot seat, in `--held`.
pub fn at50_only_your_signer(letter: char) -> String {
    format!(
        "{letter} now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now"
    )
}

/// §5f item 12, AT50: no plate left, not held, a root-made seed whose own
/// ms1 plate no `ms1@` item named.
pub fn at50_holder_root(letter: char) -> String {
    format!(
        "{letter} now exists only on its holder's signer, unless their kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists {letter} does): tell them to engrave a plate now if not"
    )
}

/// §5f item 12, AT50: no plate left, not held, any other seed.
pub fn at50_holder(letter: char) -> String {
    format!("{letter} now exists only on its holder's signer: tell them to engrave a plate now")
}

/// §5f item 12, AT50: its `signer@` carrier destroyed, a plate left
/// (`source` [`AT50_SOURCE_ROOT`], with [`AT50_SOURCE_OWN_MS1`] after it
/// unless its own ms1 plate is destroyed, or [`at50_source_ms1`]).
pub fn at50_signer_gone(letter: char, source: &str) -> String {
    format!("{letter}'s signer is gone: restore a new signer from {source}")
}

/// §5f item 12, AT50's \<source\> for a root-made seed.
pub const AT50_SOURCE_ROOT: &str =
    "the root plate on the offline computer (see `mr procedure restoring-from-the-root-plate`)";

/// §5f item 12, what follows [`AT50_SOURCE_ROOT`] unless the seed's own ms1
/// plate is given with `--destroyed`.
pub const AT50_SOURCE_OWN_MS1: &str =
    ", or its own ms1 plate where a kit other than the creator's holds one";

/// §5f item 12, AT50's \<source\> for any other seed: "\<L\>'s ms1 plate".
pub fn at50_source_ms1(letter: char) -> String {
    format!("{letter}'s ms1 plate")
}

// ---- step S: AT47's lines (spec §5f *AT47, the successor command*) ----

/// §5f *AT47*, line 1.
pub const AT47_NEXT: &str = "next:";

/// §5f *AT47*, line 2: a live base card without the path convention.
pub const AT47_NO_PATH_CONVENTION: &str =
    "this card has no path convention: its successor is a full move, every seat at a new round";

/// §5f *AT47*, line 2a: line 3 or 4 prints and the run was given no
/// `--sibling` (J3-PLAN-OPEN Q7, C+; its mr1 and md1 clauses: J3 plan review
/// r1 `front` I-1).
pub const AT47_SIBLING_HINT: &str = "these letters leave out only what the cards given to this run name: if you have another mr1 card on these origin paths (one the command below takes as `--sibling`), run this again with each such mr1 card as `--sibling` before you make any seed; an md1 card names no letter: give it to the command below only";

/// §5f *AT47*, line 3: seat `i` of \<R\> but `@<h>`, its new `letter`
/// (AT16's one-letter form, §5d).
pub fn at47_seat(i: u8, letter: u8) -> String {
    format!("seat @{i}: {}", crate::chain_text::at16_one(letter))
}

/// §5f *AT47*, line 4 (H-N): the new parent seed's `letter` \<P'\>.
pub fn at47_new_parent(letter: u8) -> String {
    format!(
        "the hot seat's new parent seed, which fills no seat: {}; list it in your creator role",
        crate::chain_text::at16_one(letter)
    )
}

/// §5f *AT47*, line 5: when line 3 or 4 printed.
pub const AT47_LOAD: &str = "load each new seed's words on a clean signer (never one that was at the scene) that is new or empty, or whose own seed is backed up; `mr` never derives a cold seat's key from words";

/// §5f *AT47*, line 10: when the run was not given `--root-letters`
/// (FOLLOWUPS `mr-fold-j2-spec-r3-deferred-minors`, its design concern).
pub const AT47_ROOT_LETTERS_HINT: &str = "if a root made any seed of this set, add the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, after `--no-other-addenda` or the last `--card`: `create` then prints each root's move check, which runs before the card is engraved";

/// §5f *AT47*, *When no command can be printed*: chain-wide check 3 warned
/// at step 6 (FOLLOWUPS `mr-fold-j3-spec-carried`).
pub const AT47_CHECK3: &str = "this chain fails a chain-wide check (above): no successor can absorb it; start a new seed set, giving every card of this set as `--sibling`: see `mr procedure a-new-set-when-letters-run-out`";

/// §5f *AT47*, *When no command can be printed*: the positional card `d`
/// is an addendum of set `parent_set_id` whose base card is not given
/// (J3-OPEN Q6; review r1 I-4).
pub fn at47_addendum_alone(d: &str, parent_set_id: &str) -> String {
    format!(
        "card {d} is an addendum of set {parent_set_id}: a successor replaces its base card's seats too: give the base card and every other card of this set with `--card`, and run again for the successor's command"
    )
}

/// §5f *AT47*, *When no command can be printed*: card `d` on the live
/// base card's predecessor links names predecessor `p`, not given (§5d
/// step 4b, AT90; fold J Fable fix r1 I-1).
pub fn at47_retired_missing(d: &str, p: &str) -> String {
    format!(
        "card {d} replaced card {p}, which is not given: give card {p}, each addendum of it and every other card of this set with `--card`, and run again for the successor's command"
    )
}

// ---- step H: AT48, the older-epoch line and "E and S" ----

/// §5f *The triage, in this order* (its preamble): a shape as \<shape\>,
/// "shape \<k\>" on a run given one card, "shape \<k\> of card \<d\>" on a run
/// given several (`digest` the card's digest, 16 hex digits, `None` on a
/// run given one card).
pub fn h_shape(k: usize, digest: Option<&str>) -> String {
    match digest {
        None => format!("shape {k}"),
        Some(d) => format!("shape {k} of card {d}"),
    }
}

/// §5f *Paths*, a relative part's words: "\<n\> blocks" (n without
/// separators, as §5f's texts write it) or "\<d\> days" (`v · 512 s` rounded
/// down to days, with exact seconds below one day).
pub fn h_relative(rel: crate::lost::Rel) -> String {
    match rel {
        crate::lost::Rel::Blocks(n) => blocks_wait_text(i128::from(n)),
        crate::lost::Rel::Time { units, days: 0 } if units > 0 => {
            format!("{} seconds", i128::from(units) * 512)
        }
        crate::lost::Rel::Time { days, .. } => format!("{days} days"),
    }
}

/// §5f *AT48* and *Paths* (the older-epoch line): the `mr member` command
/// both print, without its backticks: "mr member \<c's strings\> --network
/// \<net\> --shape \<k\> --epoch E --slot S --for-spend [--compromised]
/// --height H --time T --seeds - --keys KIT_PLATES
/// KIT_SEAT_CHECKS \<chain cards\>", \<c's strings\> bare, `--shape <k>` only
/// when `shape` is `Some` (a card with two or more shapes), \<chain cards\>
/// `--card <strings>` for each card of `chain`, in order (each as one flag
/// value, `chain_text::card_value`).
pub fn h_member_command(
    strings: &[String],
    net: &str,
    shape: Option<usize>,
    compromised: bool,
    chain: &[Vec<String>],
) -> String {
    let shape = shape.map_or(String::new(), |k| format!("--shape {k} "));
    let comp = if compromised { " --compromised" } else { "" };
    let mut cmd = format!(
        "mr member {} --network {net} {shape}--epoch E --slot S --for-spend{comp} --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS",
        strings.join(" ")
    );
    for c in chain {
        cmd.push_str(" --card ");
        cmd.push_str(&crate::chain_text::card_value(c));
    }
    cmd
}

/// §5f *AT48*: \<how\>, the `mr member` command in full
/// ([`h_member_command`]'s), on the first line of a shape that has one.
pub fn at48_command(command: &str) -> String {
    format!("`{command}` (at its seeds prompt, THEIR_SEEDS)")
}

/// §5f *AT48* (errata E159): \<how\> on a later line of the same shape.
pub fn at48_command_above(shape: &str) -> String {
    format!("the `mr member` command above for {shape}")
}

/// §5f *AT48* (errata E162): \<U\>'s opening on the shape is now; `how`
/// [`at48_command`]'s or [`at48_command_above`]'s, as in every form below.
pub fn at48_now(shape: &str, path: &str, how: &str) -> String {
    format!(
        "you can sweep {shape} now with the seeds you hold, by its {path} path: sweep with {how}."
    )
}

/// §5f *AT48* (errata E158): the clause for another opening of \<U\>, with
/// its leading space (`opening` from [`opening_text`]).
pub fn at48_also(path: &str, opening: &str) -> String {
    format!(
        " Its {path} path also opens to you {opening}, for each deposit for which that comes sooner."
    )
}

/// §5f *AT48* (errata E162): the shape's command, when only a "With
/// \<letters\>" clause needs it.
pub fn at48_with_command(shape: &str, how: &str) -> String {
    format!("to sweep {shape} with them: run {how}")
}

/// [`at48_with_command`] for a runner who holds no seat of the card
/// (`command` [`h_member_command`]'s): without `--seeds -`.
pub fn at48_with_command_no_seed(shape: &str, command: &str) -> String {
    format!(
        "to sweep {shape} with them: run `{}`",
        command.replacen("--seeds - ", "", 1)
    )
}

/// §5f *AT48*, the first form (\<U\>'s opening on the shape is now to old
/// deposits): `age` is "\<n\> blocks" or "\<d\> days" ([`h_relative`]).
pub fn at48_old_deposits(shape: &str, age: &str, path: &str, how: &str) -> String {
    format!(
        "you can sweep every deposit to {shape} older than {age} now with the seeds you hold, by its {path} path, and each younger deposit once it is {age} old: sweep with {how}."
    )
}

/// §5f *AT48*, the second form's sentence.
pub fn at48_cannot(shape: &str) -> String {
    format!("you cannot sweep {shape} now with the seeds you hold.")
}

/// §5f *AT48*, the second form's clause when \<U\> has an opening on the
/// shape (`opening` from [`opening_text`]), with its leading space.
pub fn at48_opens(path: &str, opening: &str, how: &str) -> String {
    format!(" Its {path} path opens to you {opening}; then sweep it with {how}.")
}

/// §5f *AT48*, the "With \<letters\>" clause, with its leading space: "sweep
/// all of it now" on the first form (`all`), "sweep it now" on the second.
pub fn at48_with(letters: &str, path: &str, all: bool) -> String {
    let what = if all { "all of it" } else { "it" };
    format!(
        " With {letters} as well (from their holders or the estate), you can sweep {what} now by its {path} path."
    )
}

/// §5f *AT48*, the second form's clause when neither other clause printed,
/// with its leading space.
pub const AT48_NO_PATH: &str =
    " No path of it opens to the seeds you hold: tell the holders of its seats.";

/// §5f *Paths*, the older-epoch line (review r1 I-5; review r2 I-2, I-3;
/// J3-OPEN-R3 Q1, option B): `command` [`h_member_command`]'s, with
/// `--compromised` when the shape of the line it follows is compromised.
pub fn older_epoch_line(command: &str) -> String {
    format!(
        "a deposit at another epoch may open sooner (it may be open now) or later: run `{command}` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
    )
}

/// §5f *AT48*, the "E and S" line, after the first line that printed the
/// `mr member` command (the older-epoch line included; review r2 I-2;
/// review r3 I-4).
pub const E_AND_S: &str = "E and S: the epoch and slot of a member that holds funds (`mr export` with every card of this set finds them); THEIR_SEEDS your seeds, each its words or its ms1 plate on one line (for the hot seat: its parent's, or the hot child's own ms1 plate); a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds; KIT_PLATES an mk1 plate (one quoted value each) for every seat whose seed is not in THEIR_SEEDS: your kit holds one for each seat whose seed your role does not list, and for a seat whose seed you no longer hold, any kit whose role does not list its letter holds one; leave `--keys` out when THEIR_SEEDS fill every seat; KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag; H and T the tip's `blocks` and `mediantime` from your node's `bitcoin-cli getblockchaininfo` when you run it; sweep what is in a shape of the sweep order only to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names, never to a card this run names in its sweep order";

// ---- step K: the kit lines AT72, AT52 and AT73 ----

/// §5f *Kit notes*, AT72: in each kit whose role is `creator`, on a card
/// whose kit notes print AT53.
pub const AT72: &str = "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card";

/// The creator's yearly move (spec §5f *Kit notes*): a fixed line on paper,
/// no reminder. `net` is the card's network, `shapes` how many shapes it has.
pub fn yearly_move(net: crate::Network, shapes: usize) -> String {
    let (shape, each) = if shapes > 1 {
        (
            " --shape K",
            format!("once for each shape K from 0 to {} ", shapes - 1),
        )
    } else {
        ("", String::new())
    };
    format!(
        "Yearly: move your coins before an heir or a co-signer can spend them without you; `mr` does not remind you. Run `mr current MR1_CARD{shape} --network {net} --height H --time T --lead 2y` {each}with this card, until a successor card replaces it (an addendum does not: its own kit notes have this line where it needs one); H and T are the tip's `blocks` and `mediantime` from `bitcoin-cli getblockchaininfo`. Send every coin of this card at an older epoch than the one it names to a new address of that epoch (`mr address`). Where it says that a path opens so many blocks or days after each deposit, send each coin to a new address before half of that time has passed"
    )
}

/// §5f *Kit notes*, AT52: in each kit whose role is `cosigner`; `creator`
/// the first `creator` role's name, `heirs` each `heir` role's name in
/// `--role` order (none: the second sentence is left out).
pub fn at52(creator: &str, heirs: &[&str]) -> String {
    let first = format!(
        "If any plate or signer of yours is lost or stolen, tell {creator} the same day, even if you rarely sign."
    );
    match k_or_list(heirs) {
        None => first,
        Some(h) => format!("{first} If you cannot reach {creator}, tell {h}"),
    }
}

/// §5f *Kit notes*, AT73: in every kit; `creator` as in [`at52`].
pub fn at73(creator: &str) -> String {
    format!(
        "{creator}'s journal is kept with {creator}'s kit notes and a card copy. If something is lost or stolen, read its first page"
    )
}

/// §5f *Kit notes*, AT52's \<heir\>: the names joined as a list (§5d) with
/// "or" in place of "and" ("Bob or Carol", "Bob, Carol or Dan"); `None`
/// when there is none.
fn k_or_list(names: &[&str]) -> Option<String> {
    match names {
        [] => None,
        [one] => Some((*one).to_owned()),
        [init @ .., last] => Some(format!("{} or {last}", init.join(", "))),
    }
}

#[test]
fn subday_relative_delay_keeps_exact_seconds() {
    use crate::lost::Rel;
    let lock = Rel::Time { units: 96, days: 0 };
    // BIP68 measures each unit in 512 seconds.
    assert_eq!(rel_text(&lock), "49152 seconds after each deposit");
    assert_eq!(
        spend_old("shape 0", &lock),
        "every deposit to shape 0 older than 49152 seconds"
    );
    assert_eq!(h_relative(lock), "49152 seconds");
}
