//! Fold J, slice J1: every text a J1 run prints (spec §5d), as pure
//! functions; no "mr: " and no "warning: " in front.

// ---- steps W and C: the chain's texts (section WC) -------------------------

/// The not-linked refusal, a later card (spec §5d *Not linked*, L20966):
/// `names` is "card \<pred digest\>" or "set \<parent set id\>".
pub fn not_linked_names(card: &str, names: &str) -> String {
    format!(
        "card {card} names {names}, which was not given: give every card of this set with `--card`; if you did, it is not a later card of this set: ask the sender"
    )
}

/// The not-linked refusal, a first card (spec §5d *Not linked*, L20970).
pub fn not_linked_first(card: &str) -> String {
    format!("card {card} names no card given: it is not a later card of this set; ask the sender")
}

/// AT7 (spec §5d *Two successors of one card*, L20997).
pub fn at7(pred: &str, first: &str, second: &str) -> String {
    format!(
        "two successors of card {pred}: {first} and {second}; a set has one live chain: give only the cards of this set's chain, and ask the creator which successor is live"
    )
}

/// AT74, x > y (spec §5d *The contiguity check*, L21037-21040).
pub fn at74_gap(x: u16, card: &str, y: u16) -> String {
    format!(
        "σ_base {x} of card {card} is not the chain's next slot {y}: a card of this set using slots {y} … {} was not given: give every card of this set with `--card`; if you have none more, ask the sender",
        x - 1
    )
}

/// AT74, x < y (spec §5d *The contiguity check*, L21040-21043); without
/// its last clause (`remedy` false) in a room successor run (L21050).
pub fn at74_overlap(x: u16, card: &str, y: u16, other: &str, remedy: bool) -> String {
    let mut t = format!(
        "σ_base {x} of card {card} is not the chain's next slot {y}: its slots overlap card {other}'s: two addenda were each made without the other; keep both cards, since either may hold funds"
    );
    if remedy {
        t.push_str("; a room successor (`--supersedes … --room`) given every card moves both");
    }
    t
}

/// Chain-wide check 1 (spec §5d *Chain-wide checks*, L21067).
pub fn chain_shapes(n: usize) -> String {
    format!("this chain has {n} shapes: a chain holds at most 8")
}

/// Chain-wide check 2 (L21069).
pub fn chain_seats(n: usize) -> String {
    format!("this chain has {n} card seats: a chain holds at most 32")
}

/// Chain-wide check 3 (L21071-21075), with the room-successor ending of
/// J1 Q8 (L21053-21056) when `room_successor`.
pub fn new_seats_start(card: &str, first: u8, next: u8, room_successor: bool) -> String {
    let mut t =
        format!("card {card}'s new seats start at @{first}, but this chain's next seat is @{next}");
    if room_successor {
        t.push_str("; a room successor cannot absorb both: start a new seed set, giving every card of this set as `--sibling`");
    }
    t
}

/// Chain-wide check 4 (L21076-21078).
pub fn hot_seat_two_cards(seat: u8, j: usize, card: &str, k: usize, other: &str) -> String {
    format!(
        "seat @{seat}, the hot seat, is in shape {j} of card {card} and in shape {k} of card {other}: the hot seat is in one shape of a chain"
    )
}

/// Chain-wide check 5 (L21079-21081).
pub fn same_shape(j: usize, card: &str, k: usize, other: &str) -> String {
    format!(
        "shape {j} of card {card} and shape {k} of card {other} are the same shape: a chain holds each shape once"
    )
}

/// Chain-wide check 6, an entry in one shape only (L21082-21086); `kind`
/// is "Fingerprints" or "Pubkeys".
pub fn tlv_missing(seat: u8, kind: &str, j: usize, card: &str, k: usize, other: &str) -> String {
    format!(
        "malformed: seat @{seat}'s {kind} entry is in shape {j} of card {card} but not in shape {k} of card {other}"
    )
}

/// Chain-wide check 6, two unequal entries (L21086-21088).
pub fn tlv_differs(seat: u8, kind: &str, j: usize, card: &str, k: usize, other: &str) -> String {
    format!(
        "malformed: seat @{seat}'s {kind} entry differs between shape {j} of card {card} and shape {k} of card {other}"
    )
}

/// Chain-wide check 7 (L21089-21096): `what` is "seat @\<i\>'s letter",
/// "seat @\<i\>'s round", "the purpose number", "S_total" or "the horizon".
pub fn repeats(card: &str, what: &str, its: &str, other: &str, value: &str) -> String {
    format!("card {card} repeats {what} differently: {its} where card {other} has {value}")
}

/// AT1 (spec §5d *The room signal*, L20928-20930).
pub fn at1(room: u16, set_id: &str) -> String {
    format!(
        "this set may have addenda: {room} slots of room are free; an addendum card, if one exists, names set {set_id}; keep every card of this set together in every kit and give each to `mr` with `--card`"
    )
}

/// AT2 (L20931-20933).
pub fn at2(room: u16, parent_set_id: &str) -> String {
    format!(
        "this set may have more addenda: {room} slots of room are free; an additional addendum card, if one exists, names set {parent_set_id}; keep every card of this set together in every kit and give each to `mr` with `--card`"
    )
}

/// AT8 (spec §5d *Reports*, L21130).
pub fn at8(k: usize, id: &str, card: &str) -> String {
    format!("shape {k} (id {id}): carried over, same addresses as card {card}")
}

/// AT9 (L21131).
pub fn at9(k: usize, id: &str, j: usize, card: &str) -> String {
    format!("shape {k} (id {id}): replaces shape {j} of card {card}: sweep its funds")
}

/// AT9's dropped form (L21132-21133).
pub fn at9_dropped(j: usize, id: &str, card: &str) -> String {
    format!(
        "shape {j} (id {id}) of card {card}: dropped by this card: sweep its funds into a shape of this card"
    )
}

/// AT9's new form (L21134-21135).
pub fn at9_new(k: usize, id: &str) -> String {
    format!("shape {k} (id {id}): new on this card")
}

/// A carry-over shape whose first chain slot no chain shape given has
/// (spec §5d *Which kind a reader sees*, L21160-21162).
pub fn at9_not_given(k: usize, id: &str) -> String {
    format!("shape {k} (id {id}): its chain card was not given")
}

/// AT10: an addendum read without its parent card, whose plates name a
/// wallet but none of the addendum's.
pub const AT10: &str = "no plate names this addendum's wallets: the plates were made for the parent card; give the parent card with --card, and with --keys the mk1 plate of each new seat as well, your own new seat's too, and no record of a seat whose plate you give: the older plates name the older card";

/// The sentence every check line of a later card ends with: which plate
/// names the new card's wallets.
pub const NEW_SEAT_PLATES: &str = "Give the mk1 plate of each new seat that this card's kit sheet lists as well, your own seat's too, and no record of a seat whose plate you give: the older plates name the older card";

/// [`NEW_SEAT_PLATES`] as the end of a line that `chain` cards were given
/// for: ". Give …"; nothing on a first card.
pub fn new_seat_plates(chain: &[Vec<String>]) -> String {
    if chain.is_empty() {
        String::new()
    } else {
        format!(". {NEW_SEAT_PLATES}")
    }
}

/// The note of a later card's kit that gets the mk1 plate of a new seat its
/// own seed fills: which line is its, why, and where to keep it.
pub fn own_new_seat_note(seat: u8) -> String {
    format!(
        "this kit also gets the mk1 plate of its own new seat @{seat}, made with the line \"kit mk1 plate for seat @{seat}\": the older plates name the older card, and this one names this card. Give it with this kit's other mk1 plates, and no record of that seat, in every check of this card; a plate made with `--untied` in its place fails that check. Never store it with its own seed's ms1 plate"
    )
}

// ---- Section A+S: `create --addendum-to` and `create --supersedes` ----
// Spec line numbers are at `53113fef` (`design/SPEC_refugium_mr1.md`).
// Every function returns the text as printed, without "mr: " or
// "warning: " (the CLI adds them).

use crate::header::letter_char;

/// A card's strings as one flag's value (spec §5d L20325-20328): bare for
/// a one-string card, else every string in one double-quoted value,
/// separated by spaces.
pub fn card_value(strings: &[String]) -> String {
    match strings {
        [one] => one.clone(),
        _ => format!("\"{}\"", strings.join(" ")),
    }
}

/// `<chain cards>` (spec §5d L21329-21332): `--card <strings>` for each
/// card the `create` run was given (its `--addendum-to` or `--supersedes`
/// card, then each `--card`, in that order), one space between them.
pub fn chain_cards(cards: &[Vec<String>]) -> String {
    cards
        .iter()
        .map(|c| format!("--card {}", card_value(c)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// `--shape <k> ` as printed: only on a card with two or more shapes (spec
/// §5d L20324-20325), with its trailing space.
fn shape_flag(shape: Option<usize>) -> String {
    shape.map_or_else(String::new, |k| format!("--shape {k} "))
}

/// AT4 (spec §5d L21303-21327): per shape of a new addendum or successor,
/// in place of an address. `shape` is `Some(k)` on a card with two or more
/// shapes; `hot_path` is the hot seat's path on the new card, filled,
/// when shape \<k\> uses the hot seat (`None` drops `"HOT_RECORD"`, its
/// clause and the hot child's ms1 plate clause). `fingerprints` is whether
/// the new card carries the Fingerprints TLV: a card without it prints
/// spec section 18 item 10 (g)'s sentence "this card carries no
/// fingerprints" (the seats whose fingerprint the card declares are no
/// longer listed).
pub fn at4(
    card_strings: &[String],
    net: &str,
    shape: Option<usize>,
    d: &str,
    hot_path: Option<&str>,
    chain_cards_given: &[Vec<String>],
    fingerprints: bool,
) -> String {
    let (record, hot_ms1, hot_clause) = match hot_path {
        Some(p) => (
            "\"HOT_RECORD\" ",
            ", the hot child's own ms1 plate among them where this kit holds it",
            format!(
                "HOT_RECORD the `[fingerprint/path]xpub` record the hot device exports at {p}, "
            ),
        ),
        None => ("", "", String::new()),
    };
    let card = card_strings.join(" ");
    let chain = chain_cards(chain_cards_given);
    let nofp = if fingerprints {
        ""
    } else {
        "; this card carries no fingerprints, so only a `--seat-check` value or a device record checks that passphrase here: where this kit's notes give no `--seat-check` value, add \"SEAT=RECORD\" to `--keys` for each seat that seed fills, SEAT the seat (`@0`, `@1`, …) and RECORD the device record this kit keeps for that seat, never a new export (a seed and a record that give different keys are refused), and where this kit keeps no such record, take no address here with that seed"
    };
    format!(
        "no address is printed for this card yet. Once every holder has told you that `mr verify --digest {d}` passed at their kit (mailing the card is not enough), take addresses with `mr address {card} --network {net} {}--epoch E --slot S --index I --seeds - --keys KIT_PLATES {record}KIT_SEAT_CHECKS --kits-updated {d} --height H --time T {chain}` (at its seeds prompt, KIT_SEEDS), E and S from `mr current`, I the next unused index, KIT_SEEDS this kit's seeds (words or ms1 plates, one seed per line{hot_ms1}), KIT_PLATES this kit's mk1 plates, {hot_clause}and KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag, leaving `--seeds -` out when KIT_SEEDS is empty (this kit holds no seed) and `--keys` out when it holds no plate and no record; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds{nofp}; H and T are the tip's block height and median time past when you run it (`blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`){}",
        shape_flag(shape),
        new_seat_plates(chain_cards_given),
    )
}

/// AT5 (spec §5d L21335-21362): the registration command for shape \<k\>
/// (always named in the lead) and seat @\<i\> (letter \<L\>). `shape_flag_k`
/// is `Some(k)` on a card with two or more shapes; `hot` when shape \<k\>
/// uses the hot seat (its two clauses). `fingerprints` is as AT4 takes it:
/// spec section 18 item 10 (h)'s sentence "this card carries no
/// fingerprints" is printed only when it is false.
#[allow(clippy::too_many_arguments)]
pub fn at5(
    k: usize,
    seat: u8,
    letter: u8,
    card_strings: &[String],
    net: &str,
    shape_flag_k: Option<usize>,
    hot: bool,
    chain_cards_given: &[Vec<String>],
    fingerprints: bool,
) -> String {
    let card = card_strings.join(" ");
    let chain = chain_cards(chain_cards_given);
    let nofp = if fingerprints {
        String::new()
    } else {
        format!(
            "; this card carries no fingerprints, so only a `--seat-check` value checks that passphrase here (`mr member --for-spend` takes no record and refuses no unconfirmed seed): where this kit's notes give no `--seat-check` value, first run `mr verify {card} --network {net} {chain}` with this command's `--seeds`, passphrase flags, `--keys` and `--seat-check` values, and \"SEAT=RECORD\" added to `--keys` for each seat this command's seeds fill that they leave unconfirmed, SEAT the seat (`@0`, `@1`, …) and RECORD the device record this kit keeps for that seat, never a new export; it must end with \"verify: passed\", or with \"verify: passed, but not everything you gave was compared\" or a line that begins \"verify: passed, but seat\" or \"verify: passed, but no plate, record or seed was compared\" (a seat whose key that run did not compare: before you register, check its key as that line says), where no line above says \"in no shape of this card\" of a seat you added a record for (add none for such a seat; a seed and a record that give different keys are refused); then add `--seat-check SEAT=sc:X` to this command for each such seat, X from that run's \"record K → seat SEAT, sc:X\" line, kept nowhere; where this kit keeps no such record, register no policy here with that seed"
        )
    };
    let hot_ms1 = if hot {
        ", the hot child's own ms1 plate among them where this kit holds it"
    } else {
        ""
    };
    format!(
        "to sign for shape {k} with the signer holding seat @{seat} (letter {}), register its policy: `mr member {} --network {net} {}--epoch 0 --slot 0 --for-spend --as policy --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS {}` (at its seeds prompt, KIT_SEEDS), KIT_SEEDS this kit's seeds (words or ms1 plates, one seed per line{hot_ms1}), KIT_PLATES this kit's mk1 plates (one quoted value each) and KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag, leaving `--seeds -` out when no seed is given and `--keys` out when no mk1 plate is given; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds{nofp}; for another member, ask the creator for its `--epoch` and `--slot`. Registering to sign needs no `--kits-updated`{}",
        letter_char(letter),
        card,
        shape_flag(shape_flag_k),
        chain,
        new_seat_plates(chain_cards_given),
    )
}

/// The order of an addition (spec §5d L21567-21577): three lines, \<set id\>
/// and \<d\> the new addendum's, \<net\> the run's network.
pub fn order_of_an_addition(set_id: &str, d: &str, net: &str) -> [String; 3] {
    [
        "1. Engrave this addendum and mint its new seats' plates (an ms1 plate for each new seed, mk1 plates as the kit sheets above list).".to_owned(),
        format!("2. Put this addendum and its plates in every kit. At each kit, run `mr verify MR1_CARD --network {net} --digest {d}`, MR1_CARD the kit's copy of this addendum's strings, and `mr verify` with that kit's seeds and plates (its new seats' plates too, as the kit sheets above list them: the older plates name the older card) and `--card` for every other card of this set, add the kit's lines for set {set_id} (its set id, card digest and `--seat-check {set_id}:@<i>=…` lines, as the kit sheets above give them), and write the date in your journal."),
        format!("3. Only then take addresses from this addendum, with `--kits-updated {d}`. The parent's funds are not touched."),
    ]
}

/// The order of a successor (spec §5d L21578-21599): five lines, \<set id\>
/// and \<d\> the new successor's, \<old set id\> its predecessor's, \<net\>
/// the run's network.
pub fn order_of_a_successor(set_id: &str, d: &str, old_set_id: &str, net: &str) -> [String; 5] {
    [
        "1. Engrave this successor. Mint plates only for its changed seats, and the plates a kit new to this set needs, as the kit sheets above list.".to_owned(),
        format!("2. Put this successor and its new plates in every kit. At each kit, run `mr verify MR1_CARD --network {net} --digest {d}`, MR1_CARD the kit's copy of this successor's strings, and `mr verify` with that kit's seeds and plates (its new seats' plates too, as the kit sheets above list them: the older plates name the older card) and `--card` for every other card of this set, make the kit's lines for set {set_id} its current ones (its set id, card digest and `--seat-check {set_id}:@<i>=…` lines, as the kit sheets above give them), and write the date in your journal."),
        format!("3. Only then take addresses from this successor, with `--kits-updated {d}`, and sweep every funded member of each shape this card reports as swept or dropped into the shape of this card that replaces it (or, for a dropped shape, a shape of this card), taking the destinations from `mr address` on this card. Carried shapes are not swept."),
        format!("4. Keep set {old_set_id}'s card, its addenda and their plates (a replaced seed's plates included) in every kit, labelled as below, until `mr export` with every card of this set finds nothing in their swept or dropped shapes: a carried shape's funds are this card's, and the old card finds them too."),
        format!("5. Until step 2 holds, a migration (§7a) of a swept shape stays inside set {old_set_id}, never moving into this card. That is for a routine change only: if a seed of set {old_set_id} may be in other hands, do not wait for step 2 and move nothing inside set {old_set_id}: sweep at once, as `mr procedure a-seed-plate-or-signer-is-stolen` step 3 says."),
    ]
}

/// AT14 (spec §5d L21600-21602): the label for the old cards and plates.
pub fn at14(old_set_id: &str, d: &str) -> String {
    format!(
        "old set {old_set_id}, replaced by {d}: take no address from it; keep until `mr export` with the whole chain finds nothing in its swept or dropped shapes"
    )
}

/// The `create` flag a chain run names: `--addendum-to` or `--supersedes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainFlag {
    /// `--addendum-to`.
    AddendumTo,
    /// `--supersedes`.
    Supersedes,
}

impl ChainFlag {
    /// The flag as printed, without backticks.
    pub fn flag(self) -> &'static str {
        match self {
            ChainFlag::AddendumTo => "--addendum-to",
            ChainFlag::Supersedes => "--supersedes",
        }
    }
}

/// AT6's `create` form for a retired card (spec §5d L21015-21021): \<d\>
/// the retired card's digest, \<d'\> the live base card's.
pub fn at6_create_retired(flag: ChainFlag, d: &str, d_live: &str) -> String {
    format!(
        "card {d} is retired: successor {d_live} replaces it; give `{}` the live card {d_live}, and {d} with `--card`, then `--no-other-retired-cards` once every retired card of its chain is given with `--card`",
        flag.flag()
    )
}

/// AT6's `create` form for an addendum (spec §5d L21022-21027).
pub fn at6_create_addendum(flag: ChainFlag, d: &str, parent_set_id: &str) -> String {
    match flag {
        ChainFlag::Supersedes => format!(
            "card {d} is an addendum of set {parent_set_id}: a successor replaces the base card; give `--supersedes` that set's live card, and this card with `--card`"
        ),
        ChainFlag::AddendumTo => format!(
            "card {d} is an addendum of set {parent_set_id}: an addendum names the base card; give `--addendum-to` that set's live card, and this card with `--card`"
        ),
    }
}

/// Step 4's first text (spec §5d L21868-21871), usage: no addendum given
/// with `--card` and no `--no-other-addenda`.
pub fn addenda_answer_needed(flag: ChainFlag, d: &str) -> String {
    format!(
        "`{}` needs every addendum of card {d} with `--card`, or `--no-other-addenda` when it has none",
        flag.flag()
    )
}

/// Step 4's second text (spec §5d L21873-21875), usage.
pub fn no_other_addenda_with_addendum(d_addendum: &str, d: &str) -> String {
    format!(
        "`--no-other-addenda`: card {d_addendum} given with `--card` is an addendum of card {d}: drop `--no-other-addenda`"
    )
}

/// Step 4b's first text (spec §5d *What `create` checks*, step 4b;
/// plan-owned erratum, Fable whole-diff fold J create I-1), usage: card
/// `<d>`, the live base card, is a successor and no `--no-other-retired-cards`.
pub fn retired_cards_answer_needed(flag: ChainFlag, d: &str) -> String {
    format!(
        "`{}`: card {d} replaced an earlier card, so this run needs every retired card of its chain with `--card` (each card it replaced, directly or through other successors, and each addendum of those), then `--no-other-retired-cards`: fresh letters and the rounds of new seats are read from every card of the chain",
        flag.flag()
    )
}

/// AT90 (spec §5d *What `create` checks*, step 4b; plan-owned erratum,
/// Fable whole-diff fold J create I-1): card `<d>` names card `<p>` as its
/// predecessor and no card given is `<p>`.
pub fn at90(d: &str, p: &str) -> String {
    format!(
        "card {d} replaced card {p}, which is not given: give card {p} with `--card`, and each addendum of it; `--no-other-retired-cards` says every retired card of this chain is given"
    )
}

/// AT16's list form (spec §5d L21404-21409): every fresh letter,
/// ascending, each with its BIP-39 English word range.
pub fn at16_list(fresh: &[u8]) -> String {
    let items: Vec<String> = fresh
        .iter()
        .map(|&l| {
            let (first, last) = crate::seeds::block_bounds(l);
            format!("{} = words {first} … {last}", letter_char(l))
        })
        .collect();
    format!(
        "free letters: {}. Choose word 1 from a free letter's words, and dice or pills for the rest",
        items.join("; ")
    )
}

/// AT16's one-letter form (spec §5d L21409-21411). J1 prints no one-letter
/// form (AT15 is followed by the list form); J2 does.
pub fn at16_one(letter: u8) -> String {
    let (first, last) = crate::seeds::block_bounds(letter);
    let l = letter_char(letter);
    format!(
        "fresh letter {l}: choose word 1 from {l}'s words ({first} … {last}), and dice or pills for the rest"
    )
}

/// AT15's first form (spec §5d L21393-21396), followed by AT16's list
/// form: a seat's letter that a card given to the run names.
pub fn at15_seat(letter: u8, seat: u8, d: &str, fresh: &[u8]) -> String {
    let head = format!(
        "seed letter {} at seat @{seat} is already used by card {d} given to this run: a letter is never reused within a chain while its plates are kept.",
        letter_char(letter)
    );
    if fresh.is_empty() {
        return format!(
            "{head} No letter is left for seat @{seat}: the other new seeds of this run take the last free ones.{AT17_WAY_OUT}"
        );
    }
    format!(
        "{head} Make a new seed at a free letter. {}",
        at16_list(fresh)
    )
}

/// AT15's second form (spec §5d L21397-21402): `--replace @<h>`, the hot
/// parent fills no seat, and `--hot-child` names a used letter other
/// than \<P\>.
pub fn at15_hot_parent(letter: u8, d: &str, fresh: &[u8]) -> String {
    format!(
        "seed letter {}, the hot child's new parent's, is already used by card {d} given to this run: a letter is never reused within a chain while its plates are kept. Make a new seed at a free letter. {}",
        letter_char(letter),
        at16_list(fresh)
    )
}

/// What AT17's first sentence is for (spec §5d L21419-21424).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoLetterFor {
    /// "seat @\<i\>".
    Seat(u8),
    /// "the hot seat's new parent seed".
    HotParent,
    /// "the hot seat's new child" (J1 plan Q6 = C, owner ruling 2026-10-15,
    /// and plan review r1 STOP 3: `--replace @\<h\>` and no letter is fresh,
    /// so no child of any parent can take a letter).
    HotChild,
}

