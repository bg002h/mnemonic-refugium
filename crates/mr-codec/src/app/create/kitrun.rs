//! `create`'s bundle list and kits (spec §3 "Bundle list", §5c "Kits by
//! role", "Extra plates"): the `--bundle-account` entries and their prints,
//! the kits the library builds from `--role`, and the extra plates' `mk
//! encode` commands.

use std::collections::BTreeSet;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use mr_codec::header::letter_char;
use mr_codec::header::{AccountSeed, BundleEntry, MAX_BUNDLE_ENTRIES, Purpose, VARINT_MAX};
use mr_codec::kits::{self, Kits};
use mr_codec::plates;
use mr_codec::seeds::{SeedLanguage, SeedSet};
use zeroize::Zeroizing;

use super::Numbering;
use crate::api::typed as tv;
use crate::app::common::{Failure, Report};

/// Spec §7 `create`: printed beside the bundle list.
pub const BUNDLE_PERMANENT: &str = "this list can never change for this set: list now every card and account you expect to hold, and name older cards from each newer card";

/// Spec §4: printed on every run (without the clause for a run that minted
/// no extra plate).
pub fn keep_old_extra_plates(minted: bool) -> String {
    let mut s = "if this set replaces another, keep the old set's extra plates, if it minted any, at their places until `mr export` on the old card finds nothing".to_owned();
    if minted {
        s.push_str(
            "; store this set's at the places printed for each, which may differ from the old set's",
        );
    }
    s
}

/// The `k`-th `--bundle-account <seed>:<purpose>:<n>`: a letter or
/// `held`. A refusal names the value by its position (errata E47).
pub fn parse_account(k: usize, text: &str) -> Result<BundleEntry, Failure> {
    let bad = || {
        Failure::invalid(format!(
            "{}: expected SEED:PURPOSE:N, SEED a letter A … P or `held`, PURPOSE 44, 49, 84 or 86, N an account number",
            crate::app::common::nth("--bundle-account", k)
        ))
    };
    let parts: Vec<&str> = text.trim().split(':').collect();
    let [seed, purpose, n] = parts[..] else {
        return Err(bad());
    };
    let seed = if seed.eq_ignore_ascii_case("held") {
        AccountSeed::Held
    } else {
        let mut cs = seed.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) if c.is_ascii_alphabetic() && c.to_ascii_uppercase() <= 'P' => {
                AccountSeed::Letter {
                    letter: c.to_ascii_uppercase() as u8 - b'A',
                    child: None,
                }
            }
            _ => return Err(bad()),
        }
    };
    let purpose = match purpose {
        "44" => Purpose::Bip44,
        "49" => Purpose::Bip49,
        "84" => Purpose::Bip84,
        "86" => Purpose::Bip86,
        _ => return Err(bad()),
    };
    let account: u32 = n.parse().map_err(|_| bad())?;
    if account > VARINT_MAX {
        return Err(bad());
    }
    Ok(BundleEntry::Account {
        seed,
        purpose,
        account,
    })
}

/// A `--bundle-account` value as it parsed: `<seed>:<purpose>:<n>`, the
/// seed's letter in capitals (a public value, errata E47).
pub fn account_text(e: &BundleEntry) -> String {
    match e {
        BundleEntry::Account {
            seed,
            purpose,
            account,
        } => {
            let seed = match seed {
                AccountSeed::Held => "held".to_owned(),
                AccountSeed::Letter { letter, .. } => letter_char(*letter).to_string(),
            };
            let p = match purpose {
                Purpose::Bip44 => 44,
                Purpose::Bip49 => 49,
                Purpose::Bip84 => 84,
                Purpose::Bip86 => 86,
            };
            format!("{seed}:{p}:{account}")
        }
        other => kits::entry_text(other),
    }
}

