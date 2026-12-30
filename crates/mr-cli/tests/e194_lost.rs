//! Rows of the errata E194 and E195:
//! `lost-or-stolen` puts the older-epoch line under every shape that a
//! member at another epoch could change, and the lines that explain the
//! seeds typed at a prompt say how a seed with a passphrase is given.

use std::process::Output;

#[allow(unused_imports)]
use crate::fj1_common::*;
use crate::fj3_common::{h_fill, h_run, out_lines};
use crate::root_fixtures::own_seed;

/// TRACE's testnet tip: height and time.
const H: i64 = 1_000_000;
const T: i64 = 1_900_000_000;

/// The passphrase of the passphrase seeds here.
const PP: &str = "correct horse";

/// The words the lines that explain a seeds prompt say of a seed with a
/// passphrase (errata E195).
const PP_WORDS: &str = "a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds";

/// `mr lost-or-stolen` over `c`'s card with `items`, at the tip (`height`,
/// `time`).
fn los_at(c: &Made, items: &str, height: i64, time: i64) -> Output {
    let mut a = vec!["lost-or-stolen".to_owned()];
    a.extend(c.strings.clone());
    a.extend(items.split_whitespace().map(str::to_owned));
    a.extend(s(&["--network", "testnet", "--height"]));
    a.push(height.to_string());
    a.push("--time".to_owned());
    a.push(time.to_string());
    mr(&a)
}

/// The older-epoch line of shape `k` (errata E194), `compromised` as the
/// shape is.
fn older_line(c: &Made, k: usize, compromised: bool) -> String {
    let flag = if compromised { " --compromised" } else { "" };
    format!(
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {} --network testnet --shape {k} --epoch E --slot S --for-spend{flag} --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths",
        c.strings.join(" ")
    )
}

fn position(ls: &[String], prefix: &str, o: &Output) -> usize {
    ls.iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starting {prefix:?} in:\n{}", out(o)))
}

