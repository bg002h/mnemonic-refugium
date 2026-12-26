//! Fold J slice J2's rows (`--seat-map` on a later card, the heir plate check, AT32): TRACE section "Fold J, slice
//! J2" (plan `design/PLAN_build_fold-j2.md` §4.3). One `#[test]` per row,
//! named as the row; every expected text is a literal copied from TRACE,
//! never built by the code under test.

#![allow(unused_imports)]

use crate::fj1_common::*;
use crate::fj2_common::*;

#[test]
fn fj2_heir_check_two_seats() {
    // TRACE: RJ3H, `root_fixtures::j3()` on testnet with `--role
    // bob=heir:D,G` in place of `--role bob=heir:D --role carol=heir:G`
    // (Bob's seeds D at @3 and G at @6, root children whose words RJ3H
    // prints): exit 0; kit bob lists both ms1 plates and the mk1 plates of
    // seats @0, @1, @2, @4, @5; its closing checklist holds, once and right
    // after the words prefix, exactly the heir plate check with `--seeds
    // "BOB_PLATES"`; (run what you print) BOB_PLATES the ms1 plates of D and
    // G, comma-separated in one value: exit 0, seed 1 → seat @3 and seed 2
    // → seat @6; one value each: exit 0, the same; D's plate alone (the old
    // line's fill): exit 1, seat @6 named.
    let mut j = crate::root_fixtures::j3();
    j.roles = s(&["alice=creator:B,C,D,E,F,G,H", "bob=heir:D,G"]);
    j.keys_from_children(NET, "");
    let args = j.create_args("testnet", true);
    let o = crate::m13a_common::run_with_stdin(&args, &j.stdin(&[""]));
    let m = made_from(&args, &o);
    let kit = m.kit("bob");
    for want in [
        "  ms1 plates: seed D, seed G",
        "  mk1 plates: seats @0, @1, @2, @4, @5",
    ] {
        assert!(kit.contains(&want.to_owned()), "{}", kit.join("\n"));
    }
    let line = format!(
        "before sealing bob's bag: `mr verify MR1_CARD --network testnet --set-id {} --seeds - --keys \"BOB_BAG_MK1_PLATE_1\" \"BOB_BAG_MK1_PLATE_2\"`, BOB_PLATES, typed at its seeds prompt, that bag's ms1 plates, one seed per line, and BOB_BAG_MK1_PLATE_1, BOB_BAG_MK1_PLATE_2 and so on that bag's mk1 plates, one quoted value each",
        m.set_id
    );
    let close = checklist_of(&m.stdout);
    let at = close
        .iter()
        .position(|l| *l == line)
        .unwrap_or_else(|| panic!("no {line:?} in:\n{}", close.join("\n")));
    assert_eq!(
        close[at - 1],
        "on the offline computer, in the shell you started with history off (bash or zsh: `unset HISTFILE` first; fish: `fish --private`), never on your everyday computer: this line types seeds' words"
    );
    assert_eq!(
        m.stdout.matches("before sealing bob's bag:").count(),
        1,
        "{}",
        m.stdout
    );
    let ms1_plate = |l: char| {
        let head = format!("kit bob, ms1 plate of {l}: engrave this ms1 string:");
        m.stderr
            .lines()
            .find_map(|x| {
                x.split_once(head.as_str())
                    .map(|(_, p)| p.trim().to_owned())
            })
            .unwrap_or_else(|| panic!("no {head:?} in:\n{}", m.stderr))
    };
    let (d, g) = (ms1_plate('D'), ms1_plate('G'));
    let mk1: Vec<String> = [0u8, 1, 2, 4, 5].iter().map(|i| m.plate(*i)).collect();
    let fills = |seeds: Vec<String>| {
        heir_check_command(
            &line,
            &[
                ("MR1_CARD", m.strings.clone()),
                ("BOB_PLATES", seeds),
                ("BOB_BAG_MK1_PLATE_1", mk1[..1].to_vec()),
                ("BOB_BAG_MK1_PLATE_2", mk1[1..].to_vec()),
            ],
        )
    };
    for seeds in [vec![format!("{d},{g}")], vec![d.clone(), g.clone()]] {
        let o = run(&fills(seeds));
        exit(&o, 0);
        let so = out(&o);
        for want in ["seed 1 → seat @3", "seed 2 → seat @6"] {
            assert!(so.lines().any(|l| l.starts_with(want)), "{so}");
        }
    }
    let o = run(&fills(vec![d]));
    exit(&o, 2);
    assert!(
        err(&o).contains("mr: seat @6, letter G: no seed and no plate given"),
        "{}",
        err(&o)
    );
}

