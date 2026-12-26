//! A later card's new seat and the check lines of the kits.
//!
//! An mk1 plate names the wallets it was made for. After an addendum or a
//! successor with a new seat the plates a kit already has name the older
//! card alone; the new card's wallets are named by the new seat's plate. So
//! a kit whose own seed fills the new seat gets that seat's plate too, and
//! every check line asks for it. These rows keep a store of what each
//! holder has (exactly what the kit sheets list, card by card) and run the
//! printed lines with it.

use crate::fj1_common::*;
use crate::m11_common::{err, out};
use std::collections::BTreeMap;

/// What one holder has.
#[derive(Default, Clone)]
struct Kit {
    plates: Vec<String>,
    checks: Vec<String>,
    seeds: Vec<String>,
}

/// The names in a plate line's last "(kit …)" or "(kits …: one plate each)".
fn line_kits(l: &str) -> Vec<String> {
    let t = l.rsplit_once("(kit").expect("the kits").1;
    t.trim_start_matches('s')
        .trim_end_matches(')')
        .split(':')
        .next()
        .expect("names")
        .split(',')
        .map(|x| x.trim().to_owned())
        .collect()
}

/// The plates the sheets of `m` give kit `kit`; with `new`, also those of
/// "if this kit is new to this set": one the run cannot make is copied from
/// the card of `old` its line names, or with `mint` made untied.
fn sheet_plates(m: &Made, kit: &str, new: bool, old: &[&Made], mint: bool) -> Vec<String> {
    m.lines()
        .iter()
        .filter(|l| {
            l.starts_with("kit mk1 plate for seat @")
                || (new && l.starts_with("if new to this set, mk1 plate for "))
        })
        .filter(|l| line_kits(l).iter().any(|k| k == kit))
        .map(|l| {
            let Some((_, t)) = l.split_once(": copy seat @") else {
                return plate_of(&mk_cmd_of(l));
            };
            let seat: u8 = t.split('\'').next().unwrap().parse().expect("a seat");
            let d = t.split_once("of card ").expect("a card").1;
            let from = old
                .iter()
                .find(|o| d.starts_with(&o.digest))
                .expect("the card is given");
            // A seat every seed's holder has: its plate is an extra one.
            let heads = [
                format!("kit mk1 plate for seat @{seat}:"),
                format!("extra plate for seat @{seat}:"),
            ];
            let tied = from
                .lines()
                .iter()
                .find(|l| heads.iter().any(|h| l.starts_with(h.as_str())))
                .map(|l| plate_of(&mk_cmd_of(l)))
                .unwrap_or_else(|| panic!("no plate of seat @{seat}:\n{}", from.stdout));
            if mint { untied_of(&tied) } else { tied }
        })
        .collect()
}

/// The names of `m`'s kits.
fn kit_names(m: &Made) -> Vec<String> {
    m.lines()
        .iter()
        .filter_map(|l| l.strip_prefix("kit "))
        .filter_map(|l| l.split_once(" (").map(|(n, _)| n.to_owned()))
        .filter(|n| !n.contains(' '))
        .collect()
}