/// Two shapes with moving locks, C's and F's seats alone each after a
/// height.
fn two_moving() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "template wsh(or_i(pk(@0),and_v(v:pk(@1),after(1001000))))\nslots none\ndelta-blocks 52560",
            "template wsh(or_i(pk(@2),and_v(v:pk(@3),after(1001005))))\nslots none\ndelta-blocks 52560",
        ]),
        "--seat-map",
        "B,C,D,F",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('D', 2, 0),
        key('F', 3, 0),
    ]);
    a.extend(roles(&[
        "alice=creator:B,D",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    a.push("--hot-cold-seed".to_owned());
    create(&a)
}

#[test]
fn e194_older_epoch_line_under_each_shape() {
    let c = two_moving();
    // Past the locks of epoch 0, before those of epoch 1: a deposit of epoch
    // 0 is open now, though the line of each shape reads epoch 1.
    let height = 1_001_100;
    let o = los_at(&c, "@0 @2 --held @1,@3", height, T);
    exit(&o, 0);
    let ls = out_lines(&o);
    let mut at = Vec::new();
    for k in 0..2 {
        let line = position(&ls, &format!("you cannot sweep shape {k} now "), &o);
        assert_eq!(ls[line + 1], older_line(&c, k, true), "{}", out(&o));
        at.push(line);
    }
    assert_eq!(
        ls.iter()
            .filter(|l| l.starts_with("a deposit at another epoch"))
            .count(),
        2,
        "{}",
        out(&o)
    );
    assert_eq!(
        ls.iter().filter(|l| l.starts_with("E and S: ")).count(),
        1,
        "{}",
        out(&o)
    );
    // Each line's command, run now at epoch 0 with the seeds held: open.
    for (k, seed, plates) in [(0, words('C', 1), [0, 2, 3]), (1, words('F', 3), [0, 1, 2])] {
        let line = &ls[at[k] + 1];
        let p: Vec<String> = plates.iter().map(|&i| c.plate(i)).collect();
        let m = h_run(line, 0, 0, height, &[seed], Some(&p));
        exit(&m, 0);
        holds(&all(&m), "your seeds sign it; open now");
    }
}

#[test]
fn e194_older_epoch_line_under_each_at43_shape() {
    let c = two_moving();
    let o = los_at(
        &c,
        "--destroyed ms1@0 --destroyed signer@0 --destroyed ms1@2 --destroyed signer@2 --held @1,@3",
        1_001_100,
        T,
    );
    exit(&o, 0);
    let ls = out_lines(&o);
    for (k, seed, plates) in [(0, words('C', 1), [0, 2, 3]), (1, words('F', 3), [0, 1, 2])] {
        let line = position(&ls, &format!("shape {k}: frozen until "), &o);
        assert_eq!(ls[line + 1], older_line(&c, k, false), "{}", out(&o));
        // Its command, run now at epoch 0 with the seeds held: open.
        let p: Vec<String> = plates.iter().map(|&i| c.plate(i)).collect();
        let m = h_run(&ls[line + 1], 0, 0, 1_001_100, &[seed], Some(&p));
        exit(&m, 0);
        holds(&all(&m), "your seeds sign it; open now");
    }
}

// ---- the random row ---------------------------------------------------------

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// 0 … n - 1.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// The deltas of every card drawn: one year.
const DELTA_BLOCKS: i64 = 52_560;
const DELTA_SECONDS: i64 = 31_536_000;

/// An `after()`, at epoch 0.
#[derive(Clone, Copy, Debug)]
enum After {
    Height(i64),
    Time(i64),
}

impl After {
    fn value(self) -> i64 {
        match self {
            After::Height(v) | After::Time(v) => v,
        }
    }

    /// Whether the lock of epoch `e` is reached at the tip (BIP 65, BIP 113).
    fn reached(self, e: i64, height: i64, time: i64) -> bool {
        match self {
            After::Height(v) => v + e * DELTA_BLOCKS <= height,
            After::Time(v) => v + e * DELTA_SECONDS < time,
        }
    }
}

/// A spending path of the model: `need` of `seats`, after `after`, `older`
/// units (blocks, or 512 s units) after each deposit (0: none).
#[derive(Clone, Debug)]
struct ModelPath {
    seats: Vec<u8>,
    need: usize,
    after: Option<After>,
    older: i64,
}

/// A shape of the model: its script with `#0`, `#1`, `#2` for its seats, its
/// paths, and whether its relative locks are in time.
struct ModelShape {
    script: String,
    seats: Vec<u8>,
    paths: Vec<ModelPath>,
    older_in_time: bool,
}

/// One shape over three of the seats `pool`.
fn draw_shape(r: &mut Rng, pool: &[u8]) -> ModelShape {
    let mut seats = pool.to_vec();
    for i in (1..seats.len()).rev() {
        seats.swap(i, r.below(i as u64 + 1) as usize);
    }
    let (a, b, c) = (seats[0], seats[1], seats[2]);
    let time = r.below(2) == 1;
    let lock = |r: &mut Rng| {
        if time {
            After::Time(T + 1_000_000 + r.below(3_000_000) as i64)
        } else {
            After::Height(H + 2_000 + r.below(6_000) as i64)
        }
    };
    let older_in_time = r.below(2) == 1;
    let older = if older_in_time {
        // 100 to 200 days, in units of 512 s.
        17_000 + r.below(16_000) as i64
    } else {
        4_032 + r.below(40_000) as i64
    };
    let older_text = if older_in_time {
        older + (1 << 22)
    } else {
        older
    };
    let path = |seats: &[u8], need: usize, after: Option<After>, older: i64| ModelPath {
        seats: seats.to_vec(),
        need,
        after,
        older,
    };
    let (x, y) = (lock(r), lock(r));
    let (script, used, paths) = match r.below(5) {
        0 => (
            format!("wsh(or_i(pk(@{a}),and_v(v:pk(@{b}),after({}))))", x.value()),
            vec![a, b],
            vec![path(&[a], 1, None, 0), path(&[b], 1, Some(x), 0)],
        ),
        1 => (
            format!("wsh(or_d(pk(@{a}),and_v(v:pkh(@{b}),older({older_text}))))"),
            vec![a, b],
            vec![path(&[a], 1, None, 0), path(&[b], 1, None, older)],
        ),
        2 => (
            format!(
                "wsh(or_d(multi(2,@{a},@{b}),and_v(v:pkh(@{c}),after({}))))",
                x.value()
            ),
            vec![a, b, c],
            vec![path(&[a, b], 2, None, 0), path(&[c], 1, Some(x), 0)],
        ),
        3 => (
            format!(
                "wsh(or_i(and_v(v:pk(@{a}),after({})),and_v(v:pk(@{b}),older({older_text}))))",
                x.value()
            ),
            vec![a, b],
            vec![path(&[a], 1, Some(x), 0), path(&[b], 1, None, older)],
        ),
        _ => (
            format!(
                "wsh(or_i(and_v(v:pk(@{a}),after({})),and_v(v:pk(@{b}),and_v(v:after({}),older({older_text})))))",
                x.value(),
                y.value()
            ),
            vec![a, b],
            vec![path(&[a], 1, Some(x), 0), path(&[b], 1, Some(y), older)],
        ),
    };
    ModelShape {
        script,
        seats: used,
        paths,
        older_in_time,
    }
}

/// The least relative lock over the paths that the seats `u` sign on a member
/// of epoch `e` whose `after()` is reached; `None` when there is none.
fn model_best(s: &ModelShape, u: &[u8], e: i64, height: i64, time: i64) -> Option<i64> {
    s.paths
        .iter()
        .filter(|p| p.seats.iter().filter(|x| u.contains(x)).count() >= p.need)
        .filter(|p| p.after.is_none_or(|a| a.reached(e, height, time)))
        .map(|p| p.older)
        .min()
}

/// What a line of `lost-or-stolen` says of a shape, in the model's measure:
/// `None` it cannot be swept now, `Some(0)` it can, `Some(n)` deposits older
/// than `n` units can.
fn claim(line: &str, s: &ModelShape) -> Option<i64> {
    if line.starts_with("you cannot sweep ") {
        return None;
    }
    if line.starts_with("you can sweep shape ") {
        return Some(0);
    }
    let age = line
        .split(" older than ")
        .nth(1)
        .and_then(|x| x.split(" now with ").next())
        .unwrap_or_else(|| panic!("no age in {line:?}"));
    let (n, unit) = age.split_once(' ').unwrap_or_else(|| panic!("{age:?}"));
    let n: i64 = n.replace(',', "").parse().expect("a number");
    assert_eq!(unit.starts_with("day"), s.older_in_time, "{line}");
    // The days of the model's lock, rounded down: compare in days.
    Some(
        s.paths
            .iter()
            .map(|p| p.older)
            .filter(|&v| v > 0)
            .find(|&v| {
                if s.older_in_time {
                    v * 512 / 86_400 == n
                } else {
                    v == n
                }
            })
            .unwrap_or_else(|| panic!("no lock of the model reads {age:?}")),
    )
}

/// Whether `a` sweeps more than `b` claims.
fn better(a: Option<i64>, b: Option<i64>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x < y,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

const SEEDS: [char; 4] = ['B', 'C', 'D', 'F'];

/// A card of one to three random shapes, and the model of them.
fn draw_card(r: &mut Rng) -> (Made, Vec<ModelShape>) {
    loop {
        let n = 1 + r.below(3) as usize;
        let shapes_: Vec<ModelShape> = (0..n).map(|_| draw_shape(r, &[0, 1, 2, 3])).collect();
        // A card numbers its seats in the order in which its shapes first
        // name them.
        let mut used: Vec<u8> = Vec::new();
        for s in &shapes_ {
            for part in s.script.split('@').skip(1) {
                let i = part.as_bytes()[0] - b'0';
                if !used.contains(&i) {
                    used.push(i);
                }
            }
        }
        let dense = |i: u8| used.iter().position(|&x| x == i).expect("used") as u8;
        let renumber = |text: &str| {
            used.iter()
                .fold(text.to_owned(), |t, &i| {
                    t.replace(&format!("@{i}"), &format!("#{}", dense(i)))
                })
                .replace('#', "@")
        };
        let shapes_: Vec<ModelShape> = shapes_
            .into_iter()
            .map(|s| ModelShape {
                script: renumber(&s.script),
                seats: s.seats.iter().map(|&i| dense(i)).collect(),
                paths: s
                    .paths
                    .iter()
                    .map(|p| ModelPath {
                        seats: p.seats.iter().map(|&i| dense(i)).collect(),
                        ..p.clone()
                    })
                    .collect(),
                older_in_time: s.older_in_time,
            })
            .collect();
        // Each block gives the delta of each kind of lock it has.
        let blocks: Vec<String> = shapes_
            .iter()
            .map(|s| {
                let has = |time: bool| {
                    s.paths
                        .iter()
                        .any(|p| p.after.is_some_and(|a| matches!(a, After::Time(_)) == time))
                };
                let mut delta = String::new();
                if has(false) {
                    delta.push_str(&format!("\ndelta-blocks {DELTA_BLOCKS}"));
                }
                if has(true) {
                    delta.push_str(&format!("\ndelta-seconds {DELTA_SECONDS}"));
                }
                format!("template {}\nslots none{delta}", s.script)
            })
            .collect();
        let blocks: Vec<&str> = blocks.iter().map(String::as_str).collect();
        let seats = used.len();
        let mut a = s(&["--shapes", &shapes(&blocks), "--seat-map"]);
        a.push(
            SEEDS[..seats]
                .iter()
                .map(char::to_string)
                .collect::<Vec<_>>()
                .join(","),
        );
        a.push("--keys".to_owned());
        a.extend((0..seats).map(|i| key(SEEDS[i], i as u8, 0)));
        let mine = SEEDS[..seats]
            .iter()
            .map(char::to_string)
            .collect::<Vec<_>>()
            .join(",");
        a.extend(roles(&[&format!("alice=creator:{mine}")]));
        a.push("--hot-cold-seed".to_owned());
        // A time delta's epochs end before 2038: said, at these tips.
        if shapes_
            .iter()
            .flat_map(|s| &s.paths)
            .any(|p| matches!(p.after, Some(After::Time(_))))
        {
            a.push("--accept-set-end".to_owned());
        }
        let o = create_output(&a);
        // A card that `create` refuses (two equal shapes, say) is drawn again.
        if o.status.code() == Some(0) {
            return (made_from(&a, &o), shapes_);
        }
    }
}

#[test]
fn e194_no_cannot_without_the_older_epoch_line() {
    let mut r = Rng(0x00e1_9400_0000_0001);
    // Lines that a member at another epoch sweeps better: "cannot", and
    // "older than".
    let (mut cannot, mut older, mut later_shape) = (0, 0, 0);
    let mut bad = Vec::new();
    for _ in 0..24 {
        let (c, model) = draw_card(&mut r);
        let seats = model
            .iter()
            .flat_map(|s| s.seats.iter().copied())
            .max()
            .expect("a seat")
            + 1;
        for _ in 0..8 {
            let stolen: Vec<u8> = loop {
                let v: Vec<u8> = (0..seats).filter(|_| r.below(2) == 1).collect();
                if !v.is_empty() {
                    break v;
                }
            };
            let held: Vec<u8> = (0..seats).filter(|_| r.below(3) != 0).collect();
            let height = H + r.below(130_000) as i64;
            let time = T + r.below(80_000_000) as i64;
            let at = |i: &u8| format!("@{i}");
            let held_text = if held.is_empty() {
                "none".to_owned()
            } else {
                held.iter().map(at).collect::<Vec<_>>().join(",")
            };
            let items = format!(
                "{} --held {held_text}",
                stolen.iter().map(at).collect::<Vec<_>>().join(" ")
            );
            let o = los_at(&c, &items, height, time);
            if o.status.code() != Some(0) {
                panic!("{:?} {items}:\n{}", c.args, all(&o));
            }
            let ls = out_lines(&o);
            let heads: Vec<(usize, usize)> = ls
                .iter()
                .enumerate()
                .filter_map(|(i, l)| {
                    let k = [
                        "you can sweep shape ",
                        "you cannot sweep shape ",
                        "you can sweep every deposit to shape ",
                    ]
                    .iter()
                    .find_map(|h| l.strip_prefix(h))?;
                    Some((i, k.split(' ').next()?.parse().ok()?))
                })
                .collect();
            for (n, &(i, k)) in heads.iter().enumerate() {
                let s = &model[k];
                let said = claim(&ls[i], s);
                let best = (0..4)
                    .filter_map(|e| model_best(s, &held, e, height, time))
                    .min();
                // The model never sees less than the program.
                assert!(
                    !better(said, best),
                    "model {best:?}, line {:?}\n{:?} {items} {height} {time}",
                    ls[i],
                    c.args
                );
                if !better(best, said) {
                    continue;
                }
                if said.is_none() {
                    cannot += 1;
                } else {
                    older += 1;
                }
                if n > 0 {
                    later_shape += 1;
                }
                let end = heads.get(n + 1).map_or(ls.len(), |x| x.0);
                let shape = format!(" --shape {k} ");
                let stands = ls[i + 1..end].iter().any(|l| {
                    l.starts_with("a deposit at another epoch may open sooner")
                        && (model.len() == 1 || l.contains(&shape))
                });
                if !stands {
                    bad.push(format!(
                        "shape {k} of {:?}: {items} --height {height} --time {time}: {}",
                        model.iter().map(|s| &s.script).collect::<Vec<_>>(),
                        ls[i]
                    ));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} lines with no older-epoch line under them (of {cannot} \"cannot\" and {older} \"older than\"); the first:\n{}",
        bad.len(),
        bad[..bad.len().min(3)].join("\n")
    );
    assert!(
        cannot >= 10 && older >= 3 && later_shape >= 10,
        "the draws test too little: cannot {cannot}, older {older}, later shapes {later_shape}"
    );
}

// ---- errata E195: a seed with a passphrase ----------------------------------

/// Seed C at seat `seat`, with [`PP`].
fn pp_seed(seat: usize) -> mr_codec::seeds::Seed {
    own_seed('C', seat, PP)
}

#[test]
fn e195_sweep_command_with_a_passphrase_seed() {
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(52560))))"]),
        "--seat-map",
        "B,D,C",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('D', 1, 0),
        format!("@2={}", record_at(&pp_seed(2), 2, 0)),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:D",
    ]));
    a.push("--hot-cold-seed".to_owned());
    let c = create(&a);
    let o = los_at(&c, "@0 --held @2", H, T);
    exit(&o, 0);
    let ls = out_lines(&o);
    let line = &ls[position(&ls, "you can sweep every deposit to shape 0 ", &o)];
    let gloss = &ls[position(&ls, "E and S: ", &o)];
    holds(
        gloss,
        &format!(
            "(for the hot seat: its parent's, or the hot child's own ms1 plate); {PP_WORDS}; KIT_PLATES "
        ),
    );
    // As the two lines say: the command, `--passphrase-stdin 1` for the one
    // seed typed, and its passphrase after the empty line.
    let mut w = h_fill(
        line,
        0,
        0,
        H,
        &[pp_seed(2).words_text().to_string()],
        Some(&[c.plate(0), c.plate(1)]),
    );
    let at = w.iter().position(|x| x == "--keys").expect("--keys");
    w.splice(at..at, s(&["--passphrase-stdin", "1"]));
    let m = crate::seeds_stdin::run(&w, &format!("{PP}\n"));
    exit(&m, 0);
    holds(&all(&m), "your seeds sign it");
}

