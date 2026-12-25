//! FIX sweep-1122c (errata E100): the rows of TRACE section "FIX sweep-1122c
//! (errata E100)". A retired card given counts for the heir tests (Brian
//! 2026-11-22: "if you can or could have held a key to spend a coin, it
//! counts"). Every fixture runs on signet.

use crate::fj1_common::*;

fn sig(mut v: Vec<String>) -> Vec<String> {
    v.extend(s(&["--network", "signet"]));
    v
}

fn last_err(o: &std::process::Output) -> String {
    err(o).lines().last().unwrap_or("").to_owned()
}

/// Prints a run for debugging when `SW1122C_DUMP` is set.
fn dump(tag: &str, o: &std::process::Output) {
    if std::env::var_os("SW1122C_DUMP").is_some() {
        eprintln!(
            "{tag} exit={:?}\nSTDOUT:\n{}\nSTDERR:\n{}",
            o.status.code(),
            out(o),
            err(o)
        );
    }
}

const SPENDS0: &str = "mr: heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@0): the heir never holds a path that spends today";
const SPENDS2: &str = "mr: heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@2): the heir never holds a path that spends today";
const SPENDS3: &str = "mr: heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@3): the heir never holds a path that spends today";
const EVERY: &str = "mr: heir bob's kit would hold every seat: the heir never holds every seed";

/// The successor's one shape: B never spends it alone, B and D never hold
/// every seat of it.
const S_SHAPE: &str = "wsh(and_v(v:pk(@0),multi(2,@1,@2)))";

