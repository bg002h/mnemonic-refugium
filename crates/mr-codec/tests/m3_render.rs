//! M3: D4's lexer and D11's `render_member` (Liana key, split-chain
//! descriptors, BIP 388 policy, dropped-key renumbering), and the frozen-list
//! corpus gate. One test per TRACE row.

use crate::m3_common;

use std::str::FromStr;

use bitcoin::bip32::{ChainCode, ChildNumber, Fingerprint, Xpub};
use bitcoin::hashes::{Hash, sha256};
use bitcoin::secp256k1::Secp256k1;
use m3_common::*;
use md_codec::tree::{Body, InternalKey};
use miniscript::ForEachKey;
use miniscript::descriptor::{Descriptor, DescriptorPublicKey};
use mr_codec::Error;
use mr_codec::corpus;
use mr_codec::corpus_m3;
use mr_codec::eval::Evaluator;
use mr_codec::render::{
    PolicyKey, bip388_policy, format_key_map, member_md1, render_member, renumber_member,
    template_liana_xpub,
};
use mr_codec::template::{Keys, parse_template, synthetic_key};

/// BIP 341: "H = lift_x(0x50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0)"
/// (lift_x gives the even-y point, compressed prefix 02).
const BIP341_H: &str = "0250929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// The account xpub of typed `@j`'s synthetic key.
fn account_xpub(j: u32) -> Xpub {
    let k = synthetic_key(j, NET).unwrap();
    Xpub::from_str(k.split(']').nth(1).unwrap()).unwrap()
}

/// The Liana xpub built by hand from BIP 341's H and the spec's recipe
/// (§7 presets: "depth 0, parent fingerprint 0, child 0, and chain code
/// sha256 of the leaf keys' pubkeys"), independently of md-codec.
fn independent_liana(leaf_typed: &[u32]) -> Xpub {
    let mut concat = Vec::new();
    for j in leaf_typed {
        concat.extend_from_slice(&account_xpub(*j).public_key.serialize());
    }
    Xpub {
        network: bitcoin::NetworkKind::Test,
        depth: 0,
        parent_fingerprint: Fingerprint::from([0; 4]),
        child_number: ChildNumber::Normal { index: 0 },
        public_key: bitcoin::secp256k1::PublicKey::from_str(BIP341_H).unwrap(),
        chain_code: ChainCode::from(sha256::Hash::hash(&concat).to_byte_array()),
    }
}

fn child_hex(x: &Xpub, c: u32, i: u32) -> String {
    let secp = Secp256k1::verification_only();
    let d = x
        .derive_pub(
            &secp,
            &[
                ChildNumber::Normal { index: c },
                ChildNumber::Normal { index: i },
            ],
        )
        .unwrap();
    d.public_key.to_string()
}

fn owner_heir_tr_set(rows: &[&str]) -> (mr_codec::template::Template, Evaluator) {
    let t = tpl(OWNER_HEIR_TR);
    let e = Evaluator::new(&t.descriptor, H, m3_common::rows(rows)).unwrap();
    (t, e)
}

/// The owner-heir-tr member address at chain c / index i, derived by hand
/// (BIP 32 on the raw keys) and handed to rust-miniscript with concrete keys.
fn independent_owner_heir_tr_address(c: u32, i: u32, after: i64, leaves: &[u32]) -> String {
    let liana = independent_liana(&[0, 1]);
    let ik = child_hex(&liana, c, i);
    let k0 = child_hex(&account_xpub(0), c, i);
    let k1 = child_hex(&account_xpub(1), c, i);
    let tree = match leaves {
        [0, 1] => format!("{{pk({k0}),and_v(v:pk({k1}),after({after}))}}"),
        [1] => format!("and_v(v:pk({k1}),after({after}))"),
        _ => unreachable!(),
    };
    let d = Descriptor::<bitcoin::PublicKey>::from_str(&format!("tr({ik},{tree})")).unwrap();
    d.address(bitcoin::Network::Testnet).unwrap().to_string()
}

