//! mr-batch-3 (spec §13; plan `design/PLAN_build_batch-3.md`): the rows of
//! TRACE section "mr-batch-3: one Critical and five Importants (spec)" and
//! the plan's own rows, one test per row, named as the row. Fixtures are
//! TRACE's (*Fixtures*), built with `fj1_common`, `m13a_common`,
//! `m13b_common`, `m11_common` and `root_fixtures`; every printed command a
//! row's rule prints is taken out of the printed line and run.

use std::process::Output;

use crate::fj1_common::{
    Cmd, Made, address_lines, all, ap, at4_line, at5_line, check_args, err, exit, fill, has_line,
    holds, key, kit_fills, lacks, lines_starting, made_from, mk_cmd_of, ms1, np, out, plate_of,
    rec, run, seed, span_args, words, xpub_of,
};
use crate::jf_items::THREE_OF_FIVE_HEIRS;
use crate::jf8_pr64::{child_of, parentage_fixture, seed_a, sitting_on};
use crate::m13a_common::record_of;
use crate::m13b_common::{Paths, TAG as M13B_TAG, Up, W};
use crate::p13s_items::{
    S5_CL_MAIN_TIP, S5_POINTER, S5_SIGNET_TIP, s5_coin_paths, s5_err_line, s5_rerun, s5_run,
    s5_set_id, s5_spans, s5_x_args, s5_x_keys, s5_x_seeds,
};
use crate::p13s_items::{s2_add_co, s2_at4_want, s2_hnq, s2_pb, s2_rb, s2_rb_typo};
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

// ---- step 1: item (3a), AT5's passphrase route ---------------------------

/// The roles of the creator-only set CO (TRACE `p13s_at4_passphrase_runs`).
const CO_ROLES: [&str; 2] = ["--role", "alice=creator:B,C,F"];

/// CO and COA (`no_fp` false), or COn and COnA (`no_fp` true: made with
/// `--no-fingerprints`): Alice's creator-only set and its addendum (TRACE
/// **Fixtures**; seed B has the passphrase "pp-test").
pub(crate) fn co_pair(no_fp: bool) -> (Made, Made) {
    let extra: &[&str] = if no_fp { &["--no-fingerprints"] } else { &[] };
    let base = s2_pb(
        &["alice=creator:B,C,F"],
        &[('B', 0), ('C', 1), ('F', 2)],
        &["1=pp-test"],
        key('C', 1, 0),
        extra,
    );
    let add = s2_add_co(&base, &CO_ROLES);
    (base, add)
}

/// AT5's line for a shape 0 of a card of one shape, without the clause of
/// item (3a): `{seat}`, `{letter}`, `{card}` and `{chain}` filled by
/// [`at5_want`]; `{clause}` is where item (3a)'s clause goes (spec §5d AT5,
/// each `\"` read as `"`, line breaks as one space).
const AT5_LINE: &str = "to sign for shape 0 with the signer holding seat @{seat} (letter {letter}), register its policy: `mr member {card} --network testnet --epoch 0 --slot 0 --for-spend --as policy --height H --time T --seeds - --keys KIT_PLATES KIT_SEAT_CHECKS {chain}` (at its seeds prompt, KIT_SEEDS), KIT_SEEDS this kit's seeds (words or ms1 plates, one seed per line), KIT_PLATES this kit's mk1 plates (one quoted value each) and KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag, leaving `--seeds -` out when no seed is given and `--keys` out when no mk1 plate is given; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds{clause}; for another member, ask the creator for its `--epoch` and `--slot`. Registering to sign needs no `--kits-updated`. Give the mk1 plate of each new seat that this card's kit sheet lists as well, your own seat's too, and no record of a seat whose plate you give: the older plates name the older card";

/// Spec section 18 item 10 (h): the sentence AT5 prints only on a card
/// without the Fingerprints TLV, `{card}` and `{chain}` the printed
/// `mr verify`'s (each `\"` read as `"`).
const AT5_NOFP: &str = "; this card carries no fingerprints, so only a `--seat-check` value checks that passphrase here (`mr member --for-spend` takes no record and refuses no unconfirmed seed): where this kit's notes give no `--seat-check` value, first run `mr verify {card} --network testnet {chain}` with this command's `--seeds`, passphrase flags, `--keys` and `--seat-check` values, and \"SEAT=RECORD\" added to `--keys` for each seat this command's seeds fill that they leave unconfirmed, SEAT the seat (`@0`, `@1`, …) and RECORD the device record this kit keeps for that seat, never a new export; it must end with \"verify: passed\", or with \"verify: passed, but not everything you gave was compared\" or a line that begins \"verify: passed, but seat\" or \"verify: passed, but no plate, record or seed was compared\" (a seat whose key that run did not compare: before you register, check its key as that line says), where no line above says \"in no shape of this card\" of a seat you added a record for (add none for such a seat; a seed and a record that give different keys are refused); then add `--seat-check SEAT=sc:X` to this command for each such seat, X from that run's \"record K → seat SEAT, sc:X\" line, kept nowhere; where this kit keeps no such record, register no policy here with that seed";

/// Spec section 18 item 10 (g): the sentence AT4 prints only on a card
/// without the Fingerprints TLV.
const AT4_NOFP: &str = "; this card carries no fingerprints, so only a `--seat-check` value or a device record checks that passphrase here: where this kit's notes give no `--seat-check` value, add \"SEAT=RECORD\" to `--keys` for each seat that seed fills, SEAT the seat (`@0`, `@1`, …) and RECORD the device record this kit keeps for that seat, never a new export (a seed and a record that give different keys are refused), and where this kit keeps no such record, take no address here with that seed";

/// Item 10 (g) and (h)'s passphrase words, on every card.
const PP_KIT: &str = "; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds";

/// [`AT5_LINE`] for `card`'s shape 0, seat `seat` of letter `letter`, its
/// chain the card `parent`; with item (3a)'s clause for <FP_SEATS> `fp`, or
/// today's line (`fp` None).
fn at5_want(card: &Made, parent: &Made, seat: u8, letter: char, nofp: bool) -> String {
    let clause = if nofp { AT5_NOFP } else { "" };
    let chain = match parent.strings.as_slice() {
        [one] => format!("--card {one}"),
        many => format!("--card \"{}\"", many.join(" ")),
    };
    AT5_LINE
        .replace("{clause}", clause)
        .replace("{seat}", &seat.to_string())
        .replace("{letter}", &letter.to_string())
        .replace("{card}", &card.strings.join(" "))
        .replace("{chain}", &chain)
}

/// COnA's seat @2 AT5 command, taken out of COnA's stdout and filled as
/// Alice's kit fills it (KIT_SEEDS her seeds C and F, KIT_SEAT_CHECKS none,
/// the fj1 tip), with `keys` as KIT_PLATES.
fn at5_seat2(cona: &Made, keys: &[String]) -> Output {
    let line = at5_line(cona, 0, 2);
    let seeds = [words('C', 1), words('F', 2)];
    run(&fill(
        &span_args(&line, "mr member "),
        &kit_fills(&seeds, keys, &[]),
    ))
}

/// The `mk encode` command a refused record's stderr prints, and the plate
/// it mints (computed in process).
fn minted(o: &Output) -> (String, String) {
    let cmd = mk_cmd_of(&err(o));
    let plate = plate_of(&cmd);
    (cmd, plate)
}

/// TRACE `b3_at5_unchecked_runs`: the record route at COnA's seat @2 with
/// the record `rec` for @0 (the plate it mints given in the record's
/// place): the refused run's `mk encode` command, and the plate's run.
fn at5_record_route(cona: &Made, rec: &str) -> (String, Output) {
    let o = at5_seat2(cona, &[format!("@0={rec}")]);
    exit(&o, 2);
    let (cmd, plate) = minted(&o);
    let o = at5_seat2(cona, &[plate]);
    exit(&o, 0);
    (cmd, o)
}

/// Item 10 (h)'s route at COnA's seat @2 (a kit of seeds B, C and F, B with
/// passphrase `pp` by `--passphrase-stdin 1`, F's mk1 plate its one plate,
/// no `--seat-check` value): the printed `mr verify` with this command's
/// `--keys` and the kept record `rec` for @0, the seat seed B fills, must
/// pass; its "record K → seat @0, sc:X" value (X = [`COSA_SC0`]) is then
/// given to the printed `mr member`, whose output is returned.
fn at5_value_route(cona: &Made, rec_b: &str, pp: &str) -> Output {
    let line = at5_line(cona, 0, 2);
    let seeds = [words('B', 0), words('C', 1), words('F', 2)];
    let flag = ["--passphrase-stdin".to_owned(), "1".to_owned()];
    // F's mk1 plate: the `mk encode` command `mr` prints for a record of
    // this card (as for RB, `b3_at5_unchecked_runs`), for F2r0.
    let f2 = rec('F', 2, 0);
    let f_xpub = f2.rsplit_once(']').expect("record").1;
    let f_plate = plate_of(&format!(
        "mk encode --xpub {f_xpub} --privacy-preserving --origin-path \"m/270028'/1'/2'\" --untied"
    ));
    let mut v = clause_verify_args(&line, &seeds, &[f_plate.clone(), format!("@0={rec_b}")]);
    v.extend(flag.iter().cloned());
    let o = crate::m13a_common::run_with_stdin(&v, &format!("{pp}\n"));
    exit(&o, 0);
    let last = out(&o).lines().last().unwrap_or_default().to_owned();
    assert!(last.starts_with("verify: passed"), "last line {last:?}");
    let sc = out(&o)
        .lines()
        .filter(|l| l.starts_with("record "))
        .find_map(|l| l.split_once(" → seat @0, sc:").map(|(_, x)| x))
        .unwrap_or_else(|| panic!("no record line in:\n{}", out(&o)))
        .trim()
        .to_owned();
    assert_eq!(sc, COSA_SC0);
    let mut w = fill(
        &span_args(&line, "mr member "),
        &kit_fills(&seeds, &[f_plate], &[format!("@0=sc:{sc}")]),
    );
    w.extend(flag);
    crate::m13a_common::run_with_stdin(&w, &format!("{pp}\n"))
}

