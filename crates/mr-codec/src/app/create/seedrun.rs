//! `create`'s seeds (spec §1a, §5c): `--seeds` read in writer mode with
//! `--passphrase` and `--accept-12-word`, the `0x00` plate language check,
//! and the seed prints. **Secret**: the seeds, the passphrases and every
//! line naming a seed's word 1 go to the report's zeroizing seed-print
//! channel (stderr), never to stdout, an error or a `Debug` form.

use std::collections::BTreeSet;

use mr_codec::Error;
use mr_codec::Network;
use mr_codec::seating::CreateSeat;
use mr_codec::seeds::{
    self, PassphraseKey, SeedLanguage, SeedMode, SeedOptions, SeedSet, SeedSource,
};
use zeroize::Zeroizing;

use super::CreateRequest;
use crate::app::common::{Failure, Report};

/// What `create` prints when it is given no seeds (spec §5c: "prints the
/// rule when it is given no seeds"; errata E47).
pub const TWELVE_WORD_RULE: &str = "a 12-word seed needs `--accept-12-word N`: only for a seed whose word 1 came at random; a chosen word 1 leaves 117 random bits: make a 24-word seed instead";

/// The fingerprint cost (spec §5c).
pub const FP_COST: &str = "fingerprints show which seeds this card uses and give an offline test of each seed's passphrase to whoever holds the card and that seed's plate (§1a: the kit exception); every mk1 plate must then carry its origin fingerprint (§4)";

/// The mint line of a card that declares fingerprints (spec §4; errata
/// E47 wording).
pub const MINT_WITH_FINGERPRINT: &str = "this card declares fingerprints: mint every mk1 plate with its origin fingerprint (not privacy-preserving); `mr verify --keys` fails on a plate that lacks one";

/// The passphrase price (spec §5c).
pub const PASSPHRASE_PRICE: &str = "the heir needs the passphrase of every seed that has one, and nothing on the card checks a passphrase except its fingerprints";

/// The passphrase price on a card without the Fingerprints TLV (errata E51
/// "fix-list Minors and Nits", journey J2 F15).
pub const PASSPHRASE_PRICE_NO_FP: &str = "the heir needs the passphrase of every seed that has one, and nothing on this card checks a passphrase: it carries no fingerprints";

/// A card with no Fingerprints or Pubkeys TLV (spec §7 `create`).
pub const SEED_CHANGE_NEW_ROUNDS: &str = "a seed change needs new rounds: new seeds at these paths give a card with this set id, byte-identical when the new seeds have the same letters";

/// Which seats of the card its Pubkeys TLV keys, for the plates clause of
/// [`nofp_consequences`] (spec §5c, journeys r6 R6-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// None (every `create` card, an `upgrade` of a keyless md1).
    None,
    /// Some, not all (`upgrade`): the clause names the unkeyed seats.
    Some,
    /// Every seat (`upgrade`): the clause is left out.
    All,
}

/// `--no-fingerprints`' consequences (spec §5c), for the seats the
/// creator's kit fills; the plates clause by [`Keyed`] (journeys r6 R6-1,
/// review r197 I-3, r198 I-1); with, per heir whose card is sealed or with
/// an executor (`closed`, in `--role` order), spec §5c's clause (r113
/// M-1): their seat-key lines still give an offline passphrase test.
pub fn nofp_consequences(seats: &[String], closed: &[&str], keyed: Keyed) -> String {
    let mut heirs = String::new();
    for name in closed {
        heirs.push_str("; heir ");
        heirs.push_str(name);
        heirs.push_str("'s seat-key lines still carry their seats' xpubs, an offline test of each passphrase to whoever holds that kit (spec §1a)");
    }
    const TAIL: &str = "another wallet's plate of the same template, at a seat's path, fills that seat, so `mr` reports a seat a plate fills as filled, never confirmed, and `mr member` and `mr address` refuse it without its `--seat-check`, which the kit notes give: compare each plate's seat check with its holder's; ";
    let plates = match keyed {
        Keyed::None => format!("nothing on it ties an mk1 plate to this wallet either: {TAIL}"),
        Keyed::Some => {
            format!(
                "nothing on it ties to this wallet an mk1 plate at a seat it does not key: {TAIL}"
            )
        }
        Keyed::All => String::new(),
    };
    if seats.is_empty() {
        return format!(
            "the creator has no seed seats: keep the device record of every seat with the creator's kit. {plates}Keep these records private: with a matching seed they allow offline passphrase checks (spec §1a){heirs}"
        );
    }
    format!(
        "nothing on the card confirms {} {}: keep the device record of every seat with the creator's kit, and bring it to every `mr address` and `mr verify`, or pass `--accept-unconfirmed-seeds`; {plates}an heir's or co-signer's own seat is then confirmed only by their device record; the hot seat is found only through the bundle entry from its parent, or by letter from the child's own plate, and confirmed only by a plate, record or witness; and `upgrade` cannot seat two seeds that share a letter; beside the creator's seeds, those device records let a thief of the creator's kit test passphrase guesses offline: use a strong passphrase and never store it with the kit (spec §1a){heirs}",
        if seats.len() == 1 { "seat" } else { "seats" },
        seats.join(", ")
    )
}