/// Merges entries given twice and refuses more than 16, the hot child's
/// counted (spec §7 `create`, r38 M-4). Returns the entries and one note
/// per merged flag ("… is given twice: listed once"), which the report
/// prints with the bundle list, after every refusal (review M13a r2
/// r2-n-2). An entry in `uncounted` (`upgrade`: an md1 that may be the
/// one being upgraded, set aside later) is kept but not counted here;
/// [`check_count`] counts the list again once it is decided (review M13b
/// r2 m-1).
pub fn merge(
    given: Vec<(String, BundleEntry)>,
    hot_child: bool,
    uncounted: &[BundleEntry],
) -> Result<(Vec<BundleEntry>, Vec<String>), Failure> {
    let mut out: Vec<BundleEntry> = Vec::new();
    let mut notes = Vec::new();
    let mut said = BTreeSet::new();
    for (flag, e) in given {
        if out.contains(&e) {
            if said.insert(flag.clone()) {
                notes.push(format!("{flag} is given twice: listed once"));
            }
            continue;
        }
        out.push(e);
    }
    check_count(
        out.iter().filter(|e| !uncounted.contains(e)).count(),
        hot_child,
    )?;
    Ok((out, notes))
}

/// Refuses a bundle list of more than 16 entries: `entries` besides the
/// hot child's, which `hot_child` adds (spec §7 `create`, r38 M-4).
pub fn check_count(entries: usize, hot_child: bool) -> Result<(), Failure> {
    let n = entries + usize::from(hot_child);
    if n > MAX_BUNDLE_ENTRIES {
        return Err(Failure::invalid(format!(
            "the bundle list holds at most 16 entries: {n} given{}",
            if hot_child {
                ", the hot child's included"
            } else {
                ""
            }
        )));
    }
    Ok(())
}

/// The prints beside each entry (spec §3, §7 `create`), the seatless-letter
/// rule, and the permanence line.
pub fn bundle_lines(
    entries: &[BundleEntry],
    seat_letters: &[u8],
    hot_parent: Option<u8>,
) -> Vec<String> {
    if entries.is_empty() {
        return Vec::new();
    }
    let mut out = vec![format!(
        "bundle list: {} {}",
        entries.len(),
        if entries.len() == 1 {
            "entry"
        } else {
            "entries"
        }
    )];
    let used: BTreeSet<u8> = seat_letters.iter().copied().collect();
    // The caveat that a non-child entry covers its seed only is printed in
    // full once per seed (and once for `held`); the seed's later entries
    // point back (errata E52 R2-44).
    let mut said: BTreeSet<Option<u8>> = BTreeSet::new();
    for e in entries {
        let text = kits::entry_text(e);
        match e {
            BundleEntry::Account { seed, .. } => match seed {
                AccountSeed::Held => {
                    out.push(format!(
                        "  {text}: {}",
                        nonchild(
                            "every seed you give `export` (at most 16)",
                            "their",
                            said.insert(None)
                        )
                    ));
                    out.push(format!(
                        "  {text}: keep the seeds this entry must cover, with the card's own seeds, to 16 or fewer; an heir holding more runs `export` once per group of at most 16 seeds"
                    ));
                }
                AccountSeed::Letter {
                    letter,
                    child: None,
                } => {
                    let l = letter_char(*letter);
                    out.push(format!(
                        "  {text}: {}",
                        nonchild(&format!("seed {l}"), "its", said.insert(Some(*letter)))
                    ));
                    if !used.contains(letter) && hot_parent != Some(*letter) {
                        out.push(format!(
                            "  {text}: letter {l} fills no seat, so nothing on the card ties it to a key: a letter names one seed only while letters stay distinct across every seed the heir holds together"
                        ));
                    }
                }
                AccountSeed::Letter {
                    letter,
                    child: Some(c),
                } => out.push(format!(
                    "  {text}: child {}/{} of seed {}, letter {}, with no passphrase of its own",
                    c.length.words(),
                    c.index,
                    letter_char(*letter),
                    letter_char(c.child_letter)
                )),
            },
            BundleEntry::Card { .. } => out.push(format!("  {text}: the owner's mr1 card")),
            BundleEntry::Md1 { .. } => out.push(format!("  {text}: the owner's md1 card")),
        }
    }
    out.push(BUNDLE_PERMANENT.to_owned());
    out
}

