//! `mr lost-or-stolen` rows of the errata E158 to E162 (TRACE section
//! "Lost or stolen: errata E158 to E162"): every opening printed, a shape
//! read slot by slot, the wallets a card's bundle list names, the missing
//! seeds, and the sweep command and destination.

use std::process::Output;

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

/// A first card of one shape `block` over the seats @0 (B), @1 (C) and, when
/// `three`, @2 (F), with `extra` appended.
fn card(block: &str, three: bool, extra: &[&str]) -> Made {
    let mut a = s(&["--shapes", &shapes(&[block]), "--seat-map"]);
    a.push(if three { "B,C,F" } else { "B,C" }.to_owned());
    a.push("--keys".to_owned());
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    if three {
        a.push(key('F', 2, 0));
    }
    a.extend(roles(if three {
        &N_ROLES
    } else {
        &["alice=creator:B", "bob=heir:C"]
    }));
    a.extend(s(extra));
    create(&a)
}

/// `card`'s list with the hot child 24/0 of B, which fills no seat.
const HOT: [&str; 4] = ["--hot-child", "B:24", "--first-hot-child", "B"];

/// Two relative locks of one kind (errata E158).
const TWO_BLOCKS: &str = "tr(@0,{and_v(v:pk(@1),older(52560)),and_v(v:pk(@2),older(144))})";
/// A relative lock and a height (errata E158).
const TWO_KINDS: &str = "template tr(@0,{and_v(v:pk(@1),older(65535)),and_v(v:pk(@2),after(1260000))})\nslots none\ndelta-blocks 52560";
/// @0 now, @1 from a height in slot 0 and as `row` says in slot 1 (errata
/// E159).
fn two_slots(row: &str, flags: &[&str]) -> Made {
    let f = crate::root_fixtures::write_shapes_file(&format!("{row}\n"));
    let b = format!(
        "template wsh(or_d(pk(@0),and_v(v:pk(@1),after(1200000))))\nslots {f}\ndelta-blocks 52560"
    );
    card(&b, false, flags)
}

/// A bare 2-of-3 (errata E160 to E162).
const TWO_OF_THREE: &str = "wsh(multi(2,@0,@1,@2))";
/// A bare 2-of-2 (errata E161).
const TWO_OF_TWO: &str = "wsh(multi(2,@0,@1))";

/// The one stdout line of `o` that starts with `prefix`.
fn one(o: &Output, prefix: &str) -> String {
    out_lines(o)[h_at_prefix(o, prefix)].clone()
}

/// Runs the `mr procedure …` command `line` prints: exit 0, and the page has
/// the step 3 the line sends its reader to.
fn runs_the_page(line: &str) {
    let span = v_spans(line)
        .into_iter()
        .find(|x| x.starts_with("mr procedure "))
        .unwrap_or_else(|| panic!("no page in {line:?}"));
    let page = mr(&shell_words(&span)[1..]);
    exit(&page, 0);
    holds(
        &out(&page),
        "3. Move each UTXO at risk at once, by a path the thief cannot use",
    );
}

// ---- errata E158: every opening -------------------------------------------

#[test]
fn e158_shortest_relative_lock_named() {
    let c = card(TWO_BLOCKS, true, &["--hot-cold-seed"]);
    let o = los_on(&[&c], "ms1@1 ms1@2 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "EMERGENCY. Whoever holds the ms1 plate of C or the ms1 plate of F can spend every deposit to shape 0 older than 144 blocks (21 to 27 hours) now without anyone else: F alone meets its threshold. Sweep shape 0 first.",
    );
    lacks(&out(&o), "Shape 0 also opens to them");
}

