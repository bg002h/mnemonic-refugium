//! Fold J slice J2's rows (flags, AT21, AT22, AT23 to AT26, AT26b, AT87c, T10, the new-root successor): TRACE section "Fold J, slice
//! J2" (plan `design/PLAN_build_fold-j2.md` §4.3). One `#[test]` per row,
//! named as the row; every expected text is a literal copied from TRACE,
//! never built by the code under test.

#![allow(unused_imports)]

use crate::fj1_common::*;
use crate::fj2_common::*;

#[test]
fn fj2_t25_root_without_first_card() {
    // TRACE: RN's command without `--root-first-card`: exit 2; stderr holds
    // AT23 filled ("root 1", "testnet"); nothing read from stdin.
    let a = drop_flag(rn_args(), "--root-first-card", 0);
    let o = run_create(&a, &fx_stdin(FX_1));
    exit(&o, 8);
    has_line(
        &err(&o),
        "mr: `--root` makes the first card of a new seed set, and only that card. Type `--root-first-card` to confirm that no card has ever been made from root 1 on testnet (a re-run at the first card's sitting is the same first card). `mr` cannot check this: it is your statement. If it is false, `create` makes again every seed root 1 made before, at the same letters: a holder who has left, or a thief who took one of those seeds' plates or signers, then holds a key to the new set, and the new set shares seeds with the old one. To add to an existing set use `mr create --addendum-to` with ordinary seeds; a new root joins a set only on a successor that replaces every seat the old root made (`--supersedes --root - --root-first-card --replace …`)",
    );
    no_root_prompt(&o);
}

#[test]
fn fj2_t25_two_roots_text() {
    // TRACE: RN's command with a second `--root -` and without
    // `--root-first-card`: exit 2, AT23 with "from roots 1 and 2 on testnet"
    // and "every seed roots 1 and 2 made before".
    let mut a = drop_flag(rn_args(), "--root-first-card", 0);
    let at = a.iter().position(|x| x == "--root").expect("--root");
    a.splice(at..at, ["--root".to_owned(), "-".to_owned()]);
    let o = run_create(&a, &roots_stdin(&[FX_1.words, FX_4.words]));
    exit(&o, 8);
    has_line(
        &err(&o),
        "mr: `--root` makes the first card of a new seed set, and only that card. Type `--root-first-card` to confirm that no card has ever been made from roots 1 and 2 on testnet (a re-run at the first card's sitting is the same first card). `mr` cannot check this: it is your statement. If it is false, `create` makes again every seed roots 1 and 2 made before, at the same letters: a holder who has left, or a thief who took one of those seeds' plates or signers, then holds a key to the new set, and the new set shares seeds with the old one. To add to an existing set use `mr create --addendum-to` with ordinary seeds; a new root joins a set only on a successor that replaces every seat the old root made (`--supersedes --root - --root-first-card --replace …`)",
    );
    no_root_prompt(&o);
}

