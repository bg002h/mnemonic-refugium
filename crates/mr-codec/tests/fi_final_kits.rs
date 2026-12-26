//! Fold I, the final whole-diff review's fold (lens A, WA-C1 sibling
//! sweep; `design/agent-reports/whole-diff-mr-fold-I-final-A.md`): the
//! kit builder's remaining single-evaluator tests run over every shape of
//! a K >= 2 card (spec §6 *Per shape*: "Every guardrail below runs per
//! shape, against that shape's own slot 0"). The cards are built here
//! with [`KitCard::more_shapes`]; the library API takes the shapes as
//! `create` passes them.

use mr_codec::corpus_m10a::hot_ctx;
use mr_codec::eval::{EpochAxis, Evaluator};
use mr_codec::header::ChildLength;
use mr_codec::kits::{self, KitCard, KitHot, KitShape, SeedRef};
use mr_codec::template::{Keys, parse_template};

const A: u8 = 0;
const H: u8 = 7;
const K: u8 = 10;
/// Shape 0: the owner and the heir, who waits.
const OWNER_HEIR: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(5000))))";

fn ev(text: &str, rows: &[&str]) -> Evaluator {
    let t = parse_template(text, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    let rows = rows.iter().map(|r| r.parse().unwrap()).collect();
    Evaluator::new(&t.descriptor, EpochAxis::none(), rows).unwrap()
}

fn roles(v: &[&str]) -> Vec<kits::RoleDecl> {
    v.iter().map(|r| kits::parse_role(r).unwrap()).collect()
}

/// A card over `letters` with shape 0 `e0` and later shape `e1` (its own
/// `@j` at the card seats `mapping`).
fn card<'a>(
    e0: &'a Evaluator,
    e1: Option<(&'a Evaluator, Vec<u8>)>,
    letters: &[u8],
) -> KitCard<'a> {
    let mut c = KitCard::new(e0, hot_ctx(), letters, mr_codec::Network::Testnet);
    if let Some((ev, mapping)) = e1 {
        c.more_shapes = vec![KitShape {
            k: 1,
            ev,
            mapping,
            own_wallet: None,
        }];
    }
    c
}

fn hot(seat: Option<u8>) -> KitHot {
    KitHot {
        seat,
        parent: A,
        length: ChildLength::Words24,
        index: 0,
        child_letter: K,
        parent_fingerprint: None,
        parent_passphrase: false,
    }
}

#[test]
fn fi_final_kit_other_rows_per_shape() {
    // Spec §5c L3092: at rows s >= 1 the spend-today test only prints, in the
    // heir's kit notes and at `create`; on a K >= 2 card it runs over every
    // shape's rows and the line names the shape (plan D9 (b)).
    let line = "shape 1: as of tip 900,000, this kit spends deposits at slot 1 today";
    let e0 = ev(OWNER_HEIR, &[]);
    let e1 = ev(OWNER_HEIR, &["keep open"]);
    let c = card(&e0, Some((&e1, vec![0, 1])), &[A, H]);
    let k = kits::build_kits(&c, &roles(&["alice=creator:A,H", "bob=heir:H"])).unwrap();
    assert!(k.kit("bob").unwrap().notes.iter().any(|n| n == line));
    assert!(k.prints.iter().any(|p| p == &format!("kit bob: {line}")));
    // One shape, the same row in shape 0: the bare line, as before.
    let e = ev(OWNER_HEIR, &["keep open"]);
    let c = card(&e, None, &[A, H]);
    let k = kits::build_kits(&c, &roles(&["alice=creator:A,H", "bob=heir:H"])).unwrap();
    assert!(
        k.kit("bob")
            .unwrap()
            .notes
            .iter()
            .any(|n| n == "as of tip 900,000, this kit spends deposits at slot 1 today")
    );
}