/// N's shapes with carol's seed at @2 a passphrase seed, `extra` appended.
fn pp_first(extra: &[&str]) -> Made {
    pp_card(extra, ["alice=creator:B", "bob=heir:D", "carol=cosigner:C"])
}

/// [`pp_first`]'s card with `kit_roles`.
fn pp_card(extra: &[&str], kit_roles: [&str; 3]) -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "B,D,C",
        "--keys",
    ]);
    a.extend([
        key('B', 0, 0),
        key('D', 1, 0),
        format!("@2={}", record_at(&pp_seed(2), 2, 0)),
    ]);
    a.extend(roles(&kit_roles));
    a.push("--hot-cold-seed".to_owned());
    a.extend(s(extra));
    create(&a)
}

/// A card without fingerprints: the one whose kits print "your check: ".
const NO_FP: [&str; 7] = [
    "--no-fingerprints",
    "--accept-typed-letter",
    "@0",
    "--accept-typed-letter",
    "@1",
    "--accept-typed-letter",
    "@2",
];

/// `n`'s successor, `extra` appended: bob's seat @1 takes seed H, carol
/// keeps her passphrase seed.
fn pp_successor(n: &Made, extra: &[&str]) -> Made {
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", word1('H', 1)),
        "--keys",
    ]);
    v.extend([
        key('B', 0, 0),
        key('H', 1, 1),
        format!("@2={}", record_at(&pp_seed(2), 2, 0)),
    ]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:H",
        "carol=cosigner:C",
    ]));
    v.push("--hot-cold-seed".to_owned());
    v.extend(s(extra));
    create(&v)
}