/// AT17's first sentence alone (spec §5d L21415-21425): no letter is
/// fresh. `used` ascending.
pub fn at17_first(what: NoLetterFor, used: &[u8]) -> String {
    let what = match what {
        NoLetterFor::Seat(i) => format!("seat @{i}"),
        NoLetterFor::HotParent => "the hot seat's new parent seed".to_owned(),
        NoLetterFor::HotChild => "the hot seat's new child".to_owned(),
    };
    at17_sentence(&what, used)
}

/// AT17's first sentence for \<what\> as printed (spec §5d *Fresh
/// letters*; §5e *AT21*, *Letters short*'s "for \<what\>" form).
fn at17_sentence(what: &str, used: &[u8]) -> String {
    let letters: Vec<char> = used.iter().map(|&l| letter_char(l)).collect();
    format!(
        "no letter is free for {what}: a set has 16 letters (A to P), and the cards of this set's chain have used {}, retired seats included; a used letter stays used while its plates are kept.",
        crate::seeds::and_list(&letters)
    )
}

/// AT18's first sentence, slots (spec §5d L21924-21925).
pub fn at18_slots(need: u16, left: u16) -> String {
    format!("no room for this addendum: its shapes need {need} slots and this set has {left} left.")
}

/// AT18's first sentence, 8 shapes (spec §5d L21925-21926).
pub const AT18_EIGHT_SHAPES: &str =
    "no room for this addendum: this set's chain has 8 shapes, the most one chain holds.";

/// AT30 (spec §5d L21928-21930).
pub const AT30: &str = "the card this one follows carries fingerprints: later cards keep them (`mr child` checks nothing without them); drop `--no-fingerprints`";

/// The Pubkeys mismatch (spec §5d L21943-21948): \<d\> the first card given
/// that carries the entry, \<path\> the seat's path on the new card.
pub fn pubkeys_mismatch(seat: u8, d: &str, letter: u8, path: &str) -> String {
    format!(
        "seat @{seat}: this key is not the xpub card {d} carries for seat @{seat}: give that seat no `--keys` (`mr` takes the card's), or its key from seed {}'s signer at {path}",
        letter_char(letter)
    )
}

/// AT76 (spec §5d L21553-21558): `letter` `None` for a `--replace` seat
/// whose letter nothing in the run names.
pub fn at76(seat: u8, letter: Option<u8>, path: &str) -> String {
    match letter {
        Some(l) => format!(
            "seat @{seat} (letter {}): export its key at {path}",
            letter_char(l)
        ),
        None => format!("seat @{seat}: export its key at {path}"),
    }
}

/// AT77, a privacy replacement (spec §5d L20674-20675).
pub fn at77_privacy(seat: u8, letter: u8, round: u32) -> String {
    format!(
        "seat @{seat}: letter {} kept, round {round}: a new key from the same seed (privacy replacement)",
        letter_char(letter)
    )
}

/// AT77, a seed replacement (spec §5d L20675-20676).
pub fn at77_seed(seat: u8, new_letter: u8, old_letter: u8, round: u32) -> String {
    format!(
        "seat @{seat}: letter {} replaces {}, round {round}: a new seed (seed replacement)",
        letter_char(new_letter),
        letter_char(old_letter)
    )
}

/// AT88 (spec §5d L20655-20659).
pub fn at88(seat: u8) -> String {
    format!(
        "`--replace @{seat}`: name the seed seat @{seat} takes: for a new seed, `--word1 @{seat}=WORD1` with its first word, or the seed in `--seeds`; for the same seed at a new round (a privacy change only, never after a loss, theft or departure), `--word1 @{seat}=WORD1` with that seed's own first word"
    )
}

/// AT89, a lower seat no shape uses (spec §5d L20613-20616).
pub fn at89_lower_seat(seat: u8) -> String {
    format!(
        "seat @{seat} is in no shape of this successor: a successor never renumbers seats, so it can drop only seats above every seat it keeps; put seat @{seat} in a shape, or start a new seed set to remove it"
    )
}

/// AT89's dropped-seat line (spec §5d L20616-20617), stdout.
pub fn at89_dropped(seat: u8, letter: u8) -> String {
    format!(
        "seat @{seat} (letter {}): dropped by this card",
        letter_char(letter)
    )
}

/// AT89, a kept seat's key of another seed (spec §5d L20621-20624); \<fp\>
/// and \<fp'\> 8 hex digits.
pub fn at89_kept_fingerprint(seat: u8, fp: &str, letter: u8, fp_seat: &str) -> String {
    let l = letter_char(letter);
    format!(
        "seat @{seat}: this key's fingerprint {fp} is not seed {l}'s ({fp_seat}), which seat @{seat} keeps: export it from seed {l}'s signer, or give `--replace @{seat}`"
    )
}

/// A replaced or added seat's key whose fingerprint a card given declares
/// for another letter's seed (`old`, at its seat `old_seat`), exit 2: one
/// seed under two letters, as `equal master fingerprints need one letter`
/// refuses inside one card.
pub fn replaced_seat_old_seed(
    seat: u8,
    letter: u8,
    fp: &str,
    old: u8,
    d: &str,
    old_seat: u8,
    path: &str,
) -> String {
    let (l, o) = (letter_char(letter), letter_char(old));
    format!(
        "seat @{seat}: this key's fingerprint {fp} is seed {o}'s, which card {d} gives for seat @{old_seat}: it is not the new seed {l}'s key, and whoever holds seed {o} could still sign for this seat; export the key at {path} from seed {l}'s signer"
    )
}

/// A predecessor without the path convention and no `--room` (spec §5d
/// L20544-20546), exit 2.
pub fn no_path_convention(d: &str) -> String {
    format!(
        "card {d} has no path convention: its successor is a full move, every seat at a new round; give `--room 16 --shapes <file>` in place of every shape or field flag given but `--horizon` (<file> every shape you keep, in card seats, keys at the new round's paths; 16 keeps the default room)"
    )
}

/// A shape or field flag on a carry-over successor (spec §5d
/// L20594-20597), usage: `flag` `Some("--slots")` prints "`--slots`",
/// `None` prints "a positional template" unquoted (L20577-20578).
pub fn carry_over_flag(flag: Option<&str>) -> String {
    let f = flag.map_or_else(|| "a positional template".to_owned(), |f| format!("`{f}`"));
    format!(
        "{f}: a carry-over successor takes its shapes and fields from the cards it absorbs; drop it and every other shape or field flag given, or give `--room 16 --shapes <file>` in place of every one of them but `--horizon` for a room successor (a full move; <file> every shape you keep, in card seats, keys at the new round's paths; a room successor takes `--horizon`)"
    )
}

/// A positional template or `--scheme` on a room successor (spec
/// §5d L20578-20580), usage; `flag` as [`carry_over_flag`]'s.
pub fn room_template(flag: Option<&str>) -> String {
    let f = flag.map_or_else(|| "a positional template".to_owned(), |f| format!("`{f}`"));
    format!("{f}: a room successor takes every shape from `--shapes <file>`, in card seats")
}

/// A room successor without `--shapes` (spec §5d L20586-20589), usage;
/// "\<file\>" printed as is (no file was given).
pub const ROOM_WITHOUT_SHAPES: &str = "`--room` on `--supersedes` makes a room successor, which takes every shape from `--shapes <file>`: give <file> with every shape of this set's chain you keep, in card seats";

/// The `--room` line (spec §5d L20603-20606), first line of a room
/// successor's no-key or path refusal, before AT76; stderr.
pub const ROOM_LINE: &str = "`--room` on `--supersedes` makes a room successor (a full move): every seat gets a new round and every funded member is swept; drop `--room` and `--shapes` to replace only the `--replace` seats";

/// J1 Q6's refusal (spec §5d L20569-20571), usage; `@<i>` and `<file>`
/// printed as is.
pub const NO_REPLACE: &str = "`--supersedes` without `--room` replaces seats: give `--replace @<i>` for each seat to replace, or `--room 16 --shapes <file>` for a room successor (a full move; <file> every shape you keep, in card seats, keys at the new round's paths)";

/// A `--replace` seat no card given has (spec §5d L20669-20670), usage.
pub fn replace_no_seat(seat: u32) -> String {
    format!("`--replace @{seat}`: seat @{seat} is on no card of this chain")
}

/// A `--replace` seat given twice (spec §5d L20671-20672), usage.
pub fn replace_twice(seat: u32) -> String {
    format!("`--replace @{seat}` is given twice")
}

/// Errata E165: `export` given a successor `d` without the card `p` it
/// replaced (digests).
pub fn export_replaced_not_given(d: &str, p: &str) -> String {
    format!(
        "card {d} replaced card {p}, which was not given: this run does not look for coins still on card {p} or on an addendum of it. If you have card {p}, run this again with it, each addendum of it and each card it replaced, each with `--card`, and their mk1 plates in `--keys`"
    )
}

/// Errata E164: under an addendum's (0, 0) md1 card, `c` and `d` its first
/// wallet's address chains.
pub fn md1_00_addendum(c: u32, d: u32) -> String {
    format!(
        "this md1 card is this addendum's wallet (0, 0) alone, on address chains {c} and {d}. The --tie of this addendum's key plates is not this md1 card's, so `md` refuses those plates beside it unless given `--accept-tie-mismatch`: check the plates first with `mr verify` and the mr1 card"
    )
}

/// Errata E164: an addendum whose first wallet no md1 card holds.
pub fn md1_00_none(c: u32, d: u32) -> String {
    format!(
        "(0, 0) md1 card: none. This addendum's wallet (0, 0) is on address chains {c} and {d}, and an md1 card holds an UNSPENDABLE(liana) key only on chains 0 and 1: keep the mr1 card, which no md1 card can stand in for"
    )
}

/// Errata E164: `verify --against` on an addendum given an md1 card of its
/// template on chains 0 and 1: its base card's own, where the two have one
/// template, or the addendum's as `mr` printed it before. `has_md1`: whether
/// the addendum has an md1 card at all.
pub fn against_old_addendum_md1(c: u32, d: u32, has_md1: bool) -> String {
    let next = if has_md1 {
        "`mr decode` of this addendum prints its right md1 card"
    } else {
        "No md1 card holds this addendum's wallet (0, 0): use the mr1 card"
    };
    format!(
        "member (0, 0) does not match the md1 card: this addendum's wallet (0, 0) is on address chains {c} and {d}, and the md1 card's is on chains 0 and 1. Either it is the (0, 0) md1 card of the card this addendum was added to (`mr decode` of that card then prints it, and it is good), or an earlier `mr` printed it for this addendum. In the second case take no address from that md1 card: `mr export` does not find coins sent there. If any were sent, keep that md1 card: `md descriptor` with its strings and the key plates of its seats in `--from-mk1` (and `--accept-tie-mismatch` if it says they name another wallet) prints the descriptor that finds them, and this set's seeds spend them. {next}"
    )
}

/// Errata E164: `verify --against` on an addendum that has no md1 card.
pub fn against_no_md1(c: u32, d: u32) -> String {
    format!(
        "`--against`: this addendum's wallet (0, 0) is on address chains {c} and {d}, and no md1 card holds an UNSPENDABLE(liana) key there, so no md1 card can match it"
    )
}

/// Errata E163: a seed that `--replace` takes off the seats `replaced` (its
/// letter `letter`) still fills `kept` (seats not in `--replace`) and `same`
/// (seats in `--replace` whose new key is the same seed's) on the new card,
/// and no `--accept-kept-seed` names them. `kept` and `same` ascending, not
/// both empty.
pub fn kept_seed(letter: u8, replaced: &[u8], kept: &[u8], same: &[u8]) -> String {
    let l = letter_char(letter);
    let flags = |flag: &str, seats: &[u8]| {
        let v: Vec<String> = seats.iter().map(|i| format!("{flag} @{i}")).collect();
        format!("`{}`", v.join(" "))
    };
    let mut still: Vec<u8> = kept.iter().chain(same).copied().collect();
    still.sort_unstable();
    let mut way: Vec<String> = Vec::new();
    if !kept.is_empty() {
        way.push(format!("add {}", flags("--replace", kept)));
    }
    way.push(format!(
        "name a new seed for {} (`--word1 @{}=WORD1` with the new seed's first word, or the new seed in `--seeds`; if you give `--seat-map`, put {} at {} there)",
        seats_phrase(&still),
        still[0],
        if still.len() == 1 {
            "the new seed's letter"
        } else {
            "the new seeds' letters"
        },
        seats_phrase(&still)
    ));
    format!(
        "{} takes seed {l} off {}, but seed {l} still fills {} on the new card: whoever has seed {l} can still sign there. If seed {l} was lost, stolen or seen by someone else, or its holder leaves this set, {}. Only if seed {l} is safe and is meant to stay there, add {}",
        flags("--replace", replaced),
        seats_phrase(replaced),
        seats_phrase(&still),
        way.join(" and "),
        flags("--accept-kept-seed", &still)
    )
}

