//! M13a stage 4: `mr create`'s roles, kits and bundle list (spec §3 "Bundle
//! list", §4, §5c "Kits by role", "Extra plates", §7 `create`): the kit
//! prints, the creator's ordered kit-note run, the extra plates' `mk
//! encode` commands, the bundle entries with their prints, the 16-entry
//! cap and the permanence line.
//!
//! Every key is a record of a public test seed (see `m13a_common`).

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;

/// The lines of kit `name`'s notes (the indented lines under its
/// `notes:`).
fn kit_notes(o: &std::process::Output, name: &str) -> Vec<String> {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{}", all(o)));
    let notes = at
        + ls[at..]
            .iter()
            .position(|l| l == "  notes:")
            .expect("notes");
    ls[notes + 1..]
        .iter()
        .take_while(|l| l.starts_with("    "))
        .map(|l| l[4..].to_owned())
        .collect()
}

fn multi() -> Cr {
    Cr::new(MULTI)
}

#[test]
fn m13a_create_flag_role() {
    let o = multi()
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .run();
    ok(&o);
    assert!(lines(&o).contains(&"kit alice (creator):".to_owned()));
    assert!(lines(&o).contains(&"kit bob (heir):".to_owned()));
    assert!(lines(&o).contains(&"kit carol (helper):".to_owned()));
    let ls = lines(&o);
    let bob = ls.iter().position(|l| l == "kit bob (heir):").unwrap();
    assert_eq!(ls[bob + 1], "  ms1 plates: seed C");
    assert_eq!(ls[bob + 2], "  mk1 plates: seats @0, @1");
    let carol = ls.iter().position(|l| l == "kit carol (helper):").unwrap();
    assert_eq!(ls[carol + 1], "  ms1 plates: none");
    assert_eq!(ls[carol + 2], "  mk1 plates: seats @0, @1, @2");
    // A malformed role is refused.
    let o = multi().roles(&["alice=boss:A"]).run();
    code(&o, 2);
    has(
        &o,
        "mr: `--role` value 1: unknown role (creator, heir, cosigner, executor or helper); write `--role NAME=ROLE[:LETTERS]`",
    );
}

#[test]
fn m13a_create_role_mandatory() {
    // No --role at all.
    let mut c = multi();
    c.roles = Some(Vec::new());
    let o = c.run();
    code(&o, 64);
    has(
        &o,
        "create needs a --role per participant: NAME=creator|heir|cosigner|executor:SEEDS, NAME=creator, NAME=executor or NAME=helper",
    );
    // A seat whose seed no role lists.
    let o = multi().roles(&["alice=creator:A,B"]).run();
    code(&o, 2);
    has(&o, "seed C");
    lacks(&o, "card:");
    // One role per participant.
    let o = multi().roles(&["alice=creator:A,B", "alice=heir:C"]).run();
    code(&o, 2);
    has(
        &o,
        "role alice=heir: alice is the creator, and the creator holds no other role: give alice one `--role` value, `alice=creator:LETTERS` with every seed alice's kit holds, or, when `--root` or `--root-letters` lets alice regrow a spending path of every refuge, `alice=creator`",
    );
}

#[test]
fn m13a_create_no_heir_file() {
    let o = multi().roles(&["alice=creator:A,B", "bob=heir:C"]).run();
    ok(&o);
    // The heir file is never part of a kit: no kit lists it, and no line
    // asks for one.
    for l in lines(&o) {
        if l.starts_with("  ms1 plates:") || l.starts_with("  mk1 plates:") {
            assert!(!l.contains("heir"), "{l}");
        }
        // The sealed heir's privacy line (spec PR 31, §7 `create`
        // L11104-L11106) compares the bag with the heir file and asks for
        // none.
        if l.trim_start() == mr_codec::kits::SEALED_PRIVACY_NOTE {
            continue;
        }
        assert!(
            !l.contains("--heir-file") && !l.contains("heir file:"),
            "{l}"
        );
    }
}

#[test]
fn m13a_create_print_kit_gains_no_plate() {
    let line = "your kit gains no mk1 plate: engrave this card and put it in every kit before the first deposit";
    let o = multi().run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l == line));
    let o = multi().roles(&["alice=creator:A,B", "bob=heir:C"]).run();
    ok(&o);
    lacks(&o, line);
}

#[test]
fn m13a_create_print_heir_kit_cannot_restore() {
    let o = multi()
        .roles(&["alice=creator:A,B", "bob=heir:C"])
        .with(&["--bundle-account", "A:84:0"])
        .run();
    ok(&o);
    assert!(
        kit_notes(&o, "bob")
            .iter()
            .any(|n| n == "A:84:0: not restorable from this kit: this account has no heir path")
    );
    // The kit that holds seed A restores it.
    assert!(
        !kit_notes(&o, "alice")
            .iter()
            .any(|n| n.starts_with("A:84:0: not restorable"))
    );
}

