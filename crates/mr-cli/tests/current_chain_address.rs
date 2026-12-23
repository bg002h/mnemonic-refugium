//! FIX xr current chain (`design/FIX_xr_current_chain.md`; xhigh review
//! s5 I-1 + s6 I-3): on a set with an addendum among the cards given, the
//! `mr current` command `address` prints, and the one `create
//! --addendum-to` prints, carry `--card` with each other card of that set
//! given (spec §5d *`export` on a chain*), so, run as printed, they answer
//! at the set-wide e_hi the run itself read (spec §7 *Recovery*), not at
//! the positional card's own.

use crate::fj1_common::*;

/// NT with an absolute deadline in shape 0 (so `address` has a deadline
/// guardrail that prints a `mr current` command).
pub(crate) const NTD_BLOCK: &str = "template wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1260000))))\nslots none\ndelta-blocks 52560";

/// A's block with Δ = 105,120 blocks, twice NT's.
const AQ2_BLOCK: &str = "wsh(multi(2,@0,@3))\nepochs\ndelta-blocks 105120\nanchor-height 1000000";

/// A tip 1,000 blocks before epoch 0's deadline (testnet: the tip check only
/// warns).
pub(crate) const H: &str = "1259000";
pub(crate) const T: &str = "2055400000";

/// The first printed `` `mr current …` `` command of `text`, as argv
/// without `mr`, `L` replaced by `lead`, split as a shell splits it: a
/// double-quoted value (`--card "mr1… mr1…"`, a card of two or more
/// strings) is one word.
pub(crate) fn printed_current(text: &str, lead: &str) -> Vec<String> {
    let at = text
        .find("`mr current ")
        .unwrap_or_else(|| panic!("no printed `mr current` command in:\n{text}"));
    let cmd = text[at..].split('`').nth(1).expect("a command");
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut have = false;
    for ch in cmd.chars() {
        if ch == '"' {
            quoted = !quoted;
            have = true;
        } else if ch.is_whitespace() && !quoted {
            if have {
                words.push(std::mem::take(&mut cur));
                have = false;
            }
        } else {
            cur.push(ch);
            have = true;
        }
    }
    if have {
        words.push(cur);
    }
    words
        .into_iter()
        .skip(1)
        .map(|w| if w == "L" { lead.to_owned() } else { w })
        .collect()
}

/// The `slot <slot>: epoch` answer line of a `current` run.
pub(crate) fn answer(o: &std::process::Output, slot: usize) -> String {
    out(o)
        .lines()
        .find(|l| l.contains(&format!("slot {slot}: epoch")))
        .unwrap_or_else(|| panic!("no slot {slot} answer:\n{}", all(o)))
        .to_owned()
}

/// `address` on the set (positional NTD, `--card` AQD) at epoch 0, slot 0,
/// index 0, at the tip [`H`]/[`T`].
fn address_on_set(ntd: &Made, aqd: &Made) -> std::process::Output {
    let c = Cmd::new("address")
        .card(ntd)
        .net()
        .flag_card(aqd)
        .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
        .with(&["--height", H, "--time", T])
        .seeds(&[words('B', 0), words('C', 1), words('F', 2)]);
    run(&c.0)
}

/// `address`'s deadline refusal on the set (positional NTD, `--card` AQD)
/// prints a `mr current` command that, run as printed, answers as the run
/// with AQD given does.
#[test]
fn current_chain_address_command_answers_as_the_set() {
    let ntd = create(&with_shapes(nt_args(&[]), &[NTD_BLOCK, NT_BLOCKS[1]]));
    let aqd = create(&with_shapes(a_args(&ntd, &[]), &[AQ_BLOCK]));
    let o = address_on_set(&ntd, &aqd);
    exit(&o, 8);
    let e = err(&o);
    holds(&e, "take its epoch from `mr current ");
    let argv = printed_current(&e, "30y");
    let printed = mr(&argv);
    exit(&printed, 0);
    let mut with_card = argv.clone();
    with_card.extend(["--card".to_owned(), aqd.value()]);
    let set = mr(&with_card);
    exit(&set, 0);
    assert_eq!(
        answer(&printed, 0),
        answer(&set, 0),
        "the printed `mr current` command does not answer as the set does:\n{e}"
    );
}

