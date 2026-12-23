//! M3 whole-diff review fold (`design/agent-reports/whole-diff-mr-M3.md`):
//! one test per TRACE row the fold added (plan §13).

use crate::m3_common;

use std::collections::BTreeMap;
use std::str::FromStr;

use bitcoin::bip32::{ChildNumber, Fingerprint, Xpub};
use m3_common::*;
use md_codec::origin_path::{OriginPath, PathComponent};
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};
use miniscript::ForEachKey;
use miniscript::descriptor::{Descriptor, DescriptorPublicKey};
use mr_codec::Error;
use mr_codec::eval::{EpochAxis, Evaluator, Op, Row};
use mr_codec::render::{PolicyKey, Seat, bip388_policy, member_md1, render_member};
use mr_codec::template::{Keys, parse_template, synthetic_key};
use mr_codec::tree::{AbsKind, AfterVal, Ids, LockValues, from_md1, render_plain, to_md1};

/// The account xpub of typed `@j`'s synthetic key, as a seed derives it
/// (real depth, parent fingerprint and child number).
fn account_xpub(j: u32) -> Xpub {
    let k = synthetic_key(j, NET).unwrap();
    Xpub::from_str(k.split(']').nth(1).unwrap()).unwrap()
}

/// A seat given by its xpub alone (the card carries the fingerprints).
fn seat(xpub: Xpub) -> Seat {
    Seat {
        xpub,
        master_fingerprint: None,
        disputed: false,
        plate: None,
    }
}

/// The master fingerprint of typed `@j`'s synthetic seed.
fn master_fp(j: u32) -> Fingerprint {
    let k = synthetic_key(j, NET).unwrap();
    Fingerprint::from_str(&k[1..9]).unwrap()
}

/// The seated xpubs of a synthetic-keyed template, by stored `@i`.
fn seated_all(t: &mr_codec::template::Template) -> Vec<Option<Seat>> {
    let mut v = vec![None; t.descriptor.n as usize];
    for (j, i) in &t.typed_to_stored {
        v[*i as usize] = Some(seat(account_xpub(*j)));
    }
    v
}

fn hard(v: u32) -> PathComponent {
    PathComponent {
        hardened: true,
        value: v,
    }
}

/// A height and a time axis together (time anchor 1,800,000,000, one year).
const HT: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: Some(31_536_000),
    anchor_height: Some(900_000),
    anchor_time: Some(1_800_000_000),
};

// ---- I1: BIP 388 key information from the seated xpubs -------------------

#[test]
fn m3_render_policy_seated_xpubs_exact() {
    // Ledger (register_wallet.c, memcmp over serialized_extended_pubkey_t)
    // and BitBox02 (is_our_key, Xpub::serialize) compare the whole
    // serialised xpub, parent fingerprint included: the policy must carry the
    // seated xpub byte for byte.
    for text in [OWNER_HEIR, OWNER_HEIR_TR] {
        let t = tpl(text);
        let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
        let m = e.member(0, 0).unwrap();
        let p = bip388_policy(&t.descriptor, &m, NET, &seated_all(&t)).unwrap();
        assert!(p.registrable(), "{text}");
        assert!(p.card_only().is_empty(), "{text}");
        let stored_to_typed: BTreeMap<u8, u32> =
            t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
        for (k, key) in p.map().iter().zip(p.display_only().1) {
            let PolicyKey::Card(i) = k else { continue };
            let j = stored_to_typed[i];
            // The whole key expression, origin and xpub, equals what the seed
            // gives: synthetic_key is the seed's own `[fp/Pr'/coin'/j']xpub`.
            assert_eq!(key, &synthetic_key(j, NET).unwrap(), "{text} @{i}");
            let x = account_xpub(j);
            assert!(key.ends_with(&x.to_string()));
            assert_eq!(x.depth, 3);
            assert_ne!(x.parent_fingerprint, Fingerprint::default());
            assert_eq!(x.child_number, ChildNumber::Hardened { index: j });
        }
    }
}

#[test]
fn m3_render_policy_card_only_not_registrable() {
    // Spec §7 `member` (RA, `5a12acd`): a seat given neither seed nor plate
    // is card-only, carried as a foreign key (depth 0, parent fingerprint 0,
    // child 0, `--network`'s version, the card's origin). With every carried
    // seat card-only, no signer finds its own key: not registrable, naming
    // them.
    let t = tpl(OWNER_HEIR);
    let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    let p = bip388_policy(&t.descriptor, &m, NET, &[]).unwrap();
    assert!(!p.registrable());
    assert_eq!(p.card_only(), vec![0, 1]);
    for key in p.display_only().1 {
        assert!(!synthetic_key(0, NET).unwrap().eq(key) && !synthetic_key(1, NET).unwrap().eq(key));
        let x = Xpub::from_str(key.split(']').nth(1).unwrap()).unwrap();
        assert_eq!(
            (x.depth, x.parent_fingerprint, x.child_number),
            (0, Fingerprint::default(), ChildNumber::Normal { index: 0 }),
            "{key}"
        );
    }
    assert!(matches!(
        p.for_registration(),
        Err(Error::NotRegistrable { card_only, .. }) if card_only == vec![0, 1]
    ));
    // One seated key of two: registrable (a signer holding it finds its own
    // key), the other named card-only.
    let mut seated = seated_all(&t);
    let other = t.typed_to_stored[&1] as usize;
    seated[other] = None;
    let p = bip388_policy(&t.descriptor, &m, NET, &seated).unwrap();
    assert!(p.registrable());
    assert_eq!(p.card_only(), vec![other as u8]);
    assert!(p.for_registration().is_ok());
    // A dropped key needs no xpub: the member that drops card @0 is
    // registrable with @1 alone.
    let e = Evaluator::new(&t.descriptor, H, rows(&["off keep"])).unwrap();
    let m = e.member(0, 1).unwrap();
    let mut seated = vec![None, None];
    seated[t.typed_to_stored[&1] as usize] = Some(seat(account_xpub(1)));
    let p = bip388_policy(&t.descriptor, &m, NET, &seated).unwrap();
    assert!(p.registrable(), "{:?}", p.card_only());
    // The Liana key is never card-only: it is exact from the card.
    let t = tpl(OWNER_HEIR_TR);
    let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let p = bip388_policy(
        &t.descriptor,
        &e.member(0, 0).unwrap(),
        NET,
        &seated_all(&t),
    )
    .unwrap();
    assert!(p.registrable());
    assert_eq!(p.map()[0], PolicyKey::Liana);
    assert!(p.card_only().is_empty());
}

#[test]
fn m3_render_policy_seated_xpub_mismatch_refused() {
    let t = tpl(OWNER_HEIR);
    let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    let i0 = t.typed_to_stored[&0] as usize;
    let mismatch = |x: Xpub| {
        let mut seated = seated_all(&t);
        seated[i0] = Some(seat(x));
        bip388_policy(&t.descriptor, &m, NET, &seated)
    };
    // Another key.
    assert!(matches!(
        mismatch(account_xpub(1)),
        Err(Error::SeatedXpubMismatch { key, .. }) if key as usize == i0
    ));
    // The same key and chain code at another depth or child number than the
    // card's origin says.
    let x = account_xpub(0);
    for bad in [
        Xpub { depth: 2, ..x },
        Xpub {
            child_number: ChildNumber::Hardened { index: 7 },
            ..x
        },
        Xpub {
            network: bitcoin::NetworkKind::Main,
            ..x
        },
    ] {
        assert!(
            matches!(mismatch(bad), Err(Error::SeatedXpubMismatch { .. })),
            "{bad}"
        );
    }
    // Too many entries.
    let mut long = seated_all(&t);
    long.push(None);
    assert!(bip388_policy(&t.descriptor, &m, NET, &long).is_err());
}

