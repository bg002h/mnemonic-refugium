//! Fold J slice J3 rows (TRACE section "Fold J, slice J3"; plan
//! `design/PLAN_build_fold-j3.md` §4.3).

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;
use std::process::Output;

// ---- section S's rows: AT47, the successor command -------------------------

/// `fj3_common::s_is_at47_line` with AT47's stage-1 line 10
/// ([`S_LINE10_LIT`]) counted as AT47's (that helper knows the fold J
/// text only).
fn s_w14_is_at47_line(l: &str) -> bool {
    s_is_at47_line(l) || l == S_LINE10_LIT
}

/// `fj3_common::s_after_next` over [`s_w14_is_at47_line`].
fn s_w14_after_next(o: &Output) -> Vec<String> {
    let ls = out_lines(o);
    let at: Vec<usize> = (0..ls.len()).filter(|&k| ls[k] == "next:").collect();
    assert_eq!(at.len(), 1, "one \"next:\" line in:\n{}", out(o));
    ls[at[0] + 1..]
        .iter()
        .take_while(|l| s_w14_is_at47_line(l))
        .cloned()
        .collect()
}

/// `fj3_common::s_block_is` over [`s_w14_after_next`].
fn s_w14_block_is(o: &Output, want: &[String]) {
    assert_eq!(s_w14_after_next(o), want, "AT47's lines in:\n{}", out(o));
}

use crate::w14s1_cli::S_AT47_LINE10 as S_LINE10_LIT;

#[test]
fn fj3_at47_text_carry_over() {
    // TRACE: N, `ms1@2 --held @0`: after AT46, the lines "next:", the seat
    // line, line 5, AT76, the command line with the consent clause, and
    // line 10.
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(2, 'A', "abandon", "avocado"),
            S_LOAD_LIT.to_owned(),
            s_export(2, 'A', "m/270028'/1'/34'"),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --replace @2 --keys @2=KEY --word1 @2=WORD1 …`{S_CONSENT_LIT}",
                printed_value(&n)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
    // "after AT46": the line before "next:" is AT46's journal line (step O).
    let ls = out_lines(&o);
    let at = ls.iter().position(|l| l == "next:").expect("next:");
    assert!(
        at > 0 && ls[at - 1].starts_with("journal: "),
        "AT47 right after AT46:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_at47_runs_carry_over() {
    // TRACE: (run what you print) the command of `fj3_at47_text_carry_over`
    // with KEY = A2r1, WORD1 = A1 and "…" = `--keys @0=B0r0 @1=C1r0 --role
    // alice=creator:B --role bob=heir:C --role carol=cosigner:A
    // --hot-cold-seed --no-other-cards-on-these-paths --height H --time T`:
    // exit 0, AT77, AT9 for shape 0, AT8 for shape 1; without
    // `--hot-cold-seed`: exit 1, refused naming it, no card.
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    let w = s_command(&o);
    let pre = vec!["--keys".to_owned(), key('B', 0, 0), key('C', 1, 0)];
    let rs = ["alice=creator:B", "bob=heir:C", "carol=cosigner:A"];
    let filled = |post: &[&str]| {
        s_fill(
            &w,
            &[(2, arec(2, 1))],
            &[(2, aword1(2))],
            "",
            &s_rest(&pre, &rs, post),
        )
    };
    let argv = filled(&["--hot-cold-seed"]);
    // The clause names every flag that fills "…".
    let printed: Vec<&str> = w.iter().map(String::as_str).collect();
    for flag in argv.iter().filter(|a| a.starts_with("--")) {
        assert!(
            printed.contains(&flag.as_str())
                || S_CONSENT_LIT.contains(&format!("`{flag}"))
                || S_CONSENT_LIT.contains(&format!(" {flag} ")),
            "{flag} is not named"
        );
    }
    let made = s_run(&argv, DEVICE);
    exit(&made, 0);
    let t = out(&made);
    has_line(
        &t,
        "seat @2: letter A replaces F, round 1: a new seed (seed replacement)",
    );
    let at9_end = format!("): replaces shape 0 of card {}: sweep its funds", n.digest);
    assert!(
        t.lines()
            .any(|l| l.starts_with("shape 0 (id ") && l.ends_with(&at9_end)),
        "AT9 for shape 0:\n{t}"
    );
    has_line(
        &t,
        &format!(
            "shape 1 (id {}): carried over, same addresses as card {}",
            ids(&n)[1],
            n.digest
        ),
    );
    let refused = s_run(&filled(&[]), DEVICE);
    exit(&refused, 8);
    holds(&err(&refused), "`--hot-cold-seed`");
    lacks(&out(&refused), "card digest:");
}

