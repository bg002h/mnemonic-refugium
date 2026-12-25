use crate::app::exit_codes;
use mr_codec::Network;
use mr_codec::card::Card;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use zeroize::Zeroizing;

/// A failure, with the exit code it maps to (errata E105: the exit-code
/// spec's §3 classes).
#[derive(Debug)]
pub struct Failure {
    /// The exit code.
    pub code: u8,
    /// The message, printed as `mr: <message>`.
    pub message: String,
    /// The part of the message derived from a secret input by the spec's
    /// own requirement: set only for the `--word1` refusal's nearest list
    /// words (spec §5c, E29), one of the exceptions to the allowlist
    /// (`crate::out`; errata E47). `main` checks that the message holds
    /// it.
    pub keep: Option<String>,
}

impl Failure {
    /// A failure of class `code` (a code of [`exit_codes`]).
    pub fn with_code(code: u8, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
            keep: None,
        }
    }

    /// The answer is no: a well-formed input that does not match what it
    /// is compared with (exit 1, the exit-code spec's test 4).
    pub fn no(message: impl Into<String>) -> Failure {
        Failure::with_code(exit_codes::NO, message)
    }

    /// An input wrong for the verb, or not enough of it (exit 2, test 6).
    pub fn invalid(message: impl Into<String>) -> Failure {
        Failure::with_code(exit_codes::INVALID, message)
    }

    /// A refusal under a safety or policy rule that a flag, a network or
    /// another channel or destination waives, or a network mismatch (exit
    /// 8, tests 3 and 5).
    pub fn refused(message: impl Into<String>) -> Failure {
        Failure::with_code(exit_codes::REFUSED, message)
    }

    /// Something needed from the system failed: a file, stdin, stdout
    /// (exit 32, test 2).
    pub fn io(message: impl Into<String>) -> Failure {
        Failure::with_code(exit_codes::IO, message)
    }

    /// A usage error: the command line alone is wrong (exit 64, test 1).
    pub fn usage(message: impl Into<String>) -> Failure {
        Failure::with_code(exit_codes::USAGE, message)
    }
}

impl From<mr_codec::Error> for Failure {
    fn from(e: mr_codec::Error) -> Self {
        match &e {
            // Spec §5c / E29: the nearest list words suggest word 1 to the
            // person who typed it; they are public list words.
            // The same for a `--hot-record` value's word (spec §5c (b), §9
            // Q43).
            mr_codec::Error::Word1NotInList { nearest, .. }
            | mr_codec::Error::HotRecordWordNotInList { nearest, .. } => Failure {
                keep: Some(format!("nearest: {nearest}")),
                ..Failure::with_code(e.exit_class(), e.to_string())
            },
            _ => Failure::with_code(e.exit_class(), public_text(&e)),
        }
    }
}

/// The text of a library refusal with no user text in it (the allowlist,
/// errata E47; review M13a r5). The library's refusals name a seed, a key
/// or a string by its position; the few that carry a typed value (an
/// unknown network or language token, a row operation, a `--retire-child`
/// value, a character outside the codex32 alphabet, a key's parse reason)
/// are said here without it. A verb that knows the flag and position of
/// the value says them before this text.
pub fn public_text(e: &mr_codec::Error) -> String {
    use mr_codec::Error as E;
    match e {
        E::UnknownNetwork(_) => "unknown network: use main, signet, testnet or regtest".into(),
        E::SeedLanguageUnknown(_) => {
            "unknown wordlist language: use english, japanese, korean, spanish, chinese-simplified, chinese-traditional, french, italian, czech or portuguese".into()
        }
        E::RowSyntax(_) => "not a row operation".into(),
        E::RetireChildSyntax(_) => {
            "not a child `LETTER/12/I` or `LETTER/24/I` (letter A … P, I 0 … 15)".into()
        }
        E::InvalidCharacter(_) => {
            "a character is not in the codex32 alphabet (qpzry9x8gf2tvdw0s3jn54khce6mua7l)".into()
        }
        // The strings count from 0, as `mr repair` numbers them: said once a
        // number could be read from 1 (errata E53 nit, journey J3 N7).
        E::InString { index, error } if *index >= 1 => format!(
            "string {index} (strings count from 0, as in `mr repair`): {}",
            public_text(error)
        ),
        E::InString { index, error } => format!("string {index}: {}", public_text(error)),
        E::KeyInput { position, reason } => format!("key {position}: {}", key_reason(reason)),
        E::RoleGrammar { why, .. } => format!(
            "`--role`: {why}; write `--role NAME=ROLE[:LETTERS]`"
        ),
        E::Md(t) => quiet_chars(t),
        E::SeedMs1 { n, reason } | E::SeedMs1Unread { n, reason } => {
            format!("seed {n}: {}", quiet_quotes(reason))
        }
        _ => quiet_chars(&e.to_string()),
    }
}

/// What the mk1 "cannot be corrected" refusal gains in the CLI (spec §3
/// *Error correction*, journeys r8 R8-19, J7 F4, review r245 M-6): the
/// typed string's character count, `mk1` included, spaces and hyphens not
/// counted, and the length every string of a plate but its last has, 111
/// (mk-codec's chunk of 53 bytes: 108 symbols after `mk1` with its 8-symbol
/// header and 15-symbol checksum). One text for every string, whatever
/// order the strings were typed in (`string` counts them as typed).
pub fn plate_length_tail(string: usize, typed: &str) -> String {
    let n = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .count();
    format!(
        "; string {string} has {n} characters, `mk1` included, spaces and hyphens not counted: count the engraved characters and compare them with the plate: each string of an mk1 plate but its last has 111"
    )
}

/// A key's refusal (`mr_codec::plates::read_key`): mr-codec's own text,
/// with mk-codec's message cut to its fixed head (`invalid HRP`, `BCH
/// uncorrectable`, …): its tail after `: ` is a piece of the string it
/// refused (errata E47).
fn key_reason(reason: &str) -> String {
    const MK1: &str = "not a valid mk1 plate: ";
    match reason.strip_prefix(MK1) {
        Some(mk) => {
            let head = mk.split_once(": ").map_or(mk, |(h, _)| h);
            // The mk1 twin of the mr1 mixed-case text (journeys r7 J7 N-2).
            let next = if head == "mixed case in input string" {
                ": type it again in one case (all lower case, as `mk encode` prints it)"
            } else {
                ""
            };
            format!("{MK1}{}{next}", quiet_chars(head))
        }
        None => quiet_chars(reason),
    }
}

