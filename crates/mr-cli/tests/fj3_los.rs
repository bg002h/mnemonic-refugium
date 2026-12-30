//! Fold J slice J3 rows (TRACE section "Fold J, slice J3"; plan
//! `design/PLAN_build_fold-j3.md` §4.3).

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

// ---- section V's rows: the verb, its flags and its checks -----------------

#[test]
fn fj3_flag_verb_listed() {
    let help = mr_help();
    let ls: Vec<&str> = help.lines().collect();
    let at = |verb: &str| {
        ls.iter()
            .position(|l| l.split_whitespace().next() == Some(verb))
            .unwrap_or_else(|| panic!("no verb line {verb:?} in:\n{help}"))
    };
    let (child, los_at, procedure, help_at) = (
        at("child"),
        at("lost-or-stolen"),
        at("procedure"),
        at("help"),
    );
    // Plan step V, decision V-D1: right after `child`, before `procedure`.
    assert_eq!(
        los_at,
        child + 1,
        "lost-or-stolen right after child:\n{help}"
    );
    assert_eq!(procedure, los_at + 1, "procedure right after it:\n{help}");
    assert!(procedure < help_at, "before help:\n{help}");
    let about = ls[los_at]
        .trim_start()
        .strip_prefix("lost-or-stolen")
        .expect("the verb")
        .trim_start();
    assert_eq!(
        about,
        "Say what to do when a plate, signer, card or root plate is lost, stolen or destroyed, from the cards alone"
    );
    let o = run(&s(&["lost-or-stolen", "--help"]));
    exit(&o, 0);
    let t = out(&o);
    for flag in [
        "--card <mr1>",
        "--destroyed <ITEM>",
        "--root-letters <[N:]L,…>",
        "--sibling <mr1>",
        "--held <seats>...",
        "--height <H>",
        "--time <T>",
        "--network <NETWORK>",
    ] {
        assert!(
            t.lines().any(|l| l.trim_start().starts_with(flag)),
            "no {flag:?} in:\n{t}"
        );
    }
}

#[test]
fn fj3_flag_height_time_required() {
    let n = n();
    let mut v = n.strings.clone();
    v.extend(s(&[
        "ms1@2",
        "--held",
        "@0",
        "--network",
        "testnet",
        "--time",
    ]));
    v.push(T.to_string());
    let o = los_raw(&v);
    exit(&o, 64);
    let e = err(&o);
    has_line(
        &e,
        "error: the following required arguments were not provided:",
    );
    has_line(&e, "  --height <H>");
    lacks(&e, "  --time <T>\n");
    assert!(out(&o).is_empty(), "stdout:\n{}", out(&o));
}

#[test]
fn fj3_flag_time_required() {
    let n = n();
    let mut v = n.strings.clone();
    v.extend(s(&[
        "ms1@2",
        "--held",
        "@0",
        "--network",
        "testnet",
        "--height",
    ]));
    v.push(H.to_string());
    let o = los_raw(&v);
    exit(&o, 64);
    let e = err(&o);
    has_line(
        &e,
        "error: the following required arguments were not provided:",
    );
    has_line(&e, "  --time <T>");
    lacks(&e, "  --height <H>\n");
    assert!(out(&o).is_empty(), "stdout:\n{}", out(&o));
}

#[test]
fn fj3_flag_no_accept_tip() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0 --accept-tip");
    exit(&o, 64);
    has_line(&err(&o), "error: unexpected argument '--accept-tip' found");
    assert!(out(&o).is_empty(), "stdout:\n{}", out(&o));
}

#[test]
fn fj3_flag_tip_line_no_check() {
    let n = n();
    let mut v = n.strings.clone();
    v.extend(s(&[
        "ms1@2",
        "--held",
        "@0",
        "--network",
        "testnet",
        "--height",
        "600000000",
        "--time",
    ]));
    v.push(T.to_string());
    let o = los_raw(&v);
    exit(&o, 0);
    assert_eq!(
        out_lines(&o).first().map(String::as_str),
        Some(format!("tip = 600,000,000, ≈ {DATE}; this must be the current tip").as_str()),
        "stdout:\n{}",
        out(&o)
    );
    lacks(&err(&o), "mr: ");
}

#[test]
fn fj3_flag_root_letters_values() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0 --root-letters B,Q");
    exit(&o, 2);
    holds(
        &err(&o),
        "error: invalid value for '--root-letters <[N:]L,…>'",
    );
    holds(&err(&o), "give root letters B to P, comma-separated");
    assert!(out(&o).is_empty(), "stdout:\n{}", out(&o));
    let o = los_on(&[&n], "ms1@2 --held @0 --root-letters b,c,c");
    exit(&o, 0);
    lacks(&err(&o), "mr: ");
}

#[test]
fn fj3_flag_held_destroyed_need_value() {
    let n = n();
    let mut v = n.strings.clone();
    v.extend(s(&["ms1@2", "--network", "testnet"]));
    v.extend(crate::root_fixtures::tip_args("testnet"));
    v.push("--held".to_owned());
    let o = los_raw(&v);
    exit(&o, 64);
    has_line(
        &err(&o),
        "error: a value is required for '--held <seats>...' but none was supplied",
    );
    let mut v = n.strings.clone();
    v.extend(s(&["ms1@2", "--held", "@0", "--network", "testnet"]));
    v.extend(crate::root_fixtures::tip_args("testnet"));
    v.push("--destroyed".to_owned());
    let o = los_raw(&v);
    exit(&o, 64);
    has_line(
        &err(&o),
        "error: a value is required for '--destroyed <ITEM>' but none was supplied",
    );
    assert!(out(&o).is_empty(), "stdout:\n{}", out(&o));
}

#[test]
fn fj3_flag_card_one_value() {
    let n = n();
    let a1 = a(&n);
    let ax = ax(&n);
    let mut v = n.strings.clone();
    v.extend(s(&["ms1@2", "--held", "@0", "--card"]));
    v.push(a1.value());
    v.push(ax.value());
    let o = los(&v);
    exit(&o, 2);
    holds(&err(&o), "mr: card 1: string ");
    holds(&err(&o), "is a single-string card, not a chunk");
    assert!(out(&o).is_empty(), "stdout:\n{}", out(&o));
    exit(&los_on(&[&n, &a1, &ax], "ms1@2 --held @0"), 0);
}

#[test]
fn fj3_refuse_no_card() {
    let o = los(&s(&["ms1@2", "--held", "@0"]));
    v_refused(
        &o,
        2,
        "give the card's strings: `mr lost-or-stolen MR1_CARD … ITEM …`, with every other card of this set as `--card`",
    );
}

#[test]
fn fj3_refuse_bad_item() {
    let n = n();
    // The value is named by its position, never quoted (§7's output
    // allowlist, E47; bug hunt 2026-11-25 refugium#1).
    let text = |v: &str| {
        format!(
            "{v} (not echoed) is not an item: name `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card` or `journal` (<i> a seat number, as `@2`), or the hot seat's parent by its letter as `@<L>`, `ms1@<L>` or `signer@<L>`"
        )
    };
    let o = los_on(&[&n], "stolen --held @0");
    v_refused(&o, 2, &text("`ITEM` value 1"));
    lacks(&err(&o), "`stolen`");
    let o = los_on(&[&n], "--destroyed SIGNER@1 --held @0");
    v_refused(&o, 2, &text("`--destroyed` value 1"));
    lacks(&err(&o), "SIGNER@1");
}

#[test]
fn fj3_refuse_at35() {
    let n = n();
    v_refused(
        &los_on(&[&n], "--destroyed @1 --held @0"),
        2,
        "`--destroyed @1`: name what was destroyed: `ms1@1` (its seed plate) or `signer@1` (a signer holding it); seat @1 lives on while any plate or signer of it survives",
    );
    let hs = hs();
    v_refused(
        &los_on(&[&hs], "--destroyed @E --held @0"),
        2,
        "`--destroyed @E`: name what was destroyed: `ms1@E` (its seed plate) or `signer@E` (a signer holding it); seed E lives on while any plate or signer of it survives",
    );
}

#[test]
fn fj3_refuse_no_item() {
    let n = n();
    v_refused(
        &los_on(&[&n], "--held @0"),
        2,
        "name what is lost, stolen, compromised or destroyed: one or more of `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card`, `journal`, plain, or with `--destroyed` only if you know it was destroyed",
    );
}

#[test]
fn fj3_refuse_held_value() {
    let n = n();
    v_refused(
        &los_on(&[&n], "ms1@2 --held 0,2"),
        2,
        "`--held` value 1 (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it",
    );
}

#[test]
fn fj3_held_takes_item() {
    let n = n();
    let o = los_on(&[&n], "--held @0 ms1@2");
    v_refused(
        &o,
        2,
        "`--held` value 2 (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it",
    );
    lacks(&err(&o), "name what is lost");
    let mut v = s(&["ms1@2", "--held", "@0"]);
    v.extend(n.strings.iter().cloned());
    let o = los(&v);
    v_refused(
        &o,
        2,
        "`--held` value 2 (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it",
    );
    for x in &n.strings {
        lacks(&err(&o), x);
    }
}

#[test]
fn fj3_held_none_alone() {
    let n = n();
    let text = "`--held none` names no seat: give it alone, or only the seats you hold";
    v_refused(&los_on(&[&n], "ms1@2 --held none @0"), 2, text);
    v_refused(&los_on(&[&n], "ms1@2 --held none none"), 2, text);
}

#[test]
fn fj3_held_repeated_merges() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0 --held @1");
    exit(&o, 0);
    has_line(&out(&o), "you hold seats @0 and @1");
    let values = los_on(&[&n], "ms1@2 --held @0 @1");
    exit(&values, 0);
    assert_eq!(out(&o), out(&values), "stdout as fj3_held_values's run");
    v_refused(
        &los_on(&[&n], "ms1@2 --held none --held @0"),
        2,
        "`--held none` names no seat: give it alone, or only the seats you hold",
    );
}

#[test]
fn fj3_refuse_at33() {
    let n = n();
    v_refused(
        &los_on(&[&n], "ms1@2"),
        64,
        "say which seats' seeds you hold now, as a plate or on a signer of yours: `--held @<i>,@<j>` (this card's seats: @0 letter B, @1 letter C and @2 letter F), or `--held none`",
    );
    let hn = hn();
    v_refused(
        &los_on(&[&hn], "ms1@2"),
        64,
        "say which seats' seeds you hold now, as a plate or on a signer of yours: `--held @<i>,@<j>` (this card's seats: @0 letter B, @1 letter D and @2 hot (its device, its own ms1 plate, or its parent seed)), or `--held none`",
    );
    exit(&los_on(&[&n], "ms1@2 --held @0"), 0);
}

#[test]
fn fj3_refuse_at34() {
    let rn = rn();
    let text = "`root` needs `--root-letters`: give the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, as `--root-letters B,C,D` for one root), or copy them from the journal's setup page; without them `mr` cannot tell which seats the root made";
    v_refused(&los_on(&[&rn], "root --held @0"), 64, text);
    v_refused(&los_on(&[&rn], "--destroyed root --held @0"), 64, text);
    exit(&los_on(&[&rn], "root --held @0 --root-letters B,D"), 0);
    exit(
        &los_on(&[&rn], "--destroyed root --held @0 --root-letters B,D"),
        0,
    );
}

#[test]
fn fj3_refuse_not_linked() {
    let n = n();
    let x = x();
    v_refused(
        &los_on(&[&n, &x], "ms1@2 --held @0"),
        2,
        &format!(
            "card {} names no card given: it is not a later card of this set; ask the sender",
            n.digest
        ),
    );
}

