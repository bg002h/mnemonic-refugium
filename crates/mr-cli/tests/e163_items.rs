//! Rows of the errata E163 to E167 (TRACE section "Errata E163 to E167"): a
//! replaced seed that stays at another seat, an addendum's (0, 0) md1 card,
//! `export` without a replaced card, new draws for `mr root`, and the sweep
//! command of a taproot script path.

use std::process::Output;

#[allow(unused_imports)]
use crate::fj1_common::*;
use crate::fj2_common::zero_fp;
use crate::fj3_common::{err_lines, out_lines};
use crate::printed_roads::follow_recovery;
use mr_codec::card::md1_card;
use mr_codec::header::CardLink;

// ---- errata E163: a replaced seed that still fills another seat ------------

/// Seed B's record at seat `seat`, round `round`, as a `--keys` value.
fn b_at(seat: u8, round: u32) -> String {
    format!("@{seat}={}", record_at(&seed('B', 0), seat, round))
}

/// Seed B alone at @0 and alone at @2, each shape with heir C's lock.
const SAME: [&str; 2] = [
    "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
    "wsh(or_d(pk(@2),and_v(v:pk(@1),older(50000))))",
];

/// A first card with seed B at @0 and @2 and seed C at @1.
fn same() -> Made {
    let mut a = s(&["--shapes", &shapes(&SAME), "--seat-map", "B,C,B", "--keys"]);
    a.extend([b_at(0, 0), key('C', 1, 0), b_at(2, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    a.extend(s(&["--hot-cold-seed", "--same-seed"]));
    create(&a)
}

/// The carry-over successor of `n` whose seat @0 takes seed K, `extra`
/// appended; `@2` keeps seed B.
fn same_successor(n: &Made, extra: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", word1('K', 0)),
        "--keys",
    ]);
    a.extend([key('K', 0, 1), key('C', 1, 0), b_at(2, 0)]);
    a.extend(roles(&["alice=creator:K,B", "bob=heir:C"]));
    a.extend(s(&["--hot-cold-seed", "--same-seed"]));
    a.extend(s(extra));
    a
}

/// The refusal's text for seed B, replaced at @0 and kept at @2.
const KEPT: &str = "mr: `--replace @0` takes seed B off seat @0, but seed B still fills seat @2 on the new card: whoever has seed B can still sign there. If seed B was lost, stolen or seen by someone else, or its holder leaves this set, add `--replace @2` and name a new seed for seat @2 (`--word1 @2=WORD1` with the new seed's first word, or the new seed in `--seeds`; if you give `--seat-map`, put the new seed's letter at seat @2 there). Only if seed B is safe and is meant to stay there, add `--accept-kept-seed @2`";

#[test]
fn e163_replaced_seed_kept_at_another_seat_refused() {
    let n = same();
    let o = create_output(&same_successor(&n, &[]));
    exit(&o, 2);
    has_line(&err(&o), KEPT);
    lacks(&out(&o), "mr1");
    lacks(&out(&o), "kit alice");
}

#[test]
fn e163_the_seats_named_are_replaced_too() {
    // What the refusal says to do for a stolen seed: both seats, a new seed.
    let n = same();
    let mut a = swap(same_successor(&n, &[]), &b_at(2, 0), &key('L', 2, 1));
    a = swap(a, "alice=creator:K,B", "alice=creator:K,L");
    a.extend(s(&[
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('L', 2)),
    ]));
    let o = create_output(&a);
    exit(&o, 0);
    lacks(&all(&o), "still fills");
    assert_eq!(letters_of(&made_from(&a, &o)), ['K', 'C', 'L']);
}

#[test]
fn e163_the_seats_named_in_a_seat_map_too() {
    // The run names its letters in `--seat-map`: the refusal says to put the
    // new seed's letter there, and that is what makes the card.
    let n = same();
    let with_map = |map: &str| {
        let a = swap(same_successor(&n, &[]), "--word1", "--seat-map");
        swap(a, &format!("@0={}", word1('K', 0)), map)
    };
    let o = create_output(&with_map("K,C,B"));
    exit(&o, 2);
    has_line(&err(&o), KEPT);
    let new_seed = |map: &str| {
        let mut a = swap(with_map(map), &b_at(2, 0), &key('L', 2, 1));
        a = swap(a, "alice=creator:K,B", "alice=creator:K,L");
        a.extend(s(&["--replace", "@2"]));
        a
    };
    let a = new_seed("K,C,L");
    let o = create_output(&a);
    exit(&o, 0);
    assert_eq!(letters_of(&made_from(&a, &o)), ['K', 'C', 'L']);
    // The old letter left in the map: refused again, and told so again.
    let o = create_output(&new_seed("K,C,B"));
    exit(&o, 2);
    holds(
        &err(&o),
        "if you give `--seat-map`, put the new seed's letter at seat @2 there",
    );
}

#[test]
fn e163_a_new_root_that_keeps_a_seat_hears_at22_first() {
    // Seed B, root-made, at @0 and @2; a new root and `--replace @0` alone.
    // AT22 stands before this refusal, so its advice comes first.
    let n = same();
    let mut a = swap(same_successor(&n, &[]), "--word1", "--seat-map");
    a = swap(a, &format!("@0={}", word1('K', 0)), "K,C,B");
    a.extend(s(&[
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B",
    ]));
    let o = create_output(&a);
    exit(&o, 2);
    let e = err(&o);
    holds(&e, "mr: A new root cannot back seats @2");
    lacks(&e, "still fills");
}

#[test]
fn e163_several_seats_named_in_one_text() {
    // Seed B at @0, @2 and @3; @0 replaced.
    let shapes3 = [
        SAME[0],
        SAME[1],
        "wsh(or_d(pk(@3),and_v(v:pk(@1),older(40000))))",
    ];
    let mut a = s(&["--shapes", &shapes(&shapes3), "--seat-map", "B,C,B,B"]);
    a.extend([
        "--keys".to_owned(),
        b_at(0, 0),
        key('C', 1, 0),
        b_at(2, 0),
        b_at(3, 0),
    ]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    a.extend(s(&["--hot-cold-seed", "--same-seed"]));
    let n = create(&a);
    let run = |extra: &[&str]| {
        let mut a = same_successor(&n, extra);
        let i = a.iter().position(|x| *x == b_at(2, 0)).expect("@2's key");
        a.insert(i + 1, b_at(3, 0));
        create_output(&a)
    };
    let o = run(&[]);
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: `--replace @0` takes seed B off seat @0, but seed B still fills seats @2 and @3 on the new card: whoever has seed B can still sign there. If seed B was lost, stolen or seen by someone else, or its holder leaves this set, add `--replace @2 --replace @3` and name a new seed for seats @2 and @3 (`--word1 @2=WORD1` with the new seed's first word, or the new seed in `--seeds`; if you give `--seat-map`, put the new seeds' letters at seats @2 and @3 there). Only if seed B is safe and is meant to stay there, add `--accept-kept-seed @2 --accept-kept-seed @3`",
    );
    // One of the two accepted: the text names the other alone.
    let o = run(&["--accept-kept-seed", "@2"]);
    exit(&o, 2);
    holds(&err(&o), "seed B still fills seat @3 on the new card");
    let o = run(&["--accept-kept-seed", "@2", "--accept-kept-seed", "@3"]);
    exit(&o, 0);
    holds(&err(&o), "seed B still fills seat");
}

