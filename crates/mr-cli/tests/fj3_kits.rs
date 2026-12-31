//! Fold J slice J3 rows (TRACE section "Fold J, slice J3"; plan
//! `design/PLAN_build_fold-j3.md` §4.3).

#[allow(unused_imports)]
use crate::fj1_common::*;
use crate::fj1_guard::{
    G_K86_BASE, G_ST_C16_HEAD, g_later_card_head, g_once, g_root_rehearsal_base,
    g_root_rehearsal_head, g_successor_rehearsal_head, g_t8_base, g_t8_head, s2_line,
};
#[allow(unused_imports)]
use crate::fj2_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

#[test]
fn fj3_kit_at52_at73() {
    // TRACE: N's kit notes for carol (co-signer) end AT52 ("tell alice …
    // tell bob") then AT73 ("alice's journal …"); bob's (heir) end with
    // AT73 alone. Both after the block table, which ended them before J3.
    let n = n();
    assert_eq!(
        k_tail(&n, "carol", 3),
        k_lines(&[
            K_BLOCK_END,
            "If any plate or signer of yours is lost or stolen, tell alice the same day, even if you rarely sign. If you cannot reach alice, tell bob",
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ]),
        "carol's notes:\n{}",
        n.stdout
    );
    assert_eq!(
        k_tail(&n, "bob", 2),
        k_lines(&[
            K_BLOCK_END,
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ]),
        "bob's notes:\n{}",
        n.stdout
    );
}

#[test]
fn fj3_kit_at72() {
    // TRACE: N's alice kit ends with AT72 then AT73; N0's alice kit ends
    // with AT73 alone (no AT53 on a room-0 first card); N's command with
    // `--role alice=cosigner:B` in place of `--role alice=creator:B`: exit
    // 1, "mr: no role is the creator: add `--role NAME=creator:LETTERS`, or
    // `--role NAME=creator` when the creator holds no seed of this card"
    // (no kit, so no card).
    let n = n();
    assert_eq!(
        k_tail(&n, "alice", 4),
        k_lines(&[
            K_BLOCK_END,
            "Yearly: run `mr export` with every card of this set, retired ones included, run its scans, and move any late deposit to the live card",
            &k_yearly(2),
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ]),
        "N's alice notes:\n{}",
        n.stdout
    );
    let n0 = n0();
    assert_eq!(
        k_tail(&n0, "alice", 3),
        k_lines(&[
            K_BLOCK_END,
            &k_yearly(2),
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ]),
        "N0's alice notes:\n{}",
        n0.stdout
    );
    let o = create_output(&swap(n_args(&[]), "alice=creator:B", "alice=cosigner:B"));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: no role is the creator: add `--role NAME=creator:LETTERS`, or, when `--root` or `--root-letters` lets the creator regrow a spending path of every refuge, `--role NAME=creator`",
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj3_kit_at52_heir_list() {
    // (plan step K, lesson (a): AT52's <heir>) two heirs: "tell bob or
    // erin"; three heirs, in `--role` order (dave, bob, erin, not sorted):
    // "tell dave, bob or erin"; each the co-signer's AT52, then AT73.
    let two = create(&k_n_roles_args(
        &[
            "alice=creator:B",
            "bob=heir:C",
            "carol=cosigner:F",
            "erin=heir:C",
        ],
        &[],
    ));
    assert_eq!(
        k_tail(&two, "carol", 3),
        vec![
            K_BLOCK_END.to_owned(),
            k_at52("alice", Some("bob or erin")),
            k_at73("alice"),
        ],
        "two heirs:\n{}",
        two.stdout
    );
    let three = create(&k_n_roles_args(
        &[
            "alice=creator:B",
            "dave=heir:C",
            "carol=cosigner:F",
            "bob=heir:C",
            "erin=heir:C",
        ],
        &[],
    ));
    assert_eq!(
        k_tail(&three, "carol", 3),
        vec![
            K_BLOCK_END.to_owned(),
            k_at52("alice", Some("dave, bob or erin")),
            k_at73("alice"),
        ],
        "three heirs:\n{}",
        three.stdout
    );
}

#[test]
fn fj3_kit_at52_no_heir() {
    // (plan step K, lesson (a): AT52 with no `heir` role) the second
    // sentence is left out: the co-signer's AT52 is the first sentence
    // alone, its period kept; no "If you cannot reach" anywhere.
    let m = create(&k_n_roles_args(
        &["alice=creator:B,C", "carol=cosigner:F"],
        &[],
    ));
    assert_eq!(
        k_tail(&m, "carol", 3),
        k_lines(&[
            K_BLOCK_END,
            "If any plate or signer of yours is lost or stolen, tell alice the same day, even if you rarely sign.",
            "alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page",
        ]),
        "no heir:\n{}",
        m.stdout
    );
    lacks(&m.stdout, "If you cannot reach");
}

#[test]
fn fj3_kit_at52_creator_named() {
    // (plan step K, lesson (a): AT52's and AT73's <creator>, "the first
    // such role in `--role` order") the creator given last in `--role`
    // order: every kit's AT73 and the co-signer's AT52 name alice, not the
    // first role; two creators: `create` refuses (exit 1), so <creator> is
    // never in doubt.
    let m = create(&k_n_roles_args(
        &["bob=heir:C", "carol=cosigner:F", "alice=creator:B"],
        &[],
    ));
    assert_eq!(
        k_tail(&m, "carol", 3),
        vec![
            K_BLOCK_END.to_owned(),
            k_at52("alice", Some("bob")),
            k_at73("alice"),
        ],
        "{}",
        m.stdout
    );
    assert_eq!(
        k_tail(&m, "bob", 2),
        vec![K_BLOCK_END.to_owned(), k_at73("alice")],
        "{}",
        m.stdout
    );
    assert_eq!(
        k_tail(&m, "alice", 4),
        vec![
            K_BLOCK_END.to_owned(),
            k_at72().to_owned(),
            k_yearly(2),
            k_at73("alice"),
        ],
        "{}",
        m.stdout
    );
    let o = create_output(&k_n_roles_args(
        &[
            "alice=creator:B",
            "bob=heir:C",
            "carol=cosigner:F",
            "dave=creator:C",
        ],
        &[],
    ));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: two creators, alice and dave: one role is the creator",
    );
    lacks(&out(&o), "card digest:");
}