/// `t` with every quoted part (`'…'`, `"…"`) left out: ms-codec's text
/// names a character or a prefix of the string it refused (errata E47).
pub fn quiet_quotes(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some((i, q)) = rest.char_indices().find(|(_, c)| matches!(c, '\'' | '"')) {
        let after = &rest[i + 1..];
        match after.find(q) {
            Some(end) => {
                out.push_str(&rest[..i]);
                out.push_str("(not shown)");
                rest = &after[end + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    quiet_chars(&out)
}

/// `t` with each single character a parser quotes out of a string
/// (`character 'x'`, `character "x"`, `invalid character x at position
/// n`) left out: a string that failed its checksum is no public value
/// (errata E47).
pub fn quiet_chars(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(at) = rest.find("character ") {
        let (head, tail) = rest.split_at(at + "character ".len());
        out.push_str(head);
        let mut cs = tail.chars();
        match (cs.next(), cs.clone().next()) {
            // `'x'` or `"x"`, Debug form: up to the closing quote.
            (Some(q @ ('\'' | '"')), Some(_)) => {
                let body = &tail[1..];
                let mut end = None;
                let mut esc = false;
                for (i, c) in body.char_indices() {
                    if esc {
                        esc = false;
                    } else if c == '\\' {
                        esc = true;
                    } else if c == q {
                        end = Some(i);
                        break;
                    }
                }
                match end {
                    Some(e) => {
                        out.push_str("(not shown)");
                        rest = &body[e + 1..];
                    }
                    None => rest = tail,
                }
            }
            // `x at position`: one character, then the position.
            (Some(c), _) if tail[c.len_utf8()..].starts_with(" at position") => {
                out.push_str("(not shown)");
                rest = &tail[c.len_utf8()..];
            }
            _ => rest = tail,
        }
    }
    out.push_str(rest);
    out
}

/// Reads a card from its strings: one string, or a chunk set (spec §3).
/// Verifies only; never corrects (spec §3 string layer: "every verb that
/// reads a card **verifies only**").
pub fn read_card(strings: &[String], network: Network) -> Result<Card, Failure> {
    let mut card = read_card_any_network(strings, network)?;
    // The network a card is read on (errata E51 item 10): a coin type the
    // network does not use is a warning, which every verb that reads a
    // card prints with the card's own (review r1-I-2).
    if let Some(w) =
        mr_codec::network::check_card_network(&card, network, network_given(), rerun_form())?
    {
        card.warnings.push(w);
    } else if !card.header.path_convention {
        // Paths at both coin types (errata E118): its explicit paths' seats.
        let paths: Vec<bitcoin::bip32::DerivationPath> =
            mr_codec::card::resolved_paths(card.descriptor())?
                .iter()
                .map(mr_codec::hot::derivation_path)
                .collect();
        card.warnings
            .extend(mr_codec::network::mixed_coin_seats(&paths, network));
    }
    Ok(card)
}

/// The length, in characters with the `mr1`, of the string a refusal of
/// kind `kind` is about (errata E56 "Nits batch B"; journey J1 N-2): a
/// string with a character left out or added fails the checksum, which
/// `mr repair` cannot fix, and its typed length is what the engraving's is
/// compared with. It counts the characters the codeword reads, as the kit's
/// card length does: the spaces and hyphens of a string typed in groups are
/// left out (`codex32::strip_separators`; review JF6 s55 r1 I-1). `None` for
/// any other refusal.
pub fn refused_length(
    strings: &[String],
    e: &mr_codec::Error,
    kind: fn(&mr_codec::Error) -> bool,
) -> Option<usize> {
    let (index, error) = match e {
        mr_codec::Error::InString { index, error } => (*index, error.as_ref()),
        other => (0, other),
    };
    kind(error)
        .then(|| {
            strings
                .get(index)
                .map(|s| mr_codec::codex32::strip_separators(s).chars().count())
        })
        .flatten()
}

/// What a length refusal of one string of a chunked card gains (journeys r8
/// R8-29, J7 N2): the card length line lists every chunk's length in
/// chunk order ("1 of 65 and 1 of 64"), and the typed string's length can
/// match the wrong entry. `mr` takes the strings in any order, so string i
/// is chunk i only when typed in the card's order (review JF8-D r1 M-3; spec
/// PR 64 (10)'s twin, R8-19, made the same choice). Empty for a one-string
/// card and for any refusal that is not about a string's characters.
pub fn chunk_tail(strings: &[String], e: &mr_codec::Error) -> String {
    use mr_codec::Error as E;
    let (index, error) = match e {
        E::InString { index, error } => (*index, error.as_ref()),
        other => (0, other),
    };
    if strings.len() < 2
        || !matches!(
            error,
            E::ChecksumInvalid | E::Uncorrectable | E::TooManySymbols(_) | E::TooFewSymbols(_)
        )
    {
        return String::new();
    }
    let nth = ["first", "second", "third", "fourth", "fifth", "sixth"]
        .get(index)
        .map_or_else(|| format!("{}th", index + 1), |w| (*w).to_owned());
    format!(
        "; string {index} is the {nth} string given, and `mr` takes a card's strings in any order: compare its length with its own chunk's entry in the kit's `card length` line (the chunks in the card's order, `2 of 64` being two chunks of 64), where the kit gives one; it is chunk {index} when the strings are typed in the card's order"
    )
}

/// Where a typed length is compared, after "compare them with " (spec §3
/// *Card length*, journeys round 6 fix-list items, item 3): only the
/// creator saw the run's line, and a kit written before the rule has none.
pub const KIT_LENGTH_POINTER: &str = "the card length on your kit notes' digest line, where it has one (the `card length` line `mr create` or `mr upgrade` printed)";

/// What the string layer's refusal of a string over 93 symbols after `mr1`
/// gains, in every verb that reads a card and in `repair` (spec §3 *Card
/// length*, build readings of PR 55, item 5 (a), FOLLOWUPS
/// `mr-over-93-refusal-names-no-count`): `n` is the string's characters,
/// `mr1` included, counted as [`refused_length`] does. The tail is one text
/// in every verb: "`mr repair` cannot correct it" names the verb that
/// refuses, and is true in `repair` too, which refuses such a string before
/// it corrects anything.
pub fn over_93_tail(n: usize) -> String {
    format!(
        "; the string has {n} characters, `mr1` included: a character added makes a string too long, and `mr repair` cannot correct it, so count the engraved characters and compare them with {n}, and with {KIT_LENGTH_POINTER}"
    )
}

/// What the refusal of a string under 13 symbols after `mr1` gains (spec §3
/// *Card length*, item 5 (a)): every string ends in its 13-symbol checksum,
/// so such a string was cut short or split, and needs that step rather than
/// a count of characters.
pub fn under_13_tail(n: usize) -> String {
    format!(
        "; the string has {n} characters, `mr1` included, fewer than any card string has: check that the whole string was given, in one argument or quoted whole, and compare it with {KIT_LENGTH_POINTER}"
    )
}

/// The tail a string-layer length refusal `e` gains, for the string it is
/// about in `strings` ([`over_93_tail`], [`under_13_tail`]); `None` for any
/// other refusal.
pub fn length_tail(strings: &[String], e: &mr_codec::Error) -> Option<String> {
    refused_length(strings, e, |e| {
        matches!(e, mr_codec::Error::TooManySymbols(_))
    })
    .map(over_93_tail)
    .or_else(|| {
        refused_length(strings, e, |e| {
            matches!(e, mr_codec::Error::TooFewSymbols(_))
        })
        .map(under_13_tail)
    })
}

/// A space after `mr1` leaves `mr1` alone as an argument (errata E53 nit,
/// journey J7 N-5): say so, not "0 symbols after mr1", in every reader and
/// in `repair` (spec §3 *Card length*: a lone `mr1` keeps its own refusal).
pub fn lone_mr1(strings: &[String]) -> Option<Failure> {
    let i = strings
        .iter()
        .position(|s| s.trim().eq_ignore_ascii_case("mr1"))?;
    Some(Failure::invalid(format!(
        "string {i}{} is `mr1` alone: a space after mr1 splits the string; give the string without that space, or quote it whole",
        mr_codec::error::from_zero_note(i)
    )))
}

/// [`read_card`] without the network check: `units` (whose answer no
/// network changes) and `create`'s `--sibling` cards (read on the network
/// `create` was given, which plan D7 has already checked).
pub fn read_card_any_network(strings: &[String], network: Network) -> Result<Card, Failure> {
    // A placeholder of `mr`'s printed text pasted unchanged (`MR1_CARD`) is
    // named, never read as a card's characters (journeys r7 R7-11).
    if let Some(one) = strings
        .iter()
        .find(|s| mr_codec::guard::printed_placeholder(s))
    {
        return Err(Failure::invalid(format!(
            "a card argument: {}",
            mr_codec::guard::placeholder_text(
                one,
                "the card's mr1 strings (a chunked card's strings in one pair of quotes)",
            )
        )));
    }
    let strings = card_strings(strings);
    if let Some(f) = lone_mr1(&strings) {
        return Err(f);
    }
    let card = mr_codec::chunked::decode_strings(&strings, network).map_err(|e| {
        let mut f = Failure::from(e.clone());
        if let Some(n) = refused_length(&strings, &e, |e| {
            matches!(e, mr_codec::Error::ChecksumInvalid)
        }) {
            f.message.push_str(&format!(
                "; the string has {n} characters, `mr1` included: a character left out or added fails the checksum and `mr repair` cannot correct it, so count the engraved characters and compare them with {n}, and with {KIT_LENGTH_POINTER}"
            ));
        }
        if let Some(tail) = length_tail(&strings, &e) {
            f.message.push_str(&tail);
        }
        f.message.push_str(&chunk_tail(&strings, &e));
        f
    })?;
    // The test hook (review m-2 of the spec PR 40 build): a card read in a
    // unit test's thread may be rebuilt with a faulty lowering.
    #[cfg(any(test, debug_assertions))]
    let card = match TEST_LOWERING.with(std::cell::Cell::get) {
        Some(lowering) => card.with_lowering(lowering)?,
        None => card,
    };
    Ok(card)
}

#[cfg(any(test, debug_assertions))]
thread_local! {
    /// The lowering every card read in this thread is rebuilt with, when
    /// set: a unit-test hook for the verbs' wiring of the written-form
    /// assertion (spec §5a; review m-2 of the spec PR 40 build). It exists
    /// only in the test build.
    pub static TEST_LOWERING: std::cell::Cell<Option<mr_codec::eval::Lowering>> =
        const { std::cell::Cell::new(None) };
}

/// A card's arguments as its strings (errata E53 R3-1; journeys r3 J2 N3,
/// J4 M7): an argument that holds more than one mr1 string, a chunked card
/// given as one quoted value (`'mr1… mr1…'`), is split before each piece
/// that starts `mr1`, each string keeping the groups that follow it (the
/// codex32 reader drops their spaces). Any other argument is kept whole.
pub fn card_strings(strings: &[String]) -> Vec<String> {
    let starts_mr1 = |p: &str| p.get(..3).is_some_and(|h| h.eq_ignore_ascii_case("mr1"));
    let mut out = Vec::with_capacity(strings.len());
    for s in strings {
        if s.split_whitespace().filter(|p| starts_mr1(p)).count() < 2 {
            out.push(s.clone());
            continue;
        }
        let mut cur: Option<String> = None;
        for p in s.split_whitespace() {
            match cur.as_mut() {
                Some(c) if !starts_mr1(p) => {
                    c.push(' ');
                    c.push_str(p);
                }
                _ => {
                    out.extend(cur.take());
                    cur = Some(p.to_owned());
                }
            }
        }
        out.extend(cur);
    }
    out
}

/// A card's arguments as its canonical strings (spec PR 24 review r1 I-2):
/// [`card_strings`]' split, then each string's display separators dropped
/// and lower-cased, as the string layer reads it; a printed command that
/// repeats the card uses them, so it runs as printed.
pub fn canonical_card_strings(strings: &[String]) -> Vec<String> {
    card_strings(strings)
        .iter()
        .map(|s| mr_codec::codex32::strip_separators(s).to_ascii_lowercase())
        .collect()
}

/// The canonical strings of every other card of the positional card's set
/// among a run's cards ([`mr_codec::chain::set_peers`] of card 0), in run
/// order: `cards[0]` is the positional card and `cards[j]`, `j` ≥ 1, the
/// run's `--card` value `more[j - 1]`, as [`read_chain_cards`] reads them.
/// A printed `mr current` command ends with each as `--card` (spec §5d
/// *`export` on a chain*), so it runs as printed.
pub fn set_peer_strings(cards: &[mr_codec::card::Card], more: &[String]) -> Vec<Vec<String>> {
    mr_codec::chain::set_peers(cards, 0)
        .into_iter()
        .map(|j| canonical_card_strings(&card_value_strings(&more[j - 1])))
        .collect()
}

/// Whether `--network` was typed (set once, by `main` when it parses the
/// command line); unset, as in a unit test, it counts as typed. A run with
/// no `--network` is a mainnet run (spec PR 35); this is kept for the
/// refusal of a hand-out, a `member --for-spend` or an `export` from a
/// TLV-keyed convention card ([`mr_codec::network::check_tlv_handout`]) and the texts that say
/// whether the network was typed (`repair`'s printed command, the
/// coin-type warning).
pub static NETWORK_GIVEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// [`NETWORK_GIVEN`]'s value.
pub fn network_given() -> bool {
    NETWORK_GIVEN.get().copied().unwrap_or(true)
}

/// Whether the verb names the tip in the reruns it prints (set once, by
/// `main` when it parses the command line): `create`, `upgrade`, `address`,
/// `member` and `current` do, since a bare rerun followed with the run's own
/// tip is refused on the tip (spec §7 `--network` *The tip in a rerun*,
/// mr-batch-3 item (7), B3-MD1).
pub static RERUN_NAMES_TIP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// [`RERUN_NAMES_TIP`]'s value as the form of a rerun: `Bare` when unset, as
/// in a unit test and in the verbs that take no tip.
pub fn rerun_form() -> mr_codec::plates::Rerun {
    if RERUN_NAMES_TIP.get().copied().unwrap_or(false) {
        mr_codec::plates::Rerun::Tip
    } else {
        mr_codec::plates::Rerun::Bare
    }
}

/// Whether `--min-lead` was typed on the command line (spec §7 `current`,
/// spec PR 63 (6): the scan refusal's tail and its "(the default)"), set
/// once by the parser.
pub static MIN_LEAD_GIVEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// [`MIN_LEAD_GIVEN`]'s value (`false` when unset: the default).
pub fn min_lead_given() -> bool {
    MIN_LEAD_GIVEN.get().copied().unwrap_or(false)
}

/// The cards of a chain run (spec §5d *Terms*): the positional card first,
/// then each `--card` value in the order given, each read with
/// [`card_value_strings`] and [`read_card`]. A `--card` value that does
/// not decode is refused with `read_card`'s text prefixed "card \<n\>: ",
/// \<n\> its place in the run (the positional card is card 1), as `export`
/// names a card that cannot be read (`export.rs:744-746`).
pub fn read_chain_cards(
    positional: &[String],
    more: &[String],
    network: Network,
) -> Result<Vec<mr_codec::card::Card>, Failure> {
    let strings: Vec<Vec<String>> = more.iter().map(|v| card_value_strings(v)).collect();
    std::iter::once(positional)
        .chain(strings.iter().map(Vec::as_slice))
        .enumerate()
        .map(|(i, s)| {
            read_card(s, network).map_err(|mut f| {
                if !more.is_empty() {
                    f.message = format!("card {}: {}", i + 1, f.message);
                }
                f
            })
        })
        .collect()
}

/// The chain steps of `member` and `address` (spec §5d *Reading a chain*,
/// V4 steps 3 and 4): AT1 or AT2 first among the stderr notes; then, in a
/// hand-out form (`handout`), AT6 when the card is retired, then AT3 when
/// the card is a later card or `--kits-updated` is given and the digest
/// does not match.
pub fn chain_handout_steps(
    ch: &mr_codec::chain::Chain,
    cards: &[mr_codec::card::Card],
    kits_updated: Option<&str>,
    handout: bool,
    r: &mut Report,
) -> Result<(), Failure> {
    if let Some(l) = mr_codec::chain::room_line(ch, cards) {
        r.first_notes(vec![l]);
    }
    if !handout {
        return Ok(());
    }
    let d = |i: usize| cards[i].digest().to_hex();
    if ch.is_retired(0) {
        let live = ch.live_base_of(0).expect("a retired card has a live base");
        return Err(Failure::invalid(mr_codec::chain_text::at6_handout(
            &d(0),
            &d(live),
        )));
    }
    if (cards[0].header.link.is_some() || kits_updated.is_some()) && kits_updated != Some(&d(0)) {
        return Err(Failure::refused(mr_codec::chain_text::at3_gate(&d(0))));
    }
    Ok(())
}

/// How a verb meets the chain's findings (spec §5d *Reading a chain*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainUse {
    /// `verify`, `child --check`, `member` and `address` in their hand-out
    /// forms: the not-linked refusal, AT7, AT74 and the chain-wide checks
    /// each refuse, exit 2, with the first of `Chain::warnings()`.
    Refuse,
    /// `decode`, `current`, `member --for-spend`: the not-linked refusal
    /// refuses; every finding of `Chain::warnings()` is printed with
    /// `r.warn` (so "warning: " first) and the run goes on.
    Warn,
}

/// [`mr_codec::chain::Chain::read`] over `cards` under `use_`: `Err` of
/// `Chain::read` → `Failure::invalid(e.to_string())`; then, `Refuse`: the first
/// of `chain.warnings()`, if any, → `Failure::invalid(it.to_string())`;
/// `Warn`: `r.warn(w.to_string())` for each, in order. Returns the chain.
pub fn chain_checks(
    cards: &[mr_codec::card::Card],
    use_: ChainUse,
    r: &mut Report,
) -> Result<mr_codec::chain::Chain, Failure> {
    let chain = mr_codec::chain::Chain::read(cards).map_err(|e| Failure::invalid(e.to_string()))?;
    match use_ {
        ChainUse::Refuse => {
            if let Some(w) = chain.warnings().first() {
                return Err(Failure::invalid(w.to_string()));
            }
        }
        ChainUse::Warn => {
            for w in chain.warnings() {
                r.warn(w.to_string());
            }
        }
    }
    Ok(chain)
}

/// One flag value that holds a whole `mr1` card (`export --card`, `create
/// --sibling`), as strings: split at each `mr1` start ([`card_strings`]),
/// each string's spaces and hyphens taken out, as a codeword reads them. A
/// value typed in groups is one string, never "groups split by the shell"
/// (review JF6 s55 r2-A M-1).
pub fn card_value_strings(value: &str) -> Vec<String> {
    card_strings(&[value.to_owned()])
        .iter()
        .map(|s| {
            let t = mr_codec::codex32::strip_separators(s);
            // A string that is `mr1` once its separators go (`mr1-`) keeps
            // them: it is refused as the positional card is ("0 symbols
            // after mr1"), never as "`mr1` alone", which names a space
            // (re-check of the r2 fold, M-2).
            if t.eq_ignore_ascii_case("mr1") {
                s.trim().to_owned()
            } else {
                t
            }
        })
        .collect()
}

/// [`mr_codec::seating::SeatingCard::of`], with whether the run was given
/// `--network` ([`network_given`]): a mixed-network note then names the
/// rerun too (review JF6 minors r1 N-1).
pub fn seating_card(
    card: &mr_codec::card::Card,
    network: Network,
) -> mr_codec::seating::SeatingCard {
    let mut sc = mr_codec::seating::SeatingCard::of(card, network);
    sc.network_given = network_given();
    sc.rerun = rerun_form();
    sc
}

/// The seating view of card `i` of a chain run (spec §5d *The stub check
/// across a chain*, *Its unused parent seats*): [`seating_card`] of
/// `cards[i]`, with `sc.chain.other_stubs` the stubs of every other card
/// given in card `i`'s linked group
/// (`Chain::read_all(cards).groups()`; in order, retired ones included);
/// `sc.chain.parent_missing` true when `cards[i]` is an addendum and no
/// other card given in that group is a base card (link `None` or
/// `Successor`) whose set id is its `parent_set_id`; and, on an addendum
/// whose card has a Fingerprints TLV, each unused parent seat taking the
/// master fingerprint of the first other card given in that group that
/// uses it with the same letter and declares one (Build impact (34)). On a
/// one-card run it equals [`seating_card`].
pub fn chain_seating_card(
    cards: &[mr_codec::card::Card],
    i: usize,
    network: Network,
) -> mr_codec::seating::SeatingCard {
    use mr_codec::header::CardLink;
    let card = &cards[i];
    let mut sc = seating_card(card, network);
    let group: Vec<usize> = mr_codec::chain::Chain::read_all(cards)
        .groups()
        .into_iter()
        .find(|g| g.contains(&i))
        .unwrap_or_default();
    let linked = |j: usize| j != i && group.contains(&j);
    sc.chain.other_stubs = cards
        .iter()
        .enumerate()
        .filter(|(j, _)| linked(*j))
        .filter_map(|(_, c)| mr_codec::plates::CardStubSet::of_card(c).ok())
        .collect();
    if let Some(CardLink::Addendum { parent_set_id, .. }) = card.header.link {
        sc.chain.parent_missing = !cards.iter().enumerate().any(|(j, c)| {
            linked(j)
                && matches!(c.header.link, None | Some(CardLink::Successor { .. }))
                && *c.set_id().as_bytes() == parent_set_id
        });
        if sc.has_fingerprints() {
            let unused: Vec<u8> = sc.chain.unused.iter().copied().collect();
            for s in unused {
                let at = usize::from(s);
                let fp = cards.iter().enumerate().find_map(|(j, c)| {
                    if !linked(j)
                        || at >= c.seat_letters.len()
                        || c.seat_letters[at] != card.seat_letters[at]
                        || !(0..c.shape_count())
                            .any(|k| c.shape(k).is_ok_and(|x| x.seats().contains(&s)))
                    {
                        return None;
                    }
                    c.card_seats().fingerprints.get(at).copied().flatten()
                });
                if let Some(fp) = fp {
                    if let Some(slot) = sc.seats.fingerprints.get_mut(at) {
                        *slot = Some(fp);
                    }
                }
            }
        }
    }
    sc
}

/// The command-line position (argv\[0\] the program) of each `--seat-check`
/// value, in order, as typed (spec §7, journeys r6 R6-1): a repeat found
/// after the parser, or a value without a set id on a run of several
/// cards, is named by its position in the parser's form. Unset, as in a
/// unit test, a value is named by its order among the `--seat-check`
/// values.
pub static SEAT_CHECK_POSITIONS: std::sync::OnceLock<Vec<usize>> = std::sync::OnceLock::new();

/// The parser form's input error (exit 2) for the `--seat-check` value at
/// `p` among the `--seat-check` values (from 1): "invalid value for
/// '--seat-check <\[SET_ID:\]@I=sc:HEX>' at position P (not echoed):
/// REASON" (spec §7).
pub fn seat_check_usage(p: usize, reason: &str) -> Failure {
    let at = SEAT_CHECK_POSITIONS
        .get()
        .and_then(|v| v.get(p.wrapping_sub(1)).copied())
        .unwrap_or(p);
    Failure::invalid(format!(
        "invalid value for '--seat-check <[SET_ID:]@I=sc:HEX>' at position {at} (not echoed): {reason}"
    ))
}

/// A verb's printed report: lines for stdout and warnings for stderr. Its
/// `Debug` shows how many seed prints it holds, never their text.
#[derive(Default)]
pub struct Report {
    /// Lines for stdout.
    pub out: Vec<String>,
    /// Warnings for stderr (printed `warning: …`).
    pub warnings: Vec<String>,
    /// What reading seeds prints, for stderr: **secret**, since a words
    /// seed's line carries its expanded words (spec §5c, "seed \<n\> read
    /// as \<language\>: \<words\>"). Moved here from the library's
    /// zeroizing buffer, never copied; scrubbed on drop.
    seed_prints: Zeroizing<Vec<String>>,
    /// Notes for stderr, printed as they are.
    pub notes: Vec<String>,
    /// Lines for stderr printed after everything else (spec §7 `member`:
    /// the reminder "after its output").
    pub trailer: Vec<String>,
    /// The trailer lines a usage error (exit 64) drops ([`Report::trailer_unless_usage`]).
    usage_quiet: Vec<String>,
}

impl Report {
    /// Plan D9 (b): on a card with two or more shapes, every stdout line
    /// from index `from` on that does not carry `label` ("shape k (id x)")
    /// begins `prefix` ("shape k: "); the machine-readable lines are added
    /// after this call.
    pub fn prefix_out_from(&mut self, from: usize, label: &str, prefix: &str) {
        for l in self.out.iter_mut().skip(from) {
            if !l.contains(label) {
                l.insert_str(0, prefix);
            }
        }
    }

    /// Adds a stdout line.
    pub fn line(&mut self, s: impl Into<String>) {
        self.out.push(s.into());
    }

    /// Adds stdout lines.
    pub fn lines<I: IntoIterator<Item = String>>(&mut self, v: I) {
        self.out.extend(v);
    }

    /// Adds a warning (each distinct text once).
    pub fn warn(&mut self, s: impl Into<String>) {
        let s = s.into();
        if !self.warnings.contains(&s) {
            self.warnings.push(s);
        }
    }

    /// Adds a warning that may repeat another's text: one line per
    /// occurrence (spec §5a: the bare-constant warning, "once for each such
    /// constant", spec PR 40 (1)).
    pub fn warn_each(&mut self, s: impl Into<String>) {
        self.warnings.push(s.into());
    }

    /// Takes the prints of reading seeds (a zeroizing buffer, moved in).
    pub fn take_seed_prints(&mut self, prints: Zeroizing<Vec<String>>) {
        if self.seed_prints.is_empty() {
            self.seed_prints = prints;
        } else {
            let mut prints = prints;
            self.seed_prints.append(&mut prints);
        }
    }

    /// Rewrites every warning through `f` (`create`'s typed `@j` beside
    /// each stored seat, spec §4), keeping each distinct text once, except
    /// that a text added more than once ([`Report::warn_each`]) keeps its
    /// repeats.
    pub fn map_warnings(&mut self, f: impl Fn(&str) -> String) {
        let old = std::mem::take(&mut self.warnings);
        for (i, w) in old.iter().enumerate() {
            let m = f(w);
            if old[..i].contains(w) {
                self.warnings.push(m);
            } else {
                self.warn(m);
            }
        }
    }

    /// Adds secret stderr lines (a seed's word 1): moved into the seed-print
    /// channel, printed first on stderr and scrubbed on drop.
    pub fn secret_lines(&mut self, lines: Zeroizing<Vec<String>>) {
        self.take_seed_prints(lines);
    }

    /// Adds a stderr note.
    pub fn note(&mut self, s: impl Into<String>) {
        self.notes.push(s.into());
    }

    /// Puts `lines` first among the stderr notes, in their order (spec §5d
    /// *The room signal*: AT1 or AT2 "on stderr, before any other line";
    /// `current`'s later-card line right after it). Only the seed prints,
    /// which `Report::write` always prints first, come before them.
    pub fn first_notes(&mut self, lines: Vec<String>) {
        let rest = std::mem::take(&mut self.notes);
        self.notes = lines;
        self.notes.extend(rest);
    }

    /// Adds a trailer line that a run ending in a usage error (exit 64)
    /// does not print, as clap's usage errors, which never reach a verb,
    /// print none: `member`'s Coldcard line (spec PR 24; review PR24 r4
    /// M-r4-1). Every other trailer line, and all other output, still
    /// prints on a usage error (`address`'s signer-screen line is printed
    /// on every run).
    pub fn trailer_unless_usage(&mut self, s: impl Into<String>) {
        let s = s.into();
        self.usage_quiet.push(s.clone());
        self.trailer.push(s);
    }

    /// Drops the [`Report::trailer_unless_usage`] lines; `main` calls it
    /// when the run fails with a usage error, before `Report::write`.
    pub fn drop_usage_quiet(&mut self) {
        let quiet = std::mem::take(&mut self.usage_quiet);
        self.trailer.retain(|t| !quiet.contains(t));
    }
}

/// B4: which stream a printed line goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Standard output.
    Stdout,
    /// Standard error.
    Stderr,
}

/// B4: one line `mr` prints for a report, in print order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed<'a> {
    /// Its stream.
    pub stream: Stream,
    /// Whether it is a line of the seed-print channel (secret).
    pub seed_print: bool,
    /// Its text, without the line end (a warning with its `warning: `).
    pub text: std::borrow::Cow<'a, str>,
}

impl Report {
    /// B4: every line `Report::write` prints, in its fixed order whatever
    /// order they were added in: the seed prints (so the "seed n read as"
    /// lines always come first, review M11 r2 N-n-2), the notes, the
    /// warnings (each `warning: …`), the stdout lines, the trailer.
    pub fn printed(&self) -> Vec<Printed<'_>> {
        use std::borrow::Cow;
        let mut v = Vec::new();
        for p in self.seed_prints.iter() {
            v.push(Printed {
                stream: Stream::Stderr,
                seed_print: true,
                text: Cow::Borrowed(p.as_str()),
            });
        }
        for n in &self.notes {
            v.push(Printed {
                stream: Stream::Stderr,
                seed_print: false,
                text: Cow::Borrowed(n.as_str()),
            });
        }
        for w in &self.warnings {
            v.push(Printed {
                stream: Stream::Stderr,
                seed_print: false,
                text: Cow::Owned(format!("warning: {w}")),
            });
        }
        for l in &self.out {
            v.push(Printed {
                stream: Stream::Stdout,
                seed_print: false,
                text: Cow::Borrowed(l.as_str()),
            });
        }
        for t in &self.trailer {
            v.push(Printed {
                stream: Stream::Stderr,
                seed_print: false,
                text: Cow::Borrowed(t.as_str()),
            });
        }
        v
    }
}

