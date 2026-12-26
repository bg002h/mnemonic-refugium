//! Fold J slice J1's rows: the hot seat on a successor. One `#[test]` per TRACE row of
//! section "Fold J, slice J1" that the plan `design/PLAN_build_fold-j1.md`
//! §4.3 puts in this file, named as the row, written as its §4.1 says.

use crate::fj1_common::*;
use mr_codec::chain_text::{
    At82Reason, At85Input, HotClause, HotClauseIn, at15_hot_parent, at16_list, at77_hot_kept,
    at77_hot_same_parent, at80_parent_kept, at80_parent_replaced, at80_seatless,
    at80_seatless_fresh, at81, at82, at83, at84, at85_below, at85_own,
    kept_child_record_unconfirmed, kept_child_unconfirmed, kept_hot_child_warning,
    no_key_hot_chain,
};
use mr_codec::header::letter_char;

const NEW_PATH: &str = "m/270028'/1'/34'";

fn clause(c: HotClause, parent: char, new_parent: &str, fills: bool) -> HotClauseIn {
    HotClauseIn {
        clause: c,
        parent,
        new_parent: new_parent.to_owned(),
        len: 24,
        parent_fills_seat: fills,
        path: NEW_PATH.to_owned(),
        retire_index: None,
    }
}

/// `<HN base>`: `--supersedes <card> --no-other-addenda` and the roles `rs`.
fn base(card: &Made, rs: &[&str]) -> Vec<String> {
    let mut v = s(&["--supersedes", &card.value(), "--no-other-addenda"]);
    v.extend(roles(rs));
    v
}

fn hn_base(hn: &Made, extra: &[&str]) -> Vec<String> {
    let mut v = base(hn, &HN_ROLES);
    v.extend(s(extra));
    v
}

fn hs_base(hs: &Made, extra: &[&str]) -> Vec<String> {
    let mut v = base(hs, &["alice=creator:B,D,E", "bob=heir:D"]);
    v.extend(s(extra));
    v
}

/// `--keys @0=B0r0 @1=D1r0`.
fn keys0() -> Vec<String> {
    let mut v = vec!["--keys".to_owned()];
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v
}

/// HN's room successor (`--room 16 --shapes HN.shapes --keys @0=B0r1
/// @1=D1r1`), `extra` appended.
fn hn_room(hn: &Made, extra: &[&str]) -> Vec<String> {
    let mut v = hn_base(hn, &["--room", "16", "--shapes", &hn_shapes(), "--keys"]);
    v.extend([key('B', 0, 1), key('D', 1, 1)]);
    v.extend(s(extra));
    v
}

fn fresh_over(names: &[u8]) -> Vec<u8> {
    (0..16).filter(|l| !names.contains(l)).collect()
}

fn run_ok(args: &[String]) -> Made {
    create(args)
}