#[test]
fn fj3_chain_warnings() {
    let n = n();
    let a1 = a(&n);
    let ax = ax(&n);
    let o = los_on(&[&n, &a1, &ax], "ms1@2 --held @0");
    exit(&o, 0);
    let want = format!(
        "warning: σ_base 2 of card {} is not the chain's next slot 3: its slots overlap card {}'s: ",
        ax.digest, a1.digest
    );
    assert!(
        err_lines(&o).iter().any(|l| l.starts_with(&want)),
        "no line starting {want:?} in:\n{}",
        err(&o)
    );
    assert!(
        out_lines(&o)
            .first()
            .is_some_and(|l| l.starts_with("tip = ")),
        "the triage on stdout:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_refuse_seat_out_of_range() {
    let n = n();
    v_refused(
        &los_on(&[&n], "ms1@5 --held @0"),
        2,
        &format!(
            "`ms1@5`: card {} has no seat @5; its seats are @0, @1 and @2",
            n.digest
        ),
    );
    v_refused(
        &los_on(&[&n], "ms1@2 --held @0,@7"),
        2,
        &format!(
            "`@7`: card {} has no seat @7; its seats are @0, @1 and @2",
            n.digest
        ),
    );
    // J3-PLAN-OPEN Q2, B: an `mk1@<i>` item, plain and with `--destroyed`.
    for items in ["mk1@7 --held @0", "--destroyed mk1@7 --held @0"] {
        v_refused(
            &los_on(&[&n], items),
            2,
            &format!(
                "`mk1@7`: card {} has no seat @7; its seats are @0, @1 and @2",
                n.digest
            ),
        );
    }
}

#[test]
fn fj3_refuse_at79() {
    let text = "`hot`: this card has no hot seat; name the signer by the seat whose seed it held, as `signer@<i>`";
    let n = n();
    v_refused(&los_on(&[&n], "hot --held @0"), 2, text);
    v_refused(&los_on(&[&n], "--destroyed hot --held @0"), 2, text);
    let a1 = a(&n);
    v_refused(&los_on(&[&a1, &n], "hot --held @0"), 2, text);
}

#[test]
fn fj3_refuse_hot_seat_item() {
    let hn = hn();
    let text = |item: &str| {
        format!(
            "`{item}`: seat @2 is the hot seat: name the hot device, any device or backup synced with it, or the hot child's own ms1 plate as `hot`, and its parent seed by its parent's carriers"
        )
    };
    v_refused(&los_on(&[&hn], "signer@2 --held @0"), 2, &text("signer@2"));
    v_refused(
        &los_on(&[&hn], "--destroyed ms1@2 --held @0"),
        2,
        &text("ms1@2"),
    );
    exit(&los_on(&[&hn], "mk1@2 --held @0"), 0);
}

#[test]
fn fj3_refuse_at86() {
    let n = n();
    v_refused(
        &los_on(&[&n], "@K --held @0"),
        2,
        "`@K`: letter K fills no seat of this card and is not the hot seat's parent; name a seat as `@<i>`, `ms1@<i>` or `signer@<i>`, or the hot device as `hot`",
    );
    v_refused(
        &los_on(&[&n], "@B --held @0"),
        2,
        "`@B`: letter B is seat @0's: name it as `@0`, `ms1@0` or `signer@0`",
    );
    let hn = hn();
    v_refused(
        &los_on(&[&hn], "signer@B --held @1"),
        2,
        "`signer@B`: letter B is seat @0's: name it as `@0`, `ms1@0` or `signer@0`",
    );
    let (x0, _, _) = hot_letters();
    v_refused(
        &los_on(&[&hn], &format!("ms1@{x0} --held @0")),
        2,
        &format!(
            "`ms1@{x0}`: letter {x0} is the hot seat @2's child: name the hot device, or any device or backup synced with it, as `hot`"
        ),
    );
    let hs = hs();
    exit(&los_on(&[&hs], "signer@E --held @0"), 0);
}

#[test]
fn fj3_refuse_at87() {
    let rn = rn();
    v_refused(
        &los_on(&[&rn], "root --root-letters B,K --held @0"),
        2,
        "`--root-letters`: letter K fills no seat of the cards given (their letters: B and D); copy the values again (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed), or from the journal's setup page; if K is in them, give every card of this set with `--card`, retired cards included",
    );
    let hs = hs();
    let (_, _, y0) = hot_letters();
    v_refused(
        &los_on(&[&hs], "hot --root-letters E --held @0"),
        2,
        &format!(
            "`--root-letters`: letter E fills no seat of the cards given (their letters: B, D and {y0}); copy the values again (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed), or from the journal's setup page; if E is in them, give every card of this set with `--card`, retired cards included"
        ),
    );
}

#[test]
fn fj3_out_at36() {
    let at36 = "this verdict covers only the cards given; this set may have addenda: give every card with `--card`";
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    assert_eq!(
        out_lines(&o).get(1).map(String::as_str),
        Some(at36),
        "stdout:\n{}",
        out(&o)
    );
    lacks(&text(&o), "slots of room are free");
    let n0 = n0();
    let o = los_on(&[&n0], "ms1@2 --held @0");
    exit(&o, 0);
    lacks(&out(&o), at36);
    lacks(&text(&o), "slots of room are free");
}

#[test]
fn fj3_out_at37() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0,@1");
    exit(&o, 0);
    has_line(&out(&o), "you hold seats @0 and @1");
    let o = los_on(&[&n], "ms1@2 --held none");
    exit(&o, 0);
    has_line(&out(&o), "you hold no seat of this card");
}

#[test]
fn fj3_out_at37_ascending_once() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @1,@0,@1");
    exit(&o, 0);
    has_line(&out(&o), "you hold seats @0 and @1");
    let hn = hn();
    let o = los_on(&[&hn], "ms1@0 --held @2 @0");
    exit(&o, 0);
    has_line(&out(&o), "you hold seats @0 and @2");
}

#[test]
fn fj3_item_letter_either_case() {
    let n = n();
    v_refused(
        &los_on(&[&n], "@k --held @0"),
        2,
        "`@K`: letter K fills no seat of this card and is not the hot seat's parent; name a seat as `@<i>`, `ms1@<i>` or `signer@<i>`, or the hot device as `hot`",
    );
    v_refused(
        &los_on(&[&n], "--destroyed @b --held @0"),
        2,
        "`--destroyed @B`: name what was destroyed: `ms1@B` (its seed plate) or `signer@B` (a signer holding it); seed B lives on while any plate or signer of it survives",
    );
    let hs = hs();
    exit(&los_on(&[&hs], "signer@e --held @0"), 0);
}

#[test]
fn fj3_refuse_step2_order() {
    let held = |k: usize| {
        format!(
            "`--held` value {k} (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it"
        )
    };
    let none = "`--held none` names no seat: give it alone, or only the seats you hold";
    let no_card = "give the card's strings: `mr lost-or-stolen MR1_CARD … ITEM …`, with every other card of this set as `--card`";
    let item = |v: &str| {
        format!(
            "{v} (not echoed) is not an item: name `root`, `@<i>`, `ms1@<i>`, `signer@<i>`, `hot`, `mk1@<i>`, `card` or `journal` (<i> a seat number, as `@2`), or the hot seat's parent by its letter as `@<L>`, `ms1@<L>` or `signer@<L>`"
        )
    };
    // The `--held` value refusal, then the `none` refusal, before "give the
    // card's strings".
    v_refused(&los(&s(&["ms1@2", "--held", "0,2"])), 2, &held(1));
    v_refused(&los(&s(&["ms1@2", "--held", "none", "@0"])), 2, none);
    let n = n();
    v_refused(&los_on(&[&n], "ms1@2 --held none 0,2"), 2, &held(2));
    v_refused(&los_on(&[&n], "ms1@2 --held @B"), 2, &held(1));
    // `--held`'s grammar (plan step V, decision V-D3).
    v_refused(&los_on(&[&n], "ms1@2 --held NONE"), 2, &held(1));
    v_refused(&los_on(&[&n], "ms1@2 --held @0,"), 2, &held(1));
    // "give the card's strings" before the not-an-item refusal.
    v_refused(&los(&s(&["stolen", "--held", "@0"])), 2, no_card);
    // Run what it prints: its command, MR1_CARD N's strings, ITEM the value
    // given (`stolen`), each "…" left out, with `--held @0`: the card is
    // given, so step 2 goes on to the not-an-item refusal.
    let ran = step2_no_card_followed(&n, "stolen");
    v_refused(&ran, 2, &item("`ITEM` value 1"));
    assert!(!err(&ran).contains("stolen"), "{}", err(&ran));
    lacks(&err(&ran), "give the card's strings");
    // Plain values precede --destroyed values. Neither is echoed.
    for (args, hidden) in [
        ("stolen --destroyed @1 --held @0", &["stolen"][..]),
        (
            "--destroyed wrong1 wrong2 --held @0",
            &["wrong1", "wrong2"][..],
        ),
    ] {
        let out = los_on(&[&n], args);
        v_refused(&out, 2, &item("`ITEM` value 1"));
        for word in hidden {
            lacks(&err(&out), word);
        }
    }
    // AT35 before the both-forms refusal.
    v_refused(
        &los_on(&[&n], "@1 --destroyed @1 --held @0"),
        2,
        "`--destroyed @1`: name what was destroyed: `ms1@1` (its seed plate) or `signer@1` (a signer holding it); seat @1 lives on while any plate or signer of it survives",
    );
}

/// `stolen --held @0` without the card, then the command "give the card's
/// strings" prints, run as printed: its own words from `mr` on, MR1_CARD
/// N's strings, ITEM `stolen`, each "…" left out, then `--held @0`, the
/// network and the tip added; returns that run.
fn step2_no_card_followed(n: &Made, item: &str) -> std::process::Output {
    let given = los(&s(&[item, "--held", "@0"]));
    exit(&given, 2);
    let line = err_lines(&given)
        .into_iter()
        .find(|l| l.starts_with("mr: give the card's strings"))
        .expect("the refusal");
    let cmd = v_spans(&line)
        .into_iter()
        .find(|x| x.starts_with("mr lost-or-stolen "))
        .expect("its command");
    let mut v: Vec<String> = Vec::new();
    for w in shell_words(&cmd).into_iter().skip(1) {
        match w.as_str() {
            "MR1_CARD" => v.extend(n.strings.iter().cloned()),
            "ITEM" => v.push(item.to_owned()),
            "…" => {}
            _ => v.push(w),
        }
    }
    v.extend(s(&["--held", "@0", "--network", "testnet"]));
    v.extend(crate::root_fixtures::tip_args("testnet"));
    mr(&v)
}

#[test]
fn fj3_refuse_steps_order() {
    // Step 2 before step 3: a string that does not decode and a bad
    // `--held` value: the `--held` refusal (exit 2).
    v_refused(
        &los(&s(&["mr1qqqq", "ms1@2", "--held", "0,2"])),
        2,
        "`--held` value 1 (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it",
    );
    // Step 3 before step 4: the card's refusal (exit 1), not AT33.
    let o = los(&s(&["mr1qqqq", "ms1@2"]));
    exit(&o, 2);
    holds(&err(&o), "mr: the string has 4 symbols after mr1");
    lacks(&err(&o), "say which seats");
    // Step 4 before step 5: AT33, not AT34.
    let rn = rn();
    let o = los_on(&[&rn], "root");
    exit(&o, 64);
    holds(&err(&o), "mr: say which seats' seeds you hold now");
    lacks(&err(&o), "needs `--root-letters`");
    // Step 5 before step 6: AT34, not the not-linked refusal.
    let x = x();
    let o = los_on(&[&rn, &x], "root --held @0");
    exit(&o, 64);
    holds(&err(&o), "mr: `root` needs `--root-letters`");
    lacks(&err(&o), "names no card given");
    // Step 6 before step 7: the not-linked refusal, not the seat refusal.
    let n = n();
    let o = los_on(&[&n, &x], "ms1@5 --held @0");
    exit(&o, 2);
    holds(&err(&o), "names no card given");
    lacks(&err(&o), "has no seat @5");
    // Step 6's warnings print, then step 7 refuses.
    let a1 = a(&n);
    let ax = ax(&n);
    let o = los_on(&[&n, &a1, &ax], "ms1@5 --held @0");
    exit(&o, 2);
    let warn = err_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("warning: σ_base 2 of card "))
        .unwrap_or_else(|| panic!("no AT74 warning in:\n{}", err(&o)));
    in_order(
        &err(&o),
        &[
            warn,
            format!(
                "mr: `ms1@5`: card {} has no seat @5; its seats are @0, @1 and @2",
                n.digest
            ),
        ],
    );
    // The chain's warnings, then the retired-card warning, then step 7.
    let s1 = s_(&n);
    let o = los_on(&[&n, &s1, &a1, &ax], "ms1@2 ms1@5 --held @0");
    exit(&o, 2);
    let warn = err_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("warning: σ_base 2 of card "))
        .unwrap_or_else(|| panic!("no AT74 warning in:\n{}", err(&o)));
    in_order(
        &err(&o),
        &[
            warn,
            format!(
                "warning: card {} is retired: `ms1@2` names its seat @2's seed, F; the live chain's seat @2 is now H: if what you name is H's, run this again with the live card {} as the card and this one with `--card`",
                n.digest, s1.digest
            ),
            format!(
                "mr: `ms1@5`: card {} has no seat @5; its seats are @0, @1 and @2",
                n.digest
            ),
        ],
    );
}

#[test]
fn fj3_refuse_step7_order() {
    let at79 = "`hot`: this card has no hot seat; name the signer by the seat whose seed it held, as `signer@<i>`";
    let n = n();
    let seat = |i: u8| {
        format!(
            "card {} has no seat @{i}; its seats are @0, @1 and @2",
            n.digest
        )
    };
    // Plain items first, then `--destroyed` items; each kind in the order
    // given (plan step V, decision V-D5).
    v_refused(&los_on(&[&n], "--destroyed ms1@5 hot --held @0"), 2, at79);
    v_refused(
        &los_on(&[&n], "ms1@5 hot --held @0"),
        2,
        &format!("`ms1@5`: {}", seat(5)),
    );
    v_refused(&los_on(&[&n], "hot ms1@5 --held @0"), 2, at79);
    // Items before `--held`, `--held` before `--root-letters`.
    v_refused(
        &los_on(&[&n], "--destroyed ms1@5 --held @0,@7"),
        2,
        &format!("`ms1@5`: {}", seat(5)),
    );
    v_refused(
        &los_on(&[&n], "ms1@2 --held @7 --root-letters K"),
        2,
        &format!("`@7`: {}", seat(7)),
    );
    // The addendum refusal first, before every other bullet; its <item>
    // the first such item in step 7's order.
    let hn = hn();
    let ah = ah(&hn);
    let alone = |item: &str| {
        format!(
            "`{item}`: card {} is an addendum of set {}, and its base card is not given: the base card holds this chain's hot seat, if it has one, and every shape of the seats it shares with this card, so `mr` cannot judge `{item}` from this card alone: give the base card and every other card of this set with `--card`, and run again",
            ah.digest, hn.set_id
        )
    };
    v_refused(&los_on(&[&ah], "hot --held @9"), 2, &alone("hot"));
    v_refused(
        &los_on(&[&ah], "mk1@0 --held @9"),
        2,
        &format!(
            "`@9`: card {} has no seat @9; its seats are @0, @1, @2 and @3",
            ah.digest
        ),
    );
    v_refused(
        &los_on(&[&ah], "ms1@3 signer@0 --held @0"),
        2,
        &alone("signer@0"),
    );
    v_refused(
        &los_on(&[&ah], "--destroyed signer@0 hot --held @0"),
        2,
        &alone("hot"),
    );
    v_refused(
        &los_on(&[&ah], "signer@0 --held @0 --root-letters K"),
        2,
        &alone("signer@0"),
    );
    v_refused(
        &los_on(&[&ah], "ms1@3 --held @0 --root-letters K"),
        2,
        "`--root-letters`: letter K fills no seat of the cards given (their letters: B, D, G and J); copy the values again (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed), or from the journal's setup page; if K is in them, give every card of this set with `--card`, retired cards included",
    );
}

