//! M9: the spending cost (spec §7 `create` "Spending cost") and the tiers of
//! §10, against the bundle review's hand checks (B5).
//!
//! Hand weights (WU; an input's 41 non-witness bytes are 164 WU):
//! - `wpkh`: witness count 1 + signature 73 + key 34 = 108: 272 = 68.0 vB.
//! - `tr()` key path: count 1 + signature 65 = 66: 230 = 57.5 vB.
//! - `wsh(multi(2,…3))`: count 1 + dummy 1 + 2 · 73 + script (1 + 3 · 34 + 2
//!   = 105, with its length byte 106) = 254: 418 = 104.5 vB.
//! - `tr(NUMS,multi_a(2,…3))`: count 1 + 2 · 65 + 1 empty + script (104,
//!   with its length 105) + control block (33, with its length 34) = 271:
//!   435 = 108.75 vB.
//! - `wsh(or_d(multi(2,…3),and_v(v:pkh(@3),after(1260000))))`: the multi
//!   path 148 + script 138 (105 + IFDUP NOTIF 2 + pkh 25 + push 4 + CLTV 1 +
//!   ENDIF 1) with its length 139 = 287: 451 = 112.75 vB.
//! - A tap leaf `and_v(v:pk(@H),after(1260000))`: count 1 + 65 + script
//!   (33 + 1 + 4 + 1 = 39, with its length 40) + control block 34 = 140: 304
//!   = 76.0 vB; with one sibling the control block is 32 longer: 336 = 84.0.
//! - The vault's `multi_a` leaf with one sibling: 435 + 32 = 467 = 116.75 vB
//!   (spec §10 says "about 109": errata E26).
//!
//! `thresh`, costed per satisfying subset, the largest reported (errata
//! E28; a signature 73, a dissatisfied `pk` 1 empty push, a dissatisfied
//! `multi(2,…)` 3 empty pushes, a dissatisfied `sln:older` the push `[01]`
//! (2), a satisfied one 1 empty push):
//! - `wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))`: script 35 + 2 · 37 + 2 =
//!   111; every pair 1 + 2 · 73 + 1 + 112 = 260: 424.
//! - `wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))`: script 35 + 36 + 10
//!   (SWAP IF 0 ELSE <144> CSV 0NOTEQUAL ENDIF, the push 3) + 2 ADD + 2 = 85;
//!   the key pair 1 + 146 + 2 + 86 = 235: 399; a key and the lock 1 + 73 +
//!   1 + 1 + 86 = 162: 326.
//! - The decaying multisig `wsh(thresh(3,pk(@0),s:pk(@1),s:pk(@2),
//!   sln:older(52560)))`: script 35 + 72 + 11 (the push 4) + 3 + 2 = 123;
//!   three keys 1 + 219 + 2 + 124 = 346: 510; two keys and the lock
//!   1 + 146 + 1 + 1 + 124 = 273: 437.
//! - `wsh(thresh(2,pk(@0),a:multi(2,@1,@2),sln:older(144)))`: script 35 +
//!   73 (TOALTSTACK multi FROMALTSTACK) + 10 + 2 + 2 = 122; the keys
//!   1 + 73 + 147 + 2 + 123 = 346: 510; @0 and the lock
//!   1 + 73 + 3 + 1 + 123 = 201: 365; the multi and the lock
//!   1 + 1 + 147 + 1 + 123 = 273: 437, the lock path's largest (a collapsed
//!   path costed with the union of its keys would give the cheapest, 365).

use crate::m9_common;

use std::str::FromStr;

use m9_common::*;
use mr_codec::Error;
use mr_codec::cost::{
    self, cost_lines, fee_sat, min_deposit_line, self_check, sweep_wu, tree_costs, vbytes_text,
};

/// The largest path weight and every path's (keys, weight) of a template's
/// slot 0.
fn weights(text: &str) -> Vec<(Vec<u8>, u64)> {
    let axis = if text.contains("after(") {
        hx(52_560)
    } else {
        NONE
    };
    let e = ev(text, axis, &[]);
    let mut w: Vec<(Vec<u8>, u64)> = tree_costs(e.member(0, 0).unwrap().tree().unwrap())
        .unwrap()
        .into_iter()
        .map(|c| (c.path.keys.iter().copied().collect(), c.weight_wu))
        .collect();
    w.sort();
    w
}