/// Spec §3: beside every kind-2 entry without the child flag.
fn nonchild(who: &str, whose: &str, first: bool) -> String {
    if !first {
        return format!(
            "covers {who} only, not {whose} BIP-85 children (the caveat is printed at the first such entry above)"
        );
    }
    format!(
        "covers {who} only, not {whose} BIP-85 children: a child you use at any index, 0 … 15 included, needs its own entry by its own letter (`--accept-12-word N` for a 12-word child); a child in use at 0 … 15 whose letter is already taken on the card cannot be named: sweep it to a new child at index 16 or higher whose letter is free"
    )
}

/// The lines of a non-English seed that name its word 1 (secret), wiped on
/// drop.
fn secret_notes(seeds: Option<&SeedSet>) -> Zeroizing<Vec<String>> {
    let mut out = Zeroizing::new(Vec::new());
    for s in seeds.map(|s| s.seeds.iter()).into_iter().flatten() {
        if s.language() != SeedLanguage::English {
            out.extend(mr_codec::seeds::letter_lines(s));
        }
    }
    out
}

/// The head lines of the re-mint sheet's shapes file and rows files
/// (`kits.rs`).
const VERBATIM_HEADS: [&str; 3] = [
    "the shapes file, in full, every block verbatim",
    "the shapes file, every block verbatim",
    "the slot rows file `",
];

/// Each line of `lines` mapped to the typed numbering, but the shapes
/// file's own lines (after its head line, each blank or indented), which
/// are the file as given: `None` for those.
fn mapped(lines: &[String], nb: &Numbering) -> Vec<Option<String>> {
    let mut verbatim = false;
    lines
        .iter()
        .map(|n| {
            if verbatim && (n.is_empty() || n.starts_with("  ")) {
                return None;
            }
            verbatim = VERBATIM_HEADS.iter().any(|h| n.starts_with(h));
            Some(nb.line(n))
        })
        .collect()
}

/// Prints the kits (errata E47 layout), the library's prints and warnings,
/// and the `--heir-holds-hot-path` report. A note naming a seed's word 1 goes
/// to the secret channel. `md1` is `Some` on an `upgrade` run, `true` when
/// the printed (0, 0) md1 declares fingerprints the given one lacks: each
/// kit with re-mint lines names it (spec §7 kits, journeys r5 R5-8(c),
/// reviews r163 I-1, M-3, r164 M-2).
pub fn print_kits(
    k: &Kits,
    nb: &Numbering,
    seeds: Option<&SeedSet>,
    md1: Option<bool>,
    later: Option<&mr_codec::kits::LaterKits>,
    r: &mut Report,
) {
    let secret = secret_notes(seeds);
    let mut hidden: Zeroizing<Vec<String>> = Zeroizing::new(Vec::new());
    for kit in &k.kits {
        r.line(format!("kit {} ({}):", kit.name, kit.role.text()));
        r.lines(kit_body(kit, nb, md1, later));
        r.line("  notes:");
        for (n, m) in kit.notes.iter().zip(mapped(&kit.notes, nb)) {
            if secret.contains(n) {
                hidden.push(format!("kit {} note: {}", kit.label, nb.line(n)));
                r.line(public_note(n, nb, &secret));
            } else {
                r.line(m.map_or_else(|| format!("    {n}"), |_| public_note(n, nb, &secret)));
            }
        }
    }
    r.secret_lines(hidden);
    for p in &k.prints {
        r.line(nb.line(p));
    }
    for w in &k.warnings {
        // Mapped once, with every warning, in `create::run`.
        r.warn(w.clone());
    }
    match &k.admitted {
        Some(v) if v.is_empty() => r.warn("`--heir-holds-hot-path` is not needed here"),
        Some(v) => {
            for name in v {
                r.line(format!(
                    "`--heir-holds-hot-path` hands the hot path to heir {name}"
                ));
            }
        }
        None => {}
    }
}

/// Formatting context shared by typed capture and the normal report emission.
pub struct KitText<'a> {
    pub nb: &'a Numbering,
    pub seeds: Option<&'a SeedSet>,
    pub md1: Option<bool>,
    pub later: Option<&'a kits::LaterKits>,
}

