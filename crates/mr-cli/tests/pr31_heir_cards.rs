//! Spec PR 31 (owner rulings 2026-10-04, "Sealed in kit" and "Seed-only
//! check"): heir card modes (spec §5c *Heir card modes*), `--heir-card`
//! on `create` and `upgrade`, the kits, notes and prints each mode gives,
//! and `mr verify --seat-lines` (§7 `verify`), which checks an heir's seeds
//! against their kit's seat-key lines and reads no card.
//!
//! Every seed is a public test seed (see `m13a_common`); no test prints or
//! snapshots their words. Spec line numbers are of the spec at `384a9a1`.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::ChildLength;

/// A lockless 2-of-3 of the default owners A, B, C.
fn multi() -> Cr {
    Cr::new(MULTI)
}

/// alice the creator of A and B, bob the heir of C, carol a helper.
const ROLES: [&str; 3] = ["alice=creator:A,B", "bob=heir:C", "carol=helper"];

/// The lines of kit `name`'s listing, from its head to its last note.
fn kit_block(o: &std::process::Output, name: &str) -> Vec<String> {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{}", all(o)));
    let mut out = vec![ls[at].clone()];
    out.extend(
        ls[at + 1..]
            .iter()
            .take_while(|l| l.starts_with("  "))
            .cloned(),
    );
    out
}

/// The lines of kit `name`'s notes (the indented lines under `notes:`).
fn kit_notes(o: &std::process::Output, name: &str) -> Vec<String> {
    let b = kit_block(o, name);
    let at = b.iter().position(|l| l == "  notes:").expect("notes");
    b[at + 1..]
        .iter()
        .filter(|l| l.starts_with("    "))
        .map(|l| l[4..].to_owned())
        .collect()
}

/// The seat-key lines of kit `name`'s notes, as the heir copies them.
fn seat_lines(o: &std::process::Output, name: &str) -> Vec<String> {
    kit_notes(o, name)
        .into_iter()
        .filter(|l| l.starts_with("seat key: "))
        .collect()
}

/// `mr verify --network testnet --seeds <seeds> --seat-lines <text>`.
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

/// The closing checklist's items.
fn checklist(o: &std::process::Output) -> Vec<String> {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l == "closing checklist:")
        .expect("checklist");
    ls[at + 1..]
        .iter()
        .filter_map(|l| l.strip_prefix("  - ").map(str::to_owned))
        .collect()
}

const SEALED_PRIVACY: &str = "whoever opens this kit's bag can see every address and balance of this set, now and in future, as with the heir file: open it only to recover";
const OPEN_PRIVACY: &str = "whoever holds this kit can see every address and balance of this set, now and in future, as with the heir file";
/// Spec §1a (journeys r7 R7-2, review r233 M-5): the note of a seed kit
/// whose `--seat-check` values, with its plates, test the passphrase.
const SC_VALUES_NOTE: &str = "this kit's `--seat-check` values, with the keys this kit holds, let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";

const CARD_NOTE: &str = "this kit's card lets a thief of this kit test passphrase guesses offline: use a strong passphrase, never store it with the kit, or keep this kit's card apart from its ms1 plates";
const SEALED_NOTE: &str = "this kit's card (in the bag) and seat-key lines let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";
const SEAT_KEY_NOTE: &str = "this kit's seat-key lines let a thief of this kit test passphrase guesses offline: use a strong passphrase and never store it with the kit";
/// Spec PR 37 (r141 M-1, r138 N-2): the heir clause, after the every-kit
/// clause (`pr37_create_order_of_move_kit_lines`).
const MOVE_LINE: &str = "at a sealed heir's kit the creator does the step that puts the card in every kit and re-seals; at an executor-mode heir's kit, the executor's kit takes the card; at each such heir's kit, write the new seat-key lines (spec §5c *Heir card modes*)";

fn no_fp(c: Cr) -> Cr {
    c.with(&[
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ])
}

// ---- (7) a default `create`: the sealed heir kit --------------------------