#[test]
fn fj3_retired_seat_warning() {
    let n = n();
    let s1 = s_(&n);
    let line = |item: &str| {
        format!(
            "warning: card {} is retired: `{item}` names its seat @2's seed, F; the live chain's seat @2 is now H: if what you name is H's, run this again with the live card {} as the card and this one with `--card`",
            n.digest, s1.digest
        )
    };
    // A seat ITEM and a `--held` seat whose letter differs; none for @0.
    let o = los_on(&[&n, &s1], "ms1@2 --held @0,@2");
    exit(&o, 0);
    in_order(&err(&o), &[line("ms1@2"), line("--held @2")]);
    assert_eq!(v_retired_lines(&o).len(), 2, "stderr:\n{}", err(&o));
    // Step 7's order (plain, then `--destroyed`, then `--held`); an item
    // given twice once.
    let o = los_on(&[&n, &s1], "--destroyed signer@2 ms1@2 ms1@2 --held @2");
    exit(&o, 0);
    in_order(
        &err(&o),
        &[line("ms1@2"), line("signer@2"), line("--held @2")],
    );
    assert_eq!(count_line(&err(&o), &line("ms1@2")), 1, "{}", err(&o));
    assert_eq!(v_retired_lines(&o).len(), 3, "stderr:\n{}", err(&o));
    // Run what you print: the live card as the card, this one with
    // `--card`.
    let o = los_on(&[&s1, &n], "ms1@2 --held @0,@2");
    exit(&o, 0);
    assert!(v_retired_lines(&o).is_empty(), "stderr:\n{}", err(&o));
    // The letters agree (R keeps every letter): no line.
    let r1 = r(&n);
    let o = los_on(&[&n, &r1], "ms1@2 --held @0,@2");
    exit(&o, 0);
    assert!(v_retired_lines(&o).is_empty(), "stderr:\n{}", err(&o));
    // A seat the live chain does not have (RD drops @2): no line.
    let rd = v_rd(&n);
    let o = los_on(&[&n, &rd], "ms1@2 --held @0,@2");
    exit(&o, 0);
    assert!(v_retired_lines(&o).is_empty(), "stderr:\n{}", err(&o));
    // A seat only the live chain has (SA adds @3): no line, and step 7's
    // seat refusal (plan step V, decision V-D7).
    let a1 = a(&n);
    let sa1 = sa(&n, &a1);
    let o = los_on(&[&n, &a1, &sa1], "ms1@3 --held @0");
    v_refused(
        &o,
        2,
        &format!(
            "`ms1@3`: card {} has no seat @3; its seats are @0, @1 and @2",
            n.digest
        ),
    );
    assert!(v_retired_lines(&o).is_empty(), "stderr:\n{}", err(&o));
}

#[test]
fn fj3_retired_hot_no_line() {
    // A retired card with no hot seat: no `hot` line, and AT79.
    let n = n();
    let s1 = s_(&n);
    let o = los_on(&[&n, &s1], "hot --held @0");
    v_refused(
        &o,
        2,
        "`hot`: this card has no hot seat; name the signer by the seat whose seed it held, as `signer@<i>`",
    );
    assert!(v_retired_lines(&o).is_empty(), "stderr:\n{}", err(&o));
    // The live successor keeps the hot child (fj1_kits.rs's kept-hot-seat
    // card: HN's successor replacing @1 with K): no `hot` line.
    let hn = hn();
    let k1 = crate::root_fixtures::own_seed('K', 1, "");
    let (x0, _, _) = hot_children();
    let mut v = s(&["--supersedes", &hn.value(), "--no-other-addenda"]);
    v.extend(roles(&["alice=creator:B,K", "bob=heir:K"]));
    v.extend(s(&[
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", k1.word1()),
        "--keys",
    ]));
    v.extend([
        key('B', 0, 0),
        key('K', 1, 1),
        format!("@2={}", record_of(&x0, "m/270028'/1'/2'", NET)),
    ]);
    let kept = create(&v);
    let o = los_on(&[&hn, &kept], "hot --held @0");
    exit(&o, 0);
    assert!(v_retired_lines(&o).is_empty(), "stderr:\n{}", err(&o));
}

#[test]
fn fj3_refuse_remedies_run() {
    let n = n();
    // "give the card's strings": its command, MR1_CARD N's strings, ITEM
    // `ms1@2`, each "…" left out, with `--held @0`.
    exit(&step2_no_card_followed(&n, "ms1@2"), 0);
    // Step 2's `--held` text: the items before `--held`.
    v_refused(
        &los_on(&[&n], "--held @0 ms1@2"),
        2,
        "`--held` value 2 (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it",
    );
    exit(&los_on(&[&n], "ms1@2 --held @0"), 0);
    // AT35: each carrier it names, with `--destroyed`.
    let o = los_on(&[&n], "--destroyed @1 --held @0");
    exit(&o, 2);
    let spans = v_spans(&err(&o));
    assert_eq!(spans[1..3], ["ms1@1", "signer@1"], "{spans:?}");
    for x in &spans[1..3] {
        exit(&los_on(&[&n], &format!("--destroyed {x} --held @0")), 0);
    }
    // AT86's cold-seat form: each form it names.
    let o = los_on(&[&n], "@B --held @0");
    exit(&o, 2);
    let spans = v_spans(&err(&o));
    assert_eq!(spans[1..], ["@0", "ms1@0", "signer@0"], "{spans:?}");
    for x in &spans[1..] {
        exit(&los_on(&[&n], &format!("{x} --held @0")), 0);
    }
    // AT86's hot-child form and the hot-seat refusal: `hot`.
    let hn = hn();
    let (x0, _, _) = hot_letters();
    for refused in [format!("ms1@{x0}"), "signer@2".to_owned()] {
        let o = los_on(&[&hn], &format!("{refused} --held @0"));
        exit(&o, 2);
        let spans = v_spans(&err(&o));
        assert_eq!(spans.last().map(String::as_str), Some("hot"), "{spans:?}");
        exit(&los_on(&[&hn], "hot --held @0"), 0);
    }
    // AT79: `signer@<i>`, <i> a seat of the card.
    let o = los_on(&[&n], "hot --held @0");
    exit(&o, 2);
    let spans = v_spans(&err(&o));
    assert_eq!(
        spans.last().map(String::as_str),
        Some("signer@<i>"),
        "{spans:?}"
    );
    exit(&los_on(&[&n], "signer@0 --held @0"), 0);
    // The seat refusal: each seat it lists.
    let o = los_on(&[&n], "ms1@5 --held @0");
    exit(&o, 2);
    holds(&err(&o), "its seats are @0, @1 and @2");
    for i in 0..3 {
        exit(&los_on(&[&n], &format!("ms1@{i} --held @0")), 0);
    }
}

#[test]
fn fj3_refuse_at87_every_card() {
    let n = n();
    let a1 = a(&n);
    // G fills seat @3 of A, a card given with `--card`: not refused.
    let o = los_on(&[&n, &a1], "ms1@2 --held @0 --root-letters G");
    exit(&o, 0);
    lacks(&err(&o), "mr: ");
    // N alone has no G.
    v_refused(
        &los_on(&[&n], "ms1@2 --held @0 --root-letters G"),
        2,
        "`--root-letters`: letter G fills no seat of the cards given (their letters: B, C and F); copy the values again (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed), or from the journal's setup page; if G is in them, give every card of this set with `--card`, retired cards included",
    );
}

#[test]
fn fj3_refuse_at33_addendum() {
    let hn = hn();
    let ah = ah(&hn);
    v_refused(
        &los_on(&[&ah, &hn], "mk1@0"),
        64,
        "say which seats' seeds you hold now, as a plate or on a signer of yours: `--held @<i>,@<j>` (this card's seats: @0 letter B, @1 letter D, @2 hot (its device, its own ms1 plate, or its parent seed) and @3 letter G), or `--held none`",
    );
    let (x0, _, _) = hot_letters();
    v_refused(
        &los_on(&[&ah], "mk1@0"),
        64,
        &format!(
            "say which seats' seeds you hold now, as a plate or on a signer of yours: `--held @<i>,@<j>` (this card's seats: @0 letter B, @1 letter D, @2 letter {x0} and @3 letter G), or `--held none`"
        ),
    );
}

// ---- section V's rows homed later (they pass once the later step prints) --

