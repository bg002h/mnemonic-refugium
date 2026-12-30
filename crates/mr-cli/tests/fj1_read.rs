//! Fold J slice J1's rows: the reading verbs on a chain (`decode`, `verify`, `member`, `address`, `current`, `export`, `child --check`). One `#[test]` per TRACE row of
//! section "Fold J, slice J1" that the plan `design/PLAN_build_fold-j1.md`
//! §4.3 puts in this file, named as the row, written as its §4.1 says.

use crate::fj1_common::*;

use mr_codec::chain_text::{
    AT10, AT13, AT75, at1, at2, at6_handout, at7, at8, at9, at9_dropped, at9_new, at9_not_given,
    at74_gap, at74_overlap, current_later_card, decode_link_addendum, decode_link_successor,
    export_carried, export_live, export_retired, not_linked_first, not_linked_names,
};
use std::process::Output;

/// Seeds of N's three seats.
fn bcf() -> Vec<String> {
    vec![words('B', 0), words('C', 1), words('F', 2)]
}

fn warned(o: &Output, text: &str) {
    exit(o, 0);
    holds(&err(o), &format!("warning: {text}"));
}

#[test]
fn fj1_chain_not_linked_first_card() {
    let n = n();
    let x = x();
    let o = Cmd::new("verify").card(&x).net().flag_card(&n).go();
    exit(&o, 2);
    stderr_is(&o, &[format!("mr: {}", not_linked_first(&x.digest))]);
    let o = Cmd::new("verify").card(&n).net().flag_card(&x).go();
    exit(&o, 2);
    stderr_is(&o, &[format!("mr: {}", not_linked_first(&n.digest))]);
}

#[test]
fn fj1_chain_not_linked_names_set_then_runs() {
    let n = n();
    let a = a(&n);
    let x = x();
    let o = Cmd::new("verify").card(&a).net().flag_card(&x).go();
    exit(&o, 2);
    stderr_is(
        &o,
        &[format!(
            "mr: {}",
            not_linked_names(&a.digest, &format!("set {}", n.set_id))
        )],
    );
    exit(&Cmd::new("verify").card(&a).net().flag_card(&n).go(), 0);
}

#[test]
fn fj1_chain_two_successors_refused() {
    let n = n();
    let s_ = s_(&n);
    let sp = s_prime(&n);
    let text = format!("mr: {}", at7(&n.digest, &s_.digest, &sp.digest));
    let o = Cmd::new("verify")
        .card(&s_)
        .net()
        .flag_card(&n)
        .flag_card(&sp)
        .go();
    exit(&o, 2);
    stderr_is(&o, &[text.clone()]);
    let hand = |verb: &str| {
        let mut c = Cmd::new(verb)
            .card(&s_)
            .net()
            .flag_card(&n)
            .flag_card(&sp)
            .with(&["--epoch", "0", "--slot", "0"]);
        if verb == "address" {
            c = c.with(&["--index", "0"]);
        }
        c.seeds(&[words('B', 0), words('C', 1), words('H', 2)])
            .tip()
            .go()
    };
    for verb in ["address", "member"] {
        let o = hand(verb);
        exit(&o, 2);
        holds(&err(&o), &text);
    }
    let o = Cmd::new("child")
        .with(&["--check", "--network", "testnet"])
        .card(&s_)
        .flag_card(&n)
        .flag_card(&sp)
        .go_stdin("");
    exit(&o, 2);
    holds(&err(&o), &text);
    lacks(&err(&o), "root: type its");
}

#[test]
fn fj1_chain_two_successors_warned_in_recovery_verbs() {
    let n = n();
    let s_ = s_(&n);
    let sp = s_prime(&n);
    let text = at7(&n.digest, &s_.digest, &sp.digest);
    let o = Cmd::new("export")
        .card(&n)
        .net()
        .flag_card(&s_)
        .flag_card(&sp)
        .seeds(&[
            words('B', 0),
            words('C', 1),
            words('F', 2),
            words('H', 2),
            words('J', 2),
        ])
        .tip()
        .go();
    warned(&o, &text);
    in_order_any(
        &out(&o),
        &[
            export_live(&s_.digest, &s_.set_id),
            export_live(&sp.digest, &sp.set_id),
            export_retired(
                &n.digest,
                &n.set_id,
                &[s_.digest.clone(), sp.digest.clone()],
            ),
        ],
    );
    let o = Cmd::new("member")
        .card(&s_)
        .net()
        .flag_card(&n)
        .flag_card(&sp)
        .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
        .seeds(&[words('B', 0), words('C', 1), words('H', 2)])
        .tip()
        .go();
    warned(&o, &text);
    let o = Cmd::new("decode")
        .card(&s_)
        .net()
        .flag_card(&n)
        .flag_card(&sp)
        .go();
    warned(&o, &text);
    let o = Cmd::new("current")
        .card(&s_)
        .net()
        .flag_card(&n)
        .flag_card(&sp)
        .with(&["--lead", "2y"])
        .tip()
        .go();
    warned(&o, &text);
}

/// Each of `wants` is a line of `text`.
fn in_order_any(text: &str, wants: &[String]) {
    for w in wants {
        has_line(text, w);
    }
}

#[test]
fn fj1_chain_forked_chain_reading() {
    let n = n();
    let s_ = s_(&n);
    let sp = s_prime(&n);
    let text = at7(&n.digest, &s_.digest, &sp.digest);
    let o = Cmd::new("decode")
        .card(&n)
        .net()
        .flag_card(&s_)
        .flag_card(&sp)
        .go();
    warned(&o, &text);
    has_line(&out(&o), &at1(16, &s_.set_id));
    // The positional card's own live chain: S′ positional.
    let o = Cmd::new("decode")
        .card(&sp)
        .net()
        .flag_card(&n)
        .flag_card(&s_)
        .go();
    exit(&o, 0);
    let t2 = at7(&n.digest, &s_.digest, &sp.digest);
    let t2b = at7(&n.digest, &sp.digest, &s_.digest);
    assert!(
        err(&o).contains(&format!("warning: {t2}")) || err(&o).contains(&format!("warning: {t2b}")),
        "{}",
        err(&o)
    );
    has_line(&out(&o), &at1(16, &sp.set_id));
}

#[test]
fn fj1_chain_contiguity_gap_refused_then_runs() {
    let n = n();
    let a = a(&n);
    let a2 = a2(&n, &a);
    let o = Cmd::new("verify").card(&a2).net().flag_card(&n).go();
    exit(&o, 2);
    stderr_is(&o, &[format!("mr: {}", at74_gap(3, &a2.digest, 2))]);
    exit(
        &Cmd::new("verify")
            .card(&a2)
            .net()
            .flag_card(&n)
            .flag_card(&a)
            .go(),
        0,
    );
}

#[test]
fn fj1_chain_contiguity_overlap_refused() {
    let n = n();
    let a = a(&n);
    let ax = ax(&n);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .flag_card(&ax)
        .go();
    exit(&o, 2);
    stderr_is(
        &o,
        &[format!(
            "mr: {}",
            at74_overlap(2, &ax.digest, 3, &a.digest, true)
        )],
    );
}

