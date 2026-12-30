//! `mr lost-or-stolen` (spec §5f *`mr lost-or-stolen`*, *What `mr
//! lost-or-stolen` checks, in order*, *The triage, in this order*; fold J
//! slice J3): a stateless triage verb. It reads the cards it is given and
//! prints what to do; it writes nothing and refuses nothing because of the
//! urge. Steps 1 to 7 refuse; step 8, the triage, prints (`triage.rs`, each
//! later item in `verdict.rs`, `gone.rs`, `succ.rs` and `sweep.rs`, a shape
//! read slot by slot in `slots.rs`).

use std::collections::BTreeSet;

use mr_codec::Network;
use mr_codec::card::Card;
use mr_codec::chain::{Chain, ChainError};
use mr_codec::header::{AccountSeed, BundleEntry, CardLink, Child, ChildLength};
use mr_codec::lost::{Held, Item, Place, SeatRef};
use mr_codec::lost_text;

use crate::common::{Failure, Report};

mod gone;
mod slots;
mod succ;
mod sweep;
mod triage;
mod verdict;

/// `mr lost-or-stolen`'s arguments (spec §5f *Invocation*). Nothing is
/// clap-`required` but the tip: step 2 answers a run with no card and no
/// item, and every value after `--held` is `--held`'s.
#[derive(clap::Args, Debug)]
pub struct LostOrStolenArgs {
    /// The card's strings and the ITEMs (spec §5f *Invocation*, *ITEMs*);
    /// its help line is `help`'s text.
    #[arg(
        value_name = "mr1 strings and ITEMs",
        help = "The card's mr1 strings, in the order of its chunks, and the ITEMs, in any order: root, hot, card, journal, @<i>, ms1@<i>, signer@<i>, mk1@<i> (<i> a card seat number), or the hot seat's parent by its letter as @<L>, ms1@<L> or signer@<L>"
    )]
    pub values: Vec<String>,
    #[command(flatten)]
    pub chain: crate::common::ChainArgs,
    /// An item you know was destroyed (one ITEM per flag; repeat the flag
    /// for each). Name an item lost, stolen, compromised or of unknown fate
    /// plain, without this flag.
    #[arg(long, value_name = "ITEM", action = clap::ArgAction::Append, num_args = 1)]
    pub destroyed: Vec<String>,
    /// `--root-letters` (spec §5f *`--root-letters <value>`*; W-14 stage
    /// 1): repeatable, one value per flag, as `create` takes them; its help
    /// line is `help`'s text.
    #[arg(long, value_name = "[N:]L,…", value_parser = mr_codec::chain_text::parse_root_letters, help = mr_codec::lost_text::ROOT_LETTERS_HELP)]
    pub root_letters: Vec<(Option<usize>, BTreeSet<u8>)>,
    /// `--grown` (spec §5f *`--grown none`*; W-14 stage 1): taken, and it
    /// changes nothing; its help line is `help`'s text.
    #[arg(long, value_name = "none", value_parser = mr_codec::chain_text::parse_grown, help = mr_codec::chain_text::GROWN_HELP)]
    pub grown: Vec<mr_codec::chain_text::GrownValue>,
    /// A card of another set of yours on these origin paths (one card per
    /// value, as `--card`; repeat for each): the successor command's new
    /// letters are then fresh of it too, as `create --sibling` requires.
    /// It is not a card of this chain and is not analysed.
    #[arg(long, value_name = "mr1", value_parser = crate::common::CardString { mr1_only: true, md1: false })]
    pub sibling: Vec<String>,
    /// `--held` (spec §5f *`--held`*); its help line is `help`'s text.
    #[arg(
        long,
        value_name = "seats",
        num_args = 1..,
        action = clap::ArgAction::Append,
        help = "The seats whose seeds you hold now, as a plate or on a signer of yours (@<i>,@<j>, seats of the positional card; the hot seat: its device, its own ms1 plate, or its parent seed), or none. A root's plate that you still have, with its passphrase if it has one, counts as a plate of every seed that root made. Reads every value up to the next flag, and may be repeated"
    )]
    pub held: Vec<String>,
    /// The tip's block height (`blocks` in your node's `bitcoin-cli
    /// getblockchaininfo`); no tip check runs.
    #[arg(long, value_name = "H", value_parser = crate::common::parse_height)]
    pub height: u32,
    /// The tip's median time past, unix seconds (`mediantime` in your
    /// node's `bitcoin-cli getblockchaininfo`).
    #[arg(long, value_name = "T", value_parser = crate::common::parse_time)]
    pub time: u32,
}