/// Spec §5c *Heir card modes* (L6788-L6807): `sealed` is the default; the
/// kit's mk1 plates, the card and the re-mint sheet are in a
/// tamper-evident bag whose label `create` prints; its privacy line
/// (§7 `create` L11104-L11106) and its seat-key lines (L6836-L6851) are
/// outside it; the creator's kit carries the bag-serial line (L6805-L6807).
#[test]
fn pr31_create_default_heir_kit_sealed() {
    let c = multi().roles(&ROLES);
    let o = c.run();
    ok(&o);
    let id = line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    let digest = line_starting(&o, "card digest: ")["card digest: ".len()..].to_owned();
    let b = kit_block(&o, "bob");
    assert_eq!(b[0], "kit bob (heir):");
    assert_eq!(b[1], "  ms1 plates: seed C");
    assert_eq!(b[2], "  mk1 plates: seats @0, @1");
    assert_eq!(
        b[3],
        "  sealed in a tamper-evident bag: the card, the mk1 plates above and a sheet of the re-mint lines"
    );
    assert_eq!(
        b[4],
        format!(
            "  bag label: \"sealed: the mr1 card of set {id} (digest {digest}) and 2 mk1 plates, for heir bob: open it only to recover this set's funds; first check that the seal is unbroken, and if it is broken tell the creator; once open, run `mr verify MR1_CARD --network testnet --digest {digest}` first, then `mr export MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED) to find this set's funds, HEIGHT and TIME the chain tip's height and time when you run it, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments on the sheet in this bag, each with its flag, as the sheet prints it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)\""
        )
    );
    assert!(
        b[5].starts_with(&format!(
            "  sheet in the bag: to re-mint this card if it is lost (`mr create` is deterministic: the same inputs give the same card, set id {id}; check the re-minted card with `mr verify MR1_CARD --network testnet --digest {digest}` before you use it: {digest} is this kit's digest, never the one the re-mint itself prints)"
        )),
        "{b:#?}"
    );
    // Errata E57 (journeys r7 R7-1): the sheet gives the seat-check values
    // of the seats bob holds no seed for, fingerprinted ones included.
    // Each over every seat's key (journeys r7 R7-2).
    let mut all = vec![None; c.owners.len()];
    for (j, i) in c.typed_to_stored() {
        all[usize::from(i)] = Some(record_xpub(&c.record(j)));
    }
    let all: Vec<bitcoin::bip32::Xpub> = all.into_iter().map(|x| x.expect("key")).collect();
    for (n, i) in [(6usize, 0u8), (7, 1)] {
        assert_eq!(
            b[n],
            format!(
                "  sheet in the bag: set {id}, seat @{i}'s seat check: `--seat-check {id}:@{i}={}` (give it to every `mr member`, `mr address`, `mr verify` and `mr export`; compare it with the seat holder's before the first deposit)",
                sc_at(&id, i, &all)
            )
        );
    }
    assert_eq!(b[8], "  notes:");
    let notes = kit_notes(&o, "bob");
    // The re-mint lines are on the sheet, not in the notes (§7 `create`
    // L11084-L11086).
    assert!(
        !notes.iter().any(|n| n.starts_with("to re-mint this card")),
        "{notes:#?}"
    );
    assert!(notes.contains(&SEALED_PRIVACY.to_owned()), "{notes:#?}");
    assert!(!notes.contains(&OPEN_PRIVACY.to_owned()), "{notes:#?}");
    // The seat-key line of seat @2, after "read by `mr`" (§7 L11153-L11155).
    let path = c.path(2);
    let xpub = c.record(2);
    let xpub = xpub.split(']').nth(1).unwrap();
    let fp = SeedSpec::tag(2, m13a_common::TAG)
        .seed()
        .unwrap()
        .master_fingerprint();
    let want =
        format!("seat key: seat @2 (letter C): origin path {path}, xpub {xpub}, fingerprint {fp}");
    assert_eq!(seat_lines(&o, "bob"), vec![want.clone()]);
    let read = notes
        .iter()
        .position(|n| n.starts_with("this card is read by `mr`"))
        .unwrap();
    assert_eq!(notes[read + 1], want);
    // The creator's kit: one bag-serial line, before the hand-out consents;
    // spec PR 50 (journeys r6 J7 §4) adds the step for a broken or lost bag.
    let alice = kit_notes(&o, "alice");
    let serial = "heir bob's bag: seal it after your `mr verify` runs, write its serial here (________), and check the seal whenever you see that kit; if the seal is broken or the bag is lost, ";
    let at = alice
        .iter()
        .position(|n| n.starts_with(serial))
        .expect("serial line");
    assert!(
        alice[at + 1].starts_with("slot 0: a hand-out"),
        "{alice:#?}"
    );
    // The creator's and the helper's kits keep the old privacy line and no
    // seat-key line.
    for k in ["alice", "carol"] {
        let n = kit_notes(&o, k);
        assert!(n.contains(&OPEN_PRIVACY.to_owned()), "{k}");
        assert!(!n.iter().any(|l| l.starts_with("seat key: ")), "{k}");
        assert!(
            n.iter().any(|l| l.starts_with("to re-mint this card")),
            "{k}"
        );
    }
    // The total counts the bag's plates (they are in the kit).
    has(&o, "kit mk1 plate for seat @0: ");
}

/// Spec §5c (L6828-L6829): `open` is the kit as before the ruling: no bag,
/// the old privacy line, the re-mint lines in the notes, no seat-key line.
#[test]
fn pr31_create_open_heir_kit_as_before() {
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=open"])
        .run();
    ok(&o);
    let b = kit_block(&o, "bob");
    assert_eq!(b[3], "  notes:");
    let notes = kit_notes(&o, "bob");
    assert!(notes.contains(&OPEN_PRIVACY.to_owned()));
    assert!(notes.iter().any(|n| n.starts_with("to re-mint this card")));
    assert!(!notes.iter().any(|n| n.starts_with("seat key: ")));
    lacks(&o, "heir bob's bag:");
    lacks(&o, "--seat-lines");
}

// ---- (7) an executor-mode heir and its executor's line --------------------

/// Spec §5c (L6816-L6827): the heir's kit holds the heir's ms1 plates and
/// no card and no mk1 plate, with the executor note; the helper's kit adds
/// one line per such heir; the Kit plates listing and the total count no
/// plate for the heir (§7 L11235-L11243); the re-mint lines are left out
/// (L11084-L11086); the privacy line is the executor form (L11106-L11107).
#[test]
fn pr31_create_executor_heir_kit() {
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    ok(&o);
    let b = kit_block(&o, "bob");
    assert_eq!(b[1], "  ms1 plates: seed C");
    assert_eq!(b[2], "  mk1 plates: none");
    assert_eq!(
        b[3],
        "  card: none (the card and the mk1 plates are with executor carol)"
    );
    assert_eq!(b[4], "  notes:");
    let notes = kit_notes(&o, "bob");
    assert!(notes.contains(
        &"the card and the plates that find this set's funds are with executor carol: your seeds find and spend this set's funds only with that kit, or with the card of another kit and, unless the card carries every seat's xpub, its plates; with that kit, recovery is `mr verify MR1_CARD --network testnet --digest 60f7f9e8a49faf00`, then `mr export MR1_CARD --network testnet --seeds - --keys EXECUTOR_KIT_PLATES EXECUTOR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and EXECUTOR_KIT_PLATES the card and mk1 plates executor carol's kit holds for you, EXECUTOR_KIT_SEAT_CHECKS the `--seat-check` arguments executor carol's kit notes give for set 83e7389c34f17718, each with its flag, and HEIGHT and TIME the chain tip's height and time when you run it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)".to_owned()
    ), "{notes:#?}");
    assert!(notes.contains(
        &"this kit alone cannot find this set's funds: the card is with executor carol".to_owned()
    ));
    assert!(!notes.contains(&OPEN_PRIVACY.to_owned()));
    assert!(!notes.iter().any(|n| n.starts_with("to re-mint this card")));
    assert_eq!(seat_lines(&o, "bob").len(), 1);
    let carol = kit_notes(&o, "carol");
    assert!(carol.contains(
        &"executor for heir bob, whose kit holds seeds and no card: their recovery starts with this kit: `mr verify MR1_CARD --network testnet --digest 60f7f9e8a49faf00`, then `mr export MR1_CARD --network testnet --seeds - --keys EXECUTOR_KIT_PLATES EXECUTOR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and EXECUTOR_KIT_PLATES this kit's card and mk1 plates, EXECUTOR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give for set 83e7389c34f17718, each with its flag, THEIR_OWN_SEED the heir's seeds (one with a passphrase left out: these plates fill its seats; no `--seeds` when every seed has one, the plates still finding the funds) and HEIGHT and TIME the chain tip's height and time when it is run".to_owned()
    ), "{carol:#?}");
    // No kit plate names bob; carol holds every seat's.
    for l in lines(&o)
        .iter()
        .filter(|l| l.starts_with("kit mk1 plate for seat "))
    {
        assert!(!l.contains("bob"), "{l}");
    }
    // alice 1 + bob 0 + carol 3 kit mk1 plates, no extra plate (alice
    // lists A, B only); open, bob's 2 count too.
    has(&o, "4 kit mk1 plates + 0 extra plates");
    let open = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=open"])
        .run();
    has(&open, "6 kit mk1 plates + 0 extra plates");
    lacks(&o, "heir bob's bag:");
}

