//! `mr child` (spec §7 `mr child`; §5c *Root mode*): re-finds a root's
//! children, on the offline computer. The root is read from stdin up to the
//! first empty line and checked before its passphrase is asked; the
//! children's words go to stderr's seed-print channel only, and every run
//! ends with the procedure-end wipe clause.

use bitcoin::secp256k1::Secp256k1;
use clap::Args;
use clap::builder::TypedValueParser as _;
use mr_codec::Network;
use mr_codec::app::root::EMPTY_LINE;
use mr_codec::bip85::{ChainLink, grown};
use mr_codec::error::{
    CHILD_WORDS_END, Procedure, T23, check_now_line, child_pass_prompt, child_pass_still_no_match,
    procedure_end_clause, procedure_pointer,
};
use mr_codec::header::letter_char;
use mr_codec::root::{base, coin, plate_letters, read_root, root_master, words_entropy};
use mr_codec::seeds::{Seed, SeedLanguage};
use zeroize::Zeroizing;

use crate::common::{CardString, Failure, Report, ask_root_until_complete, ask_secret, read_card};
use crate::exit_codes;
use crate::out::Sink;
use crate::root::{OutsideLimit, ask_new_root_passphrase, mask_letters};

/// A letter `--letters` takes (W-14 stage 3: B to P; A is a parse error).
const LETTERS: [&str; 15] = [
    "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P",
];

/// `mr child`'s arguments.
#[derive(Args, Debug)]
pub struct ChildArgs {
    /// Check the root's children against the card's seats and print no
    /// words (needs a card).
    #[arg(long, requires = "card")]
    pub check: bool,
    /// The letters to print or check, B to P, comma-separated (default: with
    /// a card, every letter of its seats but A and the hot seat's; without a
    /// card, the letters the plate names).
    #[arg(long, value_delimiter = ',', num_args = 1, value_name = "L,…",
          value_parser = clap::builder::PossibleValuesParser::new(LETTERS).map(|s| s.to_ascii_uppercase()),
          ignore_case = true)]
    pub letters: Vec<String>,
    /// A root's passphrase is typed at the prompt, never here: refused.
    #[arg(long, hide = true, num_args = 0.., allow_hyphen_values = true, value_name = "PASSPHRASE")]
    pub passphrase: Option<Vec<String>>,
    /// Take the passphrase exactly as typed, a space or tab at its start or end included (without this, such a root passphrase is refused; with `--check`, and at the question for a grown seed's own passphrase, those characters are removed, with a note)
    #[arg(long)]
    pub passphrase_exact: bool,
    /// The card (its mr1 strings), to check the children against.
    #[arg(num_args = 0.., value_name = "MR1_CARD", value_parser = CardString { mr1_only: false, md1: false })]
    pub card: Vec<String>,
    /// With --check and a card: another card of this set's chain, one card
    /// per value (a chunked card's strings in one value, separated by
    /// spaces); repeat for each card.
    #[arg(id = "chain_card", long = "card", value_name = "mr1", value_parser = CardString { mr1_only: true, md1: false }, requires_all = ["check", "card"])]
    pub chain: Vec<String>,
}

/// What one seat's line found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seat {
    /// The seat's fingerprint is its letter's child's.
    Matches,
    /// It is not.
    Fails,
    /// No fingerprint on the card (or `00000000`).
    Unchecked,
}

/// Runs `mr child`: every run, refused or not, ends with the procedure-end
/// wipe clause (spec §5c *Root mode*), so a refusal's `mr: …` line is
/// printed before it.
pub fn run(a: &ChildArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    run_with_pages(a, network, OutsideLimit::Warn, r, None)
}

/// What shows one grown seed on a terminal (E-SIT-85): its letter and its 24 words.
pub type ShowSeed<'a> = dyn FnMut(char, &str) -> Result<(), Failure> + 'a;

