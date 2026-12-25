//! `mr upgrade` at two or more seats whose typed letters no seed checked,
//! whatever their paths: it asks for `--accept-typed-letter` (errata E139).
//! Every printed command and flag is followed. Public test seeds, testnet only.

use std::process::Output;

use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

use crate::jf8_e_pr69::text;
use crate::jf8_f_pr70::ZERO;
use crate::m11_common::{code, has, lacks, mr, seeds_arg, tip_args};
use crate::m13b_common::{self, Paths, TAG, Up};

/// The shared origin path of [`Paths::Shared`].
const P: &str = "m/48'/1'/0'/2'";
/// Another one.
const Q: &str = "m/48'/1'/7'/2'";

/// Both consents, as arguments.
const BOTH: [&str; 4] = ["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"];

/// An `upgrade` of `template` that passes no consent of its own.
fn up(template: &str) -> Up {
    Up::new(template).no_consent()
}

/// `wsh(sortedmulti(2,@0,@1))` at one path, no seat keyed.
fn pair() -> Up {
    let mut u = up("wsh(sortedmulti(2,@0,@1))").roles(&["alice=creator:A", "bob=cosigner:B"]);
    u.paths = Paths::Shared;
    u
}

/// The same with a path for each seat.
fn apart() -> Up {
    let mut u = pair();
    u.paths = Paths::PerSeat;
    u
}

/// `u` with the seat map `map` typed in place of its owners' letters.
fn typed(u: &Up, map: &str) -> Up {
    let mut u = u.clone();
    u.seat_map_off = true;
    u.with(&["--seat-map", map])
}

/// The refusal at a pair of seats.
fn pair_text(a: char, b: char, flags: &str) -> String {
    format!(
        "mr: seats @0 (letter {a}) and @1 (letter {b}): letters typed, not checked against a seed, and these seats share the origin path {P}, so nothing in this run shows which seed each key is from: if a letter is wrong or two are swapped, at recovery a seat asks for the wrong person's seed; give the seed of one of the two, or pass `{flags}`"
    )
}

/// The refusal at a pair of seats with a path each: no word on a path.
fn apart_text(a: char, b: char, flags: &str) -> String {
    pair_text(a, b, flags).replace(&format!(", and these seats share the origin path {P}"), "")
}

/// Asserts the refusal `want`, exit 8, before any card or kit line.
#[track_caller]
fn asks(o: &Output, want: &str) {
    code(o, 8);
    let t = text(o);
    assert!(t.lines().any(|l| l == want), "want {want}\nin:\n{t}");
    assert!(!t.contains("card:"), "no card: {t}");
    assert!(!t.contains("kit "), "no kit: {t}");
}

/// The flags in the refusal's "or pass `…`", as printed.
fn printed_flags(o: &Output) -> Vec<String> {
    let t = text(o);
    let l = t.lines().find(|l| l.contains("or pass `--acc")).unwrap();
    let f = l.rsplit_once("or pass `").unwrap().1;
    f.trim_end_matches('`')
        .split(' ')
        .map(str::to_owned)
        .collect()
}

/// `u` with `more` added.
fn plus(u: &Up, more: &[String]) -> Up {
    let mut u = u.clone();
    u.extra.extend(more.iter().cloned());
    u
}

/// The minted card's letters.
fn letters(o: &Output) -> String {
    m13b_common::minted_card(o, Network::Testnet)
        .seat_letters
        .iter()
        .map(|l| (b'A' + l) as char)
        .collect()
}

/// `mr <verb>` of the card in `o`.
fn on_card(verb: &str, o: &Output, rest: &[String]) -> Output {
    let mut a = vec![verb.to_owned()];
    a.extend(m13b_common::card_of(o));
    a.extend(["--network", "testnet"].map(str::to_owned));
    a.extend(rest.iter().cloned());
    mr(&a)
}

fn seeds(specs: &[&SeedSpec]) -> Vec<String> {
    vec!["--seeds".into(), seeds_arg(specs)]
}

/// `member --for-spend` of member (0, 0).
fn for_spend(o: &Output, rest: &[String]) -> Output {
    let mut r = rest.to_vec();
    r.extend(["--epoch", "0", "--slot", "0", "--for-spend"].map(str::to_owned));
    r.extend(tip_args());
    on_card("member", o, &r)
}