// ---- (1) `--heir-card`'s refusals, in order, before stdin ----------------

/// Spec §5c (L6860-L6867): the five refusals, each naming the value by
/// its position, in the spec's order (a check over every value before the
/// next check, *default*), and before any question on stdin.
#[test]
fn pr31_create_heir_card_refusals_in_order() {
    let run = |vals: &[&str]| {
        let mut c = multi().roles(&[
            "alice=creator:A,B",
            "bob=heir:C",
            "carol=helper",
            "dave=cosigner:A",
        ]);
        for v in vals {
            c = c.with(&["--heir-card", v]);
        }
        c.run_in("")
    };
    let cases: [(&[&str], &str); 7] = [
        (&["bob"], "`--heir-card` value 1: not <name>=<mode>"),
        (&["=sealed"], "`--heir-card` value 1: not <name>=<mode>"),
        (
            &["bob=locked"],
            "`--heir-card` value 1: unknown mode (sealed, executor:<helper> or open)",
        ),
        (&["carol=open"], "`--heir-card` value 1: names no heir role"),
        (
            &["bob=executor:dave"],
            "`--heir-card` value 1: the executor names no helper role and no executor role without letters",
        ),
        (
            &["bob=open", "bob=sealed"],
            "`--heir-card` value 2: bob already has a card mode",
        ),
        // Order: the form check over every value comes first.
        (
            &["bob=locked", "carol"],
            "`--heir-card` value 2: not <name>=<mode>",
        ),
    ];
    for (vals, want) in cases {
        let o = run(vals);
        code(&o, 2);
        has(&o, &format!("mr: {want}"));
        lacks(&o, "card:");
    }
    // Order across the later checks: unknown mode before no heir role,
    // no heir role before the executor, the executor before a repeat.
    for (vals, want) in [
        (
            &["eve=open", "bob=locked"][..],
            "`--heir-card` value 2: unknown mode",
        ),
        (
            &["bob=executor:dave", "eve=open"][..],
            "`--heir-card` value 2: names no heir role",
        ),
        (
            &["bob=open", "bob=executor:dave"][..],
            "`--heir-card` value 2: the executor names no helper role and no executor role without letters",
        ),
    ] {
        let o = run(vals);
        code(&o, 2);
        has(&o, want);
    }
    // A value is never quoted.
    let o = run(&["zz-secret-looking-value"]);
    lacks(&o, "zz-secret");
    // Before any question on stdin: the hot run asks the device's name.
    let o = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--heir-card",
            "bob=locked",
        ])
        .run_in("");
    code(&o, 2);
    has(
        &o,
        "`--heir-card` value 1: unknown mode (sealed, executor:<helper> or open)",
    );
    lacks(&o, "name of the device");
}

#[test]
fn m13a_create_flag_heir_card() {
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=sealed"])
        .run();
    ok(&o);
    assert!(kit_block(&o, "bob")[3].starts_with("  sealed in a tamper-evident bag"));
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=open"])
        .run();
    ok(&o);
    lacks(&o, "sealed in a tamper-evident bag");
}

#[test]
fn m13b_upgrade_flag_heir_card() {
    // `upgrade` takes `--heir-card` (spec §7 `create` L10831-L10833); its
    // heir kit is sealed by default, and the md1-copy line follows the mode
    // (§6 L9561-L9567).
    let up = m13b_common::Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=heir:B"]);
    let o = up.run();
    code(&o, 0);
    assert!(kit_block(&o, "bob")[3].starts_with("  sealed in a tamper-evident bag"));
    has(
        &o,
        "heir bob's card is sealed: take the md1 copy and any mk1 plate loose in that heir's kit into your keeping at once; when that copy lacks the fingerprints the printed one declares, retire it and put the (0, 0) md1 card printed above into the bag beside the re-mint sheet as its re-mint input, else put that copy there as that input; put the mk1 plates into the bag, since they show member (0, 0), where every pre-upgrade deposit sits",
    );
    let o = up.clone().with(&["--heir-card", "bob=open"]).run();
    code(&o, 0);
    lacks(&o, "sealed in a tamper-evident bag");
    lacks(&o, "heir bob's card is");
    let o = m13b_common::Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    code(&o, 0);
    has(
        &o,
        "heir bob's card is with executor carol: take the md1 copy and any mk1 plate loose in that heir's kit into your keeping at once; the (0, 0) md1 card printed above, kept once in executor carol's kit beside its re-mint lines, is the re-mint input: retire that copy when it lacks the fingerprints the printed one declares or when executor carol's kit already keeps an md1, else put it into that kit as its one md1; put the mk1 plates into executor carol's kit, since they show member (0, 0), where every pre-upgrade deposit sits",
    );
    let o = m13b_common::Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&["--heir-card", "bob=sealed", "--heir-card", "bob=open"])
        .run();
    code(&o, 2);
    has(&o, "`--heir-card` value 2: bob already has a card mode");
}