#[test]
fn fj2_seat_map_later_card_accepted() {
    // TRACE: J1's S command with `--seat-map B,C,H`, and J1's A command with
    // `--seat-map B,C,F,G`: each exit 0, the same card strings as S and A.
    let n = n();
    let s_card = s_(&n);
    let with_map = create(&s_args(
        &n,
        &s(&["--no-other-addenda"]),
        "bob=heir:C",
        &["--seat-map", "B,C,H"],
    ));
    assert_eq!(
        with_map.strings, s_card.strings,
        "S with `--seat-map B,C,H`"
    );
    let a_card = a(&n);
    let with_map = create(&a_args(&n, &["--seat-map", "B,C,F,G"]));
    assert_eq!(
        with_map.strings, a_card.strings,
        "A with `--seat-map B,C,F,G`"
    );
}

#[test]
fn fj2_seat_map_kept_seat_refused() {
    // TRACE: J1's S command with `--seat-map B,K,H`: exit 1, stderr exactly
    // the kept-seat refusal for item 2, seat @1, K and C; J1's A command with
    // `--seat-map B,C,K,G`: the same text for item 3, seat @2, K and F.
    let n = n();
    let o = create_output(&s_args(
        &n,
        &s(&["--no-other-addenda"]),
        "bob=heir:C",
        &["--seat-map", "B,K,H"],
    ));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: `--seat-map`: item 2 gives seat @1 letter K, but this set's cards give it C and this run does not replace it: give C there (only a `--replace` seat takes a new letter)".to_owned()],
    );
    lacks(&out(&o), "card digest:");
    let o = create_output(&a_args(&n, &["--seat-map", "B,C,K,G"]));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: `--seat-map`: item 3 gives seat @2 letter K, but this set's cards give it F and this run does not replace it: give F there (only a `--replace` seat takes a new letter)".to_owned()],
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj2_seat_map_hot_on_addendum() {
    // TRACE: an addendum of J1's HN (`--addendum-to HN --no-other-addenda`,
    // J1's A.shapes, `--word1 @3=G1 --keys @0=B0r0 @3=G3r0`, roles as HN with
    // `dan=cosigner:G`) with `--seat-map B,D,hot,G`: exit 2, today's `hot`
    // refusal; with `--seat-map B,D,X0,G` (X0 the hot child's letter): exit 0.
    let hn = hn();
    let o = create_output(&ah_args(&hn, &["--seat-map", "B,D,hot,G"]));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: `--seat-map`: item 3 is `hot`, but that seat is not this run's hot seat",
    );
    lacks(&out(&o), "card digest:");
    let (_, _, _, x0) = hot_entry(&hn).expect("HN's hot entry");
    let map = format!("B,D,{},G", mr_codec::header::letter_char(x0));
    let o = create_output(&ah_args(&hn, &["--seat-map", &map]));
    exit(&o, 0);
}

