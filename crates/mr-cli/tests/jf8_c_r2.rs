//! Whole-diff review JF8-C r2 fold (errata E58 "Part C: re-check r2 fold",
//! `design/agent-reports/whole-diff-mr-JF8-C-r2.md`): a closed-mode heir is
//! no holder of the seat-map check's line (M-1), and a seat-check
//! placeholder pasted after `--seeds` or in the card position gets the
//! seat-check remedy (M-2). Each test is one TRACE row.
//!
//! Every seed is a public test seed (`m11_common`, `m13a_common`); no test
//! prints or snapshots seed words.

use crate::jf8_c_r1::{KitIn, follow_typed_line, fx_plate, kit_values, typed_line};
use crate::m11_common::*;
use crate::m13a_common as c13;

/// MULTI 2-of-3, `alice=creator:A,C bob=cosigner:B carol=heir:A` with
/// carol's card mode `mode` (`executor:dave` adds the helper dave).
fn shared_with_heir(mode: &str, nofp: bool) -> (c13::Cr, std::process::Output) {
    let hc = format!("carol={mode}");
    let mut roles = vec!["alice=creator:A,C", "bob=cosigner:B", "carol=heir:A"];
    if mode.starts_with("executor") {
        roles.push("dave=helper");
    }
    let mut extra = vec!["--heir-card", hc.as_str()];
    if nofp {
        extra.extend([
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ]);
    }
    let c = c13::Cr::new(c13::MULTI).roles(&roles).with(&extra);
    let o = c.run();
    code(&o, 0);
    (c, o)
}

/// Kit `name`'s `--seat-check` values, the generic `@I=sc:X` form a bag
/// sheet's line spells out left aside.
fn values_of(o: &std::process::Output, name: &str) -> Vec<String> {
    let mut v = kit_values(o, name);
    v.retain(|x| !x.contains("@I="));
    v
}

/// Follows seat 0's line at alice's kit and seat 1's at bob's, each as
/// printed with what its kit gives; both exit 0.
fn follow_alice_and_bob(c: &c13::Cr, o: &std::process::Output) {
    let card = c13::card_strings(o);
    let alice = KitIn {
        seed: seeds_arg(&[&c.owners[0], &c.owners[2]]),
        plates: vec![fx_plate(&card, c, 1)],
        records: Vec::new(),
        values: values_of(o, "alice"),
        card: &card,
    };
    let v = follow_typed_line(o, 0, &alice);
    assert_ne!(v.status.code(), Some(2), "{}", all(&v));
    code(&v, 0);
    let bob = KitIn {
        seed: ms1_of(&c.owners[1]),
        plates: vec![fx_plate(&card, c, 0), fx_plate(&card, c, 2)],
        records: Vec::new(),
        values: values_of(o, "bob"),
        card: &card,
    };
    let v = follow_typed_line(o, 1, &bob);
    assert_ne!(v.status.code(), Some(2), "{}", all(&v));
    code(&v, 0);
}

#[test]
fn jf8_c_r2_m1_a_sealed_heir_adds_no_record_to_a_holder_whose_kit_gives_a_value() {
    // Review r2 M-1(a): `--no-fingerprints`, carol sealed and sharing seed A
    // with alice. Alice's kit notes give a value, so §5c asks no record of
    // her; carol's closed kit is no holder of the line.
    let (c, o) = shared_with_heir("sealed", true);
    assert!(!values_of(&o, "alice").is_empty());
    let l = typed_line(&o, 0);
    assert!(!l.contains("THEIR_DEVICE_RECORD"), "{l}");
    assert!(!l.contains("leaving `--keys` out"), "{l}");
    follow_alice_and_bob(&c, &o);
}

#[test]
fn jf8_c_r2_m1_a_executor_heir_adds_no_record_to_a_holder_whose_kit_gives_a_value() {
    // Review r2 M-1(a), carol `executor:dave`.
    let (c, o) = shared_with_heir("executor:dave", true);
    assert!(!values_of(&o, "alice").is_empty());
    let l = typed_line(&o, 0);
    assert!(!l.contains("THEIR_DEVICE_RECORD"), "{l}");
    assert!(!l.contains("leaving `--keys` out"), "{l}");
    follow_alice_and_bob(&c, &o);
}

#[test]
fn jf8_c_r2_m1_b_an_executor_heir_triggers_no_leave_keys_out_clause() {
    // Review r2 M-1(b): with fingerprints, only carol's kit (no card, no
    // plates) triggered the clause, and she cannot run the line.
    let (c, o) = shared_with_heir("executor:dave", false);
    let l = typed_line(&o, 0);
    assert!(!l.contains("leaving `--keys` out"), "{l}");
    assert!(!l.contains("THEIR_DEVICE_RECORD"), "{l}");
    follow_alice_and_bob(&c, &o);
}

#[test]
fn jf8_c_r2_m2_a_seat_check_placeholder_after_seeds_or_as_the_card_names_the_seat_checks() {
    // Review r2 M-2: the no-`--keys` form prints THEIR_KIT_SEAT_CHECKS after
    // `--seeds`; pasted unchanged there (alice, fingerprints,
    // creator:A,B,C), or in the card position, it gets the seat-check
    // remedy, never the seed's or the card's.
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,B,C"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let l = typed_line(&o, 0);
    assert!(
        l.contains("--seeds - THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"),
        "{l}"
    );
    let seeds = seeds_arg(&[&c.owners[0], &c.owners[1], &c.owners[2]]);
    let want = "this value is a placeholder from `mr`'s printed text: in its place put the `--seat-check` arguments the kit notes or bag sheet give, each with its flag, or nothing when they give none";
    let mut after_seeds: Vec<String> = vec!["verify".into()];
    after_seeds.extend(card.iter().cloned());
    after_seeds.extend(
        [
            "--network",
            "testnet",
            "--seeds",
            "-",
            "THEIR_KIT_SEAT_CHECKS",
        ]
        .map(str::to_owned),
    );
    // Errata E92: a second `--seeds` value is the argv refusal (the
    // placeholder pasted after `--seeds` is never read as a seed), exit 2,
    // before any question.
    let v = crate::seeds_stdin::run_raw(&after_seeds, "");
    code(&v, 8);
    has(
        &v,
        "`--seeds` value 2: type the seeds at their prompt, never on the command line: give `--seeds -`",
    );
    lacks(&v, "your seed's words");
    let v = mr(&args(
        "verify",
        &["THEIR_KIT_SEAT_CHECKS".to_owned()],
        &["--network", "testnet", "--seeds", &seeds],
    ));
    code(&v, 2);
    has(&v, want);
    lacks(&v, "the card's mr1 strings");
}
