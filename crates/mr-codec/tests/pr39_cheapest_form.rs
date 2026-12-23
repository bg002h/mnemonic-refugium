//! Spec PR 39 (§9 Q46): §5a "Cheapest form of an added lock" and "No bare
//! `0` or `1` in any text `mr` writes". Each test is one TRACE row (its name
//! is the row's).

use crate::pr39_common;

use std::collections::BTreeMap;
use std::str::FromStr;

use md_codec::tag::Tag;
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Evaluator, Member, Op, Row, member_analysis};
use mr_codec::guard;
use mr_codec::template::{Keys, parse_template};
use mr_codec::tree::{
    AsWritten, EBody, ENode, Ids, Lock, Renderer, bare_constants, from_md1, render_plain,
};
use mr_codec::walk::{UnitKind, unit_walk};
use pr39_common::*;

/// A height axis with an anchor (add-deadline needs the deadline function)
/// and a time axis, so every lock kind has a delta.
const AXIS: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(900_000),
    anchor_time: Some(1_700_000_000),
};

/// Letter keys → `@i` placeholders, in order of first appearance.
fn placeholders(text: &str) -> String {
    let mut map: BTreeMap<char, usize> = BTreeMap::new();
    let b: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, &c) in b.iter().enumerate() {
        let lone = c.is_ascii_uppercase()
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != '_')
            && b.get(i + 1).is_none_or(|n| !n.is_ascii_alphanumeric());
        if lone {
            let n = map.len();
            let k = *map.entry(c).or_insert(n);
            out.push_str(&format!("@{k}"));
        } else {
            out.push(c);
        }
    }
    out
}

fn evaluator(template: &str, rows: &[&str]) -> Result<Evaluator, Error> {
    let t = parse_template(template, Keys::Synthetic, mr_codec::Network::Testnet)?;
    Evaluator::new(
        &t.descriptor,
        AXIS,
        rows.iter().map(|r| r.parse().unwrap()).collect(),
    )
}

fn member(template: &str, row: &str) -> Member {
    evaluator(template, &[row])
        .unwrap_or_else(|e| panic!("{template} {row}: {e}"))
        .member(0, 1)
        .unwrap()
}

/// A member's md1 tree as a working tree.
fn enode(n: &md_codec::tree::Node) -> ENode {
    from_md1(n, &mut Ids(0)).unwrap()
}

/// `(ctx, body)` of a member tree, keys as letters (`A` = stored `@0`).
fn body_of(n: &md_codec::tree::Node) -> (&'static str, String) {
    let e = enode(n);
    let key = |i: u8| ((b'A' + i) as char).to_string();
    let liana = || "L".to_owned();
    let full = Renderer {
        key: &key,
        liana: &liana,
        values: &AsWritten,
    }
    .render(&e)
    .unwrap();
    if let Some(b) = full.strip_prefix("wsh(") {
        ("wsh", b[..b.len() - 1].to_owned())
    } else if let Some(b) = full.strip_prefix("tr(") {
        let b = &b[..b.len() - 1];
        let comma = b.find(',').unwrap();
        ("tr", b[comma + 1..].to_owned())
    } else {
        panic!("{full}")
    }
}

/// The written form of a checked body must keep everything the property test
/// asks of it (spec §5a, r147 I-2; Build impact (6)).
fn check_written(ctx: &str, checked: &str, written: &str) -> Result<(), String> {
    let c = verdict(ctx, &unmarked(checked));
    if !c.ok() {
        return Ok(());
    }
    let w = verdict(ctx, written);
    let mut bad = Vec::new();
    if let Some(e) = &w.error {
        bad.push(format!("type error {e}"));
    } else {
        if !w.sane || !w.dsane {
            bad.push("not sane".into());
        }
        if w.lift != c.lift {
            bad.push(format!("paths {} != {}", w.lift, c.lift));
        }
        if w.size > c.size {
            bad.push(format!("script {} > {}", w.size, c.size));
        }
        if w.maxsat > c.maxsat {
            bad.push(format!("max-sat {} > {}", w.maxsat, c.maxsat));
        }
    }
    if let Err(e) = coldcard_body(written) {
        bad.push(format!("Coldcard refuses: {e}"));
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("{ctx} {checked} -> {written}: {}", bad.join("; ")))
    }
}

// ---- the text rule ---------------------------------------------------------

