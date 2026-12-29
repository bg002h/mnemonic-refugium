//! `mr root` (spec §7 `mr root`; §5c *Root mode*): makes a root from the
//! owner's draws, on the offline computer. The draws are read from stdin
//! up to the first empty line, every check runs before the passphrase is
//! asked, and the root's words go to stderr's seed-print channel only.
//! `mr`'s part of this module; the rest is `mr_codec::app::root`.

#[allow(unused_imports)]
pub use mr_codec::app::root::*;

use clap::Args;
use clap::builder::TypedValueParser as _;
use mr_codec::Network;
use mr_codec::error::{HISTORY_OFF_LINE, destroy_line};
use mr_codec::root::{Source, root_from_draws};
use mr_codec::seeds::{Seed, SeedLanguage};
use zeroize::Zeroizing;

use crate::common::{Failure, Report, ask_until_empty, public_text};
use crate::exit_codes;
use crate::out::Sink;

/// A letter of a root's mask, B to P (the mask has no A).
const MASK_LETTERS: [&str; 16] = [
    "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "none",
];

/// Where a root's draws come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum From {
    /// 237 coin flips, H or T.
    Coins,
    /// At least 92 dice rolls, 1 to 6 (99 recommended).
    Dice,
    /// 22 Entropia pill draws, one pill tossed per draw.
    Pills,
}

/// `mr root`'s arguments.
#[derive(Args, Debug)]
pub struct RootArgs {
    /// The letters this root's plate names: the letters you plan to grow from it, B to P, comma-separated, or `none` for a plate that names no letter (its first card and kit notes list every letter it grows)
    #[arg(long, required = true, value_delimiter = ',', num_args = 1, value_name = "L,…",
          value_parser = clap::builder::PossibleValuesParser::new(MASK_LETTERS).map(|s| if s.eq_ignore_ascii_case("none") { "none".to_string() } else { s.to_ascii_uppercase() }),
          ignore_case = true)]
    pub letters: Vec<String>,
    /// Where the draws come from; they are read from stdin, never an
    /// argument.
    #[arg(long, required = true, value_enum)]
    pub from: From,
    /// Take the passphrase exactly as typed, a space at its start or end included (without this, such a passphrase is refused)
    #[arg(long)]
    pub passphrase_exact: bool,
}

/// The start of every root run, before its prompt: the `--letters none`
/// mixing refusal, the `none` warning, and [`HISTORY_OFF_LINE`], in that
/// order.
pub fn preamble(letters: &[String]) -> Result<(), Failure> {
    let none = letters.iter().any(|l| l == "none");
    if none && letters.iter().any(|l| l != "none") {
        return Err(Failure::usage(
            "`--letters none` names no letter: give it alone",
        ));
    }
    let mut e = Sink::stderr();
    if none {
        e.line(format_args!("{NONE_WARNING}"));
    }
    e.line(format_args!("{HISTORY_OFF_LINE}"));
    Ok(())
}

/// What a root passphrase outside a new card's limit meets in `mr root`.
pub fn refuse_outside_limit() -> String {
    format!(
        "A new root takes {PASSPHRASE_LIMIT}. Nothing was made: run the command again with the same draws and such a passphrase."
    )
}

/// Runs `mr root`.
pub fn run(a: &RootArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    run_with_limit(a, network, OutsideLimit::Refuse(&refuse_outside_limit()), r)
}

/// [`run`], `outside` saying what a passphrase outside a new card's limit
/// meets.
pub fn run_with_limit(
    a: &RootArgs,
    _network: Network,
    outside: OutsideLimit<'_>,
    r: &mut Report,
) -> Result<u8, Failure> {
    preamble(&a.letters)?;
    let mut e = Sink::stderr();
    let (source, prompt) = match a.from {
        From::Coins => (
            Source::Coins,
            "type your 237 coin flips (H or T), on as many lines as you like, then an empty line to end:",
        ),
        From::Dice => (
            Source::Dice,
            "type your dice rolls (1 to 6; at least 92, 99 recommended), on as many lines as you like, then an empty line to end:",
        ),
        From::Pills => (
            Source::Pills,
            "type the 22 words that landed face up, one draw at a time, on as many lines as you like, then an empty line to end:",
        ),
    };
    if a.from == From::Pills {
        e.line(format_args!("{TOSS_RULE}"));
    }
    e.line(format_args!("{NEW_DRAWS}"));
    let draws = ask_until_empty(prompt)?.unwrap_or_else(|| Zeroizing::new(String::new()));
    run_with_input(&a.letters, source, draws, a.passphrase_exact, outside, r)
}

/// Everything after the read: the root from `draws`, its passphrase, the
/// fingerprint line, the words and the plate lines. `exact` is
/// `--passphrase-exact`, `outside` as in [`run_with_limit`].
pub fn run_with_input(
    letters: &[String],
    source: Source,
    draws: Zeroizing<String>,
    exact: bool,
    outside: OutsideLimit<'_>,
    r: &mut Report,
) -> Result<u8, Failure> {
    let mut e = Sink::stderr();
    let mask = mask_of_letters(letters);
    let entropy = root_from_draws(source, &draws, mask).map_err(|err| match err {
        // Spec §7 `mr root`: a flip count is a usage refusal.
        mr_codec::Error::RootCoinsCount(_) => {
            let t = public_text(&err);
            Failure::invalid(format!(
                "coins: {}",
                t.strip_prefix("coins: ").unwrap_or(&t)
            ))
        }
        err => Failure::from(err),
    })?;
    drop(draws);
    let pass = ask_new_root_passphrase(
        &mut crate::terminal::TerminalIo::default(),
        1,
        "this root's passphrase (empty for none; not shown):",
        "this root's passphrase again:",
        exact,
        outside,
    )?;
    let fp_line = screen_fingerprint_line(&entropy, &pass)?;
    drop(pass);
    e.line(format_args!("{fp_line}"));
    let words = Seed::from_entropy(SeedLanguage::English, &entropy[..], "")?.words_text();
    r.secret_lines(Zeroizing::new(vec![words.to_string()]));
    r.line(plate_letters_line(mask));
    r.line(ENGRAVE);
    r.line(destroy_line());
    Ok(exit_codes::SUCCESS)
}