/// Item 10 (h) with Brian's option A, at COnA's seat @2 of a kit with no mk1
/// plate (seeds B, C and F, B with passphrase `pp` by `--passphrase-stdin
/// 1`): the printed `mr verify` with this command's `--seeds`, passphrase
/// flags, `--keys` (the kept record RB for @0, and for @2, the seat seed F
/// fills and leaves unconfirmed, F2r0 when `rec_f`) and `--seat-check`
/// values (the kit's note value for @2 when not `rec_f`) must pass; its
/// "record K → seat SEAT, sc:X" values are then given, with the kit's, to
/// the printed `mr member` with no `--keys`, whose output is returned.
fn at5_noplate_route(cona: &Made, rec_b: &str, pp: &str, rec_f: bool) -> Output {
    let line = at5_line(cona, 0, 2);
    let seeds = [words('B', 0), words('C', 1), words('F', 2)];
    let flag = ["--passphrase-stdin".to_owned(), "1".to_owned()];
    let mut keys = vec![format!("@0={rec_b}")];
    let mut checks: Vec<String> = Vec::new();
    if rec_f {
        keys.push(rec_at_seat('F', 2));
    } else {
        checks.push(format!("@2=sc:{COSA_SC2}"));
    }
    let mut v = clause_verify_args(&line, &seeds, &keys);
    v.extend(check_args(&checks));
    v.extend(flag.iter().cloned());
    let o = crate::m13a_common::run_with_stdin(&v, &format!("{pp}\n"));
    exit(&o, 0);
    let t = out(&o);
    let last = t.lines().last().unwrap_or_default().to_owned();
    assert!(last.starts_with("verify: passed"), "last line {last:?}");
    let sc = |seat: &str| -> String {
        t.lines()
            .filter(|l| l.starts_with("record "))
            .find_map(|l| {
                l.split_once(&format!(" → seat {seat}, sc:"))
                    .map(|(_, x)| x.trim().to_owned())
            })
            .unwrap_or_else(|| panic!("no record line for {seat} in:\n{t}"))
    };
    let mut given = vec![format!("@0=sc:{}", sc("@0"))];
    assert_eq!(sc("@0"), COSA_SC0);
    if rec_f {
        assert_eq!(sc("@2"), COSA_SC2);
        given.push(format!("@2=sc:{}", sc("@2")));
    } else {
        given.extend(checks);
    }
    let mut w = fill(
        &span_args(&line, "mr member "),
        &kit_fills(&seeds, &[], &given),
    );
    w.extend(flag);
    crate::m13a_common::run_with_stdin(&w, &format!("{pp}\n"))
}

/// `@<seat>=<record>`: the record of seed `l` at `seat`'s origin path, round 0.
fn rec_at_seat(l: char, seat: u8) -> String {
    key(l, seat, 0)
}

/// COnA's mk1 key of seat @0 (RB: the device record the kit keeps), as the
/// policy line prints it.
const RB_TPUB: &str = "tpubDCnNZtA1GoJkgADUpHPpeazBYpftbNpte4wJUF9WSnLNQVuqjENzbFtrMfxCgEyNXtKQ7VbsXhXa7rcz4p1rwBW4WsQKDS5NdwVTZvYphLN";
/// RB′'s (the record exported with a mistyped passphrase).
const RB_TYPO_TPUB: &str = "tpubDDaabg389XZyR68yxPvKFRJGPxJ3kx25g8yE7issMEx16FsmH49VLgdUtLMUcLXdVEriwoeotgHyd3x5kCB3He2SwCziUpxojHEGw3kbUiu";

#[test]
fn b3_at5_unchecked_text() {
    // Spec section 18 item 10 (h): COnA declares no fingerprint, so its AT5
    // lines carry the no-fingerprints sentence; COA's do not.
    for no_fp in [true, false] {
        let (base, add) = co_pair(no_fp);
        let want: Vec<String> = [(0u8, 'B'), (2, 'F')]
            .iter()
            .map(|&(seat, letter)| at5_want(&add, &base, seat, letter, no_fp))
            .collect();
        let got = lines_starting(&add, "to sign for shape");
        assert_eq!(got.len(), 2, "AT5 lines of the card, no_fp {no_fp}");
        for l in &got {
            assert_eq!(l.matches(PP_KIT).count(), 1, "{l}");
            assert_eq!(
                l.matches("this card carries no fingerprints").count(),
                usize::from(no_fp),
                "{l}"
            );
            lacks(l, "cannot be given here");
        }
        assert_eq!(got, want, "AT5 lines of the card, no_fp {no_fp}");
    }
    // Run what you print: the value route (as `b3_at5_unchecked_runs`).
    let (_, cona) = co_pair(true);
    let o = at5_value_route(&cona, &s2_rb(), "pp-test");
    exit(&o, 0);
    let t = out(&o);
    has_line(
        &t,
        "policy (for registration on a signer holding one of seats @0, @2):",
    );
    has_line(
        &t,
        &format!("policy key @0: [1b2d827a/270028'/1'/0']{RB_TPUB}"),
    );
    // Option A: the same at a kit with no mk1 plate, the seat @2 the seeds
    // fill and leave unconfirmed given by its note value or by F2r0.
    for rec_f in [false, true] {
        let o = at5_noplate_route(&cona, &s2_rb(), "pp-test", rec_f);
        exit(&o, 0);
        let t = out(&o);
        has_line(
            &t,
            "policy (for registration on a signer holding one of seats @0, @2):",
        );
        has_line(
            &t,
            &format!("policy key @0: [1b2d827a/270028'/1'/0']{RB_TPUB}"),
        );
    }
}

/// What AT5's `mr verify` step ends with, run as printed at COnA's seat @2
/// (seed B with its passphrase).
#[test]
fn b3_at5_verify_step_endings() {
    let (_, cona) = co_pair(true);
    let line = at5_line(&cona, 0, 2);
    let (b, c, f) = (words('B', 0), words('C', 1), words('F', 2));
    let (rb, rf) = (format!("@0={}", s2_rb()), key('F', 2, 0));
    let step = |seeds: &[&String], keys: &[&String]| {
        let own = |v: &[&String]| v.iter().map(|x| (*x).clone()).collect::<Vec<_>>();
        let mut v = clause_verify_args(&line, &own(seeds), &own(keys));
        v.extend(["--passphrase-stdin".to_owned(), "1".to_owned()]);
        crate::m13a_common::run_with_stdin(&v, "pp-test\n")
    };
    let last = |o: &Output| out(o).lines().last().unwrap_or_default().to_owned();
    let end = "verify: passed, but not everything you gave was compared";
    let no_key = "verify: passed, but no plate, record or seed was compared";
    let unused = "in no shape of this card";
    holds(
        &line,
        &format!(
            "it must end with \"verify: passed\", or with \"{end}\" or a line that begins \"verify: passed, but seat\" or \"{no_key}\" (a seat whose key that run did not compare: before you register, check its key as that line says), where no line above says \"{unused}\" of a seat you added a record for (add none for such a seat; "
        ),
    );
    // The step as its reader judges it: whether the run ends so, with a
    // record added for each of `seats`.
    let through = |o: &Output, seats: &[u8]| {
        o.status.success()
            && (last(o) == "verify: passed"
                || [end, no_key, "verify: passed, but seat"]
                    .iter()
                    .any(|e| last(o).starts_with(e))
                    && !all(o).lines().any(|l| {
                        l.contains(unused)
                            && seats.iter().any(|i| {
                                l.starts_with(&format!("seat @{i}:"))
                                    || l.starts_with(&format!("seat @{i} "))
                            })
                    }))
    };
    // Every value right: the seed at the parent card's seat alone is named,
    // and neither seat with an added record is.
    let o = step(&[&b, &c, &f], &[&rb, &rf]);
    exit(&o, 0);
    assert!(last(&o).starts_with(end), "{}", all(&o));
    assert!(through(&o, &[0, 2]), "{}", all(&o));
    // A record for that seat too: the run says to add none.
    let rc = key('C', 1, 0);
    let more = step(&[&b, &c, &f], &[&rb, &rc, &rf]);
    exit(&more, 0);
    assert!(!through(&more, &[0, 1, 2]), "{}", all(&more));
    let not_compared: Vec<String> = all(&o)
        .lines()
        .filter(|l| {
            ["in no shape", "checks nothing", "not checked", "no seat of"]
                .iter()
                .any(|x| l.contains(x))
        })
        .map(str::to_owned)
        .collect();
    assert_eq!(
        not_compared,
        [
            "seat @1: in no shape of this card, which needs no key there; check this seat's seed or plate with a card that uses it",
            "seat @1 (letter C): sits in no shape of this card",
        ]
    );
    // The key of a seat none of the seeds fills: only filled, as a kit with
    // another holder's plate and no value for it.
    let o = step(&[&b], &[&rb, &rf]);
    exit(&o, 0);
    assert!(last(&o).starts_with("verify: passed, but seat @2 is only filled: "));
    assert!(through(&o, &[0]), "{}", all(&o));
    // Without that seed: nothing is compared at the parent card's @1.
    let o = step(&[&b, &f], &[&rb, &rf]);
    exit(&o, 0);
    let named = "seats @0 of card 2, @1 of card 2, @2 of card 2";
    assert!(
        last(&o).starts_with(&format!("{no_key} at {named}: ")),
        "{}",
        last(&o)
    );
    assert!(through(&o, &[0, 2]), "{}", all(&o));
    // A wrong seed at a seat with an added record.
    let o = step(&[&b, &c, &words('F', 10)], &[&rb, &rf]);
    exit(&o, 1);
    lacks(&out(&o), "verify: passed");
    holds(
        &err(&o),
        "mr: seat 2: seed 3 and record 2 give different keys",
    );
    // A seat whose record was forgotten: refused, and named.
    for (keys, seat) in [([&rb], 2), ([&rf], 0)] {
        let o = step(&[&b, &c, &f], &keys);
        exit(&o, 2);
        lacks(&out(&o), "verify: passed");
        has_line(&out(&o), &format!("seat @{seat}: unconfirmed"));
        holds(&err(&o), &format!("mr: seat @{seat} is not confirmed"));
    }
    // One forgotten and the unused seat's given; both forgotten.
    let o = step(&[&b, &c, &f], &[&rb, &rc]);
    exit(&o, 2);
    holds(&err(&o), "mr: seat @2 is not confirmed");
    let o = step(&[&b, &c, &f], &[&rc]);
    exit(&o, 2);
    holds(&err(&o), "mr: seats @0, @2 are not confirmed");
    // A wrong record, or seed B without its passphrase or with another.
    let bad = format!("@0={}", s2_rb_typo());
    let o = step(&[&b, &c, &f], &[&bad, &rf]);
    exit(&o, 1);
    let differ = "mr: seat 0: seed 1 and record 1 give different keys";
    holds(&err(&o), differ);
    let v = clause_verify_args(
        &line,
        &[b.clone(), c.clone(), f.clone()],
        &[rb.clone(), rf.clone()],
    );
    let o = run(&v);
    exit(&o, 1);
    holds(&err(&o), differ);
    let mut v = v;
    v.extend(["--passphrase-stdin".to_owned(), "1".to_owned()]);
    let o = crate::m13a_common::run_with_stdin(&v, "pp-tset\n");
    exit(&o, 1);
    holds(&err(&o), differ);
    // Another seed at the seat this card does not use: refused beside that
    // seat's record; without it nothing here compares the seed, and the
    // policy the step guards is the same, byte for byte.
    let c9 = words('C', 9);
    let o = step(&[&b, &c9, &f], &[&rb, &rc, &rf]);
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: seat 1: seed 2 and record 2 give different keys",
    );
    let o = step(&[&b, &c9, &f], &[&rb, &rf]);
    assert!(through(&o, &[0, 2]), "{}", all(&o));
    let policy = |c: &String| {
        let given = [format!("@0=sc:{COSA_SC0}"), format!("@2=sc:{COSA_SC2}")];
        let seeds = [b.clone(), c.clone(), f.clone()];
        let mut w = fill(
            &span_args(&line, "mr member "),
            &kit_fills(&seeds, &[], &given),
        );
        w.extend(["--passphrase-stdin".to_owned(), "1".to_owned()]);
        let o = crate::m13a_common::run_with_stdin(&w, "pp-test\n");
        exit(&o, 0);
        out(&o)
    };
    assert_eq!(policy(&c9), policy(&c));
    // The step of an addendum over @0 and @3 whose seeds have no passphrase.
    let ap = ap(&np());
    let line = at5_line(&ap, 0, 0);
    let seeds = [b, c, f, words('G', 3)];
    let (kb, kg) = (key('B', 0, 0), key('G', 3, 0));
    let o = run(&clause_verify_args(&line, &seeds, &[kb.clone(), kg]));
    assert!(through(&o, &[0, 3]), "{}", all(&o));
    let o = run(&clause_verify_args(&line, &seeds, &[kb]));
    exit(&o, 2);
    holds(&err(&o), "mr: seat @3 is not confirmed");
}