/// Errata E163: a room successor drops the seats `dropped`, which `--replace`
/// names and seed `c.parent` filled, and keeps the hot seat `h`, whose child
/// is that seed's (or gets another child of it). `c` is H-N's with
/// `new_parent` "LETTER"; `free_list` is AT16's list form.
pub fn dropped_hot_parent(h: u8, dropped: &[u8], c: &HotClauseIn, free_list: &str) -> String {
    let p = c.parent;
    let flags: Vec<String> = dropped.iter().map(|i| format!("--replace @{i}")).collect();
    let flags = flags.join(" ");
    let seats = seats_phrase(dropped);
    format!(
        "`{flags}` takes seed {p} off {seats}, but seed {p} is the parent of the hot seat's child at seat @{h}: whoever has seed {p} can still sign there. If seed {p} was lost, stolen or seen by someone else, or its holder leaves this set, make a new parent seed at a free letter (below), list it in your creator role, and give `--replace @{h}` and `{}`, LETTER its letter, {}. Only if seed {p} is safe, leave `{flags}` out: this successor drops {seats}, so there is nothing to replace there\n{free_list}",
        hot_flags(c),
        source_line(c)
    )
}

/// Errata E163: `--accept-kept-seed` let seed `letter` stay at `seats`.
pub fn kept_seed_accepted(letter: u8, seats: &[u8]) -> String {
    let l = letter_char(letter);
    format!(
        "warning: seed {l} still fills {} on the new card (`--accept-kept-seed`): whoever has seed {l} can still sign there",
        seats_phrase(seats)
    )
}

/// Errata E163: seat `seat` keeps a seed of a replaced seed's letter whose
/// fingerprint differs.
pub fn kept_letter_other_seed(letter: u8, seat: u8) -> String {
    let l = letter_char(letter);
    format!(
        "warning: seat @{seat} holds a seed of letter {l} too, another one by its fingerprint. If it is the same words with another passphrase, whoever has the words of the seed you replace needs at most that passphrase to sign there: then replace seat @{seat} with a new seed too (`--replace @{seat}`)"
    )
}

/// Errata E163: an `--accept-kept-seed` seat that keeps no replaced seed.
pub fn kept_seed_unneeded(seat: u32) -> String {
    format!(
        "warning: `--accept-kept-seed @{seat}`: seat @{seat} keeps no seed that `--replace` takes off another seat; the flag changes nothing"
    )
}

/// "seat @2" or "seats @2 and @3".
fn seats_phrase(seats: &[u8]) -> String {
    format!(
        "seat{} {}",
        if seats.len() == 1 { "" } else { "s" },
        seats_list(seats)
    )
}

/// One entry of the chain-run no-key list (spec §5d L20707-20713): "@\<i\>
/// at \<path\>", a carry-over successor's kept hot seat with " (the hot
/// device's record there)".
pub fn no_key_entry(seat: u8, path: &str, kept_hot: bool) -> String {
    if kept_hot {
        format!("@{seat} at {path} (the hot device's record there)")
    } else {
        format!("@{seat} at {path}")
    }
}

/// The chain-run no-key refusal with no `--keys` (spec §5d L20706-20713):
/// `entries` from [`no_key_entry`], ascending by seat.
pub fn no_keys_chain(entries: &[String], seeds_given: bool) -> String {
    let seeds = if seeds_given {
        "; `--seeds` checks the keys' letters but supplies no key (§5c)"
    } else {
        ""
    };
    format!(
        "create needs a key for every seat: --keys @<i>=<mk1 plate or [fingerprint/path]xpub record> …, in card seats, each the xpub its seat's signer exports at the seat's path: {}{seeds}; `mr` never generates a seed",
        entries.join(", ")
    )
}

/// The chain-run no-key refusal for one seat (spec §5d L20714-20716).
pub fn no_key_seat_chain(seat: u8, path: &str) -> String {
    format!(
        "seat @{seat} has no key: give it as `--keys @{seat}=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {path}; `mr` never generates a seed"
    )
}

/// The chain-run no-key refusal for a carry-over successor's kept hot seat
/// (spec §5d L20716-20720).
pub fn no_key_hot_chain(seat: u8, path: &str, parent: u8, len: u8, j: u32) -> String {
    let p = letter_char(parent);
    format!(
        "seat @{seat} (hot) has no key: give it as `--keys @{seat}=KEY`, KEY the `[fingerprint/path]xpub` record the hot device exports at {path}, or a device set up again from seed {p}'s same child ({p}/{len}/{j}): a kit holds no mk1 plate for the hot seat"
    )
}