/// §5a "No bare `0` or `1`" L6563: every text `mr` prints writes md1's
/// constant nodes as rust-miniscript prints them, `t:`, `l:`, `u:` and
/// `and_n`, wrapper letters joined (`tv:older(3)`, `sln:older(144)`), never
/// `t:v:` and never a bare `0` or `1` in those places.
#[test]
fn pr39_render_sugars_constants() {
    let cases = [
        ("wsh", "andor(pk(A),tv:older(3),pk(B))"),
        ("wsh", "thresh(2,pk(A),s:pk(B),sln:older(144))"),
        ("wsh", "or_d(pk(A),u:pk(B))"),
        ("wsh", "or_d(u:pk(A),pk(B))"),
        ("wsh", "or_d(pk(A),l:pk(B))"),
        ("wsh", "and_n(pk(A),tv:older(144))"),
        ("wsh", "and_n(pk(A),pk(B))"),
        ("wsh", "or_d(pk(A),and_n(pk(B),n:older(9)))"),
        ("wsh", "andor(pk(A),tvc:pk_k(B),pk(C))"),
        ("tr", "andor(pk(A),tv:after(1325536),pk(B))"),
        (
            "wsh",
            "andor(pk(A),tv:older(3),and_v(v:pkh(H),after(1325536)))",
        ),
    ];
    for (ctx, text) in cases {
        let tree = parse(ctx, text);
        let ours = body_text(&tree);
        // rust-miniscript's own Display of the same script.
        let theirs = {
            use miniscript::{Miniscript, Segwitv0, Tap};
            if ctx == "tr" {
                Miniscript::<String, Tap>::from_str_insane(text)
                    .unwrap()
                    .to_string()
            } else {
                Miniscript::<String, Segwitv0>::from_str_insane(text)
                    .unwrap()
                    .to_string()
            }
        };
        assert_eq!(ours, theirs, "{text}");
        assert!(!ours.contains("t:v:"), "{ours}");
        assert!(bare_constants(&tree).is_empty(), "{ours}");
        coldcard_body(&ours).unwrap_or_else(|e| panic!("{ours}: {e}"));
    }
    // The unsugared md1 node spellings are gone from the text.
    let t = body_text(&parse("wsh", "andor(pk(A),tv:older(3),pk(B))"));
    assert_eq!(t, "andor(pk(A),tv:older(3),pk(B))");
    assert!(!t.contains(",1)"));
    let t = body_text(&parse("wsh", "thresh(2,pk(A),s:pk(B),sln:older(144))"));
    assert_eq!(t, "thresh(2,pk(A),s:pk(B),sln:older(144))");
    assert!(!t.contains("or_i(0"));
}

/// §5a "No bare `0` or `1`" L6573: "A template constant anywhere else (such
/// as `andor(X,0,Z)`) still prints bare"; [`bare_constants`] names it, and
/// no `t:`, `l:`, `u:` or `and_n` constant.
#[test]
fn pr39_render_bare_constant_elsewhere() {
    let tree = parse("wsh", "andor(pk(A),0,pk(B))");
    assert_eq!(body_text(&tree), "andor(pk(A),0,pk(B))");
    let bare = bare_constants(&tree);
    assert_eq!(bare.len(), 1);
    assert_eq!(tree.find(bare[0]).unwrap().tag, Tag::False);
    assert!(coldcard_body("andor(pk(A),0,pk(B))").is_err());
    // or_i(0,0) prints u:0: one bare 0 (rust-miniscript writes it so).
    let tree = parse("wsh", "or_d(pk(A),or_i(0,0))");
    assert_eq!(body_text(&tree), "or_d(pk(A),u:0)");
    assert_eq!(bare_constants(&tree).len(), 1);
    for text in [
        "and_n(pk(A),pk(B))",
        "or_d(pk(A),l:pk(B))",
        "andor(pk(A),tv:older(3),pk(B))",
    ] {
        assert!(bare_constants(&parse("wsh", text)).is_empty(), "{text}");
    }
}

// ---- the lowering: per-site forms --------------------------------------------

/// §5a *The `or_d` X site* L6464: `andor(X,tv:L,Z)` is written `andor(X,L,Z)`
/// when the `andor`'s slot does not need u, and `andor(X,n:L,Z)` when it does.
#[test]
fn pr39_lower_or_d_x_site() {
    assert_eq!(
        lower_body("wsh", "andor(pk(A),tv:@older(3),pk(B))"),
        "andor(pk(A),older(3),pk(B))"
    );
    // The X of another or_d needs u (and d).
    assert_eq!(
        lower_body("wsh", "or_d(andor(pk(A),tv:@older(3),pk(B)),pk(C))"),
        "or_d(andor(pk(A),n:older(3),pk(B)),pk(C))"
    );
    // An or_b child needs d, not u.
    assert_eq!(
        lower_body("wsh", "or_b(andor(pk(A),tv:@after(1325536),pk(B)),a:pk(C))"),
        "or_b(andor(pk(A),after(1325536),pk(B)),a:pk(C))"
    );
}

