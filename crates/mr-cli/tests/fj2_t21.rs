//! Fold J slice J2's rows (AT27 to AT29, the successor's root rehearsal line, AT31, the later-card line): TRACE section "Fold J, slice
//! J2" (plan `design/PLAN_build_fold-j2.md` §4.3). One `#[test]` per row,
//! named as the row; every expected text is a literal copied from TRACE,
//! never built by the code under test.

#![allow(unused_imports)]

use crate::fj1_common::*;
use crate::fj2_common::*;
use crate::fj3_common::k_yearly;
use crate::w14s1_cli::{
    K_REHEARSAL_HEAD, k_at28, k_at28_one_root, k_at28_tail, k_child_commands, k_rehearsal,
    k_root_command,
};

/// The later-card line of a one-root set with \<list\> `list` (spec §5e
/// *The later-card line on every card*, W-14 stage 1:
/// `w14s1_cli::k_later_card_line`), and AT31 (spec §5e *T12*): literals of
/// the spec, the pointer as `mr` prints it.
fn later_card_and_at31(list: &str) -> [String; 2] {
    [
        crate::w14s1_cli::k_later_card_line(1, &format!("--root-letters {list}")),
        "later cards of this set keep fingerprints: `mr child` checks nothing without them, and the move check cannot pass".to_owned(),
    ]
}

/// Kit `kit` of `m` holds the later-card line for `list` once, and the
/// next line is AT31.
fn holds_later_card_and_at31(m: &Made, kit: &str, list: &str) {
    let [line, at31] = later_card_and_at31(list);
    let n = m.notes(kit);
    let at: Vec<usize> = n
        .iter()
        .enumerate()
        .filter(|(_, l)| **l == line)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        at.len(),
        1,
        "kit {kit}: the later-card line once:\n{}",
        n.join("\n")
    );
    assert_eq!(
        n.get(at[0] + 1),
        Some(&at31),
        "kit {kit}: AT31 right after it:\n{}",
        n.join("\n")
    );
}

#[test]
fn fj2_kit_later_card_line_and_at31() {
    // TRACE (W-14 stage 1: spec §5e *The later-card line on every card*):
    // RN: Alice's kit notes hold the later-card line for one root,
    // `--root-letters B,D --grown none`, once, then AT31.
    let rn = rn();
    holds_later_card_and_at31(&rn, "alice", "B,D");
    // Run what you print: the line's `mr lost-or-stolen` on RN with its
    // flags (`fj3_refuse_at34`'s run, `root --held @0`, and the tip): exit 0.
    let line = crate::w14s1_cli::k_note(&rn, "alice", crate::w14s1_cli::K_LATER_CARD_HEAD);
    let cmd = crate::w14s1_cli::k_line_los_command(&line, &rn, &["root", "--held", "@0"]);
    exit(&run(&cmd), 0);
    // RBR's creator kit (alice=creator:E; its new root FX4 {E, F}).
    let rb = rb();
    let rbr = rbr(&rb);
    holds_later_card_and_at31(&rbr, "alice", "E,F");
    // J1's N's kits: neither line.
    let n = n();
    let [_, at31] = later_card_and_at31("");
    for kit in ["alice", "bob", "carol"] {
        let notes = n.notes(kit);
        assert!(
            !notes
                .iter()
                .any(|l| l.starts_with("later cards are addenda or successors")),
            "kit {kit}: {}",
            notes.join("\n")
        );
        assert!(!notes.contains(&at31), "kit {kit}: {}", notes.join("\n"));
    }
}

/// TRACE's AT29 line for RRm's seat @1 (letter D) at `path`, as spec §5e
/// *AT29* writes it, `testnet` filled (rows `fj2_t21_at29_text`,
/// `fj2_t21_at29_privacy_replacement`).
fn at29_d(path: &str) -> String {
    format!(
        "seat @1 (letter D) is root-made and on no signer of yours: get its key at {path} in one of two ways: take the root plate out, run `mr child --network testnet --letters D`, load the words on a new or empty signer, or on one whose every other seed is written down elsewhere, at this sitting with the passphrase that seed was given when it was made, or with none if it was given none, export the key, and wipe that signer; or ask its holder to export it from their own plate"
    )
}