/// The new-kit part's copy line (spec §5d L21782-21786): the chain cards
/// given to the run, in the run's order, `(digest, set id)` each.
pub fn new_kit_copies(cards: &[(String, String)]) -> String {
    match cards {
        [(d, id)] => format!("if this kit is new to this set: a copy of card {d} (set {id})"),
        _ => format!(
            "if this kit is new to this set: copies of cards {}",
            cards
                .iter()
                .map(|(d, id)| format!("{d} (set {id})"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// One chain key as the new-kit part names it: seat, letter, round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChainKeyName {
    /// The card seat.
    pub seat: u8,
    /// Its round on the card that has it.
    pub round: u32,
    /// Its letter on that card.
    pub letter: u8,
}

fn chain_key_name(k: &ChainKeyName) -> String {
    format!(
        "seat @{} (letter {}, round {})",
        k.seat,
        letter_char(k.letter),
        k.round
    )
}

/// The new-kit part's mk1 line (spec §5d L21787-21788): ascending by seat,
/// then by round.
pub fn new_kit_mk1(keys: &[ChainKeyName]) -> String {
    if keys.is_empty() {
        "if this kit is new to this set: mk1 plates: none".to_owned()
    } else {
        format!(
            "if this kit is new to this set: mk1 plates: {}",
            keys.iter()
                .map(chain_key_name)
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// The new-kit part's third line (spec §5d L21788-21795): each label as
/// the main list labels it ("seed B", "hot child 24/1 of seed B").
pub fn new_kit_ms1(labels: &[String]) -> String {
    format!(
        "if this kit is new to this set: ms1 plates: {}",
        labels.join(", ")
    )
}

/// "kit \<name\>" or "kits \<name\>, \<name\>: one plate each" (spec §5d
/// L21829-21831, as today's "kit mk1 plate" lines name them).
pub fn kits_named(names: &[String]) -> String {
    match names {
        [one] => format!("kit {one}"),
        _ => format!("kits {}: one plate each", names.join(", ")),
    }
}

/// A chain-key line the run can fill (spec §5d L21808-21813): `cmd` is the
/// whole `mk encode …` command in backticks, as `kitrun::mk_encode_cmd`
/// prints it.
pub fn chain_key_filled(k: &ChainKeyName, cmd: &str, kits: &[String]) -> String {
    format!(
        "if new to this set, mk1 plate for {}: {cmd} ({})",
        chain_key_name(k),
        kits_named(kits)
    )
}

/// Where a copy-or-mint chain key's record comes from (spec §5d
/// L21826-21828).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    /// "seed \<L\>'s signer".
    Seed(u8),
    /// "hot child \<P\>/\<len\>/\<j\>'s signer (the hot device, or that child
    /// loaded on a signer from seed \<P\>)".
    HotChild {
        /// \<P\>.
        parent: u8,
        /// \<len\>, 12 or 24.
        len: u8,
        /// \<j\>.
        index: u32,
    },
}

fn source_text(s: KeySource) -> String {
    match s {
        KeySource::Seed(l) => format!("seed {}'s signer", letter_char(l)),
        KeySource::HotChild { parent, len, index } => {
            let p = letter_char(parent);
            format!(
                "hot child {p}/{len}/{index}'s signer (the hot device, or that child loaded on a signer from seed {p})"
            )
        }
    }
}

/// A chain-key line the run cannot fill (spec §5d L21813-21818): \<d\> the
/// first chain card given whose shape uses the key, `origin` "--origin-
/// fingerprint \<fp\>" or "--privacy-preserving", `path` printed as
/// `plates::show_path` prints it, `coin` the end of the command
/// ([`crate::network::coin_flag`]). The plate is untied: a wallet's tie needs
/// this key, which the run does not have.
pub fn chain_key_copy_or_mint(
    k: &ChainKeyName,
    d: &str,
    origin: &str,
    path: &str,
    coin: &str,
    source: KeySource,
    kits: &[String],
) -> String {
    format!(
        "if new to this set, mk1 plate for {}: copy seat @{}'s mk1 plate of card {d} from a kit of this set that holds one, or, only where none does, mint it: `mk encode --xpub XPUB {origin} --origin-path \"{path}\" --untied{coin}`, XPUB the xpub of the `[fingerprint/path]xpub` record {} exports at {path}; {UNTIED_COST} ({})",
        chain_key_name(k),
        k.seat,
        source_text(source),
        kits_named(kits)
    )
}

/// [`chain_key_copy_or_mint`] for a key whose record the run has, though not
/// every key of one of its wallets: `cmd` is the whole untied `mk encode …`
/// command in backticks, as `kitrun::mk_encode_cmd` prints it.
pub fn chain_key_copy_or_run(k: &ChainKeyName, d: &str, cmd: &str, kits: &[String]) -> String {
    format!(
        "if new to this set, mk1 plate for {}: copy seat @{}'s mk1 plate of card {d} from a kit of this set that holds one, or, only where none does, mint it: {cmd}; {UNTIED_COST} ({})",
        chain_key_name(k),
        k.seat,
        kits_named(kits)
    )
}

/// What an untied plate of a later card's kit costs.
const UNTIED_COST: &str =
    "a plate made so names no card, and the check of a later card can refuse it";

/// A `--keys` value at an addendum's unused parent seat (J1 plan Q5).
pub fn addendum_key_unused(i: u8) -> String {
    format!(
        "`--keys @{i}`: seat @{i} is in no shape of this addendum, so it takes no key there: drop `@{i}=` from `--keys`, or use seat @{i} in a shape of the `--shapes` file"
    )
}

// ---- Section H: the hot seat on a successor (spec §5d *The hot seat on a
// successor*, *The hot texts*, *The successor command* part 5 and *Source
// lines*, *Keys on a chain run*, *Fresh letters*). Every text is printed
// filled; `<fp>`, `FP`, `KEY`, `WORD1` and `LETTER` stay as printed
// placeholders. No "mr: " and no "warning: " prefix here.

/// The successor command's hot clause (spec §5d *The successor command*,
/// part 5, L21480-21490): H-K, H-S, H-N or H-R.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotClause {
    /// H-K: `@<h>` in \<R\> and the parent kept.
    Kept,
    /// H-S: `@<h>` in \<R\> and the parent replaced, filling `@<p>`.
    SeatReplaced,
    /// H-N: `@<h>` in \<R\> and the parent replaced, filling no seat.
    NewParent,
    /// H-R: a room successor with `@<h>` not in \<R\> whose shapes use it.
    Room,
}

/// What a hot clause's flags and source line read (spec §5d *The successor
/// command*, part 5 and *Source lines*, L21480-21542). J2's and J3's
/// composed commands reuse it (J3's AT47 sets `retire_index`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotClauseIn {
    /// The clause.
    pub clause: HotClause,
    /// `<P>`, the predecessor's hot parent letter.
    pub parent: char,
    /// `<P'>` as printed (H-S, H-N): a letter, or `LETTER` in AT80's
    /// seatless form (L20859-20861); ignored by H-K and H-R.
    pub new_parent: String,
    /// `<len>`, 12 or 24: the run's `--hot-child` length, else the
    /// predecessor's child length (L20865-20867).
    pub len: u32,
    /// Whether `<P>` fills a seat of the card: the `--hot-parent-fp <fp>`
    /// ending of H-K and H-R (L21519-21520, L21536-21537).
    pub parent_fills_seat: bool,
    /// `<path>`, the hot seat's path at the successor's computed round,
    /// `m/Pr'/coin'/(32·r + h)'`, printed filled (L21540-21541).
    pub path: String,
    /// J3's AT47: `Some("I")` adds `--retire-child <P>/<len>/I` to H-K's
    /// flags (L21481). J1 always passes `None`.
    pub retire_index: Option<String>,
}

/// The clause's hot flags, without backticks (spec §5d L21480-21487): H-K
/// and H-R "`--hot-child <P>:<len>`" (H-K with J3's "` --retire-child
/// \<P\>/\<len\>/I`"), H-S and H-N "`--hot-child \<P'\>:\<len\> --first-hot-child
/// \<P'\>`". `--replace @\<h\>` is not part of them (part 5 prints it before
/// H-K's, H-S's and H-N's flags).
pub fn hot_flags(c: &HotClauseIn) -> String {
    match c.clause {
        HotClause::Kept => match &c.retire_index {
            None => format!("--hot-child {}:{}", c.parent, c.len),
            Some(i) => format!(
                "--hot-child {}:{} --retire-child {}/{}/{i}",
                c.parent, c.len, c.parent, c.len
            ),
        },
        HotClause::Room => format!("--hot-child {}:{}", c.parent, c.len),
        HotClause::SeatReplaced | HotClause::NewParent => format!(
            "--hot-child {}:{} --first-hot-child {}",
            c.new_parent, c.len, c.new_parent
        ),
    }
}

/// The clause's source line (spec §5d *Source lines*, L21514-21537).
pub fn source_line(c: &HotClauseIn) -> String {
    let p = c.parent;
    let path = &c.path;
    let fp = if c.parent_fills_seat {
        format!(", and `--hot-parent-fp <fp>`, seed {p}'s master fingerprint")
    } else {
        String::new()
    };
    match c.clause {
        HotClause::Kept => format!(
            "with seed {p} in `--seeds`, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path {path}) and `--hot-parent-passphrase yes|no`{fp}; give every card of another set that holds a child of {p} as `--sibling`: the new child must sit above that set's children too"
        ),
        HotClause::SeatReplaced => {
            let q = &c.new_parent;
            format!(
                "with seed {q} in `--seeds`, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path {path}), `--hot-parent-passphrase yes|no` and `--hot-parent-fp FP`, FP seed {q}'s master fingerprint"
            )
        }
        HotClause::NewParent => {
            let q = &c.new_parent;
            format!(
                "with seed {q} in `--seeds`, listed in your creator role, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path {path}) and `--hot-parent-passphrase yes|no`"
            )
        }
        HotClause::Room => format!(
            "with seed {p} in `--seeds`, or with that child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path {path}) and `--hot-parent-passphrase yes|no`{fp}"
        ),
    }
}

/// AT80, the parent kept (spec §5d L20845-20848): `@<h>` in `--replace`
/// with no `--hot-child` or no source, `<P>` filling `@<p>`, kept.
pub fn at80_parent_kept(h: u8, c: &HotClauseIn) -> String {
    format!(
        "`--replace @{h}`: seat @{h} is the hot seat, and the successor takes the next hot child of seed {}: give `{}`, {}",
        c.parent,
        hot_flags(c),
        source_line(c)
    )
}

/// AT80, the parent replaced (spec §5d L20848-20852): `<P>` at `@<p>`
/// seed-replaced by `<P'>` in this run (`c` is H-S's).
pub fn at80_parent_replaced(h: u8, p_seat: u8, c: &HotClauseIn) -> String {
    format!(
        "`--replace @{h}`: seat @{h} is the hot seat, and its parent {} (seat @{p_seat}) is replaced on this card by {}, so the successor takes a first hot child of {}: give `{}`, {}",
        c.parent,
        c.new_parent,
        c.new_parent,
        hot_flags(c),
        source_line(c)
    )
}

/// AT80, seatless (spec §5d L20852-20861): the hot parent fills no seat
/// and `--hot-child` is absent or names `<P>`. `hk` is H-K's input (no
/// `--hot-parent-fp` ending: `<P>` fills no seat), `hn` H-N's with
/// `new_parent` "LETTER"; `free_list` is AT16's list form, printed on its
/// own line after the text (the caller passes it filled). When no letter
/// is fresh the caller refuses with AT17's first sentence for the hot
/// seat's new child instead (J1 plan Q6 = C).
pub fn at80_seatless(h: u8, hk: &HotClauseIn, hn: &HotClauseIn, free_list: &str) -> String {
    let p = hk.parent;
    format!(
        "`--replace @{h}`: seat @{h} is the hot seat, and its parent {p} fills no seat of this card. If only the hot device was taken, give `{}`, {}. If seed {p} may have been taken, never take another child of it: make a new parent seed at a free letter (below), list it in your creator role, and give `{}`, LETTER its letter, {}\n{free_list}",
        hot_flags(hk),
        source_line(hk),
        hot_flags(hn),
        source_line(hn)
    )
}

/// AT80, seatless with a fresh `<P'>` (spec §5d L20861-20865):
/// `--hot-child` names a fresh letter `<P'>` and the run has no source
/// (`c` is H-N's).
pub fn at80_seatless_fresh(h: u8, c: &HotClauseIn) -> String {
    format!(
        "`--replace @{h}`: seat @{h} is the hot seat, and its parent {}, which fills no seat of this card, is replaced by {}, so the successor takes a first hot child of {}: give `{}`, {}",
        c.parent,
        c.new_parent,
        c.new_parent,
        hot_flags(c),
        source_line(c)
    )
}

/// AT81 (spec §5d L20871-20876): a room successor keeping `@<h>`, whose
/// shapes use it, with no `--hot-child` (`c` is H-R's; `j` the entry's
/// index).
pub fn at81(h: u8, j: u32, c: &HotClauseIn) -> String {
    format!(
        "seat @{h} is the hot seat: a room successor gives it a new round of the same child, {}/{}/{j}: give `{}`, {}; to give the hot seat a new child instead, add `--replace @{h}`",
        c.parent,
        c.len,
        hot_flags(c),
        source_line(c)
    )
}

/// AT81 on a predecessor without a fingerprint or key at its hot seat (spec
/// §5d *AT81*; mr-batch-2 item (11)): `id` the predecessor's set id, `p`,
/// `len` and `j` its hot entry's parent, length and index, as [`at81`]'s
/// are.
pub fn at81_unkeepable(h: u8, p: char, len: u32, j: u32, id: &str) -> String {
    format!(
        "seat @{h} is the hot seat: set {id}, the card this successor replaces, has no fingerprint or key at seat @{h}, so a room successor cannot keep its child {p}/{len}/{j}: give `--replace @{h} --hot-child {p}:{len}` for a new child, with seed {p} in `--seeds`, and give every card of another set that holds a child of {p} as `--sibling`: the new child must sit above that set's children too"
    )
}

/// AT82's \<reason\> (spec §5d L20880-20886).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At82Reason {
    /// `--replace @<h>`, `@<p>` kept: "a child of \<P\>, its parent, which
    /// seat @\<p\> keeps".
    ParentKept {
        /// `<P>`.
        parent: char,
        /// `@<p>`.
        p_seat: u8,
    },
    /// `--replace @<h>`, `@<p>` seed-replaced: "a child of \<P'\>, which
    /// replaces its parent \<P\> at seat @\<p\>".
    ParentReplaced {
        /// `<P'>`.
        new_parent: char,
        /// `<P>`.
        parent: char,
        /// `@<p>`.
        p_seat: u8,
    },
    /// A room successor: "the same child \<P\>/\<len'\>/\<j\>, as the card it
    /// supersedes names it".
    SameChild {
        /// `<P>`.
        parent: char,
        /// The entry's length.
        len: u32,
        /// `<j>`.
        index: u32,
    },
}

/// AT82 (spec §5d L20877-20886): "`--hot-child <X>:<len>`: seat @\<h\>'s hot
/// child on this card is \<reason\>: give `--hot-child <Y>:<len'>`", \<X\> and
/// \<len\> as given, \<Y\> the letter \<reason\> names, \<len'\> the given length
/// in the first two forms and the entry's in the third.
pub fn at82(x: char, given_len: u32, h: u8, reason: &At82Reason) -> String {
    // Errata E163: the first and third forms send back to the old parent.
    let instead = match reason {
        At82Reason::ParentKept { parent, p_seat } => format!(
            "; if seed {parent} was lost, stolen or seen by someone else, add `--replace @{p_seat}` with a new seed for it instead (if you give `--seat-map`, put the new seed's letter at seat @{p_seat} there), and name that seed in `--hot-child`"
        ),
        At82Reason::ParentReplaced { .. } => String::new(),
        At82Reason::SameChild { parent, .. } => format!(
            "; to give the hot seat a new child instead (always, when the hot device was lost or stolen), add `--replace @{h}`. If seed {parent} was lost, stolen or seen by someone else, `--hot-child` must also name another seed than {parent}, and every other seat that seed {parent} fills needs `--replace` and a new seed too"
        ),
    };
    let (text, y, len2) = match reason {
        At82Reason::ParentKept { parent, p_seat } => (
            format!("a child of {parent}, its parent, which seat @{p_seat} keeps"),
            *parent,
            given_len,
        ),
        At82Reason::ParentReplaced {
            new_parent,
            parent,
            p_seat,
        } => (
            format!(
                "a child of {new_parent}, which replaces its parent {parent} at seat @{p_seat}"
            ),
            *new_parent,
            given_len,
        ),
        At82Reason::SameChild { parent, len, index } => (
            format!("the same child {parent}/{len}/{index}, as the card it supersedes names it"),
            *parent,
            *len,
        ),
    };
    format!(
        "`--hot-child {x}:{given_len}`: seat @{h}'s hot child on this card is {text}: give `--hot-child {y}:{len2}`{instead}"
    )
}

/// AT83 (spec §5d L20887-20892): `--replace @<p>` gives `@<p>` a new seed
/// while `@<h>` is not in `--replace` (`c` is H-S's, `new_parent` the new
/// seed's letter).
pub fn at83(p_seat: u8, h: u8, c: &HotClauseIn) -> String {
    format!(
        "`--replace @{p_seat}` gives seat @{p_seat} a new seed, and seed {} at @{p_seat} is the hot seat's parent: seat @{h}'s child is a child of {} too, and a successor never keeps it. Add `--replace @{h}` and `{}`, {} the new seed's letter, {}",
        c.parent,
        c.parent,
        hot_flags(c),
        c.new_parent,
        source_line(c)
    )
}

/// AT84 (spec §5d L20893-20898; J1 plan Q14): a carry-over successor
/// keeping `@<h>`, given `--hot-child`; `p` the hot entry's parent letter.
pub fn at84(h: u8, p: char) -> String {
    format!(
        "`--hot-child`: this successor keeps seat @{h}'s hot child and its key, as it keeps every seat not in `--replace`: add `--replace @{h}` for a new child, with no `--keys` value at @{h} (always, when the hot device was lost or stolen), giving every card of another set that holds a child of {p} as `--sibling`: the new child must sit above that set's children too; or drop `--hot-child`; or `--room 16 --shapes <file>` for a room successor (<file> every shape you keep, in card seats, keys at the new round's paths), which derives the same child at a new round"
    )
}

/// AT85's \<input\> (spec §5d L20908-20909).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At85Input {
    /// "`--retire-child <P>/<len'>/<i>`" (the value as the child it names).
    RetireChild(String),
    /// "set \<id\>, given with `--compromised`".
    Compromised(String),
}

impl At85Input {
    /// The input as AT85 prints it.
    pub fn text(&self) -> String {
        match self {
            At85Input::RetireChild(c) => format!("`--retire-child {c}`"),
            At85Input::Compromised(id) => format!("set {id}, given with `--compromised`"),
        }
    }
}

/// AT85, the predecessor's own child retired (spec §5d L20901-20908; J1
/// plan Q14): `p` is `<P>`, `child` "\<P\>/\<len\>/\<j\>".
pub fn at85_own(h: u8, p: char, child: &str, input: &At85Input) -> String {
    format!(
        "seat @{h}'s hot child {child} is retired by {}: a room successor keeps the same child, and a retired child goes on no card: add `--replace @{h}` for a new child, and give every card of another set that holds a child of {p} as `--sibling`: the new child must sit above that set's children too",
        input.text()
    )
}

/// AT85, another retired child at or above `<j>` (spec §5d L20908-20915;
/// J1 plan Q14): `p` is `<P>`, `child` "\<P\>/\<len\>/\<j\>", `retired`
/// "\<P\>/\<len'\>/\<i\>".
pub fn at85_below(h: u8, p: char, child: &str, retired: &str, input: &At85Input) -> String {
    format!(
        "seat @{h}'s hot child {child} is at or below child {retired}, retired by {}: if this hot device was ever lost or stolen, this is the thief's key, and a room successor keeps the same child: add `--replace @{h}` for a new child, and give every card of another set that holds a child of {p} as `--sibling`: the new child must sit above that set's children too",
        input.text()
    )
}

/// A room successor's kept hot child that the card it replaces cannot
/// confirm (J1 plan Q8 = A; owner ruling 2026-10-15: its remedy runs as
/// printed): `h` the hot seat, `p` `<P>`, `child` "\<P\>/\<len\>/\<j\>", `id`
/// the predecessor's set id.
pub fn kept_child_unconfirmed(h: u8, p: char, child: &str, id: &str) -> String {
    format!(
        "seat @{h}'s hot child {child} cannot be confirmed as seed {p}'s: set {id}, the card this successor replaces, has no fingerprint or key at seat @{h} or at a seat of letter {p} that seed {p} or the child matches, so a room successor cannot keep that child: add `--replace @{h}` for a new child, and give every card of another set that holds a child of {p} as `--sibling`: the new child must sit above that set's children too"
    )
}

/// The `--hot-record` form of [`kept_child_unconfirmed`] (J1 plan Q17 = C;
/// owner ruling 2026-10-15: the remedy runs as printed): the card a room
/// successor replaces has no real fingerprint and no key at its hot seat,
/// so no record can confirm its child: `h` the hot seat, `p` `<P>`,
/// `child` "\<P\>/\<len\>/\<j\>", `id` the predecessor's set id.
pub fn kept_child_record_unconfirmed(h: u8, p: char, child: &str, id: &str) -> String {
    format!(
        "seat @{h}'s hot child {child} cannot be confirmed from its record: set {id}, the card this successor replaces, has no fingerprint or key at seat @{h}, so a room successor cannot keep that child from `--hot-record`: add `--replace @{h}` for a new child, drop `--hot-record`, `--hot-key`, `--hot-parent-passphrase` and `--hot-parent-fp`, give seed {p} in `--seeds`, and give every card of another set that holds a child of {p} as `--sibling`: the new child must sit above that set's children too"
    )
}

/// The kept-hot-child warning (spec §5d L20807-20817), without "warning: ":
/// `child` "\<P\>/\<len\>/\<j\>", `r` the computed round, `d` the predecessor's
/// digest, `id` its set id.
pub fn kept_hot_child_warning(h: u8, child: &str, r: u32, d: &str, id: &str) -> String {
    format!(
        "seat @{h} keeps hot child {child} at round {r}, as card {d} names it: if the hot device, or a device or backup synced with it, was ever lost or stolen, this is the thief's key: rerun with `--retire-child {child}` (or `--compromised {id}`), which then names the way to a new child"
    )
}

/// AT77's hot form, a new child of the same parent (spec §5d L20830-20832):
/// `new` "\<len\>/\<k\>", `old` "\<len'\>/\<j\>", letters one capital each.
pub fn at77_hot_same_parent(
    h: u8,
    new: &str,
    p: char,
    x_new: char,
    old: &str,
    x_old: char,
    r: u32,
) -> String {
    format!(
        "seat @{h} (hot): child {new} of {p} (letter {x_new}) replaces child {old} of {p} (letter {x_old}), round {r}: a new child of the same parent"
    )
}

/// AT77's hot form, the parent replaced (spec §5d L20832-20836): ends "a
/// child of seat @\<p\>'s new seed", or, `p_seat` `None` (a parent that
/// fills no seat), "a child of the new parent seed".
#[allow(clippy::too_many_arguments)]
pub fn at77_hot_new_parent(
    h: u8,
    new: &str,
    p_new: char,
    x_new: char,
    old: &str,
    p: char,
    x_old: char,
    r: u32,
    p_seat: Option<u8>,
) -> String {
    let tail = match p_seat {
        Some(s) => format!("a child of seat @{s}'s new seed"),
        None => "a child of the new parent seed".to_owned(),
    };
    format!(
        "seat @{h} (hot): child {new} of {p_new} (letter {x_new}) replaces child {old} of {p} (letter {x_old}), round {r}: {tail}"
    )
}

/// AT77's hot form, kept by a room successor (spec §5d L20836-20838):
/// `child` "\<len\>/\<j\>".
pub fn at77_hot_kept(h: u8, child: &str, p: char, x: char, r: u32) -> String {
    format!(
        "seat @{h} (hot): child {child} of {p} (letter {x}) kept, round {r}: a new key from the same child"
    )
}

// ---- Section V and X texts (spec §5d at plan/fold-j1; line numbers are
// the spec's on branch plan/fold-j1). Every `<x>` is a parameter; digests
// and set ids are passed as their 16 lower-case hex digits; a `<list>` is
// passed already joined by `crate::seeds::and_list`.

/// AT3 (spec §5d *The `--kits-updated` gate*, L21280-21289), `<d>` the
/// positional card's digest. Refusal, exit 8 (the CLI adds "mr: ").
pub fn at3_gate(d: &str) -> String {
    format!(
        "every kit must hold the card with digest {d} before an address is taken from it: an heir whose kit lacks it never finds these funds. Give `--kits-updated {d}` only after every holder has told you that `mr verify --digest {d}` passed at their kit; mailing the card is not enough. To register this card on a signer to sign, run `mr member` with `--for-spend --as policy` instead: it needs no `--kits-updated`. To watch this card's funds, import the descriptors `mr export` prints, given every card of this set with `--card`: your node hands out no address from them, so that needs no `--kits-updated`"
    )
}

/// `--kits-updated`'s value refusal (spec §5d, L21291-21293): a usage
/// error, exit 2, as the value parser's reason.
pub const KITS_UPDATED_USAGE: &str = "`--kits-updated` takes the card's digest: 16 hex digits";

/// AT6, the hand-out form (spec §5d *Hand-out on a retired card*,
/// L21013-21015): `<d>` the positional (retired) card's digest, `<d'>` the
/// live base card's.
pub fn at6_handout(d: &str, live: &str) -> String {
    format!(
        "card {d} is retired: successor {live} replaces it; take addresses from the successor (`--kits-updated {live}`)"
    )
}

/// `current` on a replaced card, in place of the migration line (spec §7a
/// *Migrate on spend*).
pub fn current_retired(d: &str, live: &str) -> String {
    format!(
        "card {d} is retired: successor {live} replaces it. When you move funds from here, send them to an address that `mr address` gives on card {live} (with `--kits-updated {live}`). A shape that card {live} carries over has the same addresses there, and its funds may stay. Only while some kit does not have card {live} yet does a routine migration stay inside this card's set (step 5 of that card's order): for that one run this without card {live}"
    )
}

/// `member --for-spend` on a replaced card, in place of "migrate on spend"
/// (spec §7a), except for an heir who spends after the owner.
pub fn for_spend_retired(d: &str, live: &str) -> String {
    format!(
        "card {d} is retired: successor {live} replaces it. In step (3), \"the address `mr address` gave\" is one that it gave on card {live}, never one of this card (only while some kit does not have card {live} yet does a routine migration stay inside this card's set, as step 5 of that card's order says); an heir who spends after the owner sends to a wallet of their own. If a seed of this card may be in other hands, follow `mr procedure a-seed-plate-or-signer-is-stolen` step 3 instead"
    )
}

/// The digests of a replaced positional card and of the live base card that
/// replaces it; `None` when the first card is live.
pub fn retired_pair(
    ch: &crate::chain::Chain,
    cards: &[crate::card::Card],
) -> Option<(String, String)> {
    ch.is_retired(0)
        .then(|| ch.live_base_of(0))
        .flatten()
        .map(|l| (cards[0].digest().to_hex(), cards[l].digest().to_hex()))
}

/// A carried shape that the cards given let the owner use at later epochs
/// than the new card's default scan reaches (spec §5d *Reports*).
pub fn carried_epochs(k: usize, id: &str, old: u64, new: u64) -> String {
    let (o, n) = (
        crate::tip::fmt_int(i128::from(old)),
        crate::tip::fmt_int(i128::from(new)),
    );
    format!(
        "shape {k} (id {id}): with the old cards an address could be taken up to epoch {o}, but today `mr export` with this card alone scans only epochs 0 … {n} of it. If an address past epoch {n} was ever used, write into every kit, beside this card's lines: run `mr export` as those lines say, and then once more with `--epochs 0..{old}` in place of `--height` and `--time`; the coins of both runs count"
    )
}

/// `upgrade --room` on an md1 that keys some of its seats only (spec §7
/// `upgrade`).
pub fn room_partly_keyed(keyed: &[u8], unkeyed: &[u8]) -> String {
    let k = seats_and(keyed);
    let u = seats_and(unkeyed);
    let (it, its) = if unkeyed.len() == 1 {
        ("that seat", "that seat's key")
    } else {
        ("those seats", "each of those seats' keys")
    };
    format!(
        "`--room`: the md1 card has the key of {k} but not of {u}, so no later addendum of this set can use {u}: `create --addendum-to` refuses it. It can use {k} and new seats. To use {it} later too, make the md1 card again with {its} (`md encode` with one more `--key @i=XPUB` for each) and run `upgrade` with that one, before you engrave this card"
    )
}

/// An addendum's shape uses a seat of the chain that a partly keyed card has
/// no key for (spec §5d, chain-wide check 6 would fail).
pub fn addendum_seat_not_keyed(seats: &[u8], keyed: &[u8], d: &str) -> String {
    let u = seats_and(seats);
    let have = if keyed.is_empty() {
        String::new()
    } else {
        format!("{} and ", seats_and(keyed))
    };
    format!(
        "{u}: card {d} carries the keys of some of its seats only, and none for {u}, so no addendum of this set can use {u}. Use only {have}new seats, or make a room successor (`mr create --supersedes` with `--room`): an addendum of that card can use every seat"
    )
}

/// "seat @1", "seat @1 and seat @2".
fn seats_and(v: &[u8]) -> String {
    let v: Vec<String> = v.iter().map(|i| format!("seat @{i}")).collect();
    crate::seeds::and_list(&v)
}

/// `current`'s later-card line (spec §5d, L21380-21383), on stderr after
/// AT1 or AT2, `<d>` the card's digest.
pub fn current_later_card(d: &str) -> String {
    format!(
        "this card is a later card: `mr address` and `mr member` take addresses from it only with `--kits-updated {d}`, once every holder has told you that `mr verify --digest {d}` passed at their kit"
    )
}

/// `decode`'s link line of a successor (spec §5d *`decode` of a later
/// card*, L20987-20990).
pub fn decode_link_successor(pred_digest: &str, pred_set_id: &str) -> String {
    format!("successor of card {pred_digest} (set {pred_set_id})")
}

/// `decode`'s link line of an addendum (spec §5d, L20990-20992):
/// `new_seats` the new seats' numbers (empty: "none").
pub fn decode_link_addendum(
    parent_set_id: &str,
    sigma_base: u16,
    sigma_last: u16,
    new_seats: &[u8],
) -> String {
    let list = if new_seats.is_empty() {
        "none".to_owned()
    } else {
        let v: Vec<String> = new_seats.iter().map(|i| format!("@{i}")).collect();
        crate::seeds::and_list(&v)
    };
    format!(
        "addendum of set {parent_set_id}: chain slots {sigma_base} … {sigma_last}, new seats {list}"
    )
}

/// "in shape \<k\>" or "in shapes \<list\>" (spec §5d AT11 and AT12: "("in
/// shape \<k\>" when one does, as AT11's forms read)"); `shapes` ascending,
/// never empty.
fn in_shapes(shapes: &[usize]) -> String {
    match shapes {
        [one] => format!("in shape {one}"),
        _ => format!("in shapes {}", crate::seeds::and_list(shapes)),
    }
}

/// AT11 (spec §5d *Verify's seat-and-shape lines*, L21181-21189):
/// `shapes` the positional card's shapes that use seat @\<i\>, ascending;
/// empty on an addendum's unused parent seat ("sits in no shape of this
/// card").
pub fn at11(i: u8, letter: char, shapes: &[usize]) -> String {
    if shapes.is_empty() {
        format!("seat @{i} (letter {letter}): sits in no shape of this card")
    } else {
        let tail = in_shapes(shapes);
        format!("seat @{i} (letter {letter}): sits {tail}")
    }
}

/// AT12's link line of a successor (spec §5d, L21194-21195): `newer` the
/// successor's digest, `older` the card it names.
pub fn at12_link_successor(newer: &str, older: &str) -> String {
    format!("card {newer} is the successor of card {older}: it belongs to your set")
}

/// AT12's link line of an addendum (spec §5d, L21195-21199): `older` the
/// card it names (through a successor's `pred_set_id`: that successor's
/// `pred_digest`).
pub fn at12_link_addendum(newer: &str, older: &str) -> String {
    format!("card {newer} is an addendum of card {older}: it belongs to your set")
}

/// AT12's "still live" seat line (spec §5d, L21210-21215): `shapes` the
/// live card's shapes that use the seat, ascending, never empty.
pub fn at12_still_live(i: u8, letter: char, live: &str, shapes: &[usize]) -> String {
    format!(
        "seat @{i} (letter {letter}): still live on card {live}, {}",
        in_shapes(shapes)
    )
}

/// AT12's "replaced" seat line (spec §5d, L21216-21221): `live` the live
/// base card's digest, `old` the retired card's, `letter` the seat's letter
/// on the retired card.
pub fn at12_replaced(i: u8, letter: char, live: &str, old: &str) -> String {
    format!(
        "seat @{i} (letter {letter}): replaced on card {live}; your seed still spends card {old}'s funds until they are swept: keep it"
    )
}

/// AT13 (spec §5d *`export` on a chain*, L21257-21260), on stdout once.
pub const AT13: &str = "if a scan below finds nothing in a shape: the shape may have been moved to a newer card that still uses your seed. Do not destroy any seed or plate because a balance is zero; ask the card's creator or check the journal";

/// AT75 (spec §5d, L21262-21266), on stdout right after AT13.
pub const AT75: &str = "the descriptors below are imported inactive (\"active\": false): your node watches them and hands out no address from them. Take addresses only with `mr address`, which on an addendum or a successor needs `--kits-updated` and that card's digest";

/// `export`'s live line (spec §5d, L21248-21249).
pub fn export_live(d: &str, set_id: &str) -> String {
    format!("live card: {d} (set {set_id})")
}

/// `export`'s retired line (spec §5d, L21249-21250; forked chain, J1 Q7,
/// L21008-21010): `replaced_by` every live base card that descends from it
/// by successor links (its chain's live base card on a chain that is not
/// forked), in the order given, joined by `and_list`.
pub fn export_retired(d: &str, set_id: &str, replaced_by: &[String]) -> String {
    format!(
        "retired card: {d} (set {set_id}), replaced by {}",
        crate::seeds::and_list(replaced_by)
    )
}

/// `export`'s carried-shape line (spec §5d, L21252-21254): shape `k`
/// (display id `id`) of successor `d` is shape `j` of chain card `older`.
pub fn export_carried(k: usize, id: &str, d: &str, j: usize, older: &str) -> String {
    format!(
        "carried shape: shape {k} (id {id}) of card {d} is shape {j} of card {older}: the same addresses, scanned on both cards"
    )
}

/// The per-seat report's line for an addendum's unused parent seat (spec
/// §5d *Its unused parent seats need no key*, L20458-20460).
pub fn unused_parent_seat(i: u8) -> String {
    format!(
        "seat @{i}: in no shape of this card, which needs no key there; check this seat's seed or plate with a card that uses it"
    )
}

/// [`unused_parent_seat`] in a `verify` run that compared the values given
/// for the seat with another given card that uses it (spec §5d): without the
/// advice to do so.
pub fn unused_parent_seat_compared(i: u8) -> String {
    format!("seat @{i}: in no shape of this card, which needs no key there")
}

/// `verify` on a chain compared with nothing: the line for an input (`what`:
/// "record 1", "plate 2", "seed 1") at seat `i`, which no shape of the first
/// card uses; `card` the digest of a card given that uses the seat and
/// carries no key for it, `None` when no shape of a card given uses it
/// (spec §7 `verify`).
pub fn input_checks_nothing(i: u8, what: &str, card: Option<&str>) -> String {
    match card {
        Some(d) => format!(
            "seat @{i}: in no shape of this card, and card {d} carries no key for it, so {what} checks nothing"
        ),
        None => format!("seat @{i}: in no shape of any card given, so {what} checks nothing"),
    }
}

/// The warning for a `--seat-check` value naming an addendum's unused
/// parent seat (spec §5d, L20472-20476), `<p>` the value's position as in
/// the warning for a value naming no card given.
pub fn seat_check_unused_seat(p: usize, i: u8) -> String {
    format!(
        "`--seat-check` value {p} names seat @{i}, which no shape of this card uses, so it checks nothing"
    )
}

use crate::Network;

/// **AT53** (spec §5d *Kit notes and pages*, L21616-21638 on branch
/// `plan/fold-j1`; the AT53 gloss as decided by the J1 plan, FOLLOWUPS
/// `mr-fold-j1-r6-at53-hot-record`): one kit note. `helper`: a helper's
/// kit, which holds no seed, without `--seeds THEIR_SEEDS` and its
/// "THEIR_SEEDS your seeds, …," clause (spec L21644-21646). THEIR_SEEDS is
/// printed double-quoted, `--seeds "THEIR_SEEDS"`: spec §7 *Input and
/// output* (L26104-26111, E53 M-k: "this spec's command texts that show a
/// bare `--seeds` placeholder for seed words are printed so"), as AT4's and
/// AT5's `--seeds "KIT_SEEDS"` are; the row
/// `jf3_mk_printed_seed_placeholders_are_quoted` pins it in `create`. The line
/// form "seat @\<i\> (letter \<L\>): origin path" is printed as it stands
/// (it names a kit-sheet line, as `error::rehearsal_ref_loose_no_fp`'s
/// "(this kit's 'seat @\<i\> (letter \<L\>): origin path' line)" does).
pub fn at53(network: Network, helper: bool) -> String {
    let (seeds_flag, seeds_at, seeds_gloss) = if helper {
        ("", "", "")
    } else {
        (
            " --seeds -",
            " (at its seeds prompt, THEIR_SEEDS)",
            "THEIR_SEEDS your seeds, each its words or its ms1 plate on one line: those this kit holds and any new seed of yours, or hot child's ms1 plate, that came with the new card, a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds, ",
        )
    };
    format!(
        "When a newer card for this set reaches you: 1. Run `mr verify NEW_CARD --card MR1_CARD --network {network}{seeds_flag} --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS`{seeds_at}, with every mr1 card in this kit as `--card` except one a move marked (its set id and digest lines marked just 'old set <set id>', or the card \"old set <set id>: keep until …\": a set this one replaced) and one marked \"old set …, replaced by D\", on the card or its lines, when card D, the card with that digest, is neither the new card nor given here (an earlier card of a set a move replaced; any other card so marked is this set's, and is given) (one `--card MR1_CARD` each, MR1_CARD one quoted value each, a chunked card's strings together; never an md1 card), {seeds_gloss}THEIR_KIT_MK1_PLATES this kit's mk1 plates, except those a move marked \"old …: keep until …\" and those kept with a card left out above, and those that came with the new card, your own new seat's too (the older plates name the older card), one quoted value each, and, where the kit sheet that came with the new card gives this kit no `--seat-check` value, the `[fingerprint/path]xpub` record of each of your seats that a shape of the new card uses and whose mk1 plate is not among those, at that seat's path on the new card (the \"seat @<i> (letter <L>): origin path\" line of that kit sheet): your signer's for a seat your seed fills, and the hot device's for the hot seat (one quoted value each), leaving `--keys` out when there is none, and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give and those the kit sheet that came with the new card gives, each with its flag: it must say the new card belongs to your set, and whether your seat is still live on it. 2. Put it in this kit, and keep this card too: late deposits can still arrive on it. 3. Tell the sender it is in your kit"
    )
}

/// **AT54** (spec §5d *Kit notes and pages*, L21638-21642).
pub const AT54: &str = "If a shape shows no funds: it may have been moved to a newer card that still uses your seed. Do not destroy any seed or plate because a balance is zero; ask the card's creator or check the journal";

/// An addendum's kit check line (spec §5d *Kit notes and pages*,
/// L21659-21677; Build impact (35)): today's §5c check line naming the
/// parent and every other card of the set in the kit. `record`: the
/// `"THEIR_DEVICE_RECORD" ` and `, THEIR_DEVICE_RECORD your signer's
/// record` parts, printed where today's rule prints them
/// (`kits::kit_gives_values` false).
pub fn addendum_check_line(network: Network, record: bool) -> String {
    let (rec_arg, rec_gloss) = if record {
        (
            "\"THEIR_DEVICE_RECORD\" ",
            ", THEIR_DEVICE_RECORD your signer's record",
        )
    } else {
        ("", "")
    };
    format!(
        "your check: `mr verify MR1_CARD --card CHAIN_CARD --network {network} --seeds - --keys THEIR_KIT_MK1_PLATES {rec_arg}THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED), with every other card of this set in this kit as `--card` (one `--card CHAIN_CARD` each), MR1_CARD being this card's strings, CHAIN_CARD another card's strings (one quoted value each; a chunked card's strings together), THEIR_OWN_SEED your seed's words or its ms1 plate, THEIR_KIT_MK1_PLATES this kit's mk1 plates (one quoted value each){rec_gloss} and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds. {NEW_SEAT_PLATES}"
    )
}

/// **AT19**, `--room`'s help on `create` and `upgrade`, both forms of help
/// (spec §7 `create`, L26435-26448), its `\"` read as `"`.
pub const ROOM_HELP: &str = "The slots kept for later shapes (create's default 16, upgrade's 0). Above 0, every kit keeps every later card of this set, and `mr` prints \"this set may have addenda\" wherever the card is read. At 0 no addendum can be made: any later shape or seat needs a full move (a room successor; never a new first card from these seeds at round 0, which repeats this set's keys). Keep the default unless you have a reason to change it, such as: on `create`, 0 when no later shape or person will ever be added to this set (no \"may have addenda\" line, no later cards to keep); more than 16 when you expect later shapes to need more (a shape takes up to 32 slots, a card at most 256 in all, its own shapes' slots included, and a chain at most 8 shapes); on `upgrade`, more than 0 when you may add a shape or person later (refused unless the md1 card uses the Refugium path convention)";

/// `create`'s slot-table line (spec §5a, L13327-13330), in place of the
/// line before fold J.
pub const SLOT_TABLE_LINE: &str = "the slot table can never change for this set: a new slot needs a new shape, on an addendum card while the set has room, or a room successor or a new set on new origin paths (new mk1 plates and a new card, §4, §5d)";

/// One line of `mr procedure`'s list (spec §5d *Kit notes and pages*,
/// L21679-21681): "\<name\>: \<title\>".
pub fn procedure_list_line(name: &str, title: &str) -> String {
    format!("{name}: {title}")
}

/// `mr procedure`'s unknown-name refusal, usage, exit 64 (spec §5d,
/// L21689-21691). The name is never printed (§7's output allowlist, E47:
/// it may be pasted seed words), so the spec's "\<name\>" is named by its
/// position.
pub const UNKNOWN_PROCEDURE: &str = "no procedure page has the name given (argument 1, not echoed): run `mr procedure` for the list";

/// The re-mint note's keys clause on a later card (J1 plan Q4), after
/// "set id S"; `sheet` is `kits::remint_sheet_keys(..)`'s clause or "".
pub fn remint_later_keys(sheet: &str) -> String {
    format!(
        "the card does not record its inputs, so keep with this kit the cards it was made from (below), the key of every cold seat its shapes use (`--keys`: its mk1 plate where one was minted, else its key record; a seed never supplies a cold seat's key, and the hot seat's comes from the hot child; a seat whose declared fingerprint came from its seed, by its mk1 plate minted with that fingerprint, else by its record with that seed given in `--seeds` from the kit that holds it, never stored with this one{sheet}) and these: "
    )
}

/// The re-mint note's item for the seats whose letter a later card's run
/// read (J1 plan Q4): `seats` ascending, non-empty.
pub fn remint_letter_seats(seats: &[u8]) -> String {
    let at: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    let (what, them) = if seats.len() == 1 {
        (format!("the letter of seat {}", at[0]), "its seed")
    } else {
        (
            format!("the letters of seats {}", crate::seeds::and_list(&at)),
            "each seat's seed",
        )
    };
    format!("{what} (`--word1 @<i>=` with word 1 of {them}, or that seed in `--seeds`)")
}

// ---- fold J slice J2 ----
// Spec §5e (`design/SPEC_refugium_mr1.md`, lines at `d7447993`). Every
// function returns the text as printed, without "mr: " or "warning: " (the
// CLI adds them); a refusal of several lines is one `String`, its lines
// joined by "\n" (the CLI prints "mr: " before the first line only).
// `<x>` is filled by the caller's inputs; CAPITALS (`KEY`, `WORD1`,
// `MR1_CARD`), `<file>`, `<L>`, `<fp>` and "…" print as written.

/// Letters as `--root-letters` takes them back (spec §5e *The new-root
/// form*, part 1b): capitals, each once, ascending, comma-separated
/// ("B,D"). `letters` in any order, repeats allowed.
pub fn letters_csv(letters: &[u8]) -> String {
    let mut v: Vec<u8> = letters.to_vec();
    v.sort_unstable();
    v.dedup();
    v.iter()
        .map(|&l| letter_char(l).to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Letters joined as a list ("B", "B and D", "B, C and D"), each once,
/// ascending.
fn letters_list(letters: &[u8]) -> String {
    let mut v: Vec<u8> = letters.to_vec();
    v.sort_unstable();
    v.dedup();
    let cs: Vec<char> = v.iter().map(|&l| letter_char(l)).collect();
    crate::seeds::and_list(&cs)
}

/// Seats joined as a list ("@0", "@0 and @1", "@0, @1 and @2"), in the
/// order given.
fn seats_list(seats: &[u8]) -> String {
    let at: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
    crate::seeds::and_list(&at)
}

/// AT17's way out (spec §5e *Letters run out*, L22639-22645): it
/// continues AT17's first sentence on the same line, in every form.
pub const AT17_WAY_OUT: &str = " The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys";

/// **AT17** whole (spec §5e *Letters run out*; §5d *Fresh letters*, "When
/// no letter is fresh", amended by §5e item 2): its first sentence for
/// `what`, then its way out. `used` ascending. Every `create` refusal that
/// printed [`at17_first`] in J1 prints this.
pub fn at17(what: NoLetterFor, used: &[u8]) -> String {
    format!("{}{AT17_WAY_OUT}", at17_first(what, used))
}

/// AT17 whole in its "for \<what\>" form (spec §5e *AT21*, *Letters
/// short*): `what` as [`at21_short_what`] prints it.
pub fn at17_for(what: &str, used: &[u8]) -> String {
    format!("{}{AT17_WAY_OUT}", at17_sentence(what, used))
}

/// AT21's *Letters short* \<what\> (spec §5e *AT21*, L22420-22425): "seat
/// @\<i\>" for each seat of \<R\> the letters step could not give a letter,
/// in seat order, then "the new person's seat @\<s\>" for each added seat
/// it could not, joined by "and" (" and " between every two items).
pub fn at21_short_what(seats: &[u8], added: &[u8]) -> String {
    seats
        .iter()
        .map(|i| format!("seat @{i}"))
        .chain(added.iter().map(|s| format!("the new person's seat @{s}")))
        .collect::<Vec<_>>()
        .join(" and ")
}

/// The head of a composed `create` command (spec §5d *The successor
/// command*, Inputs and part 1; §5e part 1b): what AT21's option (1)
/// command and every composed successor command share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainCmdHead {
    /// \<card strings\>: the strings of the live base card among the cards
    /// the run was given (printed as a flag's value, [`card_value`]).
    pub card_strings: Vec<String>,
    /// \<chain flags\>' cards: each other card the run was given, retired
    /// cards included, in run order (each printed `--card <value>`).
    pub other_cards: Vec<Vec<String>>,
    /// \<chain flags\>' `--no-other-addenda`: true when none of
    /// `other_cards` is an addendum of the live base card.
    pub no_other_addenda: bool,
    /// \<chain flags\>' `--no-other-retired-cards`: true when the live base
    /// card is a successor (plan-owned erratum, Fable whole-diff fold J
    /// create I-1).
    pub no_other_retired_cards: bool,
    /// The run's network: `--network <net>` prints when it is not main.
    pub network: Network,
    /// Part 1b: the run's `--root-letters` values, when given (one "
    /// --root-letters \<value\>" per value, [`RootLetters::values`]; W-14
    /// stage 1).
    pub root_letters: Option<RootLetters>,
}

impl ChainCmdHead {
    /// "\<card strings\> \<chain flags\>[ --network \<net\>][ --root-letters
    /// \<value\> …]", after the verb's flag.
    fn tail(&self) -> String {
        let mut v = vec![card_value(&self.card_strings)];
        v.extend(
            self.other_cards
                .iter()
                .map(|c| format!("--card {}", card_value(c))),
        );
        if self.no_other_addenda {
            v.push("--no-other-addenda".to_owned());
        }
        if self.no_other_retired_cards {
            v.push("--no-other-retired-cards".to_owned());
        }
        if self.network != Network::Main {
            v.push(format!("--network {}", self.network));
        }
        if let Some(rl) = &self.root_letters {
            v.push(rl.flags());
        }
        v.join(" ")
    }
}

/// AT21's option (1) command (spec §5e *AT21*, its first bullet; §5e item
/// 8): "`mr create --addendum-to <card strings> <chain flags>[ --network
/// <net>][ --root-letters <value> …] …`", in one backtick pair.
pub fn addendum_command(head: &ChainCmdHead) -> String {
    format!("`mr create --addendum-to {} …`", head.tail())
}

/// A composed successor command's inputs (spec §5d *The successor
/// command*, parts 1 to 7, with §5e's part 1b, part 3's new-root form and
/// part 4a). The row that prints it decides each input (sections A and N
/// of the J2 plan); the composer decides nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuccessorCmd {
    /// Parts 1 and 1b.
    pub head: ChainCmdHead,
    /// The kind: true for a room successor (parts 2 and 6).
    pub room: bool,
    /// Part 3's new-root form: \<map\>, one item per card seat of the
    /// successor in card seat order, `Some(letter)` or `None` for `hot`
    /// (spec §5e *The new-root form*, part 3). `None`: part 3 does not
    /// print.
    pub new_root_map: Option<Vec<Option<u8>>>,
    /// Part 4: each seat of \<R\> but `@<h>`; printed ascending.
    pub replaced: Vec<u8>,
    /// Part 4a: each seat the addendum run adds; printed ascending.
    pub added: Vec<u8>,
    /// Part 5: `(h, clause)`. H-K, H-S and H-N print "--replace @\<h\>"
    /// then the clause's hot flags ([`hot_flags`]); H-R its hot flags
    /// alone. `None`: no hot clause.
    pub hot: Option<(u8, HotClauseIn)>,
}

/// The successor command (spec §5d *The successor command*; §5e part 1b,
/// part 3, part 4a and item 8): its parts in order 1, 1b, 2, 3, 4, 4a, 5,
/// 6, 7, one space between parts, the whole inside one backtick pair that
/// opens before `mr` and closes after part 7's "…".
pub fn successor_command(c: &SuccessorCmd) -> String {
    let mut v = vec![format!("mr create --supersedes {}", c.head.tail())];
    if c.room {
        v.push("--room 16".to_owned());
    }
    if let Some(map) = &c.new_root_map {
        let items: Vec<String> = map
            .iter()
            .map(|x| x.map_or_else(|| "hot".to_owned(), |l| letter_char(l).to_string()))
            .collect();
        v.push(format!(
            "--root - --root-first-card --seat-map {}",
            items.join(",")
        ));
    }
    let mut r = c.replaced.clone();
    r.sort_unstable();
    r.dedup();
    for i in r {
        v.push(format!("--replace @{i} --keys @{i}=KEY --word1 @{i}=WORD1"));
    }
    let mut add = c.added.clone();
    add.sort_unstable();
    add.dedup();
    for s in add {
        v.push(format!("--keys @{s}=KEY --word1 @{s}=WORD1"));
    }
    if let Some((h, hc)) = &c.hot {
        match hc.clause {
            HotClause::Room => v.push(hot_flags(hc)),
            _ => v.push(format!("--replace @{h} {}", hot_flags(hc))),
        }
    }
    if c.room {
        v.push("--shapes <file>".to_owned());
    }
    v.push("…".to_owned());
    format!("`{}`", v.join(" "))
}

/// H-S's new-root source line (spec §5e *The new-root form*): `p_prime`
/// is \<P'\>, the letter `@<p>` took.
pub fn hs_new_root_source_line(p_prime: &str) -> String {
    format!(
        "seed {p_prime} is the new root's child: `create` derives it; give no seed and no records for it"
    )
}

/// The consent-flag clause of AT18's line 4 and AT21's `<file>` clause
/// (spec §5e item 9; AT18 line 4; AT21), with its leading space.
pub const CONSENT_CLAUSE: &str = " (… also takes every consent flag, such as `--hot-cold-seed`, that this run was given or that a card of this set was made with, as its kit notes list them; the successor holds every shape on one card and checks them together, so it may still refuse, naming a flag and why, before anything is made: add the flag if you accept it, and run the command again)";

/// AT18's hot line, line 3 (spec §5e *No room*): `h` the hot seat, `j`
/// the hot entry's index, `c` H-R's input. AT21's *Hot seat not in
/// \<seats\>* prints it too.
pub fn at18_hot_line(h: u8, j: u32, c: &HotClauseIn) -> String {
    format!(
        "seat @{h} is the hot seat: the successor derives its key at the new round from the same child, {}/{}/{j}: give `{}`, {}",
        c.parent,
        c.len,
        hot_flags(c),
        source_line(c)
    )
}

/// **AT29** (spec §5e *AT29*): seat `seat` (letter `letter`) is root-made
/// and on no signer of the creator's; `path` as in AT76, `network` printed
/// even when it is main.
pub fn at29(seat: u8, letter: u8, path: &str, network: Network) -> String {
    at29_for_roots(seat, letter, path, network, None)
}

pub(crate) fn at29_for_roots(
    seat: u8,
    letter: u8,
    path: &str,
    network: Network,
    roots: Option<&RootLetters>,
) -> String {
    let plate = match roots {
        Some(RootLetters::PerRoot(map)) => map
            .iter()
            .find(|(_, ls)| ls.contains(&letter))
            .map(|(n, _)| format!("root {n} plate")),
        _ => None,
    };
    let plate = plate.as_deref().unwrap_or("root plate");
    let l = letter_char(letter);
    format!(
        "seat @{seat} (letter {l}) is root-made and on no signer of yours: get its key at {path} in one of two ways: take the {plate} out, run `mr child --network {network} --letters {l}`, load the words on a new or empty signer, or on one whose every other seed is written down elsewhere, at this sitting with the passphrase that seed was given when it was made, or with none if it was given none, export the key, and wipe that signer; or ask its holder to export it from their own plate"
    )
}

/// One seat of AT18's line 2 (spec §5e *No room*, line 2): its AT76 line,
/// and its AT29 line after it when `at29` (the caller decides AT29's
/// condition, spec §5e *AT29*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportLine {
    /// The card seat.
    pub seat: u8,
    /// Its letter, or `None` for AT76's no-letter form.
    pub letter: Option<u8>,
    /// Its path at the successor's round, filled.
    pub path: String,
    /// Whether AT29 follows (needs `letter`).
    pub at29: bool,
}

/// AT18's first sentence's two forms (spec §5d; §5e *No room*, line 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At18First {
    /// "its shapes need \<n\> slots and this set has \<r\> left."
    Slots {
        /// \<n\>.
        need: u16,
        /// \<r\>.
        left: u16,
    },
    /// "this set's chain has 8 shapes, the most one chain holds."
    EightShapes,
}

