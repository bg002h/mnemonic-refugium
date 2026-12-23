//! Fable whole-diff review of fold J, fix r1, I-1 (plan-owned erratum):
//! AT47 prints no command when a predecessor of the live base card is not
//! given (spec §5f *AT47*, *When no command can be printed*; §5d step 4b).

use crate::fj1_common::*;
use crate::fj2_common::printed_value;
use crate::fj3_common::*;

#[test]
fn fjf_at47_retired_missing() {
    // TRACE: HN1 alone, `ms1@1 --held @0`: after "next:" exactly the
    // retired-missing line, no `mr create`; HN1 with `--card <HN>`: the
    // command, with `--card <HN>`, and it runs as printed (filled: exit 0);
    // S2 with `--card S`, N not given: the line names S and N.
    let hn = hn();
    let hn1 = hn1(&hn);
    let o = los_on(&[&hn1], "ms1@1 --held @0");
    exit(&o, 0);
    s_block_is(
        &o,
        &[format!(
            "card {} replaced card {}, which is not given: give card {}, each addendum of it and every other card of this set with `--card`, and run again for the successor's command",
            hn1.digest, hn.digest, hn.digest
        )],
    );
    lacks(&out(&o), "mr create");
    let o = los_on(&[&hn1, &hn], "ms1@1 --held @0");
    exit(&o, 0);
    holds(
        &s_command_line(&o),
        &format!("--card {} ", printed_value(&hn)),
    );
    let mut pre = s(&["--keys"]);
    pre.push(key('B', 0, 0));
    pre.push(format!("@2={}", record_at(&child(&seed('B', 0), 1), 2, 1)));
    pre.extend(s(&["--seeds", &words('B', 0)]));
    let made = s_run(
        &s_fill(
            &s_command(&o),
            &[(1, arec(1, 1))],
            &[(1, aword1(1))],
            "",
            &s_rest(&pre, &["alice=creator:B,A", "bob=heir:A"], &[]),
        ),
        DEVICE,
    );
    exit(&made, 0);
    has_line(
        &out(&made),
        "seat @1: letter A replaces D, round 1: a new seed (seed replacement)",
    );
    // The walk goes past the live base card's own predecessor: N → S →
    // S2 (as `fjf_create_every_predecessor_given`), S2 with `--card S`, N
    // not given: the line names S and N.
    let n = n();
    let s1 = s_(&n);
    let mut v = s(&[
        "--supersedes",
        &s1.value(),
        "--card",
        &n.value(),
        "--no-other-addenda",
        "--no-other-retired-cards",
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('J', 2)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('C', 1, 0), key('J', 2, 2)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:J",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let s2 = create(&v);
    let o = los_on(&[&s2, &s1], "ms1@2 --held @0");
    exit(&o, 0);
    s_block_is(
        &o,
        &[format!(
            "card {} replaced card {}, which is not given: give card {}, each addendum of it and every other card of this set with `--card`, and run again for the successor's command",
            s1.digest, n.digest, n.digest
        )],
    );
    lacks(&out(&o), "mr create");
}