#[test]
fn fj2_flag_root_first_card_needs_root() {
    // TRACE: J1's N command with `--root-first-card`: exit 2, clap's own text
    // naming the root-source group (its missing-requirement text: deferred minor r1 M5,
    // plan step F).
    let o = create_output(&n_args(&["--root-first-card"]));
    exit(&o, 64);
    holds(
        &err(&o),
        "the following required arguments were not provided:\n  <--root <->|--root-record <file>>",
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj2_at24_help_text() {
    // TRACE: `mr create --help` and `mr create -h` each hold AT24 whole,
    // under `--root-first-card`.
    for flag in ["--help", "-h"] {
        let o = run(&s(&["create", flag]));
        exit(&o, 0);
        let t = squeeze(&out(&o));
        assert_eq!(
            t.matches("--root-first-card Confirm that this `--root` run is the root's first card on this network, or a re-run at that card's sitting. A statement, not a check. Confirming it falsely gives every seed the root made before to the new set again: a departed or stolen holder's letter is then a key to the new set").count(),
            1,
            "create {flag}: AT24 once, under `--root-first-card`, in:\n{}",
            out(&o)
        );
    }
}

#[test]
fn fj2_at26_report_line() {
    // TRACE: RN: exit 0; its stdout's line "root 1 has now made letters B and
    // D; it makes no other card" is followed at once by "root 1: you attested
    // this is its first card on testnet"; RBR's after "root 1 has now made
    // letters E and F; it makes no other card". (The RBR leg waits for step
    // N's new-root successor.)
    let rn = rn();
    assert_eq!(
        line_after(
            &rn.stdout,
            "root 1 has now made letters B and D; it makes no other card"
        ),
        "root 1: you attested this is its first card on testnet"
    );
    let rbr = rbr(&rb());
    assert_eq!(
        line_after(
            &rbr.stdout,
            "root 1 has now made letters E and F; it makes no other card"
        ),
        "root 1: you attested this is its first card on testnet"
    );
}

#[test]
fn fj2_flag_root_letters_values() {
    // TRACE: RN's command with `--root-letters B,D`: exit 2, clap's own text
    // (a missing requirement, edit E200); RA's with `--root-letters A` and
    // with `--root-letters B,Q`: exit 2, clap's invalid-value text; RA's with
    // `--root-letters b,d,d`: exit 0, RA's card; RBA's with `--root-letters
    // b,b`: exit 1, AT21 exactly as `fj2_at21_text`'s, each command holding
    // `--root-letters B` (waits for step A's AT21).
    let mut a = rn_args();
    a.extend(s(&["--root-letters", "B,D"]));
    let o = run_create(&a, &fx_stdin(FX_1));
    exit(&o, 64);
    holds(
        &err(&o),
        "the following required arguments were not provided:\n  <--addendum-to <mr1>|--supersedes <mr1>>",
    );
    no_root_prompt(&o);
    let rn = rn();
    let ra = ra(&rn);
    for bad in ["A", "B,Q"] {
        let o = run_create(&set_value(ra_args(&rn, &[]), "--root-letters", bad), "");
        exit(&o, 2);
        holds(&err(&o), "invalid value for '--root-letters <[N:]L,…>'");
        lacks(&out(&o), "card digest:");
    }
    let same = create_in(&set_value(ra_args(&rn, &[]), "--root-letters", "b,d,d"), "");
    assert_eq!(same.strings, ra.strings, "`b,d,d` makes RA's card");
    let rb = rb();
    let o = run_create(
        &set_value(rba_args(&rb, &[]), "--root-letters", "b,b"),
        &fx_stdin(FX_5),
    );
    exit(&o, 2);
    let v = printed_value(&rb);
    stderr_is(
        &o,
        &[format!(
            "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter (A, E, F, G, H, I, J, K, L, M, N, O and P), keep its ms1 plate, write it in the journal, and run `mr create --addendum-to {v} --no-other-addenda --network testnet --root-letters B …` without `--root`; or (2) a new root for the whole set: a room successor (a full move) that replaces every seat root 1 made (@0) with a new root's children, gives every other seat a new round, and sweeps every shape: new seeds and plates for each holder of those seats, a new key export for every other holder: make the new root with letters E and F, then run `mr create --supersedes {v} --no-other-addenda --network testnet --root-letters B --room 16 --root - --root-first-card --seat-map E,C,D,F --replace @0 --keys @0=KEY --word1 @0=WORD1 --keys @3=KEY --word1 @3=WORD1 --shapes <file> …`, <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats) with the new person's seat added as seat @3, filled by the new root's child at F; a room successor takes every shape from <file>, and one left out is dropped (… also takes every consent flag, such as `--hot-cold-seed`, that this run was given or that a card of this set was made with, as its kit notes list them; the successor holds every shape on one card and checks them together, so it may still refuse, naming a flag and why, before anything is made: add the flag if you accept it, and run the command again)"
        )],
    );
    no_root_prompt(&o);
}

#[test]
fn fj2_root_letters_no_seat() {
    // TRACE: AT87c on RA with `--root-letters B,D,K` (stderr exactly) and with
    // `B,F` and `--sibling <N's strings>`; RSA: exit 0, AT28 with `--card
    // <RS's strings> --card <RN's strings>`; RSA without `--card RN`: AT87c
    // for D, "(their letters: B and H)"; that run with `--root-letters B`:
    // exit 0, AT28 with `--card <RS's strings>` alone. (The AT28 legs wait
    // for step K.)
    let at87c = |l: &str, list: &str| {
        format!(
            "mr: `--root-letters`: letter {l} fills no seat of the cards given (their letters: {list}). Copy the values again: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, or the bare list when the set has one root). If {l} is not in that line, give its values exactly; if it is, a successor replaced its seat, so give the retired card that has it with `--card`, or leave {l} out"
        )
    };
    let at28 = |new: &Made, chain: &str| {
        format!(
            "before you engrave this card or deposit anything: this run read `--root-letters` as one root, so if the line \"later cards …\" in the kit notes of this set's newest card says this set has two or more roots, stop and run `create` again with that line's `--root-letters` values as printed; otherwise take out each root plate below in turn and run its command, typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none): with root 1's plate, `mr child --check --network testnet --letters B {} {chain}`; each run must pass. If a run fails, a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again. Then put each root plate back",
            new.strings.join(" ")
        )
    };
    let rn = rn();
    let o = run_create(&set_value(ra_args(&rn, &[]), "--root-letters", "B,D,K"), "");
    exit(&o, 2);
    stderr_is(&o, &[at87c("K", "B and D")]);
    lacks(&out(&o), "card digest:");
    let n = n();
    let a = with_sibling(set_value(ra_args(&rn, &[]), "--root-letters", "B,F"), &n);
    let o = run_create(&a, "");
    exit(&o, 2);
    stderr_is(&o, &[at87c("F", "B and D")]);
    let rs = rs(&rn);
    let rsa = rsa(&rs, &rn);
    has_line(
        &rsa.stdout,
        &at28(
            &rsa,
            &format!(
                "--card {} --card {}",
                printed_value(&rs),
                printed_value(&rn)
            ),
        ),
    );
    // Run what you print (W-14 stage 1): RSA's AT28 command, root 1's plate
    // (FX1) at its prompt: exit 0.
    let o = mr_with(&at28_command(&rsa), &fx_stdin(FX_1));
    exit(&o, 0);
    // Fable whole-diff fold J create I-1: RS replaced RN, so RSA without
    // `--card RN` is refused with AT90, before `--root-letters` is read,
    // and with `--root-letters B` too.
    let at90 = format!(
        "mr: card {} replaced card {}, which is not given: give card {} with `--card`, and each addendum of it; `--no-other-retired-cards` says every retired card of this chain is given",
        rs.digest, rn.digest, rn.digest
    );
    let without = drop_flag(rsa_args(&rs, &rn, &[]), "--card", 1);
    let o = run_create(&without, "");
    exit(&o, 2);
    stderr_is(&o, &[at90.clone()]);
    let o = run_create(&set_value(without, "--root-letters", "B"), "");
    exit(&o, 2);
    stderr_is(&o, &[at90]);
}

#[test]
fn fj2_root_letters_printed_back() {
    // TRACE: RBR: exit 0, its stdout holds, before any prompt, AT26b; RS and
    // RA: no line of their stdout begins "`--root-letters". (The RBR legs
    // wait for step N's new-root successor.)
    let at26b = "`--root-letters B`: root-made seats @0; every other seat is an ordinary seed to this run. If the line \"later cards …\" in the kit notes of this set's newest card names a letter that is not in its root's value here, or a root that has no value here, stop and run `create` again with its `--root-letters` values as printed: a letter left out keeps that seat's old-root seed on this card";
    let rn = rn();
    for m in [rs(&rn), ra(&rn)] {
        assert!(
            !m.stdout.lines().any(|l| l.starts_with("`--root-letters")),
            "{}",
            m.stdout
        );
    }
    let rb = rb();
    let rbr = rbr(&rb);
    has_line(&rbr.stdout, at26b);
    // Before any prompt: with no root on stdin the run stops at the root's
    // prompt, and the line is already printed.
    let o = run_create(&rbr_args(&rb, &[]), "");
    // FIX stdio contract D1: run off a terminal, so no question text.
    lacks(&err(&o), "root 1: type its 24 words");
    has_line(&out(&o), at26b);
}

#[test]
fn fj2_flag_root_letters_help() {
    // TRACE: `mr create --help` and `-h` each hold the `--root-letters` help
    // whole.
    for flag in ["--help", "-h"] {
        let o = run(&s(&["create", flag]));
        exit(&o, 0);
        let t = squeeze(&out(&o));
        assert_eq!(
            t.matches("--root-letters <[N:]L,…> The letters your set's roots made, on a later card of a set made with `--root`: the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value `<n>:<letters>` per root, or the bare list when the set has one root): `create` then prints each root's move check (T21), and a new root (`--root -`) must replace every seat they fill").count(),
            1,
            "create {flag}: the `--root-letters` help once, in:\n{}",
            out(&o)
        );
    }
}

#[test]
fn fj2_flag_root_letters_required_with_new_root() {
    // TRACE: RB, `--supersedes RB --no-other-addenda --root -
    // --root-first-card --seat-map E,C,D --replace @0 --word1 @0=FX4.E1
    // --keys @0=FX4.E0r1 @1=C1r0 @2=D2r0` (roles as RB with
    // `alice=creator:E`): exit 2, stderr holds exactly that text, nothing read
    // from stdin.
    let rb = rb();
    let mut a = s(&[
        "--supersedes",
        &rb.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--seat-map",
        "E,C,D",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", fxword1(FX_4, 'E')),
        "--keys",
    ]);
    a.extend([fxkey(FX_4, 'E', 0, 1), key('C', 1, 0), key('D', 2, 0)]);
    a.extend(roles(&[
        "alice=creator:E",
        "carol=cosigner:C",
        "dan=cosigner:D",
    ]));
    let o = run_create(&a, &fx_stdin(FX_4));
    exit(&o, 64);
    has_line(
        &err(&o),
        "mr: `--root` on `--supersedes` needs `--root-letters`, the letters your old roots made (the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed (one value per root, or the bare list when the set has one root)): a new root must replace every seat they fill",
    );
    no_root_prompt(&o);
}

#[test]
fn fj2_t10_old_root_on_sibling() {
    // TRACE: RN's command with `--sibling <RN's strings>` in place of
    // `--no-other-cards-on-these-paths` (FX1 given again): exit 1, AT25 (T10
    // before the sibling collision test and the equal-set-id refusal). The
    // refusal is stderr's one "mr: " line (the root's prompts and
    // fingerprint line come first: edit E201).
    let rn = rn();
    let o = run_create(&with_sibling(rn_args(), &rn), &fx_stdin(FX_1));
    exit(&o, 2);
    let refusals: Vec<String> = stderr_lines(&o)
        .into_iter()
        .filter(|l| l.starts_with("mr: "))
        .collect();
    assert_eq!(
        refusals,
        [format!(
            "mr: root 1 made seat @0 of set {}: a root makes seeds only at its first card; give that seat's key from its signer, or use a new root",
            rn.set_id
        )],
        "in:\n{}",
        all(&o)
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj2_t10_old_root_on_chain_card() {
    // TRACE: a successor of RN with RA given as `--card`, the old root FX1
    // given again and `--root-letters G` (false: RA's G is an ordinary
    // seed), `--seat-map B,D,K --replace @2`, stdin FX1: exit 1, AT25 for
    // RN's seat @0 (T10 over the chain cards: whole-diff r1 s2 I-1). The
    // refusal is stderr's one "mr: " line (the root's prompts and
    // fingerprint line come first).
    let rn = rn();
    let ra = ra(&rn);
    let mut a = s(&[
        "--supersedes",
        &rn.value(),
        "--card",
        &ra.value(),
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "G",
        "--seat-map",
        "B,D,K",
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('K', 2)),
        "--keys",
    ]);
    a.extend([
        fxkey(FX_1, 'B', 0, 0),
        fxkey(FX_1, 'D', 1, 0),
        key('K', 2, 1),
    ]);
    a.extend(roles(&[
        "alice=creator:B,D",
        "bob=heir:D",
        "gina=cosigner:K",
    ]));
    let o = run_create(&a, &fx_stdin(FX_1));
    exit(&o, 2);
    let refusals: Vec<String> = stderr_lines(&o)
        .into_iter()
        .filter(|l| l.starts_with("mr: "))
        .collect();
    assert_eq!(
        refusals,
        [format!(
            "mr: root 1 made seat @0 of set {}: a root makes seeds only at its first card; give that seat's key from its signer, or use a new root",
            rn.set_id
        )],
        "in:\n{}",
        all(&o)
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj2_t10_own_keys_not_compared() {
    // TRACE: a first card with two roots, FX1 {B, D} and FX4 {E, F}, @2
    // given FX1.B2r0: T20c, not AT25.
    let mut a = s(&[
        "wsh(multi(2,@0,@1,@2,@3))",
        "--network",
        "testnet",
        "--preset",
        "none",
        "--root",
        "-",
        "--root",
        "-",
        "--root-first-card",
        "--keys",
    ]);
    a.extend([
        fxkey(FX_1, 'B', 0, 0),
        fxkey(FX_1, 'D', 1, 0),
        fxkey(FX_1, 'B', 2, 0),
        fxkey(FX_4, 'F', 3, 0),
    ]);
    a.extend(s(&[
        "--role",
        "alice=creator:B,D,E,F",
        "--seat-map",
        "B,D,E,F",
        "--no-other-cards-on-these-paths",
    ]));
    let o = run_create(&a, &roots_stdin(&[FX_1.words, FX_4.words]));
    exit(&o, 2);
    let first = stderr_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("mr: "))
        .unwrap_or_else(|| panic!("no refusal in:\n{}", all(&o)));
    assert!(
        first.starts_with("mr: seat @2 (letter E) is root 2's child E, but the key given is not its key at m/270028'/1'/2'. Seat @3 (letter F) matched with this root"),
        "{first}"
    );
    lacks(&err(&o), "a root makes seeds only at its first card");
}

#[test]
fn fj2_t10_own_key_seat_letter_check() {
    // TRACE: @2 given root FX1's child B at a co-signer's seat F: the letter
    // check over the seat map refuses (`SeatMapDisagreesSeed`), never AT25,
    // whether or not either record carries `00000000`; with @2 an ordinary
    // seed F's record and `--seeds "<FX1.B words>"`: exit 0.
    let cmd = |z: &str, at2: &str, extra: &[&str]| {
        let mut a = s(&[
            "wsh(multi(2,@0,@1,@2))",
            "--network",
            "testnet",
            "--preset",
            "none",
            "--root",
            "-",
            "--root-first-card",
            "--keys",
        ]);
        a.extend([
            format!("@0={z}"),
            fxkey(FX_1, 'D', 1, 0),
            format!("@2={at2}"),
        ]);
        a.extend(s(&[
            "--role",
            "alice=creator:B,D",
            "--role",
            "carol=cosigner:F",
            "--seat-map",
            "B,D,F",
            "--no-other-cards-on-these-paths",
        ]));
        a.extend(s(extra));
        run_create(&a, &fx_stdin(FX_1))
    };
    let b0 = fxrec(FX_1, 'B', 0, 0);
    let b2 = fxrec(FX_1, 'B', 2, 0);
    for z in [b0.clone(), zero_fp(&b0)] {
        for at2 in [b2.clone(), zero_fp(&b2)] {
            let o = cmd(&z, &at2, &[]);
            exit(&o, 2);
            holds(
                &err(&o),
                "mr: seat 2: `--seat-map` says letter F, but seed ",
            );
            holds(&err(&o), "which derives its key, has letter B");
            lacks(&err(&o), "a root makes seeds only at its first card");
        }
    }
    let o = cmd(&b0, &rec('F', 2, 0), &["--seeds", &fxwords(FX_1, 'B')]);
    exit(&o, 0);
}

// ---- section A's rows (plan step 1, edit R301) ----------------------------

#[test]
fn fj2_flag_root_with_later_card() {
    // TRACE: J1's A command with `--root -`, and with `--root -
    // --root-first-card`: exit 1, AT21 in its form without `--root-letters`
    // (not T25, not clap's text), nothing read from stdin; J1's A command has
    // no `--seat-map`, so the first leg is also "with `--root -` and no
    // `--seat-map`" (AT21, not T16; deferred minor r3 N1); J1's S command
    // with `--root -`: exit 2, AT23 (T25), nothing read from stdin.
    let n = n();
    let v = printed_value(&n);
    let want = format!(
        "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter (A, D, E, G, H, I, J, K, L, M, N, O and P), keep its ms1 plate, write it in the journal, and run `mr create --addendum-to {v} --no-other-addenda --network testnet …` without `--root`; or (2) a new root for the whole set: a room successor (a full move) that replaces every seat root 1 made with a new root's children, gives every other seat a new round, and sweeps every shape: run this command again with the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, and it prints that successor's command"
    );
    for extra in [
        &["--root", "-"][..],
        &["--root", "-", "--root-first-card"][..],
    ] {
        let args = a_args(&n, extra);
        assert!(
            !args.iter().any(|x| x == "--seat-map"),
            "J1's A has no `--seat-map`"
        );
        let o = run_create(&args, &fx_stdin(FX_1));
        exit(&o, 2);
        stderr_is(&o, &[want.clone()]);
        lacks(&err(&o), "`--root` makes the first card of a new seed set");
        lacks(&err(&o), "cannot be used with");
        lacks(&err(&o), "a `--root` run takes `--seat-map`");
        lacks(&err(&o), "A new root would make no seed here");
        no_root_prompt(&o);
    }
    let o = run_create(
        &s_args(
            &n,
            &s(&["--no-other-addenda"]),
            "bob=heir:C",
            &["--root", "-"],
        ),
        &fx_stdin(FX_1),
    );
    exit(&o, 8);
    holds(
        &err(&o),
        "mr: `--root` makes the first card of a new seed set, and only that card. Type `--root-first-card` to confirm that no card has ever been made from root 1 on testnet",
    );
    no_root_prompt(&o);
}

#[test]
fn fj2_at21_text() {
    // TRACE: RBA: exit 1, stderr exactly one line (AT21, literal); nothing
    // read from stdin.
    let rb = rb();
    let o = run_create(&rba_args(&rb, &[]), &fx_stdin(FX_5));
    exit(&o, 2);
    stderr_is(&o, &[at21_rba_line(&printed_value(&rb))]);
    no_root_prompt(&o);
}

#[test]
fn fj2_at21_option1_runs() {
    // TRACE (run what you print, option (1)): AT21's option (1) command, its
    // "…" filled from RBA (`--shapes RBA.shapes`, `--keys @0=FX5.B0r0
    // @3=G3r0`, `--word1 @3=G1`, RBA's roles, the tip,
    // `--no-other-cards-on-these-paths`) and nothing else: exit 0, an
    // addendum printing AT28 with "letter B" (waits for step K's AT28).
    let rb = rb();
    let o = run_create(&rba_args(&rb, &[]), &fx_stdin(FX_5));
    exit(&o, 2);
    let words = printed_create(&o, "addendum-to");
    let mut rest = s(&["--shapes", &shapes(&[RBA_BLOCK]), "--keys"]);
    rest.extend([fxkey(FX_5, 'B', 0, 0), key('G', 3, 0)]);
    rest.extend(s(&["--word1", &format!("@3={}", word1('G', 3))]));
    rest.extend(dots(&RBA_ROLES));
    let run = fill_printed(&words, &[], &rest);
    let o = run_words(&run, "");
    exit(&o, 0);
    let rba2 = made_from(&run, &o);
    assert!(
        matches!(
            rba2.card().header.link,
            Some(mr_codec::header::CardLink::Addendum { .. })
        ),
        "option (1) makes an addendum"
    );
    has_line(
        &rba2.stdout,
        &format!(
            "before you engrave this card or deposit anything: this run read `--root-letters` as one root, so if the line \"later cards …\" in the kit notes of this set's newest card says this set has two or more roots, stop and run `create` again with that line's `--root-letters` values as printed; otherwise take out each root plate below in turn and run its command, typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none): with root 1's plate, `mr child --check --network testnet --letters B {} --card {}`; each run must pass. If a run fails, a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again. Then put each root plate back",
            rba2.strings.join(" "),
            printed_value(&rb)
        ),
    );
}

#[test]
fn fj2_at21_option2_runs() {
    // TRACE (run what you print, option (2)): RBR is AT21 (2)'s command, the
    // text inside its one backtick pair, KEY, WORD1 and <file> filled
    // (FX4.E0r1, FX4.E1, FX4.F3r0, FX4.F1, RBR.shapes) and "…" as §5d and
    // §5e item 9 list it (no consent flag): the tip, the roles, the sibling
    // answer, the kept seats' keys at round 1 (`@1=C1r1 @2=D2r1`); stdin FX4:
    // exit 0; AT77 for @0; AT9's three lines in this order; `mr decode`
    // gives letters E, C, D, F and rounds 1, 1, 1, 0 (waits for step N).
    let rb = rb();
    let o = run_create(&rba_args(&rb, &[]), &fx_stdin(FX_5));
    exit(&o, 2);
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&[
        "alice=creator:E",
        "carol=cosigner:C",
        "dan=cosigner:D",
        "gina=heir:F",
    ]);
    rest.extend(s(&["--keys"]));
    rest.extend([key('C', 1, 1), key('D', 2, 1)]);
    let run = fill_printed(
        &words,
        &[
            ("@0=KEY", fxkey(FX_4, 'E', 0, 1)),
            ("@0=WORD1", format!("@0={}", fxword1(FX_4, 'E'))),
            ("@3=KEY", fxkey(FX_4, 'F', 3, 0)),
            ("@3=WORD1", format!("@3={}", fxword1(FX_4, 'F'))),
            ("<file>", rbr_shapes()),
        ],
        &rest,
    );
    let o = run_words(&run, &fx_stdin(FX_4));
    exit(&o, 0);
    let rbr = made_from(&run, &o);
    has_line(
        &rbr.stdout,
        "seat @0: letter E replaces B, round 1: a new seed (seed replacement)",
    );
    let t = &rbr.stdout;
    let k0 = line_at(t, "shape 0 (id ", "): new on this card");
    let k1 = line_at(t, "shape 1 (id ", "): new on this card");
    let k2 = line_at(
        t,
        "shape 0 (id ",
        &format!(
            ") of card {}: dropped by this card: sweep its funds into a shape of this card",
            rb.digest
        ),
    );
    assert!(k0 < k1 && k1 < k2, "AT9's three lines in this order:\n{t}");
    let c = rbr.card();
    assert_eq!(c.seat_letters, vec![4, 2, 3, 5], "letters E, C, D, F");
    let rounds: Vec<u32> = (0..4u8)
        .map(|i| {
            c.header
                .rounds
                .iter()
                .flatten()
                .find(|e| e.seat == i)
                .map_or(0, |e| e.round)
        })
        .collect();
    assert_eq!(rounds, vec![1, 1, 1, 0], "rounds 1, 1, 1, 0");
}

#[test]
fn fj2_at21_cosigner_seat_ordinary() {
    // TRACE: RBAc: AT21 as `fj2_at21_text` but "make the new root with
    // letters E, then run" and "filled by an ordinary seed at F", the same
    // command; run filled with an ordinary seed F at @3 (`--keys @3=F3r0
    // --word1 @3=F1`, `--role gina=cosigner:F`) and the root
    // `root_with_letters("E")` (@0's KEY and WORD1 its child E's at round 1;
    // the other roles and the kept keys `@1=C1r1 @2=D2r1` as RBR's: edit
    // E300): exit 0 (waits for step N).
    let rb = rb();
    let o = run_create(&rbac_args(&rb, &[]), &fx_stdin(FX_5));
    exit(&o, 2);
    let want = at21_rba_line(&printed_value(&rb))
        .replace(
            "make the new root with letters E and F, then run",
            "make the new root with letters E, then run",
        )
        .replace(
            "filled by the new root's child at F",
            "filled by an ordinary seed at F",
        );
    stderr_is(&o, &[want]);
    no_root_prompt(&o);
    let e = root_with_letters("E");
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&[
        "alice=creator:E",
        "carol=cosigner:C",
        "dan=cosigner:D",
        "gina=cosigner:F",
    ]);
    rest.extend(s(&["--keys"]));
    rest.extend([key('C', 1, 1), key('D', 2, 1)]);
    let run = fill_printed(
        &words,
        &[
            ("@0=KEY", format!("@0={}", wrec(&e, 'E', 0, 1))),
            (
                "@0=WORD1",
                format!("@0={}", child_of_words(&e, 'E').word1()),
            ),
            ("@3=KEY", key('F', 3, 0)),
            ("@3=WORD1", format!("@3={}", word1('F', 3))),
            ("<file>", rbr_shapes()),
        ],
        &rest,
    );
    let o = run_words(&run, &root_stdin(&e));
    exit(&o, 0);
}

#[test]
fn fj2_at21_without_root_letters() {
    // TRACE: RBAn: exit 1, AT21 whose option (2) is the *Without
    // `--root-letters`* form, the line ending there; option (1)'s command
    // without `--root-letters`; that advice followed: exit 1, RBA's AT21.
    let rb = rb();
    let o = run_create(&rban_args(&rb, &[]), &fx_stdin(FX_5));
    exit(&o, 2);
    let v = printed_value(&rb);
    stderr_is(
        &o,
        &[format!(
            "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter (A, E, F, G, H, I, J, K, L, M, N, O and P), keep its ms1 plate, write it in the journal, and run `mr create --addendum-to {v} --no-other-addenda --network testnet …` without `--root`; or (2) a new root for the whole set: a room successor (a full move) that replaces every seat root 1 made with a new root's children, gives every other seat a new round, and sweeps every shape: run this command again with the `--root-letters` values of the line \"later cards …\" in the kit notes of this set's newest card, as printed, and it prints that successor's command"
        )],
    );
    no_root_prompt(&o);
    // Its option (2) followed (W-14 stage 1): RBAn's command with the
    // `--root-letters` values of RB's later-card line, as printed (its
    // creator kit notes): AT21 in its full form, RBA's.
    let line = rb
        .notes("alice")
        .into_iter()
        .find(|l| l.starts_with("later cards are addenda or successors"))
        .expect("RB's later-card line");
    let at = line.find("as printed: `").expect("its flags") + "as printed: `".len();
    let end = line[at..].find('`').expect("a closed span") + at;
    let mut a = rban_args(&rb, &[]);
    for w in line[at..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
    {
        if w[0] == "--root-letters" {
            a.extend(["--root-letters".to_owned(), w[1].to_owned()]);
        }
    }
    let o = run_create(&a, &fx_stdin(FX_5));
    exit(&o, 2);
    stderr_is(&o, &[at21_rba_line(&v)]);
    no_root_prompt(&o);
}

#[test]
fn fj2_at21_no_live_root_seat() {
    // TRACE: RS2A: exit 1, AT21 with <seats> empty; RS2A without `--card RN`:
    // AT87c for B, "(their letters: C and H)"; (run what you print) that
    // command filled (`@2` the child E of `root_with_letters("E")` at round
    // 0, `--shapes` RS2's block then RS2A's, "…" the tip, RS2A's roles with
    // gina=heir:E, `--keys @0=C0r2 @1=H1r2`, the sibling answer), stdin that
    // root: exit 1, the `--hot-cold-seed` refusal last, no card; with
    // `--hot-cold-seed`: exit 0, AT26b "root-made seats none" (the runs wait
    // for step N).
    let rn = rn();
    let rs2 = rs2(&rn);
    let o = run_create(&rs2a_args(&rs2, &rn, &[]), &fx_stdin(FX_1));
    exit(&o, 2);
    let (v2, vn) = (printed_value(&rs2), printed_value(&rn));
    stderr_is(
        &o,
        &[format!(
            "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter (A, E, F, G, I, J, K, L, M, N, O and P), keep its ms1 plate, write it in the journal, and run `mr create --addendum-to {v2} --card {vn} --no-other-addenda --no-other-retired-cards --network testnet --root-letters B,D …` without `--root`; or (2) a new root for the whole set: a room successor (a full move) that replaces every seat root 1 made (none is left on this set's live cards) with a new root's children, gives every other seat a new round, and sweeps every shape: new seeds and plates for each holder of those seats, a new key export for every other holder: make the new root with letters E, then run `mr create --supersedes {v2} --card {vn} --no-other-addenda --no-other-retired-cards --network testnet --root-letters B,D --room 16 --root - --root-first-card --seat-map C,H,E --keys @2=KEY --word1 @2=WORD1 --shapes <file> …`, <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats) with the new person's seat added as seat @2, filled by the new root's child at E; a room successor takes every shape from <file>, and one left out is dropped{CONSENT_LIT}"
        )],
    );
    lacks(&err(&o), "--replace");
    no_root_prompt(&o);
    // Fable whole-diff fold J create I-1: RS2 replaced RN, so a run on
    // RS2's chain without `--card RN` is refused with AT90 first.
    let without_rn = drop_flag(rs2a_args(&rs2, &rn, &[]), "--card", 1);
    let o2 = run_create(&without_rn, &fx_stdin(FX_1));
    exit(&o2, 2);
    stderr_is(
        &o2,
        &[format!(
            "mr: card {} replaced card {}, which is not given: give card {} with `--card`, and each addendum of it; `--no-other-retired-cards` says every retired card of this chain is given",
            rs2.digest, rn.digest, rn.digest
        )],
    );
    let e = root_with_letters("E");
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&["alice=creator:C", "bob=heir:H", "gina=heir:E"]);
    rest.extend(s(&["--keys"]));
    rest.extend([key('C', 0, 2), key('H', 1, 2)]);
    let run = fill_printed(
        &words,
        &[
            ("@2=KEY", format!("@2={}", wrec(&e, 'E', 2, 0))),
            (
                "@2=WORD1",
                format!("@2={}", child_of_words(&e, 'E').word1()),
            ),
            (
                "<file>",
                shapes(&[crate::root_fixtures::J1_TEMPLATE, "wsh(multi(2,@0,@2))"]),
            ),
        ],
        &rest,
    );
    let o = run_words(&run, &root_stdin(&e));
    exit(&o, 8);
    assert_eq!(
        stderr_lines(&o).last().map(String::as_str),
        Some(HOT_COLD_LIT),
        "stderr's last line, in:\n{}",
        all(&o)
    );
    lacks(&out(&o), "card digest:");
    let mut again = run.clone();
    again.push("--hot-cold-seed".to_owned());
    let o = run_words(&again, &root_stdin(&e));
    exit(&o, 0);
    holds(
        &out(&o),
        "`--root-letters B,D`: root-made seats none; every other seat is an ordinary seed to this run.",
    );
}

#[test]
fn fj2_at21_no_seat_for_new_root() {
    // TRACE: RS2A with `--role gina=cosigner:G`: exit 1, one line: option (1)
    // with `--root-letters B,D …`, then at once ". A new root would make no
    // seed here: a root makes only the creator's and the heirs' seeds" and
    // nothing after; no "(2)", no "make the new root"; nothing read.
    let rn = rn();
    let rs2 = rs2(&rn);
    let args = swap(rs2a_args(&rs2, &rn, &[]), "gina=heir:G", "gina=cosigner:G");
    let o = run_create(&args, &fx_stdin(FX_1));
    exit(&o, 2);
    let (v2, vn) = (printed_value(&rs2), printed_value(&rn));
    stderr_is(
        &o,
        &[format!(
            "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter (A, E, F, G, I, J, K, L, M, N, O and P), keep its ms1 plate, write it in the journal, and run `mr create --addendum-to {v2} --card {vn} --no-other-addenda --no-other-retired-cards --network testnet --root-letters B,D …`. A new root would make no seed here: a root makes only the creator's and the heirs' seeds"
        )],
    );
    lacks(&err(&o), "(2)");
    lacks(&err(&o), "make the new root");
    no_root_prompt(&o);
}

#[test]
fn fj2_at21_no_fresh_letter() {
    // TRACE: LX's live base card, an addendum adding seat @16 with `--root -
    // --root-letters K`: exit 1, AT17 for seat @16 with its way out (as
    // `fj2_at17_text`), no AT21; nothing read from stdin.
    let mut args = lx_new_seat_args();
    args.extend(s(&["--root", "-", "--root-letters", "K"]));
    let o = run_create(&args, &fx_stdin(FX_1));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: no letter is free for seat @16: a set has 16 letters (A to P), and the cards of this set's chain have used A, B, C, D, E, F, G, H, I, J, K, L, M, N, O and P, retired seats included; a used letter stays used while its plates are kept. The way out is a new seed set: see `mr procedure a-new-set-when-letters-run-out`. Never make it at round 0 from these seeds: that repeats this set's keys".to_owned()],
    );
    lacks(&err(&o), "a root makes seeds at its first card only");
    no_root_prompt(&o);
}

#[test]
fn fj2_at21_hot_parent_root_made() {
    // TRACE: RH (`root_fixtures::j4()`, FX1 {B, D}, hot seat @2 a child of
    // B); its addendum adding heir @3 (`--word1 @3=G1 --keys @0=FX1.B0r0
    // @3=G3r0`, RH's roles and `gina=heir:G`: edit E301) with `--root -
    // --root-letters B,D`: exit 1, AT21 with <seats> "@0, @1 and @2", the
    // hot parenthesis, `hot` at @2 in the map, part 5 H-S with <P'> @0's
    // new letter, ending with the new-root source line; (run what you print)
    // that command with `root_with_letters` of AT21's letters, the keys it
    // asks for, "…" (no consent flag), neither seed <P'> nor the child's
    // records: exit 1, the `--hot-cold-seed` refusal last, no card; with
    // `--hot-cold-seed`: exit 0 (the runs wait for step N).
    let rh = rh();
    let x = rh.card().seat_letters[2];
    let fresh: Vec<u8> = (0..16u8).filter(|l| ![1, 3, x].contains(l)).collect();
    let pool: Vec<u8> = fresh.iter().copied().filter(|&l| l != 0).collect();
    let (p, l1, l3) = (pool[0], pool[1], pool[2]);
    let c = |l: u8| mr_codec::header::letter_char(l);
    let v = printed_value(&rh);
    let mut args = s(&[
        "--network",
        "testnet",
        "--addendum-to",
        &rh.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@3))"]),
        "--word1",
        &format!("@3={}", word1('G', 3)),
        "--keys",
    ]);
    args.extend([fxkey(FX_1, 'B', 0, 0), key('G', 3, 0)]);
    args.extend(roles(&["alice=creator:B,D", "bob=heir:D", "gina=heir:G"]));
    args.extend(s(&[
        "--root",
        "-",
        "--root-letters",
        "B,D",
        "--no-other-cards-on-these-paths",
    ]));
    let o = run_create(&args, &fx_stdin(FX_1));
    exit(&o, 2);
    let (p, l1, l3) = (c(p), c(l1), c(l3));
    stderr_is(
        &o,
        &[format!(
            "mr: a root makes seeds at its first card only, so root 1 cannot back a new seat here. Either (1), recommended for one person, funds stay where they are: give the new seat an ordinary seed at a free letter ({}), keep its ms1 plate, write it in the journal, and run `mr create --addendum-to {v} --no-other-addenda --network testnet --root-letters B,D …` without `--root`; or (2) a new root for the whole set: a room successor (a full move) that replaces every seat root 1 made (@0, @1 and @2, the hot seat @2 included when root 1 made its parent) with a new root's children, gives every other seat a new round, and sweeps every shape: new seeds and plates for each holder of those seats, a new key export for every other holder: make the new root with letters {p}, {l1} and {l3}, then run `mr create --supersedes {v} --no-other-addenda --network testnet --root-letters B,D --room 16 --root - --root-first-card --seat-map {p},{l1},hot,{l3} --replace @0 --keys @0=KEY --word1 @0=WORD1 --replace @1 --keys @1=KEY --word1 @1=WORD1 --keys @3=KEY --word1 @3=WORD1 --replace @2 --hot-child {p}:24 --first-hot-child {p} --shapes <file> …`, <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats) with the new person's seat added as seat @3, filled by the new root's child at {l3}; a room successor takes every shape from <file>, and one left out is dropped{CONSENT_LIT}; seed {p} is the new root's child: `create` derives it; give no seed and no records for it",
            letter_list(&fresh)
        )],
    );
    no_root_prompt(&o);
    let r = root_with_letters(&format!("{p}{l1}{l3}"));
    let words = printed_create(&o, "supersedes");
    let rest = dots(&[
        &format!("alice=creator:{p},{l1}"),
        &format!("bob=heir:{l1}"),
        &format!("gina=heir:{l3}"),
    ]);
    let run = fill_printed(
        &words,
        &[
            ("@0=KEY", format!("@0={}", wrec(&r, p, 0, 1))),
            ("@0=WORD1", format!("@0={}", child_of_words(&r, p).word1())),
            ("@1=KEY", format!("@1={}", wrec(&r, l1, 1, 1))),
            ("@1=WORD1", format!("@1={}", child_of_words(&r, l1).word1())),
            ("@3=KEY", format!("@3={}", wrec(&r, l3, 3, 0))),
            ("@3=WORD1", format!("@3={}", child_of_words(&r, l3).word1())),
            (
                "<file>",
                shapes(&[
                    crate::root_fixtures::J1_TEMPLATE,
                    crate::root_fixtures::J4_SHAPE_1,
                    "wsh(multi(2,@0,@3))",
                ]),
            ),
        ],
        &rest,
    );
    let o = run_words(&run, &root_stdin(&r));
    exit(&o, 8);
    assert_eq!(
        stderr_lines(&o).last().map(String::as_str),
        Some(HOT_COLD_LIT),
        "stderr's last line, in:\n{}",
        all(&o)
    );
    lacks(&out(&o), "card digest:");
    let mut again = run.clone();
    again.push("--hot-cold-seed".to_owned());
    let o = run_words(&again, &root_stdin(&r));
    exit(&o, 0);
}