/// The re-mint note of kit `name`.
fn note(o: &Output, name: &str) -> String {
    let t = text(o);
    let at = t.find(&format!("\nkit {name} (")).unwrap();
    t[at..]
        .lines()
        .find(|l| l.contains("`mr upgrade` is deterministic") || l.contains("Run `mr upgrade`"))
        .unwrap()
        .to_owned()
}

/// The consents a re-mint note names, as arguments.
fn note_consents(note: &str) -> Vec<String> {
    note.split('`')
        .skip(1)
        .step_by(2)
        .filter(|s| s.starts_with("--accept-typed-letter "))
        .flat_map(|s| s.split(' ').map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

fn digest(o: &Output) -> String {
    let t = text(o);
    t.lines()
        .find_map(|l| l.strip_prefix("card digest: "))
        .unwrap()
        .to_owned()
}

#[test]
fn ltr_swapped_letters_at_one_path_need_consent() {
    // The two letters typed the wrong way round, no seed: a wrong card,
    // which the holders' `verify` refuses, is made only with the consent.
    let u = typed(&pair(), "B,A");
    let o = u.run();
    asks(&o, &pair_text('B', 'A', &BOTH.join(" ")));
    // One consent of the two: both seats are named, the other flag is asked.
    let one = u.clone().with(&["--accept-typed-letter", "@0"]).run();
    asks(&one, &pair_text('B', 'A', "--accept-typed-letter @1"));
    // The flags as printed: the card, with today's lines.
    let o = plus(&u, &printed_flags(&o)).run();
    code(&o, 0);
    assert_eq!(letters(&o), "BA");
    has(&o, "seat 0: letter B typed, not checked against a seed");
    has(&o, "seat 1: letter A typed, not checked against a seed");
    lacks(&o, "the flag changes nothing");
    let v = on_card("verify", &o, &seeds(&[&u.owners[0], &u.owners[1]]));
    code(&v, 1);
    // `mr` cannot see the difference: the right letters are asked for too.
    let u = pair();
    asks(&u.run(), &pair_text('A', 'B', &BOTH.join(" ")));
    let o = u.clone().with(&BOTH).run();
    code(&o, 0);
    let v = on_card("verify", &o, &seeds(&[&u.owners[0], &u.owners[1]]));
    code(&v, 0);
}

#[test]
fn ltr_swapped_letters_at_paths_of_their_own_need_consent() {
    // The same harm at seats that each have a path: the same answer, and the
    // text says nothing of a shared path. Keyed by the md1 or not.
    for keyed in [vec![], vec![0], vec![0, 1]] {
        let mut u = apart();
        u.keyed = keyed;
        let w = typed(&u, "B,A");
        let o = w.run();
        asks(&o, &apart_text('B', 'A', &BOTH.join(" ")));
        assert!(!text(&o).contains("origin path"));
        let one = w.clone().with(&["--accept-typed-letter", "@1"]).run();
        asks(&one, &apart_text('B', 'A', "--accept-typed-letter @0"));
        let o = plus(&w, &printed_flags(&o)).run();
        code(&o, 0);
        assert_eq!(letters(&o), "BA");
        has(&o, "seat 0: letter B typed, not checked against a seed");
        has(&o, "seat 1: letter A typed, not checked against a seed");
        lacks(&o, "the flag changes nothing");
        let all = seeds(&[&u.owners[0], &u.owners[1]]);
        code(&on_card("verify", &o, &all), 1);
        // The better way: one seed finds the swap, and lifts the refusal of
        // the right letters.
        for i in [0, 1] {
            let s = seeds(&[&u.owners[i]]);
            let o = plus(&w, &s).run();
            code(&o, 2);
            has(&o, "`--seat-map` says letter");
            // A consent does not outweigh the seed.
            let mut c = s.clone();
            c.extend(BOTH.map(str::to_owned));
            let o = plus(&w, &c).run();
            code(&o, 2);
            lacks(&o, "card:");
            code(&plus(&u, &s).run(), 0);
        }
        asks(&u.run(), &apart_text('A', 'B', &BOTH.join(" ")));
    }
}

#[test]
fn ltr_shared_path_and_paths_of_their_own_in_one_text() {
    let mut u = up("wsh(sortedmulti(2,@0,@1,@2))").roles(&["alice=creator:A,B,C"]);
    let all = "--accept-typed-letter @0 --accept-typed-letter @1 --accept-typed-letter @2";
    let want = |share: &str| {
        format!(
            "mr: seats @0 (letter A), @1 (letter B) and @2 (letter C): letters typed, not checked against a seed{share}, so nothing in this run shows which seed each key is from: if a letter is wrong or two are swapped, at recovery a seat asks for the wrong person's seed; give the seeds of all but one of them, or pass `{all}`"
        )
    };
    // A path each.
    asks(&u.run(), &want(""));
    // Two at one path, the third at a path of its own.
    u.paths = Paths::Divergent([P, Q, P].map(|p| p.parse().unwrap()).to_vec());
    let o = u.run();
    asks(
        &o,
        &want(&format!(", and seats @0 and @2 share the origin path {P}")),
    );
    code(&plus(&u, &printed_flags(&o)).run(), 0);
    // The seeds of all but one, whichever is left; one seed is not enough.
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let s = seeds(&[&u.owners[a], &u.owners[b]]);
        code(&plus(&u, &s).run(), 0);
    }
    let o = plus(&u, &seeds(&[&u.owners[0]])).run();
    let left = apart_text(
        'B',
        'C',
        "--accept-typed-letter @1 --accept-typed-letter @2",
    )
    .replace("seats @0", "seats @1")
    .replace(") and @1", ") and @2");
    asks(&o, &left);
}

#[test]
fn ltr_word1_without_fingerprints_proves_no_letter() {
    // On a card without fingerprints too: `--word1` at two seats is typed by
    // the person who types the letters. The refusal of before, which names
    // `--word1` only where it lifts it: at one seat alone.
    let first = |u: &Up, i: usize| {
        let w = u.owners[i].words().unwrap();
        w.split(' ').next().unwrap().to_owned()
    };
    let mut u = apart().with(&["--no-fingerprints"]);
    u.md1_fps = false;
    let want = format!(
        "mr: seats @0 (letter A) and @1 (letter B): letters typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery; give their seeds, or pass `{}`",
        BOTH.join(" ")
    );
    let o = u.run();
    asks(&o, &want);
    let w = [0, 1].map(|i| format!("@{i}={}", first(&u, i)));
    let mut no_map = u.clone();
    no_map.seat_map_off = true;
    let both = no_map.with(&["--word1", &w[0], "--word1", &w[1]]);
    asks(&both.run(), &want);
    code(&plus(&both, &printed_flags(&o)).run(), 0);
    code(&plus(&u, &seeds(&[&u.owners[0], &u.owners[1]])).run(), 0);
    // One consent given: the seat left is asked for, with no `--word1`.
    let o = u.clone().with(&["--accept-typed-letter", "@0"]).run();
    code(&o, 8);
    has(&o, "give its seed, or pass `--accept-typed-letter @1`");
    // One seat alone: as before.
    let u = plus(&u, &seeds(&[&u.owners[0]]));
    let o = u.run();
    code(&o, 8);
    has(
        &o,
        "give its seed or `--word1`, or pass `--accept-typed-letter @1`",
    );
    code(&u.with(&["--word1", &w[1]]).run(), 0);
}

#[test]
fn ltr_md1_fingerprints_swapped_and_rebound() {
    // The md1 declares the two fingerprints the wrong way round, and the
    // records are bound to fit it (the way the bug was found).
    let mut u = pair();
    let (a, b) = (u.record(0), u.record(1));
    let f = |i: u8| Some(u.seed(i).master_fingerprint().to_bytes());
    let (fa, fb) = (f(0), f(1));
    u.fp_over = [(0, fb), (1, fa)].into();
    u.record_over = [(0, b), (1, a)].into();
    asks(&u.run(), &pair_text('A', 'B', &BOTH.join(" ")));
}

#[test]
fn ltr_one_seed_is_the_better_way() {
    // The refusal's better way, followed with either seed: no consent.
    let u = pair();
    for i in [0, 1] {
        let o = plus(&u, &seeds(&[&u.owners[i]])).run();
        code(&o, 0);
        lacks(&o, &format!("seat {i}: letter"));
        has(&o, &format!("seat {}: letter", 1 - i));
        // The swapped letters are found.
        let o = plus(&typed(&u, "B,A"), &seeds(&[&u.owners[i]])).run();
        code(&o, 2);
        has(&o, "`--seat-map` says letter");
        lacks(&o, "card:");
        // A consent at a seat that needs none says so, as before.
        let mut w = seeds(&[&u.owners[i]]);
        w.extend(BOTH.map(str::to_owned));
        let o = plus(&u, &w).run();
        code(&o, 0);
        has(
            &o,
            &format!(
                "`--accept-typed-letter @{i}`: seat @{i}'s letter is checked by given seed 1; the flag changes nothing"
            ),
        );
        let j = 1 - i;
        has(
            &o,
            &format!(
                "`--accept-typed-letter @{j}`: this card carries fingerprints, so a wrong letter of seat @{j} can be corrected at recovery; the flag changes nothing"
            ),
        );
    }
}

#[test]
fn ltr_seat_alone_needs_none() {
    // One typed letter is left, the other seat's seed given, with a path each
    // or one path, keyed or not: no consent, and the letter typed wrong
    // there is found and mended at recovery.
    for mut u in [pair(), apart(), pair().fully_keyed(), apart().fully_keyed()] {
        u = u.roles(&["alice=creator:D", "bob=cosigner:B"]);
        let s = seeds(&[&u.owners[0], &u.owners[1]]);
        let o = plus(&typed(&u, "D,B"), &seeds(&[&u.owners[1]])).run();
        code(&o, 0);
        has(&o, "seat 0: letter D typed, not checked against a seed");
        let v = for_spend(&o, &s);
        code(&v, 0);
        has(&v, "card letter D for seat 0, seed 1 has letter A");
    }
}

#[test]
fn ltr_binding_record_and_word1_prove_no_letter() {
    // A key bound, a record that is the md1's own key, or a first word: each
    // is typed by the person who types the letters, and lifts nothing.
    let u = typed(&pair(), "B,A");
    let want = pair_text('B', 'A', &BOTH.join(" "));
    let mut k = u.clone().fully_keyed();
    asks(&k.run(), &want);
    k.keys_for_keyed = vec![0, 1];
    asks(&k.run(), &want);
    let mut p = u.clone();
    p.keyed = vec![0];
    asks(&p.run(), &want);
    asks(
        &pair().with(&["--word1", "@0=abandon"]).run(),
        &pair_text('A', 'B', &BOTH.join(" ")),
    );
}

#[test]
fn ltr_three_seats_and_two_paths() {
    let three = || {
        let mut u = up("wsh(sortedmulti(2,@0,@1,@2))").roles(&[
            "alice=creator:A",
            "bob=cosigner:B",
            "carol=cosigner:C",
        ]);
        u.paths = Paths::Shared;
        u
    };
    let u = three();
    let o = u.run();
    let all = "--accept-typed-letter @0 --accept-typed-letter @1 --accept-typed-letter @2";
    asks(
        &o,
        &format!(
            "mr: seats @0 (letter A), @1 (letter B) and @2 (letter C): letters typed, not checked against a seed, and these seats share the origin path {P}, so nothing in this run shows which seed each key is from: if a letter is wrong or two are swapped, at recovery a seat asks for the wrong person's seed; give the seeds of all but one of them, or pass `{all}`"
        ),
    );
    code(&plus(&u, &printed_flags(&o)).run(), 0);
    code(&plus(&u, &seeds(&[&u.owners[0], &u.owners[2]])).run(), 0);
    // One seed: the two seats left are asked for.
    asks(
        &plus(&u, &seeds(&[&u.owners[0]])).run(),
        &pair_text(
            'B',
            'C',
            "--accept-typed-letter @1 --accept-typed-letter @2",
        )
        .replace("seats @0", "seats @1")
        .replace(") and @1", ") and @2"),
    );
    // Two paths, two seats at each.
    let mut u = up("wsh(sortedmulti(2,@0,@1,@2,@3))").roles(&["alice=creator:A,B,C,D"]);
    u.paths = Paths::Divergent([P, Q, P, Q].map(|p| p.parse().unwrap()).to_vec());
    let o = u.run();
    asks(
        &o,
        &format!(
            "mr: seats @0 (letter A), @1 (letter B), @2 (letter C) and @3 (letter D): letters typed, not checked against a seed, and seats @0 and @2 share the origin path {P}, seats @1 and @3 share the origin path {Q}, so nothing in this run shows which seed each key is from: if a letter is wrong or two are swapped, at recovery a seat asks for the wrong person's seed; give the seeds of all but one of them, or pass `{all} --accept-typed-letter @3`"
        ),
    );
    code(&plus(&u, &printed_flags(&o)).run(), 0);
    let s = seeds(&[&u.owners[0], &u.owners[1], &u.owners[3]]);
    code(&plus(&u, &s).run(), 0);
    // One seat left at each path: the two are asked for, with no word on a
    // path.
    let o = plus(&u, &seeds(&[&u.owners[0], &u.owners[3]])).run();
    code(&o, 8);
    has(
        &o,
        "seats @1 (letter B) and @2 (letter C): letters typed, not checked against a seed, so nothing in this run",
    );
}

#[test]
fn ltr_zero_seats_beside_it() {
    // Two unkeyed `00000000` seats at one path: the refusal of before.
    let mut u = pair();
    u.record_fingerprints = false;
    u.fp_over = [(0, Some(ZERO)), (1, Some(ZERO))].into();
    asks(
        &u.run(),
        &format!(
            "mr: seats @0 (letter A) and @1 (letter B): letters typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery; give their seeds, or pass `{}`",
            BOTH.join(" ")
        ),
    );
    // One of them declares its fingerprint: one refusal, and the seed of
    // each is asked for, since the other's proves nothing at `00000000`.
    let mut u = pair();
    u.fp_over = [(0, Some(ZERO))].into();
    let r = u.record(0);
    u.record_over
        .insert(0, format!("[00000000{}", &r[r.find('/').unwrap()..]));
    let o = u.run();
    let want = pair_text('A', 'B', &BOTH.join(" "))
        .replace("give the seed of one of the two", "give their seeds");
    asks(&o, &want);
    code(&plus(&u, &printed_flags(&o)).run(), 0);
    code(&plus(&u, &seeds(&[&u.owners[0], &u.owners[1]])).run(), 0);
    // Seat @1's seed alone: the refusal of before, for seat @0.
    let o = plus(&u, &seeds(&[&u.owners[1]])).run();
    code(&o, 8);
    has(
        &o,
        "seat 0: letter A typed, not checked against a seed (block `abandon` … `avocado`): on this card a wrong letter cannot be corrected at recovery; give its seed, or pass `--accept-typed-letter @0`",
    );
    // Two keyed `00000000` seats at one path.
    let mut u = up("wsh(or_d(pk(@0),and_v(v:pk(@1),older(1000))))")
        .roles(&["alice=creator:A", "bob=cosigner:B"])
        .fully_keyed();
    u.paths = Paths::Shared;
    u.fp_over = [(0, Some(ZERO)), (1, Some(ZERO))].into();
    let o = u.run();
    asks(&o, &pair_text('A', 'B', &BOTH.join(" ")));
    let o = plus(&u, &printed_flags(&o)).run();
    code(&o, 0);
    lacks(&o, "the flag changes nothing");
    // A `00000000` seat at a path of its own beside such a pair.
    let mut u = up("wsh(sortedmulti(2,@0,@1,@2))").roles(&["alice=creator:A,B,C"]);
    u.paths = Paths::Divergent([P, P, Q].map(|p| p.parse().unwrap()).to_vec());
    u.fp_over = [(2, Some(ZERO))].into();
    let r = u.record(2);
    u.record_over
        .insert(2, format!("[00000000{}", &r[r.find('/').unwrap()..]));
    let o = u.run();
    let want = pair_text(
        'A',
        'B',
        &format!("{} --accept-typed-letter @2", BOTH.join(" ")),
    )
    .replace(
        "; give the seed of one of the two",
        "; seat @2 (letter C): letter typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery; give their seeds",
    );
    asks(&o, &want);
    code(&plus(&u, &printed_flags(&o)).run(), 0);
    let s = seeds(&[&u.owners[0], &u.owners[1], &u.owners[2]]);
    code(&plus(&u, &s).run(), 0);
    // Its consent given: it is one of the three all the same.
    let o = u.clone().with(&["--accept-typed-letter", "@2"]).run();
    code(&o, 8);
    has(
        &o,
        &format!(
            "seats @0 (letter A), @1 (letter B) and @2 (letter C): letters typed, not checked against a seed, and seats @0 and @1 share the origin path {P}, so"
        ),
    );
    has(
        &o,
        &format!(
            "give the seeds of all but one of them, or pass `{}`",
            BOTH.join(" ")
        ),
    );
    // A `00000000` seat and another, a path each: both are asked for, and
    // what holds of the `00000000` seat alone stays said.
    let mut u = apart();
    u.fp_over = [(1, Some(ZERO))].into();
    let r = u.record(1);
    u.record_over
        .insert(1, format!("[00000000{}", &r[r.find('/').unwrap()..]));
    let o = u.run();
    let want = apart_text('A', 'B', &BOTH.join(" ")).replace(
        "; give the seed of one of the two",
        "; seat @1 (letter B): letter typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery; give their seeds",
    );
    asks(&o, &want);
    code(&plus(&u, &printed_flags(&o)).run(), 0);
    code(&plus(&u, &seeds(&[&u.owners[0], &u.owners[1]])).run(), 0);
    // Seat @1's seed proves it; seat @0 is alone.
    code(&plus(&u, &seeds(&[&u.owners[1]])).run(), 0);
}

#[test]
fn ltr_remint_note_runs_without_the_seeds() {
    // Made with seeds, so without the consent: the note names it, and why.
    let u = pair();
    let o = plus(&u, &seeds(&[&u.owners[0]])).run();
    code(&o, 0);
    for kit in ["alice", "bob"] {
        let n = note(&o, kit);
        assert!(
            n.contains("the consent flags (`--accept-typed-letter @0` (this run checked seat @0's letter against its seed; a re-mint without that seed takes it as typed, and the digest the re-mint must give checks it again), `--accept-typed-letter @1` (seat @1 shares its origin path with another seat: a re-mint without the seeds this run was given takes their letters as typed, and the digest the re-mint must give checks them))"),
            "{n}"
        );
        // Followed with no seed: the same card. With letters copied wrong
        // the digest differs.
        let c = note_consents(&n);
        assert_eq!(c, BOTH);
        let again = plus(&u, &c).run();
        code(&again, 0);
        assert_eq!(digest(&again), digest(&o));
        assert_ne!(digest(&plus(&typed(&u, "B,A"), &c).run()), digest(&o));
    }
    // Made with the consent: the note names it once each.
    let o = u.clone().with(&BOTH).run();
    code(&o, 0);
    let n = note(&o, "bob");
    assert_eq!(note_consents(&n), BOTH);
    assert_eq!(digest(&plus(&u, &note_consents(&n)).run()), digest(&o));
    asks(&u.run(), &pair_text('A', 'B', &BOTH.join(" ")));
    // A path each: the same, and no word on a shared path.
    let u = apart();
    let o = plus(&u, &seeds(&[&u.owners[0]])).run();
    code(&o, 0);
    lacks(&o, "shares its origin path");
    for kit in ["alice", "bob"] {
        let n = note(&o, kit);
        assert!(
            n.contains("`--accept-typed-letter @1` (a re-mint without the seeds this run was given takes seat @1's letter and another's as typed, and the digest the re-mint must give checks them))"),
            "{n}"
        );
        let c = note_consents(&n);
        assert_eq!(c, BOTH);
        let again = plus(&u, &c).run();
        code(&again, 0);
        assert_eq!(digest(&again), digest(&o));
    }
    // The paths of the convention, which the card does not write out.
    let mut u = apart();
    u.paths = Paths::Convention(Default::default());
    let o = plus(&u, &seeds(&[&u.owners[0]])).run();
    code(&o, 0);
    let c = note_consents(&note(&o, "bob"));
    assert_eq!(c, BOTH);
    code(&u.run(), 8);
    assert_eq!(digest(&plus(&u, &c).run()), digest(&o));
}

#[test]
fn ltr_hot_seat_at_the_path() {
    // Seat @0 is the hot seat, its child derived from the parent's seed: it
    // is proved, so the cold seat stands alone. A kit without that seed
    // makes a card with no hot child, where both letters are typed: its note
    // names both consents, and followed it makes that card.
    let u = up("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))");
    let mut u = u.hot(0, SeedSpec::tag(7, "ltr-parent"));
    u.paths = Paths::Shared;
    let u = u.roles(&["alice=creator:H", "carol=heir:B"]);
    let o = u.run_in("signer\n");
    code(&o, 0);
    // The kit that holds the parent's seed makes the card again with it.
    assert!(note_consents(&note(&o, "alice")).is_empty());
    let n = note(&o, "carol");
    let c = note_consents(&n);
    assert_eq!(c, BOTH, "{n}");
    let printed = |flag: &str| -> String {
        n.split(&format!("`{flag} "))
            .nth(1)
            .unwrap()
            .split('`')
            .next()
            .unwrap()
            .to_owned()
    };
    let hot = u.letter(0);
    assert_eq!(printed("--seat-map"), format!("{hot},B"));
    let mut p = u.roles(&[&printed("--role"), "carol=heir:B"]);
    p.hot.as_mut().unwrap().flags = false;
    p.no_key.clear();
    code(&p.run(), 8);
    let again = plus(&p, &c).run();
    code(&again, 0);
    let id = |o: &Output| m13b_common::minted_card(o, Network::Testnet).set_id();
    assert_eq!(id(&again), id(&o));
}

#[test]
fn ltr_hot_child_beside_two_cold_seats() {
    // The hot child, derived from the parent's seed or given by its record,
    // proves its own letter and no other: two cold seats are asked for,
    // before any line of the card, and one alone is not.
    let two = "wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),after(1260000))))";
    let one = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
    for t in [two, one] {
        for paths in [Paths::Shared, Paths::PerSeat] {
            for by_record in [false, true] {
                let mut u = up(t);
                u.paths = paths.clone();
                let parent = if by_record { TAG } else { "ltr-parent" };
                let letter = if by_record { 0 } else { 7 };
                if t == two {
                    // Seat @2's letter is no letter of the hot child.
                    u.owners[2] = SeedSpec::tag(3, TAG);
                }
                let mut u = u.hot(0, SeedSpec::tag(letter, parent));
                let cold: Vec<String> = (1..u.n()).map(|i| u.letter(i).to_string()).collect();
                let role = format!(
                    "alice=creator:{},{}",
                    if by_record { "A" } else { "H" },
                    cold.join(",")
                );
                if by_record {
                    let i = u.hot.as_ref().unwrap().index;
                    u.hot.as_mut().unwrap().flags = false;
                    u = plus(&u, &crate::jf8_f_pr70::record_flags(&u, i, None));
                }
                let u = u.roles(&[&role]);
                let o = u.run_in("phone\n");
                if t == one {
                    code(&o, 0);
                    continue;
                }
                code(&o, 8);
                let e = text(&o);
                assert!(e.contains("seats @1 (letter "), "{e}");
                assert!(!e.contains("@0 (letter"), "the hot seat is proved: {e}");
                assert!(!e.contains("card:") && !e.contains("kit "), "no card: {e}");
                let flags = ["--accept-typed-letter", "@1", "--accept-typed-letter", "@2"];
                code(&u.with(&flags).run_in("phone\n"), 0);
            }
        }
    }
}

#[test]
fn ltr_help_names_two_or_more_letters() {
    let help = |verb: &str| {
        let o = mr(&[verb.to_owned(), "--help".to_owned()]);
        code(&o, 0);
        text(&o).split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let more = "or where no seed given checks the letters of two or more seats: if a letter is wrong or two are swapped there, a seat asks for the wrong person's seed at recovery";
    assert!(help("upgrade").contains(more));
    assert!(!help("create").contains(more));
}