/// Spec §7 L5287: per path, vB, fees at 5/20/100 and the sweep of 1/5/20.
#[test]
fn m9_cost_spending_cost() {
    assert_eq!(fee_sat(418, 5), 523); // 522.5 rounded up
    assert_eq!(fee_sat(418, 20), 2_090);
    assert_eq!(fee_sat(418, 100), 10_450);
    // 10.5 + N × input + 43 vB = 42 + N · input + 172 WU.
    assert_eq!(sweep_wu(1, 418), 632);
    assert_eq!(sweep_wu(5, 418), 2_304);
    assert_eq!(sweep_wu(20, 418), 8_574);
    assert_eq!(vbytes_text(272), "68.0");
    assert_eq!(vbytes_text(230), "57.5");
    assert_eq!(vbytes_text(435), "108.75");
    assert_eq!(vbytes_text(433), "108.25");
    assert_eq!(vbytes_text(8_574), "2,143.5");
    let e = ev("wsh(multi(2,@0,@1,@2))", NONE, &[]);
    let costs = tree_costs(e.member(0, 0).unwrap().tree().unwrap()).unwrap();
    assert_eq!(
        cost_lines(&costs),
        vec![
            "the 2 of @0, @1, @2 path: 104.5 vB; fee at 5 / 20 / 100 sat/vB: 523 / 2,090 / 10,450 \
             sat; sweep of 1 / 5 / 20 UTXOs: 158.0 / 576.0 / 2,143.5 vB"
                .to_owned()
        ]
    );
    // Every path of a member gets a line.
    let e = ev(OWNER_HEIR, hx(52_560), &[]);
    let costs = tree_costs(e.member(0, 0).unwrap().tree().unwrap()).unwrap();
    assert_eq!(cost_lines(&costs).len(), 2);
    assert_eq!(
        min_deposit_line(451, None),
        "minimum sensible deposit ≈ 112,750 sat"
    );
}

fn keyed(text: &str) -> String {
    use bitcoin::secp256k1::{Secp256k1, SecretKey};
    let secp = Secp256k1::new();
    let mut out = text.to_owned();
    for i in (0..8u8).rev() {
        let mut b = [0u8; 32];
        b[31] = i + 1;
        let pk = bitcoin::PublicKey::new(SecretKey::from_slice(&b).unwrap().public_key(&secp));
        out = out.replace(&format!("@{i}"), &pk.to_string());
    }
    out.replace("NUMS", &format!("02{}", mr_codec::tree::NUMS_X_ONLY_HEX))
}

/// Spec §7 L5287 with `thresh` (review I2): each satisfying subset is costed
/// and a path reports its largest, by the hand counts above.
#[test]
fn m9_cost_thresh_subsets() {
    assert_eq!(
        weights("wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))"),
        vec![(vec![0, 1, 2], 424)]
    );
    assert_eq!(
        weights("wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))"),
        vec![(vec![0, 1], 326), (vec![0, 1], 399)]
    );
    assert_eq!(
        weights("wsh(thresh(3,pk(@0),s:pk(@1),s:pk(@2),sln:older(52560)))"),
        vec![(vec![0, 1, 2], 437), (vec![0, 1, 2], 510)]
    );
    assert_eq!(
        weights("wsh(thresh(2,pk(@0),a:multi(2,@1,@2),sln:older(144)))"),
        vec![(vec![0, 1, 2], 437), (vec![0, 1, 2], 510)]
    );
    // The minimum deposit takes the largest: 510 · 250.
    assert_eq!(
        min_deposit_line(510, None),
        "minimum sensible deposit ≈ 127,500 sat"
    );
    // The committed vector.
    manifest_traces("m9_cost_vec_thresh", "m9_cost_spending_cost");
    manifest_traces("m9_cost_vec_thresh", "m9_cost_weight_selfcheck");
    let j = committed("m9_cost_vec_thresh");
    let got: Vec<(String, Vec<u64>)> = j["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["template"].as_str().unwrap().to_owned(),
                c["paths"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p["weight_wu"].as_u64().unwrap())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (
                "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))".to_owned(),
                vec![424]
            ),
            (
                "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))".to_owned(),
                vec![399, 326]
            ),
            (
                "wsh(thresh(3,pk(@0),s:pk(@1),s:pk(@2),sln:older(52560)))".to_owned(),
                vec![510, 437]
            ),
        ]
    );
}