#[test]
fn fj1_hot_no_free_letter_for_new_parent() {
    let hs = hs();
    // HS names B, D, E and Y0's letter; the other twelve go to new seats
    // @3 … @14, four per addendum.
    let y0 = hot_children().2;
    let named = [1u8, 3, 4, y0.letter()];
    let free: Vec<char> = fresh_over(&named).into_iter().map(letter_char).collect();
    assert_eq!(free.len(), 12);
    let rs_text: Vec<String> = vec![
        format!(
            "alice=creator:B,D,E,{}",
            free.iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        "bob=heir:D".to_owned(),
    ];
    let rs: Vec<&str> = rs_text.iter().map(String::as_str).collect();
    let groups: Vec<(usize, Vec<(char, u8)>)> = (0..3)
        .map(|g| {
            (
                4,
                (0..4)
                    .map(|k| (free[g * 4 + k], (3 + g * 4 + k) as u8))
                    .collect(),
            )
        })
        .collect();
    let added = grow_chain(&hs, &rs, &groups);
    let mut v = hs_base(&hs, &[]);
    v = drop_flag(v, "--no-other-addenda", 0);
    for a in &added {
        v.extend(s(&["--card", &a.value()]));
    }
    v.extend(s(&["--replace", "@2", "--hot-child", "K:24"]));
    v.extend(keys0());
    let o = create_output(&v);
    exit(&o, 2);
    // AT17 with its J2 way out (spec §5e *Letters run out*; TRACE "Rows
    // J2 changes"), a literal.
    stderr_is(
        &o,
        &["mr: no letter is free for the hot seat's new parent seed: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
    lacks(&err(&o), "already used by card");
    // Run's-own-letter leg: the eleven letters HS does not name but P.
    let eleven: Vec<char> = "ACFHIJKLMNO".chars().collect();
    let rs2_text: Vec<String> = vec![
        format!(
            "alice=creator:B,D,E,{}",
            eleven
                .iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        "bob=heir:D".to_owned(),
    ];
    let rs2: Vec<&str> = rs2_text.iter().map(String::as_str).collect();
    let g2: Vec<(usize, Vec<(char, u8)>)> = vec![
        (4, (0..4).map(|k| (eleven[k], (3 + k) as u8)).collect()),
        (4, (0..4).map(|k| (eleven[4 + k], (7 + k) as u8)).collect()),
        (3, (0..3).map(|k| (eleven[8 + k], (11 + k) as u8)).collect()),
    ];
    let added2 = grow_chain(&hs, &rs2, &g2);
    let p = crate::root_fixtures::own_seed('P', 1, "");
    let mut v = hs_base(&hs, &[]);
    v = drop_flag(v, "--no-other-addenda", 0);
    for a in &added2 {
        v.extend(s(&["--card", &a.value()]));
    }
    v.extend(s(&[
        "--replace",
        "@1",
        "--replace",
        "@2",
        "--word1",
        &format!("@1={}", p.word1()),
        "--hot-child",
        "K:24",
        "--keys",
    ]));
    v.extend([key('B', 0, 0), key('P', 1, 1)]);
    let o = create_output(&v);
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: no letter is free for the hot seat's new parent seed: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N and O, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
    lacks(&err(&o), "free letters: .");
}

#[test]
fn fj1_hot_at80_parent_kept() {
    let hn = hn();
    let mut v = hn_base(&hn, &["--replace", "@2"]);
    v.extend(keys0());
    let o = create_output(&v);
    exit(&o, 2);
    let c = clause(HotClause::Kept, 'B', "", true);
    stderr_is(&o, &[format!("mr: {}", at80_parent_kept(2, &c))]);
}

/// HN1's command with the record form: `--hot-child B:24 --hot-record
/// B/24/1=<X1 word 1> --hot-key` the five records, no `--seeds`.
fn hn1_record_args(hn: &Made) -> Vec<String> {
    let (_, x1, _) = hot_children();
    let mut v = hn_base(hn, &["--replace", "@2"]);
    v.extend(keys0());
    v.extend(s(&[
        "--hot-child",
        "B:24",
        "--hot-record",
        &format!("B/24/1={}", x1.word1()),
        "--hot-key",
    ]));
    v.extend(hot_key_records(&x1, NEW_PATH));
    v.extend(s(&[
        "--hot-parent-passphrase",
        "no",
        "--hot-parent-fp",
        &fp(&seed('B', 0)),
    ]));
    v
}

#[test]
fn fj1_hot_at80_flags_run() {
    let hn = hn();
    let seeds = hn1(&hn);
    let rec_run = run_ok(&hn1_record_args(&hn));
    assert_eq!(
        rec_run.strings, seeds.strings,
        "both runs make the same card"
    );
}

#[test]
fn fj1_hot_record_run_no_fp_known_names_no_refused_flag() {
    // FIX xr create shapes item 5: the hot record run's pre-pass meets the
    // "no master fingerprint known" refusal first; on a later card after a
    // card with the Fingerprints TLV (AT30) it leaves out `--no-fingerprints`.
    use std::str::FromStr;
    let hn = hn();
    let mut v = hn1_record_args(&hn);
    let rec = key('B', 0, 0);
    let r = rec.strip_prefix("@0=").unwrap().to_owned();
    let (origin, xpub) = r.strip_prefix('[').unwrap().split_once(']').unwrap();
    let path = format!("m/{}", origin.split_once('/').unwrap().1);
    let kc = mk_codec::KeyCard::new(
        vec![[0, 0, 0, 0]],
        None,
        bitcoin::bip32::DerivationPath::from_str(&path).unwrap(),
        bitcoin::bip32::Xpub::from_str(xpub).unwrap(),
    );
    let plate = mk_codec::encode(&kc).unwrap().join(" ");
    for x in v.iter_mut() {
        if *x == rec {
            *x = format!("@0={plate}");
        }
    }
    v.push("--accept-tie-mismatch".into());
    let o = create_output(&v);
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: seat 0: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
    lacks(&err(&o), "`--no-fingerprints`");
}

#[test]
fn fj1_hot_replace_next_child() {
    let hn = hn();
    let hn1 = hn1(&hn);
    let (x0, x1, _) = hot_children();
    let (lx0, lx1) = (letter_char(x0.letter()), letter_char(x1.letter()));
    has_line(
        &hn1.stdout,
        &at77_hot_same_parent(2, "24/1", 'B', lx1, "24/0", lx0, 1),
    );
    assert_eq!(hot_entry(&hn1), Some(('B', 24, 1, x1.letter())));
    assert_eq!(hn1.card().seat_letters[2], x1.letter());
    let want = format!(
        "set {} is compromised: never pass `--hot-on {}`",
        hn.set_id, hn.set_id
    );
    assert!(
        hn1.kit("alice").iter().any(|l| l.contains(&want)),
        "{:#?}",
        hn1.kit("alice")
    );
    // The chain-letter leg.
    let mut v = hn_base(&hn, &["--replace", "@2"]);
    v.extend(keys0());
    v.extend(s(&[
        "--hot-child",
        "B:24",
        "--seeds",
        &words('B', 0),
        "--retire-child",
        "B/24/1",
        "--retire-child",
        "B/24/2",
    ]));
    let m = create(&v);
    holds(
        &m.stdout,
        &format!(
            "child 24/3 of seed B skipped: its letter J is card {}'s",
            hn.digest
        ),
    );
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 4)));
    assert_eq!(letter_char(m.card().seat_letters[2]), 'G');
}

/// HN with A in place of B at seat @0 (`@0=A0r1`), `--replace @0 --word1
/// @0=<A word 1> --replace @2`, roles alice=creator:A,D, bob=heir:D.
fn parent_replaced_args(hn: &Made, extra: &[&str]) -> Vec<String> {
    let a = crate::root_fixtures::own_seed('A', 0, "");
    let mut v = base(hn, &["alice=creator:A,D", "bob=heir:D"]);
    v.extend(s(&[
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", a.word1()),
        "--replace",
        "@2",
        "--keys",
    ]));
    v.extend([key('A', 0, 1), key('D', 1, 0)]);
    v.extend(s(extra));
    v
}

#[test]
fn fj1_hot_at80_parent_replaced_then_runs() {
    let hn = hn();
    let o = create_output(&parent_replaced_args(&hn, &[]));
    exit(&o, 2);
    let c = clause(HotClause::SeatReplaced, 'B', "A", false);
    stderr_is(&o, &[format!("mr: {}", at80_parent_replaced(2, 0, &c))]);
    let a = crate::root_fixtures::own_seed('A', 0, "");
    let m = create(&parent_replaced_args(
        &hn,
        &[
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--seeds",
            &a.words_text(),
        ],
    ));
    let (x0, _, _) = hot_children();
    let xa = child(&a, 0);
    has_line(
        &m.stdout,
        &format!(
            "seat @2 (hot): child 24/0 of A (letter {}) replaces child 24/0 of B (letter {}), round 1: a child of seat @0's new seed",
            letter_char(xa.letter()),
            letter_char(x0.letter())
        ),
    );
}

#[test]
fn fj1_hot_at80_seatless_then_runs() {
    let hs = hs();
    let mut v = hs_base(&hs, &["--replace", "@2"]);
    v.extend(keys0());
    let o = create_output(&v);
    exit(&o, 2);
    let y0 = hot_children().2;
    let named = [1u8, 3, 4, y0.letter()];
    let hk = clause(HotClause::Kept, 'E', "", false);
    let hn = clause(HotClause::NewParent, 'E', "LETTER", false);
    let full = format!(
        "mr: {}",
        at80_seatless(2, &hk, &hn, &at16_list(&fresh_over(&named)))
    );
    let want: Vec<&str> = full.split('\n').collect();
    let got = stderr_lines(&o);
    assert_eq!(got[0], want[0], "the seatless form first");
    assert_eq!(got[1], want[1], "AT16's list form on its own line");
    v.extend(s(&["--hot-child", "E:24", "--seeds", &words('E', NO_SEAT)]));
    exit(&create_output(&v), 0);
}

#[test]
fn fj1_hot_at80_seatless_fresh_then_runs() {
    let hs = hs();
    let j = crate::root_fixtures::own_seed('J', NO_SEAT, "");
    let mk = |extra: &[&str]| {
        let mut v = base(&hs, &["alice=creator:B,D,J", "bob=heir:D"]);
        v.extend(s(&["--replace", "@2", "--hot-child", "J:24"]));
        v.extend(keys0());
        v.extend(s(extra));
        v
    };
    let o = create_output(&mk(&[]));
    exit(&o, 2);
    let c = clause(HotClause::NewParent, 'E', "J", false);
    has_line(&err(&o), &format!("mr: {}", at80_seatless_fresh(2, &c)));
    let m = create(&mk(&["--first-hot-child", "J", "--seeds", &j.words_text()]));
    holds(&m.stdout, "a child of the new parent seed");
}

#[test]
fn fj1_hot_at15_seatless_used_letter() {
    let hs = hs();
    let mut v = hs_base(&hs, &["--replace", "@2", "--hot-child", "D:24"]);
    v.extend(keys0());
    let o = create_output(&v);
    exit(&o, 2);
    let y0 = hot_children().2;
    let named = [1u8, 3, 4, y0.letter()];
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at15_hot_parent(3, &hs.digest, &fresh_over(&named))
        ),
    );
    lacks(&err(&o), "the hot seat, and its parent");
}