#[test]
fn fj2_t21_at29_text() {
    // TRACE: RRm without `--keys`: exit 1; stderr, in order: the `--room`
    // line, AT76 for @0 and @1, then exactly AT29 for @1, then today's no-key
    // refusal; no AT29 for @0.
    let rn = rn();
    let a = drop_flag(rrm_args(&rn, &[]), "--keys", 2);
    let o = run_create(&a, "");
    exit(&o, 2);
    let at76_1 = "seat @1 (letter D): export its key at m/270028'/1'/33'";
    let at29 = at29_d("m/270028'/1'/33'");
    let no_key = "mr: create needs a key for every seat: --keys @<i>=<mk1 plate or [fingerprint/path]xpub record> …, in card seats, each the xpub its seat's signer exports at the seat's path: @0 at m/270028'/1'/32', @1 at m/270028'/1'/33'; `mr` never generates a seed";
    in_order(
        &err(&o),
        &[
            "`--room` on `--supersedes` makes a room successor (a full move): every seat gets a new round and every funded member is swept; drop `--room` and `--shapes` to replace only the `--replace` seats".to_owned(),
            "seat @0 (letter B): export its key at m/270028'/1'/32'".to_owned(),
            at76_1.to_owned(),
            at29.clone(),
            no_key.to_owned(),
        ],
    );
    assert_eq!(line_after(&err(&o), at76_1), at29);
    assert_eq!(line_after(&err(&o), &at29), no_key);
    lacks(&err(&o), "seat @0 (letter B) is root-made");
}

#[test]
fn fj2_t21_at29_runs() {
    // TRACE (run what you print): `mr child --network testnet --letters D`,
    // stdin FX1: exit 0, D's words on stderr's seed-print channel; their key
    // at m/270028'/1'/33' equals FX1.D1r1, and RRm given it runs (exit 0).
    let rn = rn();
    let o = run_create(&drop_flag(rrm_args(&rn, &[]), "--keys", 2), "");
    exit(&o, 2);
    let line = line_after(
        &err(&o),
        "seat @1 (letter D): export its key at m/270028'/1'/33'",
    );
    let cmd = span_args(&line, "mr child ");
    assert_eq!(cmd, s(&["child", "--network", "testnet", "--letters", "D"]));
    let o = crate::m13a_common::run_with_stdin(&cmd, &fx_stdin(FX_1));
    exit(&o, 0);
    let d = fx(FX_1, 'D');
    has_line(&err(&o), &d.words_text());
    lacks(&out(&o), &d.words_text());
    let k = record_of(&d, "m/270028'/1'/33'", NET);
    assert_eq!(k, fxrec(FX_1, 'D', 1, 1));
    let mut a = drop_flag(rrm_args(&rn, &[]), "--keys", 2);
    a.extend([
        "--keys".to_owned(),
        fxkey(FX_1, 'B', 0, 1),
        format!("@1={k}"),
    ]);
    create_in(&a, "");
}

#[test]
fn fj2_t21_at29_privacy_replacement() {
    // TRACE: RRm's command with `--replace @1 --word1 @1=FX1.D1` added and
    // without `--keys`: exit 1; stderr's line right after AT76's line for
    // seat @1 is exactly AT29 for @1 with that AT76 line's path; no AT29 for
    // @0; its printed command runs as `fj2_t21_at29_runs`.
    let rn = rn();
    let w = format!("@1={}", fxword1(FX_1, 'D'));
    let a = drop_flag(
        rrm_args(&rn, &["--replace", "@1", "--word1", &w]),
        "--keys",
        2,
    );
    let o = run_create(&a, "");
    exit(&o, 2);
    let at76 = one_line_starting(&stderr_lines(&o), "seat @1 (letter D): export its key at ");
    let path = at76
        .strip_prefix("seat @1 (letter D): export its key at ")
        .expect("AT76's path")
        .to_owned();
    let at29 = line_after(&err(&o), &at76);
    assert_eq!(at29, at29_d(&path));
    lacks(&err(&o), "seat @0 (letter B) is root-made");
    let cmd = span_args(&at29, "mr child ");
    let o = crate::m13a_common::run_with_stdin(&cmd, &fx_stdin(FX_1));
    exit(&o, 0);
    let d = fx(FX_1, 'D');
    has_line(&err(&o), &d.words_text());
    lacks(&out(&o), &d.words_text());
    let k = record_of(&d, &path, NET);
    assert_eq!(k, fxrec(FX_1, 'D', 1, 1));
    let mut a = drop_flag(
        rrm_args(&rn, &["--replace", "@1", "--word1", &w]),
        "--keys",
        2,
    );
    a.extend([
        "--keys".to_owned(),
        fxkey(FX_1, 'B', 0, 1),
        format!("@1={k}"),
    ]);
    create_in(&a, "");
}

