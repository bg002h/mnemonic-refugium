//! What every verb shares: failures and their exit codes (plan D9), reading
//! a card from its strings, and printing (output on stdout, warnings on
//! stderr as `warning: …`).
//! `mr`'s part of this module; the rest is `mr_codec::app::common`.

#[allow(unused_imports)]
pub use mr_codec::app::common::*;

use zeroize::Zeroizing;

use crate::out::Sink;
use crate::request::ChainRequest;
use std::mem::take;

/// `--card` on `decode`, `verify`, `member`, `address` and `current` (spec
/// §5d *Giving the chain*, Build impact (4)): the other cards of the chain,
/// one card per value, a chunked card's strings in that one value separated
/// by spaces ([`card_value_strings`]).
#[derive(clap::Args, Debug, Default, Clone)]
pub struct ChainArgs {
    /// Another card of this set's chain, one card per value (a chunked
    /// card's strings in one value, separated by spaces); repeat for each
    /// card.
    #[arg(id = "chain_card", long = "card", value_name = "mr1", value_parser = CardString { mr1_only: true, md1: false })]
    pub card: Vec<String>,
}

impl crate::common::ChainArgs {
    /// B1-2: moves every field into a `ChainRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> ChainRequest {
        let crate::common::ChainArgs { card } = self;
        ChainRequest { card: take(card) }
    }
}

/// `--kits-updated`'s parser (spec §5d *The `--kits-updated` gate*): 16 hex
/// digits, either case, read in lower case; anything else is the usage
/// error [`mr_codec::chain_text::KITS_UPDATED_USAGE`], exit 2 (an input's value, errata E105).
pub fn parse_kits_updated(s: &str) -> Result<String, String> {
    if s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(s.to_ascii_lowercase())
    } else {
        Err(mr_codec::chain_text::KITS_UPDATED_USAGE.to_owned())
    }
}

/// A number flag's value (`--height`, `--time`, `--epoch`, `--slot`,
/// `--index`): a placeholder of `mr`'s printed text pasted unchanged, the
/// word or the `letter` printed for this flag, is named (journeys r7 R7-11),
/// any other value parsed as clap would. A number out of `0 … max` says the
/// range (with `note` after it, when given), never the value, as clap's own
/// integer parser did (errata E47); a value with stray whitespace is no
/// number, and keeps clap's "invalid digit" text (re-check r1 M-4; a sign is
/// read as an integer, so `-5` and `+4294967296` say the range: re-check r2
/// M-1).
fn number<T: std::str::FromStr>(s: &str, letter: char, max: u128, note: &str) -> Result<T, String>
where
    T::Err: std::fmt::Display,
{
    if mr_codec::guard::printed_placeholder_for(s, letter) {
        return Err(mr_codec::guard::placeholder_text(s, "the number"));
    }
    s.parse::<T>().map_err(|e| {
        if s.parse::<i128>().is_ok() {
            format!(
                "not in 0 … {}{note}",
                mr_codec::tip::fmt_int(i128::try_from(max).unwrap_or(i128::MAX))
            )
        } else {
            e.to_string()
        }
    })
}

/// `--height` (a `u32`).
pub fn parse_height(s: &str) -> Result<u32, String> {
    number(s, 'H', u128::from(u32::MAX), "")
}

/// `--time` (a `u32`).
pub fn parse_time(s: &str) -> Result<u32, String> {
    number(s, 'T', u128::from(u32::MAX), "")
}

/// `--epoch` (a `u64`).
pub fn parse_epoch(s: &str) -> Result<u64, String> {
    number(s, 'E', u128::from(u64::MAX), "")
}

/// `--slot` (a `usize`).
pub fn parse_slot(s: &str) -> Result<usize, String> {
    number(s, 'S', usize::MAX as u128, "")
}

/// An address index (`--index`): an unhardened BIP 32 index, 0 …
/// 2,147,483,647 (journeys r7 R7-22: a hardened one passed the parser and
/// failed in rust-miniscript's rendering; re-check r1 M-4: a value past a
/// `u32` says this range too, not the `u32`'s).
pub fn parse_index(s: &str) -> Result<u32, String> {
    number(
        s,
        'I',
        0x7fff_ffff,
        " (an address index is an unhardened BIP 32 index)",
    )
    .and_then(|n: u32| {
        if n > 0x7fff_ffff {
            Err(
                "not in 0 … 2,147,483,647 (an address index is an unhardened BIP 32 index)"
                    .to_owned(),
            )
        } else {
            Ok(n)
        }
    })
}

/// A value of a flag that takes free text (`--funded-address`,
/// `--witness-descriptor`), refused when it is the placeholder `mr` prints
/// for it (re-check r1 M-3), `what` saying what goes there.
pub fn text_not_placeholder(s: &str, what: &str) -> Result<String, String> {
    if mr_codec::guard::printed_placeholder(s) {
        return Err(mr_codec::guard::placeholder_text(s, what));
    }
    Ok(s.to_owned())
}

/// `--funded-address`.
pub fn parse_funded_address(s: &str) -> Result<String, String> {
    text_not_placeholder(s, "the funded address, in quotes")
}

/// `--witness-descriptor`.
pub fn parse_witness_descriptor(s: &str) -> Result<String, String> {
    text_not_placeholder(s, "the wallet's descriptor, in quotes")
}

/// The positions of the `--seat-check` values on `args`, the original
/// command line: the token after `--seat-check`, or `--seat-check=VALUE`
/// itself.
pub fn seat_check_positions(args: &[String]) -> Vec<usize> {
    let mut v = Vec::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--" {
            break;
        }
        if args[i] == "--seat-check" {
            v.push(i + 1);
            i += 2;
            continue;
        }
        if args[i].starts_with("--seat-check=") {
            v.push(i);
        }
        i += 1;
    }
    v
}

/// `Report::write`, which prints through `out.rs` and so stays in `mr`.
pub trait ReportWrite {
    /// Prints the report: every line of `Report::printed`, in its order. A
    /// closed pipe is not an error: printing to it stops, with no panic
    /// (n-5); any other stdout write error fails the run
    /// ([`crate::out::WRITE_ERROR`]; E45). The seed prints go to the
    /// seed-print channel, and the report stops at the first one that
    /// stderr does not take (a write error, errata E112); every other line is the verb's own text, printed
    /// as it is (`crate::out`; review M13a r5).
    fn write(&self);
}

impl ReportWrite for Report {
    fn write(&self) {
        let mut e = Sink::stderr();
        let mut o = Sink::stdout();
        for p in self.printed() {
            match p.stream {
                Stream::Stderr if p.seed_print => {
                    if !e.secret_line(&p.text) {
                        // The words were not delivered: nothing more of the report.
                        return;
                    }
                }
                Stream::Stderr => e.line(format_args!("{}", p.text)),
                Stream::Stdout => o.line(format_args!("{}", p.text)),
            }
        }
    }
}

/// The parser of a card argument (review M11 I-3, r2 N-I-1). A value that
/// does not start `mr1` is **never echoed**: one that looks like seed
/// material ([`seed_like`]) is refused naming only what it looks like; with
/// `mr1_only` (the hand-out verbs, spec §7 `member`: "Named flags, not
/// positional integers") every other value is refused too, echoed only
/// when it is a bare integer (the named-flags hint). Without `mr1_only`
/// (`verify`, `decode`, `repair`, `units`) an mk1 or md1 string is refused
/// unechoed as well, and anything else goes on (a `units` template).
#[derive(Clone, Copy)]
pub struct CardString {
    /// Refuse a value that does not start `mr1`.
    pub mr1_only: bool,
    /// Take an md1 string too (`units`: errata E51 "fix-list Minors and
    /// Nits", journey J5 F11).
    pub md1: bool,
}