/// AT18's inputs (spec §5e *No room*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct At18In {
    /// Line 1's first sentence.
    pub first: At18First,
    /// Line 2: each card seat of the live chain but `@<h>`, ascending, then
    /// each seat the addendum run adds, ascending, in this order.
    pub exports: Vec<ExportLine>,
    /// Line 3, on a card with a hot seat: `(h, j, H-R's input)`. The
    /// command then carries H-R.
    pub hot: Option<(u8, u32, HotClauseIn)>,
    /// Line 4's command, parts 1 and 1b.
    pub head: ChainCmdHead,
    /// Line 4's command, part 4a: the seats the addendum run adds.
    pub added: Vec<u8>,
}

/// AT18's line 1 after its first sentence (spec §5e *No room*, line 1),
/// with its leading space.
pub const AT18_ROOM_TEXT: &str = " Room is the spare slots kept at the first card so that a later shape's addresses never collide with an earlier one's. You do not need a new wallet: a room successor ";

/// What a room successor keeps and changes, up to the lines of AT76: the end
/// of [`AT18_ROOM_TEXT`] and of [`no_new_seat_warning`]'s first line.
const ROOM_SUCCESSOR_KEEPS: &str = "keeps your seeds, ms1 plates, root plate and letters, and gives every seat a new round, so new keys, new addresses and new mk1 plates, with fresh room; the funds are swept into it and each signer registers the new card. First each holder exports their seat's key at its new path:";