/// What a rendered key is, independent of the xpub's serialisation: md1
/// carries each key as its 33-byte pubkey and chain code (and the origin in
/// the TLVs), not the xpub's parent fingerprint, so a key rendered from the
/// card serialises with parent fingerprint 0 (md-codec's rendering; the
/// derivation is identical).
fn key_facts(d: &Descriptor<DescriptorPublicKey>) -> Vec<String> {
    let mut out = Vec::new();
    d.for_each_key(|k| {
        let DescriptorPublicKey::XPub(x) = k else {
            panic!("{k}")
        };
        out.push(format!(
            "{:?} {} {} {} {:?}",
            x.origin, x.xkey.public_key, x.xkey.chain_code, x.derivation_path, x.wildcard
        ));
        true
    });
    out
}

/// The facts of the synthetic key of typed `@j` at `/n/*`.
fn account_facts(j: u32, n: u32) -> String {
    let d = Descriptor::<DescriptorPublicKey>::from_str(&format!(
        "wpkh({}/{n}/*)",
        synthetic_key(j, NET).unwrap()
    ))
    .unwrap();
    key_facts(&d).remove(0)
}

#[test]
fn m3_eval_liana_xpub_form() {
    // Spec §7 presets: "an xpub whose public key is the BIP 341 NUMS point
    // 50929b74…803ac0, with depth 0, parent fingerprint 0, child 0, and chain
    // code sha256 of the leaf keys' pubkeys".
    let t = tpl(OWNER_HEIR_TR);
    assert!(matches!(
        t.descriptor.tree.body,
        Body::Tr {
            internal_key: InternalKey::LianaUnspendable,
            ..
        }
    ));
    let x = template_liana_xpub(&t.descriptor, NET).unwrap().unwrap();
    assert_eq!(x.depth, 0);
    assert_eq!(x.parent_fingerprint, Fingerprint::from([0; 4]));
    assert_eq!(x.child_number, ChildNumber::Normal { index: 0 });
    assert_eq!(x.public_key.to_string(), BIP341_H);
    assert_eq!(x, independent_liana(&[0, 1]));
    // Leaf-key occurrences in tap-tree order, for a larger preset.
    let t3 = tpl(corpus_m3::PRESETS[5].1);
    assert_eq!(
        template_liana_xpub(&t3.descriptor, NET).unwrap().unwrap(),
        independent_liana(&[0, 1, 2, 3, 4, 5, 6])
    );
    // A template without it has none.
    assert_eq!(
        template_liana_xpub(&tpl(OWNER_HEIR).descriptor, NET).unwrap(),
        None
    );
    // In a BIP 388 policy it is a key placeholder, @0, its xpub with no origin.
    let (t, e) = owner_heir_tr_set(&[]);
    let p = bip388_policy(&t.descriptor, &e.member(0, 0).unwrap(), NET, &[]).unwrap();
    assert_eq!(
        p.display_only().0,
        "tr(@0/<0;1>/*,{pk(@1/<0;1>/*),and_v(v:pk(@2/<0;1>/*),after(1260000))})"
    );
    assert_eq!(p.display_only().1[0], x.to_string());
    assert_eq!(p.map()[0], PolicyKey::Liana);
    // A bare NUMS internal key is no BIP 388 key.
    let n = tpl("tr(NUMS,{pk(@0),pk(@1)})");
    let m = Evaluator::new(&n.descriptor, NONE, vec![])
        .unwrap()
        .member(0, 0)
        .unwrap();
    assert!(matches!(
        bip388_policy(&n.descriptor, &m, NET, &[]),
        Err(Error::NumsNotBip388)
    ));
    // UNSPENDABLE(liana) is only the root tr()'s first argument.
    assert!(matches!(
        parse_template(
            "tr(@0,{pk(UNSPENDABLE(liana)),pk(@1)})",
            Keys::Synthetic,
            NET
        ),
        Err(Error::MarkerPosition)
    ));
}