const CREATOR_RUN: [&str; 4] = [
    "letters should be distinct across every seed an heir will hold together, not just this card's: the heir gives `export` the seeds of several cards at once, and `create` cannot see other cards' seeds",
    "a seed made with a chosen letter: choose at most 128 bits of a 24-word seed (at most 11 whole words, 121 bits), 96 of 21 words, 64 of 18 and 32 of 15, so that at least 128 bits stay random; `mr` cannot see which bits were chosen",
    "secrets on no plate: the BIP-39 passphrase of each seed that has one, and every device PIN; the heir needs them from you",
    "never store the ms1 plate of a passphrase-protected seed with that seed's mk1 plate or with a card that carries its fingerprint: each gives an offline test of passphrase guesses",
];

const PRIVACY: &str = "whoever holds this kit can see every address and balance of this set, now and in future, as with the heir file";

#[test]
fn m13a_create_kitnote_placement_creator_lines() {
    let o = multi().roles(&["alice=creator:A,B", "bob=heir:C"]).run();
    ok(&o);
    let n = crate::fj1_common::without_refuges(&kit_notes(&o, "alice"));
    // After the hand-out consents, in order, and then privacy.
    let last_consent = n
        .iter()
        .rposition(|l| l.starts_with("slot ") && l.contains(": a hand-out needs"))
        .expect("consents");
    for (k, want) in CREATOR_RUN.iter().enumerate() {
        assert_eq!(n[last_consent + 1 + k], *want);
    }
    assert_eq!(n[last_consent + 5], PRIVACY);
    // No other kit carries them.
    let b = crate::fj1_common::without_refuges(&kit_notes(&o, "bob"));
    for want in CREATOR_RUN {
        assert!(!b.iter().any(|l| l == want));
    }
    // The block table ends every kit's notes but for fold J slice J3's kit
    // lines after it (spec §5f *Kit notes*): AT72 and AT73 in the
    // creator's kit (a card with room), AT73 in the heir's.
    assert_eq!(
        n[n.len() - 3..],
        [
            "P: useless … zoo",
            "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card",
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ]
    );
    assert_eq!(
        b[b.len() - 2..],
        [
            "P: useless … zoo",
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ]
    );
}

#[test]
fn m13a_create_print_letters_distinct_rule() {
    let o = multi().run();
    ok(&o);
    assert!(kit_notes(&o, "alice").iter().any(|l| l == CREATOR_RUN[0]));
}

#[test]
fn m13a_create_print_chosen_cap() {
    let o = multi().run();
    ok(&o);
    let n = kit_notes(&o, "alice");
    let a = n.iter().position(|l| l == CREATOR_RUN[0]).unwrap();
    assert_eq!(n[a + 1], CREATOR_RUN[1]);
}

#[test]
fn m13a_create_print_secrets_on_no_plate() {
    let o = multi().run();
    ok(&o);
    let n = kit_notes(&o, "alice");
    let a = n.iter().position(|l| l == CREATOR_RUN[1]).unwrap();
    assert_eq!(n[a + 1], CREATOR_RUN[2]);
}

#[test]
fn m13a_create_print_storage_apart() {
    let o = multi().run();
    ok(&o);
    let n = kit_notes(&o, "alice");
    let a = n.iter().position(|l| l == CREATOR_RUN[2]).unwrap();
    assert_eq!(n[a + 1], CREATOR_RUN[3]);
}

#[test]
fn m13a_create_print_seatless_letter_rule() {
    let o = multi().with(&["--bundle-account", "F:86:1"]).run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l
        == "  F:86:1: letter F fills no seat, so nothing on the card ties it to a key: a letter names one seed only while letters stay distinct across every seed the heir holds together (§5c)"));
    // Not beside a seat's letter.
    let o = multi().with(&["--bundle-account", "A:84:0"]).run();
    ok(&o);
    // (The seed rehearsal line's reference says "a hot child's parent that
    // fills no seat" in every kit, so the needle names the letter.)
    lacks(&o, "letter A fills no seat");
}

#[test]
fn m13a_create_flag_bundle_account() {
    let o = multi()
        .with(&[
            "--bundle-account",
            "held:84:0",
            "--bundle-account",
            "B:44:3",
        ])
        .run();
    ok(&o);
    let card = minted(&o, mr_codec::Network::Testnet);
    let entries: Vec<String> = card
        .header
        .bundle
        .clone()
        .unwrap()
        .iter()
        .map(mr_codec::kits::entry_text)
        .collect();
    // Written in the encoded order, whatever order given.
    assert_eq!(entries, ["B:44:3", "held:84:0"]);
    // A malformed entry.
    let o = multi().with(&["--bundle-account", "Z:84:0"]).run();
    code(&o, 2);
    has(&o, "`--bundle-account` value 1: expected SEED:PURPOSE:N");
    let o = multi().with(&["--bundle-account", "A:85:0"]).run();
    code(&o, 2);
    has(
        &o,
        "mr: `--bundle-account` value 1: expected SEED:PURPOSE:N, SEED a letter A … P or `held`, PURPOSE 44, 49, 84 or 86, N an account number",
    );
}

