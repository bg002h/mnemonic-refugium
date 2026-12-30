//! The refuges in the kit notes (spec §5c *The refuges in the kit notes*,
//! W-14 stage 2, errata E62 item 6): the block every kit carries before AT72,
//! AT52 and AT73, and the same refuges' @i tables, alone-spend tables and
//! "needs \<m\> keys" lines that `create` and `upgrade` print on stdout right
//! after the role table.
//!
//! One refuge is one shape of the card. Its **spending paths** are slot 0's
//! signer paths at E, the shape's first receivable epoch at the run's tip
//! (epoch 0 when it has none), in the order of the kit notes' "member (E, 0),
//! the first receivable at this run's tip" line. Every seat in a line is a
//! card seat in the stored numbering; `create` adds the typed `@j` beside it
//! when it prints.

use std::collections::{BTreeMap, BTreeSet};

use super::{KitCard, LaterEpoch, Role, RoleDecl, View, boundary_ending};
use crate::Error;
use crate::api::typed as tv;
use crate::eval::Evaluator;
use crate::header::letter_char;
use crate::paths::{Path, Quorum};
use crate::spending::Signs;

/// One spending path of a refuge.
struct SpendPath<'c> {
    /// The path's card seats.
    keys: BTreeSet<u8>,
    /// What signs it.
    signs: Signs<'c>,
    /// The path's "when" (any time, a band, a time lock, a wait).
    when: String,
    /// The same opening facts before formatting.
    opens: Vec<tv::Opens>,
    /// Its `after()` and `older()` values (spec §16).
    facts: crate::unlock::Facts,
}

impl SpendPath<'_> {
    fn satisfied_by(&self, held: &BTreeSet<u8>) -> bool {
        self.signs.satisfied_legacy(held)
    }
    fn fewest(&self) -> usize {
        self.signs.fewest_legacy(&self.keys)
    }
}

/// A refuge's computed parts.
struct Refuge<'c> {
    /// The shape's evaluator.
    ev: &'c Evaluator,
    /// The shape number.
    k: usize,
    /// The shape's display id (8 hex digits).
    id: String,
    /// The first receivable epoch (0 when none).
    epoch: u64,
    /// The card seats the shape uses.
    seats: BTreeSet<u8>,
    /// The spending paths.
    paths: Vec<SpendPath<'c>>,
}

/// A person: a name over all its roles (spec §5c *One person, several
/// roles*).
struct Person<'r> {
    name: &'r str,
    roles: Vec<&'r RoleDecl>,
}

/// The persons of a run, in `--role` order of their first value.
fn persons(roles: &[RoleDecl]) -> Vec<Person<'_>> {
    let mut out: Vec<Person<'_>> = Vec::new();
    for r in roles {
        match out.iter_mut().find(|p| p.name == r.name) {
            Some(p) => p.roles.push(r),
            None => out.push(Person {
                name: &r.name,
                roles: vec![r],
            }),
        }
    }
    out
}

/// The letters a root made on this card or on an earlier one: `(root n,
/// letter, index)`, the index `None` for an earlier card's root.
fn root_letters(card: &KitCard) -> Vec<(usize, u8, Option<u32>)> {
    let mut out = Vec::new();
    for r in &card.roots {
        out.extend(r.letters.iter().map(|(l, i)| (r.n, *l, Some(*i))));
    }
    for (n, ls) in &card.later_card_roots {
        out.extend(ls.iter().map(|l| (*n, *l, None)));
    }
    out
}

/// Whether seat `i` is root-made: its letter is in a root's mask and it is
/// not the hot seat.
fn root_made(card: &KitCard, i: u8) -> Option<usize> {
    if card.hot_seat() == Some(i) {
        return None;
    }
    let l = card.seats[usize::from(i)].letter;
    root_letters(card)
        .into_iter()
        .find(|(_, x, _)| *x == l)
        .map(|(n, _, _)| n)
}

/// S(p), per name over all its roles (spec §5c *The alone-spend table*):
/// every seat whose letter one of the roles lists; the hot seat when one of
/// them lists its parent or `hot`; and, for the creator, every root-made
/// seat but the hot seat.
fn seats_of(card: &KitCard, p: &Person<'_>) -> BTreeSet<u8> {
    let held = held_by(card, &p.roles);
    let cold = (0..card.n())
        .filter(|&i| root_made(card, i).is_some())
        .collect();
    crate::spending::closed_seats(
        &held,
        &cold,
        p.roles.iter().any(|r| r.role == Role::Creator),
    )
}

/// The seats the roles `roles` hold under the one rule: a seat whose seed a
/// role lists, the hot seat when one lists its parent or `hot`.
fn held_by(card: &KitCard, roles: &[&RoleDecl]) -> BTreeSet<u8> {
    crate::spending::held_seats(
        0..card.n(),
        card.hot.and_then(|h| h.seat),
        card.hot.is_some_and(|h| {
            roles
                .iter()
                .any(|r| r.lists_letter(h.parent) || r.lists_hot())
        }),
        |i| roles.iter().any(|r| r.lists(&card.seat_seed(i))),
    )
}

