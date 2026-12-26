//! Fold J slice J1's rows: `create --supersedes`. One `#[test]` per TRACE row of
//! section "Fold J, slice J1" that the plan `design/PLAN_build_fold-j1.md`
//! §4.3 puts in this file, named as the row, written as its §4.1 says.

use crate::fj1_common::*;
use mr_codec::chain_text::{
    AT30, ChainFlag, ChainKeyName, KeySource, NO_REPLACE, ROOM_LINE, ROOM_WITHOUT_SHAPES,
    addenda_answer_needed, at4, at5, at6_create_addendum, at6_create_retired, at8, at9,
    at9_dropped, at14, at15_seat, at76, at77_privacy, at77_seed, at88, at89_dropped,
    at89_kept_fingerprint, at89_lower_seat, carry_over_flag, chain_key_copy_or_mint,
    chain_key_copy_or_run, new_kit_copies, new_kit_mk1, new_kit_ms1, new_seats_start,
    no_key_seat_chain, no_keys_chain, no_path_convention, order_of_a_successor, replace_no_seat,
    replace_twice, room_template,
};
use mr_codec::header::{CardLink, SeatRound};
use std::process::Output;

/// S's command's arguments on `n` (TRACE fixture S), `extra` appended.
fn s_cmd(n: &Made, extra: &[&str]) -> Vec<String> {
    s_args(n, &s(&["--no-other-addenda"]), "bob=heir:C", extra)
}

/// A letter character's 4-bit value (A = 0).
fn letter_idx(c: char) -> u8 {
    c as u8 - b'A'
}

fn fresh_letters(used: &[u8], given: &[u8]) -> Vec<u8> {
    (0..16)
        .filter(|l| !used.contains(l) && !given.contains(l))
        .collect()
}

fn path_refusal(o: &Output, path: &str) {
    let e = err(o);
    let last = e
        .lines()
        .filter(|l| l.starts_with("mr: "))
        .last()
        .unwrap_or("");
    assert!(
        last.contains(path),
        "no path refusal naming {path} in:\n{e}"
    );
}

/// The position of the first stderr line equal to `line`.
fn at_line(o: &Output, line: &str) -> usize {
    stderr_lines(o)
        .iter()
        .position(|l| l == line)
        .unwrap_or_else(|| panic!("no line {line:?} in:\n{}", err(o)))
}

#[test]
fn fj1_later_card_no_fingerprints_refused() {
    let n = n();
    let want = format!("mr: {AT30}");
    let o = create_output(&a_args(&n, &["--no-fingerprints"]));
    exit(&o, 2);
    stderr_is(&o, &[want.clone()]);
    let o = create_output(&s_cmd(&n, &["--no-fingerprints"]));
    exit(&o, 2);
    stderr_is(&o, &[want]);
}

fn has_fingerprints(m: &Made) -> bool {
    m.card()
        .card_seats()
        .fingerprints
        .iter()
        .any(Option::is_some)
}

#[test]
fn fj1_later_card_after_card_without_fingerprints() {
    // NP: N's command with `--no-fingerprints` and the three
    // `--accept-typed-letter` (the row's "N0", J1 plan review r4 M-8).
    let np = np();
    assert!(!has_fingerprints(&np));
    let a_plain = create_output(&a_args(&np, &[]));
    let a_flag = create_output(&a_args(&np, &["--no-fingerprints"]));
    exit(&a_plain, 0);
    exit(&a_flag, 0);
    let made = made_from(&a_args(&np, &[]), &a_plain);
    assert!(!has_fingerprints(&made), "A carries no Fingerprints TLV");
    assert_eq!(out(&a_plain), out(&a_flag), "A's two runs print one stdout");
    assert_eq!(err(&a_plain), err(&a_flag), "and one stderr");
    assert_eq!(card_strings_of(&a_plain), card_strings_of(&a_flag));
    let line = "the heir needs the passphrase of every seed that has one, and nothing on this card checks a passphrase: it carries no fingerprints";
    holds(&out(&a_plain), line);
    lacks(&out(&a_plain), "this card declares fingerprints");
    // S on NP: no Fingerprints TLV, shape 1's display id N0's.
    let s_plain = create_output(&s_cmd(&np, &[]));
    let s_flag = create_output(&s_cmd(&np, &["--no-fingerprints"]));
    exit(&s_plain, 0);
    exit(&s_flag, 0);
    let made = made_from(&s_cmd(&np, &[]), &s_plain);
    assert!(!has_fingerprints(&made));
    assert_eq!(
        shape_ids(&made)[1],
        shape_ids(&np)[1],
        "the carried shape's id"
    );
    assert_eq!(out(&s_plain), out(&s_flag));
    assert_eq!(err(&s_plain), err(&s_flag));
    assert_eq!(card_strings_of(&s_plain), card_strings_of(&s_flag));
    holds(&out(&s_plain), line);
    lacks(&out(&s_plain), "this card declares fingerprints");
    // R on NP: the Fingerprints TLV written; with `--no-fingerprints` none.
    let r = create(&r_args(&np, &[]));
    assert!(has_fingerprints(&r), "R's Fingerprints TLV");
    let r = create(&r_args(&np, &["--no-fingerprints"]));
    assert!(!has_fingerprints(&r));
}

/// The descriptors an `export` of `n` prints with the three seeds.
fn export_n(n: &Made) -> Output {
    Cmd::new("export")
        .card(n)
        .net()
        .seeds(&[words('B', 0), words('C', 1), words('F', 2)])
        .tip()
        .go()
}