// ---- I2: the policy's origins are the descriptor's -----------------------

/// Origin (fingerprint, path) and xpub of each key of `d`, by public key.
fn descriptor_keys(d: &Descriptor<DescriptorPublicKey>) -> Vec<(String, String, Xpub)> {
    let mut out = Vec::new();
    d.for_each_key(|k| {
        if let DescriptorPublicKey::XPub(x) = k {
            let (fp, path) = x
                .origin
                .as_ref()
                .map(|(f, p)| (f.to_string(), p.to_string()))
                .unwrap_or_default();
            out.push((fp, path, x.xkey));
        }
        true
    });
    out
}

fn assert_policy_origins_match(
    d: &md_codec::Descriptor,
    e: &Evaluator,
    at: &[(u64, usize)],
    seated: &[Option<Seat>],
) {
    for &(ep, s) in at {
        let m = e.member(ep, s).unwrap();
        let r = render_member(d, &m, NET).unwrap();
        let p = bip388_policy(d, &m, NET, seated).unwrap();
        let dk = descriptor_keys(&r.receive);
        for (k, key) in p.map().iter().zip(p.display_only().1) {
            let PolicyKey::Card(_) = k else { continue };
            let DescriptorPublicKey::XPub(x) =
                DescriptorPublicKey::from_str(&format!("{key}/0/*")).unwrap()
            else {
                panic!("{key}")
            };
            let (fp, path) = x
                .origin
                .as_ref()
                .map(|(f, p)| (f.to_string(), p.to_string()))
                .unwrap_or_default();
            let (dfp, dpath, dx) = dk
                .iter()
                .find(|(_, _, dx)| dx.public_key == x.xkey.public_key)
                .unwrap_or_else(|| panic!("{key} not in {}", r.receive));
            assert_eq!((&fp, &path), (dfp, dpath), "({ep}, {s}) {key}");
            assert_eq!(x.xkey.chain_code, dx.chain_code);
            if seated.is_empty() {
                // Card-only keys (spec §7 `member`, RA stage C): the policy
                // carries a foreign key, depth 0 and child 0, while the
                // descriptor route keeps md-codec's assembly; the key, the
                // chain code and the origin agree.
                assert_eq!(x.xkey.public_key, dx.public_key, "({ep}, {s}) {key}");
                assert_eq!(
                    (x.xkey.depth, x.xkey.child_number),
                    (0, ChildNumber::Normal { index: 0 }),
                    "({ep}, {s}) {key}"
                );
            } else {
                assert_eq!(x.xkey.depth as usize, path.split('/').count());
            }
        }
    }
}

#[test]
fn m3_render_policy_origin_matches_descriptor() {
    // Plan D11: descriptors and policies come from one route, so every key's
    // origin agrees between them, OriginPathOverrides included.
    let at = [(0u64, 0usize), (0, 1), (3, 1)];
    for text in [OWNER_HEIR, OWNER_HEIR_TR, mr_codec::corpus_m3::PRESETS[3].1] {
        let t = tpl(text);
        let units = Evaluator::new(&t.descriptor, H, vec![])
            .unwrap()
            .units()
            .len();
        let row = format!("off{}", " keep".repeat(units - 1));
        let e = Evaluator::new(&t.descriptor, H, rows(&[&row])).unwrap();
        assert_policy_origins_match(&t.descriptor, &e, &at, &[]);
        assert_policy_origins_match(&t.descriptor, &e, &at, &seated_all(&t));
    }
    // A card whose @1 has an origin override 84'/1'/7'.
    let t = tpl(OWNER_HEIR);
    let mut d = t.descriptor.clone();
    let i1 = t.typed_to_stored[&1];
    d.tlv.origin_path_overrides = Some(vec![(
        i1,
        OriginPath {
            components: vec![hard(84), hard(1), hard(7)],
        },
    )]);
    let e = Evaluator::new(&d, H, rows(&["keep keep"])).unwrap();
    assert_policy_origins_match(&d, &e, &at, &[]);
    let m = e.member(0, 0).unwrap();
    let p = bip388_policy(&d, &m, NET, &[]).unwrap();
    let pos = p
        .map()
        .iter()
        .position(|k| *k == PolicyKey::Card(i1))
        .unwrap();
    assert!(
        p.display_only().1[pos].contains("/84'/1'/7']"),
        "{}",
        p.display_only().1[pos]
    );
    // The seated xpub must sit at the override's origin: child 1' is refused,
    // child 7' is carried byte for byte.
    let mut seated = seated_all(&t);
    assert!(matches!(
        bip388_policy(&d, &m, NET, &seated),
        Err(Error::SeatedXpubMismatch { key, .. }) if key == i1
    ));
    let x7 = Xpub {
        child_number: ChildNumber::Hardened { index: 7 },
        ..account_xpub(1)
    };
    seated[i1 as usize] = Some(seat(x7));
    let p = bip388_policy(&d, &m, NET, &seated).unwrap();
    assert!(p.registrable());
    assert!(
        p.display_only().1[pos].ends_with(&format!("/84'/1'/7']{x7}")),
        "{}",
        p.display_only().1[pos]
    );
    assert_policy_origins_match(&d, &e, &at, &seated);
}

// ---- I3 and m4: the output routes refuse what has no safe rendering -------

/// A height after() that crosses 500,000,000 at epoch 1.
const CROSSING: &str = "wsh(or_d(pk(@0),and_v(v:pk(@1),after(499990000))))";

#[test]
fn m3_render_invalid_member_refused() {
    let t = tpl(CROSSING);
    let e = Evaluator::new(&t.descriptor, HT, vec![]).unwrap();
    // The evaluator still returns the member (M9 owns the row check).
    let m = e.member(1, 0).unwrap();
    assert!(!m.valid);
    assert_eq!(m.locks[0].kind, AbsKind::Height);
    assert_eq!(m.locks[0].value, 500_042_560);
    let want = |r: Result<(), Error>| {
        assert!(
            matches!(r, Err(Error::InvalidMember { epoch: 1, slot: 0 })),
            "{r:?}"
        )
    };
    want(render_member(&t.descriptor, &m, NET).map(|_| ()));
    want(bip388_policy(&t.descriptor, &m, NET, &seated_all(&t)).map(|_| ()));
    want(member_md1(&t.descriptor, &m).map(|_| ()));
    assert!(matches!(m.tree(), Err(Error::InvalidMember { .. })));
    // Its text never carries the value as a lock (it would read as a time).
    assert!(!m.script.contains("after(500042560)"), "{}", m.script);
    assert!(
        miniscript::Descriptor::<String>::from_str(&m.script.replace("@", "K")).is_err(),
        "{}",
        m.script
    );
    // Member (0, 0) is valid and renders.
    let m0 = e.member(0, 0).unwrap();
    assert!(m0.valid);
    assert!(render_member(&t.descriptor, &m0, NET).is_ok());
    assert!(m0.tree().is_ok());
}