#[test]
fn fj2_at21_eight_shapes() {
    // FOLLOWUPS `mr-fold-j2-r4-at21-eight-shapes` (J2-PLAN-OPEN Q1 = A):
    // RB8A (RBA with `--addendum-to RB8`): exit 1, AT21 as `fj2_at21_text`
    // with RB8's strings and the 8-shapes `<file>` clause, in its *No room*
    // form (review r1 `front` I1, owner a: option (1) not printed, no
    // "Either (1)", no "funds stay where they are"); nothing read; (run what
    // you print, the old option (1)) RBA without `--root -` on RB8: exit 1,
    // AT18's 8-shapes sentence; (run what you print) the command filled as
    // `fj2_at21_option2_runs`,
    // `<file>` RB8's blocks 0 … 6 then RBA's block, stdin FX4: exit 0, AT9
    // prints RB8's shape 7 in its dropped form (the run waits for step N).
    let rb8 = rb8();
    let o = run_create(&rba_args(&rb8, &[]), &fx_stdin(FX_5));
    exit(&o, 2);
    let full = at21_rba_line(&printed_value(&rb8)).replace(
        ", <file> holding every shape of this set's chain (the predecessor's and each addendum's, in card seats) with the new person's seat added as seat @3",
        ", <file> holding at most 8 shapes, in card seats: the shapes of this set's chain you keep (the predecessor's and each addendum's) and the shapes this addendum was to add, with the new person's seat added as seat @3",
    );
    stderr_is(&o, &[at21_no_room_line(&full)]);
    lacks(&err(&o), "Either (1)");
    lacks(&err(&o), "funds stay where they are");
    no_root_prompt(&o);
    let o1 = run_create(
        &drop_flag(rba_args(&rb8, &[]), "--root", 1),
        &fx_stdin(FX_5),
    );
    exit(&o1, 2);
    holds(
        &err(&o1),
        "mr: no room for this addendum: this set's chain has 8 shapes, the most one chain holds.",
    );
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&[
        "alice=creator:E",
        "carol=cosigner:C",
        "dan=cosigner:D",
        "gina=heir:F",
    ]);
    rest.extend(s(&["--keys"]));
    rest.extend([key('C', 1, 1), key('D', 2, 1)]);
    let mut blocks = rb8_blocks()[..7].to_vec();
    blocks.push(RBA_BLOCK.to_owned());
    let refs: Vec<&str> = blocks.iter().map(String::as_str).collect();
    let run = fill_printed(
        &words,
        &[
            ("@0=KEY", fxkey(FX_4, 'E', 0, 1)),
            ("@0=WORD1", format!("@0={}", fxword1(FX_4, 'E'))),
            ("@3=KEY", fxkey(FX_4, 'F', 3, 0)),
            ("@3=WORD1", format!("@3={}", fxword1(FX_4, 'F'))),
            ("<file>", shapes(&refs)),
        ],
        &rest,
    );
    let o = run_words(&run, &fx_stdin(FX_4));
    exit(&o, 0);
    line_at(
        &out(&o),
        "shape 7 (id ",
        &format!(
            ") of card {}: dropped by this card: sweep its funds into a shape of this card",
            rb8.digest
        ),
    );
}