/// `line`'s `mr verify` filled in with `fills` and carol's words, with the
/// passphrase given as [`PP_WORDS`] say: passed.
fn check_passes(line: &str, fills: &[(&str, Vec<String>)]) {
    let mut all_fills = fills.to_vec();
    all_fills.push(("THEIR_SEEDS", vec![pp_seed(2).words_text().to_string()]));
    all_fills.push(("THEIR_OWN_SEED", vec![pp_seed(2).words_text().to_string()]));
    all_fills.push(("THEIR_DEVICE_RECORD", vec![record_at(&pp_seed(2), 2, 0)]));
    let mut w = fill(&span_args(line, "mr verify "), &all_fills);
    let at = w.iter().position(|x| x == "--keys").expect("--keys");
    w.splice(at..at, s(&["--passphrase-stdin", "1"]));
    let o = crate::seeds_stdin::run(&w, &format!("{PP}\n"));
    exit(&o, 0);
    holds(&all(&o), "verify: passed");
}

fn carols_line(m: &Made, head: &str) -> String {
    m.notes("carol")
        .into_iter()
        .find(|l| l.starts_with(head))
        .unwrap_or_else(|| panic!("no {head:?} line:\n{}", m.stdout))
}

#[test]
fn e195_newer_card_line_with_a_passphrase_seed() {
    let n = pp_first(&[]);
    let m = pp_successor(&n, &[]);
    let line = carols_line(&n, "When a newer card for this set reaches you:");
    holds(&line, &format!("came with the new card, {PP_WORDS}, "));
    let mut checks = n.seat_checks("carol");
    checks.extend(m.seat_checks("carol"));
    check_passes(
        &line,
        &[
            ("NEW_CARD", m.strings.clone()),
            ("MR1_CARD", vec![n.value()]),
            (
                "THEIR_KIT_MK1_PLATES",
                vec![n.plate(0), n.plate(1), m.plate(1)],
            ),
            ("THEIR_KIT_SEAT_CHECKS", check_args(&checks)),
        ],
    );
}

