//! MR-1 group F: where SI-8 and the receipt's `recovery[]` get their refuges, paths, quorums and
//! kits (architect-mr1-recovery-1209). The finalizer names the refuges, the `<when>` facts and the
//! executor pairs; this module recomputes every path's keys and quorum from the card itself (the
//! funds-relevant part) and refuses an answer that disagrees. Nothing here is secret.
use crate::receipt::RecoveryRow;
use mr_codec::Network;
use mr_codec::paths::Quorum;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

use crate::offline::NO_RECORDS as INVALID;

/// One spending path: its keys and quorum in card seats, recomputed from the card, and its
/// `<when>` text from the finalizer's `opens`.
pub(super) struct PathFacts {
    pub keys: BTreeSet<u8>,
    pub quorum: Quorum,
    pub when: String,
}

/// One refuge: its shape number, its SI-8 title and its paths in mr-codec order.
pub(super) struct RefugeFacts {
    pub title: String,
    pub paths: Vec<PathFacts>,
}

/// The kit titles of the finalizer's `core.inventory` (a JSON `[binding, [[kit, label, value]..], ..]`),
/// in order of first appearance.
pub(super) fn kit_titles(inventory: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok((_, items, _)) =
        serde_json::from_str::<(String, Vec<(String, String, String)>, Value)>(inventory)
    {
        for (kit, _, _) in items {
            if !out.contains(&kit) {
                out.push(kit);
            }
        }
    }
    out
}

/// `<when>` of one path, a copy of mr-codec `kits/refuges.rs` lines 184-205 (`when_text`) over the
/// finalizer's JSON `opens` (`{band:{block,early,late}}`, `{time_lock}`, `{after_each_deposit}`).
/// `None` for any other form.
fn when_text(opens: &Value) -> Option<String> {
    let parts = opens.as_array()?;
    if parts.is_empty() {
        return Some("any time".to_owned());
    }
    let mut out = Vec::new();
    for part in parts {
        let o = part.as_object()?;
        if o.len() != 1 {
            return None;
        }
        let (form, v) = o.iter().next()?;
        out.push(match form.as_str() {
            "band" => {
                let early = v["early"].as_str()?;
                let late = v["late"].as_str()?;
                let block = v["block"].as_u64()?;
                let band = if early == "after the year 9999" && late == early {
                    format!("estimated to open {early}")
                } else {
                    format!("estimated to open between {early} and {late}")
                };
                format!(
                    "{band} (block {})",
                    mr_codec::tip::fmt_int(i128::from(block))
                )
            }
            "time_lock" => format!("from {} (time lock)", v.as_str()?),
            "after_each_deposit" => format!("{} after each deposit", v.as_str()?),
            _ => return None,
        });
    }
    Some(out.join(", and "))
}

/// A refuge's SI-8 title: its name, else "Refuge `<shape>`"; a name with a control character or one
/// that nobody sees is none.
fn title(name: &Value, shape: u64) -> String {
    match name.as_str() {
        Some(n) if !n.is_empty() && !n.chars().any(crate::net::hidden) => n.to_owned(),
        _ => format!("Refuge {shape}"),
    }
}