#[test]
fn fj1_hot_at81_then_room_keeps_child() {
    let hn = hn();
    let (x0, _, y0) = hot_children();
    let o = create_output(&hn_room(&hn, &[]));
    exit(&o, 2);
    let c = clause(HotClause::Room, 'B', "", true);
    stderr_is(&o, &[format!("mr: {}", at81(2, 0, &c))]);
    let m = create(&hn_room(
        &hn,
        &["--hot-child", "B:24", "--seeds", &words('B', 0)],
    ));
    has_line(
        &m.stdout,
        &at77_hot_kept(2, "24/0", 'B', letter_char(x0.letter()), 1),
    );
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 0)));
    // The kept-hot-child warning.
    let w = format!(
        "warning: {}",
        kept_hot_child_warning(2, "B/24/0", 1, &hn.digest, &hn.set_id)
    );
    assert_eq!(m.stderr.matches(&w).count(), 1, "{}", m.stderr);
    // J1 plan Q8: HS's room successor keeps child E/24/0.
    let hs = hs();
    let mut v = hs_base(&hs, &["--room", "16", "--shapes", &hn_shapes(), "--keys"]);
    v.extend([key('B', 0, 1), key('D', 1, 1)]);
    v.extend(s(&["--hot-child", "E:24", "--seeds", &words('E', NO_SEAT)]));
    let m = create(&v);
    has_line(
        &m.stdout,
        &at77_hot_kept(2, "24/0", 'E', letter_char(y0.letter()), 1),
    );
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('E', 24, 0)));
}

#[test]
fn fj1_hot_at82_reasons_then_run() {
    let hn = hn();
    let sd = words('B', 0);
    // The room form.
    let o = create_output(&hn_room(&hn, &["--hot-child", "D:24", "--seeds", &sd]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at82(
                'D',
                24,
                2,
                &At82Reason::SameChild {
                    parent: 'B',
                    len: 24,
                    index: 0
                }
            )
        ),
    );
    exit(
        &create_output(&hn_room(&hn, &["--hot-child", "B:24", "--seeds", &sd])),
        0,
    );
    // The carry-over form.
    let carry = |hc: &str| {
        let mut v = hn_base(&hn, &["--replace", "@2"]);
        v.extend(keys0());
        v.extend(s(&["--hot-child", hc, "--seeds", &sd]));
        v
    };
    let o = create_output(&carry("D:24"));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at82(
                'D',
                24,
                2,
                &At82Reason::ParentKept {
                    parent: 'B',
                    p_seat: 0
                }
            )
        ),
    );
    exit(&create_output(&carry("B:24")), 0);
    // The parent-replaced form.
    let a = crate::root_fixtures::own_seed('A', 0, "");
    let o = create_output(&parent_replaced_args(
        &hn,
        &[
            "--hot-child",
            "B:24",
            "--first-hot-child",
            "A",
            "--seeds",
            &a.words_text(),
        ],
    ));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at82(
                'B',
                24,
                2,
                &At82Reason::ParentReplaced {
                    new_parent: 'A',
                    parent: 'B',
                    p_seat: 0
                }
            )
        ),
    );
    exit(
        &create_output(&parent_replaced_args(
            &hn,
            &[
                "--hot-child",
                "A:24",
                "--first-hot-child",
                "A",
                "--seeds",
                &a.words_text(),
            ],
        )),
        0,
    );
}

