//! M3: the unit walk (spec §5a "Units", "Branches"). One test per TRACE row.

use crate::m3_common;

use m3_common::*;
use md_codec::Tag;
use mr_codec::Error;
use mr_codec::corpus_m3::{self, PRESETS};
use mr_codec::eval::member_analysis;
use mr_codec::tree::is_split;
use mr_codec::walk::{MAX_UNITS, UnitKind};

#[test]
fn m3_walk_split_def() {
    // Spec §5a: "A split is an or_b, or_c, or_d or or_i node, whose two
    // alternatives are its children, or an andor(X,Y,Z) node, whose
    // alternatives are the pair (X, Y) and Z."
    for tag in [Tag::OrB, Tag::OrC, Tag::OrD, Tag::OrI, Tag::AndOr] {
        assert!(is_split(tag), "{tag:?}");
    }
    for tag in [Tag::AndV, Tag::AndB, Tag::Thresh, Tag::Multi, Tag::TapTree] {
        assert!(!is_split(tag), "{tag:?}");
    }
    for (t, split, units) in [
        (
            "wsh(or_b(pk(@0),s:pk(@1)))",
            Tag::OrB,
            vec!["pk(@0)", "s:pk(@1)"],
        ),
        (OR_C, Tag::OrC, vec!["pk(@0)", "v:pk(@1)"]),
        (
            OWNER_HEIR,
            Tag::OrD,
            vec!["pk(@0)", "and_v(v:pkh(@1),after(1260000))"],
        ),
        (
            "wsh(or_i(pk(@0),pkh(@1)))",
            Tag::OrI,
            vec!["pk(@0)", "pkh(@1)"],
        ),
        // The andor's alternatives: the pair (X, Y), then Z.
        (
            "wsh(andor(pk(@0),older(144),pk(@1)))",
            Tag::AndOr,
            vec!["pk(@0),older(144)", "pk(@1)"],
        ),
    ] {
        let e = ev_ok(t, NONE_OR_H(t), &[]);
        let got: Vec<_> = e.units().iter().map(|u| u.text.clone()).collect();
        assert_eq!(got, units, "{t}");
        for (i, u) in e.units().iter().enumerate() {
            assert_eq!(u.kind, UnitKind::Branch);
            assert_eq!(u.split_tag, Some(split), "{t}");
            assert_eq!(u.position, i, "{t}");
            assert_eq!(u.split, e.units()[0].split, "one split: {t}");
        }
    }
    // and_n(X,Y) has no tag of its own: it arrives as andor(X,Y,0), whose Z is
    // a constant 0 alternative.
    let t = "wsh(or_d(pk(@0),and_n(pk(@1),older(144))))";
    assert_eq!(unit_texts(t), ["pk(@0)", "pk(@1),older(144)", "0"]);
    let e = ev_ok(t, NONE, &[]);
    assert!(e.units()[2].constant);
    assert_eq!(e.units()[2].split_tag, Some(Tag::AndOr));
}

#[test]
fn m3_walk_taptree_flatten() {
    // Spec §5a: "{A,{B,C}} and {{A,B},C} give the same three alternatives
    // A, B, C", one split at the top.
    let right = ev_ok("tr(@0,{pk(@1),{pk(@2),pk(@3)}})", NONE, &[]);
    let left = ev_ok("tr(@0,{{pk(@1),pk(@2)},pk(@3)})", NONE, &[]);
    for e in [&right, &left] {
        let texts: Vec<_> = e.units().iter().map(|u| u.text.as_str()).collect();
        assert_eq!(texts, ["pk(@1)", "pk(@2)", "pk(@3)"]);
        let split = e.units()[0].split;
        for (i, u) in e.units().iter().enumerate() {
            assert_eq!(u.kind, UnitKind::Branch);
            assert_eq!(u.split, split, "the leaves are one split");
            assert_eq!(u.position, i);
            // The TapTree nesting is never an alternative itself.
            assert_ne!(u.split_tag, Some(Tag::TapTree));
        }
    }
    // A tree of one leaf is a split with that single alternative, whatever
    // the internal key (NUMS included): the leaf is branch 0.
    for t in [
        "tr(@0,and_v(v:pk(@1),after(900000)))",
        "tr(NUMS,and_v(v:pk(@0),after(900000)))",
    ] {
        assert_eq!(unit_kinds(t), [UnitKind::Branch], "{t}");
        assert!(unit_texts(t)[0].starts_with("and_v(v:pk(@"), "{t}");
    }
    // A key-path-only tr() has no branches.
    assert_eq!(unit_kinds("tr(@0)"), [UnitKind::RootScriptless]);
    // A leaf that is itself an or_d: the walk descends into it.
    assert_eq!(
        unit_texts("tr(@0,{or_d(pk(@1),and_v(v:pk(@2),older(144))),pk(@3)})"),
        ["pk(@1)", "and_v(v:pk(@2),older(144))", "pk(@3)"]
    );
}

