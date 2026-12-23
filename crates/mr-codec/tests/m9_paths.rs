//! M9, RB stage C: the counting reading v(S) and the multi-key quorum (spec
//! §6 *Signer paths*, `e69c7f1`), one test per TRACE row.
//!
//! Every expected value is derived by hand in the comments; none is computed
//! with the code under test. The quorum's linear test is checked against the
//! definition by scanning every key set (the 2ⁿ scan) on seeded random trees.

use crate::m9_common;

use std::collections::BTreeSet;
use std::time::Instant;

use m9_common::*;
use mr_codec::Network;
use mr_codec::eval::{Evaluator, Tip};
use mr_codec::paths::{Count, LockKind, LockOrigin, PathLock, Rate, within_threshold};

fn set(k: &[u8]) -> BTreeSet<u8> {
    k.iter().copied().collect()
}

/// v(S) of member (0, 0) at `rate` for a deposit at `t`.
fn v(ev: &Evaluator, s: &[u8], rate: Rate, t: Tip) -> Option<i128> {
    ev.member_count(0, 0, rate, t).unwrap().value(&set(s))
}

fn lock(node: u32, kind: LockKind, value: i64, origin: LockOrigin) -> PathLock {
    PathLock {
        node,
        kind,
        value,
        unclamped: value,
        clamped: false,
        origin,
    }
}

fn lk(wait: i128, node: u32) -> Count {
    Count::Lock {
        wait,
        lock: lock(node, LockKind::Blocks, wait as i64, LockOrigin::Template),
    }
}

#[test]
fn m9_paths_counting_reading() {
    // Spec §6 L6638: v(S) bottom-up, the earliest wait after the deposit at
    // which S satisfies the tree, None for ∞.
    let t = tip(1_250_000);
    let s = Rate::Slow;
    // or_d(pk(@0), and_v(v:pk(@1), older(144))): an alternative of a key
    // and an `and` of a key with a lock of 144 · 660 = 95,040 s.
    let e = ev("wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))", NONE, &[]);
    assert_eq!(v(&e, &[], s, t), None);
    assert_eq!(v(&e, &[0], s, t), Some(0));
    assert_eq!(v(&e, &[1], s, t), Some(95_040));
    assert_eq!(v(&e, &[0, 1], s, t), Some(0));
    // An `and` form: the largest; both keys needed.
    let e = ev("wsh(and_v(v:pk(@0),pk(@1)))", NONE, &[]);
    assert_eq!(v(&e, &[0], s, t), None);
    assert_eq!(v(&e, &[0, 1], s, t), Some(0));
    // thresh(2): the 2nd smallest of [@0, @1, older(100)]: {0} gives
    // [0, ∞, 66,000], so 66,000; {} gives [∞, ∞, 66,000], so ∞; {0, 1}
    // gives [0, 0, 66,000], so 0.
    let e = ev("wsh(thresh(2,pk(@0),s:pk(@1),sln:older(100)))", NONE, &[]);
    assert_eq!(v(&e, &[0], s, t), Some(66_000));
    assert_eq!(v(&e, &[], s, t), None);
    assert_eq!(v(&e, &[0, 1], s, t), Some(0));
    // A tr(): the key path and the leaves are alternatives.
    let e = ev("tr(@0,{pk(@1),and_v(v:pk(@2),older(10))})", NONE, &[]);
    assert_eq!(v(&e, &[0], s, t), Some(0));
    assert_eq!(v(&e, &[1], s, t), Some(0));
    assert_eq!(v(&e, &[2], s, t), Some(6_600));
    assert_eq!(v(&e, &[3], s, t), None);
    // An unspendable internal key is ∞: under NUMS only the leaves spend.
    let e = ev("tr(NUMS,{pk(@0),and_v(v:pk(@1),older(10))})", NONE, &[]);
    assert_eq!(v(&e, &[], s, t), None);
    assert_eq!(v(&e, &[1], s, t), Some(6_600));
    // The descriptor layer: wpkh(), pkh() and a key-path-only tr() are a key.
    for text in ["wpkh(@0)", "pkh(@0)", "tr(@0)"] {
        let e = ev(text, NONE, &[]);
        assert_eq!(v(&e, &[0], s, t), Some(0), "{text}");
        assert_eq!(v(&e, &[1], s, t), None, "{text}");
    }
    // andor(X, Y, Z): the smaller of max(X, Y) and Z.
    let e = ev("wsh(andor(pk(@0),older(10),pk(@1)))", NONE, &[]);
    assert_eq!(v(&e, &[0], s, t), Some(6_600));
    assert_eq!(v(&e, &[1], s, t), Some(0));
    // Constants: `1` gives 0 and `0` gives ∞, and a wrapper its sub.
    let one = Count::Const(true);
    let zero = Count::Const(false);
    assert_eq!(one.value(&set(&[])), Some(0));
    assert_eq!(zero.value(&set(&[0])), None);
    let or = Count::Or(vec![zero.clone(), Count::Key(3)]);
    assert_eq!(or.value(&set(&[3])), Some(0));
    assert_eq!(or.value(&set(&[])), None);
    // A lock already past waits 0: after(1249000) at tip 1,250,000.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1249000))))",
        hx(52_560),
        &[],
    );
    assert_eq!(v(&e, &[1], s, t), Some(0));
    // No path is enumerated: the tree's seats are its keys.
    let e = ev("wsh(or_d(multi(2,@0,@1,@2),pk(@3)))", NONE, &[]);
    let c = e.member_count(0, 0, s, t).unwrap();
    assert_eq!(c.seats(), set(&[0, 1, 2, 3]));
}