// ---- (2) §1a's passphrase note per mode ----------------------------------

/// Spec §1a (L3790-L3809, r112 I-1, r113 M-4): the note's wording in a
/// sealed and in an executor-mode heir kit that holds a seed.
#[test]
fn pr31_create_passphrase_note_sealed_and_executor() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let bob = kit_notes(&o, "bob");
    assert!(bob.contains(&SEALED_NOTE.to_owned()), "{bob:#?}");
    assert!(!bob.contains(&CARD_NOTE.to_owned()));
    assert!(kit_notes(&o, "alice").contains(&CARD_NOTE.to_owned()));
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    ok(&o);
    let bob = kit_notes(&o, "bob");
    assert!(bob.contains(&SEAT_KEY_NOTE.to_owned()), "{bob:#?}");
    assert!(!bob.contains(&SEALED_NOTE.to_owned()));
    assert!(!bob.contains(&CARD_NOTE.to_owned()));
}

/// Spec §1a (L3800-L3809): a `--no-fingerprints` card that keys no seat
/// does not count: a sealed heir kit gets the seat-key-only wording, and an
/// open heir's or the creator's kit no note; the seat-key line prints no
/// fingerprint (r112 M-1).
#[test]
fn pr31_create_passphrase_note_card_not_counting() {
    let o = no_fp(multi().roles(&ROLES)).run();
    ok(&o);
    let bob = kit_notes(&o, "bob");
    assert!(bob.contains(&SEAT_KEY_NOTE.to_owned()), "{bob:#?}");
    assert!(!bob.contains(&SEALED_NOTE.to_owned()));
    // No card note; since journeys r7 R7-2 (spec §1a), the kit's
    // `--seat-check` values with the plates it holds give the test instead.
    let n = kit_notes(&o, "alice");
    assert!(!n.contains(&CARD_NOTE.to_owned()));
    assert!(n.contains(&SC_VALUES_NOTE.to_owned()), "{n:#?}");
    // carol, a helper, holds no seed: no note.
    let n = kit_notes(&o, "carol");
    assert!(
        !n.iter().any(|l| l.contains("test passphrase guesses")),
        "{n:#?}"
    );
    let lines = seat_lines(&o, "bob");
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].contains("fingerprint"), "{}", lines[0]);
    let o = no_fp(multi().roles(&ROLES))
        .with(&["--heir-card", "bob=open"])
        .run();
    ok(&o);
    // An open heir's kit: no card note, the values note (spec §1a,
    // journeys r7 R7-2).
    let bob = kit_notes(&o, "bob");
    assert!(!bob.contains(&CARD_NOTE.to_owned()), "{bob:#?}");
    assert!(bob.contains(&SC_VALUES_NOTE.to_owned()), "{bob:#?}");
}

/// Spec §5c (r113 M-1): the `--no-fingerprints` print adds, per heir whose
/// card is sealed or with an executor, that their seat-key lines still
/// give the offline test; an open heir adds nothing.
#[test]
fn pr31_create_nofp_print_heir_clause() {
    let clause = "; heir bob's seat-key lines still carry their seats' xpubs, an offline test of each passphrase to whoever holds that kit (spec §1a)";
    let o = no_fp(multi().roles(&ROLES)).run();
    ok(&o);
    let l = line_starting(&o, "nothing on the card confirms ");
    assert!(
        l.ends_with(&format!(
            "and `upgrade` cannot seat two seeds that share a letter; beside the creator's seeds, those device records let a thief of the creator's kit test passphrase guesses offline: use a strong passphrase and never store it with the kit (spec §1a){clause}"
        )),
        "{l}"
    );
    // Spec PR 50 (§5c, journeys r6 R6-1): the plates clause stands after
    // `--accept-unconfirmed-seeds`, before the heir clause.
    assert!(
        l.contains("or pass `--accept-unconfirmed-seeds`; nothing on it ties an mk1 plate to this wallet either: "),
        "{l}"
    );
    let o = no_fp(multi().roles(&ROLES))
        .with(&["--heir-card", "bob=open"])
        .run();
    ok(&o);
    lacks(&o, clause);
}

// ---- (3) the hot-child warning --------------------------------------------

/// Spec §5c (L6807-L6815, r109 I-3): an heir listing `hot` in sealed or
/// executor mode is warned that the kit can watch and spend the cheap hot
/// wallet without opening the bag; in open mode it is not.
#[test]
fn pr31_create_hot_child_warning_sealed_heir() {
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
    // An executor-mode heir has no bag (spec PR 37,
    // `pr37_create_hot_child_warning_executor_heir`).
    for (mode, end) in [
        ("bob=sealed", " without opening the bag"),
        ("bob=executor:carol", ""),
    ] {
        let o = hot(mode);
        ok(&o);
        let e = err(&o);
        assert!(
            e.lines().any(
                |l| l.starts_with("warning: heir bob's kit holds hot child 24/")
                    && l.ends_with(&format!(
                        ": it can watch and spend the cheap hot wallet{end}"
                    ))
            ),
            "{mode}: {e}"
        );
    }
    let o = hot("bob=open");
    ok(&o);
    lacks(&o, "without opening the bag");
}

// ---- (4) `mr verify --seat-lines` ----------------------------------------

/// Spec §7 `verify` (L11885-L11913): the heir's seed passes against the
/// seat-key lines, the whole kit notes given as a file or the lines as text.
#[test]
fn pr31_verify_seat_lines_pass() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let notes = kit_notes(&o, "bob").join("\n");
    let file = scratch("pr31_bob_notes.txt", &notes);
    let c = seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]);
    for given in [file.as_str(), seat_lines(&o, "bob")[0].as_str()] {
        let v = verify_lines(&c, given);
        code(&v, 0);
        has(&v, "seed 1 → seat @2 (agrees with its seat-key line)");
        has(&v, "verify: passed");
    }
}

#[test]
fn m11_verify_flag_seat_lines() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let line = seat_lines(&o, "bob")[0].clone();
    let v = verify_lines(&seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]), &line);
    code(&v, 0);
    has(&v, "verify: passed");
}

