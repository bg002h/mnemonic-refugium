//! Spec PR 44 ("Four build readings", §2, §5a, §6, §7) in the library:
//! the row check names a script over the size limit as such, never "not
//! well-typed"; recovery skips a slot's members the row check refuses,
//! from epoch 0 or, for the size, from its threshold epoch; §4's warning
//! ends by the rule's kind; the texts `export` prints for skipped members
//! (the skip line, the `--next` target heads, the empty-scan cause line,
//! the heir file's privacy line); and the key texts name the flag a value
//! was given in. Each test is one TRACE row (its name is the row's).

use crate::m9_common;

use m9_common::*;
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Evaluator, Op, Row, member_analysis};
use mr_codec::export as ex;
use mr_codec::guard;
use mr_codec::header::SlotTable;
use mr_codec::plates::{KeyFlag, read_key_in, unhardened_record_warning_in};
use mr_codec::template::{Keys, parse_template};
use mr_codec::walk::unit_walk;

/// A public testnet xpub at depth 3, child 0' (as `jf2_items`).
const TPUB: &str = "tpubDC7PmqTNh61xp4xuiYaAadYX3nzDBAeuGNpc89XMQLnAwquwCxPgrwnPqt3cbfe3aVevVaABgNLETSU2jrBGYNXubxxAc8vJXmCVqNYt92r";

/// `m11_cross`'s mixing card: slot 1 turns @1's block wait into a height
/// deadline beside its time deadline, a path with both kinds of `after()`
/// at every epoch (a row `create` refuses).
const MIX: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1950000000),older(144)))))";

fn mix_axis() -> EpochAxis {
    EpochAxis {
        delta_height: Some(52_560),
        delta_time: Some(15_778_800),
        anchor_height: Some(900_000),
        anchor_time: None,
    }
}

/// The mixing card's cause, the row check's text without "slot 1, epoch e: ".
const MIX_CAUSE: &str = "the row creates timelock mixing on a path (a height and a time after(), or a block and a time older(); BIP 379)";

/// `m9_guard`'s INSANE template: `keep off keep` leaves an `or_d` whose X
/// is never dissatisfiable, which does not type.
const INSANE: &str = "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),pk(@2)),and_v(v:pk(@3),older(144))))";

/// A template of `n` `or_i` branches, each `pk(@b)` then `m` `older()`s,
/// the first `p` of all olders `older(17)` (one byte longer than
/// `older(1)`), branch 0 ending with `after(h)`. Its script is long (the
/// size grows by one byte where `after(h + 52,560·e)` passes 2²³ − 1) and
/// insane (more than 201 opcodes), as any P2WSH miniscript over 3,600
/// bytes with at most 32 keys is.
fn long_template(n: usize, m: usize, p: usize, h: u32) -> String {
    let mut count = 0usize;
    let mut branches = Vec::new();
    for b in 0..n {
        let mut locks: Vec<String> = Vec::new();
        for _ in 0..m {
            locks.push(format!("older({})", if count < p { 17 } else { 1 }));
            count += 1;
        }
        if b == 0 {
            locks.push(format!("after({h})"));
        }
        let mut inner = locks.pop().expect("a lock");
        for l in locks.into_iter().rev() {
            inner = format!("and_v(v:{l},{inner})");
        }
        branches.push(format!("and_v(v:pk(@{b}),{inner})"));
    }
    fn tree(v: &[String]) -> String {
        if v.len() == 1 {
            return v[0].clone();
        }
        let mid = v.len() / 2;
        format!("or_i({},{})", tree(&v[..mid]), tree(&v[mid..]))
    }
    format!("wsh({})", tree(&branches))
}