#[test]
fn fi_final_kit_hot_parent_warning_any_shape() {
    // Spec §5c L4255-L4266, §1a: "seed A is a single-sig cold key and a
    // BIP-85 root" when some slot of some shape lets the parent's seat sign
    // alone. Seed A (seat @0) is in a 2-of-2 in shape 0 and alone in shape 1.
    let warn = "seed A is a single-sig cold key and a BIP-85 root: the `mr1` specification (§1a) advises against it";
    let e0 = ev("wsh(multi(2,@0,@1))", &[]);
    let e1 = ev(OWNER_HEIR, &[]);
    let r = roles(&["alice=creator:A,H"]);
    let mut c = card(&e0, Some((&e1, vec![0, 1])), &[A, H]);
    c.hot = Some(hot(None));
    let k = kits::build_kits(&c, &r).unwrap();
    assert!(k.warnings.iter().any(|w| w == warn), "{:?}", k.warnings);
    // Without the second shape: no such path, no warning.
    let mut c = card(&e0, None, &[A, H]);
    c.hot = Some(hot(None));
    let k = kits::build_kits(&c, &r).unwrap();
    assert!(!k.warnings.iter().any(|w| w == warn), "{:?}", k.warnings);
}

#[test]
fn fi_final_kit_no_cold_owner_key_any_shape() {
    // Spec §5c L4310: per row with the hot path on, the owner-cold path's
    // opening. The hot seat @2 is in shape 1 only, whose owner-cold branch
    // waits 5,000 blocks; the line names the shape.
    let line = "shape 1: at slot 0 your cold path opens 5,000 blocks (31 to 39 days) after each deposit: if the hot device is lost, deposits there younger than that can only be raced for";
    let e0 = ev(OWNER_HEIR, &[]);
    let e1 = ev(
        "wsh(or_i(and_v(v:pk(@0),older(5000)),or_i(and_v(v:pkh(@1),older(9000)),pk(@2))))",
        &[],
    );
    let mut c = card(&e0, Some((&e1, vec![0, 1, 2])), &[A, H, K]);
    c.hot = Some(hot(Some(2)));
    let k = kits::build_kits(&c, &roles(&["alice=creator:A,H", "bob=heir:H"])).unwrap();
    assert!(k.warnings.iter().any(|w| w == line), "{:?}", k.warnings);
}

#[test]
fn fi_final_kit_survivable_every_shape() {
    // Spec §5c L3312: the loss of a kit's copy of a seed is survivable only
    // when a signer path of the other seeds exists; every shape is a
    // complete wallet set (spec §3 *Shapes*), so in each of them. Shape 0
    // keeps the heir's path without seed A; shape 1 (`pk(@0)` alone) keeps
    // none.
    let e0 = ev(OWNER_HEIR, &[]);
    let r = roles(&["alice=creator:A,H", "bob=heir:H"]);
    let mut c = card(&e0, None, &[A, H]);
    for s in &mut c.seats {
        s.keyed = true;
    }
    let k = kits::build_kits(&c, &r).unwrap();
    let lost = SeedRef::letter(A);
    assert!(k.survivable(&c, "alice", lost).unwrap());
    let e1 = ev("wsh(pk(@0))", &[]);
    let mut c2 = card(&e0, Some((&e1, vec![0])), &[A, H]);
    for s in &mut c2.seats {
        s.keyed = true;
    }
    assert!(!k.survivable(&c2, "alice", lost).unwrap());
}

#[test]
fn shared_letters_excludes_either_position_of_the_hot_child() {
    let policy = ev(OWNER_HEIR, &[]);
    let mut c = KitCard::new(&policy, hot_ctx(), &[K, K], mr_codec::Network::Testnet);
    c.seats[0].fingerprint = Some([1; 4].into());
    c.seats[1].fingerprint = Some([2; 4].into());
    assert!(c.shared_letters().contains(&K));
    for seat in [0, 1] {
        c.hot = Some(hot(Some(seat)));
        assert!(c.shared_letters().is_empty());
    }
}