/// §5a *The `and_n` site* L6467: four forms by the slot's needs, and the
/// `and_v(v:X,L)` / `and_v(v:L,X)` choice by X's last opcode.
#[test]
fn pr39_lower_and_n_site() {
    // Needs neither: X ends in CHECKSIG / CHECKMULTISIG / EQUAL / NUMEQUAL.
    assert_eq!(
        lower_body("wsh", "and_n(pk(A),tv:@older(144))"),
        "and_v(v:pk(A),older(144))"
    );
    assert_eq!(
        lower_body("wsh", "and_n(multi(2,A,B,C),tv:@older(144))"),
        "and_v(v:multi(2,A,B,C),older(144))"
    );
    assert_eq!(
        lower_body("tr", "and_n(multi_a(2,A,B,C),tv:@older(144))"),
        "and_v(v:multi_a(2,A,B,C),older(144))"
    );
    assert_eq!(
        lower_body(
            "wsh",
            "and_n(thresh(2,pk(A),s:pk(B),s:pk(C)),tv:@older(144))"
        ),
        "and_v(v:thresh(2,pk(A),s:pk(B),s:pk(C)),older(144))"
    );
    // ... otherwise and_v(v:L,X) (or_d ends in ENDIF, and_b in BOOLAND).
    assert_eq!(
        lower_body("wsh", "and_n(or_d(pk(A),pk(B)),tv:@older(144))"),
        "and_v(v:older(144),or_d(pk(A),pk(B)))"
    );
    assert_eq!(
        lower_body("wsh", "and_n(and_b(pk(A),s:pk(B)),tv:@older(144))"),
        "and_v(v:older(144),and_b(pk(A),s:pk(B)))"
    );
    // Needs u, not d: and_v(v:L,X).
    assert_eq!(
        lower_body(
            "wsh",
            "or_d(andor(pk(P),and_n(pk(A),tv:@older(144)),pk(Q)),pk(R))"
        ),
        "or_d(andor(pk(P),and_v(v:older(144),pk(A)),pk(Q)),pk(R))"
    );
    // Needs d and u: and_n(X,n:L).
    assert_eq!(
        lower_body(
            "wsh",
            "thresh(2,and_n(pk(A),tv:@older(144)),s:pk(P),s:pk(Q))"
        ),
        "thresh(2,and_n(pk(A),n:older(144)),s:pk(P),s:pk(Q))"
    );
    // Needs d, not u: and_n(X,L).
    assert_eq!(
        lower_body("wsh", "or_b(and_n(pk(A),tv:@older(144)),a:pk(P))"),
        "or_b(and_n(pk(A),older(144)),a:pk(P))"
    );
}

/// §5a *The `and_v` site* L6474: `and_v(v:L,X)` is written `and_v(v:X,L)`
/// when X is B-typed, its last opcode has a `VERIFY` form and the slot does
/// not need u; otherwise unchanged.
#[test]
fn pr39_lower_and_v_site() {
    assert_eq!(
        lower_body(
            "wsh",
            "or_d(pk(A),and_v(v:@older(144),and_v(v:pk(B),pk(C))))"
        ),
        "or_d(pk(A),and_v(v:and_v(v:pk(B),pk(C)),older(144)))"
    );
    // The slot needs u (the Z of an or_d inside an or_d's X): unchanged.
    assert_eq!(
        lower_body(
            "wsh",
            "or_d(or_d(pk(P),and_v(v:@older(144),and_v(v:pk(B),pk(C)))),pk(Q))"
        ),
        "or_d(or_d(pk(P),and_v(v:older(144),and_v(v:pk(B),pk(C)))),pk(Q))"
    );
    // X ends in ENDIF (or_i): unchanged.
    assert_eq!(
        lower_body("wsh", "or_d(pk(A),and_v(v:@older(144),or_i(pk(B),pk(C))))"),
        "or_d(pk(A),and_v(v:older(144),or_i(pk(B),pk(C))))"
    );
    // X is V-typed (under a t:-free and_v pair's V position): unchanged.
    assert_eq!(
        lower_body("wsh", "and_v(and_v(v:@older(144),v:pk(A)),pk(B))"),
        "and_v(and_v(v:older(144),v:pk(A)),pk(B))"
    );
}

/// §5a *The `or_c` X site* L6478: `andor(X,v:L,Z)` is already the smallest
/// and is unchanged; so is the form a removal of its Z leaves,
/// `and_v(v:X,v:L)` (r148 N-7).
#[test]
fn pr39_lower_or_c_x_site_unchanged() {
    assert_eq!(
        lower_body(
            "wsh",
            "and_v(or_c(pk(P),andor(pk(A),v:@older(144),v:pk(W))),pk(Q))"
        ),
        "and_v(or_c(pk(P),andor(pk(A),v:older(144),v:pk(W))),pk(Q))"
    );
    assert_eq!(
        lower_body("wsh", "and_v(and_v(v:pk(A),v:@older(144)),pk(B))"),
        "and_v(and_v(v:pk(A),v:older(144)),pk(B))"
    );
}

/// §5a L6418: only a lock "that add-wait or add-deadline inserted" is
/// lowered: a template's own `tv:older()` in the same shapes stays.
#[test]
fn pr39_lower_template_locks_untouched() {
    for text in [
        "andor(pk(A),tv:older(3),pk(B))",
        "and_n(pk(A),tv:older(144))",
        "or_d(pk(A),and_v(v:older(144),and_v(v:pk(B),pk(C))))",
    ] {
        assert_eq!(lower_body("wsh", text), text);
    }
}

