//! Fold J slice J2's rows (AT18, AT17): TRACE section "Fold J, slice
//! J2" (plan `design/PLAN_build_fold-j2.md` §4.3). One `#[test]` per row,
//! named as the row; every expected text is a literal copied from TRACE,
//! never built by the code under test.

#![allow(unused_imports)]

use crate::fj1_common::*;
use crate::fj2_common::*;

#[test]
fn fj2_at17_text() {
    // LX's run of `fj1_add_no_free_letter_refused`: AT17 with its way out,
    // the whole of stderr.
    let o = create_output(&lx_new_seat_args());
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: no letter is free for seat @16: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
    // `fj1_hot_no_free_letter_for_new_parent`'s run: the same, for the hot
    // seat's new parent seed.
    let o = create_output(&hs16_new_parent_args());
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: no letter is free for the hot seat's new parent seed: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
}

// ---- section A's rows (plan step 1, edit R302) ----------------------------

#[test]
fn fj2_at18_slots_text() {
    // TRACE: AN0: exit 1, stderr exactly AT18's lines 1 to 5 (line 2: N0's
    // seats at round 1, then the added seat @3 at round 0 with its `--word1`
    // letter; no line 3: N0 has no hot seat).
    let n0 = n0();
    let o = create_output(&an0_args(&n0, &[]));
    exit(&o, 2);
    let v = printed_value(&n0);
    stderr_is(
        &o,
        &[
            format!(
                "mr: no room for this addendum: its shapes need 1 slots and this set has 0 left.{AT18_ROOM_LIT}"
            ),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            "seat @1 (letter C): export its key at m/270028'/1'/33'".to_owned(),
            "seat @2 (letter F): export its key at m/270028'/1'/34'".to_owned(),
            "seat @3 (letter G): export its key at m/270028'/1'/3'".to_owned(),
            format!(
                "Then run `mr create --supersedes {v} --no-other-addenda --network testnet --room 16 --keys @3=KEY --word1 @3=WORD1 --shapes <file> …`{AT18_FILE_SLOTS_LIT}{CONSENT_LIT}."
            ),
            AT18_LINE5_LIT.to_owned(),
        ],
    );
}

#[test]
fn fj2_at18_slots_runs() {
    // TRACE (run what you print): AN0's AT18 command, KEY, WORD1 and <file>
    // filled (`--keys @3=G3r0 --word1 @3=G1`, N.shapes' two blocks then
    // A.shapes' block) and "…" the tip, N's roles with `dan=cosigner:G`,
    // `--no-other-cards-on-these-paths`, `--keys @0=B0r1 @1=C1r1 @2=F2r1` (as
    // line 2 asked) and `--hot-cold-seed` (N0's kit notes list it): exit 0;
    // AT9 "replaces shape 0 of card <dN0>", "replaces shape 1 of card <dN0>"
    // and "shape 2 (id <id>): new on this card".
    let n0 = n0();
    let o = create_output(&an0_args(&n0, &[]));
    exit(&o, 2);
    holds(&n0.stdout, "--hot-cold-seed");
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&J1_A_ROLES);
    rest.extend(s(&["--keys"]));
    rest.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    rest.push("--hot-cold-seed".to_owned());
    let run = fill_printed(
        &words,
        &[
            ("@3=KEY", key('G', 3, 0)),
            ("@3=WORD1", format!("@3={}", word1('G', 3))),
            (
                "<file>",
                shapes(&[N_BLOCKS[0], N_BLOCKS[1], "wsh(multi(2,@0,@3))"]),
            ),
        ],
        &rest,
    );
    let o = run_words(&run, DEVICE);
    exit(&o, 0);
    let t = out(&o);
    line_at(
        &t,
        "shape 0 (id ",
        &format!("): replaces shape 0 of card {}: sweep its funds", n0.digest),
    );
    line_at(
        &t,
        "shape 1 (id ",
        &format!("): replaces shape 1 of card {}: sweep its funds", n0.digest),
    );
    line_at(&t, "shape 2 (id ", "): new on this card");
}