#[test]
fn fj1_succ_kit_sheet_new_kit_retired_seat() {
    let n = n();
    let s_ = s_(&n);
    let se = se(&n, &s_);
    let _ = &s_;
    let copy = format!(
        "  {}",
        new_kit_copies(&[(n.digest.clone(), n.set_id.clone())])
    );
    let key = |seat: u8, letter: u8| ChainKeyName {
        seat,
        round: 0,
        letter,
    };
    let b = |seats: &[(u8, u8)]| {
        format!(
            "  {}",
            new_kit_mk1(&seats.iter().map(|&(s, l)| key(s, l)).collect::<Vec<_>>())
        )
    };
    let ms = |seed: &str| format!("  {}", new_kit_ms1(&[format!("seed {seed}")]));
    // Erin's main list "mk1 plates: seat @2" (H, round 1).
    let erin = se.kit("erin");
    assert!(
        erin.iter().any(|l| l == "  mk1 plates: seat @2"),
        "{erin:#?}"
    );
    for (kit, seats, ms1_line) in [
        ("erin", vec![(0u8, 1u8), (2, 5)], Some(ms("C"))),
        ("alice", vec![(1, 2), (2, 5)], Some(ms("B"))),
        ("carol", vec![(0, 1), (1, 2), (2, 5)], None),
    ] {
        let k = se.kit(kit);
        let at = k
            .iter()
            .position(|l| *l == copy)
            .unwrap_or_else(|| panic!("kit {kit}: no copy line in {k:#?}"));
        assert_eq!(k[at + 1], b(&seats), "kit {kit}");
        match ms1_line {
            Some(l) => assert_eq!(k[at + 2], l, "kit {kit}"),
            None => assert!(
                !k.get(at + 2)
                    .is_some_and(|l| l.starts_with("  if this kit is new to this set")),
                "kit {kit}: no third line"
            ),
        }
    }
    // Right after SE's "kit mk1 plate for seat @2" line, exactly three lines.
    let ls = se.lines();
    let at = ls
        .iter()
        .position(|l| l.starts_with("kit mk1 plate for seat @2:"))
        .expect("seat @2's plate line");
    let names = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    // The run has no key of retired seat @2, so no tie of N is known.
    let cmd = |seat: u8, seed_l: char| {
        format!(
            "`mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/270028'/1'/{seat}'\" {}`",
            xpub_of(&rec(seed_l, seat, 0)),
            fp(&seed(seed_l, usize::from(seat))),
            tie_flags(&[])
        )
    };
    let want = [
        chain_key_copy_or_run(
            &key(0, 1),
            &n.digest,
            &cmd(0, 'B'),
            &names(&["erin", "carol"]),
        ),
        chain_key_copy_or_run(
            &key(1, 2),
            &n.digest,
            &cmd(1, 'C'),
            &names(&["alice", "carol"]),
        ),
        chain_key_copy_or_mint(
            &key(2, 5),
            &n.digest,
            &format!("--origin-fingerprint {}", fp(&seed('F', 2))),
            "m/270028'/1'/2'",
            "",
            KeySource::Seed(5),
            &names(&["alice", "erin", "carol"]),
        ),
    ];
    assert_eq!(&ls[at + 1..at + 4], &want[..]);
    assert!(
        !ls.iter()
            .any(|l| l.starts_with("if new to this set") && l.contains("m/270028'/1'/34'")),
        "no line for seat @2 at round 1"
    );
    // Run what you print: seat @0's command prints N's plate without
    // its ties; seat @2's with F2r0's xpub does.
    let p0 = mk_plate(&mk_cmd_of(&want[0]), None);
    assert_eq!(p0, untied_of(&n.plate(0)));
    let p1 = mk_plate(&mk_cmd_of(&want[1]), None);
    assert_eq!(p1, untied_of(&n.plate(1)));
    let p2 = mk_plate(&mk_cmd_of(&want[2]), Some(&rec('F', 2, 0)));
    assert_eq!(p2, untied_of(&n.plate(2)));
    // Erin's kit so made: C's words, the two round-0 plates, the round-1 @2
    // plate, cards N and SE.
    let o = Cmd::new("export")
        .card(&n)
        .net()
        .flag_card(&se)
        .seeds(&[words('C', 1)])
        .keys(&[p0, p2, se.plate(2)])
        .tip()
        .go();
    exit(&o, 0);
    let (dn, ds) = (&n.digest, &s_.digest);
    holds(
        &out(&o),
        &format!("retired card: {dn} (set {}), replaced by {ds}", n.set_id),
    );
    // One-card guard, runnable today: its descriptors equal the three-seed
    // run's.
    let base = imported_descriptors(&out(&export_n(&n)));
    let got = imported_descriptors(&out(&o));
    for d in &base {
        assert!(got.contains(d), "N's descriptor {d} is among Erin's");
    }
    let guard = Cmd::new("export")
        .card(&n)
        .net()
        .seeds(&[words('C', 1)])
        .keys(&[
            n.plate(0),
            mk_plate(&mk_cmd_of(&want[2]), Some(&rec('F', 2, 0))),
        ])
        .tip()
        .go();
    exit(&guard, 0);
    assert_eq!(imported_descriptors(&out(&guard)), base);
}

#[test]
fn fj1_succ_carry_over_makes_successor() {
    let n = n();
    let a = a(&n);
    let s_ = s_(&n);
    let c = s_.card();
    assert_eq!(c.shape_count(), 2);
    assert_eq!(c.header.s_total(), 18);
    assert_eq!(c.seat_letters, vec![1, 2, 7], "seat map B, C, H");
    assert_eq!(c.header.rounds, Some(vec![SeatRound { seat: 2, round: 1 }]));
    assert_eq!(
        c.header.link,
        Some(CardLink::Successor {
            pred_digest: *n.card().digest().as_bytes(),
            pred_set_id: *n.card().set_id().as_bytes(),
        })
    );
    // A carry-over changes no field of a shape (whole-diff r1 d I-2): each
    // shape of S equals N's shape k in axis, slot table, own-wallet field,
    // seats and units; S's S_total is N's.
    let nc = n.card();
    assert_eq!(c.header.s_total(), nc.header.s_total());
    for k in 0..2 {
        let (sk, nk) = (
            c.shape(k).expect("S's shape"),
            nc.shape(k).expect("N's shape"),
        );
        assert_eq!(
            sk.evaluator().axis(),
            nk.evaluator().axis(),
            "shape {k} axis"
        );
        assert_eq!(sk.table(), nk.table(), "shape {k} table");
        assert_eq!(sk.own_wallet(), nk.own_wallet(), "shape {k} own-wallet");
        assert_eq!(sk.seats(), nk.seats(), "shape {k} seats");
        assert_eq!(
            sk.evaluator().walk().units,
            nk.evaluator().walk().units,
            "shape {k} units"
        );
    }
    // The rows-table leg: NR's shape 1 has a rows-file table (the one row
    // `keep off`); S carries the rows, not a preset.
    let rows = crate::root_fixtures::write_shapes_file("keep off\n");
    let nr_with = |block1: &str| {
        create(&swap(
            n_args(&[]),
            &shapes(&N_BLOCKS),
            &shapes(&[N_BLOCKS[0], block1]),
        ))
    };
    let nr = nr_with(&format!("{}\nslots {rows}", N_BLOCKS[1]));
    holds(&nr.stdout, "slot table (the `--slots` rows file): 2 slots");
    let sr = create(&s_args(&nr, &s(&["--no-other-addenda"]), "bob=heir:C", &[]));
    holds(&sr.stdout, "slot table (preset none): 1 slot");
    holds(&sr.stdout, "slot table (the carried shape's rows): 2 slots");
    lacks(&sr.stdout, "the `--slots` rows file");
    let (srt, nrt) = (sr.card(), nr.card());
    assert_eq!(
        srt.shape(1).expect("SR's shape 1").table(),
        nrt.shape(1).expect("NR's shape 1").table()
    );
    assert!(matches!(
        nrt.shape(1).expect("NR's shape 1").table(),
        mr_codec::header::SlotTable::Rows(_)
    ));
    // The own-wallet leg: NW's shape 1 marks its row as the own wallet; S
    // carries the mark (the plan's equality alone is vacuous on N, which
    // marks none).
    let nw = nr_with(&format!("{}\nslots {rows}\nown-wallet 1", N_BLOCKS[1]));
    let sw = create(&s_args(&nw, &s(&["--no-other-addenda"]), "bob=heir:C", &[]));
    let (swc, nwc) = (sw.card(), nw.card());
    let nw1 = nwc.shape(1).expect("NW's shape 1").own_wallet();
    assert!(
        nw1.is_some_and(|m| !m.is_empty()),
        "NW marks a row: {nw1:?}"
    );
    assert_eq!(swc.shape(1).expect("SW's shape 1").own_wallet(), nw1);
    let sa = sa(&n, &a);
    let c = sa.card();
    assert_eq!(c.shape_count(), 3);
    assert_eq!(c.seat_letters, vec![1, 2, 7, 6], "seat map B, C, H, G");
    assert_eq!(
        c.shape(2).expect("shape 2").evaluator().chain_layout(),
        (18, 2),
        "shape 2 is A's shape 0 at σ 2"
    );
    // J1 build addendum U8: `--card A` given twice counts once.
    let twice = create(&sa_args(&n, &a, &["--card", &a.value()]));
    assert_eq!(twice.strings, sa.strings);
}