#[test]
fn fj3_at47_hk_text() {
    // TRACE: HN, `hot --held @0,@1`: no line 3 to 6; the H-K hot line; the
    // command with `--retire-child B/24/I`; AT48's now form.
    let hn = hn();
    let o = los_on(&[&hn], "hot --held @0,@1");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            s_hk_line_hn(0),
            format!(
                "then run this: `mr create --supersedes {} --no-other-addenda --network testnet --replace @2 --hot-child B:24 --retire-child B/24/I …`{S_CONSENT_LIT}",
                printed_value(&hn)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
    // AT48's now form (errata E162): @0 signs shape 1's B path now.
    let at48: Vec<String> = out_lines(&o)
        .into_iter()
        .filter(|l| l.starts_with("you can sweep ") || l.starts_with("you cannot sweep "))
        .collect();
    assert_eq!(at48.len(), 1, "one AT48 line:\n{}", out(&o));
    assert!(
        at48[0].starts_with(
            "you can sweep shape 1 now with the seeds you hold, by its B path: sweep with `mr member "
        ),
        "{}",
        at48[0]
    );
}

#[test]
fn fj3_at47_hk_runs() {
    // TRACE: (run what you print) `fj3_at47_hk_text`'s command with
    // `--retire-child B/24/I` left out and "…" = `--seeds "<seed B's words>"
    // --keys @0=B0r0 @1=D1r0 --role alice=creator:B,D --role bob=heir:D
    // --no-other-cards-on-these-paths --height H --time T`: exit 0, AT77's
    // hot form for child 24/1.
    let hn = hn();
    let (x0, x1, _) = hot_letters();
    let o = los_on(&[&hn], "hot --held @0,@1");
    exit(&o, 0);
    let w = s_swap_pair(&s_command(&o), ["--retire-child", "B/24/I"], &[]);
    let pre = vec![
        "--seeds".to_owned(),
        words('B', 0),
        "--keys".to_owned(),
        key('B', 0, 0),
        key('D', 1, 0),
    ];
    let made = s_run(
        &s_fill(&w, &[], &[], "", &s_rest(&pre, &HN_ROLES, &[])),
        DEVICE,
    );
    exit(&made, 0);
    has_line(
        &out(&made),
        &format!(
            "seat @2 (hot): child 24/1 of B (letter {x1}) replaces child 24/0 of B (letter {x0}), round 1: a new child of the same parent"
        ),
    );
}

#[test]
fn fj3_at47_hs_text() {
    // TRACE: HN, `signer@0 --held @1`: the seat line for @0 (letter A),
    // line 5, AT76 for @0, the H-S hot line and the command.
    let hn = hn();
    let o = los_on(&[&hn], "signer@0 --held @1");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(0, 'A', "abandon", "avocado"),
            S_LOAD_LIT.to_owned(),
            s_export(0, 'A', "m/270028'/1'/32'"),
            "seat @2 is the hot seat and its parent B (seat @0) is replaced: the successor takes a first hot child of A, seat @0's new seed, never another child of B, with seed A in `--seeds`, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path m/270028'/1'/34'), `--hot-parent-passphrase yes|no` and `--hot-parent-fp FP`, FP seed A's master fingerprint".to_owned(),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --replace @0 --keys @0=KEY --word1 @0=WORD1 --replace @2 --hot-child A:24 --first-hot-child A …`{S_CONSENT_LIT}",
                printed_value(&hn)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
}

#[test]
fn fj3_at47_hs_runs() {
    // TRACE: (run what you print) `fj3_at47_hs_text`'s command with KEY =
    // A0r1, WORD1 = A1 and "…" = `--seeds "<seed A's words>" --keys
    // @1=D1r0 --role alice=creator:A,D --role bob=heir:D
    // --no-other-cards-on-these-paths --height H --time T`: exit 0; AT77
    // for @0 and the hot seat's.
    let hn = hn();
    let (x0, _, _) = hot_letters();
    let xa = xa();
    let o = los_on(&[&hn], "signer@0 --held @1");
    exit(&o, 0);
    let pre = vec![
        "--seeds".to_owned(),
        awords(0),
        "--keys".to_owned(),
        key('D', 1, 0),
    ];
    let made = s_run(
        &s_fill(
            &s_command(&o),
            &[(0, arec(0, 1))],
            &[(0, aword1(0))],
            "",
            &s_rest(&pre, &["alice=creator:A,D", "bob=heir:D"], &[]),
        ),
        DEVICE,
    );
    exit(&made, 0);
    let t = out(&made);
    has_line(
        &t,
        "seat @0: letter A replaces B, round 1: a new seed (seed replacement)",
    );
    has_line(
        &t,
        &format!(
            "seat @2 (hot): child 24/0 of A (letter {xa}) replaces child 24/0 of B (letter {x0}), round 1: a child of seat @0's new seed"
        ),
    );
}

#[test]
fn fj3_at47_hn_text() {
    // TRACE: HS, `signer@E --held @0,@1`: line 4 (letter A), line 5, no
    // AT76, the H-N hot line, the command; AT40 names E.
    let hs = hs();
    let o = los_on(&[&hs], "signer@E --held @0,@1");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            "the hot seat's new parent seed, which fills no seat: fresh letter A: choose word 1 from A's words (abandon … avocado), and dice or pills for the rest; list it in your creator role".to_owned(),
            S_LOAD_LIT.to_owned(),
            "seat @2 is the hot seat and its parent E, which fills no seat, is replaced: the successor takes a first hot child of the new parent seed A, never another child of E, with seed A in `--seeds`, listed in your creator role, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path m/270028'/1'/34') and `--hot-parent-passphrase yes|no`".to_owned(),
            format!(
                "then run this: `mr create --supersedes {} --no-other-addenda --network testnet --replace @2 --hot-child A:24 --first-hot-child A …`{S_CONSENT_LIT}",
                printed_value(&hs)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
    // AT40 names E (step O).
    assert!(
        out_lines(&o)
            .iter()
            .any(|l| l.starts_with("your hot wallet's seed is a child of E")),
        "AT40 names E:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_at47_hn_runs() {
    // TRACE: (run what you print) `fj3_at47_hn_text`'s command with "…" =
    // `--seeds "<seed A's words>" --keys @0=B0r0 @1=D1r0 --role
    // alice=creator:B,D,A --role bob=heir:D --no-other-cards-on-these-paths
    // --height H --time T`: exit 0; AT77's hot form for the new parent.
    let hs = hs();
    let (_, _, y0) = hot_letters();
    let xa = xa();
    let o = los_on(&[&hs], "signer@E --held @0,@1");
    exit(&o, 0);
    let pre = vec![
        "--seeds".to_owned(),
        awords(0),
        "--keys".to_owned(),
        key('B', 0, 0),
        key('D', 1, 0),
    ];
    let made = s_run(
        &s_fill(
            &s_command(&o),
            &[],
            &[],
            "",
            &s_rest(&pre, &["alice=creator:B,D,A", "bob=heir:D"], &[]),
        ),
        DEVICE,
    );
    exit(&made, 0);
    has_line(
        &out(&made),
        &format!(
            "seat @2 (hot): child 24/0 of A (letter {xa}) replaces child 24/0 of E (letter {y0}), round 1: a child of the new parent seed"
        ),
    );
}

#[test]
fn fj3_at47_root_line() {
    // TRACE: RN, `root --root-letters B,D --held @0`: the seat lines for @0
    // (C) and @1 (E), line 5, AT76 for both, the command with part 1b and
    // the consent clause, then the root line; no line 10.
    let rn = rn();
    let o = los_on(&[&rn], "root --root-letters B,D --held @0");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(0, 'C', "cactus", "copper"),
            s_seat_line(1, 'E', "divorce", "exit"),
            S_LOAD_LIT.to_owned(),
            s_export(0, 'C', "m/270028'/1'/32'"),
            s_export(1, 'E', "m/270028'/1'/33'"),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --root-letters B,D --replace @0 --keys @0=KEY --word1 @0=WORD1 --replace @1 --keys @1=KEY --word1 @1=WORD1 …`{S_CONSENT_LIT}",
                printed_value(&rn)
            ),
            "Or, to give seats @0 and @1 a new root's children instead of ordinary seeds (one new root plate; see `mr procedure the-root-plate-is-stolen`): make the new root with letters C and E, and run the same command with `--root - --root-first-card --seat-map C,E` added after the command's last `--root-letters` value (and after `--room 16` when the command has it), KEY and WORD1 of seats @0 and @1 then from the new root's children".to_owned(),
        ],
    );
    lacks(&out(&o), S_LINE10_LIT);
}

#[test]
fn fj3_at47_root_line_runs() {
    // TRACE: (run what you print) `fj3_at47_root_line`'s command with KEY =
    // C0r1 and E1r1, WORD1 = C1 and E1, "…" = `--role alice=creator:C,E
    // --role bob=heir:E --no-other-cards-on-these-paths --height H --time
    // T`: exit 0; then the root line's form: its flags added after
    // `--root-letters B,D`, KEY = R.C0r1 and R.E1r1, WORD1 = R.C1 and
    // R.E1, stdin `root_with_letters("C,E")`'s words: exit 0.
    let rn = rn();
    let o = los_on(&[&rn], "root --root-letters B,D --held @0");
    exit(&o, 0);
    let w = s_command(&o);
    let rest = s_rest(&[], &["alice=creator:C,E", "bob=heir:E"], &[]);
    let made = s_run(
        &s_fill(
            &w,
            &[(0, rec('C', 0, 1)), (1, rec('E', 1, 1))],
            &[(0, word1('C', 0)), (1, word1('E', 1))],
            "",
            &rest,
        ),
        DEVICE,
    );
    exit(&made, 0);
    // The root line's form: the flags of its first backtick pair, added
    // after `--root-letters B,D`.
    let line = out_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("Or, to give seats "))
        .expect("the root line");
    let flags = shell_words(&backticked(&line, "--root - "));
    let mut with = s(&["--root-letters", "B,D"]);
    with.extend(flags);
    let w2 = s_swap_pair(&w, ["--root-letters", "B,D"], &with);
    // `fj2_common::root_with_letters` takes the letters without commas
    // (TRACE's `root_with_letters("C,E")`; plan edit E601).
    let rw = root_with_letters("CE");
    let made = s_run(
        &s_fill(
            &w2,
            &[(0, wrec(&rw, 'C', 0, 1)), (1, wrec(&rw, 'E', 1, 1))],
            &[(0, wword1(&rw, 'C')), (1, wword1(&rw, 'E'))],
            "",
            &rest,
        ),
        &root_stdin(&rw),
    );
    exit(&made, 0);
}

#[test]
fn fj3_at47_part1b_without_root() {
    // TRACE: RN, `@0 --root-letters B,D --held @0` (no `root`): <R> = @0,
    // letter C (the root has letter A), no root line; the command holds `--root-letters B,D`; run
    // with KEY = C0r1, WORD1 = C1 and "…" = `--keys @1=FX1.D1r0 --role
    // alice=creator:C --role bob=heir:D --no-other-cards-on-these-paths
    // --height H --time T`: exit 0 and stdout holds AT28 (the kept
    // root-made seat @1). No line 10 (the run was given `--root-letters`).
    let rn = rn();
    let o = los_on(&[&rn], "@0 --root-letters B,D --held @0");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(0, 'C', "cactus", "copper"),
            S_LOAD_LIT.to_owned(),
            s_export(0, 'C', "m/270028'/1'/32'"),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --root-letters B,D --replace @0 --keys @0=KEY --word1 @0=WORD1 …`{S_CONSENT_LIT}",
                printed_value(&rn)
            ),
        ],
    );
    lacks(&out(&o), "Or, to give seats ");
    lacks(&out(&o), S_LINE10_LIT);
    let pre = vec!["--keys".to_owned(), fxkey(FX_1, 'D', 1, 0)];
    let filled = s_fill(
        &s_command(&o),
        &[(0, rec('C', 0, 1))],
        &[(0, word1('C', 0))],
        "",
        &s_rest(&pre, &["alice=creator:C", "bob=heir:D"], &[]),
    );
    let ran = s_run(&filled, DEVICE);
    let made = made_from(&filled, &ran);
    has_line(
        &made.stdout,
        &crate::w14s1_cli::s_at28(
            &[(1, "D")],
            &made,
            &format!("--card {}", printed_value(&rn)),
        ),
    );
}

#[test]
fn fj3_at47_room_successor() {
    // TRACE: U, `ms1@0 --held @1`: line 2; AT76 for @0 (its new letter) and
    // @1 (U's letter) at round 0; the command holds `--room 16` and
    // `--shapes <file>`, followed by the <file> clause and the consent
    // clause; run with <file> U's template as one block in card seats, KEY
    // and WORD1 from `own_seed(<L>, 0, "")` and "…" = `--keys @1=<U's
    // seat-1 seed's record at m/270028'/1'/1'>`, the roles, the sibling
    // answer and the tip: exit 0.
    let (u, up) = u();
    let ls = letters_of(&u);
    let l1 = ls[1];
    // <L>: the lowest letter U does not name (U's seat letters; U has no
    // bundle entry).
    let l = ('A'..='P')
        .find(|c| !ls.contains(c))
        .expect("a free letter");
    let o = los_on(&[&u], "ms1@0 --held @1");
    exit(&o, 0);
    let b = s_w14_after_next(&o);
    assert_eq!(
        b[0],
        "this card has no path convention: its successor is a full move, every seat at a new round"
    );
    assert_eq!(b[1], S_SIBLING_HINT_LIT, "line 2a after line 2");
    assert!(
        b[2].starts_with(&format!(
            "seat @0: fresh letter {l}: choose word 1 from {l}'s words ("
        )),
        "line 3: {}",
        b[2]
    );
    s_w14_block_is(
        &o,
        &[
            b[0].clone(),
            S_SIBLING_HINT_LIT.to_owned(),
            b[2].clone(),
            S_LOAD_LIT.to_owned(),
            s_export(0, l, "m/270028'/1'/0'"),
            s_export(1, l1, "m/270028'/1'/1'"),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --room 16 --replace @0 --keys @0=KEY --word1 @0=WORD1 --shapes <file> …`{S_FILE_LIT}{S_CONSENT_LIT}",
                printed_value(&u)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
    let new = crate::root_fixtures::own_seed(l, 0, "");
    let pre = vec![
        "--keys".to_owned(),
        format!("@1={}", record_of(&up.seed(1), "m/270028'/1'/1'", NET)),
    ];
    let rs = format!("alice=creator:{l},{l1}");
    let made = s_run(
        &s_fill(
            &s_command(&o),
            &[(0, record_of(&new, "m/270028'/1'/0'", NET))],
            &[(0, new.word1().to_owned())],
            &shapes(&[U_BLOCK]),
            &s_rest(&pre, &[&rs], &[]),
        ),
        DEVICE,
    );
    exit(&made, 0);
}

#[test]
fn fj3_at47_letters_short() {
    // TRACE: LX's live card with every other card of LX as `--card`,
    // `ms1@0 --held @0`: after "next:", one line, AT17; no command.
    let (x, a1, a2, a3) = full_chain();
    let o = los_on(&[&x, &a1, &a2, &a3], "ms1@0 --held @0");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &["no letter is free for seat @0: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
    lacks(&out(&o), "then run this");
}

#[test]
fn fj3_at47_at7_form() {
    // TRACE: N with `--card <S's strings> --card <S′'s strings>`, `ms1@0
    // --held @1`: exit 0; stderr holds AT7 prefixed "warning: "; AT47 is
    // "next:" then AT7's text, unprefixed, and nothing else.
    let n = n();
    let s1 = s_(&n);
    let s2 = s_prime(&n);
    let o = los_on(&[&n, &s1, &s2], "ms1@0 --held @1");
    exit(&o, 0);
    let at7 = format!(
        "two successors of card {}: {} and {}; a set has one live chain: give only the cards of this set's chain, and ask the creator which successor is live",
        n.digest, s1.digest, s2.digest
    );
    has_line(&err(&o), &format!("warning: {at7}"));
    s_w14_block_is(&o, &[at7]);
}

#[test]
fn fj3_at47_check3_form() {
    // TRACE: N with `--card <A's strings> --card <AY's strings>`, `ms1@0
    // --held @1`: exit 0; stderr warns chain check 3; AT47 is "next:" then
    // that line, whole.
    let n = n();
    let a = a(&n);
    let ay = ay(&n);
    let o = los_on(&[&n, &a, &ay], "ms1@0 --held @1");
    exit(&o, 0);
    assert!(
        err_lines(&o).iter().any(|l| l.starts_with(&format!(
            "warning: card {}'s new seats start at @",
            ay.digest
        ))),
        "chain check 3 warned:\n{}",
        err(&o)
    );
    s_w14_block_is(
        &o,
        &["this chain fails a chain-wide check (above): no successor can absorb it; start a new seed set, giving every card of this set as `--sibling`: see `mr procedure a-new-set-when-letters-run-out`".to_owned()],
    );
}

#[test]
fn fj3_recipe_hot_command() {
    // TRACE: (run what you print) §7a's recipe command "`mr lost-or-stolen
    // MR1_CARD hot`" on HN, with `--held @0,@1` and the tip: exit 0, the
    // AT47 H-K form of `fj3_at47_hk_text`. The command is read from the
    // spec's §7a text (the recipe's own words), MR1_CARD = HN's strings.
    let hn = hn();
    let spec = spec_file_text();
    let line = spec
        .lines()
        .find(|l| l.contains("Run `mr lost-or-stolen MR1_CARD hot`"))
        .expect("§7a's recipe line");
    let mut w = Vec::new();
    for x in shell_words(&backticked(line, "mr lost-or-stolen ")) {
        if x == "MR1_CARD" {
            w.extend(hn.strings.iter().cloned());
        } else {
            w.push(x);
        }
    }
    assert_eq!(w.remove(0), "mr");
    w.extend(s(&["--held", "@0,@1", "--network", "testnet"]));
    w.extend(crate::root_fixtures::tip_args("testnet"));
    let o = crate::fj1_common::run(&w);
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            s_hk_line_hn(0),
            format!(
                "then run this: `mr create --supersedes {} --no-other-addenda --network testnet --replace @2 --hot-child B:24 --retire-child B/24/I …`{S_CONSENT_LIT}",
                printed_value(&hn)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
}

#[test]
fn fj3_at47_r_sources() {
    // New row (plan step S, lesson (a)): <R> is AT41's seats and AT43's,
    // each once, ascending: on N, AT41's list only (`ms1@2 --held @0`),
    // AT43's list only (`--destroyed ms1@0 --destroyed signer@0 --held
    // @1`), and both (`ms1@2 --destroyed ms1@0 --destroyed signer@0 --held
    // @1`).
    let n = n();
    let v = printed_value(&n);
    let cmd = |parts: &str| {
        format!(
            "{S_RUN_KEYS_LIT}`mr create --supersedes {v} --no-other-addenda --network testnet {parts} …`{S_CONSENT_LIT}"
        )
    };
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    assert_eq!(
        s_command_line(&o),
        cmd("--replace @2 --keys @2=KEY --word1 @2=WORD1")
    );
    let o = los_on(&[&n], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(0, 'A', "abandon", "avocado"),
            S_LOAD_LIT.to_owned(),
            s_export(0, 'A', "m/270028'/1'/32'"),
            cmd("--replace @0 --keys @0=KEY --word1 @0=WORD1"),
            S_LINE10_LIT.to_owned(),
        ],
    );
    let o = los_on(
        &[&n],
        "ms1@2 --destroyed ms1@0 --destroyed signer@0 --held @1",
    );
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(0, 'A', "abandon", "avocado"),
            s_seat_line(2, 'D', "copy", "divide"),
            S_LOAD_LIT.to_owned(),
            s_export(0, 'A', "m/270028'/1'/32'"),
            s_export(2, 'D', "m/270028'/1'/34'"),
            cmd(
                "--replace @0 --keys @0=KEY --word1 @0=WORD1 --replace @2 --keys @2=KEY --word1 @2=WORD1",
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
}

#[test]
fn fj3_at47_fate_triggers() {
    // New row (plan step S, lesson (a)): the parent's fate *replaced* by
    // each of its three triggers (`@<p>` in <R>, here through AT43's gone
    // seats; a seatless parent named plain by a letter item, row
    // `fj3_at47_hn_text`; a seatless parent's two carriers destroyed), and
    // *kept* (plain `hot` with a seatless parent: H-K with no
    // `--hot-parent-fp`); `--destroyed hot` alone and one destroyed carrier
    // of a seatless parent put no `@<h>` in <R> (no AT47).
    let hn = hn();
    let hs = hs();
    let o = los_on(&[&hn], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    exit(&o, 0);
    let b = s_w14_after_next(&o);
    assert!(
        b.iter().any(|l| l.starts_with(
            "seat @2 is the hot seat and its parent B (seat @0) is replaced: the successor takes a first hot child of A, seat @0's new seed, never another child of B, "
        )),
        "H-S through the gone parent:\n{}",
        out(&o)
    );
    assert_eq!(
        s_command_line(&o),
        format!(
            "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --replace @0 --keys @0=KEY --word1 @0=WORD1 --replace @2 --hot-child A:24 --first-hot-child A …`{S_CONSENT_LIT}",
            printed_value(&hn)
        )
    );
    let o = los_on(
        &[&hs],
        "--destroyed ms1@E --destroyed signer@E --held @0,@1",
    );
    exit(&o, 0);
    let b = s_w14_after_next(&o);
    assert_eq!(b[0], S_SIBLING_HINT_LIT, "line 2a first");
    assert_eq!(
        b[1],
        "the hot seat's new parent seed, which fills no seat: fresh letter A: choose word 1 from A's words (abandon … avocado), and dice or pills for the rest; list it in your creator role"
    );
    assert_eq!(b[2], S_LOAD_LIT, "line 5 after line 4 alone");
    assert!(
        b.iter().any(|l| l.starts_with(
            "seat @2 is the hot seat and its parent E, which fills no seat, is replaced: "
        )),
        "H-N through both carriers:\n{}",
        out(&o)
    );
    let o = los_on(&[&hs], "hot --held @0,@1");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            "seat @2 is the hot seat: the successor takes the next hot child of E, above index 0, the stolen child's, with seed E in `--seeds`, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path m/270028'/1'/34') and `--hot-parent-passphrase yes|no`; give every card of another set that holds a child of E as `--sibling`: the new child must sit above that set's children too; `--retire-child E/24/I` below names one other child of E, I its index: give it once for each other child your kit notes list on the stolen device's line and on the line of each device or backup synced with it, and leave it out when they list none".to_owned(),
            format!(
                "then run this: `mr create --supersedes {} --no-other-addenda --network testnet --replace @2 --hot-child E:24 --retire-child E/24/I …`{S_CONSENT_LIT}",
                printed_value(&hs)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
    for (m, items) in [
        (&hn, "--destroyed hot --held @0,@1"),
        (&hs, "--destroyed ms1@E --held @0,@1"),
    ] {
        let o = los_on(&[m], items);
        exit(&o, 0);
        assert_eq!(
            count_line(&out(&o), "next:"),
            0,
            "{items}: no AT47:\n{}",
            out(&o)
        );
    }
}

#[test]
fn fj3_at47_root_line_conditions() {
    // New row (plan step S, lessons (a) and (b)): the root line's condition
    // (ii) fails (RN, `--destroyed root --destroyed signer@0 --root-letters
    // B,D --held @1`: <R> = @0 lacks root-made @1): no A skip, no root
    // line; condition (iii) fails (RN with three addenda leaving only A and
    // P free, `root --root-letters B,D --held @0`): the step takes A as
    // usual, no root line, and <chain flags> names every addendum with no
    // `--no-other-addenda`. Line 10 is silent in both (`--root-letters`).
    let rn = rn();
    let o = los_on(
        &[&rn],
        "--destroyed root --destroyed signer@0 --root-letters B,D --held @1",
    );
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(0, 'C', "cactus", "copper"),
            S_LOAD_LIT.to_owned(),
            s_export(0, 'C', "m/270028'/1'/32'"),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --root-letters B,D --replace @0 --keys @0=KEY --word1 @0=WORD1 …`{S_CONSENT_LIT}",
                printed_value(&rn)
            ),
        ],
    );
    let chain = s_rn_chain(&rn);
    let cards: Vec<&Made> = std::iter::once(&rn).chain(chain.iter()).collect();
    let o = los_on(&cards, "root --root-letters B,D --held @0");
    exit(&o, 0);
    let flags: Vec<String> = chain
        .iter()
        .map(|c| format!("--card {}", printed_value(c)))
        .collect();
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(0, 'A', "abandon", "avocado"),
            s_seat_line(1, 'P', "useless", "zoo"),
            S_LOAD_LIT.to_owned(),
            s_export(0, 'A', "m/270028'/1'/32'"),
            s_export(1, 'P', "m/270028'/1'/33'"),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} {} --network testnet --root-letters B,D --replace @0 --keys @0=KEY --word1 @0=WORD1 --replace @1 --keys @1=KEY --word1 @1=WORD1 …`{S_CONSENT_LIT}",
                printed_value(&rn),
                flags.join(" ")
            ),
        ],
    );
    // Condition (ii) holding without (i): RN, `@0 @1 --root-letters B,D
    // --held @0` (every root-made seat in <R>, `root` not named): no A
    // skip, no root line.
    let o = los_on(&[&rn], "@0 @1 --root-letters B,D --held @0");
    exit(&o, 0);
    let b = s_w14_after_next(&o);
    assert_eq!(b[0], S_SIBLING_HINT_LIT, "line 2a first");
    assert_eq!(b[1], s_seat_line(0, 'C', "cactus", "copper"));
    assert_eq!(b[2], s_seat_line(1, 'E', "divorce", "exit"));
    lacks(&out(&o), "Or, to give seats ");
    // All three conditions with a kept seat: RN with its first addendum
    // (new seats @2 … @5, letters C, E, F and G), `root --root-letters B,D
    // --held @0`: the A skip gives H and I, and <map> keeps each added
    // seat's letter.
    let o = los_on(&[&rn, &chain[0]], "root --root-letters B,D --held @0");
    exit(&o, 0);
    let b = s_w14_after_next(&o);
    assert_eq!(b[0], S_SIBLING_HINT_LIT, "line 2a first");
    assert_eq!(b[1], s_seat_line(0, 'H', "hybrid", "lend"));
    assert_eq!(
        b.last(),
        Some(&"Or, to give seats @0 and @1 a new root's children instead of ordinary seeds (one new root plate; see `mr procedure the-root-plate-is-stolen`): make the new root with letters H and I, and run the same command with `--root - --root-first-card --seat-map H,I,C,E,F,G` added after the command's last `--root-letters` value (and after `--room 16` when the command has it), KEY and WORD1 of seats @0 and @1 then from the new root's children".to_owned()),
        "the root line:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_at47_chain_flags() {
    // New row (plan step S, lesson (a)): <card strings> and <chain flags>
    // over the cards given: a retired positional card (HN with `--card
    // <HN1's strings>`, `ms1@1 --held @0`) prints the live base card HN1's
    // strings and `--card <HN's strings>`, AT76 at HN1's round; a live
    // addendum given (N with `--card <A's strings>`, `ms1@2 --held @0`)
    // drops `--no-other-addenda`, and the command runs (run what you
    // print).
    let hn = hn();
    let hn1 = hn1(&hn);
    let o = los_on(&[&hn, &hn1], "ms1@1 --held @0");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[
            S_SIBLING_HINT_LIT.to_owned(),
            s_seat_line(1, 'A', "abandon", "avocado"),
            S_LOAD_LIT.to_owned(),
            s_export(1, 'A', "m/270028'/1'/33'"),
            format!(
                "{S_RUN_KEYS_LIT}`mr create --supersedes {} --card {} --no-other-addenda --no-other-retired-cards --network testnet --replace @1 --keys @1=KEY --word1 @1=WORD1 …`{S_CONSENT_LIT}",
                printed_value(&hn1),
                printed_value(&hn)
            ),
            S_LINE10_LIT.to_owned(),
        ],
    );
    let n = n();
    let a = a(&n);
    let o = los_on(&[&n, &a], "ms1@2 --held @0");
    exit(&o, 0);
    assert_eq!(
        s_command_line(&o),
        format!(
            "{S_RUN_KEYS_LIT}`mr create --supersedes {} --card {} --network testnet --replace @2 --keys @2=KEY --word1 @2=WORD1 …`{S_CONSENT_LIT}",
            printed_value(&n),
            printed_value(&a)
        )
    );
    let pre = vec![
        "--keys".to_owned(),
        key('B', 0, 0),
        key('C', 1, 0),
        key('G', 3, 0),
    ];
    let rs = [
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:A",
        "dan=cosigner:G",
    ];
    let made = s_run(
        &s_fill(
            &s_command(&o),
            &[(2, arec(2, 1))],
            &[(2, aword1(2))],
            "",
            &s_rest(&pre, &rs, &["--hot-cold-seed"]),
        ),
        DEVICE,
    );
    exit(&made, 0);
    has_line(
        &out(&made),
        "seat @2: letter A replaces F, round 1: a new seed (seed replacement)",
    );
    // A card given twice is read once (J1 plan review r2 s1-3 I-1): N with
    // `--card <N's strings>` prints no `--card`.
    let o = los_on(&[&n, &n], "ms1@2 --held @0");
    exit(&o, 0);
    assert_eq!(
        s_command_line(&o),
        format!(
            "{S_RUN_KEYS_LIT}`mr create --supersedes {} --no-other-addenda --network testnet --replace @2 --keys @2=KEY --word1 @2=WORD1 …`{S_CONSENT_LIT}",
            printed_value(&n)
        )
    );
    // A card given twice is read once in the sweep order too (J3 plan
    // review r1 L I-2, row 4; its AT48 half is `fj3_at48_chain_cards_order`'s,
    // step H's).
    let o = los_on(&[&n, &n], "ms1@2 --held @0");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!("sweep order: shape 0 of card {}", n.digest),
    );
}

#[test]
fn fj3_at47_hk_runs_retire_child() {
    // New row (plan step S; FOLLOWUPS `mr-fold-j3-spec-r1-deferred-minors`
    // M-8, AT47's part): (run what you print) `fj3_at47_hk_text`'s command
    // with I = 1 (`--retire-child B/24/1`, a child the kit notes list) and
    // `fj3_at47_hk_runs`' "…": exit 0, the new child above index 1.
    let hn = hn();
    let (x0, _, _) = hot_letters();
    let x2 = letter_of(&child(&seed('B', 0), 2));
    let o = los_on(&[&hn], "hot --held @0,@1");
    exit(&o, 0);
    let w = s_swap_pair(
        &s_command(&o),
        ["--retire-child", "B/24/I"],
        &s(&["--retire-child", "B/24/1"]),
    );
    let pre = vec![
        "--seeds".to_owned(),
        words('B', 0),
        "--keys".to_owned(),
        key('B', 0, 0),
        key('D', 1, 0),
    ];
    let made = s_run(
        &s_fill(&w, &[], &[], "", &s_rest(&pre, &HN_ROLES, &[])),
        DEVICE,
    );
    exit(&made, 0);
    has_line(
        &out(&made),
        &format!(
            "seat @2 (hot): child 24/2 of B (letter {x2}) replaces child 24/0 of B (letter {x0}), round 1: a new child of the same parent"
        ),
    );
}

#[test]
fn fj3_at47_letters_short_new_parent() {
    // New row (plan step S, lesson (a)): AT17's <what> names "the hot
    // seat's new parent seed" when H-N's <P'> gets no letter, then "the hot
    // seat's new child" (J3 plan review r1 S I-1): HS with three addenda
    // naming every letter, `signer@E --held @0,@1`: after "next:", one line,
    // AT17; no command.
    let hs = hs();
    let chain = s_hs_chain(&hs);
    let cards: Vec<&Made> = std::iter::once(&hs).chain(chain.iter()).collect();
    let o = los_on(&cards, "signer@E --held @0,@1");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &["no letter is free for the hot seat's new parent seed and the hot seat's new child: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
    lacks(&out(&o), "then run this");
}

#[test]
fn fj3_at47_addendum_form() {
    // New row (plan step S): AT47's addendum form (J3-OPEN Q6; review r1
    // I-4) measured at step S, before steps O and G print the lines rows
    // `fj3_addendum_needs_base` and `fj3_addendum_alone_gone_seat` check
    // first: AH alone, `ms1@3 --held @0`: AT47 is "next:" then the addendum
    // line, and nothing else; `mk1@2 --held @0` leaves <R> empty: no AT47.
    let hn = hn();
    let ah = ah(&hn);
    let o = los_on(&[&ah], "ms1@3 --held @0");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &[format!(
            "card {} is an addendum of set {}: a successor replaces its base card's seats too: give the base card and every other card of this set with `--card`, and run again for the successor's command",
            ah.digest, hn.set_id
        )],
    );
    let o = los_on(&[&ah], "mk1@2 --held @0");
    exit(&o, 0);
    assert_eq!(count_line(&out(&o), "next:"), 0, "no AT47:\n{}", out(&o));
}

#[test]
fn fj3_at47_root_line_hot_parent() {
    // New row (plan step S, lesson (a)): the root line when `@<p>` is in
    // <list> (spec §5f *The root line*: "; the hot seat's new parent <P'> is
    // then the new root's child …") and <map>'s `hot` at `@<h>`: RH (root
    // FX1 {B, D}, hot seat @2 a child of B), `root --root-letters B,D
    // --held @1`: <R> = @0, @1 and @2, H-S with <P'> @0's new letter.
    // (run what you print) the command, then its root form.
    let rh = rh();
    let x = rh.card().seat_letters[2];
    let pool: Vec<u8> = (1..16u8).filter(|l| ![1, 3, x].contains(l)).collect();
    let c = |l: u8| mr_codec::header::letter_char(l);
    let (p, l1) = (c(pool[0]), c(pool[1]));
    let o = los_on(&[&rh], "root --root-letters B,D --held @1");
    exit(&o, 0);
    let b = s_w14_after_next(&o);
    assert!(
        b.iter().any(|l| l.starts_with(&format!(
            "seat @2 is the hot seat and its parent B (seat @0) is replaced: the successor takes a first hot child of {p}, seat @0's new seed, never another child of B, "
        ))),
        "H-S:\n{}",
        out(&o)
    );
    let root_line = format!(
        "Or, to give seats @0 and @1 a new root's children instead of ordinary seeds (one new root plate; see `mr procedure the-root-plate-is-stolen`): make the new root with letters {p} and {l1}, and run the same command with `--root - --root-first-card --seat-map {p},{l1},hot` added after the command's last `--root-letters` value (and after `--room 16` when the command has it), KEY and WORD1 of seats @0 and @1 then from the new root's children; the hot seat's new parent {p} is then the new root's child: `create` derives it; give no seed and no records for it"
    );
    assert_eq!(
        b.last(),
        Some(&root_line),
        "the root line last:\n{}",
        out(&o)
    );
    let w = s_command(&o);
    assert!(
        s_command_line(&o).contains(&format!(
            "--replace @2 --hot-child {p}:24 --first-hot-child {p} …`"
        )),
        "H-S's part 5:\n{}",
        out(&o)
    );
    let (sp, s1) = (
        crate::root_fixtures::own_seed(p, 0, ""),
        crate::root_fixtures::own_seed(l1, 1, ""),
    );
    let rs_text = [format!("alice=creator:{p},{l1}"), format!("bob=heir:{l1}")];
    let rs: Vec<&str> = rs_text.iter().map(String::as_str).collect();
    let pre = vec!["--seeds".to_owned(), sp.words_text().to_string()];
    let made = s_run(
        &s_fill(
            &w,
            &[(0, record_at(&sp, 0, 1)), (1, record_at(&s1, 1, 1))],
            &[(0, sp.word1().to_owned()), (1, s1.word1().to_owned())],
            "",
            &s_rest(&pre, &rs, &[]),
        ),
        DEVICE,
    );
    exit(&made, 0);
    let flags = shell_words(&backticked(&root_line, "--root - "));
    let mut with = s(&["--root-letters", "B,D"]);
    with.extend(flags);
    let w2 = s_swap_pair(&w, ["--root-letters", "B,D"], &with);
    let rw = root_with_letters(&format!("{p}{l1}"));
    let made = s_run(
        &s_fill(
            &w2,
            &[(0, wrec(&rw, p, 0, 1)), (1, wrec(&rw, l1, 1, 1))],
            &[(0, wword1(&rw, p)), (1, wword1(&rw, l1))],
            "",
            &s_rest(&[], &rs, &[]),
        ),
        &root_stdin(&rw),
    );
    exit(&made, 0);
}

/// TRACE `fj3_at47_sibling_letter` (spec §5f *AT47*, Letters, "`--sibling`
/// cards included"; J3-PLAN-OPEN Q7, C+; plan step S). Mutations it kills:
/// `used` from the chain's cards alone (`.chain(run.siblings.iter())`
/// removed): letter A, and `create` refuses the printed command with AT15;
/// line 2a printed with `--sibling` given.
#[test]
fn fj3_at47_sibling_letter() {
    let n = n();
    let sb = sb(&n);
    let mut a = los_args(&[&n], "ms1@2 --held @0");
    a.extend(s(&["--sibling", &sb.value()]));
    let o = los(&a);
    exit(&o, 0);
    has_line(&out(&o), &s_seat_line(2, 'D', "copy", "divide"));
    has_line(&out(&o), &s_export(2, 'D', "m/270028'/1'/34'"));
    lacks(&out(&o), S_SIBLING_HINT_LIT);
    let pre = vec!["--keys".to_owned(), key('B', 0, 0), key('C', 1, 0)];
    let post = ["--hot-cold-seed", "--sibling", &sb.value()];
    let rest = |carol: &str| {
        let mut r = s_rest(&pre, &["alice=creator:B", "bob=heir:C", carol], &post);
        r.retain(|x| x != "--no-other-cards-on-these-paths");
        r
    };
    let made = s_run(
        &s_fill(
            &s_command(&o),
            &[(2, rec('D', 2, 1))],
            &[(2, word1('D', 2))],
            "",
            &rest("carol=cosigner:D"),
        ),
        DEVICE,
    );
    exit(&made, 0);
    has_line(
        &out(&made),
        "seat @2: letter D replaces F, round 1: a new seed (seed replacement)",
    );
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    has_line(&out(&o), &s_seat_line(2, 'A', "abandon", "avocado"));
    let refused = s_run(
        &s_fill(
            &s_command(&o),
            &[(2, arec(2, 1))],
            &[(2, aword1(2))],
            "",
            &rest("carol=cosigner:A"),
        ),
        DEVICE,
    );
    exit(&refused, 2);
    holds(
        &err(&refused),
        &format!(
            "mr: seed letter A at seat @2 is already used by card {} given to this run: ",
            sb.digest
        ),
    );
    lacks(&out(&refused), "card digest:");
}

/// TRACE `fj3_at47_sibling_hint` (spec §5f *AT47*, line 2a; J3-PLAN-OPEN
/// Q7, C+; plan step S). Mutations it kills: line 2a's condition `true`
/// (it prints with `--sibling`, and on HN `hot`, no line 3 or 4), line 2a
/// after the seat lines (or never), and, in the rows' helper,
/// `s_is_at47_line` without line 2a's start (AT47's block then ends before
/// it: `b[0]` is missing).
#[test]
fn fj3_at47_sibling_hint() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    let b = s_w14_after_next(&o);
    assert_eq!(
        b.first(),
        Some(&S_SIBLING_HINT_LIT.to_owned()),
        "line 2a right after \"next:\":\n{}",
        out(&o)
    );
    assert!(
        b.get(1).is_some_and(|l| l.starts_with("seat @2: ")),
        "the seat line right after line 2a:\n{}",
        out(&o)
    );
    let mut a = los_args(&[&n], "ms1@2 --held @0");
    a.extend(s(&["--sibling", &n.value()]));
    let o = los(&a);
    exit(&o, 0);
    has_line(&out(&o), &s_seat_line(2, 'A', "abandon", "avocado"));
    lacks(&out(&o), S_SIBLING_HINT_LIT);
    let hn = hn();
    let o = los_on(&[&hn], "hot --held none");
    exit(&o, 0);
    has_line(&out(&o), "next:");
    lacks(&out(&o), S_SIBLING_HINT_LIT);
}

#[test]
fn fj3_at47_letters_short_hot_child() {
    // New row (J3 plan review r1 S I-1): with `@<h>` in <R>, the successor's
    // new hot child needs a free letter too: HS with three addenda naming
    // every letter, `hot --held @0,@1` (H-K, no seat but `@<h>` to fill):
    // after "next:", one line, AT17 for "the hot seat's new child"; no
    // command.
    let hs = hs();
    let chain = s_hs_chain(&hs);
    let cards: Vec<&Made> = std::iter::once(&hs).chain(chain.iter()).collect();
    let o = los_on(&cards, "hot --held @0,@1");
    exit(&o, 0);
    s_w14_block_is(
        &o,
        &["no letter is free for the hot seat's new child: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
    lacks(&out(&o), "then run this");
}

#[test]
fn fj3_at48_text() {
    let hn = hn();
    let o = los_on(&[&hn], "hot --held @1");
    exit(&o, 0);
    let line = format!(
        "you can sweep every deposit to shape 1 older than 52,560 blocks (328 to 402 days) now with the seeds you hold, by its D path, and each younger deposit once it is 52,560 blocks (328 to 402 days) old: sweep with `mr member {} --network testnet --shape 1 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS). With B as well (from their holders or the estate), you can sweep all of it now by its B path.",
        hn.strings.join(" ")
    );
    let at = h_at(&o, &line);
    // AT47 prints, then AT48 (spec §5f *The triage*, item 10).
    let next = h_at(&o, "next:");
    let gloss = h_at_prefix(
        &o,
        "E and S: the epoch and slot of a member that holds funds",
    );
    h_in_order(&o, &[next, at, gloss]);
    assert_eq!(
        gloss,
        at + 1,
        "the gloss line follows the AT48 line:\n{}",
        out(&o)
    );
    assert_eq!(h_at48_lines(&o), vec![line], "one AT48 line:\n{}", out(&o));
}

#[test]
fn fj3_at48_member_runs() {
    let hn = hn();
    let o = los_on(&[&hn], "hot --held @1");
    exit(&o, 0);
    let line = h_at48_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("you can sweep every deposit to shape 1 "))
        .unwrap_or_else(|| panic!("no AT48 line for shape 1 in:\n{}", out(&o)));
    let m = h_run(
        &line,
        0,
        0,
        H,
        &[words('D', 1)],
        Some(&[hn.plate(0), hn.plate(2)]),
    );
    exit(&m, 0);
    h_has_trimmed_prefix(&m, "path @1: your seeds sign it");
    h_compromised_member_run(&m);
}

#[test]
fn fj3_at48_shortfall() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held none");
    exit(&o, 0);
    assert_eq!(
        h_at48_lines(&o),
        vec!["you cannot sweep shape 0 now with the seeds you hold. With B and C as well (from their holders or the estate), you can sweep it now by its 2 of {B, C, F} path.".to_owned()],
        "{}",
        out(&o)
    );
    let o = los_on(&[&n], "ms1@2 --held @0");
    exit(&o, 0);
    // F, a thief's key, is never suggested.
    assert_eq!(
        h_at48_lines(&o),
        vec!["you cannot sweep shape 0 now with the seeds you hold. With C as well (from their holders or the estate), you can sweep it now by its 2 of {B, C, F} path.".to_owned()],
        "{}",
        out(&o)
    );
}

#[test]
fn fj3_at48_no_path() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @2");
    exit(&o, 0);
    assert_eq!(
        h_at48_lines(&o),
        vec!["you cannot sweep shape 0 now with the seeds you hold. With B or C as well (from their holders or the estate), you can sweep it now by its 2 of {B, C, F} path.".to_owned()],
        "{}",
        out(&o)
    );
    let s1p = s1p(&n1p());
    let o = los_on(&[&s1p], "ms1@0 --held none");
    exit(&o, 0);
    assert_eq!(
        h_at48_lines(&o),
        vec!["you cannot sweep shape 0 now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.".to_owned()],
        "{}",
        out(&o)
    );
    // No line printed the `mr member` command, so no "E and S" line (§5f
    // *AT48*: "After the first line that printed the `mr member` command").
    assert_eq!(h_count(&o, "E and S: "), 0, "{}", out(&o));
}

#[test]
fn fj3_at48_r_empty() {
    let n = n();
    let s_card = s_(&n);
    let id_n0 = ids(&n)[0].clone();
    let o = los_on(&[&n, &s_card], "ms1@2 --held @0");
    exit(&o, 0);
    assert_eq!(
        h_count(&o, "next:"),
        0,
        "<R> is empty: no AT47:\n{}",
        out(&o)
    );
    assert_eq!(
        h_at48_lines(&o),
        vec![format!(
            "you cannot sweep shape 0 of card {} now with the seeds you hold. With C as well (from their holders or the estate), you can sweep it now by its 2 of {{B, C, F}} path.",
            n.digest
        )],
        "{}",
        out(&o)
    );
    h_at(
        &o,
        &format!(
            "Treat as stolen (recommended): take no address from shapes {id_n0} and sweep in the order above; no seat of the live chain uses the ms1 plate of F, so no successor is needed"
        ),
    );
    h_at(
        &o,
        &format!(
            "journal: DATE: the ms1 plate of F reported missing or taken; treated as stolen (or: not treated as stolen, because REASON); shapes {id_n0} stopped"
        ),
    );
    let warning = format!(
        "warning: card {} is retired: `ms1@2` names its seat @2's seed, F; the live chain's seat @2 is now H: if what you name is H's, run this again with the live card {} as the card and this one with `--card`",
        n.digest, s_card.digest
    );
    has_line(&err(&o), &warning);
    lacks(&err(&o), "`--held @0`");
    // Run what you print: the live card as the card, this one with `--card`.
    let o = los_on(&[&s_card, &n], "ms1@2 --held @0");
    exit(&o, 0);
    lacks(&err(&o), "is retired");
    let at41 = h_at_prefix(&o, "Treat as stolen (recommended): ");
    assert!(
        out_lines(&o)[at41].ends_with("then make a successor replacing seats @2"),
        "{}",
        out(&o)
    );
    let o = los_on(
        &[&n, &s_card],
        "--destroyed ms1@2 --destroyed signer@2 --held @0",
    );
    exit(&o, 0);
    lacks(&out(&o), "then make a successor");
    let e = err_lines(&o);
    let w2 = warning.replace("`ms1@2`", "`signer@2`");
    let a = e
        .iter()
        .position(|l| *l == warning)
        .unwrap_or_else(|| panic!("no {warning:?} in:\n{}", err(&o)));
    let b = e
        .iter()
        .position(|l| *l == w2)
        .unwrap_or_else(|| panic!("no {w2:?} in:\n{}", err(&o)));
    assert!(a < b, "the `ms1@2` warning first:\n{}", err(&o));
}

#[test]
fn fj3_at48_not_gone() {
    let n = n();
    let o = los_on(
        &[&n],
        "ms1@2 --destroyed ms1@1 --destroyed signer@1 --held @0",
    );
    exit(&o, 0);
    assert_eq!(
        h_at48_lines(&o),
        vec!["you cannot sweep shape 0 now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.".to_owned()],
        "{}",
        out(&o)
    );
    lacks(&out(&o), "C as well");
    h_at(
        &o,
        "seat @1 (letter C): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made C, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds C, on a signer or its own ms1 plate, runs this again adding `--held @1`, and C is not gone",
    );
}

#[test]
fn fj3_at48_member_no_plates() {
    let n = n();
    let o = los_on(&[&n], "signer@0 ms1@0 --held @1,@2");
    exit(&o, 0);
    let line = h_at48_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("you can sweep every deposit to shape 1 older than 52,560 blocks (328 to 402 days) now with the seeds you hold, by its C path, "))
        .unwrap_or_else(|| panic!("no first-form AT48 line for shape 1 in:\n{}", out(&o)));
    let (b, c, f) = (words('B', 0), words('C', 1), words('F', 2));
    let m = h_run(&line, 0, 0, H, &[b, c.clone(), f.clone()], None);
    exit(&m, 0);
    h_has_trimmed(&m, "path @0: your seeds sign it; open now");
    h_compromised_member_run(&m);
    let m = h_run(&line, 0, 0, H, &[c.clone(), f.clone()], Some(&[n.plate(0)]));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; opens 52,560 blocks (328 to 402 days) after each UTXO confirms",
    );
    let m = h_run(&line, 0, 0, H, &[c, f], None);
    exit(&m, 2);
    holds(&err(&m), "seat @0, letter B: no seed and no plate given");
}