/// Recomputes every refuge's paths from `card` (mr1 strings) and checks the finalizer's `refuges`
/// and `executors` against them. Refused (`invalid public records`): a missing or malformed
/// `refuges` or `executors`, another shape count, another path count, a path whose `seats` differ
/// from its keys, an `opens` of an unknown form, an executor pair naming a kit the inventory lacks.
///
/// Runs on the caller's thread, which already decodes the card at SI-6.
pub(super) fn refuge_facts(
    card: &[String],
    network: Network,
    approved_tip: Option<mr_codec::eval::Tip>,
    refuges: &Value,
    executors: &Value,
    inventory_kits: &[String],
) -> Result<Vec<RefugeFacts>, String> {
    let bad = || INVALID.to_owned();
    let tip = approved_tip.ok_or_else(bad)?;
    // Offline minting takes the create request's default minimum lead.
    let lead =
        mr_codec::eval::Lead::from_days(mr_codec::app::request::CreateRequest::default().min_lead);
    let list = refuges.as_array().ok_or_else(bad)?;
    for pair in executors.as_array().ok_or_else(bad)? {
        for side in ["heir", "executor"] {
            let kit = pair[side].as_str().ok_or_else(bad)?;
            if !inventory_kits.iter().any(|k| k == kit) {
                return Err(bad());
            }
        }
    }
    let card = mr_codec::chunked::decode_strings(card, network).map_err(|_| bad())?;
    if list.len() != card.shape_count() {
        return Err(bad());
    }
    let mut out = Vec::new();
    for (k, r) in list.iter().enumerate() {
        let epoch = r["epoch"].as_u64().ok_or_else(bad)?;
        let shape = card.shape(k).map_err(|_| bad())?;
        // Match kits::refuges, including its fallback when no epoch can receive.
        let expected = shape
            .evaluator()
            .try_first_receivable_epoch(tip, lead)
            .map_err(|_| bad())?
            .unwrap_or(0);
        if epoch != expected {
            return Err(bad());
        }
        let sets = shape.card_seat_map().key_sets_to_card(
            &shape
                .evaluator()
                .member_key_sets(epoch, 0)
                .map_err(|_| bad())?,
        );
        let paths = r["paths"].as_array().ok_or_else(bad)?;
        if paths.len() != sets.len() {
            return Err(bad());
        }
        let mut rows = Vec::new();
        for ((p, q), v) in sets.into_iter().zip(paths) {
            let mut seats = BTreeSet::new();
            for s in v["seats"].as_array().ok_or_else(bad)? {
                seats.insert(u8::try_from(s.as_u64().ok_or_else(bad)?).map_err(|_| bad())?);
            }
            if seats != p.keys {
                return Err(bad());
            }
            rows.push(PathFacts {
                keys: p.keys,
                quorum: q,
                when: when_text(&v["opens"]).ok_or_else(bad)?,
            });
        }
        out.push(RefugeFacts {
            title: title(&r["name"], r["shape"].as_u64().unwrap_or(k as u64)),
            paths: rows,
        });
    }
    Ok(out)
}

/// What one kit holds, for [`recovery_rows`].
pub(super) struct KitFacts {
    pub title: String,
    /// Each seed item: the slot ("seed K", "hot X", "root 1") and whether its copies were read back.
    pub seeds: Vec<(String, bool)>,
    /// The kit holds an `mr1` card item.
    pub card: bool,
    /// The seats it holds an mk1 plate for.
    pub plates: BTreeSet<u8>,
}

/// The kit facts of an inventory's `(kit, label, value)` items, in order of first appearance.
/// `copies(i)` is the copy list of item `i` (None: no such item); an item is verified when that
/// list is not empty. `plates` maps a seat to its mk1 strings. The "Extra plates" kit is no holder
/// kit. A seed, root or hot item records its slot and whether it is verified; an `mr1` item marks
/// the card; an `mk1` item records each seat whose plate strings contain it.
pub(super) fn kit_facts<'a>(
    items: &[(String, String, String)],
    copies: &dyn Fn(usize) -> Option<&'a [&'static str]>,
    plates: &BTreeMap<u8, Vec<String>>,
) -> Vec<KitFacts> {
    let mut kits: Vec<KitFacts> = Vec::new();
    for (idx, (kit, _, value)) in items.iter().enumerate() {
        if kit == "Extra plates" {
            continue;
        }
        let at = match kits.iter().position(|k| &k.title == kit) {
            Some(a) => a,
            None => {
                kits.push(KitFacts {
                    title: kit.clone(),
                    seeds: Vec::new(),
                    card: false,
                    plates: BTreeSet::new(),
                });
                kits.len() - 1
            }
        };
        match super::backups_r2::kind_of(value) {
            "seed" | "root" | "hot" => kits[at]
                .seeds
                .push((value.clone(), copies(idx).is_some_and(|c| !c.is_empty()))),
            "mr1" => kits[at].card = true,
            "mk1" => {
                for (seat, strings) in plates {
                    if strings.contains(value) {
                        kits[at].plates.insert(*seat);
                    }
                }
            }
            _ => {}
        }
    }
    kits
}