/// Every holder's kit after each card of `chain`.
fn stores(chain: &[&Made], seeds: &[Row<'_>], mint: bool) -> BTreeMap<String, Kit> {
    let mut now: BTreeMap<String, Kit> = BTreeMap::new();
    for (c, m) in chain.iter().enumerate() {
        for name in kit_names(m) {
            let new = !now.contains_key(&name);
            let k = now.entry(name.clone()).or_default();
            k.plates
                .extend(sheet_plates(m, &name, new, &chain[..c], mint));
            k.checks.extend(m.seat_checks(&name));
        }
    }
    with_seeds(now, seeds)
}

/// Every holder's kit made from the last card's sheets alone, each kit new
/// to the set.
fn new_stores(chain: &[&Made], seeds: &[Row<'_>]) -> BTreeMap<String, Kit> {
    let (m, old) = chain.split_last().expect("a card");
    let kits = kit_names(m)
        .into_iter()
        .map(|name| {
            let k = Kit {
                plates: sheet_plates(m, &name, true, old, false),
                checks: m.seat_checks(&name),
                seeds: Vec::new(),
            };
            (name, k)
        })
        .collect();
    with_seeds(kits, seeds)
}

fn with_seeds(mut kits: BTreeMap<String, Kit>, seeds: &[Row<'_>]) -> BTreeMap<String, Kit> {
    for (_, who, words) in seeds {
        if let Some(k) = kits.get_mut(*who) {
            k.seeds.extend(words.iter().cloned());
        }
    }
    kits
}

/// Runs the check of `chain`'s last card at every kit, with what the kit has
/// and every other card given; the kits it is refused at, each with its
/// first refusal line.
fn refused(chain: &[&Made], kits: &BTreeMap<String, Kit>) -> Vec<String> {
    let (last, old) = chain.split_last().expect("a card");
    let mut bad = Vec::new();
    for (name, k) in kits {
        if !kit_names(last).contains(name) {
            continue;
        }
        let mut c = Cmd::new("verify").card(last).net();
        for o in old {
            c = c.flag_card(o);
        }
        if !k.seeds.is_empty() {
            c = c.seeds(&k.seeds);
        }
        if !k.plates.is_empty() {
            c = c.keys(&k.plates);
        }
        let o = c.checks(&k.checks).go();
        if o.status.code() != Some(0) {
            let e = err(&o);
            let first = e.lines().find(|l| l.starts_with("mr: ")).unwrap_or("?");
            bad.push(format!("{name}: {:?} {first}", o.status.code()));
        } else {
            assert!(out(&o).contains("verify: passed"), "{}", out(&o));
        }
    }
    bad
}

/// The seeds that come with a card: its place in the chain, the kit's name,
/// and the words.
type Row<'a> = (usize, &'a str, Vec<String>);

fn n_seeds(more: Vec<Row<'static>>) -> Vec<Row<'static>> {
    let mut v: Vec<Row<'static>> = vec![
        (0, "alice", vec![words('B', 0)]),
        (0, "bob", vec![words('C', 1)]),
        (0, "carol", vec![words('F', 2)]),
    ];
    v.extend(more);
    v
}

/// Each chain and its seeds; the chains whose last card brings a new seat,
/// a changed one, all of them, a hot one, or none.
fn chains() -> Vec<(&'static str, Vec<Made>, Vec<Row<'static>>)> {
    use crate::fj2_common::{fx, fxwords, ra, rn, rrm, rs, rs2, rsa, rsp};
    use crate::root_fixtures::FX1;
    let dan = |c: usize| (c, "dan", vec![words('G', 3)]);
    let carol = |c: usize| (c, "carol", vec![words('H', 2)]);
    let n = n();
    let (a, s_, r, ax) = (a(&n), s_(&n), r(&n), ax(&n));
    let (sa, a2) = (sa(&n, &a), a2(&n, &a));
    // A made with alice holding both its seats, then A2.
    let all_rs = "alice=creator:B,G";
    let ga = create(&swap(a_args(&n, &[]), "alice=creator:B", all_rs));
    let ga2 = crate::fj1_common::a2(&n, &ga);
    let np = np();
    let ap = ap(&np);
    let a2p = a2p(&np, &ap);
    let s_np = s_args(&np, &s(&["--no-other-addenda"]), "bob=heir:C", &[]);
    let hn = hn();
    let (hn1, ah) = (hn1(&hn), ah(&hn));
    let hot = || {
        vec![
            (0, "alice", vec![words('B', 0), words('D', 1)]),
            (0, "bob", vec![words('D', 1)]),
            dan(1),
        ]
    };
    let rn = rn();
    let (ra, rs, rs2, rrm, rsp) = (ra(&rn), rs(&rn), rs2(&rn), rrm(&rn), rsp(&rn));
    let rsa = rsa(&rs, &rn);
    let _ = fx;
    let root = |more: Vec<Row<'static>>| {
        let mut v = vec![
            (0, "alice", vec![fxwords(&FX1, 'B'), fxwords(&FX1, 'D')]),
            (0, "bob", vec![fxwords(&FX1, 'D')]),
        ];
        v.extend(more);
        v
    };
    let gina = |c: usize| (c, "gina", vec![words('G', 2)]);
    vec![
        ("N", vec![n.clone()], n_seeds(vec![])),
        ("N, A", vec![n.clone(), a.clone()], n_seeds(vec![dan(1)])),
        ("N, S", vec![n.clone(), s_.clone()], n_seeds(vec![carol(1)])),
        ("N, R", vec![n.clone(), r], n_seeds(vec![])),
        (
            "N, AX",
            vec![n.clone(), ax],
            n_seeds(vec![(1, "alice", vec![words('F', 2)])]),
        ),
        (
            "N, A, SA",
            vec![n.clone(), a.clone(), sa],
            n_seeds(vec![dan(1), carol(2)]),
        ),
        (
            "N, A, A2",
            vec![n.clone(), a, a2],
            n_seeds(vec![dan(1), (2, "alice", vec![words('G', 3)])]),
        ),
        (
            "N, A with alice at both seats, A2",
            vec![n, ga, ga2],
            n_seeds(vec![dan(1), (1, "alice", vec![words('G', 3)])]),
        ),
        (
            "NP, AP",
            vec![np.clone(), ap.clone()],
            n_seeds(vec![dan(1)]),
        ),
        (
            "NP, SP",
            vec![np.clone(), create(&s_np)],
            n_seeds(vec![carol(1)]),
        ),
        (
            "NP, AP, A2P",
            vec![np, ap, a2p],
            n_seeds(vec![dan(1), (2, "alice", vec![words('G', 3)])]),
        ),
        ("HN", vec![hn.clone()], hot()),
        ("HN, HN1", vec![hn.clone(), hn1], hot()),
        ("HN, AH", vec![hn, ah], hot()),
        ("RN, RA", vec![rn.clone(), ra], root(vec![gina(1)])),
        (
            "RN, RS",
            vec![rn.clone(), rs.clone()],
            root(vec![(1, "bob", vec![words('H', 1)])]),
        ),
        (
            "RN, RS2",
            vec![rn.clone(), rs2],
            root(vec![
                (1, "alice", vec![words('C', 0)]),
                (1, "bob", vec![words('H', 1)]),
            ]),
        ),
        ("RN, RRm", vec![rn.clone(), rrm], root(vec![])),
        ("RN, RSp", vec![rn.clone(), rsp], root(vec![])),
        (
            "RN, RS, RSA",
            vec![rn, rs, rsa],
            root(vec![(1, "bob", vec![words('H', 1)]), gina(2)]),
        ),
    ]
}

#[test]
fn every_kit_passes_its_check_of_a_later_card() {
    let mut bad = Vec::new();
    for (what, cards, seeds) in chains() {
        let chain: Vec<&Made> = cards.iter().collect();
        for b in refused(&chain, &stores(&chain, &seeds, false)) {
            bad.push(format!("{what}: {b}"));
        }
        for b in refused(&chain, &new_stores(&chain, &seeds)) {
            bad.push(format!("{what}, a new kit: {b}"));
        }
    }
    assert!(bad.is_empty(), "refused as printed:\n{}", bad.join("\n"));
}

#[test]
fn a_kit_of_untied_plates_can_be_refused_as_its_lines_say() {
    let mut bad = Vec::new();
    for (what, cards, seeds) in chains() {
        let chain: Vec<&Made> = cards.iter().collect();
        for b in refused(&chain, &stores(&chain, &seeds, true)) {
            bad.push(format!("{what}: {b}"));
        }
        for m in chain {
            for l in m.lines().iter().filter(|l| l.contains(": copy seat @")) {
                holds(
                    l,
                    "from a kit of this set that holds one, or, only where none does, mint it: ",
                );
                holds(
                    l,
                    "; a plate made so names no card, and the check of a later card can refuse it (kit",
                );
            }
        }
    }
    // Only the third card's check: it has no new seat, and dan's untied
    // plates prove no older wallet right.
    assert_eq!(bad.len(), 3, "{}", bad.join("\n"));
    let whats = [
        "N, A, A2",
        "N, A with alice at both seats, A2",
        "NP, AP, A2P",
    ];
    for (b, what) in bad.iter().zip(whats) {
        let head = format!("{what}: dan: Some(1) mr: key plates of another wallet may be among");
        assert!(b.starts_with(&head), "{b}");
    }
}

/// Two shapes with no key in common, and an addendum of one key of each and
/// no new seat.
#[test]
fn an_addendum_across_two_wallets_with_no_new_seat() {
    let mut v = s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1))", "wsh(multi(2,@2,@3))"]),
        "--seat-map",
        "B,C,F,G",
        "--keys",
    ]);
    v.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        key('G', 3, 0),
    ]);
    let rs = [
        "alice=creator:B",
        "bob=cosigner:C",
        "carol=cosigner:F",
        "dan=cosigner:G",
    ];
    v.extend(roles(&rs));
    let p = create(&v);
    let mut v = s(&[
        "--addendum-to",
        &p.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@1,@2))"]),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('F', 2, 0)]);
    v.extend(roles(&rs[..3]));
    let q = create(&v);
    // No plate of any kit can name the new wallet, and there is no new seat
    // whose plate could: an open point, not a mend of this file.
    let chain = [&p, &q];
    let seeds = [
        (0, "alice", vec![words('B', 0)]),
        (0, "bob", vec![words('C', 1)]),
        (0, "carol", vec![words('F', 2)]),
    ];
    let bad = refused(&chain, &stores(&chain, &seeds, false));
    assert_eq!(bad.len(), 3, "{}", bad.join("\n"));
    for b in &bad {
        holds(
            b,
            "Some(1) mr: key plates of another wallet may be among these: ",
        );
    }
}