/// A recovery evaluator of [`long_template`] with one all-`keep` row, the
/// height axis Δ = 52,560 with no anchor, and `after(8,388,607 − 2Δ)`: its
/// value is 8,388,607 = 2²³ − 1 at epoch 2 (a 3-byte push) and passes it at
/// epoch 3 (a 4-byte push). `p` is chosen so that slot 1's script is
/// exactly 3,600 bytes at epoch 2: over the limit from epoch 3 on.
fn long_evaluator() -> Evaluator {
    let h = 8_388_607 - 2 * 52_560;
    let build = |p: usize| -> Option<Evaluator> {
        let t = parse_template(
            &long_template(12, 80, p, h),
            Keys::Synthetic,
            mr_codec::Network::Testnet,
        )
        .ok()?;
        let walk = unit_walk(&t.descriptor).expect("walk");
        let n = walk.units.len();
        Evaluator::from_walk(walk, hx(52_560), vec![Row(vec![Op::Keep; n])]).ok()
    };
    let over = |ev: &Evaluator, e: u64| {
        member_analysis(ev.member(e, 1).expect("member").tree().expect("tree"))
            .size_error
            .is_some()
    };
    for p in 0..=960 {
        if let Some(ev) = build(p) {
            if !over(&ev, 2) && over(&ev, 3) {
                return ev;
            }
        }
    }
    panic!("no padding gives a 3,600-byte script at epoch 2");
}

// ---- (2) the size cause ------------------------------------------------------

/// §5a (spec PR 44 (2), review r171 M-4): `member_analysis` reports a
/// script over the size limit as its own cause, never as a type error.
#[test]
fn pr44_size_is_its_own_cause() {
    let ev = long_evaluator();
    let at = |e: u64| member_analysis(ev.member(e, 1).unwrap().tree().unwrap());
    let a3 = at(3);
    assert!(a3.size_error.is_some(), "{a3:?}");
    assert_eq!(a3.type_error, None, "{a3:?}");
    let a2 = at(2);
    assert_eq!(a2.size_error, None, "{a2:?}");
    assert_eq!(a2.type_error, None, "{a2:?}");
}

/// §5a (spec PR 44 (2), review r171 M-4, r172 N-3): the row check's text
/// for a script over the size limit is "slot <s>, epoch <e>: its P2WSH
/// script is over 3,600 bytes, which is not standard", never "not
/// well-typed".
#[test]
fn pr44_rowcheck_size_text() {
    let ev = long_evaluator();
    let m = ev.member(3, 1).unwrap();
    let e = guard::check_member_tree(m.checked_tree().unwrap(), 1, 3).unwrap_err();
    assert_eq!(e, Error::RowScriptSize { slot: 1, epoch: 3 });
    assert_eq!(
        e.to_string(),
        "slot 1, epoch 3: its P2WSH script is over 3,600 bytes, which is not standard"
    );
    assert!(!e.to_string().contains("well-typed"));
    // Its cause, as `export` names it: the text without "slot 1, epoch 3: ".
    assert_eq!(
        guard::row_check_cause(&ev, 3, 1).as_deref(),
        Some("its P2WSH script is over 3,600 bytes, which is not standard")
    );
}

/// §5a, §7 `export` (spec PR 44 (2)): a cause other than the size fails
/// every member, so recovery skips the slot's members from epoch 0; a slot
/// the row check passes skips none; slot 0 and a slot with no members
/// (a row with no spending path) are not the row check's.
#[test]
fn pr44_rowcheck_skip_from_epoch_zero() {
    let ev = ev_lenient(MIX, mix_axis(), &["keep to-deadline:0"]).unwrap();
    assert_eq!(guard::row_check_skip(&ev, 1), Some(0));
    assert_eq!(guard::row_check_skip(&ev, 0), None);
    assert_eq!(
        guard::row_check_cause(&ev, 5, 1).as_deref(),
        Some(MIX_CAUSE)
    );
    let ev = ev_lenient(INSANE, NONE, &["keep off keep"]).unwrap();
    assert_eq!(guard::row_check_skip(&ev, 1), Some(0));
    let ev = ev_lenient(OWNER_HEIR, hx(52_560), &["keep shift:+1"]).unwrap();
    assert_eq!(guard::row_check_skip(&ev, 1), None);
    // The long card fails at epoch 0 for its opcodes (not sane), and from
    // epoch 3 for its size too: every member is skipped, the cause of
    // each its own.
    let ev = long_evaluator();
    assert_eq!(guard::row_check_skip(&ev, 1), Some(0));
    let c0 = guard::row_check_cause(&ev, 0, 1).unwrap();
    assert!(c0.contains("not sane miniscript"), "{c0}");
}