/// The plate check of a non-English seed given as words (spec §1a).
pub fn plate_check(n: usize, network: Network) -> String {
    format!(
        "seed {n}: this seed's ms1 plate must be a `0x02` plate (ms-cli from ms-codec 0.3.0 on), or a `0x00` plate kept with `--seed-language` and recorded so in the kit notes: check it with `mr verify {} --network {network} --seeds -` (at its seeds prompt, MS1_PLATE), not the words",
        mr_codec::guard::CARD_PLACEHOLDER
    )
}

/// `--passphrase <n>=…` or `--passphrase <letter>=…`. The value is never
/// echoed: a malformed one is named by its position among the flags.
/// One outside a new card's limit is refused (exit 8).
fn passphrases(a: &CreateRequest) -> Result<Vec<(PassphraseKey, Zeroizing<String>)>, Failure> {
    let given = parse_passphrases(&a.passphrase)?;
    for (key, pass) in &given {
        let key = match *key {
            PassphraseKey::Position(n) => n.to_string(),
            PassphraseKey::Letter(l) => mr_codec::header::letter_char(l).to_string(),
        };
        if let Some(refusal) = crate::app::root::seed_passphrase_refusal(&key, pass) {
            return Err(refusal);
        }
    }
    Ok(given)
}

/// The `--passphrase` values' syntax, as `create` parses them (also
/// `verify`'s parentage form, spec PR 51): each value is never echoed.
pub(crate) fn parse_passphrases<S: AsRef<str>>(
    values: &[S],
) -> Result<Vec<(PassphraseKey, Zeroizing<String>)>, Failure> {
    let mut out = Vec::with_capacity(values.len());
    for (k, v) in values.iter().enumerate() {
        let bad = || {
            Failure::invalid(format!(
                "{} (not echoed): expected N=PASSPHRASE (N a seed position, from 1) or LETTER=PASSPHRASE",
                crate::app::common::nth("--passphrase", k + 1)
            ))
        };
        let (key, pass) = v.as_ref().split_once('=').ok_or_else(bad)?;
        let key = key.trim();
        let key = if let Ok(n) = key.parse::<usize>() {
            PassphraseKey::Position(n)
        } else {
            let mut cs = key.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {
                    PassphraseKey::Letter(c.to_ascii_uppercase() as u8 - b'A')
                }
                _ => return Err(bad()),
            }
        };
        out.push((key, Zeroizing::new(pass.to_owned())));
    }
    Ok(out)
}