/// `line`'s command `verb`, filled from the kit `k` as the line's words say,
/// with `card` checked and every card of `others` given (the first in the
/// printed place, the rest after it).
fn printed(line: &str, verb: &str, card: &Made, others: &[&Made], k: &Kit) -> Vec<String> {
    let seeds = || k.seeds.clone();
    let mut fills = kit_fills(&k.seeds, &k.plates, &k.checks);
    let first: Vec<String> = others.first().map(|o| o.value()).into_iter().collect();
    let given = line.contains("--card CHAIN_CARD") || line.contains("--card MR1_CARD");
    let new = line.contains("NEW_CARD");
    fills.extend([
        ("NEW_CARD", card.strings.clone()),
        (
            "MR1_CARD",
            if new {
                first.clone()
            } else {
                card.strings.clone()
            },
        ),
        ("CHAIN_CARD", first),
        ("THEIR_SEEDS", seeds()),
        ("THEIR_OWN_SEED", seeds()),
        ("THEIR_KIT_MK1_PLATES", k.plates.clone()),
        ("THEIR_KIT_PLATES", k.plates.clone()),
        ("THEIR_KIT_SEAT_CHECKS", check_args(&k.checks)),
        ("THEIR_DEVICE_RECORD", Vec::new()),
    ]);
    let mut a = fill(&span_args(line, &format!("mr {verb} ")), &fills);
    if given {
        for o in others.iter().skip(1) {
            a.extend(["--card".to_owned(), o.value()]);
        }
    }
    a
}