#[test]
fn fj1_hot_at83_then_runs() {
    let hn = hn();
    let a = crate::root_fixtures::own_seed('A', 0, "");
    let mk = |extra: &[&str]| {
        let mut v = base(&hn, &["alice=creator:A,D", "bob=heir:D"]);
        v.extend(s(&[
            "--replace",
            "@0",
            "--word1",
            &format!("@0={}", a.word1()),
            "--keys",
        ]));
        v.extend([key('A', 0, 1), key('D', 1, 0)]);
        v.extend(s(extra));
        v
    };
    let o = create_output(&mk(&[]));
    exit(&o, 2);
    let c = clause(HotClause::SeatReplaced, 'B', "A", false);
    has_line(&err(&o), &format!("mr: {}", at83(0, 2, &c)));
    exit(
        &create_output(&mk(&[
            "--replace",
            "@2",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--seeds",
            &a.words_text(),
        ])),
        0,
    );
}

#[test]
fn fj1_hot_at84_then_each_remedy() {
    let hn = hn();
    let k = crate::root_fixtures::own_seed('K', 1, "");
    let (x0, _, _) = hot_children();
    let x0rec = record_of(&x0, "m/270028'/1'/2'", NET);
    let x0rec1 = record_of(&x0, NEW_PATH, NET);
    let mk = |keys: [String; 3], extra: &[&str]| {
        let mut v = base(&hn, &["alice=creator:B,K", "bob=heir:K"]);
        v.extend(s(&[
            "--replace",
            "@1",
            "--word1",
            &format!("@1={}", k.word1()),
            "--keys",
        ]));
        v.extend(keys.iter().filter(|x| !x.is_empty()).cloned());
        v.extend(s(extra));
        v
    };
    let first = |extra: &[&str]| {
        mk(
            [key('B', 0, 0), key('K', 1, 1), format!("@2={x0rec}")],
            &[
                &["--hot-child", "B:24", "--seeds", &words('B', 0)][..],
                extra,
            ]
            .concat(),
        )
    };
    let o = create_output(&first(&[]));
    exit(&o, 2);
    has_line(&err(&o), &format!("mr: {}", at84(2, 'B')));
    // (a) `--replace @2` added, `@2=` dropped.
    exit(
        &create_output(&mk(
            [key('B', 0, 0), key('K', 1, 1), String::new()],
            &[
                "--replace",
                "@2",
                "--hot-child",
                "B:24",
                "--seeds",
                &words('B', 0),
            ],
        )),
        0,
    );
    // (b) `--hot-child` and `--seeds` dropped.
    exit(
        &create_output(&mk(
            [key('B', 0, 0), key('K', 1, 1), format!("@2={x0rec}")],
            &[],
        )),
        0,
    );
    // (c) a room successor over HN.shapes, every seat's key at round 1's path.
    exit(
        &create_output(&mk(
            [key('B', 0, 1), key('K', 1, 1), format!("@2={x0rec1}")],
            &[
                "--hot-child",
                "B:24",
                "--seeds",
                &words('B', 0),
                "--room",
                "16",
                "--shapes",
                &hn_shapes(),
            ],
        )),
        0,
    );
}

#[test]
fn fj1_hot_at85_then_runs() {
    let hn = hn();
    let sd = words('B', 0);
    let want = format!(
        "mr: {}",
        at85_own(
            2,
            'B',
            "B/24/0",
            &At85Input::RetireChild("B/24/0".to_owned())
        )
    );
    let args = hn_room(
        &hn,
        &[
            "--hot-child",
            "B:24",
            "--seeds",
            &sd,
            "--retire-child",
            "B/24/0",
        ],
    );
    let o = create_output(&args);
    exit(&o, 2);
    has_line(&err(&o), &want);
    let mut ok = args.clone();
    ok.extend(s(&["--replace", "@2"]));
    let m = create(&ok);
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 1)));
}

#[test]
fn fj1_hot_at85_child_below_a_retired_child() {
    let hn = hn();
    let sd = words('B', 0);
    let run = |retire: &[&str], replace: bool| {
        let mut extra = vec!["--hot-child", "B:24", "--seeds", &sd];
        for r in retire {
            extra.extend(["--retire-child", r]);
        }
        if replace {
            extra.extend(["--replace", "@2"]);
        }
        create_output(&hn_room(&hn, &extra))
    };
    let want = |retired: &str| {
        format!(
            "mr: {}",
            at85_below(
                2,
                'B',
                "B/24/0",
                retired,
                &At85Input::RetireChild(retired.to_owned())
            )
        )
    };
    let o = run(&["B/24/3"], false);
    exit(&o, 2);
    has_line(&err(&o), &want("B/24/3"));
    let o = run(&["B/12/3"], false);
    exit(&o, 2);
    has_line(&err(&o), &want("B/12/3"));
    let o = run(&["B/24/5", "B/12/3", "B/24/3"], false);
    exit(&o, 2);
    has_line(&err(&o), &want("B/12/3"));
    let o = run(&["B/24/3"], true);
    exit(&o, 0);
    let m = made_from(&[], &o);
    let idx = hot_entry(&m).expect("a hot entry").2;
    assert!(idx > 3, "index {idx} is above the floor");
}

