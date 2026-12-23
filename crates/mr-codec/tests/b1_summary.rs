//! Batch 1, item (1) (spec §7 `address`; plan
//! `design/PLAN_build_batch-1.md`): the words of the shape summary line,
//! `handout::shape_summary_paths`, on counting trees built by hand.
//! Letters `A`, `B`, … are seats 0, 1, … (`letters[j] = j`).

use mr_codec::handout::shape_summary_paths;
use mr_codec::paths::{Count, LockKind, LockOrigin, PathLock};

const LETTERS: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

fn key(i: u8) -> Count {
    Count::Key(i)
}

fn lock_of(kind: LockKind, value: i64, origin: LockOrigin) -> Count {
    Count::Lock {
        wait: 0,
        lock: PathLock {
            node: 0,
            kind,
            value,
            unclamped: value,
            clamped: false,
            origin,
        },
    }
}

fn lock(kind: LockKind, value: i64) -> Count {
    lock_of(kind, value, LockOrigin::Template)
}

fn and(v: Vec<Count>) -> Count {
    Count::And(v)
}

fn or(v: Vec<Count>) -> Count {
    Count::Or(v)
}

#[track_caller]
fn is(c: Count, want: &str) {
    assert_eq!(shape_summary_paths(c, &LETTERS), want);
}

#[test]
fn b1_summary_paths_forms() {
    use LockKind::{Blocks, Height, Seconds, Time};
    // owner-heir
    is(
        or(vec![key(0), and(vec![key(1), lock(Height, 1_260_000)])]),
        "A now; B after height 1,260,000",
    );
    // 2of3-heir: a thresh of keys alone reads as a multi
    is(
        or(vec![
            Count::Thresh {
                k: 2,
                subs: vec![key(0), key(1), key(2)],
            },
            and(vec![key(3), lock(Height, 1_260_000)]),
        ]),
        "2 of {A, B, C} now; D after height 1,260,000",
    );
    // a multi alone (a lockless shape)
    is(
        Count::Multi {
            k: 2,
            keys: vec![0, 1, 2],
        },
        "2 of {A, B, C} now",
    );
    // 3of5-2heirs-tr: the unspendable key left out, nested tap tree flattened
    is(
        or(vec![
            Count::Const(false),
            or(vec![
                Count::Thresh {
                    k: 3,
                    subs: vec![key(0), key(1), key(2), key(3), key(4)],
                },
                or(vec![
                    and(vec![key(5), lock(Blocks, 65_535)]),
                    and(vec![key(6), lock(Height, 1_260_000)]),
                ]),
            ]),
        ]),
        "3 of {A, B, C, D, E} now; F 65,535 blocks (409 to 501 days) after each deposit confirms; G after height 1,260,000",
    );
    // each lock kind
    is(
        and(vec![key(0), lock(Time, 1_700_000_000)]),
        "A after time 1,700,000,000 (2023-11-14)",
    );
    is(
        and(vec![key(0), lock(Blocks, 1)]),
        "A 1 block (9 to 11 minutes) after each deposit confirms",
    );
    is(
        and(vec![key(0), lock(Seconds, 1)]),
        "A 512 seconds after each deposit confirms",
    );
    // locks after the other parts, several joined by " and "
    is(
        and(vec![lock(Height, 1_260_000), key(0)]),
        "A after height 1,260,000",
    );
    is(
        and(vec![key(0), lock(Height, 1_260_000), lock(Blocks, 144)]),
        "A after height 1,260,000 and 144 blocks (21 to 27 hours) after each deposit confirms",
    );
    is(and(vec![key(0), key(1)]), "A and B now");
}

#[test]
fn b1_summary_paths_edges() {
    use LockKind::{Blocks, Height};
    // an `or` inside a path
    is(
        and(vec![
            key(0),
            or(vec![lock(Height, 1_260_000), lock(Blocks, 52_560)]),
        ]),
        "A and (after height 1,260,000 or 52,560 blocks (328 to 402 days) after each deposit confirms)",
    );
    // a thresh with a lock among its parts: no " now"
    is(
        Count::Thresh {
            k: 2,
            subs: vec![key(0), key(1), lock(Height, 1_260_000)],
        },
        "2 of {A, B, after height 1,260,000}",
    );
    // a hash
    is(and(vec![key(0), Count::Hash]), "A and a hash preimage now");
    // no key: "anyone"
    is(lock(Height, 1_260_000), "anyone after height 1,260,000");
    is(Count::Const(true), "anyone now");
    // a lock `open` set is left out
    is(
        and(vec![key(0), lock_of(Height, 1, LockOrigin::Open)]),
        "A now",
    );
    // a `0` inside a path; a card whose only path is an unspendable key
    is(and(vec![key(0), Count::Const(false)]), "A and nobody now");
    is(Count::Const(false), "nobody");
    // a seat past the letters given keeps its `@j`
    assert_eq!(shape_summary_paths(key(7), &[0, 1]), "@7 now");
}