/// One run, once steps 1 to 7 have passed: what the triage reads (spec
/// §5f *What it computes*). Steps O, G, S, H, K and P read the fields this
/// step does not.
pub(crate) struct Run {
    /// Every card given: the positional card first, then each `--card`, in
    /// the order given.
    pub(crate) cards: Vec<Card>,
    /// Each card's strings as given (the positional card's in the order
    /// given, each `--card` value split at each `mr1`).
    pub(crate) strings: Vec<Vec<String>>,
    /// The chain of `cards` (step 6).
    pub(crate) chain: Chain,
    /// The plain items, in the order given, each once.
    pub(crate) plain: Vec<Item>,
    /// The `--destroyed` items, in the order given, each once.
    pub(crate) destroyed: Vec<Item>,
    /// `--held`, merged over every value and flag.
    pub(crate) held: Held,
    /// `--root-letters`' values, read together (W-14 stage 1; `None` when
    /// not given): every rule of the triage reads their union, part 1b one
    /// value per value.
    pub(crate) root_letters: Option<mr_codec::chain_text::RootLetters>,
    /// Each `--sibling` card, in the order given (read for its letters
    /// only: AT47's letters step; J3-PLAN-OPEN Q7, C+).
    pub(crate) siblings: Vec<Card>,
    /// The tip (`--height`, `--time`).
    pub(crate) tip: mr_codec::eval::Tip,
    /// The run's network (the global `--network`).
    pub(crate) network: Network,
    /// AT7's text, unprefixed, when step 6 warned it.
    pub(crate) at7: Option<String>,
    /// Whether step 6 warned chain-wide check 3.
    pub(crate) check3: bool,
    /// What `mr_codec::lost::analyse` computed from [`Run::input`], once,
    /// after the checks.
    pub(crate) analysis: mr_codec::lost::Analysis,
}

impl Run {
    /// The codec's view of this run (`mr_codec::lost::analyse`'s input).
    pub(crate) fn input(&self) -> mr_codec::lost::Input<'_> {
        mr_codec::lost::Input {
            cards: &self.cards,
            chain: &self.chain,
            plain: &self.plain,
            destroyed: &self.destroyed,
            held: &self.held,
            root_letters: self.root_letters.as_ref(),
            tip: self.tip,
        }
    }
}

/// The triage's stdout lines, as each item of *The triage, in this order*
/// adds them, and what an earlier item printed that a later one reads.
#[derive(Default)]
pub(crate) struct Out {
    /// The lines, in order.
    pub(crate) lines: Vec<String>,
    /// Whether the older-epoch line has printed (once per run).
    pub(crate) older_epoch_printed: bool,
    /// Whether a `mr member` command has printed (AT48's "E and S" line
    /// follows the first).
    pub(crate) member_command_printed: bool,
    /// Whether AT48's "E and S" line has printed (once per run).
    pub(crate) e_and_s_printed: bool,
}

impl Out {
    /// Adds a line.
    pub(crate) fn push(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }
}

/// What step 2 reads from the positional values and the flags.
struct Values {
    /// The positional values whose first three characters are `mr1`
    /// (either case), in the order given.
    strings: Vec<String>,
    /// The plain items, in the order given, each once.
    plain: Vec<Item>,
    /// The `--destroyed` items, in the order given, each once.
    destroyed: Vec<Item>,
    /// `--held`, `None` when the flag is absent (step 4 refuses).
    held: Option<Held>,
}

/// Whether `s`'s first three characters are `mr1`, either case (spec §5f
/// *Invocation*).
fn is_mr1(s: &str) -> bool {
    s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("mr1"))
}