#[test]
fn m11_verify_flag_network() {
    // `--seat-lines` checks the line's network against `--network`.
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let line = seat_lines(&o, "bob")[0].clone();
    let seeds = seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]);
    let v = mr(&["verify", "--seeds", &seeds, "--seat-lines", &line]);
    code(&v, 8);
    has(
        &v,
        "seat @2: the line's xpub is for signet, testnet and regtest, but `--network` is main: give the network of the kit's card",
    );
    // An origin path of the other coin type (the xpub's own network
    // matching) is refused too.
    let other = line.replace("/1'/", "/0'/");
    let v = verify_lines(&seeds, &other);
    code(&v, 8);
    has(
        &v,
        "seat @2: the line's origin path's coin type is for mainnet, but `--network` is testnet",
    );
}

/// Spec §7 `verify` (L11903-L11909): a wrong seed of the right letter, a
/// seed of another letter, and text with no seat-key line fail.
#[test]
fn pr31_verify_seat_lines_failures() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let line = seat_lines(&o, "bob")[0].clone();
    // A wrong seed with letter C: the line's fingerprint is no seed's.
    let wrong = seeds_arg(&[&other(2, "wrong")]);
    let v = verify_lines(&wrong, &line);
    code(&v, 1);
    has(
        &v,
        "seat @2: no given seed of letter C has the line's fingerprint ",
    );
    // The same without the fingerprint: it derives another xpub.
    let bare = line.split(", fingerprint ").next().unwrap().to_owned();
    let v = verify_lines(&wrong, &bare);
    code(&v, 1);
    has(
        &v,
        "seat @2: seed 1 derives another xpub: a wrong seed or passphrase (check the seed words and its passphrase (no passphrase was given)), a line copied wrong, or the card's key at this seat is not seed 1's (the card is wrong: deposit nothing to it)",
    );
    // A seed of another letter.
    let v = verify_lines(&seeds_arg(&[&SeedSpec::tag(1, m13a_common::TAG)]), &line);
    code(&v, 2);
    has(&v, "seat @2, letter C: no given seed has this letter");
    // No seat-key line.
    let v = verify_lines(
        &seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]),
        "set id 0123\nnetwork: testnet",
    );
    code(&v, 2);
    has(&v, "mr: no seat-key line given");
    // A given seed that agrees with no line is skipped, not failed (spec
    // PR 37, `pr37_verify_seat_lines_skips_unused_seed`).
    let both = seeds_arg(&[
        &SeedSpec::tag(2, m13a_common::TAG),
        &SeedSpec::tag(1, m13a_common::TAG),
    ]);
    let v = verify_lines(&both, &line);
    code(&v, 0);
    has(
        &v,
        "seed 2 (letter B) agrees with no seat-key line: not checked here",
    );
    // A malformed seat-key line is named by its number, never quoted.
    let v = verify_lines(
        &seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]),
        "notes\nseat key: seat @2 (letter C): origin path m/zz-secret",
    );
    code(&v, 2);
    has(&v, "`--seat-lines` line 2: not a seat-key line");
    lacks(&v, "zz-secret");
}

/// Spec §7 `verify` (L11909-L11911): a card, `--keys`, `--digest`,
/// `--set-id` or `--against` given with `--seat-lines` is refused.
#[test]
fn pr31_verify_seat_lines_refuses_a_card() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let line = seat_lines(&o, "bob")[0].clone();
    let card = card_strings(&o);
    let seeds = seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]);
    let want = "mr: `--seat-lines` reads no card: give it with `--seeds` alone";
    let mut with_card = vec!["verify".to_owned()];
    with_card.extend(card.iter().cloned());
    with_card.extend(
        [
            "--network",
            "testnet",
            "--seeds",
            &seeds,
            "--seat-lines",
            &line,
        ]
        .map(str::to_owned),
    );
    let v = mr(&with_card);
    code(&v, 64);
    has(&v, want);
    let record = multi().record(2);
    for extra in [
        vec!["--keys", record.as_str()],
        vec!["--digest", "0011223344556677"],
        vec!["--set-id", "0011223344556677"],
        vec!["--against", "md1qqqq"],
    ] {
        let mut a = vec![
            "verify",
            "--network",
            "testnet",
            "--seeds",
            &seeds,
            "--seat-lines",
            &line,
        ];
        a.extend(extra.iter());
        let v = mr(&a);
        code(&v, 64);
        has(&v, want);
    }
}

/// Spec §7 `verify` (L11893-L11897, r109 I-5): the hot seat's line passes
/// from the hot child's own words, of the child's letter.
#[test]
fn pr31_verify_seat_lines_hot_seat_from_child_words() {
    let o = Cr::new(
        "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
    )
    .with(&["--delta-blocks", "52560"])
    .roles(&["alice=creator:A", "bob=heir:C,hot"])
    .hot_seat(1)
    .seeds_of(&[0, 2])
    .with(&["--hot", "@1", "--hot-child", "A:24", "--first-hot-child", "A"])
    .run_in("Alice's phone\n");
    ok(&o);
    let lines = seat_lines(&o, "bob");
    assert_eq!(lines.len(), 2, "{lines:#?}");
    let hot = lines
        .iter()
        .find(|l| l.starts_with("seat key: seat @1 (hot child 24/"))
        .expect("hot seat line");
    let index: u32 = hot["seat key: seat @1 (hot child 24/".len()..]
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(hot.contains(" of seed A, letter "), "{hot}");
    let child = SeedSpec::tag(0, m13a_common::TAG)
        .seed()
        .unwrap()
        .bip85_child(ChildLength::Words24, index)
        .unwrap();
    let words = child.words_text();
    let seeds = format!(
        "{},{}",
        ms1_of(&SeedSpec::tag(2, m13a_common::TAG)),
        words.as_str()
    );
    let v = verify_lines(&seeds, &lines.join("\n"));
    code(&v, 0);
    has(&v, "seed 1 → seat @2 (agrees with its seat-key line)");
    has(&v, "seed 2 → seat @1 (agrees with its seat-key line)");
    // The words never reach stdout.
    assert!(!out(&v).contains(words.as_str()));
}