#[test]
fn fj1_succ_at77_seed_replacement() {
    let n = n();
    let s_ = s_(&n);
    has_line(&s_.stdout, &at77_seed(2, 7, 5, 1));
}

/// S's command with seed F kept at @2 (a privacy replacement): `--word1 @2=F1`,
/// `@2=F2r1`, `--role carol=cosigner:F`.
fn privacy_args(n: &Made) -> Vec<String> {
    let v = swap(
        s_cmd(n, &[]),
        &format!("@2={}", word1('H', 2)),
        &format!("@2={}", word1('F', 2)),
    );
    let v = swap(v, &key('H', 2, 1), &key('F', 2, 1));
    swap(v, "carol=cosigner:H", "carol=cosigner:F")
}

#[test]
fn fj1_succ_at77_privacy_replacement() {
    let n = n();
    let m = create(&privacy_args(&n));
    has_line(&m.stdout, &at77_privacy(2, 5, 1));
    // The report: the privacy replacement moves seat @2's path (a new
    // round), so shape 0, which uses @2, is swept; shape 1, which does not,
    // is carried over (whole-diff r1 a I-1; mutant m4).
    let ids = shape_ids(&m);
    let at9 = format!(
        "shape 0 (id {}): replaces shape 0 of card {}: sweep its funds",
        ids[0], n.digest
    );
    let at8 = format!(
        "shape 1 (id {}): carried over, same addresses as card {}",
        ids[1], n.digest
    );
    has_line(&m.stdout, &at9);
    has_line(&m.stdout, &at8);
    lacks(&m.stdout, &format!("shape 0 (id {}): carried over", ids[0]));
    let o = Cmd::new("decode").card(&m).net().flag_card(&n).go();
    exit(&o, 0);
    has_line(&out(&o), &at9);
    has_line(&out(&o), &at8);
    lacks(&out(&o), &format!("shape 0 (id {}): carried over", ids[0]));
}

#[test]
fn fj1_succ_privacy_fingerprint_refused() {
    let n = n();
    let other = crate::root_fixtures::own_seed('F', 9, "");
    let bad = format!("@2={}", record_of(&other, "m/270028'/1'/34'", NET));
    let o = create_output(&swap(privacy_args(&n), &key('F', 2, 1), &bad));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at15_seat(5, 2, &n.digest, &fresh_letters(&[1, 2, 5], &[]))
        ),
    );
}

/// A `--replace` seat given a new letter, but the key of the seed it
/// replaces: N's Fingerprints TLV names that key, so the run must not print
/// "a new seed (seed replacement)" and mint a card the old seed signs for.
#[test]
fn fj1_succ_replaced_seat_old_seed_refused() {
    let n = n();
    let old = key('F', 2, 1);
    let o = create_output(&swap(s_cmd(&n, &[]), &key('H', 2, 1), &old));
    exit(&o, 2);
    lacks(&out(&o), "card digest");
    lacks(&out(&o), &at77_seed(2, 7, 5, 1));
    let fp = &old["@2=[".len()..][..8];
    has_line(
        &err(&o),
        &format!(
            "mr: seat @2: this key's fingerprint {fp} is seed F's, which card {} gives for seat @2: it is not the new seed H's key, and whoever holds seed F could still sign for this seat; export the key at m/270028'/1'/34' from seed H's signer",
            n.digest
        ),
    );
    // The way out it prints: seed H's own key.
    exit(&create_output(&s_cmd(&n, &[])), 0);
}

#[test]
fn fj1_succ_at88_then_runs() {
    let n = n();
    let args = drop_flag(s_cmd(&n, &[]), "--word1", 1);
    let args: Vec<String> = args.into_iter().filter(|x| *x != key('H', 2, 1)).collect();
    let o = create_output(&args);
    exit(&o, 2);
    let first = at_line(&o, &at76(2, None, "m/270028'/1'/34'"));
    let second = at_line(&o, &format!("mr: {}", at88(2)));
    assert!(first < second);
    exit(&create_output(&s_cmd(&n, &[])), 0);
}

#[test]
fn fj1_succ_at76_then_runs() {
    let n = n();
    let o = create_output(&swap(s_cmd(&n, &[]), &key('H', 2, 1), &key('H', 2, 0)));
    exit(&o, 2);
    let first = at_line(&o, &at76(2, Some(7), "m/270028'/1'/34'"));
    let last = stderr_lines(&o).len() - 1;
    assert!(first < last, "then today's path refusal");
    path_refusal(&o, "m/270028'/1'/34'");
    exit(&create_output(&s_cmd(&n, &[])), 0);
}

#[test]
fn fj1_succ_rounds_computed() {
    let n = n();
    let s_ = s_(&n);
    // A successor of S, N given with `--card` (N is no addendum of S).
    let succ = |chain: &[&str], rounds: &str| {
        let mut v = s(&["--supersedes", &s_.value()]);
        v.extend(s(&["--card", &n.value()]));
        v.extend(s(chain));
        v.extend(s(&[
            "--replace",
            "@2",
            "--word1",
            &format!("@2={}", word1('J', 2)),
            "--keys",
        ]));
        v.extend([
            key('B', 0, 0),
            key('C', 1, 0),
            key('J', 2, rounds.parse().unwrap()),
        ]);
        v.extend(roles(&[
            "alice=creator:B",
            "bob=heir:C",
            "carol=cosigner:J",
        ]));
        v.push("--hot-cold-seed".to_owned());
        v
    };
    let m = create(&succ(
        &["--no-other-addenda", "--no-other-retired-cards"],
        "2",
    ));
    assert_eq!(
        m.card().header.rounds,
        Some(vec![SeatRound { seat: 2, round: 2 }]),
        "@2's round 2 (S has 1)"
    );
    let o = create_output(&succ(&[], "2"));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            addenda_answer_needed(ChainFlag::Supersedes, &s_.digest)
        ),
    );
    // A room successor of R, N given with `--card`.
    let r = r(&n);
    let room = |chain: &[&str]| {
        let mut v = s(&["--supersedes", &r.value(), "--card", &n.value()]);
        v.extend(s(chain));
        v.extend(s(&[
            "--room",
            "16",
            "--shapes",
            &shapes(&N_BLOCKS),
            "--keys",
        ]));
        v.extend([key('B', 0, 2), key('C', 1, 2), key('F', 2, 2)]);
        v.extend(roles(&N_ROLES));
        v.push("--hot-cold-seed".to_owned());
        v
    };
    let m = create(&room(&["--no-other-addenda", "--no-other-retired-cards"]));
    assert_eq!(
        m.card().header.rounds,
        Some(vec![
            SeatRound { seat: 0, round: 2 },
            SeatRound { seat: 1, round: 2 },
            SeatRound { seat: 2, round: 2 }
        ]),
        "every seat round 2"
    );
    let o = create_output(&room(&[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            addenda_answer_needed(ChainFlag::Supersedes, &r.digest)
        ),
    );
}

#[test]
fn fj1_succ_round_usage() {
    let n = n();
    clap_conflict(&create_output(&s_cmd(&n, &["--round", "1"])));
    clap_conflict(&create_output(&s_cmd(&n, &["--round", "@2=1"])));
}

#[test]
fn fj1_succ_replace_usage() {
    let n = n();
    let o = create_output(&s_cmd(&n, &["--replace", "@5"]));
    exit(&o, 2);
    has_line(&err(&o), &format!("mr: {}", replace_no_seat(5)));
    let o = create_output(&s_cmd(&n, &["--replace", "@2"]));
    exit(&o, 64);
    has_line(&err(&o), &format!("mr: {}", replace_twice(2)));
}