#[test]
fn fj2_t21_at28_addendum() {
    // TRACE: RA: exit 0; its stdout's line right before "1. Engrave this
    // addendum …" is exactly AT28 (W-14 stage 1: one command per root
    // plate) with its one-root clause (RA's bare `--root-letters B,D`;
    // errata E59 item 7), naming root 1 alone: "with root 1's plate, `mr
    // child --check --network testnet --letters B,D <RA's strings> --card
    // <RN's strings>`". Run what you print: that command with root 1's
    // plate, FX1: exit 0.
    let rn = rn();
    let ra = ra(&rn);
    let at28 = line_before(&ra, ENGRAVE_ADDENDUM);
    assert_eq!(
        at28,
        k_at28_one_root(&[k_root_command(1, "B,D", &k_at28_tail(&ra, &[&rn]))])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 1);
    exit(&mr_with(&cmds[0], &fx_stdin(FX_1)), 0);
}

#[test]
fn fj2_t21_at28_addendum_runs() {
    // TRACE: RA's AT28 command is `mr child --check --network testnet
    // --letters B,D <RA's strings> --card <RN's strings>` (W-14 stage 1:
    // `--letters`); stdin FX1: exit 0, stdout holds both seat lines (seat
    // @1, unused by RA's shape, takes RN's fingerprint) and "letter B:
    // matched", "letter D: matched".
    let rn = rn();
    let ra = ra(&rn);
    let cmd = at28_command(&ra);
    let mut want = s(&[
        "child",
        "--check",
        "--network",
        "testnet",
        "--letters",
        "B,D",
    ]);
    want.extend(ra.strings.iter().cloned());
    want.extend(["--card".to_owned(), rn.value()]);
    assert_eq!(cmd, want, "RA's AT28 command");
    let o = mr_with(&cmd, &fx_stdin(FX_1));
    exit(&o, 0);
    let t = out(&o);
    has_line(
        &t,
        &format!(
            "seat @0 letter B: child of this root at index {}: matches",
            fx_index(FX_1, 'B')
        ),
    );
    has_line(
        &t,
        &format!(
            "seat @1 letter D: child of this root at index {}: matches",
            fx_index(FX_1, 'D')
        ),
    );
    has_line(&t, "letter B: matched");
    has_line(&t, "letter D: matched");
}

#[test]
fn fj2_t21_at28_successor_runs() {
    // TRACE: RS: AT28 naming root 1 with `--letters B` (D's seat is
    // seed-replaced, so D is not on the card) and `<RS's strings> --card
    // <RN's strings>`, before "1. Engrave this successor …"; run with FX1:
    // exit 0, "letter B: matched", no "replaced on this card" (AT27 cannot
    // print in it). RRm: AT28 with `--letters B,D`; run: exit 0. RBR, J1's A
    // and J1's S: no line beginning "before you engrave this card".
    let rn = rn();
    let rs = rs(&rn);
    let at28 = line_before(&rs, ENGRAVE_SUCCESSOR);
    assert_eq!(
        at28,
        k_at28_one_root(&[k_root_command(1, "B", &k_at28_tail(&rs, &[&rn]))])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 1);
    let o = mr_with(&cmds[0], &fx_stdin(FX_1));
    exit(&o, 0);
    has_line(&out(&o), "letter B: matched");
    lacks(&out(&o), "replaced on this card");
    let rrm = rrm(&rn);
    let at28 = line_before(&rrm, ENGRAVE_SUCCESSOR);
    assert_eq!(
        at28,
        k_at28_one_root(&[k_root_command(1, "B,D", &k_at28_tail(&rrm, &[&rn]))])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 1);
    exit(&mr_with(&cmds[0], &fx_stdin(FX_1)), 0);
    let rb = rb();
    let n = n();
    for (name, m) in [("RBR", rbr(&rb)), ("A", a(&n)), ("S", s_(&n))] {
        assert!(
            !m.lines().iter().any(|l| l.starts_with(AT28_HEAD)),
            "{name}: no AT28:\n{}",
            m.stdout
        );
    }
}