#[test]
fn fj2_heir_check_new_root_successor() {
    // TRACE: RBR (gina=heir:F at @3, a new root's child whose words RBR
    // prints): exit 0; its closing checklist holds, after the words prefix
    // and followed by the heir-plate re-run branch, exactly today's heir plate
    // check with `--card <RB's strings>`, and stdout holds that line once
    // (none after AT14); (run what you print) with MR1_CARD RBR's strings,
    // GINA_PLATES FX4.F's ms1 plate and GINA_BAG_MK1_PLATE_1,
    // GINA_BAG_MK1_PLATE_2 and so on the plates RBR's kit sheet lists for
    // gina's kit, one quoted value each (J2-PLAN-OPEN Q2 = B): exit 0.
    let rb = rb();
    let rbr = rbr(&rb);
    let line = format!(
        "before sealing gina's bag: `mr verify MR1_CARD --network testnet --set-id {} --seeds - --keys \"GINA_BAG_MK1_PLATE_1\" \"GINA_BAG_MK1_PLATE_2\" --card {}`, GINA_PLATES, typed at its seeds prompt, that bag's ms1 plates, one seed per line, and GINA_BAG_MK1_PLATE_1, GINA_BAG_MK1_PLATE_2 and so on that bag's mk1 plates, one quoted value each. Give the mk1 plate of each new seat that this card's kit sheet lists as well, your own seat's too, and no record of a seat whose plate you give: the older plates name the older card",
        rbr.set_id,
        printed_value(&rb)
    );
    let close = checklist_of(&rbr.stdout);
    let at = close
        .iter()
        .position(|l| *l == line)
        .unwrap_or_else(|| panic!("no {line:?} in:\n{}", close.join("\n")));
    assert_eq!(
        close[at - 1],
        "on the offline computer, in the shell you started with history off (bash or zsh: `unset HISTFILE` first; fish: `fish --private`), never on your everyday computer: this line types seeds' words"
    );
    assert_eq!(
        close[at + 1],
        "if `create`'s print for kit gina is gone, or this check fails: keep the paper root and destroy nothing yet; see \"When a day-0 check fails\" in `mr --help`"
    );
    assert_eq!(
        rbr.stdout.matches("before sealing gina's bag:").count(),
        1,
        "{}",
        rbr.stdout
    );
    // Gina's kit's plates, as RBR's kit sheet lists them: RBR's seats @0,
    // @1, @2, and (a kit new to this set) RB's seats @0, @1, @2 at round 0.
    let kit = rbr.kit("gina");
    assert!(
        kit.contains(&"  mk1 plates: seats @0, @1, @2".to_owned()),
        "{}",
        kit.join("\n")
    );
    assert!(
        kit.contains(&"  if this kit is new to this set: mk1 plates: seat @0 (letter B, round 0), seat @1 (letter C, round 0), seat @2 (letter D, round 0)".to_owned()),
        "{}",
        kit.join("\n")
    );
    let mut plates: Vec<String> = (0..3).map(|i| rbr.plate(i)).collect();
    for (i, r) in [
        (0u8, fxrec(FX_5, 'B', 0, 0)),
        (1, rec('C', 1, 0)),
        (2, rec('D', 2, 0)),
    ] {
        let l = line_with_prefix(
            &rbr,
            &format!("if new to this set, mk1 plate for seat @{i} "),
        );
        plates.push(plate_of(&mk_cmd_of(&l).replace("XPUB", &xpub_of(&r))));
    }
    let plate = ms1(&fx(FX_4, 'F'));
    has_line(
        &rbr.stderr,
        &format!("kit gina, ms1 plate of F: engrave this ms1 string: {plate}"),
    );
    let verify = fill(
        &span_args(&line, "mr verify MR1_CARD"),
        &[
            ("MR1_CARD", rbr.strings.clone()),
            ("GINA_PLATES", vec![plate]),
            ("GINA_BAG_MK1_PLATE_1", plates[..1].to_vec()),
            ("GINA_BAG_MK1_PLATE_2", plates[1..].to_vec()),
        ],
    );
    let o = run(&verify);
    exit(&o, 0);
}

#[test]
fn fj2_at32_last_line() {
    // TRACE: J1's A and RA: exit 0, the last line of stdout is exactly AT32;
    // J1's S: no such line.
    let at32 = "next: put this card in every kit; see `mr procedure adding-a-person-addendum`";
    let n = n();
    let rn = rn();
    for (name, m) in [("A", a(&n)), ("RA", ra(&rn))] {
        assert_eq!(
            m.lines().last().map(String::as_str),
            Some(at32),
            "{name}'s last line:\n{}",
            m.stdout
        );
    }
    let s1 = s_(&n);
    assert!(
        !s1.lines().iter().any(|l| l == at32),
        "S: no AT32:\n{}",
        s1.stdout
    );
}

