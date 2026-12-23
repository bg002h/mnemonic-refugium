//! M13b's library rows (spec §7 `upgrade`, §5c): the (0, 0) equality proof
//! refusing a mismatch, and the kit builder's `upgrade`-mode rerun of the
//! `hot` heir test.

use md_codec::Descriptor;
use mr_codec::Network;
use mr_codec::card::Card;
use mr_codec::corpus_m6 as c6;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{Header, SeatMap, SlotTable};
use mr_codec::rows::Preset;
use mr_codec::{Error, upgrade};

const T: Network = Network::Testnet;

/// `template` keyless at a BIP 48 account per seat.
fn md1(template: &str) -> Descriptor {
    let d = c6::raw_keyless(template);
    let n = d.n;
    c6::with_decl(&d, c6::bip48_paths(n))
}

/// The card `upgrade` would write for `d`: a height delta of 65,536 (the
/// template's `after()` anchors it), preset none, flag clear.
fn card(d: &Descriptor) -> Card {
    let units = mr_codec::walk::unit_walk(d).unwrap().units.len() as u8;
    let h = Header {
        axis: EpochAxis {
            delta_height: Some(65_536),
            ..EpochAxis::none()
        },
        horizon: None,
        units,
        slots: 1,
        table: SlotTable::Preset(Preset::None.id()),
        own_wallet: None,
        seat_map: SeatMap::from_letters((0..d.n).collect()),
        bundle: None,
        path_convention: false,
        rounds: None,
        more_shapes: Vec::new(),
        room: 0,
        link: None,
        shape0_mapping: None,
    };
    let s = mr_codec::chunked::encode_card_strings(&h, d, T).unwrap();
    mr_codec::chunked::decode_strings(&s, T).unwrap()
}

#[test]
fn m13b_upgrade_00_mismatch_refused() {
    // Spec §7 `upgrade`: an md1 "whose member (0, 0) does not decode to the
    // same descriptor" is refused, naming what differs.
    let a = md1("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))");
    let c = card(&a);
    let zz = upgrade::check_00(&a, &c, false).unwrap();
    assert_eq!(zz.md1_policy_id, zz.card_policy_id);
    // Another tree.
    let b = md1("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260001))))");
    let e = upgrade::check_00(&b, &c, false).unwrap_err();
    assert_eq!(e, Error::Upgrade00Mismatch("its script tree".into()));
    assert!(
        e.to_string().starts_with(
            "member (0, 0) of the new card does not decode to the md1 card's descriptor: its script tree differs; `upgrade` works only when it is unambiguous"
        ),
        "{e}"
    );
    // Other origin paths: the same tree, template id and keys elsewhere.
    let mut p = a.clone();
    p.path_decl = c6::with_decl(&a, {
        let mut d = c6::bip48_paths(2);
        if let md_codec::PathDeclPaths::Divergent(v) = &mut d.paths {
            v[1].components[2].value = 7;
        }
        d
    })
    .path_decl;
    assert_eq!(
        upgrade::check_00(&p, &c, false).unwrap_err(),
        Error::Upgrade00Mismatch("its origin paths".into())
    );
    // A policy id that differs when no fingerprint was added.
    let mut f = a.clone();
    f.tlv.fingerprints = Some(vec![(0, [1, 2, 3, 4]), (1, [5, 6, 7, 8])]);
    assert_eq!(
        upgrade::check_00(&f, &c, false).unwrap_err(),
        Error::Upgrade00Mismatch("its policy id".into())
    );
}

/// The `upgrade` form of a kit case: the verb, a height delta of 65,536
/// and the tip, with `--heir-holds-hot-path` as given.
fn up_case(template: &str, roles: &[&str], tip: i64, flag: bool) -> mr_codec::corpus_m10a::KitCase {
    let mut c =
        mr_codec::corpus_m10a::KitCase::new(template, "A,K,H", roles).hot(Some(1), "A", 0, "K");
    c.verb = "upgrade".into();
    c.tip_height = tip;
    c.delta_height = Some(65_536);
    c.heir_holds_hot_path = flag;
    c
}

#[test]
fn m13b_upgrade_heir_holds_hot_path_epoch0() {
    // Spec §5c L5325 (r39 I-1): `upgrade` runs the `hot` rerun at epoch 0
    // too, where the test without `hot` passes. The hot branch
    // `after(1240000)` is past the tip at epoch 0; bob's own branch opens
    // 50,000 blocks after it; at the first receivable epoch (1) neither
    // opens within the threshold, so only epoch 0 decides.
    let t = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1240000)),and_v(v:pk(@2),after(1300000))}})";
    let roles = ["alice=creator:A", "bob=heir:H,hot"];
    // `create` tests the first receivable epoch alone and admits the role.
    let mut create = up_case(t, &roles, 1_250_000, false);
    create.verb = "create".into();
    assert!(create.run().is_ok(), "{:?}", create.run());
    // `upgrade` refuses without the flag, naming bob …
    assert!(
        matches!(
            up_case(t, &roles, 1_250_000, false).run(),
            Err(Error::HeirHotPath { ref name }) if name == "bob"
        ),
        "{:?}",
        up_case(t, &roles, 1_250_000, false).run()
    );
    // … and the flag admits him.
    let k = up_case(t, &roles, 1_250_000, true).run().unwrap();
    assert_eq!(k.admitted, Some(vec!["bob".to_owned()]));
    assert!(
        !k.warnings.iter().any(|w| w.contains("is not needed here")),
        "{:?}",
        k.warnings
    );
}

#[test]
fn m13b_upgrade_heir_holds_hot_path_first_epoch() {
    // Spec §5c L5519 (r39 I-1, the r21 I3 upgrade vector): past
    // `after(1260000)` at tip 1,270,000 the first receivable epoch is 1;
    // at epoch 0 bob's H fires the test without `hot`, which only warns,
    // and no rerun decides there; at epoch 1 the rerun fires through
    // `pk(@1)`: refused without the flag, admitted with it.
    let t = mr_codec::corpus_m10a::KIT_R21I3;
    let roles = ["alice=creator:A", "bob=heir:H,hot"];
    let warn = "heir bob: the heir's kit spends the funds at (0, 0) today: sweep them, §6";
    let e = up_case(t, &roles, 1_270_000, false).run().unwrap_err();
    assert!(
        matches!(e, Error::HeirHotPath { ref name } if name == "bob"),
        "{e:?}"
    );
    let k = up_case(t, &roles, 1_270_000, true).run().unwrap();
    assert_eq!(k.admitted, Some(vec!["bob".to_owned()]));
    assert!(k.warnings.iter().any(|w| w == warn), "{:?}", k.warnings);
    // Without `hot` bob is not rerun: the epoch-0 warning alone.
    let k = up_case(t, &["alice=creator:A", "bob=heir:H"], 1_270_000, false)
        .run()
        .unwrap();
    assert!(k.warnings.iter().any(|w| w == warn), "{:?}", k.warnings);
    // The rerun at epoch 0 alone (where the test without `hot` fires)
    // never refuses: a template whose hot branch opens only at epoch 0
    // (and bob's with it) leaves upgrade to the warning.
    let only0 = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1260000)),and_v(v:pk(@2),after(1260000))}})";
    let k = up_case(only0, &roles, 1_270_000, false).run().unwrap();
    assert!(k.warnings.iter().any(|w| w == warn), "{:?}", k.warnings);
}