#[test]
fn fj1_hot_at85_compromised_forms() {
    let hn = hn();
    let sd = words('B', 0);
    // (i) `--compromised <idHN>` and no `--sibling HN`.
    let i = |extra: &[&str]| {
        hn_room(
            &hn,
            &[
                &[
                    "--hot-child",
                    "B:24",
                    "--seeds",
                    &sd,
                    "--compromised",
                    &hn.set_id,
                ][..],
                extra,
            ]
            .concat(),
        )
    };
    let o = create_output(&i(&[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at85_own(2, 'B', "B/24/0", &At85Input::Compromised(hn.set_id.clone()))
        ),
    );
    let m = create(&i(&["--replace", "@2"]));
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 1)));
    // (ii) X2, another set's first card holding child B/24/3.
    let x2 = x2(&hn);
    let ii = |extra: &[&str]| {
        hn_room(
            &hn,
            &[
                &[
                    "--hot-child",
                    "B:24",
                    "--seeds",
                    &sd,
                    "--sibling",
                    &x2.value(),
                    "--compromised",
                    &x2.set_id,
                ][..],
                extra,
            ]
            .concat(),
        )
    };
    let o = create_output(&ii(&[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at85_below(
                2,
                'B',
                "B/24/0",
                "B/24/3",
                &At85Input::Compromised(x2.set_id.clone())
            )
        ),
    );
    let m = create(&ii(&["--replace", "@2"]));
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 4)));
    // `--compromised <idX2>` and no `--sibling X2`: §5c's refusal.
    let o = create_output(&hn_room(
        &hn,
        &[
            "--hot-child",
            "B:24",
            "--seeds",
            &sd,
            "--compromised",
            &x2.set_id,
        ],
    ));
    exit(&o, 2);
    holds(&err(&o), "--sibling");
}

#[test]
fn fj1_hot_at80_seatless_no_free_letter() {
    let hs = hs();
    let y0 = hot_children().2;
    let named = [1u8, 3, 4, y0.letter()];
    let free: Vec<char> = fresh_over(&named).into_iter().map(letter_char).collect();
    let rs_text = [
        format!(
            "alice=creator:B,D,E,{}",
            free.iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        "bob=heir:D".to_owned(),
    ];
    let rs: Vec<&str> = rs_text.iter().map(String::as_str).collect();
    let groups: Vec<(usize, Vec<(char, u8)>)> = (0..3)
        .map(|g| {
            (
                4,
                (0..4)
                    .map(|k| (free[g * 4 + k], (3 + g * 4 + k) as u8))
                    .collect(),
            )
        })
        .collect();
    let added = grow_chain(&hs, &rs, &groups);
    let mk = |extra: &[&str]| {
        let mut v = hs_base(&hs, &[]);
        v = drop_flag(v, "--no-other-addenda", 0);
        for a in &added {
            v.extend(s(&["--card", &a.value()]));
        }
        v.extend(s(&["--replace", "@2"]));
        v.extend(keys0());
        v.extend(s(extra));
        v
    };
    // AT17 with its J2 way out (spec §5e *Letters run out*: "Wherever
    // `create` prints AT17's first sentence"; TRACE "Rows J2 changes",
    // edit E100), a literal.
    let want = "mr: no letter is free for the hot seat's new child: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned();
    let o = create_output(&mk(&[]));
    exit(&o, 2);
    stderr_is(&o, &[want.clone()]);
    let o = create_output(&mk(&[
        "--hot-child",
        "E:24",
        "--seeds",
        &words('E', NO_SEAT),
    ]));
    exit(&o, 2);
    stderr_is_but_seed_prints(&o, &[want]);
}

#[test]
fn fj1_hot_at17_new_child_seated_parent() {
    let hn = hn();
    let letters: Vec<char> = "ACEFGHIKLMNO".chars().collect();
    let rs_text = [
        format!(
            "alice=creator:B,D,{}",
            letters
                .iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>()
                .join(",")
        ),
        "bob=heir:D".to_owned(),
    ];
    let rs: Vec<&str> = rs_text.iter().map(String::as_str).collect();
    let groups: Vec<(usize, Vec<(char, u8)>)> = (0..3)
        .map(|g| {
            (
                4,
                (0..4)
                    .map(|k| (letters[g * 4 + k], (3 + g * 4 + k) as u8))
                    .collect(),
            )
        })
        .collect();
    let added = grow_chain(&hn, &rs, &groups);
    let p = crate::root_fixtures::own_seed('P', 1, "");
    let mk = |extra: &[&str]| {
        let mut v = hn_base(&hn, &[]);
        v = drop_flag(v, "--no-other-addenda", 0);
        for a in &added {
            v.extend(s(&["--card", &a.value()]));
        }
        v.extend(s(&[
            "--replace",
            "@1",
            "--replace",
            "@2",
            "--word1",
            &format!("@1={}", p.word1()),
            "--keys",
        ]));
        v.extend([key('B', 0, 0), key('P', 1, 1)]);
        v.extend(s(extra));
        v
    };
    // AT17 with its J2 way out (spec §5e *Letters run out*; TRACE "Rows J2
    // changes", edit E100), a literal.
    let want = "mr: no letter is free for the hot seat's new child: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N and O, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned();
    let o = create_output(&mk(&[]));
    exit(&o, 2);
    stderr_is(&o, &[want.clone()]);
    let o = create_output(&mk(&["--hot-child", "B:24", "--seeds", &words('B', 0)]));
    exit(&o, 2);
    stderr_is_but_seed_prints(&o, &[want]);
    // Extra-plates leg: the first addendum's create stdout.
    let t = &added[0].stdout;
    let ls = added[0].lines();
    assert!(ls.iter().any(|l| l == "extra mk1 plate for seat @3 (seed A): store it with the creator's copy of seed C's ms1 plate, never with seed A's; if seed A's ms1 plate or its passphrase is lost, the other seeds find every address only with this plate"), "{t}");
    for seat in 3..=6 {
        assert!(
            ls.iter().any(
                |l| l.starts_with(&format!("extra plate for seat @{seat}: `mk encode --xpub "))
            ),
            "seat @{seat}: {t}"
        );
    }
    assert!(ls.iter().any(|l| l.ends_with(" + 4 extra plates")), "{t}");
    for seat in 0..=2 {
        assert!(
            !ls.iter()
                .any(|l| l.starts_with(&format!("extra plate for seat @{seat}: ")))
        );
        assert!(
            !ls.iter()
                .any(|l| l.starts_with(&format!("extra mk1 plate for seat @{seat} (")))
        );
    }
}

#[test]
fn fj1_hot_room_keeps_unconfirmed_child_then_runs() {
    let hsp = hsp();
    let (_, _, y0) = hot_children();
    let mk = |extra: &[&str]| {
        let mut v = base(&hsp, &["alice=creator:B,D,E", "bob=heir:D"]);
        v.extend(s(&["--room", "16", "--shapes", &hn_shapes(), "--keys"]));
        v.extend([key('B', 0, 1), key('D', 1, 1)]);
        v.extend(s(extra));
        v
    };
    let o = create_output(&mk(&[
        "--hot-child",
        "E:24",
        "--seeds",
        &words('E', NO_SEAT),
    ]));
    exit(&o, 2);
    assert!(!stderr_lines(&o).iter().any(|l| l.starts_with("is set ")));
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            kept_child_unconfirmed(2, 'E', "E/24/0", &hsp.set_id)
        ),
    );
    let m = create(&mk(&[
        "--hot-child",
        "E:24",
        "--seeds",
        &words('E', NO_SEAT),
        "--replace",
        "@2",
    ]));
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('E', 24, 1)));
    // J1 plan Q17 = C: the kept child's record in place of `--seeds`.
    let mut rec_flags: Vec<String> = s(&[
        "--hot-child",
        "E:24",
        "--hot-record",
        &format!("E/24/0={}", y0.word1()),
        "--hot-key",
    ]);
    rec_flags.extend(hot_key_records(&y0, NEW_PATH));
    rec_flags.extend(s(&["--hot-parent-passphrase", "no"]));
    let mut v = mk(&[]);
    v.extend(rec_flags);
    let o = create_output(&v);
    exit(&o, 2);
    for l in stderr_lines(&o) {
        assert!(
            !l.starts_with("is set ") && !l.starts_with("mr: `--hot-key` has no record at"),
            "{l}"
        );
    }
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            kept_child_record_unconfirmed(2, 'E', "E/24/0", &hsp.set_id)
        ),
    );
    let m = create(&mk(&[
        "--hot-child",
        "E:24",
        "--seeds",
        &words('E', NO_SEAT),
        "--replace",
        "@2",
    ]));
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('E', 24, 1)));
}