#[test]
fn fj3_held_hot_seat() {
    let hs = hs();
    let shape1 = |o: &std::process::Output| {
        h_at48_lines(o)
            .into_iter()
            .filter(|l| {
                l.starts_with("you cannot sweep shape 1 ")
                    || l.starts_with("you can sweep every deposit to shape 1 ")
            })
            .collect::<Vec<String>>()
    };
    // The held hot seat signs shape 1's X path now.
    let o = los_on(&[&hs], "hot --held @2");
    exit(&o, 0);
    assert!(shape1(&o).is_empty(), "{}", out(&o));
    // B signs shape 1's B path now.
    let o = los_on(&[&hs], "hot --held @0,@1");
    exit(&o, 0);
    assert!(shape1(&o).is_empty(), "{}", out(&o));
    let o = los_on(&[&hs], "hot --held E");
    v_refused(
        &o,
        2,
        "`--held` value 1 (not echoed): give the seats whose seeds you hold, as `--held @0,@2`, or `--held none`; `--held` reads every value up to the next flag, so give the card's strings and the items before it",
    );
    // `--held @<h>` counts only on a card whose hot entry is the positional
    // card's child (J3 plan review r1 L I-2, row 2): HN with `--card <HN1>`,
    // `ms1@0 --held @2` (HN1's hot child is another).
    let hn = hn();
    let hn1 = hn1(&hn);
    let o = los_on(&[&hn, &hn1], "ms1@0 --held @2");
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!(
            "you cannot sweep shape 1 of card {} now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.",
            hn1.digest
        ),
    );
}

