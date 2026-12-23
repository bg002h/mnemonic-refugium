//! FIX xr current chain (`design/FIX_xr_current_chain.md`; xhigh review
//! s6 I-3 + s5 I-1): on a set with an addendum among the cards given, the
//! `mr current` commands `current` prints for an open row's qualifying rows,
//! and the one `member`'s deadline refusal prints, carry `--card` with each
//! other card of that set given (spec §5d *`export` on a chain*), so, run as
//! printed, they answer at the set-wide e_hi the run itself read (spec §7
//! *Recovery*).

use crate::current_chain_address::{H, NTD_BLOCK, T, answer, printed_current};
use crate::fj1_common::*;

/// `current --shape 0 --slot 1 --lead 30d` on the base card with `add` as
/// `--card`, at the fixture tip.
fn current_on_set(base: &Made, add: &Made) -> std::process::Output {
    let c = Cmd::new("current")
        .card(base)
        .net()
        .flag_card(add)
        .with(&["--shape", "0", "--slot", "1", "--lead", "30d"])
        .tip();
    run(&c.0)
}

/// `member` on the set (positional NTD, `--card` AQD) at epoch 0, slot 0,
/// at the tip [`H`]/[`T`].
fn member_on_set(ntd: &Made, aqd: &Made) -> std::process::Output {
    let c = Cmd::new("member")
        .card(ntd)
        .net()
        .flag_card(aqd)
        .with(&["--epoch", "0", "--slot", "0"])
        .with(&["--height", H, "--time", T])
        .seeds(&[words('B', 0), words('C', 1), words('F', 2)]);
    run(&c.0)
}

/// `current --shape 0 --slot 1 --lead 30d --min-lead 36h` on the base card
/// alone, at height 1,259,800: 200 blocks before epoch 0's deadline, more
/// than a day's lead (160 blocks at 540 s), less than 36 hours' (240).
fn current_min_lead_36h(base: &Made) -> std::process::Output {
    let c = Cmd::new("current")
        .card(base)
        .net()
        .with(&["--shape", "0", "--slot", "1", "--lead", "30d"])
        .with(&["--min-lead", "36h"])
        .with(&["--height", "1259800", "--time", "2055880000"]);
    run(&c.0)
}

/// `current` on the set (positional base with an open row, `--card` its
/// addendum), asked for the open row: the first qualifying row's `mr
/// current` command, run as printed, answers as the run with the addendum
/// given does.
#[test]
fn current_chain_current_row_command_answers_as_the_set() {
    let rows = crate::root_fixtures::write_shapes_file("add-wait:5000 open\nadd-wait:5000 keep\n");
    let b0 = format!(
        "template wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1260000))))\nslots {rows}\ndelta-blocks 52560"
    );
    let mut args = with_shapes(nt_args(&[]), &[b0.as_str(), NT_BLOCKS[1]]);
    args.extend(s(&["--open-slot", "--reorder-slot", "--lockup-slot"]));
    let base = create(&args);
    let add = create(&with_shapes(a_args(&base, &[]), &[AQ_BLOCK]));
    let o = current_on_set(&base, &add);
    exit(&o, 0);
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

/// `member`'s deadline refusal on the set (positional NTD, `--card` AQD):
/// "to hand out a member of this slot, take its epoch from `mr current …`",
/// run as printed, answers as the run with AQD given does.
#[test]
fn current_chain_member_deadline_command_answers_as_the_set() {
    let ntd = create(&with_shapes(nt_args(&[]), &[NTD_BLOCK, NT_BLOCKS[1]]));
    let aqd = create(&with_shapes(a_args(&ntd, &[]), &[AQ_BLOCK]));
    let o = member_on_set(&ntd, &aqd);
    exit(&o, 8);
    let e = err(&o);
    let line = e
        .lines()
        .find(|l| l.contains("take its epoch from `mr current "))
        .unwrap_or_else(|| panic!("no `mr current` line in:\n{e}"))
        .to_owned();
    let argv = printed_current(&line, "30y");
    let printed = mr(&argv);
    exit(&printed, 0);
    let mut with_card = argv.clone();
    with_card.extend(["--card".to_owned(), aqd.value()]);
    let set = mr(&with_card);
    exit(&set, 0);
    assert_eq!(answer(&printed, 0), answer(&set, 0), "{line}");
}

/// `current --min-lead 36h` on a card with an open row (xhigh review s6
/// M-2): the qualifying row's `mr current` command carries `--min-lead` as
/// given, so, run as printed with a lead below it (`1d`), it answers as the
/// run's own floor does (epoch 1 here, where `--min-lead 1` answered epoch
/// 0, a lead of one day): `current` never offers a lead below `--min-lead`.
#[test]
fn current_chain_current_row_command_keeps_min_lead() {
    let rows = crate::root_fixtures::write_shapes_file("add-wait:5000 open\nadd-wait:5000 keep\n");
    let b0 = format!(
        "template wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1260000))))\nslots {rows}\ndelta-blocks 52560"
    );
    let mut args = with_shapes(nt_args(&[]), &[b0.as_str(), NT_BLOCKS[1]]);
    args.extend(s(&["--open-slot", "--reorder-slot", "--lockup-slot"]));
    let base = create(&args);
    let o = current_min_lead_36h(&base);
    exit(&o, 0);
    let t = all(&o);
    let line = t
        .lines()
        .find(|l| l.contains("`mr current ") && l.contains("--lead L --slot"))
        .unwrap_or_else(|| panic!("no row command in:\n{t}"))
        .to_owned();
    let argv = printed_current(&line, "1d");
    let slot: usize = argv
        .iter()
        .position(|w| w == "--slot")
        .and_then(|i| argv.get(i + 1))
        .and_then(|v| v.parse().ok())
        .expect("a slot");
    let printed = mr(&argv);
    exit(&printed, 0);
    let mut floor = argv.clone();
    let at = floor
        .iter()
        .position(|w| w == "--min-lead")
        .unwrap_or_else(|| panic!("no --min-lead in {line}"));
    floor[at + 1] = "36h".to_owned();
    let with_floor = mr(&floor);
    exit(&with_floor, 0);
    assert_eq!(answer(&printed, slot), answer(&with_floor, slot), "{line}");
}