/// §5a L6429: "Sites and their slots' needs are read on the checked form
/// (r147 I-1) … so lowering one site never changes another's form": the
/// vector with add-wait v′ on `pk(@0)` and v on the root of
/// `wsh(or_d(pk(@0),pk(@1)))` (checked
/// `and_n(andor(pk(@0),tv:older(v′),pk(@1)),tv:older(v))`).
#[test]
fn pr39_lower_needs_read_on_checked_form() {
    assert_eq!(
        lower_body(
            "wsh",
            "and_n(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288))"
        ),
        "and_v(v:older(288),andor(pk(A),n:older(144),pk(B)))"
    );
    assert_eq!(
        lower_body(
            "tr",
            "and_n(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288))"
        ),
        "and_v(v:older(288),andor(pk(A),n:older(144),pk(B)))"
    );
}

// ---- the property test over the review harness's corpus ----------------------

/// §5a L6436 (r147 I-2) and Build impact (6): over every site, unit,
/// position, `wsh`/`tr` and lock kind, plus composites and removals, the
/// written form of every member whose checked form is typed and sane is
/// typed and sane, keeps the checked form's spending paths, is no larger in
/// script or maximum satisfaction, and is read by Coldcard's operator and
/// wrapper list. `MR_PR39_DUMP=<file>` writes `ctx<TAB>checked<TAB>written<TAB>sane`
/// for the harness cross-check.
#[test]
fn pr39_written_form_property() {
    let cases = corpus();
    assert!(cases.len() >= 8_411, "{} cases", cases.len());
    let mut sane = 0usize;
    let mut bad = Vec::new();
    let mut dump = String::new();
    for c in &cases {
        let written = lower_body(c.ctx, &c.checked);
        let ok = verdict(c.ctx, &unmarked(&c.checked)).ok();
        dump.push_str(&format!("{}\t{}\t{}\t{ok}\n", c.ctx, c.checked, written));
        if ok {
            sane += 1;
        }
        if let Err(e) = check_written(c.ctx, &c.checked, &written) {
            bad.push(e);
        }
    }
    if let Some(path) = std::env::var_os("MR_PR39_DUMP") {
        std::fs::write(path, dump).unwrap();
    }
    assert!(sane >= 4_891, "{sane} sane checked forms");
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad[..bad.len().min(10)].join("\n")
    );
}

/// The same property over members `mr` itself makes: every add-wait and
/// add-deadline (height and time) on every unit of templates built from the
/// corpus's positions and units, in `wsh` and `tr`, alone and with `off` on
/// each other branch, through the evaluator (spec §5a L6436, Build impact
/// (6): "over every site, position, `wsh`/`tr` and lock kind, plus
/// composites and removals").
#[test]
fn pr39_written_form_rows_property() {
    let mut templates = Vec::new();
    for (_, p) in B_POS {
        for x in WSH_X {
            templates.push(format!("wsh({})", placeholders(&p.replace('#', x))));
        }
        for x in TR_X {
            templates.push(placeholders(&format!("tr(Z,{})", p.replace('#', x))));
        }
    }
    let ops = [
        Op::AddWait(144),
        Op::AddDeadlineHeight(1),
        Op::AddDeadlineTime(1),
    ];
    let (mut members, mut lowered) = (0usize, 0usize);
    let mut bad = Vec::new();
    for t in &templates {
        let Ok(tp) = parse_template(t, Keys::Synthetic, mr_codec::Network::Testnet) else {
            continue;
        };
        let Ok(walk) = unit_walk(&tp.descriptor) else {
            continue;
        };
        let n = walk.units.len();
        for u in 0..n {
            for op in ops {
                let mut rows = vec![
                    (0..n)
                        .map(|i| if i == u { op } else { Op::Keep })
                        .collect::<Vec<_>>(),
                ];
                for v in 0..n {
                    if v != u && walk.units[v].kind == UnitKind::Branch {
                        let mut r = rows[0].clone();
                        r[v] = Op::Off;
                        rows.push(r);
                    }
                }
                for r in rows {
                    let Ok(ev) = Evaluator::new(&tp.descriptor, AXIS, vec![Row(r)]) else {
                        continue;
                    };
                    let Ok(m) = ev.member(0, 1) else { continue };
                    let (Ok(w), Ok(c)) = (m.tree(), m.checked_tree()) else {
                        continue;
                    };
                    members += 1;
                    if member_analysis(c).type_error.is_some()
                        || member_analysis(c).sanity_error.is_some()
                    {
                        continue;
                    }
                    let (ctx, cb) = body_of(c);
                    let (_, wb) = body_of(w);
                    if cb != wb {
                        lowered += 1;
                    }
                    if let Err(e) = check_written(ctx, &cb, &wb) {
                        bad.push(format!("{t}: {e}"));
                    }
                }
            }
        }
    }
    assert!(members > 3_000, "{members} members");
    assert!(lowered > 1_000, "{lowered} members lowered");
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad[..bad.len().min(10)].join("\n")
    );
}

// ---- the member: written everywhere, checked judged ------------------------