#[test]
fn fj3_held_binds_by_seed() {
    let n = n();
    let s_card = s_(&n);
    let o = los_on(&[&s_card, &n], "ms1@0 --held @2");
    exit(&o, 0);
    h_at(
        &o,
        &format!(
            "you cannot sweep shape 0 of card {} now with the seeds you hold. With C and F as well (from their holders or the estate), you can sweep it now by its 2 of {{B, C, F}} path.",
            n.digest
        ),
    );
    let s0: Vec<String> = h_at48_lines(&o)
        .into_iter()
        .filter(|l| {
            l.starts_with(&format!(
                "you cannot sweep shape 0 of card {} ",
                s_card.digest
            )) || l.starts_with(&format!(
                "you can sweep every deposit to shape 0 of card {} ",
                s_card.digest
            ))
        })
        .collect();
    assert_eq!(s0.len(), 1, "one AT48 line for S's shape 0:\n{}", out(&o));
    assert!(!s0[0].contains('F'), "S's line names F:\n{}", out(&o));
}

#[test]
fn fj3_od_at48_reads_e_s() {
    let od = od();
    let strings = od.strings.join(" ");
    let o = los_on(&[&od], "signer@0 --held @1");
    exit(&o, 0);
    h_at(
        &o,
        "EMERGENCY. Whoever holds the signer holding B can spend shape 0 now without anyone else: B alone meets its threshold. Sweep shape 0 first.",
    );
    let line = format!(
        "you cannot sweep shape 0 now with the seeds you hold. Its C path opens to you at height 1,051,560; then sweep it with `mr member {strings} --network testnet --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS)."
    );
    let at = h_at(&o, &line);
    let older = h_at(
        &o,
        &format!(
            "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
        ),
    );
    assert_eq!(older, at + 1, "{}", out(&o));
    let gloss = h_at_prefix(&o, "E and S: ");
    assert_eq!(gloss, older + 1, "{}", out(&o));
    assert!(
        out_lines(&o)[gloss].ends_with("never to a card this run names in its sweep order"),
        "{}",
        out(&o)
    );
    assert_eq!(h_count(&o, "a deposit at another epoch"), 1, "{}", out(&o));
    lacks(&out(&o), "as well");
    lacks(&out(&o), "No path of it opens");
    // Member (1, 0)'s lock equal to the tip is reached: e_0 = 2.
    let mut a = los_args(&[&od], "signer@0 --held @1");
    a.extend(s(&[
        "--network",
        "testnet",
        "--height",
        "1051560",
        "--time",
        &T.to_string(),
    ]));
    let o2 = los_raw(&a);
    exit(&o2, 0);
    let l2 = h_at48_lines(&o2);
    assert_eq!(l2.len(), 1, "{}", out(&o2));
    holds(&l2[0], "Its C path opens to you at height 1,104,120");
    let plate = [od.plate(0)];
    let m = h_run(&line, 1, 0, H, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560, 51,560 blocks (322 to 394 days))",
    );
    h_compromised_member_run(&m);
    let m = h_run(&line, 0, 0, H, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(&m, "path @1: your seeds sign it; open now");
    h_compromised_member_run(&m);
}