#[test]
fn e195_first_card_check_line_with_a_passphrase_seed() {
    let n = pp_first(&NO_FP);
    let line = carols_line(&n, "your check: ");
    holds(&line, &format!("each with its flag; {PP_WORDS}"));
    check_passes(
        &line,
        &[
            ("MR1_CARD", n.strings.clone()),
            ("THEIR_KIT_MK1_PLATES", vec![n.plate(0), n.plate(1)]),
            ("THEIR_KIT_SEAT_CHECKS", check_args(&n.seat_checks("carol"))),
        ],
    );
}

#[test]
fn e195_successor_check_line_with_a_passphrase_seed() {
    let n = pp_first(&NO_FP);
    let m = pp_successor(&n, &NO_FP);
    let line = carols_line(&m, "your check: ");
    holds(&line, &format!("each with its flag; {PP_WORDS}. "));
    let mut checks = n.seat_checks("carol");
    checks.extend(m.seat_checks("carol"));
    check_passes(
        &line,
        &[
            ("MR1_CARD", m.strings.clone()),
            ("CHAIN_CARD", vec![n.value()]),
            (
                "THEIR_KIT_MK1_PLATES",
                vec![n.plate(0), n.plate(1), m.plate(1)],
            ),
            ("THEIR_KIT_SEAT_CHECKS", check_args(&checks)),
        ],
    );
}