/// Spec §5c (r112 M-1) and §7 `verify` (L11896-L11902): on a
/// `--no-fingerprints` card the line has no fingerprint and the xpub alone
/// decides; a plate read in the wrong list is found by the xpub (§1a,
/// L3674-L3677) and refused with the hint.
#[test]
fn pr31_verify_seat_lines_by_xpub() {
    let o = no_fp(multi().roles(&ROLES)).run();
    ok(&o);
    let line = seat_lines(&o, "bob")[0].clone();
    assert!(!line.contains("fingerprint"));
    let v = verify_lines(&seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]), &line);
    code(&v, 0);
    has(&v, "seed 1 → seat @2 (agrees with its seat-key line)");
}

/// Spec §1a (L3674-L3677): a `0x00` plate whose English reading agrees
/// with no line, while its reading in another list has the line's
/// fingerprint, is refused with the hint.
#[test]
fn pr31_verify_seat_lines_language_search() {
    use mr_codec::seeds::SeedLanguage;
    // Bob's seat C is filled by the Spanish reading of a test entropy.
    let spec = SeedSpec::tag(2, m13a_common::TAG);
    let english = spec.seed().unwrap();
    let spanish = english.in_language(SeedLanguage::Spanish).unwrap();
    // Find a Spanish reading with letter C's entropy (the letter is the
    // entropy's, so the same in every list).
    assert_eq!(spanish.letter(), 2);
    let mut c = multi().roles(&ROLES);
    let p = c.path(2);
    let dp: bitcoin::bip32::DerivationPath = p.parse().unwrap();
    let xpub = spanish.xpub_at(&dp, mr_codec::Network::Testnet).unwrap();
    c.record_over.insert(
        2,
        format!(
            "[{}/{}]{xpub}",
            spanish.master_fingerprint(),
            p.trim_start_matches("m/")
        ),
    );
    let o = c.run();
    ok(&o);
    let line = seat_lines(&o, "bob")[0].clone();
    let v = verify_lines(&ms1_of(&spec), &line);
    code(&v, 1);
    has(
        &v,
        "seed 1 matches seat 2 when read as Spanish: rerun with `--seed-language 1=spanish --accept-seed-language 1`",
    );
    // On a line without its fingerprint, the xpub finds it.
    let bare = line.split(", fingerprint ").next().unwrap().to_owned();
    let v = verify_lines(&ms1_of(&spec), &bare);
    code(&v, 1);
    has(&v, "seed 1 matches seat 2 when read as Spanish");
    // Read as Spanish, it passes.
    let v = mr(&[
        "verify",
        "--network",
        "testnet",
        "--seeds",
        &ms1_of(&spec),
        "--seed-language",
        "1=spanish",
        "--accept-seed-language",
        "1",
        "--seat-lines",
        &line,
    ]);
    code(&v, 0);
}

// ---- (5) the closing checklist ---------------------------------------------

/// Spec §6 "Unengraved sets" (L9581-L9591, L9624-L9626): the open-heir
/// line, the seat-line check with the sealing clause, and the digest
/// line's parenthetical.
#[test]
fn pr31_create_checklist_heir_lines() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let digest = line_starting(&o, "card digest: ")["card digest: ".len()..].to_owned();
    let cl = checklist(&o);
    let at = cl
        .iter()
        .position(|l| {
            l == "each co-signer, and each heir whose card is open, runs `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED) at their kit, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments their kit notes give, each with its flag"
        })
        .expect("open-heir line");
    assert_eq!(
        cl[at + 1],
        "each heir whose card is sealed or with an executor runs `mr verify --network testnet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED) at their kit, without opening the bag; seal each heir's bag only after your own run above passes with that bag's mk1 plates in `--keys`"
    );
    assert!(cl.iter().any(|l| l.ends_with(&format!(
        "check each kit's card with `mr verify MR1_CARD --network testnet --digest {digest}` (a sealed heir's card by the creator before sealing its bag, and by the heir once it is opened, §5c) before the first deposit; in a re-mint, only once the card check above passed with your kit's digest"
    ))), "{cl:#?}");
    // An executor-mode heir: the seat-line check, no bag clause, no
    // parenthetical.
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    ok(&o);
    let cl = checklist(&o);
    assert!(cl.contains(&"each heir whose card is sealed or with an executor runs `mr verify --network testnet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED) at their kit".to_owned()), "{cl:#?}");
    assert!(!cl.iter().any(|l| l.contains("sealing its bag")));
    // An open heir: neither.
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=open"])
        .run();
    ok(&o);
    lacks(&o, "--seat-lines");
    lacks(&o, "sealing its bag");
}

/// Spec §6 (L9603-L9609): the passphrase step of a seed held only by sealed
/// or executor-mode heirs compares the signer's xpub with each seat-key
/// line; a loose-card holder (here the creator, whole-diff review M-2) gets
/// the card form too, the step being per holder.
#[test]
fn pr31_create_checklist_passphrase_clause() {
    // Item 10 (c): one clause for every holder; no seat, card or hot-parent form.
    let clause = "seed 1 (letter C) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds";
    let step = |c: &Cr, extra: &[&str]| {
        let o = c
            .clone()
            .with(extra)
            .seeds_of(&[2])
            .with(&["--passphrase", "1=-"])
            .run_in("pr31-pw\npr31-pw\n");
        ok(&o);
        let cl = checklist(&o);
        cl.iter()
            .find(|l| l.starts_with("seed 1 (letter C) has a passphrase"))
            .unwrap_or_else(|| panic!("{cl:#?}"))
            .clone()
    };
    // Held by a sealed heir alone (the creator holds A and B).
    let mut c = multi().roles(&["alice=creator:A,B", "bob=heir:C"]);
    c.owners[2] = SeedSpec(format!("{}#pr31-pw", SeedSpec::tag(2, m13a_common::TAG).0));
    assert_eq!(step(&c, &[]), clause);
    // Held by the creator too: the same clause.
    let mut c = multi().roles(&["alice=creator:A,B,C", "bob=heir:C"]);
    c.owners[2] = SeedSpec(format!("{}#pr31-pw", SeedSpec::tag(2, m13a_common::TAG).0));
    assert_eq!(step(&c, &[]), clause);
    // An open heir holds a loose card: the same clause.
    assert_eq!(step(&c, &["--heir-card", "bob=open"]), clause);
}