impl std::fmt::Debug for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Report")
            .field("out", &self.out)
            .field("warnings", &self.warnings)
            .field(
                "seed_prints",
                &format_args!("[{} lines]", self.seed_prints.len()),
            )
            .field("notes", &self.notes)
            .field("trailer", &self.trailer)
            .finish()
    }
}

/// What a value looks like when it may be seed material, for a refusal that
/// never echoes it (review M11 I-3, r2 N-I-1, N-m-1): "an ms1 string" when a
/// token starts `ms1`, "seed words (n words, not echoed)" when a token is a word of some
/// BIP-39 list (spec §5c's matching: a word, its accent-less form or its
/// 4-letter prefix). Tokens are split on whitespace and commas, so a
/// comma-joined phrase counts too. `None` for anything else.
pub fn seed_like(s: &str) -> Option<String> {
    mr_codec::seeds::looks_like_seed(s)
}

/// Whether `s` starts with `prefix`, in either case.
pub fn starts(s: &str, prefix: &str) -> bool {
    s.trim_start()
        .get(..prefix.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
}

/// What a single value is when it is a secret by its form alone (review
/// M11 r3 N3-m-2): an ms1 string, an extended private key, a WIF or other
/// base58 key, hex of 32 digits or more, or two or more words of a BIP-39
/// list ([`list_word`]: any list, any case, any Unicode normalisation;
/// review M13a r3 r3-i-1) joined by any non-letters. Stricter than
/// [`seed_like`], so ordinary text (a fragment name, one English word) is
/// not taken for one. An extended public key (`xpub`, `tpub`, …) and a
/// card's `mr1`, md1 or mk1 string are public, never a key here (review
/// M13a r4: the output scrub sees them printed).
pub fn secret_kind(s: &str) -> Option<String> {
    let t = s.trim();
    if let Some(k) = key_kind(t) {
        return Some(k);
    }
    let words: Vec<&str> = t
        .split(|c: char| !word_char(c))
        .filter(|w| !w.is_empty())
        .collect();
    let all_words = words.iter().all(|w| list_word(w));
    (words.len() >= 2 && all_words)
        .then(|| format!("seed words ({} words, not echoed)", words.len()))
}

/// [`secret_kind`]'s key forms: an ms1 string (10 characters or more), an
/// extended private key, a WIF or other base58 key of 50 characters or
/// more, hex of 32 digits or more.
fn key_kind(t: &str) -> Option<String> {
    // An ms1 string past its prefix (the bare word "ms1", as in `mr`'s own
    // texts, names no secret).
    if starts(t, "ms1") && t.trim().len() >= 10 {
        return Some("an ms1 string (not echoed)".into());
    }
    if ["mr1", "md1", "mk1"].iter().any(|h| starts(t, h)) {
        return None;
    }
    let b58 = |c: char| c.is_ascii_alphanumeric() && !matches!(c, '0' | 'O' | 'I' | 'l');
    let version = |v: &str| t.get(1..4).is_some_and(|p| p.eq_ignore_ascii_case(v));
    if t.len() >= 50 && version("prv") && t.chars().all(b58) {
        return Some("an extended private key (not echoed)".into());
    }
    if t.len() >= 50 && !version("pub") && t.chars().all(b58) {
        return Some("a WIF or base58 key (not echoed)".into());
    }
    // Hex, with or without a `0x` (review M13a r5 r5-i-4).
    let h = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if h.len() >= 32 && h.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("hex of {} chars (not echoed)", h.len()));
    }
    None
}

