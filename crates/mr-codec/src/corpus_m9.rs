//! M9's vector family (plan §4): the guardrails' decisions (spec §6), the
//! spending cost (spec §7 `create`, §10's tiers) and e_hi (spec §7
//! "Recovery").
//!
//! Every value here comes from the code under test; the M9 tests read the
//! committed files from disk and check them against hand-derived numbers, so
//! a regenerated corpus that drifts from the spec fails there, not here.
//! No vector depends on a provisional layout question.

use serde_json::{Value, json};

use crate::eval::{EpochAxis, Evaluator, Lead, Row, Tip};
use crate::guard::{self, Ctx, Inversion, OpenPath, Outcome, Verb, Verdict};
use crate::header::OwnMark;
use crate::paths::{Axis, LockKind, Path, Piece, Rat};
use crate::template::{Keys, parse_template};
use crate::tree::NUMS_X_ONLY_HEX;
use crate::{Error, Network, cost};

/// One M9 vector: its name, its TRACE rows and its JSON body.
#[derive(Debug, Clone)]
pub struct M9Vector {
    /// The file stem.
    pub name: &'static str,
    /// The TRACE rows it serves.
    pub trace_rows: Vec<&'static str>,
    /// The JSON body (with `name` and `trace_rows`).
    pub body: Value,
}

const T0: i64 = 1_700_000_000;
const L30: Lead = Lead {
    blocks: 4_320,
    seconds: 2_592_000,
};
/// `--min-lead 0`: zero in both units.
const L0: Lead = Lead {
    blocks: 0,
    seconds: 0,
};
const MARKED: OwnMark = OwnMark::Marked {
    open_consent: false,
};
const CONSENTED: OwnMark = OwnMark::Marked { open_consent: true };

const EXACT: &str = "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1260000),older(20000)))))";
const NARROW: &str = "wsh(and_v(v:or_d(pk(@0),and_v(v:pk(@1),after(1260000))),or_i(and_v(v:pk(@2),older(30000)),and_v(v:pk(@3),older(40000)))))";
const TRANSPOSED: &str = "tr(NUMS,{and_v(v:pk(@0),after(1260000)),and_v(v:pk(@1),older(52560))})";
const TRANSPOSED_WAIT: &str =
    "tr(NUMS,{and_v(v:pk(@0),and_v(v:after(1260000),older(30000))),and_v(v:pk(@1),older(52560))})";
const LONG_SLEEP: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))";
const HEIR_2OF3: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),after(1260000))))";
const H952: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))";

fn hx(d: u32) -> EpochAxis {
    EpochAxis {
        delta_height: Some(d),
        ..EpochAxis::none()
    }
}

/// An evaluator of a template written with `NUMS` for the BIP-341 point.
fn evaluator(text: &str, axis: EpochAxis, rows: &[&str]) -> Result<Evaluator, Error> {
    let t = parse_template(
        &text.replace("NUMS", NUMS_X_ONLY_HEX),
        Keys::Synthetic,
        Network::Testnet,
    )?;
    let rows: Vec<Row> = rows
        .iter()
        .map(|r| r.parse())
        .collect::<Result<_, Error>>()?;
    Evaluator::new(&t.descriptor, axis, rows)
}

fn num(v: i128) -> Value {
    json!(crate::tip::saturate(v))
}

fn axis_name(a: Axis) -> &'static str {
    match a {
        Axis::Height => "height",
        Axis::Time => "time",
    }
}

fn axis_json(a: &EpochAxis) -> Value {
    json!({
        "delta_height": a.delta_height,
        "delta_time": a.delta_time,
        "anchor_height": a.anchor_height,
        "anchor_time": a.anchor_time,
    })
}

fn tip_json(t: Tip) -> Value {
    json!({ "height": t.height, "time": t.time })
}

fn lead_json(l: Lead) -> Value {
    json!({ "blocks": l.blocks, "seconds": l.seconds })
}

fn verdict_json(v: &Verdict) -> Value {
    json!({
        "outcome": match v.outcome {
            Outcome::Pass => "pass",
            Outcome::Warn => "warn",
            Outcome::Refuse => "refuse",
        },
        "flag": v.flag(),
        "lines": v.lines,
        "on_override": v.on_override,
    })
}