/// Review r2 n1: each `thresh` subset is costed on its own satisfying path,
/// so a key it shares with a cheaper tap leaf cannot lead the planner there.
#[test]
fn m9_cost_subset_own_leaf() {
    // Leaf A = pk(@0): script 34 (with its length 35). Leaf B =
    // thresh(2,pk(@0),s:pk(@1),sln:older(144)): 34 + 35 + 10 + 2 ADD + 2 =
    // 83 (84). Each leaf's control block 33 + 32 = 65 (66). A Schnorr
    // signature 65 with its length.
    //   leaf A: 1 + 65 + 35 + 66 = 167: 331.
    //   leaf B, the key pair: 1 + 65 + 65 + 2 ([01]) + 84 + 66 = 283: 447.
    //   leaf B, a key and the lock: 1 + 65 + 1 + 1 + 84 + 66 = 218: 382.
    // With the path's keys as assets and no leaf constraint, both leaf-B
    // paths would be costed at leaf A's 331.
    //
    // A template refuses a repeated key (BIP 388), so the md1 tree is built
    // from `tr(NUMS,{pk(@2),thresh(…)})` with leaf A's @2 rewritten to @0:
    // the costing takes any md1 tree, and must not depend on that rule.
    fn rekey(n: &mut md_codec::tree::Node) {
        use md_codec::tree::Body;
        match &mut n.body {
            Body::KeyArg { index } if *index == 2 => *index = 0,
            Body::Children(c) | Body::Variable { children: c, .. } => c.iter_mut().for_each(rekey),
            Body::Tr { tree: Some(t), .. } => rekey(t),
            _ => {}
        }
    }
    let t = "tr(NUMS,{pk(@2),thresh(2,pk(@0),s:pk(@1),sln:older(144))})";
    let e = ev(t, NONE, &[]);
    let mut tree = e.member(0, 0).unwrap().tree().unwrap().clone();
    rekey(&mut tree);
    let mut w: Vec<(Vec<u8>, u64)> = tree_costs(&tree)
        .unwrap()
        .into_iter()
        .map(|c| (c.path.keys.iter().copied().collect(), c.weight_wu))
        .collect();
    w.sort();
    assert_eq!(
        w,
        vec![(vec![0], 331), (vec![0, 1], 382), (vec![0, 1], 447)]
    );
}

/// Review r2 m1 and r3 I1: a member with a `thresh` has a one-sided
/// machine backstop: its largest path may not exceed 164 +
/// `max_weight_to_satisfy()` by more than one signature (73 WU). That
/// function overestimates a `thresh` by about a signature per multisig sub
/// or nesting level, so there is no lower bound (errata E28).
#[test]
fn m9_cost_thresh_backstop() {
    assert_eq!(cost::THRESH_TOLERANCE_WU, 73);
    // The r2 review's examples: 424 against 164 + 331 = 495 (71 under
    // it); 399 against 164 + 233 = 397 (2 over).
    cost::thresh_backstop(424, 331).unwrap();
    cost::thresh_backstop(399, 233).unwrap();
    // The upper edge: 73 over passes, 74 over is refused.
    cost::thresh_backstop(424, 424 - 164 - 73).unwrap();
    assert_eq!(
        cost::thresh_backstop(424, 424 - 164 - 74),
        Err(Error::CostSelfCheck {
            largest: 424,
            max_weight: 186
        })
    );
    // No lower edge: any amount under passes.
    cost::thresh_backstop(424, 424 - 164 + 74).unwrap();
    cost::thresh_backstop(424, 10_000).unwrap();
    // Every thresh template costed in these tests passes it.
    for text in [
        "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))",
        "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))",
        "wsh(thresh(3,pk(@0),s:pk(@1),s:pk(@2),sln:older(52560)))",
        "wsh(thresh(2,pk(@0),a:multi(2,@1,@2),sln:older(144)))",
    ] {
        let largest = weights(text).iter().map(|x| x.1).max().unwrap();
        let d = miniscript::Descriptor::<bitcoin::PublicKey>::from_str(&keyed(text)).unwrap();
        let mw = d.max_weight_to_satisfy().unwrap().to_wu();
        cost::thresh_backstop(largest, mw).unwrap();
    }
}

