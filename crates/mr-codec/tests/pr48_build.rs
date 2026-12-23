//! Spec PR 48 ("Build readings of PR 44, Q1 to Q12, the r1 N-4 reading and
//! two texts as built", §4, §5a, §7) in the library: a bare `sh()` body's
//! script over 520 bytes is named as such, "its P2SH script is over 520
//! bytes, the most a spend may push", never "not well-typed" (reading (2));
//! the row-check mark tells the two sizes apart (reading (12)); and the
//! "finds nothing" footer's written-form clause (reading (10)). Each test is
//! one TRACE row (its name is the row's).

use crate::m9_common;

use m9_common::*;
use mr_codec::Error;
use mr_codec::describe::{self, OpMark};
use mr_codec::eval::{Evaluator, Op, ScriptSize, member_analysis};
use mr_codec::export as ex;
use mr_codec::guard;
use mr_codec::header::SlotTable;
use mr_codec::walk::unit_walk;

/// A bare `sh()` body: fourteen keys in a `multi`, the heir's `pkh` after
/// two waits and a height deadline. Its script is 519 bytes at slot 0 and
/// 520 at slot 1, whose `scale:1` turns `older(16)` (one byte, `OP_16`)
/// into `older(32)` (a two-byte push); the deadline `after(8,250,000 +
/// 52,560·e)` is a three-byte push to epoch 2 and passes 2²³ − 1 =
/// 8,388,607 at epoch 3 (8,407,680), a four-byte push: slot 1's script is
/// 521 bytes from epoch 3 on, over the 520-byte consensus limit
/// (`MAX_SCRIPT_ELEMENT_SIZE`), while slot 0's stays at 520.
pub const SH: &str = "sh(or_d(multi(1,@0,@1,@2,@3,@4,@5,@6,@7,@8,@9,@10,@11,@12,@13),and_v(v:pkh(@14),and_v(v:older(16),and_v(v:older(17),after(8250000))))))";

/// [`SH`]'s row.
pub const SH_ROW: &str = "keep scale:1";

/// The P2SH size cause, the row check's text without "slot <s>, epoch <e>: ".
const P2SH_CAUSE: &str = "its P2SH script is over 520 bytes, the most a spend may push";

/// The bare-`sh()` cause (spec PR 52, item 10), which [`SH`]'s every slot
/// meets first, from epoch 0: the erratum to PR 48's Build impact (2)
/// re-pins this file's `sh()` rows to it.
const BARE_SH_CAUSE: &str = "its bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it";

/// The recovery evaluator of [`SH`] on the height axis Δ = 52,560.
fn sh_evaluator() -> Evaluator {
    ev_lenient(SH, hx(52_560), &[SH_ROW]).expect("the sh() card's evaluator")
}

/// The script size of member (e, s), counted by rust-miniscript in the
/// legacy context, the one that raises `MaxRedeemScriptSizeExceeded` (review
/// r1 N-2): a script within the limit is counted by `script_size`; one over
/// it is refused at parse time by that very error, whose `got` is the size
/// (the error type is not exported, so its `Debug` is read).
fn script_bytes(ev: &Evaluator, e: u64, s: usize) -> usize {
    let text = ev.member(e, s).expect("member").script;
    let body = text
        .strip_prefix("sh(")
        .and_then(|t| t.strip_suffix(')'))
        .expect("an sh() body");
    let body = body.replace('@', "K");
    match miniscript::Miniscript::<String, miniscript::Legacy>::from_str_insane(&body) {
        Ok(ms) => ms.script_size(),
        Err(miniscript::Error::ContextError(c)) => {
            let d = format!("{c:?}");
            assert!(d.starts_with("MaxRedeemScriptSizeExceeded"), "{d}");
            let got = d.split("got: ").nth(1).expect("got");
            got.trim_end_matches(" }")
                .parse()
                .unwrap_or_else(|_| panic!("{d}"))
        }
        Err(other) => panic!("a miniscript: {other:?}"),
    }
}

// ---- (2) the P2SH size cause -------------------------------------------------

