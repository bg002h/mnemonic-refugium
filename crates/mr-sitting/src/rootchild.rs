//! `mr-sitting root` and `child` (spec §13): `mr`'s own bodies, plus
//! `root --from dice-hand`.

use mr_cli::common::{Failure, Report, ask_until_empty};
use mr_cli::root::{From as RootFrom, RootArgs};
use mr_codec::Network;
use mr_codec::app::root::{OutsideLimit, PASSPHRASE_LIMIT};
use mr_codec::root::Source;
use zeroize::Zeroizing;

/// `mr-sitting root`'s `--from`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum From {
    /// 237 coin flips.
    Coins,
    /// Dice, hashed (at least 92 rolls).
    Dice,
    /// 22 Entropia pill draws.
    Pills,
    /// Dice, hand-checkable: 237 bits from the rolls, no hash.
    DiceHand,
}

/// ST-R-01.
pub const ST_R_01: &str = "type your dice rolls (1 to 6) as they land, on as many lines as you like, then an empty line to end: 1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1; 237 bits are needed, about 142 rolls";

/// The bits of a root's tail.
const N: usize = 237;

/// ST-HARD-13 before each secret read of `root` and `child` (§3.3 step 4;
/// FOLLOWUPS codex-mr-valve-root-child): `mr`'s ask helpers run it first.
/// A refusal is a typed stop (130), the end of input the stop's code (2),
/// as `Session::valve_gate`; either is ST-HARD-15, nothing read.
fn valve_read_gate() -> Result<(), Failure> {
    use crate::hardening::{Consent, ST_HARD_15, valve_gate};
    let code = match valve_gate(&mut StdinUi) {
        Consent::Given => return Ok(()),
        Consent::Refused => {
            let _ = crate::wipe::typed_stop::<()>();
            crate::wipe::stop_code()
        }
        Consent::EndOfInput => crate::wipe::stop_code(),
    };
    Err(Failure::with_code(code, ST_HARD_15))
}

/// The consent's `Ui`: says as line mode does, and reads its answer through
/// the same buffered stdin as `mr`'s ask helpers, so no line they buffered
/// is skipped.
struct StdinUi;

impl crate::net::Ui for StdinUi {
    fn say(&mut self, text: &str) {
        crate::net::Ui::say(&mut crate::net::LineUi, text);
    }
    fn ask(&mut self) -> Option<String> {
        // The same reader `mr`'s ask helpers use (E-SIT-70): a signal ends the read.
        mr_cli::common::read_stdin_line()
            .ok()
            .flatten()
            .map(|l| l.as_str().to_owned())
    }
}

/// Sets [`valve_read_gate`] as `mr`'s pre-read hook (once per process).
pub(crate) fn install_valve_gate() {
    mr_cli::common::set_pre_secret_read(valve_read_gate);
    // A stop signal ends a read (E-SIT-70): std's buffered read does not return on one.
    mr_cli::common::set_checked_line_reader(|| crate::net::checked_line(0));
}

/// Runs `mr-sitting child`: `mr child` behind the valve's consent.
pub fn child(
    a: &mr_cli::child::ChildArgs,
    network: Network,
    r: &mut Report,
) -> Result<u8, Failure> {
    install_valve_gate();
    let again = format!(
        "Type {PASSPHRASE_LIMIT}, or press Enter alone for none. If this root already has another passphrase, stop (Ctrl-C) and grow the seed with `mr child`."
    );
    let outside = OutsideLimit::AskAgain(&again);
    // E-SIT-85: on a terminal (stdin and stdout), a run with no card shows one load page per
    // letter instead of the words; piped, it prints today's lines.
    // SAFETY: isatty on fds 0 and 1.
    let terminal = unsafe { libc::isatty(0) == 1 && libc::isatty(1) == 1 };
    if terminal && a.card.is_empty() {
        let mut tui: Option<crate::tui::Tui> = None;
        let result = {
            let mut show = |letter: char, words: &str| -> Result<(), Failure> {
                use crate::page::Closed;
                let t = tui.get_or_insert_with(|| crate::tui::Tui::start(true));
                match t.load_page(letter, words) {
                    Closed::Enter => Ok(()),
                    Closed::Typed => {
                        let _ = crate::wipe::typed_stop::<()>();
                        Err(Failure::with_code(crate::wipe::stop_code(), LOAD_STOPPED))
                    }
                    Closed::End => Err(Failure::with_code(crate::wipe::stop_code(), LOAD_STOPPED)),
                }
            };
            mr_cli::child::run_with_pages(a, network, outside, r, Some(&mut show))
        };
        // The pages' screen is left (and wiped) before anything else is printed.
        drop(tui);
        return result;
    }
    mr_cli::child::run_with_pages(a, network, outside, r, None)
}