/// `create --addendum-to`'s "choose your receiving epoch with `mr current
/// MR1_CARD …`" line: with MR1_CARD the new card and the placeholders
/// filled, it answers as the run with the parent given does.
#[test]
fn current_chain_create_addendum_command_answers_as_the_set() {
    let nt = nt();
    // An addendum whose Δ is twice NT's: its own e_hi is below NT's, so the
    // set-wide e_hi is above the addendum's own.
    let aq = create(&with_shapes(a_args(&nt, &[]), &[AQ2_BLOCK]));
    let line = aq
        .stdout
        .lines()
        .find(|l| l.contains("choose your receiving epoch with `mr current "))
        .unwrap_or_else(|| panic!("no choose line:\n{}", aq.stdout))
        .to_owned();
    let tip = tip();
    let mut argv: Vec<String> = Vec::new();
    for w in printed_current(&line, "30y") {
        match w.as_str() {
            "MR1_CARD" => argv.extend(aq.strings.iter().cloned()),
            "HEIGHT" => argv.push(tip[1].clone()),
            "TIME" => argv.push(tip[3].clone()),
            "LEAD" => argv.push("30y".to_owned()),
            _ => argv.push(w),
        }
    }
    let printed = mr(&argv);
    exit(&printed, 0);
    let mut with_card = argv.clone();
    with_card.extend(["--card".to_owned(), nt.value()]);
    let set = mr(&with_card);
    exit(&set, 0);
    assert_eq!(
        answer(&printed, 0),
        answer(&set, 0),
        "create's printed `mr current` command does not answer as the set does:\n{line}"
    );
}

/// `address --shape 0 --epoch 0 --slot 1 --index 0` on the set (positional
/// base with an open row, `--card` its addendum), at the fixture tip: its
/// open refusal prints the qualifying rows' `mr current` commands.
fn address_open_row_on_set(base: &Made, add: &Made) -> std::process::Output {
    let c = Cmd::new("address")
        .card(base)
        .net()
        .flag_card(add)
        .with(&[
            "--shape", "0", "--epoch", "0", "--slot", "1", "--index", "0",
        ])
        .tip()
        .seeds(&[words('B', 0), words('C', 1), words('F', 2)]);
    run(&c.0)
}

/// `address`'s open refusal on the set (positional base with an open row,
/// `--card` its addendum) at slot 1: the first qualifying row's `mr current`
/// command, run as printed, answers as that command with the addendum added.
#[test]
fn current_chain_address_open_row_command_answers_as_the_set() {
    let rows = crate::root_fixtures::write_shapes_file("add-wait:5000 open\nadd-wait:5000 keep\n");
    let b0 = format!(
        "template wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1260000))))\nslots {rows}\ndelta-blocks 52560"
    );
    let mut args = with_shapes(nt_args(&[]), &[b0.as_str(), NT_BLOCKS[1]]);
    args.extend(s(&["--open-slot", "--reorder-slot", "--lockup-slot"]));
    let base = create(&args);
    let add = create(&with_shapes(a_args(&base, &[]), &[AQ_BLOCK]));
    let o = address_open_row_on_set(&base, &add);
    exit(&o, 8);
    let t = all(&o);
    let line = t
        .lines()
        .find(|l| l.contains("`mr current ") && l.contains("--lead L --slot"))
        .unwrap_or_else(|| panic!("no row command in:\n{t}"))
        .to_owned();
    let argv = printed_current(&line, "30y");
    let slot: usize = argv
        .iter()
        .position(|w| w == "--slot")
        .and_then(|i| argv.get(i + 1))
        .and_then(|v| v.parse().ok())
        .expect("a slot");
    let printed = mr(&argv);
    exit(&printed, 0);
    let mut with_card = argv.clone();
    with_card.extend(["--card".to_owned(), add.value()]);
    let set = mr(&with_card);
    exit(&set, 0);
    assert_eq!(answer(&printed, slot), answer(&set, slot), "{line}");
}

/// `member` on the deadline fixture NTD (shape 0, epoch 0, slot 0) at the
/// tip [`H`]/[`T`], with `extra` flags: its deadline refusal prints a `mr
/// current` command.
fn member_with_flags(ntd: &Made, extra: &[&str]) -> std::process::Output {
    let c = Cmd::new("member")
        .card(ntd)
        .net()
        .with(&["--epoch", "0", "--slot", "0"])
        .with(&["--height", H, "--time", T])
        .with(extra)
        .seeds(&[words('B', 0), words('C', 1), words('F', 2)]);
    run(&c.0)
}