/// An `upgrade` of a funded wallet whose seeds share a letter: seed A at @0,
/// seed C1 at @1, another seed C2 of letter C at @2 and, with `again`, C1 at
/// @3 too, whose fingerprint the card gives as `00000000` with `zero`; its
/// records at the convention path, round 0.
fn two_seeds_of_one_letter(again: bool, zero: bool) -> (Made, Vec<String>) {
    use crate::m13b_common::{Paths, TAG, Up};
    use mr_codec::corpus_m10a::SeedSpec;
    let (c1, c2) = (SeedSpec::tag(2, "m13b-c1"), SeedSpec::tag(2, "m13b-c2"));
    let mut u = Up::new(if again {
        "wsh(multi(2,@0,@1,@2,@3))"
    } else {
        "wsh(multi(2,@0,@1,@2))"
    });
    u.owners = vec![SeedSpec::tag(0, TAG), c1.clone(), c2];
    if again {
        u.owners.push(c1);
        u = u.with(&["--same-seed"]);
    }
    u.paths = Paths::PerSeat;
    let fp = |i: u8| u.seed(i).master_fingerprint();
    let (one, other) = (fp(1), fp(2));
    let again_as = if zero { ",C#00000000" } else { "" };
    u.roles = Some(vec![
        format!("alice=creator:A,C#{one}{again_as}"),
        format!("bob=cosigner:C#{other}"),
    ]);
    if zero {
        u.fp_over.insert(3, Some([0; 4]));
        u.record_over.insert(3, zero_fp(&u.record(3)));
    }
    let u = u.accept_letters();
    let o = u.run();
    let keys = (0..u.n())
        .map(|i| format!("@{i}={}", record_at(&u.seed(i), i, 0)))
        .collect();
    (made_from(&u.args(), &o), keys)
}

#[test]
fn e163_two_seeds_of_one_letter() {
    // Seed C1 stolen: `--replace @1`. Seat @2's seed has the same letter and
    // another fingerprint: it is not the thief's.
    let successor = |again: bool, zero: bool, extra: &[&str]| {
        let (m, mut keys) = two_seeds_of_one_letter(again, zero);
        keys[1] = key('K', 1, 0);
        let block = if again {
            "wsh(multi(2,@0,@1,@2,@3))"
        } else {
            "wsh(multi(2,@0,@1,@2))"
        };
        let mut a = s(&[
            "--supersedes",
            &m.value(),
            "--no-other-addenda",
            "--room",
            "16",
            "--shapes",
            &shapes(&[block]),
            "--replace",
            "@1",
            "--word1",
            &format!("@1={}", word1('K', 1)),
            "--keys",
        ]);
        a.extend(keys);
        a.extend(roles(&["alice=creator:A,K", "bob=cosigner:C"]));
        a.extend(s(extra));
        a
    };
    let a = successor(false, false, &[]);
    let o = create_output(&a);
    exit(&o, 0);
    lacks(&all(&o), "still fills");
    has_line(
        &err(&o),
        "warning: seat @2 holds a seed of letter C too, another one by its fingerprint. If it is the same words with another passphrase, whoever has the words of the seed you replace needs at most that passphrase to sign there: then replace seat @2 with a new seed too (`--replace @2`)",
    );
    assert_eq!(letters_of(&made_from(&a, &o)), ['A', 'K', 'C']);
    // C1 at @3 too: that seat is named, and @2 is not. The same where the card
    // gives no known fingerprint for @3.
    for zero in [false, true] {
        let o = create_output(&successor(true, zero, &["--same-seed"]));
        exit(&o, 2);
        holds(
            &err(&o),
            "mr: `--replace @1` takes seed C off seat @1, but seed C still fills seat @3 on the new card: ",
        );
    }
}

/// Shape 0 for the hot seat @0, shape 1 for its parent's seat @2, each with
/// heir C's lock.
const HOT: [&str; 2] = [
    "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))",
    "wsh(or_d(pk(@2),and_v(v:pkh(@1),older(52560))))",
];