#[test]
fn fj3_kit_at72_upgrade() {
    // (plan step K, lesson (a): AT72's condition on `upgrade`, which builds
    // its kits by the same kit builder) UK (`upgrade --room 4`, AT53
    // printed): alice ends AT72, AT73, carol AT52, AT73, bob AT73; U
    // (`upgrade`, room 0, no AT53): alice ends AT73 alone.
    let uk = uk();
    assert!(
        uk.notes("alice")
            .iter()
            .any(|l| l.starts_with("When a newer card for this set reaches you: ")),
        "UK prints AT53:\n{}",
        uk.stdout
    );
    assert_eq!(
        k_tail(&uk, "alice", 3),
        vec![K_BLOCK_END.to_owned(), k_at72().to_owned(), k_at73("alice")],
        "{}",
        uk.stdout
    );
    assert_eq!(
        k_tail(&uk, "carol", 3),
        vec![
            K_BLOCK_END.to_owned(),
            k_at52("alice", Some("bob")),
            k_at73("alice"),
        ],
        "{}",
        uk.stdout
    );
    assert_eq!(
        k_tail(&uk, "bob", 2),
        vec![K_BLOCK_END.to_owned(), k_at73("alice")],
        "{}",
        uk.stdout
    );
    let (u, _) = u();
    assert!(
        !u.notes("alice")
            .iter()
            .any(|l| l.starts_with("When a newer card for this set reaches you: ")),
        "U prints no AT53:\n{}",
        u.stdout
    );
    assert_eq!(
        k_tail(&u, "alice", 2),
        vec![K_BLOCK_END.to_owned(), k_at73("alice")],
        "{}",
        u.stdout
    );
}

#[test]
fn fj3_kit_at72_later_card_room0() {
    // (plan step K, lesson (a): AT72's condition is AT53's, "room above 0,
    // or a later card") S0, a carry-over successor of N0: its room is 0
    // (no AT1 or AT2), its kit notes print AT53, and alice's end AT72, the
    // yearly move (errata E181), AT73.
    let s0 = k_s0(&n0());
    lacks(&s0.stdout, "this set may have");
    assert!(
        s0.notes("alice")
            .iter()
            .any(|l| l.starts_with("When a newer card for this set reaches you: ")),
        "S0 prints AT53:\n{}",
        s0.stdout
    );
    assert_eq!(
        k_tail(&s0, "alice", 4),
        vec![
            K_BLOCK_END.to_owned(),
            k_at72().to_owned(),
            k_yearly(2),
            k_at73("alice"),
        ],
        "{}",
        s0.stdout
    );
}

#[test]
fn fj3_kit_at73_every_kit() {
    // (plan step K, lesson (a): AT73 "in every kit") a kit of every kind:
    // the creator (AT72, AT73), a sealed heir, a co-signer (AT52, AT73), a
    // helper, an open heir and an executor-mode heir (AT73 alone each).
    let m = k_every();
    assert_eq!(
        k_tail(&m, "alice", 4),
        vec![
            K_BLOCK_END.to_owned(),
            k_at72().to_owned(),
            k_yearly(2),
            k_at73("alice"),
        ],
        "{}",
        m.stdout
    );
    assert_eq!(
        k_tail(&m, "carol", 3),
        vec![
            K_BLOCK_END.to_owned(),
            k_at52("alice", Some("bob, erin or zed")),
            k_at73("alice"),
        ],
        "{}",
        m.stdout
    );
    for name in ["bob", "dave", "erin", "zed"] {
        assert_eq!(
            k_tail(&m, name, 2),
            vec![K_BLOCK_END.to_owned(), k_at73("alice")],
            "kit {name}:\n{}",
            m.stdout
        );
    }
    for (name, head) in [
        ("bob", "kit bob (heir):"),
        ("dave", "kit dave (helper):"),
        ("erin", "kit erin (heir):"),
        ("zed", "kit zed (heir):"),
    ] {
        assert!(
            m.lines().iter().any(|l| l == head),
            "kit {name}'s header:\n{}",
            m.stdout
        );
    }
}

/// Captures the guard row's base ([`k_golden_outputs`]): run once, at the
/// RED step of `design/PLAN_build_fold-j3.md` (step 1.3), with
/// `FJ3_CAPTURE=1`, before any GREEN step (the RED commit changes no
/// output), and never again.
#[test]
#[ignore = "capture only: the RED step of design/PLAN_build_fold-j3.md, FJ3_CAPTURE=1"]
fn fj3_capture_kit_base() {
    assert_eq!(
        std::env::var("FJ3_CAPTURE").as_deref(),
        Ok("1"),
        "set FJ3_CAPTURE=1 to capture"
    );
    let mut m = serde_json::Map::new();
    for (name, text, kits) in k_golden_outputs() {
        assert!(
            kits.iter().all(|k| k.tail.is_empty()),
            "{name}: the base prints no J3 kit line"
        );
        assert!(!kits.is_empty(), "{name}: a kit-notes output");
        m.insert(
            name,
            serde_json::json!({
                "sha256": k_sha(&text),
                "kits": kits.iter().map(|k| format!("{} ({})", k.name, k.role)).collect::<Vec<_>>(),
            }),
        );
    }
    let f = k_base_file();
    std::fs::create_dir_all(f.parent().expect("tests/fj3_base")).expect("tests/fj3_base");
    std::fs::write(
        &f,
        serde_json::to_string_pretty(&serde_json::Value::Object(m)).expect("json") + "\n",
    )
    .expect("kits.json");
}