/// §5a (spec PR 48 (2), review r188 M-2): `member_analysis` reports a bare
/// `sh()` body's script over 520 bytes (rust-miniscript's
/// `MaxRedeemScriptSizeExceeded`) as a size, never as a type error, and
/// tells it from a P2WSH script's size.
#[test]
fn pr48_p2sh_size_is_its_own_cause() {
    let ev = sh_evaluator();
    // The fixture's arithmetic (above): slot 1 crosses 520 bytes at epoch 3.
    assert_eq!(script_bytes(&ev, 0, 0), 519);
    assert_eq!(script_bytes(&ev, 5, 0), 520);
    assert_eq!(script_bytes(&ev, 2, 1), 520);
    assert_eq!(script_bytes(&ev, 3, 1), 521);
    let at = |e: u64| member_analysis(ev.member(e, 1).unwrap().tree().unwrap());
    let a3 = at(3);
    assert!(a3.size_error.is_some(), "{a3:?}");
    assert_eq!(a3.size_kind, Some(ScriptSize::P2sh), "{a3:?}");
    assert_eq!(a3.type_error, None, "{a3:?}");
    let a2 = at(2);
    assert_eq!(a2.size_error, None, "{a2:?}");
    assert_eq!(a2.size_kind, None, "{a2:?}");
    assert_eq!(a2.type_error, None, "{a2:?}");
    assert_eq!(a2.sanity_error, None, "{a2:?}");
}

/// §5a (spec PR 48 (2)): the row check's text for a bare `sh()` body over
/// 520 bytes is "slot <s>, epoch <e>: its P2SH script is over 520 bytes,
/// the most a spend may push", never "not well-typed"; its cause, as
/// `export` names it, the text without "slot <s>, epoch <e>: ".
#[test]
fn pr48_p2sh_rowcheck_size_text() {
    // Re-pinned by spec PR 52 (item 10; the erratum to PR 48's Build impact
    // (2)): the bare-`sh()` cause is first among the row check's causes, so
    // slot 1 at epoch 3, over 520 bytes too, is named by it, never "not
    // well-typed"; the 520-byte text is pinned on a plain 16-key
    // `sh(multi(…))` (`pr52_p2sh_size_on_plain_sh_multi_16_keys`).
    let ev = sh_evaluator();
    let m = ev.member(3, 1).unwrap();
    let e = guard::check_member_tree(m.checked_tree().unwrap(), 1, 3).unwrap_err();
    assert_eq!(e, Error::BareShBody { slot: 1 });
    assert_eq!(e.to_string(), format!("slot 1: {BARE_SH_CAUSE}"));
    assert!(!e.to_string().contains("well-typed"));
    assert_eq!(
        guard::row_check_cause(&ev, 3, 1).as_deref(),
        Some(BARE_SH_CAUSE)
    );
    // Epoch 2, within 520 bytes, meets it too: the slot's own refusal.
    assert_eq!(
        guard::row_check_cause(&ev, 2, 1).as_deref(),
        Some(BARE_SH_CAUSE)
    );
}

/// §5a, §7 `export` (spec PR 48 (2), review r187 M-2, r188 M-2): the P2SH
/// size's threshold can come after epoch 0 (on a body other than [`SH`]'s
/// since spec PR 52: [`SH`]'s slots are each the bare-`sh()` rule's, from
/// epoch 0, slot 0 included).
#[test]
fn pr48_p2sh_skip_from_threshold_epoch() {
    // Re-pinned by spec PR 52 (item 10): the bare-`sh()` cause holds from
    // epoch 0, slot 0 included, and pre-empts the size threshold.
    let ev = sh_evaluator();
    assert!(ev.last_valid_epoch(1).unwrap() > 3);
    assert_eq!(guard::row_check_skip(&ev, 1), Some(0));
    assert_eq!(guard::row_check_skip(&ev, 0), Some(0));
}

/// §4, §5a (spec PR 48 (2), review r188 I-1): §4's warning for the row
/// names the P2SH size as the row check's cause at the epoch it fails (the
/// slot's last valid epoch), and ends as for any row the row check refuses.
#[test]
fn pr48_p2sh_policy_warning_text() {
    // Re-pinned by spec PR 52 (item 10): both slots warned with the
    // bare-`sh()` cause, slot 0 counting as a row, and the slot's ending.
    let ev = sh_evaluator();
    let v = guard::policy_warnings(&ev, &SlotTable::Rows(rows(&[SH_ROW])));
    let end = ": owner policy, which `create` refuses; recovery skips every member of this slot and derives the rest";
    assert_eq!(
        v.lines,
        vec![
            format!("slot 0: {BARE_SH_CAUSE}{end}"),
            format!("slot 1: {BARE_SH_CAUSE}{end}"),
        ]
    );
}

