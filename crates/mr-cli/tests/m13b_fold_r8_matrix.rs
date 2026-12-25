//! The M13b whole-diff review r8 fold (`agent-reports/whole-diff-mr-M13b-r8.md`):
//!
//! - I-1 (r8): the hot/cold guardrail (spec §5c: "refuses, with no
//!   override, a hot seed that is the seed of a seat of any card given
//!   with `--sibling` or `--bundle-card`") reads a given md1 card too:
//!   every md1 seat is cold, decided by its Fingerprints TLV, its Pubkeys
//!   TLV or `--sibling-keys`, and a hot child on one is refused.
//! - m-1 (r8): the TLV route of the two letter warnings.
//!
//! Rounds r4 to r8 each found another route through this one guardrail,
//! so the forward order is exercised here as a matrix: the given card's
//! kind (`mr1`, md1) × the evidence for the seat that holds the seed
//! (Fingerprints TLV, Pubkeys TLV, `--sibling-keys` bound `@i=`,
//! `--sibling-keys` unbound and identified by its path, `--sibling-keys`
//! unbound filling a path's undistinguished seats, none) × the flag
//! (`--sibling`, `--bundle-card`) × the verb (`create`, `upgrade`) × the
//! seat's seed (the run's hot child, another seed of its letter), and the
//! reverse order the same way for an `mr1` card. Each cell expects a
//! refusal where the evidence proves the hot child is on a cold seat, the
//! letter-only print (`mr1`) or silence (md1) where nothing decides, and
//! an issued card where the evidence proves another seed. A test function
//! runs every cell of its slice and reports every failing cell at once.
//!
//! Every seed is a public test seed (see `m13b_common`); the hot child's
//! words go to stderr's seed-print channel only, and no test prints or
//! snapshots any words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use bitcoin::bip32::DerivationPath;
use m11_common::*;
use m13a_common::{Cr, line_starting};
use m13b_common::*;
use mr_codec::corpus_m10a::SeedSpec;

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// The evidence for a given card's seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    /// The card's Fingerprints TLV.
    Fps,
    /// The card's Pubkeys TLV.
    Tlv,
    /// `--sibling-keys @j=<record>`.
    Bound,
    /// `--sibling-keys <record>`, unbound, the seat alone at its path.
    UnboundId,
    /// `--sibling-keys <record>…` unbound, every seat at one path.
    UnboundFill,
    /// Nothing.
    NoEvidence,
}

const ROUTES: [Route; 6] = [
    Route::Fps,
    Route::Tlv,
    Route::Bound,
    Route::UnboundId,
    Route::UnboundFill,
    Route::NoEvidence,
];

const FLAGS: [&str; 2] = ["--sibling", "--bundle-card"];

/// The run's verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verb {
    Create,
    Upgrade,
}

/// The given card's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Mr1,
    Md1,
}

/// The given card's shared path, off every path the runs' own cards use.
fn shared_at() -> Paths {
    Paths::SharedAt("m/48'/1'/5'/2'".parse().unwrap())
}

/// Seat i at `m/48'/1'/(5+i)'/2'`.
fn divergent(n: u32) -> Paths {
    Paths::Divergent(
        (0..n)
            .map(|i| {
                format!("m/48'/1'/{}'/2'", 5 + i)
                    .parse::<DerivationPath>()
                    .unwrap()
            })
            .collect(),
    )
}

/// `flag <card> --sibling-keys <keys…>`.
fn given(flag: &str, card: &[String], keys: &[String]) -> Vec<String> {
    let mut v = vec![flag.to_owned(), card.join(" ")];
    if !keys.is_empty() {
        v.push("--sibling-keys".into());
        v.extend(keys.iter().cloned());
    }
    v
}

/// The run's hot child: child 24/0 of seed A (`m13a_common::TAG`),
/// letter C, in both verbs.
fn hot_child() -> SeedSpec {
    SeedSpec::child(0, m13a_common::TAG, 24, 0)
}

/// Another seed of the hot child's letter C.
fn other_c() -> SeedSpec {
    SeedSpec::tag(2, "m13b-r8-other")
}