#[test]
fn m3_render_invalid_member_time_form() {
    // Spec §5 L3530 (r43 M-13, folded): an invalid member's out-of-range
    // lock is shown `after(<out of range: height N>)` or `after(<out of
    // range: time N>)`, N without separators. RB confirm: the time case.
    let t = tpl("wsh(or_d(pk(@0),and_v(v:pk(@1),after(2147000000))))");
    let e = Evaluator::new(&t.descriptor, HT, vec![]).unwrap();
    let m = e.member(1, 0).unwrap();
    assert!(!m.valid);
    assert_eq!(m.locks[0].kind, AbsKind::Time);
    assert_eq!(m.locks[0].value, 2_178_536_000);
    assert!(
        m.script.contains("after(<out of range: time 2178536000>)"),
        "{}",
        m.script
    );
    // The height form, as `m3_render_invalid_member_refused` builds it.
    let h = tpl(CROSSING);
    let e = Evaluator::new(&h.descriptor, HT, vec![]).unwrap();
    let m = e.member(1, 0).unwrap();
    assert!(
        m.script.contains("after(<out of range: height 500042560>)"),
        "{}",
        m.script
    );
    assert!(matches!(
        render_member(&h.descriptor, &e.member(1, 0).unwrap(), NET),
        Err(Error::InvalidMember { .. })
    ));
}

/// Values every after() at a fixed number.
struct Fixed(i64);
impl LockValues for Fixed {
    fn after_value(&self, _: AbsKind, _: AfterVal) -> i64 {
        self.0
    }
}

#[test]
fn m3_render_lock_out_of_range_refused() {
    // Spec §5a: "a lock's kind always comes from the lock …, never from the
    // number": a height at 500,000,000 or above, or a time above 2³¹ − 1,
    // is refused, never written or saturated.
    let height = tpl(CROSSING);
    let time = tpl("wsh(or_d(pk(@0),and_v(v:pk(@1),after(1800000000))))");
    let conv = |t: &mr_codec::template::Template, v: i64| {
        let e = from_md1(&t.descriptor.tree, &mut Ids(0)).unwrap();
        (to_md1(&e, &Fixed(v)), render_plain(&e, &Fixed(v)))
    };
    let (n, s) = conv(&height, 499_999_999);
    assert!(n.is_ok() && s.is_ok());
    assert!(s.unwrap().contains("after(499999999)"));
    for v in [500_000_000, 500_042_560, 1 << 32] {
        let (n, s) = conv(&height, v);
        assert!(matches!(n, Err(Error::LockOutOfRange { .. })), "{v}");
        assert!(matches!(s, Err(Error::LockOutOfRange { .. })), "{v}");
    }
    let (n, s) = conv(&time, 0x7FFF_FFFF);
    assert!(n.is_ok() && s.is_ok());
    for v in [0x8000_0000, 1 << 32, i64::MAX] {
        let (n, s) = conv(&time, v);
        assert!(matches!(n, Err(Error::LockOutOfRange { .. })), "{v}");
        assert!(matches!(s, Err(Error::LockOutOfRange { .. })), "{v}");
    }
}

#[test]
fn m3_render_keypath_only_unspendable_refused() {
    // Spec §5a: "removing every leaf leaves a key-path-only tr()"; with an
    // unspendable internal key such a member has no spending path, and funds
    // sent to it are burned: no output route renders it.
    for text in [OWNER_HEIR_TR, "tr(NUMS,{pk(@0),pk(@1)})"] {
        let t = tpl(text);
        let e = Evaluator::new(&t.descriptor, H, rows(&["off off"])).unwrap();
        let m = e.member(0, 1).unwrap();
        assert!(matches!(
            &m.tree().unwrap().body,
            Body::Tr { tree: None, .. }
        ));
        let want = |r: Result<(), Error>| {
            assert!(
                matches!(r, Err(Error::UnspendableKeyPathOnly { epoch: 0, slot: 1 })),
                "{text}: {r:?}"
            )
        };
        want(render_member(&t.descriptor, &m, NET).map(|_| ()));
        want(bip388_policy(&t.descriptor, &m, NET, &seated_all(&t)).map(|_| ()));
        want(member_md1(&t.descriptor, &m).map(|_| ()));
    }
    // A key path with a real key stays spendable and renders.
    let t = tpl("tr(@0,{pk(@1),pk(@2)})");
    let e = Evaluator::new(&t.descriptor, H, rows(&["off off"])).unwrap();
    assert!(render_member(&t.descriptor, &e.member(0, 1).unwrap(), NET).is_ok());
}

// ---- m1, n2: epoch arithmetic ---------------------------------------------

#[test]
fn m3_eval_zero_delta_refused() {
    // A zero delta is an error, never a division by zero.
    let t = tpl(OWNER_HEIR);
    for axis in [
        EpochAxis {
            delta_height: Some(0),
            ..H
        },
        EpochAxis {
            delta_time: Some(0),
            anchor_time: Some(1_800_000_000),
            ..H
        },
    ] {
        assert!(
            matches!(
                Evaluator::new(&t.descriptor, axis, vec![]),
                Err(Error::DeltaZero(_))
            ),
            "{axis:?}"
        );
    }
}

#[test]
fn m3_eval_deadline_checked() {
    // `D_k(e)` in checked 64-bit arithmetic: an e whose deadline does not fit
    // gives no deadline, never a wrapped one or an overflow panic.
    let e = ev_ok(OWNER_HEIR, H, &[]);
    assert_eq!(e.deadline(AbsKind::Height, 0), Some(1_260_000));
    assert_eq!(e.deadline(AbsKind::Height, 1 << 62), None);
    assert_eq!(e.deadline(AbsKind::Height, u64::MAX), None);
    assert_eq!(e.deadline(AbsKind::Height, i64::MAX as u64), None);
    assert!(!e.epoch_exists(u64::MAX));
}

// ---- m2, n4: the lexer ----------------------------------------------------

#[test]
fn m3_lexer_placeholder_range_refused() {
    // Spec §3: a stored placeholder is "`@i` (0 … 31, since m ≤ 32)"; a
    // typed @j outside that range is refused, never a panic.
    for text in [
        "wsh(pk(@32))",
        "wsh(pk(@2147483648))",
        "wsh(pk(@4294967295))",
        "wsh(pk(@99999999999999999999))",
    ] {
        assert!(
            matches!(
                parse_template(text, Keys::Synthetic, NET),
                Err(Error::PlaceholderSyntax(_))
            ),
            "{text}"
        );
    }
    assert!(parse_template("wsh(pk(@31))", Keys::Synthetic, NET).is_ok());
}