#[test]
fn fj3_refuse_both_forms() {
    let n = n();
    v_refused(
        &los_on(&[&n], "ms1@2 --destroyed ms1@2 --held @0"),
        2,
        "`ms1@2` is named both plain and with `--destroyed`: name it once, plain unless you know it was destroyed",
    );
    let o = los_on(&[&n], "ms1@2 ms1@2 --held @0");
    exit(&o, 0);
    let count = |prefix: &str| {
        out_lines(&o)
            .iter()
            .filter(|l| l.starts_with(prefix))
            .count()
    };
    assert_eq!(
        count("Treat as stolen (recommended): "),
        1,
        "AT41 once:\n{}",
        out(&o)
    );
    assert_eq!(
        count("COMPROMISED SEAT @2 (letter F) "),
        1,
        "AT45 once:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_flag_destroyed_one_value() {
    let n = n();
    let mut v = n.strings.clone();
    v.extend(s(&["--destroyed", "ms1@2", "card", "--held", "@0"]));
    let o = los(&v);
    exit(&o, 0);
    assert!(
        out_lines(&o)
            .iter()
            .any(|l| l.starts_with("This is privacy only: whoever holds a card copy sees ")),
        "the privacy form naming a card copy:\n{}",
        out(&o)
    );
    has_line(
        &out(&o),
        "`--destroyed`: if anyone could have reached the ms1 plate of F before it was destroyed, run again without `--destroyed`",
    );
}

#[test]
fn fj3_addendum_needs_base() {
    let hn = hn();
    let ah = ah(&hn);
    let alone = |item: &str| {
        format!(
            "`{item}`: card {} is an addendum of set {}, and its base card is not given: the base card holds this chain's hot seat, if it has one, and every shape of the seats it shares with this card, so `mr` cannot judge `{item}` from this card alone: give the base card and every other card of this set with `--card`, and run again",
            ah.digest, hn.set_id
        )
    };
    let (x0, _, _) = hot_letters();
    v_refused(&los_on(&[&ah], "hot --held @0"), 2, &alone("hot"));
    v_refused(&los_on(&[&ah], "signer@2 --held @0"), 2, &alone("signer@2"));
    v_refused(
        &los_on(&[&ah], &format!("@{x0} --held @0")),
        2,
        &alone(&format!("@{x0}")),
    );
    v_refused(
        &los_on(&[&ah], "--destroyed signer@0 --held @0"),
        2,
        &alone("signer@0"),
    );
    let o = los_on(&[&ah], "ms1@3 --held @0");
    exit(&o, 0);
    let t = out(&o);
    assert!(
        out_lines(&o)
            .iter()
            .any(|l| l.starts_with("Treat as stolen (recommended): ")
                && l.ends_with(" then make a successor replacing seats @3")),
        "AT41:\n{t}"
    );
    let idah = ids(&ah);
    has_line(
        &t,
        &format!(
            "COMPROMISED SEAT @3 (letter G) {DATE}: take no address from shapes {}",
            idah[0]
        ),
    );
    assert_eq!(count_line(&t, "next:"), 1, "AT47 once:\n{t}");
    assert_eq!(
        line_after(&t, "next:"),
        format!(
            "card {} is an addendum of set {}: a successor replaces its base card's seats too: give the base card and every other card of this set with `--card`, and run again for the successor's command",
            ah.digest, hn.set_id
        )
    );
    lacks(&t, "then run this");
    exit(&los_on(&[&ah], "mk1@2 --held @0"), 0);
    let o = los_on(&[&ah, &hn], "hot --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "your hot wallet's seed is a child of B: sweep it first; it needs no other key",
    );
    // The live chain leaves out a retired addendum (J3 plan review r1 L I-2,
    // row 3): AH positional with `--card <HN> --card <HN1>`, `ms1@3 --held
    // @0`: AH's new seat @3 is on no live card, so no successor.
    let hn1 = hn1(&hn);
    let o = los_on(&[&ah, &hn, &hn1], "ms1@3 --held @0");
    exit(&o, 0);
    assert!(
        out_lines(&o)
            .iter()
            .any(|l| l.starts_with("Treat as stolen (recommended): ")
                && l.ends_with(
                    "; no seat of the live chain uses the ms1 plate of G, so no successor is needed"
                )),
        "AT41's empty-<list> form:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_retired_hot_warning() {
    let hn = hn();
    let hn1 = hn1(&hn);
    let (x0, x1, _) = hot_letters();
    let o = los_on(&[&hn, &hn1], "hot --held @0,@1");
    exit(&o, 0);
    has_line(
        &err(&o),
        &format!(
            "warning: card {} is retired: `hot` names its hot child B/24/0 (letter {x0}); the live chain's hot child is now B/24/1 (letter {x1}): if the device held {x1}, run this again with the live card {} as the card and this one with `--card`",
            hn.digest, hn1.digest
        ),
    );
    assert_eq!(v_retired_lines(&o).len(), 1, "stderr:\n{}", err(&o));
    let o = los_on(&[&hn1, &hn], "hot --held @0,@1");
    exit(&o, 0);
    assert!(v_retired_lines(&o).is_empty(), "stderr:\n{}", err(&o));
    assert!(
        out_lines(&o).iter().any(|l| l.starts_with(
            "seat @2 is the hot seat: the successor takes the next hot child of B, above index 1, the stolen child's, "
        )),
        "AT47's hot line:\n{}",
        out(&o)
    );
    // A retired addendum given positionally takes its own base card's hot
    // entry (HN's B/24/0, J; J3 plan review r1 L I-1), not its live base
    // card HN1's: the line, and the verdict on HN's shape 1.
    let ah = ah(&hn);
    let o = los_on(&[&ah, &hn, &hn1], "hot --held @0");
    exit(&o, 0);
    has_line(
        &err(&o),
        &format!(
            "warning: card {} is retired: `hot` names its hot child B/24/0 (letter {x0}); the live chain's hot child is now B/24/1 (letter {x1}): if the device held {x1}, run this again with the live card {} as the card and this one with `--card`",
            ah.digest, hn1.digest
        ),
    );
    assert_eq!(v_retired_lines(&o).len(), 1, "stderr:\n{}", err(&o));
    has_line(
        &out(&o),
        &format!(
            "EMERGENCY. Whoever holds the hot device can spend shape 1 of card {d} now without anyone else: {x0} alone meets its threshold. Sweep shape 1 of card {d} next.",
            d = hn.digest
        ),
    );
    has_line(
        &out(&o),
        &format!(
            "sweep order: the hot wallet that is child 24/0 of seed B and shape 1 of card {}",
            hn.digest
        ),
    );
}

/// TRACE `fj3_flag_sibling_values` (spec §5f *What it checks*, steps 1 and
/// 3, `--sibling`; J3-PLAN-OPEN Q7, C+; plan step V). Mutations it kills:
/// `--sibling` without its `value_parser` (`foo` exits 1, not 2) and the
/// "sibling <k>: " prefix dropped (or `--sibling` values not decoded).
#[test]
fn fj3_flag_sibling_values() {
    let n = n();
    let mut a = los_args(&[&n], "ms1@2 --held @0");
    a.extend(s(&["--sibling", "foo"]));
    let o = los(&a);
    exit(&o, 2);
    holds(&err(&o), "a card argument is not an mr1 string");
    // An md1 card is refused, as line 2a says (J3 plan review r1 `front`
    // I-1): a public md1 string (`pr41_build.rs`'s).
    let mut a = los_args(&[&n], "ms1@2 --held @0");
    a.extend(s(&[
        "--sibling",
        "md1pg3l40veprs874anyywx0atmxggu4qqxpy6u5rff9g97v0gg44h3fduaj6vm22pw8swf32mkwkfqfph",
    ]));
    let o = los(&a);
    exit(&o, 2);
    holds(
        &err(&o),
        "a card argument is an md1 string (not echoed), not an mr1 string; a card is its mr1 strings",
    );
    let mut a = los_args(&[&n], "ms1@2 --held @0");
    a.extend(s(&["--sibling", "mr1xyz"]));
    let o = los(&a);
    exit(&o, 2);
    assert!(
        err(&o).lines().any(|l| l.starts_with("mr: sibling 1: ")),
        "sibling 1:\n{}",
        err(&o)
    );
    assert!(out(&o).is_empty(), "no triage:\n{}", out(&o));
}

// ---- section O's rows: the verdict and the plain-item lines --------------

#[test]
fn fj3_verdict_at39_no_opening() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    assert!(
        out_lines(&o)[0].starts_with("tip = "),
        "the tip line first:\n{}",
        out(&o)
    );
    in_order(
        &out(&o),
        &[
            "this verdict covers only the cards given; this set may have addenda: give every card with `--card`".to_owned(),
            "you hold seats @0".to_owned(),
            "Not an emergency today. Whoever holds the ms1 plate of F cannot spend any shape alone.".to_owned(),
            "sweep order: shape 0".to_owned(),
        ],
    );
    o_none(&o, &["EMERGENCY"]);
}

#[test]
fn fj3_verdict_at38_one_letter() {
    let n = n();
    let o = los_on(&[&n], "signer@0 --held @1");
    exit(&o, 0);
    has_line(
        &out(&o),
        "EMERGENCY. Whoever holds the signer holding B can spend shape 1 now without anyone else: B alone meets its threshold. Sweep shape 1 first.",
    );
    has_line(&out(&o), "sweep order: shape 1 and shape 0");
    lacks(&out(&o), "opens to them");
}

const JOURNAL: &str = "If you do not sweep today, write in your journal why, and when you will.";

#[test]
fn fj3_verdict_at38_two_items() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 signer@1 --held @0");
    exit(&o, 0);
    let first = "EMERGENCY. Whoever holds the ms1 plate of F or the signer holding C can spend shape 0 now without anyone else: C and F together meet its threshold. Sweep shape 0 first.";
    has_line(&out(&o), first);
    assert_eq!(o_after(&o, first), JOURNAL);
    assert_eq!(
        o_after(&o, JOURNAL),
        "Whoever holds the ms1 plate of F or the signer holding C can also spend every deposit to shape 1 older than 52,560 blocks (328 to 402 days) now: C alone meets its threshold."
    );
    lacks(&out(&o), "opens to them");
    has_line(&out(&o), "sweep order: shape 0 and shape 1");
}

#[test]
fn fj3_verdict_relative_clause() {
    let n = n();
    let o = los_on(&[&n], "@1 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "EMERGENCY. Whoever holds seed C can spend every deposit to shape 1 older than 52,560 blocks (328 to 402 days) now without anyone else: C alone meets its threshold. Sweep shape 1 first.",
    );
    o_none(&o, &["Not an emergency", "A deposit to"]);
    has_line(&out(&o), "sweep order: shape 1 and shape 0");
}

#[test]
fn fj3_verdict_relative_before_absolute() {
    let na = na();
    let o = los_on(&[&na], "@1 --held @0");
    exit(&o, 0);
    let first = "EMERGENCY. Whoever holds seed C can spend every deposit to shape 1 older than 52,560 blocks (328 to 402 days) now without anyone else: C alone meets its threshold. Sweep shape 1 first.";
    // <h> = H + 1000, as the tip line writes a height.
    assert_eq!(H + 1000, 1_001_000);
    assert_eq!(o_after(&o, first), JOURNAL);
    assert_eq!(
        o_after(&o, JOURNAL),
        "Shape 0 opens to them at height 1,001,000."
    );
    in_order(
        &out(&o),
        &[
            first.to_owned(),
            JOURNAL.to_owned(),
            "Shape 0 opens to them at height 1,001,000.".to_owned(),
            "sweep order: shape 1 and shape 0".to_owned(),
        ],
    );
    o_none(&o, &["Not an emergency"]);
}

#[test]
fn fj3_verdict_sweep_order_now_first() {
    let ns = ns();
    let o = los_on(&[&ns], "ms1@2 signer@1 --held @0");
    exit(&o, 0);
    let first = "EMERGENCY. Whoever holds the ms1 plate of F or the signer holding C can spend shape 1 now without anyone else: C and F together meet its threshold. Sweep shape 1 first.";
    has_line(&out(&o), first);
    assert_eq!(o_after(&o, first), JOURNAL);
    assert_eq!(
        o_after(&o, JOURNAL),
        "Whoever holds the ms1 plate of F or the signer holding C can also spend every deposit to shape 0 older than 52,560 blocks (328 to 402 days) now: C alone meets its threshold."
    );
    has_line(&out(&o), "sweep order: shape 1 and shape 0");
}

#[test]
fn fj3_verdict_at40() {
    let hn = hn();
    let (x0, _, _) = hot_letters();
    let at40 = "your hot wallet's seed is a child of B: sweep it first; it needs no other key";
    let o = los_on(&[&hn], "hot --held @0,@1");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            format!(
                "EMERGENCY. Whoever holds the hot device can spend shape 1 now without anyone else: {x0} alone meets its threshold. Sweep shape 1 next."
            ),
            at40.to_owned(),
            "sweep order: the hot wallet that is child 24/0 of seed B and shape 1".to_owned(),
        ],
    );
    let o = los_on(&[&hn], "signer@0 --held @1");
    exit(&o, 0);
    has_line(&out(&o), at40);
    has_line(
        &out(&o),
        "sweep order: the hot wallet that is child 24/0 of seed B, shape 0 and shape 1",
    );
    let o = los_on(&[&hn], "signer@1 --held @0");
    exit(&o, 0);
    o_none(&o, &["your hot wallet's seed"]);
}

#[test]
fn fj3_verdict_root() {
    let rn = rn();
    let o = los_on(&[&rn], "root --root-letters B,D --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "EMERGENCY. Whoever holds the root plate can spend shape 0 now without anyone else: B alone meets its threshold. Sweep shape 0 first.",
    );
}

#[test]
fn fj3_held_values() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0 @1");
    exit(&o, 0);
    has_line(&out(&o), "you hold seats @0 and @1");
    has_line(
        &out(&o),
        "Not an emergency today. Whoever holds the ms1 plate of F cannot spend any shape alone.",
    );
    lacks(&out(&o), "seed C");
}

#[test]
fn fj3_out_at41_at42() {
    let n = n();
    let id = ids(&n);
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    let at41 = format!(
        "Treat as stolen (recommended): take no address from shapes {}, label every copy of every card of this set (below), sweep in the order above, then make a successor replacing seats @2",
        id[0]
    );
    has_line(&out(&o), &at41);
    assert_eq!(
        o_after(&o, &at41),
        "If you are certain no one has the ms1 plate of F: engrave a new ms1 plate of F from a signer that shows its words, or make a successor when convenient"
    );
}

#[test]
fn fj3_out_at42_forms() {
    let n = n();
    let o = los_on(&[&n], "signer@1 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "If you are certain no one has the signer holding C: {}",
            o_signer_form('C')
        ),
    );
    let hn = hn();
    let o = los_on(&[&hn], "hot --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "If you are certain no one has the hot device: set up the hot wallet again on a new device from B's same child",
    );
    let rn = rn();
    let o = los_on(&[&rn], "root --root-letters B,D --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "If you are certain no one has the root plate: keep the root plate as lost only if you saw it destroyed: then run again with `--destroyed root`, and act now",
    );
}

#[test]
fn fj3_out_privacy_only() {
    let n = n();
    let o = los_on(&[&n], "card --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "This is privacy only: whoever holds a card copy sees the templates; no key that spends is exposed.",
    );
    lacks(&out(&o), "Optionally");
    has_line(
        &out(&o),
        "If you are certain no one has a card copy: nothing moves; write it in the journal",
    );
    o_none(
        &o,
        &[
            "Treat as stolen",
            "COMPROMISED SEAT",
            "next:",
            "you can sweep",
            "you cannot sweep",
        ],
    );
    // (review r2 I-4) AT46's empty-<ids> form.
    has_line(
        &out(&o),
        "journal: DATE: a card copy reported missing or taken; treated as stolen (or: not treated as stolen, because REASON)",
    );
    lacks(&out(&o), "shapes  stopped");
    let o = los_on(&[&n], "mk1@2 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "This is privacy only: whoever holds an mk1 plate of seat @2 sees seat @2's xpub, and with a card every address and balance of the shapes that use it; no key that spends is exposed. Optionally make a successor with new rounds for seats @2: see `mr procedure a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen`",
    );
}

#[test]
fn fj3_out_at45_at46() {
    let n = n();
    let id = ids(&n);
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    let at45 = format!(
        "COMPROMISED SEAT @2 (letter F) {DATE}: take no address from shapes {}",
        id[0]
    );
    has_line(&out(&o), &at45);
    assert_eq!(
        o_after(&o, &at45),
        format!(
            "journal: DATE: the ms1 plate of F reported missing or taken; treated as stolen (or: not treated as stolen, because REASON); seats @2 compromised; shapes {} stopped",
            id[0]
        )
    );
    let hn = hn();
    let hid = ids(&hn);
    let (x0, _, _) = hot_letters();
    let o = los_on(&[&hn], "hot --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "COMPROMISED SEAT @2 (letter {x0}) {DATE}: take no address from shapes {}",
            hid[1]
        ),
    );
}