/// §5a L6420: "the written form is the member's script, address and
/// descriptor everywhere"; its checked form is kept for the row check
/// (`Member::checked_tree`, `Member::checked_script`).
#[test]
fn pr39_member_written_and_checked_forms() {
    let m = member(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1325536))))",
        "add-wait:3 keep",
    );
    assert_eq!(
        m.script,
        "wsh(andor(pk(@0),older(3),and_v(v:pkh(@1),after(1325536))))"
    );
    assert_eq!(
        m.checked_script(),
        "wsh(andor(pk(@0),tv:older(3),and_v(v:pkh(@1),after(1325536))))"
    );
    assert_ne!(m.tree().unwrap(), m.checked_tree().unwrap());
    // A member with no added lock: both forms are one.
    let m0 = evaluator(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1325536))))",
        &["add-wait:3 keep"],
    )
    .unwrap()
    .member(0, 0)
    .unwrap();
    assert_eq!(m0.script, m0.checked_script());
    assert_eq!(m0.tree().unwrap(), m0.checked_tree().unwrap());
}

/// §5a L6421: "A member whose checked form fails is refused as before, so
/// the set of refused rows does not change": the row check judges the
/// checked form (here the checked form is malleable; its written form,
/// which the property test never sees, is not judged), and a checked form
/// that passes passes.
#[test]
fn pr39_row_check_judges_checked_form() {
    // E36: removing pk(A) from or_i(pk(A),…) in the X of an or_d leaves a
    // never-dissatisfiable X; with add-wait elsewhere the row is still
    // refused, as before PR 39.
    let ev = evaluator(
        "wsh(or_d(or_i(pk(@0),and_v(v:pk(@1),pk(@2))),pk(@3)))",
        &["off keep add-wait:144"],
    );
    if let Ok(ev) = ev {
        assert!(guard::row_check(&ev, 1, &[0]).is_err());
    }
    let ev = evaluator(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1325536))))",
        &["add-wait:3 keep"],
    )
    .unwrap();
    guard::row_check(&ev, 1, &[0]).unwrap();
    let m = ev.member(0, 1).unwrap();
    guard::check_member_tree(m.checked_tree().unwrap(), 1, 0).unwrap();
    guard::check_member_tree(m.tree().unwrap(), 1, 0).unwrap();
}

/// A lowering that breaks the type rule (the test's stand-in for an
/// implementation error): every inserted lock's `v:` is dropped from an
/// `or_c` X site's Y, giving `andor(X,L,Z)` under `and_v`, which does not
/// type (andor's Y and Z must agree).
fn faulty(checked: &ENode, limit: u32, ids: &mut Ids) -> ENode {
    fn go(n: &mut ENode, limit: u32) {
        if n.tag == Tag::AndOr {
            let kids = n.children_mut();
            if kids[1].tag == Tag::Verify
                && matches!(kids[1].children()[0].body, EBody::Lock(_))
                && kids[1].children()[0].id >= limit
            {
                kids[1] = kids[1].children()[0].clone();
            }
        }
        for c in n.children_mut() {
            go(c, limit);
        }
    }
    let _ = ids;
    let mut t = checked.clone();
    go(&mut t, limit);
    t
}

/// §5a L6437-6442 (r147 I-2, r148 M-4, r149 N-2): the written form is
/// asserted to type-check and be sane wherever the checked form is; "A
/// failure is an implementation error, never a refusal of the row at
/// `create` and never a fallback to the checked form: `member` and
/// `address` exit with that error for the member" (spec PR 44 (2): and
/// `export` skips that member, with no descriptor, and derives the others,
/// and the recovery verbs name it).
#[test]
fn pr39_written_form_assertion_internal_error() {
    let template = "wsh(and_v(or_c(pk(@0),v:pk(@1)),pk(@2)))";
    let t = parse_template(template, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    let rows: Vec<Row> = vec![
        "add-wait:144 keep".parse().unwrap(),
        "keep off".parse().unwrap(),
    ];
    // The faulty lowering's checked form passes; its written form does not.
    let ok = Evaluator::new(&t.descriptor, AXIS, rows.clone()).unwrap();
    guard::row_check(&ok, 1, &[0]).unwrap();
    // A writer (create): an internal error, not a row refusal.
    let walk = unit_walk(&t.descriptor).unwrap();
    let e =
        Evaluator::from_walk_lowered(walk.clone(), AXIS, rows.clone(), true, faulty).unwrap_err();
    // Found by the check run once per slot, it names the slot (spec PR 41
    // (1)).
    assert!(
        matches!(e, Error::WrittenFormInvalidSlot { slot: 1, .. }),
        "{e:?}"
    );
    let text = e.to_string();
    assert!(text.contains("internal error"), "{text}");
    assert!(!text.contains("drop the row"), "{text}");
    // Recovery: the slot is skipped and named, every other slot derives,
    // and the member exits with the error (no fallback to the checked form).
    let ev = Evaluator::from_walk_lowered(walk, AXIS, rows, false, faulty).unwrap();
    assert!(matches!(
        ev.slot_refusal(1),
        Some(Error::WrittenFormInvalidSlot { slot: 1, .. })
    ));
    assert!(ev.slot_refusal(2).is_none());
    assert!(ev.member(0, 2).is_ok());
    assert!(matches!(
        ev.member(0, 1),
        Err(Error::WrittenFormInvalid { slot: 1, .. })
    ));
    assert!(matches!(
        guard::row_check(&ev, 1, &[0]),
        Err(Error::WrittenFormInvalid { slot: 1, .. })
    ));
}

/// A lowering that writes every inserted `older()` as `older(100)`: two rows
/// whose checked forms differ only in the wait have one written script.
fn collapse(checked: &ENode, limit: u32, ids: &mut Ids) -> ENode {
    fn go(n: &mut ENode, limit: u32) {
        if n.id >= limit {
            if let EBody::Lock(Lock::Older { value, .. }) = &mut n.body {
                *value = 100;
            }
        }
        for c in n.children_mut() {
            go(c, limit);
        }
    }
    let mut t = mr_codec::lower::written_form(checked, &|n| n.id >= limit, ids);
    go(&mut t, limit);
    t
}

/// §5a L6414 (r147 M-5, r148 N-6): `create` refuses a row "that produces the
/// same written script as slot 0 or as another row at every epoch".
#[test]
fn pr39_duplicate_row_judged_on_written_scripts() {
    let template = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1325536))))";
    let t = parse_template(template, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    let rows: Vec<Row> = vec![
        "add-wait:144 keep".parse().unwrap(),
        "add-wait:288 keep".parse().unwrap(),
    ];
    // Under the real lowering the two rows differ.
    let ev = Evaluator::new(&t.descriptor, AXIS, rows.clone()).unwrap();
    guard::duplicate_rows(&ev).unwrap();
    // Under a lowering that writes both alike, the written scripts are one
    // and slot 2 is refused, though their checked forms differ.
    let walk = unit_walk(&t.descriptor).unwrap();
    let ev = Evaluator::from_walk_lowered(walk, AXIS, rows, true, collapse).unwrap();
    assert_ne!(
        ev.member(0, 1).unwrap().checked_script(),
        ev.member(0, 2).unwrap().checked_script()
    );
    assert_eq!(
        ev.member(0, 1).unwrap().script,
        ev.member(0, 2).unwrap().script
    );
    assert!(matches!(
        guard::duplicate_rows(&ev),
        Err(Error::DuplicateRow {
            slot: 2,
            same_as: 1
        })
    ));
}