#[test]
fn m3_lexer_duplicate_given_keys_refused() {
    // BIP 388 requires distinct keys; md-codec would merge two typed @j with
    // one key into one placeholder.
    let k0 = synthetic_key(0, NET).unwrap();
    let mut keys = BTreeMap::new();
    keys.insert(0, k0.clone());
    keys.insert(1, k0.clone());
    assert!(matches!(
        parse_template(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))",
            Keys::Given(&keys),
            NET
        ),
        Err(Error::DuplicateKey { .. })
    ));
    // The same public key under another origin is the same key.
    let x = account_xpub(0);
    keys.insert(1, format!("[00000000/84'/1'/0']{x}"));
    assert!(matches!(
        parse_template(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))",
            Keys::Given(&keys),
            NET
        ),
        Err(Error::DuplicateKey { .. })
    ));
    keys.insert(1, synthetic_key(1, NET).unwrap());
    assert!(
        parse_template(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(144))))",
            Keys::Given(&keys),
            NET
        )
        .is_ok()
    );
}

// ---- n3: operation text ---------------------------------------------------

#[test]
fn m3_eval_op_text_canonical() {
    for bad in [
        "shift:007",
        "shift:+007",
        "shift:-01",
        "to-deadline:+0",
        "to-deadline:-0",
        "add-deadline-height:00",
        "set-wait:+5",
        "set-wait:05",
        "scale:+",
        "shift:",
    ] {
        assert!(
            matches!(Op::from_str(bad), Err(Error::RowSyntax(_))),
            "{bad}"
        );
    }
    for (good, op) in [
        ("shift:7", Op::Shift(7)),
        ("shift:+7", Op::Shift(7)),
        ("shift:-7", Op::Shift(-7)),
        ("to-deadline:0", Op::ToDeadline(0)),
        ("set-wait:5", Op::SetWait(5)),
        ("add-deadline-height:+1", Op::AddDeadlineHeight(1)),
    ] {
        assert_eq!(Op::from_str(good).unwrap(), op, "{good}");
        // Display round-trips.
        assert_eq!(Op::from_str(&op.to_string()).unwrap(), op);
    }
    assert!(Row::from_str("keep shift:+01").is_err());
}

// ---- n1: andor removal types its Y or refuses -----------------------------

fn andor_of(n: &mut Node) -> Option<&mut Node> {
    if n.tag == Tag::AndOr {
        return Some(n);
    }
    match &mut n.body {
        Body::Children(c) | Body::Variable { children: c, .. } => c.iter_mut().find_map(andor_of),
        _ => None,
    }
}

fn wrap_y(t: &md_codec::Descriptor, depth: usize) -> md_codec::Descriptor {
    let mut d = t.clone();
    let a = andor_of(&mut d.tree).unwrap();
    let Body::Children(c) = &mut a.body else {
        panic!()
    };
    for _ in 0..depth {
        let y = c[1].clone();
        c[1] = Node {
            tag: Tag::Check,
            body: Body::Children(vec![y]),
        };
    }
    d
}

#[test]
fn m3_eval_removal_typing_error_propagates() {
    let t = tpl("wsh(andor(pk(@0),pk(@1),and_v(v:pk(@2),after(1260000))))");
    let plain = Evaluator::new(&t.descriptor, H, rows(&["keep off"]))
        .unwrap()
        .member(0, 1)
        .unwrap();
    assert_eq!(plain.script, "wsh(and_n(pk(@0),pk(@1)))");
    // The legacy md1 wire shape Check(PkK) (pre-v0.30 md-cli cards, which
    // md-codec's decoder accepts as the same c:pk_k) reads as pk(), so the
    // pair keeps its andor form.
    let legacy = wrap_y(&t.descriptor, 1);
    let m = Evaluator::new(&legacy, H, rows(&["keep off"]))
        .unwrap()
        .member(0, 1)
        .unwrap();
    assert_eq!(m.script, plain.script);
    // A Y that does not type (c: over a B fragment) is refused, never
    // silently given the and_v form.
    let broken = wrap_y(&t.descriptor, 2);
    assert!(matches!(
        Evaluator::new(&broken, H, rows(&["keep off"])),
        Err(Error::Typing(_))
    ));
}

// ---- m5: the corpus says what it checked ----------------------------------

fn members_of(v: &serde_json::Value, out: &mut Vec<serde_json::Value>) {
    match v {
        serde_json::Value::Object(o) => {
            if o.contains_key("script") && o.contains_key("chain") {
                out.push(v.clone());
            }
            o.values().for_each(|x| members_of(x, out));
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| members_of(x, out)),
        _ => {}
    }
}

#[test]
fn m3_corpus_member_fields_unambiguous() {
    let (_, files) = mr_codec::corpus::generate().unwrap();
    let mut members = Vec::new();
    for f in files.iter().filter(|f| f.name.starts_with("m3_")) {
        let v: serde_json::Value = serde_json::from_str(&f.contents).unwrap();
        members_of(&v, &mut members);
    }
    assert!(members.len() > 100, "{}", members.len());
    let mut out_of_range = 0;
    for m in &members {
        assert!(m.get("valid").is_none(), "{m}");
        let in_range = m["locks_in_range"].as_bool().expect("locks_in_range");
        assert_eq!(m["row_check"], "deferred-M9", "{m}");
        if !in_range {
            out_of_range += 1;
            if let Some(r) = m.get("render") {
                assert!(r["refusal"].is_string(), "{m}");
            }
        }
    }
    assert!(out_of_range > 0);
}

// ---- M3 review r2 (design/agent-reports/whole-diff-mr-M3-r2.md) ----------

/// The card without its Fingerprints TLV (`create --no-fingerprints`).
fn no_fingerprints(t: &mr_codec::template::Template) -> md_codec::Descriptor {
    let mut d = t.descriptor.clone();
    d.tlv.fingerprints = None;
    d
}