/// The `create` run: the owner-heir preset with `--hot @0 --hot-child A:24
/// --first-hot-child A` (seed A fills no seat): its hot child is
/// [`hot_child`].
fn create_run() -> Cr {
    let mut c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    for j in 0..c.owners.len() as u32 {
        c.rounds.insert(j, 1);
    }
    c
}

/// The `upgrade` run: the owner-heir md1 whose seat @0 is the hot child of
/// seed A (`m13a_common::TAG`), the search's first free child: 24/0, the
/// same [`hot_child`].
fn upgrade_run() -> Up {
    let u = Up::new(OH)
        .hot(0, SeedSpec::tag(0, m13a_common::TAG))
        .roles(&["alice=creator:A", "bob=heir:B"]);
    assert_eq!(u.hot.as_ref().unwrap().index, 0, "the upgrade's hot child");
    u
}

/// Runs `verb` with `sibling` as its sibling answer.
fn run(verb: Verb, sibling: Vec<String>) -> Output {
    match verb {
        Verb::Create => {
            let mut c = create_run();
            c.sibling = sibling;
            c.run_in(DEV)
        }
        Verb::Upgrade => {
            let mut u = upgrade_run();
            u.sibling = sibling;
            u.run_in(DEV)
        }
    }
}

/// What a cell expects.
enum Expect {
    /// Exit 2 (an invalid input, errata E105; was 1), nothing issued, these
    /// texts.
    Refused(Vec<String>),
    /// Exit 0, these texts present and these absent.
    Issued {
        has: Vec<String>,
        lacks: Vec<String>,
    },
}

/// Checks `o` against `e`, pushing a line per failure onto `fails`.
fn check(fails: &mut Vec<String>, cell: &str, o: &Output, e: &Expect) {
    let a = all(o).replace("\r\n", "\n");
    let code = o.status.code();
    let mut bad = Vec::new();
    match e {
        Expect::Refused(has) => {
            if code != Some(2) {
                bad.push(format!("exit {code:?}, not 2"));
            }
            if a.contains("card:") {
                bad.push("a card was issued".into());
            }
            for h in has {
                if !a.contains(h.as_str()) {
                    bad.push(format!("missing {h:?}"));
                }
            }
        }
        Expect::Issued { has, lacks } => {
            if code != Some(0) {
                bad.push(format!("exit {code:?}, not 0"));
            }
            for h in has {
                if !a.contains(h.as_str()) {
                    bad.push(format!("missing {h:?}"));
                }
            }
            for l in lacks {
                if a.contains(l.as_str()) {
                    bad.push(format!("unexpected {l:?}"));
                }
            }
        }
    }
    if !bad.is_empty() {
        let tail: Vec<&str> = a
            .split('\n')
            .filter(|l| {
                l.contains("fills")
                    || l.contains("another seed")
                    || l.contains("has the letter")
                    || l.starts_with("error")
            })
            .collect();
        let e = err(o).replace("\r\n", "\n");
        let last: Vec<&str> = e.trim_end().split('\n').rev().take(3).collect();
        fails.push(format!(
            "{cell}: {}\n    output (filtered): {}\n    stderr (last lines): {}",
            bad.join("; "),
            tail.join("\n      "),
            last.join("\n      ")
        ));
    }
}

/// Fails with every failing cell.
#[track_caller]
fn report(fails: &[String], cells: usize) {
    assert!(
        fails.is_empty(),
        "{} of {cells} cells failed:\n{}",
        fails.len(),
        fails.join("\n")
    );
}

/// A given card of the forward order, ready to pass.
struct Sib {
    /// Its strings.
    card: Vec<String>,
    /// Its `--sibling-keys`.
    keys: Vec<String>,
    /// How refusals name it: `set <id>` or `md1 <prefix>`.
    name: String,
    /// The seat that holds the seed under test.
    seat: u8,
}

/// An md1's 32-bit id prefix as `mr` names it: its wallet policy id, or
/// its template id when it is no wallet policy.
fn md1_prefix(d: &md_codec::Descriptor) -> String {
    let id = if d.is_wallet_policy() {
        policy_id(d)
    } else {
        template_id(d)
    };
    id[..8].to_owned()
}

