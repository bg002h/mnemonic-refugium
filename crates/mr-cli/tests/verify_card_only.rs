//! `mr verify` of a card that was compared with nothing: the run still exits
//! 0, and its last line says that only the card was read, never the bare
//! "verify: passed".

use crate::fj1_common::{Cmd, a, n};
use crate::m11_common::{Fx, all, args, code, err, mr, out};
use crate::m12_common::MULTI;

use std::process::Output;

const ONE_CARD: &str = "verify: passed, but only the card itself was read: nothing was given to compare it with. To check that it is the right card, add --digest with the card digest from your kit notes";

const SEVERAL_CARDS: &str = "verify: passed, but only the cards themselves were read: nothing was given to compare them with. To check that the first is the right card, add --digest with its card digest from your kit notes";

/// `mr verify` of `fx` on testnet, with `rest`.
fn verify(fx: &Fx, rest: &[&str]) -> Output {
    let mut v = vec!["--network", "testnet"];
    v.extend_from_slice(rest);
    mr(&args("verify", &fx.strings(), &v))
}

/// The run exits 0 and its last stdout line is `want`.
#[track_caller]
fn ends(o: &Output, want: &str) {
    code(o, 0);
    assert_eq!(out(o).lines().last(), Some(want), "{}", all(o));
}

#[test]
fn verify_card_only_one_card_says_only_the_card_was_read() {
    let o = verify(&Fx::new(MULTI), &[]);
    ends(&o, ONE_CARD);
}

#[test]
fn verify_card_only_digest_or_set_id_given_passes() {
    let fx = Fx::new(MULTI);
    let card = fx.card();
    let digest = card.digest().to_hex();
    let o = verify(&fx, &["--digest", &digest]);
    ends(&o, "verify: passed");
    assert!(out(&o).lines().any(|l| l == "card digest: matches"));
    let o = verify(&fx, &["--set-id", &card.set_id().to_hex()]);
    ends(&o, "verify: passed");
}

#[test]
fn verify_card_only_differing_digest_fails() {
    let fx = Fx::new(MULTI);
    let digest = fx.card().digest().to_hex();
    let other = if digest.starts_with('0') { "1" } else { "0" };
    let wrong = format!("{other}{}", &digest[1..]);
    let o = verify(&fx, &["--digest", &wrong]);
    code(&o, 1);
    assert!(!out(&o).contains("verify: passed"), "{}", all(&o));
}

#[test]
fn verify_card_only_against_an_md1_card_passes() {
    let fx = Fx::new(MULTI);
    let md1 = fx.card().md1_00().expect("md1").strings.join(" ");
    let o = verify(&fx, &["--against", &md1]);
    ends(&o, "verify: passed");
}

#[test]
fn verify_card_only_seat_check_at_an_unfilled_seat_compares_nothing() {
    let fx = Fx::new(MULTI);
    let value = format!("@0={}", fx.sc(0));
    let o = verify(&fx, &["--seat-check", &value]);
    ends(&o, ONE_CARD);
    assert!(
        err(&o).contains("seat @0: nothing fills it, so `--seat-check` value 1 checks nothing"),
        "{}",
        all(&o)
    );
}

#[test]
fn verify_card_only_seat_check_on_a_partly_keyed_card_compares_nothing() {
    let mut fx = Fx::new(MULTI);
    fx.keyed = vec![0];
    let value = format!("@0={}", fx.sc(0));
    let o = verify(&fx, &["--seat-check", &value]);
    ends(&o, ONE_CARD);
    assert!(err(&o).contains("checks nothing"), "{}", all(&o));
}

#[test]
fn verify_card_only_seat_check_on_a_keyed_seat_passes() {
    let fx = Fx::new(MULTI).fully_keyed();
    let value = format!("@0={}", fx.sc(0));
    let o = verify(&fx, &["--seat-check", &value]);
    ends(&o, "verify: passed");
}

#[test]
fn verify_card_only_addendum_chain_says_only_the_cards_were_read() {
    let n = n();
    let a = a(&n);
    let run = || Cmd::new("verify").card(&a).net().flag_card(&n);
    ends(&run().go(), SEVERAL_CARDS);
    // The advised flag, with the first card's digest.
    ends(&run().with(&["--digest", &a.digest]).go(), "verify: passed");
}
