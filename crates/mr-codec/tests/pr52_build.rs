//! Spec PR 52 ("Build readings of PRs 48 and 49, Q1 to Q9, bare sh() and
//! nested segwit cost", §4, §5a, §7 *Spending cost*) in the library: a bare
//! `sh()` holds only a plain `pk`, `pkh`, `multi` or `sortedmulti` with no
//! lock (item 10), the slot's own refusal; the spending cost of a bare
//! `sh()` path (item 11) and of the nested segwit forms (item 12). Each test
//! is one TRACE row (its name is the row's).
//!
//! The expected weights are the spec's hand checks (§7 *Spending cost*,
//! L15660-15678 at `9d820cd`), checked against rust-miniscript's
//! `Sh::max_weight_to_satisfy` in `vendor/miniscript/src/descriptor/sh.rs`.

use crate::m9_common;

use m9_common::*;
use mr_codec::Error;
use mr_codec::cost::{tree_costs, vbytes_text};
use mr_codec::describe::{self, OpMark};
use mr_codec::eval::{Op, bare_sh_refused};
use mr_codec::guard;
use mr_codec::header::SlotTable;
use mr_codec::walk::unit_walk;

/// The cause text of the rule, recovery's (spec §5a).
const CAUSE: &str = "its bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it";

/// The mark text (spec §5a, `mr units` and `decode`).
const MARK: &str = "its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it";

/// §4's ending for the slot's own refusal (review r213 M-1).
const ENDING: &str = ": owner policy, which `create` refuses; recovery skips every member of this slot and derives the rest";

/// The spec PR 48 fixture: a bare `sh()` body of miniscript (a card from
/// elsewhere; `create` now refuses its template).
const SH: &str = "sh(or_d(multi(1,@0,@1,@2,@3,@4,@5,@6,@7,@8,@9,@10,@11,@12,@13),and_v(v:pkh(@14),and_v(v:older(16),and_v(v:older(17),after(8250000))))))";

/// The largest path weight of slot 0 of `text` (no epoch axis).
fn largest(text: &str) -> u64 {
    let e = ev(text, NONE, &[]);
    tree_costs(e.member(0, 0).unwrap().tree().unwrap())
        .unwrap_or_else(|err| panic!("{text}: {err}"))
        .iter()
        .map(|c| c.weight_wu)
        .max()
        .expect("a path")
}

#[test]
fn pr52_bare_sh_rule_bodies() {
    // Spec §5a: admitted, a plain `pk`, `pkh`, `multi` or `sortedmulti`, and
    // the nested segwit forms, which are not bare.
    for t in [
        "sh(pk(@0))",
        "sh(pkh(@0))",
        "sh(multi(2,@0,@1,@2))",
        "sh(sortedmulti(2,@0,@1,@2))",
        "sh(wsh(pk(@0)))",
        "sh(wsh(and_v(v:pk(@0),older(144))))",
        "sh(wpkh(@0))",
        "wsh(and_v(v:pk(@0),older(144)))",
        "wpkh(@0)",
    ] {
        assert!(!bare_sh_refused(&tpl(t).descriptor.tree), "{t}");
    }
    // Refused: any other body (a lock makes it miniscript).
    for t in [
        "sh(and_v(v:pk(@0),older(144)))",
        "sh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        "sh(and_v(v:multi(2,@0,@1,@2),older(144)))",
        SH,
    ] {
        assert!(bare_sh_refused(&tpl(t).descriptor.tree), "{t}");
    }
}

#[test]
fn pr52_bare_sh_row_check_cause_first() {
    // Spec §5a: the row check's bare-`sh()` cause, first among its causes:
    // the fixture's slot 1 at epoch 3 is over 520 bytes too, and is named by
    // the bare-`sh()` cause, with no epoch (the slot's own refusal).
    let e = ev_lenient(SH, hx(52_560), &["keep scale:1"]).unwrap();
    let m = e.member(3, 1).unwrap();
    let err = guard::check_member_tree(m.checked_tree().unwrap(), 1, 3).unwrap_err();
    assert_eq!(err, Error::BareShBody { slot: 1 });
    assert_eq!(err.to_string(), format!("slot 1: {CAUSE}"));
    // `export`'s <cause>, without its head, at any epoch of the slot.
    assert_eq!(guard::row_check_cause(&e, 0, 1).as_deref(), Some(CAUSE));
    let last = e.last_valid_epoch(1).unwrap();
    assert_eq!(
        guard::row_check_cause(&e, last + 1, 1).as_deref(),
        Some(CAUSE)
    );
    // Slot 0, the template itself, counts as a row.
    assert_eq!(
        guard::bare_sh_slot(&e, 0),
        Some(Error::BareShBody { slot: 0 })
    );
    assert_eq!(
        guard::bare_sh_slot(&e, 1),
        Some(Error::BareShBody { slot: 1 })
    );
}

#[test]
fn pr52_bare_sh_slot_skipped_from_epoch_0() {
    // Spec §5a, §7 `export` (review r211 M-6): the slot's own refusal holds
    // from epoch 0, slot 0 included, so recovery skips every member of the
    // slot (re-pins spec PR 48's threshold row: the bare-`sh()` cause
    // pre-empts the size threshold, erratum to PR 48's Build impact (2)).
    let e = ev_lenient(SH, hx(52_560), &["keep scale:1"]).unwrap();
    assert_eq!(guard::row_check_skip(&e, 0), Some(0));
    assert_eq!(guard::row_check_skip(&e, 1), Some(0));
    // A plain body passes.
    let p = ev_lenient("sh(multi(2,@0,@1,@2))", NONE, &[]).unwrap();
    assert_eq!(guard::bare_sh_slot(&p, 0), None);
    assert_eq!(guard::row_check_skip(&p, 0), None);
}