#[test]
fn e158_two_kinds_both_printed() {
    let c = card(TWO_KINDS, true, &["--hot-cold-seed"]);
    // The thief's (AT38).
    let o = los_on(&[&c], "ms1@1 ms1@2 --held @0");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            "EMERGENCY. Whoever holds the ms1 plate of C or the ms1 plate of F can spend every deposit to shape 0 older than 65,535 blocks (409 to 501 days) now without anyone else: C alone meets its threshold. Sweep shape 0 first.".to_owned(),
            "Shape 0 also opens to them at height 1,260,000, for each deposit for which that comes sooner.".to_owned(),
        ],
    );
    // The seeds left (AT43).
    let o = los_on(&[&c], "--destroyed ms1@0 --destroyed signer@0 --held @1,@2");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            "shape 0: spendable by C 65,535 blocks (409 to 501 days) after each deposit (its C path)".to_owned(),
            "shape 0: also opens at height 1,260,000, by F (its F path), for each deposit for which that comes sooner".to_owned(),
        ],
    );
    // The runner's (AT48).
    let o = los_on(&[&c], "@0 --held @1,@2");
    exit(&o, 0);
    let l = one(
        &o,
        "you can sweep every deposit to shape 0 older than 65,535 blocks (409 to 501 days) now with the seeds you hold, by its C path, ",
    );
    assert!(
        l.ends_with(" Its F path also opens to you at height 1,260,000, for each deposit for which that comes sooner."),
        "{l}"
    );
}

#[test]
fn e158_later_of_one_kind_not_printed() {
    let c = card(TWO_BLOCKS, true, &["--hot-cold-seed"]);
    let o = los_on(&[&c], "--destroyed ms1@0 --destroyed signer@0 --held @1,@2");
    exit(&o, 0);
    has_line(
        &out(&o),
        "shape 0: spendable by F 144 blocks (21 to 27 hours) after each deposit (its F path)",
    );
    lacks(&out(&o), "shape 0: also opens");
}

#[test]
fn e158_sweep_order_by_the_whole_wait() {
    // Both shapes open to C by a relative lock, shape 1 by the shorter one.
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(65535))))",
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))",
        ]),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=cosigner:C"]));
    let c = create(&a);
    let o = los_on(&[&c], "ms1@1 --held @0");
    exit(&o, 0);
    has_line(&out(&o), "sweep order: shape 1 and shape 0");
}

// ---- errata E159: slot by slot --------------------------------------------

#[test]
fn e159_at43_slots_apart() {
    let c = two_slots("keep off", &[]);
    let o = los_on(&[&c], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            "shape 0, slot 0: frozen until height 1,200,000, then spendable by C (its C path)"
                .to_owned(),
            "shape 0, slot 1: never spendable again: its funds are lost".to_owned(),
        ],
    );
}

#[test]
fn e159_at48_slots_apart() {
    let c = two_slots("keep off", &[]);
    let o = los_on(&[&c], "@0 --held @1");
    exit(&o, 0);
    let l = one(
        &o,
        "you cannot sweep shape 0, slot 0 now with the seeds you hold. Its C path opens to you at height 1,200,000; then sweep it with `mr member ",
    );
    assert!(l.contains("--shape 0 ") || !l.contains("--shape "), "{l}");
    has_line(
        &out(&o),
        "you cannot sweep shape 0, slot 1 now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.",
    );
    assert_eq!(h_at48_lines(&o).len(), 2, "{}", out(&o));
}

#[test]
fn e159_like_slots_one_line() {
    let c = two_slots("keep shift:1", &["--far-slot", "--lockup-slot"]);
    let o = los_on(&[&c], "signer@1 --held @0");
    exit(&o, 0);
    // @0 signs both slots alike: one line, no slot named.
    one(
        &o,
        "you can sweep shape 0 now with the seeds you hold, by its B path: sweep with `mr member ",
    );
    lacks(&out(&o), "shape 0, slot");
}

#[test]
fn e159_opened_lock_moves_no_epoch() {
    // Slot 1 opens C's lock, which then stands at its minimum at every
    // epoch: F's lock is still read at the slot's own epoch, not at the
    // card's last one.
    let f = crate::root_fixtures::write_shapes_file("keep open keep\n");
    let c = card(
        &format!(
            "template wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1200000)),and_v(v:pkh(@2),after(1300000)))))\nslots {f}\ndelta-blocks 52560"
        ),
        true,
        &["--open-slot"],
    );
    let o = los_on(&[&c], "@0 --held @2");
    exit(&o, 0);
    one(
        &o,
        "you cannot sweep shape 0, slot 0 now with the seeds you hold. Its F path opens to you at height 1,300,000; then sweep it with `mr member ",
    );
    has_line(
        &out(&o),
        "you cannot sweep shape 0, slot 1 now with the seeds you hold. Its F path opens to you at height 1,300,000; then sweep it with the `mr member` command above for shape 0. With C as well (from their holders or the estate), you can sweep it now by its C path.",
    );
    let o = los_on(
        &[&c],
        "--destroyed ms1@0 --destroyed signer@0 --destroyed ms1@1 --destroyed signer@1 --held @2",
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "shape 0: frozen until height 1,300,000, then spendable by F (its F path)",
    );
}

