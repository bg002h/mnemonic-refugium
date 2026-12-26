//! `create --root -` (spec §7 `create` *Shapes and root mode*, §5c *Root
//! mode*): the roots read at their prompts, the mask checks, the day-0
//! signer check (T20c, T20r), the root children as seeds, and the root
//! lines of the report.
//!
//! **Secret**: a root's entropy and passphrase and its children's words
//! never leave this module but through the seed-print channel
//! ([`Report::secret_lines`](crate::app::common::Report::secret_lines)) as ms1 strings; the root's fingerprint and the
//! day-0 texts go to stderr, never stdout.

use std::collections::{BTreeMap, BTreeSet};

use bitcoin::bip32::Fingerprint;
use bitcoin::secp256k1::Secp256k1;
use mr_codec::Network;
use mr_codec::bip85::grown;
use mr_codec::error as text;
use mr_codec::eval::Evaluator;
use mr_codec::header::letter_char;
use mr_codec::kits::{Kits, Ms1Plate, Role, RoleDecl};
use mr_codec::paths::{LockKind, Path};
use mr_codec::plates::{KeyInput, show_path};
use mr_codec::root::{
    base, coin, entropy_plate_string, plate_letters, read_root, root_master, words_entropy,
};
use mr_codec::seeds::{Seed, SeedLanguage, SeedSet, and_list};
use mr_codec::sitting::handback::{self, HandBack};
use zeroize::Zeroizing;

use super::CreateRequest;
use super::sibling::Given;
use crate::app::common::Failure;
use crate::app::io::Io;
use crate::app::root::{OutsideLimit, PASSPHRASE_LIMIT, ask_new_root_passphrase};

/// One root of the run (spec §5c *Root mode*): its entropy, mask and
/// passphrase, and, once the chain is computed, its children.
pub struct RootRun {
    /// Its position on the command line, from 1.
    pub n: usize,
    entropy: Zeroizing<[u8; 32]>,
    /// The letters its plate names, as a mask (B its top bit; W-14 stage 3:
    /// none for a plate whose letter is not A).
    pub mask: u16,
    pass: Zeroizing<String>,
    /// Its master fingerprint with the passphrase typed.
    pub fp: Fingerprint,
    /// Its 15 children, B to P (walk 2b).
    children: Vec<Child>,
    /// The non-hot keyed seats whose key is this root's child at the seat's
    /// letter: the seats it made (W-14 stage 3, section 2).
    made: BTreeSet<u8>,
    /// The letters of those seats (a letter its plate does not name is
    /// included).
    made_letters: BTreeSet<u8>,
    /// A record root (W1 phase 0, spec §14.3): read from a hand-back, with no
    /// entropy, no passphrase and no root fingerprint; its children are its
    /// `child` lines.
    pub record: bool,
}

/// A root's child: its letter, its BIP-85 index on the run's network, its
/// master fingerprint and, for a root read at its prompt, its seed (no
/// passphrase of its own). A record root's child has the `child` line's
/// fingerprint and no seed.
struct Child {
    letter: u8,
    index: u32,
    seed: Option<Seed>,
    fp: Fingerprint,
}

impl RootRun {
    /// Whether the plate names `letter`.
    pub fn lists(&self, letter: u8) -> bool {
        (1..=15).contains(&letter) && self.mask & (1 << (15 - letter)) != 0
    }

    /// The plate's letters, B … P.
    fn letters(&self) -> Vec<u8> {
        (1..=15u8).filter(|l| self.lists(*l)).collect()
    }

    /// The seats this root made.
    pub fn made_seats(&self) -> &BTreeSet<u8> {
        &self.made
    }

    /// The root as the kit notes need it: its number, and its letters with
    /// their indexes (once the chain is computed).
    pub fn kit_root(&self, time: i64) -> mr_codec::kits::KitRoot {
        let made = &self.made_letters;
        mr_codec::kits::KitRoot {
            n: self.n,
            named: self.letters(),
            date: mr_codec::tip::format_date(time),
            letters: self
                .children
                .iter()
                .filter(|c| made.contains(&c.letter))
                .map(|c| (c.letter, c.index))
                .collect(),
        }
    }

    fn child(&self, letter: u8) -> Option<&Child> {
        self.children.iter().find(|c| c.letter == letter)
    }

    /// The root as a seed, with `pass` as its passphrase.
    fn as_seed(&self, pass: &str) -> Result<Seed, Failure> {
        Ok(Seed::from_entropy(
            SeedLanguage::English,
            &self.entropy[..],
            pass,
        )?)
    }

    /// Whether `key` is the key of child `letter` at its path (xpub, and
    /// its fingerprint when it carries one other than `00000000`).
    fn child_key_is(&self, letter: u8, key: &KeyInput, network: Network) -> bool {
        self.child(letter).is_some_and(|c| match &c.seed {
            Some(seed) => derives(seed, key, network) && fp_agrees(seed, key),
            // A record child: the key's fingerprint is the `child` line's
            // (spec §14.4; §14.5 checks the xpub).
            None => key.fingerprint == Some(c.fp),
        })
    }
}

/// Whether `seed` derives `key`'s xpub at its path.
fn derives(seed: &Seed, key: &KeyInput, network: Network) -> bool {
    seed.xpub_at(&key.path, network)
        .is_ok_and(|x| x.public_key == key.xpub.public_key && x.chain_code == key.xpub.chain_code)
}

/// Whether `key`'s fingerprint, when it carries one other than `00000000`,
/// is `seed`'s.
fn fp_agrees(seed: &Seed, key: &KeyInput) -> bool {
    key.fingerprint
        .is_none_or(|f| f.to_bytes() == [0; 4] || f == seed.master_fingerprint())
}

/// Step 1 of *What `create` checks* for the root flags (spec §5e *What
/// `create` checks: the J2 steps*, step 1), after the parser and before any
/// card is read or any prompt: without `--addendum-to`, T25 (AT23) when
/// `--root` is given without `--root-first-card`; the `--root` value, the
/// root passphrase on the command line and `--root-label-set-id` without
/// `--root` (every run); without `--addendum-to`, T16 and the required
/// `--root-letters` refusal (`--supersedes` and `--root` without
/// `--root-letters`); then, on every run, refusals 1 to 4 of the
/// `--root-letters` values read together ([`chain_text::root_letters`]) and
/// the repeated `--grown` refusal (W-14 stage 1, spec §11.1 Build impact
/// (6)); without `--addendum-to`, T2; then, in a `--root` run without
/// `--addendum-to`, the report's first line. An `--addendum-to` run given
/// `--root` fires none of T25, T16 and T2 (spec §5e *Roots on a later card*:
/// AT21 refuses it at step 7). Returns the run's `--root-letters` values for
/// its readers. `upgrade` has no `--root` and does not call this.
///
/// [`chain_text::root_letters`]: mr_codec::chain_text::root_letters
pub fn step1(
    a: &CreateRequest,
    network: Network,
    r: &mut crate::app::common::Report,
) -> Result<
    (
        Option<mr_codec::chain_text::RootLetters>,
        Option<RecordFile>,
    ),
    Failure,