/// A first card of [`HOT`]: seed B at @2 is the parent of the hot seat's child
/// at @0.
fn hot_set() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&HOT),
        "--seat-map",
        "hot,C,B",
        "--hot-child",
        "B:24",
        "--hot",
        "@0",
        "--first-hot-child",
        "B",
        "--seeds",
        &words('B', 0),
        "--keys",
    ]);
    a.extend([key('C', 1, 0), b_at(2, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    a.push("--hot-cold-seed".to_owned());
    create(&a)
}

#[test]
fn e163_another_hot_child_and_what_a_stolen_parent_needs() {
    // AT82 on a room successor that keeps both shapes. Each text names what
    // a stolen parent seed B needs; done as told, B is off the card.
    let n = hot_set();
    let room = |keep: &[&str], keys: &[String], parent: char, extra: &[&str]| {
        let mut a = s(&[
            "--supersedes",
            &n.value(),
            "--no-other-addenda",
            "--room",
            "16",
            "--shapes",
            &shapes(keep),
            "--keys",
        ]);
        a.push(key('C', 1, 1));
        a.extend_from_slice(keys);
        a.extend(roles(&[&format!("alice=creator:{parent}"), "bob=heir:C"]));
        a.push("--hot-cold-seed".to_owned());
        a.extend(s(extra));
        a
    };
    let (b, k) = (words('B', 0), words('K', 2));
    let of_k = [
        "--hot-child",
        "K:24",
        "--first-hot-child",
        "K",
        "--seeds",
        &k,
    ];
    // Neither flag.
    let o = create_output(&room(&HOT, &[b_at(2, 1)], 'B', &of_k));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: `--hot-child K:24`: seat @0's hot child on this card is the same child B/24/0, as the card it supersedes names it: give `--hot-child B:24`; to give the hot seat a new child instead (always, when the hot device was lost or stolen), add `--replace @0`. If seed B was lost, stolen or seen by someone else, `--hot-child` must also name another seed than B, and every other seat that seed B fills needs `--replace` and a new seed too",
    );
    // `--replace @0` alone.
    let o = create_output(&room(
        &HOT,
        &[b_at(2, 1)],
        'B',
        &[&["--replace", "@0"], &of_k[..]].concat(),
    ));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: `--hot-child K:24`: seat @0's hot child on this card is a child of B, its parent, which seat @2 keeps: give `--hot-child B:24`; if seed B was lost, stolen or seen by someone else, add `--replace @2` with a new seed for it instead (if you give `--seat-map`, put the new seed's letter at seat @2 there), and name that seed in `--hot-child`",
    );
    // `--replace @2` too, seed B's letter left in `--seat-map`: told so.
    let with_map = |map: &str| {
        room(
            &HOT,
            &[key('K', 2, 1)],
            'K',
            &[
                &["--replace", "@0", "--replace", "@2", "--seat-map", map],
                &of_k[..],
            ]
            .concat(),
        )
    };
    let o = create_output(&with_map("hot,C,B"));
    exit(&o, 2);
    holds(&err(&o), "put the new seed's letter at seat @2 there");
    exit(&create_output(&with_map("hot,C,K")), 0);
    // Both seats, one new seed.
    let w = format!("@2={}", word1('K', 2));
    let a = room(
        &HOT,
        &[key('K', 2, 1)],
        'K',
        &[
            &["--replace", "@0", "--replace", "@2", "--word1", &w],
            &of_k[..],
        ]
        .concat(),
    );
    let o = create_output(&a);
    exit(&o, 0);
    let m = made_from(&a, &o);
    assert_eq!(hot_entry(&m).expect("a hot entry").0, 'K');
    assert!(!letters_of(&m).contains(&'B'), "{:?}", letters_of(&m));
    // Seed B named again, at another length, its own seat dropped.
    let o = create_output(&room(
        &HOT[..1],
        &[],
        'B',
        &["--hot-child", "B:12", "--seeds", &b],
    ));
    exit(&o, 2);
    holds(
        &err(&o),
        "`--hot-child` must also name another seed than B, and every other seat",
    );
}

#[test]
fn e163_the_hot_parents_seat_dropped() {
    // A room successor drops @2.
    let n = hot_set();
    let room = |parent: char, extra: &[&str]| {
        let mut a = s(&[
            "--supersedes",
            &n.value(),
            "--no-other-addenda",
            "--room",
            "16",
            "--shapes",
            &shapes(&HOT[..1]),
            "--keys",
        ]);
        a.push(key('C', 1, 1));
        a.extend(roles(&[&format!("alice=creator:{parent}"), "bob=heir:C"]));
        a.push("--hot-cold-seed".to_owned());
        a.extend(s(extra));
        a
    };
    let (b, k) = (words('B', 0), words('K', 2));
    let of_b = ["--hot-child", "B:24", "--seeds", &b];
    let of_k = [
        "--hot-child",
        "K:24",
        "--first-hot-child",
        "K",
        "--seeds",
        &k,
    ];
    // `--replace @2` names seed B as replaced: no child of it stays.
    let r = |x: &[&str]| create_output(&room('B', &[&["--replace", "@2"], x].concat()));
    for o in [
        r(&[]),
        r(&of_b),
        r(&["--replace", "@0"]),
        r(&[&["--replace", "@0"], &of_b[..]].concat()),
    ] {
        exit(&o, 2);
        holds(
            &err(&o),
            "mr: `--replace @2` takes seed B off seat @2, but seed B is the parent of the hot seat's child at seat @0: whoever has seed B can still sign there. If seed B was lost, stolen or seen by someone else, or its holder leaves this set, make a new parent seed at a free letter (below), list it in your creator role, and give `--replace @0` and `--hot-child LETTER:24 --first-hot-child LETTER`, LETTER its letter, with seed LETTER in `--seeds`, ",
        );
        holds(
            &err(&o),
            ". Only if seed B is safe, leave `--replace @2` out: this successor drops seat @2, so there is nothing to replace there\nfree letters: ",
        );
    }
    // The first way, with and without `--replace @2`: a child of the new
    // parent.
    for x in [
        &["--replace", "@2", "--replace", "@0"][..],
        &["--replace", "@0"],
    ] {
        let a = room('K', &[x, &of_k[..]].concat());
        let o = create_output(&a);
        exit(&o, 0);
        assert_eq!(hot_entry(&made_from(&a, &o)).expect("a hot entry").0, 'K');
    }
    // The second: the same child of B at a new round.
    let a = room('B', &of_b);
    let o = create_output(&a);
    exit(&o, 0);
    assert_eq!(hot_entry(&made_from(&a, &o)).expect("a hot entry").0, 'B');
}

#[test]
fn e163_accept_kept_seed_bad_value() {
    let n = same();
    let o = create_output(&same_successor(&n, &["--accept-kept-seed", "@2,@1"]));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: `--accept-kept-seed` value 1: expected @j, a placeholder",
    );
}

#[test]
fn e163_accept_kept_seed_taken_and_said_again() {
    let n = same();
    let a = same_successor(&n, &["--accept-kept-seed", "@2"]);
    let o = create_output(&a);
    exit(&o, 0);
    has_line(
        &err(&o),
        "warning: seed B still fills seat @2 on the new card (`--accept-kept-seed`): whoever has seed B can still sign there",
    );
    let m = made_from(&a, &o);
    assert_eq!(letters_of(&m), ['K', 'C', 'B']);
    // The kit note that says how to make the card again names the flag.
    assert!(
        m.stdout.contains("`--accept-kept-seed @2`"),
        "no flag in the notes:\n{}",
        m.stdout
    );
}

#[test]
fn e163_accept_kept_seed_not_needed() {
    let n = n();
    let o = create_output(&s_args(
        &n,
        &s(&["--no-other-addenda"]),
        "bob=heir:C",
        &["--accept-kept-seed", "@1", "--accept-kept-seed", "@7"],
    ));
    exit(&o, 0);
    for i in [1, 7] {
        has_line(
            &err(&o),
            &format!(
                "warning: `--accept-kept-seed @{i}`: seat @{i} keeps no seed that `--replace` takes off another seat; the flag changes nothing"
            ),
        );
    }
}