/// The names of the kits that hold seat `i`'s seed under the one rule, in
/// `--role` order, joined with " and ", or "no role lists it".
fn holder_names(card: &KitCard, ps: &[Person<'_>], i: u8) -> Vec<String> {
    ps.iter()
        .filter(|p| {
            p.roles
                .iter()
                .any(|r| match card.hot.filter(|h| h.seat == Some(i)) {
                    Some(h) => r.lists_letter(h.parent) || r.lists_hot(),
                    None => r.lists(&card.seat_seed(i)),
                })
        })
        .map(|p| p.name.to_owned())
        .collect()
}

/// The holder names in the printed table.
fn holders(card: &KitCard, ps: &[Person<'_>], i: u8) -> String {
    let names = holder_names(card, ps, i);
    if names.is_empty() {
        "no role lists it".to_owned()
    } else {
        names.join(" and ")
    }
}

/// "a, b and c".
fn list(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// A path's `<when>` (spec §5c): its latest height lock above the tip as
/// the band, its latest time lock above the tip's time, its relative lock
/// as "after each deposit"; those that apply joined with ", and "; with none
/// "any time". A lock the tip has reached is not named.
fn opening_parts(card: &KitCard, locks: &[crate::paths::PathLock]) -> Vec<tv::Opens> {
    crate::spending::opening_parts(card.ctx.tip, locks)
}

/// Format the same lock facts exposed to typed consumers.
fn when_text(parts: &[tv::Opens]) -> String {
    if parts.is_empty() {
        return "any time".to_owned();
    }
    parts
        .iter()
        .map(|part| match part {
            tv::Opens::Band { block, early, late } => {
                let band = if early == "after the year 9999" && late == early {
                    format!("estimated to open {early}")
                } else {
                    format!("estimated to open between {early} and {late}")
                };
                format!("{band} (block {})", crate::tip::fmt_int(i128::from(*block)))
            }
            tv::Opens::TimeLock(date) => format!("from {date} (time lock)"),
            tv::Opens::AfterEachDeposit(wait) => format!("{wait} after each deposit"),
        })
        .collect::<Vec<_>>()
        .join(", and ")
}

/// Every refuge of the card, shape 0 first.
fn refuges<'c>(card: &'c KitCard) -> Result<Vec<Refuge<'c>>, Error> {
    let mut out = Vec::new();
    for v in card.views() {
        let epoch =
            v.ev.try_first_receivable_epoch(card.ctx.tip, card.ctx.lead)?
                .unwrap_or(0);
        let mut paths = Vec::new();
        for (p, q) in v.ev.member_key_sets(epoch, 0)? {
            let signs = to_card(&v, &q, &p);
            let opens = opening_parts(card, &p.locks);
            paths.push(SpendPath {
                keys: v.card(&p.keys),
                signs,
                when: when_text(&opens),
                opens,
                facts: crate::unlock::facts(&p),
            });
        }
        out.push(Refuge {
            ev: v.ev,
            k: v.k,
            id: card.shape_ids.get(v.k).cloned().unwrap_or_default(),
            epoch,
            seats: v.seats(),
            paths,
        });
    }
    Ok(out)
}

/// A quorum in the shape's own `@j` as card seats; past the cap the path `p`
/// (in the shape's own `@j`) goes with the tree that answers for it.
fn to_card<'c>(v: &View<'c>, q: &Quorum, p: &Path) -> Signs<'c> {
    Signs::from_local(v.ev, v.map, q, p)
}