> {
    // `--root-record` (spec §14.2): the file is read once, here, before AT23.
    let record = match &a.root_record {
        Some(p) => Some(read_record(p, network)?),
        None => None,
    };
    let first = a.addendum_to.is_none() && (!a.root.is_empty() || record.is_some());
    if first && !a.root_first_card {
        let roots = record.as_ref().map_or(a.root.len(), |f| f.hb.roots.len());
        return Err(Failure::refused(mr_codec::chain_text::at23(
            roots,
            &network.to_string(),
        )));
    }
    for (k, v) in a.root.iter().enumerate() {
        if v != "-" {
            return Err(Failure::refused(format!(
                "`--root` value {}: type the root at its prompt, never on the command line",
                k + 1
            )));
        }
    }
    if a.root_label_set_id && a.root.is_empty() && record.is_none() {
        return Err(Failure::usage(
            "`--root-label-set-id` labels a root plate: give it with `--root -`",
        ));
    }
    if a.passphrase.iter().any(|p| {
        p.trim_start()
            .get(..4)
            .is_some_and(|h| h.eq_ignore_ascii_case("root"))
    }) {
        // The value is never echoed.
        return Err(Failure::refused(
            "a root's passphrase is typed at the prompt, never on the command line",
        ));
    }
    if first && a.seat_map.is_none() {
        // T16 (spec §5c *Root mode*).
        return Err(Failure::usage(
            "a `--root` run takes `--seat-map` with every cold seat's letter (`hot` for the hot seat: `create` prints the letter the search took)",
        ));
    }
    if first && a.supersedes.is_some() && a.root_letters.is_empty() {
        return Err(Failure::usage(mr_codec::chain_text::ROOT_LETTERS_NEEDED));
    }
    // Refusals 1 to 4 of the values read together, then the `--grown`
    // repeat, on every run (spec §5e *Root-made seats*, *`--grown none`*).
    let root_letters = match mr_codec::chain_text::root_letters(&a.root_letters) {
        Ok(v) => v,
        Err(text) => return Err(Failure::invalid(text)),
    };
    if a.grown.len() > 1 {
        return Err(Failure::usage(mr_codec::chain_text::GROWN_TWICE));
    }
    if !first {
        return Ok((root_letters, record));
    }
    if a.no_fingerprints {
        return Err(Failure::invalid(text::T2_NO_FINGERPRINTS));
    }
    r.line(if record.is_some() {
        text::ROOT_RECORD_FIRST_LINE
    } else {
        text::ROOT_MODE_FIRST_LINE
    });
    Ok((root_letters, record))
}

/// T10 (spec §5e *T10, a root's children on the cards given*; AT25): a root
/// any of whose children's master fingerprints is one a card given declares
/// for a seat (its Fingerprints TLV's entry; none and `00000000` compare
/// nothing), or one a `--sibling-keys` key identified with a seat carries.
/// `cards` in the order of the run: the `--addendum-to` or `--supersedes`
/// card, each `--card`, then `given`'s `--sibling` cards, then its
/// `--bundle-card` cards, seats ascending; then each `--sibling-keys` key, in
/// the order given. The run's own `--keys`, `--seeds` and hot inputs are never
/// compared. Run right after the chain (the children are known).
pub fn t10(roots: &[RootRun], chain: &[&Given], given: &[Given]) -> Result<(), Failure> {
    use super::sibling::real;
    let cards: Vec<&Given> = chain
        .iter()
        .copied()
        .chain(given.iter().filter(|g| g.flag == "--sibling"))
        .chain(given.iter().filter(|g| g.flag == "--bundle-card"))
        .collect();
    let made_by = |f: Fingerprint| roots.iter().find(|r| r.children.iter().any(|c| c.fp == f));
    for g in &cards {
        for (i, f) in g.fps.iter().enumerate() {
            if let Some(r) = real(*f).and_then(made_by) {
                return Err(Failure::invalid(mr_codec::chain_text::at25(
                    r.n,
                    u8::try_from(i).unwrap_or(u8::MAX),
                    &g.name,
                )));
            }
        }
    }
    // The `--sibling-keys` keys, in the order given: a key binds to the card
    // before it (`given` is in command-line order), and within one card
    // `key_order` is the key's position among that card's values.
    for g in given {
        let mut keyed: Vec<(usize, usize, Fingerprint)> = g
            .key_fps
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((g.key_order.get(i).copied().flatten()?, i, real(*f)?)))
            .collect();
        keyed.sort_unstable();
        for (_, i, f) in keyed {
            if let Some(r) = made_by(f) {
                return Err(Failure::invalid(mr_codec::chain_text::at25(
                    r.n,
                    u8::try_from(i).unwrap_or(u8::MAX),
                    "key record",
                )));
            }
        }
    }
    Ok(())
}

/// Reads each root, in command-line order (spec §7 `create` *Root mode:
/// stdin*): its lines up to the first empty line, then the checks that need
/// only the root (the root-form refusal, the published tail; G10a's warning), then
/// its passphrase twice (T7). Prints, on stderr, the root-fingerprint line
/// (and T24's warning with `--root-label-set-id`), before any further check.
pub fn read_roots(
    a: &CreateRequest,
    network: Network,
    io: &mut dyn Io,
) -> Result<Vec<RootRun>, Failure> {
    let mut out = Vec::with_capacity(a.root.len());
    for k in 0..a.root.len() {
        let n = k + 1;
        let typed = io.ask_until_empty(&format!(
            "root {n}: type its 24 words or its ms1 string, on one line or several, then an empty line to end:"
        ))?
        .unwrap_or_else(|| Zeroizing::new(String::new()));
        let entropy = read_root(n, &typed)?;
        drop(typed);
        // G10a (W-14 stage 3): a plate whose letter is not A names no letter.
        let (mask, g10a) = plate_letters(n, &entropy);
        if let Some(w) = g10a {
            io.stderr_line(&w);
        }
        let pass = ask_new_root_passphrase(
            io,
            n,
            &format!("root {n}'s passphrase (empty for none; not shown):"),
            &format!("root {n}'s passphrase again:"),
            !a.refuse_edge_passphrase,
            OutsideLimit::Refuse(&format!(
                "A new card takes {PASSPHRASE_LIMIT}. If this root already has this passphrase, leave out `--root` and `--root-first-card`, and give its seats' keys from their signers with `--keys`."
            )),
        )?;
        let master = root_master(&entropy, &pass)?;
        let fp = master.fingerprint(&Secp256k1::new());
        io.stderr_line(&text::root_fingerprint_line(
            n,
            &fp.to_string(),
            &network.to_string(),
            base(coin(network)),
        ));
        if a.root_label_set_id {
            io.stderr_line(&text::t24_label_warning(n));
        }
        out.push(RootRun {
            n,
            mask,
            entropy,
            pass,
            fp,
            children: Vec::new(),
            made: BTreeSet::new(),
            made_letters: BTreeSet::new(),
            record: false,
        });
    }
    Ok(out)
}