/// Every check line that a later card and the kits print, run as printed
/// with what the kit's sheets list: none is refused. Beside it the holder
/// who has no plate of the new seat: refused, as the line says why.
#[test]
fn the_printed_lines_run_with_what_the_sheets_list() {
    let (mut bad, mut ran, mut without) = (Vec::new(), BTreeMap::new(), 0);
    for (what, cards, seeds) in chains() {
        let chain: Vec<&Made> = cards.iter().collect();
        let (last, old) = chain.split_last().expect("a card");
        if old.is_empty() {
            continue;
        }
        let kits = stores(&chain, &seeds, false);
        let before = stores(old, &seeds, false);
        for (name, k) in kits.iter().filter(|(n, _)| kit_names(last).contains(n)) {
            let mut lines: Vec<(&str, &str, String)> = Vec::new();
            for m in old {
                if kit_names(m).contains(name) {
                    lines.extend(
                        m.notes(name)
                            .into_iter()
                            .filter(|l| l.starts_with("When a newer card for this set"))
                            .map(|l| ("AT53", "verify", l)),
                    );
                }
            }
            lines.extend(
                last.notes(name)
                    .into_iter()
                    .filter(|l| l.starts_with("your check: `mr verify"))
                    .map(|l| ("your check", "verify", l)),
            );
            let closing = |l: &&String| l.trim_start_matches("- ").starts_with("each co-signer");
            lines.extend(
                last.lines()
                    .iter()
                    .map(|l| l.trim().to_owned())
                    .collect::<Vec<_>>()
                    .iter()
                    .filter(closing)
                    .map(|l| ("the closing list", "verify", l.clone())),
            );
            for (which, verb, l) in lines {
                let words = if which == "AT53" {
                    "your own new seat's too (the older plates name the older card)"
                } else {
                    mr_codec::chain_text::NEW_SEAT_PLATES
                };
                holds(&l, words);
                let o = run(&printed(&l, verb, last, old, k));
                *ran.entry(which).or_insert(0) += 1;
                if o.status.code() != Some(0) {
                    bad.push(format!("{what}: {name}: {which}: {}", err(&o)));
                }
                // The plates that came with the last card left out.
                let mut less = k.clone();
                less.plates = before
                    .get(name)
                    .map(|b| b.plates.clone())
                    .unwrap_or_default();
                if less.plates.is_empty() || less.plates == k.plates {
                    continue;
                }
                let o = run(&printed(&l, verb, last, old, &less));
                if err(&o).contains("mr: key plates of another wallet may be among these: ") {
                    assert_eq!(o.status.code(), Some(1));
                    without += 1;
                }
            }
        }
    }
    assert!(bad.is_empty(), "refused as printed:\n{}", bad.join("\n"));
    eprintln!("ran {ran:?}; refused without the new plate: {without}");
    for (which, n) in [("AT53", 30), ("your check", 4), ("the closing list", 40)] {
        assert!(ran.get(which).copied().unwrap_or(0) >= n, "{ran:?}");
    }
    assert!(without >= 6, "{without}");
}