#[test]
fn e163_a_replaced_seat_that_takes_the_same_seed_again() {
    // @2 is replaced by another key of the same seed B: it still signs.
    let n = same();
    let mut a = swap(same_successor(&n, &[]), &b_at(2, 0), &b_at(2, 1));
    a.extend(s(&[
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('B', 0)),
    ]));
    let o = create_output(&a);
    exit(&o, 2);
    holds(
        &err(&o),
        "but seed B still fills seat @2 on the new card: whoever has seed B can still sign there. If seed B was lost, stolen or seen by someone else, or its holder leaves this set, name a new seed for seat @2",
    );
}

#[test]
fn e163_a_dropped_seat_of_a_room_successor() {
    // @2 is replaced and dropped by a room successor; seed B stays at @0.
    let n = same();
    let args = |extra: &[&str]| {
        let mut a = s(&[
            "--supersedes",
            &n.value(),
            "--no-other-addenda",
            "--replace",
            "@2",
            "--room",
            "16",
            "--shapes",
            &shapes(&SAME[..1]),
            "--keys",
        ]);
        a.extend([b_at(0, 1), key('C', 1, 1)]);
        a.extend(roles(&["alice=creator:B", "bob=heir:C"]));
        a.extend(s(extra));
        a
    };
    let o = create_output(&args(&[]));
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: `--replace @2` takes seed B off seat @2, but seed B still fills seat @0 on the new card",
    );
    exit(&create_output(&args(&["--accept-kept-seed", "@0"])), 0);
}

#[test]
fn e163_flag_needs_a_successor() {
    let n = n();
    clap_conflict(&create_output(&a_args(&n, &["--accept-kept-seed", "@0"])));
}

// ---- errata E164: an addendum's (0, 0) md1 card ----------------------------

/// `mr decode <m>`.
fn decode(m: &Made) -> Output {
    Cmd::new("decode").card(m).net().go()
}