/// Review r3 I1: the shapes the r2 two-sided backstop refused cost without an
/// error, with their hand counts (signature 73 with its length, a
/// dissatisfied `pk` 1, a dissatisfied `multi(2,…)` 3).
#[test]
fn m9_cost_thresh_nested_shapes() {
    // (largest by hand, 164 + max_weight_to_satisfy)
    for (text, largest, mw) in [
        // 2-of-3 of 2-of-2 groups: script 221 (222 with its length); two
        // groups 2 · 147 and one dissatisfied 3: 1 + 294 + 3 + 222 = 520.
        (
            "wsh(thresh(2,multi(2,@0,@1),a:multi(2,@2,@3),a:multi(2,@4,@5)))",
            684u64,
            827u64,
        ),
        // A nested thresh: script 188 (189); @0 and the inner pair: 1 + 73
        // + 1 + 147 + 189 = 411.
        (
            "wsh(thresh(2,pk(@0),s:pk(@1),a:thresh(2,pk(@2),s:pk(@3),s:pk(@4))))",
            575,
            718,
        ),
        // The same in a tap leaf with a sibling: script 183 (184 with its
        // length); signatures 65 with their length, control block 66 with
        // its length: 1 + 65 + 1 + 131 + 184 + 66 = 448.
        (
            "tr(NUMS,{thresh(2,pk(@0),s:pk(@1),a:thresh(2,pk(@2),s:pk(@3),s:pk(@4))),pk(@5)})",
            612,
            744,
        ),
        // Three levels, 7 keys: script 265 (268 with its 3-byte length);
        // @0 and the middle thresh's @2 and the inner pair: 73 + 1 + (73 + 1
        // + 147) = 295; 1 + 295 + 268 = 564.
        (
            "wsh(thresh(2,pk(@0),s:pk(@1),a:thresh(2,pk(@2),s:pk(@3),a:thresh(2,pk(@4),s:pk(@5),s:pk(@6)))))",
            728,
            943,
        ),
    ] {
        let w = weights(text);
        assert_eq!(w.iter().map(|x| x.1).max(), Some(largest), "{text}");
        let d = miniscript::Descriptor::<bitcoin::PublicKey>::from_str(&keyed(text)).unwrap();
        assert_eq!(
            164 + d.max_weight_to_satisfy().unwrap().to_wu(),
            mw,
            "{text}"
        );
    }
}

/// Review r3 m1: a `thresh` subset no standard signer can satisfy (a
/// decaying thresh with two relative locks: {@0, older(144)} has no
/// non-malleable satisfaction) refuses the member, naming the path and
/// saying why.
#[test]
fn m9_cost_thresh_unsignable_subset() {
    let t = "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2),sln:older(144),sln:older(52560)))";
    let e = ev(t, NONE, &[]);
    let err = tree_costs(e.member(0, 0).unwrap().tree().unwrap()).unwrap_err();
    let Error::CostUnsignable { path } = &err else {
        panic!("{err:?}");
    };
    assert!(path.starts_with('@'), "{path}");
    let text = err.to_string();
    assert!(
        text.contains("has no non-malleable satisfaction")
            && text.contains("a standard signer could not sign it either"),
        "{text}"
    );
}

/// Spec §7 L5295: the `wsh()` witness script is added, and the largest path
/// equals `max_weight_to_satisfy()` within 1 WU, for a member with no
/// `thresh`; with one, `max_weight_to_satisfy()` is not exact and the check
/// is not made (errata E28).
#[test]
fn m9_cost_weight_selfcheck() {
    for (text, largest) in [
        ("wsh(multi(2,@0,@1,@2))", 418u64),
        (
            "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))",
            451,
        ),
        ("wpkh(@0)", 272),
        ("tr(@0)", 230),
        ("tr(NUMS,multi_a(2,@0,@1,@2))", 435),
    ] {
        let w = weights(text);
        assert_eq!(w.iter().map(|x| x.1).max(), Some(largest), "{text}");
        // rust-miniscript's own figure, from the same script with real keys.
        let d = miniscript::Descriptor::<bitcoin::PublicKey>::from_str(&keyed(text)).unwrap();
        let mw = d.max_weight_to_satisfy().unwrap().to_wu();
        assert!(
            largest.abs_diff(164 + mw) <= 1,
            "{text}: {largest} vs 164 + {mw}"
        );
        self_check(largest, mw).unwrap();
    }
    // A mismatch is refused, never printed.
    assert_eq!(
        self_check(451, 451 - 164 - 139),
        Err(Error::CostSelfCheck {
            largest: 451,
            max_weight: 148
        })
    );
    self_check(451, 287).unwrap();
    self_check(451, 286).unwrap();
    assert!(self_check(451, 285).is_err());
    // thresh: rust-miniscript's figure is not exact (424 against 164 + 331
    // = 495, 71 under; 399 against 164 + 233 = 397, 2 over), so the
    // hand counts stand and the member is costed, not refused.
    for (text, largest) in [
        ("wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))", 424u64),
        ("wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))", 399),
    ] {
        let d = miniscript::Descriptor::<bitcoin::PublicKey>::from_str(&keyed(text)).unwrap();
        let mw = d.max_weight_to_satisfy().unwrap().to_wu();
        assert!(self_check(largest, mw).is_err(), "{text}: {mw}");
        assert_eq!(weights(text).iter().map(|x| x.1).max(), Some(largest));
    }
}