#[test]
fn fj1_succ_no_replace_refused() {
    let n = n();
    // S's command without `--replace`, `--word1` and `@2=H2r1` (`@2=F2r0`),
    // with N's roles.
    let mut v = s(&["--supersedes", &n.value(), "--no-other-addenda", "--keys"]);
    v.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    v.extend(roles(&N_ROLES));
    v.push("--hot-cold-seed".to_owned());
    let o = create_output(&v);
    exit(&o, 64);
    has_line(&err(&o), &format!("mr: {NO_REPLACE}"));
    // The `--replace` remedy: S's command.
    exit(&create_output(&s_cmd(&n, &[])), 0);
    // The room remedy as printed: `--room 16 --shapes` N's shapes file and
    // every seat's key at round 1's path.
    let mut room = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&N_BLOCKS),
        "--keys",
    ]);
    room.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    room.extend(roles(&N_ROLES));
    room.push("--hot-cold-seed".to_owned());
    let m = create(&room);
    assert_eq!(m.strings, r(&n).strings, "R's strings");
}

#[test]
fn fj1_succ_no_path_convention_then_runs() {
    let (u, up) = u();
    let (l0, l1) = (letters_of(&u)[0], letters_of(&u)[1]);
    let _ = (l0, l1);
    let refused = create_output(&s(&[
        "--supersedes",
        &u.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
    ]));
    exit(&refused, 2);
    let want = format!("mr: {}", no_path_convention(&u.digest));
    has_line(&err(&refused), &want);
    let rs = format!("alice=creator:{}", up.letters());
    let room_cmd = |extra: &[&str], keys: [String; 2]| {
        let mut v = s(&[
            "--supersedes",
            &u.value(),
            "--no-other-addenda",
            "--room",
            "16",
            "--shapes",
            &shapes(&[U_BLOCK]),
            "--keys",
        ]);
        v.extend(keys);
        v.extend(roles(&[&rs]));
        v.extend(s(extra));
        v
    };
    let at = |round: u32| -> [String; 2] {
        [
            format!("@0={}", record_of(&up.seed(0), &path(0, round), NET)),
            format!("@1={}", record_of(&up.seed(1), &path(1, round), NET)),
        ]
    };
    let ok = create(&room_cmd(&[], at(0)));
    let c = ok.card();
    assert!(
        c.header.path_convention,
        "a room successor with the path convention"
    );
    assert!(
        c.header.rounds.as_ref().is_none_or(Vec::is_empty),
        "every seat at round 0"
    );
    // The report: explicit paths became convention paths, so every address
    // moved: the predecessor's shape is dropped and the successor's is new,
    // never "carried over" (whole-diff r1 a I-2; mutant m16).
    let (iu, io) = (shape_ids(&u)[0].clone(), shape_ids(&ok)[0].clone());
    let new = format!("shape 0 (id {io}): new on this card");
    let drop = format!(
        "shape 0 (id {iu}) of card {}: dropped by this card: sweep its funds into a shape of this card",
        u.digest
    );
    for t in [
        ok.stdout.clone(),
        out(&Cmd::new("decode").card(&ok).net().flag_card(&u).go()),
    ] {
        has_line(&t, &new);
        has_line(&t, &drop);
        lacks(&t, "carried over");
    }
    // The same run with the keys at round 1: AT76 lines, then the path refusal.
    let o = create_output(&room_cmd(&[], at(1)));
    exit(&o, 2);
    let ls = letters_of(&u);
    let a0 = at_line(&o, ROOM_LINE);
    let a1 = at_line(&o, &at76(0, Some(letter_idx(ls[0])), "m/270028'/1'/0'"));
    let a2 = at_line(&o, &at76(1, Some(letter_idx(ls[1])), "m/270028'/1'/1'"));
    assert!(a0 < a1 && a1 < a2, "in this order");
    // J1 build addendum STOP 1: the refused command with `--delta-blocks
    // 65536 --horizon 20` added: the same line.
    let o = create_output(&s(&[
        "--supersedes",
        &u.value(),
        "--no-other-addenda",
        "--replace",
        "@0",
        "--delta-blocks",
        "65536",
        "--horizon",
        "20",
    ]));
    exit(&o, 2);
    has_line(&err(&o), &want);
    // Run as printed: `--delta-blocks` replaced, `--horizon 20` kept.
    let m = create(&room_cmd(&["--horizon", "20"], at(0)));
    assert_eq!(m.card().header.horizon, Some(20));
}

#[test]
fn fj1_succ_explicit_convention_path_round() {
    use crate::m13b_common::{OH, Paths, Up};
    let build = |p0: &str| {
        let mut up = Up::new(OH);
        up.paths = Paths::Divergent(vec![
            p0.parse().expect("a path"),
            "m/48'/1'/1'/2'".parse().expect("a path"),
        ]);
        let o = up.run();
        (made_from(&up.args(), &o), up)
    };
    let room = |m: &Made, up: &Up, k0: &str| {
        let mut v = s(&[
            "--supersedes",
            &m.value(),
            "--no-other-addenda",
            "--room",
            "16",
            "--shapes",
            &shapes(&[U_BLOCK]),
            "--keys",
        ]);
        v.push(format!("@0={}", record_of(&up.seed(0), k0, NET)));
        v.push(format!(
            "@1={}",
            record_of(&up.seed(1), "m/270028'/1'/1'", NET)
        ));
        v.extend(roles(&[&format!("alice=creator:{}", up.letters())]));
        v
    };
    // UM3: @0 at m/270028'/1'/96' (round 3), @1 at m/48'/1'/1'/2'.
    let (um3, up3) = build("m/270028'/1'/96'");
    assert!(
        !um3.card().header.path_convention,
        "UM3 has no path-convention flag"
    );
    let l0 = letters_of(&um3)[0];
    let m = create(&room(&um3, &up3, "m/270028'/1'/128'"));
    assert_eq!(
        m.card().header.rounds,
        Some(vec![SeatRound { seat: 0, round: 4 }]),
        "@0 at round 4, no other seat"
    );
    let o = create_output(&room(&um3, &up3, "m/270028'/1'/0'"));
    exit(&o, 2);
    let a0 = at_line(&o, ROOM_LINE);
    let a1 = at_line(&o, &at76(0, Some(letter_idx(l0)), "m/270028'/1'/128'"));
    assert!(a0 < a1);
    path_refusal(&o, "m/270028'/1'/");
    // UM0: @0 at m/270028'/1'/0'.
    let (um0, up0) = build("m/270028'/1'/0'");
    let l0 = letters_of(&um0)[0];
    let m = create(&room(&um0, &up0, "m/270028'/1'/32'"));
    assert_eq!(
        m.card().header.rounds,
        Some(vec![SeatRound { seat: 0, round: 1 }])
    );
    let o = create_output(&room(&um0, &up0, "m/270028'/1'/0'"));
    exit(&o, 2);
    let a0 = at_line(&o, ROOM_LINE);
    let a1 = at_line(&o, &at76(0, Some(letter_idx(l0)), "m/270028'/1'/32'"));
    assert!(a0 < a1);
    path_refusal(&o, "m/270028'/1'/");
}