#[test]
fn fj2_at18_eight_shapes() {
    // TRACE: AN8: exit 1, line 1 the 8-shapes sentence and the room text; AT76
    // for @0 and @1 at round 1; no part 4a (AN8 adds no seat); line 4's
    // 8-shapes `<file>` clause; (run what you print) <file> N8's blocks 0 …
    // 6 then AN8's block, `--keys @0=B0r1 @1=C1r1`, "…" with
    // `--hot-cold-seed` (N8's kit notes list it): exit 0, AT9's dropped form
    // for N8's shape 7 and its new form for shape 7 of the successor.
    let n8 = n8();
    let o = create_output(&an8_args(&n8, &[]));
    exit(&o, 2);
    let v = printed_value(&n8);
    stderr_is(
        &o,
        &[
            format!(
                "mr: no room for this addendum: this set's chain has 8 shapes, the most one chain holds.{AT18_ROOM_LIT}"
            ),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            "seat @1 (letter C): export its key at m/270028'/1'/33'".to_owned(),
            format!(
                "Then run `mr create --supersedes {v} --no-other-addenda --network testnet --room 16 --shapes <file> …`{AT18_FILE_EIGHT_LIT}{CONSENT_LIT}."
            ),
            AT18_LINE5_LIT.to_owned(),
        ],
    );
    holds(&n8.stdout, "--hot-cold-seed");
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&N8_ROLES);
    rest.extend(s(&["--keys"]));
    rest.extend([key('B', 0, 1), key('C', 1, 1)]);
    rest.push("--hot-cold-seed".to_owned());
    let mut blocks = n8_blocks()[..7].to_vec();
    blocks.push("wsh(multi(1,@0,@1))".to_owned());
    let refs: Vec<&str> = blocks.iter().map(String::as_str).collect();
    let run = fill_printed(&words, &[("<file>", shapes(&refs))], &rest);
    let o = run_words(&run, DEVICE);
    exit(&o, 0);
    let t = out(&o);
    line_at(
        &t,
        "shape 7 (id ",
        &format!(
            ") of card {}: dropped by this card: sweep its funds into a shape of this card",
            n8.digest
        ),
    );
    line_at(&t, "shape 7 (id ", "): new on this card");
}

#[test]
fn fj2_at18_hot_line() {
    // TRACE: AHN0: exit 1; AT76 for @0, @1 and @3, none for @2; then exactly
    // the hot line (H-R); the command holds "--keys @3=KEY --word1 @3=WORD1
    // --hot-child B:24" (parts 4a then 5); line 4 ends with the consent
    // clause; (run what you print) the command with KEY and WORD1 filled
    // (`@3=G3r0`, G1), `--seeds "<B words>"`, `--keys @0=B0r1 @1=D1r1`,
    // <file> HN's blocks then A.shapes' block, AHN0's roles, the tip and the
    // sibling answer (edit E302): exit 1, the `--hot-cold-seed` refusal
    // last, no card; with `--hot-cold-seed`: exit 0, AT77 for the hot seat.
    let hn0 = hn0();
    let o = run_create(&ahn0_args(&hn0, &[]), "");
    exit(&o, 2);
    let v = printed_value(&hn0);
    stderr_is(
        &o,
        &[
            format!("mr: no room for this addendum: its shapes need 1 slots and this set has 0 left.{AT18_ROOM_LIT}"),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            "seat @1 (letter D): export its key at m/270028'/1'/33'".to_owned(),
            "seat @3 (letter G): export its key at m/270028'/1'/3'".to_owned(),
            "seat @2 is the hot seat: the successor derives its key at the new round from the same child, B/24/0: give `--hot-child B:24`, with seed B in `--seeds`, or with that child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path m/270028'/1'/34') and `--hot-parent-passphrase yes|no`, and `--hot-parent-fp <fp>`, seed B's master fingerprint".to_owned(),
            format!("Then run `mr create --supersedes {v} --no-other-addenda --network testnet --room 16 --keys @3=KEY --word1 @3=WORD1 --hot-child B:24 --shapes <file> …`{AT18_FILE_SLOTS_LIT}{CONSENT_LIT}."),
            AT18_LINE5_LIT.to_owned(),
        ],
    );
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&["alice=creator:B,D", "bob=heir:D", "dan=cosigner:G"]);
    rest.extend(s(&["--seeds", &crate::fj1_common::words('B', 0), "--keys"]));
    rest.extend([key('B', 0, 1), key('D', 1, 1)]);
    let run = fill_printed(
        &words,
        &[
            ("@3=KEY", key('G', 3, 0)),
            ("@3=WORD1", format!("@3={}", word1('G', 3))),
            (
                "<file>",
                shapes(&[
                    crate::root_fixtures::J1_TEMPLATE,
                    crate::root_fixtures::J4_SHAPE_1,
                    "wsh(multi(2,@0,@3))",
                ]),
            ),
        ],
        &rest,
    );
    let o = run_words(&run, DEVICE);
    exit(&o, 8);
    assert_eq!(
        stderr_lines_but_seed_prints(&o).last().map(String::as_str),
        Some(HOT_COLD_LIT),
        "stderr's last line, in:\n{}",
        all(&o)
    );
    lacks(&out(&o), "card digest:");
    let mut again = run.clone();
    again.push("--hot-cold-seed".to_owned());
    let o = run_words(&again, DEVICE);
    exit(&o, 0);
    let x0 = mr_codec::header::letter_char(hot_children().0.letter());
    has_line(
        &out(&o),
        &format!(
            "seat @2 (hot): child 24/0 of B (letter {x0}) kept, round 1: a new key from the same child"
        ),
    );
}