#[test]
fn fj1_hot_room_keeps_child_warning() {
    let hn = hn();
    let sd = words('B', 0);
    let w = format!(
        "warning: {}",
        kept_hot_child_warning(2, "B/24/0", 1, &hn.digest, &hn.set_id)
    );
    let m = create(&hn_room(&hn, &["--hot-child", "B:24", "--seeds", &sd]));
    assert_eq!(
        m.stderr.matches("warning: seat @2 keeps hot child").count(),
        1
    );
    assert_eq!(m.stderr.matches(&w).count(), 1, "{}", m.stderr);
    // Run what you print: `--retire-child B/24/0` and `--compromised <idHN>`.
    let o = create_output(&hn_room(
        &hn,
        &[
            "--hot-child",
            "B:24",
            "--seeds",
            &sd,
            "--retire-child",
            "B/24/0",
        ],
    ));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at85_own(
                2,
                'B',
                "B/24/0",
                &At85Input::RetireChild("B/24/0".to_owned())
            )
        ),
    );
    let o = create_output(&hn_room(
        &hn,
        &[
            "--hot-child",
            "B:24",
            "--seeds",
            &sd,
            "--compromised",
            &hn.set_id,
        ],
    ));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at85_own(2, 'B', "B/24/0", &At85Input::Compromised(hn.set_id.clone()))
        ),
    );
    for flag in [
        ["--retire-child", "B/24/0"],
        ["--compromised", hn.set_id.as_str()],
    ] {
        let m = create(&hn_room(
            &hn,
            &[
                "--hot-child",
                "B:24",
                "--seeds",
                &sd,
                flag[0],
                flag[1],
                "--replace",
                "@2",
            ],
        ));
        assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 1)));
        lacks(&m.stderr, "keeps hot child");
    }
    // No warning on the room successor without the hot seat, HN1, or R.
    let no_hot = create(&{
        let mut v = hn_base(
            &hn,
            &["--room", "16", "--shapes", &shapes(&[J1_BLOCK]), "--keys"],
        );
        v.extend([key('B', 0, 1), key('D', 1, 1)]);
        v
    });
    lacks(&no_hot.stderr, "keeps hot child");
    lacks(&hn1(&hn).stderr, "keeps hot child");
    lacks(&r(&n()).stderr, "keeps hot child");
}

/// HN.shapes's first block, J1's template.
const J1_BLOCK: &str = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";

#[test]
fn fj1_hot_carry_over_kept_hot_key() {
    let hn = hn();
    let k = crate::root_fixtures::own_seed('K', 1, "");
    let (x0, _, _) = hot_children();
    let mk = |extra: &[&str]| {
        let mut v = base(&hn, &["alice=creator:B,K", "bob=heir:K"]);
        v.extend(s(&[
            "--replace",
            "@1",
            "--word1",
            &format!("@1={}", k.word1()),
            "--keys",
        ]));
        v.extend([key('B', 0, 0), key('K', 1, 1)]);
        v.extend(s(extra));
        v
    };
    let o = create_output(&mk(&[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!("mr: {}", no_key_hot_chain(2, "m/270028'/1'/2'", 1, 24, 0)),
    );
    let x0rec = record_of(&x0, "m/270028'/1'/2'", NET);
    let m = create(&{
        let mut v = mk(&[]);
        v.push(format!("@2={x0rec}"));
        v
    });
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 0)));
}