#[test]
fn fj1_chain_contiguity_warned_in_recovery_verbs() {
    let n = n();
    let a = a(&n);
    let a2 = a2(&n, &a);
    let ax = ax(&n);
    let four = |positional: &Made,
                cards: &[&Made],
                text: &str,
                export_seeds: Vec<String>,
                member_seeds: Vec<String>| {
        let with_cards = |mut c: Cmd| {
            for m in cards {
                c = c.flag_card(m);
            }
            c
        };
        let o = with_cards(Cmd::new("export").card(positional).net())
            .seeds(&export_seeds)
            .tip()
            .go();
        warned(&o, text);
        let o = with_cards(Cmd::new("member").card(positional).net())
            .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
            .seeds(&member_seeds)
            .tip()
            .go();
        warned(&o, text);
        warned(
            &with_cards(Cmd::new("decode").card(positional).net()).go(),
            text,
        );
        let o = with_cards(Cmd::new("current").card(positional).net())
            .with(&["--lead", "2y"])
            .tip()
            .go();
        warned(&o, text);
    };
    four(
        &a2,
        &[&n],
        &at74_gap(3, &a2.digest, 2),
        vec![words('B', 0), words('C', 1), words('F', 2), words('G', 3)],
        vec![words('C', 1), words('G', 3)],
    );
    four(
        &a,
        &[&n, &ax],
        &at74_overlap(2, &ax.digest, 3, &a.digest, true),
        vec![words('B', 0), words('C', 1), words('F', 2), words('G', 3)],
        vec![words('B', 0), words('G', 3)],
    );
    // Every card is read: export's stdout names each card's set id.
    let o = Cmd::new("export")
        .card(&a)
        .net()
        .flag_card(&n)
        .flag_card(&ax)
        .seeds(&[words('B', 0), words('C', 1), words('F', 2), words('G', 3)])
        .tip()
        .go();
    for (i, _) in [&a, &n, &ax].iter().enumerate() {
        holds(&out(&o), &format!("card {}: set id", i + 1));
    }
}

#[test]
fn fj1_chain_room_is_the_chains() {
    let n = n();
    let a = a(&n);
    let a2 = a2(&n, &a);
    let o = Cmd::new("decode").card(&n).net().go();
    has_line(&out(&o), &at1(16, &n.set_id));
    let o = Cmd::new("decode").card(&n).net().flag_card(&a).go();
    holds(&out(&o), "15 slots of room are free");
    let o = Cmd::new("decode")
        .card(&n)
        .net()
        .flag_card(&a)
        .flag_card(&a2)
        .go();
    holds(&out(&o), "14 slots of room are free");
}

#[test]
fn fj1_read_room_line_decode_verify() {
    let n = n();
    let want = at1(16, &n.set_id);
    let dline = format!("card digest: {}", n.digest);
    let o = Cmd::new("decode").card(&n).net().go();
    exit(&o, 0);
    assert_eq!(line_after(&out(&o), &dline), want);
    assert_eq!(count_line(&out(&o), &want), 1);
    let o = Cmd::new("verify")
        .card(&n)
        .net()
        .keys(&[n.plate(0), n.plate(1), n.plate(2)])
        .go();
    exit(&o, 0);
    assert_eq!(line_after(&out(&o), &dline), want);
    assert_eq!(count_line(&out(&o), &want), 1);
}

/// N's four hand-out and scan verbs (with seeds) on `m`.
fn four_verbs(m: &Made) -> Vec<(&'static str, Output)> {
    let sd = bcf();
    vec![
        (
            "member",
            Cmd::new("member")
                .card(m)
                .net()
                .with(&["--epoch", "0", "--slot", "0"])
                .seeds(&sd)
                .tip()
                .go(),
        ),
        (
            "address",
            Cmd::new("address")
                .card(m)
                .net()
                .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
                .seeds(&sd)
                .tip()
                .go(),
        ),
        (
            "current",
            Cmd::new("current")
                .card(m)
                .net()
                .with(&["--lead", "2y"])
                .tip()
                .go(),
        ),
        (
            "export",
            Cmd::new("export").card(m).net().seeds(&sd).tip().go(),
        ),
    ]
}

#[test]
fn fj1_read_room_line_handout_stderr() {
    let n = n();
    let want = at1(16, &n.set_id);
    for (verb, o) in four_verbs(&n) {
        exit(&o, 0);
        assert_eq!(
            first_line_but_seed_prints(&o).as_ref(),
            Some(&want),
            "{verb}: stderr's first line but for the seed prints"
        );
        assert_eq!(count_line(&out(&o), &want), 0, "{verb}: not on stdout");
        if verb == "export" {
            assert_eq!(count_line(&out(&o), AT13), 1, "AT13 once");
        }
    }
}

#[test]
fn fj1_read_room_line_addendum() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("decode").card(&a).net().flag_card(&n).go();
    exit(&o, 0);
    has_line(&out(&o), &at2(15, &n.set_id));
}

#[test]
fn fj1_read_no_room_line_at_room_0() {
    let n0 = n_room0();
    let o = Cmd::new("decode").card(&n0).net().go();
    lacks(&all(&o), "may have addenda");
    let o = Cmd::new("verify")
        .card(&n0)
        .net()
        .keys(&[n0.plate(0), n0.plate(1), n0.plate(2)])
        .go();
    lacks(&all(&o), "may have addenda");
    for (verb, o) in four_verbs(&n0) {
        lacks(&all(&o), "may have addenda");
        let _ = verb;
    }
}

#[test]
fn fj1_read_retired_handout_refused_then_runs() {
    let n = n();
    let s_ = s_(&n);
    let keys = [n.plate(0), n.plate(1), n.plate(2)];
    let want = format!("mr: {}", at6_handout(&n.digest, &s_.digest));
    for verb in ["address", "member"] {
        let mut c = Cmd::new(verb)
            .card(&n)
            .net()
            .flag_card(&s_)
            .with(&["--epoch", "0", "--slot", "0"]);
        if verb == "address" {
            c = c.with(&["--index", "0"]);
        }
        let o = c.keys(&keys).tip().go();
        exit(&o, 2);
        has_line(&err(&o), &want);
    }
    // As the text says: `--kits-updated <dS>` and S's values for the plates
    // nothing else ties (J1 plan Q9 = A).
    let o = Cmd::new("address")
        .card(&s_)
        .net()
        .flag_card(&n)
        .with(&[
            "--kits-updated",
            &s_.digest,
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
        ])
        .keys(&[n.plate(0), n.plate(1), s_.plate(2)])
        .checks(&[
            sheet_value(&s_, 0),
            sheet_value(&s_, 1),
            sheet_value(&s_, 2),
        ])
        .tip()
        .go();
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
}

#[test]
fn fj1_read_retired_for_spend_not_refused() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("member")
        .card(&n)
        .net()
        .flag_card(&s_)
        .with(&[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--as",
            "policy",
        ])
        .keys(&[n.plate(0), n.plate(1), n.plate(2)])
        .tip()
        .go();
    exit(&o, 0);
    holds(&out(&o), "policy (");
    // The warning that names the successor; not AT6, which refuses.
    holds(
        &err(&o),
        &format!(
            "warning: card {} is retired: successor {} replaces it. In step (3), ",
            n.digest, s_.digest
        ),
    );
    lacks(&all(&o), "take addresses from the successor");
}

#[test]
fn fj1_decode_link_line_successor() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("decode").card(&s_).net().go();
    exit(&o, 0);
    let t = out(&o);
    let l = line_after(&t, &format!("card digest: {}", s_.digest));
    assert_eq!(l, decode_link_successor(&n.digest, &n.set_id));
    assert_eq!(line_after(&t, &l), at1(16, &s_.set_id));
}

#[test]
fn fj1_decode_link_line_addendum() {
    let n = n();
    let a = a(&n);
    let a2 = a2(&n, &a);
    let o = Cmd::new("decode").card(&a).net().go();
    has_line(&out(&o), &decode_link_addendum(&n.set_id, 2, 2, &[3]));
    let o = Cmd::new("decode").card(&a2).net().go();
    has_line(&out(&o), &decode_link_addendum(&n.set_id, 3, 3, &[]));
}

#[test]
fn fj1_decode_report_carried_and_swept() {
    let n = n();
    let a = a(&n);
    let s_ = s_(&n);
    let sa = sa(&n, &a);
    let (ids_s, ids_sa) = (shape_ids(&s_), shape_ids(&sa));
    let two = |ids: &[String]| vec![at9(0, &ids[0], 0, &n.digest), at8(1, &ids[1], &n.digest)];
    let o = Cmd::new("decode").card(&s_).net().flag_card(&n).go();
    exit(&o, 0);
    in_order(&out(&o), &two(&ids_s));
    let o = Cmd::new("decode")
        .card(&sa)
        .net()
        .flag_card(&n)
        .flag_card(&a)
        .go();
    exit(&o, 0);
    in_order(&out(&o), &two(&ids_sa));
    has_line(&out(&o), &at8(2, &ids_sa[2], &a.digest));
    let o = Cmd::new("decode").card(&sa).net().flag_card(&n).go();
    exit(&o, 0);
    let t = out(&o);
    in_order(&t, &two(&ids_sa));
    has_line(&t, &at9_not_given(2, &ids_sa[2]));
    let report_prefix = format!("shape 2 (id {}): ", ids_sa[2]);
    let for_shape_2: Vec<&str> = t
        .lines()
        .filter(|l| l.starts_with(&report_prefix))
        .collect();
    assert_eq!(
        for_shape_2.len(),
        1,
        "no other line for shape 2: {for_shape_2:?}"
    );
}