#[test]
fn m9_paths_counting_hash_infinite() {
    // Spec §6 L6644 (r45 M-2): a hash fragment has v = ∞ in every key-set
    // test. mr's lexer refuses the template, so the card is written past it.
    use mr_codec::corpus_m6::{bip48_paths, raw_keyless, with_decl};
    let d = raw_keyless(&format!(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),sha256({}))))",
        "11".repeat(32)
    ));
    let d = with_decl(&d, bip48_paths(d.n));
    let e = Evaluator::from_walk(mr_codec::walk::unit_walk(&d).unwrap(), NONE, Vec::new()).unwrap();
    let t = tip(1_250_000);
    assert_eq!(v(&e, &[1], Rate::Slow, t), None, "a preimage no kit holds");
    assert_eq!(v(&e, &[0], Rate::Slow, t), Some(0));
    assert_eq!(v(&e, &[0, 1], Rate::Slow, t), Some(0));
    assert_eq!(Count::Hash.value(&set(&[0, 1, 2])), None);
    // Under a thresh it is one sub at ∞: thresh(1, hash, key) is the key.
    let th = Count::Thresh {
        k: 1,
        subs: vec![Count::Hash, Count::Key(0)],
    };
    assert_eq!(th.value(&set(&[0])), Some(0));
    assert_eq!(th.value(&set(&[])), None);
    // The committed vector.
    manifest_traces(
        "m9_paths_vec_counting_hash_fragment",
        "m9_paths_counting_hash_infinite",
    );
    let j = committed("m9_paths_vec_counting_hash_fragment");
    let cases = j["cases"].as_array().unwrap();
    let get = |s: &[u8]| {
        cases
            .iter()
            .find(|c| jkeys(&c["keys"]) == set(s))
            .unwrap_or_else(|| panic!("{s:?}"))["wait"]
            .clone()
    };
    assert_eq!(get(&[1]), serde_json::Value::Null);
    assert_eq!(get(&[0]), serde_json::json!(0));
}

#[test]
fn m9_paths_counting_multi_not_enumerated() {
    // Spec §6 L6664 (r43 M-8, r44 N-1): a multi of threshold k is 0 when S
    // holds at least k of its keys, else ∞; never split; no fragment is
    // refused for its size.
    let keys: Vec<String> = (0..31).map(|i| format!("@{i}")).collect();
    let text = format!("tr(NUMS,multi_a(15,{}))", keys.join(","));
    let started = Instant::now();
    let e = ev(&text, NONE, &[]);
    let t = tip(1_250_000);
    let c = e.member_count(0, 0, Rate::Slow, t).unwrap();
    let first: Vec<u8> = (0..15).collect();
    assert_eq!(c.value(&first.iter().copied().collect()), Some(0));
    let fourteen: Vec<u8> = (0..14).collect();
    assert_eq!(c.value(&fourteen.iter().copied().collect()), None);
    let odd: BTreeSet<u8> = (0..31).filter(|i| i % 2 == 1).collect();
    assert_eq!(odd.len(), 15);
    assert_eq!(c.value(&odd), Some(0));
    // C(31, 15) = 300,540,195 subsets: none is built.
    assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
    // A multi under a thresh is one sub: thresh(2, multi(2,@0,@1,@2),
    // a:pk(@3)) needs two of the three multi keys and @3.
    let e = ev("wsh(thresh(2,multi(2,@0,@1,@2),a:pk(@3)))", NONE, &[]);
    assert_eq!(v(&e, &[0, 1, 3], Rate::Slow, t), Some(0));
    assert_eq!(v(&e, &[1, 2, 3], Rate::Slow, t), Some(0));
    assert_eq!(v(&e, &[0, 3], Rate::Slow, t), None);
    assert_eq!(v(&e, &[0, 1, 2], Rate::Slow, t), None);
    // The committed vector.
    manifest_traces(
        "m9_paths_vec_counting_multi_a_15_of_31",
        "m9_paths_counting_multi_not_enumerated",
    );
    let j = committed("m9_paths_vec_counting_multi_a_15_of_31");
    assert_eq!(j["template"], text);
    for case in j["cases"].as_array().unwrap() {
        let n = jkeys(&case["keys"]).len();
        let want = if n >= 15 {
            serde_json::json!(0)
        } else {
            serde_json::Value::Null
        };
        assert_eq!(case["wait"], want, "{case}");
    }
}