fn keys_json(p: &std::collections::BTreeSet<u8>) -> Value {
    json!(p.iter().collect::<Vec<_>>())
}

fn open_json(o: &OpenPath) -> Value {
    json!({
        "keys": keys_json(&o.keys),
        "short": o.short,
        "earlier": o.earlier,
        "axis": axis_name(o.axis),
        "deposits": [num(o.deposits.0), num(o.deposits.1)],
    })
}

fn inversion_json(i: &Inversion) -> Value {
    json!({
        "first": keys_json(&i.first),
        "second": keys_json(&i.second),
        "removal": i.removal,
        "axis": axis_name(i.axis),
        "gaps": i.gaps.map(|(a, b)| json!([num(a), num(b)])),
        "at_tip": i.at_tip,
        "deposits": [num(i.deposits.0), num(i.deposits.1)],
    })
}

fn mark_name(m: OwnMark) -> &'static str {
    match m {
        OwnMark::Unmarked => "unmarked",
        OwnMark::Marked {
            open_consent: false,
        } => "marked",
        OwnMark::Marked { open_consent: true } => "marked, open consent",
    }
}

/// One open-test case at a 30-day lead: [`open_case_lead`].
fn open_case(
    template: &str,
    axis: EpochAxis,
    tip: Tip,
    row: &str,
    epochs: &[u64],
) -> Result<Value, Error> {
    open_case_lead(template, axis, tip, L30, row, epochs)
}

/// One open-test case: per epoch, the test at the tip and over the range;
/// `create`'s verdict for the row as marked; hand-out at the first of
/// `epochs` with the consent bit.
fn open_case_lead(
    template: &str,
    axis: EpochAxis,
    tip: Tip,
    lead: Lead,
    row: &str,
    epochs: &[u64],
) -> Result<Value, Error> {
    let ev = evaluator(template, axis, &[row])?;
    let mut per = Vec::new();
    for &e in epochs {
        let at: Vec<Value> = guard::open_at_tip(&ev, e, 1, tip)?
            .iter()
            .map(open_json)
            .collect();
        let over: Vec<Value> = guard::open_over_range(&ev, e, 1, tip, lead)?
            .iter()
            .map(open_json)
            .collect();
        per.push(json!({ "epoch": e, "open_at_tip": at, "open_over_range": over }));
    }
    let ctx = Ctx {
        tip,
        lead,
        verb: Verb::Create,
        horizon_years: guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
    };
    Ok(json!({
        "template": template,
        "axis": axis_json(&axis),
        "tip": tip_json(tip),
        "lead": lead_json(lead),
        "rows": [row],
        "row": row,
        "slot": 1,
        "mark": mark_name(MARKED),
        "epochs": per,
        "create_verdict": verdict_json(&guard::open_verdict(&ev, 1, &ctx, MARKED)?),
        "handout_consented": verdict_json(&guard::open_handout(
            &ev,
            epochs.first().copied().unwrap_or(0),
            1,
            tip,
            CONSENTED,
        )?),
    }))
}

fn path_json(p: &Path) -> Value {
    let locks: Vec<Value> = p
        .locks
        .iter()
        .map(|l| {
            json!({
                "kind": match l.kind {
                    LockKind::Height => "height",
                    LockKind::Time => "time",
                    LockKind::Blocks => "blocks",
                    LockKind::Seconds => "seconds",
                },
                "value": l.value,
            })
        })
        .collect();
    json!({ "keys": keys_json(&p.keys), "locks": locks })
}

fn scan_json(epochs: u64, slots: u64) -> Value {
    let c = guard::scan_cost(epochs, slots);
    json!({
        "slots": slots,
        "epochs": epochs,
        "descriptors": c.descriptors,
        "scripts": c.scripts,
        "calls": c.calls,
        "probe_scripts": c.probe_scripts,
        "seconds": c.seconds,
    })
}

fn cost_case(label: &str, template: &str) -> Result<Value, Error> {
    let axis = if template.contains("after(") {
        hx(52_560)
    } else {
        EpochAxis::none()
    };
    let ev = evaluator(template, axis, &[])?;
    let costs = cost::tree_costs(ev.member(0, 0)?.tree()?)?;
    let paths: Vec<Value> = costs
        .iter()
        .map(|c| {
            json!({
                "keys": keys_json(&c.path.keys),
                "weight_wu": c.weight_wu,
                "vbytes": cost::vbytes_text(c.weight_wu),
            })
        })
        .collect();
    Ok(json!({
        "label": label,
        "template": template,
        "paths": paths,
        "lines": cost::cost_lines(&costs),
    }))
}