/// §7 `export` (spec PR 44 (2), review r170 N-3, r171 N-1): for the script
/// size, which alone grows with the epoch (monotone), the skip starts at
/// its threshold epoch, found by search between epoch 0 (passing) and E_s
/// (failing).
#[test]
fn pr44_rowcheck_size_threshold_search() {
    for (hi, from) in [(20u64, 7u64), (20, 20), (20, 1), (1, 1), (9_488, 4_321)] {
        let calls = std::cell::Cell::new(0u32);
        let got = guard::threshold_epoch(0, hi, |e| {
            calls.set(calls.get() + 1);
            e >= from
        });
        assert_eq!(got, from, "hi {hi} from {from}");
        // A search, not a walk.
        assert!(calls.get() <= 16, "{} calls", calls.get());
    }
}

// ---- (2) §4's warning endings ----------------------------------------------

/// §5a (spec PR 44 (2), review r170 M-2): §4's warning for a row the row
/// check refuses ends "owner policy, which `create` refuses; recovery skips
/// this row's members that fail it and derives the rest".
#[test]
fn pr44_policy_warning_rowcheck_ending() {
    let ev = ev_lenient(MIX, mix_axis(), &["keep to-deadline:0"]).unwrap();
    let table = SlotTable::Rows(rows(&["keep to-deadline:0"]));
    let v = guard::policy_warnings(&ev, &table);
    assert_eq!(
        v.lines,
        vec![format!(
            "slot 1, epoch 0: {MIX_CAUSE}: owner policy, which `create` refuses; recovery skips this row's members that fail it and derives the rest"
        )]
    );
}

/// §5a (spec PR 44 (2), review r168 C-1): a duplicate row's warning ends
/// "owner policy, which `create` refuses; recovery derives its members as
/// any other's".
#[test]
fn pr44_policy_warning_duplicate_ending() {
    let older = "wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))";
    let ev = ev_lenient(older, NONE, &["keep set-wait:144"]).unwrap();
    let table = SlotTable::Rows(rows(&["keep set-wait:144"]));
    let v = guard::policy_warnings(&ev, &table);
    assert_eq!(v.lines.len(), 1, "{:?}", v.lines);
    assert!(
        v.lines[0].ends_with(
            ": owner policy, which `create` refuses; recovery derives its members as any other's"
        ),
        "{}",
        v.lines[0]
    );
    assert!(v.lines[0].starts_with("slot 1 produces the same script as slot 0"));
}

/// §5a (spec PR 44 (2)): a row with no spending path keeps its ending,
/// "owner policy, which `create` refuses; recovery derives every other
/// member and names this one", as built.
#[test]
fn pr44_policy_warning_no_path_ending() {
    let t = "tr(NUMS,{pk(@0),and_v(v:pk(@1),after(1260000))})";
    let ev = ev_lenient(t, hx(52_560), &["off off"]).unwrap();
    let table = SlotTable::Rows(rows(&["off off"]));
    let v = guard::policy_warnings(&ev, &table);
    assert_eq!(
        v.lines,
        vec![
            "slot 1: the row leaves no spending path: owner policy, which `create` refuses; recovery derives every other member and names this one"
                .to_owned()
        ]
    );
}

// ---- (2) the no-descriptor reasons -------------------------------------------

/// §7 `export` (spec PR 44 (2), review r170 I-2, M-4): where md-codec does
/// not write a skipped member's script, <reason> is one fixed phrase: "it is
/// not well-typed", "its P2WSH script is over 3,600 bytes, which is not
/// standard" or "a sortedmulti out of place, which md-codec does not
/// write"; a member md-codec writes (a mixing one) has none.
#[test]
fn pr44_no_descriptor_reason_phrases() {
    let ev = ev_lenient(INSANE, NONE, &["keep off keep"]).unwrap();
    assert_eq!(
        guard::no_descriptor_reason(ev.member(0, 1).unwrap().tree().unwrap()),
        Some("it is not well-typed")
    );
    let ev = long_evaluator();
    assert_eq!(
        guard::no_descriptor_reason(ev.member(3, 1).unwrap().tree().unwrap()),
        Some("its P2WSH script is over 3,600 bytes, which is not standard")
    );
    // Opcodes over the limit are not a reason: md-codec writes it.
    assert_eq!(
        guard::no_descriptor_reason(ev.member(2, 1).unwrap().tree().unwrap()),
        None
    );
    let ev = ev_lenient(MIX, mix_axis(), &["keep to-deadline:0"]).unwrap();
    assert_eq!(
        guard::no_descriptor_reason(ev.member(4, 1).unwrap().tree().unwrap()),
        None
    );
    let sm = Node {
        tag: Tag::SortedMulti,
        body: Body::MultiKeys {
            k: 2,
            indices: vec![0, 1, 2],
        },
    };
    let pk = Node {
        tag: Tag::Check,
        body: Body::Children(vec![Node {
            tag: Tag::PkK,
            body: Body::KeyArg { index: 3 },
        }]),
    };
    let nested = Node {
        tag: Tag::Wsh,
        body: Body::Children(vec![Node {
            tag: Tag::OrD,
            body: Body::Children(vec![sm, pk]),
        }]),
    };
    assert_eq!(
        guard::no_descriptor_reason(&nested),
        Some("a sortedmulti out of place, which md-codec does not write")
    );
}