/// The exact public body between a kit's header and its notes heading.
fn kit_body(
    kit: &kits::Kit,
    nb: &Numbering,
    md1: Option<bool>,
    later: Option<&kits::LaterKits>,
) -> Vec<String> {
    let engrave = if md1 == Some(true) {
        " (engrave it from this print)"
    } else {
        ""
    };
    let mut out = Vec::new();
    let ms1: Vec<String> = kit.ms1.iter().map(|p| p.name()).collect();
    out.push(format!(
        "  ms1 plates: {}",
        if ms1.is_empty() {
            "none".to_owned()
        } else {
            ms1.join(", ")
        }
    ));
    // The root plates stand in for the ms1 plates of the letters a root
    // made (spec §7 `create` *Root mode: kits*).
    if !kit.root_plates.is_empty() {
        let roots: Vec<String> = kit
            .root_plates
            .iter()
            .map(|n| format!("root {n}"))
            .collect();
        out.push(format!(
            "  root plates: {} (kept apart from the card and from these notes)",
            roots.join(", ")
        ));
    }
    let mk1: Vec<String> = kit.plates().iter().map(|i| nb.seat(*i)).collect();
    out.push(format!(
        "  mk1 plates: {}",
        if mk1.is_empty() {
            "none".to_owned()
        } else {
            format!(
                "{} {}",
                if mk1.len() == 1 { "seat" } else { "seats" },
                mk1.join(", ")
            )
        }
    ));
    // A later card's sheet (spec §5d *Kit sheets of a later card*): what a
    // kit new to this set adds, right after its mk1 plates.
    if let (Some(part), Some(later)) = (&kit.new_kit, later) {
        out.push(format!(
            "  {}",
            mr_codec::chain_text::new_kit_copies(&later.copies)
        ));
        out.push(format!(
            "  {}",
            mr_codec::chain_text::new_kit_mk1(&part.mk1)
        ));
        if !part.ms1.is_empty() {
            out.push(format!(
                "  {}",
                mr_codec::chain_text::new_kit_ms1(&part.ms1)
            ));
        }
    }
    // Spec §5c *Heir card modes* (the lines *default*): a sealed heir
    // kit's bag, its label and the re-mint sheet inside it; an
    // executor-mode heir kit's card and plates, with its executor.
    // An executor-mode heir's kit has no re-mint lines: its executor's
    // kit keeps the md1 once for itself and its heirs.
    let executor_mode = kit.mode.as_ref().is_some_and(|m| m.executor().is_some());
    if md1.is_some() && kit.bag.is_none() && !executor_mode {
        out.push(format!(
            "  md1: the (0, 0) md1 card printed above, the re-mint input{engrave}"
        ));
    }
    if let Some(bag) = &kit.bag {
        out.push(format!(
                "  sealed in a tamper-evident bag: the card, the mk1 plates above and a sheet of the re-mint lines{}",
                if md1.is_some() {
                    format!(", and the (0, 0) md1 card printed above, the re-mint input{engrave}")
                } else {
                    String::new()
                }
            ));
        out.push(format!("  bag label: \"{}\"", nb.line(&bag.label)));
        for (l, m) in bag.sheet.iter().zip(mapped(&bag.sheet, nb)) {
            out.push(format!(
                "  sheet in the bag: {}",
                m.unwrap_or_else(|| l.clone())
            ));
        }
    }
    if let Some(h) = kit.mode.as_ref().and_then(|m| m.executor()) {
        out.push(format!(
            "  card: none (the card and the mk1 plates are with executor {h})"
        ));
    }
    out
}

/// A hidden note contributes only the stdout placeholder to public captures.
fn public_note(note: &str, nb: &Numbering, secret: &[String]) -> String {
    if secret.iter().any(|s| s == note) {
        "    (a letter line naming a seed's word 1: printed on stderr)".to_owned()
    } else {
        format!("    {}", nb.line(note))
    }
}

/// The contract's textual ownership rule for already-public plate instructions.
fn plate_belongs(line: &str, label: &str) -> bool {
    line.starts_with(&format!("kit {label}, "))
        || line.starts_with(&format!("kit {label}: "))
        || line.starts_with(&format!("for {label}'s kit: "))
        || line.contains(&format!("(kit {label})"))
        || line
            .split_once("(kits ")
            .and_then(|(_, rest)| rest.split_once(": one plate each)"))
            .is_some_and(|(names, _)| names.split(", ").any(|name| name == label))
}