#[test]
fn b3_at5_unchecked_runs() {
    let (_, cona) = co_pair(true);
    // The kit's device record RB for @0: refused, exit 1, with the `mk encode`
    // that mints its plate; the plate in the record's place: exit 0.
    let (cmd, o) = at5_record_route(&cona, &s2_rb());
    assert_eq!(
        cmd,
        format!(
            "mk encode --xpub {RB_TPUB} --privacy-preserving --origin-path \"m/270028'/1'/0'\" --untied"
        )
    );
    let t = out(&o);
    holds(&t, "policy (for registration on a signer holding seat @2):");
    holds(&t, &format!("policy key @0: {RB_TPUB}"));
    holds(
        &err(&o),
        "seat 0: plate 1 carries no master fingerprint: a signer holding it cannot register this policy; give its seed",
    );
    // Why "never from a new export" (today and after): RB′ in RB's place is
    // refused all the same and its plate is offered for registration, the
    // Critical's reproduction.
    let (cmd, o) = at5_record_route(&cona, &s2_rb_typo());
    assert!(
        cmd.starts_with(&format!("mk encode --xpub {RB_TYPO_TPUB} ")),
        "{cmd}"
    );
    let t = out(&o);
    holds(&t, "policy (for registration on a signer holding seat @2):");
    has_line(&t, &format!("policy key @0: {RB_TYPO_TPUB}"));
}

// ---- step 2: item (4), AT4's kept-record route ---------------------------

/// The anchor of AT5's `mr verify` (item 10 (h), a card without the
/// Fingerprints TLV).
const AT5_VERIFY_ANCHOR: &str = "first run `mr verify ";

/// The arguments of AT5 line `line`'s `mr verify`, with `seeds` and `keys`
/// given as this command's `--seeds` and `--keys`.
pub(crate) fn clause_verify_args(line: &str, seeds: &[String], keys: &[String]) -> Vec<String> {
    let at = line
        .find(AT5_VERIFY_ANCHOR)
        .unwrap_or_else(|| panic!("no `mr verify` step in:\n{line}"));
    let mut w = span_args(&line[at..], "mr verify ");
    w.push("--seeds".to_owned());
    w.extend(seeds.iter().cloned());
    w.push("--keys".to_owned());
    w.extend(keys.iter().cloned());
    w
}

/// AT5 line `line`'s `mr verify` run, as [`clause_verify_args`].
pub(crate) fn clause_verify(line: &str, seeds: &[String], keys: &[String]) -> Output {
    run(&clause_verify_args(line, seeds, keys))
}

/// Alice's seat check of RB at seat @0 and of F2r0 at seat @2 on COnA.
const COSA_SC0: &str = "3872-4e54-8d63-55af-fde5-6d07-49ed-5d67";
const COSA_SC2: &str = "80cc-e57f-b94d-73e8-474b-1506-ebec-c62e";

/// Follows AT4's route at Alice's COnA kit (item 10 (g), a card without
/// the Fingerprints TLV and a kit with no `--seat-check` value): its
/// `mr address` with seeds B, C and F, B's passphrase `pp` by
/// `--passphrase-stdin 1`, "@0=RB", the device record the kit keeps for the
/// seat seed B fills, and the kit's notes value [`COSA_SC2`] for seat @2
/// (seed F's; none for @0). Returns the run's output.
fn kept_record_route(cona: &Made, pp: &str) -> Output {
    let line = at4_line(cona, None);
    let seeds = vec![words('B', 0), words('C', 1), words('F', 2)];
    let keys = vec![format!("@0={}", s2_rb())];
    let mut w = fill(
        &span_args(&line, "mr address "),
        &kit_fills(&seeds, &keys, &[format!("@2=sc:{COSA_SC2}")]),
    );
    w.extend(["--passphrase-stdin".to_owned(), "1".to_owned()]);
    crate::m13a_common::run_with_stdin(&w, &format!("{pp}\n"))
}

/// CO's (and COnA's) address at index 0.
const KEPT_ADDRESS: &str = "address (receive, index 0, shape 0 (id 6cf30ad2)): tb1qw3utdksz3pvczzrl68w3ewkyvx456cn2wqqkwghjzt7ayamqswls8jz9jw";

#[test]
fn b3_at4_kept_record_text() {
    // Spec section 18 item 10 (g): the passphrase words on every card, the
    // no-fingerprints sentence only on COnA.
    for (no_fp, fp) in [(true, "none"), (false, "@0 and @2")] {
        let (base, add) = co_pair(no_fp);
        let line = at4_line(&add, None);
        assert_eq!(line.matches(PP_KIT).count(), 1, "{line}");
        assert_eq!(line.matches(AT4_NOFP).count(), usize::from(no_fp), "{line}");
        lacks(&line, "if it is not among them");
        lacks(&line, "keep none of these with this kit's seeds once");
        lacks(&line, "cannot be given here");
        let want = s2_at4_want(&add, None, &[&base], fp);
        let want = if no_fp {
            want.replacen("; H and T are", &format!("{AT4_NOFP}; H and T are"), 1)
        } else {
            want
        };
        assert_eq!(line, want);
    }
    // Run what you print: the route (as `b3_at4_kept_record_runs`).
    let (_, cona) = co_pair(true);
    let o = kept_record_route(&cona, "pp-test");
    exit(&o, 0);
    has_line(&out(&o), KEPT_ADDRESS);
}

#[test]
fn b3_at4_kept_record_runs() {
    let (_, cona) = co_pair(true);
    let o = kept_record_route(&cona, "pp-test");
    exit(&o, 0);
    has_line(&out(&o), KEPT_ADDRESS);
    // The same run with a wrong passphrase: refused, exit 1, no address ((g):
    // "a seed and a record that give different keys are refused").
    let o = kept_record_route(&cona, "pp-tset");
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: seat 0: seed 1 and record 1 give different keys",
    );
    lacks(&out(&o), "address (");
}

/// Plan row `b3_at4_at5_hot_seat_text`: HNQ1, the hot parent's successor
/// (`alice=creator:B,D`, `bob=heir:D`; set id 289912c39586b56a), whose shape
/// 1 uses the hot seat: AT4's passphrase clause and AT5's clause are printed
/// whole on every line, with or without the hot seat.
#[test]
fn b3_at4_at5_hot_seat_text() {
    let rs = ["alice=creator:B,D", "bob=heir:D"];
    let hnq = s2_hnq(None, &rs);
    let hnq1 = s2_hnq(Some(&hnq), &rs);
    assert_eq!(hnq1.set_id, "289912c39586b56a");
    // AT4: the clause whole on both shapes' lines (a fingerprint card: it goes
    // on to "; H and T are", item 10 (g)).
    let clause4 = "; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds; H and T are";
    for k in [0usize, 1] {
        let line = at4_line(&hnq1, Some(k));
        lacks(&line, "if it is not among them");
        assert_eq!(
            line.matches(&clause4).count(),
            1,
            "AT4 line, shape {k}:\n{line}"
        );
    }
    // AT5: the clause once on each of the four lines (item 10 (h): a
    // fingerprint card's text ends there).
    let clause5 = "leaving `--seeds -` out when no seed is given and `--keys` out when no mk1 plate is given; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds; for another member, ask the creator for its `--epoch` and `--slot`";
    let lines = lines_starting(&hnq1, "to sign for shape");
    assert_eq!(lines.len(), 4, "{lines:?}");
    for k in [0usize, 1] {
        let of_shape: Vec<&String> = lines
            .iter()
            .filter(|l| l.starts_with(&format!("to sign for shape {k} ")))
            .collect();
        assert_eq!(of_shape.len(), 2, "shape {k}: {lines:?}");
        for l in of_shape {
            assert_eq!(l.matches(&clause5).count(), 1, "AT5 line, shape {k}:\n{l}");
            holds(l, clause5);
        }
    }
}

// ---- step 3: item (1), a label's value ties the same chain key -----------

/// Alice's creator-only set CO and its addendum COA (a fingerprint card),
/// after her ms1 plate B is lost: the extra plate XP0 for seat @0 CO prints
/// (and XP0′, the same command with RB′'s xpub) and L, the value on its label
/// (TRACE **Fixtures**).
struct Later {
    co: Made,
    coa: Made,
    xp0: String,
    xp0_typo: String,
    /// `<set id>:@0=sc:<x>`.
    l: String,
}

fn later() -> Later {
    let (co, coa) = co_pair(false);
    assert_eq!(co.set_id, "4664b0fa1c87e012");
    assert_eq!(coa.set_id, "61b2ddb53aceeb7e");
    let cmd = co.mk_line("extra plate for seat @0:");
    let xp0 = plate_of(&cmd);
    let old = xpub_of(&s2_rb());
    assert!(cmd.contains(&old), "{cmd}");
    let xp0_typo = plate_of(&cmd.replace(&old, &xpub_of(&s2_rb_typo())));
    // "extra plate, set 4664b0fa1c87e012, seat @0, seed B, sc:<x>: keep away
    // from seed B".
    let label = co
        .lines()
        .into_iter()
        .find(|l| l.starts_with("extra plate, set 4664b0fa1c87e012, seat @0, seed B, sc:"))
        .unwrap_or_else(|| panic!("no extra plate label in:\n{}", co.stdout));
    let x = label
        .split("sc:")
        .nth(1)
        .and_then(|t| t.split(':').next())
        .expect("the label's value");
    Later {
        co,
        coa,
        xp0,
        xp0_typo,
        l: format!("4664b0fa1c87e012:@0=sc:{x}"),
    }
}

const TIED_LINE: &str = "seat @0: filled by plate 1, tied by `--seat-check`";
/// CO's (and COA's) address at index 0.
const CO_ADDRESS: &str = "address (receive, index 0, shape 0 (id 4d5a219b)): tb1qw3utdksz3pvczzrl68w3ewkyvx456cn2wqqkwghjzt7ayamqswls8jz9jw";