#[test]
fn pr52_bare_sh_policy_warning_text() {
    // Spec §5a, §4 (review r212 M-1, r213 M-1): a card from elsewhere is
    // warned per slot, slot 0 counting as a row, ending "recovery skips
    // every member of this slot and derives the rest".
    let e = ev_lenient(SH, hx(52_560), &["keep scale:1"]).unwrap();
    let v = guard::policy_warnings(&e, &SlotTable::Rows(rows(&["keep scale:1"])));
    assert_eq!(
        v.lines,
        vec![
            format!("slot 0: {CAUSE}{ENDING}"),
            format!("slot 1: {CAUSE}{ENDING}"),
        ]
    );
    // A lock row on a plain `sh(multi(…))`: only the row's slot.
    let m = ev_lenient("sh(multi(2,@0,@1,@2))", hx(52_560), &["add-wait:144"]).unwrap();
    let v = guard::policy_warnings(&m, &SlotTable::Rows(rows(&["add-wait:144"])));
    assert_eq!(v.lines, vec![format!("slot 1: {CAUSE}{ENDING}")]);
}

#[test]
fn pr52_p2sh_size_on_plain_sh_multi_16_keys() {
    // Erratum to spec PR 48's Build impact (2): the 520-byte text pinned on
    // a plain `sh(multi(…))` of 16 keys at epoch 0 (3 + 34 · 16 = 547
    // bytes), which the bare-`sh()` rule admits. The md1 tree is built over
    // a 15-key template (513 bytes, within the limit) with a 16th key.
    let t = tpl("sh(multi(1,@0,@1,@2,@3,@4,@5,@6,@7,@8,@9,@10,@11,@12,@13,@14))");
    let mut tree = t.descriptor.tree.clone();
    fn multi(tree: &mut md_codec::tree::Node) -> &mut Vec<u8> {
        let md_codec::tree::Body::Children(c) = &mut tree.body else {
            panic!("sh() children")
        };
        let md_codec::tree::Body::MultiKeys { indices, .. } = &mut c[0].body else {
            panic!("a multi")
        };
        indices
    }
    assert_eq!(multi(&mut tree).len(), 15);
    assert_eq!(
        guard::check_member_tree(&tree, 0, 0),
        Ok(()),
        "15 keys, 513 bytes"
    );
    multi(&mut tree).push(15);
    assert!(!bare_sh_refused(&tree));
    let err = guard::check_member_tree(&tree, 0, 0).unwrap_err();
    assert_eq!(err, Error::RowScriptSizeP2sh { slot: 0, epoch: 0 });
    assert_eq!(
        err.to_string(),
        "slot 0, epoch 0: its P2SH script is over 520 bytes, the most a spend may push"
    );
}

#[test]
fn pr52_describe_bare_sh_mark() {
    // Spec §5a (review r212 N-5): `mr units`' and `decode`'s mark of
    // add-wait and add-deadline on a bare `sh()` unit is the bare-`sh()`
    // cause, which pre-empts the 520-byte one (re-pins spec PR 48's P2SH
    // mark row, whose add-wait now meets this cause first).
    for t in ["sh(multi(2,@0,@1,@2))", "sh(pkh(@0))", SH] {
        let d = tpl(t).descriptor;
        let units = unit_walk(&d).unwrap().units;
        let u = 0;
        for op in [Op::AddWait(144), Op::AddDeadlineHeight(1)] {
            assert_eq!(
                describe::op_mark(&d, &units, u, op),
                OpMark::RowCheck(MARK.to_owned()),
                "{t} {op}"
            );
        }
    }
}

// ---- item 11: a bare `sh()` path's cost ----------------------------------------

#[test]
fn pr52_cost_sh_multi_2_of_3() {
    // rs 105 bytes (push 2), L = 1 + 2 · 73 + 2 + 105 = 254, varint 3:
    // 164 + 4 · (3 − 1 + 254) = 1,188 WU, 297 vB.
    assert_eq!(largest("sh(multi(2,@0,@1,@2))"), 1_188);
    assert_eq!(vbytes_text(1_188), "297.0");
}

#[test]
fn pr52_cost_sh_multi_1_of_2() {
    // rs 71 bytes (push 1), L = 1 + 73 + 1 + 71 = 146: 164 + 4 · 146 = 748.
    assert_eq!(largest("sh(multi(1,@0,@1))"), 748);
    assert_eq!(vbytes_text(748), "187.0");
}

#[test]
fn pr52_cost_sh_pk() {
    // rs 35, L = 73 + 1 + 35 = 109: 164 + 4 · 109 = 600 WU, 150 vB.
    assert_eq!(largest("sh(pk(@0))"), 600);
}

#[test]
fn pr52_cost_sh_pkh() {
    // rs 25, L = 107 + 1 + 25 = 133 (the key, 34 bytes with its push):
    // 164 + 4 · 133 = 696 WU, 174 vB.
    assert_eq!(largest("sh(pkh(@0))"), 696);
}

#[test]
fn pr52_cost_sh_wsh_pk() {
    // (41 + 35) · 4 = 304 + a witness of 110 (count 1, signature 73,
    // witness script 35 and its length 1): 414 WU, 103.5 vB.
    assert_eq!(largest("sh(wsh(pk(@0)))"), 414);
    assert_eq!(vbytes_text(414), "103.5");
}

#[test]
fn pr52_cost_sh_wpkh() {
    // (41 + 23) · 4 = 256 + 108: 364 WU, 91 vB.
    assert_eq!(largest("sh(wpkh(@0))"), 364);
    assert_eq!(vbytes_text(364), "91.0");
}