#[test]
fn fj2_t21_at28_privacy_only() {
    // TRACE: RSp: exit 0; AT77's privacy lines for @0 and @1; right before
    // "1. Engrave this successor …", AT28 naming root 1 with `--letters
    // B,D` and `<RSp's strings> --card <RN's strings>`; that command, stdin
    // FX1: exit 0, "letter B: matched", "letter D: matched"; Alice's kit
    // notes end with the successor's rehearsal line naming root 1 with
    // `--letters B,D` (then AT72 and AT73), Bob's has none; run with
    // MR1_CARD = RSp's strings, stdin FX1: exit 0.
    let rn = rn();
    let rsp = rsp(&rn);
    has_line(
        &rsp.stdout,
        "seat @0: letter B kept, round 1: a new key from the same seed (privacy replacement)",
    );
    has_line(
        &rsp.stdout,
        "seat @1: letter D kept, round 1: a new key from the same seed (privacy replacement)",
    );
    let at28 = line_before(&rsp, ENGRAVE_SUCCESSOR);
    assert_eq!(
        at28,
        k_at28_one_root(&[k_root_command(1, "B,D", &k_at28_tail(&rsp, &[&rn]))])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 1);
    let o = mr_with(&cmds[0], &fx_stdin(FX_1));
    exit(&o, 0);
    has_line(&out(&o), "letter B: matched");
    has_line(&out(&o), "letter D: matched");
    let notes = crate::fj1_common::without_refuges(&rsp.notes("alice"));
    // Fold J slice J3 (spec §5f *Kit notes*): AT72 and AT73 follow the
    // rehearsal line, last.
    assert_eq!(
        notes[notes.len() - 3..],
        [
            "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card",
            k_yearly(1).as_str(),
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ],
        "Alice's notes end with AT72, the yearly move and AT73"
    );
    let last = notes[notes.len() - 4].clone();
    assert_eq!(last, k_rehearsal(&[k_root_command(1, "B,D", "MR1_CARD")]));
    assert!(
        !rsp.notes("bob")
            .iter()
            .any(|l| l.starts_with(K_REHEARSAL_HEAD)),
        "Bob's kit has no rehearsal line:\n{}",
        rsp.stdout
    );
    let cmds = k_child_commands(&last);
    assert_eq!(cmds.len(), 1);
    let cmd = fill(&cmds[0], &[("MR1_CARD", rsp.strings.clone())]);
    exit(&mr_with(&cmd, &fx_stdin(FX_1)), 0);
}

/// AT27 (W-14 stage 3, spec 3.2): a letter named in `--letters` on no seat
/// of a later card.
fn at27(l: &str) -> String {
    format!(
        "letter {l} is on no seat of this card: a successor of this set replaced it, or no card of this set seated it; name in `--letters` only letters this card's seats have"
    )
}

/// The hint line for a plate letter on no seat (spec 3.2, default walk).
const D_HINT: &str = "letters named on this plate but on no seat of this card: D (planned and never seated, or seated on another card of this Refugium)";

#[test]
fn fj2_child_at27_successor() {
    // TRACE: `mr child --check --network testnet <RS's strings>`, stdin FX1:
    // exit 0, "letter D: replaced on this card", no "letter D is on no seat
    // of this card"; the same on RBR, stdin FX5: exit 1, "letter B: replaced
    // on this card", no T23, no other line after it but the procedure-end
    // wipe clause and the check-now line.
    let rn = rn();
    let rs = rs(&rn);
    let mut a = s(&["child", "--check", "--network", "testnet"]);
    a.extend(rs.strings.iter().cloned());
    let o = mr_with(&a, &fx_stdin(FX_1));
    exit(&o, 0);
    has_line(&out(&o), D_HINT);
    lacks(&all(&o), "letter D is on no seat of this card");
    let rb = rb();
    let rbr = rbr(&rb);
    let mut a = s(&["child", "--check", "--network", "testnet"]);
    a.extend(rbr.strings.iter().cloned());
    let o = mr_with(&a, &fx_stdin(FX_5));
    exit(&o, 1);
    let so = lines(&out(&o));
    assert_eq!(
        so.last().map(String::as_str),
        Some(
            "letters named on this plate but on no seat of this card: B (planned and never seated, or seated on another card of this Refugium)"
        ),
        "stdout ends with the hint line:\n{}",
        all(&o)
    );
    holds(&all(&o), T23);
    let se = stderr_lines(&o);
    // Stage 3: every walked seat fails, so T23 is the one refusal line.
    assert_eq!(
        se.iter().filter(|l| l.starts_with("mr: ")).count(),
        1,
        "T23 alone:\n{}",
        all(&o)
    );
    assert_eq!(
        se[se.len().saturating_sub(2)..].to_vec(),
        vec![PROCEDURE_END.to_owned(), CHECK_NOW.to_owned()],
        "stderr ends with the two clauses:\n{}",
        all(&o)
    );
}