// ---- §5a vectors (L6554-6581), through the evaluator where a row reaches
// them, on the lowering pass where the spec labels them its unit tests

fn written(template: &str, row: &str) -> String {
    member(template, row).script
}

/// The M15 add-wait member: template `wsh(or_d(pk(@0),and_v(v:pkh(@1),after(D))))`
/// with add-wait 3 on `pk(@0)`, written
/// `wsh(andor(pk(@0),older(3),and_v(v:pkh(@1),after(D))))`.
#[test]
fn pr39_vec_m15_addwait_member() {
    assert_eq!(
        written(
            "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1325536))))",
            "add-wait:3 keep"
        ),
        "wsh(andor(pk(@0),older(3),and_v(v:pkh(@1),after(1325536))))"
    );
}

/// An `and_n` site at the root: `wsh(and_v(v:multi(2,@0,@1,@2),older(v)))`.
#[test]
fn pr39_vec_and_n_root() {
    assert_eq!(
        written("wsh(multi(2,@0,@1,@2))", "add-wait:144"),
        "wsh(and_v(v:multi(2,@0,@1,@2),older(144)))"
    );
}

/// One in a `thresh` child: `and_n(X,n:older(v))`, "a lowering-pass unit
/// test no row makes, as no unit lies inside a `thresh`" (spec PR 40, r152
/// I-2): pinned on the lowering pass, not on a template and a row.
#[test]
fn pr39_vec_and_n_thresh_child() {
    assert_eq!(
        lower_body(
            "wsh",
            "thresh(2,and_n(pk(A),tv:@older(144)),s:pk(P),s:pk(Q))"
        ),
        "thresh(2,and_n(pk(A),n:older(144)),s:pk(P),s:pk(Q))"
    );
}

/// One under `or_b`: `and_n(X,older(v))`.
#[test]
fn pr39_vec_and_n_or_b() {
    assert_eq!(
        written("wsh(or_b(pk(@0),s:pk(@1)))", "add-wait:144 keep"),
        "wsh(or_b(and_n(pk(@0),older(144)),s:pk(@1)))"
    );
}

/// An `or_d` X site inside the X of another `or_d`: `andor(X,n:older(v),Z)`.
#[test]
fn pr39_vec_or_d_x_in_or_d_x() {
    assert_eq!(
        written(
            "wsh(or_d(or_d(pk(@0),pk(@1)),pk(@2)))",
            "add-wait:144 keep keep"
        ),
        "wsh(or_d(andor(pk(@0),n:older(144),pk(@1)),pk(@2)))"
    );
}

/// E36's template with add-wait on the (X, Y) pair and off on `pk(@2)`,
/// written `wsh(or_d(and_n(pk(@0),and_v(v:older(v),pk(@1))),pk(@3)))` (the Y
/// of an `and_n` needs u, r147 C-1).
#[test]
fn pr39_vec_e36_pair_off_z() {
    assert_eq!(
        written(
            "wsh(or_d(andor(pk(@0),pk(@1),pk(@2)),pk(@3)))",
            "add-wait:144 off keep"
        ),
        "wsh(or_d(and_n(pk(@0),and_v(v:older(144),pk(@1))),pk(@3)))"
    );
}