/// [`run`] with `show` set: a run with no card shows each letter's seed through `show`, in
/// order, instead of printing the root fingerprint line, the plate-letters line, the card
/// note and the words (E-SIT-85: `mr-sitting child` on a terminal). With a card, `show` is
/// not used. `outside` is what a root passphrase outside a new card's limit
/// meets, except with `--check`, which takes any.
pub fn run_with_pages(
    a: &ChildArgs,
    network: Network,
    outside: OutsideLimit<'_>,
    r: &mut Report,
    show: Option<&mut ShowSeed<'_>>,
) -> Result<u8, Failure> {
    let code = match run_checks(a, network, outside, r, show) {
        Ok(code) => code,
        Err(f) => {
            r.trailer.push(format!("mr: {}", f.message));
            f.code
        }
    };
    r.trailer.push(procedure_end_clause());
    if a.check {
        r.trailer.push(check_now_line());
    }
    Ok(code)
}

fn run_checks(
    a: &ChildArgs,
    network: Network,
    outside: OutsideLimit<'_>,
    r: &mut Report,
    show: Option<&mut ShowSeed<'_>>,
) -> Result<u8, Failure> {
    if a.passphrase.is_some() {
        // Spec §5c *Root mode*: `--passphrase root…` is refused, usage.
        return Err(Failure::refused(
            "a root's passphrase is typed at the prompt, never on the command line",
        ));
    }
    let card = if a.card.is_empty() {
        None
    } else {
        Some(read_card(&a.card, network)?)
    };
    // Spec §5d: with `--card`, the chain's checks run before the root prompt.
    // An addendum's unused parent seats then take the fingerprint a card
    // given declares there (spec §5d *Its unused parent seats*, "in every
    // verb"; fold J slice J2, AT28 on an addendum).
    let mut chain_fps: Option<Vec<Option<bitcoin::bip32::Fingerprint>>> = None;
    if !a.chain.is_empty() {
        let cards = crate::common::read_chain_cards(&a.card, &a.chain, network)?;
        crate::common::chain_checks(&cards, crate::common::ChainUse::Refuse, r)?;
        chain_fps = Some(
            crate::common::chain_seating_card(&cards, 0, network)
                .seats
                .fingerprints,
        );
    }
    // E-SIT-84: on a terminal the prompt ends by itself at a complete root (24 words, or one
    // whole ms1 string: `read_root`'s own test; a published root is complete too, and refused
    // at once); piped input keeps today's read to an empty line.
    let text = ask_root_until_complete(
        "root: type or scan its 24 words or its ms1 string; it ends by itself when the root is complete. An empty line ends an incomplete entry:",
        &|t| matches!(read_root(1, t), Ok(_) | Err(mr_codec::error::Error::RootPublished(_))),
    )?
    .unwrap_or_else(|| Zeroizing::new(String::new()));
    let entropy = read_root(1, &text)?;
    drop(text);
    // G10a (W-14 stage 3): a plate whose letter is not A names no letter.
    let (mask, g10a) = plate_letters(1, &entropy);
    let not_a = g10a.is_some();
    if let Some(w) = g10a {
        Sink::stderr().line(format_args!("{w}"));
    }
    // The letters `--letters` names (A is a parse error, so B to P only).
    let mut named: Vec<u8> = a.letters.iter().map(|l| l.as_bytes()[0] - b'A').collect();
    named.sort_unstable();
    named.dedup();
    if card.is_none() && named.is_empty() && mask == 0 {
        // W-14 stage 3, section 4.2: a plate naming no letter, no card and
        // no `--letters`: usage, before the passphrase prompt.
        return Err(Failure::invalid(
            "this plate names no letter: give a card of this set (MR1_CARD), or `--letters` from the kit notes' index line, or `--letters B,C,D,E,F,G,H,I,J,K,L,M,N,O,P` to grow every letter and keep those a card names",
        ));
    }
    // `--check` makes nothing: it reads the passphrase as a reading verb does
    // (errata E157), so the library refuses none. Without it the run prints
    // words: the passphrase is taken as typed, or refused.
    let mut io = if a.check {
        crate::terminal::TerminalIo::reading(a.passphrase_exact, EMPTY_LINE)
    } else {
        crate::terminal::TerminalIo::default()
    };
    let pass = ask_new_root_passphrase(
        &mut io,
        1,
        "the root's passphrase (empty for none; not shown):",
        "the root's passphrase again:",
        a.check || a.passphrase_exact,
        if a.check { OutsideLimit::Take } else { outside },
    )?;
    let master = root_master(&entropy, &pass)?;
    drop(pass);
    let c = coin(network);
    let paged = show.is_some() && card.is_none();
    if !paged {
        Sink::stderr().line(format_args!(
            "root fingerprint with this passphrase: {}; network {network}, base index {}",
            master.fingerprint(&Secp256k1::new()),
            base(c)
        ));
    }
    // Walk 2b, one letter at a time (spec §5c *Walk 2b*; §7 `mr child`): all
    // 15 children, so a seat's fact "its fingerprint is this root's child
    // <M>" reads every letter, whatever the plate names.
    let links: Vec<ChainLink> = (1..=15u8)
        .map(|l| grown(&master, c, l))
        .collect::<Result<_, _>>()?;
    let plate_letters_list: Vec<u8> = (1..=15u8).filter(|l| mask & (1 << (15 - l)) != 0).collect();
    if !paged {
        r.line(if not_a {
            "this plate is not letter A: it names no letters".to_owned()
        } else if mask == 0 {
            "this plate names no letter".to_owned()
        } else {
            format!("this plate names letters {}", mask_letters(mask))
        });
    }
    let link = |l: u8| links.iter().find(|x| x.letter == l);
    let mut secret: Zeroizing<Vec<String>> = Zeroizing::new(Vec::new());
    // Each set of words under its letter, its seats on the card and its index:
    // several sets follow one another, and each belongs to one plate or signer.
    let words = |s: &mut Zeroizing<Vec<String>>, x: &ChainLink, seats: &[usize]| {
        let at: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
        s.push(format!(
            "letter {}{}, index {}:",
            letter_char(x.letter),
            match at.as_slice() {
                [] => String::new(),
                [one] => format!(", seat {one}"),
                _ => format!(", seats {}", mr_codec::seeds::and_list(&at)),
            },
            x.index
        ));
        s.push(x.words.to_string());
        s.push(CHILD_WORDS_END.to_owned());
    };
    let Some(card) = card else {
        if let Some(show) = show {
            // E-SIT-85: one page per letter, in order; nothing else is printed.
            let letters = if named.is_empty() {
                &plate_letters_list
            } else {
                &named
            };
            for l in letters {
                if let Some(x) = link(*l) {
                    show(letter_char(x.letter), &x.words)?;
                }
            }
            return Ok(exit_codes::SUCCESS);
        }
        // No card: each letter's words, under the heading (both cases
        // always print: `mr child` cannot tell them apart).
        secret.push(format!(
            "not checked against any card: at a first card's sitting, `create --root` checks the keys exported from them before any card exists; otherwise check them, on the offline computer, before any use: {}",
            procedure_pointer(Procedure::RestoringFromTheRootPlate)
        ));
        secret.push(
            "this plate names only the letters planned when it was made; its first card may have grown others: bring a card of this Refugium, or give `--letters` from the kit notes"
                .to_owned(),
        );
        let letters = if named.is_empty() {
            &plate_letters_list
        } else {
            &named
        };
        for l in letters {
            if let Some(x) = link(*l) {
                words(&mut secret, x, &[]);
            }
        }
        r.secret_lines(secret);
        return Ok(exit_codes::SUCCESS);
    };
    // The walked letters (spec section 2): the letters of every seat but the
    // hot seat and the letter-A seats, with the letters `--letters` names.
    let hot = mr_codec::chain::hot_seat(&card).map(usize::from);
    let mut walked: Vec<u8> = card
        .seat_letters
        .iter()
        .copied()
        .enumerate()
        .filter(|(i, l)| Some(*i) != hot && *l != 0)
        .map(|(_, l)| l)
        .chain(named.iter().copied())
        .collect();
    walked.sort_unstable();
    walked.dedup();
    let default_walk = named.is_empty();
    // The per-seat lines: each seat whose letter is walked.
    let fps = &chain_fps.unwrap_or_else(|| card.card_seats().fingerprints.clone());
    let fp_of = |i: usize| {
        fps.get(i)
            .copied()
            .flatten()
            .filter(|f| f.to_bytes() != [0; 4])
    };
    // The bare walk (spec §14.9 item 1): each seat's result, its lines
    // printed once the asked letters are re-checked (item 3).
    let mut seats: Vec<(usize, u8, Seat)> = Vec::new();
    let mut facts: Vec<String> = Vec::new();
    for (i, l) in card.seat_letters.iter().copied().enumerate() {
        if !walked.contains(&l) {
            continue;
        }
        let Some(fp) = fp_of(i) else {
            seats.push((i, l, Seat::Unchecked));
            facts.push(String::new());
            continue;
        };
        match link(l) {
            Some(x) if x.fingerprint == fp => {
                seats.push((i, l, Seat::Matches));
                facts.push(String::new());
            }
            _ => {
                facts.push(
                    links
                        .iter()
                        .find(|x| x.fingerprint == fp)
                        .map(|x| {
                            format!(
                                ": its fingerprint is this root's child {}",
                                letter_char(x.letter)
                            )
                        })
                        .unwrap_or_default(),
                );
                seats.push((i, l, Seat::Fails));
            }
        }
    }
    // Which letters are asked (item 2): a letter with a failing seat and no
    // matching one, when `--letters` names it or no seat of the card matched and
    // the plate's mask names it (an independent seed's letter is never asked).
    // Each is asked once, in ascending order, and re-checked (items 3, 4).
    let none_matched = !seats.iter().any(|s| s.2 == Seat::Matches);
    let asked: Vec<u8> = walked
        .iter()
        .copied()
        .filter(|l| {
            let of = seats.iter().filter(|s| s.1 == *l);
            of.clone().any(|s| s.2 == Seat::Fails)
                && !of.clone().any(|s| s.2 == Seat::Matches)
                && (named.contains(l) || (none_matched && plate_letters_list.contains(l)))
        })
        .collect();
    // For a letter still failing after its re-check: the first checked seat,
    // in card order, whose fingerprint is not the re-check's (ST-C-04's seat).
    let mut still_failed: std::collections::BTreeMap<u8, usize> = std::collections::BTreeMap::new();
    for l in asked {
        let lc = letter_char(l);
        let answer = ask_secret(&child_pass_prompt(lc))?;
        if answer.is_none() {
            // The end of input reads as empty; end the prompt's line, as a
            // typed answer's newline does, so the next stderr line (a
            // refusal's `mr: …`) starts its own.
            Sink::stderr().line(format_args!(""));
        }
        let (Some(pass), Some(x)) = (answer.filter(|p| !p.is_empty()), link(l)) else {
            continue;
        };
        // Errata E157: a reading question, with `--check` and without.
        let pass = if a.passphrase_exact {
            pass
        } else {
            crate::passphrase::as_read("the prompt", EMPTY_LINE, pass, &mut false)?
        };
        let recheck = words_entropy(&x.words)
            .ok_or_else(|| Failure::invalid("a root child's words are not a BIP-39 phrase"))
            .and_then(|e| {
                Ok(Seed::from_entropy(SeedLanguage::English, &e, &pass)?.master_fingerprint())
            })?;
        drop(pass);
        let checked: Vec<usize> = (0..seats.len())
            .filter(|k| seats[*k].1 == l && seats[*k].2 != Seat::Unchecked)
            .collect();
        let differs = |k: usize| fp_of(seats[k].0) != Some(recheck);
        match checked.iter().copied().find(|k| differs(*k)) {
            None => {
                for k in checked {
                    seats[k].2 = Seat::Matches;
                }
            }
            Some(k) => {
                still_failed.insert(l, seats[k].0);
            }
        }
    }
    for (k, (i, l, res)) in seats.iter().enumerate() {
        let lc = letter_char(*l);
        r.line(match res {
            Seat::Unchecked => {
                format!("seat @{i}: no fingerprint on the card (or `00000000`): not checked")
            }
            Seat::Matches => format!(
                "seat @{i} letter {lc}: child of this root at index {}: matches",
                link(*l).map_or(0, |x| x.index)
            ),
            Seat::Fails => format!(
                "seat @{i} letter {lc}: not a child of this root{}",
                facts[k]
            ),
        });
    }
    // Then each walked letter (spec section 4.2's table). On a successor or
    // an addendum (its link set), a letter on no seat was replaced: AT27.
    let later_card = card.header.link.is_some();
    let mut bad = false;
    let mut matched_any = false;
    let mut grown_letters: Vec<u8> = Vec::new();
    for l in &walked {
        let lc = letter_char(*l);
        let is_named = named.contains(l);
        let of: Vec<&(usize, u8, Seat)> = seats.iter().filter(|s| s.1 == *l).collect();
        let at: Vec<usize> = of.iter().map(|s| s.0).collect();
        let fail = of.iter().find(|s| s.2 == Seat::Fails).map(|s| s.0);
        let any_match = of.iter().any(|s| s.2 == Seat::Matches);
        if of.is_empty() {
            r.line(if later_card {
                mr_codec::chain_text::at27(*l)
            } else {
                format!("letter {lc} is on no seat of this card")
            });
            bad = true;
        } else if let Some(i) = fail {
            if any_match {
                // One seat matches, another fails: not matched.
                r.line(format!(
                    "letter {lc} (seat @{i}): not a child of this root as read: no words printed"
                ));
                bad = true;
            } else if is_named {
                r.line(format!(
                    "letter {lc} (seat @{i}): not a child of this root as read: no words printed"
                ));
                bad = true;
            } else {
                r.line(format!(
                    "letter {lc}: not grown from this plate (an independent seed, or one grown from another parent): no words printed; if the card grew it from this plate, name it in `--letters`"
                ));
            }
            if let Some(seat) = still_failed.get(l) {
                r.line(child_pass_still_no_match(lc, *seat));
            }
        } else if any_match {
            matched_any = true;
            grown_letters.push(*l);
            if default_walk || is_named {
                if a.check {
                    r.line(format!("letter {lc}: matched"));
                } else if let Some(x) = link(*l) {
                    words(&mut secret, x, &at);
                }
            }
        } else if is_named {
            bad = true;
            secret.push(format!(
                "not checked against this card (no fingerprint): check with `mr verify MR1_CARD --network {network} --seeds - --keys <that seat's extra plate or exported key>` (at its seeds prompt, these words), or on a card of this set that carries fingerprints"
            ));
            if !a.check {
                if let Some(x) = link(*l) {
                    words(&mut secret, x, &at);
                }
            }
        } else if default_walk {
            r.line(format!(
                "letter {lc}: no fingerprint on this card: not checked, no words printed; name it in `--letters` to print its words unchecked"
            ));
        }
    }
    r.secret_lines(secret);
    // The hint lines (spec 3.2).
    let unnamed: Vec<char> = grown_letters
        .iter()
        .filter(|l| !plate_letters_list.contains(l))
        .map(|l| letter_char(*l))
        .collect();
    if !unnamed.is_empty() {
        r.line(format!(
            "letters on this card grown from this plate but not named on it: {}",
            mr_codec::seeds::and_list(&unnamed)
        ));
    }
    let unseated: Vec<char> = plate_letters_list
        .iter()
        .filter(|l| !card.seat_letters.contains(l))
        .map(|l| letter_char(*l))
        .collect();
    if !unseated.is_empty() {
        r.line(format!(
            "letters named on this plate but on no seat of this card: {} (planned and never seated, or seated on another card of this Refugium)",
            mr_codec::seeds::and_list(&unseated)
        ));
    }
    if default_walk && walked.is_empty() {
        return Err(Failure::invalid(
            "nothing to check: every seat of this card is letter A or the hot seat, and no root grows either: bring another card of this Refugium, or run without a card and give `--letters`",
        ));
    }
    if !fps.iter().flatten().any(|f| f.to_bytes() != [0; 4]) {
        return Err(Failure::invalid(
            "nothing to check: this card carries no fingerprints",
        ));
    }
    let any_match = seats.iter().any(|s| s.2 == Seat::Matches);
    let any_fail = seats.iter().any(|s| s.2 == Seat::Fails);
    if any_fail && !any_match {
        return Err(Failure::no(format!(
            "the root words or passphrase given differ from those used for `mr child` at the sitting, or the network: this root made no seat of this card; {T23}"
        )));
    }
    Ok(if bad || !matched_any {
        exit_codes::NO
    } else {
        exit_codes::SUCCESS
    })
}
