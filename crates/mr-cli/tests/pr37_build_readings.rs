//! Spec PR 37 (the PR 31 and PR 32 build readings, reviewed r135-r142,
//! merged `6605fdbf`), Build impact (1) to (3) and (5): `verify
//! --seat-lines` skips a seed that agrees with no seat-key line and ends
//! "verify: passed for the seeds these lines name"; an executor-mode heir's
//! digest line; an executor-mode heir's hot-child warning without "without
//! opening the bag"; and the every-kit and heir clauses of the order of a
//! move and the hot-child history print.
//!
//! Every seed is a public test seed (see `m13a_common`); no test prints or
//! snapshots their words. Spec line numbers are of the spec at `6605fdbf`.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::corpus_m10a::SeedSpec;

fn multi() -> Cr {
    Cr::new(MULTI)
}

/// alice the creator of A and B, bob the heir of C, carol a helper.
const ROLES: [&str; 3] = ["alice=creator:A,B", "bob=heir:C", "carol=helper"];

/// The lines of kit `name`'s notes (the indented lines under `notes:`).
fn kit_notes(o: &std::process::Output, name: &str) -> Vec<String> {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{}", all(o)));
    let block: Vec<&String> = ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  "))
        .collect();
    let n = block.iter().position(|l| *l == "  notes:").expect("notes");
    block[n + 1..]
        .iter()
        .filter(|l| l.starts_with("    "))
        .map(|l| l[4..].to_owned())
        .collect()
}

fn seat_line(o: &std::process::Output, name: &str) -> String {
    kit_notes(o, name)
        .into_iter()
        .find(|l| l.starts_with("seat key: "))
        .expect("a seat-key line")
}

fn verify_lines(seeds: &str, text: &str) -> std::process::Output {
    mr(&[
        "verify",
        "--network",
        "testnet",
        "--seeds",
        seeds,
        "--seat-lines",
        text,
    ])
}

const PASSED: &str = "verify: passed for the seeds these lines name";

/// The last non-empty stdout line.
fn last_line(o: &std::process::Output) -> String {
    lines(o)
        .into_iter()
        .rev()
        .find(|l| !l.is_empty())
        .unwrap_or_default()
}

// ---- (1) `verify --seat-lines` ---------------------------------------------

/// Spec §7 `verify` (L12608-L12619, the PR 31 build's review M-3): a given
/// seed that agrees with no seat-key line, whatever its letter, is skipped
/// with "seed <n> (letter <L>) agrees with no seat-key line: not checked
/// here; if it is one of your kit's seat seeds, a seat-key line is
/// missing" on stdout, and the run passes.
#[test]
fn pr37_verify_seat_lines_skips_unused_seed() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let line = seat_line(&o, "bob");
    // Seed 2 has letter B; seed 3 is another seed of the line's letter C.
    let seeds = seeds_arg(&[
        &SeedSpec::tag(2, m13a_common::TAG),
        &SeedSpec::tag(1, m13a_common::TAG),
        &other(2, "pr37"),
    ]);
    let v = verify_lines(&seeds, &line);
    code(&v, 0);
    let ls = lines(&v);
    for want in [
        "seed 1 → seat @2 (agrees with its seat-key line)",
        "seed 2 (letter B) agrees with no seat-key line: not checked here; if it is one of your kit's seat seeds, a seat-key line is missing",
        "seed 3 (letter C) agrees with no seat-key line: not checked here; if it is one of your kit's seat seeds, a seat-key line is missing",
    ] {
        assert!(ls.contains(&want.to_owned()), "{want}\n{}", all(&v));
    }
    assert_eq!(last_line(&v), PASSED);
    lacks(&v, "a wrong seed or passphrase, or another kit's seed");
}

/// Spec §7 `verify` (L12616-L12618): every passing `--seat-lines` run ends
/// "verify: passed for the seeds these lines name", not "verify: passed".
#[test]
fn pr37_verify_seat_lines_passed_for_named_seeds() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let v = verify_lines(
        &seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]),
        &seat_line(&o, "bob"),
    );
    code(&v, 0);
    assert_eq!(last_line(&v), PASSED);
    assert!(!lines(&v).contains(&"verify: passed".to_owned()));
    lacks(&v, "agrees with no seat-key line");
}

/// Spec §7 `verify` (L12608-L12614, r137 N-1, r138 N-3): on a line without
/// a fingerprint that no given seed agrees with, the failure names each
/// seed of its letter.
#[test]
fn pr37_verify_seat_lines_unagreed_line_names_each_seed() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let line = seat_line(&o, "bob");
    let bare = line.split(", fingerprint ").next().unwrap().to_owned();
    let v = verify_lines(
        &seeds_arg(&[
            &other(2, "pr37"),
            &SeedSpec::tag(1, m13a_common::TAG),
            &other(2, "pr37b"),
        ]),
        &bare,
    );
    code(&v, 1);
    for n in [1, 3] {
        has(
            &v,
            &format!(
                "seat @2: seed {n} derives another xpub: a wrong seed or passphrase (check the seed words and its passphrase (no passphrase was given)), a line copied wrong, or the card's key at this seat is not seed {n}'s (the card is wrong: deposit nothing to it)"
            ),
        );
    }
    lacks(&v, "seed 2 derives");
}