/// The md1 strings under "(0, 0) md1 card:" in `ls`, joined by a space.
fn md1_of(ls: &[String]) -> String {
    let at = ls
        .iter()
        .position(|l| l == "(0, 0) md1 card:")
        .unwrap_or_else(|| panic!("no md1 card in {ls:#?}"));
    ls[at + 1..]
        .iter()
        .map_while(|l| l.strip_prefix("  ").filter(|l| l.starts_with("md1")))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The md1 card of `m`'s own template on chains 0 and 1, as `mr` printed it
/// for an addendum before E164.
fn old_md1(m: &Made) -> String {
    md1_card(m.card().descriptor())
        .expect("an md1 card")
        .strings
        .join(" ")
}

/// `mr verify <m> --against <md1>`.
fn against(m: &Made, md1: &str) -> Output {
    Cmd::new("verify")
        .card(m)
        .net()
        .with(&["--against", md1])
        .go()
}

/// The line after an addendum's md1 strings.
const ADDENDUM_MD1: &str = "this md1 card is this addendum's wallet (0, 0) alone, on address chains 4 and 5. The --tie of this addendum's key plates is not this md1 card's, so `md` refuses those plates beside it unless given `--accept-tie-mismatch`: check the plates first with `mr verify` and the mr1 card";

#[test]
fn e164_addendum_md1_is_its_first_wallet() {
    let n = n();
    let a = a(&n);
    let o = decode(&a);
    exit(&o, 0);
    let ls = out_lines(&o);
    let md1 = md1_of(&ls);
    has_line(&out(&o), ADDENDUM_MD1);
    assert_ne!(md1, old_md1(&a), "still the template's chains 0 and 1");
    // `create` printed the same card, and `member --as md1` prints it too.
    assert_eq!(md1_of(&a.lines()), md1);
    has_line(&a.stdout, ADDENDUM_MD1);
    // `member --as md1` of (0, 0), whose chains `fj1_add_member_chain_formula`
    // checks against miniscript.
    let m = Cmd::new("member")
        .card(&a)
        .flag_card(&n)
        .net()
        .with(&["--epoch", "0", "--slot", "0", "--as", "descriptor"])
        .with(&["--kits-updated", &a.digest])
        .keys(&[n.plate(0), a.plate(3)])
        .checks(&[sheet_value(&n, 0), sheet_value(&a, 0), sheet_value(&a, 3)])
        .tip()
        .go();
    exit(&m, 0);
    holds(&out(&m), "/4/*");
    // The policy id is that wallet's.
    let id = ls
        .iter()
        .find_map(|l| l.strip_prefix("(0, 0) policy id: "))
        .expect("the policy id line");
    let strings: Vec<&str> = md1.split(' ').collect();
    let d = match strings[..] {
        [one] => md_codec::decode_md1_string(one),
        _ => md_codec::chunk::reassemble(&strings),
    }
    .expect("the md1 card reads");
    let want = md_codec::compute_wallet_policy_id(&d).expect("an id");
    assert_eq!(
        id,
        bitcoin::hex::DisplayHex::to_lower_hex_string(want.as_bytes())
    );
    let v = Cmd::new("verify").card(&a).net().go();
    has_line(&out(&v), &format!("(0, 0) policy id: {id}"));
}

#[test]
fn e164_first_cards_and_successors_print_the_payload() {
    let n = n();
    let s_ = s_(&n);
    for m in [&n, &s_] {
        let o = decode(m);
        exit(&o, 0);
        assert_eq!(md1_of(&out_lines(&o)), old_md1(m));
        lacks(&out(&o), "address chains");
        let v = against(m, &old_md1(m));
        exit(&v, 0);
    }
}

#[test]
fn e164_verify_against_an_addendum() {
    let n = n();
    let a = a(&n);
    let right = md1_of(&a.lines());
    let o = against(&a, &right);
    exit(&o, 0);
    holds(&out(&o), "(0, 0) matches the md1 card");
    // The md1 card an earlier `mr` printed: named, and refused.
    let o = against(&a, &old_md1(&a));
    exit(&o, 1);
    has_line(
        &err(&o),
        "mr: member (0, 0) does not match the md1 card: this addendum's wallet (0, 0) is on address chains 4 and 5, and the md1 card's is on chains 0 and 1. Either it is the (0, 0) md1 card of the card this addendum was added to (`mr decode` of that card then prints it, and it is good), or an earlier `mr` printed it for this addendum. In the second case take no address from that md1 card: `mr export` does not find coins sent there. If any were sent, keep that md1 card: `md descriptor` with its strings and the key plates of its seats in `--from-mk1` (and `--accept-tie-mismatch` if it says they name another wallet) prints the descriptor that finds them, and this set's seeds spend them. `mr decode` of this addendum prints its right md1 card",
    );
    // Another card's md1 card keeps the plain refusal.
    let o = against(&a, &md1_of(&n.lines()));
    exit(&o, 1);
    lacks(&err(&o), "address chains");
}

#[test]
fn e164_against_names_the_cards_seat() {
    // The md1 card of `wsh(multi(2,@3,@1))` counts its keys otherwise than
    // the card its seats: the refusal names the card's seat.
    let n = n();
    let of = |l: char| {
        let mut a = s(&[
            "--addendum-to",
            &n.value(),
            "--no-other-addenda",
            "--shapes",
            &shapes(&["wsh(multi(2,@3,@1))"]),
            "--word1",
            &format!("@3={}", word1(l, 3)),
            "--keys",
        ]);
        a.extend([key('C', 1, 0), key(l, 3, 0)]);
        a.extend(roles(&[
            "alice=creator:B",
            "bob=heir:C",
            "carol=cosigner:F",
            &format!("dan=cosigner:{l}"),
        ]));
        a.push("--hot-cold-seed".to_owned());
        create(&a)
    };
    let (g, j) = (of('G'), of('J'));
    exit(&against(&g, &md1_of(&g.lines())), 0);
    let o = against(&g, &md1_of(&j.lines()));
    exit(&o, 1);
    holds(&err(&o), "does not match the md1 card at seat @3");
}

/// A first card and an addendum with an UNSPENDABLE(liana) internal key.
const LIANA_N: &str =
    "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1200000))})\nepochs\ndelta-blocks 52560";
const LIANA_A: &str =
    "tr(UNSPENDABLE(liana),{pk(@2),and_v(v:pk(@1),after(1250000))})\nepochs\ndelta-blocks 52560";

/// The first card [`LIANA_N`] and an addendum of the block `t` over @1, @2.
fn liana(t: &str) -> (Made, Made) {
    let mut v = s(&[
        "--shapes",
        &shapes(&[LIANA_N]),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('C', 1, 0)]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    let n = create(&v);
    let mut v = s(&[
        "--addendum-to",
        &n.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&[t]),
        "--word1",
        &format!("@2={}", word1('F', 2)),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('F', 2, 0)]);
    v.extend(roles(&["alice=creator:B,F", "bob=heir:C"]));
    let a = create(&v);
    (n, a)
}

#[test]
fn e164_liana_addendum_has_no_md1() {
    let (n, a) = liana(LIANA_A);
    let Some(CardLink::Addendum { sigma_base, .. }) = a.card().header.link else {
        panic!("not an addendum");
    };
    let c = 2 * u32::from(sigma_base);
    let d = c + 1;
    let none = format!(
        "(0, 0) md1 card: none. This addendum's wallet (0, 0) is on address chains {c} and {d}, and an md1 card holds an UNSPENDABLE(liana) key only on chains 0 and 1: keep the mr1 card, which no md1 card can stand in for"
    );
    has_line(&a.stdout, &none);
    let o = decode(&a);
    exit(&o, 0);
    has_line(&out(&o), &none);
    has_line(
        &out(&o),
        "(0, 0) policy id: none (no md1 card holds this wallet)",
    );
    let o = against(&a, &old_md1(&a));
    exit(&o, 1);
    holds(
        &err(&o),
        "and this set's seeds spend them. No md1 card holds this addendum's wallet (0, 0): use the mr1 card",
    );
    let o = against(&a, &old_md1(&n));
    exit(&o, 1);
    has_line(
        &err(&o),
        &format!(
            "mr: `--against`: this addendum's wallet (0, 0) is on address chains {c} and {d}, and no md1 card holds an UNSPENDABLE(liana) key there, so no md1 card can match it"
        ),
    );
    // One wallet: the sentence on it names no md1 card.
    let (_, a) = liana("tr(UNSPENDABLE(liana),{pk(@2),and_v(v:pk(@1),older(5000))})");
    has_line(
        &a.stdout,
        "with one slot and no delta this card describes one wallet, member (0, 0): the mr1 card is that wallet, plus a header",
    );
}

// ---- errata E165: `export` without the card a card replaced ----------------

/// The digest of `m`, as `mr` prints it.
fn digest(m: &Made) -> String {
    m.card().digest().to_hex()
}

/// E165's line for a card `d` whose replaced card `p` is not given.
fn replaced_line(d: &Made, p: &Made) -> String {
    let (d, p) = (digest(d), digest(p));
    format!(
        "card {d} replaced card {p}, which was not given: this run does not look for coins still on card {p} or on an addendum of it. If you have card {p}, run this again with it, each addendum of it and each card it replaced, each with `--card`, and their mk1 plates in `--keys`"
    )
}

/// `mr export` over `cards` (the first positional) with every seed's words.
fn export(cards: &[&Made], seeds: &[String]) -> Output {
    let mut c = Cmd::new("export").card(cards[0]);
    for x in &cards[1..] {
        c = c.flag_card(x);
    }
    c.net()
        .seeds(seeds)
        .with(&["--no-child-discovery"])
        .tip()
        .go()
}

#[test]
fn e165_export_names_a_replaced_card_not_given() {
    let n = n();
    let s_ = s_(&n);
    let w = [words('B', 0), words('C', 1), words('H', 2), words('F', 2)];
    let o = export(&[&s_], &w[..3]);
    exit(&o, 0);
    let l = replaced_line(&s_, &n);
    has_line(&err(&o), &format!("warning: {l}"));
    assert_eq!(out_lines(&o).last(), Some(&l), "the last stdout line");
    // And so does the heir file.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("e165-heir");
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join("heir.txt");
    let _ = std::fs::remove_file(&path);
    let o = Cmd::new("export")
        .card(&s_)
        .net()
        .seeds(&w[..3])
        .with(&[
            "--no-child-discovery",
            "--heir-file",
            &path.to_string_lossy(),
        ])
        .tip()
        .go();
    exit(&o, 0);
    let file = std::fs::read_to_string(&path).expect("the heir file");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        file.lines().last(),
        Some(l.as_str()),
        "the file's last line"
    );
    // With the card it says nothing.
    let o = export(&[&s_, &n], &w);
    exit(&o, 0);
    lacks(&all(&o), "which was not given: this run does not look");
}