#[test]
fn fj2_at21_no_room_slots() {
    // TRACE (review r1 `front` I1, owner a): RB0 (RB's command with `--room
    // 0`), RB0A (RBA with `--addendum-to RB0`): exit 1, AT21's *No room* form
    // (option (1) not printed, the opener "…, and this set's chain has no
    // room for this addendum. A new root for the whole set: ", then option
    // (2) as `fj2_at21_text` with RB0's strings); nothing read; (run what you
    // print, the old option (1)) RB0A without `--root -`: exit 1, AT18's
    // slots sentence; (run what you print, option (2)) the command filled as
    // `fj2_at21_option2_runs`, stdin FX4: exit 0.
    let rb0 = create_in(&rb_args(&["--room", "0"]), &fx_stdin(FX_5));
    let o = run_create(&rba_args(&rb0, &[]), &fx_stdin(FX_5));
    exit(&o, 2);
    stderr_is(
        &o,
        &[at21_no_room_line(&at21_rba_line(&printed_value(&rb0)))],
    );
    lacks(&err(&o), "Either (1)");
    lacks(&err(&o), "funds stay where they are");
    no_root_prompt(&o);
    let o1 = run_create(
        &drop_flag(rba_args(&rb0, &[]), "--root", 1),
        &fx_stdin(FX_5),
    );
    exit(&o1, 2);
    holds(
        &err(&o1),
        "mr: no room for this addendum: its shapes need 1 slots and this set has 0 left.",
    );
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&[
        "alice=creator:E",
        "carol=cosigner:C",
        "dan=cosigner:D",
        "gina=heir:F",
    ]);
    rest.extend(s(&["--keys"]));
    rest.extend([key('C', 1, 1), key('D', 2, 1)]);
    let run = fill_printed(
        &words,
        &[
            ("@0=KEY", fxkey(FX_4, 'E', 0, 1)),
            ("@0=WORD1", format!("@0={}", fxword1(FX_4, 'E'))),
            ("@3=KEY", fxkey(FX_4, 'F', 3, 0)),
            ("@3=WORD1", format!("@3={}", fxword1(FX_4, 'F'))),
            ("<file>", rbr_shapes()),
        ],
        &rest,
    );
    let o = run_words(&run, &fx_stdin(FX_4));
    exit(&o, 0);
}