#[test]
fn fj3_compute_same_seed_across_cards() {
    let n = n();
    let s1 = s_(&n);
    let (ds, dn) = (&s1.digest, &n.digest);
    let o = los_on(&[&s1, &n], "ms1@0 --held @1");
    exit(&o, 0);
    // `T` holds @0 on both cards: all four shapes in the sweep order, by
    // its rule (B alone spends each card's shape 1 now and no shape 0).
    has_line(
        &out(&o),
        &format!(
            "sweep order: shape 1 of card {ds}, shape 1 of card {dn}, shape 0 of card {ds} and shape 0 of card {dn}"
        ),
    );
    // Seed H: only S's shape 0 (N's @2 is F).
    let o = los_on(&[&s1, &n], "ms1@2 --held @0");
    exit(&o, 0);
    has_line(&out(&o), &format!("sweep order: shape 0 of card {ds}"));
}

#[test]
fn fj3_compute_hot_child_match() {
    let hn = hn();
    let hn1 = hn1(&hn);
    let (_, x1, _) = hot_letters();
    let o = los_on(&[&hn1, &hn], "hot --held @0,@1");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "EMERGENCY. Whoever holds the hot device can spend shape 1 of card {} now without anyone else: {x1} alone meets its threshold. Sweep shape 1 of card {} next.",
            hn1.digest, hn1.digest
        ),
    );
    has_line(
        &out(&o),
        &format!(
            "sweep order: the hot wallet that is child 24/1 of seed B and shape 1 of card {}",
            hn1.digest
        ),
    );
    for k in 0..2 {
        lacks(&out(&o), &format!("shape {k} of card {}", hn.digest));
    }
}

#[test]
fn fj3_at42_hot_successor_child() {
    let hn = hn();
    let successor = "If you are certain no one has the hot device: set up the hot wallet on a new device from the successor's new hot child (below), never B's same child";
    for items in [
        "hot signer@0 --held @1",
        "hot --destroyed ms1@0 --destroyed signer@0 --held @1",
    ] {
        let o = los_on(&[&hn], items);
        exit(&o, 0);
        has_line(&out(&o), successor);
        lacks(&out(&o), "again on a new device from B's same child");
    }
    let o = los_on(&[&hn], "hot --held @1");
    exit(&o, 0);
    has_line(
        &out(&o),
        "If you are certain no one has the hot device: set up the hot wallet again on a new device from B's same child",
    );
}

#[test]
fn fj3_out_at49_at50_at51() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            O_AT49.to_owned(),
            "seat @0 (letter B): assumed safe, since you did not name it".to_owned(),
            "seat @1 (letter C): assumed safe, since you did not name it".to_owned(),
        ],
    );
    // No AT50 line for @2 (AT47's "seat @2: …" line is not AT50's).
    o_none(&o, &["seat @2 (letter F)"]);
    assert_eq!(
        out_lines(&o).last().map(String::as_str),
        Some(format!("Was anything else stored with the ms1 plate of F? {O_AT51_TAIL}").as_str()),
        "AT51 last:\n{}",
        out(&o)
    );
    let hn = hn();
    let o = los_on(&[&hn], "signer@1 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "seat @2 (hot): assumed safe, since you did not name it",
    );
    // (r1 M-10) the item names the hot parent B, so it names the hot seat.
    let o = los_on(&[&hn], "signer@0 --held @1");
    exit(&o, 0);
    // No AT50 line for the hot seat (AT47's "seat @2 is the hot seat …"
    // line is not AT50's).
    o_none(&o, &["seat @2 (hot)"]);
}

#[test]
fn fj3_verdict_letters_tie() {
    let n = n();
    let o = los_on(&[&n], "signer@2 signer@1 signer@0 --held none");
    exit(&o, 0);
    let what = "the signer holding F or the signer holding C or the signer holding B";
    let first = format!(
        "EMERGENCY. Whoever holds {what} can spend shape 0 now without anyone else: B and C together meet its threshold. Sweep shape 0 first."
    );
    has_line(&out(&o), &first);
    assert_eq!(o_after(&o, &first), JOURNAL);
    assert_eq!(
        o_after(&o, JOURNAL),
        format!("Whoever holds {what} can also spend shape 1 now: B alone meets its threshold.")
    );
}

#[test]
fn fj3_out_list_joins() {
    let n = n();
    let id = ids(&n);
    let o = los_on(&[&n], "signer@2 signer@1 signer@0 --held none");
    exit(&o, 0);
    let what = "the signer holding F, the signer holding C and the signer holding B";
    has_line(
        &out(&o),
        &format!(
            "Treat as stolen (recommended): take no address from shapes {} and {}, label every copy of every card of this set (below), sweep in the order above, then make a successor replacing seats @0, @1 and @2",
            id[0], id[1]
        ),
    );
    has_line(
        &out(&o),
        &format!(
            "journal: DATE: {what} reported missing or taken; treated as stolen (or: not treated as stolen, because REASON); seats @0, @1 and @2 compromised; shapes {} and {} stopped",
            id[0], id[1]
        ),
    );
    has_line(
        &out(&o),
        &format!("Was anything else stored with {what}? {O_AT51_TAIL}"),
    );
}

#[test]
fn fj3_out_two_compromised_seats() {
    let n = n();
    let id = ids(&n);
    let o = los_on(&[&n], "signer@2 ms1@0 --held @1");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "Treat as stolen (recommended): take no address from shapes {} and {}, label every copy of every card of this set (below), sweep in the order above, then make a successor replacing seats @0 and @2",
            id[0], id[1]
        ),
    );
    let at45_0 = format!(
        "COMPROMISED SEAT @0 (letter B) {DATE}: take no address from shapes {} and {}",
        id[0], id[1]
    );
    let at45_2 = format!(
        "COMPROMISED SEAT @2 (letter F) {DATE}: take no address from shapes {}",
        id[0]
    );
    assert_eq!(o_after(&o, &at45_0), at45_2, "AT45 ascending:\n{}", out(&o));
    assert_eq!(
        o_after(&o, &at45_2),
        format!(
            "journal: DATE: the signer holding F and the ms1 plate of B reported missing or taken; treated as stolen (or: not treated as stolen, because REASON); seats @0 and @2 compromised; shapes {} and {} stopped",
            id[0], id[1]
        )
    );
}

#[test]
fn fj3_verdict_opening_forms() {
    let what = "the signer holding C";
    let o = los_on(&[&o_nb()], "signer@1 --held @0");
    exit(&o, 0);
    let first = format!(
        "EMERGENCY. Whoever holds {what} can spend shape 0 at height 1,001,000 without anyone else: C alone meets its threshold. Sweep shape 0 now, before it opens to them."
    );
    has_line(&out(&o), &first);
    assert_eq!(o_after(&o, &first), JOURNAL);
    let o = los_on(&[&o_bo()], "signer@1 --held @0");
    exit(&o, 0);
    let first = format!(
        "EMERGENCY. Whoever holds {what} can spend shape 0 at height 1,001,000, and 52,560 blocks (328 to 402 days) after each deposit without anyone else: C alone meets its threshold. Sweep shape 0 now, before it opens to them."
    );
    has_line(&out(&o), &first);
    assert_eq!(o_after(&o, &first), JOURNAL);
    let o = los_on(&[&o_nt()], "signer@1 --held @0");
    exit(&o, 0);
    let first = format!(
        "EMERGENCY. Whoever holds {what} can spend shape 0 at time 1,950,000,000 (≈ 2031-10-17) without anyone else: C alone meets its threshold. Sweep shape 0 now, before it opens to them."
    );
    has_line(&out(&o), &first);
    assert_eq!(o_after(&o, &first), JOURNAL);
    let o = los_on(&[&o_nab()], "signer@1 --held @0");
    exit(&o, 0);
    let first = format!(
        "EMERGENCY. Whoever holds {what} can spend every deposit to shape 1 older than 52,560 blocks (328 to 402 days) now without anyone else: C alone meets its threshold. Sweep shape 1 first."
    );
    assert_eq!(o_after(&o, &first), JOURNAL);
    assert_eq!(
        o_after(&o, JOURNAL),
        "Shape 0 opens to them at height 1,001,000, and 52,560 blocks (328 to 402 days) after each deposit."
    );
    let o = los_on(&[&o_nr()], "signer@1 --held @0");
    exit(&o, 0);
    let first = format!(
        "EMERGENCY. Whoever holds {what} can spend every deposit to shape 0 older than 4 days now without anyone else: C alone meets its threshold. Sweep shape 0 first."
    );
    has_line(&out(&o), &first);
    assert_eq!(o_after(&o, &first), JOURNAL);
}

#[test]
fn fj3_verdict_sweep_order_ties() {
    let hn = hn();
    let hn1 = hn1(&hn);
    let (d1, d0) = (&hn1.digest, &hn.digest);
    let o = los_on(&[&hn1, &hn], "signer@0 --held @1");
    exit(&o, 0);
    let w = "Whoever holds the signer holding B";
    in_order(
        &out(&o),
        &[
            format!(
                "EMERGENCY. {w} can spend shape 0 of card {d1} now without anyone else: B alone meets its threshold. Sweep shape 0 of card {d1} next."
            ),
            format!("{w} can also spend shape 1 of card {d1} now: B alone meets its threshold."),
            format!("{w} can also spend shape 0 of card {d0} now: B alone meets its threshold."),
            format!("{w} can also spend shape 1 of card {d0} now: B alone meets its threshold."),
        ],
    );
    has_line(
        &out(&o),
        &format!(
            "sweep order: the hot wallet that is child 24/1 of seed B, the hot wallet that is child 24/0 of seed B, shape 0 of card {d1}, shape 1 of card {d1}, shape 0 of card {d0} and shape 1 of card {d0}"
        ),
    );
}

#[test]
fn fj3_verdict_at40_forms() {
    let hs = hs();
    let o = los_on(&[&hs], "signer@E --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "your hot wallet's seed is a child of E: sweep it first; it needs no other key",
    );
    let hn = hn();
    let at40 = "your hot wallet's seed is a child of B: sweep it first; it needs no other key";
    let o = los_on(&[&hn], "hot signer@0 --held @1");
    exit(&o, 0);
    assert_eq!(o_line(&o, "your hot wallet's seed"), at40, "AT40 once");
    let o = los_on(&[&hn], "signer@0 --held @1");
    exit(&o, 0);
    assert_eq!(
        o_after(
            &o,
            "Whoever holds the signer holding B can also spend shape 1 now: B alone meets its threshold."
        ),
        at40
    );
    assert_eq!(
        o_after(&o, at40),
        "sweep order: the hot wallet that is child 24/0 of seed B, shape 0 and shape 1"
    );
    // AT40 through plain `root` with the hot parent root-made (J3 plan
    // review r1 L I-2, row 1): HN, `root --root-letters B --held @1`.
    let o = los_on(&[&hn], "root --root-letters B --held @1");
    exit(&o, 0);
    has_line(
        &out(&o),
        "your hot wallet's seed is a child of B: sweep it first; it needs no other key",
    );
}

#[test]
fn fj3_out_privacy_forms() {
    let uk = uk();
    let o = los_on(&[&uk], "card --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "This is privacy only: whoever holds a card copy sees the templates and every seat's xpub, so every address and balance; no key that spends is exposed. Optionally make a successor with new rounds for seats @0, @1 and @2: see `mr procedure a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen`",
    );
    let n = n();
    let o = los_on(&[&n], "card mk1@2 journal --held @0");
    exit(&o, 0);
    let privacy = "This is privacy only: whoever holds a card copy, an mk1 plate of seat @2 and the journal sees the templates, seat @2's xpub, and with a card every address and balance of the shapes that use it and your kits and funds as you wrote them; no key that spends is exposed. Optionally make a successor with new rounds for seats @2: see `mr procedure a-card-copy-or-an-mk1-plate-copy-is-lost-or-stolen`";
    in_order(
        &out(&o),
        &[
            privacy.to_owned(),
            "If you are certain no one has a card copy: nothing moves; write it in the journal".to_owned(),
            "If you are certain no one has an mk1 plate of seat @2: nothing moves; write it in the journal".to_owned(),
            "If you are certain no one has the journal: nothing moves; write it in the journal".to_owned(),
        ],
    );
}

#[test]
fn fj3_out_at45_two_cards() {
    let n = n();
    let s1 = s_(&n);
    let (is, inn) = (ids(&s1), ids(&n));
    // The fixture's measured ids: S's shape 1 is N's shape 1 (carried
    // over), S's shape 0 is not N's (seat @2 is H).
    assert_eq!(is[1], inn[1], "S's shape 1 has N's shape 1's id");
    assert_ne!(is[0], inn[0], "S's shape 0 differs from N's");
    let o = los_on(&[&s1, &n], "ms1@0 --held @1");
    exit(&o, 0);
    let list = format!("{}, {} and {}", is[0], is[1], inn[0]);
    has_line(
        &out(&o),
        &format!("COMPROMISED SEAT @0 (letter B) {DATE}: take no address from shapes {list}"),
    );
    has_line(
        &out(&o),
        &format!(
            "Treat as stolen (recommended): take no address from shapes {list}, label every copy of every card of this set (below), sweep in the order above, then make a successor replacing seats @0"
        ),
    );
    // HN1 with HN: shape 0's id is on both cards, once.
    let hn = hn();
    let hn1 = hn1(&hn);
    let (i1, i0) = (ids(&hn1), ids(&hn));
    assert_eq!(i1[0], i0[0], "HN1's shape 0 has HN's shape 0's id");
    let o = los_on(&[&hn1, &hn], "signer@0 --held @1");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "COMPROMISED SEAT @0 (letter B) {DATE}: take no address from shapes {}, {} and {}",
            i1[0], i1[1], i0[1]
        ),
    );
    // The hot seat: the shapes on each card that use that card's hot seat.
    let (_, x1, _) = hot_letters();
    has_line(
        &out(&o),
        &format!(
            "COMPROMISED SEAT @2 (letter {x1}) {DATE}: take no address from shapes {} and {}",
            i1[1], i0[1]
        ),
    );
}

