//! Seeds and seating for the verbs that take keys or seeds (spec §5c, §4,
//! §2): reading `--seeds` with its per-seed language flags, the checks the
//! CLI adds around [`mr_codec::seating::seat`], and `@i=` bindings.
//! `mr`'s part of this module; the rest is `mr_codec::app::seat`.

#[allow(unused_imports)]
pub use mr_codec::app::seat::*;

use clap::Args;
use mr_codec::card::Card;
use mr_codec::seeds::{SeedLanguage, SeedSet};

use zeroize::Zeroize;

use crate::common::{Failure, Report};
use crate::keys::Keys;
use crate::request::{KeyRequest, SeatCheckRequest, SeedRequest, SeedView};
use std::mem::take;

/// `--seeds` and its per-seed flags (spec §5c). **Secret**: the seeds are
/// ms1 strings or BIP-39 words, so this has no `Clone`, its `Debug` shows
/// only how many seeds were given, and the strings are scrubbed on drop.
#[derive(Args, Default)]
pub struct SeedArgs {
    /// Seeds, typed at their prompt on stdin, never on the command line:
    /// give `-`, then each seed (an ms1 plate, or BIP-39 words separated by
    /// spaces) on its own line, seed 1 first, and an empty line to end.
    // The values are the command line's own, split at commas by
    // `SeedArgs::inputs`, not by clap: which separators were commas and
    // which the shell's words is what tells a seed's words joined by
    // commas from one the shell split (errata E53 M-k). A `//` comment, so
    // the developer prose stays out of `--help`. With `--seeds -` (errata
    // E92) the lines arrive joined by commas in one value, so no break is seen.
    #[arg(long, num_args = 1.., value_name = "-")]
    pub seeds: Vec<String>,
    /// A file of seeds only you can read (mode 600): one seed per line (its
    /// words, or its ms1 plate), as typed at the `--seeds -` prompt; repeat
    /// for each file, in seed order. `-` reads stdin; a file named `-` is `./-`.
    // Errata E106: read by `common::read_seeds_files` into `seeds` before
    // the run, then emptied; the library never sees a path.
    #[arg(long, value_name = "file", conflicts_with = "seeds")]
    pub seeds_file: Vec<std::path::PathBuf>,
    /// The wordlist of seed n: `<n>=<lang>` (english, japanese, korean,
    /// spanish, chinese-simplified, chinese-traditional, french, italian,
    /// czech, portuguese).
    #[arg(long, value_name = "n>=<lang", value_parser = parse_seed_language)]
    pub seed_language: Vec<(usize, SeedLanguage)>,
    /// Consent to use seed n in a language other than English.
    #[arg(long, value_name = "n")]
    pub accept_seed_language: Vec<usize>,
}

impl crate::seat::SeedArgs {
    /// B1-2: moves every field into a `SeedRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> SeedRequest {
        let crate::seat::SeedArgs {
            seeds,
            seeds_file: _,
            seed_language,
            accept_seed_language,
        } = self;
        SeedRequest {
            seeds: take(seeds),
            seed_language: take(seed_language),
            accept_seed_language: take(accept_seed_language),
        }
    }

    /// B1-3: the seeds, borrowed.
    pub fn view(&self) -> SeedView<'_> {
        SeedView {
            seeds: &self.seeds,
            seed_language: &self.seed_language,
            accept_seed_language: &self.accept_seed_language,
        }
    }

    /// [`SeedView::count`] on this run's seeds.
    pub fn count(&self) -> usize {
        self.view().count()
    }

    /// [`SeedView::read`] on this run's seeds.
    pub fn read(&self, r: &mut Report) -> Result<Option<SeedSet>, Failure> {
        self.view().read(r)
    }
}

impl std::fmt::Debug for SeedArgs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeedArgs")
            .field("seeds", &format_args!("[{} seeds]", self.seeds.len()))
            .field(
                "seeds_file",
                &format_args!("[{} files]", self.seeds_file.len()),
            )
            .field("seed_language", &self.seed_language)
            .field("accept_seed_language", &self.accept_seed_language)
            .finish()
    }
}

impl Drop for SeedArgs {
    fn drop(&mut self) {
        // The ms1 strings or words clap parsed (review M11 I-2).
        self.seeds.zeroize();
    }
}