impl Later {
    /// COA's AT4 `mr address` command, taken from COA's stdout and filled
    /// as Alice's kit fills it (KIT_SEEDS her seeds C and F, KIT_PLATES
    /// `plate`, KIT_SEAT_CHECKS `--seat-check <value>`, index 0, the fj1
    /// tip), with `--card <CO>` left in unless `without_card`.
    fn address(&self, plate: &str, value: &str, without_card: bool) -> Output {
        let line = at4_line(&self.coa, None);
        let mut w = span_args(&line, "mr address ");
        if without_card {
            let at = w.iter().position(|x| x == "--card").expect("--card");
            w.drain(at..at + 2);
        }
        let seeds = [words('C', 1), words('F', 2)];
        run(&fill(
            &w,
            &kit_fills(&seeds, &[plate.to_owned()], &[value.to_owned()]),
        ))
    }

    /// `mr member <COA> --network testnet --epoch 0 --slot 0 --seeds "<C>"
    /// "<F>" --keys "<plate>" --seat-check <value> --kits-updated <d> --height
    /// 1000000 --time 1900000000 --card <CO>` (TRACE (b)).
    fn member(&self, plate: &str, value: &str) -> Output {
        Cmd::new("member")
            .card(&self.coa)
            .net()
            .with(&["--epoch", "0", "--slot", "0"])
            .seeds(&[words('C', 1), words('F', 2)])
            .keys(&[plate.to_owned()])
            .checks(&[value.to_owned()])
            .with(&["--kits-updated", &self.coa.digest])
            .tip()
            .flag_card(&self.co)
            .go()
    }

    /// `mr verify <COA> --network testnet --card <CO> --seeds "<C>" "<F>"
    /// --keys "<plate>" --seat-check <value>` (TRACE (c)).
    fn verify(&self, plate: &str, value: &str) -> Output {
        Cmd::new("verify")
            .card(&self.coa)
            .net()
            .flag_card(&self.co)
            .seeds(&[words('C', 1), words('F', 2)])
            .keys(&[plate.to_owned()])
            .checks(&[value.to_owned()])
            .go()
    }
}

#[test]
fn b3_extra_plate_later_card_runs() {
    let f = later();
    // (a) COA's AT4 `mr address` command, the label's value given.
    let o = f.address(&f.xp0, &f.l, false);
    exit(&o, 0);
    has_line(&out(&o), CO_ADDRESS);
    // (b) `mr member`, its output holding the tied line.
    let o = f.member(&f.xp0, &f.l);
    exit(&o, 0);
    holds(&all(&o), TIED_LINE);
    // (c) `mr verify`: the tied line, and "verify: passed" last.
    let o = f.verify(&f.xp0, &f.l);
    exit(&o, 0);
    let t = out(&o);
    holds(&t, TIED_LINE);
    assert_eq!(t.lines().last(), Some("verify: passed"), "{t}");
    // Control (today and after): CO, the card the label names.
    let o = Cmd::new("address")
        .card(&f.co)
        .net()
        .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
        .seeds(&[words('C', 1), words('F', 2)])
        .keys(&[f.xp0.clone()])
        .checks(&[f.l.clone()])
        .tip()
        .go();
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1, "{}", all(&o));
}

/// The first line of stderr that begins "mr: ".
fn first_mr_line(o: &Output) -> String {
    err(o)
        .lines()
        .find(|l| l.starts_with("mr: "))
        .unwrap_or_else(|| panic!("no mr: line in:\n{}", all(o)))
        .to_owned()
}

#[test]
fn b3_extra_plate_later_card_guards() {
    let f = later();
    let key_half = "mr: seat @0: plate 1 has sc:2e73-6b0b-ddb7-805d-df5b-5262-44da-ccec, not `--seat-check` value 1: its key half differs, ";
    let wallet_half = "mr: seat @0: this run's keys give sc:f54f-cd02-39a1-89a0-cb42-583e-3c46-8904, not `--seat-check` value 1: the key half matches, but a key differs at another seat, ";
    let l2b43 = f.l.replace("3c46-8904", "3c46-8905");
    assert_ne!(l2b43, f.l);
    // (d) XP0′ in XP0's place; (e) L ending "-8905"; through `address` (the
    // AT4 command), `member`, and (today and after) `verify`.
    for verb in ["address", "member", "verify"] {
        let go = |p: &str, v: &str| match verb {
            "address" => f.address(p, v, false),
            "member" => f.member(p, v),
            _ => f.verify(p, v),
        };
        let o = go(&f.xp0_typo, &f.l);
        exit(&o, 1);
        let m = first_mr_line(&o);
        assert!(m.starts_with(key_half), "{verb} (d): {m:?}");
        let o = go(&f.xp0, &l2b43);
        exit(&o, 1);
        let m = first_mr_line(&o);
        assert!(m.starts_with(wallet_half), "{verb} (e): {m:?}");
    }
    // (f) (a)'s command without `--card <CO>`: the value names no card
    // given, and the plate names none of COA's wallets (AT10).
    let o = f.address(&f.xp0, &f.l, true);
    exit(&o, 2);
    let e = err(&o);
    let warn = "warning: `--seat-check` value 1 names no card given here, so it checks nothing";
    let refuse = "mr: no plate names this addendum's wallets: the plates were made for the parent card; give the parent card with --card, and with --keys the mk1 plate of each new seat as well, your own new seat's too, and no record of a seat whose plate you give: the older plates name the older card";
    let (w, r) = (
        e.lines().position(|l| l == warn),
        e.lines().position(|l| l == refuse),
    );
    assert!(w.is_some() && r.is_some() && w < r, "(f):\n{e}");
}

/// Plan row `b3_extra_plate_later_card_for_spend_runs`: `member
/// --for-spend`, which runs the same seating, prints the tied line.
#[test]
fn b3_extra_plate_later_card_for_spend_runs() {
    let f = later();
    let o = Cmd::new("member")
        .card(&f.coa)
        .net()
        .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
        .seeds(&[words('C', 1), words('F', 2)])
        .keys(&[f.xp0.clone()])
        .checks(&[f.l.clone()])
        .flag_card(&f.co)
        .tip()
        .go();
    exit(&o, 0);
    let t = all(&o);
    assert!(t.lines().any(|l| l == TIED_LINE), "{t}");
    lacks(&t, "nothing on this card ties this key");
}

/// Plan row `b3_extra_plate_later_card_export_unchanged`: `export` is
/// unchanged by item (1): COA's block still reports the seat untied, CO's
/// (the card the label names) tied.
#[test]
fn b3_extra_plate_later_card_export_unchanged() {
    let f = later();
    let o = Cmd::new("export")
        .card(&f.coa)
        .net()
        .seeds(&[words('C', 1), words('F', 2)])
        .keys(&[f.xp0.clone()])
        .checks(&[f.l.clone()])
        .flag_card(&f.co)
        .tip()
        .go();
    exit(&o, 0);
    let t = out(&o);
    let seat_line_after = |head: &str| -> String {
        let at = t
            .lines()
            .position(|l| l == head)
            .unwrap_or_else(|| panic!("no line {head:?} in:\n{t}"));
        t.lines()
            .skip(at + 1)
            .find(|l| l.starts_with("seat @0:"))
            .unwrap_or_else(|| panic!("no seat @0 line after {head:?} in:\n{t}"))
            .to_owned()
    };
    let one = seat_line_after("card 1: set id 61b2ddb53aceeb7e, card digest f32315b233798bfa");
    assert!(
        one.starts_with("seat @0: filled by plate 1, sc:52b0-203f-98b9-d7d9-3bf5-4c9b-9cfe-9791 (nothing on this card ties this key to this wallet:"),
        "{one}"
    );
    let two = seat_line_after("card 2: set id 4664b0fa1c87e012, card digest e8cfc29bf64e8a62");
    assert_eq!(two, TIED_LINE);
}

// ---- step 4: item (5), upgrade's unsearched funded remedies ---------------

/// U5P, U5S or U5F (TRACE **Fixtures**): `upgrade` of the 3-of-5 with two
/// heirs (seven seats), `--funded-address` at index 0 of the receive chain,
/// and seat @3's key a record from seed 3 with the passphrase "stray" (an
/// export made without the wallet's passphrase) at the seat's path under
/// `paths`; `md1_fps` whether the md1 declares fingerprints, and `own_fp`
/// whether that record carries seed 3's own fingerprint (the key check a
/// fingerprint cannot make).
fn u5(paths: Paths, md1_fps: bool, own_fp: bool) -> Up {
    let mut u = Up::new(THREE_OF_FIVE_HEIRS);
    u.paths = paths;
    u.md1_fps = md1_fps;
    u.witness = W::Funded {
        index: 0,
        change: false,
    };
    let stray = SeedSpec::with_passphrase(3, M13B_TAG, "stray")
        .seed()
        .expect("the stray seed");
    let mut rec = record_of(&stray, &u.path(3).to_string(), u.network);
    if own_fp {
        let own = u.seed(3).master_fingerprint().to_string();
        let (_, rest) = rec.split_once('/').expect("a record");
        rec = format!("[{own}/{rest}");
    }
    u.record_over.insert(3, rec);
    // Seven letters typed at one path (errata E139).
    if u.paths == Paths::Shared {
        u = u.accept_letters();
    }
    u
}

/// U5P: per-seat BIP 48 paths, no md1 fingerprints.
fn u5p() -> Up {
    u5(Paths::PerSeat, false, false)
}

/// U5S: U5P with one shared path.
fn u5s() -> Up {
    u5(Paths::Shared, false, false)
}

/// U5F: U5P with md1 fingerprints, the stray record carrying seed 3's own.
fn u5f() -> Up {
    u5(Paths::PerSeat, true, true)
}

/// The refusal's line, stderr's line that begins "mr: the witness".
fn witness_line(o: &Output) -> String {
    err(o)
        .lines()
        .find(|l| l.starts_with("mr: the witness"))
        .unwrap_or_else(|| panic!("no witness line in:\n{}", all(o)))
        .to_owned()
}

/// The refusal's text up to its remedy, at index `index` of the receive
/// chain, the rule's seating named by `who` for each of the seven seats.
fn witness_lead(index: u32, who: &str) -> String {
    let seating: Vec<String> = (0..7)
        .map(|i| {
            if who == "record" {
                format!("@{i}=record {}", i + 1)
            } else {
                format!("@{i}=the md1 card's xpub")
            }
        })
        .collect();
    format!(
        "mr: the witness (`--funded-address` at index {index} of the receive chain) is not member (0, 0) under the heir's seating rule: witnessed seating not searched (more than 6 seats); the rule's seating {}; the rule's seating derives this address at no index 0 to 999 of either chain, and other seatings of these keys were not searched (more than 6 seats): ",
        seating.join(" ")
    )
}

/// The remedy's tail after the key check's pointer.
const U5_TAIL: &str = "); if they are right, `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)";
const U5_CHECK: &str = " and that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: see \"If a seat's key is in doubt\" in `mr --help`";