#[test]
fn e165_every_replaced_card_not_given() {
    // N1P's successor alone, and given twice: one warning each time.
    let n1 = n1p();
    let s1 = s1p(&n1);
    let l = replaced_line(&s1, &n1);
    for cards in [&[&s1][..], &[&s1, &s1]] {
        let o = export(cards, &[words('B', 0), words('C', 1)]);
        assert_eq!(
            err_lines(&o)
                .iter()
                .filter(|x| **x == format!("warning: {l}"))
                .count(),
            1,
            "{}",
            all(&o)
        );
    }
}

/// E165's words where a card named was replaced.
const EMPTIED: &str = "(leave out the `--card` of any replaced card no longer kept because it was emptied, and of any for which the run, given every plate kept, stops with \"nothing to export for card\": the run without it finds the rest)";

#[test]
fn e165_open_heirs_and_executors_lines_too() {
    let n = n();
    let mode = |mode: &[&str]| create(&s_args(&n, &s(&["--no-other-addenda"]), "bob=heir:C", mode));
    // The open heir's line, then the executor's, each run with the plates and
    // seat checks bob's kits of both cards hold.
    for (m, kit, head) in [
        (
            mode(&["--heir-card", "bob=open"]),
            "bob",
            "to find this set's funds, run ",
        ),
        (
            mode(&[
                "--role",
                "helen=helper",
                "--heir-card",
                "bob=executor:helen",
            ]),
            "helen",
            "executor for heir bob",
        ),
    ] {
        let l = m
            .notes(kit)
            .into_iter()
            .find(|l| l.starts_with(head))
            .unwrap_or_else(|| panic!("{kit}: no such line:\n{}", m.stdout));
        holds(&l, EMPTIED);
        let mut checks = n.seat_checks("bob");
        checks.extend(m.seat_checks(kit));
        let o = follow_recovery(
            &l,
            &m,
            &[&n],
            &words('C', 1),
            &[n.plate(0), n.plate(2), m.plate(2)],
            &checks,
        );
        holds(&out(&o), &n.set_id);
        holds(&out(&o), &m.set_id);
    }
    // An addendum of the successor: N, named too, was replaced.
    let s_ = s_(&n);
    let mut a = a_args(&s_, &["--card", &n.value(), "--no-other-retired-cards"]);
    a = swap(a, "carol=cosigner:F", "carol=cosigner:H");
    let m = create(&a);
    holds(&m.stdout, &n.set_id);
    holds(&m.stdout, EMPTIED);
}

#[test]
fn e165_a_successors_bag_label_takes_the_older_cards() {
    let n = n();
    let s_ = s_(&n);
    let line = s_
        .lines()
        .into_iter()
        .find(|l| l.contains("mr export") && l.contains("--card \"CHAIN_CARD\""))
        .unwrap_or_else(|| panic!("no export line with the older card:\n{}", s_.stdout));
    holds(&line, EMPTIED);
    // Bob's line, run with what his kit holds: N's plates and the new seat's.
    // It finds both cards' wallets.
    let label = s_
        .kit("bob")
        .into_iter()
        .find(|l| l.starts_with("  bag label: "))
        .expect("bob's bag label");
    let mut checks = n.seat_checks("bob");
    checks.extend(s_.seat_checks("bob"));
    let o = follow_recovery(
        &label,
        &s_,
        &[&n],
        &words('C', 1),
        &[n.plate(0), n.plate(2), s_.plate(2)],
        &checks,
    );
    holds(&out(&o), &n.set_id);
    holds(&out(&o), &s_.set_id);
    lacks(&all(&o), "which was not given: this run does not look");
    // The line of a first card's addendum has no such words: no card it names
    // was replaced.
    let a = a(&n);
    lacks(&a.stdout, "(leave out the `--card` of any");
    holds(&a.stdout, "--card \"CHAIN_CARD\"");
}

/// The successor of N whose seat @1, heir bob's own, takes seed H, `extra`
/// appended.
fn heirs_seat_replaced(n: &Made, extra: &[&str]) -> Made {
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
    v.extend([key('B', 0, 0), key('H', 1, 1), key('F', 2, 0)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:H",
        "carol=cosigner:F",
    ]));
    v.push("--hot-cold-seed".to_owned());
    v.extend(s(extra));
    create(&v)
}

/// `line` as printed, filled in with what bob holds: `mr verify`, then `mr
/// export` with each card of `older`, which stops at a card none of whose
/// keys he can make; then, as the line says, without that card's `--card`,
/// until it runs. The last run's output, and the cards left out.
fn export_as_the_line_says<'a>(
    line: &str,
    m: &Made,
    older: &[&'a Made],
    plates: &[String],
    checks: &[String],
) -> (Output, Vec<&'a Made>) {
    let fills = |cards: &[String], w: Vec<String>| {
        let mut i = 0;
        let w: Vec<String> = w
            .into_iter()
            .map(|x| {
                if x == "CHAIN_CARD" {
                    i += 1;
                    cards[i - 1].clone()
                } else {
                    x
                }
            })
            .collect();
        fill(
            &w,
            &[
                ("MR1_CARD", m.strings.clone()),
                ("THEIR_KIT_MK1_PLATES", plates.to_vec()),
                ("THEIR_KIT_SEAT_CHECKS", check_args(checks)),
                ("HEIGHT", vec!["900000".to_owned()]),
                ("TIME", vec!["1790000000".to_owned()]),
                ("-", vec![words('H', 1)]),
                ("THEIR_OWN_SEED", vec![words('H', 1)]),
            ],
        )
    };
    exit(&mr(&fills(&[], span_args(line, "mr verify "))), 0);
    let mut left = older.to_vec();
    let mut out_of = Vec::new();
    loop {
        let mut w = span_args(line, "mr export ");
        for _ in 0..out_of.len() {
            let at = w.iter().position(|x| x == "--card").expect("--card");
            w.drain(at..at + 2);
        }
        let values: Vec<String> = left.iter().map(|c| c.value()).collect();
        let mut a = fills(&values, w);
        a.push("--no-child-discovery".to_owned());
        let o = mr(&a);
        if o.status.code() == Some(0) {
            return (o, out_of);
        }
        exit(&o, 2);
        let k: usize = err(&o)
            .split("nothing to export for card ")
            .nth(1)
            .and_then(|r| r.split(':').next())
            .and_then(|k| k.parse().ok())
            .unwrap_or_else(|| panic!("no card named:\n{}", all(&o)));
        out_of.push(left.remove(k - 2));
    }
}