#[test]
fn fj2_child_at27_addendum() {
    // TRACE: RSA's AT28 command is `mr child --check --network testnet
    // --letters B <RSA's strings> --card <RS's strings> --card <RN's
    // strings>` (W-14 stage 1: D is on no seat of RSA, so not in
    // `--letters`); stdin FX1: exit 0, "letter B: matched", no "replaced on
    // this card". The addendum clause: that command without `--letters B`:
    // exit 0, "letter B: matched", "letter D: replaced on this card", not
    // "letter D is on no seat of this card"; without the two `--card` too:
    // the same. RA's AT28 command: "letter D: matched", no "replaced".
    let rn = rn();
    let rs = rs(&rn);
    let rsa = rsa(&rs, &rn);
    let cmd = at28_command(&rsa);
    let mut want = s(&["child", "--check", "--network", "testnet", "--letters", "B"]);
    want.extend(rsa.strings.iter().cloned());
    want.extend([
        "--card".to_owned(),
        rs.value(),
        "--card".to_owned(),
        rn.value(),
    ]);
    assert_eq!(cmd, want, "RSA's AT28 command");
    let o = mr_with(&cmd, &fx_stdin(FX_1));
    exit(&o, 0);
    has_line(&out(&o), "letter B: matched");
    lacks(&out(&o), "replaced on this card");
    let unfiltered = drop_flag(cmd, "--letters", 1);
    let mut bare = s(&["child", "--check", "--network", "testnet"]);
    bare.extend(rsa.strings.iter().cloned());
    for c in [unfiltered, bare] {
        let o = mr_with(&c, &fx_stdin(FX_1));
        exit(&o, 0);
        has_line(&out(&o), "letter B: matched");
        has_line(&out(&o), D_HINT);
        lacks(&all(&o), "letter D is on no seat of this card");
    }
    let ra = ra(&rn);
    let o = mr_with(&at28_command(&ra), &fx_stdin(FX_1));
    exit(&o, 0);
    has_line(&out(&o), "letter D: matched");
    lacks(&out(&o), "replaced on this card");
}

#[test]
fn fj2_t21_rehearsal_line_successor() {
    // TRACE (W-14 stage 1: one command per root plate): RS: Alice's kit
    // notes (creator:B) end with the rehearsal line "rehearse yearly, on
    // the offline computer, each root plate named here in turn, … with root
    // 1's plate, `mr child --check --network testnet --letters B
    // MR1_CARD`; …" (then AT72 and AT73); Bob's (heir:H) has none; RA's and
    // RBR's kits have none of this form (RBR prints today's first-card line
    // for its root 1); run with MR1_CARD = RS's strings, stdin FX1: exit 0.
    let rn = rn();
    let rs = rs(&rn);
    let notes = crate::fj1_common::without_refuges(&rs.notes("alice"));
    // Fold J slice J3 (spec §5f *Kit notes*): AT72 and AT73 follow the
    // rehearsal line, last.
    assert_eq!(
        notes[notes.len() - 3..],
        [
            "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card",
            k_yearly(1).as_str(),
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ],
        "Alice's notes end with AT72, the yearly move and AT73"
    );
    let last = notes[notes.len() - 4].clone();
    assert_eq!(last, k_rehearsal(&[k_root_command(1, "B", "MR1_CARD")]));
    assert!(
        !rs.notes("bob")
            .iter()
            .any(|l| l.starts_with(K_REHEARSAL_HEAD)),
        "Bob's kit has no rehearsal line:\n{}",
        rs.stdout
    );
    let ra = ra(&rn);
    let rbr = rbr(&rb());
    for (name, m) in [("RA", &ra), ("RBR", &rbr)] {
        assert!(
            !m.lines()
                .iter()
                .any(|l| l.trim_start().starts_with(K_REHEARSAL_HEAD)),
            "{name}: no successor rehearsal line:\n{}",
            m.stdout
        );
    }
    assert!(
        rbr.notes("alice").iter().any(|l| l.starts_with(
            "rehearse yearly, on the offline computer: `mr child --check --network testnet --letters E,F MR1_CARD`, typing root 1's plate (its ms1 string) at its prompt"
        )),
        "RBR: today's first-card line:\n{}",
        rbr.stdout
    );
    let cmds = k_child_commands(&last);
    assert_eq!(cmds.len(), 1);
    let cmd = fill(&cmds[0], &[("MR1_CARD", rs.strings.clone())]);
    exit(&mr_with(&cmd, &fx_stdin(FX_1)), 0);
}