// ---- (2) and (3) an executor-mode heir's kit --------------------------------

/// Spec §3 (L5365-L5373) and §5c (the PR 31 build's review M-4): an
/// executor-mode heir's kit prints "card digest <d>: the card with this
/// digest is with executor <helper>; when you have it, run `mr verify
/// MR1_CARD --network <net> --digest <d>` on it first" after its set id
/// line; every other kit keeps "card digest <d>: this kit must hold the
/// engraving with this digest".
#[test]
fn pr37_create_executor_heir_digest_line() {
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    ok(&o);
    let digest = line_starting(&o, "card digest: ")["card digest: ".len()..].to_owned();
    let set_id = line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    // Every digest line ends with the run's card length (spec PR 55,
    // journeys round 6 fix-list items, item 3).
    let len = line_starting(&o, "card length: ")["card length: ".len()..].to_owned();
    let bob = kit_notes(&o, "bob");
    assert_eq!(bob[0], format!("set id {set_id}"));
    assert_eq!(
        bob[1],
        format!(
            "card digest {digest}: the card with this digest is with executor carol; when you have it, run `mr verify MR1_CARD --network testnet --digest {digest}` on it first; card length: {len}"
        )
    );
    let kept = format!(
        "card digest {digest}: this kit must hold the engraving with this digest; card length: {len}"
    );
    for k in ["alice", "carol"] {
        assert_eq!(kit_notes(&o, k)[1], kept, "{k}");
    }
    // A sealed heir's kit keeps the every-kit line.
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let digest = line_starting(&o, "card digest: ")["card digest: ".len()..].to_owned();
    let len = line_starting(&o, "card length: ")["card length: ".len()..].to_owned();
    assert_eq!(
        kit_notes(&o, "bob")[1],
        format!(
            "card digest {digest}: this kit must hold the engraving with this digest; card length: {len}"
        )
    );
}

/// Spec §5c (L7224-L7226, the PR 31 build's review N-2): an executor-mode
/// heir, who has no bag, is warned "heir <name>'s kit holds hot child
/// <len>/<i>: it can watch and spend the cheap hot wallet", without
/// " without opening the bag"; a sealed heir keeps it.
#[test]
fn pr37_create_hot_child_warning_executor_heir() {
    let hot = |mode: &str| {
        Cr::new(
            "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
        )
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:C,hot", "carol=helper"])
        .hot_seat(1)
        .seeds_of(&[0, 2])
        .with(&["--hot", "@1", "--hot-child", "A:24", "--first-hot-child", "A"])
        .with(&["--heir-card", mode])
        .run_in("Alice's phone\n")
    };
    let warning = |o: &std::process::Output| {
        err(o)
            .lines()
            .find(|l| l.starts_with("warning: heir bob's kit holds hot child 24/"))
            .unwrap_or_else(|| panic!("no warning:\n{}", err(o)))
            .to_owned()
    };
    let o = hot("bob=executor:carol");
    ok(&o);
    let w = warning(&o);
    assert!(
        w.ends_with(": it can watch and spend the cheap hot wallet"),
        "{w}"
    );
    lacks(&o, "without opening the bag");
    let o = hot("bob=sealed");
    ok(&o);
    assert!(
        warning(&o)
            .ends_with(": it can watch and spend the cheap hot wallet without opening the bag")
    );
}

// ---- (5) the order of a move and the history print ---------------------------

const EVERY_KIT: &str =
    "at every kit, write the new set id and digest lines, and mark the old ones 'old set ";
const HEIR_CLAUSE: &str = "at a sealed heir's kit the creator does the step that puts the card in every kit and re-seals; at an executor-mode heir's kit, the executor's kit takes the card; at each such heir's kit, write the new seat-key lines (spec §5c *Heir card modes*)";

fn every_kit(id: &str) -> String {
    format!("{EVERY_KIT}{id}' while the old card stays")
}

/// A sibling card on these origin paths (`far` false) or on others, and
/// its set id.
fn sibling(far: bool) -> (String, String) {
    let mut c = Cr::new(MULTI);
    c.owners = (0..3).map(|j| SeedSpec::tag(j, "other")).collect();
    if far {
        for j in 0..3 {
            c.rounds.insert(j, 1);
        }
    }
    let o = c.run();
    ok(&o);
    (
        card_strings(&o).join(" "),
        line_starting(&o, "set id: ")["set id: ".len()..].to_owned(),
    )
}