/// The words of E165 for a card that the run stops at.
const STOPS: &str = "and of any for which the run, given every plate kept, stops with \"nothing to export for card\": the run without it finds the rest)";

fn bobs_bag_label(m: &Made) -> String {
    m.kit("bob")
        .into_iter()
        .find(|l| l.starts_with("  bag label: "))
        .expect("bob's bag label")
}

#[test]
fn e165_the_heirs_own_seat_was_the_one_replaced() {
    let n = n();
    let m = heirs_seat_replaced(&n, &[]);
    let label = bobs_bag_label(&m);
    let mut checks = n.seat_checks("bob");
    checks.extend(m.seat_checks("bob"));
    let plates = [n.plate(0), n.plate(2), m.plate(1)];
    let (o, left_out) = export_as_the_line_says(&label, &m, &[&n], &plates, &checks);
    assert_eq!(left_out.len(), 1, "{}", all(&o));
    holds(&out(&o), &m.set_id);
    holds(&label, STOPS);
}

#[test]
fn e165_an_open_heirs_own_seat_was_the_one_replaced() {
    let n = n();
    let m = heirs_seat_replaced(&n, &["--heir-card", "bob=open"]);
    let line = m
        .notes("bob")
        .into_iter()
        .find(|l| l.starts_with("to find this set's funds, run "))
        .unwrap_or_else(|| panic!("no such line:\n{}", m.stdout));
    let mut checks = n.seat_checks("bob");
    checks.extend(m.seat_checks("bob"));
    let plates = [n.plate(0), n.plate(2), m.plate(1)];
    let (o, left_out) = export_as_the_line_says(&line, &m, &[&n], &plates, &checks);
    assert_eq!(left_out.len(), 1, "{}", all(&o));
    holds(&out(&o), &m.set_id);
    holds(&line, STOPS);
}

#[test]
fn e165_the_heirs_own_seat_replaced_with_two_older_cards() {
    let n = n();
    let s1 = heirs_seat_replaced(&n, &[]);
    // Carol's seat then, so bob's seed H is on both cards after N.
    let mut v = s(&[
        "--supersedes",
        &s1.value(),
        "--card",
        &n.value(),
        "--no-other-retired-cards",
        "--no-other-addenda",
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('K', 2)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('H', 1, 1), key('K', 2, 1)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:H",
        "carol=cosigner:K",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let s2 = create(&v);
    let label = bobs_bag_label(&s2);
    let mut checks = n.seat_checks("bob");
    checks.extend(s1.seat_checks("bob"));
    checks.extend(s2.seat_checks("bob"));
    let plates = [n.plate(0), n.plate(2), s1.plate(1), s2.plate(2)];
    for older in [[&n, &s1], [&s1, &n]] {
        let (o, left_out) = export_as_the_line_says(&label, &s2, &older, &plates, &checks);
        assert_eq!(left_out.len(), 1, "{}", all(&o));
        assert_eq!(left_out[0].set_id, n.set_id);
        holds(&out(&o), &s2.set_id);
        holds(&out(&o), &s1.set_id);
    }
    holds(&label, STOPS);
}

// ---- errata E166: new draws for `mr root` ----------------------------------

#[test]
fn e166_root_says_new_draws_before_the_prompt() {
    let flips = "HTTHHTHTTTHHTHHTHTHTTHHHTHTTHTHHTTHT".repeat(7);
    for from in ["coins", "dice", "pills"] {
        let o = Cmd::new("root")
            .net()
            .with(&["--letters", "none", "--from", from])
            .go_stdin(&format!("{}\n\n", &flips[..237]));
        let ls = err_lines(&o);
        let at = |l: &str| ls.iter().position(|x| x == l);
        let new = at(
            "use new rolls, flips or pills for every root, seed and password: never any that you used before",
        )
        .unwrap_or_else(|| panic!("--from {from}: {}", all(&o)));
        assert_eq!(ls.iter().filter(|x| **x == ls[new]).count(), 1);
        if from == "pills" {
            assert_eq!(at(mr_codec::app::root::TOSS_RULE), Some(new - 1));
        }
    }
}

// ---- errata E167: the sweep command of a taproot script path ---------------

/// `mr member --for-spend` of member (0, 0) of `m` with `seeds`.
pub(crate) fn for_spend(m: &Made, seeds: &[String]) -> Output {
    Cmd::new("member")
        .card(m)
        .net()
        .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
        .seeds(seeds)
        .tip()
        .go()
}

/// A first card of one block over seeds B (creator) and C, F (heirs).
pub(crate) fn one_owner(block: &str) -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&[block]),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C", "carol=heir:F"]));
    create(&a)
}

/// The recipe's lines from step (3) up to step (4).
pub(crate) fn step_3(o: &Output) -> Vec<String> {
    let ls = err_lines(o);
    let a = ls.iter().position(|l| l.starts_with("(3) ")).expect("(3)");
    let b = ls.iter().position(|l| l.starts_with("(4) ")).expect("(4)");
    ls[a..b].to_vec()
}

/// The `walletcreatefundedpsbt` command with `extra` after `"vout":VOUT`,
/// `weight`, and `locktime` after the outputs.
fn funded(extra: &str, weight: u64, locktime: &str) -> String {
    format!(
        "    bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named walletcreatefundedpsbt inputs='[{{\"txid\":\"TXID\",\"vout\":VOUT{extra},\"weight\":{weight}}}]' outputs='{{\"DESTINATION\":TOTAL}}'{locktime} options='{{\"add_inputs\":false,\"subtractFeeFromOutputs\":[0],\"changeAddress\":\"DESTINATION\",\"fee_rate\":FEE_RATE}}'"
    )
}

/// [`funded`]'s version 0 form (errata E186), the path's second command.
fn funded_0(extra: &str, weight: u64, locktime: &str) -> String {
    format!("{} psbt_version=0", funded(extra, weight, locktime))
}