// ---- (2) the texts `export` prints -------------------------------------------

/// §7 `export` *Members the row check refuses* (spec PR 44 (2), review r171
/// M-1, M-6, r172 N-1, N-5): the per-card, per-slot skip line, in full, and
/// ending at "may hold funds" (the heir file, a run whose targets are the
/// slot's skipped members).
#[test]
fn pr44_skip_line_text() {
    assert_eq!(
        ex::row_check_skip_line(1, "5bdd396d", None, "21 … 22, 25", MIX_CAUSE, false),
        format!(
            "skipped: slot 1 of card 5bdd396d at epochs 21 … 22, 25 (owner policy, which `create` refuses: {MIX_CAUSE}): no call here takes them; keep this card: its skipped members may hold funds; for a member's descriptor, run `mr export SAME_ARGUMENTS --next 0:5bdd396d:EPOCH/1`, EPOCH one of those epochs"
        )
    );
    assert_eq!(
        ex::row_check_skip_line(2, "5bdd396d", None, "0 … 12", MIX_CAUSE, true),
        format!(
            "skipped: slot 2 of card 5bdd396d at epochs 0 … 12 (owner policy, which `create` refuses: {MIX_CAUSE}): no call here takes them; keep this card: its skipped members may hold funds"
        )
    );
}

/// §7 `export` (spec PR 44 (2), review r170 I-1, I-2, r171 N-3, r172 N-2,
/// r173 M-1): a skipped `--next` target's heads: its descriptors' head, the
/// <reason> head, a seating's missing seats, and the head of a target no
/// seating fills.
#[test]
fn pr44_target_head_texts() {
    let c = "the row check's cause";
    assert_eq!(
        ex::skipped_target_head(
            1,
            1,
            "[card 5bdd396d, seating 2]",
            c,
            &ex::TargetHead::Descriptors
        ),
        "member (1, 1) [card 5bdd396d, seating 2] is skipped (owner policy, which `create` refuses: the row check's cause); its descriptors, for a recovery by hand with other tools:"
    );
    assert_eq!(
        ex::skipped_target_head(
            0,
            1,
            "[card 5bdd396d]",
            c,
            &ex::TargetHead::Reason("it is not well-typed")
        ),
        "member (0, 1) [card 5bdd396d] is skipped (owner policy, which `create` refuses: the row check's cause); no descriptor can be written for it (it is not well-typed)"
    );
    assert_eq!(
        ex::skipped_target_head(
            3,
            2,
            "[card 5bdd396d, seating 1]",
            c,
            &ex::TargetHead::Missing(vec![1])
        ),
        "member (3, 2) [card 5bdd396d, seating 1] is skipped (owner policy, which `create` refuses: the row check's cause); no descriptor can be written for it: seat @1 missing"
    );
    assert_eq!(
        ex::skipped_target_head(
            3,
            2,
            "[card 5bdd396d, seating 1]",
            c,
            &ex::TargetHead::Missing(vec![0, 2])
        ),
        "member (3, 2) [card 5bdd396d, seating 1] is skipped (owner policy, which `create` refuses: the row check's cause); no descriptor can be written for it: seats @0, @2 missing"
    );
    assert_eq!(
        ex::skipped_target_head(
            3,
            2,
            "[card 5bdd396d]",
            c,
            &ex::TargetHead::NoSeating {
                missing: vec![0, 2],
                undecided: Vec::new()
            }
        ),
        "member (3, 2) [card 5bdd396d] is skipped (owner policy, which `create` refuses: the row check's cause); no descriptor can be written for it: no seating fills it (seats @0, @2 missing)"
    );
}