#[test]
fn fj2_at21_no_room_no_seat() {
    // TRACE (review r1 `front` I1, owner a: AT18 in place of AT21): RS2A8c,
    // RS2A with `--role gina=cosigner:G` and `--shapes` RS2A8c's eight
    // blocks (RS2's one shape and eight more pass 8): exit 1, stderr exactly
    // as the same run without `--root -` (AT18 whole), its first line
    // beginning "mr: no room for this addendum: this set's chain has 8
    // shapes, the most one chain holds."; no AT21 text; nothing read; (run
    // what you print) line 4's command, `@2=KEY`, `@2=WORD1` and <file> filled
    // (G2r0, G1, RS2's shape then blocks 1 … 7), "…" the tip, the roles, the
    // sibling answer and `--keys @0=C0r2 @1=H1r2`: exit 1, stderr's last
    // line the `--hot-cold-seed` refusal; with `--hot-cold-seed`: exit 0.
    let rn = rn();
    let rs2 = rs2(&rn);
    let blocks = rs2a8_blocks();
    let refs: Vec<&str> = blocks.iter().map(String::as_str).collect();
    let mut args = swap(rs2a_args(&rs2, &rn, &[]), "gina=heir:G", "gina=cosigner:G");
    let at = args.iter().position(|x| x == "--shapes").expect("--shapes");
    args[at + 1] = shapes(&refs);
    let o = run_create(&args, &fx_stdin(FX_1));
    exit(&o, 2);
    let bare = run_create(&drop_flag(args.clone(), "--root", 1), &fx_stdin(FX_1));
    exit(&bare, 2);
    assert_eq!(err(&o), err(&bare), "AT18 in place of AT21");
    assert!(
        err(&o).starts_with(
            "mr: no room for this addendum: this set's chain has 8 shapes, the most one chain holds."
        ),
        "AT18's 8-shapes sentence first, in:\n{}",
        all(&o)
    );
    lacks(&err(&o), "a root makes seeds at its first card only");
    no_root_prompt(&o);
    let words = printed_create(&o, "supersedes");
    let mut rest = dots(&["alice=creator:C", "bob=heir:H", "gina=cosigner:G"]);
    rest.extend(s(&["--keys"]));
    rest.extend([key('C', 0, 2), key('H', 1, 2)]);
    let mut file: Vec<&str> = vec![crate::root_fixtures::J1_TEMPLATE];
    file.extend(refs[..7].iter().copied());
    let run = fill_printed(
        &words,
        &[
            ("@2=KEY", key('G', 2, 0)),
            ("@2=WORD1", format!("@2={}", word1('G', 2))),
            ("<file>", shapes(&file)),
        ],
        &rest,
    );
    let o = run_words(&run, "");
    exit(&o, 8);
    assert_eq!(
        err(&o).lines().last(),
        Some(HOT_COLD_LIT),
        "stderr's last line, in:\n{}",
        all(&o)
    );
    let mut again = run.clone();
    again.push("--hot-cold-seed".to_owned());
    let o = run_words(&again, "");
    exit(&o, 0);
}