/// J: the J1 template (seed B alone spends @0 today), seats B,D.
fn j() -> Made {
    let mut v = s(&[
        "--shapes",
        &shapes(&[crate::root_fixtures::J1_TEMPLATE]),
        "--seat-map",
        "B,D",
        "--seeds",
        &words('D', 1),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(roles(&["alice=creator:B,D"]));
    let a = sig(v);
    let o = create_output(&a);
    dump("J", &o);
    made_from(&a, &o)
}

/// A1: an addendum of J adding F at @2 (seed F alone spends @2 today).
fn a1(j: &Made) -> Made {
    let mut v = s(&[
        "--addendum-to",
        &j.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(or_d(pk(@2),and_v(v:pkh(@1),older(52560))))"]),
        "--word1",
        &format!("@2={}", word1('F', 2)),
        "--keys",
    ]);
    v.extend([key('D', 1, 0), key('F', 2, 0)]);
    v.extend(roles(&["alice=creator:B,D,F"]));
    let a = sig(v);
    let o = create_output(&a);
    dump("A1", &o);
    made_from(&a, &o)
}

/// S: the room successor of J (and of A1, when given), shape `S_SHAPE`.
/// Without A1, F is a new seat at @2 (round 0); with A1, @2 is A1's seat F.
fn s_card(j: &Made, a1: Option<&Made>) -> Made {
    let mut v = s(&["--supersedes", &j.value()]);
    match a1 {
        Some(c) => v.extend(s(&["--card", &c.value()])),
        None => v.push("--no-other-addenda".to_owned()),
    }
    v.extend(s(&["--room", "16", "--shapes", &shapes(&[S_SHAPE])]));
    if a1.is_none() {
        v.extend(s(&["--word1", &format!("@2={}", word1('F', 2))]));
    }
    v.push("--keys".to_owned());
    v.extend([
        key('B', 0, 1),
        key('D', 1, 1),
        key('F', 2, if a1.is_some() { 1 } else { 0 }),
    ]);
    v.extend(roles(&["alice=creator:B,D,F"]));
    let a = sig(v);
    let o = create_output(&a);
    dump("S", &o);
    made_from(&a, &o)
}

/// An addendum of S, given the retired cards `retired`, adding G at @3:
/// `wsh(multi(2,@2,@3))`, F at its round on S.
fn add_to_s(sc: &Made, retired: &[&Made], f_round: u32, rs: &[&str]) -> Vec<String> {
    let mut v = s(&["--addendum-to", &sc.value(), "--no-other-addenda"]);
    for c in retired {
        v.extend(s(&["--card", &c.value()]));
    }
    v.extend(s(&[
        "--no-other-retired-cards",
        "--shapes",
        &shapes(&["wsh(multi(2,@2,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]));
    v.extend([key('F', 2, f_round), key('G', 3, 0)]);
    v.extend(roles(rs));
    sig(v)
}

/// A room successor of S (J retired), shape `S_SHAPE`.
fn succ_of_s(j: &Made, sc: &Made, rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &sc.value(),
        "--no-other-addenda",
        "--card",
        &j.value(),
        "--no-other-retired-cards",
        "--room",
        "16",
        "--shapes",
        &shapes(&[S_SHAPE]),
        "--keys",
    ]);
    v.extend([key('B', 0, 2), key('D', 1, 2), key('F', 2, 1)]);
    v.extend(roles(rs));
    sig(v)
}

/// J refuses heir B (control); an addendum of J's successor S, J given as
/// retired, must refuse heir B too: seed B alone spends J's unswept coins.
/// RED if it exits 0.
#[test]
fn sw1122c_addendum_heir_spends_retired_today() {
    let jc = j();
    let sc = s_card(&jc, None);
    let ok = create_output(&add_to_s(&sc, &[&jc], 0, &["alice=creator:B,D,F,G"]));
    dump("ADD-S", &ok);
    assert_eq!(ok.status.code(), Some(0), "control: addendum without heir");
    let o = create_output(&add_to_s(
        &sc,
        &[&jc],
        0,
        &["alice=creator:B,D,F,G", "bob=heir:B"],
    ));
    dump("ADD-S-HEIR-B", &o);
    assert_eq!(
        o.status.code(),
        Some(2),
        "an heir whose seed alone spends retired J today is admitted"
    );
    assert_eq!(last_err(&o), format!("{SPENDS0} (card {})", jc.digest));
}

/// The every-seat test reads the retired card too: B and D hold every seat
/// of J's shape (not of S's or the addendum's). RED if it exits 0; the
/// exact line catches a build that reads the retired card in the spend-today
/// loop only (it would print the spends-today text).
#[test]
fn sw1122c_addendum_heir_every_seat_of_retired() {
    let jc = j();
    let sc = s_card(&jc, None);
    let o = create_output(&add_to_s(
        &sc,
        &[&jc],
        0,
        &["alice=creator:B,D,F,G", "bob=heir:B,D"],
    ));
    dump("ADD-S-HEIR-BD", &o);
    assert_eq!(o.status.code(), Some(2), "heir B,D holds every seat of J");
    assert_eq!(last_err(&o), EVERY);
}

/// A successor of S (J retired, given with `--card`) refuses heir B. RED if
/// it exits 0.
#[test]
fn sw1122c_successor_heir_spends_retired_today() {
    let jc = j();
    let sc = s_card(&jc, None);
    let ok = create_output(&succ_of_s(&jc, &sc, &["alice=creator:B,D,F"]));
    dump("SS", &ok);
    assert_eq!(ok.status.code(), Some(0), "control: successor without heir");
    let o = create_output(&succ_of_s(&jc, &sc, &["alice=creator:B,D,F", "bob=heir:B"]));
    dump("SS-HEIR-B", &o);
    assert_eq!(
        o.status.code(),
        Some(2),
        "a successor admits heir B whose seed alone spends retired J today"
    );
    assert_eq!(last_err(&o), format!("{SPENDS0} (card {})", jc.digest));
}

/// A retired addendum counts too: A1 (seed F alone spends @2) is retired
/// with J once S replaces J. An addendum of S, given J and A1, refuses heir
/// F. A1 with heir F refuses (control). RED if it exits 0.
#[test]
fn sw1122c_retired_addendum_heir_spends_today() {
    let jc = j();
    let ac = a1(&jc);
    let sc = s_card(&jc, Some(&ac));
    let ok = create_output(&add_to_s(&sc, &[&jc, &ac], 1, &["alice=creator:B,D,F,G"]));
    dump("ADD-S2", &ok);
    assert_eq!(ok.status.code(), Some(0), "control: addendum without heir");
    let o = create_output(&add_to_s(
        &sc,
        &[&jc, &ac],
        1,
        &["alice=creator:B,D,F,G", "bob=heir:F"],
    ));
    dump("ADD-S2-HEIR-F", &o);
    assert_eq!(
        o.status.code(),
        Some(2),
        "an heir whose seed alone spends retired A1 today is admitted"
    );
    assert_eq!(last_err(&o), format!("{SPENDS2} (card {})", ac.digest));
}

/// Over-refusal guard: seed D spends J only after its delay, so heir D is
/// admitted on the addendum of S with J given (not RED: master exits 0).
#[test]
fn sw1122c_retired_card_delay_path_admitted() {
    let jc = j();
    let sc = s_card(&jc, None);
    let o = create_output(&add_to_s(
        &sc,
        &[&jc],
        0,
        &["alice=creator:B,D,F,G", "bob=heir:D"],
    ));
    dump("ADD-S-HEIR-D", &o);
    assert_eq!(
        o.status.code(),
        Some(0),
        "heir D spends J only after its delay"
    );
}

/// A live addendum of S (J given as retired) adding G at @3: seed G alone
/// spends @3 today.
fn a_live(sc: &Made, jc: &Made) -> Made {
    let mut v = s(&[
        "--addendum-to",
        &sc.value(),
        "--no-other-addenda",
        "--card",
        &jc.value(),
        "--no-other-retired-cards",
        "--shapes",
        &shapes(&["wsh(or_d(pk(@3),and_v(v:pkh(@2),older(52560))))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    v.extend([key('F', 2, 0), key('G', 3, 0)]);
    v.extend(roles(&["alice=creator:B,D,F,G"]));
    let a = sig(v);
    let o = create_output(&a);
    dump("A-LIVE", &o);
    made_from(&a, &o)
}

/// The live cards are read before the retired ones, whatever the order
/// given: retired J is given before the live addendum A, heir B,G spends
/// both today, and the refusal names A's path (@3), not J's (@0). Not RED
/// (master reads no retired card); it catches a build that reads the cards
/// given in the order given.
#[test]
fn sw1122c_live_cards_read_before_retired() {
    let jc = j();
    let sc = s_card(&jc, None);
    let ac = a_live(&sc, &jc);
    let mut v = s(&[
        "--addendum-to",
        &sc.value(),
        "--card",
        &jc.value(),
        "--card",
        &ac.value(),
        "--no-other-retired-cards",
        "--shapes",
        &shapes(&["wsh(multi(2,@2,@4))"]),
        "--word1",
        &format!("@4={}", word1('H', 4)),
        "--keys",
    ]);
    v.extend([key('F', 2, 0), key('H', 4, 0)]);
    v.extend(roles(&["alice=creator:B,D,F,G,H", "bob=heir:B,G"]));
    let o = create_output(&sig(v));
    dump("ADD-S3-HEIR-BG", &o);
    assert_eq!(o.status.code(), Some(2), "heir B,G spends A and J today");
    assert_eq!(last_err(&o), format!("{SPENDS3} (card {})", ac.digest));
}

/// The older of two retired cards counts, in either given order: retired J
/// and A1 given, heir B (seed B alone spends J at @0) is refused.
#[test]
fn sw1122c_older_retired_card_read() {
    let jc = j();
    let ac = a1(&jc);
    let sc = s_card(&jc, Some(&ac));
    for order in [[&jc, &ac], [&ac, &jc]] {
        let o = create_output(&add_to_s(
            &sc,
            &order,
            1,
            &["alice=creator:B,D,F,G", "bob=heir:B"],
        ));
        dump("OLDER", &o);
        assert_eq!(
            o.status.code(),
            Some(2),
            "heir B (spends retired J) admitted"
        );
        assert_eq!(last_err(&o), format!("{SPENDS0} (card {})", jc.digest));
    }
}

/// A card retired through another successor counts (secret M/N B4,
/// `mr-sw1122c-row-transitive-retired`): J -> S -> T, an addendum of T given
/// J and S (either order) refuses heir B, whose seed alone spends J at @0
/// today. Not RED: the head reads `Chain::is_retired` transitively.
#[test]
fn mr_sw1122c_row_transitive_retired() {
    let jc = j();
    let sc = s_card(&jc, None);
    let t_args = succ_of_s(&jc, &sc, &["alice=creator:B,D,F"]);
    let t_out = create_output(&t_args);
    dump("T", &t_out);
    assert_eq!(t_out.status.code(), Some(0), "T, the successor of S");
    let tc = made_from(&t_args, &t_out);
    for order in [[&jc, &sc], [&sc, &jc]] {
        let ok = create_output(&add_to_s(&tc, &order, 1, &["alice=creator:B,D,F,G"]));
        dump("ADD-T", &ok);
        assert_eq!(ok.status.code(), Some(0), "control: addendum of T, no heir");
        let o = create_output(&add_to_s(
            &tc,
            &order,
            1,
            &["alice=creator:B,D,F,G", "bob=heir:B"],
        ));
        dump("ADD-T-HEIR-B", &o);
        assert_eq!(
            o.status.code(),
            Some(2),
            "heir B (spends J, retired through S) admitted"
        );
        assert_eq!(last_err(&o), format!("{SPENDS0} (card {})", jc.digest));
    }
}