/// Spec §7 `address` (batch 1 build review r1 I-1): each path is simplified
/// before it is put into words, so a part that needs nothing (a `1`, a lock
/// that `open` set) satisfies its `or`, counts toward its `thresh` and drops
/// out of its `and`. Every row is checked; the failure lists each row that
/// differs, by number.
#[test]
fn b1_summary_open_part_simplified() {
    use LockKind::{Blocks, Height};
    let open = || lock_of(Blocks, 1, LockOrigin::Open);
    let open_h = || lock_of(Height, 1, LockOrigin::Open);
    let rows: Vec<(Count, &str)> = vec![
        // 1: an `or` with an open part is met
        (and(vec![key(0), or(vec![key(1), open()])]), "A now"),
        // 2: the `sln:` idiom: the open part counts toward the thresh
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), key(1), or(vec![Count::Const(false), open()])],
            },
            "1 of {A, B} now",
        ),
        // 3: k − m over keys alone
        (
            Count::Thresh {
                k: 3,
                subs: vec![key(0), key(1), key(2), open()],
            },
            "2 of {A, B, C} now",
        ),
        // 4: m >= k: the thresh needs nothing
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), Count::Const(true), Count::Const(true)],
            },
            "anyone now",
        ),
        // 5: a thresh left with one part is that part
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), open()],
            },
            "A now",
        ),
        // 6: k − m over a key and a lock, in braces, no " now"
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), open(), lock(Height, 1_260_000)],
            },
            "1 of {A, after height 1,260,000}",
        ),
        // 7: an `or` whose other part is a real lock is met
        (
            and(vec![key(0), or(vec![lock(Height, 1_260_000), open_h()])]),
            "A now",
        ),
        // 8: nested: the inner thresh needs nothing, so the `or` does
        (
            and(vec![
                key(2),
                or(vec![
                    key(0),
                    Count::Thresh {
                        k: 2,
                        subs: vec![key(1), open(), Count::Const(true)],
                    },
                ]),
            ]),
            "C now",
        ),
        // 9: the paths are taken apart before simplifying
        (or(vec![key(0), open()]), "A now; anyone now"),
        // 10: a `0` is left as it is
        (
            and(vec![key(0), or(vec![key(1), Count::Const(false)])]),
            "A and (B or nobody) now",
        ),
        // 11: no re-flattening into paths
        (and(vec![or(vec![key(0), key(1)]), open()]), "A or B now"),
        // 12: a path that is a `0` once simplified gives no path
        (
            or(vec![key(0), and(vec![open(), Count::Const(false)])]),
            "A now",
        ),
        // 13: a thresh left with one lock is that lock: "anyone", no " now"
        (
            Count::Thresh {
                k: 2,
                subs: vec![open(), lock(Height, 1_260_000)],
            },
            "anyone after height 1,260,000",
        ),
        // 14: an `and` whose parts all need nothing needs nothing (spec PR 88
        // review r1 M-1)
        (
            and(vec![key(0), or(vec![key(1), and(vec![open(), open_h()])])]),
            "A now",
        ),
    ];
    let bad: Vec<String> = rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, (c, want))| {
            let got = shape_summary_paths(c, &LETTERS);
            (got != want).then(|| format!("row {}: got {got:?}, want {want:?}", i + 1))
        })
        .collect();
    assert!(bad.is_empty(), "rows that differ:\n{}", bad.join("\n"));
}