// ---- errata E160: the wallets a card's bundle list names ------------------

#[test]
fn e160_account_listed_first() {
    let c = card(TWO_OF_THREE, true, &["--bundle-account", "C:84:0"]);
    let o = los_on(&[&c], "ms1@1 --held @0");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            "EMERGENCY. Whoever holds the ms1 plate of C can spend BIP 84 account 0 of seed C now without anyone else: it needs no other key. Sweep it first, with a signer or wallet program that holds its seed and was never at the scene, to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names, and take no address of it again. If you do not hold its seed, tell its holder at once.".to_owned(),
            "If you do not sweep today, write in your journal why, and when you will.".to_owned(),
            "Whoever holds the ms1 plate of C cannot spend any shape alone.".to_owned(),
            "sweep order: BIP 84 account 0 of seed C and shape 0".to_owned(),
        ],
    );
    lacks(&out(&o), "Not an emergency today.");
    runs_the_page(&one(&o, "EMERGENCY. Whoever holds the ms1 plate of C "));
    // Another seat's plate: no listed wallet of it.
    let o = los_on(&[&c], "ms1@0 --held @1");
    exit(&o, 0);
    has_line(
        &out(&o),
        "Not an emergency today. Whoever holds the ms1 plate of B cannot spend any shape alone.",
    );
    lacks(&out(&o), "BIP 84 account 0");
}

#[test]
fn e160_held_account_of_each_stolen_letter() {
    let c = card(TWO_OF_THREE, true, &["--bundle-account", "held:86:1"]);
    let o = los_on(&[&c], "ms1@1 ms1@2 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "sweep order: BIP 86 account 1 of seed C, BIP 86 account 1 of seed F and shape 0",
    );
    one(
        &o,
        "EMERGENCY. Whoever holds the ms1 plate of C or the ms1 plate of F can spend BIP 86 account 1 of seed C and BIP 86 account 1 of seed F now without anyone else: they need no other key. Sweep them first, ",
    );
}

#[test]
fn e160_hot_child_without_a_hot_seat() {
    let w = words('B', 0);
    let mut x = HOT.to_vec();
    x.extend(["--seeds", &w]);
    let c = card(TWO_OF_THREE, true, &x);
    for item in ["ms1@0", "hot"] {
        let o = los_on(&[&c], &format!("{item} --held @1"));
        exit(&o, 0);
        one(&o, "EMERGENCY. Whoever holds ");
        assert!(
            out(&o).contains(" can spend the hot wallet that is child 24/0 of seed B now without anyone else: it needs no other key."),
            "{item}:\n{}",
            out(&o)
        );
    }
    // (run what you print) the scan command, on the child's own words.
    let o = los_on(&[&c], "hot --held @1");
    let l = one(
        &o,
        "see what the hot wallet that is child 24/0 of seed B holds with `mr export ",
    );
    let spans = v_spans(&l);
    let kid = child(&seed('B', 0), 0);
    let mut a = Vec::new();
    for x in &shell_words(&spans[0])[1..] {
        match x.as_str() {
            "MR1_CARD" => a.extend(c.strings.iter().cloned()),
            "HOT_CHILD_WORDS" => a.push(kid.words_text().to_string()),
            _ => a.push(x.clone()),
        }
    }
    let r = mr(&a);
    exit(&r, 0);
    holds(&out(&r), "B/24/0");
    // `--destroyed hot`: the same child again, its parent being safe.
    let o = los_on(&[&c], "--destroyed hot --held @0");
    exit(&o, 0);
    holds(&out(&o), "from B's same child");
}

#[test]
fn e160_hot_refused_without_a_child() {
    let c = card(TWO_OF_THREE, true, &[]);
    let o = los_on(&[&c], "hot --held @1");
    assert_ne!(o.status.code(), Some(0));
}