/// Spec §5c *Moves, re-mints and labels* (L7318-L7337, r141 M-1) and §7
/// (L11931-L11933): the order of a move's step (2) reads "(2) put the new
/// card and its plates in every kit, with the kit's new set id and digest
/// lines as its current ones, and its extra plates at their places, …";
/// after step (4), in every move run, "at every kit, write the new set id
/// and digest lines, and mark the old ones 'old set <set id>' while the old
/// card stays", then, with a sealed or executor-mode heir, the heir clause
/// "at a sealed heir's kit the creator does the step that puts the card in
/// every kit and re-seals; …; at each such heir's kit, write the new
/// seat-key lines (spec §5c *Heir card modes*)".
#[test]
fn pr37_create_order_of_move_kit_lines() {
    let (s, id) = sibling(false);
    for mode in ["bob=sealed", "bob=executor:carol", "bob=open"] {
        let mut c = multi().roles(&ROLES).with(&["--heir-card", mode]);
        c.sibling = vec!["--sibling".into(), s.clone()];
        let o = c.run();
        ok(&o);
        let ls = lines(&o);
        let at = ls
            .iter()
            .position(|l| l.starts_with("the order of a move from set "))
            .unwrap();
        assert!(
            ls[at + 2].starts_with(
                "  (2) put the new card and its plates in every kit, with the kit's new set id and digest lines as its current ones, and its extra plates at their places, and at each kit run `mr verify MR1_CARD --network testnet --digest "
            ),
            "{}",
            ls[at + 2]
        );
        assert!(ls[at + 4].starts_with("  (4) "));
        assert_eq!(ls[at + 5], format!("  {}", every_kit(&id)), "{mode}");
        if mode == "bob=open" {
            assert!(!ls[at + 6].contains("re-seals"), "{mode}");
            lacks(&o, HEIR_CLAUSE);
        } else {
            assert_eq!(ls[at + 6], format!("  {HEIR_CLAUSE}"), "{mode}");
        }
        lacks(&o, "does step (2) and re-seals");
    }
}

/// Spec §5c (L7330-L7337, r138 N-2, r139 M-2) and §7 (L11354-L11356): the
/// hot-child history print, for a sibling on other origin paths, is
/// followed by the every-kit clause in every move run, then the heir
/// clause in the same words as the order of a move's.
#[test]
fn pr37_create_history_print_kit_lines() {
    let (s, id) = sibling(true);
    for mode in ["bob=sealed", "bob=open"] {
        let mut c = multi().roles(&ROLES).with(&["--heir-card", mode]);
        c.sibling = vec!["--sibling".into(), s.clone()];
        let o = c.run();
        ok(&o);
        let ls = lines(&o);
        let at = ls
            .iter()
            .position(|l| l.contains("given on other origin paths"))
            .unwrap();
        assert_eq!(ls[at + 1], every_kit(&id), "{mode}");
        if mode == "bob=open" {
            lacks(&o, HEIR_CLAUSE);
        } else {
            assert_eq!(ls[at + 2], HEIR_CLAUSE, "{mode}");
        }
    }
}

/// Spec §5c (L7329-L7332 at `6605fdbf`): the history print of a card given
/// as compromised is the compromised line alone: it takes neither the
/// every-kit clause nor the heir clause, in the run (a sealed heir, a hot
/// child, a sibling on other origin paths) that prints both after the line
/// of a card that is not compromised. Review PR 37/38 M-2 (a).
#[test]
fn pr37_create_history_print_compromised_takes_neither_clause() {
    let hot = || {
        Cr::new(
            "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
        )
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:C,hot", "carol=helper"])
        .hot_seat(1)
        .seeds_of(&[0, 2])
        .with(&["--hot", "@1", "--hot-child", "A:24"])
        .with(&["--heir-card", "bob=sealed"])
    };
    const DEV: &str = "Alice's phone\n";
    let o = hot().with(&["--first-hot-child", "A"]).run_in(DEV);
    ok(&o);
    let s = card_strings(&o).join(" ");
    let id = line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    let far = |extra: &[&str]| {
        let mut c = hot().with(extra);
        for j in 0..c.owners.len() as u32 {
            c.rounds.insert(j, 1);
        }
        c.sibling = vec!["--sibling".into(), s.clone()];
        c.run_in(DEV)
    };
    // Not compromised: the history line, then both clauses.
    let o = far(&[]);
    ok(&o);
    has(&o, &format!("set {id} given as seed A's hot-child history"));
    has(&o, &every_kit(&id));
    has(&o, HEIR_CLAUSE);
    // Compromised: the compromised line, and neither clause.
    let o = far(&["--compromised", &id]);
    ok(&o);
    has(
        &o,
        &format!("set {id} is compromised: move every funded member by §7a"),
    );
    lacks(&o, EVERY_KIT);
    lacks(&o, HEIR_CLAUSE);
}