/// One deadline-guardrail case: member (0, 0) of `template` with the row
/// `keep shift:+1` (its absolute lock at the template's value at epoch 0),
/// at `tip` and `lead`.
fn deadline_case(
    compared: &str,
    template: &str,
    axis: EpochAxis,
    tip: Tip,
    lead: Lead,
) -> Result<Value, Error> {
    let ev = evaluator(template, axis, &["keep shift:+1"])?;
    Ok(json!({
        "axis_compared": compared,
        "template": template,
        "axis": axis_json(&axis),
        "row": "keep shift:+1",
        "member": [0, 0],
        "tip": tip_json(tip),
        "lead": lead_json(lead),
        "verdict": verdict_json(&guard::deadline_verdict(&ev, 0, 0, tip, lead, false)?),
    }))
}

fn vector(name: &'static str, rows: Vec<&'static str>, mut body: Value) -> M9Vector {
    if let Value::Object(m) = &mut body {
        m.insert("name".into(), json!(name));
        m.insert("trace_rows".into(), json!(rows));
    }
    M9Vector {
        name,
        trace_rows: rows,
        body,
    }
}

/// Every M9 vector, in generation order.
pub fn vectors() -> Result<Vec<M9Vector>, Error> {
    let mut out = Vec::new();

    // Thresh paths: the distinct lock sets, key-only subsets collapsed.
    let mut cases = Vec::new();
    for (t, axis) in [
        (
            "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2),sln:older(144)))",
            EpochAxis::none(),
        ),
        (
            "wsh(thresh(3,pk(@0),s:pk(@1),sln:older(144),sln:after(1260000)))",
            hx(52_560),
        ),
    ] {
        let ev = evaluator(t, axis, &[])?;
        let mut paths = ev.member_paths(0, 0)?;
        paths.sort_by(|a, b| {
            let ka: Vec<u32> = a.locks.iter().map(|l| l.node).collect();
            let kb: Vec<u32> = b.locks.iter().map(|l| l.node).collect();
            (ka, &a.keys).cmp(&(kb, &b.keys))
        });
        cases.push(json!({
            "template": t,
            "axis": axis_json(&axis),
            "paths": paths.iter().map(path_json).collect::<Vec<_>>(),
        }));
    }
    out.push(vector(
        "m9_guard_vec_thresh_paths",
        vec!["m9_guard_thresh_path_enum"],
        json!({ "cases": cases }),
    ));

    // The exact decision over a range of deposits.
    out.push(vector(
        "m9_guard_vec_ownwallet_exact_decision",
        vec!["m9_guard_ownwallet_exact_decision"],
        json!({ "cases": [open_case(EXACT, hx(16_384), tip(1_242_000), "keep set-wait:1", &[0])?] }),
    ));

    // A later epoch open only on an interval narrower than Δ.
    out.push(vector(
        "m9_guard_vec_ownwallet_narrow_interval",
        vec!["m9_guard_vec_ownwallet_narrow_interval"],
        json!({ "cases": [open_case(
            NARROW,
            hx(16_384),
            tip(1_242_000),
            "keep open keep keep",
            &[0, 1, 2],
        )?] }),
    ));

    // RB stage C (r43 M-4): the template older() warning at the tie.
    let mut cases = Vec::new();
    for v in [2015, 2016, 2017] {
        let t = format!("wsh(or_d(pk(@0),and_v(v:pk(@1),older({v}))))");
        let verdict = guard::template_short_older_warning(&evaluator(&t, EpochAxis::none(), &[])?);
        let mut c = verdict_json(&verdict);
        c["template"] = json!(t);
        cases.push(c);
    }
    out.push(vector(
        "m9_guard_vec_template_older_tie",
        vec!["m9_guard_vec_template_older_tie"],
        json!({ "cases": cases }),
    ));

    // RB stage C (r45 M-2, r43 M-8): the counting reading of a hash
    // fragment (written past mr's lexer, which refuses it) and of a
    // 15-of-31 multi_a, never split into its C(31, 15) subsets.
    let t9 = tip(1_250_000);
    let counting = |c: &crate::paths::Count, sets: &[Vec<u8>]| -> Vec<Value> {
        sets.iter()
            .map(|s| {
                let keys: std::collections::BTreeSet<u8> = s.iter().copied().collect();
                json!({ "keys": s, "wait": c.value(&keys).map(num) })
            })
            .collect()
    };
    let hash_text = format!(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),sha256({}))))",
        "11".repeat(32)
    );
    let d = crate::corpus_m6::raw_keyless(&hash_text);
    let d = crate::corpus_m6::with_decl(&d, crate::corpus_m6::bip48_paths(d.n));
    let ev = Evaluator::from_walk(crate::walk::unit_walk(&d)?, EpochAxis::none(), Vec::new())?;
    let c = ev.member_count(0, 0, crate::paths::Rate::Slow, t9)?;
    out.push(vector(
        "m9_paths_vec_counting_hash_fragment",
        vec!["m9_paths_counting_hash_infinite"],
        json!({
            "template": hash_text,
            "rate_seconds": 660,
            "tip": tip_json(t9),
            "cases": counting(&c, &[vec![], vec![0], vec![1], vec![0, 1]]),
        }),
    ));
    let keys: Vec<String> = (0..31).map(|i| format!("@{i}")).collect();
    let multi_text = format!("tr(NUMS,multi_a(15,{}))", keys.join(","));
    let ev = evaluator(&multi_text, EpochAxis::none(), &[])?;
    let c = ev.member_count(0, 0, crate::paths::Rate::Slow, t9)?;
    out.push(vector(
        "m9_paths_vec_counting_multi_a_15_of_31",
        vec!["m9_paths_counting_multi_not_enumerated"],
        json!({
            "template": multi_text,
            "rate_seconds": 660,
            "tip": tip_json(t9),
            "cases": counting(&c, &[
                (0..15).collect(),
                (0..14).collect(),
                (0..31).filter(|i| i % 2 == 1).collect(),
                (16..31).collect(),
                (0..31).collect(),
            ]),
        }),
    ));

    // The decision-function vectors (RA stage B, spec §6's region rule):
    // the pieces given directly, not produced from a card.
    out.extend(decision_vectors()?);

    // The 2016 · ρ block-cancel (spec §6, r36 N-1): card-level, with §5c's
    // heir-vector inputs (E36, r50 I-1): Δ = 87,000,000 s and a zero lead,
    // so the anchored after() sits at the tip at the first receivable
    // epoch, 1.
    out.push(vector(
        "m9_guard_vec_open_block_cancel",
        vec!["m9_guard_vec_open_block_cancel"],
        json!({ "cases": [open_case_lead(
            "wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1700000000),older(2100)))))",
            EpochAxis {
                delta_time: Some(87_000_000),
                ..EpochAxis::none()
            },
            Tip {
                height: 1_000_000,
                time: 1_787_000_000,
            },
            L0,
            "keep set-wait:2400",
            &[1],
        )?] }),
    ));

    // The deadline guardrail's tie (spec §6 *Ranges and bounds*, r50 I-1,
    // r51 N-2): one vector per case, each on both axes.
    for (name, height_tip, time_tip, lead) in [
        (
            "m9_guard_vec_deadline_at_tip_lead0",
            1_260_000,
            1_800_000_000,
            L0,
        ),
        (
            "m9_guard_vec_deadline_before_tip",
            1_260_001,
            1_800_000_001,
            L0,
        ),
        (
            "m9_guard_vec_deadline_at_tip_lead30",
            1_260_000,
            1_800_000_000,
            L30,
        ),
    ] {
        out.push(vector(
            name,
            vec!["m9_guard_deadline_lock_at_tip"],
            json!({ "cases": [
                deadline_case(
                    "height",
                    "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
                    hx(52_560),
                    tip(height_tip),
                    lead,
                )?,
                deadline_case(
                    "time",
                    "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))",
                    EpochAxis {
                        delta_time: Some(31_536_000),
                        ..EpochAxis::none()
                    },
                    Tip {
                        height: 1_000_000,
                        time: time_tip,
                    },
                    lead,
                )?,
            ] }),
        ));
    }

    // Separator fixtures (RB whole-diff r2 m-1, n-2): a lock-up gap of over
    // 1,000 days, a --small-delta scan time over 1,000 days and a
    // PayloadDecode over 999 bits, for the corpus separator audit.
    let lockup = evaluator(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        hx(52_560),
        &["add-wait:4320 keep"],
    )?;
    let long_lead = Lead {
        blocks: 144_000,
        seconds: 86_400_000,
    };
    let small = evaluator(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        hx(1),
        &[],
    )?;
    let decode = crate::card::BitRun::new(&[0u8; 1_000], 8_001)
        .err()
        .map(|e| e.to_string());
    let with = |mut v: Value, fields: Value| {
        if let (Value::Object(m), Value::Object(f)) = (&mut v, fields) {
            m.extend(f);
        }
        v
    };
    let lockup_verdict = guard::lockup_window_verdict(
        &lockup,
        1,
        &Ctx {
            tip: tip(1_200_000),
            lead: long_lead,
            verb: Verb::Create,
            horizon_years: guard::DEFAULT_HORIZON_YEARS,
            check_all_epochs: false,
        },
    )?;
    out.push(vector(
        "m9_guard_vec_separator_fixtures",
        vec!["m9_guard_readings_thousands_separators"],
        json!({
            "lockup_window": with(verdict_json(&lockup_verdict), json!({
                "template": "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
                "axis": axis_json(&hx(52_560)),
                "row": "add-wait:4320 keep",
                "tip": tip_json(tip(1_200_000)),
                "lead": lead_json(long_lead),
            })),
            "min_delta": with(
                verdict_json(&guard::min_delta_verdict(&small, tip(900_000), 10)),
                json!({
                    "template": "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
                    "axis": axis_json(&hx(1)),
                    "tip": tip_json(tip(900_000)),
                    "horizon_years": 10,
                }),
            ),
            "payload_decode": {
                "bytes": 1_000,
                "bit_len": 8_001,
                "refusal": decode,
            },
        }),
    ));

    // The transposed-unit case.
    let t12 = tip(1_200_000);
    out.push(vector(
        "m9_guard_vec_transposed_units",
        vec!["m9_guard_vec_transposed_units"],
        json!({ "cases": [
            open_case(TRANSPOSED, hx(52_560), t12, "open off", &[0, 1])?,
            open_case(TRANSPOSED, hx(52_560), t12, "open keep", &[0, 1])?,
            open_case(TRANSPOSED, hx(52_560), t12, "keep set-wait:1008", &[0, 1])?,
            open_case(TRANSPOSED_WAIT, hx(52_560), tip(1_242_000), "to-wait:1 keep", &[0, 1])?,
        ] }),
    ));

    // The long-sleep reorder.
    let row = "keep keep shift:+1";
    let ev = evaluator(LONG_SLEEP, hx(52_560), &[row])?;
    let t9 = tip(900_000);
    let ctx = Ctx {
        tip: t9,
        lead: L30,
        verb: Verb::Create,
        horizon_years: guard::DEFAULT_HORIZON_YEARS,
        check_all_epochs: false,
    };
    let last = ev.last_valid_epoch(1).unwrap_or(0);
    let mut per = Vec::new();
    for e in [0, 1, last] {
        let inv: Vec<Value> = guard::reorder_at(&ev, e, 1, t9, L30)?
            .iter()
            .map(inversion_json)
            .collect();
        per.push(json!({ "epoch": e, "inversions": inv }));
    }
    out.push(vector(
        "m9_guard_vec_long_sleep_shift_reorder",
        vec!["m9_guard_vec_long_sleep_shift_reorder"],
        json!({ "cases": [{
            "template": LONG_SLEEP,
            "axis": axis_json(&hx(52_560)),
            "tip": tip_json(t9),
            "lead": lead_json(L30),
            "row": row,
            "slot": 1,
            // The verdicts' context beyond the tip and lead (spec PR 34
            // build brief): the horizon the scan runs to and whether every
            // epoch is checked.
            "horizon_years": ctx.horizon_years,
            "check_all_epochs": ctx.check_all_epochs,
            "epochs": per,
            "create_verdict": verdict_json(&guard::reorder_verdict(&ev, 1, &ctx, false)?),
            "create_verdict_marked": verdict_json(&guard::reorder_verdict(&ev, 1, &ctx, true)?),
        }] }),
    ));

    // B5's hand checks.
    out.push(vector(
        "m9_cost_vec_b5",
        vec!["m9_cost_vec_b5"],
        json!({ "cases": [
            cost_case("wpkh", "wpkh(@0)")?,
            cost_case("tr key path", "tr(@0)")?,
            cost_case("wsh 2-of-3", "wsh(multi(2,@0,@1,@2))")?,
            cost_case("tr 2-of-3 leaf", "tr(NUMS,multi_a(2,@0,@1,@2))")?,
        ] }),
    ));

    // §10's tiers, and the minimum deposit of the 2-of-3 with an heir.
    let heir = evaluator(HEIR_2OF3, hx(52_560), &[])?;
    let largest = cost::tree_costs(heir.member(0, 0)?.tree()?)?
        .iter()
        .map(|c| c.weight_wu)
        .max()
        .unwrap_or(0);
    out.push(vector(
        "m9_cost_vec_tiers",
        vec!["m9_cost_vec_tiers", "m9_guard_min_deposit"],
        json!({
            "cases": [
                cost_case("hot", "tr(@0)")?,
                cost_case("spending", "wsh(multi(2,@0,@1,@2))")?,
                cost_case(
                    "vault",
                    "tr(UNSPENDABLE(liana),{multi_a(2,@0,@1,@2),and_v(v:pk(@3),after(1260000))})",
                )?,
                cost_case("inheritance", "tr(@0,and_v(v:pk(@1),after(1260000)))")?,
            ],
            "min_deposit": {
                "template": HEIR_2OF3,
                "largest_wu": largest,
                "sat": cost::min_deposit_sat(largest),
                "line": cost::min_deposit_line(largest, None),
            },
        }),
    ));

    // thresh, costed per satisfying subset (errata E28).
    out.push(vector(
        "m9_cost_vec_thresh",
        vec!["m9_cost_spending_cost", "m9_cost_weight_selfcheck"],
        json!({ "cases": [
            cost_case("thresh 2-of-3", "wsh(thresh(2,pk(@0),s:pk(@1),s:pk(@2)))")?,
            cost_case("thresh with a lock", "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))")?,
            cost_case(
                "decaying multisig",
                "wsh(thresh(3,pk(@0),s:pk(@1),s:pk(@2),sln:older(52560)))",
            )?,
        ] }),
    ));

    // The horizon in blocks and seconds.
    let horizons: Vec<Value> = [10u32, 25, 31]
        .iter()
        .map(|&y| {
            json!({
                "years": y,
                "blocks": num(guard::horizon_blocks(y)),
                "seconds": num(guard::horizon_seconds(y)),
            })
        })
        .collect();
    out.push(vector(
        "m9_ehi_vec_horizon_blocks",
        vec!["m9_ehi_vec_horizon_blocks"],
        json!({
            "horizons": horizons,
            "margin_blocks": num(guard::MARGIN_BLOCKS),
            "margin_seconds": num(guard::MARGIN_SECONDS),
        }),
    ));

    // after(952560), Δ = 26,280, tip 900,000; and the minimum delta.
    let ev = evaluator(H952, hx(26_280), &[])?;
    let hi = guard::e_hi(&ev, t9, 10);
    let small = evaluator(H952, hx(16_384), &[])?;
    let small_hi = guard::e_hi(&small, t9, 10);
    let all = small.last_existing_epoch().map_or(1, |l| l + 1);
    out.push(vector(
        "m9_ehi_vec_952560",
        vec!["m9_ehi_vec_952560"],
        json!({
            "template": H952,
            "axis": axis_json(&hx(26_280)),
            "tip": tip_json(t9),
            "horizon_years": 10,
            "e_hi": hi,
            "scans": [scan_json(hi + 1, 32), scan_json(hi + 1, 6)],
            "minimum_delta": {
                "axis": axis_json(&hx(16_384)),
                "e_hi": small_hi,
                "scan": scan_json(small_hi + 1, 32),
                "exhaustive_epochs": all,
                "exhaustive": scan_json(all, 32),
            },
        }),
    ));
    Ok(out)
}