/// `--seed-language <n>=<lang>`; a refusal never quotes the value (errata
/// E47).
fn parse_seed_language(s: &str) -> Result<(usize, SeedLanguage), String> {
    let (n, l) = s
        .split_once('=')
        .ok_or_else(|| "expected N=LANG".to_owned())?;
    let n: usize = n
        .parse()
        .map_err(|_| "N is a seed position (1, 2, …)".to_owned())?;
    let l = SeedLanguage::from_token(l).map_err(|e| crate::common::public_text(&e))?;
    Ok((n, l))
}

/// `--keys` and `--keys-file` (spec §7).
#[derive(Args, Debug, Default, Clone)]
pub struct KeyArgs {
    /// Keys: mk1 plates (in groups or not, as `mk encode` prints them; a
    /// chunked plate's strings in one value, separated by spaces, or as
    /// values one after another) or `[fingerprint/path]xpub` records, each
    /// optionally `@i=`-bound.
    #[arg(long, num_args = 1.., value_name = "mk1…|records")]
    pub keys: Vec<String>,
    /// A file of keys: one key per line (a plate or a record, with its
    /// `@i=` binding where it has one), a chunked plate's strings as
    /// consecutive lines. `-` reads stdin; a file named `-` is `./-`.
    #[arg(long, value_name = "file")]
    pub keys_file: Option<std::path::PathBuf>,
}

impl crate::seat::KeyArgs {
    /// B1-2: moves every field into a `KeyRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> KeyRequest {
        let crate::seat::KeyArgs { keys, keys_file } = self;
        KeyRequest {
            keys: take(keys),
            keys_file: take(keys_file),
        }
    }

    /// B1-3: a copy as a `KeyRequest` (public values only).
    pub fn request(&self) -> KeyRequest {
        let crate::seat::KeyArgs { keys, keys_file } = self;
        KeyRequest {
            keys: keys.clone(),
            keys_file: keys_file.clone(),
        }
    }

    /// [`KeyRequest::read_for`] on this run's values.
    pub fn read_for(&self, card: &Card, r: &mut Report) -> Result<Keys, Failure> {
        self.request().read_for(card, r)
    }
}

/// `--seat-check` (spec §7, journeys r6 R6-1): `member`, `address`,
/// `verify` and `export`.
#[derive(Args, Debug, Default, Clone)]
pub struct SeatCheckArgs {
    /// A seat's seat check as its holder compared it, as the kit notes give
    /// it: the card's set id (or its 8-hex-digit prefix) and a colon
    /// (optional on a run of one card), then `@i=sc:` and the 32 hex
    /// digits; ties a seat nothing on the card ties, and refuses a
    /// different key. Repeatable.
    #[arg(long = "seat-check", value_name = "[SET_ID:]@I=sc:HEX", value_parser = parse_seat_check)]
    pub seat_check: Vec<mr_codec::seatcheck::SeatCheckArg>,
}

impl crate::seat::SeatCheckArgs {
    /// B1-2: moves every field into a `SeatCheckRequest` (the secrets moved, never copied),
    /// leaving this empty.
    pub fn take_request(&mut self) -> SeatCheckRequest {
        let crate::seat::SeatCheckArgs { seat_check } = self;
        SeatCheckRequest {
            seat_check: take(seat_check),
        }
    }

    /// B1-3: a copy as a `SeatCheckRequest` (public values only).
    pub fn request(&self) -> SeatCheckRequest {
        let crate::seat::SeatCheckArgs { seat_check } = self;
        SeatCheckRequest {
            seat_check: seat_check.clone(),
        }
    }

    /// [`SeatCheckRequest::for_chain`] on this run's values.
    pub fn for_chain(
        &self,
        cards: &[(String, usize)],
        leave_out: bool,
        r: &mut Report,
    ) -> Result<Vec<mr_codec::seatcheck::CardChecks>, Failure> {
        self.request().for_chain(cards, leave_out, r)
    }

    /// [`SeatCheckRequest::for_card`] on this run's values.
    pub fn for_card(
        &self,
        card: &Card,
        leave_out: bool,
        r: &mut Report,
    ) -> Result<mr_codec::seatcheck::CardChecks, Failure> {
        self.request().for_card(card, leave_out, r)
    }
}

/// A `--seat-check` value's syntax ([`mr_codec::seatcheck::parse`]).
fn parse_seat_check(s: &str) -> Result<mr_codec::seatcheck::SeatCheckArg, String> {
    mr_codec::seatcheck::parse(s).map_err(str::to_owned)
}