#[test]
fn m3_walk_thresh_opaque() {
    // Spec §5a: "It does not enter thresh or any multi fragment: a thresh and
    // everything inside it is opaque, and its locks belong to whatever unit
    // contains the thresh."
    let t = "wsh(or_i(thresh(2,pk(@0),a:pk(@1),a:or_b(pk(@2),a:pk(@3))),and_v(v:pk(@4),after(900000))))";
    assert_eq!(
        unit_texts(t),
        [
            "thresh(2,pk(@0),a:pk(@1),a:or_b(pk(@2),a:pk(@3)))",
            "and_v(v:pk(@4),after(900000))"
        ],
        "the or_b inside the thresh is no split of the walk"
    );
    // A lock inside a thresh belongs to the unit holding the thresh.
    let t = "wsh(or_i(thresh(2,pk(@0),s:pk(@1),sln:after(900000)),pk(@2)))";
    let e = ev_ok(t, H, &[]);
    assert_eq!(e.units()[0].after_kinds.len(), 1);
    assert!(e.units()[1].after_kinds.is_empty());
    // A bare thresh (or multi) is not reached by any split: only the root
    // unit, the whole script.
    for t in [
        "wsh(thresh(2,pk(@0),s:pk(@1),a:or_b(pk(@2),a:pk(@3))))",
        "wsh(multi(2,@0,@1,@2))",
    ] {
        assert_eq!(unit_kinds(t), [UnitKind::RootWholeScript], "{t}");
    }
}

#[test]
fn m3_walk_branch_def() {
    // Spec §5a: "A branch is an alternative of a split whose subtree contains
    // no split the walk would reach. Each lock belongs to exactly one unit."
    let t = "wsh(and_v(v:older(144),or_d(pk(@0),and_v(v:pk(@1),after(900000)))))";
    let e = ev_ok(t, H, &[]);
    let texts: Vec<_> = e.units().iter().map(|u| u.text.as_str()).collect();
    assert_eq!(
        texts,
        ["pk(@0)", "and_v(v:pk(@1),after(900000))", "older(144)"]
    );
    assert_eq!(
        e.units().iter().map(|u| u.kind).collect::<Vec<_>>(),
        [UnitKind::Branch, UnitKind::Branch, UnitKind::RootLocks]
    );
    // Every branch is indexed, with or without a lock.
    assert!(!e.units()[0].has_lock());
    // An alternative that contains a split is not a branch: the or_i inside
    // the or_d's Z is walked into.
    let t = "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),older(144)),and_v(v:pk(@2),older(288)))))";
    assert_eq!(
        unit_texts(t),
        [
            "pk(@0)",
            "and_v(v:pk(@1),older(144))",
            "and_v(v:pk(@2),older(288))"
        ]
    );
    // Lock ownership: every lock of the template belongs to exactly one unit.
    for t in [
        PRESETS[4].1,
        "wsh(and_v(v:older(144),or_d(pk(@0),and_v(v:pk(@1),after(900000)))))",
        "wsh(and_v(v:andor(pk(@0),older(5),and_v(v:pk(@1),older(10))),andor(pk(@2),older(50),and_v(v:pk(@3),older(90)))))",
    ] {
        let e = ev_ok(t, NONE_OR_H(t), &[]);
        let mut all = Vec::new();
        e.walk().root.lock_ids(&mut all);
        let mut owned: Vec<u32> = e.units().iter().flat_map(|u| u.lock_ids.clone()).collect();
        owned.sort();
        all.sort();
        assert_eq!(owned, all, "{t}");
        let mut dedup = owned.clone();
        dedup.dedup();
        assert_eq!(dedup, owned, "no lock in two units: {t}");
    }
}