/// `member`'s deadline refusal prints the run's `--min-lead` in its `mr
/// current` command when it is not the default, and none when it is.
#[test]
fn current_chain_member_min_lead_printed_as_given() {
    let ntd = create(&with_shapes(nt_args(&[]), &[NTD_BLOCK, NT_BLOCKS[1]]));
    for (extra, want) in [(&["--min-lead", "7"][..], true), (&[][..], false)] {
        let o = member_with_flags(&ntd, extra);
        exit(&o, 8);
        let e = err(&o);
        let line = e
            .lines()
            .find(|l| l.contains("take its epoch from `mr current "))
            .unwrap_or_else(|| panic!("no line:\n{e}"))
            .to_owned();
        let argv = printed_current(&line, "30y");
        assert_eq!(argv.iter().any(|w| w == "--min-lead"), want, "{line}");
        if want {
            let at = argv.iter().position(|w| w == "--min-lead").unwrap();
            assert_eq!(argv[at + 1], "7", "{line}");
        }
    }
}

/// `create --supersedes --room` (a new set): the receiving-epoch line
/// carries no `--card` (spec §6: only `create --addendum-to` does).
#[test]
fn current_chain_create_successor_line_has_no_card() {
    let n = nt();
    let s_ = create(&s_args(&n, &s(&["--no-other-addenda"]), "bob=heir:C", &[]));
    let line = s_
        .stdout
        .lines()
        .find(|l| l.contains("choose your receiving epoch with `mr current "));
    if let Some(line) = line {
        assert!(!line.contains("--card"), "{line}");
    } else {
        panic!("no choose line:\n{}", s_.stdout);
    }
}

/// `export` of A, with its parent N and a card of another set: A's spend
/// line carries N only.
#[test]
fn current_chain_export_spend_line_carries_only_its_set() {
    let n = n();
    let a_ = a(&n);
    let other = np();
    let o = Cmd::new("export")
        .card(&a_)
        .net()
        .flag_card(&n)
        .flag_card(&other)
        .seeds(&[words('B', 0), words('G', 3)])
        .keys(&[n.plate(1), n.plate(2)])
        .with(&["--accept-unconfirmed-seeds"])
        .tip()
        .go();
    exit(&o, 0);
    holds(&text(&o), W6);
    let ls = lines(&out(&o));
    let mut seen = false;
    for (i, l) in ls.iter().enumerate() {
        if l.starts_with(&format!("spend line of [card {}", &a_.digest[..8])) {
            holds(&ls[i + 1], &format!("--card \"{}\"", n.value()));
            assert!(!ls[i + 1].contains(&other.value()), "{}", ls[i + 1]);
            seen = true;
        }
    }
    assert!(seen, "{}", out(&o));
}

/// `create --addendum-to A1 --card N` (N, A1, A2 of one set): A2's
/// receiving-epoch line carries `--card` for N and for A1 (the
/// `--addendum-to` card's set peers), so, run as printed, it answers as the
/// run with every card given does.
#[test]
fn current_chain_create_addendum_line_carries_the_set_peers() {
    let blocks = [
        "template wsh(multi(2,@0,@1,@2))\nslots none\nepochs\ndelta-blocks 105120\nanchor-height 1000000",
        NT_BLOCKS[1],
    ];
    let nt = create(&with_shapes(nt_args(&[]), &blocks));
    let a1 = create(&with_shapes(
        a_args(&nt, &[]),
        &["wsh(multi(2,@0,@3))\nepochs\ndelta-blocks 52560\nanchor-height 1000000"],
    ));
    let a2 = create(&with_shapes(
        a2_args(&nt, &a1, &[]),
        &["wsh(multi(2,@1,@3))\nepochs\ndelta-blocks 105120\nanchor-height 1000000"],
    ));
    let line = a2
        .stdout
        .lines()
        .find(|l| l.contains("choose your receiving epoch with `mr current "))
        .unwrap_or_else(|| panic!("no choose line:\n{}", a2.stdout))
        .to_owned();
    let tip = tip();
    let mut argv: Vec<String> = Vec::new();
    for w in printed_current(&line, "30y") {
        match w.as_str() {
            "MR1_CARD" => argv.extend(a2.strings.iter().cloned()),
            "HEIGHT" => argv.push(tip[1].clone()),
            "TIME" => argv.push(tip[3].clone()),
            "LEAD" => argv.push("30y".to_owned()),
            _ => argv.push(w),
        }
    }
    let printed = mr(&argv);
    exit(&printed, 0);
    let mut with = argv.clone();
    with.truncate(
        argv.iter()
            .position(|w| w == "--card")
            .unwrap_or(argv.len()),
    );
    with.extend([
        "--card".to_owned(),
        nt.value(),
        "--card".to_owned(),
        a1.value(),
    ]);
    let set = mr(&with);
    exit(&set, 0);
    assert_eq!(answer(&printed, 0), answer(&set, 0), "{line}");
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