/// A key written in groups (review M13a r5 r5-i-4): a run of 2 or more
/// tokens separated only by spaces, `:` or `-` that, joined, is a key by
/// [`key_kind`] (hex in groups of 8 or 4, `48:2a:…`, a WIF, an extended
/// private key or an ms1 string in groups of 4).
fn grouped_key(v: &str) -> Option<String> {
    let toks: Vec<&str> = v
        .split(|c: char| c.is_whitespace() || c == ':' || c == '-')
        .filter(|t| !t.is_empty())
        .collect();
    for start in 0..toks.len() {
        let mut joined = String::new();
        for (k, t) in toks[start..].iter().enumerate() {
            if !t.chars().all(|c| c.is_ascii_alphanumeric()) {
                break;
            }
            joined.push_str(t);
            if k >= 1 {
                // Words joined are no base58 key: a WIF begins with its
                // version character and holds digits.
                let wif = joined.starts_with(['5', 'K', 'L', 'c', '9'])
                    && joined.chars().any(|c| c.is_ascii_digit());
                match key_kind(&joined) {
                    Some(kind) if !kind.starts_with("a WIF") || wif => return Some(kind),
                    _ => {}
                }
            }
        }
    }
    None
}

/// Whether `c` belongs to a word: a letter, or a combining mark (an
/// accent or a voiced-kana mark of an NFKD word; review M13a r3 r3-i-1).
fn word_char(c: char) -> bool {
    c.is_alphabetic() || is_combining_mark(c)
}