/// `repair`'s strings: a [`CardString`] that, for an mk1, ms1 or md1 string,
/// names the sibling tool that corrects it (errata E53 nit, journey J7 N-4).
#[derive(Clone, Copy)]
pub struct RepairString;

impl clap::builder::TypedValueParser for RepairString {
    type Value = String;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<String, clap::Error> {
        if let Some(s) = value.to_str() {
            let t = s.trim_start();
            for (hrp, tool) in [
                ("mk1", "`mk repair`"),
                (
                    "ms1",
                    "`ms repair --ms1 -` (after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)",
                ),
                ("md1", "`md repair`"),
            ] {
                if starts(t, hrp) {
                    return Err(clap::Error::raw(
                        clap::error::ErrorKind::ValueValidation,
                        format!(
                            "a card argument is an {hrp} string (not echoed), not an mr1 string; `mr repair` corrects mr1 strings only: to correct it use {tool}\n"
                        ),
                    )
                    .with_cmd(cmd));
                }
            }
        }
        CardString {
            mr1_only: false,
            md1: false,
        }
        .parse_ref(cmd, arg, value)
    }
}

impl clap::builder::TypedValueParser for CardString {
    type Value = String;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        _arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<String, clap::Error> {
        use clap::error::ErrorKind;
        let raw =
            |kind: ErrorKind, m: String| clap::Error::raw(kind, format!("{m}\n")).with_cmd(cmd);
        let Some(s) = value.to_str() else {
            return Err(raw(
                ErrorKind::InvalidUtf8,
                "a card argument is not UTF-8".into(),
            ));
        };
        if starts(s, "mr1") || (self.md1 && starts(s.trim_start(), "md1")) {
            return Ok(s.to_owned());
        }
        // A `--seat-check` value left over after a flag that takes one: the
        // kit notes print three for a co-signer (journeys r8 R8-18). Seat
        // checks are public, so a value may be named, never echoed.
        if mr_codec::seatcheck::parse(s.trim()).is_ok() {
            return Err(raw(
                ErrorKind::ValueValidation,
                "a card argument is a `--seat-check` value, not a card string: `--seat-check` takes one value; write the flag before each (`--seat-check VALUE_1 --seat-check VALUE_2`)".into(),
            ));
        }
        if let Some(what) = seed_like(s) {
            crate::SECRET_ON_ARGV.store(true, std::sync::atomic::Ordering::SeqCst);
            return Err(raw(
                ErrorKind::ValueValidation,
                format!(
                    "a card argument looks like {what}: seeds go in --seeds, and a card is its mr1 strings"
                ),
            ));
        }
        let other = if starts(s, "mk1") {
            Some("an mk1 string")
        } else if starts(s, "md1") {
            Some("an md1 string")
        } else if self.mr1_only {
            None
        } else {
            return Ok(s.to_owned());
        };
        let text = match other {
            Some(what) => format!(
                "a card argument is {what} (not echoed), not an mr1 string{} a card is its mr1 strings",
                if what.starts_with("an mk1") {
                    ": keys go in --keys;"
                } else {
                    ";"
                }
            ),
            // A number is quoted only within an epoch's width (64 bits, at
            // most 20 digits); a longer run is named by its count of
            // digits (errata E47, review M13a r6).
            None if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
                let what = if s.len() <= 20 && s.parse::<u64>().is_ok() {
                    format!("`{s}`")
                } else {
                    format!("a number of {} digits", s.len())
                };
                format!(
                    "{what} is not an mr1 string; epoch and slot are named flags (--epoch E --slot S)"
                )
            }
            // A short run of the mr1 alphabet: perhaps a group of an mr1
            // string the shell split at its spaces (errata E51 "fix-list
            // Minors and Nits", journey J7 F15).
            None if !s.is_empty()
                && s.len() <= mr_codec::chunked::GROUP_MAX
                && s.chars().all(|c| {
                    "qpzry9x8gf2tvdw0s3jn54khce6mua7l".contains(c.to_ascii_lowercase())
                }) =>
            {
                "a card argument is not an mr1 string (not echoed); a card is its mr1 strings: if it is a group of an mr1 string that the shell split at its spaces, quote the whole string ('mr1… … …') or give it without spaces; epoch and slot are named flags (--epoch E --slot S)".to_owned()
            }
            None => "a card argument is not an mr1 string (not echoed); a card is its mr1 strings, and epoch and slot are named flags (--epoch E --slot S)".to_owned(),
        };
        Err(raw(ErrorKind::ValueValidation, text))
    }
}

/// `create`'s `--sibling` and `--bundle-card` values (an `mr1` or md1
/// card): seed material is refused unechoed, as by [`CardString`], and any
/// other value that is neither card is refused unechoed.
#[derive(Clone, Copy)]
pub struct SiblingCard;