/// Public kit data, fully prepared before record_kits. The refuge facts are
/// shared by every kit, even though creator warning text belongs to one kit.
pub fn kit_views(
    k: &Kits,
    roles: &[kits::RoleDecl],
    text: &KitText<'_>,
    refuges: &[tv::RefugeView],
    plates: &[String],
) -> Vec<tv::KitView> {
    let secret = secret_notes(text.seeds);
    k.kits
        .iter()
        .map(|kit| {
            let role = roles
                .iter()
                .find(|r| r.name == kit.name && r.role == kit.role)
                .expect("build_kits creates one kit for each declared role");
            let mut ms1_plates: Vec<char> =
                kit.ms1.iter().map(|p| letter_char(p.letter())).collect();
            ms1_plates.sort_unstable();
            let mk1_plates = kit.plates();
            let mut root_plates = kit.root_plates.clone();
            root_plates.sort_unstable();
            tv::KitView {
                name: kit.name.clone(),
                role: role.typed_role(),
                ms1_plates,
                mk1_plates,
                root_plates,
                card_mode: kit.mode.as_ref().map(|m| match m {
                    kits::CardMode::Sealed => tv::CardModeView::Sealed,
                    kits::CardMode::Open => tv::CardModeView::Open,
                    kits::CardMode::Executor(name) => tv::CardModeView::Executor(name.clone()),
                }),
                lines: kit_body(kit, text.nb, text.md1, text.later),
                notes: kit
                    .notes
                    .iter()
                    .zip(mapped(&kit.notes, text.nb))
                    .map(|(n, m)| match m {
                        None if !secret.contains(n) => format!("    {n}"),
                        _ => public_note(n, text.nb, &secret),
                    })
                    .collect(),
                plate_lines: plates
                    .iter()
                    .filter(|l| plate_belongs(l, &kit.label))
                    .cloned()
                    .collect(),
                refuges: refuges.to_vec(),
            }
        })
        .collect()
}

/// The same stdout plate block printed after the kit notes, with no secret
/// root/child strings or warnings (those keep their original output sites).
pub fn plate_lines(
    k: &Kits,
    keys: &[PlateKey],
    ties: &mr_codec::ties::CardTies,
    nb: &Numbering,
    later: Option<&kits::LaterKits>,
) -> Vec<String> {
    let mut out: Vec<String> = k.prints.iter().map(|p| nb.line(p)).collect();
    if let Some(names) = &k.admitted {
        out.extend(
            names
                .iter()
                .map(|name| format!("`--heir-holds-hot-path` hands the hot path to heir {name}")),
        );
    }
    let mk_lines = mk_encode_lines(k, keys, ties, nb, later);
    let shorter = shorter_plate_line(&mk_lines);
    out.extend(mk_lines);
    out.extend(shorter);
    out.push(keep_old_extra_plates(!k.extras.is_empty()));
    out
}

/// How to make a shorter plate, under `mk encode` lines of which one names a
/// wallet.
pub fn shorter_plate_line(mk_lines: &[String]) -> Option<String> {
    mk_lines
        .iter()
        .any(|l| l.contains(" --tie "))
        .then(|| mr_codec::ties::SHORTER_PLATE.to_owned())
}

/// Preserve ordering and duplicates while taking the ownership complement.
pub fn other_plate_lines(k: &Kits, lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|l| !k.kits.iter().any(|kit| plate_belongs(l, &kit.label)))
        .cloned()
        .collect()
}

/// One seat as the `mk encode` command needs it.
pub struct PlateKey<'a> {
    /// The xpub.
    pub xpub: &'a Xpub,
    /// The origin path.
    pub path: &'a DerivationPath,
    /// The master fingerprint, when the card declares fingerprints.
    pub fingerprint: Option<Fingerprint>,
}