#[test]
fn fj2_heir_check_successor() {
    // TRACE: RS: right after AT14, exactly the heir plate check for bob with
    // `--set-id <idRS>` and `--card <RN's strings>`; run with MR1_CARD RS's
    // strings, BOB_PLATES `<H ms1>`, BOB_BAG_MK1_PLATE_1 FX1.B's @0 plate of RN
    // (Bob's bag from RN, one plate) and BOB_BAG_MK1_PLATE_2 left out: exit 0.
    let rn = rn();
    let rs = rs(&rn);
    let at14 = format!("old set {}, replaced by {}", rn.set_id, rs.digest);
    let line = line_after_prefix(&rs, &at14);
    assert_eq!(
        line,
        heir_check_text(
            "bob",
            "BOB",
            &rs.set_id,
            &format!("--card {}", printed_value(&rn))
        )
    );
    let bag = |first: String, more: Vec<String>| {
        run(&heir_check_command(
            &line,
            &[
                ("MR1_CARD", rs.strings.clone()),
                ("BOB_PLATES", vec![ms1(&seed('H', 1))]),
                ("BOB_BAG_MK1_PLATE_1", vec![first]),
                ("BOB_BAG_MK1_PLATE_2", more),
            ],
        ))
    };
    let go = |plate: String| bag(plate, Vec::new());
    // As the line asks: the bag's plate of RN, and the one RS's kit sheet
    // lists for bob's own new seat.
    let kit = rs.kit("bob");
    assert!(kit.iter().any(|l| l == "  mk1 plates: seat @1"), "{kit:?}");
    exit(&bag(rn.plate(0), vec![rs.plate(1)]), 0);
    // Without it, the bag's plate names RN's wallet alone, and H's key is
    // new: refused.
    let o = go(rn.plate(0));
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: key plates of another wallet may be among these: ",
    );
    exit(&go(untied_of(&rn.plate(0))), 0);
}

#[test]
fn fj2_heir_check_addendum() {
    // TRACE: J1's A with `--role dan=heir:G`: exit 0, the heir plate check
    // for dan (`--set-id <idA'>`, `--card <N's strings>`) right after the
    // order of an addition; run with DAN_PLATES G's ms1 plate and
    // DAN_BAG_MK1_PLATE_1, DAN_BAG_MK1_PLATE_2 and so on the plates that
    // addendum's kit sheet lists for dan's kit, one quoted value each
    // (J2-PLAN-OPEN Q2 = B): exit 0. J1's S with `--word1 @2=F1`, `@2=F2r1` and `--role
    // carol=heir:F` (S's `--replace @2` kept, a privacy replacement; FOLLOWUPS
    // `mr-fold-j2-build` r3 I3's fix text): exit 0, AT77's privacy form for
    // @2, no line beginning "before sealing".
    let n = n();
    let ad = create(&swap(a_args(&n, &[]), "dan=cosigner:G", "dan=heir:G"));
    let line = line_after_prefix(&ad, "3. Only then take addresses from this addendum");
    assert_eq!(
        line,
        heir_check_text(
            "dan",
            "DAN",
            &ad.set_id,
            &format!("--card {}", printed_value(&n))
        )
    );
    // Dan's kit sheet: the plate of his own new seat; new to this set, seats
    // @0, @1, @2.
    let kit = ad.kit("dan");
    assert!(kit.iter().any(|l| l == "  mk1 plates: seat @3"), "{kit:?}");
    assert!(
        kit.iter().any(|l| l
            == "  if this kit is new to this set: mk1 plates: seat @0 (letter B, round 0), seat @1 (letter C, round 0), seat @2 (letter F, round 0)"),
        "{kit:?}"
    );
    let plates: Vec<String> = [('B', 0u8), ('C', 1), ('F', 2)]
        .iter()
        .map(|&(l, i)| {
            plate_minted(
                &ad,
                &format!("if new to this set, mk1 plate for seat @{i} (letter {l}, round 0):"),
                Some(&rec(l, i, 0)),
            )
        })
        .chain([ad.plate(3)])
        .collect();
    let cmd = heir_check_command(
        &line,
        &[
            ("MR1_CARD", ad.strings.clone()),
            ("DAN_PLATES", vec![ms1(&seed('G', 3))]),
            ("DAN_BAG_MK1_PLATE_1", plates[..1].to_vec()),
            ("DAN_BAG_MK1_PLATE_2", plates[1..].to_vec()),
        ],
    );
    let o = run(&cmd);
    exit(&o, 0);
    let args = s_args(&n, &s(&["--no-other-addenda"]), "bob=heir:C", &[]);
    let args = swap(
        args,
        &format!("@2={}", word1('H', 2)),
        &format!("@2={}", word1('F', 2)),
    );
    let args = swap(args, &key('H', 2, 1), &key('F', 2, 1));
    let args = swap(args, "carol=cosigner:H", "carol=heir:F");
    let o = create_output(&args);
    exit(&o, 0);
    has_line(
        &out(&o),
        "seat @2: letter F kept, round 1: a new key from the same seed (privacy replacement)",
    );
    assert!(
        !out(&o).lines().any(|l| l.starts_with("before sealing")),
        "no heir plate check:\n{}",
        out(&o)
    );
}