impl clap::builder::TypedValueParser for SiblingCard {
    type Value = String;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        _arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<String, clap::Error> {
        use clap::error::ErrorKind;
        let raw =
            |kind: ErrorKind, m: String| clap::Error::raw(kind, format!("{m}\n")).with_cmd(cmd);
        let Some(s) = value.to_str() else {
            return Err(raw(
                ErrorKind::InvalidUtf8,
                "a card argument is not UTF-8".into(),
            ));
        };
        let t = s.trim_start();
        if starts(t, "mr1") || starts(t, "md1") {
            return Ok(s.to_owned());
        }
        if seed_like(s).is_some() {
            crate::SECRET_ON_ARGV.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let text = match seed_like(s) {
            Some(what) => format!(
                "a card argument looks like {what}: seeds go in --seeds, and a card is its mr1 or md1 strings"
            ),
            None => "a `--sibling` or `--bundle-card` value is not an mr1 or md1 card (not echoed); a card is its strings, separated by spaces".to_owned(),
        };
        Err(raw(ErrorKind::ValueValidation, text))
    }
}

/// `upgrade`'s md1 card and `--witness-md1` values: an md1 string (or a
/// chunk set's strings in one value, separated by spaces). Seed material
/// is refused unechoed, as by [`CardString`], and so is any other value.
#[derive(Clone, Copy)]
pub struct Md1String;

impl clap::builder::TypedValueParser for Md1String {
    type Value = String;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        _arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<String, clap::Error> {
        use clap::error::ErrorKind;
        let raw =
            |kind: ErrorKind, m: String| clap::Error::raw(kind, format!("{m}\n")).with_cmd(cmd);
        let Some(s) = value.to_str() else {
            return Err(raw(
                ErrorKind::InvalidUtf8,
                "an md1 card argument is not UTF-8".into(),
            ));
        };
        if starts(s.trim_start(), "md1") {
            return Ok(s.to_owned());
        }
        if seed_like(s).is_some() {
            crate::SECRET_ON_ARGV.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let text = match seed_like(s) {
            Some(what) => format!(
                "an md1 card argument looks like {what}: seeds go in --seeds, and an md1 card is its md1 strings"
            ),
            None if starts(s.trim_start(), "mr1") => {
                "an md1 card argument is an mr1 string (not echoed): `upgrade` takes the md1 card it extends; if it is a string of a card given to `--sibling`, give every string of that card in one quoted value, after the flag".to_owned()
            }
            None => "an md1 card argument is not an md1 string (not echoed); an md1 card is its md1 strings".to_owned(),
        };
        Err(raw(ErrorKind::ValueValidation, text))
    }
}

/// The 1-based position on the command line (`args[0]` is the program) of
/// `value`, as typed or after a flag's `=`; with `flag`, the one after it
/// is preferred.
fn arg_position(args: &[String], value: &str, flag: Option<&str>) -> Option<usize> {
    let is = |a: &str| {
        a == value
            || a.split_once('=')
                .is_some_and(|(f, v)| f.starts_with('-') && v == value)
    };
    let long = flag.and_then(|f| f.split_whitespace().next());
    if let Some(f) = long {
        for i in 1..args.len() {
            let after_flag = args[i - 1] == f && args[i] == value;
            let joined = args[i] == format!("{f}={value}");
            if after_flag || joined {
                return Some(i);
            }
        }
    }
    (1..args.len()).find(|&i| is(&args[i]))
}

/// A value parser's reason, said without the value (review M13a r6
/// r6-n-1, r7 r7-n-1): clap's ranged integer parser says "`<value> is
/// not in <a>..=<b>`", with the value as it parsed (a leading `+` or
/// zeros dropped), which becomes "`not in <a> … <b>`" (with thousands
/// separators); `mr`'s own parsers quote no value.
fn value_reason(reason: &str) -> String {
    let range = reason.split_once(" is not in ").and_then(|(head, r)| {
        (!head.is_empty() && head.chars().all(|c| matches!(c, '-' | '+' | '0'..='9'))).then_some(r)
    });
    let Some(range) = range else {
        return reason.to_owned();
    };
    let (a, b, inclusive) = match (range.split_once("..="), range.split_once("..")) {
        (Some((a, b)), _) => (a, b, true),
        (None, Some((a, b))) => (a, b, false),
        (None, None) => return "not in the flag's range".to_owned(),
    };
    let num = |x: &str| x.parse::<i128>().ok();
    match (num(a), num(b)) {
        (Some(a), Some(b)) => {
            let b = if inclusive { b } else { b - 1 };
            format!(
                "not in {} … {}",
                mr_codec::tip::fmt_int(a),
                mr_codec::tip::fmt_int(b)
            )
        }
        (Some(a), None) if b.is_empty() => format!("below {}", mr_codec::tip::fmt_int(a)),
        _ => "not in the flag's range".to_owned(),
    }
}

/// The verb of a command line: its first word after the program that is
/// neither a flag nor the value of the global `--network`.
fn subcommand(args: &[String]) -> Option<&str> {
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        if a == "--network" {
            it.next();
        } else if !a.starts_with('-') {
            return Some(a.as_str());
        }
    }
    None
}

/// The flag that takes values ([`crate::VARIADIC`]) whose value on `args` is
/// a card string (starts `mr1` or `md1`, either case): the card typed as its
/// first value, in the space or the `=` spelling.
fn card_in_variadic_flag(args: &[String]) -> Option<&'static str> {
    let is_card = |v: &str| {
        let t = v.trim_start();
        ["mr1", "md1"]
            .iter()
            .any(|h| t.get(..3).is_some_and(|p| p.eq_ignore_ascii_case(h)))
    };
    let mut current: Option<&'static str> = None;
    for a in args.iter().skip(1) {
        if a.len() > 1 && a.starts_with('-') {
            // `--seeds=CARD` is the `=` spelling of the same case.
            let (name, value) = match a.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (a.as_str(), None),
            };
            current = crate::VARIADIC.iter().copied().find(|f| name == *f);
            if let (Some(f), Some(v)) = (current, value) {
                if is_card(v) {
                    return Some(f);
                }
            }
        } else if let Some(f) = current {
            if is_card(a) {
                return Some(f);
            }
        }
    }
    None
}

/// clap's usage error as `mr` prints it (the allowlist, errata E47; review
/// M13a r5 r5-i-1): built from the error's kind, the argument's name, the
/// grammar's possible values and suggestions, and clap's usage line;
/// never the value typed, which is named by its position on the command
/// line. A flag name of the grammar (`--epoch` given to a verb without
/// it) is public and quoted.
pub fn clap_message(
    e: &clap::Error,
    args: &[String],
    grammar: &std::collections::BTreeSet<String>,
) -> String {
    use clap::CommandFactory;
    clap_message_for(e, args, grammar, &crate::Cli::command())
}