/// AT18's line 5 (spec §5e *No room*).
pub const AT18_LINE5: &str = "Or start a new seed set with new seeds, giving every card of this set as `--sibling`. Never make a new first card from these seeds at round 0: it repeats this set's keys";

/// **AT18** whole (spec §5e *No room*, lines 1 to 5), its lines joined by
/// "\n": line 1 (its first sentence and the room text), line 2 (AT76, and
/// AT29 where it applies, per seat), line 3 (the hot line, on a card with
/// a hot seat), line 4 ("Then run " and a room successor's command, \<R\>
/// empty, then the slots or 8-shapes `<file>` clause, the consent-flag
/// clause and "."), line 5. Line 4 is always the command: step 3 refuses
/// an addendum run whose cards name no one live base card before step 7
/// (FOLLOWUPS `mr-fold-j2-spec-r4-deferred-minors` N2).
pub fn at18(x: &At18In) -> String {
    let first = match x.first {
        At18First::Slots { need, left } => at18_slots(need, left),
        At18First::EightShapes => AT18_EIGHT_SHAPES.to_owned(),
    };
    let mut lines = vec![format!("{first}{AT18_ROOM_TEXT}{ROOM_SUCCESSOR_KEEPS}")];
    lines.extend(room_successor_lines(x));
    lines.push(AT18_LINE5.to_owned());
    lines.join("\n")
}

/// AT18's lines 2 to 4: the exports, the hot line, the command.
fn room_successor_lines(x: &At18In) -> Vec<String> {
    let mut lines = Vec::new();
    for e in &x.exports {
        debug_assert!(
            !e.at29 || e.letter.is_some(),
            "AT29 needs the seat's letter"
        );
        lines.push(at76(e.seat, e.letter, &e.path));
        if let (true, Some(l)) = (e.at29, e.letter) {
            lines.push(at29_for_roots(
                e.seat,
                l,
                &e.path,
                x.head.network,
                x.head.root_letters.as_ref(),
            ));
        }
    }
    if let Some((h, j, c)) = &x.hot {
        lines.push(at18_hot_line(*h, *j, c));
    }
    let cmd = successor_command(&SuccessorCmd {
        head: x.head.clone(),
        room: true,
        new_root_map: None,
        replaced: Vec::new(),
        added: x.added.clone(),
        hot: x.hot.as_ref().map(|(h, _, c)| (*h, c.clone())),
    });
    let file = match x.first {
        At18First::Slots { .. } => {
            ", <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats) and the shapes this addendum was to add; a room successor takes every shape from <file>, and one left out is dropped"
        }
        At18First::EightShapes => {
            ", <file> holding at most 8 shapes, in card seats: the shapes of this set's chain you keep (the predecessor's and each addendum's) and the shapes this addendum was to add; a room successor takes every shape from <file>, and one left out is dropped"
        }
    };
    lines.push(format!("Then run {cmd}{file}{CONSENT_CLAUSE}."));
    lines
}

/// The shapes that the check of an addendum refuses at the kits, and where:
/// shapes with no new seat (errata E156).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedShapes {
    /// Each kit whose check is refused, and the shapes it is refused for.
    pub kits: Vec<(String, Vec<RefusedShape>)>,
}

/// One such shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedShape {
    /// "shape 0", "shape 0 of card \<digest\>".
    pub name: String,
    /// Its card seats.
    pub seats: Vec<u8>,
    /// The digest of its card, when it is an earlier addendum's.
    pub card: Option<String>,
}

impl RefusedShapes {
    /// The kits' names.
    fn names(&self) -> Vec<&str> {
        self.kits.iter().map(|(n, _)| n.as_str()).collect()
    }

    /// The shapes of all the kits, each once.
    fn shapes(&self) -> Vec<RefusedShape> {
        let mut out: Vec<RefusedShape> = Vec::new();
        for s in self.kits.iter().flat_map(|(_, v)| v) {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
        out
    }
}

/// Why such a check is refused, for the plates of `whose`.
fn no_new_seat_why(shapes: &[RefusedShape], whose: &str) -> String {
    let named: Vec<String> = shapes
        .iter()
        .map(|s| {
            let what = if s.seats.len() == 1 { "seat" } else { "seats" };
            format!("{} ({what} {})", s.name, seats_list(&s.seats))
        })
        .collect();
    let (takes, its) = if shapes.len() == 1 {
        ("takes", "its own wallet, as that shape has no new seat")
    } else {
        (
            "take",
            "their own wallets, as those shapes have no new seat",
        )
    };
    format!(
        "exit 1, also when every plate is right: {} {takes} keys from older wallets that no plate of {whose} ties together, and none names {its}. No plate of {whose} cures it",
        crate::seeds::and_list(&named)
    )
}

/// The note beside the check line of a kit whose check of the new card is
/// refused.
pub fn no_new_seat_note(shapes: &[RefusedShape]) -> String {
    format!(
        "`mr verify` of this card with this kit's mk1 plates is refused, {}; make a successor card in its place: see the warning of the `create` run that made this card",
        no_new_seat_why(shapes, "this kit")
    )
}

/// The same after the closing list's line on the holders' checks.
pub fn no_new_seat_item(x: &RefusedShapes) -> String {
    format!(
        "at {} that run is refused, {}; make a successor card in its place: see the warning of this run",
        kits_of(&x.names()),
        no_new_seat_why(&x.shapes(), "theirs")
    )
}

/// The warning of `create` on an addendum of which a kit's check is refused
/// (errata E156), its lines joined by "\n" as AT18's: why,
/// then AT18's lines 2 to 4, the room successor's exports and command, then a
/// line on each earlier addendum that is refused too. `way` is AT18's input in
/// the slots form.
pub fn no_new_seat_warning(x: &RefusedShapes, way: &At18In) -> String {
    let mut lines = vec![format!(
        "at {} `mr verify` of this addendum with the kit's mk1 plates is refused, {}: only plates made again could, `mr` refuses such a one beside the old plate of the same key, and untied ones can pass with wrong keys too. Do not use this addendum. Make a successor card in its place, or an addendum in which each such shape itself has a new seat, one that no card of this set has: that seat's mk1 plate names the shape's wallet, and a new seat in another shape does not help. A room successor {ROOM_SUCCESSOR_KEEPS}",
        kits_of(&x.names()),
        no_new_seat_why(&x.shapes(), "theirs")
    )];
    lines.extend(room_successor_lines(way));
    let mut old: Vec<String> = Vec::new();
    for d in x.shapes().into_iter().filter_map(|s| s.card) {
        if !old.contains(&d) {
            old.push(d);
        }
    }
    if !old.is_empty() {
        let (cards, that, it) = if old.len() == 1 {
            ("card", "that card", "it")
        } else {
            ("cards", "those cards", "them")
        };
        lines.push(format!(
            "No successor cures {cards} {}: give the successor's check every other card of this set, and leave out {that} and the mk1 plates that came with {it}, since a check that has {that} too is refused for {that} alone",
            crate::seeds::and_list(&old)
        ));
    }
    lines.join("\n")
}

/// "the kit of alice", "the kits of alice and bob".
fn kits_of(names: &[&str]) -> String {
    format!(
        "the {} of {}",
        if names.len() == 1 { "kit" } else { "kits" },
        crate::seeds::and_list(names)
    )
}

/// A seat AT21's option (2) adds (spec §5e *AT21*, *Letters*): the seat
/// the addendum run adds, its new letter from the letters step, and
/// whether the new root fills it (its letter in the addendum run is listed
/// by a `creator` or `heir` role).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At21Added {
    /// `@<s>`.
    pub seat: u8,
    /// Its new letter, \<L+\> for the first.
    pub letter: u8,
    /// Filled by the new root's child (else an ordinary seed).
    pub root_fills: bool,
}

/// AT21 (2)'s hot seat (spec §5e *AT21*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At21Hot {
    /// `@<h>` in \<seats\>: part 5 is H-S (`clause`, its `new_parent` \<P'\>
    /// the letter `@<p>` took), and the line ends "; " and H-S's new-root
    /// source line (*The hot source line*).
    InSeats {
        /// `@<h>`.
        h: u8,
        /// H-S's input.
        clause: HotClauseIn,
    },
    /// `@<h>` not in \<seats\> (*Hot seat not in \<seats\>*): AT18's hot line
    /// and ". " print before "make the new root", and part 5 is H-R.
    NotInSeats {
        /// `@<h>`.
        h: u8,
        /// The hot entry's index \<j\>.
        j: u32,
        /// H-R's input.
        clause: HotClauseIn,
    },
}

/// AT21's option (2) (spec §5e *AT21*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum At21Option2 {
    /// *Without `--root-letters`*: the run was not given `--root-letters`.
    WithoutRootLetters,
    /// *No seat for a new root*: given `--root-letters`, \<seats\> empty and
    /// no added seat the new root fills; option (2) is not printed.
    NoSeatForNewRoot,
    /// *Letters short*: the letters step gives fewer letters than it needs.
    LettersShort {
        /// \<seats\> (as [`At21Option2::Room`]'s).
        seats: Vec<u8>,
        /// The seats of \<R\> the step could not give a letter, in seat
        /// order.
        short_seats: Vec<u8>,
        /// The added seats it could not give a letter, ascending.
        short_added: Vec<u8>,
        /// The used letters, ascending (AT17's \<list\>).
        used: Vec<u8>,
    },
    /// The room successor with a new root, its command printed.
    Room {
        /// \<seats\>: every root-made seat, ascending (empty: "(none is left
        /// on this set's live cards)"). \<R\> = \<seats\>.
        seats: Vec<u8>,
        /// Part 3's \<map\>, one item per card seat of the successor
        /// (`None` = `hot` at `@<h>`).
        map: Vec<Option<u8>>,
        /// Each seat the addendum run adds, ascending.
        added: Vec<At21Added>,
        /// The hot seat, on a card with one whose shapes use it.
        hot: Option<At21Hot>,
        /// The `<file>` clause's 8-shapes form (J2-PLAN-OPEN Q1 = A: the
        /// chain holds 8 shapes, or its shapes and the addendum's number
        /// more than 8).
        eight_shapes: bool,
    },
}