/// A load page was left before the last: the run stops (E-SIT-85).
const LOAD_STOPPED: &str = "stopped before the last seed's page was closed";

/// Runs `mr-sitting root`.
pub fn root(
    letters: &[String],
    from: From,
    network: Network,
    r: &mut Report,
) -> Result<u8, Failure> {
    install_valve_gate();
    let exact = crate::session::PASSPHRASE_EXACT.load(std::sync::atomic::Ordering::Relaxed);
    let args = |from| RootArgs {
        letters: letters.to_vec(),
        from,
        passphrase_exact: exact,
    };
    let again = format!("Type {PASSPHRASE_LIMIT}, or press Enter alone for none.");
    let outside = OutsideLimit::AskAgain(&again);
    let drawn =
        |from, r: &mut Report| mr_cli::root::run_with_limit(&args(from), network, outside, r);
    match from {
        From::Coins => drawn(RootFrom::Coins, r),
        From::Dice => drawn(RootFrom::Dice, r),
        From::Pills => drawn(RootFrom::Pills, r),
        From::DiceHand => {
            mr_cli::root::preamble(letters)?;
            eprintln!("{}", mr_codec::app::root::NEW_DRAWS);
            let rolls = ask_until_empty(ST_R_01)?.unwrap_or_else(|| Zeroizing::new(String::new()));
            let coins = dice_hand_coins(&rolls)?;
            mr_cli::root::run_with_input(letters, Source::Coins, coins, exact, outside, r)
        }
    }
}

/// §9.2 with N = 237: the rolls as a coins string (`1` -> `H`, `0` -> `T`).
/// Refusals (exit 2): ST-D-16 by position, ST-D-07, ST-D-08, and `mr
/// root`'s all-one-digit refusal.
pub(crate) fn dice_hand_coins(rolls: &str) -> Result<Zeroizing<String>, Failure> {
    let chars: Zeroizing<Vec<char>> =
        Zeroizing::new(rolls.chars().filter(|c| !c.is_whitespace()).collect());
    if let Some(i) = chars.iter().position(|c| !('1'..='6').contains(c)) {
        return Err(Failure::invalid(format!(
            "dice: character {} is not a digit 1 to 6: type them again",
            i + 1
        )));
    }
    let mut bits: Zeroizing<Vec<bool>> = Zeroizing::new(Vec::new());
    let mut reached = None;
    for (i, c) in chars.iter().enumerate() {
        match c {
            '1' => bits.extend([false, false]),
            '2' => bits.extend([false, true]),
            '3' => bits.extend([true, false]),
            '4' => bits.extend([true, true]),
            '5' => bits.push(false),
            _ => bits.push(true),
        }
        if bits.len() >= N {
            reached = Some(i + 1);
            break;
        }
    }
    let Some(k) = reached else {
        return Err(Failure::invalid(format!(
            "dice: {} rolls make {} of the {N} bits needed: type them again with more rolls",
            chars.len(),
            bits.len()
        )));
    };
    if chars.len() > k {
        return Err(Failure::invalid(format!(
            "dice: roll {k} reached the {N} bits needed, but {} rolls were given: rolls after roll {k} do not count; type them again",
            chars.len()
        )));
    }
    if chars.iter().all(|c| *c == chars[0]) {
        return Err(Failure::from(mr_codec::Error::RootDrawsNotMixed));
    }
    bits.truncate(N);
    Ok(Zeroizing::new(
        bits.iter().map(|b| if *b { 'H' } else { 'T' }).collect(),
    ))
}