/// [`clap_message`] for the program whose grammar is `cmd` (`mr-sitting`
/// passes its own): the usage line and the one-value-flag note read `cmd`,
/// never `mr`'s `Cli`.
pub fn clap_message_for(
    e: &clap::Error,
    args: &[String],
    grammar: &std::collections::BTreeSet<String>,
    cmd: &clap::Command,
) -> String {
    use clap::error::{ContextKind as K, ContextValue as V, ErrorKind};
    let s = |k: K| match e.get(k) {
        Some(V::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let list = |k: K| match e.get(k) {
        Some(V::Strings(v)) => v.clone(),
        Some(V::String(s)) => vec![s.clone()],
        _ => Vec::new(),
    };
    let num = |k: K| match e.get(k) {
        Some(V::Number(n)) => Some(*n),
        _ => None,
    };
    let arg = s(K::InvalidArg).unwrap_or("an argument");
    let position = |index: Option<usize>| -> String {
        match index {
            Some(n) => format!(" at position {n} (not echoed)"),
            None => " (not echoed)".to_owned(),
        }
    };
    let at = |value: Option<&str>, flag: Option<&str>| {
        position(value.and_then(|v| arg_position(args, v, flag)))
    };
    let plural = |n: isize| if n == 1 { "was" } else { "were" };
    let mut m = match e.kind() {
        ErrorKind::InvalidValue => {
            let v = s(K::InvalidValue).unwrap_or("");
            let mut m = if v.is_empty() {
                format!("a value is required for '{arg}' but none was supplied")
            } else {
                format!("invalid value for '{arg}'{}", at(Some(v), Some(arg)))
            };
            let pv = list(K::ValidValue);
            if !pv.is_empty() {
                m.push_str(&format!("\n  [possible values: {}]", pv.join(", ")));
            }
            m
        }
        ErrorKind::ValueValidation => {
            let v = s(K::InvalidValue);
            let mut m = format!("invalid value for '{arg}'{}", at(v, Some(arg)));
            if let Some(src) = std::error::Error::source(e) {
                m.push_str(&format!(": {}", value_reason(&src.to_string())));
            }
            m
        }
        ErrorKind::UnknownArgument => {
            if grammar.contains(arg) && arg.starts_with("--") {
                let mut m = format!("unexpected argument '{arg}' found");
                // `--passphrase` is `create`'s and `upgrade`'s, and `verify`'s
                // parentage form's for seed L (errata E53 nit, journey J4
                // N6; spec PR 51): `member`, `address` and `export` reach
                // this note; `verify` without `--hot-record` is clap's
                // missing-argument error.
                if arg == "--passphrase" {
                    m.push_str("\n\n  note: `member`, `address`, `export` and `verify` take a seed's passphrase with `--passphrase-stdin N` or `--passphrase-file N=PATH` (N the seed's position in `--seeds`, from 1, or its letter), never on the command line (`verify`'s parentage form takes seed L's only); `create` and `upgrade` take `--passphrase N=-`");
                }
                m
            } else {
                let index = s(K::InvalidArg).and_then(|v| unexpected_index(args, v, cmd));
                let mut m = format!("unexpected argument{}", position(index));
                // A repeatable flag that takes one value, given several: the
                // extra ones are positional (journeys r8 R8-18).
                if let Some(flag) = one_value_flag_before(args, index, cmd) {
                    m.push_str(&format!(
                        ": `{flag}` takes one value: repeat the flag for each (`{flag} VALUE_1 {flag} VALUE_2`)"
                    ));
                }
                m
            }
        }
        ErrorKind::InvalidSubcommand => {
            format!(
                "unrecognized subcommand{}",
                at(s(K::InvalidSubcommand), None)
            )
        }
        ErrorKind::TooManyValues => format!(
            "unexpected value for '{arg}'{}; no more were expected",
            at(s(K::InvalidValue), Some(arg))
        ),
        ErrorKind::ArgumentConflict => {
            let prior = list(K::PriorArg);
            if prior.len() == 1 && prior[0] == arg {
                format!("the argument '{arg}' cannot be used multiple times")
            } else if prior.is_empty() {
                format!(
                    "the argument '{arg}' cannot be used with one or more of the other specified arguments"
                )
            } else {
                let p: Vec<String> = prior.iter().map(|p| format!("'{p}'")).collect();
                format!("the argument '{arg}' cannot be used with {}", p.join(", "))
            }
        }
        ErrorKind::MissingRequiredArgument
            if list(K::InvalidArg)
                .iter()
                .any(|a| a.starts_with("<mr1>") || a.starts_with("<md1"))
                && card_in_variadic_flag(args).is_some() =>
        {
            // The card is the first value of a flag that takes values: it
            // stays in place as that flag's value (the flag's own refusal
            // names it when another card is given), so no card is left for
            // the verb (errata E54 "Minors review fold r1" M4; journey J7
            // M-3), `upgrade`'s `<md1 card>` included (spec PR 42 (1)).
            let flag = card_in_variadic_flag(args).unwrap_or("--seeds");
            format!(
                "no card was given: the value of `{flag}` is an mr1 or md1 card string (not echoed), and a card is the verb's own argument, not a value of a flag: give it before the flags, or after them with another value"
            )
        }
        ErrorKind::MissingRequiredArgument => {
            let mut v = list(K::InvalidArg);
            // `units` takes a template or card, or a preset (errata E53 nit,
            // journey J1 N15): name the flag beside the positional.
            for a in &mut v {
                if a.starts_with("<template|mr1>") {
                    a.push_str("  (or give --scheme NAME instead)");
                }
            }
            let mut m = format!(
                "the following required arguments were not provided:\n  {}",
                v.join("\n  ")
            );
            // `verify … --passphrase N=…`: the parentage form's flags are
            // required beside it; the card form takes no passphrase
            // (journeys r7 J7 N-1).
            let passphrase = args
                .iter()
                .any(|a| a == "--passphrase" || a.starts_with("--passphrase="));
            // `upgrade` requires `--hot-record` beside its hot flags too and
            // takes `--passphrase` (Nits re-check r1 M2): the note is
            // `verify`'s only.
            if passphrase
                && subcommand(args) == Some("verify")
                && v.iter().any(|a| a.starts_with("--hot-record"))
            {
                m.push_str("\n\n  note: `verify` takes a seed's passphrase with `--passphrase-stdin N` or `--passphrase-file N=PATH` (N the seed's position in `--seeds`, from 1, or its letter), never on the command line; its parentage form (`--hot-record`) takes seed L's only, and asks for it on stdin, twice, when `--hot-parent-passphrase yes` is given without either flag");
            }
            m
        }
        ErrorKind::MissingSubcommand => {
            let mut m = format!(
                "'{}' requires a subcommand but one was not provided",
                s(K::InvalidSubcommand).unwrap_or("mr")
            );
            let v = list(K::ValidSubcommand);
            if !v.is_empty() {
                m.push_str(&format!("\n  [subcommands: {}]", v.join(", ")));
            }
            m
        }
        ErrorKind::NoEquals => format!("equal sign is needed when assigning values to '{arg}'"),
        ErrorKind::TooFewValues => {
            let (a, n) = (
                num(K::ActualNumValues).unwrap_or(0),
                num(K::MinValues).unwrap_or(0),
            );
            format!(
                "{n} values required by '{arg}'; only {a} {} provided",
                plural(a)
            )
        }
        ErrorKind::WrongNumberOfValues => {
            let (a, n) = (
                num(K::ActualNumValues).unwrap_or(0),
                num(K::ExpectedNumValues).unwrap_or(0),
            );
            format!(
                "{n} values required for '{arg}' but {a} {} provided",
                plural(a)
            )
        }
        ErrorKind::InvalidUtf8 => "invalid UTF-8 was detected in one or more arguments".to_owned(),
        k => k
            .as_str()
            .unwrap_or("the command line is not valid")
            .to_owned(),
    };
    // A raw error of `mr`'s own parsers (a card argument): its text is
    // `mr`'s, which quotes no value.
    if e.get(K::InvalidArg).is_none() && e.get(K::InvalidSubcommand).is_none() {
        if let Some(src) = std::error::Error::source(e) {
            m = src.to_string();
        } else if matches!(e.kind(), ErrorKind::ValueValidation) {
            let r = e.render().to_string();
            let body = r.strip_prefix("error: ").unwrap_or(&r);
            m = body
                .split("\n\nUsage:")
                .next()
                .unwrap_or(body)
                .trim_end()
                .to_owned();
        }
    }
    for (k, what) in [
        (K::SuggestedSubcommand, "subcommand"),
        (K::SuggestedArg, "argument"),
        (K::SuggestedValue, "value"),
    ] {
        let mut v = list(k);
        // The hidden alias `--template-preset` is named in no printed text
        // (errata E108): a tip names `--scheme`, once.
        if k == K::SuggestedArg {
            let mut seen = std::collections::BTreeSet::new();
            v = v
                .into_iter()
                .map(|x| {
                    if x == "--template-preset" {
                        "--scheme".to_owned()
                    } else {
                        x
                    }
                })
                .filter(|x| seen.insert(x.clone()))
                .collect();
        }
        if !v.is_empty() {
            let q: Vec<String> = v.iter().map(|x| format!("'{x}'")).collect();
            let (a, b) = if v.len() == 1 {
                ("a similar", "exists")
            } else {
                ("some similar", "exist")
            };
            let s = if v.len() == 1 { "" } else { "s" };
            m.push_str(&format!("\n\n  tip: {a} {what}{s} {b}: {}", q.join(", ")));
        }
    }
    let mut out = format!("error: {m}\n");
    if let Some(V::StyledStr(u)) = e.get(K::Usage) {
        // clap's usage in a missing-argument error lists every flag given as
        // if it were required; the verb's own usage line is the grammar's
        // (errata E56 "Nits batch B"; the manual's usage-line item).
        let u = if e.kind() == ErrorKind::MissingRequiredArgument {
            verb_usage(args, cmd).unwrap_or_else(|| u.to_string())
        } else {
            u.to_string()
        };
        out.push_str(&format!("\n{u}\n"));
    } else {
        // A raw error carries its usage line in its text: the grammar's.
        let r = e.render().to_string();
        if let Some(u) = r.find("\nUsage:").map(|i| &r[i + 1..]) {
            let u = u.split("\n\nFor more information").next().unwrap_or(u);
            out.push_str(&format!("\n{}\n", u.trim_end()));
        }
    }
    out.push_str("\nFor more information, try '--help'.\n");
    out
}

/// The usage line of the verb on the command line, as `--help` prints it:
/// the flags that are required, `[OPTIONS]` for the rest. `None` when no
/// verb is found.
fn verb_usage(args: &[String], cmd: &clap::Command) -> Option<String> {
    let mut it = args.iter().skip(1);
    let verb = loop {
        let a = it.next()?;
        if a == "--network" {
            it.next();
        } else if !a.starts_with('-') {
            break a.as_str();
        }
    };
    let mut cmd = cmd.clone();
    cmd.build();
    let u = cmd.find_subcommand_mut(verb)?.render_usage().to_string();
    u.starts_with("Usage:").then_some(u)
}

/// For repeated words, find the first prefix that clap rejects as an extra argument.
/// Parsing a prefix never dispatches the command. Keep the common single match cheap.
fn unexpected_index(args: &[String], value: &str, cmd: &clap::Command) -> Option<usize> {
    let first = arg_position(args, value, None)?;
    if !args[first + 1..].iter().any(|word| word == value) {
        return Some(first);
    }
    let mut low = first;
    let mut high = args.len() - 1;
    while low < high {
        let mid = low + (high - low) / 2;
        if cmd
            .clone()
            .try_get_matches_from(&args[..=mid])
            .is_err_and(|error| error.kind() == clap::error::ErrorKind::UnknownArgument)
        {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    (args[low] == value).then_some(low)
}

/// The flag, among the repeatable flags that take one value (clap's append
/// action, one value per occurrence), that sits two places before the
/// argument `value` on the command line: `value` is then a second value
/// given to it (journeys r8 R8-18).
fn one_value_flag_before(
    args: &[String],
    index: Option<usize>,
    cmd: &clap::Command,
) -> Option<String> {
    let n = index?;
    let value = args.get(n)?;
    let flag = args.get(n.checked_sub(2)?)?;
    if !flag.starts_with("--") || args.get(n - 1)?.starts_with('-') || value.starts_with('-') {
        return None;
    }
    fn walk(c: &clap::Command, flag: &str) -> bool {
        c.get_arguments().any(|a| {
            a.get_long().is_some_and(|l| format!("--{l}") == flag)
                && matches!(a.get_action(), clap::ArgAction::Append)
                && a.get_num_args().is_none_or(|r| r.max_values() <= 1)
        }) || c.get_subcommands().any(|s| walk(s, flag))
    }
    walk(cmd, flag).then(|| flag.clone())
}

/// The names in `cmd`'s grammar (subcommands, their aliases, long flags and
/// possible values) and the flags the specification removed: public, so
/// clap's error may quote one ([`clap_message`]).
pub fn grammar_names(cmd: &clap::Command) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    fn walk(c: &clap::Command, names: &mut std::collections::BTreeSet<String>) {
        names.insert(c.get_name().to_owned());
        names.extend(c.get_all_aliases().map(str::to_owned));
        for a in c.get_arguments() {
            names.extend(a.get_long().map(|l| format!("--{l}")));
            names.extend(a.get_long().map(str::to_owned));
            for v in a.get_possible_values() {
                names.insert(v.get_name().to_owned());
            }
        }
        for s in c.get_subcommands() {
            walk(s, names);
        }
    }
    walk(cmd, &mut names);
    names.extend(REMOVED_FLAGS.iter().map(|f| (*f).to_owned()));
    names
}

/// The flags the specification names as removed (spec §7 `create`,
/// "Removed"): public names, so the parser's refusal of one may quote it.
const REMOVED_FLAGS: &[&str] = &[
    "--accept-stub",
    "--accept-stubs",
    "--fingerprints",
    "--hot-letter",
    "--hot-on-lower",
    "--hot-passphrase",
    "--hot-seed",
    "--no-mk1",
    "--no-retired-child",
    "--no-seat-map",
    "--range",
    "--seat-map-from-fingerprints",
    "--single-owner",
];

/// Asks one question on stderr and reads one answer line from stdin (spec
/// §5c: the own-card question and the hot device's name; a passphrase goes
/// through [`ask_secret`]). `None` at end of input. The answer is returned
/// zeroizing, and `mr` never prints it (a device's name is printed only
/// once [`label_secret`] passes it).
pub fn ask(question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
    after_whole_text()?;
    // The question's text is printed only when stdin is a terminal (§6j
    // J12, FIX stdio contract D1); a closed stderr loses only the question.
    if stdin_is_terminal() {
        crate::out::prompt(question);
    }
    let Some(line) = read_stdin_line()? else {
        return Ok(None);
    };
    Ok(Some(line))
}

/// Whether stdin (fd 0) is a terminal: the one gate of every question's text
/// (§6j J12; stdout's and stderr's state never matter).
fn stdin_is_terminal() -> bool {
    std::io::IsTerminal::is_terminal(&std::io::stdin())
}

/// The verb running, for [`after_whole_text`]'s text (FIX stdio contract D5);
/// set once by `run`, the first call wins.
static VERB: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Sets the verb [`ask`], [`ask_secret`] and [`ask_until_empty`] name when
/// they refuse a question that follows a whole-text stdin reader.
pub fn set_verb(verb: &'static str) {
    let _ = VERB.set(verb);
}

/// D5: a question after a whole-text stdin reader read stdin to its end
/// (`--shapes -`, `--slots -`, `--keys-file -`, `--root-record -`,
/// `--seat-lines -`, `--seeds-file -`; stdin not a terminal) is refused, exit
/// 64, before anything is printed or read.
fn after_whole_text() -> Result<(), Failure> {
    match stdin_whole_text() {
        Some(a) => Err(Failure::usage(format!(
            "{a} and `{}`'s questions both read stdin, and stdin can be read once. Give {a} a file.",
            VERB.get().copied().unwrap_or("mr")
        ))),
        None => Ok(()),
    }
}

/// The line reader a host program sets (mr-sitting `root`, `child`: a read
/// that a stop signal ends, E-SIT-70). `mr` sets none, so its reads stay
/// std's `read_line` and nothing in `mr` changes.
enum LineReader {
    Plain(fn() -> Option<Zeroizing<String>>),
    Checked(fn() -> std::io::Result<Option<Zeroizing<String>>>),
}
static LINE_READER: std::sync::OnceLock<LineReader> = std::sync::OnceLock::new();

/// Like set_line_reader, preserving input errors from the host.
pub fn set_checked_line_reader(reader: fn() -> std::io::Result<Option<Zeroizing<String>>>) {
    let _ = LINE_READER.set(LineReader::Checked(reader));
}

/// Sets the line reader of [`read_stdin_line`] (the first call wins). The
/// reader returns one line without its line end, `None` at end of input.
pub fn set_line_reader(reader: fn() -> Option<Zeroizing<String>>) {
    let _ = LINE_READER.set(LineReader::Plain(reader));
}

/// One line of stdin without its line end (`\n`, `\r\n`); `None` at end of
/// input. Through the host's reader when one is set, else [`read_wiped`].
pub fn read_stdin_line() -> Result<Option<Zeroizing<String>>, Failure> {
    if let Some(reader) = LINE_READER.get() {
        return match reader {
            LineReader::Plain(read) => Ok(read()),
            LineReader::Checked(read) => {
                read().map_err(|e| Failure::io(format!("reading stdin: {e}")))
            }
        };
    }
    let bytes = read_wiped(&mut std::io::stdin().lock(), Some(b'\n'))
        .map_err(|e| Failure::io(format!("reading stdin: {e}")))?;
    if bytes.is_empty() {
        return Ok(None);
    }
    // `read_line`'s own words for bytes that are no text.
    let line = std::str::from_utf8(&bytes)
        .map_err(|_| Failure::io("reading stdin: stream did not contain valid UTF-8".to_owned()))?;
    let t = line.trim_end_matches(['\n', '\r']).to_owned();
    Ok(Some(Zeroizing::new(t)))
}

/// Reads `r` to its end, or to the first `stop` byte and with it. A full buffer
/// is replaced by a larger one and wiped, so no part of a secret read here stays
/// in freed memory.
pub fn read_wiped(
    r: &mut dyn std::io::BufRead,
    stop: Option<u8>,
) -> std::io::Result<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::with_capacity(512));
    loop {
        let chunk = match r.fill_buf() {
            Ok(chunk) => chunk,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let end = stop.and_then(|s| chunk.iter().position(|&b| b == s));
        let n = end.map_or(chunk.len(), |at| at + 1);
        if out.capacity() - out.len() < n {
            let mut bigger = Zeroizing::new(Vec::with_capacity((out.len() + n) * 2));
            bigger.extend_from_slice(&out);
            out = bigger;
        }
        out.extend_from_slice(&chunk[..n]);
        r.consume(n);
        if n == 0 || end.is_some() {
            return Ok(out);
        }
    }
}

/// A reader over a file that wipes its own buffer when it is dropped.
pub struct WipedFile {
    file: std::fs::File,
    buf: Zeroizing<Vec<u8>>,
    at: usize,
    len: usize,
}

impl WipedFile {
    /// Opens `path`.
    pub fn open(path: &str) -> std::io::Result<WipedFile> {
        Ok(WipedFile {
            file: std::fs::File::open(path)?,
            buf: Zeroizing::new(vec![0; 4096]),
            at: 0,
            len: 0,
        })
    }
}

impl std::io::Read for WipedFile {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(out)
    }
}

impl std::io::BufRead for WipedFile {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.at == self.len {
            self.len = std::io::Read::read(&mut self.file, &mut self.buf)?;
            self.at = 0;
        }
        Ok(&self.buf[self.at..self.len])
    }
    fn consume(&mut self, n: usize) {
        self.at = (self.at + n).min(self.len);
    }
}

