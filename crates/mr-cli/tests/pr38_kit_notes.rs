//! Spec PR 38 (the desktop app's spec asks, §9 Q43 to Q45; reviewed
//! r143-r146, merged `c3b90a1`), Build impact (1) and (3): `create` and
//! `upgrade` print the ms1 restore note (§7 `create`, *The ms1 restore
//! note*) word for word and once in the notes of every kit that holds an
//! ms1 plate, and in no other kit. Build impact (2), the `--seed-language`
//! kit note's letter, is pinned in `m10a_kits.rs`
//! (`pr38_kitnote_seed_language_names_letter`).
//!
//! Every seed is a public test seed (see `m13a_common`). Spec line numbers
//! are of the spec at `c3b90a1`.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::*;

/// The note as the spec quotes it (§7 `create`, L11909-L11939), joined.
const NOTE: &str = "to put a seed on a signer, enter its words, never its ms1 string: decode the plate to its words offline (on the offline computer, in a shell started with history off, `ms decode -`, then type the plate's string and end with Ctrl-D on a line of its own (end of input); never the string on the command line, which ms-cli has refused since 0.17.0 after the shell has saved it; or by hand, below) and, on a new or empty signer and on no other unless its own seed is backed up, use the signer's import by words (a Coldcard takes 12, 18 or 24 English words; a 15- or 21-word seed, or one in another list, needs another signer). Never use a Coldcard's Import Codex32, or any codex32 import, on an ms1 plate: it reads an ms string as a raw master secret, not as words; Coldcard refuses these plates' lengths, and a string it took would restore another wallet. By hand: ignore spaces and hyphens, read upper and lower case alike, drop the first 9 characters (`ms10entrs`) and the last 13 (the checksum); read each other character as 5 bits by its place in `qpzry9x8gf2tvdw0s3jn54khce6mua7l` (q = 0, l = 31); join them, read bytes of 8 bits and drop the 0 to 4 bits left over (all 0s). A first byte of 00: the rest is the seed's entropy, read in the BIP-39 English list unless this kit's notes give a language for this plate's letter (then decode with `ms decode --language LANGUAGE -`, type the plate's string and end with Ctrl-D, LANGUAGE the language those notes give). A first byte of 02: the second byte names the list (0 English, 1 Japanese, 2 Korean, 3 Spanish, 4 Chinese simplified, 5 Chinese traditional, 6 French, 7 Italian, 8 Czech, 9 Portuguese) and the entropy starts at the third byte. Never write the words in another list. The entropy is 16, 20, 24, 28 or 32 bytes for 12, 15, 18, 21 or 24 words; read its bits 11 at a time, each a word's place in the list, counting from 0. The last word is short: its remaining 7, 6, 5, 4 or 3 bits are the start of its place, and the rest of its place is a checksum that needs a computer (the first 4 to 8 bits of the entropy's SHA-256); without one, use the signer's last-word tool where it has one: from a Coldcard's list of valid last words take the one word whose place starts with those bits, or, for 12 or 24 words, give a SeedSigner's Calc final word those bits. Checking the plate's own checksum also needs a computer. Where a plate carries a Standard SeedQR, a signer that scans one (SeedSigner, Coldcard Q) reads each English word as its place in the list, counting from 0, written as 4 digits ('12' as 0012).";

/// The notes of every kit, by name: the indented lines under `notes:`.
fn notes_by_kit(o: &std::process::Output) -> Vec<(String, Vec<String>)> {
    let ls = lines(o);
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut in_notes = false;
    for l in &ls {
        if let Some(rest) = l.strip_prefix("kit ").filter(|_| l.ends_with("):")) {
            let name = rest.split(' ').next().unwrap_or("").to_owned();
            out.push((name, Vec::new()));
            in_notes = false;
        } else if l == "  notes:" {
            in_notes = true;
        } else if in_notes && l.starts_with("    ") {
            out.last_mut().unwrap().1.push(l[4..].to_owned());
        } else if !l.starts_with("  ") {
            in_notes = false;
        }
    }
    out
}