#[test]
fn b3_upgrade_funded_unsearched_key_text() {
    let lead = witness_lead(0, "record");
    let plain = format!("{lead}check `--funded-address`, `--index`{U5_CHECK}{U5_TAIL}");
    let bound = format!(
        "{lead}check `--keys`' `@i=` bindings, `--funded-address`, `--index`{U5_CHECK}{U5_TAIL}"
    );
    for (name, u, want) in [
        ("U5P", u5p(), &plain),
        ("U5F", u5f(), &plain),
        ("U5S", u5s(), &bound),
    ] {
        let o = u.run();
        exit(&o, 1);
        assert_eq!(&witness_line(&o), want, "{name}");
    }
}

#[test]
fn b3_upgrade_funded_unsearched_key_runs() {
    // Each leg's control: the same `upgrade` with seed 3's own record at @3,
    // the export the remedy's key check asks for.
    for (name, mut u) in [("U5P", u5p()), ("U5S", u5s()), ("U5F", u5f())] {
        u.record_over.clear();
        let o = u.run();
        assert_eq!(o.status.code(), Some(0), "{name}:\n{}", all(&o));
    }
}

/// Plan row `b3_upgrade_funded_unsearched_md1_keys_text`: every seat's key
/// the md1's own, no key from `--keys`: today's two texts, which say nothing
/// of `--keys`.
#[test]
fn b3_upgrade_funded_unsearched_md1_keys_text() {
    let mut keyed = Up::new(THREE_OF_FIVE_HEIRS).fully_keyed();
    keyed.witness_perm = (0..7).rev().collect();
    keyed.witness = W::Funded {
        index: 5,
        change: false,
    };
    let mut shared = keyed.clone();
    shared.paths = Paths::Shared;
    // Letters typed at one path (errata E139).
    let shared = shared.accept_letters();
    let want = format!(
        "{}check `--funded-address` and `--index`; if they are right, `upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)",
        witness_lead(5, "md1")
    );
    for (name, u) in [("U5K", keyed), ("U5KS", shared)] {
        let o = u.run();
        exit(&o, 1);
        let line = witness_line(&o);
        assert_eq!(line, want, "{name}");
        lacks(&line, "that `--keys` holds");
    }
}

// ---- step 5: item (6), verify's parentage text at the other coin type ----

/// HP's `--network <network>` sitting (`jf8_pr64::sitting_on`) with the hot
/// child's records `records`.
fn hp(
    network: &str,
    fixture: &(Vec<String>, Vec<String>, Vec<String>, u32),
    records: &[String],
) -> Output {
    let (cold, hot, _, i) = fixture;
    sitting_on(network, cold, hot, records, *i, "no", None)
}

/// The network a coin type's records are in the xpub form of.
fn coin_network(coin: u32) -> Network {
    if coin == 0 {
        Network::Main
    } else {
        Network::Testnet
    }
}

/// The hot child's records at `paths`, each in the form of its coin type's
/// network.
fn hot_records_at(i: u32, paths: &[String]) -> Vec<String> {
    let child = child_of(&seed_a(false), i);
    paths
        .iter()
        .map(|p| {
            let coin = if p.split('/').nth(2) == Some("0'") {
                0
            } else {
                1
            };
            record_of(&child, p, coin_network(coin))
        })
        .collect()
}

/// R(c; c1): the records at m/86'/c'/0', m/84'/c'/0', m/49'/c'/0',
/// m/44'/c'/0' and m/270028'/c'/0', in that order, record 1's coin type c1.
fn hot_records(i: u32, c: u32, c1: u32) -> Vec<String> {
    let paths: Vec<String> = [86u32, 84, 49, 44, 270028]
        .iter()
        .enumerate()
        .map(|(k, p)| format!("m/{p}'/{}'/0'", if k == 0 { c1 } else { c }))
        .collect();
    hot_records_at(i, &paths)
}

/// The paths a `--hot-key` line names: "give the hot child's records at
/// <paths> only".
fn named_hot_paths(line: &str) -> Vec<String> {
    line.split("give the hot child's records at ")
        .nth(1)
        .expect("the paths")
        .split(" only")
        .next()
        .expect("the paths")
        .split(", ")
        .map(str::to_owned)
        .collect()
}

/// The backticked spans of `t`, without their backticks.
fn backticked(t: &str) -> Vec<String> {
    t.split('`').skip(1).step_by(2).map(str::to_owned).collect()
}

fn hot_key_line(o: &Output) -> String {
    err(o)
        .lines()
        .find(|l| l.starts_with("mr: `--hot-key` record "))
        .unwrap_or_else(|| panic!("no --hot-key line in:\n{}", all(o)))
        .to_owned()
}

/// `verify`'s text for a record on mainnet where a test network is run (R(1;
/// 0) on testnet) and its twin (R(0; 1) on main).
const HK_ON_MAINNET: &str = "mr: `--hot-key` record 1 is at m/86'/0'/0', a path the record does not use: give the hot child's records at m/86'/1'/0', m/84'/1'/0', m/49'/1'/0', m/44'/1'/0', m/270028'/1'/0' only: m/86'/0'/0' is this record's path on mainnet: export the hot child's records again at the paths this line names for them; if this card is for mainnet instead, export every `--hot-key` record again on mainnet and rerun with `--network main`";
const HK_ON_TEST: &str = "mr: `--hot-key` record 1 is at m/86'/1'/0', a path the record does not use: give the hot child's records at m/86'/0'/0', m/84'/0'/0', m/49'/0'/0', m/44'/0'/0', m/270028'/0'/0' only: m/86'/1'/0' is this record's path on a test network: export the hot child's records again at the paths this line names for them; if this card is for a test network instead, export every `--hot-key` record again on it and rerun with `--network signet`, `--network testnet` or `--network regtest`";

#[test]
fn b3_verify_hot_key_coin_text() {
    let fx = parentage_fixture(false);
    let i = fx.3;
    // HP, `--network testnet`, record 1 on mainnet.
    let o = hp("testnet", &fx, &hot_records(i, 1, 0));
    exit(&o, 2);
    let line = hot_key_line(&o);
    assert_eq!(line, HK_ON_MAINNET);
    lacks(&line, "--height");
    // Its twin: `--network main`, record 1 on a test network.
    let o = hp("main", &fx, &hot_records(i, 0, 1));
    exit(&o, 2);
    let line = hot_key_line(&o);
    assert_eq!(line, HK_ON_TEST);
    lacks(&line, "--height");
}

#[test]
fn b3_verify_hot_key_coin_runs() {
    let fx = parentage_fixture(false);
    let i = fx.3;
    let pass = format!("verify: passed for hot child 24/{i}'s parentage");
    let passes = |o: Output, what: &str| {
        assert_eq!(o.status.code(), Some(0), "{what}:\n{}", all(&o));
        holds(&out(&o), &pass);
    };
    // The first line, `--network testnet` and record 1 on mainnet.
    let line = hot_key_line(&hp("testnet", &fx, &hot_records(i, 1, 0)));
    holds(
        &line,
        "export the hot child's records again at the paths this line names for them",
    );
    // Its first branch: the records exported again at the paths it names.
    let named = named_hot_paths(&line);
    passes(
        hp("testnet", &fx, &hot_records_at(i, &named)),
        "line 1, first branch",
    );
    // Its second branch: every record on mainnet, the printed flag.
    let spans = backticked(
        line.split("if this card is for mainnet instead")
            .nth(1)
            .expect("branch"),
    );
    assert_eq!(spans, ["--hot-key", "--network main"], "{line}");
    let net = spans[1].trim_start_matches("--network ");
    passes(hp(net, &fx, &hot_records(i, 0, 0)), "line 1, second branch");
    // The second line, `--network main` and record 1 on a test network.
    let line = hot_key_line(&hp("main", &fx, &hot_records(i, 0, 1)));
    holds(
        &line,
        "export the hot child's records again at the paths this line names for them",
    );
    let named = named_hot_paths(&line);
    passes(
        hp("main", &fx, &hot_records_at(i, &named)),
        "line 2, first branch",
    );
    // Its second branch: every record on a test network, the printed flag
    // (testnet, the second of the three).
    let spans = backticked(
        line.split("if this card is for a test network instead")
            .nth(1)
            .expect("branch"),
    );
    assert_eq!(
        spans,
        [
            "--hot-key",
            "--network signet",
            "--network testnet",
            "--network regtest"
        ],
        "{line}"
    );
    let net = spans[2].trim_start_matches("--network ");
    passes(hp(net, &fx, &hot_records(i, 1, 1)), "line 2, second branch");
}

// ---- step 6a: item (7) in `create` ----------------------------------------

/// XO (TRACE **Fixtures**): X on signet with the mainnet-form records of @0
/// and @1 at `m/270028'/0'/<i>'` and @2's at `m/270028'/1'/2'`.
fn xo_args() -> Vec<String> {
    let main = s5_x_keys(&s5_coin_paths(0), Network::Main);
    let test = s5_x_keys(&s5_coin_paths(1), Network::Signet);
    let keys = vec![main[0].clone(), main[1].clone(), test[2].clone()];
    s5_x_args(&keys, "signet", &S5_SIGNET_TIP)
}

/// XK (TRACE **Fixtures**): X on signet with @0's record at
/// `m/270028'/0'/0'` (mainnet form) and @1's and @2's at `m/48'/1'/0'/2'`
/// and `m/48'/1'/1'/2'`.
fn xk_args() -> Vec<String> {
    let main_paths: Vec<String> = (0..3).map(|_| "m/270028'/0'/0'".to_owned()).collect();
    let at0 = s5_x_keys(&main_paths, Network::Main);
    let others = s5_x_keys(
        &[
            "m/270028'/1'/0'".to_owned(),
            "m/48'/1'/0'/2'".to_owned(),
            "m/48'/1'/1'/2'".to_owned(),
        ],
        Network::Signet,
    );
    let keys = vec![at0[0].clone(), others[1].clone(), others[2].clone()];
    s5_x_args(&keys, "signet", &S5_SIGNET_TIP)
}

/// Text (a)'s second remedy in its tip form on a test network's run, the
/// mixed-network line's tail (spec §7 `--network` *The tip in a rerun*).
const XO_SEAT: &str = "it is this seat's path on mainnet, while the other keys are on a test network: keep `--network` as it is; or, if this wallet is on mainnet, rerun with `--network main` and a mainnet tip in `--height` and `--time`, and export the other keys again there";

/// The tip text of `create`'s lines that RED rows pin as the "today" form.
const TIP_BELOW_ANCHOR: &str = "mr: tip height 323,000 is below this release's anchor height 840,000, which is impossible for a current tip";