/// Adds `more` to `text`; a full buffer is replaced by a larger one and wiped.
pub fn push_wiped(text: &mut Zeroizing<String>, more: &str) {
    if text.capacity() - text.len() < more.len() {
        let mut bigger = Zeroizing::new(String::with_capacity((text.len() + more.len()) * 2));
        bigger.push_str(text);
        *text = bigger;
    }
    text.push_str(more);
}

/// The hook a host program sets to run first in every [`ask_until_empty`]
/// and [`ask_secret`], before the question is printed (mr-sitting `root` and
/// `child`: the memory valve's consent, ST-HARD-13; FOLLOWUPS
/// codex-mr-valve-root-child). An `Err` is returned by the ask, nothing
/// printed or read. `mr` sets none, so the default changes nothing.
static PRE_SECRET_READ: std::sync::OnceLock<fn() -> Result<(), Failure>> =
    std::sync::OnceLock::new();

/// Sets the pre-read hook of [`ask_until_empty`] and [`ask_secret`]; the
/// first call wins, a later one changes nothing.
pub fn set_pre_secret_read(hook: fn() -> Result<(), Failure>) {
    let _ = PRE_SECRET_READ.set(hook);
}

/// Runs the pre-read hook, if one is set.
fn pre_secret_read() -> Result<(), Failure> {
    PRE_SECRET_READ.get().map_or(Ok(()), |hook| hook())
}

