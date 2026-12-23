//! Fable whole-diff review of fold J, slice `create`, I-1 (plan-owned
//! erratum): a run on a chain whose live base card is a successor takes
//! every retired card (spec §5d *What `create` checks, in order*, step 4b;
//! AT90).

use crate::fj1_common::*;

/// The step 4b usage text for `flag` on live base card `d`.
fn needs_retired(flag: &str, d: &str) -> String {
    format!(
        "mr: `{flag}`: card {d} replaced an earlier card, so this run needs every retired card of its chain with `--card` (each card it replaced, directly or through other successors, and each addendum of those), then `--no-other-retired-cards`: fresh letters and the rounds of new seats are read from every card of the chain"
    )
}

/// AT90 for card `d`, whose predecessor `p` is not given.
fn at90(d: &str, p: &str) -> String {
    format!(
        "mr: card {d} replaced card {p}, which is not given: give card {p} with `--card`, and each addendum of it; `--no-other-retired-cards` says every retired card of this chain is given"
    )
}

/// AT15's first sentences for letter `l` at seat `@i`, named by card `d`.
fn at15_head(l: char, i: u8, d: &str) -> String {
    format!(
        "mr: seed letter {l} at seat @{i} is already used by card {d} given to this run: a letter is never reused within a chain while its plates are kept. Make a new seed at a free letter. "
    )
}

/// RD: a room successor of N keeping @0 and @1 (seat @2, seed F, dropped).
fn rd(n: &Made) -> Made {
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1))"]),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('C', 1, 1)]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    v.push("--hot-cold-seed".to_owned());
    let m = create(&v);
    holds(&m.stdout, "seat @2 (letter F): dropped by this card");
    m
}

/// RDA: an addendum of RD adding seat @2 with seed `l` (word 1 and its
/// round-0 key), `chain` after `--no-other-addenda`.
fn rda_args(rd: &Made, l: char, chain: &[&str]) -> Vec<String> {
    let mut v = s(&["--addendum-to", &rd.value(), "--no-other-addenda"]);
    v.extend(s(chain));
    v.extend(s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@2))"]),
        "--word1",
        &format!("@2={}", word1(l, 2)),
        "--keys",
    ]));
    v.extend([key('B', 0, 1), key(l, 2, 0)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        &format!("carol=cosigner:{l}"),
    ]));
    v
}

/// RD2: a room successor of RD adding seat @2 with seed F (word 1 and its
/// round-0 key), `chain` after `--no-other-addenda`.
fn rd2_args(rd: &Made, chain: &[&str]) -> Vec<String> {
    let mut v = s(&["--supersedes", &rd.value(), "--no-other-addenda"]);
    v.extend(s(chain));
    v.extend(s(&[
        "--room",
        "16",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1))", "wsh(multi(2,@0,@2))"]),
        "--word1",
        &format!("@2={}", word1('F', 2)),
        "--keys",
    ]));
    v.extend([key('B', 0, 2), key('C', 1, 2), key('F', 2, 0)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    v.push("--hot-cold-seed".to_owned());
    v
}

#[test]
fn fjf_create_dropped_seat_readded_refused() {
    let n = n();
    let rd = rd(&n);
    // The reviewer's probe: RDA re-adds @2 with F, N not given.
    let o = create_output(&rda_args(&rd, 'F', &[]));
    exit(&o, 2);
    stderr_is(&o, &[needs_retired("--addendum-to", &rd.digest)]);
    let o = create_output(&rda_args(&rd, 'F', &["--no-other-retired-cards"]));
    exit(&o, 2);
    stderr_is(&o, &[at90(&rd.digest, &n.digest)]);
    lacks(&out(&o), "card digest:");
    // Run as it says: `--card N` added. F is N's letter: AT15.
    let o = create_output(&rda_args(
        &rd,
        'F',
        &["--card", &n.value(), "--no-other-retired-cards"],
    ));
    exit(&o, 2);
    holds(&err(&o), &at15_head('F', 2, &n.digest));
    lacks(&out(&o), "card digest:");
    // A room successor of RD that adds @2 with F: the same two refusals.
    let o = create_output(&rd2_args(&rd, &[]));
    exit(&o, 2);
    stderr_is(&o, &[needs_retired("--supersedes", &rd.digest)]);
    let o = create_output(&rd2_args(&rd, &["--no-other-retired-cards"]));
    exit(&o, 2);
    stderr_is(&o, &[at90(&rd.digest, &n.digest)]);
    let o = create_output(&rd2_args(
        &rd,
        &["--card", &n.value(), "--no-other-retired-cards"],
    ));
    exit(&o, 2);
    holds(&err(&o), &at15_head('F', 2, &n.digest));
    lacks(&out(&o), "card digest:");
    // A fresh seed (G) at the re-added seat, N given: exit 0, and the
    // re-mint note names `--no-other-retired-cards`.
    let m = create(&rda_args(
        &rd,
        'G',
        &["--card", &n.value(), "--no-other-retired-cards"],
    ));
    assert!(
        m.notes("alice")
            .iter()
            .any(|x| x.contains("`--card` with card ") && x.contains("`--no-other-retired-cards`")),
        "Alice's notes:\n{}",
        m.notes("alice").join("\n")
    );
}

#[test]
fn fjf_create_every_predecessor_given() {
    // N → S (carry-over) → S2 (carry-over of S, N given).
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
    let add = |chain: &[&str]| swap(a_args(&s2, chain), "carol=cosigner:F", "carol=cosigner:J");
    // S given, N not: S2's predecessor is given, S's is not.
    let o = create_output(&add(&["--card", &s1.value(), "--no-other-retired-cards"]));
    exit(&o, 2);
    stderr_is(&o, &[at90(&s1.digest, &n.digest)]);
    // N given, S not: the chain is broken, so AT12 refuses first (step 3).
    let o = create_output(&add(&["--card", &n.value(), "--no-other-retired-cards"]));
    exit(&o, 2);
    stderr_is(
        &o,
        &[format!(
            "mr: card {} names card {}, which was not given: give every card of this set with `--card`; if you did, it is not a later card of this set: ask the sender",
            s2.digest, s1.digest
        )],
    );
    // Both given: exit 0.
    exit(
        &create_output(&add(&[
            "--card",
            &s1.value(),
            "--card",
            &n.value(),
            "--no-other-retired-cards",
        ])),
        0,
    );
}

#[test]
fn fjf_create_flag_no_other_retired_cards() {
    let n = n();
    // Named in `mr create --help`.
    holds(
        &out(&Cmd::new("create").with(&["--help"]).go()),
        "--no-other-retired-cards",
    );
    // Only with `--addendum-to` or `--supersedes`: clap's own text.
    let o = create_output(&n_args(&["--no-other-retired-cards"]));
    exit(&o, 64);
    holds(
        &err(&o),
        "the following required arguments were not provided",
    );
    // On a chain whose live base card is the first card it changes nothing:
    // A's command with it gives A's strings.
    let a = a(&n);
    let a2 = create(&a_args(&n, &["--no-other-retired-cards"]));
    assert_eq!(a2.strings, a.strings, "the same card as A");
}