#[test]
fn fj3_out_at46_clauses() {
    let n = n();
    let id = ids(&n);
    let head = "treated as stolen (or: not treated as stolen, because REASON)";
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "journal: DATE: the ms1 plate of F reported missing or taken; {head}; seats @2 compromised; shapes {} stopped",
            id[0]
        ),
    );
    let s1 = s_(&n);
    let o = los_on(&[&n, &s1], "ms1@2 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "journal: DATE: the ms1 plate of F reported missing or taken; {head}; shapes {} stopped",
            id[0]
        ),
    );
    // AT41's empty-<list> form, on the same run (review r1 I-3).
    has_line(
        &out(&o),
        &format!(
            "Treat as stolen (recommended): take no address from shapes {} and sweep in the order above; no seat of the live chain uses the ms1 plate of F, so no successor is needed",
            id[0]
        ),
    );
    let o = los_on(&[&n], "card --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!("journal: DATE: a card copy reported missing or taken; {head}"),
    );
}

#[test]
fn fj3_out_at42_root_rerun() {
    let rn = rn();
    let o = los_on(&[&rn], "root --root-letters B,D --held @0");
    exit(&o, 0);
    let line = o_line(&o, "If you are certain no one has the root plate: ");
    let spans = v_spans(&line);
    assert_eq!(spans, ["--destroyed root"], "AT42's one command part");
    let add = shell_words(&spans[0]);
    // Appended, as printed: the both-forms refusal (fails closed).
    let mut v = los_args(&[&rn], "root --root-letters B,D --held @0");
    v.extend(add.iter().cloned());
    v_refused(
        &los(&v),
        2,
        "`root` is named both plain and with `--destroyed`: name it once, plain unless you know it was destroyed",
    );
    // In place of `root`: the run goes on, and no plain-item line prints.
    let mut v = los_args(&[&rn], "--root-letters B,D --held @0");
    v.extend(add);
    let o = los(&v);
    exit(&o, 0);
    o_none(
        &o,
        &[
            "EMERGENCY",
            "Not an emergency",
            "Treat as stolen",
            "If you are certain",
            "COMPROMISED SEAT",
        ],
    );
}

#[test]
fn fj3_out_at42_item_kinds() {
    let n = n();
    let o = los_on(&[&n], "@1 journal mk1@1 --held @0");
    exit(&o, 0);
    in_order(
        &out(&o),
        &[
            "If you are certain no one has seed C: engrave a new ms1 plate of C from a signer that shows its words, or make a successor when convenient".to_owned(),
            "If you are certain no one has the journal: nothing moves; write it in the journal".to_owned(),
            "If you are certain no one has an mk1 plate of seat @1: nothing moves; write it in the journal".to_owned(),
        ],
    );
    o_none(&o, &["This is privacy only"]);
    let hs = hs();
    // Both named: no copy is left to make a new one from (errata E161).
    let o = los_on(&[&hs], "ms1@E signer@E --held @0");
    exit(&o, 0);
    let no_copy = "no plate or signer of E that `mr` knows of is left to make a new copy from: look for one, and until you have it send nothing more to a shape that uses E; if you find none, make a successor without E";
    in_order(
        &out(&o),
        &[
            format!("If you are certain no one has the ms1 plate of E: {no_copy}"),
            format!("If you are certain no one has the signer holding E: {no_copy}"),
        ],
    );
    let o = los_on(&[&hs], "ms1@E --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "If you are certain no one has the ms1 plate of E: engrave a new ms1 plate of E from a signer that shows its words, or make a successor when convenient",
    );
    let o = los_on(&[&hs], "signer@E --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "If you are certain no one has the signer holding E: {}",
            o_signer_form('E')
        ),
    );
    // (run what you print) the signer form's procedure page.
    let line = o_line(&o, "If you are certain no one has the signer holding E: ");
    let spans = v_spans(&line);
    assert_eq!(spans, ["mr procedure restoring-from-the-root-plate"]);
    let cmd = shell_words(&spans[0]);
    assert_eq!(cmd[0], "mr");
    let page = mr(&cmd[1..]);
    exit(&page, 0);
    assert!(!out(&page).is_empty(), "the page prints");
}

#[test]
fn fj3_out_o_order() {
    let hn = hn();
    let o = los_on(&[&hn], "signer@0 --held @1");
    exit(&o, 0);
    o_order(
        &o,
        &[
            "EMERGENCY.",
            "Whoever holds the signer holding B can also spend",
            "your hot wallet's seed",
            "sweep order:",
            "Treat as stolen",
            "If you are certain",
            "COMPROMISED SEAT @0",
            "COMPROMISED SEAT @2",
            "journal: DATE: the signer holding B reported missing or taken",
            O_AT49,
            "Was anything else stored with",
        ],
    );
    assert_eq!(
        out_lines(&o).last().map(String::as_str),
        Some(format!("Was anything else stored with the signer holding B? {O_AT51_TAIL}").as_str()),
        "AT51 last:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_out_plain_and_destroyed_words() {
    let n = n();
    // `--destroyed` items alone: no plain-item line; AT51 names them.
    let o = los_on(&[&n], "--destroyed ms1@0 --held @0");
    exit(&o, 0);
    o_none(
        &o,
        &[
            "EMERGENCY",
            "Not an emergency",
            "Treat as stolen",
            "This is privacy only",
            "If you are certain",
            "COMPROMISED SEAT",
            "Everything stored",
            "sweep order:",
        ],
    );
    lacks(&out(&o), "reported missing or taken");
    assert_eq!(
        out_lines(&o).last().map(String::as_str),
        Some(format!("Was anything else stored with the ms1 plate of B? {O_AT51_TAIL}").as_str()),
    );
    // Both kinds: the plain lines read the plain items alone; AT51 reads
    // the plain items, then the `--destroyed` ones.
    let o = los_on(&[&n], "ms1@2 --destroyed ms1@0 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        "Not an emergency today. Whoever holds the ms1 plate of F cannot spend any shape alone.",
    );
    let id = ids(&n);
    has_line(
        &out(&o),
        &format!(
            "journal: DATE: the ms1 plate of F reported missing or taken; treated as stolen (or: not treated as stolen, because REASON); seats @2 compromised; shapes {} stopped",
            id[0]
        ),
    );
    assert_eq!(
        out_lines(&o).last().map(String::as_str),
        Some(format!("Was anything else stored with the ms1 plate of F and the ms1 plate of B? {O_AT51_TAIL}").as_str()),
    );
    // A gone seat (B: its ms1 plate and a signer destroyed, B not held) is
    // not a compromised seat: AT41's and AT46's <list> hold @2 alone.
    let o = los_on(
        &[&n],
        "ms1@2 --destroyed ms1@0 --destroyed signer@0 --held @1",
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "Treat as stolen (recommended): take no address from shapes {}, label every copy of every card of this set (below), sweep in the order above, then make a successor replacing seats @2",
            id[0]
        ),
    );
    has_line(
        &out(&o),
        &format!(
            "journal: DATE: the ms1 plate of F reported missing or taken; treated as stolen (or: not treated as stolen, because REASON); seats @2 compromised; shapes {} stopped",
            id[0]
        ),
    );
}

// ---- section G's rows: the destroyed items, carriers and gone seats -------

/// TRACE's `no seat is left …` line (spec §5f item 5).
const G_NO_SEAT_GONE: &str =
    "no seat is left without a plate or signer: every shape spends as before";

#[test]
fn fj3_destroyed_never() {
    let n1p = n1p();
    let o = los_on(
        &[&n1p],
        "--destroyed ms1@0 --destroyed signer@0 --held none",
    );
    g_in_order(
        &o,
        &[
            "shape 0: never spendable again: its funds are lost",
            "then make a successor replacing seats @0",
            "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again with `--held @0` in place of `--held none`, and B is not gone",
        ],
    );
    g_no_line_starting(&o, "sweep shape ");
}

#[test]
fn fj3_destroyed_plate_only() {
    let n = n();
    let o = los_on(&[&n], "--destroyed ms1@0 --held @0");
    g_in_order(&o, &[G_NO_SEAT_GONE]);
    has_line(
        &out(&o),
        "B now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now",
    );
    has_line(
        &out(&o),
        "journal: DATE: the ms1 plate of B destroyed; seats @0 left only on signers",
    );
    assert_eq!(g_count(&o, "next:"), 0, "no AT47:\n{}", out(&o));
    let o = los_on(&[&n], "--destroyed ms1@2 --held @0");
    g_in_order(
        &o,
        &["F now exists only on its holder's signer: tell them to engrave a plate now"],
    );
}

#[test]
fn fj3_destroyed_root() {
    let rn = rn();
    let o = los_on(&[&rn], "--destroyed root --root-letters B,D --held @0");
    g_in_order(&o, &[G_NO_SEAT_GONE]);
    lacks(&out(&o), "counted as gone");
    has_line(
        &out(&o),
        "B now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now",
    );
    has_line(
        &out(&o),
        "D now exists only on its holder's signer, unless their kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists D does): tell them to engrave a plate now if not",
    );
    assert_eq!(g_count(&o, "next:"), 0, "no AT47:\n{}", out(&o));
    // A named `ms1@` is a plate of a root-made seed (Q4 D; J3 plan review r1
    // L I-2, row 6): RN, `ms1@0` plain with B's root and signer destroyed:
    // B keeps its own ms1 plate, so no seat is gone.
    let o = los_on(
        &[&rn],
        "ms1@0 --destroyed root --destroyed signer@0 --root-letters B,D --held @1",
    );
    exit(&o, 0);
    // B's plate is stolen and its signer destroyed: every named carrier is out
    // of reach, so its seat is missing (errata E161).
    has_line(
        &out(&o),
        "seat @0 (letter B): counted as missing: every plate of it and a signer holding it are named here as lost, stolen or destroyed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not missing",
    );
    lacks(
        &out(&o),
        "no seat is left without a plate or signer: every shape spends as before",
    );
    lacks(&out(&o), "counted as gone");
}

#[test]
fn fj3_destroyed_signer_only() {
    let n = n();
    let o = los_on(&[&n], "--destroyed signer@1 --held @0");
    g_in_order(
        &o,
        &["C's signer is gone: restore a new signer from C's ms1 plate"],
    );
    let rn = rn();
    let o = los_on(&[&rn], "--destroyed signer@0 --root-letters B,D --held @0");
    g_in_order(
        &o,
        &[
            "B's signer is gone: restore a new signer from the root plate on the offline computer (see `mr procedure restoring-from-the-root-plate`), or its own ms1 plate where a kit other than the creator's holds one",
        ],
    );
}

#[test]
fn fj3_destroyed_rerun_adding_held() {
    let rn = rn();
    let args = los_args(
        &[&rn],
        "--destroyed root --destroyed signer@0 --root-letters B,D --held @1",
    );
    let o = los(&args);
    // Run what you print: the counted-as-gone line's <rerun>, "adding
    // `--held @0`", appended as a second flag.
    let line = g_line(&o, "seat @0 (letter B): counted as gone: ");
    let add = g_words_of(&line, "--held", 0);
    assert_eq!(add, s(&["--held", "@0"]), "the printed re-run's flag");
    let mut again = args.clone();
    again.extend(add);
    let o = los(&again);
    g_in_order(&o, &["you hold seats @0 and @1", G_NO_SEAT_GONE]);
    lacks(&out(&o), "counted as gone");
    assert_eq!(g_count(&o, "next:"), 0, "no AT47:\n{}", out(&o));
}

#[test]
fn fj3_destroyed_root_letters_clause() {
    let rn = rn();
    let o = los_on(&[&rn], "--destroyed ms1@1 --destroyed signer@1 --held none");
    g_in_order(
        &o,
        &[
            "seat @1 (letter D): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made D, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds D, on a signer or its own ms1 plate, runs this again with `--held @1` in place of `--held none`, and D is not gone",
        ],
    );
}

#[test]
fn fj3_destroyed_held_is_carrier() {
    let rn = rn();
    let o = los_on(
        &[&rn],
        "--destroyed root --destroyed signer@0 --root-letters B,D --held @0",
    );
    g_in_order(&o, &[G_NO_SEAT_GONE]);
    lacks(&out(&o), "counted as gone");
    assert_eq!(g_count(&o, "next:"), 0, "no AT47:\n{}", out(&o));
    has_line(
        &out(&o),
        "B now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now",
    );
    has_line(
        &out(&o),
        "D now exists only on its holder's signer, unless their kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists D does): tell them to engrave a plate now if not",
    );
}