#[test]
fn fj1_decode_report_dropped_and_new() {
    let n = n();
    let r2 = r2(&n);
    let (idn, idr) = (shape_ids(&n), shape_ids(&r2));
    let o = Cmd::new("decode").card(&r2).net().flag_card(&n).go();
    exit(&o, 0);
    let t = out(&o);
    has_line(&t, &at9(0, &idn[0], 0, &n.digest));
    has_line(&t, &at9_new(1, &idr[1]));
    has_line(&t, &at9_dropped(1, &idn[1], &n.digest));
}

/// The AT8, AT9 report lines of a `decode` or `create` stdout.
fn report_lines(t: &str) -> Vec<String> {
    t.lines()
        .filter(|l| {
            l.starts_with("shape ")
                && (l.contains(": replaces ")
                    || l.contains(": new on this card")
                    || l.contains(": carried over")
                    || l.contains(": dropped by this card")
                    || l.contains("its chain card was not given"))
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn fj1_decode_kind_from_rounds() {
    let n = n();
    let r = r(&n);
    let r4 = r4(&n);
    let (idn, id4) = (shape_ids(&n), shape_ids(&r4));
    let want = vec![
        at9(0, &idn[0], 0, &n.digest),
        at9(1, &idn[1], 1, &n.digest),
        at9_new(2, &id4[2]),
    ];
    let o = Cmd::new("decode").card(&r4).net().flag_card(&n).go();
    exit(&o, 0);
    let t = out(&o);
    in_order(&t, &want);
    lacks(&t, "carried over");
    lacks(&t, "its chain card was not given");
    for w in &want {
        has_line(&r4.stdout, w);
    }
    // `mr export R4 --card N` with the plates of N and R4.
    let o = Cmd::new("export")
        .card(&r4)
        .net()
        .flag_card(&n)
        .seeds(&[words('B', 0)])
        .keys(&[n.plate(1), n.plate(2), r4.plate(1), r4.plate(2)])
        .tip()
        .go();
    exit(&o, 0);
    let ls = lines(&out(&o));
    let live = ls
        .iter()
        .position(|l| *l == export_live(&r4.digest, &r4.set_id))
        .expect("live line");
    let retired = ls
        .iter()
        .position(|l| *l == export_retired(&n.digest, &n.set_id, &[r4.digest.clone()]))
        .expect("retired line");
    assert!(live < retired);
    lacks(&out(&o), "carried shape:");
    // SC: every seat replaced by its own seed gives R's strings and report.
    let sc = sc(&n, &r);
    let o_sc = Cmd::new("decode").card(&sc).net().flag_card(&n).go();
    let o_r = Cmd::new("decode").card(&r).net().flag_card(&n).go();
    assert_eq!(report_lines(&out(&o_sc)), report_lines(&out(&o_r)));
    // SC2: seed replacements.
    let sc2 = sc2(&n);
    let ids2 = shape_ids(&sc2);
    let want2 = vec![
        at9_new(0, &ids2[0]),
        at9_new(1, &ids2[1]),
        at9_dropped(0, &idn[0], &n.digest),
        at9_dropped(1, &idn[1], &n.digest),
    ];
    let o = Cmd::new("decode").card(&sc2).net().flag_card(&n).go();
    exit(&o, 0);
    in_order(&out(&o), &want2);
    for w in &want2 {
        has_line(&sc2.stdout, w);
    }
}

#[test]
fn fj1_plate_passes_across_chain() {
    let n = n();
    let a = a(&n);
    let run_v = |first: String| {
        Cmd::new("verify")
            .card(&a)
            .net()
            .flag_card(&n)
            .keys(&[first, n.plate(1), n.plate(2), a.plate(3)])
            .go()
    };
    exit(&run_v(n.plate(0)), 0);
    // Z-plate in B-plate's place: the right key on a plate that names a
    // wallet that no card given has.
    let z = z_plate(&n);
    let o = run_v(z);
    exit(&o, 0);
    let z = ties_of(&n1p())[0].clone();
    holds(
        &err(&o),
        &format!(
            "warning: key plate 1 names another wallet ({z}), not one that these keys make. Compare the first two addresses with ones you know before you trust it."
        ),
    );
}

/// Z-plate: `mk encode --xpub <B0r0's xpub> --origin-fingerprint <B's fp>
/// --origin-path "m/270028'/1'/0'" --tie <Z>`, <Z> the tie
/// of `wsh(pk(@0))` (J1 plan review r4 I-4); asserts <Z> differs from N's
/// and A's ties.
fn z_plate(n: &Made) -> String {
    let z1p = n1p();
    let z = ties_of(&z1p)[0].clone();
    let mut all_ties = ties_of(n);
    all_ties.extend(ties_of(&a(n)));
    assert!(!all_ties.contains(&z), "<Z> differs from every tie");
    let cmd = format!(
        "mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/270028'/1'/0'\" --tie {z}",
        xpub_of(&rec('B', 0, 0)),
        fp(&seed('B', 0))
    );
    mk_plate(&cmd, None)
}

#[test]
fn fj1_at10_then_runs() {
    let n = n();
    let a = a(&n);
    let want = format!("mr: {}", AT10);
    let plates = [n.plate(0), n.plate(1), n.plate(2), a.plate(3)];
    // No plate given names A's wallet: seat @3's is untied, or its key a
    // record.
    for keys in [
        vec![n.plate(0), n.plate(1), n.plate(2), untied_of(&a.plate(3))],
        vec![rec('G', 3, 0), n.plate(2), n.plate(1), n.plate(0)],
    ] {
        let o = Cmd::new("verify").card(&a).net().keys(&keys).go();
        exit(&o, 2);
        let mr_lines: Vec<String> = stderr_lines(&o)
            .into_iter()
            .filter(|l| l.starts_with("mr: "))
            .collect();
        assert_eq!(mr_lines, vec![want.clone()], "one line");
    }
    // A's own plate names it: the parent's plate beside it is warned of.
    let o = Cmd::new("verify").card(&a).net().keys(&plates).go();
    exit(&o, 0);
    holds(&err(&o), "warning: key plate 1 names another wallet (");
    exit(
        &Cmd::new("verify")
            .card(&a)
            .net()
            .flag_card(&n)
            .keys(&plates)
            .go(),
        0,
    );
}

#[test]
fn fj1_at10_card_not_parent() {
    let n = n();
    let a = a(&n);
    let r5 = r5(&n);
    let sn = ties_of(&n);
    for t in ties_of(&r5) {
        assert!(t != sn[0] && t != sn[1], "R5's ties differ from N's");
    }
    let keys = [n.plate(2), n.plate(1), n.plate(0), untied_of(&a.plate(3))];
    let want = format!("mr: {}", AT10);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&r5)
        .keys(&keys)
        .go();
    exit(&o, 2);
    let mr_lines: Vec<String> = stderr_lines(&o)
        .into_iter()
        .filter(|l| l.starts_with("mr: "))
        .collect();
    assert_eq!(mr_lines, vec![want]);
    lacks(&err(&o), "the mk1 plates are not bound to this card");
    exit(
        &Cmd::new("verify")
            .card(&a)
            .net()
            .flag_card(&r5)
            .flag_card(&n)
            .keys(&[n.plate(2), n.plate(1), n.plate(0), a.plate(3)])
            .go(),
        0,
    );
    // With G's plate untied nothing names A's wallet: the parent alone does
    // not make A right.
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .keys(&keys)
        .go();
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: key plates of another wallet may be among these: ",
    );
    let s_ = s_(&n);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&s_)
        .keys(&[n.plate(2), n.plate(1), n.plate(0), a.plate(3)])
        .go();
    exit(&o, 0);
    lacks(&all(&o), "made for the parent card");
}