/// Template `wsh(or_d(pk(@0),pk(@1)))` with add-wait v′ on `pk(@0)` and v on
/// the root: checked `and_n(andor(pk(@0),tv:older(v′),pk(@1)),tv:older(v))`,
/// written `wsh(and_v(v:older(v),andor(pk(@0),n:older(v′),pk(@1))))`: "a
/// lowering-pass unit test no row makes, as the root unit of a template
/// with branches takes no add-wait" (spec PR 40, r151 I-1), so it is pinned
/// on the lowering pass, not on a template and a row.
#[test]
fn pr39_vec_nested_checked_needs() {
    let tree = parse(
        "wsh",
        "and_n(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288))",
    );
    let w = mr_codec::lower::written_form(&tree, &inserted, &mut Ids(2_000_000));
    assert_eq!(
        render_plain(&w, &AsWritten).unwrap(),
        "wsh(and_v(v:older(288),andor(pk(@0),n:older(144),pk(@1))))"
    );
    // The template has no root unit to take the outer add-wait.
    let ev = evaluator("wsh(or_d(pk(@0),pk(@1)))", &[]).unwrap();
    assert!(ev.units().iter().all(|u| u.kind == UnitKind::Branch));
}

/// Template `wsh(or_d(andor(pk(@0),or_d(pk(@1),pk(@2)),pk(@3)),pk(@4)))` with
/// add-wait on `pk(@1)` and off on `pk(@2)`, written
/// `wsh(or_d(andor(pk(@0),and_v(v:older(v),pk(@1)),pk(@3)),pk(@4)))` (an
/// `and_n` site that needs u but not d).
#[test]
fn pr39_vec_and_n_needs_u_not_d() {
    let ev = evaluator(
        "wsh(or_d(andor(pk(@0),or_d(pk(@1),pk(@2)),pk(@3)),pk(@4)))",
        &[],
    )
    .unwrap();
    // The units, in unit order, name pk(@1) and pk(@2).
    let texts: Vec<&str> = ev.units().iter().map(|u| u.text.as_str()).collect();
    let row: Vec<&str> = texts
        .iter()
        .map(|t| match *t {
            "pk(@1)" => "add-wait:144",
            "pk(@2)" => "off",
            _ => "keep",
        })
        .collect();
    assert_eq!(
        written(
            "wsh(or_d(andor(pk(@0),or_d(pk(@1),pk(@2)),pk(@3)),pk(@4)))",
            &row.join(" ")
        ),
        "wsh(or_d(andor(pk(@0),and_v(v:older(144),pk(@1)),pk(@3)),pk(@4)))"
    );
}

/// Template `wsh(or_d(pk(@0),and_v(v:pk(@1),pk(@2))))` with add-wait on the
/// Z, written `wsh(or_d(pk(@0),and_v(v:and_v(v:pk(@1),pk(@2)),older(v))))`.
#[test]
fn pr39_vec_and_v_swap() {
    assert_eq!(
        written(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),pk(@2))))",
            "keep add-wait:144"
        ),
        "wsh(or_d(pk(@0),and_v(v:and_v(v:pk(@1),pk(@2)),older(144))))"
    );
}

/// Template `wsh(or_d(pk(@0),pk(@1)))` with add-wait on `pk(@0)` and off on
/// `pk(@1)`, written `wsh(and_v(v:pk(@0),older(v)))` (a root `and_n` site
/// after a removal), and the step 1 vector it re-cuts (the checked form
/// `and_n(X,tv:older(v))`).
#[test]
fn pr39_vec_root_and_n_after_removal() {
    let m = member("wsh(or_d(pk(@0),pk(@1)))", "add-wait:144 off");
    assert_eq!(m.script, "wsh(and_v(v:pk(@0),older(144)))");
    assert_eq!(m.checked_script(), "wsh(and_n(pk(@0),tv:older(144)))");
}

// ---- Coldcard's operator and wrapper list (Build impact (4)) -----------------

/// The template presets of §7 `create` (mr-cli's `TEMPLATE_PRESETS`, the
/// spec's texts).
const PRESETS: [&str; 6] = [
    "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
    "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})",
    "wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))",
    "tr(UNSPENDABLE(liana),{thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pk(@3),after(1260000))})",
    "wsh(or_d(thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),or_i(and_v(v:pkh(@5),older(65535)),and_v(v:pkh(@6),after(1260000)))))",
    "tr(UNSPENDABLE(liana),{thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),{and_v(v:pk(@5),older(65535)),and_v(v:pk(@6),after(1260000))}})",
];

/// Every operation a row can put on a unit, with an argument.
const ALL_OPS: [Op; 11] = [
    Op::Keep,
    Op::Off,
    Op::Scale(1),
    Op::SetWait(4032),
    Op::AddWait(144),
    Op::Shift(1),
    Op::Open,
    Op::ToWait(4032),
    Op::ToDeadline(1),
    Op::AddDeadlineHeight(1),
    Op::AddDeadlineTime(1),
];