#[test]
fn fj3_od_at43_reads_e_s() {
    let od = od();
    let strings = od.strings.join(" ");
    let o = los_on(&[&od], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    exit(&o, 0);
    assert_eq!(h_count(&o, "EMERGENCY"), 0, "{}", out(&o));
    assert_eq!(h_count(&o, "Not an emergency"), 0, "{}", out(&o));
    let frozen = h_at(
        &o,
        "shape 0: frozen until height 1,051,560, then spendable by C (its C path)",
    );
    let older_line = format!(
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --epoch E --slot S --for-spend --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
    );
    let older = h_at(&o, &older_line);
    let gloss = h_at_prefix(&o, "E and S: ");
    let succ = h_at(&o, "then make a successor replacing seats @0");
    let gone = h_at(
        &o,
        "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not gone",
    );
    h_in_order(&o, &[frozen, older, gloss, succ, gone]);
    assert_eq!(h_count(&o, "a deposit at another epoch"), 1, "{}", out(&o));
    assert_eq!(h_count(&o, "sweep shape 0"), 0, "{}", out(&o));
    lacks(&out(&o), "still spendable now");
    // AT47 follows with <R> = @0.
    let next = h_at(&o, "next:");
    let seat0 = h_at_prefix(&o, "seat @0: ");
    h_in_order(&o, &[gone, next, seat0]);
    assert_eq!(h_count(&o, "seat @1: "), 0, "{}", out(&o));
    let m = h_run(&older_line, 0, 0, H, &[words('C', 1)], Some(&[od.plate(0)]));
    exit(&m, 0);
    h_has_trimmed(&m, "path @1: your seeds sign it; open now");
    h_has_trimmed_prefix(&m, "migrate on spend");
}

#[test]
fn fj3_od_at43_older_epoch_above_e_s() {
    // Whole-diff r1 s3 I-1: at a tip below every lock (990,000 < 999,000)
    // e_s = 0, the lower range of `gone::could_change` is empty, and only
    // its upper range (members above e_s) prints the older-epoch line.
    let od = od();
    let strings = od.strings.join(" ");
    let mut a = los_args(&[&od], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    a.extend(s(&[
        "--network",
        "testnet",
        "--height",
        "990000",
        "--time",
        &T.to_string(),
    ]));
    let o = los_raw(&a);
    exit(&o, 0);
    let frozen = h_at(
        &o,
        "shape 0: frozen until height 999,000, then spendable by C (its C path)",
    );
    let older_line = format!(
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --epoch E --slot S --for-spend --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
    );
    let older = h_at(&o, &older_line);
    let gloss = h_at_prefix(&o, "E and S: ");
    assert_eq!(older, frozen + 1, "{}", out(&o));
    assert_eq!(gloss, older + 1, "{}", out(&o));
    assert_eq!(h_count(&o, "a deposit at another epoch"), 1, "{}", out(&o));
    // Run what you print: the line's command at the run's tip, E = 0 and 1.
    let plate = [od.plate(0)];
    let m = h_run(&older_line, 0, 0, 990_000, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; is estimated to open between 2030-05-16 and 2030-05-22 (block 999,000, 9,000 blocks (56 to 69 days))",
    );
    let m = h_run(&older_line, 1, 0, 990_000, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; is estimated to open between 2031-04-27 and 2031-06-09 (block 1,051,560, 61,560 blocks (384 to 471 days))",
    );
}

#[test]
fn fj3_od_at43_compromised_older_epoch() {
    let od = od();
    let strings = od.strings.join(" ");
    let o = los_on(
        &[&od],
        "signer@1 --destroyed ms1@0 --destroyed signer@0 --held @1",
    );
    exit(&o, 0);
    h_at(&o, "you hold seats @1");
    h_at(
        &o,
        "EMERGENCY. Whoever holds the signer holding C can spend shape 0 now without anyone else: C alone meets its threshold. Sweep shape 0 first.",
    );
    let frozen = h_at(
        &o,
        "shape 0: frozen until height 1,051,560, then spendable by C (its C path)",
    );
    let older_line = format!(
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
    );
    // The line stands twice: under shape 0's AT43 line and under its
    // AT48 line.
    let older = out_lines(&o)
        .iter()
        .position(|l| *l == older_line)
        .unwrap_or_else(|| panic!("{}", out(&o)));
    let gloss = h_at_prefix(&o, "E and S: ");
    assert!(
        out_lines(&o)[gloss].ends_with("never to a card this run names in its sweep order"),
        "{}",
        out(&o)
    );
    let succ = h_at(&o, "then make a successor replacing seats @0");
    let gone = h_at(
        &o,
        "seat @0 (letter B): counted as gone: its ms1 plate and a signer holding it are destroyed; if a root made B, its root plate still carries it: run this again adding the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed; whoever still holds B, on a signer or its own ms1 plate, runs this again adding `--held @0`, and B is not gone",
    );
    h_in_order(&o, &[frozen, older, gloss, succ, gone]);
    h_at(&o, "sweep order: shape 0");
    let cannot = h_at(
        &o,
        &format!(
            "you cannot sweep shape 0 now with the seeds you hold. Its C path opens to you at height 1,051,560; then sweep it with `mr member {strings} --network testnet --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS)."
        ),
    );
    assert_eq!(out_lines(&o)[cannot + 1], older_line, "{}", out(&o));
    assert_eq!(h_count(&o, "E and S: "), 1, "{}", out(&o));
    lacks(&out(&o), "as well");
    lacks(&out(&o), "No path of it opens");
    // Under shape 0's AT43 line and under its AT48 line.
    assert_eq!(h_count(&o, "a deposit at another epoch"), 2, "{}", out(&o));
    for l in out_lines(&o) {
        let mut rest = l.as_str();
        while let Some(i) = rest.find("mr member ") {
            let cmd = &rest[i..];
            let end = cmd.find('`').unwrap_or(cmd.len());
            assert!(
                cmd[..end].contains("--for-spend --compromised"),
                "a `mr member` command without `--compromised`: {l}"
            );
            rest = &cmd[end..];
        }
    }
    assert_eq!(h_count(&o, "sweep shape 0"), 0, "{}", out(&o));
    let plate = [od.plate(0)];
    assert_eq!(
        plate[0].split_whitespace().count(),
        2,
        "OD's @0 plate has two strings"
    );
    let m = h_run(&older_line, 0, 0, H, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(&m, "path @1: your seeds sign it; open now");
    h_compromised_member_run(&m);
    let m = h_run(&older_line, 1, 0, H, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560, 51,560 blocks (322 to 394 days))",
    );
    h_compromised_member_run(&m);
}

#[test]
fn fj3_om_at43_not_compromised_older_epoch() {
    let om = om();
    let strings = om.strings.join(" ");
    let o = los_on(
        &[&om],
        "ms1@2 --destroyed ms1@0 --destroyed signer@0 --held @1",
    );
    exit(&o, 0);
    h_at(&o, "you hold seats @1");
    h_at(
        &o,
        "EMERGENCY. Whoever holds the ms1 plate of F can spend shape 1 now without anyone else: F alone meets its threshold. Sweep shape 1 first.",
    );
    let f0 = h_at(
        &o,
        "shape 0: frozen until height 1,051,560, then spendable by C (its C path)",
    );
    let older_line = format!(
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --shape 0 --epoch E --slot S --for-spend --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
    );
    let older = h_at(&o, &older_line);
    let gloss = h_at_prefix(&o, "E and S: ");
    let f1 = h_at(
        &o,
        "shape 1: frozen until height 1,051,560, then spendable by F (its F path)",
    );
    let succ = h_at(&o, "then make a successor replacing seats @0");
    h_in_order(&o, &[f0, older, gloss, f1, succ]);
    h_at(&o, "sweep order: shape 1");
    assert_eq!(
        h_at48_lines(&o),
        vec!["you cannot sweep shape 1 now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.".to_owned()],
        "{}",
        out(&o)
    );
    // Under each shape's AT43 line, with that shape's command.
    assert_eq!(h_count(&o, "a deposit at another epoch"), 2, "{}", out(&o));
    let plates = [om.plate(0), om.plate(2)];
    let m = h_run(&older_line, 0, 0, H, &[words('C', 1)], Some(&plates));
    exit(&m, 0);
    h_has_trimmed(&m, "path @1: your seeds sign it; open now");
    h_plain_member_run(&m);
    let m = h_run(&older_line, 1, 0, H, &[words('C', 1)], Some(&plates));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; is estimated to open between 2031-02-20 and 2031-03-28 (block 1,051,560, 51,560 blocks (322 to 394 days))",
    );
    h_plain_member_run(&m);
}

#[test]
fn fj3_od_e_s_past_slot_end() {
    let od = od();
    let mut a = los_args(&[&od], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    a.extend(s(&[
        "--network",
        "testnet",
        "--height",
        "499951080",
        "--time",
        &T.to_string(),
    ]));
    let o = los_raw(&a);
    exit(&o, 0);
    let still = h_at(&o, "shape 0: still spendable now by C (its C path)");
    let sweep = h_at(&o, "sweep shape 0 now by its C path");
    h_in_order(&o, &[still, sweep]);
    assert_eq!(h_count(&o, "shape 0: frozen"), 0, "{}", out(&o));
    assert_eq!(h_count(&o, "a deposit at another epoch"), 0, "{}", out(&o));
    let member = |epoch: &str| {
        let mut v = vec!["member".to_owned()];
        v.extend(od.strings.iter().cloned());
        v.extend(s(&[
            "--network",
            "testnet",
            "--epoch",
            epoch,
            "--slot",
            "0",
            "--for-spend",
            "--height",
            "499951080",
            "--time",
            &T.to_string(),
            "--seeds",
        ]));
        v.push(words('C', 1));
        v.push("--keys".to_owned());
        v.push(od.plate(0));
        mr(&v)
    };
    let m = member("9493");
    exit(&m, 0);
    h_has_trimmed(&m, "path @1: your seeds sign it; open now");
    let m = member("9494");
    exit(&m, 2);
    has_line(
        &err(&m),
        "mr: epoch 9494 does not exist on this card: the last valid epoch is 9,493 (spec §5)",
    );
}

#[test]
fn fj3_compute_renumbered_shape() {
    let rv = rv();
    let o = los_on(&[&rv], "signer@1 --held @0");
    exit(&o, 0);
    let e = h_at(
        &o,
        "EMERGENCY. Whoever holds the signer holding C can spend shape 0 now without anyone else: C alone meets its threshold. Sweep shape 0 first.",
    );
    let j = h_at(
        &o,
        "If you do not sweep today, write in your journal why, and when you will.",
    );
    assert_eq!(j, e + 1, "{}", out(&o));
    let also = h_at(
        &o,
        "Whoever holds the signer holding C can also spend shape 1 now: C alone meets its threshold.",
    );
    assert_eq!(also, e + 2, "{}", out(&o));
    h_at(&o, "sweep order: shape 0 and shape 1");
    // Shape 0 by its own now form (errata E162), then shape 1.
    let at48 = h_at48_lines(&o);
    assert_eq!(at48.len(), 2, "one AT48 line a shape:\n{}", out(&o));
    assert!(
        at48[0].starts_with("you can sweep shape 0 now with the seeds you hold, by its "),
        "{}",
        at48[0]
    );
    assert_eq!(
        at48[1],
        "you cannot sweep shape 1 now with the seeds you hold. With F as well (from their holders or the estate), you can sweep it now by its 2 of {B, F} path."
    );
    lacks(&out(&o), "With C");
    // Codec leg: shape 1's own `@2` is card seat @1 (C), which alone spends
    // now (`pkh` after a reached lock); card seat @0 alone signs nothing.
    use mr_codec::lost::{At, Form, openings};
    let tip = mr_codec::eval::Tip { height: H, time: T };
    let card = rv.card();
    let c = openings(
        &card,
        1,
        &std::collections::BTreeSet::from([1u8]),
        At::Zero,
        tip,
    )
    .expect("card seat @1 opens shape 1");
    assert_eq!(c.form, Form::Now);
    assert!(
        openings(
            &card,
            1,
            &std::collections::BTreeSet::from([0u8]),
            At::Zero,
            tip
        )
        .is_none()
    );
    // AT48's <path> is AT43's walk (`lost::path_key_words`): a `thresh` with
    // a lock child reads its remaining quorum (review r2 HK-tail I-1).
    // `two_seats`' arguments (fj3_common), over one thresh block.
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "template wsh(thresh(2,pk(@0),s:pk(@1),sln:after(1001000)))\nslots none\ndelta-blocks 52560",
        ]),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N2_ROLES));
    let th = create(&a);
    let o = los_on(&[&th], "ms1@1 --held @0");
    exit(&o, 0);
    assert_eq!(
        h_at48_lines(&o),
        vec![format!(
            "you cannot sweep shape 0 now with the seeds you hold. Its 1 of {{B, C}} path opens to you at height 1,001,000; then sweep it with `mr member {} --network testnet --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS).",
            th.strings.join(" ")
        )],
        "{}",
        out(&o)
    );
}