#[test]
fn fj1_second_plate_at_a_seat_is_refused() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("verify")
        .card(&s_)
        .net()
        .flag_card(&n)
        .keys(&[n.plate(0), n.plate(1), s_.plate(2), n.plate(2)])
        .go();
    exit(&o, 0);
    assert!(
        !out(&o)
            .lines()
            .any(|l| l.starts_with("plate 4") && l.contains("set aside")),
        "F's plate is not set aside: {}",
        out(&o)
    );
    // Z-plate given too (after B-plate): no plate is set aside for its tie.
    let z = z_plate(&n);
    let o = Cmd::new("verify")
        .card(&s_)
        .net()
        .flag_card(&n)
        .keys(&[n.plate(0), z, n.plate(1), s_.plate(2), n.plate(2)])
        .go();
    exit(&o, 2);
    holds(
        &err(&o),
        "plate 1 and plate 2 carry the same key: the same key is given twice; drop one",
    );
}

#[test]
fn fj1_child_check_chain_checks_first() {
    let n = n();
    let a = a(&n);
    let a2 = a2(&n, &a);
    let o = Cmd::new("child")
        .with(&["--check", "--network", "testnet"])
        .card(&a2)
        .flag_card(&n)
        .go_stdin("");
    exit(&o, 2);
    holds(&err(&o), &format!("mr: {}", at74_gap(3, &a2.digest, 2)));
    lacks(&all(&o), "root: type its");
    let o = Cmd::new("child")
        .with(&["--network", "testnet"])
        .flag_card(&n)
        .go_stdin("");
    exit(&o, 64);
}

#[test]
fn fj1_verify_at11_shapes() {
    let n = n();
    let o = Cmd::new("verify")
        .card(&n)
        .net()
        .keys(&[n.plate(0), n.plate(1), n.plate(2)])
        .go();
    exit(&o, 0);
    let t = out(&o);
    let before: Vec<&str> = t
        .lines()
        .take_while(|l| !l.starts_with("verify:"))
        .collect();
    let got: Vec<&&str> = before.iter().filter(|l| l.contains("): sits in")).collect();
    let want = [
        mr_codec::chain_text::at11(0, 'B', &[0, 1]),
        mr_codec::chain_text::at11(1, 'C', &[0, 1]),
        mr_codec::chain_text::at11(2, 'F', &[0]),
    ];
    assert_eq!(got.len(), 3, "{t}");
    for (g, w) in got.iter().zip(&want) {
        assert_eq!(**g, w.as_str());
    }
}

#[test]
fn fj1_verify_at11_addendum_parent_seats() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .keys(&[n.plate(0), n.plate(1), n.plate(2), a.plate(3)])
        .go();
    exit(&o, 0);
    let got: Vec<String> = out(&o)
        .lines()
        .filter(|l| l.contains("): sits in"))
        .map(str::to_owned)
        .collect();
    let want = vec![
        mr_codec::chain_text::at11(0, 'B', &[0]),
        mr_codec::chain_text::at11(1, 'C', &[]),
        mr_codec::chain_text::at11(2, 'F', &[]),
        mr_codec::chain_text::at11(3, 'G', &[0]),
    ];
    assert_eq!(got, want);
}

use mr_codec::chain_text::{
    at11, at12_link_addendum, at12_link_successor, at12_replaced, at12_still_live,
    unused_parent_seat,
};

fn b_prime() -> mr_codec::seeds::Seed {
    crate::root_fixtures::own_seed('B', 5, "")
}

#[test]
fn fj1_at11_unused_parent_seat_seed() {
    let n = n();
    let a = a(&n);
    // Carol at her N kit when A reaches her.
    let carol = |seeds: Vec<String>| {
        Cmd::new("verify")
            .card(&a)
            .net()
            .flag_card(&n)
            .seeds(&seeds)
            .keys(&[n.plate(0), n.plate(1), a.plate(3)])
            .go()
    };
    let o = carol(vec![words('F', 2)]);
    exit(&o, 0);
    let t = out(&o);
    let sits: Vec<String> = t
        .lines()
        .filter(|l| l.contains("): sits in"))
        .map(str::to_owned)
        .collect();
    assert_eq!(
        sits,
        vec![
            at11(0, 'B', &[0]),
            at11(1, 'C', &[]),
            at11(2, 'F', &[]),
            at11(3, 'G', &[0])
        ]
    );
    holds(&t, "seat @2: confirmed by the Fingerprints TLV");
    has_line(&t, &unused_parent_seat(1));
    let v = t
        .lines()
        .find(|l| l.starts_with("verify: "))
        .expect("a verify line");
    lacks(v, "@1");
    lacks(v, "@2");
    let o = carol(vec![]);
    exit(&o, 0);
    lacks(&err(&o), "no seed and no plate given");
    assert!(!out(&o).lines().any(|l| l.contains("seat @2 (letter F)")));
    has_line(&out(&o), &unused_parent_seat(2));
    // Alice at AX, whose shape does not use seat @0, B given without its
    // passphrase.
    let ax = ax(&n);
    let bp = b_prime();
    let alice = |seed: String| {
        Cmd::new("verify")
            .card(&ax)
            .net()
            .flag_card(&n)
            .seeds(&[seed])
            .keys(&[n.plate(1), n.plate(2)])
            .go()
    };
    let o = alice(bp.words_text().to_string());
    exit(&o, 1);
    let want = format!(
        "mr: seat @0, letter B: no given seed has its fingerprint; seed 1 has this letter but fp {}, not the card's {}: a wrong seed or a wrong passphrase?",
        fp(&bp),
        fp(&seed('B', 0))
    );
    assert!(
        stderr_lines(&o).iter().any(|l| l.starts_with(&want)),
        "{}",
        err(&o)
    );
    let o = alice(words('B', 0));
    exit(&o, 0);
    has_line(&out(&o), &at11(0, 'B', &[]));
    holds(&out(&o), "seat @0: confirmed by the Fingerprints TLV");
    // With no card given that uses @0.
    let plain = |seed: String, extra: &[String]| {
        Cmd::new("verify")
            .card(&ax)
            .net()
            .seeds(&[seed, words('C', 1), words('F', 2)])
            .with(&[])
            .vals(extra)
            .go()
    };
    for seed_words in [words('B', 0), bp.words_text().to_string()] {
        let o = plain(seed_words, &[]);
        exit(&o, 0);
        has_line(&out(&o), &at11(0, 'B', &[]));
        has_line(&out(&o), &unused_parent_seat(0));
        lacks(&err(&o), "not confirmed");
    }
    let o = Cmd::new("verify")
        .card(&n)
        .net()
        .seeds(&[bp.words_text().to_string()])
        .go();
    exit(&o, 1);
    holds(
        &err(&o),
        "seat @0, letter B: no given seed has its fingerprint",
    );
    // The B run with `--keys "<B0r0>"` added.
    let o = plain(words('B', 0), &s(&["--keys", &rec('B', 0, 0)]));
    exit(&o, 0);
    holds(&out(&o), &at11(0, 'B', &[]));
    assert!(
        out(&o)
            .lines()
            .any(|l| l.starts_with("seat @0: confirmed by"))
    );
    lacks(&out(&o), &unused_parent_seat(0));
    let o = plain(
        bp.words_text().to_string(),
        &s(&["--keys", &rec('B', 0, 0)]),
    );
    exit(&o, 1);
    holds(
        &err(&o),
        "seed 1 and record 1 give different keys: a wrong record, a wrong seed or a wrong passphrase",
    );
}

/// AT4's `mr address` (or `mr member`, `--index` dropped) line of `m`,
/// filled for a kit.
fn at4_run(
    m: &Made,
    member: bool,
    seeds: Vec<String>,
    plates: Vec<String>,
    checks: &[String],
) -> Output {
    let mut w = span_args(&at4_line(m, None), "mr address ");
    if member {
        w[0] = "member".to_owned();
        let at = w.iter().position(|x| x == "--index").expect("--index");
        w.drain(at..=at + 1);
    }
    run(&fill(&w, &kit_fills(&seeds, &plates, checks)))
}

