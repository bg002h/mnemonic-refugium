//! FIX sweep-1122b (errata E96, E97, E98, E99): the rows of TRACE section "FIX
//! sweep-1122b (errata E96, E97, E98, E99)". Every fixture runs on signet.

use crate::fj1_common::*;
use crate::jf8_e_pr69::{args_with_md1, full, text};
use crate::jf8_f_pr70::*;
use crate::jf8_f_pr70::{child, run, xpub_of};
use crate::m11_common::code;
use crate::m13b_common::{Recipe, Up, W};
use mr_codec::Network;
use mr_codec::seeds::SeedLanguage;

fn sig(mut v: Vec<String>) -> Vec<String> {
    v.extend(s(&["--network", "signet"]));
    v
}

fn last_err(o: &std::process::Output) -> String {
    err(o).lines().last().unwrap_or("").to_owned()
}

/// Prints a run for debugging when `SW1122B_DUMP` is set.
fn dump(tag: &str, o: &std::process::Output) {
    if std::env::var_os("SW1122B_DUMP").is_some() {
        eprintln!(
            "{tag} exit={:?}\nSTDOUT:\n{}\nSTDERR:\n{}",
            o.status.code(),
            out(o),
            err(o)
        );
    }
}

/// J (hot=false) or JH (hot=true).
fn base_args(hot: bool, rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--shapes",
        &shapes(&[crate::root_fixtures::J1_TEMPLATE]),
        "--seat-map",
        "B,D",
    ]);
    if hot {
        v.extend(s(&["--hot-child", "D:24", "--first-hot-child", "D"]));
    }
    v.extend(s(&["--seeds", &words('D', 1), "--keys"]));
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(roles(rs));
    sig(v)
}

fn base(hot: bool) -> Made {
    let a = base_args(hot, &["alice=creator:B,D"]);
    let o = create_output(&a);
    made_from(&a, &o)
}

const SPENDS0: &str = "mr: heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@0): the heir never holds a path that spends today";
const SPENDS2: &str = "mr: heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@2): the heir never holds a path that spends today";
const EVERY: &str = "mr: heir bob's kit would hold every seat: the heir never holds every seed";
const BIP85: &str = "mr: heir bob lists seed D, the hot child's parent: seed D would be a BIP-85 root in an heir's kit, which holds the cheap hot wallet today (§1a)";

#[test]
fn sw1122b_addendum_heir_spends_base_today() {
    for hot in [false, true] {
        let c = create_output(&base_args(hot, &["alice=creator:B,D", "bob=heir:B"]));
        assert_eq!(c.status.code(), Some(2), "control hot={hot}");
        let b = base(hot);
        let o = create_output(&sig(add_seats_args(
            &b,
            &[],
            ('D', 1),
            &[('F', 2)],
            &["alice=creator:B,D,F", "bob=heir:B"],
        )));
        dump(&format!("ADD hot={hot}"), &o);
        assert_eq!(o.status.code(), Some(2), "hot={hot}");
        assert_eq!(
            last_err(&o),
            format!("{SPENDS0} (card {})", b.digest),
            "hot={hot}"
        );
        if !hot {
            let k = create_output(&sig(add_seats_args(
                &b,
                &[],
                ('D', 1),
                &[('F', 2)],
                &["alice=creator:B,D,F", "bob=heir:D"],
            )));
            assert_eq!(k.status.code(), Some(0), "control heir:D");
        }
    }
}

#[test]
fn sw1122b_addendum_heir_every_seat_of_base() {
    let b = base(false);
    let o = create_output(&sig(add_seats_args(
        &b,
        &[],
        ('D', 1),
        &[('F', 2)],
        &["alice=creator:B,D,F", "bob=heir:B,D"],
    )));
    dump("EVERY", &o);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(last_err(&o), EVERY);
}