/// The `--sibling-keys` of `route` for `u`'s seat `j` (every seat for
/// [`Route::UnboundFill`]).
fn keys_for(route: Route, u: &Up, j: u8) -> Vec<String> {
    match route {
        Route::Bound => vec![format!("@{j}={}", u.record(j))],
        Route::UnboundId => vec![u.record(j)],
        Route::UnboundFill => (0..u.n()).map(|k| u.record(k)).collect(),
        _ => Vec::new(),
    }
}

/// The given card's paths for `route`: one path per seat for
/// [`Route::UnboundId`], one shared path otherwise.
fn paths_for(route: Route, n: u32) -> Paths {
    if route == Route::UnboundId {
        divergent(n)
    } else {
        shared_at()
    }
}

/// The forward order's given card: a 2-of-3 whose seats hold seeds D and E
/// and `holder` (of letter C), with `route`'s evidence and no other.
fn forward_sib(kind: Kind, route: Route, holder: &SeedSpec) -> Sib {
    let owners = [
        SeedSpec::tag(3, "other"),
        SeedSpec::tag(4, "other"),
        holder.clone(),
    ];
    match kind {
        Kind::Md1 => {
            let mut u = Up::new(MULTI);
            u.owners = owners.to_vec();
            u.paths = paths_for(route, 3);
            u.md1_fps = route == Route::Fps;
            let u = if route == Route::Tlv {
                u.fully_keyed()
            } else {
                u
            };
            Sib {
                card: u.md1(),
                keys: keys_for(route, &u, 2),
                name: format!("md1 {}", md1_prefix(&u.descriptor())),
                seat: 2,
            }
        }
        Kind::Mr1 => {
            let (u, card, id) = mint_mr1(MULTI, &owners, route);
            let seat = (0..3u8)
                .find(|&k| u.seed(k).letter() == 2)
                .expect("the holder's seat");
            Sib {
                card,
                keys: keys_for(route, &u, seat),
                name: format!("set {id}"),
                seat,
            }
        }
    }
}

/// An `upgrade` that mints an `mr1` card of `template` whose stored seats
/// hold `owners` in this order (with `hot`, stored seat `hot.0` holds the
/// hot child 24/<i> of `hot.1` instead), carrying `route`'s evidence only:
/// a Fingerprints TLV for [`Route::Fps`], a Pubkeys TLV for [`Route::Tlv`],
/// neither otherwise; `None` when that order does not mint. With the
/// card's strings and set id.
fn try_mint(
    template: &str,
    owners: &[SeedSpec],
    route: Route,
    hot: Option<(u8, SeedSpec)>,
) -> Option<(Up, Vec<String>, String)> {
    let mut u = Up::new(template);
    u.paths = paths_for(route, owners.len() as u32);
    u.md1_fps = route == Route::Fps;
    u.owners = owners.to_vec();
    if let Some((s, parent)) = &hot {
        u = u.hot(*s, parent.clone());
        let letters: Vec<String> = (0..u.n())
            .filter(|k| k != s)
            .map(|k| u.letter(k).to_string())
            .collect();
        u = u.roles(&[&format!("alice=creator:A,{}", letters.join(","))]);
    }
    if route == Route::Tlv {
        u = u.fully_keyed();
    }
    if route != Route::Fps {
        u = u.with(&["--no-fingerprints"]);
    }
    // No seed of a cold seat is given: a card without fingerprints needs the
    // consent, and so do letters typed at one path (errata E-LTR-1).
    for k in 0..u.n() {
        if hot.as_ref().is_some_and(|(s, _)| *s == k) {
            continue;
        }
        u = u.with(&["--accept-typed-letter", &format!("@{k}")]);
    }
    let o = u.run_in(DEV);
    if o.status.code() != Some(0) {
        return None;
    }
    // The card carries the route's evidence and no other.
    let c = minted_card(&o, u.network);
    let t = &c.descriptor().tlv;
    assert_eq!(
        t.fingerprints.as_ref().is_some_and(|v| !v.is_empty()),
        route == Route::Fps,
        "{route:?}: the minted card's Fingerprints TLV"
    );
    assert_eq!(
        t.pubkeys.as_ref().is_some_and(|v| !v.is_empty()),
        route == Route::Tlv,
        "{route:?}: the minted card's Pubkeys TLV"
    );
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    Some((u, card_of(&o), id))
}

