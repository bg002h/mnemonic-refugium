//! `api::input_weights` (API §3.13): the weight of an input that spends from
//! a member, per spending path. No key and no seed is read.
//!
//! Hand weights (WU), the largest a standard signature gives: the 41
//! non-witness bytes are 164; a Schnorr signature is 65 bytes with a sighash
//! byte (BIP 341), 66 with its length; an ECDSA signature 72 with its sighash
//! byte (low S), 73 with its length; a control block is 33 bytes and 32 per
//! sibling step (BIP 341), and its length byte.
//!
//! - `tr()` key path: count 1 + 66 = 67: 231.
//! - Leaf `and_v(v:pk(K),after(1260000))`: script 33 + 1 + 4 + 1 = 39; count
//!   1 + 66 + 40 + control block 34 = 141: 305.
//! - The same leaf with the lock opened, `after(1)`: the push is 1 byte, not
//!   4: 302.
//! - `multi_a(2,…3)` under NUMS: script 3 · 34 + 2 = 104; count 1 + 2 · 66 +
//!   1 empty + 105 + 34 = 273: 437.
//! - `wsh(or_d(pk(A),and_v(v:pkh(B),after(1260000))))`: script 35 + 2 + 25 +
//!   4 + 1 + 1 = 68, with its length 69; A: count 1 + 73 + 69 = 143: 307; B:
//!   count 1 + 73 + 34 + 1 empty + 69 = 178: 342.
//! - `wsh(multi(2,…2))`: script 1 + 2 · 34 + 2 = 71, with its length 72;
//!   count 1 + dummy 1 + 2 · 73 + 72 = 220: 384.

use mr_codec::Error;
use mr_codec::Network;
use mr_codec::api;
use mr_codec::card;
use mr_codec::chunked;
use mr_codec::corpus_m6 as c6;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{ShapeHeader, SlotTable};

use crate::m9_common::{NONE, OWNER_HEIR, hx};

const T: Network = Network::Testnet;

fn on_stack<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

/// A one-shape card of `text`, keyless, with `table`.
fn card_of(text: &str, axis: EpochAxis, (table, slots): (SlotTable, u8)) -> Vec<String> {
    let d = c6::conv(&c6::keyless(text), None, T);
    let h = c6::header(&d, axis, table, slots, true);
    chunked::encode_card_strings(&h, &d, T).expect("writes")
}

/// Each path: its card seats, whether it is the key path, whether it has a
/// lock, its weight.
type Row = (Vec<u8>, bool, bool, u64);

fn weights(card: Vec<String>, shape: Option<usize>, epoch: u64, slot: usize) -> Vec<Row> {
    let w = on_stack(move || api::input_weights(card, shape, epoch, slot, T))
        .unwrap_or_else(|f| panic!("{}", f.message));
    let mut v: Vec<Row> = w
        .iter()
        .map(|x| {
            (
                x.path.keys.iter().copied().collect(),
                x.path.key_path,
                !x.path.is_lockless(),
                x.weight_wu,
            )
        })
        .collect();
    v.sort();
    v
}

fn refusal(card: Vec<String>, shape: Option<usize>, epoch: u64, slot: usize) -> (u8, String) {
    let f = on_stack(move || api::input_weights(card, shape, epoch, slot, T)).expect_err("refused");
    (f.code, f.message)
}

/// TRACE `api_input_weights_taproot`: a `tr()` member's key path and leaf,
/// with a sighash byte, at slot 0 and in a row that opens the leaf's lock; a
/// `multi_a` leaf under NUMS, which has no key path.
#[test]
fn api_input_weights_taproot() {
    let t = "tr(@0,and_v(v:pk(@1),after(1260000)))";
    let card = card_of(t, hx(52_560), c6::rows(&["open"]));
    assert_eq!(
        weights(card.clone(), None, 0, 0),
        vec![(vec![0], true, false, 231), (vec![1], false, true, 305)]
    );
    assert_eq!(
        weights(card, None, 0, 1),
        vec![(vec![0], true, false, 231), (vec![1], false, true, 302)]
    );
    assert_eq!(
        weights(
            card_of("tr(NUMS,multi_a(2,@0,@1,@2))", NONE, c6::none()),
            None,
            0,
            0
        ),
        vec![(vec![0, 1, 2], false, false, 437)]
    );
}

/// TRACE `api_input_weights_wsh`: a `wsh()` member's paths, each by itself.
#[test]
fn api_input_weights_wsh() {
    assert_eq!(
        weights(card_of(OWNER_HEIR, hx(52_560), c6::none()), Some(0), 3, 0),
        vec![(vec![0], false, false, 307), (vec![1], false, true, 342)]
    );
}