/// Spec §7 L5298 (V): B5's hand checks.
#[test]
fn m9_cost_vec_b5() {
    assert_eq!(weights("wpkh(@0)"), vec![(vec![0], 272)]);
    assert_eq!(weights("tr(@0)"), vec![(vec![0], 230)]);
    assert_eq!(
        weights("wsh(multi(2,@0,@1,@2))"),
        vec![(vec![0, 1, 2], 418)]
    );
    assert_eq!(
        weights("tr(NUMS,multi_a(2,@0,@1,@2))"),
        vec![(vec![0, 1, 2], 435)]
    );
    manifest_traces("m9_cost_vec_b5", "m9_cost_vec_b5");
    let j = committed("m9_cost_vec_b5");
    let got: Vec<(String, u64, String)> = j["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["template"].as_str().unwrap().to_owned(),
                c["paths"][0]["weight_wu"].as_u64().unwrap(),
                c["paths"][0]["vbytes"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("wpkh(@0)".to_owned(), 272, "68.0".to_owned()),
            ("tr(@0)".to_owned(), 230, "57.5".to_owned()),
            ("wsh(multi(2,@0,@1,@2))".to_owned(), 418, "104.5".to_owned()),
            (
                "tr(NUMS,multi_a(2,@0,@1,@2))".to_owned(),
                435,
                "108.75".to_owned()
            ),
        ]
    );
}

/// Spec §10 L6895 (V): the tiers' input weights.
#[test]
fn m9_cost_vec_tiers() {
    // hot: 57.5; spending: 104.5; vault: the multi_a leaf 116.75 (the spec's
    // "about 109" is errata E26) and the heir leaf 84.0; inheritance: 57.5
    // owner, 76.0 heir.
    assert_eq!(weights("tr(@0)"), vec![(vec![0], 230)]);
    assert_eq!(
        weights("wsh(multi(2,@0,@1,@2))"),
        vec![(vec![0, 1, 2], 418)]
    );
    assert_eq!(
        weights("tr(UNSPENDABLE(liana),{multi_a(2,@0,@1,@2),and_v(v:pk(@3),after(1260000))})"),
        vec![(vec![0, 1, 2], 467), (vec![3], 336)]
    );
    assert_eq!(
        weights("tr(@0,and_v(v:pk(@1),after(1260000)))"),
        vec![(vec![0], 230), (vec![1], 304)]
    );
    manifest_traces("m9_cost_vec_tiers", "m9_cost_vec_tiers");
    let j = committed("m9_cost_vec_tiers");
    let tiers: Vec<(String, Vec<u64>)> = j["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["label"].as_str().unwrap().to_owned(),
                c["paths"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p["weight_wu"].as_u64().unwrap())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        tiers,
        vec![
            ("hot".to_owned(), vec![230]),
            ("spending".to_owned(), vec![418]),
            ("vault".to_owned(), vec![467, 336]),
            ("inheritance".to_owned(), vec![230, 304]),
        ]
    );
    assert_eq!(cost::vbytes_text(467), "116.75");
}

/// Review m3: every M9 vector file equals, byte for byte, what the corpus
/// generator writes (the drift gate M3 and M5-M8 have), so no field the
/// other M9 tests leave unasserted can drift silently.
#[test]
fn m9_corpus_committed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (_, files) = mr_codec::corpus::generate().expect("corpus generates");
    let vectors = mr_codec::corpus_m9::vectors().unwrap();
    let names: Vec<&str> = vectors.iter().map(|v| v.name).collect();
    assert!(names.len() >= 10, "{}", names.len());
    for name in names {
        let f = files
            .iter()
            .find(|f| f.name == format!("{name}.json"))
            .unwrap_or_else(|| panic!("the corpus writes no {name}.json"));
        let committed = std::fs::read_to_string(dir.join(&f.name))
            .unwrap_or_else(|e| panic!("{}: {e}; rerun `mr vectors --out`", f.name))
            .replace("\r\n", "\n");
        assert!(
            committed == f.contents,
            "{} drifted; rerun `mr vectors --out`",
            f.name
        );
    }
}