#[test]
fn fj3_carriers_held_signer() {
    let n1p = n1p();
    let args = los_args(
        &[&n1p],
        "--destroyed ms1@0 --destroyed signer@0 --held none",
    );
    let o = los(&args);
    // Run what you print: `fj3_destroyed_never`'s <rerun>, "with `--held
    // @0` in place of `--held none`".
    let line = g_line(&o, "seat @0 (letter B): counted as gone: ");
    let new = g_words_of(&line, "--held", 0);
    let old = g_words_of(&line, "--held", 1);
    assert_eq!(new, s(&["--held", "@0"]), "the re-run's flag");
    assert_eq!(old, s(&["--held", "none"]), "the flag it replaces");
    let o = los(&g_replace(&args, &old, &new));
    g_in_order(&o, &[G_NO_SEAT_GONE]);
    lacks(&out(&o), "never spendable again");
    assert_eq!(g_count(&o, "next:"), 0, "no AT47:\n{}", out(&o));
    has_line(
        &out(&o),
        "B now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now",
    );
    // The same command with `--held @0` appended after `--held none`.
    let mut both = args.clone();
    both.extend(new);
    v_refused(
        &los(&both),
        2,
        "`--held none` names no seat: give it alone, or only the seats you hold",
    );
}

#[test]
fn fj3_at50_source_root_plate() {
    let rn = rn();
    let o = los_on(
        &[&rn],
        "--destroyed ms1@0 --destroyed signer@0 --root-letters B,D --held @1",
    );
    g_in_order(
        &o,
        &[
            G_NO_SEAT_GONE,
            "B's signer is gone: restore a new signer from the root plate on the offline computer (see `mr procedure restoring-from-the-root-plate`)",
            "seat @1 (letter D): assumed safe, since you did not name it",
        ],
    );
    lacks(&out(&o), ", or its own ms1 plate");
}

#[test]
fn fj3_destroyed_item_lines() {
    let hn = hn();
    for items in ["--destroyed hot --held @0", "hot --held @0,@1"] {
        let o = los_on(&[&hn], items);
        exit(&o, 0);
        lacks(
            &out(&o),
            "seat @2 (hot): assumed safe, since you did not name it",
        );
    }
    let o = los_on(&[&hn], "--destroyed hot --held @0");
    g_in_order(
        &o,
        &[
            "`--destroyed`: if anyone could have reached the hot device before it was destroyed, run again without `--destroyed`",
            "the hot device is gone: set up the hot wallet again on a new device from B's same child",
        ],
    );
    assert_eq!(g_count(&o, "next:"), 0, "no AT47:\n{}", out(&o));
    let n = n();
    let o = los_on(&[&n], "--destroyed card --held @0");
    g_in_order(
        &o,
        &[
            "`--destroyed`: if anyone could have reached a card copy before it was destroyed, run again without `--destroyed`",
            "`card`: make a copy from another kit",
        ],
    );
    let o = los_on(&[&n], "--destroyed journal --held @0");
    g_in_order(
        &o,
        &[
            "`--destroyed`: if anyone could have reached the journal before it was destroyed, run again without `--destroyed`",
            "`journal`: rewrite it from your kit notes and cards",
        ],
    );
}

#[test]
fn fj3_destroyed_hot_parent_compromised() {
    let hn = hn();
    let o = los_on(&[&hn], "signer@0 --destroyed hot --held @1");
    g_in_order(
        &o,
        &[
            "`--destroyed`: if anyone could have reached the hot device before it was destroyed, run again without `--destroyed`",
            "the hot device is gone: the successor's new hot child replaces it (below)",
        ],
    );
    lacks(&out(&o), "same child");
}

