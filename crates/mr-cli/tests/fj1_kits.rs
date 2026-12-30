//! Fold J slice J1's rows: kit notes and kit sheets. One `#[test]` per TRACE row of
//! section "Fold J, slice J1" that the plan `design/PLAN_build_fold-j1.md`
//! §4.3 puts in this file, named as the row, written as its §4.1 says.

use crate::fj1_common::*;
use mr_codec::Network;
use std::process::Output;

// ---- The spec's texts, as literals (plan §4.1: every expected text is a
// literal copied from the spec into this file, never a call into
// `mr_codec::chain_text`; whole-diff r1 d I-3). Each is §5d's text with
// the spec's line breaks read as single spaces; AT53 and the check line
// print `--seeds "THEIR_SEEDS"` double-quoted (decision K-D1, spec §7
// *Input and output*), as the plan gives them. ----

/// AT1 (spec §5d *The room signal*).
fn at1(room: u32, set_id: &str) -> String {
    format!(
        "this set may have addenda: {room} slots of room are free; an addendum card, if one exists, names set {set_id}; keep every card of this set together in every kit and give each to `mr` with `--card`"
    )
}

/// AT2 (spec §5d *The room signal*).
fn at2(room: u32, parent_set_id: &str) -> String {
    format!(
        "this set may have more addenda: {room} slots of room are free; an additional addendum card, if one exists, names set {parent_set_id}; keep every card of this set together in every kit and give each to `mr` with `--card`"
    )
}

/// AT10: an addendum's run without the parent card, whose plates name it.
fn at10() -> &'static str {
    mr_codec::chain_text::AT10
}

/// AT11 for an addendum's unused parent seat (spec §5d *Verify's
/// seat-and-shape lines*).
fn at11_no_shape(i: u8, letter: char) -> String {
    format!("seat @{i} (letter {letter}): sits in no shape of this card")
}

/// AT12's link line of a successor (spec §5d).
fn at12_link_successor(newer: &str, older: &str) -> String {
    format!("card {newer} is the successor of card {older}: it belongs to your set")
}

/// AT12's "still live" line (spec §5d); `shapes` is the spec's `<list>`.
fn at12_still_live(i: u8, letter: char, live: &str, shapes: &str) -> String {
    format!("seat @{i} (letter {letter}): still live on card {live}, in {shapes}")
}

/// AT12's "replaced" line (spec §5d).
fn at12_replaced(i: u8, letter: char, live: &str, old: &str) -> String {
    format!(
        "seat @{i} (letter {letter}): replaced on card {live}; your seed still spends card {old}'s funds until they are swept: keep it"
    )
}

/// The per-seat report's line for an addendum's unused parent seat (spec
/// §5d *Its unused parent seats need no key*).
fn unused_parent_seat(i: u8) -> String {
    format!(
        "seat @{i}: in no shape of this card, which needs no key there; check this seat's seed or plate with a card that uses it"
    )
}

/// The warning for a `--seat-check` value naming an addendum's unused
/// parent seat (spec §5d *Its unused parent seats need no key*).
fn seat_check_unused_seat(p: usize, i: u8) -> String {
    format!(
        "`--seat-check` value {p} names seat @{i}, which no shape of this card uses, so it checks nothing"
    )
}

/// The re-mint note's item for the letter of seat @3 (J1 plan Q4; TRACE
/// row `fj1_kit_room_line_at53_at54`).
const REMINT_LETTER_SEAT_3: &str =
    "the letter of seat @3 (`--word1 @<i>=` with word 1 of its seed, or that seed in `--seeds`)";

/// AT53 (spec §5d *Kit notes and pages*).
pub(crate) fn at53(net: &str) -> String {
    format!(
        "When a newer card for this set reaches you: 1. Run `mr verify NEW_CARD --card \
        MR1_CARD --network {net} --seeds - --keys THEIR_KIT_MK1_PLATES \
        THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEEDS), with every mr1 card in this \
        kit as `--card` except one a move \
        marked (its set id and digest lines marked just 'old set <set id>', or the card \
        \"old set <set id>: keep until …\": a set this one replaced) and one marked \
        \"old set …, replaced by D\", on the card or its lines, when card D, the card with \
        that digest, is neither the new card nor given here (an earlier card of a set a move \
        replaced; any other card so marked is this set's, and is given) (one `--card \
        MR1_CARD` each, MR1_CARD one quoted value each, a chunked card's strings together; \
        never an md1 card), THEIR_SEEDS your seeds, each its words or its ms1 plate on one line: those \
        this kit holds and any new seed of yours, or hot child's ms1 plate, that came with \
        the new card, a seed with a passphrase adds `--passphrase-stdin N`, N its position among the \
        seeds typed, and its passphrase on the line after the empty line that ends the seeds, \
        THEIR_KIT_MK1_PLATES this kit's mk1 plates, except those a move marked \
        \"old …: keep until …\" and those kept with a card left out above, and those that \
        came with the new card, your own new seat's too (the older plates name the older \
        card), one quoted value each, and, where the kit sheet that came with the \
        new card gives this kit no `--seat-check` value, the `[fingerprint/path]xpub` \
        record of each of your seats that a shape of the new card uses and whose mk1 plate is not among those, at that seat's path \
        on the new card (the \"seat @<i> (letter <L>): origin path\" line of that kit \
        sheet): your signer's for a seat your seed fills, and the hot device's for the hot \
        seat (one quoted value each), leaving `--keys` out when there is none, and \
        THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give and those \
        the kit sheet that came with the new card gives, each with its flag: it must say \
        the new card belongs to your set, and whether your seat is still live on it. 2. Put \
        it in this kit, and keep this card too: late deposits can still arrive on it. 3. \
        Tell the sender it is in your kit"
    )
}