/// §7 `export` (spec PR 48 (2), review r187 M-2, r188 M-1): where md-codec
/// does not write a bare `sh()` body over 520 bytes, the no-descriptor
/// <reason> is "its P2SH script is over 520 bytes, the most a spend may
/// push"; a member within the limit has none.
#[test]
fn pr48_p2sh_no_descriptor_reason() {
    let ev = sh_evaluator();
    assert_eq!(
        guard::no_descriptor_reason(ev.member(3, 1).unwrap().tree().unwrap()),
        Some(P2SH_CAUSE)
    );
    assert_eq!(
        guard::no_descriptor_reason(ev.member(2, 1).unwrap().tree().unwrap()),
        None
    );
}

// ---- (12) the row-check mark -------------------------------------------------

/// §5a (spec PR 48 (12)): `mr units`' and `decode`'s row-check mark for an
/// operation whose member would pass the size limit tells the two sizes
/// apart: "its P2SH script would be over 520 bytes, the most a spend may
/// push" for a bare `sh()` body (add-wait on [`SH`]'s `multi` unit, 519 +
/// 5 bytes), never "not well-typed".
#[test]
fn pr48_describe_p2sh_size_mark() {
    let t = tpl(SH);
    let units = unit_walk(&t.descriptor).unwrap().units;
    let multi = units
        .iter()
        .position(|u| u.text.starts_with("multi("))
        .expect("the multi unit");
    assert_eq!(
        describe::op_mark(&t.descriptor, &units, multi, Op::AddWait(144)),
        // Re-pinned by spec PR 52 (item 10, review r212 N-5): the
        // bare-`sh()` mark, first among the causes, pre-empts the 520-byte
        // one, which every lock-adding operation on a bare `sh()` meets.
        OpMark::RowCheck(
            "its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it".into()
        )
    );
}

// ---- (9) the no-seating head names undecided seats -----------------------------

/// §7 `export` (spec PR 48 (9), review r187 N-1): the "no seating fills it"
/// head names undecided seats as undecided, "(seats @<i>, @<j>
/// undecided)", "(seat @<i> undecided)" for one, and both kinds as "(seat
/// @<i> missing; seats @<j>, @<k> undecided)"; missing seats alone as
/// before.
#[test]
fn pr48_no_seating_head_texts() {
    let c = "the row check's cause";
    let head = |missing: Vec<u8>, undecided: Vec<u8>| {
        ex::skipped_target_head(
            3,
            2,
            "[card 5bdd396d]",
            c,
            &ex::TargetHead::NoSeating { missing, undecided },
        )
    };
    let lead = "member (3, 2) [card 5bdd396d] is skipped (owner policy, which `create` refuses: the row check's cause); no descriptor can be written for it: no seating fills it";
    assert_eq!(
        head(vec![], vec![0, 2]),
        format!("{lead} (seats @0, @2 undecided)")
    );
    assert_eq!(head(vec![], vec![1]), format!("{lead} (seat @1 undecided)"));
    assert_eq!(
        head(vec![0], vec![1, 2]),
        format!("{lead} (seat @0 missing; seats @1, @2 undecided)")
    );
    assert_eq!(head(vec![1], vec![]), format!("{lead} (seat @1 missing)"));
    assert_eq!(
        head(vec![0, 2], vec![]),
        format!("{lead} (seats @0, @2 missing)")
    );
}

// ---- (10) the "finds nothing" footer -----------------------------------------

/// §7 *Recovery* (spec PR 48 (10), review r188 I-2, r189 M-3): on a card
/// with a row the row check refuses or a slot whose written form fails, the
/// "finds nothing" footer's cause line names both, "a row the row check
/// refuses (§4's 'owner policy' warning above; a 'skipped: …' line where the
/// run reaches its slot), or a slot whose written form fails (its 'note: …
/// internal error' line above), is not scanned: do not take this run as
/// empty, and keep this card".
#[test]
fn pr48_nothing_found_written_form_clause() {
    let line = "  a row the row check refuses (§4's 'owner policy' warning above; a 'skipped: …' line where the run reaches its slot), or a slot whose written form fails (its 'note: … internal error' line above), is not scanned: do not take this run as empty, and keep this card";
    let with = ex::nothing_found_lines(12, "5bdd396d5f3722c2", false, true);
    assert_eq!(with.last().map(String::as_str), Some(line));
    let without = ex::nothing_found_lines(12, "5bdd396d5f3722c2", false, false);
    assert!(!without.iter().any(|l| l == line));
    assert_eq!(with.len(), without.len() + 1);
}