/// codex-mr-valve-root-child: ST-HARD-13 before each secret read of
/// `root` and `child`. Each test is its own process under nextest, so
/// its fd 0, network note and valve are its own.
#[cfg(test)]
mod valve_gate_tests {
    use super::*;
    use crate::hardening::{PHRASE, ST_HARD_15};
    use std::io::Read;

    /// The §9.6 root-1 coins (tests/common `root_coins`).
    /// Split by `|` as tests/common `root_coins` is, so the letter-A root scan
    /// (mr-cli tests/fi2_scan.rs) does not see a whole phrase.
    const COINS_SPLIT: &str = "HTTHTHTTHHTHTTTHTTHTHTTTHHTHTTHHTTHTHHHHTTHTTTHHTT|HHHHTHTHTHTTHTHTTHTTTTHTTTHHHHTTHHTHHTTHTTTTHHTTTT|HTHTTHTTHHHHTHHHHHTTTTHTHTTTHHHHTHTTHTHHTTTHHTHHHT|TTTHTHHHTHHHTTTHTHTTHHHTTHHTHHTTHTTHTTHHTHTTHHHTHT|HTHTHTTHHTTHTHHTTHTHTHTHHTHTTHTTHHTHT";

    fn coins() -> String {
        COINS_SPLIT.replace('|', "")
    }

    /// fd 0 becomes a pipe that holds `input`, then its end.
    fn stdin_of(input: &str) {
        let mut fds = [0i32; 2];
        // SAFETY: a valid two-int out-buffer.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        // SAFETY: `input` is valid for its length; the pipe holds 64 KiB.
        let n = unsafe { libc::write(fds[1], input.as_ptr().cast(), input.len()) };
        assert_eq!(n, input.len() as isize);
        // SAFETY: our own fds; each test is its own process under nextest.
        unsafe {
            libc::close(fds[1]);
            assert!(libc::dup2(fds[0], 0) >= 0);
        }
    }

    /// What the run left unread on stdin.
    fn unread() -> String {
        let mut s = String::new();
        std::io::stdin()
            .lock()
            .read_to_string(&mut s)
            .expect("read the rest");
        s
    }

    fn main_fired() {
        crate::hardening::note_network("main");
        crate::valve::fire_for_test(12);
    }

    fn b() -> Vec<String> {
        vec!["B".to_owned()]
    }

    #[test]
    fn ms_hard_valve_gate_root_refused() {
        let coins = coins();
        main_fired();
        stdin_of(&format!("no\n{coins}\n\n\n\n"));
        let mut r = Report::default();
        let Err(f) = root(&b(), From::Coins, Network::Main, &mut r) else {
            panic!("a refusal stops root")
        };
        assert_eq!((f.code, f.message.as_str()), (130, ST_HARD_15));
        assert_eq!(unread(), format!("{coins}\n\n\n\n"), "no draw was read");
    }

    #[test]
    fn ms_hard_valve_gate_root_end_of_input() {
        main_fired();
        stdin_of("");
        let mut r = Report::default();
        let Err(f) = root(&b(), From::Coins, Network::Main, &mut r) else {
            panic!("the end of input stops root")
        };
        assert_eq!((f.code, f.message.as_str()), (2, ST_HARD_15));
    }

    /// With the phrase, root runs on; the phrase is asked once for the run
    /// (a second ask would take the passphrase's empty line: a refusal).
    #[test]
    fn ms_hard_valve_gate_root_given() {
        let coins = coins();
        main_fired();
        stdin_of(&format!("{PHRASE}\n{coins}\n\n\n\n"));
        let mut r = Report::default();
        let got = root(&b(), From::Coins, Network::Main, &mut r);
        assert_eq!(got.map_err(|f| f.message), Ok(0));
        assert_eq!(unread(), "");
    }