#[test]
fn fj1_x2_unused_parent_seats_need_no_key() {
    let np = np();
    let ap = ap(&np);
    let carol_values = [ap.seat_checks("carol"), np.seat_checks("carol")].concat();
    let ap_carol = ap.seat_checks("carol");
    let o = at4_run(
        &ap,
        false,
        vec![words('F', 2)],
        vec![np.plate(0), np.plate(1), ap.plate(3)],
        &carol_values,
    );
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
    lacks(&err(&o), "is unconfirmed");
    lacks(&all(&o), "nothing on this card ties");
    let addr = address_of(&o);
    let alice_values = [ap.seat_checks("alice"), np.seat_checks("alice")].concat();
    let o = at4_run(
        &ap,
        false,
        vec![words('B', 0)],
        vec![np.plate(1), np.plate(2), ap.plate(3)],
        &alice_values,
    );
    exit(&o, 0);
    assert_eq!(address_of(&o), addr, "Alice's address is Carol's");
    // Carol's run with C's @1 plate and her NP values left out.
    let o = at4_run(
        &ap,
        false,
        vec![words('F', 2)],
        vec![np.plate(0), ap.plate(3)],
        &ap_carol,
    );
    exit(&o, 0);
    assert_eq!(address_of(&o), addr);
    let o = at4_run(
        &ap,
        false,
        vec![],
        vec![np.plate(0), ap.plate(3)],
        &ap_carol,
    );
    exit(&o, 0);
    assert_eq!(address_of(&o), addr);
    // G's @3 plate left out instead.
    let o = at4_run(
        &ap,
        false,
        vec![words('F', 2)],
        vec![np.plate(0), np.plate(1)],
        &carol_values,
    );
    exit(&o, 2);
    holds(&err(&o), "seat @3, letter G: no seed and no plate given");
    // `mr member` in place of `mr address`, `--index 0` left out.
    let o = at4_run(
        &ap,
        true,
        vec![words('F', 2)],
        vec![np.plate(0), np.plate(1), ap.plate(3)],
        &carol_values,
    );
    exit(&o, 0);
    has_line(&out(&o), &unused_parent_seat(1));
    has_line(&out(&o), &unused_parent_seat(2));
    lacks(&all(&o), "nothing on this card ties");
    // A (with the Fingerprints TLV): Alice's AT4 with `--keys <G's @3 plate>` alone.
    let n = n();
    let a = a(&n);
    let alice_a = [a.seat_checks("alice"), n.seat_checks("alice")].concat();
    let full = at4_run(
        &a,
        false,
        vec![words('B', 0)],
        vec![n.plate(1), n.plate(2), a.plate(3)],
        &alice_a,
    );
    exit(&full, 0);
    lacks(&all(&full), "nothing on this card ties");
    let only_g = at4_run(
        &a,
        false,
        vec![words('B', 0)],
        vec![a.plate(3)],
        &a.seat_checks("alice"),
    );
    exit(&only_g, 0);
    assert_eq!(address_of(&only_g), address_of(&full));
    // AX: Carol's AT4 at her AX kit, then Alice's with B′ and with B.
    let ax = ax(&n);
    let carol_ax = [ax.seat_checks("carol"), n.seat_checks("carol")].concat();
    let o = at4_run(
        &ax,
        false,
        vec![words('F', 2)],
        vec![n.plate(0), n.plate(1)],
        &carol_ax,
    );
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
    let carol_addr = address_of(&o);
    let o = at4_run(
        &ax,
        false,
        vec![words('F', 2)],
        vec![n.plate(1)],
        &ax.seat_checks("carol"),
    );
    // Without N's seat @0 N's wallets are not known, and AX's is named by no
    // plate: refused with the note that says which key is missing.
    exit(&o, 1);
    holds(
        &err(&o),
        &format!(
            "note: the wallet that the key plates name was not compared: the key of seat @0 of card {} is missing",
            n.digest
        ),
    );
    let o = at4_run(
        &ax,
        false,
        vec![words('F', 2)],
        vec![untied_of(&n.plate(1))],
        &ax.seat_checks("carol"),
    );
    exit(&o, 0);
    assert_eq!(address_of(&o), carol_addr);
    let alice_ax = ax.seat_checks("alice");
    let bp = b_prime();
    let o = at4_run(
        &ax,
        false,
        vec![bp.words_text().to_string(), words('F', 2)],
        vec![n.plate(1)],
        &alice_ax,
    );
    exit(&o, 1);
    holds(
        &err(&o),
        "seat @0, letter B: no given seed has its fingerprint",
    );
    let o = at4_run(
        &ax,
        false,
        vec![words('B', 0), words('F', 2)],
        vec![n.plate(1)],
        &alice_ax,
    );
    exit(&o, 0);
    assert_eq!(address_of(&o), carol_addr);
    // AT53 at Carol's NP kit when AP reaches her (X-3).
    let o = Cmd::new("verify")
        .card(&ap)
        .flag_card(&np)
        .net()
        .seeds(&[words('F', 2)])
        .keys(&[np.plate(0), np.plate(1), ap.plate(3)])
        .checks(&np.seat_checks("carol"))
        .go();
    exit(&o, 0);
    lacks(&err(&o), "is not confirmed");
    let v = out(&o)
        .lines()
        .find(|l| l.starts_with("verify: "))
        .expect("a verify line")
        .to_owned();
    lacks(&v, "@1");
    lacks(&v, "@2");
    has_line(&out(&o), &at12_still_live(2, 'F', &np.digest, &[0]));
    // AT53 at Bob's NP kit (heir:C; @1 in no shape of AP).
    let o = Cmd::new("verify")
        .card(&ap)
        .flag_card(&np)
        .net()
        .seeds(&[words('C', 1)])
        .keys(&[np.plate(0), np.plate(2), ap.plate(3)])
        .checks(&np.seat_checks("bob"))
        .go();
    exit(&o, 0);
    lacks(&err(&o), "is not confirmed");
    has_line(&out(&o), &at12_still_live(1, 'C', &np.digest, &[0, 1]));
}

#[test]
fn fj1_verify_at11_none_without_keys() {
    let n = n();
    let o = Cmd::new("verify").card(&n).net().go();
    assert!(
        !out(&o)
            .lines()
            .any(|l| l.starts_with("seat @") && l.contains("sits in"))
    );
}

#[test]
fn fj1_verify_at12_link_line_either_order() {
    let n = n();
    let s_ = s_(&n);
    let want = at12_link_successor(&s_.digest, &n.digest);
    for (first, second) in [(&s_, &n), (&n, &s_)] {
        let o = Cmd::new("verify").card(first).net().flag_card(second).go();
        exit(&o, 0);
        assert_eq!(count_line(&out(&o), &want), 1);
        assert_eq!(
            out(&o)
                .lines()
                .filter(|l| l.contains("it belongs to your set"))
                .count(),
            1
        );
    }
}

#[test]
fn fj1_verify_at12_link_line_addendum() {
    let n = n();
    let a = a(&n);
    let sa = sa(&n, &a);
    let want = at12_link_addendum(&a.digest, &n.digest);
    let o = Cmd::new("verify").card(&a).net().flag_card(&n).go();
    exit(&o, 0);
    has_line(&out(&o), &want);
    let o = Cmd::new("verify").card(&a).net().flag_card(&sa).go();
    exit(&o, 0);
    let links: Vec<String> = out(&o)
        .lines()
        .filter(|l| l.contains("it belongs to your set"))
        .map(str::to_owned)
        .collect();
    assert_eq!(links, vec![want]);
    lacks(&out(&o), &sa.digest);
}

#[test]
fn fj1_verify_at12_still_live() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("verify")
        .card(&s_)
        .net()
        .flag_card(&n)
        .seeds(&[words('B', 0)])
        .keys(&[n.plate(1), s_.plate(2)])
        .go();
    exit(&o, 0);
    has_line(&out(&o), &at12_still_live(0, 'B', &s_.digest, &[0, 1]));
}