#[test]
fn b3_rerun_tip_create_text() {
    // XO: two seats at mainnet paths beside one at a test path, the odd keys
    // outnumbering the seated one: both remedies, the second with the tip.
    let o = s5_run(&xo_args());
    exit(&o, 2);
    let line = s5_err_line(&o, "mr: seat @0:");
    let want = format!(
        "mr: seat @0: record 1 is at m/270028'/0'/0', not at this seat's path m/270028'/1'/0'; {XO_SEAT}; seat @1: record 2 is at m/270028'/0'/1', not at this seat's path m/270028'/1'/1'; {XO_SEAT}; {S5_POINTER}"
    );
    assert_eq!(line, want);
    // Stderr holds that one line.
    assert_eq!(err(&o).trim_end(), want, "{}", all(&o));
    // XK: one mainnet-path record beside two off every coin path: the first
    // remedy only, with the tip.
    let o = s5_run(&xk_args());
    exit(&o, 2);
    let line = s5_err_line(&o, "mr: seat @0:");
    let want = format!(
        "mr: seat @0: record 1 is at m/270028'/0'/0', not at this seat's path m/270028'/1'/0'; it is this seat's path on mainnet: rerun with `--network main` and a mainnet tip in `--height` and `--time`; seat @1: record 2 is at m/48'/1'/0'/2', not at this seat's path m/270028'/1'/1'; seat @2: record 3 is at m/48'/1'/1'/2', not at this seat's path m/270028'/1'/2'; {S5_POINTER}"
    );
    assert_eq!(line, want);
    assert_eq!(err(&o).trim_end(), want, "{}", all(&o));
}

#[test]
fn b3_rerun_tip_create_runs() {
    // X's set id (TRACE **Fixtures** X).
    const X_ID: &str = "d11092616b86d819";
    let xo = xo_args();
    let o = s5_run(&xo);
    exit(&o, 2);
    let line = s5_err_line(&o, "mr: seat @0:");
    // The second remedy followed: its flag, `--height` and `--time` taken
    // from the printed line, every record exported again on mainnet.
    let spans = s5_spans(&line);
    let at = spans
        .iter()
        .position(|s| s == "--network main")
        .unwrap_or_else(|| panic!("no `--network main` in: {line}"));
    assert_eq!(
        spans.get(at + 1..at + 3),
        Some(&["--height".to_owned(), "--time".to_owned()][..]),
        "the rerun names no tip in: {line}"
    );
    let net = spans[at].trim_start_matches("--network ");
    let tip = [
        spans[at + 1].as_str(),
        "972000",
        spans[at + 2].as_str(),
        "1793000000",
    ];
    let keys = s5_x_keys(&s5_coin_paths(0), Network::Main);
    let o = s5_run(&s5_x_args(&keys, net, &tip));
    exit(&o, 0);
    assert_eq!(s5_set_id(&o, Network::Main), X_ID);
    // Today's rerun, the flag alone with the run's signet tip kept, refuses
    // the tip (XO's flag, and XK's), as before.
    for args in [&xo, &xk_args()] {
        let o = s5_run(&s5_rerun(
            args,
            "--network main",
            &["--height", "323000", "--time", "1793000000"],
        ));
        exit(&o, 2);
        holds(&err(&o), TIP_BELOW_ANCHOR);
    }
}

// ---- step 6b: item (7) in the read verbs ---------------------------------

/// XM (TRACE **Fixtures**): X's command with every record at
/// `m/270028'/0'/<i>'` in the mainnet form, `--network main` and the mainnet
/// tip (set id d11092616b86d819, digest b9879cffd5ae2398).
fn xm() -> Made {
    let keys = s5_x_keys(&s5_coin_paths(0), Network::Main);
    let args = s5_x_args(&keys, "main", &S5_CL_MAIN_TIP);
    let made = made_from(&args, &s5_run(&args));
    assert_eq!(made.set_id, "d11092616b86d819");
    assert_eq!(made.digest, "b9879cffd5ae2398");
    made
}

/// `mr <verb> <XM> --network <network> <extra> --seeds <H's ms1> --keys
/// <his @0 and @2 plates> --seat-check <his two values> <tip>`: Bob's XM
/// kit (seed H, the plates of the "kit mk1 plate for seat @0:" and "@2:"
/// commands, his values from the kit's notes), read as `network` at `tip`.
fn bob_xm(xm: &Made, verb: &str, extra: &[&str], network: &str, tip: &[&str]) -> Output {
    Cmd::new(verb)
        .card(xm)
        .with(&["--network", network])
        .with(extra)
        .seeds(&[ms1(&s5_x_seeds()[1])])
        .keys(&[xm.plate(0), xm.plate(2)])
        .checks(&xm.seat_checks("bob"))
        .with(tip)
        .go()
}

/// CO's "extra plate for seat @`i`:" command with the xpub of `seed` at
/// `m/270028'/0'/<i>'` in the mainnet form and that `--origin-path` (`old` is
/// the xpub the printed command carries).
fn co_main_plate(co: &Made, i: usize, seed: &mr_codec::seeds::Seed, old: String) -> String {
    let cmd = co.mk_line(&format!("extra plate for seat @{i}:"));
    assert!(cmd.contains(&old), "{cmd}");
    let path = format!("m/270028'/0'/{i}'");
    let new = xpub_of(&record_of(seed, &path, Network::Main));
    plate_of(
        &cmd.replace(&old, &new)
            .replace(&format!("m/270028'/1'/{i}'"), &path),
    )
}

/// M0, M1 and XP2 (TRACE **Fixtures**): CO's "extra plate for seat @0:" and
/// "@1:" commands with the xpub of the seat's seed (B with "pp-test"; C) at
/// `m/270028'/0'/<i>'` in the mainnet form and that `--origin-path`, and
/// CO's "extra plate for seat @2:" plate as printed.
fn co_odd(co: &Made) -> [String; 3] {
    [
        co_main_plate(
            co,
            0,
            &crate::root_fixtures::own_seed('B', 0, "pp-test"),
            xpub_of(&s2_rb()),
        ),
        co_main_plate(co, 1, &seed('C', 1), xpub_of(&rec('C', 1, 0))),
        plate_of(&co.mk_line("extra plate for seat @2:")),
    ]
}

/// `mr <verb> <CO> --network <network> <extra> --keys M0 M1 XP2 <tip>` (CO's
/// odd form: no `--seeds`); the fj1 tip when `tip`.
fn co_odd_run(co: &Made, verb: &str, network: &str, extra: &[&str], tip: bool) -> Output {
    let c = Cmd::new(verb)
        .card(co)
        .with(&["--network", network])
        .with(extra)
        .keys(&co_odd(co));
    (if tip { c.tip() } else { c }).go()
}

/// The signet tip as `--height`/`--time` arguments, and the epoch/slot/index
/// arguments of `address` and the epoch/slot arguments of `member`.
const SIGNET_TIP: [&str; 4] = S5_SIGNET_TIP;
const AT_SLOT: [&str; 4] = ["--epoch", "0", "--slot", "0"];
const AT_INDEX: [&str; 6] = ["--epoch", "0", "--slot", "0", "--index", "0"];
const AT_SPEND: [&str; 5] = ["--epoch", "0", "--slot", "0", "--for-spend"];

/// The rerun line (c) of a run that read XM on signet: with and without the
/// tip.
const XM_NOTE_TIP: &str = "warning: these plates are for mainnet; rerun with `--network main` and a mainnet tip in `--height` and `--time`";
const XM_NOTE_BARE: &str = "warning: these plates are for mainnet; rerun with `--network main`";
/// The refusal of `address` and `member` at Bob's XM kit read on signet (the
/// rerun tail dropped), and the head of `member --for-spend`'s.
const XM_REFUSAL: &str = "mr: seat @0, letter A: no seed and no plate given; plate 1 at m/270028'/0'/0' is this seat's path on mainnet (seat @2 (letter I) is missing too; plate 2 at m/270028'/0'/2' is this seat's path on mainnet)";
const XM_REFUSAL_SPEND: &str = "mr: seat @0, letter A: no seed and no plate of this set given (plate 1 at m/270028'/0'/0' is this seat's path on mainnet): ";

/// The mixed-network warning of CO's odd form (M0 M1 XP2 on testnet), with
/// its second remedy in the tip form and the bare form.
const CO_WARN_HEAD: &str = "warning: these plates are for mainnet, while the other keys are on a test network: keep `--network` as it is, and export them again at the seat's path on a test network";
const CO_ALT_TIP: &str = "; or, if this wallet is on mainnet, rerun with `--network main` and a mainnet tip in `--height` and `--time`, and export the other keys again there";
const CO_ALT_BARE: &str = "; or, if this wallet is on mainnet, rerun with `--network main` and export the other keys again there";
const CO_REFUSAL_HEAD: &str = "mr: seat @0, letter B: no seed and no plate given; plate 1 at m/270028'/0'/0' is this seat's path on mainnet, while the other keys are on a test network: keep `--network` as it is, and export this seat's key again at m/270028'/1'/0'";
const CO_REFUSAL_TAIL: &str = " (seat @1 (letter C) is missing too; ";

/// Stderr's whole line `want`, once.
fn err_has_line(o: &Output, want: &str) {
    has_line(&err(o), want);
}

#[test]
fn b3_rerun_tip_read_text() {
    let xm = xm();
    // XM read on signet at the signet tip by mistake: the verbs that take a
    // tip name it in the rerun line (c); the seats' lines drop their tail.
    for (verb, extra, refusal) in [
        ("address", &AT_INDEX[..], XM_REFUSAL),
        ("member", &AT_SLOT[..], XM_REFUSAL),
        ("member", &AT_SPEND[..], XM_REFUSAL_SPEND),
    ] {
        let o = bob_xm(&xm, verb, extra, "signet", &SIGNET_TIP);
        exit(&o, 2);
        let e = err(&o);
        has_line(&e, XM_NOTE_TIP);
        assert!(
            e.lines().any(|l| l.starts_with(refusal)),
            "no refusal {refusal:?} in:\n{e}"
        );
        assert_eq!(e.matches("rerun with").count(), 1, "{verb} {extra:?}:\n{e}");
    }
    // `verify` takes no tip: the bare line.
    let o = bob_xm(&xm, "verify", &[], "signet", &[]);
    err_has_line(&o, XM_NOTE_BARE);
    lacks(&err(&o), "--height");
    // CO's odd form (M0 M1 XP2, testnet, no seeds): the mixed-network
    // warning and each seat's refusal entry carry the second remedy with the
    // tip.
    let (co, _) = co_pair(false);
    for (verb, extra) in [("address", &AT_INDEX[..]), ("member", &AT_SLOT[..])] {
        let o = co_odd_run(&co, verb, "testnet", extra, true);
        exit(&o, 2);
        let e = err(&o);
        has_line(&e, &format!("{CO_WARN_HEAD}{CO_ALT_TIP}"));
        let head = format!("{CO_REFUSAL_HEAD}{CO_ALT_TIP}{CO_REFUSAL_TAIL}");
        assert!(
            e.lines().any(|l| l.starts_with(&head)),
            "no refusal {head:?} in:\n{e}"
        );
        lacks(&e, CO_ALT_BARE);
    }
    // `verify`, which takes no tip: today's two lines.
    let o = co_odd_run(&co, "verify", "testnet", &[], false);
    let e = err(&o);
    has_line(&e, &format!("{CO_WARN_HEAD}{CO_ALT_BARE}"));
    let head = format!("{CO_REFUSAL_HEAD}{CO_ALT_BARE}{CO_REFUSAL_TAIL}");
    assert!(
        e.lines().any(|l| l.starts_with(&head)),
        "no refusal {head:?} in:\n{e}"
    );
    lacks(&e, "--height");
}