/// Spec §7 `address` (batch 1 build review r2 K-2; owner ruling 2026-10-12,
/// set braces): every "<k> of" list is written "<k> of {…}", its members
/// joined by ", " alone, a member that is an `and` or an `or` in
/// parentheses, and otherwise parentheses stand only where an `and` and an
/// `or` mix. Every row is checked; the failure lists each row that differs,
/// by number.
#[test]
fn b1_summary_lists_braced() {
    use LockKind::{Blocks, Height};
    let multi = |k: usize, keys: &[u8]| Count::Multi {
        k,
        keys: keys.to_vec(),
    };
    let rows: Vec<(Count, &str)> = vec![
        // 1: a multi within an `and` (r2 K-2, the first probe)
        (
            and(vec![multi(1, &[0, 1]), key(2)]),
            "1 of {A, B} and C now",
        ),
        // 2: a multi within an `or` (r2 K-2, the second probe)
        (
            and(vec![key(3), or(vec![multi(2, &[0, 1]), key(2)])]),
            "D and (2 of {A, B} or C) now",
        ),
        // 3: a multi within a `thresh`
        (
            Count::Thresh {
                k: 2,
                subs: vec![multi(1, &[0, 1]), key(2), key(3)],
            },
            "2 of {1 of {A, B}, C, D} now",
        ),
        // 4: a multi within an `and` with a lock: the lock follows the braces
        (
            and(vec![multi(1, &[0, 1]), lock(Height, 1_260_000)]),
            "1 of {A, B} after height 1,260,000",
        ),
        // 5: a thresh of keys alone within a `thresh`
        (
            Count::Thresh {
                k: 2,
                subs: vec![
                    Count::Thresh {
                        k: 1,
                        subs: vec![key(0), key(1)],
                    },
                    key(2),
                ],
            },
            "2 of {1 of {A, B}, C} now",
        ),
        // 6: a thresh with a lock among its members, within an `and`
        (
            and(vec![
                Count::Thresh {
                    k: 1,
                    subs: vec![key(0), lock(Height, 1_260_000)],
                },
                key(1),
            ]),
            "1 of {A, after height 1,260,000} and B",
        ),
        // 7: an `and` within an `or` (the andor form): they mix
        (
            and(vec![key(2), or(vec![and(vec![key(0), key(1)]), key(3)])]),
            "C and ((A and B) or D) now",
        ),
        // 8: an `and` with a lock within an `or`: the lock binds its part
        (
            and(vec![
                key(2),
                or(vec![and(vec![key(0), lock(Blocks, 4_320)]), key(1)]),
            ]),
            "C and ((A 4,320 blocks (27 to 33 days) after each deposit confirms) or B)",
        ),
        // 9: an `and` of locks alone within an `or`
        (
            and(vec![
                key(0),
                or(vec![
                    and(vec![lock(Height, 1_260_000), lock(Blocks, 144)]),
                    key(1),
                ]),
            ]),
            "A and ((after height 1,260,000 and 144 blocks (21 to 27 hours) after each deposit confirms) or B)",
        ),
        // 10: an `and` as a member is in parentheses
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), and(vec![key(1), key(2)]), key(3)],
            },
            "2 of {A, (B and C), D} now",
        ),
        // 11: an `and` within an `and` is not parenthesized
        (
            and(vec![key(0), and(vec![key(1), key(2)])]),
            "A and B and C now",
        ),
        // 12: a whole-path multi is in braces too
        (multi(2, &[0, 1, 2]), "2 of {A, B, C} now"),
        // 13: an `or` within an `or` is not parenthesized
        (
            and(vec![key(0), or(vec![key(1), or(vec![key(2), key(3)])])]),
            "A and (B or C or D) now",
        ),
        // 14: an `or` as a member is in parentheses
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), key(1), or(vec![key(2), key(3)])],
            },
            "2 of {A, B, (C or D)} now",
        ),
        // 15: an `and` within an `or` as a member
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), or(vec![and(vec![key(1), key(2)]), key(3)])],
            },
            "2 of {A, ((B and C) or D)} now",
        ),
        // 16: a list as a member is braced already: no parentheses
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), multi(1, &[1, 2])],
            },
            "2 of {A, 1 of {B, C}} now",
        ),
        // 17: an `and` with a lock as a member is an `and`: in parentheses
        (
            Count::Thresh {
                k: 2,
                subs: vec![key(0), key(1), and(vec![key(2), lock(Blocks, 144)])],
            },
            "2 of {A, B, (C 144 blocks (21 to 27 hours) after each deposit confirms)}",
        ),
    ];
    let bad: Vec<String> = rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, (c, want))| {
            let got = shape_summary_paths(c, &LETTERS);
            (got != want).then(|| format!("row {}: got {got:?}, want {want:?}", i + 1))
        })
        .collect();
    assert!(bad.is_empty(), "rows that differ:\n{}", bad.join("\n"));
}
