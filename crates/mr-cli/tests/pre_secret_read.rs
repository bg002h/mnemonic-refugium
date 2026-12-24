//! `mr_cli::common::set_pre_secret_read` (FOLLOWUPS codex-mr-valve-root-child):
//! the hook runs first in every secret read of `root` and `child`. Its own
//! binary: the hook is process-wide (as fd 0 is, which each row replaces;
//! each row is its own process under nextest).
//!
//! These rows need a process each: nextest gives that; without it run one row
//! per process, `cargo test --locked -p mr-cli --test pre_secret_read -- --exact
//! <row>` (a whole-binary `cargo test` fails all three: the hook is set once
//! per process). The file calls `libc`, a unix-only dependency of mr-cli.
#![cfg(unix)]

use mr_cli::common::{Failure, Report, set_pre_secret_read};
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Split by `|` as tests/common `root_coins` is, so the letter-A root scan
/// (mr-cli tests/fi2_scan.rs) does not see a whole phrase.
const COINS_SPLIT: &str = "HTTHTHTTHHTHTTTHTTHTHTTTHHTHTTHHTTHTHHHHTTHTTTHHTT|HHHHTHTHTHTTHTHTTHTTTTHTTTHHHHTTHHTHHTTHTTTTHHTTTT|HTHTTHTTHHHHTHHHHHTTTTHTHTTTHHHHTHTTHTHHTTTHHTHHHT|TTTHTHHHTHHHTTTHTHTTHHHTTHHTHHTTHTTHTTHHTHTTHHHTHT|HTHTHTTHHTTHTHHTTHTHTHTHHTHTTHTTHHTHT";

fn coins() -> String {
    COINS_SPLIT.replace('|', "")
}

static CALLS: AtomicUsize = AtomicUsize::new(0);

fn count() -> Result<(), Failure> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

fn refuse() -> Result<(), Failure> {
    CALLS.fetch_add(1, Ordering::SeqCst);
    Err(Failure::with_code(130, "hook refused"))
}

/// fd 0 becomes a pipe that holds `input`, then its end.
fn stdin_of(input: &str) {
    let mut fds = [0i32; 2];
    // SAFETY: a valid two-int out-buffer.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    // SAFETY: `input` is valid for its length; the pipe holds 64 KiB.
    let n = unsafe { libc::write(fds[1], input.as_ptr().cast(), input.len()) };
    assert_eq!(n, input.len() as isize);
    // SAFETY: our own fds; each row is its own process under nextest.
    unsafe {
        libc::close(fds[1]);
        assert!(libc::dup2(fds[0], 0) >= 0);
    }
}

fn unread() -> String {
    let mut s = String::new();
    std::io::stdin()
        .lock()
        .read_to_string(&mut s)
        .expect("read the rest");
    s
}

fn root_args() -> mr_cli::root::RootArgs {
    mr_cli::root::RootArgs {
        letters: vec!["B".to_owned()],
        from: mr_cli::root::From::Coins,
        passphrase_exact: false,
    }
}

/// `root`: the draws, the passphrase and its repeat: three hooked reads.
#[test]
fn pre_read_root_each_read() {
    let coins = coins();
    set_pre_secret_read(count);
    stdin_of(&format!("{coins}\n\n\n\n"));
    let mut r = Report::default();
    let got = mr_cli::root::run(&root_args(), mr_codec::Network::Signet, &mut r);
    assert_eq!(got.map_err(|f| f.message), Ok(0));
    assert_eq!(CALLS.load(Ordering::SeqCst), 3);
}

/// `child`: the root, the passphrase and its repeat: three hooked reads.
#[test]
fn pre_read_child_each_read() {
    use clap::Parser;
    #[derive(Parser)]
    struct T {
        #[command(flatten)]
        a: mr_cli::child::ChildArgs,
    }
    set_pre_secret_read(count);
    // Not a published vector's root (mr refuses those before the passphrase).
    let words = mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &[0x5au8; 32],
        "",
    )
    .expect("entropy")
    .words_text()
    .to_string();
    stdin_of(&format!("{words}\n\n\n\n"));
    let t = T::try_parse_from(["child", "--letters", "B"]).expect("parse");
    let mut r = Report::default();
    let got = mr_cli::child::run(&t.a, mr_codec::Network::Signet, &mut r);
    assert_eq!(got.map_err(|f| f.message), Ok(0), "{:?}", r.trailer);
    assert_eq!(CALLS.load(Ordering::SeqCst), 3);
}

/// A hook's `Err` is the ask's: nothing is read.
#[test]
fn pre_read_refusal_reads_nothing() {
    let coins = coins();
    set_pre_secret_read(refuse);
    stdin_of(&format!("{coins}\n\n\n\n"));
    let mut r = Report::default();
    let Err(f) = mr_cli::root::run(&root_args(), mr_codec::Network::Signet, &mut r) else {
        panic!("the hook's refusal stops root")
    };
    assert_eq!((f.code, f.message.as_str()), (130, "hook refused"));
    assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    assert_eq!(unread(), format!("{coins}\n\n\n\n"));
}