#[test]
fn m3_eval_liana_key_per_member() {
    // Spec §4: the internal key is derived "for member (e, s) … along that
    // member's own chain, /<c;c+1>/*", the chain code computed once.
    let (t, e) = owner_heir_tr_set(&["keep shift:+1", "off keep"]);
    let liana = template_liana_xpub(&t.descriptor, NET).unwrap().unwrap();
    let mut internal = Vec::new();
    for (ep, s) in [(0u64, 0usize), (0, 1), (0, 2), (1, 0), (5, 2)] {
        let m = e.member(ep, s).unwrap();
        let r = render_member(&t.descriptor, &m, NET).unwrap();
        let c = m.chain;
        let [rx, cx] = r.split_chain();
        assert!(rx.starts_with(&format!("tr({liana}/{c}/*,")), "{rx}");
        assert!(cx.starts_with(&format!("tr({liana}/{}/*,", c + 1)), "{cx}");
        let Descriptor::Tr(tr) = r.receive.at_derivation_index_compat(0) else {
            panic!()
        };
        internal.push(tr.internal_key().to_string());
    }
    let mut dedup = internal.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(
        dedup.len(),
        internal.len(),
        "each member its own internal key"
    );
}

/// `Descriptor::derive_at_index`, spelt once.
trait AtIndex {
    fn at_derivation_index_compat(&self, i: u32) -> Descriptor<bitcoin::PublicKey>;
}

impl AtIndex for Descriptor<DescriptorPublicKey> {
    fn at_derivation_index_compat(&self, i: u32) -> Descriptor<bitcoin::PublicKey> {
        let secp = Secp256k1::verification_only();
        self.derive_at_index(i).unwrap().derived_descriptor(&secp)
    }
}

#[test]
fn m3_eval_liana_never_md_codec_builder() {
    // Plan D11: mr never uses md-codec's build_liana_internal_key, and calls
    // md-codec's descriptor builders for members only inside render_member.
    // Every crate's src/ in the workspace is scanned, recursively, so a verb
    // in mr-cli cannot bypass the one route (M3 review m3).
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    fn rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap() {
        let src = krate.unwrap().path().join("src");
        if src.is_dir() {
            rs_files(&src, &mut files);
        }
    }
    let render_rs = crates.join("mr-codec/src/render.rs");
    assert!(files.contains(&render_rs));
    assert!(
        files
            .iter()
            .any(|p| p.starts_with(crates.join("mr-cli/src"))),
        "mr-cli/src is scanned"
    );
    for p in &files {
        // Normalise CRLF: a Windows checkout may convert line endings.
        let text = std::fs::read_to_string(p).unwrap().replace("\r\n", "\n");
        let code: Vec<&str> = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        let name = p.strip_prefix(&crates).unwrap().display().to_string();
        for (i, l) in code.iter().enumerate() {
            assert!(!l.contains("build_liana_internal_key"), "{name}:{i}");
            assert!(!l.contains("derive_address"), "{name}:{i}");
            if l.contains("to_miniscript_descriptor") {
                assert_eq!(p, &render_rs, "{name}:{i}: {l}");
            }
        }
        if p == &render_rs {
            let calls = code
                .iter()
                .filter(|l| l.contains("to_miniscript_descriptor"))
                .count();
            assert_eq!(calls, 1, "one call, inside render_member");
            let body = text.split("pub fn render_member(").nth(1).unwrap();
            let body = &body[..body.find("\n}\n").unwrap()];
            assert!(body.contains("to_miniscript_descriptor_with_network"));
        }
    }
    // Why: md-codec's direct route gives member (0, 0)'s internal key for a
    // member on <2;3>.
    let (t, e) = owner_heir_tr_set(&["keep keep"]);
    let m = e.member(0, 1).unwrap();
    let mut d = t.descriptor.clone();
    d.tree = m.tree().unwrap().clone();
    d.use_site_path = mr_codec::render::member_use_site(m.chain);
    let direct = md_codec::to_miniscript::to_miniscript_descriptor_with_network(
        &d,
        0,
        bitcoin::Network::Testnet,
    )
    .unwrap()
    .to_string();
    let liana = template_liana_xpub(&t.descriptor, NET).unwrap().unwrap();
    assert!(!direct.starts_with(&format!("tr({liana}/2/*,")), "{direct}");
    let ours = render_member(&t.descriptor, &m, NET).unwrap().split_chain()[0].clone();
    assert!(ours.starts_with(&format!("tr({liana}/2/*,")), "{ours}");
    // The leaf keys agree; only the internal key differs.
    assert_eq!(
        direct.split_once(',').unwrap().1.split('#').next(),
        ours.split_once(',').unwrap().1.split('#').next()
    );
}