/// §7 `export` (spec PR 44 (2), review r171 M-6, r172 M-5, r173 M-2): on a
/// card with a row the row check refuses, the "finds nothing" footer adds
/// "a row the row check refuses (§4's 'owner policy' warning above; a
/// 'skipped: …' line where the run reaches its slot), or a slot whose
/// written form fails (its 'note: … internal error' line above), is not
/// scanned: do not take this run as empty, and keep this card" (the text as
/// spec PR 48 (10) gives it); on another card it does not.
#[test]
fn pr44_empty_scan_cause_line() {
    let line = "  a row the row check refuses (§4's 'owner policy' warning above; a 'skipped: …' line where the run reaches its slot), or a slot whose written form fails (its 'note: … internal error' line above), is not scanned: do not take this run as empty, and keep this card";
    let with = ex::nothing_found_lines(12, "5bdd396d5f3722c2", false, true);
    assert_eq!(with.last().map(String::as_str), Some(line));
    let without = ex::nothing_found_lines(12, "5bdd396d5f3722c2", false, false);
    assert!(!without.iter().any(|l| l == line));
    assert_eq!(with.len(), without.len() + 1);
}

/// §7 `--heir-file` (spec PR 44 (2), review r171 N-5, r172 N-4): when the
/// run skips a slot for the row check, the privacy line reads "every
/// descriptor but the skipped members' (named in the file), and so every
/// address of those descriptors"; else as before.
#[test]
fn pr44_privacy_line_variant() {
    assert_eq!(ex::privacy(false), ex::PRIVACY);
    assert_eq!(
        ex::privacy(true),
        "privacy: this file holds every descriptor but the skipped members' (named in the file), and so every address of those descriptors, of these sets, and the card's strings and the plates in its spend lines, from which every epoch can be rebuilt, not only those above; whoever reads it can watch all these funds forever"
    );
}

// ---- (4) the key texts name the flag ------------------------------------------

/// §7 `--keys` paragraph, §2 (spec PR 44 (4), review r168 N-2): a value
/// that looks like seed material names `<flag>`, the flag it was given in.
#[test]
fn pr44_key_seed_material_names_flag() {
    let ms1 = "ms10leetsllhdmn9m42vcsamx24zrxgs3qrl7ahwvhw4fnzrhve25gvezzyqqtum9pgv99ycma";
    for (flag, name) in [
        (KeyFlag::Keys, "--keys"),
        (KeyFlag::SiblingKeys, "--sibling-keys"),
        (KeyFlag::KeysFile, "--keys"),
    ] {
        let e = read_key_in(1, &[ms1], flag).unwrap_err().to_string();
        assert_eq!(
            e,
            format!(
                "key 1: this value looks like an ms1 string (not echoed): seeds go in `--seeds`, and `{name}` takes mk1 plates or `[fingerprint/path]xpub` records"
            )
        );
    }
}

/// §2, §7 (spec PR 44 (4)): the no-hardened-step warning names `<flag>` in
/// its example, and for a `--keys-file` line reads "…(spec §3); a
/// `--keys-file` line is read as written: if the path should be hardened,
/// write each hardened step with h or `'`".
#[test]
fn pr44_key_unhardened_warning_forms() {
    let k = read_key_in(1, &[&format!("[f422b5bc/499/1/0]{TPUB}")], KeyFlag::Keys);
    // TPUB sits at a hardened child: refused (the stripped case); a key at
    // the master's children stands in for an unhardened one below.
    assert!(k.is_err());
    let head = "key 1: the record's path has no hardened step, unlike every Refugium path `m/Pr'/coin'/(32·r + i)'` (spec §3); ";
    let x = unhardened_xpub();
    let rec = format!("[f422b5bc/0/0/0]{x}");
    for (flag, tail) in [
        (KeyFlag::Keys, "if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)".to_owned()),
        (KeyFlag::SiblingKeys, "if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--sibling-keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)".to_owned()),
        (KeyFlag::KeysFile, "a `--keys-file` line is read as written: if the path should be hardened, write each hardened step with h or `'`".to_owned()),
    ] {
        let k = read_key_in(1, &[&rec], flag).expect("read");
        assert_eq!(
            unhardened_record_warning_in(&k, flag),
            Some(format!("{head}{tail}"))
        );
    }
}