#[test]
fn m3_render_policy_no_fingerprint_card() {
    // r2 I-1: Ledger (register_wallet.c: `key_info.has_key_origin` and the
    // master fingerprint) and BitBox02 (is_our_key: root fingerprint) need
    // each of their keys' origin fingerprint. A card without one gives no
    // registrable policy unless the seat's master fingerprint is supplied.
    let t = tpl(OWNER_HEIR);
    let d = no_fingerprints(&t);
    let e = Evaluator::new(&d, H, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    // Seated xpubs without fingerprints (errata E34): carried with no
    // origin (so no signer counts them as its own), not card-only, and
    // counting toward nothing: not registrable, both named.
    let p = bip388_policy(&d, &m, NET, &seated_all(&t)).unwrap();
    assert!(!p.registrable());
    assert!(p.card_only().is_empty());
    for key in p.display_only().1 {
        assert!(!key.contains('['), "{key}");
    }
    assert!(p.seats().iter().all(|s| s.given && !s.counts));
    assert!(matches!(
        p.for_registration(),
        Err(Error::NotRegistrable { card_only, no_origin, dropped, .. })
            if card_only.is_empty() && no_origin == vec![0, 1] && dropped.is_empty()
    ));
    // RB (`e69c7f1`, r43 M-3): the refusal names each such seat in the
    // note's words, "seat <i>: plate k carries no master fingerprint: …",
    // and the note carries the same lines.
    let plated: Vec<Option<Seat>> = seated_all(&t)
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            s.map(|s| Seat {
                plate: Some(i + 4),
                ..s
            })
        })
        .collect();
    let p = bip388_policy(&d, &m, NET, &plated).unwrap();
    let lines = vec![no_fp_line(0, 4), no_fp_line(1, 5)];
    assert_eq!(p.registration_note(), lines);
    assert_eq!(
        p.for_registration().unwrap_err().to_string(),
        not_registrable_text(&lines)
    );
    // No seat at all on a card with no fingerprints: card-only keys carried
    // with no origin.
    let p = bip388_policy(&d, &m, NET, &[]).unwrap();
    assert_eq!(p.card_only(), vec![0, 1]);
    for key in p.display_only().1 {
        assert!(!key.contains('['), "{key}");
    }
    // One seat with its master fingerprint: it counts, so the policy is
    // registrable; the other (no fingerprint anywhere) is carried with no
    // origin and does not by itself make the policy unregistrable.
    let i0 = t.typed_to_stored[&0] as usize;
    let mut one = seated_all(&t);
    one[i0] = Some(Seat {
        xpub: account_xpub(0),
        master_fingerprint: Some(master_fp(0)),
        disputed: false,
        plate: None,
    });
    let p = bip388_policy(&d, &m, NET, &one).unwrap();
    assert!(p.registrable());
    let counted: Vec<u8> = p
        .seats()
        .iter()
        .filter(|s| s.counts)
        .map(|s| s.card)
        .collect();
    assert_eq!(counted, vec![i0 as u8]);
    // With each seat's master fingerprint: registrable, and every key string
    // is exactly the seed's `[fp/Pr'/coin'/j']xpub`.
    let mut seated = vec![None; 2];
    for (j, i) in &t.typed_to_stored {
        seated[*i as usize] = Some(Seat {
            xpub: account_xpub(*j),
            master_fingerprint: Some(master_fp(*j)),
            disputed: false,
            plate: None,
        });
    }
    let p = bip388_policy(&d, &m, NET, &seated).unwrap();
    assert!(p.registrable(), "{:?}", p.card_only());
    let (_, keys) = p.for_registration().unwrap();
    let stored_to_typed: BTreeMap<u8, u32> =
        t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
    for (k, key) in p.map().iter().zip(keys) {
        let PolicyKey::Card(i) = k else { continue };
        assert_eq!(key, &synthetic_key(stored_to_typed[i], NET).unwrap());
    }
    // On a card that has fingerprints, a supplied one must match it.
    let i0 = t.typed_to_stored[&0] as usize;
    let mut wrong = seated.clone();
    wrong[i0] = Some(Seat {
        xpub: account_xpub(0),
        master_fingerprint: Some(master_fp(1)),
        disputed: false,
        plate: None,
    });
    let em = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let mf = em.member(0, 0).unwrap();
    assert!(matches!(
        bip388_policy(&t.descriptor, &mf, NET, &wrong),
        Err(Error::SeatedXpubMismatch { key, .. }) if key as usize == i0
    ));
    let p = bip388_policy(&t.descriptor, &mf, NET, &seated).unwrap();
    assert!(p.registrable());
    // A wrong master fingerprint on a fingerprint-less card is caught at
    // depth 1, where it is the xpub's parent fingerprint.
    let mut d1 = no_fingerprints(&t);
    d1.tlv.origin_path_overrides = Some(vec![(
        i0 as u8,
        OriginPath {
            components: vec![hard(5)],
        },
    )]);
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let master = bitcoin::bip32::Xpriv::new_master(bitcoin::Network::Testnet, &[1u8; 32]).unwrap();
    let x1 = Xpub::from_priv(
        &secp,
        &master
            .derive_priv(&secp, &[ChildNumber::Hardened { index: 5 }])
            .unwrap(),
    );
    let pubkeys = d1.tlv.pubkeys.as_mut().unwrap();
    let entry = pubkeys.iter_mut().find(|(k, _)| *k as usize == i0).unwrap();
    entry.1[..32].copy_from_slice(x1.chain_code.as_bytes());
    entry.1[32..].copy_from_slice(&x1.public_key.serialize());
    let e1 = Evaluator::new(&d1, H, vec![]).unwrap();
    let m1 = e1.member(0, 0).unwrap();
    let mut s1 = seated.clone();
    s1[i0] = Some(Seat {
        xpub: x1,
        master_fingerprint: Some(master.fingerprint(&secp)),
        disputed: false,
        plate: None,
    });
    let p = bip388_policy(&d1, &m1, NET, &s1).unwrap();
    assert!(p.registrable());
    assert!(
        p.for_registration()
            .unwrap()
            .1
            .contains(&format!("[{}/5']{x1}", master.fingerprint(&secp)))
    );
    s1[i0] = Some(Seat {
        xpub: x1,
        master_fingerprint: Some(master_fp(1)),
        disputed: false,
        plate: None,
    });
    assert!(matches!(
        bip388_policy(&d1, &m1, NET, &s1),
        Err(Error::SeatedXpubMismatch { .. })
    ));
}

/// Spec §7 `member` L7761 (r43 M-3): a carried seat seeded or plated with no
/// known master fingerprint, in the note's and the refusal's words.
fn no_fp_line(i: u8, k: usize) -> String {
    format!(
        "seat {i}: plate {k} carries no master fingerprint: a signer holding it cannot register this policy; give its seed"
    )
}

/// Spec §7 `member` (r43 M-3): the card-only seats, in the note's words.
fn card_only_line(seats: &str) -> String {
    if seats.contains(',') {
        format!(
            "seats {seats} come from the card: a signer holding one of them cannot register this policy; give its seed or plate"
        )
    } else {
        format!(
            "seat {seats} comes from the card: a signer holding it cannot register this policy; give its seed or plate"
        )
    }
}

/// The refusal of a policy no carried seat makes registrable: its reason,
/// then the note's lines (spec §7 `member`: "in the note's words above").
fn not_registrable_text(lines: &[String]) -> String {
    format!(
        "this policy cannot be registered on a signer: no seat it carries comes from a seed or plate with a known master fingerprint; {}",
        lines.join("; ")
    )
}

/// Spec §7 `member` L7722 (r43 I-1, r44 N-3): the disputed text.
fn disputed_line(s: u8) -> String {
    format!("seat {s} is fingerprint-disputed: the policy is offered for display only")
}

#[test]
fn m3_render_policy_disputed_text() {
    // Spec §7 `member` L7722: a fingerprint-disputed seat the member uses
    // makes the **whole** policy display-only (r44 N-3), even beside a seat
    // that counts: "seat s is fingerprint-disputed: the policy is offered for
    // display only".
    let t = tpl(OWNER_HEIR);
    let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    let i0 = t.typed_to_stored[&0];
    let mut seated = seated_all(&t);
    seated[usize::from(i0)] = seated[usize::from(i0)].map(|s| Seat {
        disputed: true,
        ..s
    });
    let p = bip388_policy(&t.descriptor, &m, NET, &seated).unwrap();
    assert!(!p.registrable());
    assert!(p.seats().iter().any(|s| s.counts), "the other seat counts");
    assert_eq!(
        p.for_registration().unwrap_err().to_string(),
        disputed_line(i0)
    );
    // Two disputed seats: one sentence each, in seat order.
    let both: Vec<Option<Seat>> = seated_all(&t)
        .into_iter()
        .map(|s| {
            s.map(|s| Seat {
                disputed: true,
                ..s
            })
        })
        .collect();
    let p = bip388_policy(&t.descriptor, &m, NET, &both).unwrap();
    assert_eq!(
        p.for_registration().unwrap_err().to_string(),
        format!("{}; {}", disputed_line(0), disputed_line(1))
    );
}