#[test]
fn fj3_at48_time_and_both_forms() {
    let tl = h_tl();
    let strings = tl.strings.join(" ");
    let o = los_on(&[&tl], "signer@0 --held @1");
    exit(&o, 0);
    let first = format!(
        "you can sweep every deposit to shape 0 older than 100 days now with the seeds you hold, by its C path, and each younger deposit once it is 100 days old: sweep with `mr member {strings} --network testnet --shape 0 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS)."
    );
    let second = format!(
        "you cannot sweep shape 1 now with the seeds you hold. Its C path opens to you at height 1,001,000, and 52,560 blocks (328 to 402 days) after each deposit; then sweep it with `mr member {strings} --network testnet --shape 1 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS)."
    );
    let older_line = format!(
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --shape 1 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
    );
    let gloss_line = "E and S: the epoch and slot of a member that holds funds (`mr export` with every card of this set finds them); THEIR_SEEDS your seeds, each its words or its ms1 plate on one line (for the hot seat: its parent's, or the hot child's own ms1 plate); a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds; KIT_PLATES an mk1 plate (one quoted value each) for every seat whose seed is not in THEIR_SEEDS: your kit holds one for each seat whose seed your role does not list, and for a seat whose seed you no longer hold, any kit whose role does not list its letter holds one; leave `--keys` out when THEIR_SEEDS fill every seat; KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag; H and T the tip's `blocks` and `mediantime` from your node's `bitcoin-cli getblockchaininfo` when you run it; sweep what is in a shape of the sweep order only to a destination `mr procedure a-seed-plate-or-signer-is-stolen` step 3 names, never to a card this run names in its sweep order";
    let a = h_at(&o, &first);
    let g = h_at(&o, gloss_line);
    let b = h_at(&o, &second);
    let older = h_at(&o, &older_line);
    // "E and S" follows the first line that printed the command; the
    // older-epoch line follows the first line a member at another epoch
    // could change (shape 0 has no other epoch; shape 1's lock moves).
    assert_eq!((g, b, older), (a + 1, a + 2, a + 3), "{}", out(&o));
    assert_eq!(h_count(&o, "E and S: "), 1, "{}", out(&o));
    assert_eq!(h_count(&o, "a deposit at another epoch"), 1, "{}", out(&o));
    let plate = [tl.plate(0)];
    let m = h_run(&first, 0, 0, H, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; opens 100 days after each UTXO confirms",
    );
    h_compromised_member_run(&m);
    let m = h_run(&second, 0, 0, H, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; is estimated to open between 2030-03-24 and 2030-03-25 (block 1,001,000, 1,000 blocks (6 to 8 days)), then 52,560 blocks (328 to 402 days) after each UTXO confirms",
    );
    h_compromised_member_run(&m);
}