/// Step (3)'s text on a card with a taproot script path; `key_path`: whether
/// the card has a key path too.
fn step_3_text(key_path: bool) -> String {
    let (key, bump) = if key_path {
        (
            " The key path has `sendall` first: without `inputs`, it sweeps every UTXO of the wallet, other members' too.",
            " To raise the fee of a sweep by the key path, `sendall` cannot be run again, since it refuses coins already spent: run `bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named walletcreatefundedpsbt inputs='[{\"txid\":\"TXID\",\"vout\":VOUT}]' outputs='{\"DESTINATION\":TOTAL}' options='{\"add_inputs\":false,\"subtractFeeFromOutputs\":[0],\"changeAddress\":\"DESTINATION\",\"fee_rate\":FEE_RATE}'` with the same UTXOs, their TOTAL and a higher FEE_RATE, and sign the PSBT it returns. Step (2) no longer lists those UTXOs once the sweep is sent: `bitcoin-cli -testnet gettxout TXID VOUT false` prints each one's amount as `value`.",
        )
    } else {
        ("", "")
    };
    format!(
        "(3) sweep with no change: two commands per path below, under that path's lock fields (DESTINATION is the address `mr address` gave; the wallet only watches, so each command returns a PSBT to sign; FEE_RATE is the fee rate in sat/vB). Write in `inputs` one object per UTXO of the member (step (2)'s `txid` and `vout`, the rest as printed).{key} A path through a script has `walletcreatefundedpsbt` in both, with each input's `weight`: Core takes every taproot input for a smaller one, a key path's, so with `sendall` you would pay a lower fee rate than you type. In every `walletcreatefundedpsbt`, TOTAL is the sum of the `amount`s step (2) lists for those UTXOs, in BTC: Core refuses a TOTAL that is too high, and with one that is too low the rest goes to DESTINATION as a second output. To raise the fee of a sweep through a script before it confirms, run the same `walletcreatefundedpsbt` command with a higher FEE_RATE and sign again; do not use `psbtbumpfee` for it, which takes those inputs for smaller ones too.{bump} Each path has two commands that make the same sweep: run one. Core 32 and later return a PSBT of version 2 from the first, and some signers and programs refuse that, Core 31 and earlier among them; the second, with `psbt_version=0`, returns a version 0 PSBT. Core 31 and earlier do not know `psbt_version`: there run the first, which returns version 0. The commands:"
    )
}

#[test]
fn e167_script_paths_get_the_weight_and_the_key_path_sendall() {
    let m = one_owner(
        "tr(@0,{and_v(v:pk(@1),older(4320)),and_v(v:pk(@2),after(1200000))})\nepochs\ndelta-blocks 52560",
    );
    let o = for_spend(&m, &[words('B', 0), words('C', 1), words('F', 2)]);
    exit(&o, 0);
    let ls = step_3(&o);
    assert_eq!(ls[0], step_3_text(true));
    let cmds: Vec<&String> = ls
        .iter()
        .filter(|l| l.starts_with("    bitcoin-cli "))
        .collect();
    assert_eq!(cmds.len(), 6, "{ls:#?}");
    assert_eq!(
        cmds[0],
        "    bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named sendall recipients='[\"DESTINATION\"]' options='{\"inputs\":[{\"txid\":\"TXID\",\"vout\":VOUT}],\"psbt\":true,\"fee_rate\":FEE_RATE}'"
    );
    assert_eq!(*cmds[2], funded(",\"sequence\":4320", 336, ""));
    assert_eq!(*cmds[3], funded_0(",\"sequence\":4320", 336, ""));
    assert_eq!(*cmds[4], funded("", 337, " locktime=1200000"));
    assert_eq!(*cmds[5], funded_0("", 337, " locktime=1200000"));
    // Typed into a shell with the capitals filled in, each command reaches
    // `bitcoin-cli` as named arguments that are JSON.
    #[cfg(unix)]
    for l in &ls {
        let l = l.trim_start();
        let Some(rest) = l.strip_prefix("bitcoin-cli ") else {
            continue;
        };
        let args = shell_args(
            &rest
                .replace("TXID", &"ab".repeat(32))
                .replace("VOUT", "1")
                .replace("TOTAL", "0.5")
                .replace("FEE_RATE", "2"),
        );
        assert_eq!(args[..3], ["-testnet", "-rpcwallet=WALLET_NAME", "-named"]);
        for a in &args[4..] {
            let (k, v) = a.split_once('=').expect("a named argument");
            let v: serde_json::Value = serde_json::from_str(v).expect("JSON");
            if k == "outputs" {
                assert_eq!(v["DESTINATION"], serde_json::json!(0.5));
            }
            if k == "options" {
                assert_eq!(v["fee_rate"], serde_json::json!(2));
            }
        }
    }
}

/// The arguments a POSIX shell gives the command `rest` belongs to.
#[cfg(unix)]
fn shell_args(rest: &str) -> Vec<String> {
    let o = std::process::Command::new("sh")
        .args(["-c", &format!("printf '%s\\n' {rest}")])
        .output()
        .expect("sh runs");
    assert!(o.status.success(), "{}", all(&o));
    out_lines(&o)
}

#[test]
fn e167_the_weight_is_the_paths_own() {
    // Two script paths of unlike size, no key path: each has its own weight,
    // the one `mr_codec::api::input_weights` gives, and no `sendall`.
    let m = one_owner("tr(UNSPENDABLE(liana),{multi_a(2,@0,@1),and_v(v:pk(@2),older(4320))})");
    let o = for_spend(&m, &[words('B', 0), words('C', 1), words('F', 2)]);
    exit(&o, 0);
    let ls = step_3(&o);
    assert_eq!(ls[0], step_3_text(false));
    lacks(&ls[1..].join("\n"), "sendall");
    let want = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn({
            let c = m.strings.clone();
            move || mr_codec::api::input_weights(c, None, 0, 0, NET).expect("weights")
        })
        .expect("a thread")
        .join()
        .expect("no panic");
    assert_eq!(want.len(), 2);
    assert_ne!(want[0].weight_wu, want[1].weight_wu);
    for w in want {
        let extra = if w.path.locks.is_empty() {
            ""
        } else {
            ",\"sequence\":4320"
        };
        has_line(&ls.join("\n"), &funded(extra, w.weight_wu, ""));
        has_line(&ls.join("\n"), &funded_0(extra, w.weight_wu, ""));
    }
}

#[test]
fn e167_other_cards_keep_sendall() {
    // A `wsh()` card, and a `tr()` card with a key path alone.
    let n = n();
    let o = for_spend(&n, &[words('B', 0), words('C', 1), words('F', 2)]);
    exit(&o, 0);
    let ls = step_3(&o);
    assert!(
        ls[0].starts_with("(3) sweep with `sendall`, the simpler no-change sweep: "),
        "{}",
        ls[0]
    );
    // `walletcreatefundedpsbt` is each path's second command alone.
    for l in ls
        .iter()
        .filter(|l| l.contains("walletcreatefundedpsbt"))
        .skip(1)
    {
        assert!(l.ends_with(" psbt_version=0"), "{l}");
    }
}