/// AT53 in a helper's kit, which holds no seed (spec §5d *Kit notes and
/// pages*): without `--seeds "THEIR_SEEDS"` and its "THEIR_SEEDS your seeds,
/// …," clause.
pub(crate) fn at53_helper(net: &str) -> String {
    format!(
        "When a newer card for this set reaches you: 1. Run `mr verify NEW_CARD --card \
        MR1_CARD --network {net} --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS`, with \
        every mr1 card in this kit as `--card` except one a move marked (its set id and \
        digest lines marked just 'old set <set id>', or the card \"old set <set id>: keep \
        until …\": a set this one replaced) and one marked \"old set …, replaced by \
        D\", on the card or its lines, when card D, the card with that digest, is neither \
        the new card nor given here (an earlier card of a set a move replaced; any other \
        card so marked is this set's, and is given) (one `--card MR1_CARD` each, MR1_CARD \
        one quoted value each, a chunked card's strings together; never an md1 card), \
        THEIR_KIT_MK1_PLATES this kit's mk1 plates, except those a move marked \"old …: \
        keep until …\" and those kept with a card left out above, and those that came with \
        the new card, your own new seat's too (the older plates name the older card), one \
        quoted value each, and, where \
        the kit sheet that came with the new card gives this kit no `--seat-check` value, \
        the `[fingerprint/path]xpub` record of each of your seats that a shape of the new \
        card uses and whose mk1 plate is not among those, at that seat's path on the new card (the \"seat @<i> (letter <L>): \
        origin path\" line of that kit sheet): your signer's for a seat your seed fills, \
        and the hot device's for the hot seat (one quoted value each), leaving `--keys` out \
        when there is none, and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this \
        kit's notes give and those the kit sheet that came with the new card gives, each \
        with its flag: it must say the new card belongs to your set, and whether your seat \
        is still live on it. 2. Put it in this kit, and keep this card too: late deposits \
        can still arrive on it. 3. Tell the sender it is in your kit"
    )
}

/// AT54 (spec §5d *Kit notes and pages*).
const AT54: &str = "If a shape shows no funds: it may have been moved to a newer card that still uses your seed. Do not destroy any seed or plate because a balance is zero; ask the card's creator or check the journal";

/// The addendum check line (spec §5d *Kit notes and pages*), `--network
/// testnet`, with no device record.
const CHECK_LINE_AP: &str = "your check: `mr verify MR1_CARD --card CHAIN_CARD --network testnet --seeds \
        - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, \
        THEIR_OWN_SEED), with every \
        other card of this set in this kit as `--card` (one `--card CHAIN_CARD` each), \
        MR1_CARD being this card's strings, CHAIN_CARD another card's strings (one quoted \
        value each; a chunked card's strings together), THEIR_OWN_SEED your seed's words or \
        its ms1 plate, THEIR_KIT_MK1_PLATES this kit's mk1 plates (one quoted value each) \
        and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each \
        with its flag; a seed with a passphrase adds `--passphrase-stdin N`, N its position among \
        the seeds typed, and its passphrase on the line after the empty line that ends the \
        seeds. Give the mk1 plate of each new seat that this card's kit sheet lists as \
        well, your own seat's too, and no record of a seat whose plate you give: the older plates name the older card";

/// The note of `m`'s kit `kit` that begins `prefix`.
fn note_with(m: &Made, kit: &str, prefix: &str) -> Option<String> {
    m.notes(kit).into_iter().find(|l| l.starts_with(prefix))
}

/// `m`'s kit `kit`'s AT53 note's command, filled: NEW_CARD, MR1_CARD (one
/// `--card <value>`), THEIR_SEEDS, THEIR_KIT_MK1_PLATES, THEIR_KIT_SEAT_CHECKS.
pub(crate) fn at53_run(
    m: &Made,
    kit: &str,
    new_card: &Made,
    old: &[&Made],
    seeds: Vec<String>,
    plates: Vec<String>,
    checks: &[String],
) -> Output {
    let line = note_with(m, kit, "When a newer card for this set reaches you:")
        .unwrap_or_else(|| panic!("no AT53 in kit {kit}'s notes"));
    let w = span_args(&line, "mr verify ");
    let fills = vec![
        ("NEW_CARD", new_card.strings.clone()),
        ("MR1_CARD", vec![old[0].value()]),
        ("THEIR_SEEDS", seeds),
        ("THEIR_KIT_MK1_PLATES", plates),
        ("THEIR_KIT_SEAT_CHECKS", check_args(checks)),
    ];
    let mut args = fill(&w, &fills);
    for extra in &old[1..] {
        args.extend(s(&["--card", &extra.value()]));
    }
    run(&args)
}