/// Whether `w` is a word of some BIP-39 list, by spec §5c's matching
/// ([`mr_codec::seeds::match_word`]: NFKD on both sides, so a word typed
/// in NFC, a keyboard's form, matches the list's NFKD one; any case; the
/// accent-less form and the 4-letter prefix of a Latin list's word)
/// (review M13a r3 r3-i-1).
pub(crate) fn list_word(w: &str) -> bool {
    let w: Zeroizing<String> = Zeroizing::new(w.chars().flat_map(char::to_lowercase).collect());
    mr_codec::seeds::SeedLanguage::ALL
        .into_iter()
        .any(|l| mr_codec::seeds::match_word(l, &w).is_some())
}

/// A word folded for the looser matches ([`near_word`], [`run_together`])
/// and the output scrub: NFKD, without combining marks, lower case (spec
/// §5c's accent-less form).
pub(crate) fn fold(w: &str) -> Zeroizing<String> {
    Zeroizing::new(
        w.nfkd()
            .filter(|c| !is_combining_mark(*c))
            .flat_map(char::to_lowercase)
            .collect(),
    )
}

/// Every list's words folded, for the looser matches (review M13a r3
/// r3-m-2). Public list words only: nothing here is a secret.
struct Folded {
    /// Each list's folded words and, for a Latin list, their 4-letter
    /// prefixes (spec §5c), with the longest word's length in chars.
    lists: Vec<(std::collections::HashSet<String>, usize)>,
    /// Every list's folded words.
    all: std::collections::HashSet<String>,
    /// Each folded word of 4 or more chars with one char left out.
    short: std::collections::HashSet<String>,
    /// Each folded word of 4 or more chars with one char replaced by U+0000.
    swapped: std::collections::HashSet<String>,
    /// The words of the one-character lists (Chinese).
    single: std::collections::HashSet<char>,
}

