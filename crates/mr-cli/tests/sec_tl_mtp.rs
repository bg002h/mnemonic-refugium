//! FIX sec-timelock-mtp-strict (errata E102): a time lock equal to `--time` (the tip's
//! median time past) is not reached. Rows of TRACE section "FIX sec-timelock-mtp-strict".

#[allow(unused_imports)]
use crate::fj1_common::*;
#[allow(unused_imports)]
use crate::fj3_common::*;

const OT_BLOCK: &str = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1900000000))))\nslots none\ndelta-seconds 31536000";

fn ot() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&[OT_BLOCK]),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    a.extend(roles(&N2_ROLES));
    a.push("--accept-set-end".to_owned());
    create(&a)
}

#[test]
fn sec_tl_slot_epochs_time_lock_at_tip_unreached() {
    let card = ot().card();
    let tip = mr_codec::eval::Tip { height: H, time: T };
    let se = mr_codec::lost::slot_epochs(&card, 0, 0, tip).expect("slot 0");
    assert_eq!(se.e_s, 0, "{se:?}");
}

#[test]
fn sec_tl_openings_time_lock_at_tip_unreached() {
    use mr_codec::lost::{Abs, At, Form, openings};
    let card = ot().card();
    let tip = mr_codec::eval::Tip { height: H, time: T };
    let set: std::collections::BTreeSet<u8> = [1u8].into_iter().collect();
    let o = openings(&card, 0, &set, At::Zero, tip).expect("{@1}'s opening");
    assert_eq!((o.form, o.wait), (Form::Absolute(Abs::Time(T)), 1), "{o:?}");
}

const OT_AT43: &str =
    "shape 0: frozen until time 1,900,000,000 (≈ 2030-03-17), then spendable by C (its C path)";

#[test]
fn sec_tl_los_at43_time_lock_at_tip() {
    let o = los_on(&[&ot()], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    exit(&o, 0);
    let at = h_at(&o, OT_AT43);
    let older = h_at_prefix(
        &o,
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member ",
    );
    assert_eq!(older, at + 1, "{}", out(&o));
}

#[test]
fn sec_tl_member_for_spend_time_lock_at_tip() {
    let ot = ot();
    let o = los_on(&[&ot], "--destroyed ms1@0 --destroyed signer@0 --held @1");
    exit(&o, 0);
    let line = out_lines(&o)[h_at_prefix(
        &o,
        "a deposit at another epoch may open sooner (it may be open now) or later: run `mr member ",
    )]
    .clone();
    let plate = [ot.plate(0)];
    let m = h_run(&line, 0, 0, H, &[words('C', 1)], Some(&plate));
    exit(&m, 0);
    h_has_trimmed(
        &m,
        "path @1: your seeds sign it; opens 2030-03-17 (less than 1 hour)",
    );
}

#[test]
fn sec_tl_los_verdict_time_lock_at_tip() {
    let o = los_on(&[&ot()], "signer@1 --held @0");
    exit(&o, 0);
    h_at(
        &o,
        "EMERGENCY. Whoever holds the signer holding C can spend shape 0 now without anyone else: C alone meets its threshold. Sweep shape 0 first.",
    );
    assert_eq!(h_count(&o, "Not an emergency today"), 0, "{}", out(&o));
}

const O3_BLOCK: &str = "template wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),after(1900000000))))\nslots none\ndelta-seconds 31536000";

fn o3() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&[O3_BLOCK]),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&N3_ROLES));
    a.push("--accept-set-end".to_owned());
    create(&a)
}

#[test]
fn sec_tl_los_at48_time_lock_at_tip() {
    let o = los_on(&[&o3()], "signer@0 --held @1");
    exit(&o, 0);
    h_at(
        &o,
        "you cannot sweep shape 0 now with the seeds you hold. No path of it opens to the seeds you hold: tell the holders of its seats.",
    );
    assert_eq!(
        h_count(
            &o,
            "you cannot sweep shape 0 now with the seeds you hold. With F as well"
        ),
        0,
        "{}",
        out(&o)
    );
}

#[test]
fn sec_tl_shortfall_time_lock_at_tip() {
    let card = o3().card();
    let tip = mr_codec::eval::Tip { height: H, time: T };
    let u: std::collections::BTreeSet<u8> = [1u8].into_iter().collect();
    let draw: std::collections::BTreeSet<u8> = [2u8].into_iter().collect();
    let sf = mr_codec::lost::shortfall(&card, 0, &u, &draw, tip);
    assert!(sf.is_none(), "{sf:?}");
}