#[test]
fn fj1_kit_room_line_at53_at54() {
    let n = n();
    let (l1, l53, l54) = (at1(16, &n.set_id), at53("testnet"), AT54.to_owned());
    // The three lines are consecutive notes (whole-diff r1 d I-3).
    for kit in ["alice", "carol"] {
        let notes = n.notes(kit);
        let k = notes
            .iter()
            .position(|l| *l == l1)
            .unwrap_or_else(|| panic!("kit {kit}: no AT1"));
        assert_eq!(notes[k + 1], l53, "kit {kit}: AT53 right after AT1");
        assert_eq!(notes[k + 2], l54, "kit {kit}: AT54 right after AT53");
    }
    let bob = n.notes("bob");
    let k = bob
        .iter()
        .position(|l| *l == l1)
        .unwrap_or_else(|| panic!("bob: no AT1"));
    assert_eq!(bob[k + 1], l54, "Bob's: AT54 right after AT1");
    assert!(
        !bob.iter()
            .any(|l| l.starts_with("When a newer card for this set reaches you:")),
        "no AT53"
    );
    // A's kits: AT2.
    let a = a(&n);
    for kit in ["alice", "bob", "carol", "dan"] {
        assert!(
            a.notes(kit).iter().any(|l| *l == at2(15, &n.set_id)),
            "kit {kit}"
        );
    }
    // J1 plan Q4: the re-mint note names the chain flags.
    let alice = a.notes("alice");
    let one = |needle: &[&str]| alice.iter().any(|l| needle.iter().all(|n| l.contains(n)));
    assert!(one(&[
        &format!(
            "`--addendum-to` with card {}, whose strings this kit keeps",
            n.digest
        ),
        "`--no-other-addenda`",
        REMINT_LETTER_SEAT_3,
    ]));
    for kit in ["alice", "bob", "carol", "dan"] {
        for l in a.notes(kit) {
            for bad in ["`--seat-map", "`--horizon", "no `--horizon`"] {
                assert!(!l.contains(bad), "kit {kit}: {l}");
            }
            for seat in [1, 2] {
                if l.starts_with(&format!("seat @{seat} (")) {
                    let letter = if seat == 1 { 'C' } else { 'F' };
                    assert_eq!(
                        l,
                        format!("seat @{seat} (letter {letter}): origin path m/270028'/1'/{seat}'")
                    );
                }
            }
        }
    }
    // Alice's S notes.
    let s_ = s_(&n);
    let sn = s_.notes("alice");
    assert!(sn.iter().any(|l| {
        l.contains(&format!(
            "`--supersedes` with card {}, whose strings this kit keeps",
            n.digest
        )) && l.contains("`--replace @2`")
            && l.contains("the letter of seat @2 (")
    }));
    for kit in ["alice", "bob", "carol"] {
        for l in s_.notes(kit) {
            for bad in [
                "`--seat-map",
                "`--preset",
                "`--delta-blocks",
                "a card of slot 0 alone",
            ] {
                assert!(!l.contains(bad), "kit {kit}: {l}");
            }
        }
    }
    // Alice's R notes.
    let r = r(&n);
    assert!(r.notes("alice").iter().any(|l| {
        l.contains("`--room 16`")
            && l.contains(&format!(
                "no `--horizon` (the horizon of card {})",
                n.digest
            ))
    }));
    // A's command run twice gives the same strings.
    assert_eq!(create(&a_args(&n, &[])).strings, a.strings);
    // Kept-hot-seat leg (plan review r2 s9-10 I-1; whole-diff r1 d I-3): the
    // card the (b) remedy of `fj1_hot_at84_then_each_remedy` makes (that
    // row's first command with `--hot-child B:24` and `--seeds` dropped).
    // Alice's notes say the re-mint keeps the hot child with no
    // `--hot-child` (AT84 refuses it there), and nothing printed offers it.
    let hn = hn();
    let k1 = crate::root_fixtures::own_seed('K', 1, "");
    let (x0, _, _) = hot_children();
    let mut v = s(&["--supersedes", &hn.value(), "--no-other-addenda"]);
    v.extend(roles(&["alice=creator:B,K", "bob=heir:K"]));
    v.extend(s(&[
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", k1.word1()),
        "--keys",
    ]));
    v.extend([
        key('B', 0, 0),
        key('K', 1, 1),
        format!("@2={}", record_of(&x0, "m/270028'/1'/2'", NET)),
    ]);
    let kept = create(&v);
    assert!(
        kept.notes("alice")
            .iter()
            .any(|l| l.contains("no `--hot-child` (seat @2 keeps its hot child")),
        "Alice's notes: no `--hot-child`, seat @2 keeps its hot child"
    );
    lacks(&kept.stdout, "`--hot-child B:24`");
}