#[test]
fn fj2_root_letters_every_kit_line() {
    // TRACE: RNR: exit 0, its creator kit notes hold the index line beginning
    // "root 1: " with "it has grown letters E (" (RN's say B and D); RNR's successor with a
    // third root keeping F (`--root-letters B,D,E,F`), stdin
    // `root_with_letters("G")`: exit 1, AT22 exactly, nothing read from
    // stdin; the same with `--root-letters B,D`: its stdout holds, before any
    // prompt, AT26b with "root-made seats none".
    let rn = rn();
    // RN's index line names B, then D: "root 1: … it has grown letters B (…), D (…)".
    assert!(
        rn.notes("alice").iter().any(|x| x.starts_with("root 1: ")
            && x.contains("it has grown letters B (")
            && x.contains("), D (")),
        "RN's creator kit:\n{}",
        rn.notes("alice").join("\n")
    );
    let rnr = rnr(&rn);
    assert!(
        rnr.notes("alice")
            .iter()
            .any(|x| x.starts_with("root 1: ") && x.contains("it has grown letters E (")),
        "RNR's creator kit:\n{}",
        rnr.notes("alice").join("\n")
    );
    let g = root_with_letters("G");
    let third = |letters: &str| -> Vec<String> {
        let mut a = s(&[
            "--network",
            "testnet",
            "--supersedes",
            &rnr.value(),
            "--card",
            &rn.value(),
            "--no-other-addenda",
            "--no-other-retired-cards",
            "--root",
            "-",
            "--root-first-card",
            "--root-letters",
            letters,
            "--seat-map",
            "G,F",
            "--replace",
            "@0",
            "--word1",
            &format!("@0={}", wword1(&g, 'G')),
            "--keys",
            &format!("@0={}", wrec(&g, 'G', 0, 2)),
            &fxkey(FX_4, 'F', 1, 1),
        ]);
        a.extend(roles(&["alice=creator:G", "bob=heir:F"]));
        a.push("--no-other-cards-on-these-paths".to_owned());
        a
    };
    let o = run_create(&third("B,D,E,F"), &root_stdin(&g));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: A new root cannot back seats @1: they come from your old root's words. Giving @0 a new root would leave you two root plates to guard, each backing part of the set. Give @0 an ordinary seed with its own plate, or replace every seat your old root made (@0 and @1) to have one new root back them all".to_owned()],
    );
    no_root_prompt(&o);
    let at26b = "`--root-letters B,D`: root-made seats none; every other seat is an ordinary seed to this run. If the line \"later cards …\" in the kit notes of this set's newest card names a letter that is not in its root's value here, or a root that has no value here, stop and run `create` again with its `--root-letters` values as printed: a letter left out keeps that seat's old-root seed on this card";
    let o = run_create(&third("B,D"), &root_stdin(&g));
    has_line(&out(&o), at26b);
    // Before any prompt: with no root on stdin the run stops at the root's
    // prompt, and the line is already printed.
    let o = run_create(&third("B,D"), "");
    // FIX stdio contract D1: run off a terminal, so no question text.
    lacks(&err(&o), "root 1: type its 24 words");
    has_line(&out(&o), at26b);
}