#[test]
fn e160_at86_names_the_listed_wallet() {
    // E fills no seat of the card, but its bundle list names an account of E.
    let c = card(TWO_OF_THREE, true, &["--bundle-account", "E:84:0"]);
    let o = los_on(&[&c], "ms1@E --held @0");
    assert_ne!(o.status.code(), Some(0));
    holds(
        &err(&o),
        "`ms1@E`: letter E fills no seat of this card, but the cards given list BIP 84 account 0 of seed E: whoever holds seed E can spend it now, it needs no other key. Unless you know that nobody else can have it, sweep it at once, with a signer or wallet program that was never at the scene, to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names; no shape of a card given uses seed E: if you named anything else, run this again without `ms1@E`",
    );
    runs_the_page(&err(&o));
}

#[test]
fn e160_at86_seat_of_another_card() {
    let n = n();
    let live = s_(&n);
    let dn = n.digest.clone();
    for (item, name) in [("@F", "@2"), ("ms1@F", "ms1@2"), ("signer@F", "signer@2")] {
        for plain in ["", "--destroyed "] {
            // `--destroyed @F` has a refusal of its own (step 2).
            if item == "@F" && !plain.is_empty() {
                continue;
            }
            let o = los_on(&[&live, &n], &format!("{plain}{item} --held @0"));
            assert_ne!(o.status.code(), Some(0));
            holds(
                &err(&o),
                &format!(
                    "`{item}`: letter F fills no seat of this card, but it is seat @2's on card {dn}, so coins there may still need it or be at risk from it: run this again with card {dn} first, naming it `{name}`, with each other item and `--held` by that card's seats and every other card with `--card`. If you named anything that card {dn} does not have, make a second run with this card first, without `{item}`, and do what both runs say, but send no sweep to a card that is in the sweep order of either run, and make one successor only: it replaces every seat that either run says to replace"
                ),
            );
            lacks(&err(&o), "no shape");
        }
    }
    // (run what you print)
    let o = los_on(&[&n, &live], "ms1@2 --held @0");
    exit(&o, 0);
    one(&o, "sweep order: ");
}

#[test]
fn e160_at86_replaced_card_not_given() {
    let n = n();
    let live = s_(&n);
    let o = los_on(&[&live], "ms1@F --held @0");
    assert_ne!(o.status.code(), Some(0));
    holds(
        &err(&o),
        &format!(
            "or the hot device as `hot`; card {} replaced card {}, which is not given: F may be a seat's letter, or the hot seat's parent's, on it or on an older card of this set. Run this again with card {} and every older card of this set as well, each with `--card`",
            live.digest, n.digest, n.digest
        ),
    );
    let o = los_on(&[&live, &n], "ms1@F --held @0");
    holds(&err(&o), &format!("it is seat @2's on card {}, ", n.digest));
}