#[test]
fn fj1_kit_at53_runs() {
    let n = n();
    let s_ = s_(&n);
    let carol = n.seat_checks("carol");
    let base = |seeds: Vec<String>| {
        at53_run(
            &n,
            "carol",
            &s_,
            &[&n],
            seeds,
            vec![n.plate(0), n.plate(1)],
            &carol,
        )
    };
    // Her N plates name N's wallets alone, and no plate S's: refused, though
    // she holds S's new seed. A plate that names S's is given beside them.
    let both = || vec![words('F', 2), ms1(&seed('H', 2))];
    let o = base(both());
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: key plates of another wallet may be among these: ",
    );
    let o = at53_run(
        &n,
        "carol",
        &s_,
        &[&n],
        both(),
        vec![n.plate(0), n.plate(1), s_.plate(2)],
        &carol,
    );
    exit(&o, 0);
    let t = out(&o);
    holds(&t, &at12_link_successor(&s_.digest, &n.digest));
    assert_eq!(
        seat_lines(&t),
        vec![
            at12_still_live(0, 'B', &s_.digest, "shapes 0 and 1"),
            at12_still_live(1, 'C', &s_.digest, "shapes 0 and 1"),
            at12_still_live(2, 'H', &s_.digest, "shape 0"),
            at12_replaced(2, 'F', &s_.digest, &n.digest),
        ]
    );
    let o = base(vec![words('F', 2)]);
    exit(&o, 2);
    holds(&err(&o), "seat @2, letter H: no seed and no plate given");
    // Each of her values is checked against N.
    let o = base(vec![words('F', 2), ms1(&seed('H', 2))]);
    lacks(&err(&o), "names no card given");
    {
        let v = &carol[0];
        let last = v.chars().last().expect("a digit");
        let bad = format!(
            "{}{}",
            &v[..v.len() - 1],
            if last == '0' { '1' } else { '0' }
        );
        let mut changed = carol.clone();
        changed[0] = bad;
        let o = at53_run(
            &n,
            "carol",
            &s_,
            &[&n],
            vec![words('F', 2), ms1(&seed('H', 2))],
            vec![n.plate(0), n.plate(1)],
            &changed,
        );
        exit(&o, 1);
        holds(&err(&o), "not `--seat-check` value 1");
    }
    // The addendum case.
    let a = a(&n);
    let o = at53_run(
        &n,
        "carol",
        &a,
        &[&n],
        vec![words('F', 2)],
        vec![n.plate(0), n.plate(1), a.plate(3)],
        &carol,
    );
    exit(&o, 0);
    let o = at53_run(
        &n,
        "carol",
        &a,
        &[&n],
        vec![words('F', 2)],
        vec![n.plate(0), n.plate(1)],
        &carol,
    );
    exit(&o, 2);
    holds(&err(&o), "seat @3, letter G: no seed and no plate given");
}