#[test]
fn m3_walk_vec_two_andor() {
    // Spec §5a: "Two splits under one conjunction are independent … the
    // branches are the four alternatives, in order … Removing both
    // alternatives of one of those andors … is refused."
    let t = "wsh(and_v(v:andor(pk(@0),older(5),and_v(v:pk(@1),older(10))),andor(pk(@2),older(50),and_v(v:pk(@3),older(90)))))";
    assert_eq!(
        unit_texts(t),
        [
            "pk(@0),older(5)",
            "and_v(v:pk(@1),older(10))",
            "pk(@2),older(50)",
            "and_v(v:pk(@3),older(90))"
        ]
    );
    assert_eq!(
        script(t, NONE, "off keep keep keep"),
        "wsh(and_v(v:and_v(v:pk(@1),older(10)),andor(pk(@2),older(50),and_v(v:pk(@3),older(90)))))"
    );
    assert_eq!(
        script(t, NONE, "open keep keep keep"),
        "wsh(and_v(v:andor(pk(@0),older(1),and_v(v:pk(@1),older(10))),andor(pk(@2),older(50),and_v(v:pk(@3),older(90)))))",
        "opening one alternative changes only it"
    );
    assert!(matches!(
        refusal(t, NONE, "off off keep keep"),
        Error::NoSpendingPath { slot: 1 }
    ));
    let v = corpus_vector("m3_walk_vec_two_andor", "m3_walk_vec_two_andor");
    assert_eq!(v["units"].as_array().unwrap().len(), 4);
    assert_eq!(
        corpus_row_scripts(&v)[3],
        "REFUSED: slot 1: the row leaves no spending path"
    );
}

#[test]
fn m3_walk_preorder() {
    // Spec §5a: "Order is pre-order, left to right … the root unit, when
    // present, comes after the last branch."
    assert_eq!(
        unit_texts("wsh(or_d(or_d(pk(@0),pk(@1)),and_v(v:pk(@2),after(900000))))"),
        ["pk(@0)", "pk(@1)", "and_v(v:pk(@2),after(900000))"]
    );
    assert_eq!(
        unit_texts("wsh(or_i(or_i(pk(@0),pk(@1)),or_i(pk(@2),pk(@3))))"),
        ["pk(@0)", "pk(@1)", "pk(@2)", "pk(@3)"]
    );
    let t = "wsh(and_v(v:older(144),or_d(pk(@0),and_v(v:pk(@1),after(900000)))))";
    let kinds = unit_kinds(t);
    assert_eq!(kinds.last(), Some(&UnitKind::RootLocks), "root unit last");
    // Indices are the positions.
    for (i, u) in ev_ok(t, H, &[]).units().iter().enumerate() {
        assert_eq!(u.index, i);
    }
}

#[test]
fn m3_walk_root_unit_cases() {
    // Case 1: a template with branches has a root unit exactly when a lock
    // lies outside every branch, and it holds exactly those locks.
    let t = "wsh(and_v(v:older(144),or_d(pk(@0),and_v(v:pk(@1),after(900000)))))";
    let e = ev_ok(t, H, &[]);
    let root = e.units().last().unwrap();
    assert_eq!(root.kind, UnitKind::RootLocks);
    assert_eq!(root.text, "older(144)");
    assert_eq!(root.lock_ids.len(), 1);
    assert!(
        unit_kinds(OWNER_HEIR)
            .iter()
            .all(|k| *k == UnitKind::Branch),
        "no lock outside a branch: no root unit"
    );
    // The root unit of a template with branches takes neither add-wait nor
    // add-deadline, nor off.
    let t2 = "wsh(and_v(v:after(900000),or_d(pk(@0),pk(@1))))";
    for row in ["keep keep off", "keep keep add-deadline-height:0"] {
        assert!(
            matches!(refusal(t2, H, row), Error::OpRefused { unit: 2, .. }),
            "{row}"
        );
    }
    // Case 2: no branch, miniscript body: always a root unit, the whole
    // script, with or without a lock.
    for t in [
        "wsh(multi(2,@0,@1,@2))",
        "wsh(sortedmulti(2,@0,@1,@2))",
        "wsh(pk(@0))",
        "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))",
        "sh(wsh(multi(2,@0,@1)))",
    ] {
        assert_eq!(unit_kinds(t), [UnitKind::RootWholeScript], "{t}");
    }
    assert_eq!(unit_texts("wsh(multi(2,@0,@1,@2))"), ["multi(2,@0,@1,@2)"]);
    // Case 3: no miniscript at all: a script-less root unit, which takes only
    // keep.
    for t in ["tr(@0)", "wpkh(@0)", "pkh(@0)", "sh(wpkh(@0))"] {
        assert_eq!(unit_kinds(t), [UnitKind::RootScriptless], "{t}");
        assert!(
            matches!(refusal(t, NONE, "off"), Error::OpRefused { unit: 0, .. }),
            "{t}"
        );
    }
}