#[test]
fn m13a_create_bundle_over16_refused() {
    let mut args: Vec<String> = Vec::new();
    for n in 0..17 {
        args.push("--bundle-account".into());
        args.push(format!("A:84:{n}"));
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = multi().with(&refs).run();
    code(&o, 2);
    has(&o, "the bundle list holds at most 16 entries: 17 given");
    lacks(&o, "card:");
    // Repeated flags merge first (printed once): 16 distinct entries pass.
    let mut args: Vec<String> = Vec::new();
    for n in 0..16 {
        args.push("--bundle-account".into());
        args.push(format!("A:84:{n}"));
    }
    args.extend(["--bundle-account".into(), "A:84:3".into()]);
    args.extend(["--bundle-account".into(), "A:84:3".into()]);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = multi().with(&refs).run();
    ok(&o);
    let merged: Vec<String> = lines(&o)
        .into_iter()
        .filter(|l| l == "`--bundle-account A:84:3` is given twice: listed once")
        .collect();
    assert_eq!(merged.len(), 1);
}

#[test]
fn m13a_create_print_bundle_permanent() {
    let line = "this list can never change for this set: list now every card and account you expect to hold, and name older cards from each newer card";
    let o = multi().with(&["--bundle-account", "A:84:0"]).run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l == line));
    let o = multi().run();
    ok(&o);
    lacks(&o, line);
}

#[test]
fn m13a_create_print_entry_held() {
    let o = multi().with(&["--bundle-account", "held:84:0"]).run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l
        == "  held:84:0: keep the seeds this entry must cover, with the card's own seeds, to 16 or fewer; an heir holding more runs `export` once per group of at most 16 seeds"));
}

#[test]
fn m13a_create_print_entry_nonchild() {
    let o = multi()
        .with(&[
            "--bundle-account",
            "A:84:0",
            "--bundle-account",
            "held:86:0",
        ])
        .run();
    ok(&o);
    let ls = lines(&o);
    assert!(ls.iter().any(|l| l
        == "  A:84:0: covers seed A only, not its BIP-85 children: a child you use at any index, 0 … 15 included, needs its own entry by its own letter (`--accept-12-word N` for a 12-word child); a child in use at 0 … 15 whose letter is already taken on the card cannot be named: sweep it to a new child at index 16 or higher whose letter is free"));
    assert!(ls.iter().any(|l| l.starts_with(
        "  held:86:0: covers every seed you give `export` (at most 16) only, not their BIP-85 children:"
    )));
}

#[test]
fn m13a_create_print_c1_mk_encode() {
    // A creator-only 2-of-3: one extra plate per seat.
    let c = multi();
    let o = c.run();
    ok(&o);
    let stub = line_starting(&o, "(0, 0) stub: ");
    let stub = &stub["(0, 0) stub: ".len()..][..8];
    let ls = lines(&o);
    for j in 0..3u32 {
        let rec = c.record(j);
        let (origin, xpub) = rec.split_once(']').unwrap();
        let fp = &origin[1..9];
        let want = format!(
            "extra plate for seat @{j}: `mk encode --xpub {xpub} --origin-fingerprint {fp} --origin-path \"{}\" --policy-id-stub {stub}`",
            c.path(j)
        );
        assert!(ls.contains(&want), "{want}");
    }
    assert!(ls.contains(&"0 kit mk1 plates + 3 extra plates".to_owned()));
    // An heir's kit holds the other seats' plates: no extra plate, and a
    // command for every kit plate (spec §7 L9140; errata E51 item 2, which
    // reverses this row's former "no command" reading).
    let o = multi().roles(&["alice=creator:A,B", "bob=heir:C"]).run();
    ok(&o);
    lacks(&o, "extra plate for seat");
    let ls = lines(&o);
    for (j, kit) in [(0u32, "bob"), (1, "bob"), (2, "alice")] {
        let rec = c.record(j);
        let (origin, xpub) = rec.split_once(']').unwrap();
        let fp = &origin[1..9];
        let want = format!(
            "kit mk1 plate for seat @{j}: `mk encode --xpub {xpub} --origin-fingerprint {fp} --origin-path \"{}\" --policy-id-stub {stub}` (kit {kit})",
            c.path(j)
        );
        assert!(ls.contains(&want), "{want}");
    }
}

#[test]
fn m13a_create_print_keep_old_extra_plates() {
    let base = "if this set replaces another, keep the old set's extra plates, if it minted any, at their places until `mr export` on the old card finds nothing (§4)";
    let o = multi().run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l
        == &format!("{base}; store this set's at the places printed for each, which may differ from the old set's")));
    let o = multi().roles(&["alice=creator:A,B", "bob=heir:C"]).run();
    ok(&o);
    assert!(lines(&o).iter().any(|l| l == base));
}