fn piece_json(p: &Piece) -> Value {
    json!([num(p.a), num(p.b), num(p.c)])
}

fn pieces_json(v: &[Piece]) -> Value {
    json!(v.iter().map(piece_json).collect::<Vec<_>>())
}

/// A rational as `[n, d]`, reduced, d > 0.
fn rat_json(r: Rat) -> Value {
    let (mut a, mut b) = (r.n.abs(), r.d.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let g = a.max(1);
    json!([num(r.n / g), num(r.d / g)])
}

fn span_json(x: Option<(Rat, Rat)>) -> Value {
    x.map_or(Value::Null, |(a, b)| json!([rat_json(a), rat_json(b)]))
}

/// The open test's decision function on pieces given directly, at a deposit
/// at `t` (the tip's time).
fn open_decision_vector(name: &'static str, t: i128, m: i128, s: i128) -> Result<M9Vector, Error> {
    let lock = |x: i128| {
        vec![
            Piece {
                a: 0,
                b: 0,
                c: t + x,
            },
            Piece::DEPOSIT,
        ]
    };
    let (mp, sp) = (lock(m), lock(s));
    let d = guard::open_decision(&mp, &sp, Axis::Time, t, t)?;
    Ok(vector(
        name,
        vec![name],
        json!({
            "axis": "time",
            "member": pieces_json(&mp),
            "slot0": pieces_json(&sp),
            "threshold": piece_json(&guard::threshold_piece(Axis::Time)),
            "deposits": [num(t), num(t)],
            "open": d.open(),
            "short": span_json(d.short),
            "earlier": span_json(d.earlier),
        }),
    ))
}

/// The decision-function vectors of spec §6 (r35 N-5, r35 M-1, r36 I-1).
fn decision_vectors() -> Result<Vec<M9Vector>, Error> {
    let t = i128::from(T0);
    let mut out = vec![
        open_decision_vector("m9_guard_vec_open_interior_rho", t, 1_150_000, 1_250_000)?,
        open_decision_vector(
            "m9_guard_vec_open_one_rho_not_open",
            t,
            1_250_000,
            1_200_000,
        )?,
    ];
    // r36: tip (h, T); slot 0's P = older(900), Q = max(after(h + 1100),
    // older(4195476) = 600,064 s); the member's P set-wait:1000; the range T
    // … T + 63,000 given directly.
    let q = vec![
        Piece {
            a: 0,
            b: 1100,
            c: t,
        },
        Piece {
            a: 1,
            b: 0,
            c: 600_064,
        },
        Piece::DEPOSIT,
    ];
    let p0 = vec![Piece { a: 1, b: 900, c: 0 }, Piece::DEPOSIT];
    let pm = vec![
        Piece {
            a: 1,
            b: 1000,
            c: 0,
        },
        Piece::DEPOSIT,
    ];
    let (lo, hi) = (t, t + 63_000);
    let holds = guard::q_before_p(&p0, &q, &pm, &q, lo, hi)?;
    let mut at_rates = Vec::new();
    for rho in [540, 600, 660] {
        let fix = |v: &[Piece]| -> Result<Vec<Piece>, Error> {
            v.iter().map(|p| p.at_rate(rho)).collect()
        };
        let r = guard::q_before_p(&p0, &q, &fix(&pm)?, &fix(&q)?, lo, hi)?;
        at_rates.push(json!({ "rho": rho, "inverts": r.is_some() }));
    }
    out.push(vector(
        "m9_guard_vec_r36_reorder_centroid",
        vec![
            "m9_guard_vec_r36_reorder_centroid",
            "m9_guard_reorder_exact",
        ],
        json!({
            "axis": "time",
            "tip_time": num(t),
            "slot0_p": pieces_json(&p0),
            "slot0_q": pieces_json(&q),
            "member_p": pieces_json(&pm),
            "member_q": pieces_json(&q),
            "deposits": [num(lo), num(hi)],
            "inverts": holds.is_some(),
            "holds": span_json(holds),
            "deposit_before": holds.map(|h| num(h.0.floor())),
            "at_rates": at_rates,
        }),
    ));
    Ok(out)
}

fn tip(height: i64) -> Tip {
    Tip { height, time: T0 }
}