/// The four AT12 seat lines of `fj1_verify_at12_replaced`.
fn replaced_four(n: &Made, s_: &Made) -> Vec<String> {
    vec![
        at12_still_live(0, 'B', &s_.digest, &[0, 1]),
        at12_still_live(1, 'C', &s_.digest, &[0, 1]),
        at12_still_live(2, 'H', &s_.digest, &[0]),
        at12_replaced(2, 'F', &s_.digest, &n.digest),
    ]
}

fn seat_lines(o: &Output) -> Vec<String> {
    out(o)
        .lines()
        .filter(|l| l.contains("still live on card") || l.contains("replaced on card"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn fj1_verify_at12_replaced() {
    let n = n();
    let s_ = s_(&n);
    let go = |plates: Vec<String>| {
        Cmd::new("verify")
            .card(&s_)
            .net()
            .flag_card(&n)
            .seeds(&[words('F', 2), ms1(&seed('H', 2))])
            .keys(&plates)
            .go()
    };
    // The kept seats' plates were cut before S: alone they name N's wallets
    // only, and `verify` refuses S's; the plate S's sheet prints names it.
    let kept = vec![n.plate(0), n.plate(1)];
    let o = go(kept.clone());
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: key plates of another wallet may be among these: ",
    );
    let o = go([kept, vec![s_.plate(2)]].concat());
    exit(&o, 0);
    assert_eq!(seat_lines(&o), replaced_four(&n, &s_));
}

#[test]
fn fj1_verify_at12_no_seat_lines_without_keys() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("verify").card(&s_).net().flag_card(&n).go();
    exit(&o, 0);
    has_line(&out(&o), &at12_link_successor(&s_.digest, &n.digest));
    lacks(&out(&o), "still live");
    lacks(&out(&o), "replaced on");
}

#[test]
fn fj1_at12_seat_lines_card_order() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .seeds(&[words('F', 2)])
        .keys(&[n.plate(0), n.plate(1), a.plate(3)])
        .go();
    exit(&o, 0);
    let live: Vec<String> = out(&o)
        .lines()
        .filter(|l| l.contains("still live on card"))
        .map(str::to_owned)
        .collect();
    assert_eq!(live[0], at12_still_live(0, 'B', &a.digest, &[0]));
    assert_eq!(live[1], at12_still_live(0, 'B', &n.digest, &[0, 1]));
    let c = live
        .iter()
        .position(|l| *l == at12_still_live(1, 'C', &n.digest, &[0, 1]))
        .expect("@1's line");
    assert!(c > 1);
}

#[test]
fn fj1_at12_replaced_after_still_live() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("verify")
        .card(&n)
        .net()
        .flag_card(&s_)
        .seeds(&[words('F', 2), ms1(&seed('H', 2))])
        .keys(&[n.plate(0), n.plate(1), s_.plate(2)])
        .go();
    exit(&o, 0);
    assert_eq!(seat_lines(&o), replaced_four(&n, &s_));
    let o2 = Cmd::new("verify")
        .card(&s_)
        .net()
        .flag_card(&n)
        .seeds(&[words('F', 2), ms1(&seed('H', 2))])
        .keys(&[n.plate(0), n.plate(1), s_.plate(2)])
        .go();
    assert_eq!(
        seat_lines(&o),
        seat_lines(&o2),
        "the same four lines in the same order"
    );
}

#[test]
fn fj1_at12_replaced_names_a_card_that_uses_the_seat() {
    let n = n();
    let a = a(&n);
    let s_ = s_(&n);
    let sa = sa(&n, &a);
    let want = at12_replaced(2, 'F', &sa.digest, &n.digest);
    let go = |seeds: Vec<String>, keys: Vec<String>, order: [&Made; 2]| {
        Cmd::new("verify")
            .card(&sa)
            .net()
            .flag_card(order[0])
            .flag_card(order[1])
            .seeds(&seeds)
            .keys(&keys)
            .go()
    };
    for order in [[&n, &a], [&a, &n]] {
        // Bob at his N and A kit.
        let o = go(
            vec![words('C', 1)],
            vec![n.plate(0), n.plate(2), a.plate(3), s_.plate(2)],
            order,
        );
        exit(&o, 0);
        let rep: Vec<String> = out(&o)
            .lines()
            .filter(|l| l.contains("replaced on card"))
            .map(str::to_owned)
            .collect();
        assert_eq!(rep, vec![want.clone()]);
        in_order(
            &out(&o),
            &[at12_still_live(2, 'H', &sa.digest, &[0]), want.clone()],
        );
        lacks(&out(&o), &format!("card {}'s funds", a.digest));
        // Carol's form.
        let o = go(
            vec![words('F', 2), ms1(&seed('H', 2))],
            vec![n.plate(0), n.plate(1), a.plate(3), s_.plate(2)],
            order,
        );
        exit(&o, 0);
        let rep: Vec<String> = out(&o)
            .lines()
            .filter(|l| l.contains("replaced on card"))
            .map(str::to_owned)
            .collect();
        assert_eq!(rep, vec![want.clone()]);
        lacks(&out(&o), &format!("card {}'s funds", a.digest));
    }
}

#[test]
fn fj1_at12_replaced_one_line_per_retired_card() {
    let n = n();
    let a = a(&n);
    let r = r_without_a(&n);
    let want = vec![
        at12_replaced(0, 'B', &r.digest, &n.digest),
        at12_replaced(0, 'B', &r.digest, &a.digest),
        at12_still_live(1, 'C', &r.digest, &[0, 1]),
        at12_still_live(2, 'F', &r.digest, &[0]),
    ];
    for order in [[&r, &a], [&a, &r]] {
        let o = Cmd::new("verify")
            .card(&n)
            .net()
            .flag_card(order[0])
            .flag_card(order[1])
            .seeds(&[words('C', 1), words('F', 2)])
            .keys(&[n.plate(0)])
            .go();
        exit(&o, 0);
        assert_eq!(seat_lines(&o), want);
    }
}

/// R, made without A (so A's shape is dropped).
fn r_without_a(n: &Made) -> Made {
    r(n)
}

#[test]
fn fj1_at12_replaced_none_when_no_card_uses_the_seat() {
    let n = n();
    let a = a(&n);
    let s_ = s_(&n);
    let sa = sa(&n, &a);
    let o = Cmd::new("verify")
        .card(&sa)
        .net()
        .flag_card(&a)
        .seeds(&[words('C', 1)])
        .keys(&[n.plate(0), n.plate(2), a.plate(3), s_.plate(2)])
        .go();
    exit(&o, 0);
    lacks(&out(&o), "replaced on card");
    lacks(&out(&o), "seat @2 (letter F)");
    has_line(&out(&o), &at12_still_live(2, 'H', &sa.digest, &[0]));
}

#[test]
fn fj1_export_chain_lines() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("export")
        .card(&s_)
        .net()
        .flag_card(&n)
        .seeds(&[words('B', 0)])
        .keys(&[n.plate(1), s_.plate(2), n.plate(2)])
        .tip()
        .go();
    exit(&o, 0);
    let ids = shape_ids(&s_);
    let ls = lines(&out(&o));
    assert_eq!(
        ls[..3].to_vec(),
        vec![
            export_live(&s_.digest, &s_.set_id),
            export_retired(&n.digest, &n.set_id, &[s_.digest.clone()]),
            export_carried(1, &ids[1], &s_.digest, 1, &n.digest),
        ]
    );
    // Run what you print (whole-diff r1 b1 I-2): on a set with an addendum
    // among the cards given, every spend line ends with `--card <strings>`
    // for each other card of the set given, so it runs as printed; A's line
    // carries N.
    let a_ = a(&n);
    let o = Cmd::new("export")
        .card(&a_)
        .net()
        .flag_card(&n)
        .seeds(&[words('B', 0), words('G', 3)])
        .keys(&[n.plate(1), n.plate(2)])
        .tip()
        .go();
    exit(&o, 0);
    let ls = lines(&out(&o));
    let mut ran = 0;
    for (i, l) in ls.iter().enumerate() {
        if !l.starts_with("spend line of [card ") {
            continue;
        }
        let cmd = crate::seeds_stdin::restore_given(&ls[i + 1], l)
            .replace("EPOCH", "0")
            .replace("SLOT", "0")
            .replace("HEIGHT", &crate::m11_common::TIP.0.to_string())
            .replace("TIME", &crate::m11_common::TIP.1.to_string())
            .replace("GIVEN_SEED_1", &words('B', 0))
            .replace("GIVEN_SEED_2", &words('G', 3));
        let mut w = shell_words(&cmd);
        assert_eq!(w.remove(0), "mr", "{cmd}");
        exit(&run(&w), 0);
        if l.starts_with(&format!("spend line of [card {}", &a_.digest[..8])) {
            holds(&ls[i + 1], &format!("--card \"{}\"", n.value()));
        }
        ran += 1;
    }
    assert!(ran >= 3, "A's line and N's two lines, in:\n{}", out(&o));
}