#[test]
fn fj1_succ_carry_over_shape_flags_usage() {
    let n = n();
    let sf = shapes(&N_BLOCKS);
    let one: [(&str, Vec<&str>); 12] = [
        ("--shapes", vec!["--shapes", &sf]),
        ("--scheme", vec!["--template-preset", "owner-heir"]),
        ("--slots", vec!["--slots", "f"]),
        ("--preset", vec!["--preset", "none"]),
        ("--epochs", vec!["--epochs"]),
        ("--delta-blocks", vec!["--delta-blocks", "52560"]),
        ("--delta-seconds", vec!["--delta-seconds", "9830400"]),
        ("--anchor-height", vec!["--anchor-height", "900000"]),
        ("--anchor-time", vec!["--anchor-time", "1750000000"]),
        ("--own-wallet", vec!["--own-wallet", "1"]),
        ("--horizon", vec!["--horizon", "20"]),
        ("", vec!["wsh(multi(2,@0,@1,@2))"]),
    ];
    for (flag, extra) in &one {
        let o = create_output(&s_cmd(&n, extra));
        exit(&o, 64);
        let text = if flag.is_empty() {
            carry_over_flag(None)
        } else {
            carry_over_flag(Some(flag))
        };
        if flag.is_empty() {
            stderr_is(&o, &[format!("mr: {text}")]);
        } else {
            has_line(&err(&o), &format!("mr: {text}"));
        }
    }
    // Three flags: the first on the command line is named.
    let o = create_output(&s_cmd(
        &n,
        &["--slots", "f", "--delta-blocks", "52560", "--horizon", "20"],
    ));
    exit(&o, 64);
    has_line(
        &err(&o),
        &format!("mr: {}", carry_over_flag(Some("--slots"))),
    );
    // Each remedy run as printed: S's command as written; the room remedy
    // with its keys at round 1's paths; with `--horizon 20` kept.
    exit(&create_output(&s_cmd(&n, &[])), 0);
    let room = |extra: &[&str]| {
        let v = s_cmd(
            &n,
            &[&["--room", "16", "--shapes", &sf][..], extra].concat(),
        );
        let v = swap(v, &key('B', 0, 0), &key('B', 0, 1));
        swap(v, &key('C', 1, 0), &key('C', 1, 1))
    };
    exit(&create_output(&room(&[])), 0);
    let m = create(&room(&["--horizon", "20"]));
    assert_eq!(m.card().header.horizon, Some(20));
}

#[test]
fn fj1_succ_room_template_refused() {
    let n = n();
    let no_shapes = |extra: &[&str]| drop_flag(r_args(&n, extra), "--shapes", 1);
    let o = create_output(&no_shapes(&["wsh(multi(2,@0,@1,@2))"]));
    exit(&o, 64);
    stderr_is(&o, &[format!("mr: {}", room_template(None))]);
    let o = create_output(&no_shapes(&["--scheme", "owner-heir"]));
    exit(&o, 64);
    stderr_is(&o, &[format!("mr: {}", room_template(Some("--scheme")))]);
    clap_conflict(&create_output(&r_args(&n, &["wsh(multi(2,@0,@1,@2))"])));
    exit(&create_output(&r_args(&n, &[])), 0);
}

#[test]
fn fj1_succ_room_without_shapes_usage() {
    let n = n();
    let o = create_output(&drop_flag(r_args(&n, &[]), "--shapes", 1));
    exit(&o, 64);
    has_line(&err(&o), &format!("mr: {ROOM_WITHOUT_SHAPES}"));
}

#[test]
fn fj1_succ_room_line_before_at76() {
    let n = n();
    let o = create_output(&swap(r_args(&n, &[]), &key('B', 0, 1), &key('B', 0, 0)));
    exit(&o, 2);
    let ls = stderr_lines(&o);
    assert_eq!(ls[0], ROOM_LINE, "stderr's first line");
    assert_eq!(ls[1], at76(0, Some(1), "m/270028'/1'/32'"));
    assert!(ls[2].starts_with("mr: "), "then the path refusal");
}

#[test]
fn fj1_succ_room_successor_makes_card() {
    let n = n();
    let r = r(&n);
    let c = r.card();
    assert_eq!(c.seat_letters, vec![1, 2, 5]);
    assert_eq!(
        c.header.rounds,
        Some(vec![
            SeatRound { seat: 0, round: 1 },
            SeatRound { seat: 1, round: 1 },
            SeatRound { seat: 2, round: 1 }
        ])
    );
    assert_eq!(c.header.s_total(), 18);
    assert!(matches!(c.header.link, Some(CardLink::Successor { .. })));
    let o = Cmd::new("decode").card(&r).net().flag_card(&n).go();
    exit(&o, 0);
    let ids = shape_ids(&r);
    for (k, id) in ids.iter().enumerate().take(2) {
        has_line(&out(&o), &at9(k, id, k, &n.digest));
    }
    lacks(&out(&o), "carried over");
}

#[test]
fn fj1_succ_room_dropped_top_seat() {
    let n = n();
    let mut v = with_shapes(r_args(&n, &[]), &[N_BLOCKS[1]]);
    v.retain(|x| *x != key('F', 2, 1) && x != "carol=cosigner:F");
    let at = v.iter().rposition(|x| x == "--role").expect("roles");
    v.remove(at);
    let m = create(&v);
    has_line(&m.stdout, &at89_dropped(2, 5));
}

/// Build test, not a TRACE row (STOP 3, Brian 2026-10-15): `--replace` of a
/// seat the room successor drops is ignored for the new card.
#[test]
fn fj1_succ_room_replace_dropped_seat_ignored() {
    let n = n();
    let mut v = with_shapes(r_args(&n, &[]), &[N_BLOCKS[1]]);
    v.retain(|x| *x != key('F', 2, 1) && x != "carol=cosigner:F");
    let at = v.iter().rposition(|x| x == "--role").expect("roles");
    v.remove(at);
    v.extend(s(&["--replace", "@2"]));
    let o = create_output(&v);
    exit(&o, 0);
    has_line(&out(&o), &at89_dropped(2, 5));
    lacks(&out(&o), "seat @2: letter");
}

#[test]
fn fj1_succ_room_lower_seat_then_runs() {
    let n = n();
    let o = create_output(&with_shapes(r_args(&n, &[]), &["wsh(multi(2,@0,@2))"]));
    exit(&o, 2);
    has_line(&err(&o), &format!("mr: {}", at89_lower_seat(1)));
    exit(
        &create_output(&with_shapes(r_args(&n, &[]), &["wsh(multi(2,@0,@1,@2))"])),
        0,
    );
}

#[test]
fn fj1_succ_room_kept_fingerprint_refused() {
    let n = n();
    let other = crate::root_fixtures::own_seed('C', 9, "");
    let bad_rec = record_of(&other, "m/270028'/1'/33'", NET);
    let o = create_output(&swap(
        r_args(&n, &[]),
        &key('C', 1, 1),
        &format!("@1={bad_rec}"),
    ));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at89_kept_fingerprint(1, &fp(&other), 2, &fp(&seed('C', 1)))
        ),
    );
    exit(&create_output(&r_args(&n, &[])), 0);
}