#[test]
fn e195_addendum_check_line_with_a_passphrase_seed() {
    let n = pp_first(&NO_FP);
    let mut v = s(&[
        "--addendum-to",
        &n.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('G', 3, 0)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:D",
        "carol=cosigner:C",
        "dan=cosigner:G",
    ]));
    v.extend(["--no-fingerprints", "--accept-typed-letter", "@3"].map(str::to_owned));
    let m = create(&v);
    let line = carols_line(&m, "your check: ");
    holds(&line, &format!("each with its flag; {PP_WORDS}. "));
    let mut checks = n.seat_checks("carol");
    checks.extend(m.seat_checks("carol"));
    check_passes(
        &line,
        &[
            ("MR1_CARD", m.strings.clone()),
            ("CHAIN_CARD", vec![n.value()]),
            (
                "THEIR_KIT_MK1_PLATES",
                vec![n.plate(0), n.plate(1), m.plate(3)],
            ),
            ("THEIR_KIT_SEAT_CHECKS", check_args(&checks)),
        ],
    );
}

#[test]
fn e195_heir_chain_page_names_the_passphrase() {
    let o = mr(&s(&["procedure", "an-heir-finds-a-chain-in-the-kit"]));
    exit(&o, 0);
    let page = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
    holds(
        &page,
        &format!("YOUR_SEED your seed's words or its ms1 plate ({PP_WORDS}) and KIT_PLATES"),
    );
}