#[test]
fn fj3_at48_chain_cards_order() {
    let n = n();
    let a = a(&n);
    let sa = sa(&n, &a);
    let o = los_on(&[&n, &a, &sa], "signer@0 --held @1");
    exit(&o, 0);
    let cmd = |c: &Made, chain: &str| {
        format!(
            "`mr member {} --network testnet --shape 1 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS {chain}` (at its seeds prompt, THEIR_SEEDS).",
            c.strings.join(" ")
        )
    };
    let on_n = format!(
        "you can sweep every deposit to shape 1 of card {} older than 52,560 blocks (328 to 402 days) now with the seeds you hold, by its C path, and each younger deposit once it is 52,560 blocks (328 to 402 days) old: sweep with {}",
        n.digest,
        cmd(
            &n,
            &format!("--card {} --card {}", h_value(&a), h_value(&sa))
        )
    );
    let on_sa = format!(
        "you can sweep every deposit to shape 1 of card {} older than 52,560 blocks (328 to 402 days) now with the seeds you hold, by its C path, and each younger deposit once it is 52,560 blocks (328 to 402 days) old: sweep with {}",
        sa.digest,
        cmd(
            &sa,
            &format!("--card {} --card {}", h_value(&n), h_value(&a))
        )
    );
    h_at(&o, &on_n);
    h_at(&o, &on_sa);
    // AT48 in the sweep order: the shapes `T_c` opens now first (N's
    // shape 1, then SA's: card order), then those it has no opening on, by
    // card, then shape; never card by card.
    let order: Vec<String> = [
        format!(
            "you can sweep every deposit to shape 1 of card {} ",
            n.digest
        ),
        format!(
            "you can sweep every deposit to shape 1 of card {} ",
            sa.digest
        ),
        format!("you cannot sweep shape 0 of card {} ", n.digest),
        format!("you cannot sweep shape 0 of card {} ", a.digest),
        format!("you cannot sweep shape 0 of card {} ", sa.digest),
        format!("you cannot sweep shape 2 of card {} ", sa.digest),
    ]
    .into();
    let got = h_at48_lines(&o);
    assert_eq!(got.len(), order.len(), "{}", out(&o));
    for (l, p) in got.iter().zip(&order) {
        assert!(
            l.starts_with(p.as_str()),
            "AT48 out of the sweep order:\n{}",
            out(&o)
        );
    }
    let m = h_run(
        &on_sa,
        0,
        0,
        H,
        &[words('C', 1)],
        // A successor prints plates for its changed seats only: B's and
        // G's round-0 plates are N's and A's (this set's).
        Some(&[n.plate(0), sa.plate(2), a.plate(3)]),
    );
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; opens 52,560 blocks (328 to 402 days) after each UTXO confirms",
    );
    h_compromised_member_run(&m);
    // A card given twice prints its AT48 line once (J3 plan review r1 L I-2,
    // row 4's AT48 half): N with `--card <N's strings>`, `ms1@2 --held @0`.
    let o = los_on(&[&n, &n], "ms1@2 --held @0");
    exit(&o, 0);
    assert_eq!(
        out_lines(&o)
            .iter()
            .filter(|l| l.starts_with("you cannot sweep shape 0"))
            .count(),
        1,
        "one AT48 line:\n{}",
        out(&o)
    );
}