#[test]
fn fj1_succ_contiguity_by_kind() {
    let n = n();
    let a = a(&n);
    let ax = ax(&n);
    let blocks = [
        N_BLOCKS[0],
        N_BLOCKS[1],
        "wsh(multi(2,@0,@3))",
        "wsh(multi(2,@1,@2))",
    ];
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--card",
        &a.value(),
        "--card",
        &ax.value(),
    ]);
    v.extend(s(&["--room", "16", "--shapes", &shapes(&blocks), "--keys"]));
    v.extend([
        key('B', 0, 1),
        key('C', 1, 1),
        key('F', 2, 1),
        key('G', 3, 1),
    ]);
    v.extend(roles(&[
        "alice=creator:B,F",
        "bob=heir:C",
        "carol=cosigner:F",
        "dan=cosigner:G",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let o = create_output(&v);
    exit(&o, 0);
    // The spec's text as a literal (§5d *The contiguity check*, whole-diff r1
    // d I-4: mutant M21): a room successor's warning leaves out the remedy.
    let overlap = format!(
        "σ_base 2 of card {} is not the chain's next slot 3: its slots overlap card {}'s: two addenda were each made without the other; keep both cards, since either may hold funds",
        ax.digest, a.digest
    );
    let line = format!("warning: {overlap}");
    assert!(stderr_lines(&o).contains(&line), "{}", err(&o));
    // The carry-over with the same cards: exit 1, the full text.
    let o = create_output(&sa_args(&n, &a, &["--card", &ax.value()]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {overlap}; a room successor (`--supersedes … --room`) given every card moves both"
        ),
    );
}

#[test]
fn fj1_succ_overlap_with_new_seats_refused() {
    let n = n();
    let a = a(&n);
    // AY: `--addendum-to N --no-other-addenda` over `wsh(multi(2,@1,@3))`,
    // @3 seed K, made without A.
    let mut v = s(&[
        "--addendum-to",
        &n.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&["wsh(multi(2,@1,@3))"]),
        "--word1",
        &format!("@3={}", word1('K', 3)),
        "--keys",
    ]);
    v.extend([key('C', 1, 0), key('K', 3, 0)]);
    v.extend(roles(&[
        "alice=creator:B,K",
        "bob=heir:C",
        "carol=cosigner:F",
        "dan=cosigner:K",
    ]));
    let ay = create(&v);
    let mut r = s(&[
        "--supersedes",
        &n.value(),
        "--card",
        &a.value(),
        "--card",
        &ay.value(),
    ]);
    r.extend(s(&[
        "--room",
        "16",
        "--shapes",
        &shapes(&N_BLOCKS),
        "--keys",
    ]));
    r.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    r.extend(roles(&N_ROLES));
    r.push("--hot-cold-seed".to_owned());
    let o = create_output(&r);
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!("mr: {}", new_seats_start(&ay.digest, 3, 4, true)),
    );
}

#[test]
fn fj1_succ_retired_or_addendum_then_runs() {
    let n = n();
    let s_ = s_(&n);
    let a = a(&n);
    // `--supersedes N --card S …`: S's other flags.
    let o = create_output(&s_args(&n, &s(&["--card", &s_.value()]), "bob=heir:C", &[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at6_create_retired(ChainFlag::Supersedes, &n.digest, &s_.digest)
        ),
    );
    // `--supersedes A --card N`.
    let o = create_output(&s_args(&a, &s(&["--card", &n.value()]), "bob=heir:C", &[]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at6_create_addendum(ChainFlag::Supersedes, &a.digest, &n.set_id)
        ),
    );
    // Each run as it says: a successor of S given N; SA.
    let mut v = s(&[
        "--supersedes",
        &s_.value(),
        "--card",
        &n.value(),
        "--no-other-addenda",
        "--no-other-retired-cards",
    ]);
    v.extend(s(&[
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('J', 2)),
        "--keys",
    ]));
    v.extend([key('B', 0, 0), key('C', 1, 0), key('J', 2, 2)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:J",
    ]));
    v.push("--hot-cold-seed".to_owned());
    exit(&create_output(&v), 0);
    exit(&create_output(&sa_args(&n, &a, &[])), 0);
}

#[test]
fn fj1_succ_report_at8_at9() {
    let n = n();
    let s_ = s_(&n);
    let ids = shape_ids(&s_);
    has_line(&s_.stdout, &at9(0, &ids[0], 0, &n.digest));
    has_line(&s_.stdout, &at8(1, &ids[1], &n.digest));
    let _ = at9_dropped;
}

#[test]
fn fj1_succ_order_and_at14() {
    let n = n();
    let s_ = s_(&n);
    let want = order_of_a_successor(&s_.set_id, &s_.digest, &n.set_id, "testnet");
    let ls = s_.lines();
    let at: Vec<usize> = want
        .iter()
        .map(|w| {
            ls.iter()
                .position(|l| l == w)
                .unwrap_or_else(|| panic!("no {w:?}"))
        })
        .collect();
    assert!(
        at.windows(2).all(|w| w[0] + 1 == w[1]),
        "the five lines in a row"
    );
    let l14 = at14(&n.set_id, &s_.digest);
    let p14 = ls.iter().position(|l| *l == l14).expect("AT14");
    assert!(p14 > at[4], "AT14 after the order of a successor");
    lacks(&s_.stdout, "the order of a move");
}

#[test]
fn fj1_succ_kit_sheets_changed_seats_only() {
    let n = n();
    let s_ = s_(&n);
    for kit in ["alice", "bob"] {
        let l = mk1_line_of(&s_, kit);
        assert_eq!(l.as_deref(), Some("  mk1 plates: seat @2"), "kit {kit}");
    }
    assert!(s_.kit("carol").iter().any(|l| l == "  ms1 plates: seed H"));
    let notes = s_.notes("alice");
    assert!(notes.iter().any(|l| l == &format!("set id {}", s_.set_id)));
    assert!(
        notes
            .iter()
            .any(|l| l.starts_with(&format!("card digest {}", s_.digest)))
    );
    for (_, i) in sheet_values(&s_.stdout)
        .keys()
        .filter(|(id, _)| *id == s_.set_id)
    {
        assert!(*i < 3);
    }
    // R's: every seat's plates.
    let r = r(&n);
    let kits: Vec<Vec<String>> = ["alice", "bob", "carol"].iter().map(|k| r.kit(k)).collect();
    for k in &kits {
        let l = k
            .iter()
            .find(|l| l.starts_with("  mk1 plates:"))
            .expect("an mk1 line");
        assert!(
            l.contains("@0") || l.contains("@1") || l.contains("@2"),
            "{l}"
        );
    }
    let total: usize = ["alice", "bob", "carol"]
        .iter()
        .map(|k| {
            mk1_line_of(&r, k)
                .map(|l| l.matches('@').count())
                .unwrap_or(0)
        })
        .sum();
    assert_eq!(total, 6, "every seat's plates in the two other kits");
}

fn mk1_line_of(m: &Made, kit: &str) -> Option<String> {
    m.kit(kit)
        .into_iter()
        .find(|l| l.starts_with("  mk1 plates:"))
}

#[test]
fn fj1_succ_no_key_texts() {
    let n = n();
    let none = drop_flag(s_cmd(&n, &[]), "--keys", 3);
    let o = create_output(&none);
    exit(&o, 2);
    let entries: Vec<String> = [
        (0u8, "m/270028'/1'/0'"),
        (1, "m/270028'/1'/1'"),
        (2, "m/270028'/1'/34'"),
    ]
    .iter()
    .map(|&(i, p)| mr_codec::chain_text::no_key_entry(i, p, false))
    .collect();
    has_line(&err(&o), &format!("mr: {}", no_keys_chain(&entries, false)));
    let o = create_output(
        &s_cmd(&n, &[])
            .into_iter()
            .filter(|x| *x != key('C', 1, 0))
            .collect::<Vec<_>>(),
    );
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!("mr: {}", no_key_seat_chain(1, "m/270028'/1'/1'")),
    );
}