/// "@i (holders)".
fn seat_text(card: &KitCard, ps: &[Person<'_>], i: u8) -> String {
    format!("@{i} ({})", holders(card, ps, i))
}

/// `<who>` of a path (spec §5c): one seat alone; every seat needed
/// together; else the threshold reading or the "at least \<m\> of them" form.
fn who_kind(p: &SpendPath<'_>) -> tv::Who {
    crate::spending::who_kind(&p.keys, &p.signs)
}

/// Format the shared classification without reading it back from prose.
fn who_text(card: &KitCard, ps: &[Person<'_>], p: &SpendPath<'_>) -> String {
    let seat = |i: &u8| seat_text(card, ps, *i);
    let all: Vec<String> = p.keys.iter().map(seat).collect();
    match who_kind(p) {
        tv::Who::Alone => format!("{} alone", all[0]),
        tv::Who::Together => format!("{} together", list(&all)),
        tv::Who::AnyOf => format!("{} of {}", p.fewest(), list(&all)),
        tv::Who::RequiredWith { required, of } => {
            let others: Vec<String> = p
                .keys
                .iter()
                .filter(|i| !required.contains(i))
                .map(seat)
                .collect();
            let req: Vec<String> = required.iter().map(seat).collect();
            format!("{} with {of} of {}", list(&req), list(&others))
        }
        tv::Who::AtLeast => format!(
            "{}, at least {} of them as its script requires (the alone-spend table below gives who signs it with whom)",
            list(&all),
            p.fewest()
        ),
    }
}

/// A seat's `<seed>` cell of the @i table.
fn seed_form(card: &KitCard, i: u8) -> (tv::SeedForm, Option<bitcoin::bip32::Fingerprint>) {
    if let Some(h) = card.hot.filter(|h| h.seat == Some(i)) {
        return (
            tv::SeedForm::Hot {
                parent: letter_char(h.parent),
                len: h.length.words() as u8,
                index: h.index,
            },
            None,
        );
    }
    let l = card.seats[usize::from(i)].letter;
    let letter = letter_char(l);
    let seed = match root_letters(card).into_iter().find(|(_, x, _)| *x == l) {
        Some((root, _, index)) => tv::SeedForm::Root {
            letter,
            root,
            index,
        },
        None => tv::SeedForm::Own(letter),
    };
    (seed, card.seat_seed(i).fingerprint)
}

/// Render the seed form and its optional disambiguating fingerprint.
fn seed_text(card: &KitCard, i: u8) -> String {
    let (seed, fingerprint) = seed_form(card, i);
    let named = |letter: char| match fingerprint {
        Some(fp) => format!("{letter}#{fp}"),
        None => letter.to_string(),
    };
    match seed {
        tv::SeedForm::Hot { parent, len, index } => {
            format!("hot (seed {parent}'s hot child {len}/{index})")
        }
        tv::SeedForm::Root {
            letter,
            root,
            index: Some(idx),
        } => format!(
            "{} (grown from root {root}, index {})",
            named(letter),
            crate::tip::fmt_int(i128::from(idx))
        ),
        tv::SeedForm::Root {
            letter,
            root,
            index: None,
        } => format!(
            "{} (grown from root {root} on an earlier card)",
            named(letter)
        ),
        tv::SeedForm::Own(letter) => format!("{} (own)", named(letter)),
    }
}

/// The @i table of a refuge (spec §5c).
fn iat_table(card: &KitCard, roles: &[RoleDecl], r: &Refuge<'_>) -> Vec<String> {
    let q = refuge_q(card, r.k);
    let mut out = vec![
        format!("  who holds each key of refuge {}{q}:", r.k),
        "    person | role | seed | @i | spending paths it signs".to_owned(),
    ];
    for &i in &r.seats {
        let on: Vec<String> = r
            .paths
            .iter()
            .enumerate()
            .filter(|(_, p)| p.keys.contains(&i))
            .map(|(j, _)| (j + 1).to_string())
            .collect();
        let paths = if on.is_empty() {
            "none".to_owned()
        } else {
            on.join(", ")
        };
        let seed = seed_text(card, i);
        let held: Vec<&RoleDecl> = roles
            .iter()
            .filter(|x| match card.hot.filter(|h| h.seat == Some(i)) {
                Some(h) => x.lists_letter(h.parent) || x.lists_hot(),
                None => x.lists(&card.seat_seed(i)),
            })
            .collect();
        if held.is_empty() {
            out.push(format!(
                "    (no role lists it) | - | {seed} | @{i} | {paths}"
            ));
        }
        for x in held {
            out.push(format!(
                "    {} | {} | {seed} | @{i} | {paths}",
                x.name,
                x.role.token()
            ));
        }
    }
    out
}

/// The alone-spend table and its "needs" lines (spec §5c).
fn alone_table(card: &KitCard, ps: &[Person<'_>], r: &Refuge<'_>) -> Vec<String> {
    let q = refuge_q(card, r.k);
    let mut out = vec![
        format!(
            "  who can spend refuge {}{q} alone, counting every seed a person holds or can regrow from a plate they hold (epoch {}):",
            r.k, r.epoch
        ),
        format!(
            "    person | {}",
            (1..=r.paths.len())
                .map(|j| format!("spending path {j}"))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    ];
    let sets: Vec<BTreeSet<u8>> = ps.iter().map(|p| seats_of(card, p)).collect();
    for row in alone_rows(ps, r, &sets) {
        if row.cells.is_empty() {
            out.push(format!("    {} | signs nothing", row.person));
            continue;
        }
        let cells: Vec<String> = row
            .cells
            .iter()
            .zip(&r.paths)
            .map(|(cell, path)| match cell {
                tv::AloneCell::Alone => format!("alone, {}", path.when),
                tv::AloneCell::With(names) => format!("with {}, {}", list(names), path.when),
                tv::AloneCell::Never => "never".to_owned(),
            })
            .collect();
        out.push(format!("    {} | {}", row.person, cells.join(" | ")));
    }
    for need in needs_rows(card, ps, r, &sets) {
        out.push(format!(
            "  spending path {} of refuge {}{q} needs {} keys, yet {} alone can spend it: {}",
            need.path,
            r.k,
            need.keys,
            need.person,
            reason_text(&need)
        ));
    }
    // Who can spend without the creator (spec §5c): a path the creator is in
    // that two or more others satisfy together.
    if let Some(c) = ps
        .iter()
        .position(|p| p.roles.iter().any(|x| x.role == Role::Creator))
    {
        let mut without = sets.clone();
        without[c].clear();
        for (j, path) in r.paths.iter().enumerate() {
            if sets[c].is_disjoint(&path.keys) {
                continue;
            }
            let Some(names) = fewest_others(path, &without, c).filter(|n| n.len() > 1) else {
                continue;
            };
            let names: Vec<String> = names.iter().map(|&n| ps[n].name.to_owned()).collect();
            out.push(format!(
                "  spending path {} of refuge {}{q} can be spent without {}: {} together can do it, {}",
                j + 1,
                r.k,
                ps[c].name,
                list(&names),
                path.when
            ));
        }
    }
    out
}

/// Per-person cells, shared by the printed table and typed views.
fn alone_rows(ps: &[Person<'_>], r: &Refuge<'_>, sets: &[BTreeSet<u8>]) -> Vec<tv::AloneRow> {
    ps.iter()
        .enumerate()
        .map(|(pi, p)| {
            let cells = if sets[pi].is_disjoint(&r.seats) {
                Vec::new()
            } else {
                r.paths
                    .iter()
                    .map(|path| {
                        if path.satisfied_by(&sets[pi]) {
                            tv::AloneCell::Alone
                        } else if sets[pi].is_disjoint(&path.keys) {
                            tv::AloneCell::Never
                        } else {
                            match fewest_others(path, sets, pi) {
                                Some(names) => tv::AloneCell::With(
                                    names.iter().map(|&n| ps[n].name.to_owned()).collect(),
                                ),
                                None => tv::AloneCell::Never,
                            }
                        }
                    })
                    .collect()
            };
            tv::AloneRow {
                person: p.name.to_owned(),
                cells,
            }
        })
        .collect()
}

/// The minimal witness for each otherwise surprising alone-spend row.
fn needs_rows(
    card: &KitCard,
    ps: &[Person<'_>],
    r: &Refuge<'_>,
    sets: &[BTreeSet<u8>],
) -> Vec<tv::NeedsLine> {
    let mut out = Vec::new();
    for (j, path) in r.paths.iter().enumerate() {
        let m = path.fewest();
        if m < 2 {
            continue;
        }
        for (pi, p) in ps.iter().enumerate() {
            if !path.satisfied_by(&sets[pi]) {
                continue;
            }
            let reason = reason_parts(card, p, path, &sets[pi]);
            out.push(tv::NeedsLine {
                path: j + 1,
                keys: m,
                person: p.name.to_owned(),
                held: reason.held,
                from_roots: reason.from_roots,
            });
        }
    }
    out
}

/// The fewest other persons whose sets with person `pi`'s satisfy `path`;
/// of several such sets the first in `--role` order (the sets' positions,
/// ascending, compared as lists).
fn fewest_others(path: &SpendPath<'_>, sets: &[BTreeSet<u8>], pi: usize) -> Option<Vec<usize>> {
    crate::spending::collaborators(
        sets,
        pi,
        crate::spending::ACTUAL_COLLABORATOR_BUDGET,
        |held| Ok(path.satisfied_by(held)),
    )
    .expect("unbounded legacy satisfaction has no counting error")
    .others
}

/// `<reason>` of a "needs" line: a minimal set Q of S(p)'s seats on the
/// path that still satisfies it (each seat dropped in turn, ascending, while
/// the rest still satisfy it), read as "\<name\> holds seeds \<letters\>" and,
/// for the creator, "\<name\> holds root \<n\>'s plate, which regrows seeds
/// \<letters\>" for Q's root-made seats.
fn reason_parts(
    card: &KitCard,
    p: &Person<'_>,
    path: &SpendPath<'_>,
    held: &BTreeSet<u8>,
) -> NeedReason {
    let q = crate::spending::minimal_witness(&path.keys, held, |fewer| {
        Ok::<_, std::convert::Infallible>(path.satisfied_by(fewer))
    })
    .expect("legacy satisfaction is infallible");
    let creator = p.roles.iter().any(|r| r.role == Role::Creator);
    let projection = crate::spending::project_witness(&q, |i| {
        let letter = letter_char(card.seats[usize::from(i)].letter);
        Some((letter, Some(letter), root_made(card, i).filter(|_| creator)))
    })
    .expect("admitted witness has a letter for every retained seat");
    NeedReason {
        held: projection.held_letters,
        from_roots: projection.from_roots,
    }
}

/// The facts named by a needs-line reason.
struct NeedReason {
    held: Vec<char>,
    from_roots: Vec<(usize, Vec<char>)>,
}

/// Format the shared minimal witness.
fn reason_text(need: &tv::NeedsLine) -> String {
    let letters = |s: &[char]| {
        let v: Vec<String> = s.iter().map(char::to_string).collect();
        if v.len() == 1 {
            format!("seed {}", v[0])
        } else {
            format!("seeds {}", list(&v))
        }
    };
    let mut clauses = Vec::new();
    if !need.held.is_empty() {
        clauses.push(format!("{} holds {}", need.person, letters(&need.held)));
    }
    for (n, ls) in &need.from_roots {
        clauses.push(format!(
            "{} holds root {n}'s plate, which regrows {}",
            need.person,
            letters(ls)
        ));
    }
    clauses.join("; ")
}

/// Whether persons other than the creator can, together, spend by some path
/// that opens later, on a card on which the creator has a seat (spec §5f
/// *Kit notes*, the yearly move).
pub fn others_open_later(card: &KitCard, roles: &[RoleDecl]) -> Result<bool, Error> {
    let ps = persons(roles);
    // A creator with no seat can move no coins.
    if ps
        .iter()
        .filter(|p| p.roles.iter().any(|r| r.role == Role::Creator))
        .all(|p| seats_of(card, p).is_empty())
    {
        return Ok(false);
    }
    let others: BTreeSet<u8> = ps
        .iter()
        .filter(|p| !p.roles.iter().any(|r| r.role == Role::Creator))
        .flat_map(|p| seats_of(card, p))
        .collect();
    Ok(refuges(card)?
        .iter()
        .flat_map(|r| &r.paths)
        .any(|p| !p.opens.is_empty() && p.satisfied_by(&others)))
}

/// Every refuge's @i table, alone-spend table and "needs" lines, in shape
/// order (what `create` and `upgrade` print on stdout right after the role
/// table, and what each kit's block holds beneath each refuge's paths).
pub fn refuge_tables(card: &KitCard, roles: &[RoleDecl]) -> Result<Vec<String>, Error> {
    let ps = persons(roles);
    let mut out = Vec::new();
    for r in refuges(card)? {
        out.extend(iat_table(card, roles, &r));
        out.extend(alone_table(card, &ps, &r));
    }
    Ok(out)
}

/// The refuges block of every kit's notes (spec §5c *The refuges in the kit
/// notes*): the opening line, then for each refuge its heading, its spending
/// paths, its @i table and its alone-spend
/// table with the "needs" lines.
pub fn refuges_block(
    card: &KitCard,
    roles: &[RoleDecl],
    creator_kit: bool,
) -> Result<Vec<String>, Error> {
    let ps = persons(roles);
    let rs = refuges(card)?;
    let cr = if creator_kit {
        creator_refuges(card, roles)?
    } else {
        Vec::new()
    };
    let mut out = vec![format!(
        "this card holds {}: each refuge is a separate wallet with its own addresses; the spending paths listed under a refuge are alternatives inside that one wallet",
        if rs.len() == 1 {
            "1 refuge".to_owned()
        } else {
            format!("{} refuges", rs.len())
        }
    )];
    for r in &rs {
        let q = refuge_q(card, r.k);
        // A library caller with no card (the kit vectors) knows no display
        // id: the heading then leaves ", id …" out.
        let id = if r.id.is_empty() {
            String::new()
        } else {
            format!(", id {}", r.id)
        };
        out.push(format!(
            "refuge {}{q} (shape {}{id}): {}",
            r.k,
            r.k,
            if r.paths.len() == 1 {
                "1 spending path".to_owned()
            } else {
                format!("{} spending paths", r.paths.len())
            }
        ));
        for (j, p) in r.paths.iter().enumerate() {
            out.push(format!(
                "  spending path {}: {}, {}",
                j + 1,
                who_text(card, &ps, p),
                p.when
            ));
        }
        out.extend(boundary_line(card, &ps, r)?);
        out.extend(iat_table(card, roles, r));
        out.extend(alone_table(card, &ps, r));
        // The creator's kit: W-REGROW's text, or W-LOUD's warning text, right
        // after the refuge's alone-spend table and its "needs" lines.
        out.extend(cr.iter().filter(|x| x.k == r.k).map(|x| x.text.clone()));
    }
    Ok(out)
}

/// What a refuge is to the creator (spec §5c *A refuge the creator holds no
/// seat of*): the creator holds a seat of it, or has no seat of it and
/// reads its text.
pub struct CreatorRefuge {
    /// The refuge (its shape number).
    pub k: usize,
    /// W-REGROW (a spending path whose seeds the creator can all regrow) or
    /// W-LOUD (none).
    pub regrow: bool,
    /// W-REGROW's or W-LOUD's text, without "warning: ".
    pub text: String,
}

/// The creator's refuges the creator holds no seat of, in refuge order
/// (spec §5c): empty when the run has no creator or the creator holds a seat
/// of every refuge. A refuge with no seat of the creator's reads S(creator),
/// the seats the creator holds and every root-made seat but the hot seat:
/// W-REGROW when a spending path has every seat in it, else W-LOUD.
pub fn creator_refuges(card: &KitCard, roles: &[RoleDecl]) -> Result<Vec<CreatorRefuge>, Error> {
    let Some(creator) = roles.iter().find(|r| r.role == Role::Creator) else {
        return Ok(Vec::new());
    };
    let c = creator.name.as_str();
    let net = card.network;
    let mut out = Vec::new();
    for r in refuges(card)? {
        let verdict = creator_verdict(card, creator, &r)?;
        let q = refuge_q(card, r.k);
        let (is_regrow, text) = match verdict {
            tv::CreatorVerdict::Holds => continue,
            tv::CreatorVerdict::Regrow {
                path: number,
                letters_per_root,
            } => {
                let j = number - 1;
                let path = &r.paths[j];
                let mut letters: Vec<char> = path
                    .keys
                    .iter()
                    .map(|&i| letter_char(card.seats[usize::from(i)].letter))
                    .collect();
                letters.sort_unstable();
                letters.dedup();
                let letters = letters
                    .iter()
                    .map(char::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                let cmd = |letters: &str| {
                    format!("`mr child --network {net} --letters {letters} MR1_CARD`")
                };
                let mut it = letters_per_root.into_iter();
                let (n, ls) = it.next().ok_or_else(|| {
                    Error::Md("internal: a regrown path has no root-made seat".to_owned())
                })?;
                let mut t = format!(
                    "refuge {}{q} has no seat of creator {c}'s: {c} cannot spend it with a seed of their own, but can by regrowing the seeds of its spending path {} ({letters}) on the offline computer: {}, typing root {n}'s plate at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase (empty for none), prints their words and exits 0, and refuses, printing no words, on a wrong plate or passphrase",
                    r.k,
                    j + 1,
                    cmd(&ls)
                );
                for (m, ls) in it {
                    t.push_str(&format!("; and {} with root {m}'s plate", cmd(&ls)));
                }
                // The procedure that names the history-off shell and the
                // wipe (spec §5c *Root mode*: a line that prints data and a
                // pointer leaves the wipe to the procedure it names; b5-03).
                t.push_str(&format!(
                    "; {}",
                    crate::error::procedure_pointer(crate::error::Procedure::TheOfflineComputer)
                ));
                (true, t)
            }
            // W-LOUD warns: the creator can never spend this refuge.
            tv::CreatorVerdict::Never => (
                false,
                format!(
                    "refuge {}{q} has no seat of creator {c}'s, and no spending path of it has only seeds {c} can regrow from a plate in {c}'s kit: once it is funded, {c} can never spend it or take it back",
                    r.k
                ),
            ),
        };
        out.push(CreatorRefuge {
            k: r.k,
            regrow: is_regrow,
            text,
        });
    }
    Ok(out)
}

/// The existing creator test: holding any seat is Holds; regrowth requires
/// every seat of a path, not merely a satisfying threshold subset.
fn creator_verdict(
    card: &KitCard,
    creator: &RoleDecl,
    r: &Refuge<'_>,
) -> Result<tv::CreatorVerdict, Error> {
    let held = held_by(card, &[creator]);
    let cold = (0..card.n())
        .filter(|&i| root_made(card, i).is_some())
        .collect();
    let closed = crate::spending::closed_seats(&held, &cold, true);
    let j =
        match crate::spending::creator(&r.seats, &held, &closed, r.paths.iter().map(|p| &p.keys)) {
            crate::spending::Creator::Holds => return Ok(tv::CreatorVerdict::Holds),
            crate::spending::Creator::Never => return Ok(tv::CreatorVerdict::Never),
            crate::spending::Creator::Regrow(j) => j,
        };
    let mut by_root: BTreeMap<usize, BTreeSet<u8>> = BTreeMap::new();
    for &i in &r.paths[j].keys {
        if let Some(n) = root_made(card, i) {
            by_root
                .entry(n)
                .or_default()
                .insert(card.seats[usize::from(i)].letter);
        }
    }
    if by_root.is_empty() {
        return Err(Error::Md(
            "internal: a regrown path has no root-made seat".to_owned(),
        ));
    }
    let letters_per_root = by_root
        .into_iter()
        .map(|(n, ls)| {
            (
                n,
                crate::chain_text::letters_csv(&ls.into_iter().collect::<Vec<_>>()),
            )
        })
        .collect();
    Ok(tv::CreatorVerdict::Regrow {
        path: j + 1,
        letters_per_root,
    })
}

/// Public facts of the same admitted-card, slot-0 refuge pipeline as the
/// printed tables. Call only after kit role checks; this is not plan analysis.
pub(crate) fn refuge_views(
    card: &KitCard,
    roles: &[RoleDecl],
) -> Result<Vec<tv::RefugeView>, Error> {
    let creator = roles
        .iter()
        .find(|r| r.role == Role::Creator)
        .ok_or(Error::NoCreator)?;
    let ps = persons(roles);
    let sets: Vec<BTreeSet<u8>> = ps.iter().map(|p| seats_of(card, p)).collect();
    refuges(card)?
        .into_iter()
        .map(|r| {
            let mut seats = Vec::new();
            for &i in &r.seats {
                let paths: Vec<usize> = r
                    .paths
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.keys.contains(&i))
                    .map(|(j, _)| j + 1)
                    .collect();
                let (seed, seed_fingerprint) = seed_form(card, i);
                let held: Vec<&RoleDecl> = roles
                    .iter()
                    .filter(|x| match card.hot.filter(|h| h.seat == Some(i)) {
                        Some(h) => x.lists_letter(h.parent) || x.lists_hot(),
                        None => x.lists(&card.seat_seed(i)),
                    })
                    .collect();
                let row = |holder| tv::SeatView {
                    seat: i,
                    holder,
                    seed: seed.clone(),
                    seed_fingerprint,
                    paths: paths.clone(),
                };
                if held.is_empty() {
                    seats.push(row(None));
                }
                seats.extend(
                    held.into_iter()
                        .map(|x| row(Some((x.name.clone(), x.typed_role())))),
                );
            }
            Ok(tv::RefugeView {
                shape: r.k,
                display_id: r.id.clone(),
                name: card.refuge_names.get(r.k).cloned().flatten(),
                epoch: r.epoch,
                paths: r
                    .paths
                    .iter()
                    .enumerate()
                    .map(|(j, p)| tv::PathView {
                        number: j + 1,
                        seats: p
                            .keys
                            .iter()
                            .map(|&i| (i, holder_names(card, &ps, i)))
                            .collect(),
                        quorum: p.fewest(),
                        who: who_kind(p),
                        opens: p.opens.clone(),
                    })
                    .collect(),
                seats,
                alone: alone_rows(&ps, &r, &sets),
                needs: needs_rows(card, &ps, &r, &sets),
                creator: creator_verdict(card, creator, &r)?,
            })
        })
        .collect()
}

/// ` "<name>"` when the refuge has a name (`--shapes` `name`, spec §7
/// `create` *Refuge names*), else empty.
fn refuge_q(card: &KitCard, k: usize) -> String {
    match card.refuge_names.get(k) {
        Some(Some(name)) => format!(" \"{name}\""),
        _ => String::new(),
    }
}

/// The refuge's heir paths (spec §16 item 3, S2): a spending path one person
/// holding an `heir` role can spend alone, as the alone-spend table reads
/// it.
fn heir_paths(card: &KitCard, ps: &[Person<'_>], r: &Refuge<'_>) -> Vec<bool> {
    let sets: Vec<BTreeSet<u8>> = ps.iter().map(|p| seats_of(card, p)).collect();
    r.paths
        .iter()
        .map(|path| {
            ps.iter().enumerate().any(|(pi, p)| {
                p.roles.iter().any(|x| x.role == Role::Heir)
                    && !sets[pi].is_disjoint(&r.seats)
                    && path.satisfied_by(&sets[pi])
            })
        })
        .collect()
}

/// Item 4's line of a refuge (spec §16 item 4, *In `create` and `upgrade`*),
/// two spaces in, when the member (E, 0) has a boundary.
fn boundary_line(
    card: &KitCard,
    ps: &[Person<'_>],
    r: &Refuge<'_>,
) -> Result<Option<String>, Error> {
    let heir = heir_paths(card, ps, r);
    let f: Vec<crate::unlock::Facts> = r.paths.iter().map(|p| p.facts).collect();
    let Some(b) = crate::unlock::boundary(&f, |j| heir[j]) else {
        return Ok(None);
    };
    let tip = card.ctx.tip;
    let when = if b.value <= tip.height {
        format!(
            "\u{2248} {}, reached by this run's tip",
            crate::tip::height_date(b.value, tip)
        )
    } else {
        crate::tip::band_text(i128::from(b.value), tip)
    };
    let later = later_epoch(card, r, &heir, b.value)?;
    Ok(Some(format!(
        "  epoch move: from block {} ({when}), a coin deposited in epoch {} opens spending path {} no earlier than spending path {}'s after() date{}",
        crate::tip::fmt_int(i128::from(b.value)),
        r.epoch,
        b.i + 1,
        b.j + 1,
        boundary_ending(later)
    )))
}

/// Item 4's e' (*Ending*): the smallest epoch of slot 0 above E, up to slot
/// 0's last valid epoch and e_hi at the run's tip, whose boundary is above
/// both `b` and the tip, or that has none.
fn later_epoch(
    card: &KitCard,
    r: &Refuge<'_>,
    heir: &[bool],
    b: i64,
) -> Result<Option<LaterEpoch>, Error> {
    let Some(last) = r.ev.last_valid_epoch(0) else {
        return Ok(None);
    };
    let top = last.min(crate::guard::e_hi(
        r.ev,
        card.ctx.tip,
        card.ctx.horizon_years,
    ));
    let mut e = r.epoch;
    while e < top {
        e += 1;
        let Ok(paths) = r.ev.member_paths(e, 0) else {
            return Ok(None);
        };
        let f: Vec<crate::unlock::Facts> = paths.iter().map(crate::unlock::facts).collect();
        if f.len() != heir.len() {
            return Ok(None);
        }
        match crate::unlock::boundary(&f, |j| heir[j]) {
            None => {
                return Ok(Some(LaterEpoch {
                    epoch: e,
                    boundary: None,
                }));
            }
            Some(n) if n.value > b && n.value > card.ctx.tip.height => {
                return Ok(Some(LaterEpoch {
                    epoch: e,
                    boundary: Some(n.value),
                }));
            }
            Some(_) => {}
        }
    }
    Ok(None)
}

/// Items 2 and 3 for every refuge, in refuge order (spec §16): each
/// refuge's stderr lines in their place, item 2's warnings (j ascending),
/// the time-lock note, then (`create` only) item 3's warnings. Each line
/// is whole, with its `warning: ` or `note: ` lead.
pub fn order_lines(card: &KitCard, roles: &[RoleDecl]) -> Result<Vec<String>, Error> {
    let ps = persons(roles);
    let tip = card.ctx.tip;
    let mut out = Vec::new();
    for r in refuges(card)? {
        let q = refuge_q(card, r.k);
        let f: Vec<crate::unlock::Facts> = r.paths.iter().map(|p| p.facts).collect();
        for w in crate::unlock::order_warnings(&f, tip.height) {
            out.push(format!(
                "warning: refuge {}{q}: spending path {} opens before spending path {} for a coin deposited at height {} or later: give path {} an older() of at least {} blocks to keep the order for every coin",
                r.k,
                w.j + 1,
                w.i + 1,
                crate::tip::fmt_int(i128::from(w.h)),
                w.j + 1,
                crate::tip::fmt_int(i128::from(w.b))
            ));
        }
        if let (Some(dh), Some(dt), Some(last)) = (
            r.ev.delta(crate::tree::AbsKind::Height),
            r.ev.delta(crate::tree::AbsKind::Time),
            r.ev.last_valid_epoch(0),
        ) {
            let top = last.min(crate::guard::e_hi(r.ev, tip, card.ctx.horizon_years));
            let more = top.saturating_sub(r.epoch);
            let same = |i: usize, j: usize| r.paths[i].keys == r.paths[j].keys;
            for w in crate::unlock::order_swaps(&f, (dh, dt), (tip.height, tip.time), more, same) {
                let (first, second) = if w.height_first {
                    (w.height, w.time)
                } else {
                    (w.time, w.height)
                };
                out.push(format!(
                    "warning: refuge {}{q}: by the estimate spending path {} opens before spending path {} in epoch {}, and after it from epoch {} on: a step of {} blocks is about {} seconds, and the time step is {} seconds. To keep the order, give both paths a height or both a date, or make the time step (`delta-seconds`) {} seconds",
                    r.k,
                    first + 1,
                    second + 1,
                    r.epoch,
                    r.epoch + w.after,
                    crate::tip::fmt_int(i128::from(dh)),
                    crate::tip::fmt_int(i128::from(dh) * 600),
                    crate::tip::fmt_int(i128::from(dt)),
                    i128::from(dh) * 600,
                ));
            }
        }
        if crate::unlock::time_lock_note(&f) {
            out.push(format!(
                "note: refuge {}{q}: a spending path has a time lock, so mr checks the unlock order for every coin only between height after() and block older() locks",
                r.k
            ));
        }
        if card.ctx.verb != crate::guard::Verb::Create {
            continue;
        }
        let heir = heir_paths(card, &ps, &r);
        for (j, x) in f.iter().enumerate() {
            if !heir[j] {
                continue;
            }
            if let Some((n, is_height)) = crate::unlock::heir_after(x, tip.height, tip.time) {
                let (unit, cap) = if is_height {
                    ("blocks", "65,535")
                } else {
                    ("seconds", "39,321,000")
                };
                out.push(format!(
                    "warning: refuge {}{q}, spending path {}: its after() opens {} {unit} after the tip, under {cap}, so it can open before an older() wait at mr's cap",
                    r.k,
                    j + 1,
                    crate::tip::fmt_int(i128::from(n))
                ));
            }
        }
    }
    Ok(out)
}