#[test]
fn fj2_at80_new_root_lacks_hot_parent() {
    // TRACE: `fj2_at21_hot_parent_root_made`'s run of AT21's command, with
    // the root R′ = `root_with_letters` of AT21's letters but <P'>, each key
    // of a seat whose letter R′'s mask lists R′'s child's at that seat and
    // round, and @0's key unchanged: exit 1, stderr holds AT80's
    // parent-replaced form with H-S's §5d source line, not its new-root
    // form; the root was read (stdin consumed) before it.
    let rh = rh();
    let o = run_create(&rh_addendum_args(&rh), &fx_stdin(FX_1));
    exit(&o, 2);
    let line = one_line_starting(
        &stderr_lines(&o),
        "mr: a root makes seeds at its first card only",
    );
    let cmd = span_args(&line, "mr create --supersedes");
    // AT21's letters ("make the new root with letters …, then run") and the
    // successor's seat map (part 3).
    let named = line
        .split_once("make the new root with letters ")
        .and_then(|(_, t)| t.split_once(", then run "))
        .map(|(l, _)| l.to_owned())
        .expect("AT21's letters");
    let letters: Vec<char> = named
        .split([',', ' '])
        .filter(|x| x.len() == 1)
        .map(|x| x.chars().next().expect("a letter"))
        .collect();
    let map_at = cmd
        .iter()
        .position(|x| x == "--seat-map")
        .expect("part 3's --seat-map");
    let map: Vec<String> = cmd[map_at + 1].split(',').map(str::to_owned).collect();
    let p_new = map[0].chars().next().expect("@0's new letter");
    let full: String = letters.iter().collect();
    let r_full = root_with_letters(&full);
    let rest: String = letters.iter().filter(|l| **l != p_new).collect();
    let r_lacks = root_with_letters(&rest);
    // Each seat but the hot seat: @0, @1 replaced (round 1), @3 added
    // (round 0); @0's key the full root's, unchanged.
    let mut keys = std::collections::BTreeMap::new();
    let mut firsts = std::collections::BTreeMap::new();
    for (i, round) in [(0u8, 1u32), (1, 1), (3, 0)] {
        let l = map[usize::from(i)].chars().next().expect("a letter");
        let root = if i == 0 { &r_full } else { &r_lacks };
        keys.insert(i, wrec(root, l, i, round));
        firsts.insert(i, wword1(root, l));
    }
    let file = shapes(&[
        crate::root_fixtures::J1_TEMPLATE,
        crate::root_fixtures::J4_SHAPE_1,
        "wsh(multi(2,@0,@3))",
    ]);
    let (m0, m1, m3) = (&map[0], &map[1], &map[3]);
    let mut rest_args = crate::root_fixtures::tip_args("testnet");
    rest_args.extend(roles(&[
        &format!("alice=creator:{m0},{m1}"),
        &format!("bob=heir:{m1}"),
        &format!("gina=heir:{m3}"),
    ]));
    rest_args.push("--no-other-cards-on-these-paths".to_owned());
    let run = fill_composed(&cmd[1..], &keys, &firsts, &file, &rest_args);
    let o = run_create(&run, &root_stdin(&r_lacks));
    exit(&o, 2);
    // FIX stdio contract D1: run off a terminal, so no question text.
    lacks(&err(&o), "root 1: type its 24 words");
    has_line(
        &err(&o),
        &format!(
            "mr: `--replace @2`: seat @2 is the hot seat, and its parent B (seat @0) is replaced on this card by {p_new}, so the successor takes a first hot child of {p_new}: give `--hot-child {p_new}:24 --first-hot-child {p_new}`, with seed {p_new} in `--seeds`, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path m/270028'/1'/34'), `--hot-parent-passphrase yes|no` and `--hot-parent-fp FP`, FP seed {p_new}'s master fingerprint"
        ),
    );
    lacks(&err(&o), "is the new root's child");
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj2_at80_kept_parent_not_deferred() {
    // TRACE: RHK (a root first card whose hot parent is the ordinary seed C at
    // @1): exit 0, `mr decode RHK` gives @0 B, @1 C, @2 child 24/0 of C, not
    // E; its carry-over successor with a new root at @0 and `--replace @2
    // --hot-child C:24`, no `--seeds`, stdin `root_with_letters("E")`: exit 1,
    // stderr exactly AT80's parent-kept form; nothing read from stdin; no card
    // made; the same with `--seeds "<seed C's words>"`: exit 0, decode gives
    // @0 E, @1 C, @2 child 24/1 of C, rounds 1, 0 and 1.
    let rhk = rhk();
    let c0 = child(&seed('C', 1), 0).letter();
    let c0 = mr_codec::header::letter_char(c0);
    assert_ne!(c0, 'E', "RHK's hot child is not E (if it is: stop and ask)");
    let o = Cmd::new("decode").card(&rhk).net().go();
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!("seat map (written): `@0` = B, `@1` = C, `@2` = {c0}"),
    );
    has_line(
        &out(&o),
        &format!("@2 is the hot seat (child 24/0 of seed C, letter {c0})"),
    );
    let e = root_with_letters("E");
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rhk.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B",
        "--seat-map",
        "E,C,hot",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", wword1(&e, 'E')),
        "--keys",
        &format!("@0={}", wrec(&e, 'E', 0, 1)),
        &key('C', 1, 0),
        "--replace",
        "@2",
        "--hot-child",
        "C:24",
    ]);
    a.extend(roles(&["alice=creator:E,C"]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    let o = run_create(&a, &root_stdin(&e));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: `--replace @2`: seat @2 is the hot seat, and the successor takes the next hot child of seed C: give `--hot-child C:24`, with seed C in `--seeds`, or with the new child's `--hot-record`, `--hot-key` (its records at the four account paths and at the new round's hot-seat path m/270028'/1'/34') and `--hot-parent-passphrase yes|no`, and `--hot-parent-fp <fp>`, seed C's master fingerprint; give every card of another set that holds a child of C as `--sibling`: the new child must sit above that set's children too".to_owned()],
    );
    no_root_prompt(&o);
    // Run what you print (AT80's advice): seed C in `--seeds`.
    a.extend(s(&["--seeds", &words('C', 1)]));
    let m = create_in(&a, &root_stdin(&e));
    let c1 = mr_codec::header::letter_char(child(&seed('C', 1), 1).letter());
    let o = Cmd::new("decode").card(&m).net().go();
    exit(&o, 0);
    has_line(
        &out(&o),
        &format!("seat map (written): `@0` = E, `@1` = C, `@2` = {c1}"),
    );
    has_line(
        &out(&o),
        &format!("@2 is the hot seat (child 24/1 of seed C, letter {c1})"),
    );
    holds(
        &out(&o),
        "seat origin paths: @0 m/270028'/1'/32', @1 m/270028'/1'/1', @2 m/270028'/1'/34'",
    );
}

#[test]
fn fj2_at22_kept_root_seat() {
    // TRACE: RB, `--supersedes RB --no-other-addenda --root - --root-first-card
    // --root-letters B --seat-map B,E,D --replace @1 --word1 @1=FX4.E1 --keys
    // @0=FX5.B0r0 @1=FX4.E1r1 @2=D2r0 --role alice=creator:B,E --role
    // dan=cosigner:D`: exit 1, stderr exactly AT22 (kept @0, replaced @1, no
    // hot clause), nothing read from stdin.
    let rb = rb();
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rb.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B",
        "--seat-map",
        "B,E,D",
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", fxword1(FX_4, 'E')),
        "--keys",
        &fxkey(FX_5, 'B', 0, 0),
        &fxkey(FX_4, 'E', 1, 1),
        &key('D', 2, 0),
    ]);
    a.extend(roles(&["alice=creator:B,E", "dan=cosigner:D"]));
    let o = run_create(&a, &fx_stdin(FX_4));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: A new root cannot back seats @0: they come from your old root's words. Giving @1 a new root would leave you two root plates to guard, each backing part of the set. Give @1 an ordinary seed with its own plate, or replace every seat your old root made (@0) to have one new root back them all".to_owned()],
    );
    no_root_prompt(&o);
}

/// `fj2_at22_privacy_replacement`'s command on `rb` (TRACE: `--supersedes RB
/// --no-other-addenda --root - --root-first-card --root-letters B --seat-map
/// B,C,D --replace @0 --word1 @0=FX5.B1 --keys @0=FX5.B0r1 @1=C1r0 @2=D2r0`,
/// roles as RB).
fn at22_privacy_args(rb: &Made) -> Vec<String> {
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rb.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B",
        "--seat-map",
        "B,C,D",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", fxword1(FX_5, 'B')),
        "--keys",
        &fxkey(FX_5, 'B', 0, 1),
        &key('C', 1, 0),
        &key('D', 2, 0),
    ]);
    a.extend(roles(&RB_ROLES));
    a
}

/// AT22's empty form with <kept seats> and <all root seats> "@0" and no hot
/// clause (rows `fj2_at22_privacy_replacement`,
/// `fj2_at22_cosigner_seed_replacement`): the spec's literal.
const AT22_EMPTY_AT0: &str = "mr: A new root cannot back seats @0: they come from your old root's words, and this run gives the new root no seat (a seat replaced at its old letter keeps its seed; a co-signer's seat takes no root child). Leave out `--root -` and `--root-first-card`, or replace every seat your old root made (@0) at a new letter each to have one new root back them all";

#[test]
fn fj2_at22_privacy_replacement() {
    // TRACE: RB, the privacy replacement of @0 with a new root, stdin
    // `root_with_letters("E")`: exit 1, stderr exactly AT22's empty form;
    // nothing read from stdin; no card made.
    let rb = rb();
    let o = run_create(
        &at22_privacy_args(&rb),
        &root_stdin(&root_with_letters("E")),
    );
    exit(&o, 2);
    stderr_is(&o, &[AT22_EMPTY_AT0.to_owned()]);
    no_root_prompt(&o);
}

#[test]
fn fj2_at22_new_root_added_seats_only() {
    // TRACE: RB, a room successor whose new root fills only an added seat
    // (@3, gina=heir:E), stdin `root_with_letters("E")`: exit 1, stderr
    // exactly AT22 (kept @0, replaced @3); nothing read from stdin.
    let rb = rb();
    let e = root_with_letters("E");
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rb.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B",
        "--seat-map",
        "B,C,D,E",
        "--shapes",
        &rbr_shapes(),
        "--keys",
        &fxkey(FX_5, 'B', 0, 1),
        &key('C', 1, 1),
        &key('D', 2, 1),
        &format!("@3={}", wrec(&e, 'E', 3, 0)),
        "--word1",
        &format!("@3={}", wword1(&e, 'E')),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "carol=cosigner:C",
        "dan=cosigner:D",
        "gina=heir:E",
    ]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    let o = run_create(&a, &root_stdin(&e));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: A new root cannot back seats @0: they come from your old root's words. Giving @3 a new root would leave you two root plates to guard, each backing part of the set. Give @3 an ordinary seed with its own plate, or replace every seat your old root made (@0) to have one new root back them all".to_owned()],
    );
    no_root_prompt(&o);
}

