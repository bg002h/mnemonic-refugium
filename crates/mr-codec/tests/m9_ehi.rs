//! M9: e_hi, the last epoch of the heir's default scan (spec §7
//! "Recovery"), and the scan's cost, from the spec's worked numbers.

use crate::m9_common;

use m9_common::*;
use mr_codec::guard::{self, ScanCost, e_hi, horizon_blocks, horizon_seconds, scan_cost};

const H952: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))";

/// Spec §7 L5951: e_hi per kind: the first epoch beyond tip + horizon + 180
/// days, capped at E_k; the largest, capped at the set's last valid epoch.
#[test]
fn m9_ehi_function() {
    // after(952560), Δ = 26,280, tip 900,000: the target is 900,000 +
    // 584,400 + 28,800 = 1,513,200; D(e) = 952,560 + 26,280·e > it first at
    // e = 22 (26,280 · 22 = 578,160 > 560,640; 21 gives 551,880).
    let e = ev(H952, hx(26_280), &[]);
    assert_eq!(e_hi(&e, tip(900_000), 10), 22);
    // Strictly beyond: a tip 1 block later moves the target to 1,513,201;
    // D(22) = 1,530,720 still exceeds it.
    assert_eq!(e_hi(&e, tip(900_001), 10), 22);
    // A target of exactly D(22) − 1 … D(22): tip + 613,200 = 1,530,720 at
    // tip 917,520 is not beyond, so e_hi = 23.
    assert_eq!(e_hi(&e, tip(917_520), 10), 23);
    assert_eq!(e_hi(&e, tip(917_519), 10), 22);
    // A 25-year horizon: 900,000 + 1,461,000 + 28,800 = 2,389,800: e > 54.67.
    assert_eq!(e_hi(&e, tip(900_000), 25), 55);
    // Times: after(1800000000), Δ = 31,536,000, tip time 1,700,000,000:
    // 1,700,000,000 + 315,576,000 + 15,552,000 = 2,031,128,000; D(e) >
    // it at e = 8 (252,288,000 > 231,128,000).
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let et = ev(time, tx(31_536_000), &[]);
    assert_eq!(e_hi(&et, tip_at(1_000_000, 1_700_000_000), 10), 8);
    // No epoch beyond the horizon: every valid epoch (E = 11, the last with
    // D ≤ 2³¹ − 1).
    assert_eq!(e_hi(&et, tip_at(1_000_000, 1_900_000_000), 10), 11);
    // Two kinds on separate paths: the height kind's 22, not the time
    // kind's last epoch; the time path's slot ends at 11, but row 1 drops
    // it, so the set's last valid epoch is the height kind's.
    let both =
        "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(952560)),and_v(v:pk(@2),after(1800000000)))))";
    let axis = mr_codec::eval::EpochAxis {
        delta_height: Some(26_280),
        delta_time: Some(31_536_000),
        ..NONE
    };
    let eb = ev(both, axis, &["keep keep off"]);
    assert_eq!(e_hi(&eb, tip_at(900_000, 1_700_000_000), 10), 22);
    // Capped at the set's last valid epoch: with no row every member holds
    // the time lock, so every slot ends at 11.
    let eb = ev(both, axis, &[]);
    assert_eq!(eb.set_last_valid_epoch(), Some(11));
    assert_eq!(e_hi(&eb, tip_at(900_000, 1_700_000_000), 10), 11);
    // No epoch axis: 0.
    let n = ev("wsh(multi(2,@0,@1,@2))", NONE, &[]);
    assert_eq!(e_hi(&n, tip(900_000), 10), 0);
}

/// Spec §7 L5984 (V): 10 years = 584,400 blocks plus 28,800 for 180 days; a
/// 31-year horizon is 1,811,640.
#[test]
fn m9_ehi_vec_horizon_blocks() {
    assert_eq!(horizon_blocks(10), 584_400);
    assert_eq!(horizon_blocks(31), 1_811_640);
    assert_eq!(horizon_seconds(10), 315_576_000);
    assert_eq!(guard::MARGIN_BLOCKS, 28_800);
    assert_eq!(guard::MARGIN_SECONDS, 15_552_000);
    assert_eq!(guard::BLOCKS_PER_YEAR, 58_440);
    manifest_traces("m9_ehi_vec_horizon_blocks", "m9_ehi_vec_horizon_blocks");
    let j = committed("m9_ehi_vec_horizon_blocks");
    assert_eq!(
        j["horizons"],
        serde_json::json!([
            {"years": 10, "blocks": 584400, "seconds": 315576000},
            {"years": 25, "blocks": 1461000, "seconds": 788940000},
            {"years": 31, "blocks": 1811640, "seconds": 978285600}
        ])
    );
    assert_eq!(j["margin_blocks"], 28_800);
    assert_eq!(j["margin_seconds"], 15_552_000);
}