#[test]
fn fj1_succ_sibling_exemption() {
    let n = n();
    let x = x();
    let base = drop_flag(s_cmd(&n, &[]), "--no-other-addenda", 0);
    let mut v = base.clone();
    v.extend(s(&["--no-other-addenda", "--sibling", &n.value()]));
    exit(&create_output(&v), 0);
    let mut v = base.clone();
    v.extend(s(&[
        "--no-other-addenda",
        "--sibling",
        &n.value(),
        "--sibling",
        &x.value(),
    ]));
    exit(&create_output(&v), 0);
    // A sibling that really collides is still refused (whole-diff r1 d I-5;
    // mutant M20, which dropped every card `--sibling` on a chain run): Y
    // is another set on seed B at seat @0's path.
    let mut y_args = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "B,L,M",
        "--keys",
    ]);
    y_args.extend([key('B', 0, 0), key('L', 1, 0), key('M', 2, 0)]);
    y_args.extend(roles(&[
        "alice=creator:B",
        "bob=heir:L",
        "carol=cosigner:M",
    ]));
    y_args.push("--hot-cold-seed".to_owned());
    let y = create(&y_args);
    let mut v = base;
    v.extend(s(&[
        "--no-other-addenda",
        "--sibling",
        &n.value(),
        "--sibling",
        &y.value(),
    ]));
    let o = create_output(&v);
    exit(&o, 2);
    let head = format!(
        "mr: this card's seat @0 collides with set {}'s seat @0 (the same master fingerprint at the same origin path)",
        y.set_id
    );
    let refusal = stderr_lines(&o)
        .into_iter()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no line starting {head:?} in:\n{}", err(&o)));
    // The remedy on a successor run names `--replace @<j>`, not `--round`,
    // which a successor run refuses as a usage error (whole-diff r1 N1).
    holds(&refusal, "(`--replace @<j>`, §3)");
    lacks(&refusal, "--round");
    let mut old_advice = v.clone();
    old_advice.extend(s(&["--round", "@0=1"]));
    clap_conflict(&create_output(&old_advice));
    // Run as printed: `--replace @0` (j = the colliding seat), which is no
    // usage error (here also the new key at round 1 and the seed's word 1,
    // a privacy replacement: exit 0).
    let mut fixed = swap(v, &key('B', 0, 0), &key('B', 0, 1));
    fixed.extend(s(&[
        "--replace",
        "@0",
        "--word1",
        &format!("@0={}", word1('B', 0)),
    ]));
    let o = create_output(&fixed);
    assert_ne!(o.status.code(), Some(2), "a usage error:\n{}", all(&o));
    exit(&o, 0);
    // Whole-diff r2 I-1 (the successor text names card seats): Y3 is a set
    // on seed H's key at seat @2's round-1 path, its letter typed K, so S's seat @2 collides.
    let mut y3_args = s(&[
        "--shapes",
        &shapes(&N_BLOCKS),
        "--seat-map",
        "P,L,K",
        "--accept-typed-letter",
        "@2",
        "--round",
        "@2=1",
        "--keys",
    ]);
    y3_args.extend([key('P', 0, 0), key('L', 1, 0), key('H', 2, 1)]);
    y3_args.extend(roles(&[
        "alice=creator:P",
        "bob=heir:L",
        "carol=cosigner:K",
    ]));
    y3_args.push("--hot-cold-seed".to_owned());
    let y3 = create(&y3_args);
    let mut v = s_cmd(&n, &[]);
    v.extend(s(&["--sibling", &y3.value()]));
    let o = create_output(&v);
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: this card's seat @2 collides with set {}'s seat @2 (the same master fingerprint at the same origin path): one key on two cards; bump the colliding seats' rounds (`--replace @<j>`, §3), or, for a move, every seat's (§4)",
            y3.set_id
        ),
    );
}

#[test]
fn fj1_succ_role_old_letter_refused() {
    let n = n();
    // F is replaced by H: today's unused-letter refusal.
    let v = swap(s_cmd(&n, &[]), "carol=cosigner:H", "carol=cosigner:F");
    let o = create_output(&v);
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: role carol lists seed F, which no seat of this card uses and no bundle entry names; the seats of this card use letters B, C, H: a seed's letter is the block its word 1 falls in (`letter X: word 1 …`)",
    );
}

#[test]
fn fj1_succ_bundle_flags_usage() {
    let n = n();
    clap_conflict(&create_output(&s_cmd(&n, &["--bundle-account", "B:84:0"])));
    clap_conflict(&create_output(&r_args(&n, &["--bundle-account", "B:84:0"])));
}

#[test]
fn fj1_succ_room_takes_fields() {
    let nt = nt();
    let nt_room = |extra: &[&str]| with_shapes(r_args(&nt, extra), &NT_BLOCKS);
    let r = create(&nt_room(&[]));
    assert_eq!(r.card().header.horizon, Some(20));
    assert_eq!(
        r.card().header.bundle,
        nt.card().header.bundle,
        "the same bundle entry"
    );
    holds(
        &r.stdout,
        "horizon: 20 years: the heir's default scan covers epochs 0 … 23 (",
    );
    let r25 = create(&nt_room(&["--horizon", "25"]));
    assert_eq!(r25.card().header.horizon, Some(25));
    holds(
        &r25.stdout,
        "horizon: 25 years: the heir's default scan covers epochs 0 … 29 (",
    );
    // A carry-over of NT (J1 plan Q16 = A1).
    let sn = s_(&nt);
    assert_eq!(sn.card().header.horizon, Some(20));
    holds(
        &sn.stdout,
        "horizon: 20 years: the heir's default scan covers epochs 0 … 23 (",
    );
    // B3: RT, R's command with `--supersedes NT` as written (N's blocks, no
    // epoch axis, no `--horizon`).
    let rt = create(&r_args(&nt, &[]));
    assert_eq!(rt.card().header.horizon, Some(20));
    holds(
        &rt.stdout,
        "horizon: 20 years: the heir's default scan covers epochs 0 … 0 (",
    );
    assert_eq!(
        rt.lines()
            .iter()
            .filter(|l| l.starts_with("horizon: "))
            .count(),
        1
    );
    let o = Cmd::new("decode").card(&rt).net().go();
    exit(&o, 0);
    holds(&out(&o), "horizon: 20 years");
    let rt25 = create(&r_args(&nt, &["--horizon", "25"]));
    assert_eq!(rt25.card().header.horizon, Some(25));
    holds(
        &rt25.stdout,
        "horizon: 25 years: the heir's default scan covers epochs 0 … 0 (",
    );
    // RT's carry-over successor.
    let mut v = s(&[
        "--supersedes",
        &rt.value(),
        "--card",
        &nt.value(),
        "--no-other-addenda",
        "--no-other-retired-cards",
        "--replace",
        "@2",
        "--word1",
        &format!("@2={}", word1('H', 2)),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('C', 1, 1), key('H', 2, 2)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:H",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let m = create(&v);
    assert_eq!(m.card().header.horizon, Some(20));
    holds(
        &m.stdout,
        "horizon: 20 years: the heir's default scan covers epochs 0 … 0 (",
    );
    let o = Cmd::new("decode").card(&m).net().go();
    exit(&o, 0);
    holds(&out(&o), "horizon: 20 years");
    // A first card keeps §3's refusal.
    let o = create_output(&n_args(&["--horizon", "20"]));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: `--horizon`: this card has no epoch axis, so no e_hi to move (§3)",
    );
}

#[test]
fn fj1_succ_at4_at5() {
    let n = n();
    let s_ = s_(&n);
    assert!(!s_.stdout.lines().any(|l| l.starts_with("address (")));
    let given = [n.strings.clone()];
    let want4: Vec<String> = (0..2)
        .map(|k| {
            at4(
                &s_.strings,
                "testnet",
                Some(k),
                &s_.digest,
                None,
                &given,
                true,
            )
        })
        .collect();
    assert_eq!(
        lines_with(&s_, "no address is printed for this card yet"),
        want4
    );
    let mut want5 = Vec::new();
    for (k, seats) in [
        (0usize, vec![(0u8, 1u8), (1, 2), (2, 7)]),
        (1, vec![(0, 1), (1, 2)]),
    ] {
        for (seat, letter) in seats {
            want5.push(at5(
                k,
                seat,
                letter,
                &s_.strings,
                "testnet",
                Some(k),
                false,
                &given,
                true,
            ));
        }
    }
    assert_eq!(lines_starting(&s_, "to sign for shape"), want5);
}

#[test]
fn fj1_create_flag_supersedes() {
    let n = n();
    exit(&create_output(&s_cmd(&n, &[])), 0);
    holds(
        &out(&Cmd::new("create").with(&["--help"]).go()),
        "--supersedes",
    );
}

#[test]
fn fj1_create_flag_replace() {
    let n = n();
    exit(&create_output(&s_cmd(&n, &[])), 0);
    holds(
        &out(&Cmd::new("create").with(&["--help"]).go()),
        "--replace",
    );
}

#[test]
fn fj1_create_flag_card() {
    let n = n();
    let a = a(&n);
    exit(&create_output(&sa_args(&n, &a, &[])), 0);
    holds(&out(&Cmd::new("create").with(&["--help"]).go()), "--card");
}

#[test]
fn fj1_succ_retired_by_sibling() {
    let n = n();
    let s_card = s_(&n);
    let o = create_output(&r_args(&n, &["--sibling", &s_card.value()]));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: {}",
            at6_create_retired(ChainFlag::Supersedes, &n.digest, &s_card.digest)
        ),
    );
}