#[test]
fn fj2_heir_check_room_successor_added_seat() {
    // TRACE: `fj2_at18_slots_runs`'s run of AN0's AT18 command with `--role
    // dan=heir:G` in place of `dan=cosigner:G`: exit 0; right after AT14,
    // exactly the heir plate check for dan (`--set-id <id>` the successor's,
    // `--card <N0's strings>`); run with MR1_CARD the successor's strings,
    // DAN_PLATES G's ms1 plate and DAN_BAG_MK1_PLATE_1, DAN_BAG_MK1_PLATE_2
    // and so on the plates the successor's kit sheet lists for dan's kit,
    // one quoted value each (J2-PLAN-OPEN Q2 = B): exit 0.
    let n0 = n0();
    let o = run_create(&an0_args(&n0, &[]), crate::fj1_common::DEVICE);
    exit(&o, 2);
    let line = stderr_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("Then run `mr create --supersedes"))
        .unwrap_or_else(|| panic!("AT18's line 4:\n{}", all(&o)));
    let mut cmd = shell_words(&backticked(&line, "mr create"));
    assert_eq!(cmd.remove(0), "mr", "{line}");
    let file = shapes(&[N_BLOCKS[0], N_BLOCKS[1], "wsh(multi(2,@0,@3))"]);
    let mut cmd = fill(
        &cmd,
        &[
            ("@3=KEY", vec![key('G', 3, 0)]),
            ("@3=WORD1", vec![format!("@3={}", word1('G', 3))]),
            ("<file>", vec![file]),
            ("…", Vec::new()),
        ],
    );
    cmd.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
        "dan=heir:G",
    ]));
    cmd.push("--keys".to_owned());
    cmd.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    cmd.push("--hot-cold-seed".to_owned());
    assert_eq!(cmd[0], "create", "{line}");
    let succ = create_in(&cmd[1..], crate::fj1_common::DEVICE);
    let at14 = format!("old set {}, replaced by {}", n0.set_id, succ.digest);
    let heir = line_after_prefix(&succ, &at14);
    assert_eq!(
        heir,
        heir_check_text(
            "dan",
            "DAN",
            &succ.set_id,
            &format!("--card {}", printed_value(&n0))
        )
    );
    // Dan's kit sheet: the mk1 plates of seats @0, @1 and @2 (round 1), and,
    // new to this set, N0's at round 0.
    let kit = succ.kit("dan");
    assert!(
        kit.iter().any(|l| l == "  mk1 plates: seats @0, @1, @2"),
        "{kit:?}"
    );
    assert!(
        kit.iter().any(|l| l
            == "  if this kit is new to this set: mk1 plates: seat @0 (letter B, round 0), seat @1 (letter C, round 0), seat @2 (letter F, round 0)"),
        "{kit:?}"
    );
    let mut plates: Vec<String> = (0..3).map(|i| succ.plate(i)).collect();
    for (l, i) in [('B', 0u8), ('C', 1), ('F', 2)] {
        plates.push(plate_minted(
            &succ,
            &format!("if new to this set, mk1 plate for seat @{i} (letter {l}, round 0):"),
            Some(&rec(l, i, 0)),
        ));
    }
    let v = heir_check_command(
        &heir,
        &[
            ("MR1_CARD", succ.strings.clone()),
            ("DAN_PLATES", vec![ms1(&seed('G', 3))]),
            ("DAN_BAG_MK1_PLATE_1", plates[..1].to_vec()),
            ("DAN_BAG_MK1_PLATE_2", plates[1..].to_vec()),
        ],
    );
    let o = run(&v);
    exit(&o, 0);
}