fn first_call_line(t: &str) -> usize {
    t.lines()
        .position(|l| l.contains("scantxoutset"))
        .expect("a scan call")
}

#[test]
fn fj1_export_at13() {
    let n = n();
    let o = Cmd::new("export").card(&n).net().seeds(&bcf()).tip().go();
    exit(&o, 0);
    let t = out(&o);
    assert_eq!(count_line(&t, AT13), 1);
    let at = t.lines().position(|l| l == AT13).expect("AT13");
    assert!(at < first_call_line(&t));
    let n0 = n_room0();
    let o = Cmd::new("export").card(&n0).net().seeds(&bcf()).tip().go();
    exit(&o, 0);
    assert_eq!(count_line(&out(&o), AT13), 0);
}

#[test]
fn fj1_export_at75_and_inactive() {
    let n = n();
    let s_ = s_(&n);
    let o = Cmd::new("export")
        .card(&s_)
        .net()
        .flag_card(&n)
        .seeds(&[words('B', 0)])
        .keys(&[n.plate(1), s_.plate(2), n.plate(2)])
        .with(&["--history"])
        .tip()
        .go();
    exit(&o, 0);
    let t = out(&o);
    assert_eq!(count_line(&t, AT75), 1);
    assert_eq!(line_after(&t, AT13), AT75, "right after AT13");
    let o2 = Cmd::new("export")
        .card(&n)
        .net()
        .seeds(&bcf())
        .with(&["--history"])
        .tip()
        .go();
    exit(&o2, 0);
    assert_eq!(count_line(&out(&o2), AT75), 0);
    for text in [t, out(&o2)] {
        let calls = crate::m12_common::calls(&text, "importdescriptors");
        assert!(!calls.is_empty());
        for c in calls {
            for e in c.as_array().expect("an array") {
                assert_eq!(e["active"], serde_json::json!(false), "{e}");
            }
        }
    }
}

#[test]
fn fj1_export_watch_runs_without_gate() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("export")
        .card(&a)
        .net()
        .flag_card(&n)
        .seeds(&[words('B', 0)])
        .keys(&[n.plate(1), n.plate(2), a.plate(3)])
        .tip()
        .go();
    exit(&o, 0);
    lacks(&err(&o), "--kits-updated");
}

#[test]
fn fj1_current_later_card_line() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("current")
        .card(&a)
        .net()
        .flag_card(&n)
        .with(&["--lead", "2y"])
        .tip()
        .go();
    exit(&o, 0);
    let ls = stderr_lines(&o);
    assert_eq!(ls[0], at2(15, &n.set_id));
    assert_eq!(ls[1], current_later_card(&a.digest));
}

#[test]
fn fj1_verify_seat_check_in_chain_run() {
    let n = n();
    let s_ = s_(&n);
    let x = x();
    let base = |c: Cmd| {
        c.card(&s_)
            .net()
            .flag_card(&n)
            .seeds(&[words('B', 0)])
            .keys(&[n.plate(1), s_.plate(2), n.plate(2)])
    };
    let v_s1 = sheet_value(&s_, 1);
    let v_n1 = sheet_value(&n, 1);
    let tail = |v: &str| v.split_once(':').expect("an id").1.to_owned();
    // (i) S's value for @1 without its set id: checked against S.
    let o = base(Cmd::new("verify"))
        .with(&["--seat-check", &tail(&v_s1)])
        .go();
    exit(&o, 0);
    // (ii) her N kit's value `<idN>:@1=sc:<y>`: checked against N; one digit changed refuses.
    let o = base(Cmd::new("verify")).with(&["--seat-check", &v_n1]).go();
    exit(&o, 0);
    let last = v_n1.chars().last().expect("a digit");
    let flipped = format!(
        "{}{}",
        &v_n1[..v_n1.len() - 1],
        if last == '0' { '1' } else { '0' }
    );
    let o = base(Cmd::new("verify"))
        .with(&["--seat-check", &flipped])
        .go();
    exit(&o, 1);
    // (iii) a value naming X's set id: a warning, nothing checked.
    let foreign = format!("{}:{}", x.set_id, tail(&v_n1));
    let o = base(Cmd::new("verify"))
        .with(&["--seat-check", &foreign])
        .go();
    exit(&o, 0);
    holds(&err(&o), "names no card given here, so it checks nothing");
    // The same from `member --for-spend`.
    let mem = |value: &str| {
        base(Cmd::new("member"))
            .with(&[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--for-spend",
                "--seat-check",
                value,
            ])
            .tip()
            .go()
    };
    exit(&mem(&tail(&v_s1)), 0);
    exit(&mem(&v_n1), 0);
    exit(&mem(&flipped), 1);
    let o = mem(&foreign);
    exit(&o, 0);
    holds(&err(&o), "names no card given here, so it checks nothing");
    // From `address --kits-updated <dS>` with S's values for the plates
    // nothing else ties (a hand-out refuses an untied plate, §5c; J1 plan Q9 = A).
    let (s1, s2) = (sheet_value(&s_, 1), sheet_value(&s_, 2));
    let addr = |extra: Vec<String>| {
        base(Cmd::new("address"))
            .with(&[
                "--kits-updated",
                &s_.digest,
                "--epoch",
                "0",
                "--slot",
                "0",
                "--index",
                "0",
            ])
            .vals(&extra)
            .tip()
            .go()
    };
    exit(
        &addr(s(&["--seat-check", &tail(&v_s1), "--seat-check", &s2])),
        0,
    );
    exit(
        &addr(s(&[
            "--seat-check",
            &v_n1,
            "--seat-check",
            &s1,
            "--seat-check",
            &s2,
        ])),
        0,
    );
    exit(
        &addr(s(&[
            "--seat-check",
            &flipped,
            "--seat-check",
            &s1,
            "--seat-check",
            &s2,
        ])),
        1,
    );
    let o = addr(s(&[
        "--seat-check",
        &foreign,
        "--seat-check",
        &s1,
        "--seat-check",
        &s2,
    ]));
    exit(&o, 0);
    holds(&err(&o), "names no card given here, so it checks nothing");
    // The no-keys leg (X4; J1 build addendum U6): UK and AK; <u> = `<idUK>:@1=<c>`.
    let uk = uk();
    let ak = create(&a_args(&uk, &[]));
    let o = Cmd::new("verify").card(&uk).net().go();
    exit(&o, 0);
    let t = out(&o);
    let c = t
        .lines()
        .find_map(|l| {
            l.split_once("seat @1 (keyed by the card): ")
                .map(|x| x.1.to_owned())
        })
        .expect("seat @1 (keyed by the card)");
    let id_uk = t
        .lines()
        .find_map(|l| l.strip_prefix("set id: "))
        .expect("a set id")
        .to_owned();
    let u = format!("{id_uk}:@1={c}");
    let o = Cmd::new("verify")
        .card(&ak)
        .net()
        .flag_card(&uk)
        .with(&["--seat-check", &u])
        .go();
    exit(&o, 0);
    let last = u.chars().last().expect("a character");
    let bad = format!(
        "{}{}",
        &u[..u.len() - 1],
        if last == '0' { '1' } else { '0' }
    );
    let o = Cmd::new("verify")
        .card(&ak)
        .net()
        .flag_card(&uk)
        .with(&["--seat-check", &bad])
        .go();
    exit(&o, 1);
    assert!(
        stderr_lines(&o).iter().any(|l| l.starts_with("mr: ")),
        "{}",
        err(&o)
    );
}