/// Asks one question on stderr and reads stdin line by line up to the
/// first empty line or the end of input (spec §7 `mr root`, `mr child`:
/// the draws, or a root, "on as many lines as you like, then an empty line
/// to end"). `None` at end of input before any line. The lines read are
/// returned joined by line ends, zeroizing; `mr` never prints them.
pub fn ask_until_empty(question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
    read_until_empty(question, None)
}

/// [`ask_until_empty`] for a root (E-SIT-84): on a terminal the read also ends by itself when
/// the text read so far is a complete root (`complete` says so), so a keyboard-wedge scanner
/// reading a root's ms1 string needs no empty line; an ms1 string split over two lines is
/// complete only at its end. Off a terminal it is `ask_until_empty` exactly (`question` is
/// printed on a terminal only, as there).
pub fn ask_root_until_complete(
    question: &str,
    complete: &dyn Fn(&str) -> bool,
) -> Result<Option<Zeroizing<String>>, Failure> {
    read_until_empty(question, stdin_is_terminal().then_some(complete))
}

fn read_until_empty(
    question: &str,
    complete: Option<&dyn Fn(&str) -> bool>,
) -> Result<Option<Zeroizing<String>>, Failure> {
    after_whole_text()?;
    pre_secret_read()?;
    // The question's text is printed only when stdin is a terminal (§6j
    // J12, FIX stdio contract D1); a closed stderr loses only the question.
    if stdin_is_terminal() {
        crate::out::prompt(question);
    }
    let mut text = Zeroizing::new(String::new());
    let mut any = false;
    loop {
        let Some(line) = read_stdin_line()? else {
            break;
        };
        let first = !any;
        any = true;
        let mut t = line.as_str();
        if first {
            // One leading byte-order mark of the first line is skipped, in
            // place on the borrowed line (no second copy of a secret; FIX
            // stdio contract D6, §6j J4), before the empty-line test.
            t = t.strip_prefix('\u{feff}').unwrap_or(t);
        }
        if t.trim().is_empty() {
            break;
        }
        push_wiped(&mut text, t);
        push_wiped(&mut text, "\n");
        if complete.is_some_and(|c| c(&text)) {
            break;
        }
    }
    Ok(any.then_some(text))
}

/// [`ask`] for a passphrase (spec §5c: a no-seat parent's, typed a second
/// time): on a terminal stdin the echo is off while it is typed, and back
/// on however the read ends (review M13a I-4, [`crate::noecho`]); a
/// terminal whose echo cannot be turned off is warned about before the
/// question (r2 r2-m-4). A pipe or file is read as by [`ask`]. The answer
/// is never printed.
pub fn ask_secret(question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
    after_whole_text()?;
    pre_secret_read()?;
    let quiet = crate::noecho::Echo::stdin();
    if let crate::noecho::Echo::Held = quiet {
        return Err(Failure::with_code(
            crate::exit_codes::INTERNAL,
            "another prompt holds the terminal's echo: nothing was asked",
        ));
    }
    if let Some(w) = quiet.warning() {
        // A closed stderr loses only the warning.
        Sink::stderr().line(format_args!("{w}"));
    }
    let answer = ask(question);
    if let crate::noecho::Echo::Off(e) = quiet {
        drop(e);
        // The typed newline was not echoed: end the question's line.
        Sink::stderr().line(format_args!(""));
    }
    answer
}

/// The one-line refusal of a `--passphrase` value that is not `N=-` or
/// `L=-` (exit 8, errata E105); `k` is the value's place among the `--passphrase`
/// values, from 1. The value is never echoed.
pub fn passphrase_on_argv(k: usize) -> Failure {
    Failure::refused(format!(
        "`--passphrase` value {k}: type the passphrase at its prompt, never on the command line: give `--passphrase N=-` (N the seed's position in `--seeds`, from 1) or `--passphrase L=-` (L its letter)"
    ))
}