#[test]
fn m9_paths_counting_lock_rates() {
    // Spec §6 L6650 (r45 M-7): a block counts at the test's rate: 660 s, 600
    // s or 540 s; a 512-s unit and a time lock are the same at every rate;
    // finiteness and v = 0 need no rate.
    let t = tip(1_250_000);
    let e = ev("wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))", NONE, &[]);
    assert_eq!(v(&e, &[1], Rate::Slow, t), Some(660_000));
    assert_eq!(v(&e, &[1], Rate::Nominal, t), Some(600_000));
    assert_eq!(v(&e, &[1], Rate::Fast, t), Some(540_000));
    for r in [Rate::Slow, Rate::Nominal, Rate::Fast] {
        assert_eq!(v(&e, &[0], r, t), Some(0));
        assert_eq!(v(&e, &[], r, t), None);
    }
    // older(4194314): the time flag and 10 units, 5,120 s at every rate.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(4194314))))",
        NONE,
        &[],
    );
    for r in [Rate::Slow, Rate::Nominal, Rate::Fast] {
        assert_eq!(v(&e, &[1], r, t), Some(5_120));
    }
    // after(1260000) from tip 1,250,000: 10,000 blocks at the rate.
    let e = ev(OWNER_HEIR, hx(52_560), &[]);
    assert_eq!(v(&e, &[1], Rate::Slow, t), Some(6_600_000));
    assert_eq!(v(&e, &[1], Rate::Fast, t), Some(5_400_000));
    // after(1800000000) from tip time T0 = 1,700,000,000: 100,000,000 s.
    let e = ev(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1800000000))))",
        tx(31_536_000),
        &[],
    );
    for r in [Rate::Slow, Rate::Fast] {
        assert_eq!(v(&e, &[1], r, t), Some(100_000_000));
    }
    // The threshold at the rate: 2,016 · 660 = 1,330,560 s is within it (at
    // most), one second more is not; ∞ never is.
    assert!(within_threshold(Some(1_330_560), Rate::Slow));
    assert!(!within_threshold(Some(1_330_561), Rate::Slow));
    assert!(within_threshold(Some(2_016 * 540), Rate::Fast));
    assert!(!within_threshold(None, Rate::Slow));
    assert!(within_threshold(Some(0), Rate::Slow));
}