/// TRACE `api_input_weights_legacy`: a member without a witness weighs 1 WU
/// for the empty witness's item count, as Core counts an input.
///
/// - `pkh`: scriptSig 73 + 34 = 107, with its length 108; 40 + 108 = 148
///   bytes, 592, and 1: 593.
/// - `sh(multi(2,…3))`: redeem script 1 + 3 · 34 + 2 = 105; scriptSig 1 + 2 ·
///   73 + 2 + 105 = 254, with its length 257; 297 bytes, 1,188, and 1: 1,189.
#[test]
fn api_input_weights_legacy() {
    assert_eq!(
        weights(card_of("pkh(@0)", NONE, c6::none()), None, 0, 0),
        vec![(vec![0], false, false, 593)]
    );
    assert_eq!(
        weights(
            card_of("sh(multi(2,@0,@1,@2))", NONE, c6::none()),
            None,
            0,
            0
        ),
        vec![(vec![0, 1, 2], false, false, 1189)]
    );
}

/// TRACE `api_input_weights_shape_seats`: on a card of two shapes the asked
/// shape's member is weighed, its keys named by card seat.
#[test]
fn api_input_weights_shape_seats() {
    let d0 = c6::conv(&c6::keyless("wsh(multi(2,@0,@1,@2))"), None, T);
    let d1 =
        card::with_convention_seat_paths(&c6::keyless("wsh(multi(2,@0,@1))"), &[2, 0], None, T)
            .expect("seat paths");
    let (table, slots) = c6::none();
    let mut h = c6::header(&d0, NONE, table.clone(), slots, true);
    h.more_shapes = vec![ShapeHeader {
        axis: NONE,
        units: h.units,
        slots,
        table,
        own_wallet: None,
        n: d1.n,
        mapping: vec![2, 0],
    }];
    let card = chunked::encode_card_shapes(&h, &[d0, d1], T).expect("writes");
    assert_eq!(
        weights(card.clone(), Some(1), 0, 0),
        vec![(vec![0, 2], false, false, 384)]
    );
    assert_eq!(
        weights(card, None, 0, 0),
        vec![(vec![0, 1, 2], false, false, 418)]
    );
}

/// TRACE `api_input_weights_refusals`: a slot, an epoch or a shape the card
/// does not have, and a string that is no card, are refused; no figure is
/// given for them.
#[test]
fn api_input_weights_refusals() {
    let card = card_of(OWNER_HEIR, hx(52_560), c6::none());
    let slot = refusal(card.clone(), None, 0, 1);
    assert_eq!(slot.0, 2, "{}", slot.1);
    let epoch = refusal(card.clone(), None, 1_000_000, 0);
    assert_eq!(epoch.0, 2, "{}", epoch.1);
    let shape = refusal(card, Some(1), 0, 0);
    assert_eq!(shape.0, 2, "{}", shape.1);
    let text = refusal(vec!["mr1qqqq".to_owned()], None, 0, 0);
    assert_eq!(text.0, 2, "{}", text.1);
}

/// Two time locks, and a row (slot 1) that drops the later one, so that it
/// outlives slot 0: slot 0's members end at epoch 6.
fn outlived(wrapper: &str) -> Vec<String> {
    let t = format!(
        "{wrapper}(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1900000000)),and_v(v:pkh(@2),after(1950000000)))))"
    );
    let axis = EpochAxis {
        delta_height: None,
        delta_time: Some(31_536_000),
        anchor_height: None,
        anchor_time: None,
    };
    card_of(&t, axis, c6::rows(&["keep keep off"]))
}

/// TRACE `api_input_weights_bare_sh`: a bare `sh()` body Core does not parse
/// is refused by that cause, also at an epoch where the member is invalid.
#[test]
fn api_input_weights_bare_sh() {
    let card = outlived("sh");
    for epoch in [0, 7] {
        assert_eq!(
            refusal(card.clone(), None, epoch, 0),
            (2, Error::BareShBody { slot: 0 }.to_string())
        );
    }
}

/// TRACE `api_input_weights_invalid_member`: a slot's member past its last
/// valid epoch, on a card another slot outlives it on, is refused.
#[test]
fn api_input_weights_invalid_member() {
    let card = outlived("wsh");
    // Control: slot 1 has a member at that epoch.
    assert!(!weights(card.clone(), None, 7, 1).is_empty());
    assert_eq!(
        refusal(card, None, 7, 0),
        (2, Error::InvalidMember { epoch: 7, slot: 0 }.to_string())
    );
}

/// TRACE `api_input_weights_row_check`: a valid member that the row check
/// refuses, for timelock mixing, gets no figure.
#[test]
fn api_input_weights_row_check() {
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1950000000),older(144)))))";
    let axis = EpochAxis {
        delta_height: Some(52_560),
        delta_time: Some(15_778_800),
        anchor_height: Some(900_000),
        anchor_time: None,
    };
    let card = card_of(t, axis, c6::rows(&["keep to-deadline:0"]));
    // Control: slot 0, the template itself, passes the row check.
    assert!(!weights(card.clone(), None, 0, 0).is_empty());
    assert_eq!(
        refusal(card, None, 0, 1),
        (2, Error::RowCreatesMix { slot: 1, epoch: 0 }.to_string())
    );
}