// ---- FIX xr create shapes (xhigh review s14 C-1, s11 I-1) ----------------

#[test]
fn fj1_room_successor_block_0_out_of_order_refused() {
    // Spec §3 *Shapes* and §5d step 10 (FIX xr create shapes item 1): a room
    // successor's `--shapes` block 0 typed in card seats out of
    // first-occurrence order is refused, never minted with its seats
    // permuted (only an addendum writes shape 0's mapping).
    let n = n();
    let blocks = [
        "wsh(or_d(multi(2,@1,@2),and_v(v:pk(@0),older(52560))))",
        N_BLOCKS[0],
    ];
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--room",
        "16",
        "--shapes",
        &shapes(&blocks),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('C', 1, 1), key('F', 2, 1)]);
    v.extend(roles(&N_ROLES));
    v.push("--hot-cold-seed".to_owned());
    let o = create_output(&v);
    exit(&o, 2);
    holds(
        &err(&o),
        "mr: `--shapes` block 0 is the new card's shape 0, which must use exactly @0 … @2 in order of first occurrence (§3 *Shapes*); this block reads @1, @2, @0: put first a block whose seats occur in that order, in card seats (a first card's shape 0 as `create` printed it \"in the stored numbering\"), or, when no shape you keep does, start a new seed set (a successor never renumbers seats)",
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj1_later_card_no_fp_known_names_no_refused_flag() {
    // Spec §5c (FIX xr create shapes item 5): on a later card after a card
    // with the Fingerprints TLV (AT30 refuses `--no-fingerprints` there),
    // the "no master fingerprint known" refusal leaves out its
    // `--no-fingerprints` clause. A on N, seat @3 given as a
    // privacy-preserving mk1 plate (no origin fingerprint).
    let n = n();
    let a = a(&n);
    let cmd = a.mk_line("kit mk1 plate for seat @3:");
    let w: Vec<&str> = cmd.split_whitespace().collect();
    let at = w
        .iter()
        .position(|x| *x == "--origin-fingerprint")
        .expect("the plate's fingerprint");
    let mut pp: Vec<&str> = w[..at].to_vec();
    pp.push("--privacy-preserving");
    pp.extend(&w[at + 2..]);
    let plate = plate_of(&pp.join(" "));
    let three = key('G', 3, 0);
    let args: Vec<String> = a_args(&n, &[])
        .into_iter()
        .map(|x| if x == three { format!("@3={plate}") } else { x })
        .collect();
    let o = create_output(&args);
    exit(&o, 2);
    let e = err(&o);
    holds(
        &e,
        "mr: seat 3: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
    // The clause's rerun, run as the base printed it, meets AT30.
    let mut again = args.clone();
    again.push("--no-fingerprints".to_owned());
    let o2 = create_output(&again);
    assert!(
        !(err(&o2).contains(AT30) && e.contains("`--no-fingerprints`")),
        "the refusal offers `--no-fingerprints`, and the rerun it prints is refused by AT30:\nfirst: {e}\nrerun: {}",
        err(&o2)
    );
}

/// `args` with seat `@2`'s key record replaced by a privacy-preserving mk1
/// plate of the same key (no origin fingerprint), as `mk encode
/// --privacy-preserving` mints it, and `--accept-tie-mismatch`.
fn with_plate_for_seat_2(mut args: Vec<String>, rec: &str) -> Vec<String> {
    use std::str::FromStr;
    let r = rec.strip_prefix("@2=").expect("seat 2's record").to_owned();
    let (origin, xpub) = r
        .strip_prefix('[')
        .expect("[fp/path]")
        .split_once(']')
        .expect("]");
    let path = format!("m/{}", origin.split_once('/').expect("path").1);
    let kc = mk_codec::KeyCard::new(
        vec![[0, 0, 0, 0]],
        None,
        bitcoin::bip32::DerivationPath::from_str(&path).expect("path"),
        bitcoin::bip32::Xpub::from_str(xpub).expect("xpub"),
    );
    let plate = mk_codec::encode(&kc).expect("mk1").join(" ");
    for x in args.iter_mut() {
        if x == rec {
            *x = format!("@2={plate}");
        }
    }
    args.push("--accept-tie-mismatch".to_owned());
    args
}

#[test]
fn fj1_room_successor_after_fp_card_no_fp_known_names_no_refused_flag() {
    // Spec §5c (FIX xr create shapes item 5): a room successor of a card
    // with the Fingerprints TLV refuses `--no-fingerprints` (AT30), so the
    // "no master fingerprint known" refusal leaves the clause out.
    let n = n();
    let args = with_plate_for_seat_2(r_args(&n, &[]), &key('F', 2, 1));
    let o = create_output(&args);
    exit(&o, 2);
    let e = err(&o);
    holds(
        &e,
        "mr: seat 2: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint",
    );
    lacks(&e, "`--no-fingerprints`");
}

#[test]
fn fj1_room_successor_after_no_fp_card_no_fp_known_keeps_the_clause() {
    // Spec §5c: where the run accepts `--no-fingerprints` the clause stays:
    // a room successor of a card without the TLV.
    let n = np();
    let args = with_plate_for_seat_2(r_args(&n, &[]), &key('F', 2, 1));
    let o = create_output(&args);
    exit(&o, 8);
    holds(
        &err(&o),
        "mr: seat 2: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint, or pass `--no-fingerprints`",
    );
}