/// T5 (spec §5c *Root mode*): a root whose master fingerprint, with its
/// passphrase or bare, is a seat's on any key or card given to the run: the
/// run's keys, then the chain cards (`chain`: a `--supersedes` run's
/// `--supersedes` card and each `--card`, spec §5e *It is that root's first
/// card*; empty on a first card), then `given` (`--sibling`,
/// `--bundle-card`).
pub fn t5(
    roots: &[RootRun],
    keys: &[(u8, &KeyInput)],
    chain: &[&Given],
    given: &[Given],
    network: Network,
) -> Result<(), Failure> {
    for r in roots.iter().filter(|r| !r.record) {
        let typed = r.as_seed(&r.pass)?;
        let bare = r.as_seed("")?;
        let seeds: Vec<&Seed> = if r.pass.is_empty() {
            vec![&typed]
        } else {
            vec![&typed, &bare]
        };
        for (seat, k) in keys {
            if seeds
                .iter()
                .any(|s| k.fingerprint == Some(s.master_fingerprint()) || derives(s, k, network))
            {
                return Err(Failure::invalid(text::t5_root_fills_a_seat(
                    r.n,
                    *seat,
                    "key record",
                )));
            }
        }
        for g in chain.iter().copied().chain(given) {
            for (i, f) in g.fps.iter().enumerate() {
                if f.is_some_and(|f| seeds.iter().any(|s| s.master_fingerprint() == f)) {
                    return Err(Failure::invalid(text::t5_root_fills_a_seat(
                        r.n,
                        u8::try_from(i).unwrap_or(u8::MAX),
                        &g.name,
                    )));
                }
            }
        }
    }
    Ok(())
}

/// The letters a `--seeds` seed takes (a seed that is not a child and
/// has positions).
pub fn seed_letters(seeds: Option<&SeedSet>) -> BTreeSet<u8> {
    seeds
        .into_iter()
        .flat_map(|set| set.seeds.iter())
        .filter(|s| s.child_of().is_none() && !s.positions().is_empty())
        .map(Seed::letter)
        .collect()
}