#[test]
fn fj3_held_hot_seat_not_parent() {
    let hn = hn();
    let o = los_on(&[&hn], "--destroyed root --root-letters B,D --held @2");
    g_in_order(
        &o,
        &[
            G_NO_SEAT_GONE,
            "B now exists only on its holder's signer, unless their kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists B does): tell them to engrave a plate now if not",
            "D now exists only on its holder's signer, unless their kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists D does): tell them to engrave a plate now if not",
        ],
    );
    assert_eq!(
        g_count(
            &o,
            "B now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now"
        ),
        0,
        "`@2` held is not B held:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_carriers_held_hot_seat() {
    let hs = hs();
    let o = los_on(
        &[&hs],
        "--destroyed ms1@E --destroyed signer@E --destroyed hot --held @2",
    );
    g_in_order(&o, &[G_NO_SEAT_GONE]);
    g_no_line_starting(&o, "seat @2 (hot): counted as gone");
    g_no_line_starting(&o, "shape 0:");
    g_no_line_starting(&o, "shape 1:");
}

#[test]
fn fj3_hot_counted_as_gone_line() {
    let hs = hs();
    let args = los_args(
        &[&hs],
        "--destroyed ms1@E --destroyed signer@E --destroyed hot --held none",
    );
    let o = los(&args);
    g_in_order(
        &o,
        &[
            "you hold no seat of this card",
            "shape 1: still spendable now by B (its B path)",
            "sweep shape 1 now by its B path",
            "then make a successor replacing seats @2",
            "seat @2 (hot): counted as gone: its parent E's plates and a signer holding it, and the hot device, are destroyed; whoever still holds the hot child's own ms1 plate runs this again with `--held @2` in place of `--held none`, and the hot seat is not gone",
        ],
    );
    g_no_line_starting(&o, "shape 0:");
    let gone_lines = out_lines(&o)
        .iter()
        .filter(|l| l.contains("counted as gone"))
        .count();
    assert_eq!(gone_lines, 1, "only the hot seat's line:\n{}", out(&o));
    // Its printed re-run is `fj3_carriers_held_hot_seat`'s command.
    let line = g_line(&o, "seat @2 (hot): counted as gone: ");
    let new = g_words_of(&line, "--held", 0);
    let old = g_words_of(&line, "--held", 1);
    assert_eq!(new, s(&["--held", "@2"]), "the re-run's flag");
    let o = los(&g_replace(&args, &old, &new));
    g_in_order(&o, &[G_NO_SEAT_GONE]);
    g_no_line_starting(&o, "seat @2 (hot): counted as gone");
}

#[test]
fn fj3_destroyed_root_letters_rerun() {
    let rn = rn();
    let args = los_args(&[&rn], "--destroyed ms1@1 --destroyed signer@1 --held none");
    let o = los(&args);
    // Run what you print: the clause names the `--root-letters` values of
    // the line "later cards …" in the kit notes of this set's newest card
    // (RN), as printed; added as RN's creator kit prints them (B,D).
    let line = g_line(&o, "seat @1 (letter D): counted as gone: ");
    holds(
        &line,
        "run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed;",
    );
    let flags = crate::w14s1_cli::v_later_root_letters(&rn);
    assert_eq!(flags, s(&["--root-letters", "B,D"]));
    let mut again = args.clone();
    again.extend(flags);
    let o = los(&again);
    g_in_order(
        &o,
        &[
            G_NO_SEAT_GONE,
            "D's signer is gone: restore a new signer from the root plate on the offline computer (see `mr procedure restoring-from-the-root-plate`)",
        ],
    );
    lacks(&out(&o), "counted as gone");
    lacks(&out(&o), ", or its own ms1 plate");
    assert_eq!(g_count(&o, "next:"), 0, "no AT47:\n{}", out(&o));
}

#[test]
fn fj3_destroyed_at43_time_forms() {
    let gt = g_gt();
    let o = los_on(&[&gt], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    g_in_order(
        &o,
        &[
            "shape 0: frozen until time 1,950,000,000 (≈ 2031-10-17), then spendable by C (its C path)",
            "shape 1: spendable by C 360 days after each deposit (its C path)",
            "shape 2: frozen until height 1,001,000, then spendable by C 52,560 blocks (328 to 402 days) after each deposit (its C path)",
            "then make a successor replacing seats @0",
        ],
    );
    g_no_line_starting(&o, "sweep shape ");
    // AT43 reads the surviving seats at the members (e_s, s): on OD, e_0 =
    // 1, whose C path opens at height 1,051,560 (member (0, 0)'s is open).
    let od = od();
    let o = los_on(&[&od], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    g_in_order(
        &o,
        &["shape 0: frozen until height 1,051,560, then spendable by C (its C path)"],
    );
}

#[test]
fn fj3_destroyed_gone_why_forms() {
    let rn = rn();
    // A root-made seed whose own ms1 plate an `ms1@` item names: the ms1
    // form, and no `--root-letters` clause (the run has `--root-letters`).
    let o = los_on(
        &[&rn],
        "--destroyed root --destroyed ms1@0 --destroyed signer@0 --root-letters B,D --held @1",
    );
    g_in_order(
        &o,
        &[
            "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not gone",
        ],
    );
    // A seed that is not root-made on a run with `--root-letters`: no
    // clause.
    let o = los_on(
        &[&rn],
        "--destroyed ms1@1 --destroyed signer@1 --root-letters B --held none",
    );
    g_in_order(
        &o,
        &[
            "seat @1 (letter D): counted as gone: its ms1 plate and a signer holding it are destroyed; whoever still holds D, on a signer or its own ms1 plate, runs this again with `--held @1` in place of `--held none`, and D is not gone",
        ],
    );
}

#[test]
fn fj3_hot_gone_three_conditions() {
    let hs = hs();
    // The parent E keeps a carrier (its signer): the hot seat is not gone.
    let o = los_on(&[&hs], "--destroyed ms1@E --destroyed hot --held none");
    g_in_order(
        &o,
        &[
            G_NO_SEAT_GONE,
            "the hot device is gone: set up the hot wallet again on a new device from E's same child",
            "E now exists only on its holder's signer: tell them to engrave a plate now",
        ],
    );
    g_no_line_starting(&o, "seat @2 (hot): counted as gone");
    // `hot` not destroyed: the hot seat is not gone, no AT43 line, no
    // successor line (r2 M-1), and no AT50 line for E (no carrier left).
    let o = los_on(&[&hs], "--destroyed ms1@E --destroyed signer@E --held none");
    g_in_order(&o, &[G_NO_SEAT_GONE]);
    g_no_line_starting(&o, "seat @2 (hot): counted as gone");
    g_no_line_starting(&o, "shape 0:");
    g_no_line_starting(&o, "shape 1:");
    g_no_line_starting(&o, "then make a successor");
    g_no_line_starting(&o, "E now exists only");
    // `--destroyed hot` makes the hot seat gone only on a card whose hot
    // entry is the positional card's child (J3 plan review r1 L I-2, row 5):
    // HN with `--card <HN1>`, B's plate and signer and the hot device
    // destroyed: HN1's hot seat (child F) still spends.
    let hn = hn();
    let hn1 = hn1(&hn);
    let o = los_on(
        &[&hn, &hn1],
        "--destroyed hot --destroyed ms1@0 --destroyed signer@0 --held @1",
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "shape 1 of card {}: still spendable now by F (its F path)",
            hn1.digest
        ),
    );
    has_line(
        &out(&o),
        &format!("sweep shape 1 of card {} now by its F path", hn1.digest),
    );
}

#[test]
fn fj3_at50_forms_order() {
    let hn = hn();
    // B fills seats @0 and @2 (the hot parent): its line prints once, at
    // @0, before seat @1's.
    let o = los_on(&[&hn], "--destroyed ms1@0 --held @1");
    let b = "B now exists only on its holder's signer: tell them to engrave a plate now";
    g_in_order(
        &o,
        &[
            b,
            "seat @1 (letter D): assumed safe, since you did not name it",
        ],
    );
    assert_eq!(g_count(&o, b), 1, "B's line once:\n{}", out(&o));
    g_no_line_starting(&o, "seat @2 (hot)");
    // A seat named plain prints no AT50 line, though its seed has no plate
    // left.
    let n = n();
    let o = los_on(&[&n], "signer@0 --destroyed ms1@0 --held @1");
    g_in_order(
        &o,
        &["seat @1 (letter C): assumed safe, since you did not name it"],
    );
    g_no_line_starting(&o, "B now exists");
    g_no_line_starting(&o, "seat @0 (letter B): assumed safe");
    // A root-made seed whose own ms1 plate an `ms1@` item names: the plain
    // form; B, held, the "your signer" form.
    let rn = rn();
    let o = los_on(
        &[&rn],
        "--destroyed root --destroyed ms1@1 --root-letters B,D --held @0",
    );
    g_in_order(
        &o,
        &[
            "B now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now",
            "D now exists only on its holder's signer: tell them to engrave a plate now",
        ],
    );
    lacks(&out(&o), "whose role lists D does");
}

#[test]
fn fj3_destroyed_at44_at46_forms() {
    let n = n();
    let o = los_on(
        &[&n],
        "--destroyed ms1@0 --destroyed signer@0 --destroyed card --held @1",
    );
    g_in_order(
        &o,
        &[
            "`--destroyed`: if anyone could have reached the ms1 plate of B, the signer holding B and a card copy before it was destroyed, run again without `--destroyed`",
            "`card`: make a copy from another kit",
            "journal: DATE: the ms1 plate of B, the signer holding B and a card copy destroyed; seats none left only on signers; seats @0 left with no plate or signer",
        ],
    );
    let o = los_on(&[&n], "--destroyed card --held @0");
    g_in_order(
        &o,
        &[
            G_NO_SEAT_GONE,
            "journal: DATE: a card copy destroyed; seats none left only on signers",
        ],
    );
    let hn = hn();
    let o = los_on(&[&hn], "--destroyed ms1@0 --held @1");
    g_in_order(
        &o,
        &["journal: DATE: the ms1 plate of B destroyed; seats @0 left only on signers"],
    );
    let o = los_on(&[&n], "--destroyed mk1@1 --held @0");
    g_in_order(
        &o,
        &[
            "`--destroyed`: if anyone could have reached an mk1 plate of seat @1 before it was destroyed, run again without `--destroyed`",
            "`mk1@1`: make a copy from another kit",
        ],
    );
}

#[test]
fn fj3_at46_both_kinds_order() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --destroyed card --held @0");
    crate::fj1_common::exit(&o, 0);
    let ls = out_lines(&o);
    let plain = ls
        .iter()
        .position(|l| l.starts_with("journal: DATE: the ms1 plate of F reported missing or taken"))
        .unwrap_or_else(|| panic!("no plain AT46 line in:\n{}", ls.join("\n")));
    let destroyed = ls
        .iter()
        .position(|l| l == "journal: DATE: a card copy destroyed; seats none left only on signers")
        .unwrap_or_else(|| panic!("no destroyed AT46 line in:\n{}", ls.join("\n")));
    assert!(
        plain < destroyed,
        "the plain line first:\n{}",
        ls.join("\n")
    );
}

#[test]
fn fj3_destroyed_lines_order() {
    let hn = hn();
    let o = los_on(
        &[&hn],
        "--destroyed ms1@0 --destroyed signer@0 --destroyed ms1@1 --destroyed signer@1 --destroyed hot --held none",
    );
    g_in_order(
        &o,
        &[
            "shape 0: never spendable again: its funds are lost",
            "shape 1: never spendable again: its funds are lost",
            "then make a successor replacing seats @0, @1 and @2",
            "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again with `--held @0` in place of `--held none`, and B is not gone",
            "seat @1 (letter D): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made D, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds D, on a signer or its own ms1 plate, runs this again with `--held @1` in place of `--held none`, and D is not gone",
            "seat @2 (hot): counted as gone: its parent B's plates and a signer holding it, and the hot device, are destroyed; whoever still holds the hot child's own ms1 plate runs this again with `--held @2` in place of `--held none`, and the hot seat is not gone",
            "`--destroyed`: if anyone could have reached the ms1 plate of B, the signer holding B, the ms1 plate of D, the signer holding D and the hot device before it was destroyed, run again without `--destroyed`",
            "the hot device is gone: the successor's new hot child replaces it (below)",
            "journal: DATE: the ms1 plate of B, the signer holding B, the ms1 plate of D, the signer holding D and the hot device destroyed; seats none left only on signers; seats @0, @1 and @2 left with no plate or signer",
        ],
    );
    let n = n();
    let o = los_on(&[&n], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    g_in_order(
        &o,
        &[
            "shape 0: still spendable now by C and F (its 2 of {B, C, F} path)",
            "shape 1: spendable by C 52,560 blocks (328 to 402 days) after each deposit (its C path)",
            "sweep shape 0 now by its 2 of {B, C, F} path",
            "then make a successor replacing seats @0",
            "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not gone",
            "`--destroyed`: if anyone could have reached the ms1 plate of B and the signer holding B before it was destroyed, run again without `--destroyed`",
        ],
    );
}

#[test]
fn fj3_destroyed_at43_several_cards() {
    let hn = hn();
    let ah = ah(&hn);
    let (x0, _, _) = hot_letters();
    let o = los_on(
        &[&hn, &ah],
        "--destroyed ms1@0 --destroyed signer@0 --held @1",
    );
    let d = &hn.digest;
    let da = &ah.digest;
    g_in_order(
        &o,
        &[
            &format!(
                "shape 0 of card {d}: spendable by D 52,560 blocks (328 to 402 days) after each deposit (its D path)"
            ),
            &format!("shape 1 of card {d}: still spendable now by {x0} (its {x0} path)"),
            &format!("shape 0 of card {da}: never spendable again: its funds are lost"),
            &format!("sweep shape 1 of card {d} now by its {x0} path"),
            "then make a successor replacing seats @0 and @2",
            "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not gone",
        ],
    );
    g_no_line_starting(&o, "shape 0:");
    g_no_line_starting(&o, "seat @2 (hot): counted as gone");
}

#[test]
fn fj3_destroyed_remedies_run() {
    // AT50's <source>: `mr procedure restoring-from-the-root-plate` runs.
    let rn = rn();
    let o = los_on(&[&rn], "--destroyed signer@0 --root-letters B,D --held @0");
    let line = g_line(&o, "B's signer is gone: ");
    let cmd = g_words_of(&line, "mr procedure", 0);
    assert_eq!(cmd[0], "mr", "a `mr` command: {cmd:?}");
    let p = mr(&cmd[1..]);
    exit(&p, 0);
    assert!(!out(&p).trim().is_empty(), "the page prints:\n{}", all(&p));
    // AT44's "run again without `--destroyed`" (r2 M-5): each `--destroyed
    // ITEM` given as the plain ITEM.
    let n = n();
    let args = los_args(&[&n], "--destroyed ms1@2 --held @0");
    let o = los(&args);
    let line = g_line(&o, "`--destroyed`: if anyone could have reached ");
    let flag = g_words_of(&line, "--destroyed", 1);
    assert_eq!(flag, s(&["--destroyed"]), "the flag AT44 says to drop");
    let again: Vec<String> = args.iter().filter(|x| **x != flag[0]).cloned().collect();
    let o = los(&again);
    g_in_order(
        &o,
        &[
            "seat @0 (letter B): assumed safe, since you did not name it",
            "seat @1 (letter C): assumed safe, since you did not name it",
        ],
    );
    g_no_line_starting(&o, "`--destroyed`:");
    lacks(&out(&o), "F now exists only");
    assert!(
        !out_lines(&o)
            .iter()
            .any(|l| l.starts_with("journal: DATE: ") && l.contains(" destroyed;")),
        "no destroyed journal line:\n{}",
        out(&o)
    );
}
#[test]
fn fj3_destroyed_at43_path_words() {
    let gw = g_gw();
    let o = los_on(&[&gw], "--destroyed ms1@2 --destroyed signer@2 --held @0");
    g_in_order(
        &o,
        &[
            "shape 0: still spendable now by B and C (its B and C path)",
            "shape 1: still spendable now by B and C (its 2 of {B, C, F} path)",
            "shape 2: still spendable now by B and C (its B and 1 of {C, F} path)",
            "sweep shape 0 now by its B and C path",
            "sweep shape 1 now by its 2 of {B, C, F} path",
            "sweep shape 2 now by its B and 1 of {C, F} path",
            "then make a successor replacing seats @2",
        ],
    );
    g_no_line_starting(&o, "shape 3:");
    let o = los_on(&[&gw], "--destroyed ms1@1 --destroyed signer@1 --held @0");
    g_in_order(
        &o,
        &[
            "shape 0: spendable by F 52,560 blocks (328 to 402 days) after each deposit (its F path)",
            "shape 3: spendable by B 52,560 blocks (328 to 402 days) after each deposit (its 1 of {B, C} path)",
        ],
    );
}

#[test]
fn fj3_destroyed_successor_line_empty() {
    let n = n();
    let sc = s_(&n);
    let o = los_on(
        &[&n, &sc],
        "--destroyed ms1@2 --destroyed signer@2 --held @0",
    );
    let d = &n.digest;
    g_in_order(
        &o,
        &[
            &format!(
                "shape 0 of card {d}: still spendable now by B and C (its 2 of {{B, C, F}} path)"
            ),
            &format!("sweep shape 0 of card {d} now by its 2 of {{B, C, F}} path"),
            "seat @2 (letter F): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made F, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds F, on a signer or its own ms1 plate, runs this again adding `--held @2`, and F is not gone",
        ],
    );
    g_no_line_starting(&o, "then make a successor");
    g_no_line_starting(&o, &format!("shape 1 of card {d}"));
    g_no_line_starting(&o, &format!("shape 0 of card {}", sc.digest));
}

// ---- section G's rows homed at step S (AT47 follows) ----------------------

#[test]
fn fj3_destroyed_at43() {
    let n = n();
    let o = los_on(&[&n], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    g_no_line_starting(&o, "EMERGENCY");
    g_no_line_starting(&o, "Not an emergency today");
    g_in_order(
        &o,
        &[
            "shape 0: still spendable now by C and F (its 2 of {B, C, F} path)",
            "shape 1: spendable by C 52,560 blocks (328 to 402 days) after each deposit (its C path)",
            "sweep shape 0 now by its 2 of {B, C, F} path",
            "then make a successor replacing seats @0",
            "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not gone",
            "`--destroyed`: if anyone could have reached the ms1 plate of B and the signer holding B before it was destroyed, run again without `--destroyed`",
            "journal: DATE: the ms1 plate of B and the signer holding B destroyed; seats none left only on signers; seats @0 left with no plate or signer",
            "next:",
        ],
    );
    // AT47 follows with <R> = @0.
    let ls = out_lines(&o);
    let next = ls.iter().position(|l| l == "next:").expect("next:");
    assert!(
        ls[next..].iter().any(|l| l.starts_with("seat @0: ")),
        "AT47's seat @0 line:\n{}",
        ls.join("\n")
    );
    g_no_line_starting(&o, "seat @1: ");
    g_no_line_starting(&o, "seat @2: ");
}

#[test]
fn fj3_destroyed_root_signer_gone() {
    let rn = rn();
    let o = los_on(
        &[&rn],
        "--destroyed root --destroyed signer@0 --root-letters B,D --held @1",
    );
    g_in_order(
        &o,
        &[
            "shape 0: spendable by D 52,560 blocks (328 to 402 days) after each deposit (its D path)",
            "then make a successor replacing seats @0",
            "seat @0 (letter B): counted as gone: its root plate and a signer holding it are destroyed, and `mr` cannot see whether a kit holds its own ms1 plate (the creator's kit holds none; a kit other than the creator's whose role lists B does); whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not gone",
            "`--destroyed`: if anyone could have reached the root plate and the signer holding B before it was destroyed, run again without `--destroyed`",
            "next:",
            "D now exists only on your signer, unless you hold its own ms1 plate: if you do not, engrave a plate now",
        ],
    );
    // AT47 follows with <R> = @0.
    let ls = out_lines(&o);
    let next = ls.iter().position(|l| l == "next:").expect("next:");
    assert!(
        ls[next..].iter().any(|l| l.starts_with("seat @0: ")),
        "AT47's seat @0 line:\n{}",
        ls.join("\n")
    );
    g_no_line_starting(&o, "seat @1: ");
}

#[test]
fn fj3_addendum_alone_gone_seat() {
    let hn = hn();
    let ah = ah(&hn);
    let o = los_on(&[&ah], "--destroyed ms1@3 --destroyed signer@3 --held @0");
    let at47 = format!(
        "card {} is an addendum of set {}: a successor replaces its base card's seats too: give the base card and every other card of this set with `--card`, and run again for the successor's command",
        ah.digest, hn.set_id
    );
    g_in_order(
        &o,
        &[
            "shape 0: never spendable again: its funds are lost",
            "then make a successor replacing seats @3",
            "seat @3 (letter G): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made G, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds G, on a signer or its own ms1 plate, runs this again adding `--held @3`, and G is not gone",
            "next:",
            &at47,
        ],
    );
    // AT47 prints nothing else: AT50's first line follows.
    let ls = out_lines(&o);
    let at = ls.iter().position(|l| *l == at47).expect("AT47's line");
    assert!(
        ls.get(at + 1)
            .is_some_and(|l| l == "seat @0 (letter B): assumed safe, since you did not name it"),
        "AT50 right after AT47's line:\n{}",
        ls.join("\n")
    );
}

/// TRACE `fj3_at50_hot_seat_below_parent` (spec §5f item 12, "Each seed's
/// line prints once, at the lowest seat it fills"; plan decision G-D7; J3
/// plan review r1 OG I-1). Mutation it kills: AT50 taking a seed's lowest
/// seat with the hot seat counted (`s.fills.first().and_then(|f|
/// f.first())`), which drops B's line when the hot seat @0 is below B's seat
/// @2 and is skipped (named plain), and prints it at @0 otherwise.
#[test]
fn fj3_at50_hot_seat_below_parent() {
    let hb = g_hb();
    let b = "B now exists only on its holder's signer: tell them to engrave a plate now";
    let d = "seat @1 (letter D): assumed safe, since you did not name it";
    for run in [
        "hot --destroyed ms1@2 --held @1",
        "--destroyed ms1@2 --held @1",
    ] {
        let o = los_on(&[&hb], run);
        exit(&o, 0);
        assert_eq!(g_count(&o, b), 1, "{run}: B's line once:\n{}", out(&o));
        let lines = out_lines(&o);
        let at = lines.iter().position(|l| l == d).expect("seat @1's line");
        assert_eq!(
            lines.get(at + 1).map(String::as_str),
            Some(b),
            "{run}: B's line right after seat @1's:\n{}",
            out(&o)
        );
    }
}