/// The kit's ms1 plates line ("  ms1 plates: …").
fn holds_ms1(o: &std::process::Output, name: &str) -> bool {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap();
    let l = &ls[at + 1];
    assert!(l.starts_with("  ms1 plates: "), "{l}");
    l != "  ms1 plates: none"
}

fn check(o: &std::process::Output, with: &[&str], without: &[&str]) {
    let kits = notes_by_kit(o);
    for (name, notes) in &kits {
        let n = notes.iter().filter(|l| *l == NOTE).count();
        if with.contains(&name.as_str()) {
            assert!(holds_ms1(o, name), "{name}");
            assert_eq!(n, 1, "kit {name}: {notes:#?}");
        } else {
            assert!(without.contains(&name.as_str()), "kit {name} not expected");
            assert!(!holds_ms1(o, name), "{name}");
            assert_eq!(n, 0, "kit {name}");
        }
    }
    assert_eq!(kits.len(), with.len() + without.len(), "{}", all(o));
    // The note is printed nowhere else.
    assert_eq!(out(o).matches("never its ms1 string").count(), with.len());
}

/// Spec §7 `create` (L11463-L11465, L11906-L11941; §9 Q45): every kit
/// that holds an ms1 plate carries the note once, word for word; the
/// helper's, which holds none, does not; in each heir card mode.
#[test]
fn pr38_create_ms1_restore_note() {
    for mode in ["bob=sealed", "bob=executor:carol", "bob=open"] {
        let o = Cr::new(MULTI)
            .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
            .with(&["--heir-card", mode])
            .run();
        ok(&o);
        check(&o, &["alice", "bob"], &["carol"]);
    }
}

/// Spec PR 38 Build impact (1): `upgrade` prints the note as `create` does.
#[test]
fn pr38_upgrade_ms1_restore_note() {
    let o = m13b_common::Up::new(m13b_common::OH)
        .roles(&["alice=creator:A", "bob=heir:B", "carol=helper"])
        .run();
    code(&o, 0);
    check(&o, &["alice", "bob"], &["carol"]);
}

/// Spec PR 38 Build impact (1), "every kit that holds an ms1 plate": a
/// co-signer's kit, whose plate is its own seed's, carries the note once
/// (review PR 37/38 M-2 (c)).
#[test]
fn pr38_create_ms1_restore_note_cosigner_kit() {
    let o = Cr::new(MULTI)
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=cosigner:C"])
        .run();
    ok(&o);
    check(&o, &["alice", "bob", "carol"], &[]);
}

/// Spec §7 `create` *The ms1 restore note* ("the hot child's own
/// included"): a kit whose only ms1 plate is the hot child's carries the
/// note once (review PR 37/38 M-2 (c);
/// FOLLOWUPS `mr-spec-pr37-build-defaults` default (6)).
#[test]
fn pr38_create_ms1_restore_note_hot_child_only_kit() {
    let o = Cr::new(
        "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
    )
    .with(&["--delta-blocks", "52560"])
    .roles(&["alice=creator:A", "bob=cosigner:hot", "carol=cosigner:C"])
    .hot_seat(1)
    .seeds_of(&[0, 2])
    .with(&["--hot", "@1", "--hot-child", "A:24", "--first-hot-child", "A"])
    .run_in("Alice's phone\n");
    ok(&o);
    check(&o, &["alice", "bob", "carol"], &[]);
    // Bob's only ms1 plate is the hot child's.
    let ls = lines(&o);
    let at = ls.iter().position(|l| l.starts_with("kit bob (")).unwrap();
    let plates = &ls[at + 1];
    assert!(plates.starts_with("  ms1 plates: "), "{plates}");
    assert!(
        plates.starts_with("  ms1 plates: hot child 24/"),
        "{plates}"
    );
    assert!(!plates.contains(';') && !plates.contains(", "), "{plates}");
}