#[test]
fn e160_at86_letter_of_the_oldest_card() {
    // N, then S (@2 replaced by H), then a third card (@2 replaced by J).
    let n = n();
    let mid = s_(&n);
    let mut v = s(&[
        "--supersedes",
        &mid.value(),
        "--card",
        &n.value(),
        "--no-other-retired-cards",
        "--no-other-addenda",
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
    let live = create(&v);
    let o = los_on(&[&live], "ms1@F --held @0");
    holds(
        &err(&o),
        &format!(
            "F may be a seat's letter, or the hot seat's parent's, on it or on an older card of this set. Run this again with card {} and every older card of this set as well, each with `--card`",
            mid.digest
        ),
    );
    let o = los_on(&[&live, &mid, &n], "ms1@F --held @0");
    holds(
        &err(&o),
        &format!(
            "it is seat @2's on card {}, so coins there may still need it or be at risk from it: run this again with card {} first, naming it `ms1@2`,",
            n.digest, n.digest
        ),
    );
    let o = los_on(&[&n, &mid, &live], "ms1@2 --held @0");
    exit(&o, 0);
    one(&o, "sweep order: ");
}

#[test]
fn e160_at86_hot_seat_of_another_card() {
    // HS's hot seat @2 is a child of E, which fills no seat; its successor's
    // is a child of F.
    let hs = hs();
    let mut v = s(&[
        "--supersedes",
        &hs.value(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(s(&["--hot-child", "F:24", "--first-hot-child", "F"]));
    v.extend(s(&["--seeds", &words('F', NO_SEAT)]));
    v.extend(roles(&["alice=creator:B,D,F", "bob=heir:D"]));
    let live = create(&v);
    let x = letter_of(&child(&seed('E', NO_SEAT), 0));
    for (item, what, name) in [
        ("ms1@E".to_owned(), "the hot seat @2's parent's", "ms1@E"),
        (format!("ms1@{x}"), "the hot seat @2's child's", "hot"),
    ] {
        let o = los_on(&[&live, &hs], &format!("{item} --held @0"));
        assert_ne!(o.status.code(), Some(0));
        holds(
            &err(&o),
            &format!(
                "fills no seat of this card, but it is {what} on card {}, so coins there may still need it or be at risk from it: run this again with card {} first, naming it `{name}`,",
                hs.digest, hs.digest
            ),
        );
        // (run what you print)
        let o = los_on(&[&hs, &live], &format!("{name} --held @0"));
        exit(&o, 0);
        one(&o, "sweep order: ");
    }
}

#[test]
fn e160_at86_both_cards_seeds() {
    let n = n();
    let live = s_(&n);
    let o = los_on(&[&live, &n], "ms1@F ms1@H --held @0");
    assert_ne!(o.status.code(), Some(0));
    holds(
        &err(&o),
        &format!(
            "If you named anything that card {} does not have, make a second run with this card first, without `ms1@F`, and do what both runs say, but send no sweep to a card that is in the sweep order of either run, and make one successor only: it replaces every seat that either run says to replace",
            n.digest
        ),
    );
    // (run what you print) the letter form of a seat's own seed is refused
    // with its seat's name; both runs then take their own card's seats. The
    // run with the old card first cannot name H, so its successor alone
    // would keep it: one successor serves both runs.
    let old = los_on(&[&n, &live], "ms1@2 ms1@1 --held @0");
    exit(&old, 0);
    holds(&out(&old), "the ms1 plate of F");
    holds(&out(&old), "make a successor replacing seats @1");
    lacks(&out(&old), "make a successor replacing seats @1 and @2");
    let new = los_on(&[&live, &n], "ms1@2 ms1@1 --held @0");
    exit(&new, 0);
    holds(&out(&new), "the ms1 plate of H");
    holds(&out(&new), "make a successor replacing seats @1 and @2");
}

// ---- errata E161: missing seeds -------------------------------------------

#[test]
fn e161_missing_seed_shape_not_as_before() {
    let c = card(TWO_OF_TWO, false, &[]);
    let o = los_on(&[&c], "ms1@0 --destroyed signer@0 --held @1");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            "unless a missing copy of B is found, the seeds you have left can never spend shape 0 again: look for it now, and send nothing more to shape 0".to_owned(),
            "seat @0 (letter B): counted as missing: every plate of it and a signer holding it are named here as lost, stolen or destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not missing".to_owned(),
            "If you are certain no one has the ms1 plate of B: no plate or signer of B that `mr` knows of is left to make a new copy from: look for one, and until you have it send nothing more to a shape that uses B; if you find none, make a successor without B".to_owned(),
        ],
    );
    lacks(&out(&o), "every shape spends as before");
    holds(
        &out(&o),
        "seats @0 with every copy lost, stolen or destroyed",
    );
}

#[test]
fn e161_both_plain_is_missing_too() {
    let c = card(TWO_OF_TWO, false, &[]);
    let o = los_on(&[&c], "ms1@0 signer@0 --held @1");
    exit(&o, 0);
    one(&o, "seat @0 (letter B): counted as missing: ");
}

#[test]
fn e161_held_or_unnamed_carrier_is_not_missing() {
    let c = card(TWO_OF_TWO, false, &[]);
    // Held: a copy is at hand. One carrier named: the other may be at hand.
    for items in [
        "ms1@0 --destroyed signer@0 --held @0,@1",
        "ms1@0 --held @1",
        "@0 --held @1",
    ] {
        let o = los_on(&[&c], items);
        exit(&o, 0);
        lacks(&out(&o), "counted as missing");
    }
}

#[test]
fn e161_shape_that_opens_later() {
    // The seeds left open the shape from a height; with B it opens now.
    let c = card(
        "template wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1200000))))\nslots none\ndelta-blocks 52560",
        true,
        &[],
    );
    let o = los_on(&[&c], "ms1@0 --destroyed signer@0 --held @1,@2");
    exit(&o, 0);
    has_line(
        &out(&o),
        "unless a missing copy of B is found, shape 0: frozen until height 1,200,000, then spendable by F (its F path)",
    );
}

#[test]
fn e161_one_of_two_missing_copies_is_enough() {
    let c = card(TWO_OF_THREE, true, &[]);
    let o = los_on(&[&c], "ms1@0 signer@0 ms1@1 --destroyed signer@1 --held @2");
    exit(&o, 0);
    has_line(
        &out(&o),
        "unless a missing copy of B or C is found, the seeds you have left can never spend shape 0 again: look for them now, and send nothing more to shape 0",
    );
}

#[test]
fn e161_two_missing_copies_needed() {
    let c = card(TWO_OF_TWO, false, &[]);
    let o = los_on(
        &[&c],
        "ms1@0 signer@0 ms1@1 --destroyed signer@1 --held none",
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "unless missing copies of B and C are found, the seeds you have left can never spend shape 0 again: look for them now, and send nothing more to shape 0",
    );
}

#[test]
fn e161_one_seed_or_two_others() {
    // B alone, or C and F together, open the shape.
    let c = card("wsh(or_d(pk(@0),multi(2,@1,@2)))", true, &[]);
    let o = los_on(
        &[&c],
        "ms1@0 signer@0 ms1@1 signer@1 ms1@2 signer@2 --held none",
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "unless a missing copy of B is found or missing copies of C and F are found, the seeds you have left can never spend shape 0 again: look for them now, and send nothing more to shape 0",
    );
}

#[test]
fn e161_root_made_seed_may_have_a_plate() {
    let c = card(TWO_OF_TWO, false, &[]);
    let o = los_on(
        &[&c],
        "root --destroyed signer@0 --root-letters B --held @1",
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "seat @0 (letter B): counted as missing: its root plate and a signer holding it are named here as lost, stolen or destroyed, and `mr` cannot see whether a kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists B does); whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not missing",
    );
}

// ---- errata E162: the sweep command and the destination -------------------

#[test]
fn e162_sweep_now_command_runs() {
    let c = card(
        "template wsh(or_d(pk(@0),and_v(v:pk(@1),after(1200000))))\nslots none\ndelta-blocks 52560",
        false,
        &[],
    );
    let o = los_on(&[&c], "signer@0 --held @0");
    exit(&o, 0);
    let l = one(
        &o,
        "you can sweep shape 0 now with the seeds you hold, by its B path: sweep with `mr member ",
    );
    let m = h_run(&l, 0, 0, H, &[words('B', 0)], Some(&[c.plate(1)]));
    exit(&m, 0);
    h_has_trimmed(&m, "path @0: your seeds sign it; open now");
    h_compromised_member_run(&m);
}

#[test]
fn e162_with_others_command_runs() {
    let c = card(TWO_OF_THREE, true, &[]);
    let o = los_on(&[&c], "@0 --held @1");
    exit(&o, 0);
    has_line(
        &out(&o),
        "you cannot sweep shape 0 now with the seeds you hold. With F as well (from their holders or the estate), you can sweep it now by its 2 of {B, C, F} path.",
    );
    let l = one(&o, "to sweep shape 0 with them: run `mr member ");
    let m = h_run(
        &l,
        0,
        0,
        H,
        &[words('C', 1), words('F', 2)],
        Some(&[c.plate(0)]),
    );
    exit(&m, 0);
    h_has_trimmed_prefix(&m, "path 2 of @0, @1, @2: your seeds sign it; open now");
    h_compromised_member_run(&m);
}

#[test]
fn e162_with_others_command_without_seeds_runs() {
    let c = card(TWO_OF_THREE, true, &[]);
    let o = los_on(&[&c], "@0 --held none");
    exit(&o, 0);
    let l = one(&o, "to sweep shape 0 with them: run `mr member ");
    lacks(&l, "--seeds");
    lacks(&l, "THEIR_SEEDS");
    let plates = [c.plate(0), c.plate(1), c.plate(2)];
    let m = h_run(&l, 0, 0, H, &[], Some(&plates));
    exit(&m, 0);
    h_compromised_member_run(&m);
}

#[test]
fn e162_destination_after_the_sweep_order() {
    let n = n();
    let o = los_on(&[&n], "signer@0 --held @1");
    exit(&o, 0);
    let ls = out_lines(&o);
    let i = h_at_prefix(&o, "sweep order: ");
    assert_eq!(ls[i + 1], AT93);
    runs_the_page(&ls[i + 1]);
}

const AT93: &str = "send every sweep to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names, never to an address of a wallet in this sweep order or of a card with a shape in it";