fn folded() -> &'static Folded {
    static F: std::sync::OnceLock<Folded> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        let mut f = Folded {
            lists: Vec::new(),
            all: Default::default(),
            short: Default::default(),
            swapped: Default::default(),
            single: Default::default(),
        };
        for l in mr_codec::seeds::SeedLanguage::ALL {
            let mut set = std::collections::HashSet::new();
            let mut longest = 0;
            for w in l.words() {
                let w = fold(w).to_string();
                let cs: Vec<char> = w.chars().collect();
                longest = longest.max(cs.len());
                if l.is_latin() && cs.len() >= 4 {
                    set.insert(cs[..4].iter().collect::<String>());
                }
                if cs.len() >= 4 {
                    for i in 0..cs.len() {
                        let mut d = cs.clone();
                        d.remove(i);
                        f.short.insert(d.into_iter().collect());
                        let mut r = cs.clone();
                        r[i] = '\0';
                        f.swapped.insert(r.into_iter().collect());
                    }
                }
                f.all.insert(w.clone());
                set.insert(w);
            }
            if longest == 1 {
                f.single.extend(set.iter().filter_map(|w| w.chars().next()));
            }
            f.lists.push((set, longest));
        }
        f
    })
}

/// Whether `w` is within one letter of a list word (review M13a r3
/// r3-m-2): a word of 4 or more letters with one letter added, left out
/// or changed; or, in a one-character list (Chinese), a word with one
/// ASCII letter glued before or after it (review M13a r4 r4-m-2). Other
/// short tokens are too common in plain text to count.
pub(crate) fn near_word(w: &str) -> bool {
    let f = folded();
    let w = fold(w);
    let cs: Zeroizing<Vec<char>> = Zeroizing::new(w.chars().collect());
    if cs.len() == 2 {
        let glued = |a: char, b: char| f.single.contains(&a) && b.is_ascii_alphabetic();
        return glued(cs[0], cs[1]) || glued(cs[1], cs[0]);
    }
    if cs.len() < 4 {
        return false;
    }
    if f.all.contains(w.as_str()) || f.short.contains(w.as_str()) {
        return true;
    }
    (0..cs.len()).any(|i| {
        let mut d = Zeroizing::new(cs.to_vec());
        d.remove(i);
        let added: Zeroizing<String> = Zeroizing::new(d.iter().collect());
        let mut r = Zeroizing::new(cs.to_vec());
        r[i] = '\0';
        let changed: Zeroizing<String> = Zeroizing::new(r.iter().collect());
        (d.len() >= 3 && f.all.contains(added.as_str())) || f.swapped.contains(changed.as_str())
    })
}

/// The number of list words `w` is when it is words of one list run
/// together with no separator (review M13a r3 r3-m-2): 2 or more, each a
/// whole word or, in a Latin list, its 4-letter prefix (spec §5c); in a
/// list that is not Latin (Chinese, Japanese, Korean), a single ASCII
/// letter glued after a word is passed over (review M13a r4 r4-m-2; r5). `None` otherwise. On its own
/// this names nothing: [`value_secret`] counts these words with the
/// value's others (review M13a r4 r4-n-1: "basementsafe", "homeoffice").
fn run_together(w: &str) -> Option<usize> {
    let w = fold(w);
    let cs: Zeroizing<Vec<char>> = Zeroizing::new(w.chars().collect());
    if cs.len() < 2 {
        return None;
    }
    let mut best: Option<usize> = None;
    for (set, longest) in &folded().lists {
        // most[i]: the most words that make up the first i chars.
        let mut most: Vec<Option<usize>> = vec![None; cs.len() + 1];
        most[0] = Some(0);
        for i in 0..cs.len() {
            let Some(m) = most[i] else { continue };
            for len in 1..=(*longest).min(cs.len() - i) {
                let piece: Zeroizing<String> = Zeroizing::new(cs[i..i + len].iter().collect());
                if set.contains(piece.as_str()) {
                    let e = &mut most[i + len];
                    *e = Some(e.map_or(m + 1, |x| x.max(m + 1)));
                }
            }
            if i > 0 && cs[i].is_ascii_alphabetic() && !cs[i - 1].is_ascii() {
                let e = &mut most[i + 1];
                *e = Some(e.map_or(m, |x| x.max(m)));
            }
        }
        if let Some(n) = most[cs.len()].filter(|n| *n >= 2) {
            best = Some(best.map_or(n, |b| b.max(n)));
        }
    }
    best
}

/// The fewest consecutive list words that make a run of seed words
/// ([`value_secret`]); a name or role of two list words is not one.
const WORD_RUN: usize = 3;

/// The fewest words, counted loosely, that make a phrase
/// ([`value_secret`]): BIP-39's shortest phrase.
const PHRASE: usize = 12;

/// What `v` holds when some of it looks like a secret (review M13a r2
/// r2-m-1, r3 r3-i-1, r3-m-2, r4), and the pieces of `v` that do: the
/// kind of the whole value, then each run to replace. Conservative, for
/// any value the output scrub (`crate::out`) sees. Words are compared
/// by [`list_word`] (any list, any case, any Unicode normalisation):
/// - a token between non-alphanumerics that [`secret_kind`] names (an ms1
///   string, an extended private key or other base58 key, hex entropy),
///   so punctuation, quotes or brackets around it hide nothing;
/// - the whole value wholly two or more list words ([`secret_kind`]);
/// - a run of [`WORD_RUN`] or more consecutive words of a BIP-39 list
///   (the word tokens, any separators between them), so a stray token or
///   one mistyped word leaves the rest of a phrase covered;
/// - 12 or more word tokens of which two in three are list words (a
///   phrase with several typos);
/// - [`PHRASE`] or more words counted loosely, wherever they stand, or
///   [`PHRASE`] or more word tokens of which half count (review M13a r6
///   r6-m-2: every other word mistyped twice, or a junk token after each
///   word): each
///   token that is a list word or within one letter of one
///   ([`near_word`]) counts one, and each token that is 2 or more list
///   words run together ([`run_together`]) counts its words (a phrase
///   with every word mistyped, a 3-letter word among them, run together
///   whole or in pieces, a Chinese phrase with letters glued on).
///
/// With words, each run of two or more list words is replaced too.
pub(crate) fn value_secret(v: &str) -> Option<(String, Vec<&str>)> {
    let mut runs: Vec<&str> = Vec::new();
    let mut kind: Option<String> = secret_kind(v).or_else(|| grouped_key(v));
    // Tokens between non-alphanumerics.
    for t in v.split(|c: char| !c.is_alphanumeric()) {
        if let Some(k) = secret_kind(t) {
            kind.get_or_insert(k);
            runs.push(t);
        }
    }
    // Alphabetic tokens with their byte ranges.
    let mut toks: Vec<(usize, usize, bool)> = Vec::new();
    let mut at = None;
    for (i, c) in v.char_indices().chain(std::iter::once((v.len(), ' '))) {
        match (word_char(c) && i < v.len(), at) {
            (true, None) => at = Some(i),
            (false, Some(b)) => {
                toks.push((b, i, list_word(&v[b..i])));
                at = None;
            }
            _ => {}
        }
    }
    let listed = toks.iter().filter(|t| t.2).count();
    let mut longest = 0;
    let mut word_runs: Vec<&str> = Vec::new();
    let mut k = 0;
    while k < toks.len() {
        if !toks[k].2 {
            k += 1;
            continue;
        }
        let first = k;
        while k < toks.len() && toks[k].2 {
            k += 1;
        }
        longest = longest.max(k - first);
        if k - first >= 2 {
            word_runs.push(&v[toks[first].0..toks[k - 1].1]);
        }
    }
    let mut wordy = longest >= WORD_RUN || (toks.len() >= 12 && 3 * listed >= 2 * toks.len());
    let mut count = listed;
    // Words counted loosely.
    let mut loose = 0;
    let mut together: Vec<&str> = Vec::new();
    for t in &toks {
        let w = &v[t.0..t.1];
        if t.2 {
            loose += 1;
        } else if let Some(n) = run_together(w) {
            loose += n;
            together.push(w);
        } else if near_word(w) {
            loose += 1;
        }
    }
    if loose >= PHRASE || (toks.len() >= PHRASE && 2 * loose >= toks.len()) {
        if !wordy {
            count = loose;
        }
        wordy = true;
        runs.extend(together);
    }
    if wordy {
        kind.get_or_insert(format!("seed words ({count} words, not echoed)"));
        runs.extend(word_runs);
    }
    kind.map(|k| (k, runs))
}