/// Seat @2's "typed, not checked against a seed" line.
fn typed_line(m: &Made) -> String {
    m.stdout
        .lines()
        .chain(m.stderr.lines())
        .map(str::trim)
        .find(|l| {
            l.starts_with("seat 2: letter C ") && l.contains("typed, not checked against a seed")
        })
        .unwrap_or_else(|| panic!("no typed line:\n{}\n{}", m.stdout, m.stderr))
        .to_owned()
}

/// `w`, a printed command filled in for a passphrase seed given first: as
/// printed it fails; with the passphrase given as [`PP_WORDS`] say, it
/// runs, and that run's output is returned.
fn as_printed_then_with_the_passphrase(w: &[String]) -> Output {
    let o = crate::seeds_stdin::run(w, "");
    exit(&o, 1);
    holds(&err(&o), "no passphrase was given");
    with_the_passphrase(w)
}

/// `w` with `--passphrase-stdin 1` and its passphrase: it runs.
fn with_the_passphrase(w: &[String]) -> Output {
    let mut w = w.to_vec();
    let at = w
        .iter()
        .position(|x| x == "--keys" || x == "--seat-lines")
        .expect("--keys or --seat-lines");
    w.splice(at..at, s(&["--passphrase-stdin", "1"]));
    let o = crate::seeds_stdin::run(&w, &format!("{PP}\n"));
    exit(&o, 0);
    o
}

#[test]
fn e195_unchecked_seat_check_with_a_passphrase_seed() {
    let n = pp_first(&[]);
    let line = typed_line(&n);
    holds(
        &line,
        &format!("(at its seeds prompt, THEIR_SEED; {PP_WORDS}) at their kit before"),
    );
    let o = as_printed_then_with_the_passphrase(&fill(
        &span_args(&line, "mr verify "),
        &[
            ("MR1_CARD", n.strings.clone()),
            ("THEIR_KIT_PLATES", vec![n.plate(0), n.plate(1)]),
            ("THEIR_KIT_SEAT_CHECKS", check_args(&n.seat_checks("carol"))),
            ("THEIR_SEED", vec![pp_seed(2).words_text().to_string()]),
        ],
    ));
    holds(&all(&o), "verify: passed");
}

#[test]
fn e195_unchecked_seat_lines_check_with_a_passphrase_seed() {
    // Carol's card is sealed: her check reads the seat-key lines, no card.
    let n = pp_card(&[], ["alice=creator:B", "bob=cosigner:D", "carol=heir:C"]);
    let line = typed_line(&n);
    holds(
        &line,
        &format!("(at its seeds prompt, THEIR_OWN_SEED; {PP_WORDS}) at their kit before"),
    );
    let seat_lines: Vec<String> = n
        .kit("carol")
        .iter()
        .map(|l| l.trim().to_owned())
        .filter(|l| l.starts_with("seat key: "))
        .collect();
    assert!(!seat_lines.is_empty(), "{}", n.stdout);
    let o = as_printed_then_with_the_passphrase(&fill(
        &span_args(&line, "mr verify "),
        &[
            ("THEIR_KIT_SEAT_LINES", vec![seat_lines.join("\n")]),
            ("THEIR_OWN_SEED", vec![pp_seed(2).words_text().to_string()]),
        ],
    ));
    holds(&all(&o), "verify: passed");
}