/// `create`'s and `upgrade`'s `--passphrase N=-` / `L=-`: every value is
/// checked first (a value other than `KEY=-` is refused, exit 8, before any
/// question); then, when `seeds_given` and no value was left to the run's
/// own refusals (`root…` in `create`, `root_left`), each seed's passphrase
/// is asked twice through [`ask_secret`], in flag order, and the value
/// becomes `KEY=<answer>` in memory only. Unless `exact`
/// (`--passphrase-exact`), a first answer that begins or ends with a space
/// is refused (exit 8); one outside a new card's limit is refused with or
/// without it. One with such a space that `--passphrase-exact` let through
/// draws its note after the second entry (errata E157).
pub fn ask_passphrases(
    values: &mut [String],
    seeds_given: bool,
    root_left: bool,
    exact: bool,
) -> Result<(), Failure> {
    let keys = passphrase_keys(values, root_left)?;
    if !seeds_given || keys.iter().any(Option::is_none) {
        return Ok(());
    }
    ask_passphrase_values(values, keys, exact)
}

/// The argv check of [`ask_passphrases`] alone: each value's key, `None`
/// for a `root…` value left to the run; a value other than `KEY=-` refused.
pub fn passphrase_keys(values: &[String], root_left: bool) -> Result<Vec<Option<String>>, Failure> {
    let mut keys: Vec<Option<String>> = Vec::with_capacity(values.len());
    for (k, v) in values.iter().enumerate() {
        if root_left
            && v.trim_start()
                .get(..4)
                .is_some_and(|h| h.eq_ignore_ascii_case("root"))
        {
            keys.push(None);
            continue;
        }
        let key = v
            .split_once('=')
            .filter(|(_, rest)| *rest == "-")
            .and_then(|(key, _)| {
                let key = key.trim();
                if let Ok(n) = key.parse::<usize>() {
                    return Some(n.to_string());
                }
                let mut cs = key.chars();
                match (cs.next(), cs.next()) {
                    (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {
                        Some(c.to_ascii_uppercase().to_string())
                    }
                    _ => None,
                }
            });
        match key {
            Some(s) => keys.push(Some(s)),
            None => return Err(passphrase_on_argv(k + 1)),
        }
    }
    Ok(keys)
}

fn ask_passphrase_values(
    values: &mut [String],
    keys: Vec<Option<String>>,
    exact: bool,
) -> Result<(), Failure> {
    use zeroize::Zeroize;
    for (v, key) in values.iter_mut().zip(keys) {
        let key = key.expect("checked above");
        let none = || {
            Failure::invalid(format!(
                "seed {key}'s passphrase was asked for on stdin, and none was given"
            ))
        };
        let first =
            ask_secret(&format!("seed {key}'s passphrase (not shown):"))?.ok_or_else(none)?;
        // First, since `--passphrase-exact` does not lift it.
        if let Some(refusal) = mr_codec::app::root::seed_passphrase_refusal(&key, &first) {
            return Err(refusal);
        }
        if !exact {
            let left_out = format!("leave out --passphrase {}", v.as_str());
            if let Some(line) = mr_codec::app::root::passphrase_edge_line(&first, Some(&left_out)) {
                return Err(Failure::refused(line));
            }
        }
        let again = ask_secret(&format!("seed {key}'s passphrase, typed a second time:"))?
            .ok_or_else(none)?;
        if *first != *again {
            return Err(Failure::no(format!(
                "seed {key}'s passphrase, typed a second time, differs from the first: give it again"
            )));
        }
        // Errata E157: taken with `--passphrase-exact`, so every verb that
        // reads it needs the flag too.
        if let Some(note) =
            mr_codec::app::root::passphrase_edge_note(&format!("seed {key}'s"), &first)
        {
            Sink::stderr().line(format_args!("{note}"));
        }
        let mut new = String::with_capacity(key.len() + 1 + first.len());
        new.push_str(&key);
        new.push('=');
        new.push_str(&first);
        v.zeroize();
        *v = new;
    }
    Ok(())
}

/// The prompt of `--seeds -` (errata E92).
pub const SEEDS_PROMPT: &str = "seeds: type each seed's words or its ms1 plate, one seed per line, seed 1 first, then an empty line to end:";

/// The one-line refusal of a `--seeds` value other than one `-` (exit 8, errata E105);
/// `k` is the value's place among the `--seeds` values, from 1. The value
/// is never echoed.
pub fn seeds_on_argv(k: usize) -> Failure {
    Failure::refused(format!(
        "`--seeds` value {k}: type the seeds at their prompt, never on the command line: give `--seeds -`"
    ))
}

/// `--seeds` takes no value but one `-` (errata E92).
pub fn seeds_check(values: &[String]) -> Result<(), Failure> {
    for (k, v) in values.iter().enumerate() {
        if k > 0 || v != "-" {
            return Err(seeds_on_argv(k + 1));
        }
    }
    Ok(())
}

/// `--seeds -`: the seeds on stdin, one per line up to an empty line,
/// joined by commas into the one value the library reads.
pub fn ask_seeds(values: &mut Vec<String>) -> Result<(), Failure> {
    use zeroize::Zeroize;
    if values.is_empty() {
        return Ok(());
    }
    let none = || Failure::invalid("the seeds were asked for on stdin, and none were given");
    let text = ask_until_empty(SEEDS_PROMPT)?.ok_or_else(none)?;
    let mut joined = Zeroizing::new(String::with_capacity(text.len()));
    join_seed_lines(&text, &mut joined);
    drop(text);
    if joined.is_empty() {
        return Err(none());
    }
    values.zeroize();
    values.push(std::mem::take(&mut *joined));
    Ok(())
}

/// Appends each non-blank line of `text` to `joined`, commas between: the
/// one `--seeds` value the library reads (a line's own commas stay).
fn join_seed_lines(text: &str, joined: &mut String) {
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if !joined.is_empty() {
            joined.push(',');
        }
        joined.push_str(line);
    }
}

/// The most `--seeds-file` files one run reads (errata E106; a card has
/// at most 16 seats).
pub const SEEDS_FILE_COUNT_MAX: usize = 16;

/// The largest `--seeds-file` file read (errata E106).
pub const SEEDS_FILE_MAX: usize = 65_536;

/// The stderr note after the `--seeds-file` files are read (errata E106).
pub const SEEDS_FILE_NOTE: &str = "note: the seeds were read from `--seeds-file`; a seeds file is a plaintext copy of each seed in it: keep it on this offline computer, and delete it when it is no longer needed";

/// The stderr note, first, where `mr` cannot read file modes (errata E106).
pub const SEEDS_FILE_NO_MODES: &str = "note: `mr` cannot check who can read a file on this system: make sure only you can read the `--seeds-file` file";

const SEEDS_FILE_ADVICE: &str = "a seeds file holds seed words or ms1 plates, one seed per line";

fn seeds_file_unreadable(k: usize, e: &std::io::Error) -> Failure {
    // The error's kind only: its text may carry the path (errata E47).
    Failure::io(format!(
        "`--seeds-file` {k}: cannot read the file: {}",
        e.kind()
    ))
}