/// The most word tokens a user-chosen label may hold ([`label_secret`]).
pub const LABEL_WORDS: usize = 5;

/// The most characters a user-chosen label may hold ([`label_secret`]).
pub const LABEL_CHARS: usize = 40;

/// The most characters one token of a user-chosen label may hold
/// ([`label_secret`]; review M13a r8 r8-m-1). The longest BIP-39 word has
/// 8 letters, so a list word fits; a glued run of more than 4 words does
/// not.
pub const LABEL_TOKEN: usize = 12;

/// The most list words of one list found in `w` in order, any characters
/// between or around them passed over (review M13a r8 r8-m-1): each a whole
/// word or, in a Latin list, its 4-letter prefix (spec §5c). So a stray or
/// mistyped character in a glued run hides none of the run's other words.
fn glued_words(w: &str) -> usize {
    let w = fold(w);
    let cs: Zeroizing<Vec<char>> = Zeroizing::new(w.chars().collect());
    let mut best = 0;
    for (set, longest) in &folded().lists {
        // most[i]: the most words found in the first i chars.
        let mut most = vec![0usize; cs.len() + 1];
        for i in 0..cs.len() {
            let m = most[i];
            most[i + 1] = most[i + 1].max(m);
            for len in 1..=(*longest).min(cs.len() - i) {
                let piece: Zeroizing<String> = Zeroizing::new(cs[i..i + len].iter().collect());
                if set.contains(piece.as_str()) {
                    most[i + len] = most[i + len].max(m + 1);
                }
            }
        }
        best = best.max(most[cs.len()]);
    }
    best
}

/// Why a user-chosen label (a `--role` name, a hot device's name) is
/// refused, said after "the name" (review M13a r4 r4-m-1; r7 r7-m-1,
/// r7-m-2; r8 r8-m-1; errata E47): `None` when it is taken. The rule is
/// structural, in the allowlist's spirit, not a count of seed words:
/// - a label that is key-shaped ([`key_kind`] of the whole, of a token
///   between non-alphanumerics, or of groups by [`grouped_key`]) is named
///   by its kind;
/// - otherwise a label of more than [`LABEL_CHARS`] characters, more than
///   [`LABEL_WORDS`] words, or a token of more than [`LABEL_TOKEN`]
///   characters (combining marks not counted) is refused by that bound.
///   Its words are its tokens between non-alphanumerics; a token counts
///   the most list words of one list found in it in order, any other
///   characters passed over ([`glued_words`]), and each Chinese character
///   (a word of the Chinese lists) counts one.
///
/// So a label that is taken shows at most 5 words of a phrase as typed,
/// each a whole list word or a Latin list's 4-letter prefix, glued or not;
/// a stray or mistyped character in a glued run hides none of the run's
/// other words, which are counted past it. What the bound does not count
/// are words typed with a mistake or cut short below 4 letters (not list words): glued into tokens of
/// at most 12 characters, a label of 40 characters can hold 12 3-letter
/// words each with one letter wrong or cut to their first 3 letters.
pub fn label_secret(name: &str) -> Option<String> {
    let key = key_kind(name.trim())
        .or_else(|| grouped_key(name))
        .or_else(|| {
            name.split(|c: char| !c.is_alphanumeric())
                .find_map(key_kind)
        });
    if let Some(kind) = key {
        return Some(format!("looks like {kind}"));
    }
    let toks: Vec<&str> = name
        .split(|c: char| !c.is_alphanumeric() && !is_combining_mark(c))
        .filter(|t| !t.is_empty())
        .collect();
    let long = toks
        .iter()
        .any(|t| t.chars().filter(|c| !is_combining_mark(*c)).count() > LABEL_TOKEN);
    let words = || -> usize {
        toks.iter()
            .map(|t| {
                let han = t.chars().filter(|c| is_han(*c)).count();
                glued_words(t).max(han).max(1)
            })
            .sum()
    };
    (long || name.chars().count() > LABEL_CHARS || words() > LABEL_WORDS).then(|| {
        format!(
            "is too long (not echoed): a name may hold at most {LABEL_WORDS} words and {LABEL_CHARS} characters, and no word longer than {LABEL_TOKEN} characters (split a longer word with a separator)"
        )
    })
}

/// Whether `c` is a CJK ideograph (a Chinese list's words are one each).
fn is_han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F)
}

/// A flag's value named by its position among that flag's values (the
/// allowlist, errata E47; review M13a r5): "`--role` value 2".
pub fn nth(flag: &str, k: usize) -> String {
    format!("`{flag}` value {k}")
}

/// The names of the descriptor grammar (fragments, wrappers, script
/// types): public, so a parser's text may say them though the template
/// holds them.
const DESCRIPTOR_NAMES: &[&str] = &[
    "a",
    "after",
    "and",
    "andor",
    "b",
    "c",
    "d",
    "hash160",
    "hash256",
    "j",
    "l",
    "liana",
    "multi",
    "n",
    "older",
    "or",
    "pk",
    "pkh",
    "ripemd160",
    "s",
    "sh",
    "sha256",
    "sortedmulti",
    "t",
    "thresh",
    "tr",
    "u",
    "unspendable",
    "v",
    "wpkh",
    "wsh",
];

/// A template's parse failure (review M11 r3 N3-m-2; M13a r5, errata
/// E47): never a text of the template. A value with no `(` is never a
/// template: it is named only by what it looks like, then `hint`. In a
/// template's error, each quoted part drawn from the template is left out
/// and the first is named by its character ("template: at character 17:
/// …"); the parser's own words are kept only when every word outside a
/// quote is one of its message words ([`crate::app::vocab::PARSER_WORDS`]) and
/// none of 3 letters or more is drawn from the template (a fragment name
/// aside), and otherwise the refusal says only that the template does not
/// parse.
pub fn template_failure<'a>(
    input: &'a str,
    what: &'static str,
    hint: &'static str,
) -> impl Fn(mr_codec::Error) -> Failure + 'a {
    move |e| {
        if !input.contains('(') {
            // A secret on the command line is refused (exit 8); a bare
            // word is an invalid template (exit 2).
            let (code, kind) = match value_secret(input) {
                Some((k, _)) => (exit_codes::REFUSED, k),
                None => (exit_codes::INVALID, "a bare word (not echoed)".into()),
            };
            return Failure::with_code(
                code,
                format!("{what}: the argument looks like {kind}; {hint}"),
            );
        }
        Failure::invalid(template_text(input, &e))
    }
}

/// [`template_failure`]'s text for a template (with a `(`).
pub fn template_text(input: &str, e: &mr_codec::Error) -> String {
    use mr_codec::Error as E;
    let at = |n: Option<usize>| n.map_or(String::new(), |n| format!("at character {n}: "));
    match e {
        E::TemplateShape(inner) => {
            let (n, msg) = parser_text(input, inner, true);
            let msg = match n {
                Some(_) => without_offsets(&msg),
                None => msg,
            };
            format!("template: {}md1 cannot carry this template: {msg}", at(n))
        }
        E::PlaceholderSyntax(inner) => {
            let (n, msg) = parser_text(input, inner, false);
            format!("template: {}{msg}", at(n))
        }
        other => public_text(other),
    }
}