#[test]
fn fj1_verify_flag_card() {
    let n = n();
    let s_ = s_(&n);
    exit(&Cmd::new("verify").card(&s_).net().flag_card(&n).go(), 0);
    holds(
        &out(&Cmd::new("verify").with(&["--help"]).go()),
        "--card <mr1>",
    );
}

#[test]
fn fj1_decode_flag_card() {
    let n = n();
    let s_ = s_(&n);
    exit(&Cmd::new("decode").card(&s_).net().flag_card(&n).go(), 0);
    holds(
        &out(&Cmd::new("decode").with(&["--help"]).go()),
        "--card <mr1>",
    );
}

#[test]
fn fj1_member_flags_card_and_kits_updated() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("member")
        .card(&a)
        .net()
        .flag_card(&n)
        .with(&["--kits-updated", &a.digest, "--epoch", "0", "--slot", "0"])
        .seeds(&[words('B', 0), words('G', 3)])
        .tip()
        .go();
    exit(&o, 0);
    let h = out(&Cmd::new("member").with(&["--help"]).go());
    holds(&h, "--card <mr1>");
    holds(&h, "--kits-updated <digest>");
}

#[test]
fn fj1_address_flags_card_and_kits_updated() {
    let n = n();
    let a = a(&n);
    let o = Cmd::new("address")
        .card(&a)
        .net()
        .flag_card(&n)
        .with(&[
            "--kits-updated",
            &a.digest,
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
        ])
        .seeds(&[words('B', 0), words('G', 3)])
        .tip()
        .go();
    exit(&o, 0);
    let h = out(&Cmd::new("address").with(&["--help"]).go());
    holds(&h, "--card <mr1>");
    holds(&h, "--kits-updated <digest>");
}

#[test]
fn fj1_current_flag_card() {
    let n = n();
    let a = a(&n);
    exit(
        &Cmd::new("current")
            .card(&a)
            .net()
            .flag_card(&n)
            .with(&["--lead", "2y"])
            .tip()
            .go(),
        0,
    );
    holds(
        &out(&Cmd::new("current").with(&["--help"]).go()),
        "--card <mr1>",
    );
}

#[test]
fn fj1_child_flag_card() {
    let n = n();
    let a = a(&n);
    let a2 = a2(&n, &a);
    // `child --check --card` reaches the chain checks.
    let o = Cmd::new("child")
        .with(&["--check", "--network", "testnet"])
        .card(&a2)
        .flag_card(&n)
        .go_stdin("");
    exit(&o, 2);
    holds(
        &out(&Cmd::new("child").with(&["--help"]).go()),
        "--card <mr1>",
    );
}

/// `fj1_set_e_hi_export`'s `export` of `m` with `card` and the four seeds.
fn export_with(m: &Made, card: &Made) -> Output {
    Cmd::new("export")
        .card(m)
        .net()
        .flag_card(card)
        .seeds(&[words('B', 0), words('C', 1), words('F', 2), words('G', 3)])
        .tip()
        .go()
}

#[test]
fn fj1_set_e_hi_export() {
    let n = n();
    let nt = nt();
    let aq = aq(&nt);
    let ae = ae(&n);
    let a_on_nt = create(&a_args(&nt, &[]));
    let def = "(the default scan: e_hi at this tip and horizon)";
    // Case 1: a main card of Δ = 1 year and an addendum of Δ = 6 months.
    let o = Cmd::new("export").card(&nt).net().seeds(&bcf()).tip().go();
    exit(&o, 0);
    holds(&out(&o), &format!("epochs 0 … 23 {def}"));
    let o = export_with(&nt, &aq);
    exit(&o, 0);
    assert_eq!(out(&o).matches(&format!("epochs 0 … 46 {def}")).count(), 2);
    lacks(&out(&o), "epochs 0 … 23 ");
    // Case 2: an addendum with an epoch axis on a main card without one.
    let o = export_with(&n, &ae);
    exit(&o, 0);
    holds(&out(&o), "epochs 0 … 0 (this card has no epoch axis)");
    holds(&out(&o), &format!("epochs 0 … 12 {def}"));
    // Case 3: a plain-shape addendum on a horizon card.
    let o = export_with(&nt, &a_on_nt);
    exit(&o, 0);
    holds(&out(&o), &format!("epochs 0 … 23 {def}"));
    holds(&out(&o), "epochs 0 … 0 (this card has no epoch axis)");
}

#[test]
fn fj1_set_e_hi_owner_guardrails() {
    let n = n();
    let nt = nt();
    let aq = aq(&nt);
    let ae = ae(&n);
    let a_on_nt = create(&a_args(&nt, &[]));
    let addr = |m: &Made,
                card: Option<&Made>,
                epoch: &str,
                checks: Vec<String>,
                kits: Option<&str>,
                seeds: Vec<String>| {
        let mut c = Cmd::new("address").card(m).net();
        if let Some(card) = card {
            c = c.flag_card(card);
        }
        if let Some(d) = kits {
            c = c.with(&["--kits-updated", d]);
        }
        c.with(&["--epoch", epoch, "--slot", "0", "--index", "0"])
            .seeds(&seeds)
            .checks(&checks)
            .tip()
            .go()
    };
    let past = |e: u32, h: u32| {
        format!(
            "mr: epoch {e} is beyond the heir's default scan: e_hi = {} at the tip less 180 days (horizon {h} years)",
            e - 1
        )
    };
    // Case 1.
    let o = addr(&nt, None, "24", vec![], None, bcf());
    exit(&o, 8);
    has_line(&err(&o), &past(24, 20));
    let o = addr(&nt, Some(&aq), "24", vec![], None, bcf());
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
    lacks(&err(&o), "beyond the heir's default scan");
    exit(&addr(&nt, Some(&aq), "45", vec![], None, bcf()), 0);
    let o = addr(&nt, Some(&aq), "46", vec![], None, bcf());
    exit(&o, 8);
    has_line(&err(&o), &past(46, 20));
    let o = Cmd::new("current")
        .card(&nt)
        .net()
        .with(&["--lead", "30y"])
        .tip()
        .go();
    exit(&o, 0);
    holds(&out(&o), "shape 0: slot 0: epoch 23");
    holds(
        &out(&o),
        "shape 0: lead 20.6 years: the most the heir's default scan covers",
    );
    let o = Cmd::new("current")
        .card(&nt)
        .net()
        .flag_card(&aq)
        .with(&["--lead", "30y"])
        .tip()
        .go();
    exit(&o, 0);
    holds(&out(&o), "shape 0: slot 0: epoch 34");
    lacks(&out(&o), "the most the heir's default scan covers");
    holds(
        &aq.stdout,
        "horizon: 20 years: the heir's default scan covers epochs 0 … 46",
    );
    // Case 2.
    let o = addr(
        &ae,
        Some(&n),
        "12",
        vec![],
        Some(&ae.digest),
        vec![words('B', 0), words('G', 3)],
    );
    exit(&o, 0);
    let o = addr(
        &ae,
        Some(&n),
        "13",
        vec![],
        Some(&ae.digest),
        vec![words('B', 0), words('G', 3)],
    );
    exit(&o, 8);
    has_line(&err(&o), &past(13, 10));
    let o = addr(&n, Some(&ae), "1", vec![], None, bcf());
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: epoch 1 does not exist: this card has no epoch axis, so only epoch 0 exists (spec §5)",
    );
    // Case 3.
    let o = addr(&nt, Some(&a_on_nt), "24", vec![], None, bcf());
    exit(&o, 8);
    has_line(&err(&o), &past(24, 20));
    let o = addr(
        &a_on_nt,
        Some(&nt),
        "1",
        vec![],
        Some(&a_on_nt.digest),
        vec![words('B', 0), words('G', 3)],
    );
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: epoch 1 does not exist: this card has no epoch axis, so only epoch 0 exists (spec §5)",
    );
}