#[test]
fn m9_paths_counting_binding_lock_tie() {
    // Spec §6 L6688 (r45 M-6): each value carries the lock that sets it; a
    // tie goes to the sub first in the member's script text order, a lock a
    // row adds included, not to the lower node id.
    let all = set(&[]);
    // Two locks of one wait in an `and`: the first in text (node 9, not 3).
    let and = Count::And(vec![lk(100, 9), lk(100, 3)]);
    let r = and.reading(&all);
    assert_eq!(r.wait, Some(100));
    assert_eq!(r.lock.unwrap().node, 9);
    // The largest sets it.
    let and = Count::And(vec![lk(50, 1), lk(100, 2)]);
    assert_eq!(and.reading(&all).lock.unwrap().node, 2);
    // An alternative: the smallest; a tie the first in text.
    let or = Count::Or(vec![lk(100, 7), lk(100, 4), lk(200, 1)]);
    assert_eq!(or.reading(&all).lock.unwrap().node, 7);
    // A thresh: the sub whose value it takes; on a tie the first in text.
    let th = Count::Thresh {
        k: 2,
        subs: vec![lk(10, 5), lk(30, 8), lk(30, 2)],
    };
    let r = th.reading(&all);
    assert_eq!(r.wait, Some(30));
    assert_eq!(r.lock.unwrap().node, 8);
    // A key or a constant carries none.
    let key = Count::And(vec![Count::Key(0), Count::Const(true)]);
    let r = key.reading(&set(&[0]));
    assert_eq!((r.wait, r.lock), (Some(0), None));
    // A row's added lock, first in the script text: add-wait on the heir's
    // unit writes and_v(v:older(w), <unit>), so older(w) precedes the
    // unit's after() in the text but has the larger node id. at tip
    // 1,250,000 the after(1250100) waits 100 blocks; add-wait:100 ties it.
    let t = tip(1_250_000);
    let tpl_text = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1250100))))";
    let e = ev(tpl_text, hx(52_560), &["keep add-wait:100"]);
    let r = e
        .member_count(0, 1, Rate::Slow, t)
        .unwrap()
        .reading(&set(&[1]));
    assert_eq!(r.wait, Some(66_000));
    let l = r.lock.unwrap();
    assert_eq!(l.origin, LockOrigin::Added, "the added lock, first in text");
    assert_eq!(l.kind, LockKind::Blocks);
    // Without the tie the larger lock binds either way.
    let e = ev(tpl_text, hx(52_560), &["keep add-wait:99"]);
    let l = e
        .member_count(0, 1, Rate::Slow, t)
        .unwrap()
        .reading(&set(&[1]))
        .lock
        .unwrap();
    assert_eq!(l.kind, LockKind::Height);
    let e = ev(tpl_text, hx(52_560), &["keep add-wait:101"]);
    let l = e
        .member_count(0, 1, Rate::Slow, t)
        .unwrap()
        .reading(&set(&[1]))
        .lock
        .unwrap();
    assert_eq!(l.origin, LockOrigin::Added);
}

#[test]
fn m9_paths_quorum_definition() {
    // Spec §6 L6714 (r44 I-1, r45 I-1, r46 N-2): x sits inside a multi-key
    // quorum when some S of two or more seats, x among them, has v(S) <
    // v(S \ {τ}) for every τ of S.
    let t = tip(1_250_000);
    let q = |text: &str| {
        let c = ev(text, NONE, &[])
            .member_count(0, 0, Rate::Slow, t)
            .unwrap();
        c.seats()
            .into_iter()
            .filter(|&x| c.in_quorum(x))
            .collect::<BTreeSet<u8>>()
    };
    // Every key of a 2-of-3 is in a quorum.
    assert_eq!(q("wsh(multi(2,@0,@1,@2))"), set(&[0, 1, 2]));
    // multi(1,…) and thresh(1,…) are single-key paths, never a quorum.
    assert_eq!(q("wsh(multi(1,@0,@1))"), set(&[]));
    assert_eq!(q("wsh(thresh(1,pk(@0),s:pk(@1)))"), set(&[]));
    // A dominated path is not a quorum: {0, 1} spends at 50 blocks, as {0}
    // alone does; {1, 2} is a quorum.
    assert_eq!(
        q("wsh(or_i(and_v(v:pk(@0),older(50)),and_v(v:pk(@1),pk(@2))))"),
        set(&[1, 2])
    );
    // A lock shortens a quorum: thresh(2, @0, @1, older(100)): {0, 1} spends
    // at once where {0} waits 100 blocks, so both are in a quorum.
    assert_eq!(
        q("wsh(thresh(2,pk(@0),s:pk(@1),sln:older(100)))"),
        set(&[0, 1])
    );
    // The owner-heir shape: two single-key paths, no quorum.
    let c = ev(OWNER_HEIR, hx(52_560), &[])
        .member_count(0, 0, Rate::Slow, t)
        .unwrap();
    assert!(!c.in_quorum(0) && !c.in_quorum(1));
}

// ---- the linear test against the 2ⁿ scan -------------------------------------

/// xorshift64*: a seeded generator, so the property run is reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A random tree of `and` forms, alternatives, `andor`, `thresh`, multi
/// fragments, locks (some already past, wait 0) and constants, each seat
/// used once, at most 8 seats.
fn random_tree(r: &mut Rng, depth: u32, next: &mut u8) -> Count {
    let leaf = depth == 0 || r.below(3) == 0;
    if leaf {
        return match r.below(8) {
            0 => Count::Const(r.below(2) == 0),
            1 | 2 => lk([0, 10, 20, 30][r.below(4) as usize], r.below(64) as u32),
            3 if *next + 2 <= 8 => {
                let n = 2 + r.below(u64::from((8 - *next).min(3) - 1)) as u8;
                let keys: Vec<u8> = (*next..*next + n).collect();
                *next += n;
                Count::Multi {
                    k: 1 + r.below(u64::from(n)) as usize,
                    keys,
                }
            }
            _ if *next < 8 => {
                *next += 1;
                Count::Key(*next - 1)
            }
            _ => Count::Const(true),
        };
    }
    let n = 2 + r.below(2) as usize;
    let mut subs: Vec<Count> = (0..n).map(|_| random_tree(r, depth - 1, next)).collect();
    match r.below(4) {
        0 => Count::And(subs),
        1 => Count::Or(subs),
        2 => {
            // andor(X, Y, Z) as the alternative of and(X, Y) against Z.
            let z = if subs.len() == 3 {
                subs.pop().unwrap()
            } else {
                random_tree(r, depth - 1, next)
            };
            Count::Or(vec![Count::And(subs), z])
        }
        _ => Count::Thresh {
            k: 1 + r.below(n as u64) as usize,
            subs,
        },
    }
}