#[test]
fn fj2_t21_two_roots() {
    // TRACE (W-14 stage 1): RJS's command with `--root-letters
    // 1:B,C,D,G,H --root-letters 2:E,F` (RJ's later-card line's values) in
    // place of its own: exit 0; AT28 names root 1 with `--letters C,D,G,H`
    // (B's seat is seed-replaced) and root 2 with `--letters E,F`, each
    // `<its strings> --card <RJ's strings>`; (run what you print) root 1's
    // command with FX3: exit 0, C, D, G, H matched, no "replaced on this
    // card"; root 2's with FX4: exit 0, E, F matched; Alice's notes end with
    // the rehearsal line naming both roots (then AT72 and AT73); run each
    // with MR1_CARD its strings and its plate: exit 0.
    let rj = rj();
    let a = crate::w14s1_common::with_root_letters(&rjs_args(&rj, &[]), &["1:B,C,D,G,H", "2:E,F"]);
    let rjs = create_in(&a, "");
    let tail = k_at28_tail(&rjs, &[&rj]);
    let at28 = line_before(&rjs, ENGRAVE_SUCCESSOR);
    assert_eq!(
        at28,
        k_at28(&[
            k_root_command(1, "C,D,G,H", &tail),
            k_root_command(2, "E,F", &tail),
        ])
    );
    let cmds = k_child_commands(&at28);
    assert_eq!(cmds.len(), 2);
    let o = mr_with(&cmds[0], &fx_stdin(FX_3));
    exit(&o, 0);
    let t = out(&o);
    for l in ["C", "D", "G", "H"] {
        has_line(&t, &format!("letter {l}: matched"));
    }
    lacks(&t, "replaced on this card");
    let o = mr_with(&cmds[1], &fx_stdin(FX_4));
    exit(&o, 0);
    has_line(&out(&o), "letter E: matched");
    has_line(&out(&o), "letter F: matched");
    let notes = crate::fj1_common::without_refuges(&rjs.notes("alice"));
    // Fold J slice J3 (spec §5f *Kit notes*): AT72 and AT73 follow the
    // rehearsal line, last.
    assert_eq!(
        notes[notes.len() - 3..],
        [
            "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card",
            k_yearly(3).as_str(),
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ],
        "Alice's notes end with AT72, the yearly move and AT73"
    );
    let last = notes[notes.len() - 4].clone();
    assert_eq!(
        last,
        k_rehearsal(&[
            k_root_command(1, "C,D,G,H", "MR1_CARD"),
            k_root_command(2, "E,F", "MR1_CARD"),
        ])
    );
    let cmds = k_child_commands(&last);
    assert_eq!(cmds.len(), 2);
    for (c, r) in cmds.iter().zip([FX_3, FX_4]) {
        let cmd = fill(c, &[("MR1_CARD", rjs.strings.clone())]);
        exit(&mr_with(&cmd, &fx_stdin(r)), 0);
    }
}