#[test]
fn fj2_at22_privacy_replacement_runs() {
    // TRACE: `fj2_at22_privacy_replacement`'s command without `--root -` and
    // `--root-first-card`, with the tip and the sibling answer, empty stdin:
    // exit 0, a carry-over successor of RB; stdout holds AT77's privacy form
    // and, right before "1. Engrave this successor …", AT28 with "letter B"
    // and `<this card's strings> --card <RB's strings>`; (run what you print,
    // AT28) that command, stdin FX5: exit 0, "letter B: matched". (Home K:
    // AT28.)
    let rb = rb();
    let a = drop_flag(
        drop_flag(at22_privacy_args(&rb), "--root", 1),
        "--root-first-card",
        0,
    );
    let m = create_in(&a, "");
    assert!(
        matches!(
            m.card().header.link,
            Some(mr_codec::header::CardLink::Successor { .. })
        ),
        "a successor of RB"
    );
    has_line(
        &m.stdout,
        "seat @0: letter B kept, round 1: a new key from the same seed (privacy replacement)",
    );
    let at28 = format!(
        "before you engrave this card or deposit anything: this run read `--root-letters` as one root, so if the line \"later cards …\" in the kit notes of this set's newest card says this set has two or more roots, stop and run `create` again with that line's `--root-letters` values as printed; otherwise take out each root plate below in turn and run its command, typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none): with root 1's plate, `mr child --check --network testnet --letters B {} --card {}`; each run must pass. If a run fails, a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again. Then put each root plate back",
        m.strings.join(" "),
        printed_value(&rb)
    );
    let ls = m.lines();
    let at = ls
        .iter()
        .position(|l| l.starts_with("1. Engrave this successor"))
        .expect("the order of a successor");
    assert_eq!(
        ls[at - 1],
        at28,
        "AT28 right before the order:\n{}",
        m.stdout
    );
    // Run what you print: the command out of the printed line, not the
    // test's own text.
    let o = crate::m13a_common::run_with_stdin(
        &span_args(&ls[at - 1], "mr child --check"),
        &fx_stdin(FX_5),
    );
    exit(&o, 0);
    has_line(&text(&o), "letter B: matched");
}

#[test]
fn fj2_at22_privacy_beside_seed() {
    // TRACE: RN, `--supersedes RN --no-other-addenda --root - --root-first-card
    // --root-letters B,D --seat-map E,D --replace @0 --replace @1 --word1
    // @0=FX4.E1 --word1 @1=FX1.D1 --keys @0=FX4.E0r1 @1=FX1.D1r1 --role
    // alice=creator:E,D --role bob=heir:D`, stdin FX4: exit 1, stderr exactly
    // AT22 (kept @1, replaced @0, all @0 and @1); nothing read from stdin; no
    // card made.
    let rn = rn();
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rn.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B,D",
        "--seat-map",
        "E,D",
        "--replace",
        "@0",
        "--replace",
        "@1",
        "--word1",
        &format!("@0={}", fxword1(FX_4, 'E')),
        "--word1",
        &format!("@1={}", fxword1(FX_1, 'D')),
        "--keys",
        &fxkey(FX_4, 'E', 0, 1),
        &fxkey(FX_1, 'D', 1, 1),
    ]);
    a.extend(roles(&["alice=creator:E,D", "bob=heir:D"]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    let o = run_create(&a, &fx_stdin(FX_4));
    exit(&o, 2);
    stderr_is(
        &o,
        &["mr: A new root cannot back seats @1: they come from your old root's words. Giving @0 a new root would leave you two root plates to guard, each backing part of the set. Give @0 an ordinary seed with its own plate, or replace every seat your old root made (@0 and @1) to have one new root back them all".to_owned()],
    );
    no_root_prompt(&o);
}

#[test]
fn fj2_at22_cosigner_seed_replacement() {
    // TRACE: RB, `--seat-map B,E,D --replace @1 --word1 @1=E1 --keys
    // @0=FX5.B0r0 @1=E1r1 @2=D2r0 --role alice=creator:B --role
    // carol=cosigner:E --role dan=cosigner:D`, stdin `root_with_letters("F")`:
    // exit 1, stderr exactly `fj2_at22_privacy_replacement`'s text; nothing
    // read from stdin; no card made.
    let rb = rb();
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rb.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B",
        "--seat-map",
        "B,E,D",
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", word1('E', 1)),
        "--keys",
        &fxkey(FX_5, 'B', 0, 0),
        &key('E', 1, 1),
        &key('D', 2, 0),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "carol=cosigner:E",
        "dan=cosigner:D",
    ]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    let o = run_create(&a, &root_stdin(&root_with_letters("F")));
    exit(&o, 2);
    stderr_is(&o, &[AT22_EMPTY_AT0.to_owned()]);
    no_root_prompt(&o);
}

#[test]
fn fj2_newroot_carry_over_runs() {
    // TRACE (with edit E400): RB, a carry-over successor with a new root for
    // every root-made seat, stdin `root_with_letters("E")`: exit 0; AT77's
    // seed-replacement form for @0; AT26; the T8 line names `mr child --check
    // --network testnet MR1_CARD`, which, run with that root, exits 0; the
    // T20 `verify` line ends with `--card <RB's strings>` inside its backtick
    // pair; that line filled (the E words `mr child` prints, <its E0r1> and
    // carol's and dan's mk1 plates as RB's kit sheet mints them): exit 0.
    let rb = rb();
    let e = root_with_letters("E");
    let mut a = s(&[
        "--network",
        "testnet",
        "--supersedes",
        &rb.value(),
        "--no-other-addenda",
        "--root",
        "-",
        "--root-first-card",
        "--root-letters",
        "B",
        "--seat-map",
        "E,C,D",
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", wword1(&e, 'E')),
        "--keys",
        &format!("@0={}", wrec(&e, 'E', 0, 1)),
        &key('C', 1, 0),
        &key('D', 2, 0),
    ]);
    a.extend(roles(&[
        "alice=creator:E",
        "carol=cosigner:C",
        "dan=cosigner:D",
    ]));
    a.push("--no-other-cards-on-these-paths".to_owned());
    let m = create_in(&a, &root_stdin(&e));
    has_line(
        &m.stdout,
        "seat @0: letter E replaces B, round 1: a new seed (seed replacement)",
    );
    has_line(
        &m.stdout,
        "root 1: you attested this is its first card on testnet",
    );
    let close = checklist_of(&m.stdout);
    // T8, run with the root.
    let t8 = one_line_starting(
        &close,
        "on the offline computer, with root 1 read from its plate",
    );
    holds(
        &t8,
        "`mr child --check --network testnet --letters E MR1_CARD`",
    );
    let check = fill(
        &span_args(&t8, "mr child --check"),
        &[("MR1_CARD", m.strings.clone())],
    );
    let o = crate::m13a_common::run_with_stdin(&check, &root_stdin(&e));
    exit(&o, 0);
    // T20, its `verify` command ending with <chain cards>.
    let t20 = one_line_starting(&close, "after `create`, export each seat's key again now");
    holds(
        &t20,
        &format!(
            "--keys \"KEY_1\" \"KEY_2\" --card {}` (at its seeds prompt, SEEDS_YOU_HOLD), MR1_CARD being",
            printed_value(&rb)
        ),
    );
    let o = crate::m13a_common::run_with_stdin(
        &s(&["child", "--network", "testnet", "--letters", "E"]),
        &root_stdin(&e),
    );
    exit(&o, 0);
    let e_words = child_of_words(&e, 'E').words_text().to_string();
    has_line(&err(&o), &e_words);
    // Carol's and dan's mk1 plates as RB's kit sheet mints them: they name
    // RB's wallet, and the new card's is named by none.
    let go = |new: String, theirs: Vec<String>| {
        run(&fill(
            &span_args(&t20, "mr verify MR1_CARD"),
            &[
                ("MR1_CARD", m.strings.clone()),
                ("SEEDS_YOU_HOLD", vec![e_words.clone()]),
                ("KEY_1", vec![new]),
                ("KEY_2", theirs),
            ],
        ))
    };
    let record = wrec(&e, 'E', 0, 1);
    let plates = vec![rb.plate(1), rb.plate(2)];
    let o = go(record.clone(), plates.clone());
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: key plates of another wallet may be among these: ",
    );
    // As the line asks: the new seat's plate, which alice's kit sheet lists,
    // in place of its record.
    holds(
        &t20,
        &format!(
            " Deposit nothing until it passes. {}.",
            mr_codec::error::T20_NEW_SEATS
        ),
    );
    let o = go(m.plate(0), plates.clone());
    exit(&o, 0);
    assert!(
        out(&o).lines().any(|l| l.starts_with("plate 1 → seat @0")),
        "{}",
        out(&o)
    );
    let at = m.plate(0);
    let read = mk_codec::decode(&at.split(' ').collect::<Vec<_>>()).expect("mk1");
    assert_eq!(read.xpub.to_string(), xpub_of(&record));
    // One key is never given twice, which is why.
    let o = go(record.clone(), [plates.clone(), vec![m.plate(0)]].concat());
    exit(&o, 2);
    holds(&err(&o), "the same key is given twice; drop one");
    // With the records the plates were minted from, or with the plates
    // untied, it passes too.
    for theirs in [
        vec![rec('C', 1, 0), rec('D', 2, 0)],
        plates.iter().map(|p| untied_of(p)).collect(),
    ] {
        exit(&go(record.clone(), theirs), 0);
    }
}