/// `<who>` for a path: mr-codec's quorum text over `name`d seats; when every key signs, "`<seat>`
/// alone", "`<a>`, `<b>` and `<c>` together" or "no key needed". A seed at several of the seats is
/// named once more at the end, with their number.
fn who(q: &Quorum, keys: &BTreeSet<u8>, name: &dyn Fn(u8) -> String) -> String {
    let text = q.text(keys, name).unwrap_or_else(|| {
        let names: Vec<String> = keys.iter().map(|k| name(*k)).collect();
        match names.as_slice() {
            [] => "no key needed".to_owned(),
            [one] => format!("{one} alone"),
            [init @ .., last] => format!("{} and {last} together", init.join(", ")),
        }
    });
    let mut held: BTreeMap<String, usize> = BTreeMap::new();
    for k in keys {
        *held.entry(name(*k)).or_default() += 1;
    }
    held.iter()
        .filter(|(_, n)| **n > 1)
        .fold(text, |text, (who, n)| {
            text + " (" + who + " holds " + &n.to_string() + " of these keys)"
        })
}

/// The ways to spend, one line each, for the review before any seed.
pub(super) fn spend_lines(facts: &[RefugeFacts], name: &dyn Fn(u8) -> String) -> Vec<String> {
    facts
        .iter()
        .flat_map(|r| {
            r.paths.iter().map(|p| {
                format!(
                    "- {}: {}, {}",
                    r.title,
                    who(&p.quorum, &p.keys, name),
                    p.when
                )
            })
        })
        .collect()
}

/// The seats P's first minimal key set takes (4.4): `Sets` its first set, `Groups` `mand` plus each
/// group's first k seats in seat order, `Over` every key.
fn chosen(p: &PathFacts) -> BTreeSet<u8> {
    match &p.quorum {
        Quorum::Sets(v) => v.first().cloned().unwrap_or_default(),
        Quorum::Groups { mand, groups } => {
            let mut s = mand.clone();
            for (k, g) in groups {
                s.extend(g.iter().take(*k).copied());
            }
            s
        }
        Quorum::Over => p.keys.clone(),
    }
}

/// The kits of `held` in inventory order, an Executor-mode heir's and its executor's as one.
fn units(
    held: &BTreeSet<usize>,
    kits: &[KitFacts],
    executors: &[(String, String)],
) -> Vec<Vec<usize>> {
    let at = |t: &String| kits.iter().position(|k| &k.title == t);
    let pairs: Vec<(usize, usize)> = executors
        .iter()
        .filter_map(|(h, e)| Some((at(h)?, at(e)?)))
        .filter(|(h, e)| held.contains(h) && held.contains(e))
        .collect();
    held.iter()
        .filter(|i| !pairs.iter().any(|(_, e)| e == *i))
        .map(|&i| {
            let mut v = vec![i];
            v.extend(pairs.iter().filter(|(h, _)| *h == i).map(|(_, e)| *e));
            v
        })
        .collect()
}