/// W-14 stage 1: RS's successor root rehearsal line before stage 1 (fold
/// J's), as the base prints it: RS (`fj2_common::rs_args`, `--root-letters
/// B,D`, @1 replaced) keeps RN's root seat B.
const G_RS_REHEARSAL_BASE: &str = "rehearse yearly, on the offline computer: `mr child --check --network testnet MR1_CARD`, typing in turn each root plate of this set that made letter B (the lines \"root … made letters …\" in the kit notes of the first card and of each successor made with `--root -` say which root made which; one run per plate, each its ms1 string at the prompt and that root's passphrase from memory, none if it has none), each run must exit 0 (it prints no words); a letter this card replaced prints \"letter <L>: replaced on this card\". If a run fails, or you cannot recall a passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; see \"Rehearsing the root\" in `mr --help`. Then wipe the offline computer: wipe the offline computer: if its shell was not started with history off, close every shell first and only then delete its history file (bash writes the session back on exit); then delete every file this sitting wrote; a live system with no persistent storage is wiped by shutting it down";

/// W-14 stage 1 (spec §11.1 items 3 and 5): golden output `name`'s
/// stripped text `text` with stage 1's lines put back to the base's, each
/// head line asserted once. `run/rn` (RN, root 1 making B and D on
/// testnet): T8 and the root rehearsal line name `--letters B,D`, and the
/// later-card line is stage 1's, not J2's. `run/rs` (RS, a later card given
/// `--root-letters B,D`): the later-card line is inserted right after the
/// block table and right before the successor's root rehearsal line, which
/// is stage 1's (root 1's plate, `--letters B`). Every other output as is.
fn g_unstage1(name: &str, text: &str) -> String {
    let mut ls: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let what = format!("{name}: head");
    match name {
        "run/rn" => {
            for (base, head) in [
                (g_t8_base(1, "testnet"), g_t8_head(1, "testnet", "B,D")),
                (
                    g_root_rehearsal_base(1, "testnet"),
                    g_root_rehearsal_head(1, "testnet", "B,D"),
                ),
                (new_later_card_line("B,D"), g_later_card_head(&["B,D"])),
            ] {
                let at = g_once(&ls, &head, &what);
                ls[at] = base;
            }
        }
        "run/rs" => {
            // b5-03 (secmn mr-3): a later card's creator whose notes name an
            // `mr child` line now gets the history-off line before it; the
            // base has none there.
            let off: Vec<usize> = (0..ls.len())
                .filter(|&i| ls[i].trim() == mr_codec::error::HISTORY_OFF_LINE)
                .collect();
            assert_eq!(off.len(), 1, "{name}: one history-off line: {off:?}");
            ls.remove(off[0]);
            let at = g_once(&ls, &g_later_card_head(&["B,D"]), &what);
            assert!(
                at > 0 && ls[at - 1].starts_with("P: "),
                "{name}: the later-card line right after the block table"
            );
            assert_eq!(
                ls.get(at + 1),
                Some(&g_successor_rehearsal_head("testnet", &[(1, "B")])),
                "{name}: the successor's root rehearsal line right after the later-card line"
            );
            ls.remove(at);
            ls[at] = G_RS_REHEARSAL_BASE.to_owned();
        }
        _ => {}
    }
    ls.join("\n")
}