#[test]
fn fj3_at48_older_epoch_once() {
    let om = om();
    let strings = om.strings.join(" ");
    let o = los_on(&[&om], "signer@0 --held @1");
    exit(&o, 0);
    let s0 = h_at(
        &o,
        &format!(
            "you cannot sweep shape 0 now with the seeds you hold. Its C path opens to you at height 1,051,560; then sweep it with `mr member {strings} --network testnet --shape 0 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS)."
        ),
    );
    let older = h_at(
        &o,
        &format!(
            "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --shape 0 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
        ),
    );
    let gloss = h_at_prefix(&o, "E and S: ");
    let s1 = h_at(
        &o,
        "you cannot sweep shape 1 now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.",
    );
    assert_eq!((older, gloss, s1), (s0 + 1, s0 + 2, s0 + 3), "{}", out(&o));
    // One under each shape's AT48 line, with that shape's command.
    assert_eq!(
        out_lines(&o)[s1 + 1],
        out_lines(&o)[older].replace("--shape 0", "--shape 1"),
        "{}",
        out(&o)
    );
    assert_eq!(h_count(&o, "a deposit at another epoch"), 2, "{}", out(&o));
    // Only an earlier epoch changes this line (at member (0, 0) C's path is
    // open and C could sign it), and the line prints no command: the
    // older-epoch line follows it, then "E and S" (the older-epoch line
    // included).
    let o = los_on(&[&om], "signer@0 --held none");
    exit(&o, 0);
    let s0 = h_at(
        &o,
        "you cannot sweep shape 0 now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.",
    );
    let older = h_at(
        &o,
        &format!(
            "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member {strings} --network testnet --shape 0 --epoch E --slot S --for-spend --compromised --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS` now (at its seeds prompt, THEIR_SEEDS) on its member for its paths"
        ),
    );
    let gloss = h_at_prefix(&o, "E and S: ");
    assert_eq!((older, gloss), (s0 + 1, s0 + 2), "{}", out(&o));
    assert_eq!(
        out_lines(&o)[s0 + 4],
        out_lines(&o)[older].replace("--shape 0", "--shape 1"),
        "{}",
        out(&o)
    );
    assert_eq!(h_count(&o, "a deposit at another epoch"), 2, "{}", out(&o));
}

#[test]
fn fj3_at48_r_empty_destroyed_rerun() {
    let n = n();
    let s_card = s_(&n);
    // The run `fj3_at48_r_empty`'s `--destroyed` warnings name, as they
    // print it: the live card S as the card, N with `--card`.
    let o = los_on(
        &[&s_card, &n],
        "--destroyed ms1@2 --destroyed signer@2 --held @0",
    );
    exit(&o, 0);
    lacks(&err(&o), "is retired");
    h_at(&o, "then make a successor replacing seats @2");
}