/// A member's texts: its policy template (`@i/<c;c+1>/*` keys, as `member
/// --as policy` writes them) and its descriptor (rust-miniscript's Display
/// with keys, as `member --as descriptor` writes it).
fn member_texts(m: &Member) -> (String, String) {
    let tree = enode(m.tree().unwrap());
    let c = m.chain;
    let key = |i: u8| format!("@{i}/<{c};{}>/*", c + 1);
    let liana = || format!("@L/<{c};{}>/*", c + 1);
    let policy = Renderer {
        key: &key,
        liana: &liana,
        values: &AsWritten,
    }
    .render(&tree)
    .unwrap();
    // The descriptor: the same tree with real keys, through rust-miniscript.
    let secp = miniscript::bitcoin::secp256k1::Secp256k1::new();
    let pk = |i: u8| {
        let sk = miniscript::bitcoin::secp256k1::SecretKey::from_slice(&[i + 1; 32]).unwrap();
        miniscript::bitcoin::PublicKey::new(sk.public_key(&secp)).to_string()
    };
    let liana_pk = || format!("02{}", mr_codec::tree::NUMS_X_ONLY_HEX);
    let text = Renderer {
        key: &pk,
        liana: &liana_pk,
        values: &AsWritten,
    }
    .render(&tree)
    .unwrap();
    let d = miniscript::Descriptor::<miniscript::bitcoin::PublicKey>::from_str(&text)
        .unwrap_or_else(|e| panic!("{text}: {e}"));
    (policy, d.to_string())
}

/// §5a L6578 and Build impact (4): "A test runs every preset's and every row
/// operation's written member, as a policy template and as a descriptor,
/// through Coldcard's operator and wrapper list": each template preset
/// alone, its `classic` slot preset's rows, and every operation on every
/// unit (alone and with `off` on each other branch).
#[test]
fn pr39_coldcard_presets_and_row_ops() {
    let mut checked = 0usize;
    for p in PRESETS {
        let t = parse_template(p, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
        let walk = unit_walk(&t.descriptor).unwrap();
        let n = walk.units.len();
        let mut rows: Vec<Row> = mr_codec::rows::Preset::Classic.rows(&walk.units);
        for u in 0..n {
            for op in ALL_OPS {
                let base: Vec<Op> = (0..n).map(|i| if i == u { op } else { Op::Keep }).collect();
                rows.push(Row(base.clone()));
                for v in 0..n {
                    if v != u && walk.units[v].kind == UnitKind::Branch {
                        let mut r = base.clone();
                        r[v] = Op::Off;
                        rows.push(Row(r));
                    }
                }
            }
        }
        for row in rows {
            let Ok(ev) = Evaluator::new(&t.descriptor, AXIS, vec![row.clone()]) else {
                continue;
            };
            for s in [0, 1] {
                let Ok(m) = ev.member(0, s) else { continue };
                if !m.valid || guard::row_check(&ev, s, &[0]).is_err() {
                    continue;
                }
                let (policy, descriptor) = member_texts(&m);
                for text in [&policy, &descriptor, &m.script] {
                    coldcard_text(text)
                        .unwrap_or_else(|e| panic!("{p} [{row}] slot {s}: {text}: {e}"));
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 400, "{checked} members");
}

/// The text rule reaches a user template's own `l:`/`u:`/`t:` (RECON
/// §TL;DR 3): the walk vector's `sln:older(144)` member (0, 0) and its unit
/// texts read on Coldcard.
#[test]
fn pr39_coldcard_user_template_sugar() {
    let template = "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))";
    let ev = evaluator(template, &[]).unwrap();
    let m = ev.member(0, 0).unwrap();
    assert_eq!(m.script, template);
    let (policy, descriptor) = member_texts(&m);
    assert!(policy.contains("sln:older(144)"), "{policy}");
    coldcard_text(&policy).unwrap();
    coldcard_text(&descriptor).unwrap();
    for u in ev.units() {
        assert!(!u.text.contains("or_i(0"), "{}", u.text);
    }
}

/// Build impact (3) (r147 M-5): `create`'s Jade template-length and depth
/// figures are "computed on the written, sugared template": the BIP 388
/// policy `create` measures for an added-wait member is the written form,
/// sugared, and its figures are that text's.
#[test]
fn pr39_jade_figures_on_written_template() {
    let t = parse_template(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1325536))))",
        Keys::Synthetic,
        mr_codec::Network::Testnet,
    )
    .unwrap();
    let ev = Evaluator::new(
        &t.descriptor,
        AXIS,
        vec!["add-wait:3 keep".parse().unwrap()],
    )
    .unwrap();
    let m = ev.member(0, 1).unwrap();
    let pol = mr_codec::render::bip388_policy(&t.descriptor, &m, mr_codec::Network::Testnet, &[])
        .unwrap();
    let text = pol.display_only().0;
    assert_eq!(
        text,
        "wsh(andor(pk(@0/<2;3>/*),older(3),and_v(v:pkh(@1/<2;3>/*),after(1325536))))"
    );
    assert_eq!(mr_codec::render::jade_depth(text), 5);
    assert_eq!(text.chars().count(), 75);
}