/// SI-8's and the receipt's rows, refuge by refuge in shape order, paths in mr-codec order.
/// Restorable (4.4 plus ruling R-11; PARK-FOR-BRIAN): every seat of the chosen key set has its seed
/// (or its root's plate) read back in some kit, and some kit among the holders (the executor's
/// kit joins its heir's) holds the card and an mk1 plate for every seat of the path whose seed no
/// holder holds. With the skip nothing is restorable.
pub(super) fn recovery_rows(
    facts: &[RefugeFacts],
    name: &dyn Fn(u8) -> String,
    seed_slots: &BTreeMap<u8, Vec<String>>,
    kits: &[KitFacts],
    executors: &[(String, String)],
    skip: bool,
) -> Vec<RecoveryRow> {
    let holds = |kit: &KitFacts, seat: u8, verified: bool| {
        seed_slots.get(&seat).is_some_and(|slots| {
            kit.seeds
                .iter()
                .any(|(slot, ok)| slots.contains(slot) && (*ok || !verified))
        })
    };
    let mut rows = Vec::new();
    for r in facts {
        for p in &r.paths {
            let take = chosen(p);
            let mut ok = !take.is_empty();
            let mut held: BTreeSet<usize> = BTreeSet::new();
            for &seat in &take {
                let verified: Vec<usize> = (0..kits.len())
                    .filter(|&i| holds(&kits[i], seat, true))
                    .collect();
                ok &= !verified.is_empty();
                held.extend((0..kits.len()).filter(|&i| holds(&kits[i], seat, false)));
            }
            for (heir, exec) in executors {
                let h = kits.iter().position(|k| &k.title == heir);
                let e = kits.iter().position(|k| &k.title == exec);
                if let (Some(h), Some(e)) = (h, e) {
                    if held.contains(&h) {
                        held.insert(e);
                    }
                }
            }
            // The seeds of `take`, read back, and the card in a kit with a plate for every seat of
            // the path whose seed `set` does not hold.
            let enough = |set: &BTreeSet<usize>| {
                let missing: Vec<u8> = p
                    .keys
                    .iter()
                    .copied()
                    .filter(|&s| !set.iter().any(|&i| holds(&kits[i], s, false)))
                    .collect();
                take.iter()
                    .all(|&s| set.iter().any(|&i| holds(&kits[i], s, true)))
                    && set.iter().any(|&i| {
                        kits[i].card && missing.iter().all(|s| kits[i].plates.contains(s))
                    })
            };
            ok &= enough(&held);
            let from = if ok && !skip {
                format!(
                    "{}.{}",
                    restored_from(kits, &units(&held, kits, executors), &enough),
                    choice(p)
                )
            } else {
                String::new()
            };
            rows.push(RecoveryRow {
                refuge: r.title.clone(),
                path: format!("{}, {}", who(&p.quorum, &p.keys, name), p.when),
                holders: held.iter().map(|&i| kits[i].title.clone()).collect(),
                restorable: ok && !skip,
                from,
            });
        }
    }
    rows
}

/// "Other keys of this path do too", when [`chosen`]'s are one choice of several.
fn choice(p: &PathFacts) -> &'static str {
    match &p.quorum {
        Quorum::Sets(v) if v.len() < 2 => "",
        Quorum::Groups { groups, .. } if groups.iter().all(|(k, g)| *k >= g.len()) => "",
        Quorum::Sets(_) | Quorum::Groups { .. } => {
            " This is one choice of several: other keys of this path open it too."
        }
        Quorum::Over => " Fewer of them may be enough.",
    }
}