/// `msg` without the parser's "(position N)" offsets (review M13a r6
/// r6-n-4): the parser counts bytes of the text after key substitution,
/// so beside `mr`'s "at character N" it would name a second place.
fn without_offsets(msg: &str) -> String {
    let mut out = String::new();
    let mut rest = msg;
    while let Some(at) = rest.find("(position ") {
        let tail = &rest[at + "(position ".len()..];
        let n = tail.bytes().take_while(u8::is_ascii_digit).count();
        if n > 0 && tail[n..].starts_with(')') {
            out.push_str(rest[..at].trim_end());
            rest = &tail[n + 1..];
        } else {
            out.push_str(&rest[..at + 1]);
            rest = &rest[at + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// The 1-based character of `input` where `piece` (or its longest
/// alphanumeric run) first stands, in any ASCII case.
fn locate(input: &str, piece: &str) -> Option<usize> {
    let hay = input.to_ascii_lowercase();
    let find = |p: &str| -> Option<usize> {
        let p = p.to_ascii_lowercase();
        (!p.is_empty())
            .then(|| hay.find(&p))
            .flatten()
            .map(|b| input[..b].chars().count() + 1)
    };
    find(piece).or_else(|| {
        let mut runs: Vec<&str> = piece
            .split(|c: char| !c.is_alphanumeric())
            .filter(|r| !r.is_empty())
            .collect();
        runs.sort_by_key(|r| std::cmp::Reverse(r.len()));
        runs.into_iter().find_map(find)
    })
}

/// A parser's message on `input`, with the quoted parts drawn from it left
/// out, and the character where the first stands (see
/// [`template_failure`]). With `words`, the rest is checked against the
/// parser's vocabulary.
fn parser_text(input: &str, msg: &str, words: bool) -> (Option<usize>, String) {
    const GENERIC: &str = "the descriptor does not parse (the parser's text would quote the template, so it is not shown)";
    let lower = input.to_lowercase();
    let word_ok = |w: &str| -> bool {
        if w.bytes().all(|b| b.is_ascii_digit()) {
            return w.len() <= 10;
        }
        let l = w.to_ascii_lowercase();
        if crate::app::vocab::PARSER_WORDS
            .binary_search(&l.as_str())
            .is_err()
        {
            return false;
        }
        l.len() < 3 || DESCRIPTOR_NAMES.contains(&l.as_str()) || !lower.contains(&l)
    };
    let plain_ok = |t: &str| -> bool {
        let mut run = String::new();
        for c in t.chars().chain(std::iter::once(' ')) {
            let same_kind = run
                .chars()
                .next()
                .is_some_and(|r| r.is_ascii_digit() == c.is_ascii_digit());
            if c.is_ascii_alphanumeric() && (run.is_empty() || same_kind) {
                run.push(c);
                continue;
            }
            if !run.is_empty() && !word_ok(&run) {
                return false;
            }
            run.clear();
            if c.is_alphanumeric() && !c.is_ascii() {
                return false;
            }
            if c.is_ascii_alphanumeric() {
                run.push(c);
            }
        }
        true
    };
    let mut first = None;
    let mut out = String::new();
    let mut rest = msg;
    let quote = |c: char| matches!(c, '\'' | '"' | '`' | '«');
    while let Some((i, q)) = rest.char_indices().find(|(_, c)| quote(*c)) {
        let close = if q == '«' { '»' } else { q };
        let after = &rest[i + q.len_utf8()..];
        let Some(end) = after.find(close) else { break };
        let body = &after[..end];
        out.push_str(&rest[..i]);
        let tail = &after[end + close.len_utf8()..];
        if !body.chars().any(char::is_alphanumeric) {
            // Punctuation only: the grammar's own (`(` not closed).
            out.push(q);
            out.push_str(body);
            out.push(close);
        } else if let Some(n) = locate(input, body) {
            first = first.or(Some(n));
        } else if words && !plain_ok(body) {
            out.push_str("(not shown)");
        } else {
            out.push(q);
            out.push_str(body);
            out.push(close);
        }
        rest = tail;
    }
    out.push_str(rest);
    // Tidy the gaps a left-out part leaves.
    let mut t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for (a, b) in [(" :", ":"), (" ,", ","), (" )", ")"), ("( ", "(")] {
        t = t.replace(a, b);
    }
    let t = t.trim().trim_end_matches(':').trim().to_owned();
    if words && !plain_ok(&t) {
        return (first, GENERIC.to_owned());
    }
    (first, t)
}

/// Lowercase hex.
pub fn hex(b: &[u8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

/// The shape `--shape k` names on `card` (spec §3 *Shapes*: `member`,
/// `address`, `current` and `units` take `--shape k`, default 0), or T14
/// (usage): "this card has \<K> shapes: give `--shape` 0 … \<K−1>", then
/// each shape's display id and the seats it uses, one line each.
pub fn card_shape(
    card: &mr_codec::card::Card,
    k: Option<usize>,
) -> Result<mr_codec::card::CardShape<'_>, Failure> {
    card.shape(k.unwrap_or(0)).map_err(|e| {
        let mut shapes = Vec::new();
        for j in 0..card.shape_count() {
            let Ok(s) = card.shape(j) else { continue };
            let mut seats = s.seats();
            seats.sort_unstable();
            let list: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
            shapes.push(format!("{}: seats {}", s.label(), list.join(", ")));
        }
        Failure::invalid(format!("{e}\n{}", shapes.join("\n")))
    })
}

/// The run's shape for a printed command (plan D9 (a)): `Some(k)` on a card
/// with two or more shapes, `None` on a one-shape card.
pub fn printed_shape(card: &mr_codec::card::Card, k: Option<usize>) -> Option<usize> {
    (card.shape_count() > 1).then(|| k.unwrap_or(0))
}

#[cfg(test)]
thread_local! {
    static NOTED_HERE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Test only: the place noted on this thread by [`note_stdin_whole_text`]; the
/// process-wide flag is first-wins, so one test would hide another in a shared process.
#[cfg(test)]
pub fn noted_here() -> Option<String> {
    NOTED_HERE.with(|c| c.borrow().clone())
}

/// Test only: clears [`noted_here`].
#[cfg(test)]
pub fn clear_noted_here() {
    NOTED_HERE.with(|c| *c.borrow_mut() = None);
}

/// The place text (as `mr` names it, for example `` `--keys-file` ``) of the
/// first whole-text stdin reader that read stdin to its end in this run
/// (FIX stdio contract D5), set only off a terminal.
static STDIN_WHOLE_TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Notes that a whole-text stdin reader (`--shapes -`, `--slots -`,
/// `--keys-file -`, `--root-record -`, `--seat-lines -`, a `--seeds-file -`)
/// read stdin to its end: called right after the read returned `Ok`, with
/// the reader's place text. The first call wins for the process lifetime.
/// The CLI runs one command per process. A host running independent commands
/// must isolate processes because this state is not reset between calls. Nothing is noted when stdin
/// is a terminal: there stdin can be read again after the end of input, so
/// a later question is asked as before.
pub fn note_stdin_whole_text(place: &str) {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        #[cfg(test)]
        NOTED_HERE.with(|c| *c.borrow_mut() = Some(place.to_owned()));
        let _ = STDIN_WHOLE_TEXT.set(place.to_owned());
    }
}

/// The place text noted by [`note_stdin_whole_text`], if one was.
pub fn stdin_whole_text() -> Option<&'static str> {
    STDIN_WHOLE_TEXT.get().map(String::as_str)
}

/// All of stdin, read through the one locked `std::io::stdin()` handle that
/// the line readers use, so bytes they buffered are read next (FIX
/// in-dash-stdin D9). `cap` bounds the read: at most `cap + 1` bytes come
/// back, so a caller sees that the input is over its cap.
pub fn stdin_bytes(cap: Option<u64>) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut buf = Vec::new();
    let lock = std::io::stdin().lock();
    match cap {
        Some(c) => lock.take(c.saturating_add(1)).read_to_end(&mut buf)?,
        None => {
            let mut lock = lock;
            lock.read_to_end(&mut buf)?
        }
    };
    Ok(buf)
}

/// Re-run a terminal-bound test with EOF on stdin, so local runs check the
/// same nonterminal path as CI. Return true in the parent only.
#[cfg(test)]
pub(crate) fn with_null_stdin(module: &str, test: &str) -> bool {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() {
        return false;
    }
    let module = module.split_once("::").unwrap().1;
    let name = format!("{module}::{test}");
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name, "--nocapture"])
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"),
        "{out:?}"
    );
    true
}