/// Spec §7 L5985 (V): `after(952560)`, Δ = 26,280, tip 900,000 gives e_hi =
/// 22; 1,472 descriptors at S = 32, two calls plus a 147,200-script probe;
/// 276 at S = 6. And §4's minimum-delta example: 36 epochs, 2,304
/// descriptors, about 7 minutes; the exhaustive scan 30,460 epochs, 1.95 B
/// scripts, about 4 days.
#[test]
fn m9_ehi_vec_952560() {
    let e = ev(H952, hx(26_280), &[]);
    assert_eq!(e_hi(&e, tip(900_000), 10), 22);
    // 23 epochs · 32 slots · 2 chains = 1,472; · 1000 = 1,472,000 scripts;
    // ⌈1.472⌉ = 2 calls; the probe covers indexes 900 … 999: 147,200;
    // ⌈1,472,000 · 145 µs⌉ = ⌈213.44⌉ = 214 s + 2 · 30 s = 274 s.
    assert_eq!(
        scan_cost(23, 32),
        ScanCost {
            descriptors: 1_472,
            scripts: 1_472_000,
            calls: 2,
            probe_scripts: 147_200,
            seconds: 274
        }
    );
    // S = 6: 276 descriptors, one call; ⌈40.02⌉ + 30 = 71 s.
    assert_eq!(
        scan_cost(23, 6),
        ScanCost {
            descriptors: 276,
            scripts: 276_000,
            calls: 1,
            probe_scripts: 27_600,
            seconds: 71
        }
    );
    // Δ = 16,384: D(e) > 1,513,200 first at e = 35 (573,440 > 560,640):
    // 36 epochs, 2,304 descriptors, 3 calls, ⌈334.08⌉ + 90 = 425 s ≈ 7
    // minutes.
    let m = ev(H952, hx(16_384), &[]);
    assert_eq!(e_hi(&m, tip(900_000), 10), 35);
    assert_eq!(
        scan_cost(36, 32),
        ScanCost {
            descriptors: 2_304,
            scripts: 2_304_000,
            calls: 3,
            probe_scripts: 230_400,
            seconds: 425
        }
    );
    // Exhaustive: the last epoch below height 500,000,000 is ⌊499,047,439 /
    // 16,384⌋ = 30,459: 30,460 epochs, 1,949,440,000 scripts, 1,950 calls,
    // ⌈282,668.8⌉ + 58,500 = 341,169 s ≈ 3.9 days.
    assert_eq!(m.last_existing_epoch(), Some(30_459));
    assert_eq!(
        scan_cost(30_460, 32),
        ScanCost {
            descriptors: 1_949_440,
            scripts: 1_949_440_000,
            calls: 1_950,
            probe_scripts: 194_944_000,
            seconds: 341_169
        }
    );
    manifest_traces("m9_ehi_vec_952560", "m9_ehi_vec_952560");
    let j = committed("m9_ehi_vec_952560");
    assert_eq!(j["e_hi"], 22);
    assert_eq!(
        j["scans"],
        serde_json::json!([
            {"slots": 32, "epochs": 23, "descriptors": 1472, "scripts": 1472000, "calls": 2,
             "probe_scripts": 147200, "seconds": 274},
            {"slots": 6, "epochs": 23, "descriptors": 276, "scripts": 276000, "calls": 1,
             "probe_scripts": 27600, "seconds": 71}
        ])
    );
    assert_eq!(j["minimum_delta"]["e_hi"], 35);
    assert_eq!(j["minimum_delta"]["scan"]["descriptors"], 2_304);
    assert_eq!(j["minimum_delta"]["exhaustive_epochs"], 30_460);
    assert_eq!(
        j["minimum_delta"]["exhaustive"]["scripts"],
        1_949_440_000u64
    );
    // Overflow-free on absurd inputs.
    let _ = scan_cost(u64::MAX, u64::MAX);
}

/// Spec §6 L5896 "*e_hi, scan time, durations.*": e_hi per kind, strictly
/// beyond the tip + horizon + 180 days and capped; scan calls ⌈scripts /
/// 1,000,000⌉ and time ⌈scripts · 145 µs⌉ + 30 s per call, saturating; the
/// duration print forms.
#[test]
fn m9_ehi_readings_scan_durations() {
    // Strictly beyond: tip 917,520 puts the target exactly on D(22) =
    // 1,530,720, so e_hi is 23; a block earlier, 22.
    let e = ev(H952, hx(26_280), &[]);
    assert_eq!(e_hi(&e, tip(917_520), 10), 23);
    assert_eq!(e_hi(&e, tip(917_519), 10), 22);
    // Capped at the kind's last in-range epoch (11 for the time kind) and at
    // the set's last valid epoch; 0 with no epoch axis.
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let et = ev(time, tx(31_536_000), &[]);
    assert_eq!(e_hi(&et, tip_at(1_000_000, 1_900_000_000), 10), 11);
    let n = ev("wsh(multi(2,@0,@1,@2))", NONE, &[]);
    assert_eq!(e_hi(&n, tip(900_000), 10), 0);
    // Calls ⌈scripts / 1,000,000⌉: 1,000 epochs · 1 slot · 2 · 1,000 =
    // 2,000,000 scripts: 2 calls; one more epoch: 2,002,000: 3 calls, time
    // ⌈2,002,000 · 145 µs⌉ = ⌈290.29⌉ = 291 + 90 = 381 s.
    assert_eq!(scan_cost(1_000, 1).calls, 2);
    let c = scan_cost(1_001, 1);
    assert_eq!((c.scripts, c.calls, c.seconds), (2_002_000, 3, 381));
    // Saturating, never a panic.
    let c = scan_cost(u64::MAX, u64::MAX);
    assert_eq!(c.scripts, u64::MAX);
    // Durations: seconds under 120, minutes under 2 hours, hours (half up)
    // under 48, then days to one decimal.
    assert_eq!(guard::fmt_duration(119), "≈ 119 seconds");
    assert_eq!(guard::fmt_duration(120), "≈ 2 minutes");
    assert_eq!(guard::fmt_duration(150), "≈ 3 minutes");
    assert_eq!(guard::fmt_duration(7_199), "≈ 120 minutes");
    assert_eq!(guard::fmt_duration(7_200), "≈ 2 hours");
    assert_eq!(guard::fmt_duration(9_000), "≈ 3 hours");
    assert_eq!(guard::fmt_duration(172_799), "≈ 48 hours");
    assert_eq!(guard::fmt_duration(172_800), "≈ 2.0 days");
    assert_eq!(guard::fmt_duration(345_600 + 4_320), "≈ 4.1 days");
}