/// AT21's inputs (spec §5e *AT21*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct At21In {
    /// \<card strings\>, \<chain flags\>, the network and part 1b, shared
    /// by option (1)'s command and option (2)'s.
    pub head: ChainCmdHead,
    /// \<free letters\>: every fresh letter, ascending.
    pub free: Vec<u8>,
    /// `Some(h)` on a card with a hot seat (the parenthesis's ", the hot
    /// seat @\<h\> included when root 1 made its parent").
    pub hot_seat: Option<u8>,
    /// Option (2)'s form.
    pub option2: At21Option2,
    /// AT18 would refuse this addendum (spec §5e *AT21*, *No room*, either
    /// form; review r1 `front` I1, owner a): option (1) is not printed, and
    /// the line opens "…, and this set's chain has no room for this
    /// addendum. A new root for the whole set: ". Never with
    /// [`At21Option2::NoSeatForNewRoot`] (AT18 prints in place of AT21).
    pub no_room: bool,
}

/// The `<file>` clause of AT21's option (2) (spec §5e *AT21*, *Letters*
/// and J2-PLAN-OPEN Q1 = A's *Eight shapes*), without the consent-flag
/// clause.
fn at21_file(added: &[At21Added], eight_shapes: bool) -> String {
    let who = match added {
        [] => String::new(),
        [one] => format!(
            "with the new person's seat added as seat @{}, filled by {} at {}",
            one.seat,
            if one.root_fills {
                "the new root's child"
            } else {
                "an ordinary seed"
            },
            letter_char(one.letter)
        ),
        several => format!(
            "with the new people's seats added as seats {}, each filled as part 4a gives it",
            seats_list(&several.iter().map(|a| a.seat).collect::<Vec<_>>())
        ),
    };
    let tail = "; a room successor takes every shape from <file>, and one left out is dropped";
    if eight_shapes {
        let who = if who.is_empty() {
            who
        } else {
            format!(", {who}")
        };
        format!(
            ", <file> holding at most 8 shapes, in card seats: the shapes of this set's chain you keep (the predecessor's and each addendum's) and the shapes this addendum was to add{who}{tail}"
        )
    } else {
        let who = if who.is_empty() {
            who
        } else {
            format!(" {who}")
        };
        format!(
            ", <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats){who}{tail}"
        )
    }
}

/// **AT21** (spec §5e *AT21*, every form): one line. Option (1) prints
/// unless `no_room` (*No room*); option (2) as [`At21Option2`] gives it.
/// The root is root 1 (spec: "\<n\> is 1 (the first `--root -`)").
pub fn at21(x: &At21In) -> String {
    at21_with_seats(x, &[], None)
}

/// Use the old live letters, including the parent of a hot seat, to
/// attribute the replacement seats without changing the successor map.
pub(crate) fn at21_with_seats(x: &At21In, old: &[Option<u8>], parent: Option<u8>) -> String {
    let opt1 = format!(
        "a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter ({}), keep its ms1 plate, write it in the journal, and run {}",
        letters_list(&x.free),
        addendum_command(&x.head)
    );
    let paren = |seats: &[u8]| -> String {
        if seats.is_empty() {
            "(none is left on this set's live cards)".to_owned()
        } else {
            match x.hot_seat {
                Some(h) => format!(
                    "({}, the hot seat @{h} included when root 1 made its parent)",
                    seats_list(seats)
                ),
                None => format!("({})", seats_list(seats)),
            }
        }
    };
    // Spec §5e *AT21*, *No room* (review r1 `front` I1, owner a): when AT18
    // would refuse the addendum, option (1) is not printed and option (2)'s
    // text follows this opener from "a room successor (a full move)" on.
    let open = if x.no_room {
        "a root makes seeds at its first card only, so root 1 cannot back a new seat here, and this set's chain has no room for this addendum. A new root for the whole set: ".to_owned()
    } else {
        format!("{opt1} without `--root`; or (2) a new root for the whole set: ")
    };
    let lead = |seats: &[u8]| -> String {
        let made = match &x.head.root_letters {
            Some(RootLetters::PerRoot(roots)) if !old.is_empty() => {
                let groups = roots
                    .iter()
                    .map(|(number, letters)| {
                        let group: Vec<_> = seats
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let letter = if Some(i) == x.hot_seat {
                                    parent
                                } else {
                                    old.get(usize::from(i)).copied().flatten()
                                };
                                letter.is_some_and(|l| letters.contains(&l))
                            })
                            .collect();
                        let list = if group.is_empty() {
                            "no live seats".into()
                        } else {
                            seats_list(&group)
                        };
                        format!("root {number}: {list}")
                    })
                    .collect::<Vec<_>>();
                format!("every root-made seat ({})", groups.join("; "))
            }
            Some(RootLetters::PerRoot(_)) => {
                format!("every root-made seat ({})", seats_list(seats))
            }
            _ => format!("every seat root 1 made {}", paren(seats)),
        };
        format!(
            "{open}a room successor (a full move) that replaces {made} with a new root's children, gives every other seat a new round, and sweeps every shape: new seeds and plates for each holder of those seats, a new key export for every other holder: "
        )
    };
    match &x.option2 {
        At21Option2::WithoutRootLetters => format!(
            "{open}a room successor (a full move) that replaces every seat root 1 made with a new root's children, gives every other seat a new round, and sweeps every shape: run this command again with the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, and it prints that successor's command"
        ),
        At21Option2::NoSeatForNewRoot => {
            // Spec §5e *AT21*, *No room*: with no room the caller prints AT18
            // in place of AT21.
            debug_assert!(!x.no_room, "AT21 without either option");
            format!(
                "{opt1}. A new root would make no seed here: a root makes only the creator's and the heirs' seeds"
            )
        }
        At21Option2::LettersShort {
            seats,
            short_seats,
            short_added,
            used,
        } => format!(
            "{}{}",
            lead(seats),
            at17_for(&at21_short_what(short_seats, short_added), used)
        ),
        At21Option2::Room {
            seats,
            map,
            added,
            hot,
            eight_shapes,
        } => {
            let h = match hot {
                Some(At21Hot::InSeats { h, .. }) => Some(*h),
                _ => None,
            };
            let replaced: Vec<u8> = seats.iter().copied().filter(|&i| Some(i) != h).collect();
            let mut letters: Vec<u8> = replaced
                .iter()
                .filter_map(|&i| map.get(usize::from(i)).copied().flatten())
                .collect();
            letters.extend(added.iter().filter(|a| a.root_fills).map(|a| a.letter));
            // Spec §5e *AT21*, *No seat for a new root*: with no letter for
            // the new root the caller passes `NoSeatForNewRoot` instead.
            debug_assert!(
                !letters.is_empty(),
                "AT21 (2) with no letter for the new root"
            );
            let cs: Vec<char> = letters.iter().map(|&l| letter_char(l)).collect();
            let hot_line = match hot {
                Some(At21Hot::NotInSeats { h, j, clause }) => {
                    format!("{}. ", at18_hot_line(*h, *j, clause))
                }
                _ => String::new(),
            };
            let cmd = successor_command(&SuccessorCmd {
                head: x.head.clone(),
                room: true,
                new_root_map: Some(map.clone()),
                replaced,
                added: added.iter().map(|a| a.seat).collect(),
                hot: match hot {
                    Some(At21Hot::InSeats { h, clause }) => Some((*h, clause.clone())),
                    Some(At21Hot::NotInSeats { h, clause, .. }) => Some((*h, clause.clone())),
                    None => None,
                },
            });
            let source = match hot {
                Some(At21Hot::InSeats { clause, .. }) => {
                    format!("; {}", hs_new_root_source_line(&clause.new_parent))
                }
                _ => String::new(),
            };
            format!(
                "{}{hot_line}make the new root with letters {}, then run {cmd}{}{CONSENT_CLAUSE}{source}",
                lead(seats),
                crate::seeds::and_list(&cs),
                at21_file(added, *eight_shapes)
            )
        }
    }
}

/// **AT22** (spec §5e *AT22*): `kept` \<kept seats\>, `replaced` \<replaced
/// seats\> (empty: its empty form), `all` \<all root seats\>, each
/// ascending; `hot_card` a card with a hot seat (", the hot seat included
/// when your old root made its parent").
pub fn at22(kept: &[u8], replaced: &[u8], all: &[u8], hot_card: bool) -> String {
    let hot = if hot_card {
        ", the hot seat included when your old root made its parent"
    } else {
        ""
    };
    let k = seats_list(kept);
    let a = seats_list(all);
    if replaced.is_empty() {
        format!(
            "A new root cannot back seats {k}: they come from your old root's words, and this run gives the new root no seat (a seat replaced at its old letter keeps its seed; a co-signer's seat takes no root child). Leave out `--root -` and `--root-first-card`, or replace every seat your old root made ({a}{hot}) at a new letter each to have one new root back them all"
        )
    } else {
        let r = seats_list(replaced);
        format!(
            "A new root cannot back seats {k}: they come from your old root's words. Giving {r} a new root would leave you two root plates to guard, each backing part of the set. Give {r} an ordinary seed with its own plate, or replace every seat your old root made ({a}{hot}) to have one new root back them all"
        )
    }
}

/// **AT87c** (spec §5e *Root-made seats*; W-14 stage 1): `letter` the
/// lowest letter of `--root-letters` (the union of its values) that no seat
/// of the chain cards given has; `card_letters` every letter a seat of those
/// cards has.
pub fn at87c(letter: u8, card_letters: &[u8]) -> String {
    let l = letter_char(letter);
    format!(
        "`--root-letters`: letter {l} fills no seat of the cards given (their letters: {}). Copy the values again: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, or the bare list when the set has one root). If {l} is not in that line, give its values exactly; if it is, a successor replaced its seat, so give the retired card that has it with `--card`, or leave {l} out",
        letters_list(card_letters)
    )
}

/// **AT26b** (spec §5e *Root-made seats*, "Printed back"; W-14 stage 1):
/// `values` the run's `--root-letters` values (printed as part 1b prints
/// them, joined by " --root-letters "), `seats` every root-made seat,
/// ascending ("none" when empty).
pub fn at26b(values: &RootLetters, seats: &[u8]) -> String {
    let s = if seats.is_empty() {
        "none".to_owned()
    } else {
        seats_list(seats)
    };
    format!(
        "`{}`: root-made seats {s}; every other seat is an ordinary seed to this run. If the line \"later cards …\" in the kit notes of this set's newest card names a letter that is not in its root's value here, or a root that has no value here, stop and run `create` again with its `--root-letters` values as printed: a letter left out keeps that seat's old-root seed on this card",
        values.flags()
    )
}

/// **G31**'s root clause (spec §5e *Root-made seats*, "Printed back on every
/// later card"; W-14 stage 1): every `create --addendum-to` or `create
/// --supersedes` run's line, `values` the run's `--root-letters` values
/// (`None` without them). Information: it refuses nothing.
pub fn g31_root_values(values: Option<&RootLetters>) -> String {
    match values {
        Some(v) => {
            let n = v.roots().len();
            let word = if n == 1 { "root" } else { "roots" };
            format!(
                "root values given: `{}`; this set has {n} {word}. If the line \"later cards …\" in the kit notes of this set's newest card gives a root value that is not here, or other letters, stop and run `create` again with its values as printed: a value left out is lost from this card's notes and from every later kit's",
                v.flags()
            )
        }
        None => "root values given: none: this run reads this set as made without a root. If the kit notes of this set's newest card have a line \"later cards …\", stop and run `create` again with its flags as printed: a value left out is lost from this card's notes and from every later kit's".to_owned(),
    }
}

/// The `--seat-map` kept-seat refusal (spec §5e *`--seat-map` on a later
/// card*): item `k` (from 1) gives seat `seat` letter `m`, the cards give
/// it `l`.
pub fn seat_map_kept_seat(k: usize, seat: u8, m: u8, l: u8) -> String {
    let (m, l) = (letter_char(m), letter_char(l));
    format!(
        "`--seat-map`: item {k} gives seat @{seat} letter {m}, but this set's cards give it {l} and this run does not replace it: give {l} there (only a `--replace` seat takes a new letter)"
    )
}

/// One root's \<root n's letters\> (spec §5e *The move check T21 on a later
/// card*; W-14 stage 1): `(n, letters)`, the letters of root `n`'s
/// `--root-letters` value that a seat of the new card has, non-empty.
pub type RootCardLetters = (usize, Vec<u8>);