#[test]
fn fj1_hot_flags_usage() {
    let hn = hn();
    let seed_run = |extra: &[&str]| {
        let mut v = hn_base(&hn, &["--replace", "@2"]);
        v.extend(keys0());
        v.extend(s(&["--hot-child", "B:24", "--seeds", &words('B', 0)]));
        v.extend(s(extra));
        v
    };
    clap_conflict(&create_output(&seed_run(&["--hot", "@2"])));
    clap_conflict(&create_output(&seed_run(&["--hot-on", &hn.set_id])));
}

#[test]
fn fj1_hot_room_successor_without_hot_seat() {
    let hn = hn();
    let (x0, _, _) = hot_children();
    let mut v = hn_base(
        &hn,
        &["--room", "16", "--shapes", &shapes(&[J1_BLOCK]), "--keys"],
    );
    v.extend([key('B', 0, 1), key('D', 1, 1)]);
    let m = create(&v);
    assert!(m.card().header.bundle.is_none(), "no child entry");
    has_line(
        &m.stdout,
        &mr_codec::chain_text::at89_dropped(2, x0.letter()),
    );
}

#[test]
fn fj1_hot_kit_sheet_new_kit_part() {
    use mr_codec::chain_text::{
        ChainKeyName, KeySource, chain_key_copy_or_mint, chain_key_copy_or_run, new_kit_copies,
        new_kit_mk1, new_kit_ms1,
    };
    let hn = hn();
    let hn1 = hn1(&hn);
    let hn1e = hn1e(&hn, &hn1);
    let (x0, x1, _) = hot_children();
    let (lx0, lx1) = (x0.letter(), x1.letter());
    let _ = lx1;
    // Main lists.
    for kit in ["erin", "eve"] {
        let k = hn1e.kit(kit);
        assert!(
            k.iter()
                .any(|l| l == "  ms1 plates: hot child 24/1 of seed B"),
            "{kit}: {k:#?}"
        );
        assert!(k.iter().any(|l| l == "  mk1 plates: seat @2"), "{kit}");
        assert!(
            hn1e.stdout
                .lines()
                .any(|l| l.starts_with(&format!("kit {kit}: "))
                    && l.contains("child 24/1's own ms1 plate for hot seat @2")),
            "{kit}"
        );
    }
    assert!(
        hn1e.lines()
            .iter()
            .any(|l| l.starts_with("kit mk1 plate for seat @2:")
                && l.ends_with("(kits bob, erin, eve: one plate each)")),
        "the new hot seat's plate, Erin's and Eve's own too"
    );
    // Parts.
    let copy = format!(
        "  {}",
        new_kit_copies(&[(hn.digest.clone(), hn.set_id.clone())])
    );
    let kn = |seat: u8, letter: u8| ChainKeyName {
        seat,
        round: 0,
        letter,
    };
    let b = |seats: &[(u8, u8)]| {
        format!(
            "  {}",
            new_kit_mk1(&seats.iter().map(|&(s, l)| kn(s, l)).collect::<Vec<_>>())
        )
    };
    let ms = |labels: &[&str]| {
        format!(
            "  {}",
            new_kit_ms1(&labels.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>())
        )
    };
    let cases: [(&str, String, Option<String>); 4] = [
        (
            "alice",
            "  if this kit is new to this set: mk1 plates: none".to_owned(),
            Some(ms(&["seed B", "seed D"])),
        ),
        ("bob", b(&[(0, 1), (2, lx0)]), Some(ms(&["seed D"]))),
        ("erin", b(&[(0, 1), (2, lx0)]), Some(ms(&["seed D"]))),
        ("eve", b(&[(0, 1), (1, 3), (2, lx0)]), None),
    ];
    for (kit, mk1, ms1) in cases {
        let k = hn1e.kit(kit);
        let at = k
            .iter()
            .position(|l| *l == copy)
            .unwrap_or_else(|| panic!("{kit}: no copy line in {k:#?}"));
        assert_eq!(k[at + 1], mk1, "{kit}");
        match ms1 {
            Some(l) => assert_eq!(k[at + 2], l, "{kit}"),
            None => assert!(
                !k.get(at + 2)
                    .is_some_and(|l| l.starts_with("  if this kit is new to this set")),
                "{kit}"
            ),
        }
    }
    // The lines right after HN1E's "kit mk1 plate" lines.
    let names = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let ls = hn1e.lines();
    let last_plate = ls
        .iter()
        .rposition(|l| l.starts_with("kit mk1 plate for seat"))
        .expect("a plate line");
    // The run has no key of HN's hot seat, so no tie of HN is known.
    let cmd = |seat: u8, l: char| {
        format!(
            "`mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/270028'/1'/{seat}'\" {}`",
            xpub_of(&rec(l, seat, 0)),
            fp(&seed(l, usize::from(seat))),
            tie_flags(&[])
        )
    };
    let want = [
        chain_key_copy_or_run(
            &kn(0, 1),
            &hn.digest,
            &cmd(0, 'B'),
            &names(&["bob", "erin", "eve"]),
        ),
        chain_key_copy_or_run(&kn(1, 3), &hn.digest, &cmd(1, 'D'), &names(&["eve"])),
        chain_key_copy_or_mint(
            &kn(2, lx0),
            &hn.digest,
            &format!("--origin-fingerprint {}", fp(&x0)),
            "m/270028'/1'/2'",
            "",
            KeySource::HotChild {
                parent: 1,
                len: 24,
                index: 0,
            },
            &names(&["bob", "erin", "eve"]),
        ),
    ];
    assert_eq!(&ls[last_plate + 1..last_plate + 4], &want[..]);
    // Run what you print.
    let x0rec = record_of(&x0, "m/270028'/1'/2'", NET);
    assert_eq!(
        mk_plate(&mk_cmd_of(&want[0]), None),
        untied_of(&hn.plate(0))
    );
    // HN's kits hold no mk1 plate of seat @1 (bob's own seed D fills it); HNE
    // (same card) has eve's.
    assert_eq!(
        mk_plate(&mk_cmd_of(&want[1]), None),
        untied_of(&hne(&hn).plate(1))
    );
    assert_eq!(
        mk_plate(&mk_cmd_of(&want[2]), Some(&x0rec)),
        untied_of(&hn.plate(2))
    );
}

