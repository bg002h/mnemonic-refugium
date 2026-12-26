//! A later card's new seat and the check lines of the kits.
//!
//! An mk1 plate names the wallets it was made for. After an addendum or a
//! successor with a new seat the plates a kit already has name the older
//! card alone; the new card's wallets are named by the new seat's plate. So
//! a kit whose own seed fills the new seat gets that seat's plate too, and
//! every check line asks for it. These rows keep a store of what each
//! holder has (exactly what the kit sheets list, card by card) and run the
//! printed lines with it.
//!
//! A shape of an addendum over the keys of wallets that no plate ties
//! together, itself with no new seat, has no such plate: `create` warns of
//! it, and the ways out that it names are run.

use crate::fj1_common::*;
use crate::m11_common::{err, out};
use std::collections::BTreeMap;

/// What one holder has.
#[derive(Default, Clone)]
pub(crate) struct Kit {
    pub(crate) plates: Vec<String>,
    pub(crate) checks: Vec<String>,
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
pub(crate) fn kit_names(m: &Made) -> Vec<String> {
    m.lines()
        .iter()
        .filter_map(|l| l.strip_prefix("kit "))
        .filter_map(|l| l.split_once(" (").map(|(n, _)| n.to_owned()))
        .filter(|n| !n.contains(' '))
        .collect()
}

/// Every holder's kit after each card of `chain`.
pub(crate) fn stores(chain: &[&Made], seeds: &[Row<'_>], mint: bool) -> BTreeMap<String, Kit> {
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
pub(crate) fn new_stores(chain: &[&Made], seeds: &[Row<'_>]) -> BTreeMap<String, Kit> {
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
pub(crate) fn refused(chain: &[&Made], kits: &BTreeMap<String, Kit>) -> Vec<String> {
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
pub(crate) type Row<'a> = (usize, &'a str, Vec<String>);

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

/// The roles of [`two_wallets`].
const TWO_ROLES: [&str; 4] = [
    "alice=creator:B",
    "bob=cosigner:C",
    "carol=cosigner:F",
    "dan=cosigner:G",
];

/// Two shapes with no key in common.
fn two_wallets(more: &[&str]) -> Made {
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
    v.extend(roles(&TWO_ROLES));
    v.extend(s(more));
    create(&v)
}

/// The arguments of an addendum of `blocks` to `p`, over the keys `keys`.
fn across_args(p: &Made, blocks: &[&str], keys: &[String], rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--addendum-to",
        &p.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(blocks),
        "--keys",
    ]);
    v.extend(keys.iter().cloned());
    v.extend(roles(rs));
    v
}

fn two_seeds() -> Vec<Row<'static>> {
    vec![
        (0, "alice", vec![words('B', 0)]),
        (0, "bob", vec![words('C', 1)]),
        (0, "carol", vec![words('F', 2)]),
        (0, "dan", vec![words('G', 3)]),
    ]
}

/// The kits that `create`'s warning on an addendum whose checks are refused
/// names; none without that warning.
pub(crate) fn warned(stderr: &str) -> Vec<String> {
    let of: Vec<&str> = stderr
        .lines()
        .filter_map(|l| l.strip_prefix("warning: at the kit"))
        .collect();
    assert!(of.len() < 2, "{stderr}");
    let Some(l) = of.first() else {
        return Vec::new();
    };
    let l = l.trim_start_matches('s').strip_prefix(" of ").expect(l);
    let names = l.split_once(" `mr verify` of this addendum ").expect(l).0;
    names
        .replace(" and ", ", ")
        .split(", ")
        .map(str::to_owned)
        .collect()
}

/// What the warning, the note and the closing list say of why.
const WHY: &str = "exit 1, also when every plate is right: shape 0 (seats @1 and @2) takes keys from older wallets that no plate of KIT ties together, and none names its own wallet, as that shape has no new seat. No plate of KIT cures it";

/// The warning's first line after its reason.
const WAYS: &str = ": only plates made again could, `mr` refuses such a one beside the old plate of the same key, and untied ones can pass with wrong keys too. Do not use this addendum. Make a successor card in its place, or an addendum in which each such shape itself has a new seat, one that no card of this set has: that seat's mk1 plate names the shape's wallet, and a new seat in another shape does not help. A room successor keeps your seeds, ms1 plates, root plate and letters, and gives every seat a new round, so new keys, new addresses and new mk1 plates, with fresh room; the funds are swept into it and each signer registers the new card. First each holder exports their seat's key at its new path:";

/// An addendum of one key of each of two wallets and no new seat. No plate
/// of any kit can name the new wallet: `create` says so, on stderr, in the
/// kits' notes and in the closing list, and makes the card.
#[test]
fn an_addendum_across_two_wallets_with_no_new_seat() {
    for more in [&[][..], &["--no-fingerprints"]] {
        let mut more = more.to_vec();
        if !more.is_empty() {
            for i in ["@0", "@1", "@2", "@3"] {
                more.extend(["--accept-typed-letter", i]);
            }
        }
        let p = two_wallets(&more);
        lacks(&p.stderr, "of this addendum");
        let q = create(&across_args(
            &p,
            &["wsh(multi(2,@1,@2))"],
            &[key('C', 1, 0), key('F', 2, 0)],
            &TWO_ROLES[..3],
        ));
        let chain = [&p, &q];
        let bad = refused(&chain, &stores(&chain, &two_seeds(), false));
        assert_eq!(bad.len(), 3, "{}", bad.join("\n"));
        for b in &bad {
            holds(
                b,
                "Some(1) mr: key plates of another wallet may be among these: ",
            );
        }
        // The warning, whole.
        let v = crate::fj2_common::printed_value(&p);
        let want = [
            format!(
                "warning: at the kits of alice, bob and carol `mr verify` of this addendum with the kit's mk1 plates is refused, {}{WAYS}",
                WHY.replace("KIT", "theirs")
            ),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            "seat @1 (letter C): export its key at m/270028'/1'/33'".to_owned(),
            "seat @2 (letter F): export its key at m/270028'/1'/34'".to_owned(),
            "seat @3 (letter G): export its key at m/270028'/1'/35'".to_owned(),
            format!(
                "Then run `mr create --supersedes {v} --no-other-addenda --network testnet --room 16 --shapes <file> …`{}{}.",
                crate::fj2_common::AT18_FILE_SLOTS_LIT,
                crate::fj2_common::CONSENT_LIT
            ),
        ];
        let ls: Vec<&str> = q.stderr.lines().collect();
        let at = ls
            .iter()
            .position(|l| *l == want[0])
            .unwrap_or_else(|| panic!("no warning in:\n{}", q.stderr));
        assert_eq!(ls[at..at + want.len()], want);
        // The note beside each kit's check line, or first where it has none.
        let note = format!(
            "`mr verify` of this card with this kit's mk1 plates is refused, {}; make a successor card in its place: see the warning of the `create` run that made this card",
            WHY.replace("KIT", "this kit")
        );
        let mut beside = 0;
        for name in kit_names(&q) {
            let notes = q.notes(&name);
            let line = notes.iter().position(|l| l.starts_with("your check: `mr "));
            beside += usize::from(line.is_some());
            assert_eq!(notes[line.map_or(0, |x| x + 1)], note, "{name}");
        }
        assert_eq!(beside, if more.is_empty() { 0 } else { 2 });
        // The closing list, after the line that every holder runs.
        let ls = q.lines();
        let at = ls
            .iter()
            .position(|l| l.starts_with("  - each co-signer"))
            .expect("the line");
        assert_eq!(
            ls[at + 1],
            format!(
                "  - at the kits of alice, bob and carol that run is refused, {}; make a successor card in its place: see the warning of this run",
                WHY.replace("KIT", "theirs")
            )
        );
        // As the warning says: a second plate of one key is refused.
        let mut twice = stores(&chain, &two_seeds(), false);
        let named = tied_again(&q, &p, 1);
        for k in twice.values_mut() {
            k.plates.push(named.clone());
        }
        let bad = refused(&chain, &twice);
        for name in ["alice", "carol"] {
            let b = bad.iter().find(|b| b.starts_with(name)).expect(name);
            holds(b, "Some(2) mr: ");
            holds(b, "the same key is given twice; drop one");
        }
    }
}

/// What the warning says of plates, each run: none that a kit has passes;
/// one made again with the addendum's name passes, and still tells a wrong
/// key; untied ones pass with a wrong key too.
#[test]
fn only_plates_made_again_could_pass() {
    let mut more = vec!["--no-fingerprints"];
    for i in ["@0", "@1", "@2", "@3"] {
        more.extend(["--accept-typed-letter", i]);
    }
    let p = two_wallets(&more);
    let q = create(&across_args(
        &p,
        &["wsh(multi(2,@1,@2))"],
        &[key('C', 1, 0), key('F', 2, 0)],
        &TWO_ROLES[..3],
    ));
    let plate = |i: u8| plate_of(&p.mk_line(&format!("kit mk1 plate for seat @{i}:")));
    // Another seed's key at seat @2.
    let mut v = s(&["--shapes", &shapes(&["wsh(multi(2,@0,@1,@2))"])]);
    v.extend(s(&["--seat-map", "B,C,H", "--keys"]));
    v.extend([key('B', 0, 0), key('C', 1, 0), key('H', 2, 0)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=cosigner:C",
        "carol=cosigner:H",
    ]));
    let other = plate_of(&create(&v).mk_line("kit mk1 plate for seat @2:"));
    let wrong = untied_of(&other);
    let named = tied_again(&q, &p, 1);
    let old = [plate(0), plate(1), plate(2), plate(3)];
    let passes = |change: &[(usize, &String)]| {
        let mut plates = old.to_vec();
        for (i, x) in change {
            plates[*i] = (*x).clone();
        }
        let k = Kit {
            plates,
            ..Kit::default()
        };
        let bad = refused(&[&p, &q], &BTreeMap::from([("alice".to_owned(), k)]));
        for b in &bad {
            holds(b, "Some(1) mr: key plates of another wallet may be among");
        }
        bad.is_empty()
    };
    assert!(!passes(&[]));
    assert!(passes(&[(1, &named)]));
    assert!(!passes(&[(1, &named), (2, &wrong)]));
    let bare: Vec<String> = old.iter().map(|x| untied_of(x)).collect();
    let all: Vec<(usize, &String)> = bare.iter().enumerate().collect();
    assert!(passes(&all));
    let mut all = all;
    all[2] = (2, &wrong);
    assert!(passes(&all));
}

/// An addendum with a new seat in one shape, and another shape of one key of
/// each of two wallets: that shape has no new seat, so its check is refused
/// at every kit but the new holder's, whose plates this run makes. `create`
/// warns of it as of an addendum with no new seat. The new seat's letter
/// comes from `--word1`, or from a seed given on stdin.
#[test]
fn a_new_seat_in_another_shape_does_not_help() {
    let p = two_wallets(&[]);
    let mut rs = TWO_ROLES.to_vec();
    rs.push("erin=cosigner:H");
    let keys = [
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        key('H', 4, 0),
    ];
    let across = |blocks: &[&str]| across_args(&p, blocks, &keys, &rs);
    let mut seeds = two_seeds();
    seeds.push((1, "erin", vec![words('H', 4)]));
    let blocks = ["wsh(multi(2,@0,@4))", "wsh(multi(2,@1,@2))"];
    let word = ["--word1".to_owned(), format!("@4={}", word1('H', 4))];
    let seed = ["--seeds".to_owned(), words('H', 4)];
    let mut made = Vec::new();
    for more in [&word, &seed] {
        let mut a = across(&blocks);
        a.extend(more.iter().cloned());
        let q = create(&a);
        let chain = [&p, &q];
        let bad = refused(&chain, &stores(&chain, &seeds, false));
        let at: Vec<&str> = bad.iter().map(|b| b.split(':').next().unwrap()).collect();
        assert_eq!(at, ["alice", "bob", "carol", "dan"], "{}", bad.join("\n"));
        assert_eq!(warned(&q.stderr), at, "{}", q.stderr);
        let why = WHY.replace("shape 0", "shape 1");
        let v = crate::fj2_common::printed_value(&p);
        let want = [
            format!(
                "warning: at the kits of alice, bob, carol and dan `mr verify` of this addendum with the kit's mk1 plates is refused, {}{WAYS}",
                why.replace("KIT", "theirs")
            ),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            "seat @1 (letter C): export its key at m/270028'/1'/33'".to_owned(),
            "seat @2 (letter F): export its key at m/270028'/1'/34'".to_owned(),
            "seat @3 (letter G): export its key at m/270028'/1'/35'".to_owned(),
            "seat @4 (letter H): export its key at m/270028'/1'/4'".to_owned(),
            format!(
                "Then run `mr create --supersedes {v} --no-other-addenda --network testnet --room 16 --keys @4=KEY --word1 @4=WORD1 --shapes <file> …`{}{}.",
                crate::fj2_common::AT18_FILE_SLOTS_LIT,
                crate::fj2_common::CONSENT_LIT
            ),
        ];
        let ls: Vec<&str> = q.stderr.lines().collect();
        let at = ls.iter().position(|l| *l == want[0]).expect("the warning");
        assert_eq!(ls[at..at + want.len()], want);
        for name in kit_names(&q) {
            let n = q.notes(&name);
            let n = n
                .iter()
                .filter(|l| l.contains(&why.replace("KIT", "this kit")));
            assert_eq!(n.count(), usize::from(name != "erin"), "{name}");
        }
        has_line(
            &q.stdout,
            &format!(
                "  - at the kits of alice, bob, carol and dan that run is refused, {}; make a successor card in its place: see the warning of this run",
                why.replace("KIT", "theirs")
            ),
        );
        made.push(q);
    }
    // The successor, run as printed: seat @4 keeps the seed of the addendum,
    // or, with the addendum given as a card on these paths, takes the new seed
    // that the refusal asks for.
    let q = &made[0];
    let words_ = span_args(&q.stderr, "mr create --supersedes ");
    let file = shapes(&[
        "wsh(multi(2,@0,@1))",
        "wsh(multi(2,@2,@3))",
        blocks[0],
        blocks[1],
    ]);
    let successor = |l: char, given: bool| {
        let swaps = [
            ("@4=KEY", key(l, 4, 0)),
            ("@4=WORD1", format!("@4={}", word1(l, 4))),
            ("<file>", file.clone()),
        ];
        let erin = format!("erin=cosigner:{l}");
        let mut rs = TWO_ROLES.to_vec();
        rs.push(&erin);
        let mut rest = crate::fj2_common::dots(&rs);
        if given {
            rest = drop_flag(rest, "--no-other-cards-on-these-paths", 0);
            rest.extend(["--sibling".to_owned(), q.value()]);
        }
        rest.push("--keys".to_owned());
        rest.extend([
            key('B', 0, 1),
            key('C', 1, 1),
            key('F', 2, 1),
            key('G', 3, 1),
        ]);
        let run = crate::fj2_common::fill_printed(&words_, &swaps, &rest);
        let o = crate::fj2_common::run_words(&run, DEVICE);
        (run, o)
    };
    let (_, o) = successor('H', true);
    assert_eq!(o.status.code(), Some(2));
    holds(
        &String::from_utf8_lossy(&o.stderr),
        "mr: seed letter H at seat @4 is already used by card ",
    );
    for (l, given) in [('H', false), ('I', true)] {
        let (run, o) = successor(l, given);
        let next = made_from(&run, &o);
        let mut seeds = two_seeds();
        seeds.push((1, "erin", vec![words(l, 4)]));
        let chain = [&p, &next];
        for kits in [stores(&chain, &seeds, false), new_stores(&chain, &seeds)] {
            assert_eq!(refused(&chain, &kits), Vec::<String>::new());
        }
    }
    // The other way: the refused shape itself has the new seat.
    let mut a = across(&[blocks[0], "wsh(multi(2,@1,@2,@4))"]);
    a.extend(word);
    let e = create(&a);
    assert_eq!(warned(&e.stderr), Vec::<String>::new());
    let chain = [&p, &e];
    for kits in [stores(&chain, &seeds, false), new_stores(&chain, &seeds)] {
        assert_eq!(refused(&chain, &kits), Vec::<String>::new());
    }
}

/// The plate of `card`'s seat `seat` made again with the tie of `later`'s
/// shape 0 alone.
fn tied_again(later: &Made, card: &Made, seat: u8) -> String {
    let line = later
        .lines()
        .into_iter()
        .find(|l| l.starts_with("wallet tie: "))
        .expect("the tie");
    let tie = line["wallet tie: ".len()..][..8].to_owned();
    let cmd = card.mk_line(&format!("kit mk1 plate for seat @{seat}:"));
    let at = cmd.find(" --tie ").expect("a tied line");
    plate_of(&format!("{} --tie {tie}", &cmd[..at]))
}

/// The ways out that the warning names, each run: the room successor as
/// printed, and an addendum whose shape has a new seat too. Every kit then
/// passes its printed check.
#[test]
fn the_ways_out_of_an_addendum_with_no_new_seat() {
    let p = two_wallets(&[]);
    let two = [key('C', 1, 0), key('F', 2, 0)];
    let q = create(&across_args(
        &p,
        &["wsh(multi(2,@1,@2))"],
        &two,
        &TWO_ROLES[..3],
    ));
    assert_eq!(warned(&q.stderr), ["alice", "bob", "carol"]);
    let words_ = span_args(&q.stderr, "mr create --supersedes ");
    let mut rest = crate::fj2_common::dots(&TWO_ROLES);
    rest.push("--keys".to_owned());
    rest.extend([
        key('B', 0, 1),
        key('C', 1, 1),
        key('F', 2, 1),
        key('G', 3, 1),
    ]);
    let file = shapes(&[
        "wsh(multi(2,@0,@1))",
        "wsh(multi(2,@2,@3))",
        "wsh(multi(2,@1,@2))",
    ]);
    let run = crate::fj2_common::fill_printed(&words_, &[("<file>", file)], &rest);
    let o = crate::fj2_common::run_words(&run, DEVICE);
    let next = made_from(&run, &o);
    let chain = [&p, &next];
    for kits in [
        stores(&chain, &two_seeds(), false),
        new_stores(&chain, &two_seeds()),
    ] {
        assert_eq!(refused(&chain, &kits), Vec::<String>::new());
    }
    // With the addendum given too, for that card alone.
    let chain = [&p, &q, &next];
    let bad = refused(&chain, &stores(&chain, &two_seeds(), false));
    let of = "Some(1) mr: card 3: key plates of another wallet";
    assert_eq!(bad.len(), 4, "{}", bad.join("\n"));
    assert!(bad.iter().all(|b| b.contains(of)), "{}", bad.join("\n"));
    // A second addendum of the kind on top of the first: the warning says of
    // the first that no successor cures it.
    let mut v = across_args(&p, &["wsh(sortedmulti(2,@1,@2))"], &two, &TWO_ROLES[..3]);
    v = drop_flag(v, "--no-other-addenda", 0);
    v.extend(["--card".to_owned(), q.value()]);
    let q2 = create(&v);
    holds(
        &q2.stderr,
        &format!(
            ": shape 0 (seats @1 and @2) and shape 0 of card {} (seats @1 and @2) take keys from older wallets that no plate of theirs ties together, and none names their own wallets, as those shapes have no new seat. No plate of theirs cures it: ",
            q.digest
        ),
    );
    has_line(
        &q2.stderr,
        &format!(
            "No successor cures card {}: give the successor's check every other card of this set, and leave out that card and the mk1 plates that came with it, since a check that has that card too is refused for that card alone",
            q.digest
        ),
    );
    // The new seat beside the two.
    let mut rs = TWO_ROLES.to_vec();
    rs.push("erin=cosigner:H");
    let mut keys = two.to_vec();
    keys.push(key('H', 4, 0));
    let mut a = across_args(&p, &["wsh(multi(2,@1,@2,@4))"], &keys, &rs);
    a.extend(["--word1".to_owned(), format!("@4={}", word1('H', 4))]);
    let e = create(&a);
    assert_eq!(warned(&e.stderr), Vec::<String>::new());
    let mut seeds = two_seeds();
    seeds.push((1, "erin", vec![words('H', 4)]));
    let chain = [&p, &e];
    for kits in [stores(&chain, &seeds, false), new_stores(&chain, &seeds)] {
        assert_eq!(refused(&chain, &kits), Vec::<String>::new());
    }
}

/// No kit of these chains is refused its check, and no run warns of one.
#[test]
fn no_warning_where_every_kit_passes() {
    for (what, cards, _) in chains() {
        for m in &cards {
            assert_eq!(warned(&m.stderr), Vec::<String>::new(), "{what}");
            lacks(&m.stdout, "this kit cures it");
        }
    }
}

/// `line`'s command `verb`, filled from the kit `k` as the line's words say,
/// with `card` checked and every card of `others` given (the first in the
/// printed place, the rest after it).
pub(crate) fn printed(
    line: &str,
    verb: &str,
    card: &Made,
    others: &[&Made],
    k: &Kit,
) -> Vec<String> {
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