/// SI-8's words after "Restored from: ": each smallest set of kits for which `enough` holds, the
/// kits of one set "together", the sets joined by ", or" (three at most, then "or others of these
/// kits"), in inventory kit order. `units` are the kits a set takes as one: an Executor-mode
/// heir's with its executor's.
fn restored_from(
    kits: &[KitFacts],
    units: &[Vec<usize>],
    enough: &dyn Fn(&BTreeSet<usize>) -> bool,
) -> String {
    let n = units.len().min(16);
    let mut masks: Vec<u32> = (1..1u32 << n).collect();
    // Fewest kits first, then by the first kit of the inventory.
    masks.sort_by_key(|m| (m.count_ones(), std::cmp::Reverse(m.reverse_bits())));
    let mut found: Vec<u32> = Vec::new();
    for m in masks {
        if found.iter().any(|f| f & m == *f) {
            continue;
        }
        let set = (0..n)
            .filter(|i| (m >> i) & 1 == 1)
            .flat_map(|i| units[i].iter().copied())
            .collect();
        if enough(&set) {
            found.push(m);
        }
    }
    let text = |m: &u32| {
        let set: BTreeSet<usize> = (0..n)
            .filter(|i| (m >> i) & 1 == 1)
            .flat_map(|i| units[i].iter().copied())
            .collect();
        let names: Vec<String> = set
            .iter()
            .map(|i| format!("{}'s kit", kits[*i].title))
            .collect();
        match names.as_slice() {
            [one] => one.clone(),
            _ => format!("{} together", mr_codec::seeds::and_list(&names)),
        }
    };
    let mut out: Vec<String> = found.iter().take(3).map(text).collect();
    if found.len() > 3 {
        out.push("others of these kits".to_owned());
    }
    out.join(", or ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &[u8]) -> BTreeSet<u8> {
        v.iter().copied().collect()
    }

    fn kit(title: &str, seeds: &[(&str, bool)], card: bool, plates: &[u8]) -> KitFacts {
        KitFacts {
            title: title.into(),
            seeds: seeds.iter().map(|(s, ok)| ((*s).into(), *ok)).collect(),
            card,
            plates: set(plates),
        }
    }

    fn slots(n: u8) -> BTreeMap<u8, Vec<String>> {
        (0..n)
            .map(|i| (i, vec![format!("seed {}", (b'A' + i) as char)]))
            .collect()
    }

    fn refuge(q: Quorum, keys: &[u8]) -> Vec<RefugeFacts> {
        vec![RefugeFacts {
            title: "Family".into(),
            paths: vec![PathFacts {
                keys: set(keys),
                quorum: q,
                when: "any time".into(),
            }],
        }]
    }

    #[test]
    fn empty_signer_selection_does_not_prove_recovery() {
        // No signing set was demonstrated, so this path cannot be called checked.
        let rows = recovery_rows(
            &refuge(Quorum::Sets(vec![set(&[])]), &[]),
            &name,
            &slots(0),
            &[],
            &[],
            false,
        );
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].restorable);
    }

    fn name(i: u8) -> String {
        format!("seed {}", (b'A' + i) as char)
    }

    #[test]
    fn ms_receipt_keyless_path() {
        let facts = refuge(Quorum::Over, &[]);
        let rows = recovery_rows(&facts, &name, &slots(0), &[], &[], false);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].restorable);
    }

    /// Pm25 (4.4): holders by quorum kind. `Sets` takes the first set, `Groups` the mandatory seats
    /// and the first k of each group, `Over` every seat; under the skip nothing is restorable.
    #[test]
    fn ms_receipt_recovery_holders_by_quorum_kind() {
        let kits: Vec<KitFacts> = (0..5u8)
            .map(|i| {
                let s = format!("seed {}", (b'A' + i) as char);
                kit(
                    &format!("K{i}"),
                    &[(s.as_str(), true)],
                    i == 0,
                    if i == 0 { &[3, 4] } else { &[] },
                )
            })
            .collect();
        let rows = |q: Quorum, keys: &[u8], skip: bool| {
            recovery_rows(&refuge(q, keys), &name, &slots(5), &kits, &[], skip)
        };
        // Sets: the first set (seats 1 and 2), not the second.
        let r = rows(
            Quorum::Sets(vec![set(&[1, 2]), set(&[0, 3])]),
            &[0, 1, 2, 3],
            false,
        );
        assert_eq!(r[0].holders, ["K1", "K2"], "the first set only");
        // Groups: mand 0, then the first 2 of group {1,2,3,4} (seats 1 and 2), not all of them.
        let g = Quorum::Groups {
            mand: set(&[0]),
            groups: vec![(2, set(&[1, 2, 3, 4]))],
        };
        let r = rows(g, &[0, 1, 2, 3, 4], false);
        assert_eq!(
            r[0].holders,
            ["K0", "K1", "K2"],
            "mand plus the first k of each group"
        );
        assert!(
            r[0].restorable,
            "K0 holds the card and every seat is seeded"
        );
        // Over: every seat.
        let r = rows(Quorum::Over, &[0, 1, 2], false);
        assert_eq!(r[0].holders, ["K0", "K1", "K2"]);
        // The skip: no path is restorable.
        let r = rows(Quorum::Over, &[0, 1, 2], true);
        assert!(!r[0].restorable);
    }

    /// Pm42 (R-11, PARK-FOR-BRIAN provisional): a path whose seats lack a seed in some kit or a
    /// plate in a holder's kit is not restorable. The seed rule alone is isolated in Pm43.
    #[test]
    fn ms_recovery_seat_without_kit_seed_not_restorable() {
        // Seat 1's seed is in no kit; seat 0's kit holds the card and seat 1's mk1 plate.
        let kits = vec![
            kit("A", &[("seed A", true)], true, &[1]),
            kit("C", &[("seed C", true)], false, &[]),
        ];
        let q = Quorum::Sets(vec![set(&[0, 1]), set(&[0, 2]), set(&[1, 2])]);
        let r = recovery_rows(&refuge(q, &[0, 1, 2]), &name, &slots(3), &kits, &[], false);
        assert!(
            !r[0].restorable,
            "seat 2 has no plate in a holder's kit either, so this is not restorable: {r:?}"
        );
        // With seat 1's seed read back in kit B, the same path restores.
        let kits = vec![
            kit("A", &[("seed A", true)], true, &[1]),
            kit("B", &[("seed B", true)], false, &[]),
        ];
        let q = Quorum::Sets(vec![set(&[0, 1]), set(&[0, 2]), set(&[1, 2])]);
        let r = recovery_rows(&refuge(q, &[0, 1, 2]), &name, &slots(3), &kits, &[], false);
        assert!(
            !r[0].restorable,
            "seat 2 has no plate in a holder's kit: {r:?}"
        );
        let kits = vec![
            kit("A", &[("seed A", true)], true, &[2]),
            kit("B", &[("seed B", true)], false, &[]),
        ];
        let q = Quorum::Sets(vec![set(&[0, 1]), set(&[0, 2]), set(&[1, 2])]);
        let r = recovery_rows(&refuge(q, &[0, 1, 2]), &name, &slots(3), &kits, &[], false);
        assert!(r[0].restorable, "{r:?}");
    }

    /// Pm43 (4.4 / R-11, review fix of Pm42): every missing seat has a plate in the card kit, so only the
    /// "chosen seat has a read-back seed" rule and the executor join decide.
    #[test]
    fn recovery_needs_the_remaining_seats_plate_with_the_card() {
        let paths = refuge(Quorum::Sets(vec![set(&[0, 1])]), &[0, 1, 2]);
        let run = |plates: &[u8]| {
            let kits = [
                kit("A", &[("seed A", true)], true, plates),
                kit("B", &[("seed B", true)], false, &[]),
            ];
            recovery_rows(&paths, &name, &slots(3), &kits, &[], false)[0].restorable
        };
        assert!(!run(&[]));
        assert!(!run(&[1]));
        assert!(run(&[2]));
    }

    #[test]
    fn ms_recovery_pm42_isolated_rules() {
        let q = || Quorum::Sets(vec![set(&[0, 1])]);
        let run = |kits: &[KitFacts], ex: &[(String, String)]| {
            recovery_rows(&refuge(q(), &[0, 1]), &name, &slots(2), kits, ex, false)[0].restorable
        };
        // Seat 1's seed is in no kit; seat 0's kit holds the card and seat 1's plate: not restorable.
        assert!(!run(&[kit("A", &[("seed A", true)], true, &[1])], &[]));
        // Seat 1's seed is in kit B but was not read back: not restorable.
        assert!(!run(
            &[
                kit("A", &[("seed A", true)], true, &[1]),
                kit("B", &[("seed B", false)], false, &[])
            ],
            &[]
        ));
        // Read back: restorable.
        assert!(run(
            &[
                kit("A", &[("seed A", true)], true, &[1]),
                kit("B", &[("seed B", true)], false, &[])
            ],
            &[]
        ));
        // Executor join: the heir's kit holds seed A; the executor's kit holds the card and the
        // plate for seat 1 (whose seed is in kit B). Restorable only through the executor.
        let kits = [
            kit("H", &[("seed A", true)], false, &[]),
            kit("X", &[], true, &[1]),
            kit("B", &[("seed B", true)], false, &[]),
        ];
        let ex = [("H".to_owned(), "X".to_owned())];
        assert!(run(&kits, &ex));
        assert!(!run(&kits, &[]));
    }

    /// Pm44 (4.4 / R-11, review fix of s2 I2): the kit facts of an inventory. An mk1 item whose
    /// string is in a seat's plate list records that seat in its kit; an item with an empty copy
    /// list (or no record) is not verified; the "Extra plates" kit is no holder kit.
    #[test]
    fn ms_kit_facts_plates_verified_extra_plates() {
        let item = |k: &str, v: &str| (k.to_owned(), String::new(), v.to_owned());
        let items = vec![
            item("Dave", "seed A"),
            item("Dave", "mr1card"),
            item("Dave", "mk1plateone"),
            item("Erin", "seed B"),
            item("Erin", "root 1"),
            item("Extra plates", "mk1plateone"),
            item("Extra plates", "seed Z"),
        ];
        let plates: BTreeMap<u8, Vec<String>> = [
            (1u8, vec!["mk1plateone".to_owned()]),
            (2u8, vec!["mk1plateother".to_owned()]),
        ]
        .into_iter()
        .collect();
        let read: Vec<&'static str> = vec!["paper"];
        let none: Vec<&'static str> = Vec::new();
        let copies = |i: usize| match i {
            0 => Some(read.as_slice()),
            3 => Some(none.as_slice()),
            _ => None,
        };
        let kits = kit_facts(&items, &copies, &plates);
        let titles: Vec<&str> = kits.iter().map(|k| k.title.as_str()).collect();
        assert_eq!(titles, ["Dave", "Erin"], "Extra plates is no holder kit");
        assert!(kits[0].card && !kits[1].card);
        assert_eq!(kits[0].plates, set(&[1]), "mk1 plate recorded for its seat");
        assert!(kits[1].plates.is_empty());
        assert_eq!(kits[0].seeds, [("seed A".to_owned(), true)]);
        assert_eq!(
            kits[1].seeds,
            [("seed B".to_owned(), false), ("root 1".to_owned(), false)],
            "empty copies and no record are both unverified"
        );
    }

    /// R17 (SI-8): an Executor-mode heir's kit is listed with its executor's kit, once.
    #[test]
    fn ms_executor_heir_recovery_row() {
        let ex = [("Heidi".to_owned(), "Xavier".to_owned())];
        let kits = [
            kit("Dave", &[("seed A", true)], true, &[1]),
            kit("Heidi", &[("seed B", true)], false, &[]),
            kit("Xavier", &[], true, &[0]),
        ];
        let from = |v: &[u8]| {
            let q = Quorum::Sets(vec![set(v)]);
            recovery_rows(&refuge(q, &[0, 1]), &name, &slots(2), &kits, &ex, false)[0]
                .from
                .clone()
        };
        assert_eq!(from(&[1]), "Heidi's kit and Xavier's kit together.");
        assert_eq!(from(&[0]), "Dave's kit.");
        assert_eq!(
            from(&[0, 1]),
            "Dave's kit, Heidi's kit and Xavier's kit together."
        );
    }

    /// SI-8 says which kits are needed together, which stand in for one another, and that the
    /// keys it names are one choice of several.
    #[test]
    fn si8_names_the_kits_needed_together_and_the_choice() {
        const MORE: &str = " This is one choice of several: other keys of this path open it too.";
        let kits = [
            kit("Ann", &[("seed A", true)], true, &[0, 1, 2]),
            kit("Ben", &[("seed B", true)], true, &[0, 1, 2]),
            // A second copy of seed B, and one that was not read back.
            kit("Cy", &[("seed B", true), ("seed C", false)], false, &[]),
        ];
        let from = |q: Quorum, keys: &[u8]| {
            recovery_rows(&refuge(q, keys), &name, &slots(3), &kits, &[], false)[0]
                .from
                .clone()
        };
        let pairs = || vec![set(&[0, 1]), set(&[0, 2]), set(&[1, 2])];
        assert_eq!(
            from(Quorum::Sets(pairs()), &[0, 1, 2]),
            format!("Ann's kit and Ben's kit together, or Ann's kit and Cy's kit together.{MORE}")
        );
        // One key set: no other choice. Cy's kit has the seed but no wallet card.
        assert_eq!(from(Quorum::Sets(vec![set(&[1])]), &[1]), "Ben's kit.");
        assert_eq!(
            from(
                Quorum::Groups {
                    mand: set(&[]),
                    groups: vec![(1, set(&[0, 1]))]
                },
                &[0, 1]
            ),
            format!("Ann's kit.{MORE}")
        );
        assert_eq!(
            from(Quorum::Over, &[0, 1]),
            "Ann's kit and Ben's kit together, or Ann's kit and Cy's kit together. Fewer of them may be enough."
        );
        // A path that cannot be restored, or was not checked, names no kit.
        assert_eq!(from(Quorum::Sets(vec![set(&[2])]), &[2]), "");
    }

    #[test]
    fn who_text_for_every_key_signing() {
        let q = Quorum::Sets(vec![set(&[0])]);
        assert_eq!(who(&q, &set(&[0]), &name), "seed A alone");
        let q = Quorum::Sets(vec![set(&[0, 1, 2])]);
        assert_eq!(
            who(&q, &set(&[0, 1, 2]), &name),
            "seed A, seed B and seed C together"
        );
        let q = Quorum::Sets(vec![set(&[])]);
        assert_eq!(who(&q, &set(&[]), &name), "no key needed");
        // Seats 0 and 2 have one seed.
        let held = |k: u8| {
            if k == 1 {
                "seed C".to_owned()
            } else {
                "seed B".to_owned()
            }
        };
        let q = Quorum::Sets(vec![set(&[0, 1, 2])]);
        assert_eq!(
            who(&q, &set(&[0, 1, 2]), &held),
            "seed B, seed C and seed B together (seed B holds 2 of these keys)"
        );
    }

    #[test]
    fn when_text_forms() {
        use serde_json::json;
        assert_eq!(when_text(&json!([])).unwrap(), "any time");
        assert_eq!(
            when_text(&json!([{"time_lock": "2027-01-01"}, {"after_each_deposit": "2 weeks"}]))
                .unwrap(),
            "from 2027-01-01 (time lock), and 2 weeks after each deposit"
        );
        assert!(when_text(&json!([{"other": 1}])).is_none());
        assert_eq!(
            when_text(&json!([{"band": {"block": 1234567, "early": "after the year 9999", "late": "after the year 9999"}}]))
                .unwrap(),
            "estimated to open after the year 9999 (block 1,234,567)"
        );
    }
}