/// [`try_mint`] over the orders of three cold `owners`, the first that
/// mints.
fn mint_mr1(template: &str, owners: &[SeedSpec; 3], route: Route) -> (Up, Vec<String>, String) {
    let perms = [
        [0usize, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    perms
        .iter()
        .find_map(|p| {
            let o: Vec<SeedSpec> = p.iter().map(|&k| owners[k].clone()).collect();
            try_mint(template, &o, route, None)
        })
        .unwrap_or_else(|| panic!("{route:?}: no order of the owners mints"))
}

/// The forward order over one kind and verb: every route, flag and
/// holder.
fn forward(kind: Kind, verb: Verb) {
    let mut fails = Vec::new();
    let mut cells = 0;
    for route in ROUTES {
        for (hname, holder) in [("child", hot_child()), ("other", other_c())] {
            let sib = forward_sib(kind, route, &holder);
            let (name, j) = (&sib.name, sib.seat);
            let letter_only = format!(
                "the hot child's letter C fills {name}'s seat @{j}: if that seat's seed is this child's words, stop"
            );
            let other_line = format!(
                "hot child 24/0 has letter C, which {name} uses for seat @{j} with another seed"
            );
            // The remedy by verb (review r9 n-1).
            let tail = match verb {
                Verb::Create => CREATE_TAIL,
                Verb::Upgrade => UPGRADE_TAIL,
            };
            let e = match (hname, route, kind) {
                ("child", Route::NoEvidence, Kind::Mr1) => Expect::Issued {
                    has: vec![letter_only.clone()],
                    lacks: vec![format!("fills {name}'s seat @{j}: a BIP-85")],
                },
                ("child", Route::NoEvidence, Kind::Md1) => Expect::Issued {
                    has: vec![],
                    lacks: vec!["fills md1".into(), "the hot child's letter".into()],
                },
                ("child", Route::UnboundFill, Kind::Md1) => Expect::Refused(vec![format!(
                    "hot child 24/0 of seed A fills one of {name}'s seats @0, @1 or @2, none of them a hot seat: {tail}"
                )]),
                ("child", _, Kind::Md1) => Expect::Refused(vec![format!(
                    "hot child 24/0 of seed A fills {name}'s seat @{j}: {tail}"
                )]),
                ("child", _, Kind::Mr1) => Expect::Refused(vec![format!(
                    "hot child 24/0 of seed A fills {name}'s seat @{j}: {tail}"
                )]),
                (_, Route::NoEvidence, Kind::Mr1) => Expect::Issued {
                    has: vec![letter_only.clone()],
                    lacks: vec![other_line.clone()],
                },
                (_, Route::UnboundFill, Kind::Mr1) => Expect::Issued {
                    has: vec![],
                    lacks: vec![letter_only.clone(), "fills set".into()],
                },
                (_, _, Kind::Mr1) => Expect::Issued {
                    has: vec![other_line.clone()],
                    lacks: vec![letter_only.clone(), "fills set".into()],
                },
                (_, _, Kind::Md1) => Expect::Issued {
                    has: vec![],
                    lacks: vec![
                        "fills md1".into(),
                        "fills one of md1".into(),
                        "the hot child's letter".into(),
                    ],
                },
            };
            for flag in FLAGS {
                cells += 1;
                let o = run(verb, given(flag, &sib.card, &sib.keys));
                check(
                    &mut fails,
                    &format!("{kind:?} {verb:?} {route:?} {flag} {hname}"),
                    &o,
                    &e,
                );
            }
        }
    }
    report(&fails, cells);
}

#[test]
fn m13a_create_r8_matrix_forward_mr1() {
    forward(Kind::Mr1, Verb::Create);
}

#[test]
fn m13b_fold_r8_matrix_forward_mr1() {
    forward(Kind::Mr1, Verb::Upgrade);
}

#[test]
fn m13a_create_r8_matrix_forward_md1() {
    forward(Kind::Md1, Verb::Create);
}

#[test]
fn m13b_fold_r8_matrix_forward_md1() {
    // Review r8 I-1 in `upgrade`: another md1 beside the upgraded one, over
    // every route; and the md1 being upgraded, whose hot seat holds the
    // hot child by its own Fingerprints TLV, given back as `--sibling` or
    // `--bundle-card`: set aside, never refused (its hot seat is that
    // child's by construction).
    forward(Kind::Md1, Verb::Upgrade);
    let u = upgrade_run();
    let mut fails = Vec::new();
    for flag in FLAGS {
        let o = run(Verb::Upgrade, given(flag, &u.md1(), &[]));
        check(
            &mut fails,
            &format!("the upgraded md1 {flag}"),
            &o,
            &Expect::Issued {
                has: vec!["set aside".into()],
                lacks: vec!["fills md1".into(), "fills one of md1".into()],
            },
        );
    }
    report(&fails, 2);
}

/// A 2-of-2 with a hot branch.
const HOT_BRANCH: &str = "wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(144))))";

/// The reverse order's given card: a [`HOT_BRANCH`] `mr1` card whose hot
/// seat @2 holds a child of seed A (`m13a_common::TAG`) and whose cold
/// seats hold seeds B and C, with `route`'s evidence only; with the child's
/// index and the set id.
fn reverse_sib(route: Route) -> (Up, Vec<String>, String, u32) {
    for n in 0..8 {
        let b = SeedSpec::tag(1, &format!("m13b-r8-b{n}"));
        let c = SeedSpec::tag(2, &format!("m13b-r8-c{n}"));
        let a = SeedSpec::tag(0, m13a_common::TAG);
        for o in [
            [b.clone(), c.clone(), a.clone()],
            [c.clone(), b.clone(), a.clone()],
        ] {
            if let Some((u, card, id)) = try_mint(HOT_BRANCH, &o, route, Some((2, a.clone()))) {
                let i = u.hot.as_ref().unwrap().index;
                return (u, card, id, i);
            }
        }
    }
    panic!("{route:?}: no seat order mints");
}

/// This card's seed for the reverse order: the given card's hot child, or
/// another seed of its letter.
fn reverse(verb: Verb) {
    let mut fails = Vec::new();
    let mut cells = 0;
    for route in ROUTES {
        let (sib, card, id, i) = reverse_sib(route);
        let hot = sib.hot.as_ref().unwrap().seat;
        let child = SeedSpec::child(0, m13a_common::TAG, 24, i);
        let cl = sib.seed(hot).letter();
        let keys = keys_for(route, &sib, hot);
        // The given card's cold seat of letter B, for the letter-reuse
        // warning (review r8 m-1, W2).
        let b = (0..3u8)
            .find(|&k| sib.seed(k).letter() == 1)
            .expect("seat B");
        for (hname, holder) in [
            ("child", child.clone()),
            ("other", SeedSpec::tag(cl, "m13b-r8-w")),
        ] {
            let words = holder.seed().unwrap().words_text().to_string();
            let (l, seat1) = match verb {
                Verb::Create => {
                    let mut c = Cr::new(m13a_common::OH);
                    c.owners[0] = holder.clone();
                    (c.letter(0), c.owners[1].clone())
                }
                Verb::Upgrade => {
                    let mut u = Up::new(OH);
                    u.owners[0] = holder.clone();
                    (u.letter(0), u.owners[1].clone())
                }
            };
            let seeds = format!("{words},{}", seeds_arg(&[&seat1]));
            let is_child = format!(
                "seed {l} is set {id}'s hot child 24/{i}: a BIP-85 child may fill only the hot seat"
            );
            let undecided = format!(
                "seed {l} fills one of set {id}'s seats @0, @1 or @2 at one origin path, among them the seat of its hot child 24/{i}"
            );
            let letter_only = format!(
                "seed {l} has the letter of set {id}'s hot child 24/{i}: if these are that child's words, stop"
            );
            let reuse_other =
                format!("has letter B, as set {id}'s seat @{b}, which is another seed");
            let reuse_only = format!(
                "has letter B, as set {id}'s seat @{b}: if that seat's seed is not this seed"
            );
            let reuse = if matches!(route, Route::Fps | Route::Tlv) {
                reuse_other.clone()
            } else {
                reuse_only.clone()
            };
            let e = match (hname, route) {
                ("child", Route::NoEvidence) => Expect::Issued {
                    has: vec![letter_only.clone(), reuse.clone()],
                    lacks: vec![is_child.clone()],
                },
                ("child", Route::UnboundFill) => Expect::Refused(vec![undecided.clone()]),
                ("child", _) => Expect::Refused(vec![is_child.clone()]),
                (_, Route::NoEvidence) => Expect::Issued {
                    has: vec![letter_only.clone(), reuse.clone()],
                    lacks: vec![is_child.clone()],
                },
                _ => Expect::Issued {
                    has: vec![reuse.clone()],
                    lacks: vec![is_child.clone(), undecided.clone(), letter_only.clone()],
                },
            };
            for flag in FLAGS {
                cells += 1;
                let g = given(flag, &card, &keys);
                let o = match verb {
                    Verb::Create => {
                        let mut c = Cr::new(m13a_common::OH).with(&["--delta-blocks", "52560"]);
                        c.owners[0] = holder.clone();
                        let mut c = c.with(&["--seeds", &seeds]);
                        c.sibling = g;
                        c.run_in("")
                    }
                    Verb::Upgrade => {
                        let mut u = Up::new(OH);
                        u.owners[0] = holder.clone();
                        let mut u = u.with(&["--seeds", &seeds]);
                        u.sibling = g;
                        u.run_in("")
                    }
                };
                check(
                    &mut fails,
                    &format!("reverse {verb:?} {route:?} {flag} {hname}"),
                    &o,
                    &e,
                );
            }
        }
    }
    report(&fails, cells);
}

#[test]
fn m13a_create_r8_matrix_reverse_mr1() {
    reverse(Verb::Create);
}

#[test]
fn m13b_fold_r8_matrix_reverse_mr1() {
    reverse(Verb::Upgrade);
}

// ------------------------------------------------------------------- m-1

#[test]
fn m13a_create_r8_hot_child_letter_tlv_another_seed() {
    // Review r8 m-1 (W1): a given `mr1` card without fingerprints whose
    // Pubkeys TLV keys every seat, its seat of the hot child's letter C
    // held by another seed: that TLV key decides it, so the "another seed"
    // warning, not the letter-only print.
    let sib = forward_sib(Kind::Mr1, Route::Tlv, &other_c());
    let o = run(Verb::Create, given("--sibling", &sib.card, &[]));
    code(&o, 0);
    has(
        &o,
        &format!(
            "hot child 24/0 has letter C, which {} uses for seat @{} with another seed",
            sib.name, sib.seat
        ),
    );
    lacks(&o, "the hot child's letter C fills");
}

#[test]
fn m13a_create_r8_letter_reuse_tlv_another_seed() {
    // Review r8 m-1 (W2): this card's seat @1 (letter B, its seed given in
    // `--seeds`) and a given `mr1` card without fingerprints whose Pubkeys
    // TLV keys its seat of letter B with another seed: "which is another
    // seed", not the letter-only form.
    let (sib, card, id, _) = reverse_sib(Route::Tlv);
    let b = (0..3u8)
        .find(|&k| sib.seed(k).letter() == 1)
        .expect("seat B");
    let mut c = Cr::new(m13a_common::OH)
        .with(&["--delta-blocks", "52560"])
        .seeds_of(&[1]);
    c.sibling = given("--sibling", &card, &[]);
    let o = c.run_in("");
    code(&o, 0);
    has(
        &o,
        &format!("has letter B, as set {id}'s seat @{b}, which is another seed"),
    );
    lacks(
        &o,
        &format!("has letter B, as set {id}'s seat @{b}: if that seat's seed is not this seed"),
    );
}

// ------------------------------------------------- review r9 m-1, n-1

/// The remedy `create`'s forward refusals end with.
const CREATE_TAIL: &str =
    "a BIP-85 child may fill only the hot seat; let the search take another child";

/// The remedy `upgrade`'s forward refusals end with (review M13b r9 n-1):
/// the child is fixed by the md1's hot seat, so no search takes another.
const UPGRADE_TAIL: &str = "a BIP-85 child may fill only the hot seat; `upgrade` keeps the md1's hot child, so this md1 cannot be upgraded with that card beside it: move that card's funds and give it up, or move this md1's funds with `create`, whose search takes another child";

/// A given md1 2-of-3 of seeds D and E and `holder` at seat `at`, on
/// `paths`.
fn md1_holding(at: usize, holder: SeedSpec, paths: Paths) -> Up {
    let mut owners = vec![
        SeedSpec::tag(3, "other"),
        SeedSpec::tag(4, "other"),
        SeedSpec::tag(5, "other"),
    ];
    owners[at] = holder;
    let mut u = Up::new(MULTI);
    u.owners = owners;
    u.paths = paths;
    u
}

#[test]
fn m13a_create_r9_md1_holder_seat_0() {
    // Review r9 m-1 (M5): the hot child on a given md1's seat @0, decided
    // by its Fingerprints TLV, its Pubkeys TLV or a bound key, as
    // `--sibling` and `--bundle-card`: refused on seat @0.
    let mut fails = Vec::new();
    let mut cells = 0;
    for route in [Route::Fps, Route::Tlv, Route::Bound] {
        let mut u = md1_holding(0, hot_child(), shared_at());
        u.md1_fps = route == Route::Fps;
        if route == Route::Tlv {
            u = u.fully_keyed();
        }
        let name = format!("md1 {}", md1_prefix(&u.descriptor()));
        let e = Expect::Refused(vec![format!(
            "hot child 24/0 of seed A fills {name}'s seat @0: {CREATE_TAIL}"
        )]);
        for flag in FLAGS {
            cells += 1;
            let o = run(Verb::Create, given(flag, &u.md1(), &keys_for(route, &u, 0)));
            check(&mut fails, &format!("holder @0 {route:?} {flag}"), &o, &e);
        }
    }
    report(&fails, cells);
}

#[test]
fn m13a_create_r9_md1_holder_second() {
    // Review r9 m-1 (M4): two given md1s, one keyed by its Pubkeys TLV (its
    // seat @2 another seed C), the other declaring the hot child's
    // fingerprint for its seat @2, given second and then first: refused on
    // that md1, whichever place it has.
    let inn = md1_holding(2, other_c(), shared_at()).fully_keyed();
    let bad = {
        let mut u = md1_holding(
            2,
            hot_child(),
            Paths::SharedAt("m/48'/1'/6'/2'".parse().unwrap()),
        );
        u.md1_fps = true;
        u
    };
    let name = format!("md1 {}", md1_prefix(&bad.descriptor()));
    assert_ne!(md1_prefix(&inn.descriptor()), md1_prefix(&bad.descriptor()));
    let e = Expect::Refused(vec![format!(
        "hot child 24/0 of seed A fills {name}'s seat @2: {CREATE_TAIL}"
    )]);
    let mut fails = Vec::new();
    for (label, first, second) in [("holder second", &inn, &bad), ("holder first", &bad, &inn)] {
        let mut s = given("--sibling", &first.md1(), &[]);
        s.extend(given("--bundle-card", &second.md1(), &[]));
        let o = run(Verb::Create, s);
        check(&mut fails, label, &o, &e);
    }
    report(&fails, 2);
}

#[test]
fn m13a_create_r9_md1_partial_fps_fill() {
    // Review r9 m-1 (M11, M12): a shared-path md1 whose keys, given unbound
    // with `00000000` records, fill its undistinguished seats, the hot
    // child's key among them. It declares the fingerprints of seeds D and
    // E for @0 and @1 and none for @2: those rule @0 and @1 out, so
    // refused on seat @2. Declaring another seed's fingerprint for @2 too,
    // every seat is ruled out and none is told: refused on the group.
    let mut u = md1_holding(2, hot_child(), shared_at());
    u.md1_fps = true;
    u.record_fingerprints = false;
    let keys: Vec<String> = (0..3).map(|k| u.record(k)).collect();
    let other_fp = SeedSpec::tag(5, "other")
        .seed()
        .unwrap()
        .master_fingerprint();
    let mut fails = Vec::new();
    for (label, fp2) in [
        ("no fingerprint at @2", None),
        ("another at @2", Some(other_fp)),
    ] {
        let mut d = u.descriptor();
        let fps: Vec<(u8, [u8; 4])> = d
            .tlv
            .fingerprints
            .clone()
            .unwrap()
            .into_iter()
            .filter_map(|(i, f)| match (i, fp2) {
                (2, None) => None,
                (2, Some(o)) => Some((i, o.to_bytes())),
                _ => Some((i, f)),
            })
            .collect();
        d.tlv.fingerprints = Some(fps);
        let name = format!("md1 {}", md1_prefix(&d));
        let e = Expect::Refused(vec![match fp2 {
            None => format!("hot child 24/0 of seed A fills {name}'s seat @2: {CREATE_TAIL}"),
            Some(_) => format!(
                "hot child 24/0 of seed A fills one of {name}'s seats @0, @1 or @2, none of them a hot seat: {CREATE_TAIL}"
            ),
        }]);
        let o = run(Verb::Create, given("--sibling", &md1_strings(&d), &keys));
        check(&mut fails, label, &o, &e);
    }
    report(&fails, 2);
}

#[test]
fn m13b_fold_r9_upgrade_remedy() {
    // Review r9 n-1: in `upgrade` the hot child is the md1's own hot seat's,
    // so the forward refusals on a given md1 or `mr1` card end with an
    // `upgrade` remedy, not "let the search take another child"; `create`
    // keeps its text.
    let mut fails = Vec::new();
    let mut cells = 0;
    for kind in [Kind::Md1, Kind::Mr1] {
        let sib = forward_sib(kind, Route::Fps, &hot_child());
        for (verb, tail) in [(Verb::Create, CREATE_TAIL), (Verb::Upgrade, UPGRADE_TAIL)] {
            cells += 1;
            let text = format!(
                "hot child 24/0 of seed A fills {}'s seat @{}: {tail}",
                sib.name, sib.seat
            );
            let o = run(verb, given("--sibling", &sib.card, &sib.keys));
            let before = fails.len();
            check(
                &mut fails,
                &format!("{kind:?} {verb:?}"),
                &o,
                &Expect::Refused(vec![text]),
            );
            if fails.len() == before
                && verb == Verb::Upgrade
                && all(&o).contains("let the search take another child")
            {
                fails.push(format!("{kind:?} {verb:?}: the `create` remedy"));
            }
        }
    }
    report(&fails, cells);
}

#[test]
fn m13b_fold_r10_upgrade_remedy_sibling_seats() {
    // Review r10 m-1: an `mr1` card with no hot seat whose three seats
    // share one path, without fingerprints, its seat @2 the hot child and
    // @1 another seed of the child's letter C, their letters typed E and F
    // (so no seat letter is C and nothing narrows the seat), its keys given
    // unbound: the hot child fills one of its seats, none of them a hot
    // seat. Refused in both verbs and with both flags, `upgrade` with its
    // own remedy (`guard_failure`'s `HotChildOnSiblingSeats` arm).
    let mut u = Up::new(MULTI);
    u.paths = shared_at();
    u.md1_fps = false;
    u.owners = vec![SeedSpec::tag(3, "other"), other_c(), hot_child()];
    u.seat_map_off = true;
    let mut u =
        u.roles(&["alice=creator:D,E,F"])
            .with(&["--seat-map", "D,E,F", "--no-fingerprints"]);
    for k in 0..3 {
        u = u.with(&["--accept-typed-letter", &format!("@{k}")]);
    }
    let o = u.run_in(DEV);
    code(&o, 0);
    let card = card_of(&o);
    let id = line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let keys = keys_for(Route::UnboundFill, &u, 0);
    let mut fails = Vec::new();
    for (verb, tail) in [(Verb::Create, CREATE_TAIL), (Verb::Upgrade, UPGRADE_TAIL)] {
        let text = format!(
            "hot child 24/0 of seed A fills one of set {id}'s seats @0, @1 or @2, none of them its hot seat: {tail}"
        );
        for flag in FLAGS {
            let o = run(verb, given(flag, &card, &keys));
            check(
                &mut fails,
                &format!("{verb:?} {flag}"),
                &o,
                &Expect::Refused(vec![text.clone()]),
            );
            if verb == Verb::Upgrade && all(&o).contains("let the search take another child") {
                fails.push(format!("{verb:?} {flag}: the `create` remedy"));
            }
        }
    }
    report(&fails, 4);
}