/// The AT12 seat lines of `t`.
fn seat_lines(t: &str) -> Vec<String> {
    t.lines()
        .filter(|l| l.contains("still live on card") || l.contains("replaced on card"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn fj1_kit_addendum_check_line_names_parent() {
    let np = np();
    let ap = ap(&np);
    let want = CHECK_LINE_AP.to_owned();
    for kit in ["carol", "dan"] {
        let lines: Vec<String> = ap
            .notes(kit)
            .into_iter()
            .filter(|l| l.starts_with("your check: `mr verify"))
            .collect();
        assert_eq!(lines, vec![want.clone()], "kit {kit}");
    }
    let carol_ap = ap.notes("carol");
    assert!(
        carol_ap
            .iter()
            .any(|l| l == mr_codec::kits::NOFP_LETTER_NOTE)
    );
    assert!(
        !carol_ap
            .iter()
            .any(|l| l == mr_codec::kits::PASSPHRASE_TEST_NOTE)
    );
    assert!(
        !carol_ap
            .iter()
            .any(|l| l.starts_with("your own seat is confirmed only by your device record"))
    );
    let fp_ = seed('F', 2);
    let _ = fp_;
    let carol_values = [ap.seat_checks("carol"), np.seat_checks("carol")].concat();
    let line = note_with(&ap, "carol", "your check: `mr verify").expect("the check line");
    let w = span_args(&line, "mr verify ");
    let go = |seeds: Vec<String>,
              plates: Vec<String>,
              checks: &[String],
              extra_card: bool,
              extra_keys: &[String]| {
        let fills = vec![
            ("MR1_CARD", ap.strings.clone()),
            ("CHAIN_CARD", vec![np.value()]),
            ("THEIR_OWN_SEED", seeds),
            (
                "THEIR_KIT_MK1_PLATES",
                [plates, extra_keys.to_vec()].concat(),
            ),
            ("THEIR_KIT_SEAT_CHECKS", check_args(checks)),
        ];
        let mut a = fill(&w, &fills);
        if !extra_card {
            let at = a.iter().position(|x| x == "--card").expect("--card");
            a.drain(at..=at + 1);
        }
        run(&a)
    };
    let plates = vec![np.plate(0), np.plate(1), ap.plate(3)];
    let o = go(
        vec![words('F', 2)],
        plates.clone(),
        &carol_values,
        true,
        &[],
    );
    exit(&o, 0);
    let t = out(&o);
    assert_eq!(
        t.lines().find(|l| l.starts_with("verify: ")),
        Some("verify: passed")
    );
    holds(&t, &at11_no_shape(2, 'F'));
    // Her values for the parent card compared both seats with that card.
    for i in [1, 2] {
        has_line(
            &t,
            &format!("seat @{i}: in no shape of this card, which needs no key there"),
        );
        lacks(&t, &unused_parent_seat(i));
    }
    holds(&t, &at12_still_live(2, 'F', &np.digest, "shape 0"));
    // F′ in place of F.
    let fprime = crate::root_fixtures::own_seed('F', 5, "");
    let o = go(
        vec![fprime.words_text().to_string()],
        plates.clone(),
        &carol_values,
        true,
        &[],
    );
    exit(&o, 1);
    holds(&err(&o), "a wrong seed or passphrase there");
    // Her record at m/270028'/1'/2' added to `--keys`.
    let o = go(
        vec![words('F', 2)],
        plates.clone(),
        &carol_values,
        true,
        &[rec('F', 2, 0)],
    );
    exit(&o, 0);
    assert!(
        out(&o)
            .lines()
            .any(|l| l.starts_with("seat @2: confirmed by")),
        "{}",
        out(&o)
    );
    // A `--seat-check` value naming seat @2.
    let ap0 = ap
        .seat_checks("carol")
        .into_iter()
        .find(|v| v.contains(":@0="))
        .expect("@0's value");
    let x = ap0.split_once("sc:").expect("sc:").1.to_owned();
    let extra = format!("{}:@2=sc:{x}", ap.set_id);
    let mut with_extra = carol_values.clone();
    with_extra.push(extra);
    let o = go(vec![words('F', 2)], plates.clone(), &with_extra, true, &[]);
    exit(&o, 0);
    holds(&err(&o), &seat_check_unused_seat(with_extra.len(), 2));
    // Today's line, without `--card <NP>`: AT10 where no plate names AP's
    // wallet.
    let kept = vec![np.plate(0), np.plate(1), untied_of(&ap.plate(3))];
    let o = go(vec![words('F', 2)], kept, &carol_values, false, &[]);
    exit(&o, 2);
    holds(&err(&o), at10());
    let o = go(
        vec![words('F', 2)],
        vec![ap.plate(3)],
        &ap.seat_checks("carol"),
        false,
        &[],
    );
    exit(&o, 2);
    holds(&err(&o), "seat @0, letter B: no seed and no plate given");
    assert!(!stderr_lines(&o).iter().any(|l| l.contains("letter C")));
    // A2P.
    let a2p = a2p(&np, &ap);
    let want_a2p = a2p
        .notes("carol")
        .into_iter()
        .filter(|l| l.starts_with("your check: `mr verify"))
        .collect::<Vec<_>>();
    assert_eq!(want_a2p, vec![want.clone()]);
    let w2 = span_args(&want_a2p[0], "mr verify ");
    let values = [
        a2p.seat_checks("carol"),
        ap.seat_checks("carol"),
        np.seat_checks("carol"),
    ]
    .concat();
    let fills = vec![
        ("MR1_CARD", a2p.strings.clone()),
        ("CHAIN_CARD", vec![np.value()]),
        ("THEIR_OWN_SEED", vec![words('F', 2)]),
        ("THEIR_KIT_MK1_PLATES", plates.clone()),
        ("THEIR_KIT_SEAT_CHECKS", check_args(&values)),
    ];
    let mut args = fill(&w2, &fills);
    args.extend(s(&["--card", &ap.value()]));
    exit(&run(&args), 0);
    let fills = vec![
        ("MR1_CARD", a2p.strings.clone()),
        ("CHAIN_CARD", vec![np.value()]),
        ("THEIR_OWN_SEED", vec![words('F', 2)]),
        ("THEIR_KIT_MK1_PLATES", vec![np.plate(0), np.plate(1)]),
        ("THEIR_KIT_SEAT_CHECKS", check_args(&values)),
    ];
    let mut args = fill(&w2, &fills);
    args.extend(s(&["--card", &ap.value()]));
    let o = run(&args);
    exit(&o, 2);
    holds(&err(&o), "seat @3, letter G: no seed and no plate given");
}

#[test]
fn fj1_kit_at53_record_where_sheet_gives_no_value() {
    let n1p = n1p();
    let s1p = s1p(&n1p);
    let gloss = "and, where the kit sheet that came with the new card gives this kit no `--seat-check` value, the `[fingerprint/path]xpub` record of each of your seats that a shape of the new card uses and whose mk1 plate is not among those, at that seat's path on the new card (the \"seat @<i> (letter <L>): origin path\" line of that kit sheet): your signer's for a seat your seed fills, and the hot device's for the hot seat (one quoted value each)";
    let at = note_with(&n1p, "alice", "When a newer card for this set reaches you:").expect("AT53");
    holds(&at, gloss);
    assert!(
        !s1p.kit("alice")
            .iter()
            .any(|l| l.contains("seat check: `--seat-check")),
        "S1P's sheet gives Alice no value"
    );
    let h0r1 = rec('H', 0, 1);
    let run_v = |keys: Vec<String>| {
        Cmd::new("verify")
            .card(&s1p)
            .flag_card(&n1p)
            .net()
            .seeds(&[words('B', 0), words('H', 0)])
            .keys(&keys)
            .go()
    };
    let o = run_v(vec![h0r1.clone()]);
    exit(&o, 0);
    lacks(&err(&o), "is not confirmed");
    assert!(
        out(&o)
            .lines()
            .any(|l| l.starts_with("seat @0: confirmed by"))
    );
    let o = Cmd::new("verify")
        .card(&s1p)
        .flag_card(&n1p)
        .net()
        .seeds(&[words('B', 0), words('H', 0)])
        .go();
    exit(&o, 2);
    holds(&err(&o), "seat @0 is not confirmed");
    // The hot seat's record: Alice's HN kit.
    let hn = hn();
    let hn1 = hn1(&hn);
    let (x0, x1, _) = hot_children();
    let b = seed('B', 0);
    let x1rec = record_of(&x1, NEW_PATH, NET);
    let hot_run = |third: String| {
        Cmd::new("verify")
            .card(&hn1)
            .flag_card(&hn)
            .net()
            .seeds(&[words('B', 0), words('D', 1)])
            .keys(&[rec('B', 0, 0), rec('D', 1, 0), third])
            .go()
    };
    exit(&hot_run(x1rec), 0);
    exit(&hot_run(record_of(&b, NEW_PATH, NET)), 1);
    // One-card guard at HN.
    let guard = |third: String| {
        Cmd::new("verify")
            .card(&hn)
            .net()
            .seeds(&[words('B', 0), words('D', 1)])
            .keys(&[rec('B', 0, 0), rec('D', 1, 0), third])
            .go()
    };
    let o = guard(record_of(&x0, "m/270028'/1'/2'", NET));
    exit(&o, 0);
    holds(&out(&o), "seat @2: confirmed by record 3");
    let o = guard(record_of(&b, "m/270028'/1'/2'", NET));
    exit(&o, 1);
    holds(
        &err(&o),
        "mr: seat @2: seed 1 derives its key, but its master fingerprint is",
    );
}

const NEW_PATH: &str = "m/270028'/1'/34'";

#[test]
fn fj1_kit_at53_sheet_values_confirm_without_fingerprints() {
    let np = np();
    let axp = create(&ax_args(&np));
    let carol_ax = axp.seat_checks("carol");
    assert_eq!(
        carol_ax.len(),
        1,
        "AXP's sheet gives Carol's kit exactly one value: {carol_ax:?}"
    );
    assert!(
        carol_ax[0].contains(":@1="),
        "it is seat @1's: {carol_ax:?}"
    );
    let np_values = np.seat_checks("carol");
    let go = |checks: &[String]| {
        at53_run(
            &np,
            "carol",
            &axp,
            &[&np],
            vec![words('F', 2)],
            vec![np.plate(0), np.plate(1)],
            checks,
        )
    };
    let o = go(&[np_values.clone(), carol_ax].concat());
    exit(&o, 0);
    lacks(&err(&o), "is not confirmed");
    let o = go(&np_values);
    exit(&o, 2);
    holds(&err(&o), "seat @2 is not confirmed");
}

#[test]
fn fj1_kit_helper_at53_runs() {
    // NH and SH: N's and S's commands plus `--role hal=helper`; their cards
    // are N's and S's (whole-diff r1 d I-3).
    let n = n();
    let nh = create(&n_args(&["--role", "hal=helper"]));
    assert_eq!(nh.strings, n.strings, "NH's strings equal N's");
    let s_ = s_(&n);
    let sh = create(&s_args(
        &n,
        &s(&["--no-other-addenda"]),
        "bob=heir:C",
        &["--role", "hal=helper"],
    ));
    assert_eq!(sh.strings, s_.strings, "SH's strings equal S's");
    // Exactly one AT53 note in hal's kit, the helper form (no `--seeds`).
    let at53s: Vec<String> = nh
        .notes("hal")
        .into_iter()
        .filter(|l| l.starts_with("When a newer card for this set reaches you: "))
        .collect();
    assert_eq!(at53s, vec![at53_helper("testnet")]);
    lacks(&at53s[0], "--seeds");
    // Run as printed: hal's kit holds every N plate; SH's sheet gives hal the
    // H plate; the values are hal's of NH and of SH.
    let w = span_args(&at53s[0], "mr verify ");
    let plates = vec![n.plate(0), n.plate(1), n.plate(2), s_.plate(2)];
    let values = [nh.seat_checks("hal"), sh.seat_checks("hal")].concat();
    let fills = vec![
        ("NEW_CARD", s_.strings.clone()),
        ("MR1_CARD", vec![n.value()]),
        ("THEIR_KIT_MK1_PLATES", plates),
        ("THEIR_KIT_SEAT_CHECKS", check_args(&values)),
    ];
    exit(&run(&fill(&w, &fills)), 0);
}

#[test]
fn fj1_kit_cosigner_at5() {
    let n = n();
    let a = a(&n);
    // Dan's notes hold exactly the stdout lines of A's run that start "to
    // sign for shape " and contain "seat @3 (letter G)", in order, and no
    // other such line (whole-diff r1 d I-3).
    let want: Vec<String> = a
        .lines()
        .into_iter()
        .filter(|l| l.starts_with("to sign for shape ") && l.contains("seat @3 (letter G)"))
        .collect();
    assert!(!want.is_empty(), "A's stdout has Dan's AT5 line");
    let got: Vec<String> = a
        .notes("dan")
        .into_iter()
        .filter(|l| l.starts_with("to sign for shape "))
        .collect();
    assert_eq!(got, want, "Dan's AT5 lines for seat @3");
    assert!(
        !a.notes("carol")
            .iter()
            .any(|l| l.starts_with("to sign for shape")),
        "Carol's none"
    );
    for kit in ["alice", "bob", "carol"] {
        assert!(
            !n.notes(kit)
                .iter()
                .any(|l| l.starts_with("to sign for shape")),
            "N's {kit}"
        );
    }
}

#[test]
fn fj1_kit_upgrade_room_lines() {
    // Spec §5d *The room signal*: the kits of an `upgrade` card made with
    // `--room 4` carry AT1 (4 slots), AT53 and AT54; without `--room`, none.
    use crate::m11_common::code;
    use crate::m13b_common::{OH, Paths, Up, minted_card};
    use std::collections::BTreeMap;
    let mut u = Up::new(OH);
    u.paths = Paths::Convention(BTreeMap::new());
    let o = u.clone().with(&["--room", "4"]).run();
    code(&o, 0);
    let id = minted_card(&o, Network::Testnet).set_id().to_hex();
    let n = kit_notes(&crate::m11_common::out(&o), "alice");
    let k = n
        .iter()
        .position(|l| *l == at1(4, &id))
        .unwrap_or_else(|| panic!("no AT1 in:\n{}", n.join("\n")));
    assert_eq!(n[k + 1], at53("testnet"));
    assert_eq!(n[k + 2], AT54);
    let o = u.run();
    code(&o, 0);
    let n = kit_notes(&crate::m11_common::out(&o), "alice");
    for start in [
        "this set may have addenda: ",
        "When a newer card for this set reaches you: ",
        "If a shape shows no funds: ",
    ] {
        assert!(!n.iter().any(|l| l.starts_with(start)), "{start}");
    }
}

#[test]
#[allow(clippy::type_complexity)]
fn fj1_kit_sheet_new_kit_keyed() {
    use mr_codec::chain_text::{
        ChainKeyName, KeySource, chain_key_copy_or_mint, chain_key_filled, new_kit_copies,
        new_kit_mk1, new_kit_ms1,
    };
    let uk = uk();
    let ak = create(&a_args(&uk, &[]));
    let copy = format!(
        "  {}",
        new_kit_copies(&[(uk.digest.clone(), uk.set_id.clone())])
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
    let ms = |seed: &str| format!("  {}", new_kit_ms1(&[format!("seed {seed}")]));
    let cases: [(&str, Vec<(u8, u8)>, Option<String>); 4] = [
        ("dan", vec![(0, 1), (1, 2), (2, 5)], None),
        ("alice", vec![(1, 2), (2, 5)], Some(ms("B"))),
        ("bob", vec![(0, 1), (2, 5)], Some(ms("C"))),
        ("carol", vec![(0, 1), (1, 2)], Some(ms("F"))),
    ];
    for (kit, seats, ms1) in cases {
        let k = ak.kit(kit);
        let at = k
            .iter()
            .position(|l| *l == copy)
            .unwrap_or_else(|| panic!("{kit}: no copy line in {k:#?}"));
        assert_eq!(k[at + 1], b(&seats), "{kit}");
        match ms1 {
            Some(l) => assert_eq!(k[at + 2], l, "{kit}"),
            None => assert!(
                !k.get(at + 2)
                    .is_some_and(|l| l.starts_with("  if this kit is new to this set")),
                "{kit}"
            ),
        }
    }
    // Seat @0's line is filled; seats @1 and @2 print the copy-or-mint form,
    // each untied: this run has their keys on the parent card only.
    let su = ties_of(&uk);
    let sk = ties_of(&ak);
    let ls = ak.lines();
    let at = ls
        .iter()
        .position(|l| l.starts_with("kit mk1 plate for seat @3:"))
        .expect("seat @3's plate line");
    let names = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    let cmd0 = format!(
        "`mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/270028'/1'/0'\" {}`",
        xpub_of(&rec('B', 0, 0)),
        fp(&seed('B', 0)),
        tie_flags(&[su[0].clone(), sk[0].clone()])
    );
    let want = [
        chain_key_filled(&kn(0, 1), &cmd0, &names(&["bob", "carol", "dan"])),
        chain_key_copy_or_mint(
            &kn(1, 2),
            &uk.digest,
            &format!("--origin-fingerprint {}", fp(&seed('C', 1))),
            "m/270028'/1'/1'",
            "",
            KeySource::Seed(2),
            &names(&["alice", "carol", "dan"]),
        ),
        chain_key_copy_or_mint(
            &kn(2, 5),
            &uk.digest,
            &format!("--origin-fingerprint {}", fp(&seed('F', 2))),
            "m/270028'/1'/2'",
            "",
            KeySource::Seed(5),
            &names(&["alice", "bob", "dan"]),
        ),
    ];
    assert_eq!(&ls[at + 1..at + 4], &want[..]);
    // AK's command with `--keys @3=G3r0` alone: seat @0's line in the
    // copy-or-mint form too.
    let args: Vec<String> = a_args(&uk, &[])
        .into_iter()
        .filter(|x| *x != key('B', 0, 0))
        .collect();
    let alone = create(&args);
    let l0 = line_with_prefix(&alone, "if new to this set, mk1 plate for seat @0 ");
    holds(&l0, "copy seat @0's mk1 plate of card");
    // One-card guard, runnable today, on UK with C's words alone.
    let o = Cmd::new("verify")
        .card(&uk)
        .net()
        .seeds(&[words('C', 1)])
        .go();
    exit(&o, 0);
    holds(&out(&o), "seat @0: confirmed by the Pubkeys TLV");
    let addr = |seeds: Vec<String>| {
        Cmd::new("address")
            .card(&uk)
            .net()
            .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
            .seeds(&seeds)
            .tip()
            .go()
    };
    let o = addr(vec![words('C', 1)]);
    exit(&o, 0);
    let o3 = addr(vec![words('B', 0), words('C', 1), words('F', 2)]);
    exit(&o3, 0);
    assert_eq!(address_of(&o), address_of(&o3));
    let member = |keys: &[String]| {
        Cmd::new("member")
            .card(&uk)
            .net()
            .with(&[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--for-spend",
                "--as",
                "policy",
            ])
            .tip()
            .seeds(&[words('C', 1)])
            .keys(keys)
            .go()
    };
    let o = Cmd::new("member")
        .card(&uk)
        .net()
        .with(&[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--as",
            "policy",
        ])
        .tip()
        .seeds(&[words('C', 1)])
        .go();
    exit(&o, 0);
    let key0 = out(&o)
        .lines()
        .find(|l| l.starts_with("policy key @0:"))
        .expect("a policy key @0 line")
        .to_owned();
    let b0 = xpub_of(&rec('B', 0, 0));
    assert!(!key0.contains(&b0), "the xpub is not B0r0's: {key0}");
    let their_xpub = key0.rsplit(']').next().expect("an xpub").trim().to_owned();
    let cmd_bad = format!(
        "mk encode --xpub {their_xpub} --origin-fingerprint {} --origin-path \"m/270028'/1'/0'\" --tie {}",
        fp(&seed('B', 0)),
        su[0]
    );
    if let Some(bin) =
        crate::jf8_pr64::tool_bin("MR_TEST_MK_BIN", "/scratch/cache/ci-tools/bin/mk", "mk-cli")
    {
        let (rc, _out, e) = crate::jf8_pr64::run_tool(&bin, &cmd_bad);
        assert_ne!(rc, 0, "{e}");
        assert!(
            e.starts_with("error: xpub origin-path mismatch: xpub depth 0"),
            "{e}"
        );
    }
    let good = format!(
        "mk encode --xpub {b0} --origin-fingerprint {} --origin-path \"m/270028'/1'/0'\" --tie {}",
        fp(&seed('B', 0)),
        su[0]
    );
    let plate = mk_plate(&good, None);
    let o = member(&[plate]);
    exit(&o, 0);
    let t = out(&o);
    holds(
        t.lines()
            .find(|l| l.starts_with("policy key @0:"))
            .expect("a key line"),
        &b0,
    );
}