/// Spec §5c (L6489-L6495): a typed letter no given seed confirms, whose
/// seed only a sealed or executor-mode heir holds, names the seat-line
/// check; the creator's seats keep the card form.
#[test]
fn pr31_create_typed_letter_names_seat_key_check() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let l = line_starting(&o, "seat 2: letter C typed, not checked against a seed");
    assert!(
        l.ends_with(": the holder of that seed must run `mr verify --network testnet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds) at their kit before the first deposit"),
        "{l}"
    );
    let l = line_starting(&o, "seat 0: letter A typed, not checked against a seed");
    assert!(
        l.contains(
            "`mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"
        ),
        "{l}"
    );
    let o = multi()
        .roles(&ROLES)
        .with(&["--heir-card", "bob=open"])
        .run();
    ok(&o);
    let l = line_starting(&o, "seat 2: letter C typed, not checked against a seed");
    assert!(l.contains("--keys THEIR_KIT_PLATES"), "{l}");
}

// ---- (6) the order of a move and the history print ------------------------

/// Spec §5c *Moves, re-mints and labels* (L6869-L6891, r109 I-1): the
/// printed order of a move and the hot-child history print add the line
/// when the run has a sealed or executor-mode heir.
#[test]
fn pr31_create_move_line() {
    let mut other_set = Cr::new(MULTI);
    other_set.owners = (0..3).map(|j| SeedSpec::tag(j, "other")).collect();
    let o = other_set.clone().run();
    ok(&o);
    let s = card_strings(&o).join(" ");
    let mut c = multi().roles(&ROLES);
    c.sibling = vec!["--sibling".into(), s.clone()];
    let o = c.clone().run();
    ok(&o);
    let ls = lines(&o);
    let at = ls
        .iter()
        .position(|l| l.starts_with("the order of a move from set "))
        .unwrap();
    assert!(ls[at + 4].starts_with("  (4) "));
    assert!(ls[at + 5].starts_with("  at every kit, write the new set id"));
    assert_eq!(ls[at + 6], format!("  {MOVE_LINE}"));
    let o = c.with(&["--heir-card", "bob=open"]).run();
    ok(&o);
    lacks(&o, MOVE_LINE);
    // A sibling on other origin paths: the history print and the line.
    let mut far = other_set;
    for j in 0..3 {
        far.rounds.insert(j, 1);
    }
    let o = far.run();
    ok(&o);
    let s = card_strings(&o).join(" ");
    let mut c = multi().roles(&ROLES);
    c.sibling = vec!["--sibling".into(), s];
    let o = c.run();
    ok(&o);
    let ls = lines(&o);
    let at = ls
        .iter()
        .position(|l| l.contains("given on other origin paths"))
        .unwrap();
    assert!(ls[at + 1].starts_with("at every kit, write the new set id"));
    assert_eq!(ls[at + 2], MOVE_LINE);
}

// ---- review minors (M-1) ---------------------------------------------------

/// Spec §1a (r113 M-4; whole-diff review M-1): the card counts only when it
/// carries a fingerprint, or a Pubkeys TLV xpub, of a seat the kit's own
/// seeds fill. Here seat @2's record has fingerprint 00000000 and no seat is
/// stored as an xpub: bob's open kit gets no card-counts warning and his
/// sealed kit the seat-key-only wording.
#[test]
fn pr31_create_passphrase_note_zero_fingerprint_seat() {
    let mut c = multi().roles(&ROLES);
    c.record_fingerprints = false;
    let zero = c.record(2);
    c.record_fingerprints = true;
    c.record_over.insert(2, zero);
    // Re-pinned by JF8 Part E (spec PR 67 (10)'s kept changes, PR 69 (1)): a
    // typed letter at a seat the card declares `00000000` for and does not
    // key needs `--accept-typed-letter` (`--word1` lifts nothing there).
    c.extra
        .extend(["--accept-typed-letter".to_owned(), "@2".to_owned()]);
    let o = c.clone().with(&["--heir-card", "bob=open"]).run();
    ok(&o);
    // No card note; the values note instead (spec §1a, journeys r7 R7-2).
    let bob = kit_notes(&o, "bob");
    assert!(!bob.contains(&CARD_NOTE.to_owned()), "{}", all(&o));
    assert!(bob.contains(&SC_VALUES_NOTE.to_owned()), "{}", all(&o));
    let o = c.run();
    ok(&o);
    let bob = kit_notes(&o, "bob");
    assert!(bob.contains(&SEAT_KEY_NOTE.to_owned()), "{bob:#?}");
    assert!(!bob.contains(&SEALED_NOTE.to_owned()));
}

// ---- review minors (N-4, N-5, N-6) ----------------------------------------

/// Whole-diff review N-6: `upgrade` shares `build_kits` with `create`, so a
/// sealed or executor-mode heir listing `hot` gets the same warning there
/// (spec §5c L6807-L6815), and an open heir none.
#[test]
fn pr31_upgrade_hot_child_warning_sealed_heir() {
    let up = |roles: &[&str], mode: &str| {
        let mut u = m13b_common::Up::new(
            "tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})",
        );
        u.owners[2] = SeedSpec::tag(7, m13b_common::TAG);
        let a = mr_codec::tip::anchor(mr_codec::Network::Testnet).unwrap();
        u.tip = (1_270_000, a.time + (1_270_000 - a.height) * 600);
        let parent = u.owners[0].clone();
        u.hot(1, parent)
            .roles(roles)
            .with(&["--heir-holds-hot-path", "--heir-card", mode])
            .run_in("Alice's phone\n")
    };
    let roles = ["alice=creator:A", "bob=heir:H,hot", "carol=helper"];
    // An executor-mode heir has no bag (spec PR 37).
    for (mode, end) in [
        ("bob=sealed", " without opening the bag"),
        ("bob=executor:carol", ""),
    ] {
        let o = up(&roles, mode);
        code(&o, 0);
        let e = err(&o);
        assert!(
            e.lines().any(
                |l| l.starts_with("warning: heir bob's kit holds hot child 24/")
                    && l.ends_with(&format!(
                        ": it can watch and spend the cheap hot wallet{end}"
                    ))
            ),
            "{mode}: {e}"
        );
    }
    let o = up(&roles, "bob=open");
    code(&o, 0);
    lacks(&o, "without opening the bag");
}