#[test]
fn fj2_t21_unused_root_plate() {
    // TRACE (W-14 stage 1): RJS2 (its bare `--root-letters B,C,D,E,F,G,H`),
    // and RJS2's command with `--root-letters 1:B,C,D,G,H --root-letters
    // 2:E,F` in place of it: exit 0; RJS2's AT28 has the one-root clause
    // and the per-root run's has none (errata E59 item 7), each naming root
    // 1 alone, `--letters B,C,D,G,H` (E and F are seed-replaced, so root 2
    // has no letter on the card and is not named), `<its strings> --card
    // <RJ's strings>`; (run
    // what you print) with FX3: exit 0, B, C, D, G, H matched; (why root 2
    // is not named) the same command with `--letters E,F`, stdin FX4: exit
    // 1, "letter E: replaced on this card" and "letter F: replaced on this
    // card", no line ending ": matched", no T23 and no "is on no seat of this
    // card" (AT27); Alice's notes end with the rehearsal line naming root 1
    // alone, `--letters B,C,D,G,H` (then AT72 and AT73); run with MR1_CARD
    // its strings, stdin FX3: exit 0.
    let rj = rj();
    let per_root =
        crate::w14s1_common::with_root_letters(&rjs2_args(&rj, &[]), &["1:B,C,D,G,H", "2:E,F"]);
    for (name, rjs2, one_root) in [
        ("RJS2", rjs2(&rj), true),
        ("RJS2 per root", create_in(&per_root, ""), false),
    ] {
        let at28 = line_before(&rjs2, ENGRAVE_SUCCESSOR);
        let cmds = [k_root_command(1, "B,C,D,G,H", &k_at28_tail(&rjs2, &[&rj]))];
        let want = if one_root {
            k_at28_one_root(&cmds)
        } else {
            k_at28(&cmds)
        };
        assert_eq!(at28, want, "{name}");
        let cmds = k_child_commands(&at28);
        assert_eq!(cmds.len(), 1, "{name}");
        let o = mr_with(&cmds[0], &fx_stdin(FX_3));
        exit(&o, 0);
        for l in ["B", "C", "D", "G", "H"] {
            has_line(&out(&o), &format!("letter {l}: matched"));
        }
        let root2 = swap(cmds[0].clone(), "B,C,D,G,H", "E,F");
        let o = mr_with(&root2, &fx_stdin(FX_4));
        exit(&o, 1);
        let t = out(&o);
        has_line(&t, &at27("E"));
        has_line(&t, &at27("F"));
        assert!(
            !t.lines().any(|l| l.ends_with(": matched")),
            "{name}: no letter matched:\n{t}"
        );
        holds(&all(&o), T23);
        let notes = crate::fj1_common::without_refuges(&rjs2.notes("alice"));
        // Fold J slice J3 (spec §5f *Kit notes*): AT72 and AT73 follow the
        // rehearsal line, last.
        assert_eq!(
            notes[notes.len() - 3..],
            [
                "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card",
                k_yearly(3).as_str(),
                "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
            ],
            "{name}: Alice's notes end with AT72, the yearly move and AT73"
        );
        let last = notes[notes.len() - 4].clone();
        assert_eq!(
            last,
            k_rehearsal(&[k_root_command(1, "B,C,D,G,H", "MR1_CARD")]),
            "{name}"
        );
        let cmds = k_child_commands(&last);
        assert_eq!(cmds.len(), 1, "{name}");
        let cmd = fill(&cmds[0], &[("MR1_CARD", rjs2.strings.clone())]);
        exit(&mr_with(&cmd, &fx_stdin(FX_3)), 0);
    }
}

#[test]
fn fj2_t21_hot_seat_only_kept() {
    // TRACE (J2-PLAN-OPEN Q3 = A): RHB: exit 0. RHBR, its room successor
    // that drops @2 (B, `@<p>`): exit 0; its output holds "seat @2 (letter
    // B): dropped by this card"; stdout holds no line beginning "before you
    // engrave this card" and no line beginning "rehearse yearly, on the
    // offline computer, each root plate named here in turn" (the
    // successor's root rehearsal line, W-14 stage 1).
    let rhb = rhb();
    let o = run_create(&rhbr_args(&rhb), crate::fj1_common::DEVICE);
    exit(&o, 0);
    let both = all(&o);
    assert!(
        both.lines()
            .any(|l| l.trim_start() == "seat @2 (letter B): dropped by this card"),
        "{both}"
    );
    let so = out(&o);
    assert!(
        !so.lines()
            .any(|l| l.trim_start().starts_with("before you engrave this card")),
        "{so}"
    );
    assert!(
        !so.lines().any(|l| l.trim_start().starts_with(
            "rehearse yearly, on the offline computer, each root plate named here in turn"
        )),
        "{so}"
    );
}

#[test]
fn fj2_t21_at29_two_roots() {
    let rn = rn();
    let mut args = drop_flag(rrm_args(&rn, &[]), "--keys", 2);
    let pos = args.iter().position(|a| a == "--root-letters").unwrap();
    args[pos + 1] = "1:B".into();
    args.extend(s(&["--root-letters", "2:D"]));
    let o = run_create(&args, "");
    exit(&o, 2);
    assert!(err(&o).contains("take the root 2 plate out"), "{}", err(&o));
}