/// One seat's `mk encode` command, in backticks, as [`mk_encode_lines`]
/// prints it.
pub fn mk_encode_cmd(pk: &PlateKey, ties: &[[u8; 4]]) -> String {
    let origin = match pk.fingerprint {
        Some(f) => format!("--origin-fingerprint {f}"),
        None => "--privacy-preserving".to_owned(),
    };
    format!(
        "`mk encode --xpub {} {origin} --origin-path \"{}\" {}{}`",
        pk.xpub,
        plates::show_path(pk.path),
        mr_codec::ties::mk_flags(ties),
        mr_codec::network::coin_flag([pk.path], pk.xpub.network)
    )
}

/// Spec §7 `create` (L9140, "the `mk encode` command for every plate";
/// errata E51 item 2): one command per seat that a kit holds an mk1 plate
/// of, naming its kits (the plate is the same in each), then each extra
/// plate's command (§5c). A seat's command carries the tie of every shape
/// that uses the seat, or `--untied` ([`mr_codec::ties::mk_flags`]).
pub fn mk_encode_lines(
    k: &Kits,
    keys: &[PlateKey],
    ties: &mr_codec::ties::CardTies,
    nb: &Numbering,
    later: Option<&mr_codec::kits::LaterKits>,
) -> Vec<String> {
    let cmd = |seat: u8| mk_encode_cmd(&keys[usize::from(seat)], &ties.for_seat(seat));
    let plated: BTreeSet<u8> = k.kits.iter().flat_map(|x| x.plates()).collect();
    let mut out: Vec<String> = plated
        .into_iter()
        .map(|seat| {
            let names: Vec<&str> = k
                .kits
                .iter()
                .filter(|x| x.plates().contains(&seat))
                .map(|x| x.label.as_str())
                .collect();
            let kits = match names[..] {
                [one] => format!("kit {one}"),
                _ => format!("kits {}: one plate each", names.join(", ")),
            };
            format!(
                "kit mk1 plate for seat {}: {} ({kits})",
                nb.seat(seat),
                cmd(seat)
            )
        })
        .collect();
    // A later card: one line per chain key some kit's new-kit part lists,
    // ascending by seat then round (spec §5d *Kit sheets of a later card*).
    if let Some(later) = later {
        let mut listed: Vec<&mr_codec::kits::ChainKey> = later
            .chain_keys
            .iter()
            .filter(|ck| {
                k.kits
                    .iter()
                    .any(|x| x.new_kit.as_ref().is_some_and(|p| p.mk1.contains(&ck.name)))
            })
            .collect();
        listed.sort_by_key(|ck| (ck.name.seat, ck.name.round));
        for ck in listed {
            let names: Vec<String> = k
                .kits
                .iter()
                .filter(|x| x.new_kit.as_ref().is_some_and(|p| p.mk1.contains(&ck.name)))
                .map(|x| x.label.clone())
                .collect();
            let filled = ck.xpub.as_ref().map(|xpub| {
                mk_encode_cmd(
                    &PlateKey {
                        xpub,
                        path: &ck.path,
                        fingerprint: ck.fingerprint,
                    },
                    &ck.ties,
                )
            });
            // Untied, or its record not here: a copy of a kit's plate, which
            // names the card it was made for, comes first.
            out.push(match filled {
                Some(cmd) if ck.ties.is_empty() => mr_codec::chain_text::chain_key_copy_or_run(
                    &ck.name,
                    &ck.first_card,
                    &cmd,
                    &names,
                ),
                Some(cmd) => mr_codec::chain_text::chain_key_filled(&ck.name, &cmd, &names),
                None => {
                    let origin = match ck.fingerprint {
                        Some(f) => format!("--origin-fingerprint {f}"),
                        None => "--privacy-preserving".to_owned(),
                    };
                    mr_codec::chain_text::chain_key_copy_or_mint(
                        &ck.name,
                        &ck.first_card,
                        &origin,
                        &plates::show_path(&ck.path),
                        keys.first().map_or("", |k| {
                            mr_codec::network::coin_flag([&ck.path], k.xpub.network)
                        }),
                        ck.source,
                        &names,
                    )
                }
            });
        }
    }
    out.extend(
        k.extras
            .iter()
            .map(|x| format!("extra plate for seat {}: {}", nb.seat(x.seat), cmd(x.seat))),
    );
    out
}
