//! `--hot-cold-seed` over the live chain: an addendum that gives one seed a
//! place alone on one card and in a quorum on another is asked for the
//! consent, as one card with both shapes is.

use crate::fj1_common::{
    Made, a, add_seats_args, create, create_output, key, lacks, n, roles, s, shapes,
};
use crate::m11_common::{all, code, err, out};

/// Seat @0 alone now, seat @1 after a year.
const ALONE: &str = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))";
/// Seats @0 and @1 together.
const QUORUM: &str = "wsh(multi(2,@0,@1))";

/// A first card of `block` over the seeds B and C.
fn base(block: &str) -> Made {
    let mut v = s(&["--shapes", &shapes(&[block]), "--seat-map", "B,C", "--keys"]);
    v.extend([key('B', 0, 0), key('C', 1, 0)]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    create(&v)
}

/// The arguments of an addendum of `base` (with `cards` given) of `block`
/// over its seats @0 and @1.
fn addendum(base: &Made, cards: &[&Made], block: &str) -> Vec<String> {
    let mut v = s(&["--addendum-to", &base.value()]);
    if cards.is_empty() {
        v.push("--no-other-addenda".to_owned());
    }
    for c in cards {
        v.extend(s(&["--card", &c.value()]));
    }
    v.extend(s(&["--shapes", &shapes(&[block]), "--keys"]));
    v.extend([key('B', 0, 0), key('C', 1, 0)]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    v
}

const HIT: &str = "seat @0's seed alone spends now, and the same seed sits in a multi-key quorum at seat @0: whoever holds its device holds that quorum key too";

/// `args` are refused, exit 8, with no card; with the flag they pass and
/// the accepted line is printed.
#[track_caller]
fn needs_consent(args: &[String]) {
    let o = create_output(args);
    code(&o, 8);
    let want = format!(
        "mr: this card and the live cards of its set together: {HIT}; pass `--hot-cold-seed` to accept"
    );
    assert!(err(&o).lines().any(|l| l == want), "{}", all(&o));
    lacks(&out(&o), "card digest:");
    let mut with = args.to_vec();
    with.push("--hot-cold-seed".to_owned());
    let o = create_output(&with);
    code(&o, 0);
    assert!(
        all(&o).contains(&format!("`--hot-cold-seed`: {HIT}")),
        "{}",
        all(&o)
    );
    lacks(&all(&o), "the flag changes nothing");
}

#[test]
fn hot_cold_seed_asked_for_over_a_card_and_its_addendum() {
    // Either card first.
    needs_consent(&addendum(&base(ALONE), &[], QUORUM));
    needs_consent(&addendum(&base(QUORUM), &[], ALONE));
    // One card with both shapes, the control.
    let both = s(&["--shapes", &shapes(&[ALONE, QUORUM]), "--seat-map", "B,C"]);
    let mut v = both;
    v.push("--keys".to_owned());
    v.extend([key('B', 0, 0), key('C', 1, 0)]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    code(&create_output(&v), 8);
}

#[test]
fn hot_cold_seed_asked_for_across_two_addenda() {
    // The base card gives @1 alone now and @0 only after a year; the first
    // addendum puts @0 alone, the second in a quorum with a new seat.
    let who = ["alice=creator:B", "bob=cosigner:C"];
    let mut v = s(&["--shapes"]);
    v.push(shapes(&["wsh(or_i(and_v(v:pkh(@0),older(52560)),pk(@1)))"]));
    v.extend(s(&["--seat-map", "B,C", "--keys"]));
    v.extend([key('B', 0, 0), key('C', 1, 0)]);
    v.extend(roles(&who));
    let b = create(&v);
    let mut v = s(&["--addendum-to", &b.value(), "--no-other-addenda"]);
    v.extend(s(&["--shapes", &shapes(&[ALONE]), "--keys"]));
    v.extend([key('B', 0, 0), key('C', 1, 0)]);
    v.extend(roles(&who));
    let first = create(&v);
    let second = add_seats_args(
        &b,
        &[&first],
        ('B', 0),
        &[('G', 2)],
        &[who[0], who[1], "dan=cosigner:G"],
    );
    needs_consent(&second);
}

#[test]
fn hot_cold_seed_not_asked_again_for_what_a_given_card_was_made_with() {
    // N was made with the flag: seat @0 alone and in a quorum on N itself.
    let n = n();
    let a = a(&n);
    lacks(&a.stderr, "--hot-cold-seed");
}

#[test]
fn hot_cold_seed_not_asked_for_where_no_seed_is_both() {
    // Seat @0 alone on both cards.
    let b = base(ALONE);
    create(&addendum(
        &b,
        &[],
        "wsh(or_d(pk(@0),and_v(v:pk(@1),older(26280))))",
    ));
}