#[test]
fn m3_walk_u_cap() {
    // Spec §5a: "A template has U units, 1 ≤ U ≤ 16 (D)", counted over every
    // unit.
    assert_eq!(MAX_UNITS, 16);
    let chain = |n: usize| {
        let mut s = format!("pk(@{})", n - 1);
        for i in (0..n - 1).rev() {
            s = format!("or_i(pk(@{i}),{s})");
        }
        format!("wsh({s})")
    };
    assert_eq!(unit_texts(&chain(16)).len(), 16);
    assert!(matches!(
        ev(&chain(17), NONE, &[]),
        Err(Error::TooManyUnits(17))
    ));
    // 16 branches and a root unit are 17 units.
    let t = format!(
        "wsh(and_v(v:older(1),{}))",
        &chain(16)[4..chain(16).len() - 1]
    );
    assert!(
        matches!(ev(&t, NONE, &[]), Err(Error::TooManyUnits(17))),
        "{t}"
    );
    // At least one: a branchless template has its root unit.
    assert_eq!(unit_texts("wpkh(@0)").len(), 1);
}

#[test]
fn m3_walk_branch_order() {
    // Spec §7 presets: "0 owner, 1 heir" / "0 quorum, 1 heir" / "0 quorum,
    // 1 heir 1, 2 heir 2", the same for each -tr form.
    let want: [&[&str]; 6] = [
        &["pk(@0)", "and_v(v:pkh(@1),after(1260000))"],
        &["pk(@0)", "and_v(v:pk(@1),after(1260000))"],
        &[
            "thresh(2,pk(@0),s:pk(@1),s:pk(@2))",
            "and_v(v:pkh(@3),after(1260000))",
        ],
        &[
            "thresh(2,pk(@0),s:pk(@1),s:pk(@2))",
            "and_v(v:pk(@3),after(1260000))",
        ],
        &[
            "thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4))",
            "and_v(v:pkh(@5),older(65535))",
            "and_v(v:pkh(@6),after(1260000))",
        ],
        &[
            "thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4))",
            "and_v(v:pk(@5),older(65535))",
            "and_v(v:pk(@6),after(1260000))",
        ],
    ];
    for ((name, t), want) in PRESETS.iter().zip(want) {
        assert_eq!(unit_texts(t), want, "{name}");
        assert!(
            unit_kinds(t).iter().all(|k| *k == UnitKind::Branch),
            "{name}"
        );
    }
    // The preset unit lists are in the corpus.
    for (name, _) in PRESETS {
        let v = corpus_vector(
            &format!("m3_walk_vec_preset_{}", name.replace('-', "_")),
            "m3_walk_branch_order",
        );
        assert!(
            v["units"].as_array().is_some_and(|u| !u.is_empty()),
            "{name}"
        );
    }
}