/// A tree's seats, read here (not by the code under test).
fn seats_of(c: &Count) -> BTreeSet<u8> {
    match c {
        Count::Key(k) => [*k].into_iter().collect(),
        Count::Multi { keys, .. } => keys.iter().copied().collect(),
        Count::And(s) | Count::Or(s) | Count::Thresh { subs: s, .. } => {
            s.iter().flat_map(seats_of).collect()
        }
        _ => BTreeSet::new(),
    }
}

/// The definition, by scanning every key set of two or more seats.
fn quorum_scan(c: &Count, x: u8) -> bool {
    let seats: Vec<u8> = seats_of(c).into_iter().collect();
    let n = seats.len();
    let lt = |a: Option<i128>, b: Option<i128>| match (a, b) {
        (Some(a), Some(b)) => a < b,
        (Some(_), None) => true,
        _ => false,
    };
    (0u32..1 << n).any(|mask| {
        let s: BTreeSet<u8> = (0..n)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| seats[i])
            .collect();
        if s.len() < 2 || !s.contains(&x) {
            return false;
        }
        let vs = c.value(&s);
        s.iter().all(|&tau| {
            let mut less = s.clone();
            less.remove(&tau);
            lt(vs, c.value(&less))
        })
    })
}

#[test]
fn m9_paths_quorum_linear_test() {
    // Spec §6 L6721 (r45 I-2, r46): the linear read-once test equals the
    // definition, on seeded random trees with up to 8 seats each used once.
    let mut r = Rng(0x6d72_3172_6263_0001);
    let (mut trees, mut checks, mut inside) = (0, 0, 0);
    while trees < 4_000 {
        let mut next = 0;
        let c = random_tree(&mut r, 4, &mut next);
        if seats_of(&c).is_empty() {
            continue;
        }
        trees += 1;
        for x in seats_of(&c) {
            let scan = quorum_scan(&c, x);
            assert_eq!(c.in_quorum(x), scan, "seat {x} of {c:?}");
            checks += 1;
            inside += usize::from(scan);
        }
    }
    // Both answers occur often enough to mean something.
    assert!(checks > 8_000 && inside > 1_000 && checks - inside > 1_000);
    // The time a template's check takes stays linear: 31 seats.
    let keys: Vec<String> = (0..31).map(|i| format!("@{i}")).collect();
    let e = ev(
        &format!("tr(NUMS,multi_a(15,{}))", keys.join(",")),
        NONE,
        &[],
    );
    let c = e.member_count(0, 0, Rate::Slow, tip(1_250_000)).unwrap();
    let started = Instant::now();
    assert!((0..31).all(|x| c.in_quorum(x)));
    assert!(started.elapsed().as_secs() < 2);
}

#[test]
fn m9_paths_lockset_scope() {
    // Spec §6 L6752 (r45 M-4, r46 M-1) — RB confirm: the lock-set paths
    // serve the comparisons with slot 0, the cost and the prints that name a
    // path by its keys (the key-set tests take v(S), the counting rows). The
    // 2-of-3 heir template has one collapsed key-only path {0, 1, 2} and the
    // heir's.
    let e = ev(
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))",
        hx(52_560),
        &[],
    );
    let paths = e.member_paths(0, 0).unwrap();
    assert_eq!(paths.len(), 2);
    assert!(
        paths
            .iter()
            .any(|p| p.keys == set(&[0, 1, 2]) && p.is_lockless())
    );
    // The spending cost prices each choice of exactly k subs: the subset
    // paths of the same tree split the heir's alternative from the three
    // 2-of-3 choices only by leaves, never by v(S).
    let subs =
        mr_codec::paths::subset_paths(&e.walk().root, u32::MAX, &BTreeSet::new(), &|_, _| {
            1_260_000
        })
        .unwrap();
    assert_eq!(subs.len(), 2, "a multi is one leaf in the cost's paths");
    let _ = Network::Testnet;
}