/// One `--held` value (spec §5f *`--held`*): `Some(None)` for `none`,
/// `Some(Some(seats))` for `@<i>,@<j>…` (each `@` and a seat number as
/// `Item::parse` reads one), `None` for anything else.
fn held_value(v: &str) -> Option<Option<BTreeSet<u8>>> {
    if v == "none" {
        return Some(None);
    }
    let mut seats = BTreeSet::new();
    for part in v.split(',') {
        match Item::parse(part) {
            Some(Item::Seed(SeatRef::Seat(i))) => {
                seats.insert(i);
            }
            _ => return None,
        }
    }
    Some(Some(seats))
}

/// `items` each once, in the order given (an item given twice in one form
/// counts once).
fn once(items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

/// Step 2 (spec §5f step 2; J3-OPEN Q5): the positional values and
/// `--held`'s, in the spec's order; `Err` the usage refusal's text.
fn step2(a: &LostOrStolenArgs) -> Result<Values, String> {
    let read: Vec<Option<Option<BTreeSet<u8>>>> = a.held.iter().map(|v| held_value(v)).collect();
    if let Some(at) = read.iter().position(Option::is_none) {
        return Err(lost_text::held_value(at + 1));
    }
    if a.held.len() > 1 && read.iter().any(|r| matches!(r, Some(None))) {
        return Err(lost_text::HELD_NONE_ALONE.to_owned());
    }
    let strings: Vec<String> = a.values.iter().filter(|v| is_mr1(v)).cloned().collect();
    if strings.is_empty() {
        return Err(lost_text::NO_CARD.to_owned());
    }
    // Every ITEM, plain items first, then `--destroyed` values, each in
    // the order given (plan step V, decision V-D4).
    let plain_text: Vec<&String> = a.values.iter().filter(|v| !is_mr1(v)).collect();
    let mut plain = Vec::new();
    let at = plain_text
        .iter()
        .copied()
        .enumerate()
        .map(|(k, v)| (lost_text::ItemPos::Plain(k + 1), v))
        .chain(
            a.destroyed
                .iter()
                .enumerate()
                .map(|(k, v)| (lost_text::ItemPos::Destroyed(k + 1), v)),
        );
    for (pos, v) in at {
        if Item::parse(v).is_none() {
            return Err(lost_text::not_an_item(pos));
        }
    }
    for v in &plain_text {
        plain.extend(Item::parse(v));
    }
    let destroyed: Vec<Item> = a.destroyed.iter().filter_map(|v| Item::parse(v)).collect();
    for d in &destroyed {
        match d {
            Item::Seed(SeatRef::Seat(i)) => return Err(lost_text::at35_seat(*i)),
            Item::Seed(SeatRef::Letter(l)) => {
                return Err(lost_text::at35_letter(char::from(b'A' + l)));
            }
            _ => {}
        }
    }
    let (plain, destroyed) = (once(plain), once(destroyed));
    if let Some(both) = plain.iter().find(|i| destroyed.contains(i)) {
        return Err(lost_text::both_forms(&both.text()));
    }
    if plain.is_empty() && destroyed.is_empty() {
        return Err(lost_text::NO_ITEM.to_owned());
    }
    let held = if a.held.is_empty() {
        None
    } else if read.iter().any(|r| matches!(r, Some(None))) {
        Some(Held::None)
    } else {
        Some(Held::Seats(
            read.into_iter().flatten().flatten().flatten().collect(),
        ))
    };
    Ok(Values {
        strings,
        plain,
        destroyed,
        held,
    })
}

/// A card's hot entry (spec §3 *Bundle list*): its parent's letter and the
/// child, from the card's bundle list (the first child entry, as
/// `mr_codec::chain::hot_seat` reads it).
fn hot_entry(c: &Card) -> Option<(u8, Child)> {
    c.header.bundle.iter().flatten().find_map(|e| match e {
        BundleEntry::Account {
            seed:
                AccountSeed::Letter {
                    letter,
                    child: Some(ch),
                },
            ..
        } => Some((*letter, *ch)),
        _ => None,
    })
}

/// The card whose hot seat and hot entry are the positional card's (spec
/// §5f *Seats and seeds of an ITEM*): the positional card, or, for an
/// addendum, its own base card (`lost::own_base_of`; J3 plan review r1 L
/// I-1), else its live base card, when that card is given (`base` the
/// chain's `live_base_of(0)`).
fn hot_card(cards: &[Card], base: Option<usize>) -> Option<usize> {
    if cards[0].header.is_addendum() {
        mr_codec::lost::own_base_of(cards, 0).or(base)
    } else {
        Some(0)
    }
}

/// The positional card's hot seat `@<h>` and hot entry, read from
/// [`hot_card`].
fn positional_hot(cards: &[Card], base: Option<usize>) -> Option<(u8, u8, Child)> {
    let c = &cards[hot_card(cards, base)?];
    let h = mr_codec::chain::hot_seat(c)?;
    let (parent, child) = hot_entry(c)?;
    Some((h, parent, child))
}

/// A letter as a capital.
fn letter(l: u8) -> char {
    mr_codec::header::letter_char(l)
}

/// The card seats of `c`, ascending, joined as a list ("@0, @1 and @2").
fn seat_list(c: &Card) -> String {
    let v: Vec<String> = (0..c.seat_letters.len()).map(|i| format!("@{i}")).collect();
    mr_codec::seeds::and_list(&v)
}

/// Step 4's AT33 (spec §5f step 4): the positional card's seats, each as
/// "`@<i> letter <L>`", the hot seat as "`@<h> hot (…)`".
fn at33(cards: &[Card]) -> String {
    let base = if cards[0].header.is_addendum() {
        Chain::read_all(cards).live_base_of(0)
    } else {
        Some(0)
    };
    let h = positional_hot(cards, base).map(|(h, _, _)| h);
    let seats: Vec<String> = cards[0]
        .seat_letters
        .iter()
        .enumerate()
        .map(|(i, &l)| {
            let i = i as u8;
            if Some(i) == h {
                lost_text::at33_hot_seat(i)
            } else {
                lost_text::at33_cold_seat(i, letter(l))
            }
        })
        .collect();
    lost_text::at33(&mr_codec::seeds::and_list(&seats))
}

/// "`<P>/<len>/<j>`" of a hot entry.
fn child_text(parent: u8, child: &Child) -> String {
    let len = match child.length {
        ChildLength::Words12 => 12,
        ChildLength::Words24 => 24,
    };
    format!("{}/{len}/{}", letter(parent), child.index)
}

/// The live chain's letter of card seat `i` (spec §5f *The live chain's
/// seats*): the letter the live base card `live` gives it, or, for a seat
/// a live addendum given added, that addendum's.
fn live_letter(cards: &[Card], chain: &Chain, live: usize, i: u8) -> Option<u8> {
    let addenda = (0..cards.len()).filter(|&a| {
        cards[a].header.is_addendum()
            && chain.dup_of(a).is_none()
            && !chain.is_retired(a)
            && chain.live_base_of(a) == Some(live)
    });
    std::iter::once(live)
        .chain(addenda)
        .find_map(|c| cards[c].seat_letters.get(usize::from(i)).copied())
}

/// The retired-card warnings (spec §5f *The chain*; review r2 I-1, r3
/// I-1): when the positional card is retired, one line per seat ITEM and
/// `--held` seat whose letter on the live chain differs, and the `hot`
/// line, in step 7's order; `r.warn` adds "warning: ".
fn retired_warnings(cards: &[Card], chain: &Chain, v: &Values, held: &Held, r: &mut Report) {
    if !chain.is_retired(0) {
        older_warnings(cards, chain, v, held, r);
        return;
    }
    let Some(live) = chain.live_base_of(0) else {
        return;
    };
    let d = cards[0].digest().to_hex();
    let live_d = cards[live].digest().to_hex();
    let seat_line = |item: &str, i: u8| -> Option<String> {
        let mine = *cards[0].seat_letters.get(usize::from(i))?;
        let now = live_letter(cards, chain, live, i)?;
        (mine != now)
            .then(|| lost_text::retired_seat(&d, item, i, letter(mine), letter(now), &live_d))
    };
    for it in v.plain.iter().chain(v.destroyed.iter()) {
        let line = match it {
            Item::Seed(SeatRef::Seat(i))
            | Item::Ms1(SeatRef::Seat(i))
            | Item::Signer(SeatRef::Seat(i)) => seat_line(&it.text(), *i),
            Item::Hot => {
                let mine = positional_hot(cards, chain.live_base_of(0));
                let now = mr_codec::chain::hot_seat(&cards[live])
                    .and_then(|h| hot_entry(&cards[live]).map(|e| (h, e)));
                match (mine, now) {
                    (Some((_, p, c)), Some((_, (lp, lc))))
                        if (p, c.length, c.index) != (lp, lc.length, lc.index) =>
                    {
                        Some(lost_text::retired_hot(
                            &d,
                            &child_text(p, &c),
                            letter(c.child_letter),
                            &child_text(lp, &lc),
                            letter(lc.child_letter),
                            &live_d,
                        ))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(l) = line {
            r.warn(l);
        }
    }
    if let Held::Seats(seats) = held {
        for &i in seats {
            if let Some(l) = seat_line(&format!("--held @{i}"), i) {
                r.warn(l);
            }
        }
    }
}

/// The retired cards given, for the texts of a positional card that is not
/// retired; none when it is.
fn older_cards<'a>(cards: &'a [Card], chain: &Chain) -> Vec<&'a Card> {
    if chain.is_retired(0) {
        return Vec::new();
    }
    (1..cards.len())
        .filter(|&c| chain.is_retired(c) && chain.dup_of(c).is_none())
        .map(|c| &cards[c])
        .collect()
}

/// The letter of seat `i` on an addendum given that is not retired, and its
/// place, when the positional card is not retired either.
fn live_addendum_seat(cards: &[Card], chain: &Chain, i: u8) -> Option<(u8, usize)> {
    if chain.is_retired(0) {
        return None;
    }
    (1..cards.len())
        .filter(|&c| {
            cards[c].header.is_addendum() && !chain.is_retired(c) && chain.dup_of(c).is_none()
        })
        .find_map(|c| Some((*cards[c].seat_letters.get(usize::from(i))?, c)))
}

/// Each letter but `now` that a card of `older` has at seat `i`, with the
/// digest of the first that has it.
fn older_letters(older: &[&Card], i: u8, now: Option<u8>) -> Vec<(char, String)> {
    let mut seen: Vec<u8> = now.into_iter().collect();
    let mut out = Vec::new();
    for c in older {
        if let Some(&l) = c.seat_letters.get(usize::from(i)) {
            if !seen.contains(&l) {
                seen.push(l);
                out.push((letter(l), c.digest().to_hex()));
            }
        }
    }
    out
}

/// Each hot child but `now` (parent letter, child) at a hot seat of a card of
/// `older`: its text, its letter and the digest of the first that has it.
fn older_children(older: &[&Card], now: Option<(u8, Child)>) -> Vec<(String, char, String)> {
    let key = |(p, c): (u8, Child)| (p, c.length, c.index);
    let mut seen: Vec<_> = now.map(key).into_iter().collect();
    let mut out = Vec::new();
    for c in older {
        let old = mr_codec::chain::hot_seat(c).and_then(|_| hot_entry(c));
        if let Some((p, x)) = old.filter(|o| !seen.contains(&key(*o))) {
            seen.push(key((p, x)));
            out.push((
                child_text(p, &x),
                letter(x.child_letter),
                c.digest().to_hex(),
            ));
        }
    }
    out
}

/// The other direction (spec §5f *The chain*): the positional card is not
/// retired, and a retired card given has another seed at a seat that an item
/// or `--held` names, or another hot child. One line per item and per other
/// letter or child, the first retired card in the order given that has it.
fn older_warnings(cards: &[Card], chain: &Chain, v: &Values, held: &Held, r: &mut Report) {
    let older = older_cards(cards, chain);
    let seat_lines = |item: &str, i: u8| -> Vec<String> {
        let Some(&now) = cards[0].seat_letters.get(usize::from(i)) else {
            return Vec::new();
        };
        older_letters(&older, i, Some(now))
            .iter()
            .map(|(old, d)| lost_text::older_seat(item, i, letter(now), *old, d))
            .collect()
    };
    let hot_lines = || -> Vec<String> {
        let Some((_, p, now)) = positional_hot(cards, chain.live_base_of(0)) else {
            return Vec::new();
        };
        older_children(&older, Some((p, now)))
            .iter()
            .map(|(old, x, d)| {
                lost_text::older_hot(&child_text(p, &now), letter(now.child_letter), old, *x, d)
            })
            .collect()
    };
    for it in v.plain.iter().chain(v.destroyed.iter()) {
        let lines = match it {
            Item::Seed(SeatRef::Seat(i))
            | Item::Ms1(SeatRef::Seat(i))
            | Item::Signer(SeatRef::Seat(i)) => seat_lines(&it.text(), *i),
            Item::Hot => hot_lines(),
            _ => Vec::new(),
        };
        for l in lines {
            r.warn(l);
        }
    }
    if let Held::Seats(seats) = held {
        for &i in seats {
            for l in seat_lines(&format!("--held @{i}"), i) {
                r.warn(l);
            }
        }
    }
}

/// `text`, then each of `more` as a sentence of its own.
fn ended(text: String, more: impl Iterator<Item = String>) -> String {
    more.fold(text, |t, m| t + "." + &m)
}

/// Step 7 (spec §5f step 7): the items against the positional card, in
/// the order given (plain items, then `--destroyed` items, then `--held`
/// seats ascending, then `--root-letters`), the addendum refusal first;
/// `Some` the refusal's text (exit 2).
fn step7(
    cards: &[Card],
    chain: &Chain,
    v: &Values,
    held: &Held,
    root_letters: Option<&mr_codec::chain_text::RootLetters>,
) -> Option<String> {
    let c0 = &cards[0];
    let d = c0.digest().to_hex();
    let n = c0.seat_letters.len();
    let items: Vec<&Item> = v.plain.iter().chain(v.destroyed.iter()).collect();
    if let Some(CardLink::Addendum {
        parent_set_id,
        n_new,
        ..
    }) = c0.header.link
    {
        if chain.live_base_of(0).is_none() {
            let new = n.saturating_sub(usize::from(n_new))..n;
            let needs_base = |it: &Item| match it {
                Item::Mk1(_) | Item::Card | Item::Journal => false,
                Item::Seed(SeatRef::Seat(i))
                | Item::Ms1(SeatRef::Seat(i))
                | Item::Signer(SeatRef::Seat(i)) => !new.contains(&usize::from(*i)),
                _ => true,
            };
            if let Some(it) = items.iter().find(|it| needs_base(it)) {
                let parent = bitcoin::hex::DisplayHex::to_lower_hex_string(&parent_set_id[..]);
                return Some(lost_text::addendum_alone(&it.text(), &d, &parent));
            }
        }
    }
    let hot = positional_hot(cards, chain.live_base_of(0));
    let h = hot.map(|(h, _, _)| h);
    let child = mr_codec::lost::positional_child(cards, chain);
    // A seat that the card, not retired, does not have: an addendum given
    // that has it, and what it was on the replaced cards (spec §5f *The
    // chain*).
    let no_seat = |item: &str, i: u8| {
        let here = live_addendum_seat(cards, chain, i);
        let was = older_letters(&older_cards(cards, chain), i, here.map(|(l, _)| l));
        let here = here
            .map(|(l, c)| lost_text::on_addendum_seat(i, letter(l), &cards[c].digest().to_hex()));
        ended(
            lost_text::no_such_seat(item, &d, i, &seat_list(c0)),
            here.into_iter()
                .chain(was.iter().map(|(l, d)| lost_text::on_older_seat(i, *l, d))),
        )
    };
    for it in &items {
        let text = it.text();
        match it {
            Item::Hot if h.is_none() && child.is_none() => {
                let was = older_children(&older_cards(cards, chain), None);
                return Some(ended(
                    lost_text::AT79.to_owned(),
                    was.iter()
                        .map(|(o, x, d)| lost_text::on_older_hot("the hot child", o, *x, d)),
                ));
            }
            Item::Seed(SeatRef::Seat(i))
            | Item::Ms1(SeatRef::Seat(i))
            | Item::Signer(SeatRef::Seat(i)) => {
                if usize::from(*i) >= n {
                    return Some(no_seat(&text, *i));
                }
                if Some(*i) == h {
                    return Some(lost_text::hot_seat_item(&text, *i));
                }
            }
            Item::Seed(SeatRef::Letter(l))
            | Item::Ms1(SeatRef::Letter(l))
            | Item::Signer(SeatRef::Letter(l)) => {
                let cold = (0..n).find(|&i| Some(i as u8) != h && c0.seat_letters[i] == *l);
                if let Some(i) = cold {
                    return Some(lost_text::at86_cold_seat(&text, letter(*l), i as u8));
                }
                match hot {
                    Some((h, _, c)) if c.child_letter == *l => {
                        return Some(lost_text::at86_hot_child(&text, letter(*l), h));
                    }
                    Some((_, p, _)) if p == *l => {}
                    _ => {
                        return Some(at86_other(cards, chain, it, *l));
                    }
                }
            }
            // An `mk1@<i>` item naming no card seat (J3-PLAN-OPEN Q2, B).
            Item::Mk1(i) if usize::from(*i) >= n => return Some(no_seat(&text, *i)),
            _ => {}
        }
    }
    if let Held::Seats(seats) = held {
        if let Some(&i) = seats.iter().find(|&&i| usize::from(i) >= n) {
            return Some(no_seat(&format!("@{i}"), i));
        }
    }
    if let Some(rl) = root_letters.map(mr_codec::chain_text::RootLetters::union) {
        let have: BTreeSet<u8> = cards
            .iter()
            .flat_map(|c| c.seat_letters.iter().copied())
            .collect();
        if let Some(&l) = rl.iter().find(|l| !have.contains(l)) {
            let list: Vec<char> = have.iter().map(|&x| letter(x)).collect();
            return Some(lost_text::at87(
                letter(l),
                &mr_codec::seeds::and_list(&list),
            ));
        }
    }
    None
}

/// AT86 for an item `it` whose letter `l` the positional card has nowhere
/// (spec §5f step 7, errata E160): another card given on which it is a
/// seat's; else the wallets the cards list of its seed, or the plain form,
/// each with a note when a replaced card is not given.
fn at86_other(cards: &[Card], chain: &Chain, it: &Item, l: u8) -> String {
    let text = it.text();
    if let Some((c, place)) = mr_codec::lost::elsewhere(cards, chain, l) {
        let name = match place {
            Place::Cold(i) => match it {
                Item::Ms1(_) => Item::Ms1(SeatRef::Seat(i)).text(),
                Item::Signer(_) => Item::Signer(SeatRef::Seat(i)).text(),
                _ => Item::Seed(SeatRef::Seat(i)).text(),
            },
            Place::Hot(_) => Item::Hot.text(),
            Place::HotParent(_) => text.clone(),
        };
        return lost_text::at86_elsewhere(
            &text,
            letter(l),
            &lost_text::at86_place(place),
            &cards[c].digest().to_hex(),
            &name,
        );
    }
    let listed = mr_codec::lost::listed_of(cards, chain, l);
    let mut out = if listed.is_empty() {
        lost_text::at86_no_seat(&text, letter(l))
    } else {
        lost_text::at86_listed(&text, letter(l), &listed)
    };
    if let Some((c, p)) = mr_codec::lost::replaced_not_given(cards, chain) {
        out.push_str(&lost_text::at86_replaced(
            letter(l),
            &cards[c].digest().to_hex(),
            &bitcoin::hex::DisplayHex::to_lower_hex_string(&p[..]),
        ));
    }
    out
}

/// Runs `mr lost-or-stolen` (spec §5f): steps 1 (clap) to 7, then the
/// triage on stdout, exit 0.
pub fn run(a: &LostOrStolenArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    // Between the parser and step 2 (W-14 stage 1, spec §11.1 Build impact
    // (6)): refusals 1 to 4 of the `--root-letters` values read together,
    // then the repeated `--grown` refusal, each usage (§5f step 1; §5e).
    let root_letters =
        mr_codec::chain_text::root_letters(&a.root_letters).map_err(Failure::invalid)?;
    if a.grown.len() > 1 {
        return Err(Failure::usage(mr_codec::chain_text::GROWN_TWICE));
    }
    // Step 2: the positional values and `--held`'s (usage).
    let v = match step2(a) {
        Ok(v) => v,
        Err(text) => return Err(Failure::invalid(text)),
    };
    // Step 3: every card, the positional card then each `--card`, as
    // `decode` and `member --for-spend` read them (exit 2).
    let cards = crate::common::read_chain_cards(&v.strings, &a.chain.card, network)?;
    // Step 3, each `--sibling` value (spec §5f *`--sibling`*): read as a
    // `--card` value is, "sibling <k>: " in place of "card <n>: ".
    let siblings: Vec<Card> = a
        .sibling
        .iter()
        .enumerate()
        .map(|(k, x)| {
            crate::common::read_card(&crate::common::card_value_strings(x), network).map_err(
                |mut f| {
                    f.message = format!("sibling {}: {}", k + 1, f.message);
                    f
                },
            )
        })
        .collect::<Result<_, _>>()?;
    // Step 4: `--held` absent (AT33, usage).
    let Some(held) = v.held.clone() else {
        return Err(Failure::usage(at33(&cards)));
    };
    // Step 5: `root` named without `--root-letters` (AT34, usage).
    let root_named = v
        .plain
        .iter()
        .chain(v.destroyed.iter())
        .any(|i| *i == Item::Root);
    if root_named && root_letters.is_none() {
        return Err(Failure::usage(lost_text::AT34));
    }
    // Step 6: the chain, as `member --for-spend` reads it: the not-linked
    // refusal (exit 2); AT7, AT74 and the chain-wide checks as warnings;
    // then the positional card's own warnings, as `decode` prints them,
    // and the retired-card warnings.
    let chain = crate::common::chain_checks(&cards, crate::common::ChainUse::Warn, r)?;
    for w in &cards[0].warnings {
        r.warn(w.to_string());
    }
    retired_warnings(&cards, &chain, &v, &held, r);
    // Step 7: the items against the positional card (exit 2).
    if let Some(text) = step7(&cards, &chain, &v, &held, root_letters.as_ref()) {
        return Err(Failure::invalid(text));
    }
    // Step 8: the triage.
    let at7 = chain.warnings().iter().find_map(|w| match w {
        ChainError::TwoSuccessors { .. } => Some(w.to_string()),
        _ => None,
    });
    let check3 = chain
        .warnings()
        .iter()
        .any(|w| matches!(w, ChainError::NewSeatsStart { .. }));
    let mut strings = vec![v.strings.clone()];
    strings.extend(
        a.chain
            .card
            .iter()
            .map(|x| crate::common::card_value_strings(x)),
    );
    let tip = mr_codec::eval::Tip {
        height: i64::from(a.height),
        time: i64::from(a.time),
    };
    let analysis = mr_codec::lost::analyse(&mr_codec::lost::Input {
        cards: &cards,
        chain: &chain,
        plain: &v.plain,
        destroyed: &v.destroyed,
        held: &held,
        root_letters: root_letters.as_ref(),
        tip,
    });
    let run = Run {
        cards,
        strings,
        chain,
        plain: v.plain,
        destroyed: v.destroyed,
        held,
        root_letters,
        siblings,
        tip,
        network,
        at7,
        check3,
        analysis,
    };
    for l in triage::lines(&run) {
        r.line(l);
    }
    Ok(crate::exit_codes::SUCCESS)
}