#[test]
fn m3_render_policy_no_fp_seat_text() {
    // Spec §7 `member` L7761 (r43 M-3): each carried seat seeded or plated
    // with no known master fingerprint is named "seat <i>: plate k carries
    // no master fingerprint: a signer holding it cannot register this
    // policy; give its seed", in the registration note and in the refusal,
    // which also names the card-only and dropped seats in the note's words.
    let t = tpl("wsh(multi(2,@0,@1,@2))");
    let d = no_fingerprints(&t);
    let e = Evaluator::new(&d, NONE, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    // Seat 0 plated (plate 2) with no fingerprint, seat 1 plated (plate 7)
    // with its master fingerprint, seat 2 card-only: registrable (seat 1
    // counts), and the note names seat 0 and the card-only seat 2.
    let stored_to_typed: BTreeMap<u8, u32> =
        t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
    let mut seated: Vec<Option<Seat>> = vec![None; 3];
    seated[0] = Some(Seat {
        plate: Some(2),
        ..seat(account_xpub(stored_to_typed[&0]))
    });
    seated[1] = Some(Seat {
        plate: Some(7),
        master_fingerprint: Some(master_fp(stored_to_typed[&1])),
        ..seat(account_xpub(stored_to_typed[&1]))
    });
    let p = bip388_policy(&d, &m, NET, &seated).unwrap();
    assert!(p.registrable());
    assert_eq!(
        p.registration_note(),
        vec![card_only_line("2"), no_fp_line(0, 2)]
    );
    // Without seat 1's fingerprint no carried seat counts: refused, naming
    // the card-only seat and both plated seats.
    seated[1] = seated[1].map(|s| Seat {
        master_fingerprint: None,
        ..s
    });
    let p = bip388_policy(&d, &m, NET, &seated).unwrap();
    let lines = vec![card_only_line("2"), no_fp_line(0, 2), no_fp_line(1, 7)];
    assert_eq!(p.registration_note(), lines);
    assert_eq!(
        p.for_registration().unwrap_err().to_string(),
        not_registrable_text(&lines)
    );
    // Every seat card-only: one card-only line naming them all.
    let p = bip388_policy(&d, &m, NET, &[]).unwrap();
    let lines = vec![card_only_line("0, 1, 2")];
    assert_eq!(
        p.for_registration().unwrap_err().to_string(),
        not_registrable_text(&lines)
    );
}

#[test]
fn m3_render_policy_registration_accessor() {
    // r2 m-1: the policy text and keys are reachable for a signer only
    // through `for_registration`, which refuses a non-registrable policy;
    // `display_only` shows it for inspection.
    let t = tpl(OWNER_HEIR);
    let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    let ok = bip388_policy(&t.descriptor, &m, NET, &seated_all(&t)).unwrap();
    assert_eq!(ok.for_registration().unwrap(), ok.display_only());
    let not = bip388_policy(&t.descriptor, &m, NET, &[]).unwrap();
    assert!(matches!(
        not.for_registration(),
        Err(Error::NotRegistrable { .. })
    ));
    assert_eq!(not.display_only().0, ok.display_only().0);
    // Refused only when no carried seat is seeded or plated (RA, `5a12acd`):
    // one seat suffices, and the accessor then gives the policy with the
    // other seat card-only.
    let mut one = seated_all(&t);
    one[t.typed_to_stored[&1] as usize] = None;
    let p = bip388_policy(&t.descriptor, &m, NET, &one).unwrap();
    assert_eq!(p.for_registration().unwrap(), p.display_only());
    // A disputed seat keeps its refusal ahead of that rule (E29 §3).
    let mut disputed = seated_all(&t);
    let i0 = t.typed_to_stored[&0] as usize;
    disputed[i0] = Some(Seat {
        xpub: account_xpub(0),
        master_fingerprint: None,
        disputed: true,
        plate: None,
    });
    let p = bip388_policy(&t.descriptor, &m, NET, &disputed).unwrap();
    assert!(matches!(
        p.for_registration(),
        Err(Error::NotRegistrableFingerprint { .. })
    ));
    // RB (`e69c7f1`, r43 I-1, r44 N-3): the whole policy, in the spec's words.
    assert_eq!(
        p.for_registration().unwrap_err().to_string(),
        disputed_line(i0 as u8)
    );
    // The refusal names the card-only seats in the note's words (r43 M-3).
    assert_eq!(
        not.for_registration().unwrap_err().to_string(),
        not_registrable_text(&[card_only_line("0, 1")])
    );
    // The corpus writes keys only for registrable policies; any other is a
    // refusal with its display-only form labelled as such.
    let (_, files) = mr_codec::corpus::generate().unwrap();
    let mut policies = 0;
    for f in files.iter().filter(|f| f.name.starts_with("m3_")) {
        let v: serde_json::Value = serde_json::from_str(&f.contents).unwrap();
        let mut ms = Vec::new();
        members_of(&v, &mut ms);
        for m in ms {
            let Some(p) = m.get("policy") else { continue };
            if p.get("keys").is_some() {
                assert_eq!(p["registrable"], true, "{p}");
                policies += 1;
            } else if p.get("display_only").is_some() {
                assert_eq!(p["registrable"], false, "{p}");
                assert!(p["refusal"].is_string());
            }
        }
    }
    assert!(policies > 0);
}

#[test]
fn m3_render_policy_seated_empty_origin_master_form() {
    // r2 m-2: a key whose origin is empty is the master itself (BIP 32:
    // depth 0, child 0, parent fingerprint 0x00000000); a seated xpub there
    // must be in that form.
    let t = tpl("wsh(multi(2,@0,@1))");
    let mut d = t.descriptor.clone();
    d.path_decl.paths =
        md_codec::origin_path::PathDeclPaths::Shared(OriginPath { components: vec![] });
    let e = Evaluator::new(&d, NONE, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    // The account xpub (depth 3) is refused at an empty origin.
    assert!(matches!(
        bip388_policy(&d, &m, NET, &seated_all(&t)),
        Err(Error::SeatedXpubMismatch { .. })
    ));
    let master_form = |j: u32| Xpub {
        depth: 0,
        parent_fingerprint: Fingerprint::default(),
        child_number: ChildNumber::Normal { index: 0 },
        ..account_xpub(j)
    };
    let mut seated = vec![None; 2];
    for (j, i) in &t.typed_to_stored {
        seated[*i as usize] = Some(seat(master_form(*j)));
    }
    let p = bip388_policy(&d, &m, NET, &seated).unwrap();
    assert!(p.registrable());
    for key in p.for_registration().unwrap().1 {
        assert!(key.contains("]tpub"), "{key}");
        assert!(!key.contains('/'), "{key}");
    }
    // Any single non-master field is refused.
    let i0 = t.typed_to_stored[&0] as usize;
    for bad in [
        Xpub {
            depth: 1,
            ..master_form(0)
        },
        Xpub {
            child_number: ChildNumber::Normal { index: 1 },
            ..master_form(0)
        },
        Xpub {
            parent_fingerprint: Fingerprint::from([1, 2, 3, 4]),
            ..master_form(0)
        },
    ] {
        let mut s = seated.clone();
        s[i0] = Some(seat(bad));
        assert!(
            matches!(
                bip388_policy(&d, &m, NET, &s),
                Err(Error::SeatedXpubMismatch { .. })
            ),
            "{bad:?}"
        );
    }
}

#[test]
fn m3_render_policy_seated_dropped_key_validated() {
    // r2 m-3: every seated entry is checked against its card key, including
    // a key the member drops.
    let t = tpl(OWNER_HEIR);
    let e = Evaluator::new(&t.descriptor, H, rows(&["off keep"])).unwrap();
    let m = e.member(0, 1).unwrap();
    let i0 = t.typed_to_stored[&0];
    let p = bip388_policy(&t.descriptor, &m, NET, &seated_all(&t)).unwrap();
    assert!(
        !p.map().contains(&PolicyKey::Card(i0)),
        "card @{i0} dropped"
    );
    let mut seated = seated_all(&t);
    seated[i0 as usize] = Some(seat(account_xpub(1)));
    assert!(matches!(
        bip388_policy(&t.descriptor, &m, NET, &seated),
        Err(Error::SeatedXpubMismatch { key, .. }) if key == i0
    ));
    seated[i0 as usize] = Some(Seat {
        xpub: account_xpub(0),
        master_fingerprint: Some(master_fp(1)),
        disputed: false,
        plate: None,
    });
    assert!(matches!(
        bip388_policy(&t.descriptor, &m, NET, &seated),
        Err(Error::SeatedXpubMismatch { key, .. }) if key == i0
    ));
}

#[test]
fn m3_lexer_synthetic_key_range() {
    // r2 n-1: `synthetic_key` refuses j ≥ 32 with an error, never a panic.
    assert!(synthetic_key(31, NET).is_ok());
    for j in [32, 1 << 31, u32::MAX] {
        assert!(
            matches!(synthetic_key(j, NET), Err(Error::PlaceholderSyntax(_))),
            "{j}"
        );
    }
}

// ---- RA stage C: seats, seat checks, registrability per signing device ----

/// SHA-256 of `parts`, by the test's own crate (sha2), not the code's.
fn sha256_hex(parts: &[&[u8]]) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    for p in parts {
        h.update(p);
    }
    bitcoin::hex::DisplayHex::to_lower_hex_string(&h.finalize()[..])
}

/// `sc:` and 32 hex digits in eight groups of four.
fn grouped(hex: &str) -> String {
    let g: Vec<&str> = (0..8).map(|k| &hex[4 * k..4 * k + 4]).collect();
    format!("sc:{}", g.join("-"))
}

fn cc_key(x: &Xpub) -> ([u8; 32], [u8; 33]) {
    (x.chain_code.to_bytes(), x.public_key.serialize())
}

/// A set id for the policy's seat checks.
const ID: [u8; 8] = [0x17, 0xdf, 0x92, 0xc5, 0x26, 0x42, 0x8c, 0x7b];

/// Every card key of `t`, in stored order.
fn card_keys(t: &mr_codec::template::Template) -> Vec<([u8; 32], [u8; 33])> {
    seated_all(t)
        .iter()
        .map(|s| cc_key(&s.as_ref().unwrap().xpub))
        .collect()
}

/// Spec §7 `member` (journeys r7 R7-2): the seat check is `sc:` and 32 hex
/// digits, the key half SHA-256("mr1/sc-key" ‖ set id ‖ i ‖ cc_i ‖
/// key_i) and the wallet half SHA-256("mr1/sc-wallet" ‖ set id ‖ i ‖ n ‖
/// every seat's cc ‖ key), 8 bytes each, lower case, eight groups of four;
/// it depends on the key and chain code that fill each seat, not on how.
#[test]
fn m3_render_seat_check() {
    let t = tpl(OWNER_HEIR);
    let keys = card_keys(&t);
    let i0 = t.typed_to_stored[&0];
    let got = mr_codec::render::seat_check_over(&ID, i0, &keys);
    let (cc, key) = keys[usize::from(i0)];
    let head = [i0, 2u8];
    let mut wallet: Vec<&[u8]> = vec![b"mr1/sc-wallet", &ID, &head];
    for (c, k) in &keys {
        wallet.push(c);
        wallet.push(k);
    }
    let want = format!(
        "{}{}",
        &sha256_hex(&[b"mr1/sc-key", &ID, &[i0], &cc, &key])[..16],
        &sha256_hex(&wallet)[..16]
    );
    assert_eq!(got, grouped(&want));
    assert_eq!(got.len(), 3 + 32 + 7);
    assert!(
        got[3..]
            .chars()
            .all(|c| c == '-' || c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    // Another seat: another check.
    assert_ne!(mr_codec::render::seat_check_over(&ID, 1 - i0, &keys), got);
    // In a policy: the same seat's check whether seated or card-only, and
    // every card key has one.
    let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    let pol = |s: &[Option<Seat>]| {
        mr_codec::render::bip388_policy_in(&t.descriptor, &m, NET, s, Some(&ID)).unwrap()
    };
    let seated = pol(&seated_all(&t));
    let card = pol(&[]);
    assert_eq!(seated.seats().len(), 2);
    for (a, b) in seated.seats().iter().zip(card.seats()) {
        assert_eq!(a.card, b.card);
        assert_eq!(a.seat_check, b.seat_check);
        assert_eq!(
            (a.source, b.source),
            (
                mr_codec::render::SeatSource::Seeded,
                mr_codec::render::SeatSource::CardOnly
            )
        );
        // The xpub text differs: the card-only one is the master form.
        assert_ne!(a.key_info, b.key_info);
    }
    assert_eq!(seated.seats()[usize::from(i0)].seat_check, got);
    // Without a set id, no seat check.
    let none = bip388_policy(&t.descriptor, &m, NET, &[]).unwrap();
    assert!(none.seats().iter().all(|s| s.seat_check.is_empty()));
}

/// Spec §7 `member` (journeys r7 R7-2; replaces r37 N-4's one-key vector):
/// the three-seat card of BIP 32 test vectors 1 to 3's master keys, set id
/// `17df92c526428c7b`; the former one-key value of TV1's master,
/// `sc:d3f5-7d6c-628c-99c4-1d6c`, is not produced.
#[test]
fn m3_render_seat_check_vec_bip32_tv1() {
    let hex = |s: &str| -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    };
    let cc: [u8; 32] = hex("873dff81c02f525623fd1fe5167eac3a55a049de3d314bb42ee227ffed37d508")
        .try_into()
        .unwrap();
    let key: [u8; 33] = hex("0339a36013301597daef41fbe593a02cc513d0b55527ec2df1050e2e8ff49c85c2")
        .try_into()
        .unwrap();
    // The master of BIP 32 TV1's seed 000102…0f is this key and chain code.
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let seed: Vec<u8> = (0u8..16).collect();
    let master = bitcoin::bip32::Xpriv::new_master(bitcoin::Network::Bitcoin, &seed).unwrap();
    let mx = Xpub::from_priv(&secp, &master);
    assert_eq!(cc_key(&mx), (cc, key));
    assert!(sha256_hex(&[b"mr1/sc", &cc, &key]).starts_with("d3f57d6c628c99c41d6c"));
    // The committed vector.
    let path = format!(
        "{}/tests/vectors/m3_render_seat_check_vec_bip32_tv1.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let j: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("vector committed")).unwrap();
    assert_eq!(j["set_id"], "17df92c526428c7b");
    assert_eq!(
        j["seats"][0]["chain_code"],
        "873dff81c02f525623fd1fe5167eac3a55a049de3d314bb42ee227ffed37d508"
    );
    assert_eq!(
        j["seats"][0]["key"],
        "0339a36013301597daef41fbe593a02cc513d0b55527ec2df1050e2e8ff49c85c2"
    );
    assert_eq!(
        j["seat_checks"][0],
        "sc:fe28-2294-e1d5-c4f0-146d-9d55-9651-902f"
    );
    for v in j["seat_checks"].as_array().unwrap() {
        assert_ne!(v, "sc:d3f5-7d6c-628c-99c4-1d6c");
    }
}

/// Spec §7 `member` L6775: the policy is offered for registration whenever
/// at least one seat it carries comes from a seed or plate, naming the
/// card-only seats it carries.
#[test]
fn m3_render_policy_registrable_one_seeded_seat() {
    let t = tpl("wsh(multi(2,@0,@1,@2))");
    let e = Evaluator::new(&t.descriptor, NONE, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    // Seeds A and B given, C card-only.
    let ic = t.typed_to_stored[&2];
    let mut seated = seated_all(&t);
    seated[usize::from(ic)] = None;
    let p = bip388_policy(&t.descriptor, &m, NET, &seated).unwrap();
    assert!(p.registrable());
    assert_eq!(p.card_only(), vec![ic]);
    let (_, keys) = p.for_registration().unwrap();
    assert_eq!(keys.len(), 3);
    let c = &p.seats()[usize::from(ic)];
    assert_eq!(c.source, mr_codec::render::SeatSource::CardOnly);
    assert!(!c.counts && !c.given);
    // One seat alone suffices.
    let mut one = vec![None; 3];
    let ia = t.typed_to_stored[&0];
    one[usize::from(ia)] = Some(seat(account_xpub(0)));
    let p = bip388_policy(&t.descriptor, &m, NET, &one).unwrap();
    assert!(p.registrable());
    let mut co = p.card_only().to_vec();
    co.sort_unstable();
    let mut want: Vec<u8> = (0..3).filter(|i| *i != ia).collect();
    want.sort_unstable();
    assert_eq!(co, want);
    // None: refused, naming the card-only seats.
    let p = bip388_policy(&t.descriptor, &m, NET, &[]).unwrap();
    assert!(matches!(
        p.for_registration(),
        Err(Error::NotRegistrable { card_only, .. }) if card_only == vec![0, 1, 2]
    ));
}

/// Spec §7 `member` L6753: a card-only seat is carried as a foreign key:
/// the TLV's key and chain code, `--network`'s version, depth 0, parent
/// fingerprint 0, child 0; the card's origin when it has fingerprints, none
/// otherwise.
#[test]
fn m3_render_policy_card_only_foreign_key() {
    let t = tpl(OWNER_HEIR);
    let e = Evaluator::new(&t.descriptor, H, vec![]).unwrap();
    let m = e.member(0, 0).unwrap();
    let stored_to_typed: BTreeMap<u8, u32> =
        t.typed_to_stored.iter().map(|(j, i)| (*i, *j)).collect();
    let foreign = |j: u32, net: bitcoin::NetworkKind| Xpub {
        network: net,
        depth: 0,
        parent_fingerprint: Fingerprint::default(),
        child_number: ChildNumber::Normal { index: 0 },
        ..account_xpub(j)
    };
    for (net, kind, prefix) in [
        (NET, bitcoin::NetworkKind::Test, "tpub"),
        (mr_codec::Network::Main, bitcoin::NetworkKind::Main, "xpub"),
    ] {
        let p = bip388_policy(&t.descriptor, &m, net, &[]).unwrap();
        for (k, key) in p.map().iter().zip(p.display_only().1) {
            let PolicyKey::Card(i) = k else { continue };
            let j = stored_to_typed[i];
            // The card's origin: the synthetic key's `[fp/path]`.
            let origin = synthetic_key(j, NET).unwrap();
            let origin = origin.split(']').next().unwrap();
            let x = foreign(j, kind);
            assert!(x.to_string().starts_with(prefix));
            assert_eq!(key, &format!("{origin}]{x}"), "@{i}");
            assert_eq!(
                p.seats()[usize::from(*i)].key_info.as_deref(),
                Some(key.as_str())
            );
        }
    }
    // No fingerprints on the card: no origin.
    let mut d = t.descriptor.clone();
    d.tlv.fingerprints = None;
    let e = Evaluator::new(&d, H, vec![]).unwrap();
    let p = bip388_policy(&d, &e.member(0, 0).unwrap(), NET, &[]).unwrap();
    for (k, key) in p.map().iter().zip(p.display_only().1) {
        let PolicyKey::Card(i) = k else { continue };
        let x = foreign(stored_to_typed[i], bitcoin::NetworkKind::Test);
        assert_eq!(key, &x.to_string());
    }
}

/// Spec §7 `member` L6785: a seat the member drops does not count toward
/// registrability, is still checked, and is recorded as dropped; with no
/// carried seeded or plated seat the refusal names the dropped seats that
/// were.
#[test]
fn m3_render_policy_dropped_seat_not_counted() {
    let t = tpl(OWNER_HEIR);
    let e = Evaluator::new(&t.descriptor, H, rows(&["off keep"])).unwrap();
    let m = e.member(0, 1).unwrap();
    let i0 = t.typed_to_stored[&0];
    let i1 = t.typed_to_stored[&1];
    // Only the dropped seat @0 given: refused, naming it.
    let mut seated = vec![None, None];
    seated[usize::from(i0)] = Some(seat(account_xpub(0)));
    let p = bip388_policy(&t.descriptor, &m, NET, &seated).unwrap();
    assert!(!p.registrable());
    assert_eq!(p.dropped(), vec![i0]);
    let s0 = &p.seats()[usize::from(i0)];
    assert_eq!(s0.source, mr_codec::render::SeatSource::Dropped);
    assert!(s0.given && !s0.counts && s0.key_info.is_none());
    // No set id given: no seat check (journeys r7 R7-2).
    assert!(s0.seat_check.is_empty());
    assert!(matches!(
        p.for_registration(),
        Err(Error::NotRegistrable { card_only, dropped, .. })
            if card_only == vec![i1] && dropped == vec![i0]
    ));
    // Still checked: a wrong xpub for the dropped seat is refused.
    seated[usize::from(i0)] = Some(seat(account_xpub(1)));
    assert!(matches!(
        bip388_policy(&t.descriptor, &m, NET, &seated),
        Err(Error::SeatedXpubMismatch { key, .. }) if key == i0
    ));
    // With the carried seat given too: registrable.
    let p = bip388_policy(&t.descriptor, &m, NET, &seated_all(&t)).unwrap();
    assert!(p.registrable());
    assert_eq!(p.dropped(), vec![i0]);
}