    /// The valve fires after the draws: the passphrase is not read.
    #[test]
    fn ms_hard_valve_gate_root_passphrase() {
        crate::hardening::note_network("main");
        install_valve_gate();
        crate::valve::fire_for_test(12);
        stdin_of("no\n\n\n");
        let mut r = Report::default();
        let Err(f) = mr_cli::root::run_with_input(
            &b(),
            Source::Coins,
            Zeroizing::new(coins()),
            false,
            OutsideLimit::Take,
            &mut r,
        ) else {
            panic!("a refusal stops root")
        };
        assert_eq!((f.code, f.message.as_str()), (130, ST_HARD_15));
        assert_eq!(unread(), "\n\n", "no passphrase was read");
    }

    /// `--from dice-hand`'s own read (ST-R-01) is gated too.
    #[test]
    fn ms_hard_valve_gate_root_dice_hand() {
        main_fired();
        stdin_of("no\n1234561234\n\n");
        let mut r = Report::default();
        let Err(f) = root(&b(), From::DiceHand, Network::Main, &mut r) else {
            panic!("a refusal stops root")
        };
        assert_eq!((f.code, f.message.as_str()), (130, ST_HARD_15));
        assert_eq!(unread(), "1234561234\n\n", "no roll was read");
    }

    /// `f`, and what it wrote to fd 2.
    fn with_stderr<T>(f: impl FnOnce() -> T) -> (T, String) {
        use std::os::fd::FromRawFd;
        let mut fds = [0i32; 2];
        // SAFETY: a valid two-int out-buffer.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        // SAFETY: our own fds; each test is its own process under nextest.
        let saved = unsafe { libc::dup(2) };
        assert!(unsafe { libc::dup2(fds[1], 2) } >= 0);
        let got = f();
        // SAFETY: as above; fd 2 is restored, so the pipe's write end closes.
        unsafe {
            libc::dup2(saved, 2);
            libc::close(fds[1]);
        }
        let mut err = String::new();
        // SAFETY: the pipe's read end, owned here alone.
        unsafe { std::fs::File::from_raw_fd(fds[0]) }
            .read_to_string(&mut err)
            .expect("stderr");
        (got, err)
    }

    /// `root` makes something new: a passphrase outside 1 to 100 printable
    /// ASCII characters is asked for again.
    #[test]
    fn ms_root_passphrase_limit_asks_again() {
        crate::hardening::note_network("signet");
        let long = "x".repeat(101);
        stdin_of(&format!("{}\n\ncaf\u{e9}\n{long}\nx\nx\n", coins()));
        let mut r = Report::default();
        let (got, err) =
            with_stderr(|| root(&b(), From::Coins, Network::Signet, &mut r).map_err(|f| f.message));
        assert_eq!(got, Ok(0), "{err}");
        assert_eq!(unread(), "", "both answers of the last question were read");
        for fault in [
            "holds a character at place 4 that is not printable ASCII",
            "is longer than 100 characters",
        ] {
            let line = format!(
                "the passphrase {fault}, so it was not used. Type a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces, or press Enter alone for none."
            );
            assert!(err.contains(&line), "{err}");
        }
    }

    /// The same in `child`; its line names the verb that takes an older
    /// root's passphrase.
    #[test]
    fn ms_child_passphrase_limit_asks_again() {
        use clap::Parser;
        crate::hardening::note_network("signet");
        let mask = mr_codec::app::root::mask_of_letters(&b());
        let e = mr_codec::root::root_from_draws(Source::Coins, &coins(), mask).expect("root");
        let words =
            mr_codec::seeds::Seed::from_entropy(mr_codec::seeds::SeedLanguage::English, &e[..], "")
                .expect("words")
                .words_text();
        stdin_of(&format!("{}\n\ncaf\u{e9}\nx\nx\n", words.as_str()));
        let cli = crate::cli::Cli::try_parse_from([
            "mr-sitting",
            "child",
            "--network",
            "signet",
            "--letters",
            "B",
        ])
        .expect("parse");
        let crate::cli::Command::Child(a) = cli.command else {
            panic!("child")
        };
        let mut r = Report::default();
        let (got, err) = with_stderr(|| child(&a.args, a.network, &mut r).map_err(|f| f.message));
        assert_eq!(got, Ok(0), "{err}");
        assert_eq!(unread(), "", "both answers of the last question were read");
        assert!(
            err.contains("the passphrase holds a character at place 4 that is not printable ASCII, so it was not used. Type a passphrase of 1 to 100 printable ASCII characters: letters, digits, punctuation and spaces, or press Enter alone for none. If this root already has another passphrase, stop (Ctrl-C) and grow the seed with `mr child`."),
            "{err}"
        );
        assert!(!err.contains("cannot go on a plate"), "{err}");
    }