/// The mask warnings, then every root's 15 children (spec §7 `create` *Root
/// mode: mask checks* as W-14 stage 3 changes them, section 3.3): two roots
/// naming one letter, a named letter no non-hot seat takes, a named letter
/// on a co-signer's or executor's seat, on a seat no role lists, then (the
/// children computed) a `--seeds` seed at a named letter that is not that
/// child. Each is a stderr warning in master's order; none refuses.
/// `map` is `--seat-map` (the hot seat's entry is a placeholder), `hot_seat`
/// the hot seat.
pub fn mask_checks(
    roots: &mut [RootRun],
    map: &[u8],
    hot_seat: Option<u8>,
    roles: &[RoleDecl],
    seeds: Option<&SeedSet>,
    network: Network,
    io: &mut dyn Io,
) -> Result<(), Failure> {
    // Two roots whose plates name a shared letter: one line per pair and
    // shared letter, ascending.
    for (i, a) in roots.iter().enumerate() {
        for b in &roots[i + 1..] {
            for l in a.letters().into_iter().filter(|l| b.lists(*l)) {
                io.stderr_line(&text::roots_share_warning(a.n, b.n, letter_char(l)));
            }
        }
    }
    // T11m: a named letter no non-hot seat takes.
    let seat_letters: BTreeSet<u8> = map
        .iter()
        .enumerate()
        .filter(|(i, _)| u8::try_from(*i).ok() != hot_seat)
        .map(|(_, l)| *l)
        .collect();
    for r in roots.iter() {
        for l in r
            .letters()
            .into_iter()
            .filter(|l| !seat_letters.contains(l))
        {
            io.stderr_line(&text::t11m_warning(r.n, letter_char(l)));
        }
    }
    // The last non-hot seat of a letter.
    let last_seat = |l: u8| {
        map.iter()
            .enumerate()
            .rev()
            .find(|(i, m)| **m == l && u8::try_from(*i).ok() != hot_seat)
            .and_then(|(i, _)| u8::try_from(i).ok())
    };
    // A named letter on a co-signer's or an executor's seat.
    for r in roots.iter() {
        for role in roles.iter().filter(|x| x.kind() == Role::Cosigner) {
            for l in r.letters() {
                if !role.lists_letter(l) {
                    continue;
                }
                if let Some(seat) = last_seat(l) {
                    io.stderr_line(&text::cosigner_seat_warning(
                        r.n,
                        letter_char(l),
                        role.role.text(),
                        &role.name,
                        seat,
                    ));
                }
            }
        }
    }
    // A named letter on a seat whose letter no role lists.
    for r in roots.iter() {
        for l in r.letters() {
            if roles.iter().any(|x| x.lists_letter(l)) {
                continue;
            }
            if let Some(seat) = last_seat(l) {
                io.stderr_line(&text::no_role_seat_warning(r.n, letter_char(l), seat));
            }
        }
    }
    // Walk 2b: each root's 15 children, one letter at a time (spec §5c
    // *Walk 2b*).
    let c = coin(network);
    for r in roots.iter_mut().filter(|r| !r.record) {
        let master = root_master(&r.entropy, &r.pass)?;
        for letter in 1..=15u8 {
            let l = grown(&master, c, letter).map_err(|e| Failure::from(e.for_root(r.n)))?;
            let e = words_entropy(&l.words)
                .ok_or_else(|| Failure::invalid("a root child's words are not a BIP-39 phrase"))?;
            let seed = Seed::from_entropy(SeedLanguage::English, &e, "")?;
            r.children.push(Child {
                letter: l.letter,
                index: l.index,
                fp: seed.master_fingerprint(),
                seed: Some(seed),
            });
        }
    }
    // A `--seeds` seed at a letter a plate names that is not that child (its
    // own words, as on a re-mint, pass).
    for s in seeds.into_iter().flat_map(|set| set.seeds.iter()) {
        if s.child_of().is_some() || s.positions().is_empty() {
            continue;
        }
        for r in roots.iter() {
            if !r.lists(s.letter()) {
                continue;
            }
            if let Some(c) = r.child(s.letter()) {
                let same = match &c.seed {
                    Some(own) => own.same_seed(s),
                    // A record child: the seed's master fingerprint (with its
                    // `--passphrase`, if any) is the `child` line's (§14.4).
                    None => s.master_fingerprint() == c.fp,
                };
                if !same {
                    io.stderr_line(&text::seed_stale_warning(
                        s.position(),
                        letter_char(s.letter()),
                        r.n,
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The seat to root map (spec 4.3 item 4): each non-hot keyed seat whose key
/// is root n's child at the seat's letter is made by root n. A record child
/// does not make a seat of a letter a `--seeds` seed holds when that seed's
/// master fingerprint is not the `child` line's (spec §14.4, K33 row).
pub fn assign_seats(
    roots: &mut [RootRun],
    map: &[u8],
    hot_seat: Option<u8>,
    keys: &[Option<KeyInput>],
    seeds: Option<&SeedSet>,
    network: Network,
) {
    for (i, l) in map.iter().enumerate() {
        let Ok(i) = u8::try_from(i) else { continue };
        if Some(i) == hot_seat || *l == 0 {
            continue;
        }
        let Some(k) = keys.get(usize::from(i)).and_then(Option::as_ref) else {
            continue;
        };
        let seed_elsewhere = |r: &RootRun| {
            r.child(*l).is_some_and(|c| {
                c.seed.is_none()
                    && seeds.is_some_and(|set| {
                        set.seeds.iter().any(|s| {
                            s.letter() == *l
                                && s.child_of().is_none()
                                && !s.positions().is_empty()
                                && s.master_fingerprint() != c.fp
                        })
                    })
            })
        };
        if let Some(r) = roots
            .iter_mut()
            .find(|r| !seed_elsewhere(r) && r.child_key_is(*l, k, network))
        {
            r.made.insert(i);
            r.made_letters.insert(*l);
        }
    }
}

/// Whether the expected-seat exclusions (a) to (c) of section 2 leave
/// `letter` out: a `cosigner` or `executor` role lists it, no role lists it,
/// or a `--seeds` seed has it.
fn excluded(letter: u8, roles: &[RoleDecl], seeds: &BTreeSet<u8>) -> bool {
    roles
        .iter()
        .any(|x| x.kind() == Role::Cosigner && x.lists_letter(letter))
        || !roles.iter().any(|x| x.lists_letter(letter))
        || seeds.contains(&letter)
}

/// The expected seats of root `n` (section 2): a non-hot seat (keyed, when
/// `keyed`) whose letter root n's plate names, unless excluded; a letter
/// two plates name is expected of the root whose child the seat's key is,
/// else of the lower-numbered root.
pub fn expected_seats(
    roots: &[RootRun],
    n: usize,
    map: &[u8],
    hot_seat: Option<u8>,
    has_key: &dyn Fn(u8) -> bool,
    roles: &[RoleDecl],
    seeds: &BTreeSet<u8>,
) -> Vec<u8> {
    (0..map.len())
        .filter_map(|i| u8::try_from(i).ok())
        .filter(|&i| Some(i) != hot_seat && has_key(i))
        .filter(|&i| {
            let l = map[usize::from(i)];
            let named_by = |r: &RootRun| r.lists(l);
            if !roots.iter().any(|r| r.n == n && named_by(r)) || excluded(l, roles, seeds) {
                return false;
            }
            match roots.iter().find(|r| r.made.contains(&i) && named_by(r)) {
                Some(owner) => owner.n == n,
                None => roots.iter().find(|r| named_by(r)).is_some_and(|r| r.n == n),
            }
        })
        .collect()
}

/// The no-seat refusal (spec 4.3 item 7): the lowest root with no seat it
/// made, after all key matching.
pub fn no_seat_refusal(roots: &[RootRun]) -> Result<(), Failure> {
    if let Some(r) = roots.iter().find(|r| r.made.is_empty()) {
        let ls = r.letters();
        return Err(Failure::invalid(text::no_seat_grown(
            r.n,
            &and_list(&ls.iter().map(|l| letter_char(*l)).collect::<Vec<_>>()),
        )));
    }
    Ok(())
}

/// The roles that list `letter`, as the fact line names them:
/// "alice (creator), bob (heir)".
fn who(roles: &[RoleDecl], letter: u8) -> String {
    let v: Vec<String> = roles
        .iter()
        .filter(|r| r.lists_letter(letter))
        .map(|r| format!("{} ({})", r.name, r.role.text()))
        .collect();
    if v.is_empty() {
        "no role".to_owned()
    } else {
        v.join(", ")
    }
}

/// The day-0 signer check (spec §7 `create` *Root mode: keys*): each
/// root-child seat's key against the child, T20r when no keyed child seat of
/// a root matches, else T20c per failing seat.
pub fn signer_check(
    roots: &[RootRun],
    map: &[u8],
    hot_seat: Option<u8>,
    keys: &[Option<KeyInput>],
    roles: &[RoleDecl],
    seeds: &BTreeSet<u8>,
    network: Network,
) -> Result<(), Failure> {
    let net = network.to_string();
    let b = base(coin(network));
    let key_of = |i: u8| keys.get(usize::from(i)).and_then(Option::as_ref);
    let has_key = |i: u8| key_of(i).is_some();
    let seats_of = |r: &RootRun| -> Vec<u8> {
        expected_seats(roots, r.n, map, hot_seat, &has_key, roles, seeds)
    };
    for r in roots.iter().filter(|r| !r.record) {
        let seats = seats_of(r);
        let ok: BTreeMap<u8, bool> = seats
            .iter()
            .map(|&i| {
                (
                    i,
                    key_of(i).is_some_and(|k| r.child_key_is(map[usize::from(i)], k, network)),
                )
            })
            .collect();
        let failing: Vec<u8> = seats.iter().copied().filter(|i| !ok[i]).collect();
        if failing.is_empty() {
            continue;
        }
        // The fact line of a failing seat whose key is another child's.
        let fact = |i: u8| -> Option<String> {
            let k = key_of(i)?;
            let l = map[usize::from(i)];
            let m = r
                .children
                .iter()
                .filter(|c| c.letter != l)
                .find(|c| {
                    c.seed
                        .as_ref()
                        .is_some_and(|sd| derives(sd, k, network) && fp_agrees(sd, k))
                })?
                .letter;
            let at = (0..map.len())
                .filter_map(|x| u8::try_from(x).ok())
                .find(|&x| Some(x) != hot_seat && map[usize::from(x)] == m)?;
            let at_path = key_of(at).map(|k| show_path(&k.path))?;
            Some(text::t20_fact_line(
                i,
                r.n,
                letter_char(m),
                &show_path(&k.path),
                letter_char(l),
                &who(roles, l),
                at,
                &at_path,
                &who(roles, m),
            ))
        };
        match seats.iter().copied().find(|i| ok[i]) {
            None => {
                let facts: Vec<String> = failing.iter().filter_map(|&i| fact(i)).collect();
                return Err(Failure::invalid(text::t20r(
                    r.n,
                    &failing,
                    &failing
                        .iter()
                        .map(|&i| letter_char(map[usize::from(i)]))
                        .collect::<Vec<_>>(),
                    &r.fp.to_string(),
                    &net,
                    b,
                    &facts,
                )));
            }
            Some(j) => {
                let lines: Vec<String> = failing
                    .iter()
                    .map(|&i| {
                        text::t20c(
                            i,
                            letter_char(map[usize::from(i)]),
                            r.n,
                            &key_of(i).map(|k| show_path(&k.path)).unwrap_or_default(),
                            j,
                            letter_char(map[usize::from(j)]),
                            &r.fp.to_string(),
                            &net,
                            b,
                            fact(i).as_deref(),
                        )
                    })
                    .collect();
                return Err(Failure::invalid(lines.join("\n")));
            }
        }
    }
    Ok(())
}

/// G5, G6 and G11 (spec 4.3 item 6): a co-signer's seat made by a root is
/// refused unless `accept`; an executor's seat warns. A letter on several
/// seats is named once, at its last seat (the co-signer-seat warning's seat);
/// the lowest such seat is refused first.
pub fn grown_guards(
    roots: &[RootRun],
    map: &[u8],
    roles: &[RoleDecl],
    accept: bool,
    io: &mut dyn Io,
) -> Result<(), Failure> {
    let mut cosigner_seen = false;
    let mut seats: Vec<(u8, usize)> = roots
        .iter()
        .flat_map(|r| r.made.iter().map(move |&i| (i, r.n)))
        .collect();
    seats.sort_unstable();
    for (k, &(i, n)) in seats.iter().enumerate() {
        let l = map[usize::from(i)];
        // A letter on several seats: only its last seat (spec 4.3 item 6).
        if seats[k + 1..]
            .iter()
            .any(|&(j, _)| map[usize::from(j)] == l)
        {
            continue;
        }
        if let Some(role) = roles
            .iter()
            .find(|x| x.role == Role::Cosigner && x.lists_letter(l))
        {
            cosigner_seen = true;
            if !accept {
                // A guardrail `--accept-grown-cosigner` lifts: 8 (errata E105).
                return Err(Failure::refused(text::g5_refusal(
                    i,
                    letter_char(l),
                    &role.name,
                    n,
                )));
            }
            io.stderr_line(&text::g5_override_warning(&role.name, i, n));
        }
        if let Some(role) = roles
            .iter()
            .find(|x| x.role == Role::Executor && x.lists_letter(l))
        {
            io.stderr_line(&text::g6_warning(&role.name, i, letter_char(l), n));
        }
    }
    if accept && !cosigner_seen {
        return Err(Failure::invalid(text::G11_TEXT));
    }
    Ok(())
}

/// G10b (spec 3.3): once per letter-A seed a `creator` role lists, never the
/// hot seat; `"seed <n>"` counts the letter-A seeds as master's letter-A line.
pub fn g10b_lines(map: &[u8], hot_seat: Option<u8>, roles: &[RoleDecl]) -> Vec<String> {
    let creator_lists_a = roles
        .iter()
        .any(|x| x.role == Role::Creator && x.lists_letter(0));
    let mut out = Vec::new();
    let mut ordinal = 0;
    for (i, l) in map.iter().enumerate() {
        let Ok(i) = u8::try_from(i) else { continue };
        if *l == 0 && Some(i) != hot_seat {
            ordinal += 1;
            if creator_lists_a {
                out.push(text::g10b_warning(ordinal, i));
            }
        }
    }
    out
}

/// The seats a root made, with their root and letter (spec 4.3 item 9: the
/// root-made seats).
pub fn seat_children(roots: &[RootRun], map: &[u8]) -> BTreeMap<u8, (usize, char)> {
    let mut out = BTreeMap::new();
    for r in roots {
        for i in &r.made {
            if let Some(l) = map.get(usize::from(*i)) {
                out.insert(*i, (r.n, letter_char(*l)));
            }
        }
    }
    out
}

/// The letters the roots made (the root-made letters).
pub fn root_made(roots: &[RootRun]) -> BTreeSet<u8> {
    roots.iter().flat_map(|r| r.made_letters.clone()).collect()
}

/// The roots' children, as seeds, joined to the given seeds (a child whose
/// own words were given in `--seeds` is that seed): "a root's children enter
/// the seed set before it is computed" (spec §7 `create`).
pub fn join_seed_set(roots: &[RootRun], seeds: Option<SeedSet>) -> SeedSet {
    let mut set = seeds.unwrap_or_else(|| SeedSet {
        seeds: Vec::new(),
        prints: Zeroizing::new(Vec::new()),
    });
    for r in roots.iter().filter(|r| !r.record) {
        for c in r
            .children
            .iter()
            .filter(|c| r.made_letters.contains(&c.letter))
        {
            let Some(seed) = &c.seed else { continue };
            if !set.seeds.iter().any(|s| s.same_seed(seed)) {
                set.seeds.push(seed.clone());
            }
        }
    }
    set
}

/// A seed set without the root children (the given seeds and the hot
/// child): what the kits and the seed prints read, so no child's word 1 is
/// printed.
pub fn without_children(set: &SeedSet) -> Option<SeedSet> {
    let seeds: Vec<Seed> = set
        .seeds
        .iter()
        .filter(|s| s.child_of().is_some() || !s.positions().is_empty())
        .cloned()
        .collect();
    (!seeds.is_empty()).then(|| SeedSet {
        seeds,
        prints: Zeroizing::new(Vec::new()),
    })
}

/// One shape of the card for the report's root lines: its evaluator and
/// each own `@j`'s card seat.
pub struct ShapeView<'a> {
    pub ev: &'a Evaluator,
    pub mapping: Vec<u8>,
}

/// The delay a path's locks give ("52,560 blocks (328 to 402 days)").
fn delay_text(p: &Path) -> String {
    let v: Vec<String> = p
        .locks
        .iter()
        .map(|l| match l.kind {
            LockKind::Blocks => mr_codec::hot::blocks_wait_text(i128::from(l.value)),
            LockKind::Seconds => format!("{} seconds", l.value * 512),
            LockKind::Height => format!("height {}", l.value),
            LockKind::Time => format!("time {}", l.value),
        })
        .collect();
    v.join(" and ")
}

/// The report's seats lines (spec §7 `create` *Root mode: report*, build
/// readings of fold I, item (8)): for each root in order, the card seats it
/// makes, ascending; on a K ≥ 2 card one line per shape in which it makes a
/// seat, in shape order, each starting `"shape <k>: "`.
fn seats_lines(
    roots: &[RootRun],
    shapes: &[ShapeView],
    g1: &dyn Fn(&RootRun) -> Vec<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for r in roots {
        // G1, right before this root's "makes seats" lines (4.3 item 8).
        out.extend(g1(r));
        let made: BTreeSet<u8> = r.made.clone();
        for (k, sh) in shapes.iter().enumerate() {
            let seats: BTreeSet<u8> = sh
                .mapping
                .iter()
                .copied()
                .filter(|c| made.contains(c))
                .collect();
            if seats.is_empty() {
                continue;
            }
            let prefix = if shapes.len() > 1 {
                format!("shape {k}: ")
            } else {
                String::new()
            };
            let noun = if seats.len() == 1 { "seat" } else { "seats" };
            let list: Vec<String> = seats.iter().map(|c| format!("@{c}")).collect();
            out.push(format!(
                "{prefix}root {} makes {noun} {}",
                r.n,
                and_list(&list)
            ));
        }
    }
    out
}

/// The report's root lines that precede the kits (spec §7 `create` *Root
/// mode: report*): the seats lines, the "on no signer" line, the letter-A
/// lines, per root which shapes its children spend at once and which paths
/// it spends after a delay, the one-root line and "has now made letters".
#[allow(clippy::too_many_arguments)]
pub fn report_lines(
    roots: &[RootRun],
    map: &[u8],
    hot_seat: Option<u8>,
    hot_parent: Option<u8>,
    roles: &[RoleDecl],
    shapes: &[ShapeView],
    seeds: &BTreeSet<u8>,
    network: Network,
) -> Result<Vec<String>, Failure> {
    // G1: a root-made seat that is not an expected seat of its root.
    let g1 = |r: &RootRun| -> Vec<String> {
        let expected = expected_seats(
            roots,
            r.n,
            map,
            hot_seat,
            &|s| r.made.contains(&s),
            roles,
            seeds,
        );
        r.made
            .iter()
            .filter(|i| !expected.contains(i))
            .filter_map(|&i| {
                let l = map[usize::from(i)];
                let c = r.child(l)?;
                Some(text::g1_line(i, letter_char(l), r.n, c.index))
            })
            .collect()
    };
    // The seats lines: one block, immediately before the first "on no
    // signer" line.
    let mut out = seats_lines(roots, shapes, &g1);
    for r in roots {
        out.push(text::root_on_no_signer(r.n));
    }
    // Another letter-A seed is not refused, but its plate is told by its
    // label.
    let mut ordinal = 0;
    for (i, l) in map.iter().enumerate() {
        let Ok(i) = u8::try_from(i) else { continue };
        if *l == 0 && Some(i) != hot_seat {
            ordinal += 1;
            for r in roots {
                out.push(text::letter_a_like_root(ordinal, i, r.n));
            }
        }
    }
    let heir_letters: BTreeSet<u8> = (0..16u8)
        .filter(|&l| {
            roles
                .iter()
                .any(|x| x.role.is_heir_kind() && x.lists_letter(l))
        })
        .collect();
    for r in roots {
        // The card seats this root made.
        let mut seats: BTreeSet<u8> = r.made.clone();
        if let (Some(h), Some(p)) = (hot_seat, hot_parent) {
            if r.made_letters.contains(&p) {
                seats.insert(h);
            }
        }
        let mut at_once: Vec<usize> = Vec::new();
        let mut after: Vec<String> = Vec::new();
        for (k, sh) in shapes.iter().enumerate() {
            let local: BTreeSet<u8> = sh
                .mapping
                .iter()
                .enumerate()
                .filter(|(_, c)| seats.contains(c))
                .filter_map(|(j, _)| u8::try_from(j).ok())
                .collect();
            let mut once = false;
            for p in sh.ev.member_paths(0, 0)? {
                if sh.ev.min_signers_within(0, &p, &local)?.is_none() {
                    continue;
                }
                if p.locks.is_empty() {
                    once = true;
                    continue;
                }
                let cards: Vec<u8> = p
                    .keys
                    .iter()
                    .filter_map(|j| sh.mapping.get(usize::from(*j)).copied())
                    .collect();
                let heir = !cards.is_empty()
                    && cards.iter().all(|c| {
                        map.get(usize::from(*c))
                            .is_some_and(|l| heir_letters.contains(l))
                    });
                let name = if heir {
                    "heir path".to_owned()
                } else {
                    format!(
                        "path of {}",
                        cards
                            .iter()
                            .map(|c| format!("@{c}"))
                            .collect::<Vec<_>>()
                            .join(" + ")
                    )
                };
                let line = format!(
                    "after {}, root {} alone spends shape {k}'s {name}",
                    delay_text(&p),
                    r.n
                );
                if !after.contains(&line) {
                    after.push(line);
                }
            }
            if once {
                at_once.push(k);
            }
        }
        if !at_once.is_empty() {
            let which = match at_once[..] {
                [k] => format!("shape {k}"),
                _ => format!("shapes {}", and_list(&at_once)),
            };
            out.push(format!(
                "root {}'s children alone spend {which} at once",
                r.n
            ));
        }
        out.extend(after);
    }
    // With one root: every seed of the creator's comes from it.
    if let [r] = roots {
        let creator_all = roles.iter().filter(|x| x.role == Role::Creator).all(|x| {
            (0..16u8)
                .filter(|l| x.lists_letter(*l))
                .all(|l| r.made_letters.contains(&l))
        });
        if creator_all {
            out.push(text::one_root_line(r.n));
        }
    }
    for r in roots {
        let ls: Vec<u8> = r.made_letters.iter().copied().collect();
        out.push(format!(
            "root {} has now made letters {}; it makes no other card",
            r.n,
            and_list(&ls.iter().map(|l| letter_char(*l)).collect::<Vec<_>>())
        ));
        // AT26 (spec §5e *`--root-first-card`*, "Printed back").
        out.push(mr_codec::chain_text::at26(r.n, &network.to_string()));
    }
    Ok(out)
}

/// The passphrase line, once per root (spec §5c *Root mode*), printed in
/// every `--root` run.
pub fn passphrase_lines(roots: &[RootRun]) -> Vec<String> {
    roots
        .iter()
        .map(|r| text::root_passphrase_line(r.n))
        .collect()
}

/// The plate lines of the seeds a root made (spec §5c *Root mode*): "kit
/// \<name>, ms1 plate of \<L>: engrave this ms1 string: \<string>" for an
/// heir's child's plate and the hot child's (its parent a root child); the
/// creator's kit holds none of her root-made letters. **Secret**: for the
/// seed-print channel.
pub fn plate_lines(
    roots: &[RootRun],
    kits: &Kits,
    hot_child: Option<&Seed>,
) -> Result<Zeroizing<Vec<String>>, Failure> {
    let mut out = Zeroizing::new(Vec::new());
    for kit in &kits.kits {
        for p in &kit.ms1 {
            let string = match p {
                Ms1Plate::Seed(s) if kit.role != Role::Creator => {
                    let Some(c) = roots.iter().find_map(|r| {
                        r.child(s.letter)
                            .filter(|_| r.made_letters.contains(&s.letter))
                    }) else {
                        continue;
                    };
                    let Some(seed) = &c.seed else { continue };
                    let e = words_entropy(&seed.words_text())
                        .ok_or_else(|| Failure::invalid("a root child's words are not a phrase"))?;
                    Zeroizing::new(entropy_plate_string(&e)?)
                }
                Ms1Plate::HotChild { parent, .. }
                    if roots.iter().any(|r| r.made_letters.contains(parent)) =>
                {
                    let Some(h) = hot_child else { continue };
                    let e = words_entropy(&h.words_text()).ok_or_else(|| {
                        Failure::invalid("the hot child's words are not a phrase")
                    })?;
                    Zeroizing::new(entropy_plate_string(&e)?)
                }
                _ => continue,
            };
            out.push(text::root_made_plate_line(
                &kit.label,
                letter_char(p.letter()),
                &string,
            ));
        }
    }
    Ok(out)
}

/// Whether this `--root` run prints the words of the seed of letter
/// `letter` (a root's child: spec §5c *Root mode*), so that an heir seat of
/// that letter gets the day-0 heir plate check of [`checklist_lines`].
/// Section K's later-card heir plate check (spec §5e *The heir plate check
/// on a later card*) skips exactly these seats on a new-root successor: "A
/// new-root successor prints, for each heir seat whose words it printed,
/// today's line with \<chain cards\> added, in today's place, in place of
/// this line".
pub fn prints_words(roots: &[RootRun], letter: u8) -> bool {
    roots.iter().any(|r| r.made_letters.contains(&letter))
}

/// The root-mode lines of the closing checklist that follow §6's lines
/// (spec §7 `create` *Root mode: day-0 checks*): for every heir seat whose
/// words this run printed, the words prefix, the heir plate check and its
/// re-run branch; then T8 once per root, in command-line order. `chain` is
/// [`super::chainrun::chain_strings`]: on a new-root successor the heir
/// plate check ends with \<chain cards\> (spec §5e *It is that root's first
/// card*); empty on a first card, today's line exactly.
pub fn checklist_lines(
    roots: &[RootRun],
    kits: &Kits,
    network: Network,
    set_id: &str,
    chain: &[Vec<String>],
    record: Option<&RecordFile>,
) -> Vec<String> {
    let net = network.to_string();
    let mut out = Vec::new();
    for kit in kits.kits.iter().filter(|k| k.role.is_heir_kind()) {
        let words_printed = kit
            .ms1
            .iter()
            .any(|p| matches!(p, Ms1Plate::Seed(s) if prints_words(roots, s.letter)));
        if words_printed {
            out.push(mr_codec::error::WORDS_PREFIX.to_owned());
            out.push(mr_codec::error::heir_plate_check_chain(
                &kit.label, &net, set_id, chain,
            ));
            // The re-run branch tells a heir to engrave a plate again from a
            // string `create` printed: a record run prints none (§14.6, K43).
            if record.is_none() {
                out.push(mr_codec::error::heir_plate_rerun(&kit.label));
            }
        }
    }
    for r in roots {
        match record {
            // `verified yes`: the session checked the plate from the steel,
            // so K41 is not printed; `verified no`: ST-RR-07 in its place.
            Some(f) => {
                if !f.hb.roots.get(r.n - 1).is_some_and(|x| x.verified) {
                    out.push(mr_codec::error::rr_not_verified(r.n));
                }
            }
            None => out.push(mr_codec::error::t8_line(
                r.n,
                &net,
                &mr_codec::chain_text::letters_csv(
                    &r.made_letters.iter().copied().collect::<Vec<_>>(),
                ),
            )),
        }
    }
    out
}

/// Each root's plate line (spec §5c *Root mode*), printed once the run has
/// passed every check. **Secret**: for the seed-print channel.
pub fn root_plate_lines(roots: &[RootRun]) -> Result<Zeroizing<Vec<String>>, Failure> {
    let mut out = Zeroizing::new(Vec::new());
    for r in roots {
        let string = Zeroizing::new(mr_codec::root::root_plate_string(&r.entropy)?);
        out.push(text::root_plate_line(r.n, &string));
    }
    Ok(out)
}

/// A hand-back read for a `--root-record` run: its path as given, the
/// parsed file and the line numbers of §14.2's refusals.
pub struct RecordFile {
    /// The supplied path. Diagnostics identify named files without printing it.
    pub path: String,
    /// The parsed I2 file.
    pub hb: HandBack,
}

impl RecordFile {
    /// The `child <L>` line of letter `letter` in some root: its root's
    /// number (by position), first in file order.
    pub fn child_root(&self, letter: char) -> Option<usize> {
        self.hb
            .roots
            .iter()
            .position(|r| r.children.iter().any(|c| c.letter == letter))
            .map(|k| k + 1)
    }

    /// Key `letter`'s block.
    fn key(&self, letter: char) -> Option<&handback::Key> {
        self.hb.keys.iter().find(|k| k.letter == letter)
    }

    /// Whether key `letter`'s block holds a `record @<seat>` line.
    pub fn has_record(&self, letter: char, seat: u32) -> bool {
        self.key(letter)
            .is_some_and(|k| k.records.iter().any(|r| r.seat == seat))
    }
}

/// Reads the hand-back (spec §14.2): ST-RR-01 (cannot read), ST-RR-02 (does
/// not parse), ST-RR-03 (another network), ST-RR-04 (no root), ST-RR-05
/// (does not hold together), in this order, exits 32, 2, 8, 2 and 2 respectively.
fn read_record(path: &std::path::Path, network: Network) -> Result<RecordFile, Failure> {
    let shown = path.display().to_string();
    let bytes = if shown == "-" {
        crate::app::common::stdin_bytes(None)
    } else {
        std::fs::read(path)
    }
    .map_err(|e| Failure::io(text::rr_cannot_read(&shown, &e.to_string())))?;
    if shown == "-" {
        // Stdin is read to its end (FIX stdio contract D5).
        crate::app::common::note_stdin_whole_text("`--root-record`");
    }
    let (hb, lines) = handback::parse_with_lines(&bytes)
        .map_err(|e| Failure::invalid(text::rr_does_not_parse(&shown, e.line, &e.reason)))?;
    if hb.network != network.to_string() {
        return Err(Failure::refused(text::rr_wrong_network(
            &shown,
            &hb.network,
            &network.to_string(),
        )));
    }
    if hb.roots.is_empty() {
        return Err(Failure::invalid(text::rr_no_root(&shown)));
    }
    if let Some((line, _, what)) = together(&hb, &lines) {
        return Err(Failure::invalid(text::rr_not_together(&shown, line, &what)));
    }
    Ok(RecordFile { path: shown, hb })
}

/// §14.2's six items: the refusal on the earliest line, the lowest-numbered
/// item on a tie, as `(line, item, <what>)`.
fn together(hb: &HandBack, lines: &handback::Lines) -> Option<(usize, u8, String)> {
    let mut found: Vec<(usize, u8, String)> = Vec::new();
    let mut first_child: BTreeMap<char, usize> = BTreeMap::new();
    for (k, root) in hb.roots.iter().enumerate() {
        let r = k + 1;
        let l = &lines.roots[k];
        // 1. a listed letter with no child line.
        if let Some(missing) = root
            .letters
            .iter()
            .find(|c| !root.children.iter().any(|ch| ch.letter == **c))
        {
            found.push((
                l.letters,
                1,
                format!("root {r} lists letter {missing}, but has no child {missing} line"),
            ));
        }
        for (ch, &line) in root.children.iter().zip(&l.children) {
            // 2. a child line the letters do not list (`letters none` excepted).
            if !root.letters.is_empty() && !root.letters.contains(&ch.letter) {
                found.push((
                    line,
                    2,
                    format!(
                        "root {r} has a child {0} line, but its letters do not list {0}",
                        ch.letter
                    ),
                ));
            }
            // 4. a child line whose letter has no key block; 5. a key whose
            // fingerprint is not the child's.
            match hb.keys.iter().position(|x| x.letter == ch.letter) {
                None => found.push((
                    line,
                    4,
                    format!("child {0} of root {r} has no key {0} block", ch.letter),
                )),
                Some(kx) if hb.keys[kx].fingerprint.ne(&ch.fingerprint) => found.push((
                    lines.keys[kx].fingerprint,
                    5,
                    format!(
                        "key {0}'s fingerprint {1} is not that of root {r}'s child {0}, {2}",
                        ch.letter, hb.keys[kx].fingerprint, ch.fingerprint
                    ),
                )),
                Some(_) => {}
            }
            // 6. two child lines of one letter: the second one's line.
            match first_child.get(&ch.letter) {
                Some(&first) => found.push((
                    line,
                    6,
                    format!(
                        "letter {} has a child line in root {first} and in root {r}",
                        ch.letter
                    ),
                )),
                None => {
                    first_child.insert(ch.letter, r);
                }
            }
        }
        // 3. `letters none` and no child line.
        if root.letters.is_empty() && root.children.is_empty() {
            found.push((
                l.root,
                3,
                format!("root {r} (letters none) has no child line"),
            ));
        }
    }
    found
        .into_iter()
        .min_by_key(|(line, item, _)| (*line, *item))
}

/// The record roots (spec §14.3), numbered by position: T24's warning per
/// root when `--root-label-set-id` is given, in root order, where K30 prints
/// it. No prompt, no root fingerprint line, no entropy.
pub fn record_roots(
    file: &RecordFile,
    a: &CreateRequest,
    io: &mut dyn Io,
) -> Result<Vec<RootRun>, Failure> {
    let mut out = Vec::with_capacity(file.hb.roots.len());
    for (k, root) in file.hb.roots.iter().enumerate() {
        let n = k + 1;
        let letter_no = |c: char| c as u8 - b'A';
        let mask = root
            .letters
            .iter()
            .fold(0u16, |m, c| m | (1 << (15 - letter_no(*c))));
        let mut children = Vec::with_capacity(root.children.len());
        for c in &root.children {
            let fp = c.fingerprint.parse::<Fingerprint>().map_err(|_| {
                Failure::invalid("a hand-back's child fingerprint is not 8 hex digits")
            })?;
            children.push(Child {
                letter: letter_no(c.letter),
                index: c.index,
                seed: None,
                fp,
            });
        }
        if a.root_label_set_id {
            io.stderr_line(&text::t24_label_warning(n));
        }
        out.push(RootRun {
            n,
            entropy: Zeroizing::new([0; 32]),
            mask,
            pass: Zeroizing::new(String::new()),
            fp: Fingerprint::from([0; 4]),
            children,
            made: BTreeSet::new(),
            made_letters: BTreeSet::new(),
            record: true,
        });
    }
    Ok(out)
}

/// The record check (spec §14.5), in place of T20r / T20c: on every non-hot
/// seat with a key whose letter has a `child` line in some root, except the
/// seats the expected-seat exclusions leave out (but a seat the seat to root
/// map gave to a root, unless its letter is a `--seeds` seed's), in ascending
/// seat order, the
/// key given equals key `<L>`'s `record @<j>` (fingerprint, path, xpub). The
/// first seat that fails is ST-RR-06, exit 1. `typed` gives a stored seat's
/// typed number `@<j>`.
#[allow(clippy::too_many_arguments)]
pub fn record_check(
    file: &RecordFile,
    roots: &[RootRun],
    map: &[u8],
    hot_seat: Option<u8>,
    keys: &[Option<KeyInput>],
    typed: &dyn Fn(u8) -> u32,
    roles: &[RoleDecl],
    seeds: &BTreeSet<u8>,
) -> Result<(), Failure> {
    // Ascending typed numbering (§14.5); the texts name the stored seat, as
    // every library text does, and the print layer adds "(typed @j)".
    let mut order: Vec<u8> = (0..map.len())
        .filter_map(|x| u8::try_from(x).ok())
        .collect();
    order.sort_by_key(|&i| typed(i));
    for i in order {
        let l = map[usize::from(i)];
        if Some(i) == hot_seat || !(1..=15).contains(&l) {
            continue;
        }
        if excluded(l, roles, seeds)
            && (seeds.contains(&l) || !roots.iter().any(|r| r.made.contains(&i)))
        {
            continue;
        }
        let Some(key) = keys.get(usize::from(i)).and_then(Option::as_ref) else {
            continue;
        };
        let Some(root) = roots.iter().find(|r| r.child(l).is_some()) else {
            continue;
        };
        let (j, letter) = (typed(i), letter_char(l));
        let fail = |why: &str| {
            Failure::no(text::rr_record_check(
                &file.path,
                u32::from(i),
                letter,
                root.n,
                why,
            ))
        };
        let Some(rec) = file
            .key(letter)
            .and_then(|k| k.records.iter().find(|r| r.seat == j))
        else {
            return Err(fail(&format!(
                "key {letter}'s block in the hand-back has no record for seat @{i}"
            )));
        };
        let given = key
            .fingerprint
            .map_or_else(|| "00000000".to_owned(), |f| f.to_string());
        if given != rec.fingerprint {
            return Err(fail(&format!(
                "its fingerprint is {given}; the hand-back's is {}",
                rec.fingerprint
            )));
        }
        let same_path = format!("m/{}", rec.path)
            .parse::<bitcoin::bip32::DerivationPath>()
            .is_ok_and(|p| p == key.path);
        let same_xpub = rec.xpub.parse::<bitcoin::bip32::Xpub>().is_ok_and(|x| {
            x.public_key == key.xpub.public_key && x.chain_code == key.xpub.chain_code
        });
        if !(same_path && same_xpub) {
            return Err(fail(
                "the fingerprints match, but the path or the xpub differs",
            ));
        }
    }
    Ok(())
}

/// ST-RR-19 (spec §14.4): a hot search (`--hot-child <L>:<len>` without
/// `--hot-record`) whose parent letter has a `child` line is refused, after
/// the record check.
pub fn hot_search_check(file: &RecordFile, a: &CreateRequest) -> Result<(), Failure> {
    if !a.hot_record.is_empty() {
        return Ok(());
    }
    let Some(letter) = a
        .hot_child
        .as_deref()
        .and_then(|h| h.chars().next())
        .map(|c| c.to_ascii_uppercase())
    else {
        return Ok(());
    };
    match file.child_root(letter) {
        Some(root) => Err(Failure::invalid(text::rr_hot_search_refused(
            &file.path, letter, root,
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mr_codec::eval::EpochAxis;
    use mr_codec::template::{Keys, parse_template};

    #[test]
    fn both_plate_line_builders_return_wiping_owners() {
        type Lines = Result<Zeroizing<Vec<String>>, Failure>;
        let _root: fn(&[RootRun]) -> Lines = root_plate_lines;
        let _kit: fn(&[RootRun], &Kits, Option<&Seed>) -> Lines = plate_lines;
    }

    #[test]
    fn seats_lines_skip_hot_seat() {
        // Spec §5c *Root mode*: "A seat is a root child iff it is not the
        // hot seat and its letter is in a root's mask". `create` cannot give
        // the hot seat a letter a root's mask lists (T11m), so the filter is
        // pinned here: root 1's mask lists B, C and D, the hot seat @2 holds
        // C, and the seats lines name @0 and @1 only.
        let t = parse_template("wsh(multi(2,@0,@1,@2))", Keys::Synthetic, Network::Testnet)
            .expect("template");
        let ev = Evaluator::new(&t.descriptor, EpochAxis::none(), Vec::new()).expect("evaluator");
        let root = RootRun {
            n: 1,
            entropy: Zeroizing::new([0; 32]),
            mask: (1 << 14) | (1 << 13) | (1 << 12),
            pass: Zeroizing::new(String::new()),
            fp: Fingerprint::from([0; 4]),
            children: Vec::new(),
            made: BTreeSet::from([0, 1]),
            made_letters: BTreeSet::from([1, 3]),
            record: false,
        };
        let shapes = [ShapeView {
            ev: &ev,
            mapping: vec![0, 1, 2],
        }];
        assert_eq!(
            seats_lines(&[root], &shapes, &|_| Vec::new()),
            ["root 1 makes seats @0 and @1"]
        );
    }

    #[test]
    fn expected_seats_are_keyed_non_hot_seats() {
        // Spec section 2, "Expected seat of root n": "a non-hot keyed seat
        // whose letter root n's plate names". Root 1's plate names B, C and
        // D; the seats are @0 (B, keyed), @1 (C, no key: a successor's
        // unused seat takes none) and @2 (D, the hot seat; `has_key` is true
        // for it here to pin the hot filter alone). Only @0 is expected.
        let role = |name: &str, role: Role, letters: &[u8]| RoleDecl {
            name: name.to_owned(),
            role,
            listed: letters
                .iter()
                .map(|&l| mr_codec::kits::Listed::Seed(mr_codec::kits::SeedRef::letter(l)))
                .collect(),
        };
        let roles = [role("alice", Role::Creator, &[1, 2, 3])];
        let root = RootRun {
            n: 1,
            entropy: Zeroizing::new([0; 32]),
            mask: (1 << 14) | (1 << 13) | (1 << 12),
            pass: Zeroizing::new(String::new()),
            fp: Fingerprint::from([0; 4]),
            children: Vec::new(),
            made: BTreeSet::new(),
            made_letters: BTreeSet::new(),
            record: false,
        };
        let keyed = |i: u8| i != 1;
        assert_eq!(
            expected_seats(
                &[root],
                1,
                &[1, 2, 3],
                Some(2),
                &keyed,
                &roles,
                &BTreeSet::new()
            ),
            [0]
        );
    }
}

/// FIX stdio contract D5, review I-1: `--root-record -` notes that stdin was
/// read to its end. One test per nextest process (first-wins `OnceLock`); a
/// terminal stdin notes nothing, so the test skips there.
#[cfg(test)]
mod record_stdin_whole_text {
    use super::*;

    #[test]
    fn d5_root_record_dash_notes_whole_text() {
        use std::io::IsTerminal;
        crate::app::common::clear_noted_here();
        if std::io::stdin().is_terminal() {
            // Terminal stdin: nothing to assert (nextest and CI give a null stdin, so the assert always runs there).
            return;
        }
        let _ = read_record(std::path::Path::new("-"), Network::Testnet);
        assert_eq!(
            crate::app::common::noted_here().as_deref(),
            Some("`--root-record`")
        );
    }
}
