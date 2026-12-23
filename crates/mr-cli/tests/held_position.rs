//! FIX_xr_held_value_position: a `--held` value that is neither `none` nor
//! a list of `@<i>` is named by its position ("`--held` value <k> (not
//! echoed)"), never quoted (spec §5f *What `mr lost-or-stolen` checks, in
//! order*, step 2). <k> counts the `--held` values as typed, from 1, over
//! every `--held` flag in the order given.

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

/// BIP-93 test vector 1 (public): an ms1 string a holder could mistype
/// after `--held`.
const MS1: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";

/// The refusal's whole line for value `k`.
fn line(k: usize) -> String {
    format!(
        "`--held` value {k} (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it"
    )
}

/// Asserts `o` is the usage refusal for value `k`, on its own line, and
/// that none of `gone` (the bad value's text) is in stdout or stderr.
fn named(o: &std::process::Output, k: usize, gone: &[&str]) {
    v_refused(o, 2, &line(k));
    for g in gone {
        lacks(&out(o), g);
        lacks(&err(o), g);
    }
}

/// `mr lost-or-stolen` over fixture N with `ms1@2` and `held` as the
/// `--held` arguments, exactly as given (an empty value stays one).
fn on_n(held: &[&str]) -> std::process::Output {
    let n = n();
    let mut a = n.strings.clone();
    a.push("ms1@2".to_owned());
    a.extend(held.iter().map(|x| (*x).to_owned()));
    los(&a)
}

#[test]
fn held_position_one_bad_value() {
    named(&on_n(&["--held", "zq7x"]), 1, &["zq7x"]);
}

#[test]
fn held_position_secret_string_not_echoed() {
    named(&on_n(&["--held", MS1]), 1, &[MS1, "ms10tests"]);
    named(&on_n(&["--held", "abandon"]), 1, &["abandon"]);
}

#[test]
fn held_position_bad_first() {
    named(&on_n(&["--held", "zq7x", "@0"]), 1, &["zq7x"]);
}

#[test]
fn held_position_bad_last() {
    named(&on_n(&["--held", "@0", "@1", "zq7x"]), 3, &["zq7x"]);
}

#[test]
fn held_position_counts_across_flags() {
    named(&on_n(&["--held", "@0", "--held", "zq7x"]), 2, &["zq7x"]);
    named(
        &on_n(&["--held", "@0", "@1", "--held", "@2", "zq7x"]),
        4,
        &["zq7x"],
    );
}

#[test]
fn held_position_first_bad_of_several() {
    named(
        &on_n(&["--held", "@0", "zq7x", "zq7y"]),
        2,
        &["zq7x", "zq7y"],
    );
}

#[test]
fn held_position_list_bad_element() {
    named(&on_n(&["--held", "@0,zq7x"]), 1, &["zq7x"]);
    named(&on_n(&["--held", "@0", "@1,zq7x"]), 2, &["zq7x"]);
}

#[test]
fn held_position_empty_value() {
    named(&on_n(&["--held", ""]), 1, &[]);
    named(&on_n(&["--held", "@0", ""]), 2, &[]);
}

#[test]
fn held_position_seat_out_of_range_unchanged() {
    // A well-formed seat the card lacks is named by the seat (step 7), as
    // before: no position, and no change to the text.
    let n = n();
    let mut a = n.strings.clone();
    a.extend(s(&["ms1@2", "--held", "@9"]));
    let o = los(&a);
    v_refused(
        &o,
        2,
        &format!(
            "`@9`: card {} has no seat @9; its seats are @0, @1 and @2",
            n.digest
        ),
    );
    lacks(&err(&o), "(not echoed)");
}

#[test]
fn held_position_none_with_seats_unchanged() {
    let none = "`--held none` names no seat: give it alone, or only the seats you hold";
    v_refused(&on_n(&["--held", "none", "@0"]), 2, none);
    v_refused(&on_n(&["--held", "@0", "none"]), 2, none);
}

#[test]
fn held_position_bad_value_before_none_rule() {
    named(&on_n(&["--held", "none", "zq7x"]), 2, &["zq7x"]);
    named(&on_n(&["--held", "zq7x", "none"]), 1, &["zq7x"]);
}

#[test]
fn held_position_card_string_after_held() {
    let n = n();
    let mut a = s(&["ms1@2", "--held", "@0"]);
    a.extend(n.strings.iter().cloned());
    let o = los(&a);
    named(&o, 2, &[]);
    for x in &n.strings {
        lacks(&err(&o), x);
        lacks(&err(&o), "mr1…");
    }
}

#[test]
fn held_position_item_after_held() {
    let n = n();
    let o = los_on(&[&n], "--held @0 ms1@2");
    named(&o, 2, &["ms1@2"]);
    lacks(&err(&o), "name what is lost");
}