/// (vector name, the analysis error its members are expected to carry (""
/// for none), [(row, expected member script or refusal)]).
type WalkCase = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The spec's §5a list of walk vectors: each shape, its expected member
/// scripts (or refusal), checked against the evaluator and the corpus.
#[test]
fn m3_walk_vec_corpus() {
    let cases: &[WalkCase] = &[
        (
            "m3_walk_vec_thresh_disjunction",
            "",
            &[(
                "keep off",
                "wsh(thresh(2,pk(@0),a:pk(@1),a:or_b(pk(@2),a:pk(@3))))",
            )],
        ),
        (
            "m3_walk_vec_l_wrapper",
            "",
            &[
                ("keep keep off", "wsh(pk(@0))"),
                (
                    "keep off keep",
                    "REFUSED: slot 1, unit 1: off: a constant 0 or 1 alternative takes only keep",
                ),
            ],
        ),
        (
            "m3_walk_vec_u_wrapper",
            "",
            &[("keep off keep", "wsh(pk(@0))")],
        ),
        (
            "m3_walk_vec_and_n_zero",
            "",
            &[("keep off keep", "wsh(pk(@0))")],
        ),
        (
            "m3_walk_vec_tr_nested_right",
            "",
            &[
                ("off keep keep", "tr(@0,{pk(@2),pk(@3)})"),
                ("off off off", "tr(@0)"),
            ],
        ),
        (
            "m3_walk_vec_tr_nested_left",
            "",
            &[("keep keep off", "tr(@0,{pk(@1),pk(@2)})")],
        ),
        ("m3_walk_vec_one_leaf_real", "", &[("off", "tr(@0)")]),
        (
            "m3_walk_vec_one_leaf_nums",
            "",
            &[("shift:+1", "tr(NUMS,and_v(v:pk(@0),after(952560)))")],
        ),
        (
            "m3_walk_vec_leaf_or_d",
            "",
            &[(
                "keep keep off",
                "tr(@0,or_d(pk(@1),and_v(v:pk(@2),older(144))))",
            )],
        ),
        (
            "m3_walk_vec_remove_or_b",
            "",
            &[("off keep", "wsh(pk(@1))"), ("keep off", "wsh(pk(@0))")],
        ),
        (
            "m3_walk_vec_remove_or_c",
            "",
            &[("keep off", "wsh(and_v(v:pk(@0),pk(@2)))")],
        ),
        (
            "m3_walk_vec_remove_andor_v",
            "",
            &[("keep off", "wsh(and_v(and_v(v:pk(@0),v:pk(@1)),pk(@3)))")],
        ),
        (
            "m3_walk_vec_remove_in_or_d_x",
            "type",
            &[(
                "keep off keep",
                "wsh(or_d(and_v(v:pk(@0),pk(@1)),and_v(v:pk(@3),older(144))))",
            )],
        ),
        (
            "m3_walk_vec_nested_empty",
            "",
            &[
                ("keep off off", "wsh(pk(@0))"),
                (
                    "off off off",
                    "REFUSED: slot 1: the row leaves no spending path",
                ),
            ],
        ),
        (
            "m3_walk_vec_addwait_c",
            "",
            &[(
                "keep add-wait:144",
                "wsh(or_i(pk(@0),and_n(pkh(@1),tv:older(144))))",
            )],
        ),
        (
            "m3_walk_vec_addwait_vc",
            "",
            &[(
                "keep add-wait:144",
                "wsh(and_v(or_c(pk(@0),v:and_v(v:older(144),pk(@1))),pk(@2)))",
            )],
        ),
        (
            "m3_walk_vec_addwait_j",
            "",
            &[(
                "add-wait:144 keep",
                "wsh(or_i(and_v(v:older(144),j:multi(2,@0,@1)),pk(@2)))",
            )],
        ),
        (
            "m3_walk_vec_addwait_andor_pair",
            "",
            &[(
                "add-wait:144 keep",
                "wsh(andor(pk(@0),and_v(v:older(144),pk(@1)),and_v(v:pk(@2),after(900000))))",
            )],
        ),
        (
            "m3_walk_vec_addwait_or_d_x",
            "",
            &[(
                "add-wait:144 keep",
                "wsh(andor(pk(@0),tv:older(144),and_v(v:pkh(@1),after(1260000))))",
            )],
        ),
        (
            "m3_walk_vec_addwait_n_or_d_x",
            "",
            &[(
                "add-wait:144 keep",
                "wsh(andor(n:pk(@0),tv:older(144),and_v(v:pk(@1),after(900000))))",
            )],
        ),
        (
            "m3_walk_vec_addwait_or_b",
            "",
            &[
                (
                    "add-wait:144 keep",
                    "wsh(or_b(and_n(pk(@0),tv:older(144)),s:pk(@1)))",
                ),
                (
                    "keep add-wait:144",
                    "wsh(or_b(pk(@0),s:and_n(pk(@1),tv:older(144))))",
                ),
            ],
        ),
        (
            "m3_walk_vec_addwait_or_i_in_or_d_x",
            "",
            &[(
                "keep add-wait:144 keep",
                "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),and_n(pk(@2),tv:older(144))),and_v(v:pk(@3),older(144))))",
            )],
        ),
        (
            "m3_walk_vec_addwait_or_d_z_in_or_d_x",
            "",
            &[(
                "keep add-wait:144 keep",
                "wsh(or_d(or_d(pk(@0),and_n(pk(@1),tv:older(144))),and_v(v:pk(@2),after(900000))))",
            )],
        ),
        (
            "m3_walk_vec_addwait_d_non_e_thresh",
            "",
            &[(
                "add-wait:144 keep",
                "wsh(or_i(and_v(v:older(144),thresh(2,pk(@0),s:pk(@1),sln:after(900000))),pk(@2)))",
            )],
        ),
        (
            "m3_walk_vec_addwait_e_non_u_a1",
            "",
            &[(
                "add-wait:144 keep",
                "wsh(or_i(and_v(v:older(144),j:and_v(v:pk(@0),after(900000))),pk(@1)))",
            )],
        ),
        (
            "m3_walk_vec_addwait_n1_tap",
            "",
            &[(
                "add-wait:144 keep",
                "tr(NUMS,and_v(v:pk(@0),or_i(and_v(v:older(144),dv:after(900000)),pk(@1))))",
            )],
        ),
        (
            "m3_walk_vec_liana_leaf_removed",
            "",
            &[(
                "off keep",
                "tr(UNSPENDABLE(liana),and_v(v:pk(@1),after(1260000)))",
            )],
        ),
        (
            "m3_walk_vec_bare_sortedmulti",
            "",
            &[(
                "add-wait:144",
                "REFUSED: slot 1, unit 0: add-wait:144: add-wait on a sortedmulti or sortedmulti_a unit is refused (use multi or multi_a in a fixed key order)",
            )],
        ),
        (
            "m3_walk_vec_tap_sortedmulti_a",
            "",
            &[
                (
                    "add-wait:144 keep",
                    "REFUSED: slot 1, unit 0: add-wait:144: add-wait on a sortedmulti or sortedmulti_a unit is refused (use multi or multi_a in a fixed key order)",
                ),
                ("off keep", "tr(NUMS,and_v(v:pk(@3),older(52560)))"),
            ],
        ),
        (
            "m3_walk_vec_add_deadline_mixing",
            "sanity",
            &[(
                "add-deadline-height:0 keep keep keep",
                "wsh(and_v(v:andor(pk(@0),tv:after(900000),pk(@1)),or_d(pk(@2),and_v(v:pk(@3),after(1800000000)))))",
            )],
        ),
    ];
    for (name, bad, expect) in cases {
        let v = corpus_vector(name, "m3_walk_vec_corpus");
        let tpl_text = v["template"].as_str().unwrap();
        let axis = corpus_m3::vectors()
            .into_iter()
            .find(|x| x.name == *name)
            .unwrap()
            .axis;
        let rows_json = v["rows"].as_array().unwrap();
        let scripts = corpus_row_scripts(&v);
        for (row, want) in *expect {
            // The corpus holds it …
            let i = rows_json
                .iter()
                .position(|r| r["row"] == *row)
                .unwrap_or_else(|| panic!("{name}: no row {row}"));
            assert_eq!(scripts[i], *want, "{name} [{row}] (corpus)");
            // … and the evaluator gives it.
            let got =
                match mr_codec::eval::Evaluator::new(&tpl(tpl_text).descriptor, axis, rows(&[row]))
                {
                    Ok(e) => nums_back(e.member(0, 1).unwrap().checked_script()),
                    Err(e) => format!("REFUSED: {e}"),
                };
            assert_eq!(got, *want, "{name} [{row}]");
            // Members are sane except the ones the spec says the row check
            // (M9) refuses: the removal inside the X of an or_d (ill-typed)
            // and a height after beside a time after on one path (mixing).
            if !want.starts_with("REFUSED") {
                let r = &rows_json[i];
                match *bad {
                    "type" => assert!(r["type_error"].is_string(), "{name}"),
                    "sanity" => assert!(r["sanity_error"].is_string(), "{name}"),
                    _ => {
                        assert!(r["type_error"].is_null(), "{name} [{row}]");
                        assert!(r["sanity_error"].is_null(), "{name} [{row}]");
                    }
                }
            }
        }
    }
    // The refused c:andor(pk(A),pk_k(B),pk_k(C)) X: md1 cannot carry a bare
    // pk_k, so the template itself is refused by D4's shape check.
    let v = corpus_vector("m3_walk_vec_c_andor_x", "m3_walk_vec_corpus");
    assert!(v["lexer"]["refusal"].as_str().unwrap().contains("pk_k"));
    // Every template in the corpus is sane as written, and across the whole
    // walk corpus only the two members above, and the `or_i` removal of
    // `m3_walk_vec_remove_or_i_in_or_d_x_refused` (RC), fail the row check.
    let (_, files) = generated();
    let mut failing = Vec::new();
    for vec in corpus_m3::vectors() {
        let f = files
            .iter()
            .find(|f| f.name == format!("{}.json", vec.name))
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(&f.contents).unwrap();
        if let Some(a) = v.get("template_analysis") {
            assert!(
                a["type_error"].is_null() && a["sanity_error"].is_null(),
                "{}",
                vec.name
            );
        }
        for r in v["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(v["members"].as_array().into_iter().flatten())
        {
            if r["type_error"].is_string() || r["sanity_error"].is_string() {
                failing.push(format!("{} [{}]", vec.name, r["row"].as_str().unwrap()));
            }
        }
    }
    assert_eq!(
        failing,
        [
            "m3_walk_vec_remove_in_or_d_x [keep off keep]",
            "m3_walk_vec_remove_or_i_in_or_d_x_refused [off keep keep]",
            "m3_walk_vec_add_deadline_mixing [add-deadline-height:0 keep keep keep]",
        ]
    );
    // The analysis agrees with rust-miniscript directly on one member.
    let m = member1(OWNER_HEIR, H, "add-wait:144 keep", 0);
    assert_eq!(member_analysis(m.tree().unwrap()).sanity_error, None);
}

/// Spec §5a L4086 (V, r35 N-1; E36 (1), folded at `90ce628`): the spec's
/// own shape, `wsh(or_d(andor(pk(@0),pk(@1),pk(@2)),pk(@3)))` with the
/// `andor`'s Z `pk(@2)` removed, is admitted as
/// `wsh(or_d(andor(pk(@0),pk(@1),0),pk(@3)))`: §5a's removal rule makes a
/// surviving pair (X, Y) `andor(X,Y,0)` when Y is B-typed, and `pk(@1)`
/// (`c:pk_k`) is B. That survivor is dissatisfiable, so the X of the `or_d`
/// types and the member is sane. rust-miniscript's own verdicts are checked
/// on both shapes; the refused one is the `or_i` shape
/// (`m3_walk_vec_remove_in_or_d_x`, `m3_walk_vec_remove_or_i_in_or_d_x_refused`).
#[test]
fn m3_walk_vec_remove_andor_z_in_or_d_x() {
    use std::str::FromStr;
    let t = "wsh(or_d(andor(pk(@0),pk(@1),pk(@2)),pk(@3)))";
    let v = corpus_vector(
        "m3_walk_vec_remove_andor_z_in_or_d_x",
        "m3_walk_vec_remove_andor_z_in_or_d_x",
    );
    assert_eq!(v["template"], t);
    let scripts = corpus_row_scripts(&v);
    let rows_json = v["rows"].as_array().unwrap();
    let i = rows_json
        .iter()
        .position(|r| r["row"] == "keep off keep")
        .expect("row");
    // The removal rule: Y = pk(@1) is B, so the pair becomes andor(X,Y,0).
    let want = "wsh(or_d(and_n(pk(@0),pk(@1)),pk(@3)))";
    assert_eq!(scripts[i], want);
    assert!(rows_json[i]["type_error"].is_null(), "{}", rows_json[i]);
    assert!(rows_json[i]["sanity_error"].is_null(), "{}", rows_json[i]);
    let e =
        mr_codec::eval::Evaluator::new(&tpl(t).descriptor, NONE, rows(&["keep off keep"])).unwrap();
    let m = e.member(0, 1).unwrap();
    assert_eq!(m.script, want);
    mr_codec::guard::check_member_tree(m.tree().unwrap(), 1, 0).unwrap();
    // rust-miniscript, independently: the admitted `andor(X,Y,0)` is sane in
    // the X of an or_d, where an `and_v(v:X,Y)` would not type.
    type Ms = miniscript::Miniscript<String, miniscript::Segwitv0>;
    assert!(Ms::from_str("or_d(andor(pk(A),pk(B),0),pk(D))").is_ok());
    assert!(Ms::from_str_insane("or_d(and_v(v:pk(A),pk(B)),pk(D))").is_err());
}

/// Spec §5a L4099 (V, r50 I-2, build item (6); r35 N-1 restored after
/// E36): `wsh(or_d(or_i(pk(@0),and_v(v:pk(@1),pk(@2))),pk(@3)))` with
/// `pk(@0)` off leaves the `or_d`'s X `and_v(v:pk(@1),pk(@2))`, which is
/// never dissatisfiable: the template is sane, and the member row check
/// (P) refuses the member with rust-miniscript's type error ("requires its
/// left child be dissatisfiable"). The build's own `or_i` shape
/// (`m3_walk_vec_remove_in_or_d_x`) stays beside it.
#[test]
fn m3_walk_vec_remove_or_i_in_or_d_x_refused() {
    use std::str::FromStr;
    let t = "wsh(or_d(or_i(pk(@0),and_v(v:pk(@1),pk(@2))),pk(@3)))";
    let member = "wsh(or_d(and_v(v:pk(@1),pk(@2)),pk(@3)))";
    let why = "requires its left child be dissatisfiable";
    // The units: the or_i's two alternatives, then the or_d's Z.
    assert_eq!(
        unit_texts(t),
        ["pk(@0)", "and_v(v:pk(@1),pk(@2))", "pk(@3)"]
    );
    // The template is sane; the member, with pk(@0) off, is refused by the
    // row check with rust-miniscript's type error.
    let e =
        mr_codec::eval::Evaluator::new(&tpl(t).descriptor, NONE, rows(&["off keep keep"])).unwrap();
    mr_codec::guard::check_member_tree(e.member(0, 0).unwrap().tree().unwrap(), 0, 0).unwrap();
    let m = e.member(0, 1).unwrap();
    assert_eq!(m.script, member);
    match mr_codec::guard::check_member_tree(m.tree().unwrap(), 1, 0) {
        Err(Error::RowCheck {
            slot: 1,
            epoch: 0,
            reason,
        }) => assert!(
            reason.starts_with("not well-typed: ") && reason.contains(why),
            "{reason}"
        ),
        other => panic!("{other:?}"),
    }
    // rust-miniscript `ff4732e`, independently: the template's `or_d` types
    // and is sane; the member's X is an `and_v`, never dissatisfiable.
    type Ms = miniscript::Miniscript<String, miniscript::Segwitv0>;
    assert!(Ms::from_str("or_d(or_i(pk(A),and_v(v:pk(B),pk(C))),pk(D))").is_ok());
    let err = Ms::from_str_insane("or_d(and_v(v:pk(B),pk(C)),pk(D))")
        .unwrap_err()
        .to_string();
    assert!(err.contains(why), "{err}");
    // The vector: the template sane, the member carrying the type error.
    let v = corpus_vector(
        "m3_walk_vec_remove_or_i_in_or_d_x_refused",
        "m3_walk_vec_remove_or_i_in_or_d_x_refused",
    );
    assert_eq!(v["template"], t);
    assert!(v["template_analysis"]["type_error"].is_null(), "{v}");
    assert!(v["template_analysis"]["sanity_error"].is_null(), "{v}");
    let scripts = corpus_row_scripts(&v);
    let r = &v["rows"][0];
    assert_eq!(r["row"], "off keep keep");
    assert_eq!(scripts[0], member);
    assert!(r["type_error"].as_str().unwrap().contains(why), "{r}");
    // The build's own `or_i` shape stays beside it.
    let own = corpus_vector("m3_walk_vec_remove_in_or_d_x", "m3_walk_vec_corpus");
    assert_eq!(
        own["template"],
        "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),pk(@2)),and_v(v:pk(@3),older(144))))"
    );
}

#[test]
fn m3_walk_wrapper_descent() {
    // Spec §5a: "From each alternative the walk descends through splits,
    // conjunctions (and_v, and_b, and the (X, Y) pair of an andor) and
    // single-child wrappers (a:, s:, c:, d:, v:, j:, n:)." The or_d under
    // v: inside an alternative, and inside a tap leaf, is reached: its two
    // alternatives are branches, and the older beside it is the root unit's.
    for t in [
        "wsh(or_d(pk(@0),and_v(v:or_d(pk(@1),pk(@2)),older(100))))",
        "tr(NUMS,{pk(@0),and_v(v:or_d(pk(@1),pk(@2)),older(100))})",
    ] {
        let e = ev_ok(t, H, &[]);
        let got: Vec<_> = e
            .units()
            .iter()
            .map(|u| (u.kind, u.text.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                (UnitKind::Branch, "pk(@0)"),
                (UnitKind::Branch, "pk(@1)"),
                (UnitKind::Branch, "pk(@2)"),
                (UnitKind::RootLocks, "older(100)"),
            ],
            "{t}"
        );
    }
}

#[test]
fn m3_walk_and_b_a_wrapper_descent() {
    // Spec §5a: the walk descends through `and_b` and the `a:` wrapper too.
    let e = ev_ok(
        "wsh(or_d(pk(@0),and_b(pk(@1),a:or_d(pk(@2),pk(@3)))))",
        H,
        &[],
    );
    let got: Vec<_> = e
        .units()
        .iter()
        .map(|u| (u.kind, u.text.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (UnitKind::Branch, "pk(@0)"),
            (UnitKind::Branch, "pk(@2)"),
            (UnitKind::Branch, "pk(@3)"),
        ]
    );
}