#[test]
fn approval_tip_binds_recovery_epoch_even_when_seats_repeat() {
    // M6 single-card vector: owner @0, heir @1 after height 1,260,000.
    // At 900,000 the first epoch is still receivable with 30 days' lead.
    let card = ["mr1pqtz7g65x9ql27ejqpqggqpsfs2ye5hdsqyeeuqdlnd53qja4rke".to_owned()];
    let check = |epoch: u64| {
        let facts = serde_json::json!([{"epoch":epoch, "paths":[
            {"seats":[0], "opens":[]}, {"seats":[1], "opens":[]}
        ]}]);
        refuge_facts(
            &card,
            Network::Main,
            Some(mr_codec::eval::Tip {
                height: 900_000,
                time: 1_800_000_000,
            }),
            &facts,
            &serde_json::json!([]),
            &[],
        )
    };
    assert!(check(0).is_ok());
    assert!(check(1).is_err());
}

/// E-SIT-96: a name that hides something is no title; the joiners of some languages are not
/// hidden.
#[test]
fn ms_hidden_name_is_no_title() {
    let shown = |n: &str| title(&serde_json::json!(n), 3);
    for bad in [
        "a\u{202e}b",
        "a\u{200b}",
        "\u{feff}a",
        "a\nb",
        "\u{2066}x",
        "",
    ] {
        assert_eq!(shown(bad), "Refuge 3", "{bad:?}");
    }
    for good in [
        "Home",
        "Ferienhaus \u{e9}",
        "\u{65e5}\u{672c}",
        "a\u{200c}b",
        "a\u{200d}b",
    ] {
        assert_eq!(shown(good), good);
    }
}