/// Whole-diff review N-5: a `--seat-lines` file over 1 MiB is refused
/// unread past the bound; one under it still reads.
#[test]
fn pr31_verify_seat_lines_file_size_cap() {
    let o = multi().roles(&ROLES).run();
    ok(&o);
    let notes = kit_notes(&o, "bob").join("\n");
    let c = seeds_arg(&[&SeedSpec::tag(2, m13a_common::TAG)]);
    let big = scratch("pr31_cap_big.txt", &"x".repeat((1 << 20) + 1));
    let v = verify_lines(&c, &big);
    code(&v, 2);
    has(&v, "`--seat-lines`: the file is over 1 MiB");
    let small = scratch("pr31_cap_small.txt", &notes);
    let v = verify_lines(&c, &small);
    code(&v, 0);
    has(&v, "verify: passed");
}

/// Spec §18 item 6: a kit's `mr export` line carries `--accept-unconfirmed-seeds`
/// after THEIR_KIT_SEAT_CHECKS, with its gloss, exactly when that kit's notes
/// give no `--seat-check` value and a seat the kit's seeds fill is one the card
/// neither keys nor declares a fingerprint other than `00000000` for. Reached
/// by an `upgrade` of an md1 that keys seat @0 and declares `00000000` for the
/// heir's seat @1 (a fresh `create` keys no seat, so every kit with an unheld
/// seat gets a value there).
#[test]
fn pp_rv_kit_export_line_accepts_when_nothing_confirms() {
    let run = |mode: &str, keyed: &[u8]| {
        let mut up =
            m13b_common::Up::new(m13b_common::OH).roles(&["alice=creator:A", "bob=heir:B"]);
        up.keyed = keyed.to_vec();
        up.fp_over.insert(1, Some([0; 4]));
        let r = up.record(1);
        let (_, rest) = r.split_once('/').unwrap();
        up.record_over.insert(1, format!("[00000000/{rest}"));
        let owners = up.owners.clone();
        let o = up
            .with(&["--heir-card", &format!("bob={mode}")])
            .accept_letters()
            .run();
        (owners, r, o)
    };
    let flag = "THEIR_KIT_SEAT_CHECKS --accept-unconfirmed-seeds --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED; `--accept-unconfirmed-seeds` because nothing on this card checks your seed at seat @1: check it first, with its passphrase, by the `mr verify` line your kit notes give for it)";
    let plain =
        "THEIR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED)";
    // Open heir's kit notes, and the sealed heir's bag label: no value, flag.
    for mode in ["open", "sealed"] {
        let (_, _, o) = run(mode, &[0]);
        code(&o, 0);
        has(&o, flag);
        lacks(&o, plain);
    }
    // The same card with seat @0 unkeyed: the heir's kit gives seat @0's
    // value, so nothing needs the flag.
    for mode in ["open", "sealed"] {
        let (_, _, o) = run(mode, &[]);
        code(&o, 0);
        has(&o, plain);
        lacks(&o, "THEIR_KIT_SEAT_CHECKS --accept-unconfirmed-seeds");
    }
    // Run what you print (architect P3b Q2): the open heir's `mr export`
    // command, as printed, through the shell, its placeholders filled from
    // bob's kit (the card, his mk1 plate of seat @0, no `--seat-check`
    // value: his notes give none) and his own seed at its seeds prompt.
    // The flag lets it run: exit 0, item 6's warning once, and seat @1's
    // key, from his seed, in the descriptors.
    let (owners, record, o) = run("open", &[0]);
    code(&o, 0);
    let t = out(&o);
    let lines: Vec<&str> = t
        .lines()
        .filter(|l| l.contains("to find this set's funds, run "))
        .collect();
    assert_eq!(lines.len(), 1, "{t}");
    let cmd = lines[0]
        .split('`')
        .find(|c| c.starts_with("mr export "))
        .expect("the kit's `mr export` command");
    assert!(cmd.contains(" --accept-unconfirmed-seeds "), "{cmd}");
    assert!(crate::jf8_runprint::kit_values(&o, "bob").is_empty());
    let plates: Vec<String> = crate::jf8_runprint::kit_plates(&o, "bob")
        .iter()
        .map(|p| format!("\"{p}\""))
        .collect();
    assert_eq!(plates.len(), 1, "{t}");
    let filled = cmd
        .replace("MR1_CARD", &crate::m13a_common::card_strings(&o).join(" "))
        .replace("THEIR_KIT_MK1_PLATES", &plates.join(" "))
        .replace(" THEIR_KIT_SEAT_CHECKS", "")
        .replace("HEIGHT", "1000000")
        .replace("TIME", "1900000000");
    let rest = filled.strip_prefix("mr ").expect("an mr command");
    let mut child = std::process::Command::new("sh")
        .args(["-c", &format!("\"$MR_BIN\" {rest}")])
        .env("MR_BIN", env!("CARGO_BIN_EXE_mr"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("run sh");
    {
        use std::io::Write;
        let mut i = child.stdin.take().expect("stdin");
        let _ = i.write_all(format!("{}\n\n", ms1_of(&owners[1])).as_bytes());
    }
    let v = child.wait_with_output().expect("wait for sh");
    code(&v, 0);
    assert_eq!(
        err(&v)
            .matches("warning: nothing on this card checks these seeds: ")
            .count(),
        1,
        "{filled}\n{}",
        err(&v)
    );
    // Seed B's own fingerprint and seat @1's path (the record the card was
    // made from, before its fingerprint was zeroed) key the descriptors.
    let origin = record[1..]
        .split_once(']')
        .expect("record")
        .0
        .replace('\'', "h");
    assert!(
        out(&v).contains(&format!("[{origin}]")),
        "{filled}\n{}",
        out(&v)
    );
}