fn a1_args(b: &Made, rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--addendum-to",
        &b.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(or_d(pk(@2),and_v(v:pkh(@1),older(52560))))"]),
        "--word1",
        &format!("@2={}", word1('F', 2)),
        "--keys",
    ]);
    v.extend([key('D', 1, 0), key('F', 2, 0)]);
    v.extend(roles(rs));
    sig(v)
}

#[test]
fn sw1122b_card_addendum_heir_spends_today() {
    let b = base(false);
    let c = create_output(&a1_args(&b, &["alice=creator:B,D,F", "bob=heir:F"]));
    assert_eq!(c.status.code(), Some(2), "control A1 heir F");
    let aa = a1_args(&b, &["alice=creator:B,D,F"]);
    let a1 = made_from(&aa, &create_output(&aa));
    let o = create_output(&sig(add_seats_args(
        &b,
        &[&a1],
        ('D', 1),
        &[('G', 3)],
        &["alice=creator:B,D,F,G", "bob=heir:F"],
    )));
    dump("A2 heir F", &o);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(last_err(&o), format!("{SPENDS2} (card {})", a1.digest));
    let k = create_output(&sig(add_seats_args(
        &b,
        &[&a1],
        ('D', 1),
        &[('G', 3)],
        &["alice=creator:B,D,F,G", "bob=heir:D"],
    )));
    assert_eq!(k.status.code(), Some(0), "control heir D");
    // A second live addendum given with `--card` (index 2 of the cards): A2's
    // shape spends G alone today, so heir G is refused on A3 at A2's @3.
    let mut a2a = s(&[
        "--addendum-to",
        &b.value(),
        "--card",
        &a1.value(),
        "--shapes",
        &shapes(&["wsh(or_d(pk(@3),and_v(v:pkh(@1),older(52560))))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    a2a.extend([key('D', 1, 0), key('G', 3, 0)]);
    a2a.extend(roles(&["alice=creator:B,D,F,G"]));
    let a2a = sig(a2a);
    let a2 = made_from(&a2a, &create_output(&a2a));
    let a3 = |rs: &[&str]| {
        create_output(&sig(add_seats_args(
            &b,
            &[&a1, &a2],
            ('D', 1),
            &[('H', 4)],
            rs,
        )))
    };
    let o = a3(&["alice=creator:B,D,F,G,H", "bob=heir:G"]);
    dump("A3 heir G", &o);
    assert_eq!(o.status.code(), Some(2), "second live addendum");
    assert!(
        last_err(&o).contains("at epoch 0 (@3)"),
        "got {}",
        last_err(&o)
    );
    let k = a3(&["alice=creator:B,D,F,G,H", "bob=heir:D"]);
    assert_eq!(k.status.code(), Some(0), "control A3 heir D");
}

fn succ(b: &Made, l: char, rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &b.value(),
        "--no-other-addenda",
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", word1(l, 1)),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key(l, 1, 1)]);
    v.extend(roles(rs));
    sig(v)
}

#[test]
fn sw1122b_successor_heir_lists_seatless_hot_parent() {
    let c = create_output(&base_args(true, &["alice=creator:B,D", "bob=heir:D"]));
    assert_eq!(c.status.code(), Some(2));
    assert_eq!(last_err(&c), BIP85);
    let b = base(true);
    let k = create_output(&succ(&b, 'D', &["alice=creator:B,D"]));
    assert_eq!(k.status.code(), Some(0), "control");
    let o = create_output(&succ(&b, 'D', &["alice=creator:B,D", "bob=heir:D"]));
    dump("SUCC D", &o);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(last_err(&o), BIP85);
    let o = create_output(&succ(&b, 'G', &["alice=creator:B,G", "bob=heir:D"]));
    dump("SUCC G", &o);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(last_err(&o), BIP85);
}

// ---- item 3 ----

fn c1(keyed_hot: bool) -> (Up, Vec<String>) {
    let mut u = oh_record();
    u.network = Network::Signet;
    u.keyed = if keyed_hot { vec![0, 1] } else { vec![1] };
    let p0 = u.path(0);
    let p1 = u.path(1);
    let child_at_1 = xpub_of(&child(0), &p1);
    let md1 = md1_with(
        &u,
        &[(1, child_at_1)],
        &[(0, Some(fp_g())), (1, Some(fp_b()))],
    );
    if !keyed_hot {
        u.witness = W::Raw(vec![
            "--witness-descriptor".into(),
            witness_of(&u, &[(0, xpub_of(&child(0), &p0)), (1, child_at_1)]),
        ]);
    }
    (u, md1)
}

fn c1_upgrade(keyed_hot: bool) -> std::process::Output {
    let (u, md1) = c1(keyed_hot);
    let mut a = args_with_md1(&u, &md1);
    a.extend(record_flags(&u, 0, None));
    run(&a)
}

fn loud(i: u8, c: &str) -> String {
    format!(
        "seat {i}: the md1 declares fingerprint {c} here and nothing in this run checks its key: its holder's check below is the only check"
    )
}

fn check_above(o: &std::process::Output, i: u8, c: &str, letter: char) {
    let so = out(o);
    let lines: Vec<&str> = so.lines().collect();
    let l = loud(i, c);
    let hits: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, x)| x.trim() == l)
        .map(|(k, _)| k)
        .collect();
    assert_eq!(hits.len(), 1, "exactly once {l}:\n{so}");
    let next = lines[hits[0] + 1].trim();
    assert!(
        next.starts_with(&format!(
            "seat {i}: letter {letter} typed, not checked against a seed"
        )),
        "next: {next}"
    );
}

#[test]
fn sw1122b_upgrade_unchecked_keyed_seat_line() {
    for kh in [true, false] {
        let o = c1_upgrade(kh);
        dump(&format!("C1 keyed_hot={kh}"), &o);
        code(&o, 0);
        check_above(&o, 1, "bb5fc9ca", 'B');
        assert!(!out(&o).contains("seat 0: the md1 declares"), "hot seat 0");
    }
    let mut u = full();
    u.network = Network::Signet;
    u.seed_over
        .insert(1, Recipe::of(0, SeedLanguage::English, ""));
    u.seat_map_off = true;
    let u = u.with(&["--seat-map", "A,B"]);
    let md1 = md1_with(&u, &[], &[(1, Some(fp_b()))]);
    let o = run(&args_with_md1(&u, &md1));
    dump("C2", &o);
    code(&o, 0);
    check_above(&o, 0, "472e815c", 'A');
    check_above(&o, 1, "bb5fc9ca", 'B');
    // No line where the md1 does not key the seat (declared, unkeyed), nor
    // where it declares 00000000 (keyed): seat 0 is keyed and declared in both.
    for (tag, keyed, zero) in [("unkeyed", vec![0], false), ("zero", vec![0, 1], true)] {
        let mut u = Up::new(crate::m13b_common::OH).roles(&["alice=creator:A", "bob=cosigner:B"]);
        u.network = Network::Signet;
        u.keyed = keyed;
        if zero {
            u.fp_over.insert(1, Some([0; 4]));
        }
        let o = u.run();
        dump(tag, &o);
        code(&o, 0);
        check_above(&o, 0, "472e815c", 'A');
        assert!(
            !out(&o).contains("seat 1: the md1 declares"),
            "{tag}:\n{}",
            out(&o)
        );
    }
}

#[test]
fn sw1122b_holder_check_names_wrong_card() {
    let o = c1_upgrade(true);
    code(&o, 0);
    // The card's own printed check for seat 1, run as printed: the typed
    // line's `mr verify … --seat-lines "THEIR_KIT_SEAT_LINES"`, the file
    // holding Bob's kit's "seat key:" lines, Bob's seed at its prompt.
    let line = crate::jf8_c_r1::typed_line(&o, 1);
    assert!(
        line.contains(
            "`mr verify --network signet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"`"
        ),
        "{line}"
    );
    let lines: Vec<String> = text(&o)
        .lines()
        .map(|l| l.trim_start())
        .filter(|l| l.starts_with("seat key: "))
        .map(str::to_owned)
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sw1122b_seat_lines");
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let file = dir.join("bob.txt");
    std::fs::write(&file, lines.join("\n") + "\n").expect("seat lines");
    let v = crate::fj1_common::fill(
        &crate::fj1_common::span_args(&line, "mr verify "),
        &[
            ("THEIR_KIT_SEAT_LINES", vec![file.display().to_string()]),
            ("THEIR_OWN_SEED", vec![crate::fj1_common::ms1(&m13b(1))]),
        ],
    );
    let o2 = crate::fj1_common::run(&v);
    dump("SEATLINES", &o2);
    code(&o2, 1);
    assert!(err(&o2).contains("mr: seat @1: seed 1 derives another xpub: a wrong seed or passphrase (check the seed words and its passphrase (no passphrase was given)), a line copied wrong, or the card's key at this seat is not seed 1's (the card is wrong: deposit nothing to it)"), "{}", err(&o2));
    wrong_card_verify_refused(&o);
}

/// `mr verify <card> --network signet --seeds -` with Bob's seed, typed here (not a printed command).
fn wrong_card_verify_refused(o: &std::process::Output) {
    let stdin = format!("{}\n", m13b(1).words_text().as_str());
    let card = crate::m13a_common::card_strings(o);
    let mut v = vec!["verify".to_owned()];
    v.extend(card);
    v.extend(s(&["--network", "signet", "--seeds", "-"]));
    let o3 = crate::m13a_common::run_with_stdin(&v, &stdin);
    dump("VERIFY", &o3);
    code(&o3, 1);
    assert!(err(&o3).contains("mr: seat 1: the card carries its xpub and seed 1 derives another: a wrong plate, a wrong seed or a wrong passphrase (drop it or fix it), or the card's key at this seat is not seed 1's (the card is wrong: deposit nothing to it)"), "{}", err(&o3));
}

// ---- item 4 ----

fn o1(seeds: bool) -> std::process::Output {
    use crate::m13a_common::run_with_stdin;
    use crate::root_fixtures::{self, FX3, FX4};
    let mut j = root_fixtures::j4();
    j.roots = vec![&FX3, &FX4];
    j.shapes_file = Some("template wsh(multi(2,@0,@1))\nslots none\n\ntemplate wsh(or_d(pk(@2),multi(2,@0,@1)))\nslots none\n".to_owned());
    j.seat_map = "B,E,hot".into();
    j.roles = vec!["alice=creator:B,E".to_owned()];
    j.keys_from_children(Network::Signet, "");
    let stdin = format!("{}Alice's phone\n", j.stdin(&["", ""]));
    let mut a = j.create_args("signet", true);
    if seeds {
        let b = root_fixtures::child_seed(&FX3, 'B', Network::Signet, "", "");
        a.extend(["--seeds".to_owned(), b.words_text().to_string()]);
    }
    run_with_stdin(&a, &stdin)
}

#[test]
fn sw1122b_root_report_hot_seat_shape() {
    for sd in [true, false] {
        let o = o1(sd);
        dump(&format!("ROOT seeds={sd}"), &o);
        code(&o, 0);
        assert!(
            out(&o).contains("root 1's children alone spend shape 1 at once"),
            "seeds={sd}"
        );
        if !sd {
            assert!(!out(&o).contains("root 2's children alone spend"));
        }
    }
}

/// J: J1 template (B alone spends @0 today), B,D, signet.
fn j_args(rs: &[&str]) -> Vec<String> {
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
    v.extend(roles(rs));
    sig(v)
}

/// Room successor of J: one shape where B never spends alone.
fn room_args(j: &Made, rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &j.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&["wsh(and_v(v:pk(@0),pk(@1)))"]),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('D', 1, 1)]);
    v.extend(roles(rs));
    sig(v)
}

/// The control: J refuses heir B (spends today). The successor, whose own
/// shape B cannot spend alone, must refuse heir B too while J's funds are
/// unswept (Brian 2026-11-22 "successors refuse exactly like base cards
/// and addenda"). RED if it exits 0 with seed B's ms1 plate in kit bob.
#[test]
fn sw1122b_successor_heir_spends_predecessor_today() {
    let bad = create_output(&j_args(&["alice=creator:B,D", "bob=heir:B"]));
    dump("Q1 J-HEIR-B", &bad);
    assert_eq!(bad.status.code(), Some(2), "control: J refuses heir B");
    let ja = j_args(&["alice=creator:B,D"]);
    let jo = create_output(&ja);
    dump("Q1 J", &jo);
    let j = made_from(&ja, &jo);
    let ok = create_output(&room_args(&j, &["alice=creator:B,D"]));
    dump("Q1 R", &ok);
    assert_eq!(ok.status.code(), Some(0), "control: successor without heir");
    let ra = room_args(&j, &["alice=creator:B,D", "bob=heir:B"]);
    let o = create_output(&ra);
    dump("Q1 R-HEIR-B", &o);
    assert_eq!(
        o.status.code(),
        Some(2),
        "successor admits heir B whose seed alone spends predecessor J today"
    );
}

/// Room successor of J that replaces @0 (B) with G: J's @0 is B's key, so
/// heir G holds nothing on J. Reading J through the NEW card's letters would
/// refuse heir G falsely (G at @0 "spends J today"); read through J's own
/// letters it must exit 0. Same shape as `room_args`, @0 replaced.
fn room_g_args(j: &Made, rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &j.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&["wsh(and_v(v:pk(@0),pk(@1)))"]),
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", word1('G', 0)),
        "--keys",
    ]);
    v.extend([key('G', 0, 1), key('D', 1, 1)]);
    v.extend(roles(rs));
    sig(v)
}

#[test]
fn sw1122b_successor_replaced_seat_reads_its_own_letters() {
    let ja = j_args(&["alice=creator:B,D"]);
    let jo = create_output(&ja);
    let j = made_from(&ja, &jo);
    let ok = create_output(&room_g_args(&j, &["alice=creator:G,D"]));
    dump("Q1G R", &ok);
    assert_eq!(ok.status.code(), Some(0), "control: replaced successor");
    let o = create_output(&room_g_args(&j, &["alice=creator:G,D", "bob=heir:G"]));
    dump("Q1G R-HEIR-G", &o);
    assert_eq!(o.status.code(), Some(0), "heir G holds nothing on J");
}
fn hs2_args(rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),older(52560))))"]),
        "--seat-map",
        "hot,B,D",
        "--hot-child",
        "E:24",
        "--hot",
        "@0",
        "--first-hot-child",
        "E",
        "--seeds",
        &words('E', NO_SEAT),
        "--keys",
    ]);
    v.extend([key('B', 1, 0), key('D', 2, 0)]);
    v.extend(roles(rs));
    sig(v)
}

fn hs2_succ(n: &Made, shape: &str, rs: &[&str]) -> Vec<String> {
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&[shape]),
        "--word1",
        &format!("@3={}", word1('F', 3)),
        "--hot-child",
        "E:24",
        "--seeds",
        &words('E', NO_SEAT),
        "--keys",
    ]);
    v.extend([key('B', 1, 1), key('D', 2, 1), key('F', 3, 0)]);
    v.extend(roles(rs));
    sig(v)
}

const HS2_SUCC_SHAPE: &str = "wsh(or_d(pk(@0),and_v(v:multi(3,@1,@2,@3),older(52560))))";

/// The room successor of HS2 (hot child E:24 kept, seat F added), with `bob`'s
/// role and `--heir-holds-hot-path`.
fn hs2_succ_flag(n: &Made, rs: &[&str]) -> Vec<String> {
    let mut v = hs2_succ(n, HS2_SUCC_SHAPE, rs);
    v.push("--heir-holds-hot-path".to_owned());
    v
}

#[test]
fn sw1122b_successor_heir_hot_token_every_seat() {
    let a = hs2_args(&["alice=creator:B,D,E"]);
    let n = made_from(&a, &create_output(&a));
    let mut base = hs2_args(&["alice=creator:B,D,E", "bob=heir:B,D,hot"]);
    base.push("--heir-holds-hot-path".to_owned());
    let o = create_output(&base);
    assert_eq!(o.status.code(), Some(2), "base card refuses heir B,D,hot");
    assert_eq!(last_err(&o), EVERY);
    let o = create_output(&hs2_succ_flag(
        &n,
        &["alice=creator:B,D,E,F", "bob=heir:B,D,hot"],
    ));
    assert_eq!(o.status.code(), Some(2), "successor refuses heir B,D,hot");
    assert_eq!(last_err(&o), EVERY);
    // The over-refusal guard: D and the hot token do not hold every seat.
    let mut base = hs2_args(&["alice=creator:B,D,E", "bob=heir:D,hot"]);
    base.push("--heir-holds-hot-path".to_owned());
    assert_eq!(create_output(&base).status.code(), Some(0), "base control");
    let o = create_output(&hs2_succ_flag(
        &n,
        &["alice=creator:B,D,E,F", "bob=heir:D,hot"],
    ));
    assert_eq!(o.status.code(), Some(0), "successor control");
    // A successor whose hot seat is replaced by a child of ANOTHER parent (H,
    // not E): `hot` does not hold the predecessor's hot seat, so heir
    // B,D,hot holds neither every seat of HS2 nor of the successor (F, H
    // missing): exit 0, as the base card reads it. With F added the heir
    // does hold every seat of the successor: exit 1.
    let other = |rs: &[&str]| {
        let mut v = hs2_succ_flag(&n, rs);
        let i = v
            .iter()
            .position(|x| x == "--hot-child")
            .expect("hot-child");
        v[i + 1] = "H:24".to_owned();
        let j = v.iter().position(|x| x == "--seeds").expect("seeds");
        v[j + 1] = words('H', NO_SEAT);
        let first = ["--replace", "@0", "--first-hot-child", "H"];
        v.splice(j..j, first.iter().map(|x| (*x).to_owned()));
        create_output(&v)
    };
    let o = other(&["alice=creator:B,D,F,H", "bob=heir:B,D,hot"]);
    dump("HS2 other parent", &o);
    assert_eq!(o.status.code(), Some(0), "other parent: no over-refusal");
    let o = other(&["alice=creator:B,D,F,H", "bob=heir:B,D,F,hot"]);
    assert_eq!(o.status.code(), Some(2), "other parent, every seat");
    assert_eq!(last_err(&o), EVERY);
}

/// Spec S1-1: the spend-today test reads the new card's own shapes first, then
/// the live cards. Room successor of J with a third seat H whose lone key
/// spends the NEW card today at @2; heir B,H also holds J's @0: the refusal
/// names the new card's (@2), not the predecessor's (@0).
#[test]
fn sw1122b_successor_own_shape_refusal_first() {
    let ja = j_args(&["alice=creator:B,D"]);
    let j = made_from(&ja, &create_output(&ja));
    let mut v = s(&[
        "--supersedes",
        &j.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&["wsh(andor(multi(2,@0,@1),older(52560),pk(@2)))"]),
        "--seat-map",
        "B,D,H",
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('D', 1, 1), key('H', 2, 0)]);
    v.extend(roles(&["alice=creator:B,D,H", "bob=heir:B,H"]));
    let o = create_output(&sig(v));
    dump("OWN-FIRST", &o);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        last_err(&o).contains("at epoch 0 (@2)"),
        "got {}",
        last_err(&o)
    );
}