/// On cards without fingerprints a kit's notes ask for its holder's device
/// record too. Given as the notes say, beside the kit's plates, it passes:
/// no note asks for the record of a seat whose plate the kit gets.
#[test]
fn a_device_record_goes_beside_the_kit_s_plates() {
    let (mut ran, mut both) = (0, 0);
    let mut bad = Vec::new();
    for (what, cards, seeds) in chains() {
        if !what.starts_with("NP") {
            continue;
        }
        let chain: Vec<&Made> = cards.iter().collect();
        let (last, old) = chain.split_last().expect("a card");
        for (name, mut k) in stores(&chain, &seeds, false) {
            if !kit_names(last).contains(&name) {
                continue;
            }
            let ask = "your own seat is confirmed only by your device record: export it from your signer at ";
            let mut asked = 0;
            let seat = |l: &String| {
                let t = l.strip_prefix("this kit also gets the mk1 plate of its own new seat @")?;
                t.split_once(',')?.0.parse::<u8>().ok()
            };
            // The own seats whose plate this card or an earlier one gives.
            let plated: Vec<u8> = chain
                .iter()
                .filter(|m| kit_names(m).contains(&name))
                .flat_map(|m| m.notes(&name))
                .filter_map(|l| seat(&l))
                .collect();
            let here = last.notes(&name).iter().any(|l| seat(l).is_some());
            for l in last.notes(&name) {
                let Some(t) = l.strip_prefix(ask) else {
                    continue;
                };
                let (l, i) = [('B', 0), ('C', 1), ('F', 2), ('G', 3)]
                    .into_iter()
                    .find(|(_, i)| t.starts_with(&format!("{} (", path(*i, 0))))
                    .expect("a seat of the chain");
                assert!(!here, "{what}: {name}: asked for both");
                if plated.contains(&i) {
                    holds(
                        t,
                        "; where the kit has that seat's own mk1 plate, give the plate and no record",
                    );
                    continue;
                }
                k.plates.push(rec(l, i, 0));
                asked += 1;
            }
            // The records, or the plate, take the place of the kit's values.
            if asked + plated.len() > 0 {
                k.checks.clear();
            }
            both += plated.len();
            ran += asked;
            let one = BTreeMap::from([(name, k)]);
            let mut all = old.to_vec();
            all.push(last);
            bad.extend(
                refused(&all, &one)
                    .into_iter()
                    .map(|b| format!("{what}: {b}")),
            );
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(both >= 3, "{ran} {both}");
}

/// The line that checks the extra plates of one seed, run as printed on a
/// later card with the extra plates that card's sheet gives: they name it.
#[test]
fn the_extra_plates_line_of_a_later_card_runs() {
    let mut ran = 0;
    for (what, cards, seeds) in chains() {
        let last = cards.last().expect("a card");
        // Alice holds seeds B and D on these chains.
        let alice = seeds.iter().find(|(_, who, _)| *who == "alice");
        let [b, d] = &alice.expect("alice").2[..] else {
            continue;
        };
        for (l, other, words) in [("B", "SEED_D", d), ("D", "SEED_B", b)] {
            let line = last
                .lines()
                .iter()
                .find(|x| x.starts_with(&format!("for seed {l}: run `mr verify ")))
                .map(|x| x.to_string());
            let Some(line) = line else {
                continue;
            };
            let mut plates: Vec<String> = Vec::new();
            for x in last.lines() {
                let Some(t) = x.strip_prefix("extra mk1 plate for seat @") else {
                    continue;
                };
                if t.contains(&format!(" (seed {l})")) {
                    let head = format!("extra plate for seat @{}:", t.split(' ').next().unwrap());
                    let cmd = last
                        .lines()
                        .iter()
                        .find(|y| y.starts_with(&head))
                        .unwrap()
                        .to_string();
                    plates.push(plate_of(&mk_cmd_of(&cmd)));
                }
            }
            assert!(!plates.is_empty(), "{what}: {l}");
            let fills = [
                ("MR1_CARD", last.strings.clone()),
                ("EXTRA_PLATE_1", plates[..1].to_vec()),
                ("EXTRA_PLATE_2", plates[1..].to_vec()),
                (other, vec![words.clone()]),
            ];
            let o = run(&fill(&span_args(&line, "mr verify "), &fills));
            assert_eq!(o.status.code(), Some(0), "{what}: {l}: {}", err(&o));
            ran += usize::from(cards.len() > 1);
        }
    }
    assert!(ran >= 6, "{ran}");
}