/// The tip text `address` and `member` refuse the run's signet tip with on
/// a mainnet rerun.
const TIP_BELOW_ANCHOR_MR: &str = "mr: tip height 323,000 is below this release's anchor height 840,000, which is impossible for a current tip";

#[test]
fn b3_rerun_tip_read_runs() {
    let xm = xm();
    let main_address = "address (receive, index 0, shape 0 (id 0c61afd7)): bc1qsq5x8ryk89pu2flws3zxdad3c6njyw4fczrpmwfqa5ts9gq36v3q767nws";
    for (verb, extra) in [
        ("address", &AT_INDEX[..]),
        ("member", &AT_SLOT[..]),
        ("member", &AT_SPEND[..]),
    ] {
        // The printed rerun: its flag, `--height` and `--time` out of the
        // run's own line, the mainnet tip 972000/1793000000.
        let o = bob_xm(&xm, verb, extra, "signet", &SIGNET_TIP);
        let e = err(&o);
        let line = e
            .lines()
            .find(|l| l.starts_with("warning: these plates are for mainnet; rerun with"))
            .unwrap_or_else(|| panic!("no rerun line in:\n{e}"))
            .to_owned();
        let spans = s5_spans(&line);
        assert_eq!(spans, ["--network main", "--height", "--time"], "{line}");
        let net = spans[0].trim_start_matches("--network ");
        let tip = [spans[1].as_str(), "972000", spans[2].as_str(), "1793000000"];
        let o = bob_xm(&xm, verb, extra, net, &tip);
        exit(&o, 0);
        if verb == "address" {
            has_line(&out(&o), main_address);
        }
        // The old rerun, the flag alone with the signet tip kept: `address`
        // and `member` refuse the tip, `member --for-spend` runs no tip
        // check.
        let o = bob_xm(&xm, verb, extra, "main", &SIGNET_TIP);
        if extra == AT_SPEND {
            exit(&o, 0);
        } else {
            exit(&o, 2);
            holds(&err(&o), TIP_BELOW_ANCHOR_MR);
        }
    }
    // CO's odd form followed with `--network main` and the fj1 tip: refused
    // on the tip.
    let (co, _) = co_pair(false);
    let o = co_odd_run(&co, "address", "main", &AT_INDEX, true);
    exit(&o, 8);
    holds(
        &err(&o),
        "mr: tip height 1,000,000 and time 1,900,000,000 disagree by 1,046 days with this release's anchor (height 840,000, 2024-04-20) extrapolated at 10 minutes per block, more than 180 days",
    );
}

// COIN0 (TRACE **Fixtures**, with plan D1's seeds): `pr54_build::coin0`'s
// card of `wsh(multi(2,@0,@1,@2))`, read with the three
// `SeedSpec::tag(i, m11_common::TAG)` seeds.

fn coin_seeds() -> String {
    let specs: Vec<SeedSpec> = (0..3)
        .map(|i| SeedSpec::tag(i, crate::m11_common::TAG))
        .collect();
    let refs: Vec<&SeedSpec> = specs.iter().collect();
    crate::m11_common::seeds_arg(&refs)
}

fn coin0_card() -> Vec<String> {
    crate::pr54_build::coin0("wsh(multi(2,@0,@1,@2))").0
}

/// `mr <verb> <card> <flags>`.
fn card_run(verb: &str, card: &[String], flags: &[&str]) -> Output {
    crate::m11_common::mr(&crate::m11_common::args(verb, card, flags))
}

/// The coin-type warning of COIN0 read on signet: the bare form and the tip
/// form (§7 `--network` text (d)).
const COIN0_HEAD: &str = "warning: this card's origin paths carry coin type 0' (mainnet), but --network is signet: the card is read on signet, as given; if the wallet is on mainnet, rerun with `--network main`";
const COIN0_TIP: &str = " and a mainnet tip in `--height` and `--time`";

#[test]
fn b3_rerun_tip_coin_warning_text() {
    let card = coin0_card();
    let seeds = coin_seeds();
    let tip_line = format!("{COIN0_HEAD}{COIN0_TIP}");
    // `address`, `member` and `current` at the signet tip: the tip form.
    let runs = [
        (
            "address",
            vec![
                "--network",
                "signet",
                "--epoch",
                "0",
                "--slot",
                "0",
                "--index",
                "0",
                "--seeds",
                &seeds,
            ],
        ),
        (
            "member",
            vec![
                "--network",
                "signet",
                "--epoch",
                "0",
                "--slot",
                "0",
                "--seeds",
                &seeds,
            ],
        ),
        ("current", vec!["--network", "signet", "--lead", "1000"]),
    ];
    for (verb, mut flags) in runs {
        flags.extend(SIGNET_TIP);
        let o = card_run(verb, &card, &flags);
        exit(&o, 0);
        err_has_line(&o, &tip_line);
    }
    // `verify` takes no tip, and `export` (pr54's run: one card, `--epochs
    // 0..0`) names none: the bare warning, none of its stderr naming
    // `--height`.
    let o = card_run("verify", &card, &["--network", "signet", "--seeds", &seeds]);
    err_has_line(&o, COIN0_HEAD);
    lacks(&err(&o), "--height");
    let o = card_run(
        "export",
        &card,
        &["--network", "signet", "--seeds", &seeds, "--epochs", "0..0"],
    );
    exit(&o, 0);
    err_has_line(&o, COIN0_HEAD);
    lacks(&err(&o), "--height");
}

/// `address`, `member` or `current` of COIN0 on `network` at `tip`.
fn coin0_run(verb: &str, network: &str, tip: &[&str; 4]) -> Output {
    let card = coin0_card();
    let seeds = coin_seeds();
    let mut flags: Vec<&str> = vec!["--network", network];
    match verb {
        "address" => flags.extend([
            "--epoch", "0", "--slot", "0", "--index", "0", "--seeds", &seeds,
        ]),
        "member" => flags.extend(["--epoch", "0", "--slot", "0", "--seeds", &seeds]),
        _ => flags.extend(["--lead", "1000"]),
    }
    flags.extend(tip);
    card_run(verb, &card, &flags)
}

#[test]
fn b3_rerun_tip_coin_warning_runs() {
    let main_address = "address (receive, index 0, shape 0 (id 96271673)): bc1qu3w0hrdanfqqxw76fy45rqhhzyp8vnq6uwf8e76hdp088e9lm9dqh6msc5";
    for verb in ["address", "member", "current"] {
        // The printed rerun: its flag, `--height` and `--time` out of the
        // verb's own warning, the mainnet tip 972000/1793000000.
        let o = coin0_run(verb, "signet", &SIGNET_TIP);
        exit(&o, 0);
        let e = err(&o);
        let line = e
            .lines()
            .find(|l| l.starts_with("warning: this card's origin paths carry coin type 0'"))
            .unwrap_or_else(|| panic!("{verb}: no coin-type warning in:\n{e}"))
            .to_owned();
        let spans = s5_spans(&line);
        assert_eq!(
            spans,
            ["--network main", "--height", "--time"],
            "{verb}: {line}"
        );
        let net = spans[0].trim_start_matches("--network ");
        let tip = [spans[1].as_str(), "972000", spans[2].as_str(), "1793000000"];
        let o = coin0_run(verb, net, &tip);
        exit(&o, 0);
        if verb == "address" {
            has_line(&out(&o), main_address);
        }
        // The old rerun, the flag alone with the run's signet tip kept, is
        // refused on the tip.
        let o = coin0_run(verb, "main", &SIGNET_TIP);
        exit(&o, 2);
        holds(&err(&o), TIP_BELOW_ANCHOR_MR);
    }
}

#[test]
fn b3_rerun_tip_test_network_forms_text() {
    use crate::m11_common::{Fx, args};
    use crate::m12_common::MULTI;
    let test_net = "rerun with `--network signet`, `--network testnet` or `--network regtest`";
    // (b): a test network's plates 0 and 1 and the mainnet plate 2 on
    // `--network main` (the second leg of
    // `jf6_m_ab_n1_verify_names_both_remedies_when_the_network_is_in_doubt`):
    // the odd keys outnumber the seated one, so the second remedy is named,
    // in its tip form.
    let fx = Fx::new(MULTI);
    let main = Fx::new(MULTI).network(Network::Main);
    let keys = [fx.plate(0), fx.plate(1), main.plate(2)];
    let mut a = args(
        "address",
        &fx.strings(),
        &[
            "--network",
            "main",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--keys",
        ],
    );
    a.extend(keys);
    a.extend(["--height", "972000", "--time", "1793000000"].map(str::to_owned));
    let o = crate::m11_common::mr(&a);
    exit(&o, 2);
    let want = format!(
        "warning: these plates are for a test network, while the other keys are on mainnet: keep `--network` as it is, and export them again at the seat's path on mainnet; or, if this wallet is on a test network, {test_net} and that network's tip in `--height` and `--time`, and export the other keys again there"
    );
    err_has_line(&o, &want);
    lacks(&err(&o), "`--network regtest` and export");
    // (d): COIN1, a card at coin type 1' (signet, testnet and regtest) read
    // on main, D1's seeds.
    let (strings, _) = crate::pr54_build::coin_card(MULTI, 1, Network::Main);
    let seeds = coin_seeds();
    let flags = |network: &str, tip: [&str; 4]| -> Vec<String> {
        let mut f: Vec<&str> = vec![
            "--network",
            network,
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--seeds",
            &seeds,
        ];
        f.extend(tip);
        f.into_iter().map(str::to_owned).collect()
    };
    let run = |network: &str, tip: [&str; 4]| {
        let f = flags(network, tip);
        let f: Vec<&str> = f.iter().map(String::as_str).collect();
        card_run("address", &strings, &f)
    };
    let o = run("main", ["--height", "972000", "--time", "1793000000"]);
    exit(&o, 0);
    let want = format!(
        "warning: this card's origin paths carry coin type 1' (signet, testnet and regtest), but --network is main: the card is read on main, as given; if the wallet is on signet, testnet or regtest, {test_net} and that network's tip in `--height` and `--time`"
    );
    err_has_line(&o, &want);
    // Run what you print: (d)'s rerun, its flag, `--height` and `--time`
    // out of the printed line, `--network signet` and the signet tip.
    let spans = s5_spans(&want);
    assert_eq!(
        spans,
        [
            "--network signet",
            "--network testnet",
            "--network regtest",
            "--height",
            "--time"
        ],
        "{want}"
    );
    let net = spans[0].trim_start_matches("--network ");
    let o = run(
        net,
        [spans[3].as_str(), "323000", spans[4].as_str(), "1793000000"],
    );
    exit(&o, 0);
    has_line(
        &out(&o),
        "address (receive, index 0, shape 0 (id 693fb757)): tb1qqsvvtxfa9kv62ujghc0ynz0wjheum5y9c7qfw067gm6egdnqp57qd5kx9p",
    );
}