/// "with root \<n\>'s plate, `mr child --check --network \<net\> --letters
/// \<root n's letters\> \<tail\>`" for each root, ascending, joined by "; "
/// (AT28's and the successor's rehearsal line's \<root commands\>).
fn root_commands(roots: &[RootCardLetters], network: Network, tail: &str) -> String {
    let mut rs: Vec<&RootCardLetters> = roots.iter().collect();
    rs.sort_by_key(|(n, _)| *n);
    rs.iter()
        .map(|(n, ls)| {
            format!(
                "with root {n}'s plate, `mr child --check --network {network} --letters {} {tail}`",
                letters_csv(ls)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// AT28's one-root clause (spec §5e *The move check T21 on a later card*;
/// W-14 stage 1, errata E59 item 7): printed right after "deposit anything: "
/// when the run's `--root-letters` gives one root (the bare list, or a lone
/// `1:` value).
pub const AT28_ONE_ROOT: &str = "this run read `--root-letters` as one root, so if the line \"later cards …\" in the kit notes of this set's newest card says this set has two or more roots, stop and run `create` again with that line's `--root-letters` values as printed; otherwise ";

/// **AT28** (spec §5e *The move check T21 on a later card*; W-14 stage 1:
/// one command per root plate): `roots` each named root and its letters on
/// the new card (non-empty), `new_card` the new card's strings (printed
/// bare), `chain` \<chain cards\>' cards ([`chain_cards`]), `network`
/// printed even when it is main; `one_root` the run's `--root-letters` gives
/// one root, and then [`AT28_ONE_ROOT`] follows "deposit anything: ".
pub fn at28(
    roots: &[RootCardLetters],
    one_root: bool,
    network: Network,
    new_card: &[String],
    chain: &[Vec<String>],
) -> String {
    let tail = format!("{} {}", new_card.join(" "), chain_cards(chain));
    let clause = if one_root { AT28_ONE_ROOT } else { "" };
    format!(
        "before you engrave this card or deposit anything: {clause}take out each root plate below in turn and run its command, typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none): {}; each run must pass. If a run fails, a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again. Then put each root plate back",
        root_commands(roots, network, &tail)
    )
}

/// The successor's root rehearsal line (spec §5e; W-14 stage 1: one command
/// per root plate): `roots` as [`at28`]'s, `network` printed even when it is
/// main.
pub fn successor_rehearsal_line(network: Network, roots: &[RootCardLetters]) -> String {
    format!(
        "rehearse yearly, on the offline computer, each root plate named here in turn, its ms1 string at the prompt and that root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none): {}; each run must exit 0 (it prints no words). If a run fails, or you cannot recall a passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {}. Then wipe the offline computer: {}",
        root_commands(roots, network, "MR1_CARD"),
        crate::error::procedure_pointer(crate::error::Procedure::RehearsingTheRoot),
        crate::error::WIPE_LINE
    )
}

/// **AT27**'s line (spec §5e *`mr child --check` on a successor*; W-14
/// stage 3, section 3.2), in place of T17's: a failure.
pub fn at27(letter: u8) -> String {
    format!(
        "letter {} is on no seat of this card: a successor of this set replaced it, or no card of this set seated it; name in `--letters` only letters this card's seats have",
        letter_char(letter)
    )
}

/// **AT32** (spec §5e *New seats and replaced seats*): `create
/// --addendum-to`'s last line on stdout.
pub const AT32: &str =
    "next: put this card in every kit; see `mr procedure adding-a-person-addendum`";

// ---- fold J slice J2: flags (plan step F) ----------------------------------

/// "root 1" for one root, "roots 1 and 2" for several (spec §5e
/// *`--root-first-card`*: "with several roots, \"root `<n>`\" prints, in
/// both places, as \"roots\" followed by every root's number joined as a
/// list").
fn roots_named(roots: usize) -> String {
    if roots <= 1 {
        "root 1".to_owned()
    } else {
        let ns: Vec<usize> = (1..=roots).collect();
        format!("roots {}", crate::seeds::and_list(&ns))
    }
}

/// **AT23** (T25), refused, exit 8 (spec §5e *`--root-first-card`*): a `--root
/// -` run without `--root-first-card`; `roots` the number of `--root -`
/// given, `network` the run's network as `mr` prints it.
pub fn at23(roots: usize, network: &str) -> String {
    let r = roots_named(roots);
    format!(
        "`--root` makes the first card of a new seed set, and only that card. Type `--root-first-card` to confirm that no card has ever been made from {r} on {network} (a re-run at the first card's sitting is the same first card). `mr` cannot check this: it is your statement. If it is false, `create` makes again every seed {r} made before, at the same letters: a holder who has left, or a thief who took one of those seeds' plates or signers, then holds a key to the new set, and the new set shares seeds with the old one. To add to an existing set use `mr create --addendum-to` with ordinary seeds; a new root joins a set only on a successor that replaces every seat the old root made (`--supersedes --root - --root-first-card --replace …`)"
    )
}

/// **AT24**, `--root-first-card`'s help, both forms (spec §5e
/// *`--root-first-card`*).
pub const ROOT_FIRST_CARD_HELP: &str = "Confirm that this `--root` run is the root's first card on this network, or a re-run at that card's sitting. A statement, not a check. Confirming it falsely gives every seed the root made before to the new set again: a departed or stolen holder's letter is then a key to the new set";

/// ST-RR-14 (`design/SPEC_mr_sitting.md` §15): the help of `--root-record
/// <file>`.
pub const ROOT_RECORD_HELP: &str = "Read the roots of a seed set's first card from the hand-back file `mr-sitting sit` wrote: each root's letters, its grown seeds' indexes and fingerprints, and their seats' records; no root or seed is typed. In place of `--root -`; give `--root-first-card` with it. `-` reads stdin; a file named `-` is `./-`.";

/// **AT25** (T10; spec §5e *T10*): root `root`'s child is the key of seat
/// `@seat` of `what` ("set `<set id>`", "md1 `<policy id prefix>`" or "key
/// record", as T5 fills it).
pub fn at25(root: usize, seat: u8, what: &str) -> String {
    format!(
        "root {root} made seat @{seat} of {what}: a root makes seeds only at its first card; give that seat's key from its signer, or use a new root"
    )
}

/// **AT26** (spec §5e *`--root-first-card`*, "Printed back"): on stdout right
/// after root `root`'s line "root `<n>` has now made letters …".
pub fn at26(root: usize, network: &str) -> String {
    format!("root {root}: you attested this is its first card on {network}")
}

/// `--root-letters`' help, both forms (spec §5e *Root-made seats:
/// `--root-letters`*; W-14 stage 1), its `\"` read as `"`.
pub const ROOT_LETTERS_HELP: &str = "The letters your set's roots made, on a later card of a set made with `--root`: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value `<n>:<letters>` per root, or the bare list when the set has one root): `create` then prints each root's move check, and a new root (`--root -`) must replace every seat they fill";

/// The usage refusal of `--supersedes` with `--root -` and no
/// `--root-letters`, exit 2 (spec §5e *Root-made seats: `--root-letters`*,
/// "Required with `--supersedes` and `--root -`"; W-14 stage 1).
pub const ROOT_LETTERS_NEEDED: &str = "`--root` on `--supersedes` needs `--root-letters`, the letters your old roots made (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, or the bare list when the set has one root)): a new root must replace every seat they fill";

/// One `--root-letters` value (spec §5e *Root-made seats: `--root-letters`*;
/// W-14 stage 1): the bare list `<L>,<L>…` (`None`) or `<n>:<L>,<L>…`
/// (`Some(n)`), `n` 1 … 15 in decimal digits with no sign, no space and no
/// leading zero; the letters B … P, comma-separated, either case, each item
/// trimmed of spaces, a letter given twice counted once (1 … 15). Any other
/// value is the parser's refusal (invalid input, exit 2): its reason
/// [`ROOT_LETTERS_NONE`] when the letters part (the whole value, or what
/// follows its first `:`) is `none` in any case, spaces around it ignored,
/// else [`ROOT_LETTERS_VALUE`].
pub fn parse_root_letters(
    text: &str,
) -> Result<(Option<usize>, std::collections::BTreeSet<u8>), String> {
    let (n, list) = match text.split_once(':') {
        Some((n, list)) => (Some(n), list),
        None => (None, text),
    };
    if list.trim().eq_ignore_ascii_case("none") {
        return Err(ROOT_LETTERS_NONE.to_owned());
    }
    let n = match n {
        None => None,
        Some(n) => {
            let digits = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
            match n.parse::<usize>() {
                Ok(v) if digits && !n.starts_with('0') && (1..=15).contains(&v) => Some(v),
                _ => return Err(ROOT_LETTERS_VALUE.to_owned()),
            }
        }
    };
    let mut out = std::collections::BTreeSet::new();
    for item in list.split(',') {
        let mut cs = item.trim().chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) if ('B'..='P').contains(&c.to_ascii_uppercase()) => {
                out.insert(c.to_ascii_uppercase() as u8 - b'A');
            }
            _ => return Err(ROOT_LETTERS_VALUE.to_owned()),
        }
    }
    Ok((n, out))
}

/// The reason `mr` prints after "invalid value for '--root-letters
/// `<[N:]L,…>`' at position `<p>` (not echoed): " for any value but `none`
/// (spec §5e *Root-made seats: `--root-letters`*; W-14 stage 1).
pub const ROOT_LETTERS_VALUE: &str = "give root letters B to P, comma-separated; with two or more roots, one `--root-letters <n>:<letters>` per root, <n> from 1";

/// The parser's reason for a value whose letters part is `none` (spec §5e
/// *Root-made seats: `--root-letters`*: a root that made no seat, cut from
/// W-14, RF L233 (2)).
pub const ROOT_LETTERS_NONE: &str = "a root that made no seat is not taken: every root makes at least one seat on its first card, and its value lists its letters, as the line \"later cards …\" in the kit notes of this set's newest card prints them";

/// Refusal 1 of the `--root-letters` values read together (spec §5e
/// *Root-made seats*): a bare list given twice, or beside an `<n>:` value.
pub const ROOT_LETTERS_BARE_AND_PER_ROOT: &str = "`--root-letters`: give one bare list (a set with one root) or one `<n>:<letters>` per root, not both";

/// Refusal 2 (spec §5e *Root-made seats*): `n` the lowest root number given
/// twice.
pub fn root_letters_root_twice(n: usize) -> String {
    format!("`--root-letters`: root {n} is given twice: give one value per root")
}

/// Refusal 3 (spec §5e *Root-made seats*): `letter` the lowest letter in the
/// values of two roots, `n` < `m` the two lowest root numbers whose values
/// hold it.
pub fn root_letters_letter_in_two(letter: u8, n: usize, m: usize) -> String {
    format!(
        "`--root-letters`: letter {} is in the lists of roots {n} and {m}: one letter is one seed",
        letter_char(letter)
    )
}

/// Refusal 4 (spec §5e *Root-made seats*): `n` the lowest root number with
/// no value, `top` the highest number given.
pub fn root_letters_root_missing(n: usize, top: usize) -> String {
    format!("`--root-letters`: root {n} has no value: give one value per root, 1 … {top}")
}

/// The run's `--root-letters` values, read together (spec §5e *Root-made
/// seats: `--root-letters`*; W-14 stage 1): one bare list (a set with one
/// root, its root 1), or one value per root, by root number (a lone `1:`
/// value is a one-root set's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootLetters {
    /// One bare list.
    One(std::collections::BTreeSet<u8>),
    /// `<n>:` values, by `n`.
    PerRoot(std::collections::BTreeMap<usize, std::collections::BTreeSet<u8>>),
}

impl RootLetters {
    /// Every letter of every value: what fold J's `--root-letters` was, and
    /// what every rule that reads "`--root-letters`" reads (spec §5e).
    pub fn union(&self) -> std::collections::BTreeSet<u8> {
        match self {
            RootLetters::One(l) => l.clone(),
            RootLetters::PerRoot(m) => m.values().flatten().copied().collect(),
        }
    }

    /// Each root and its letters, ascending root number: the bare list is
    /// root 1's (spec §5e: "the bare list's root is root 1").
    pub fn roots(&self) -> Vec<(usize, std::collections::BTreeSet<u8>)> {
        match self {
            RootLetters::One(l) => vec![(1, l.clone())],
            RootLetters::PerRoot(m) => m.iter().map(|(n, l)| (*n, l.clone())).collect(),
        }
    }

    /// Each value as part 1b prints it (spec §5e *The new-root form*, part
    /// 1b): the bare list, or the `<n>:` values in ascending `n`, each as
    /// given (a lone `1:` value keeps its `1:`), its letters as
    /// [`letters_csv`] prints them.
    pub fn values(&self) -> Vec<String> {
        match self {
            RootLetters::One(l) => vec![letters_csv(&l.iter().copied().collect::<Vec<u8>>())],
            RootLetters::PerRoot(m) => m
                .iter()
                .map(|(n, l)| {
                    format!(
                        "{n}:{}",
                        letters_csv(&l.iter().copied().collect::<Vec<u8>>())
                    )
                })
                .collect(),
        }
    }

    /// The values as flags, "--root-letters \<value\>" each, joined by
    /// spaces ("--root-letters 1:B,D --root-letters 2:E"): AT26b's and
    /// G31's \<flags\>.
    pub fn flags(&self) -> String {
        self.values()
            .iter()
            .map(|v| format!("--root-letters {v}"))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Refusals 1 to 4 of the `--root-letters` values read together (spec §5e
/// *Root-made seats: `--root-letters`*; W-14 stage 1), in that order, the
/// first that applies as `Err` (its text without "mr: "); else `None` for
/// no value, [`RootLetters::One`] for a single bare value and
/// [`RootLetters::PerRoot`] otherwise. `values` in command-line order.
pub fn root_letters(
    values: &[(Option<usize>, std::collections::BTreeSet<u8>)],
) -> Result<Option<RootLetters>, String> {
    use std::collections::{BTreeMap, BTreeSet};
    let bare = values.iter().filter(|(n, _)| n.is_none()).count();
    if bare > 1 || (bare == 1 && values.len() > 1) {
        return Err(ROOT_LETTERS_BARE_AND_PER_ROOT.to_owned());
    }
    if let [(None, l)] = values {
        return Ok(Some(RootLetters::One(l.clone())));
    }
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    let mut twice: BTreeSet<usize> = BTreeSet::new();
    for (n, _) in values {
        let n = n.expect("no bare value beside an <n>: value");
        if !seen.insert(n) {
            twice.insert(n);
        }
    }
    if let Some(n) = twice.first() {
        return Err(root_letters_root_twice(*n));
    }
    let by_root: BTreeMap<usize, BTreeSet<u8>> = values
        .iter()
        .map(|(n, l)| (n.expect("an <n>: value"), l.clone()))
        .collect();
    for letter in 1..=15u8 {
        let holders: Vec<usize> = by_root
            .iter()
            .filter(|(_, l)| l.contains(&letter))
            .map(|(n, _)| *n)
            .collect();
        if let [n, m, ..] = holders[..] {
            return Err(root_letters_letter_in_two(letter, n, m));
        }
    }
    if let Some(&top) = by_root.keys().last() {
        if let Some(n) = (1..top).find(|n| !by_root.contains_key(n)) {
            return Err(root_letters_root_missing(n, top));
        }
    }
    Ok((!by_root.is_empty()).then_some(RootLetters::PerRoot(by_root)))
}

/// `--grown`'s value (spec §5e *`--grown none`*; W-14 stage 1): the one
/// value this stage takes, `none` (W-14 stage 5 adds a grown seed's pair).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrownValue {
    /// `none`: no seed of this set is grown from another seat's seed.
    None,
}

/// `--grown`'s value parser (spec §5e *`--grown none`*): `none` in any
/// case, spaces around it ignored; any other value is the parser's refusal
/// (invalid input, exit 2), its reason [`GROWN_VALUE`].
pub fn parse_grown(text: &str) -> Result<GrownValue, String> {
    if text.trim().eq_ignore_ascii_case("none") {
        Ok(GrownValue::None)
    } else {
        Err(GROWN_VALUE.to_owned())
    }
}

/// The reason `mr` prints after "invalid value for '--grown \<none\>' at
/// position `<p>` (not echoed): " (spec §5e *`--grown none`*).
pub const GROWN_VALUE: &str = "give `none`, as the line \"later cards …\" in the kit notes of this set's newest card prints it";

/// `--grown` given twice or more (spec §5e *`--grown none`*), usage, after
/// the `--root-letters` refusals.
pub const GROWN_TWICE: &str = "`--grown none` names no seed: give it alone";

/// `--grown`'s help, `create --help` and `mr lost-or-stolen --help`, both
/// forms (spec §5e *`--grown none`*), its `\"` read as `"`.
pub const GROWN_HELP: &str = "The seeds of this set grown from another seat's seed, as the line \"later cards …\" in the kit notes of this set's newest card prints them: `none`";

// ---- fold J slice J3: AT47 ----
// Spec §5f *AT47, the successor command* (`design/SPEC_refugium_mr1.md`):
// the parts of AT47's lines 7 to 9 that compose with J2's successor command
// ([`successor_command`], [`hot_flags`], [`source_line`]). No "mr: " and no
// "warning: " prefix; `KEY`, `WORD1`, `I`, `<fp>`, `FP`, `<file>` and "…"
// print as written.

/// AT47's line 8 prefix when part 4 printed (spec §5f *AT47*, line 8).
pub const AT47_RUN_KEYS: &str = "then run this, KEY each seat's key exported as above and WORD1 its new seed's first word (a seed you hold may also go in `--seeds`): ";

/// AT47's line 8 prefix when part 4 did not print (spec §5f *AT47*, line
/// 8).
pub const AT47_RUN: &str = "then run this: ";

/// AT47's room successor `<file>` clause (spec §5f *AT47*, line 8; review
/// r8 I-2 (4)), with its leading comma.
pub const AT47_FILE_CLAUSE: &str = ", <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats); a room successor takes every shape from <file>, and one left out is dropped";

/// AT47's consent clause (spec §5f *AT47*, line 8; J2-OPEN-R3 Q1 option D
/// applied to AT47), with its leading space. It differs from J2's
/// [`CONSENT_CLAUSE`]: no refused run, and the successor checks its shapes
/// at its own tip.
pub const AT47_CONSENT_CLAUSE: &str = " (… stands for what the run needs beside these: `--height H --time T`, the tip; `--keys @i=KEY` for each seat that stays, its mk1 plate or its exported key (with `--room`, only its key exported at the new round's path); one `--role` for each person, as the re-mint sheet of your kit notes lists them, with each replaced seat's new letter in place of its old one; `--no-other-cards-on-these-paths`, or `--sibling CARD` for each other card on these origin paths; and every consent flag, such as `--hot-cold-seed`, that a card of this set was made with, as its kit notes list them. The successor checks its shapes at its own tip, so it may still refuse, naming a flag and why, before anything is made: add the flag if you accept it, and run the command again)";

/// AT47's line 8 (spec §5f *AT47*, line 8; *The command's parts in
/// AT47*): [`AT47_RUN_KEYS`] when part 4 prints (`c.replaced` not empty),
/// else [`AT47_RUN`]; the command ([`successor_command`], one backtick
/// pair, §5e item 8); on a room successor [`AT47_FILE_CLAUSE`]; then
/// [`AT47_CONSENT_CLAUSE`] on every form.
pub fn at47_command_line(c: &SuccessorCmd) -> String {
    let prefix = if c.replaced.is_empty() {
        AT47_RUN
    } else {
        AT47_RUN_KEYS
    };
    let file = if c.room { AT47_FILE_CLAUSE } else { "" };
    format!(
        "{prefix}{}{file}{AT47_CONSENT_CLAUSE}",
        successor_command(c)
    )
}

/// AT47's line 7, the hot line (spec §5f *AT47*, line 7): `h` the hot seat,
/// `j` the live hot entry's index, `p_seat` `@<p>` (read by H-S only), `c`
/// the clause's input (H-K's `retire_index` `Some("I")`). H-R prints §5e's
/// AT18 hot line ([`at18_hot_line`]).
pub fn at47_hot_line(h: u8, j: u32, p_seat: Option<u8>, c: &HotClauseIn) -> String {
    let p = c.parent;
    let q = &c.new_parent;
    let src = source_line(c);
    match c.clause {
        HotClause::Kept => format!(
            "seat @{h} is the hot seat: the successor takes the next hot child of {p}, above index {j}, the stolen child's, {src}; `--retire-child {p}/{}/I` below names one other child of {p}, I its index: give it once for each other child your kit notes list on the stolen device's line and on the line of each device or backup synced with it, and leave it out when they list none",
            c.len
        ),
        HotClause::SeatReplaced => {
            let ps = p_seat.map_or_else(String::new, |s| s.to_string());
            format!(
                "seat @{h} is the hot seat and its parent {p} (seat @{ps}) is replaced: the successor takes a first hot child of {q}, seat @{ps}'s new seed, never another child of {p}, {src}"
            )
        }
        HotClause::NewParent => format!(
            "seat @{h} is the hot seat and its parent {p}, which fills no seat, is replaced: the successor takes a first hot child of the new parent seed {q}, never another child of {p}, {src}"
        ),
        HotClause::Room => at18_hot_line(h, j, c),
    }
}

/// AT47's AT17 \<what\> (spec §5f *AT47*, Letters): "seat @\<i\>" for each
/// seat of `seats` (the seats the letters step could not give a letter, in
/// seat order), then "the hot seat's new parent seed" when `new_parent`
/// (H-N's \<P'\> got none), then "the hot seat's new child" when
/// `hot_child` (`@<h>` in \<R\> and no letter left for the successor's new
/// hot child; J3 plan review r1 S I-1), joined by " and ".
pub fn at47_short_what(seats: &[u8], new_parent: bool, hot_child: bool) -> String {
    seats
        .iter()
        .map(|i| format!("seat @{i}"))
        .chain(new_parent.then(|| "the hot seat's new parent seed".to_owned()))
        .chain(hot_child.then(|| "the hot seat's new child".to_owned()))
        .collect::<Vec<_>>()
        .join(" and ")
}

/// AT47's line 9, the root line (spec §5f *AT47*, *The root line*; review
/// r8 N-2; W-14 stage 1: its flags go after the command's last
/// `--root-letters` value): `seats` \<list\> (ascending), `letters` the
/// letters the step gave them (in seat order), `map` §5e's part 3 \<map\>
/// (`None` for `hot`), `hot_parent` `Some(<P'>)` when `@<p>` is in
/// \<list\>.
pub fn at47_root_line(
    seats: &[u8],
    letters: &[u8],
    map: &[Option<u8>],
    hot_parent: Option<u8>,
) -> String {
    let list = seats_list(seats);
    let ls: Vec<char> = letters.iter().map(|&l| letter_char(l)).collect();
    let items: Vec<String> = map
        .iter()
        .map(|x| x.map_or_else(|| "hot".to_owned(), |l| letter_char(l).to_string()))
        .collect();
    let tail = hot_parent.map_or_else(String::new, |q| {
        format!(
            "; the hot seat's new parent {} is then the new root's child: `create` derives it; give no seed and no records for it",
            letter_char(q)
        )
    });
    format!(
        "Or, to give seats {list} a new root's children instead of ordinary seeds (one new root plate; see `mr procedure the-root-plate-is-stolen`): make the new root with letters {}, and run the same command with `--root - --root-first-card --seat-map {}` added after the command's last `--root-letters` value (and after `--room 16` when the command has it), KEY and WORD1 of seats {list} then from the new root's children{tail}",
        crate::seeds::and_list(&ls),
        items.join(",")
    )
}