/// §2 (spec PR 44 (4), review r170 M-8, r171 M-5): the stripped-record
/// refusal reads, as built, with the warning's advice naming `<flag>`, and
/// for a `--keys-file` line "…: a `--keys-file` line is read as written:
/// write each hardened step with h or `'`", with no merged-records hint.
#[test]
fn pr44_key_stripped_refusal_forms() {
    let rec = format!("[f422b5bc/270028/1/0]{TPUB}");
    let head =
        "key 1: the record's path has no hardened step, but its xpub's last step is hardened: ";
    for (flag, tail) in [
        (
            KeyFlag::Keys,
            "if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)",
        ),
        (
            KeyFlag::SiblingKeys,
            "if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--sibling-keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)",
        ),
        (
            KeyFlag::KeysFile,
            "a `--keys-file` line is read as written: write each hardened step with h or `'`",
        ),
    ] {
        let e = read_key_in(1, &[&rec], flag).unwrap_err().to_string();
        assert_eq!(e, format!("{head}{tail}"));
    }
}

/// §7 (spec PR 44 (4)): the merged-records hint's example names `<flag>`.
#[test]
fn pr44_key_merged_hint_names_flag() {
    let a = format!("[f422b5bc/270028/1/0]{TPUB}");
    let b = format!("@1=[4b79d969/270028/1/1]{TPUB}");
    for (flag, name) in [
        (KeyFlag::Keys, "--keys"),
        (KeyFlag::SiblingKeys, "--sibling-keys"),
        (KeyFlag::KeysFile, "--keys"),
    ] {
        let e = read_key_in(1, &[&a, &b], flag).unwrap_err().to_string();
        assert!(
            e.ends_with(&format!(
                "; if a shell merged records, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`{name} \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)"
            )),
            "{e}"
        );
    }
}

/// §7 (spec PR 44 (4)): the missing-strings refusal names `<flag>`, its
/// "; in `--keys-file`, …" clause only when <flag> is `--keys`.
#[test]
fn pr44_key_missing_strings_flag_clause() {
    let plate = unhardened_plate_strings();
    let one = [plate[0].as_str()];
    let base = "key 1: string 1 of a 2-string mk1 plate, given without the plate's other strings: give every string of the plate: in `";
    for (flag, want) in [
        (
            KeyFlag::Keys,
            format!(
                "{base}--keys`, in one quoted value or as values one after another; in `--keys-file`, on the lines that follow it"
            ),
        ),
        (
            KeyFlag::KeysFile,
            format!(
                "{base}--keys`, in one quoted value or as values one after another; in `--keys-file`, on the lines that follow it"
            ),
        ),
        (
            KeyFlag::SiblingKeys,
            format!("{base}--sibling-keys`, in one quoted value or as values one after another"),
        ),
    ] {
        let e = read_key_in(1, &one, flag).unwrap_err().to_string();
        assert_eq!(e, want);
    }
}

/// An xpub at depth 3 with unhardened child 0 (`m/0/0/0` of a test seed).
fn unhardened_xpub() -> String {
    let seed = mr_codec::corpus_m10a::SeedSpec::tag(0, "pr44")
        .seed()
        .expect("seed");
    let dp: bitcoin::bip32::DerivationPath = "m/0/0/0".parse().unwrap();
    seed.xpub_at(&dp, mr_codec::Network::Testnet)
        .expect("xpub")
        .to_string()
}

/// A 2-string mk1 plate's strings (a test seed's key at a seat path).
fn unhardened_plate_strings() -> Vec<String> {
    let spec = mr_codec::corpus_m10a::SeedSpec::tag(0, "pr44");
    let seed = spec.seed().expect("seed");
    let dp: bitcoin::bip32::DerivationPath = "m/270028'/1'/0'".parse().unwrap();
    let x = seed.xpub_at(&dp, mr_codec::Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(vec![[0, 0, 0, 0]], Some(seed.master_fingerprint()), dp, x);
    let v = mk_codec::encode(&kc).expect("mk1");
    assert_eq!(v.len(), 2, "a 2-string plate");
    v
}