/// Opens a `--seeds-file` path: every check runs on the path first, so a
/// device is never opened (an open can act on one) and a FIFO others can
/// reach is refused before its open waits for a writer; the descriptor is
/// checked again after (a path swapped between the two is refused then).
fn seeds_file_open(k: usize, path: &std::path::Path) -> Result<std::fs::File, Failure> {
    let meta = std::fs::metadata(path).map_err(|e| seeds_file_unreadable(k, &e))?;
    seeds_file_check(k, &meta)?;
    let file = std::fs::File::open(path);
    file.map_err(|e| seeds_file_unreadable(k, &e))
}

/// fd 0's metadata, through a duplicate used for `metadata()` only, then
/// dropped (never a `File` that owns fd 0).
fn stdin_metadata() -> std::io::Result<std::fs::Metadata> {
    #[cfg(unix)]
    {
        use std::os::fd::AsFd;
        let fd = std::io::stdin().as_fd().try_clone_to_owned()?;
        std::fs::File::from(fd).metadata()
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsHandle;
        let h = std::io::stdin().as_handle().try_clone_to_owned()?;
        std::fs::File::from(h).metadata()
    }
}

/// `--seeds-file <file> …` (errata E106): each file, in order, checked on
/// its open descriptor and read in the `--seeds -` prompt's grammar (one
/// seed per line, a line's commas also separating seeds, an empty line
/// ending the seeds); the lines of every file become the one `--seeds`
/// value. A refusal names a file by its place `k` (from 1), never by its
/// path or content. Every buffer that holds a seed is sized once, so no
/// reallocation leaves an unscrubbed copy.
pub fn read_seeds_files(
    files: &[std::path::PathBuf],
    values: &mut Vec<String>,
) -> Result<(), Failure> {
    use std::io::Read;
    use zeroize::Zeroize;
    if files.len() > SEEDS_FILE_COUNT_MAX {
        return Err(Failure::usage(format!(
            "`--seeds-file` is given {} times, more than {SEEDS_FILE_COUNT_MAX}: put several seeds in one file, one per line",
            files.len()
        )));
    }
    let mut joined = Zeroizing::new(String::with_capacity(
        files.len().saturating_mul(SEEDS_FILE_MAX + 1),
    ));
    for (i, path) in files.iter().enumerate() {
        let k = i + 1;
        // Capacity above the `take` limit: `read_to_end` never grows it.
        let mut bytes = Zeroizing::new(Vec::with_capacity(SEEDS_FILE_MAX + 64));
        if path.as_os_str() == "-" {
            // `-` is stdin (FIX in-dash-stdin D3): fd 0's metadata stands in
            // for the path's; owner and mode are checked only when fd 0 is a
            // regular file (a pipe has no mode), and a terminal is refused.
            let meta = stdin_metadata().map_err(|e| seeds_file_unreadable(k, &e))?;
            seeds_file_kind(k, &meta)?;
            if meta.file_type().is_file() {
                seeds_file_check(k, &meta)?;
            }
            std::io::stdin()
                .lock()
                .take(SEEDS_FILE_MAX as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| seeds_file_unreadable(k, &e))?;
            // Stdin is read to its end (FIX stdio contract D5).
            note_stdin_whole_text(&format!("`--seeds-file` {k}"));
        } else {
            let file = seeds_file_open(k, path)?;
            let meta = file.metadata().map_err(|e| seeds_file_unreadable(k, &e))?;
            seeds_file_check(k, &meta)?;
            file.take(SEEDS_FILE_MAX as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| seeds_file_unreadable(k, &e))?;
        }
        if bytes.len() > SEEDS_FILE_MAX {
            return Err(Failure::invalid(format!(
                "`--seeds-file` {k} is larger than 64 KiB: {SEEDS_FILE_ADVICE}"
            )));
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| {
            Failure::invalid(format!(
                "`--seeds-file` {k} is not UTF-8 text: {SEEDS_FILE_ADVICE}"
            ))
        })?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        // The seeds end at the first empty line, as at the prompt; only
        // empty lines may follow (a stdin file's passphrase lines are no
        // seeds).
        let (seeds, rest) = split_at_empty_line(text);
        if rest.lines().any(|l| !l.trim().is_empty()) {
            return Err(Failure::invalid(format!(
                "`--seeds-file` {k} has text after an empty line: a seeds file holds the seeds only, one per line, with no empty line between them"
            )));
        }
        let before = joined.len();
        join_seed_lines(seeds, &mut joined);
        if joined.len() == before {
            return Err(Failure::invalid(format!(
                "`--seeds-file` {k} holds no seed"
            )));
        }
    }
    if !cfg!(unix) {
        Sink::stderr().line(format_args!("{SEEDS_FILE_NO_MODES}"));
    }
    Sink::stderr().line(format_args!("{SEEDS_FILE_NOTE}"));
    values.zeroize();
    values.clear();
    values.push(std::mem::take(&mut *joined));
    Ok(())
}

/// `text` up to its first empty (or blank) line after a seed line, and
/// the rest; leading blank lines are skipped, not an end.
fn split_at_empty_line(text: &str) -> (&str, &str) {
    let mut seen = false;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let blank = line.trim().is_empty();
        if blank && seen {
            return (&text[..at], &text[at..]);
        }
        seen |= !blank;
        at += line.len();
    }
    (text, "")
}

/// A `--seeds-file` is a regular file or a FIFO.
fn seeds_file_kind(k: usize, meta: &std::fs::Metadata) -> Result<(), Failure> {
    let ft = meta.file_type();
    #[cfg(unix)]
    let fifo = {
        use std::os::unix as posix;
        posix::fs::FileTypeExt::is_fifo(&ft)
    };
    #[cfg(not(unix))]
    let fifo = false;
    if !ft.is_file() && !fifo {
        return Err(Failure::io(format!(
            "`--seeds-file` {k} is not a file: give the path of a file holding the seeds"
        )));
    }
    Ok(())
}

/// The checks on an opened `--seeds-file` file: a regular file or a FIFO;
/// on unix the user's own, with no group or other permission (an
/// anonymous pipe, as `<(…)` gives, reads 0600 on Linux).
fn seeds_file_check(k: usize, meta: &std::fs::Metadata) -> Result<(), Failure> {
    seeds_file_kind(k, meta)?;
    #[cfg(unix)]
    check_seed_permissions(k, meta, crate::export::effective_user())?;
    Ok(())
}

#[cfg(unix)]
fn check_seed_permissions(k: usize, meta: &std::fs::Metadata, euid: u32) -> Result<(), Failure> {
    use posix::fs::MetadataExt;
    use std::os::unix as posix;
    {
        if meta.uid() != euid {
            return Err(Failure::refused(format!(
                "`--seeds-file` {k} is a file of another user: a seeds file is private to whoever runs `mr`: give a file of your own"
            )));
        }
        let mode = meta.mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(Failure::refused(format!(
                "`--seeds-file` {k} can be read or written by other users (mode {mode:03o}): a seeds file is private: run `chmod 600` on it (on a drive without file modes, copy it to a private file on this computer's own disk first), or type the seeds at the prompt with `--seeds -`"
            )));
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn foreign_seed_file_refused_before_mode_check() {
    use posix::fs::MetadataExt;
    use std::os::unix as posix;
    let meta = std::fs::metadata(std::env::current_exe().unwrap()).unwrap();
    let refusal = check_seed_permissions(1, &meta, meta.uid() ^ 1).unwrap_err();
    assert_eq!(refusal.code, 8);
    assert!(refusal.message.contains("file of another user"));
}