/// W-14 stage 2 S2 (spec section 16, Build impact (3)): golden output
/// `name`'s stripped text `text` without the lines section 16 adds
/// ([`s2_line`]): a kit vector's kits lose such `notes` elements, any other
/// output such lines. The base (`tests/fj3_base/kits.json`) is J3's and is
/// never captured again.
fn g_unstage_s2(name: &str, text: &str) -> String {
    fn walk(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                if let Some(serde_json::Value::Array(ks)) = m.get_mut("kits") {
                    for k in ks.iter_mut() {
                        if let Some(serde_json::Value::Array(ns)) = k.get_mut("notes") {
                            ns.retain(|x| !x.as_str().is_some_and(s2_line));
                        }
                    }
                }
                for (key, x) in m.iter_mut() {
                    if key != "kits" {
                        walk(x);
                    }
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(walk),
            _ => {}
        }
    }
    if name.starts_with("vector/") {
        let mut v: serde_json::Value = serde_json::from_str(text).expect("a stripped kit vector");
        walk(&mut v);
        serde_json::to_string(&v).expect("json")
    } else {
        text.split('\n')
            .filter(|l| !s2_line(l))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// W-14 stage 3 (spec 3.4): one kit-notes line with stage 3's root index
/// line put back to the base's. A later-card index line ("root N: it has
/// grown letters …") is stage 3's alone: `None`. A first card's ("root N: its
/// plate names …; it has grown letters L (index I, …), … (BIP-85 …)") is the
/// base's "root N made letters L (BIP-85 …, index I, …), …". Any other line
/// as is.
fn g_unstage3_line(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start().len();
    let t = &line[indent..];
    let Some(rest) = t.strip_prefix("root ") else {
        return Some(line.to_owned());
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let Some(after) = rest[digits..].strip_prefix(": ") else {
        return Some(line.to_owned());
    };
    let n = &rest[..digits];
    if after.starts_with("it has grown letters ") {
        return None;
    }
    let Some(grown) = after
        .strip_prefix("its plate names ")
        .and_then(|a| a.split_once("; it has grown letters "))
        .map(|(_, g)| g)
    else {
        return Some(line.to_owned());
    };
    let tail = format!(
        " (BIP-85 BIP-39 application, English, 24 words, from the root's words and root {n}'s passphrase, typed from memory, none if it has none; it is written in no kit)"
    );
    let Some(entries) = grown.strip_suffix(tail.as_str()) else {
        return Some(line.to_owned());
    };
    let mut out = Vec::new();
    for e in entries.split("), ") {
        let e = e.trim_end_matches(')');
        let Some((l, r)) = e.split_once(" (index ") else {
            return Some(line.to_owned());
        };
        let idx = r.split(',').next().unwrap_or("");
        out.push(format!(
            "{l} (BIP-85 BIP-39 application, English, 24 words, index {idx}, from the root's words and root {n}'s passphrase, typed from memory, none if it has none; it is written in no kit)"
        ));
    }
    Some(format!(
        "{}root {n} made letters {}",
        &line[..indent],
        out.join(", ")
    ))
}

/// W-14 stage 3 (spec 3.4): golden output `name`'s stripped text `text`
/// with the root index lines put back to the base's ([`g_unstage3_line`]),
/// as [`g_unstage_s2`] does for its lines.
fn g_unstage_s3(name: &str, text: &str) -> String {
    fn walk(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                if let Some(serde_json::Value::Array(ks)) = m.get_mut("kits") {
                    for k in ks.iter_mut() {
                        if let Some(serde_json::Value::Array(ns)) = k.get_mut("notes") {
                            *ns = ns
                                .iter()
                                .filter_map(|x| match x.as_str() {
                                    Some(l) => g_unstage3_line(l).map(serde_json::Value::String),
                                    None => Some(x.clone()),
                                })
                                .collect();
                        }
                    }
                }
                for (key, x) in m.iter_mut() {
                    if key != "kits" {
                        walk(x);
                    }
                }
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(walk),
            _ => {}
        }
    }
    if name.starts_with("vector/") {
        let mut v: serde_json::Value = serde_json::from_str(text).expect("a stripped kit vector");
        walk(&mut v);
        serde_json::to_string(&v).expect("json")
    } else {
        let mut ls: Vec<String> = text.split('\n').filter_map(g_unstage3_line).collect();
        // The first sitting's page (spec 3.5, `root_procedures.in`): the
        // 8-line block-A paragraph, and step 3's index-line sentence.
        if let Some(at) = ls.iter().position(|l| l == G3_BLOCK_A[1]) {
            assert!(at > 0 && ls[at - 1] == G3_BLOCK_A[0], "{name}: block A");
            assert_eq!(ls[at - 1..at + 7], G3_BLOCK_A, "{name}: block A");
            ls.drain(at - 1..at + 7);
        }
        if let Some(at) = ls.iter().position(|l| l == G3_STEP3_NEW) {
            ls.splice(at..=at, G3_STEP3_OLD.iter().map(|l| (*l).to_owned()));
        }
        ls.join("\n")
    }
}

/// W-14 stage 3 (spec 3.5): the paragraph the first sitting's step 2 gains.
const G3_BLOCK_A: [&str; 8] = [
    "",
    "   A root plate (letter A) names letters in its first two words:",
    "     n1 = word 1's place in the English list (0 … 127: block A)",
    "     n2 = word 2's place in the list (0 … 2047), divided by 8, rounded down (0 … 255)",
    "     write n1 as 7 binary digits:  B C D E F G H   (a 1 names that letter)",
    "     write n2 as 8 binary digits:  I J K L M N O P",
    "   Example: anxiety (80 = 1010000) abandon (0): letters B and D.",
    "   Words 1–2 of a plate whose letter is not A name nothing.",
];

/// W1 phase 0 (`SPEC_mr_sitting.md` §14.10, B49): golden output `name`'s
/// text with ST-C-16's two lines of the no-`mr` sheet put back to K86's
/// line; `run/rn`, the one golden output that prints the sheet, holds them
/// once, every other output none.
fn g_unstage_c8(name: &str, text: &str) -> String {
    let mut ls: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let at: Vec<usize> = (1..ls.len())
        .filter(|&i| ls[i - 1] == G_ST_C16_HEAD[0] && ls[i] == G_ST_C16_HEAD[1])
        .collect();
    assert_eq!(
        at.len(),
        usize::from(name == "run/rn"),
        "{name}: ST-C-16's lines"
    );
    if let Some(&i) = at.first() {
        ls.splice(i - 1..=i, [G_K86_BASE.to_owned()]);
    }
    ls.join("\n")
}

/// Golden output `name`'s text with the plain words put back to the project's
/// labels that the base prints, the addendum sheet's tie flag taken out, and
/// the restore note and rehearsal line taken out of a kit whose plates are all
/// "if this kit is new to this set" ones.
fn g_unstage_words(name: &str, text: &str) -> String {
    let mut t = text.to_owned();
    for (now, base) in [
        (
            "this card is read by `mr`, a computer program (https://github.com/bg002h/mnemonic-refugium); its format is the `mr1` specification, kept there too: that address can be gone when this kit is needed, so keep a copy of both with the kits",
            "this card is read by `mr`; its format is the `mr1` specification: keep a copy of both with the kits",
        ),
        (
            "destroy nothing until the root check (`mr child --check`) has passed on each",
            "destroy nothing until T8 has passed on each",
        ),
        (
            "but the one that passed the root check",
            "but the one that passed T8",
        ),
        (
            "each root's plate that passed the root check",
            "each root's plate that passed T8",
        ),
        (
            "which `create` already checked",
            "which T20c already checked",
        ),
        (
            "and the move check cannot pass",
            "and the move check (T21) cannot pass",
        ),
        (
            "prints each root's move check",
            "prints each root's move check (T21)",
        ),
        (
            "the `--letters` of that root's check line there",
            "the `--letters` of the root's T8 line there",
        ),
        ("(its own check line)", "(its own T8 line)"),
        (
            "came from its seed, by its mk1 plate minted",
            "came from its seed, \u{a7}2, by its mk1 plate minted",
        ),
        (
            "the funds at (0, 0) today: sweep them",
            "the funds at (0, 0) today: sweep them, \u{a7}6",
        ),
        (
            "must stay hidden, move the funds to a new set",
            "must stay hidden, move the funds to a new set (\u{a7}7a)",
        ),
        (
            "cold single-sig wallet of yours",
            "cold single-sig wallet of yours (\u{a7}7a)",
        ),
        (
            "younger than that can only be raced for",
            "younger than that can only be raced for (\u{a7}7a)",
        ),
        (
            "a BIP-85 root: the `mr1` specification (\u{a7}1a) advises against it",
            "a BIP-85 root: \u{a7}1a advises against it",
        ),
        (
            "on the old card finds nothing",
            "on the old card finds nothing (\u{a7}4)",
        ),
        (
            "a set this one replaced) and",
            "a set this one replaced, \u{a7}4) and",
        ),
        (
            "every seed the heir holds together",
            "every seed the heir holds together (\u{a7}5c)",
        ),
    ] {
        t = t.replace(now, base);
    }
    // The kits of a later card that hold kept seeds alone.
    let gained: &[&str] = match name {
        "run/a" => &["alice", "bob", "carol"],
        "run/ah" | "run/hn1" | "run/s" | "run/s0" => &["alice", "bob"],
        "run/rs" => &["alice"],
        _ => &[],
    };
    let (mut kit, mut out, mut seen) = (String::new(), Vec::new(), Vec::new());
    for l in t.split('\n') {
        if let Some((k, _)) = l
            .strip_prefix("kit ")
            .and_then(|r| r.split_once(" ("))
            .filter(|_| l.ends_with("):"))
        {
            k.clone_into(&mut kit);
        }
        if gained.contains(&kit.as_str())
            && [
                "to put a seed on a signer, enter its words",
                "if a seed in this kit has a passphrase of its own, rehearse it",
            ]
            .iter()
            .any(|h| l.starts_with(h))
        {
            seen.push(kit.clone());
            continue;
        }
        out.push(l);
    }
    assert_eq!(seen.len(), 2 * gained.len(), "{name}: {seen:?}");
    out.join("\n")
}

/// Step 3's sentence about the index line, as stage 3 prints it.
const G3_STEP3_NEW: &str = "   the notes of the card that grew that letter give it (\"root N: … it has grown letters L (index I, …)\").";

/// Step 3's sentence about the index line, as the base prints it.
const G3_STEP3_OLD: [&str; 2] = [
    "   the first card's notes list for that letter (\"root N made letters L",
    "   (BIP-85 BIP-39 application, English, 24 words, index I, …)\").",
];

#[test]
fn fj3_kit_outputs_gain_only_j3_lines() {
    // TRACE (guard; Build impact (9)): every golden kit-notes output at the
    // J3 build's base (the guard runs' kit notes, the `create` snapshot files
    // and the kit vectors, `tests/fj3_base/kits.json`) differs from HEAD's only by
    // AT72, AT52 and AT73 lines at the end of its kits' notes: HEAD's text
    // without them is the base's (SHA-256), its kits the base's; each kit's
    // J3 lines are AT72 (a creator's, exactly when its notes print AT53),
    // AT52 (a co-signer's, naming the output's creator) and AT73 (every
    // kit's, naming the creator), in that order. W-14 stage 1 (spec §11.1
    // items 3 and 5): `run/rn`'s and `run/rs`'s stage-1 lines are put back
    // to the base's before the hash (`g_unstage1`). W-14 stage 2 S2 (spec
    // section 16): its lines are taken out before the hash (`g_unstage_s2`).
    // W-14 stage 3 (spec 3.4): the root index lines are put back to the
    // base's (`g_unstage_s3`). W1 phase 0 (B49): ST-C-16's lines are put
    // back to K86's (`g_unstage_c8`). Spec §17 (errata E88): the block waits
    // are put back to their text before E88 first (`g_unstage_e88`). Errata E101:
    // the card check is taken out first (`g_unstage_e101`). Errata E102: the
    // heir vector's time lock, equal to its tip's time, is taken out before
    // that (`g_unstage_e102`). Spec §18 item 6: the card-length vector's two
    // kit-line flags and glosses are taken out before that (`g_unstage_rv6`).
    // Spec §18 item 10: its kit and checklist texts are put back to the
    // base's before that (`g_unstage_rv10`). Errata E108: the re-mint note's
    // `--scheme NAME` is put back to `--template-preset NAME` before all of
    // them (`g_unstage_e108`), and errata E132's and E139's consents before
    // that (`g_unstage_chain_consent`). First of all, AT53's words of a
    // holder's own new seat (`g_unstage_new_seat`), then the count of a path's
    // keys in the first-receivable and opening lines is taken out
    // (`g_unstage_quorum`), then the later inputs inside a line
    // (`g_unstage_later`), then the plain words are put back to the base's
    // (`g_unstage_words`).
    let text = std::fs::read_to_string(k_base_file())
        .expect("tests/fj3_base/kits.json (the RED step captures it)");
    let base: serde_json::Value = serde_json::from_str(&text).expect("json");
    let base = base.as_object().expect("kits.json");
    let head = k_golden_outputs();
    let mut names: Vec<&str> = head.iter().map(|(n, _, _)| n.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        base.keys().map(String::as_str).collect::<Vec<_>>(),
        "the same golden outputs"
    );
    let mut seen = [0usize; 4];
    for (name, stripped, kits) in &head {
        let b = &base[name.as_str()];
        assert_eq!(
            k_sha(&g_unstage_c8(
                name,
                &g_unstage1(
                    name,
                    &g_unstage_s3(
                        name,
                        &g_unstage_s2(
                            name,
                            &crate::fj1_guard::g_unstage_e88(&g_unstage_e101(&g_unstage_e102(
                                name,
                                &g_unstage_rv6(
                                    name,
                                    &g_unstage_rv10(
                                        name,
                                        &g_unstage_e108(&g_unstage_chain_consent(
                                            name,
                                            &g_unstage_words(
                                                name,
                                                &crate::fj1_guard::g_unstage_later(
                                                    &g_unstage_quorum(&g_unstage_new_seat(
                                                        &g_unstage_e195(stripped)
                                                    ))
                                                )
                                            )
                                        ))
                                    )
                                )
                            )))
                        )
                    )
                )
            )),
            b["sha256"].as_str().expect("sha256"),
            "{name}: differs from the base by more than the J3 lines that end its kits' notes"
        );
        assert_eq!(
            serde_json::json!(
                kits.iter()
                    .map(|k| format!("{} ({})", k.name, k.role))
                    .collect::<Vec<_>>()
            ),
            b["kits"],
            "{name}: the base's kits"
        );
        let creator = kits
            .iter()
            .find(|k| k.role == "creator")
            .unwrap_or_else(|| panic!("{name}: a creator's kit"))
            .name
            .clone();
        for k in kits {
            let mut want = Vec::new();
            if k.role == "creator"
                && k.notes
                    .iter()
                    .any(|l| l.starts_with("When a newer card for this set reaches you: "))
            {
                want.push(k_at72().to_owned());
                seen[0] += 1;
            }
            if k.role == "co-signer" || k.role == "cosigner" {
                assert_eq!(k.tail.len(), 2, "{name}: kit {}: AT52 and AT73", k.name);
                let first = k_at52(&creator, None);
                assert!(
                    k.tail[0] == first
                        || k.tail[0]
                            .starts_with(&format!("{first} If you cannot reach {creator}, tell ")),
                    "{name}: kit {}: AT52 naming {creator}: {}",
                    k.name,
                    k.tail[0]
                );
                seen[if k.tail[0] == first { 2 } else { 1 }] += 1;
                want.push(k.tail[0].clone());
            }
            want.push(k_at73(&creator));
            seen[3] += 1;
            assert_eq!(k.tail, want, "{name}: kit {} ({})", k.name, k.role);
        }
    }
    // Not vacuous: AT72, AT52 with and without its second sentence, AT73.
    assert!(
        seen.iter().all(|&c| c > 0),
        "AT72, AT52 (heir), AT52 (none), AT73: {seen:?}"
    );
}

#[test]
fn fj3_destination_rule_lines() {
    // TRACE: Alice's run on HN (her role lists B and D, which fill every
    // seat, the hot seat @2 by B's child; no `--keys`): `mr member <HN's
    // strings> --network testnet --epoch 0 --slot 0 --for-spend
    // --compromised --seeds "<seed B's words>" "<seed D's words>" --height
    // H --time T`: exit 0; its destination rule's (b) and (c) lines are
    // §5f's, its other lines unchanged, the six lines in order, one after
    // another.
    let hn = hn();
    let o = Cmd::new("member")
        .card(&hn)
        .net()
        .with(&[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--compromised",
        ])
        .seeds(&[words('B', 0), words('D', 1)])
        .tip()
        .go();
    exit(&o, 0);
    let want = k_lines(&[
        "destination (§7a): never a member of a compromised card; always a place where a path of your own cold keys is open from the moment the funds arrive and no key of the lost device or of a compromised seed can spend, in this order:",
        "  (a) a member of another card already in every kit on which no compromised seed (a stolen one, or a child that was ever on the lost device, or on any device or cloud backup synced with it) fills any seat, and such a path is open (take it with `mr address` on that card, every receive guardrail on)",
        "  (b) a member of this card's successor (`mr lost-or-stolen`, given every item that is lost or stolen, prints its command), once it is in every kit, in a shape that replaces a swept one or a shape it carries over, where such a path is open (take it with `mr address` on the successor)",
        "  (c) when neither is ready before the thief can act, a plain cold single-sig wallet of yours outside every card, on a fresh seed made from nothing you hold, as a waypoint: move it into (b) as soon as (b) is in every kit",
        "in a race (a UTXO whose hot path is open now) only (a) or (c) is ready in time: prepare (c)'s address before anything else",
        "never a member whose remaining paths are only an heir's or a co-signer quorum you cannot assemble now: funds sent there are never yours again",
    ]);
    let e = err_lines(&o);
    let at = e
        .iter()
        .position(|l| *l == want[0])
        .unwrap_or_else(|| panic!("no destination line:\n{}", all(&o)));
    assert_eq!(
        e.get(at..at + want.len()),
        Some(&want[..]),
        "the destination rule:\n{}",
        all(&o)
    );
    assert_eq!(
        e.iter().filter(|l| **l == want[0]).count(),
        1,
        "one destination rule:\n{}",
        all(&o)
    );
}

/// Errata E101: the card check (a line starting "  - `mr` cannot tell which
/// seat a holder belongs at: ") is taken out first, before the hash.
fn g_unstage_e101(text: &str) -> String {
    text.split('\n')
        .filter(|l| !l.starts_with("  - `mr` cannot tell which seat a holder belongs at: "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Errata E102 (sec-timelock-mtp-strict): a time lock equal to the tip's
/// time is not reached, so the heir vector (its time lock 2026-08-17, its
/// tip's time that date) now names the lock in its spending-path and
/// alone-spend lines. Its six "from 2026-08-17 (time lock), and " are taken
/// out first, in that output only; any other output that gains a time lock
/// still fails the hash.
const G_E102_VECTOR: &str = "vector/m10a_kit_vec_heir_older2400_passes.json";
const G_E102_TEXT: &str = "from 2026-08-17 (time lock), and ";

/// The kit notes' first-receivable line and `create`'s opening lines before
/// they gave the count of a path's keys: "2 of @0, @1, @2" is "@0, @1, @2".
pub fn g_unstage_quorum(text: &str) -> String {
    let uncounted = |s: &str| -> String {
        let mut parts = s.split(" of @");
        let mut out = parts.next().unwrap_or_default().to_owned();
        for p in parts {
            let digits = out.len() - out.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            if digits == 0 {
                out.push_str(" of ");
            }
            out.truncate(out.len() - digits);
            out.push('@');
            out.push_str(p);
        }
        out
    };
    text.split('\n')
        .map(|l| {
            if let Some((a, b)) = l.split_once("the first receivable at this run's tip: ") {
                format!(
                    "{a}the first receivable at this run's tip: {}",
                    uncounted(b)
                )
            } else if l.contains(" path opens at ")
                || l.contains(" path is estimated to open ")
                || l.contains(" vB; fee at ")
            {
                uncounted(l)
            } else {
                l.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Errata E132: AH is made with `--hot-cold-seed` (@0 spends alone on HN),
/// which each of its re-mint notes lists. Errata E139: UK and U are
/// made with the consents for their three and two typed letters, listed
/// there too.
fn g_unstage_chain_consent(name: &str, text: &str) -> String {
    let listed = match name {
        "run/ah" => ", the consent flags (`--hot-cold-seed`)",
        "run/uk" => {
            ", the consent flags (`--accept-typed-letter @0`, `--accept-typed-letter @1`, `--accept-typed-letter @2`)"
        }
        "run/u" => ", the consent flags (`--accept-typed-letter @0`, `--accept-typed-letter @1`)",
        _ => return text.to_owned(),
    };
    assert_ne!(
        text.matches(listed).count(),
        0,
        "{name}: the flag is listed"
    );
    text.replace(listed, "")
}

/// The notes before they said how a seed with a passphrase is given at a
/// seeds prompt (errata E195): AT53's words of it and the check lines'.
pub fn g_unstage_e195(text: &str) -> String {
    const PP: &str = "a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds";
    text.replace(
        &format!("came with the new card, {PP}, "),
        "came with the new card, ",
    )
    .replace(&format!("each with its flag; {PP}"), "each with its flag")
}

/// The notes before they named the plate of a holder's own new seat: that
/// plate's own line, the sentence that ends the check lines of a later card,
/// and AT53's words of it.
fn g_unstage_new_seat(text: &str) -> String {
    let ends = format!(". {}", mr_codec::chain_text::NEW_SEAT_PLATES);
    let kept: String = text
        .split_inclusive('\n')
        .filter(|l| {
            !l.trim_start()
                .starts_with("this kit also gets the mk1 plate of its own new seat @")
        })
        .collect();
    kept.replace(&ends, "").replace(
        "came with the new card, your own new seat's too (the older plates name the older card), \
         one quoted value each, and, where",
        "came with the new card (one quoted value each), and, where",
    )
    .replace(
        " uses and whose mk1 plate is not among those, at that",
        " uses, at that",
    )
}

/// Errata E108: the kit notes' re-mint note names a preset as
/// "`--scheme NAME`"; the base's said "`--template-preset NAME`".
fn g_unstage_e108(text: &str) -> String {
    text.replace("`--scheme ", "`--template-preset ")
}

fn g_unstage_e102(name: &str, text: &str) -> String {
    if name != G_E102_VECTOR {
        return text.to_owned();
    }
    assert_eq!(
        text.matches(G_E102_TEXT).count(),
        6,
        "{name}: E102's six time-lock texts"
    );
    text.replace(G_E102_TEXT, "")
}

/// Spec §18 item 6 (pp-mr-read-verbs P3): a kit's `mr export` command
/// carries `--accept-unconfirmed-seeds` after EXECUTOR_KIT_SEAT_CHECKS, and
/// its seeds gloss names the seat nothing checks, exactly when the kit's
/// notes give no `--seat-check` value and the card neither keys nor
/// declares a fingerprint other than `00000000` for a seat its seeds fill.
/// Of the golden outputs, the card-length vector alone meets it (executor
/// carol's kit and heir bob's, seat @2). Its two flags and two glosses are
/// taken out first, in that output only (the gloss as `old_form` left it,
/// inside `--seeds "THEIR_OWN_SEED…"`); any other output that gains them
/// still fails the hash.
const G_RV6_VECTOR: &str = "vector/m10a_kit_vec_card_length.json";
const G_RV6_GLOSS: &str = "; `--accept-unconfirmed-seeds` because nothing on this card checks your seed at seat @2: check it first, with its passphrase, by the `mr verify` line your kit notes give for it";
const G_RV6_FLAG: &str = " --accept-unconfirmed-seeds";

fn g_unstage_rv6(name: &str, text: &str) -> String {
    if name != G_RV6_VECTOR {
        return text.to_owned();
    }
    assert_eq!(
        text.matches(G_RV6_GLOSS).count(),
        2,
        "{name}: item 6's two kit-line glosses"
    );
    let text = text.replace(G_RV6_GLOSS, "");
    assert_eq!(
        text.matches(G_RV6_FLAG).count(),
        2,
        "{name}: item 6's two kit-line flags"
    );
    text.replace(G_RV6_FLAG, "")
}

/// Spec §18 item 10 (pp-mr-read-verbs P7): the kit notes' and the closing
/// checklist's passphrase texts, (a), (e), (f) and (h), put back to the
/// base's, innermost in the chain (item 10 is the newest change). Each pair
/// is (new, old) as `base_form` leaves them, replaced in its outputs only and
/// asserted once each, in order; any other output that gains an item 10 text
/// still fails the hash. (h)'s old text names the card's <FP_SEATS>.
const G_RV10_CLAUSE: &str = "a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds";
const G_RV10_A_NEW: &str = "every seed your role lists, comma-separated inside the one pair of quotes, or one pair of quotes each (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)";
const G_RV10_A_OLD: &str = "every seed your role lists that has no passphrase of its own, comma-separated inside the one pair of quotes, or one pair of quotes each (a seed with its own passphrase is given by its seat's record or plate in `--keys`)";
const G_RV10_H_NEW: &str = "; a seed with a passphrase adds `--passphrase-stdin N`, N its position in KIT_SEEDS, and its passphrase on the line after the empty line that ends the seeds";
const G_RV10_H_OLD: &str = "; a seed with a passphrase cannot be given here (`mr member` takes no passphrase yet): leave it out of KIT_SEEDS and, for each seat of shape 0 with its letter, give that seat's mk1 plate in `--keys`, a copy from a kit of this set that holds one or, where none does, the plate `mk encode` mints from the `[fingerprint/path]xpub` record its signer exports at that seat's path: give that record in `--keys` in the plate's place, and `mr member` refuses it, exit 1, and prints that `mk encode` command (one record per run); run it, and give the plate it prints in the record's place; the seats whose master fingerprint this card declares are {fp}; at a seat not among them nothing checks a new export's passphrase (a wrong one gives another key, and `mr member` prints its policy all the same), so take that record only from the device record this kit keeps for the seat (a card without fingerprints asks the creator's kit to keep every seat's device record), never from a new export, and where this kit keeps none, register no policy here with that seed; a plate so minted carries no master fingerprint, so that seat's own signer cannot register this policy until `mr` takes passphrases";
const G_RV10_E_ANCHOR: &str = "this kit's notes give, each with its flag, and HEIGHT and TIME the chain tip's height and time when you run it (";
const G_RV10_E_OLD_EVERY: &str = "a seed with a passphrase cannot fill its seats in `export` yet, as `mr` takes no passphrase: leave it out of `--seeds`, and drop `--seeds` when every seed you hold has one; this kit holds no mk1 plate of seat @1: for each such seat a seed with a passphrase fills, give that seat's mk1 plate in `--keys`, the creator's extra plate of it if the creator kept one, with the value on its label, or the mk1 plate of it in a helper's, a co-signer's or another kit that holds one, with that kit's `--seat-check` value for the seat, returned to where you took it afterwards; without it `export` cannot find that seat's funds until `mr` takes passphrases";
const G_RV10_F_OLD: &str = "a seed with a passphrase cannot fill its seats in `export` yet, as `mr` takes no passphrase: leave it out of `--seeds`, since that kit's plates fill its seats; when every seed you hold has one, give no `--seeds`: the plates still find this set's funds, and you spend them with your signer";

fn g_unstage_rv10(name: &str, text: &str) -> String {
    let clause = format!("({G_RV10_CLAUSE})");
    let pairs: Vec<(String, String)> = match name {
        "run/a" | "run/ah" => vec![(
            G_RV10_H_NEW.to_owned(),
            G_RV10_H_OLD.replace("{fp}", "@0 and @3"),
        )],
        "run/s" | "run/s0" => vec![(
            G_RV10_H_NEW.to_owned(),
            G_RV10_H_OLD.replace("{fp}", "@0, @1 and @2"),
        )],
        "run/every" => vec![
            (
                format!("{G_RV10_E_ANCHOR}{G_RV10_CLAUSE})"),
                format!("{G_RV10_E_ANCHOR}{G_RV10_E_OLD_EVERY})"),
            ),
            (clause.clone(), format!("({G_RV10_F_OLD})")),
        ],
        "vector/m10a_kit_vec_card_length.json" => {
            vec![(clause.clone(), format!("({G_RV10_F_OLD})"))]
        }
        n if n.starts_with("file/") => vec![(G_RV10_A_NEW.to_owned(), G_RV10_A_OLD.to_owned())],
        _ => Vec::new(),
    };
    let mut text = text.to_owned();
    for (new, old) in &pairs {
        assert_eq!(
            text.matches(new.as_str()).count(),
            1,
            "{name}: item 10's text once: {new}"
        );
        text = text.replacen(new.as_str(), old, 1);
    }
    text
}