#[test]
fn b3_rerun_tip_bare_verbs_text() {
    // `lost-or-stolen`, which runs no tip check and dates its labels by
    // `--time` alone, and `decode` keep the bare warning (B3-MD1).
    let card = coin0_card();
    let lost = |network: &str| {
        card_run(
            "lost-or-stolen",
            &card,
            &[
                "@0",
                "--held",
                "@1,@2",
                "--network",
                network,
                "--height",
                "323000",
                "--time",
                "1793000000",
            ],
        )
    };
    let o = lost("signet");
    exit(&o, 0);
    err_has_line(&o, COIN0_HEAD);
    lacks(&err(&o), "--height");
    let o2 = card_run("decode", &card, &["--network", "signet"]);
    exit(&o2, 0);
    err_has_line(&o2, COIN0_HEAD);
    lacks(&err(&o2), "--height");
    // Run what you print: `lost-or-stolen`'s rerun, its flag taken from the
    // line, with the run's own tip.
    let line = err(&o)
        .lines()
        .find(|l| *l == COIN0_HEAD)
        .expect("the warning")
        .to_owned();
    let spans = s5_spans(&line);
    assert_eq!(spans, ["--network main"], "{line}");
    let o = lost(spans[0].trim_start_matches("--network "));
    exit(&o, 0);
}

// ---- step 6c: item (7) in export given --height ---------------------------

/// AX (TRACE **Fixtures**, fold r1, B3-MD1 (c)): the "owner-heir" preset on
/// `Network::Main` at the tip (900000, 1749571767); its epoch axis gives the
/// heir's default scan "epochs 0 … 5" (a preset run without `--delta-blocks`
/// makes a card of Δ 52,560 since W-14 stage 2, tag d).
fn ax() -> Made {
    let mut c = crate::m13a_common::Cr::preset("owner-heir");
    c.network = Network::Main;
    c.tip = (900_000, 1_749_571_767);
    let args = c.args();
    let made = made_from(
        &args,
        &crate::m13a_common::run_with_stdin(&args, crate::fj1_common::DEVICE),
    );
    assert_eq!(made.set_id, "e30075647a14e221");
    assert_eq!(made.digest, "2cdc37d35f6b5655");
    made
}

/// The line `export` ends a run that read no key it could seat with.
const NOTHING_TO_EXPORT: &str = "mr: nothing to export: no descriptor of the given cards, their seatings or bundle entries derives from the keys and seeds given (each card's missing seats are named above)";

/// `mr export <AX> --network <network> --keys "<XP0>" "<XP1>" <tail>`.
fn ax_export(ax: &Made, network: &str, tail: &[&str]) -> Output {
    let keys = [
        plate_of(&ax.mk_line("extra plate for seat @0:")),
        plate_of(&ax.mk_line("extra plate for seat @1:")),
    ];
    Cmd::new("export")
        .card(ax)
        .with(&["--network", network])
        .keys(&keys)
        .with(tail)
        .go()
}

#[test]
fn b3_rerun_tip_export_runs() {
    let ax = ax();
    let default_scan = "epochs 0 … 5 (the default scan: e_hi at this tip and horizon); deadlines from height 1,260,000 (estimated between 2031-12-11 and 2032-08-17) to height 1,522,800 (estimated between 2036-09-09 and 2037-11-15)";
    // (i) AX's plates read on signet at the signet tip: `export` names the
    // tip in its rerun.
    let o = ax_export(&ax, "signet", &SIGNET_TIP);
    exit(&o, 2);
    let e = err(&o);
    has_line(&e, XM_NOTE_TIP);
    has_line(&e, NOTHING_TO_EXPORT);
    // The printed rerun: its flag, `--height` and `--time` out of the line,
    // `--network main` and AX's tip.
    let spans = s5_spans(XM_NOTE_TIP);
    let line = e
        .lines()
        .find(|l| l.starts_with("warning: these plates are for mainnet; rerun with"))
        .expect("the rerun line");
    assert_eq!(s5_spans(line), spans, "{line}");
    assert_eq!(spans, ["--network main", "--height", "--time"], "{line}");
    let net = spans[0].trim_start_matches("--network ");
    let o = ax_export(&ax, net, &[&spans[1], "900000", &spans[2], "1749571767"]);
    exit(&o, 0);
    holds(&out(&o), default_scan);
    // The old rerun, the flag alone with the run's signet tip: exit 0, the
    // tip warned about and the default scan ending at that tip's e_hi.
    let o = ax_export(&ax, "main", &SIGNET_TIP);
    exit(&o, 0);
    holds(
        &err(&o),
        "tip height 323,000 is below this release's anchor height 840,000, which is impossible for a current tip",
    );
    holds(
        &out(&o),
        "epochs 0 … 0 (the default scan: e_hi at this tip and horizon); deadlines from height 1,260,000 (estimated between 2043-09-28 and 2045-07-10) to height 1,260,000 (estimated between 2043-09-28 and 2045-07-10)",
    );
    // (ii) The same with `--epochs 0..0` in place of the tip: the bare form,
    // which runs.
    let o = ax_export(&ax, "signet", &["--epochs", "0..0"]);
    exit(&o, 2);
    has_line(&err(&o), XM_NOTE_BARE);
    lacks(&err(&o), "--height");
    let o = ax_export(&ax, "main", &["--epochs", "0..0"]);
    exit(&o, 0);
    holds(
        &out(&o),
        "epochs 0 … 0 (--epochs); deadlines from height 1,260,000 to height 1,260,000",
    );
}

#[test]
fn b3_rerun_tip_export_coin_warning_text() {
    let card = coin0_card();
    let seeds = coin_seeds();
    let tip_line = format!("{COIN0_HEAD}{COIN0_TIP}");
    let export = |tail: &[&str]| {
        let mut f = vec!["--network", "signet", "--seeds", &seeds];
        f.extend(tail);
        card_run("export", &card, &f)
    };
    // (i) Given the tip: the tip form, once, untagged (one card).
    let o = export(&SIGNET_TIP);
    exit(&o, 0);
    err_has_line(&o, &tip_line);
    assert_eq!(err(&o).matches("rerun with").count(), 1, "{}", err(&o));
    // The heir file's line on stdout names `--height` once, today and after.
    assert_eq!(out(&o).matches("--height").count(), 1, "{}", out(&o));
    // Run what you print: (i)'s rerun, its flag, `--height` and `--time`
    // out of the line, `--network main` and the mainnet tip.
    let spans = s5_spans(&tip_line);
    assert_eq!(spans, ["--network main", "--height", "--time"]);
    let line = err(&o)
        .lines()
        .find(|l| l.starts_with("warning: this card's origin paths carry coin type 0'"))
        .expect("the warning")
        .to_owned();
    assert_eq!(s5_spans(&line), spans, "{line}");
    let net = spans[0].trim_start_matches("--network ");
    let rerun = card_run(
        "export",
        &card,
        &[
            "--network",
            net,
            "--seeds",
            &seeds,
            &spans[1],
            "972000",
            &spans[2],
            "1793000000",
        ],
    );
    exit(&rerun, 0);
    holds(&out(&rerun), "network: main, coin type 0");
    lacks(&err(&rerun), "origin paths carry coin type");
    // (ii) Controls, today and after: `--epochs 0..0` in place of the tip,
    // and neither: the bare whole line, no `--height` on stderr.
    for tail in [&["--epochs", "0..0"][..], &[][..]] {
        let o = export(tail);
        exit(&o, 0);
        err_has_line(&o, COIN0_HEAD);
        lacks(&err(&o), "--height");
        assert_eq!(
            out(&o).matches("--height").count(),
            1,
            "{tail:?}: {}",
            out(&o)
        );
    }
}

#[test]
fn b3_rerun_tip_export_mixed_text() {
    let (co, _) = co_pair(false);
    let alt_tip = "rerun with `--network main` and a mainnet tip in `--height` and `--time`, and export the other keys again there";
    let alt_bare = "rerun with `--network main` and export the other keys again there";
    let seven = |o: &Output, want: &str, other: &str| {
        let (e, so) = (err(o), out(o));
        assert_eq!(e.matches(want).count(), 5, "stderr:\n{e}");
        assert_eq!(so.matches(want).count(), 2, "stdout:\n{so}");
        lacks(&all(o), other);
    };
    // (i) CO's odd form given the fj1 tip: the second remedy names the tip,
    // in the warning, the plates' lines and the missing seats' lines.
    let export = |network: &str, keys: &[String], tail: &[&str]| {
        Cmd::new("export")
            .card(&co)
            .with(&["--network", network])
            .keys(keys)
            .with(tail)
            .go()
    };
    let odd = co_odd(&co);
    let o = export(
        "testnet",
        &odd,
        &crate::fj1_common::tip()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    exit(&o, 2);
    assert_eq!(
        err(&o).lines().last(),
        Some(NOTHING_TO_EXPORT),
        "{}",
        err(&o)
    );
    err_has_line(&o, &format!("{CO_WARN_HEAD}{CO_ALT_TIP}"));
    seven(&o, alt_tip, "rerun with `--network main` and export");
    // (ii) Controls, today and after: the same without the tip, and with
    // `--epochs 0..0` (CO has no epoch axis): the 7 bare, no `--height`.
    for tail in [&[][..], &["--epochs", "0..0"][..]] {
        let o = export("testnet", &odd, tail);
        exit(&o, 2);
        seven(&o, alt_bare, "--height");
    }
    // Run what you print: the second remedy followed, every key exported
    // again on mainnet (M2: CO's "extra plate for seat @2:" command with seed
    // F's mainnet xpub at m/270028'/0'/2'), the flag and tip out of the line.
    let line = err(&export(
        "testnet",
        &odd,
        &crate::fj1_common::tip()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    ))
    .lines()
    .find(|l| l.starts_with(CO_WARN_HEAD))
    .expect("the warning")
    .to_owned();
    let spans = s5_spans(&line);
    let at = spans
        .iter()
        .position(|x| x == "--network main")
        .unwrap_or_else(|| panic!("no `--network main` in: {line}"));
    assert_eq!(
        spans.get(at + 1..at + 3),
        Some(&["--height".to_owned(), "--time".to_owned()][..]),
        "{line}"
    );
    let [m0, m1, _] = odd;
    let m2 = co_main_plate(&co, 2, &seed('F', 2), xpub_of(&rec('F', 2, 0)));
    let net = spans[at].trim_start_matches("--network ");
    let o = export(
        net,
        &[m0, m1, m2],
        &[&spans[at + 1], "972000", &spans[at + 2], "1793000000"],
    );
    exit(&o, 0);
    holds(
        &out(&o),
        "member (0, 0) [card e8cfc29b]: chain 0, change chain 1; 2 of @0, @1, @2 any time; shape 0 (id 21689f09)",
    );
}