/// An `upgrade` whose seat @0 seed has a passphrase and whose (0, 0) lock
/// is past: the output, the two seeds' words and the two extra plates.
fn pp_upgrade() -> (Output, Vec<String>, Vec<String>) {
    use crate::m11_common::seeds_arg;
    use crate::m13b_common::{Recipe, Up};
    let mut u = Up::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(900000))))");
    u.seed_over
        .insert(0, Recipe::of(0, mr_codec::seeds::SeedLanguage::English, PP));
    let seeds = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let o = u
        .with(&["--seeds", &seeds, "--passphrase", "1=-"])
        .run_in(&format!("{PP}\n{PP}\n"));
    exit(&o, 0);
    let plates: Vec<String> = out_lines(&o)
        .iter()
        .filter_map(|l| l.strip_prefix("extra plate for seat @")?.split('`').nth(1))
        .map(plate_of)
        .collect();
    assert_eq!(plates.len(), 2, "{}", all(&o));
    let words = seeds.split(',').map(str::to_owned).collect();
    (o, words, plates)
}

/// The one line of `o` that holds both `mark` and a `mr {verb}` command,
/// and that command filled in.
fn upgrade_command(
    o: &Output,
    mark: &str,
    verb: &str,
    words: &[String],
    plates: &[String],
) -> (String, Vec<String>) {
    let line = out_lines(o)
        .into_iter()
        .find(|l| l.contains(mark) && l.contains(&format!("`mr {verb} ")))
        .unwrap_or_else(|| panic!("no {mark:?} line:\n{}", all(o)));
    let w = fill(
        &span_args(&line, &format!("mr {verb} ")),
        &[
            ("MR1_CARD", crate::m13a_common::card_strings(o)),
            ("SEEDS", words.to_vec()),
            (
                "E",
                // Epoch 0 is past its deadline: `address` receives at 2.
                vec![if verb == "address" { "2" } else { "0" }.to_owned()],
            ),
            ("I", vec!["0".to_owned()]),
            ("MK1_PLATES", plates.to_vec()),
            ("KEY_1", vec![plates[0].clone()]),
            ("KEY_2", vec![plates[1].clone()]),
        ],
    );
    (line, w)
}

#[test]
fn e195_upgrade_sweep_lines_with_a_passphrase_seed() {
    let (o, words, plates) = pp_upgrade();
    let prompt = format!("(at its seeds prompt, SEEDS; {PP_WORDS})");
    let (line, address) = upgrade_command(&o, "(2) ", "address", &words, &plates);
    holds(&line, &prompt);
    as_printed_then_with_the_passphrase(&address);
    // `member` reads the plates and checks no seed against them: it also
    // runs without the passphrase.
    let (line, member) = upgrade_command(&o, "(3) ", "member", &words, &plates);
    holds(&line, &prompt);
    with_the_passphrase(&member);
}

#[test]
fn e195_seat_check_step_with_a_passphrase_seed() {
    let (o, words, plates) = pp_upgrade();
    let mark = "compare the seat check of every seat a plate fills";
    let (line, verify) = upgrade_command(&o, mark, "verify", &words, &plates);
    holds(&line, &format!("(at its seeds prompt, SEEDS; {PP_WORDS})"));
    let v = as_printed_then_with_the_passphrase(&verify);
    holds(&all(&v), "verify: passed");
}

#[test]
fn e195_co_signer_page_names_the_passphrase() {
    let o = mr(&s(&["procedure", "for-a-co-signer"]));
    exit(&o, 0);
    let page = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
    holds(
        &page,
        &format!("came with the new card, {PP_WORDS}, THEIR_KIT_MK1_PLATES your kit's mk1 plates"),
    );
}