/// The read verbs' seed options from their `passphrase` entries
/// (`<n>=<passphrase>`, spec §18 item 8) and the flags that gave them;
/// the refusal of an entry with no `--seeds` names its flag (item 3 (c)).
pub(crate) fn read_options(
    seeds_given: bool,
    entries: &[Zeroizing<String>],
    flags: &[&'static str],
) -> Result<SeedOptions, Failure> {
    if !seeds_given && !entries.is_empty() {
        let flag = flags.first().copied().unwrap_or("--passphrase");
        return Err(Failure::usage(format!(
            "`{flag}`: no --seeds given; a passphrase belongs to a seed given with --seeds"
        )));
    }
    Ok(SeedOptions {
        passphrases: parse_passphrases(entries)?,
        passphrase_flags: flags.to_vec(),
        ..SeedOptions::default()
    })
}

/// Reads `--seeds` in writer mode (spec §5c), its prints moved into the
/// report's seed-print channel.
pub fn read(a: &CreateRequest, r: &mut Report) -> Result<Option<SeedSet>, Failure> {
    if a.seeds.seeds.is_empty() {
        if !a.passphrase.is_empty() {
            return Err(Failure::usage(
                "`--passphrase`: no --seeds given; a passphrase belongs to a seed given with --seeds",
            ));
        }
        if let Some(n) = a.accept_12_word.first() {
            return Err(Failure::usage(format!(
                "`--accept-12-word {n}`: no --seeds given"
            )));
        }
    }
    let base = SeedOptions {
        mode: SeedMode::Writer,
        accept_12_word: a.accept_12_word.iter().copied().collect(),
        passphrases: passphrases(a)?,
        ..SeedOptions::default()
    };
    a.seeds.read_with(r, base, Failure::from)
}

fn same_key(a: &bitcoin::bip32::Xpub, b: &bitcoin::bip32::Xpub) -> bool {
    a.public_key == b.public_key && a.chain_code == b.chain_code
}

/// Spec §1a: `create` refuses a `0x00` plate the run shows is a
/// non-English seed. The library refuses the plate whose entropy equals a
/// non-English seed's given in the same run; this adds the other showing
/// (errata E47): the plate's English reading derives no seat's key and
/// matches no seat's fingerprint, while its reading in another list does.
pub fn plate_language_check(
    set: &SeedSet,
    seats: &[CreateSeat],
    network: Network,
) -> Result<(), Failure> {
    let matches = |s: &seeds::Seed| -> Result<bool, Error> {
        for st in seats {
            if st.fingerprint == Some(s.master_fingerprint()) {
                return Ok(true);
            }
            if same_key(&s.xpub_at(&st.path, network)?, &st.xpub) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    for s in &set.seeds {
        let Some(k) = s.sources().iter().position(|src| {
            *src == SeedSource::Ms1Entropy {
                language_given: false,
            }
        }) else {
            continue;
        };
        if s.language() != SeedLanguage::English || matches(s)? {
            continue;
        }
        for l in SeedLanguage::ALL.into_iter().skip(1) {
            let Ok(o) = s.in_language(l) else {
                continue;
            };
            if matches(&o)? {
                return Err(Failure::from(Error::SeedPlateNotEnglish {
                    n: s.positions()[k],
                    token: l.token(),
                }));
            }
        }
    }
    Ok(())
}

/// The stdout lines of the seeds (spec §1a, §5c): the plate check of each
/// non-English seed given as words, or the 12-word rule when no seed is
/// given.
pub fn prints(set: Option<&SeedSet>, network: Network) -> Vec<String> {
    let Some(set) = set else {
        return vec![TWELVE_WORD_RULE.to_owned()];
    };
    let mut out = Vec::new();
    for s in &set.seeds {
        if s.language() == SeedLanguage::English {
            continue;
        }
        if let Some(k) = s.sources().iter().position(|x| *x == SeedSource::Words) {
            out.push(plate_check(s.positions()[k], network));
        }
    }
    out
}

/// The letter lines beside each seat letter a given seed has (spec §5c:
/// "beside every letter it prints, the block and word 1 when it knows
/// it"). **Secret** (word 1): for the seed-print channel only.
pub fn letter_lines(set: Option<&SeedSet>, letters: &[u8]) -> Zeroizing<Vec<String>> {
    let mut out = Zeroizing::new(Vec::new());
    let Some(set) = set else {
        return out;
    };
    let used: BTreeSet<u8> = letters.iter().copied().collect();
    for s in &set.seeds {
        if s.child_of().is_none() && used.contains(&s.letter()) {
            out.extend(seeds::letter_lines(s));
        }
    }
    out
}

/// The letter-block table's heading (errata E47).
pub fn block_table() -> Vec<String> {
    let mut out = vec![
        "seed letters (a seed's letter is its word 1's block of 128 in the English list):"
            .to_owned(),
    ];
    out.extend(seeds::block_table().into_iter().map(|l| format!("  {l}")));
    out
}

#[test]
fn seedless_creator_warning_has_no_empty_seat_list() {
    let warning = nofp_consequences(&[], &["Liz"], Keyed::None);
    assert!(!warning.contains("seats :") && !warning.contains("beside the creator's seeds"));
    assert!(warning.contains("heir Liz") && warning.contains("device record"));
}