    /// `child`: the stop is its `mr: ` trailer line and exit code.
    #[test]
    fn ms_hard_valve_gate_child_refused() {
        use clap::Parser;
        main_fired();
        let words = "abandon ".repeat(23) + "art";
        stdin_of(&format!("no\n{words}\n\n\n\n"));
        let cli = crate::cli::Cli::try_parse_from([
            "mr-sitting",
            "child",
            "--network",
            "main",
            "--letters",
            "B",
        ])
        .expect("parse");
        let crate::cli::Command::Child(a) = cli.command else {
            panic!("child")
        };
        let mut r = Report::default();
        let got = child(&a.args, a.network, &mut r);
        assert_eq!(got.map_err(|f| f.message), Ok(130));
        assert_eq!(
            r.trailer.first().map(String::as_str),
            Some(format!("mr: {ST_HARD_15}").as_str())
        );
        assert_eq!(unread(), format!("{words}\n\n\n\n"), "no root was read");
    }

    /// A test network is never asked, fired or not.
    #[test]
    fn ms_hard_valve_gate_root_test_network_silent() {
        let coins = coins();
        crate::hardening::note_network("signet");
        crate::valve::fire_for_test(12);
        stdin_of(&format!("{coins}\n\n\n\n"));
        let mut r = Report::default();
        let got = root(&b(), From::Coins, Network::Signet, &mut r);
        assert_eq!(got.map_err(|f| f.message), Ok(0));
    }

    /// The consent's answer comes from `mr`'s buffered stdin: the draws'
    /// read has already buffered the pipe's later lines, and the phrase
    /// among them is still read (a raw fd-0 read would see the end).
    #[test]
    fn ms_hard_valve_gate_root_buffered_answer() {
        crate::hardening::note_network("main");
        install_valve_gate();
        stdin_of(&format!("{}\n\n{PHRASE}\n\n\n", coins()));
        let draws = ask_until_empty("draws:").expect("read").expect("lines");
        crate::valve::fire_for_test(12);
        let mut r = Report::default();
        let got = mr_cli::root::run_with_input(
            &b(),
            Source::Coins,
            draws,
            false,
            OutsideLimit::Take,
            &mut r,
        );
        assert_eq!(got.map_err(|f| f.message), Ok(0));
        assert_eq!(unread(), "", "the phrase and both passphrases were read");
    }

    /// ST-HARD-13 comes before the draws' own prompt: a refusal leaves
    /// that prompt unprinted.
    #[test]
    fn ms_hard_valve_gate_root_consent_before_prompt() {
        use std::os::fd::FromRawFd;
        main_fired();
        stdin_of("no\n");
        let mut fds = [0i32; 2];
        // SAFETY: a valid two-int out-buffer.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        // SAFETY: our own fds; each test is its own process under nextest.
        let saved = unsafe { libc::dup(2) };
        assert!(unsafe { libc::dup2(fds[1], 2) } >= 0);
        let mut r = Report::default();
        let got = root(&b(), From::Coins, Network::Main, &mut r);
        // SAFETY: as above; fd 2 is restored, so the pipe's write end closes.
        unsafe {
            libc::dup2(saved, 2);
            libc::close(fds[1]);
        }
        let mut err = String::new();
        // SAFETY: the pipe's read end, owned here alone.
        unsafe { std::fs::File::from_raw_fd(fds[0]) }
            .read_to_string(&mut err)
            .expect("stderr");
        assert_eq!(got.map_err(|f| f.code), Err(130));
        assert!(err.contains(crate::hardening::ST_HARD_13), "{err}");
        assert!(!err.contains("type your 237 coin flips"), "{err}");
    }
}