#[test]
fn fj1_hot_record_run_carry_over_no_tlv_letter_refusal_names_seeds() {
    // Merge of FIX xr create shapes and FIX xr nofp one letter: the hot
    // record run's pre-pass is a `create_letters` call site of its own; a
    // carry-over of a card without the Fingerprints TLV writes none whatever
    // `--no-fingerprints` says, so its letter refusal names the seeds or a
    // room successor, never "drop `--no-fingerprints`".
    let b0 = seed('B', 0);
    let mut v = hn_args(
        &["alice=creator:B", "bob=cosigner:B"],
        &[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ],
    );
    for x in v.iter_mut() {
        if x == "B,D,hot" {
            *x = "B,B,hot".to_owned();
        }
        if *x == key('D', 1, 0) {
            *x = format!("@1={}", record_at(&b0, 1, 0));
        }
    }
    let pred = made_from(&v, &create_output(&v));
    let (_, x1, _) = hot_children();
    let mut w = base(&pred, &["alice=creator:B", "bob=cosigner:B"]);
    w.extend(s(&["--replace", "@2", "--keys"]));
    w.push(format!(
        "@0={}",
        crate::fj2_common::zero_fp(&record_at(&b0, 0, 0))
    ));
    w.push(format!(
        "@1={}",
        crate::fj2_common::zero_fp(&record_at(&b0, 1, 0))
    ));
    w.extend(s(&[
        "--hot-child",
        "B:24",
        "--hot-record",
        &format!("B/24/1={}", x1.word1()),
        "--hot-key",
    ]));
    w.extend(hot_key_records(&x1, NEW_PATH));
    w.extend(s(&[
        "--hot-parent-passphrase",
        "no",
        "--hot-parent-fp",
        &fp(&b0),
    ]));
    let o = create_output(&w);
    exit(&o, 2);
    holds(
        &err(&o),
        "a card without fingerprints reads one letter as one seed, and an addendum or a carry-over of a card without them writes none: give the seed of seat @0 and of seat @1 with `--seeds`, or make a room successor (`--supersedes` with `--room`) without `--no-fingerprints`",
    );
    lacks(&err(&o), "so drop `--no-fingerprints`");
}

/// b6-04 triage (architect-secmn-stops-mr1-rest-1207): a carry-over
/// successor that keeps the hot child (HN, `--replace @1`, the kept child's
/// record `@2=`), with HNE-shaped roles. Spec §5d (SPEC:22680-22686): a
/// kept hot child goes on the third line "if this kit is new to this set:
/// ms1 plates: …", never the main ms1 list, and `create` prints no line
/// for it.
#[test]
fn b6_04_kept_hot_child_is_new_kit_part_only() {
    let hn = hn();
    let k = crate::root_fixtures::own_seed('K', 1, "");
    let (x0, _, _) = hot_children();
    let x0rec = record_of(&x0, "m/270028'/1'/2'", NET);
    let mut v = base(
        &hn,
        &[
            "alice=creator:B,K",
            "bob=heir:K",
            "erin=cosigner:K,hot",
            "eve=cosigner:hot",
        ],
    );
    v.extend(s(&[
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", k.word1()),
        "--keys",
    ]));
    v.extend([key('B', 0, 0), key('K', 1, 1), format!("@2={x0rec}")]);
    let m = create(&v);
    assert_eq!(hot_entry(&m).map(|e| (e.0, e.1, e.2)), Some(('B', 24, 0)));
    let kept = "hot child 24/0 of seed B";
    for kit in ["erin", "eve"] {
        let kl = m.kit(kit);
        let main = kl
            .iter()
            .find(|l| l.starts_with("  ms1 plates: "))
            .unwrap_or_else(|| panic!("{kit}: no main ms1 line in {kl:#?}"));
        assert!(
            !main.contains(kept),
            "{kit}: main list holds the kept child: {kl:#?}"
        );
        assert!(
            kl.iter().any(
                |l| l.starts_with("  if this kit is new to this set: ms1 plates: ")
                    && l.contains(kept)
            ),
            "{kit}: no new-kit ms1 line naming the kept child: {kl:#?}"
        );
        assert!(
            !m.stdout
                .lines()
                .any(|l| l.starts_with(&format!("kit {kit}: ")) && l.contains("hot seat @")),
            "{kit}: create prints a mint line for the kept child:\n{}",
            m.stdout
        );
    }
}
/// Review secmn mr-3 s1 I-2: b6-04 moves a kept hot child off the main
/// list, and a kit whose only ms1 plate it is (eve, `cosigner:hot`) must
/// keep the ms1 restore note and the seed rehearsal line it printed before
/// (spec §7 *The ms1 restore note*: "every kit that holds an ms1 plate";
/// the ruling moved the plate's line only).
#[test]
fn secmn_b6_04_kept_hot_only_kit_keeps_restore_note() {
    let hn = hn();
    let k = crate::root_fixtures::own_seed('K', 1, "");
    let (x0, _, _) = hot_children();
    let x0rec = record_of(&x0, "m/270028'/1'/2'", NET);
    let mut v = base(
        &hn,
        &[
            "alice=creator:B,K",
            "bob=heir:K",
            "erin=cosigner:K,hot",
            "eve=cosigner:hot",
        ],
    );
    v.extend(s(&[
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", k.word1()),
        "--keys",
    ]));
    v.extend([key('B', 0, 0), key('K', 1, 1), format!("@2={x0rec}")]);
    let m = create(&v);
    let kl = m.kit("eve");
    assert!(
        kl.iter()
            .any(|l| l.trim() == mr_codec::kits::MS1_RESTORE_NOTE),
        "eve: no ms1 restore note: {kl:#?}"
    );
}