#[test]
fn m3_eval_vec_liana_00_64_65() {
    // Spec §4: "Test vectors cover the internal key at (0, 0) and at
    // <64;65>, checked against an independent derivation."
    let v = corpus_vector("m3_eval_vec_liana_00_64_65", "m3_eval_vec_liana_00_64_65");
    let liana = independent_liana(&[0, 1]);
    assert_eq!(v["liana_xpub"], liana.to_string());
    let (t, e) = owner_heir_tr_set(&["keep keep"; 31]);
    for (ep, c, after) in [(0u64, 0u32, 1_260_000i64), (1, 64, 1_260_000 + 52_560)] {
        let m = e.member(ep, 0).unwrap();
        assert_eq!(m.chain, c);
        let r = render_member(&t.descriptor, &m, NET).unwrap();
        let mj = v["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["chain"] == c)
            .unwrap();
        for (change, key) in [(false, "address_receive_0"), (true, "address_change_0")] {
            let want = independent_owner_heir_tr_address(c + u32::from(change), 0, after, &[0, 1]);
            assert_eq!(r.address(change, 0).unwrap().to_string(), want, "c {c}");
            assert_eq!(mj["render"][key], want, "corpus, c {c}");
        }
        // A few more indices.
        for i in [1, 7, 1000] {
            assert_eq!(
                r.address(false, i).unwrap().to_string(),
                independent_owner_heir_tr_address(c, i, after, &[0, 1])
            );
        }
        // The internal key itself, by hand.
        let Descriptor::Tr(tr) = r.receive.at_derivation_index_compat(0) else {
            panic!()
        };
        assert_eq!(tr.internal_key().to_string(), child_hex(&liana, c, 0));
    }
    // md1 carries the member only at (0, 0).
    assert!(member_md1(&t.descriptor, &e.member(0, 0).unwrap()).is_ok());
    assert!(matches!(
        member_md1(&t.descriptor, &e.member(1, 0).unwrap()),
        Err(Error::LianaMd1OnlyAtOrigin)
    ));
}

#[test]
fn m3_render_liana_c_ge2() {
    // A -tr member with c ≥ 2: address and descriptor equal an independent
    // rust-miniscript derivation with the internal key at /c/*.
    let (t, e) = owner_heir_tr_set(&["keep shift:+1", "off keep"]);
    let liana = independent_liana(&[0, 1]);
    let k = |j: u32| synthetic_key(j, NET).unwrap();
    for (ep, s) in [(0u64, 1usize), (2, 1), (4, 0)] {
        let m = e.member(ep, s).unwrap();
        let c = m.chain;
        assert!(c >= 2);
        let after = m.locks[0].value;
        let r = render_member(&t.descriptor, &m, NET).unwrap();
        for (alt, d) in [(0, &r.receive), (1, &r.change)] {
            let n = c + alt;
            let text = format!(
                "tr({liana}/{n}/*,{{pk({}/{n}/*),and_v(v:pk({}/{n}/*),after({after}))}})",
                k(0),
                k(1)
            );
            let want = Descriptor::<DescriptorPublicKey>::from_str(&text).unwrap();
            assert_eq!(key_facts(d), key_facts(&want), "({ep}, {s}) alt {alt}");
            assert_eq!(
                d.to_string()
                    .split('#')
                    .next()
                    .unwrap()
                    .split_once(',')
                    .unwrap()
                    .0,
                format!("tr({liana}/{n}/*"),
                "the internal key, verbatim"
            );
            for i in [0, 3] {
                let a = want
                    .derive_at_index(i)
                    .unwrap()
                    .address(bitcoin::Network::Testnet)
                    .unwrap();
                assert_eq!(r.address(alt == 1, i).unwrap(), a);
                assert_eq!(
                    a.to_string(),
                    independent_owner_heir_tr_address(n, i, after, &[0, 1])
                );
            }
        }
    }
    let v = corpus_vector("m3_render_vec_liana_c_ge2", "m3_render_liana_c_ge2");
    for m in v["members"].as_array().unwrap() {
        let c = m["chain"].as_u64().unwrap();
        assert!(
            m["render"]["receive"]
                .as_str()
                .unwrap()
                .starts_with(&format!("tr({liana}/{c}/*,"))
        );
    }
}

#[test]
fn m3_render_liana_leaf_removed() {
    // A -tr member whose row removes a leaf keeps the template-as-written
    // Liana xpub (spec §5a: "computed once, from the leaf-key occurrences of
    // the template as written").
    let (t, e) = owner_heir_tr_set(&["keep keep", "off keep"]);
    let m = e.member(0, 2).unwrap();
    assert_eq!(
        m.script,
        "tr(UNSPENDABLE(liana),and_v(v:pk(@1),after(1260000)))"
    );
    let r = render_member(&t.descriptor, &m, NET).unwrap();
    let as_written = independent_liana(&[0, 1]);
    let recomputed = independent_liana(&[1]);
    assert_ne!(as_written, recomputed);
    let [rx, cx] = r.split_chain();
    assert!(rx.starts_with(&format!("tr({as_written}/4/*,")), "{rx}");
    assert!(cx.starts_with(&format!("tr({as_written}/5/*,")), "{cx}");
    assert!(!rx.contains(&recomputed.to_string()));
    // Its address against an independent derivation.
    assert_eq!(
        r.address(false, 0).unwrap().to_string(),
        independent_owner_heir_tr_address(4, 0, 1_260_000, &[1])
    );
    // The policy keeps the same key, @0, and drops card @0.
    let p = bip388_policy(&t.descriptor, &m, NET, &[]).unwrap();
    assert_eq!(p.display_only().1[0], as_written.to_string());
    assert_eq!(
        p.display_only().0,
        "tr(@0/<4;5>/*,and_v(v:pk(@1/<4;5>/*),after(1260000)))"
    );
    assert_eq!(p.map(), [PolicyKey::Liana, PolicyKey::Card(1)]);
}

#[test]
fn m3_member_same_xpubs_all_members() {
    // Spec §2: "Members differ only in the unhardened branch": every member
    // uses the same account xpubs (and origins); only /c/* differs.
    for (name, text) in corpus_m3::PRESETS {
        let t = tpl(text);
        let units = Evaluator::new(&t.descriptor, H, vec![])
            .unwrap()
            .units()
            .len();
        let mut rows = vec!["keep ".repeat(units).trim().to_owned()];
        rows.push(format!("off{}", " keep".repeat(units - 1)));
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let e = Evaluator::new(&t.descriptor, H, m3_common::rows(&rows)).unwrap();
        let accounts: Vec<u32> = (0..t.typed_to_stored.len() as u32).collect();
        let liana = template_liana_xpub(&t.descriptor, NET).unwrap();
        for (ep, s) in [(0u64, 0usize), (0, 1), (0, 2), (3, 1), (100, 2)] {
            let m = e.member(ep, s).unwrap();
            let r = render_member(&t.descriptor, &m, NET).unwrap();
            for (alt, d) in [(0u32, &r.receive), (1, &r.change)] {
                let n = m.chain + alt;
                let mut want: Vec<String> = accounts.iter().map(|j| account_facts(*j, n)).collect();
                if let Some(l) = liana {
                    let ld =
                        Descriptor::<DescriptorPublicKey>::from_str(&format!("wpkh({l}/{n}/*)"))
                            .unwrap();
                    want.push(key_facts(&ld).remove(0));
                }
                for k in key_facts(d) {
                    assert!(want.contains(&k), "{name} ({ep}, {s}): {k}");
                }
            }
        }
    }
}

#[test]
fn m3_eval_dropped_key_renumber() {
    // Spec §5a: "member --as policy|md1 then renumbers the placeholders by
    // first appearance … and prints the map from the member's @i to the
    // card's stored @i."
    let text = "wsh(or_d(multi(2,@0,@1,@2),or_i(and_v(v:pk(@3),older(52560)),and_v(v:pk(@4),after(1260000)))))";
    let t = tpl(text);
    let e = Evaluator::new(&t.descriptor, H, m3_common::rows(&["keep off keep"])).unwrap();
    let m = e.member(0, 1).unwrap();
    assert_eq!(
        m.script,
        "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pk(@4),after(1260000))))"
    );
    let (d, order) = renumber_member(&t.descriptor, &m).unwrap();
    assert_eq!(order, [0, 1, 2, 4]);
    assert_eq!(d.n, 4);
    assert_eq!(
        md_codec::descriptor_to_template(&d).unwrap(),
        "wsh(or_d(multi(2,@0/<2;3>/*,@1/<2;3>/*,@2/<2;3>/*),and_v(v:pk(@3/<2;3>/*),after(1260000))))"
    );
    // The member's @3 carries the card's @4 key.
    let pk = |d: &md_codec::Descriptor, i: u8| {
        d.tlv
            .pubkeys
            .as_ref()
            .unwrap()
            .iter()
            .find(|(k, _)| *k == i)
            .unwrap()
            .1
    };
    assert_eq!(pk(&d, 3), pk(&t.descriptor, 4));
    assert!(md_codec::encode_payload_unadmitted(&d).is_ok());
    let p = bip388_policy(&t.descriptor, &m, NET, &[]).unwrap();
    assert_eq!(p.display_only().1.len(), 4);
    let key3 = Descriptor::<DescriptorPublicKey>::from_str(&format!(
        "wpkh({}/2/*)",
        p.display_only().1[3]
    ))
    .unwrap();
    assert_eq!(key_facts(&key3).remove(0), account_facts(4, 2));
    let map = format_key_map(p.map(), t.descriptor.n);
    assert_eq!(
        map,
        "member @0 = card @0\nmember @1 = card @1\nmember @2 = card @2\nmember @3 = card @4\ncard @3 is dropped by this row"
    );
    let (_, md_order) = member_md1(&t.descriptor, &m).unwrap();
    assert_eq!(md_order, order);
    // Changed first-appearance order: removing the first branch.
    let t2 = tpl("wsh(or_i(pk(@0),and_v(v:pk(@1),pk(@2))))");
    let m2 = Evaluator::new(&t2.descriptor, NONE, m3_common::rows(&["off keep"]))
        .unwrap()
        .member(0, 1)
        .unwrap();
    let p2 = bip388_policy(&t2.descriptor, &m2, NET, &[]).unwrap();
    assert_eq!(
        p2.display_only().0,
        "wsh(and_v(v:pk(@0/<2;3>/*),pk(@1/<2;3>/*)))"
    );
    assert_eq!(
        format_key_map(p2.map(), t2.descriptor.n),
        "member @0 = card @1\nmember @1 = card @2\ncard @0 is dropped by this row"
    );
    // The corpus carries the map.
    let v = corpus_vector("m3_render_vec_dropped_key", "m3_eval_dropped_key_renumber");
    assert_eq!(v["members"][0]["policy"]["map"], map);
}

/// Spec §7 `create` (r44 M-1): the lexer's pinned repeated-placeholder text.
fn repeated_text(i: u32, n: usize) -> String {
    format!(
        "placeholder @{i} occurs {n} times: no BIP 388 signer can register this set's members; give each occurrence its own seat (two seats of one seed are two keys under the path convention, §3)"
    )
}

#[test]
fn m3_lexer_repeated_placeholder_text_wsh_tr() {
    // Spec §4 L3217 / §7 `create` L7064 (r44 M-1): the lexer refuses a
    // repeated placeholder **before any miniscript parse**, in `wsh()` and
    // `tr()` alike, with the pinned text: rust-miniscript's sanity check
    // (which refuses a repeated key in `wsh()` only) never speaks first.
    for (text, i, n) in [
        ("wsh(or_d(pk(@0),and_v(v:pk(@0),older(144))))", 0, 2),
        ("wsh(multi(2,@1,@0,@1))", 1, 2),
        ("wsh(thresh(2,pk(@2),s:pk(@2),s:pk(@0),s:pk(@2)))", 2, 3),
        ("tr(@0,{pk(@1),pk(@1)})", 1, 2),
        ("tr(@0,{pk(@0),and_v(v:pk(@1),older(144))})", 0, 2),
        ("tr(UNSPENDABLE(liana),{pk(@0),{pk(@0),pk(@0)}})", 0, 3),
        // Text no miniscript parser admits: the lexer still refuses first.
        ("wsh(pk(@0),pk(@0)", 0, 2),
        ("tr(@3,{frob(@3)})", 3, 2),
    ] {
        let e = parse_template(text, Keys::Synthetic, NET).unwrap_err();
        assert_eq!(e.to_string(), repeated_text(i, n), "{text}");
    }
}

/// A 32-byte and a 20-byte hash, as hex (hash-fragment arguments).
const H32: &str = "0000000000000000000000000000000000000000000000000000000000000001";
const H20: &str = "0000000000000000000000000000000000000001";

/// RB review M-3: the hash-fragment rule is checked on the parsed md1 tree,
/// not only on the template text (`template::hash_fragment_in_tree`, the walk
/// `create`'s parse and a card's decode share): each fragment is found in a
/// tree whatever its place, the first in tree order is named, and a
/// hash-free tree has none.
#[test]
fn m3_lexer_hash_fragment_tree() {
    use mr_codec::template::hash_fragment_in_tree;
    let tree = |t: &str| {
        let mut out = t.to_owned();
        for j in (0..3).rev() {
            out = out.replace(
                &format!("@{j}"),
                &format!("{}/<0;1>/*", synthetic_key(j, NET).unwrap()),
            );
        }
        md_codec::descriptor_route::descriptor_from_text(&out)
            .unwrap_or_else(|e| panic!("{t}: {e}"))
            .tree
    };
    for (frag, arg) in [
        ("sha256", H32),
        ("hash256", H32),
        ("ripemd160", H20),
        ("hash160", H20),
    ] {
        for t in [
            format!("wsh(and_v(v:pk(@0),{frag}({arg})))"),
            format!("wsh(or_d(pk(@0),and_v(v:{frag}({arg}),pk(@1))))"),
            format!("tr(@0,{{pk(@1),and_v(v:pk(@2),{frag}({arg}))}})"),
        ] {
            assert_eq!(hash_fragment_in_tree(&tree(&t)), Some(frag), "{t}");
        }
    }
    let t = format!("wsh(and_v(v:hash160({H20}),and_v(v:pk(@0),sha256({H32}))))");
    assert_eq!(hash_fragment_in_tree(&tree(&t)), Some("hash160"));
    assert_eq!(
        hash_fragment_in_tree(&tree("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(144))))")),
        None
    );
    assert_eq!(hash_fragment_in_tree(&tree("tr(@0,{pk(@1),pk(@2)})")), None);
}

#[test]
fn m3_lexer_hash_fragment_refused() {
    // Spec §4 L3222 (r45 M-2, r46 M-2): `create`'s template route refuses a
    // template with a hash fragment, with no override: "this template has a
    // hash fragment (<fragment>): hashlocks are deferred in this release".
    let text = |f: &str| {
        format!("this template has a hash fragment ({f}): hashlocks are deferred in this release")
    };
    for (frag, arg) in [
        ("sha256", H32),
        ("hash256", H32),
        ("ripemd160", H20),
        ("hash160", H20),
    ] {
        for t in [
            format!("wsh(and_v(v:pk(@0),{frag}({arg})))"),
            format!("wsh(or_d(pk(@0),and_v(v:{frag}({arg}),pk(@1))))"),
            format!("tr(@0,{{pk(@1),and_v(v:pk(@2),{frag}({arg}))}})"),
        ] {
            let e = parse_template(&t, Keys::Synthetic, NET).unwrap_err();
            assert_eq!(e.to_string(), text(frag), "{t}");
        }
    }
    // The first fragment in text order is named.
    let t = format!("wsh(and_v(v:hash160({H20}),and_v(v:pk(@0),sha256({H32}))))");
    assert_eq!(
        parse_template(&t, Keys::Synthetic, NET)
            .unwrap_err()
            .to_string(),
        text("hash160")
    );
    // Hash-free templates are untouched (the fragment names are matched as
    // whole fragment names only).
    assert!(
        parse_template(
            "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(144))))",
            Keys::Synthetic,
            NET
        )
        .is_ok()
    );
}

#[test]
fn m3_lexer_repeated_placeholder_refused() {
    // Plan D4: "the @j lexer refuses a repeated @j in template text".
    for text in [
        "wsh(or_d(pk(@0),and_v(v:pk(@0),older(144))))",
        "wsh(multi(2,@1,@0,@1))",
        "tr(@0,{pk(@1),pk(@1/<0;1>/*)})",
        "wsh(or_d(pk(@0/**),and_v(v:pk(@0),older(144))))",
    ] {
        assert!(
            matches!(
                parse_template(text, Keys::Synthetic, NET),
                Err(Error::RepeatedPlaceholder { .. })
            ),
            "{text}"
        );
    }
    // RB (`e69c7f1`, §4 step (4), r45 M-3): a D rule, with §7 `create`'s
    // pinned text naming the placeholder and its occurrences.
    assert_eq!(
        parse_template("wsh(multi(2,@1,@0,@1))", Keys::Synthetic, NET)
            .unwrap_err()
            .to_string(),
        repeated_text(1, 2)
    );
    // Distinct placeholders pass, in any typed order, mapped to md-codec's
    // first-appearance numbering.
    let t = tpl("wsh(or_d(pk(@1),and_v(v:pk(@0),older(144))))");
    assert_eq!(t.typed_to_stored.get(&1), Some(&0));
    assert_eq!(t.typed_to_stored.get(&0), Some(&1));
    // Other lexer refusals: a use site other than /<0;1>/*, a leading zero,
    // a checksum, a missing key.
    for text in [
        "wsh(pk(@0/<2;3>/*))",
        "wsh(pk(@01))",
        "wsh(pk(@0))#abcdefgh",
    ] {
        assert!(
            matches!(
                parse_template(text, Keys::Synthetic, NET),
                Err(Error::PlaceholderSyntax(_))
            ),
            "{text}"
        );
    }
    let keys = std::collections::BTreeMap::new();
    assert!(matches!(
        parse_template("wsh(pk(@0))", Keys::Given(&keys), NET),
        Err(Error::MissingKey(0))
    ));
}

#[test]
fn m3_frozen_list_corpus_gate() {
    // Spec §3: "Everything that decides a member's branch or script is frozen
    // per mr version": the generated M3 corpus equals the committed one byte
    // for byte, and every M3 vector traces to an M3 row.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let (manifest, files) = corpus::generate().unwrap();
    let names: Vec<&str> = corpus_m3::vectors().iter().map(|v| v.name).collect();
    assert!(names.len() >= 60, "{}", names.len());
    for name in &names {
        let f = files
            .iter()
            .find(|f| f.name == format!("{name}.json"))
            .unwrap();
        let committed = std::fs::read_to_string(dir.join(&f.name))
            .unwrap_or_else(|e| panic!("{}: {e}; rerun `mr vectors --out`", f.name));
        assert!(
            committed == f.contents,
            "{} drifted; rerun `mr vectors --out`",
            f.name
        );
    }
    let committed_manifest = std::fs::read_to_string(dir.join(corpus::MANIFEST_FILE)).unwrap();
    assert_eq!(committed_manifest, manifest.to_json(), "manifest drifted");
    for vec in corpus_m3::vectors() {
        let entry = manifest
            .vectors
            .iter()
            .find(|v| v.name == vec.name)
            .unwrap();
        assert!(
            entry.trace_rows.iter().all(|r| r.starts_with("m3_")),
            "{}",
            vec.name
        );
        // No vector carries a tag: Q35 is closed (spec PR 35), so keyed
        // vectors sit at the normative purpose number.
        assert!(entry.provisional.is_empty(), "{}", vec.name);
    }
    // Regeneration is deterministic.
    assert_eq!(corpus::generate().unwrap().1, files);
}
