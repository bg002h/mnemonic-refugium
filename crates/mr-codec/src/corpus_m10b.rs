//! M10b's family of the vector corpus: the spec's hot-child history
//! vectors (spec §5c "Test vector (r26 I-1, two thefts; r28)" and the six
//! that follow it, and the reverse-order hot/cold vector), at the library
//! level.
//!
//! Each vector is a sequence of `create` steps on one parent, the synthetic
//! test seed `A13` (public test data: [`crate::corpus_m10a::test_entropy`]),
//! whose 24-word children 0 … 15 have letters K D E J L J E E J J A L A K A
//! K and whose 12-word children have B B O K A M F L F G E L D E C N. A step
//! that issues a card names its set (the spec's names stand for the set
//! ids); later steps give it back as `--sibling`/`--bundle-card`, with its
//! hot seat's fingerprint in its Fingerprints TLV (so its parent is
//! confirmed) unless the step says otherwise. Each step records its inputs
//! (the CLI flags it stands for, the new card's cold seat letters) and its
//! outcome: the child, the prints, the cross-card guardrail's lines and the
//! creator's hot-child kit notes, or the refusal. The CLI forms and the
//! prints only `create` makes (the own-card question, the `--hot-on` floor
//! print, the first-child screen print) are M13a's.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::Error;
use crate::header::{Child, ChildLength, letter_char};
use crate::history::{self, ChildEntry, ChildRef, HistoryCard, HotRequest, TakenBy};
use crate::hot::{HotHistory, SeatKey};
use crate::seeds::{Seed, SeedLanguage};

/// One M10b vector.
#[derive(Debug, Clone)]
pub struct M10bVector {
    /// The file stem.
    pub name: &'static str,
    /// The TRACE rows it serves.
    pub trace_rows: Vec<&'static str>,
    /// The JSON body (with `name` and `trace_rows`).
    pub body: Value,
}

/// The parent's test tag (`A13`, letter A).
pub const PARENT_TAG: &str = "A13";

/// The parent seed: `test_entropy(0, "A13")`, English, no passphrase.
pub fn parent_seed() -> Result<Seed, Error> {
    Seed::from_entropy(
        SeedLanguage::English,
        &crate::corpus_m10a::test_entropy(0, PARENT_TAG, 32),
        "",
    )
}

/// One `create` step.
#[derive(Debug, Clone)]
pub struct Step {
    /// The set it issues (`None`: a step shown for its refusal or its
    /// choice only).
    pub set: Option<&'static str>,
    /// What it stands for, in words.
    pub label: &'static str,
    /// `--hot-child A:<len>`.
    pub length: ChildLength,
    /// `--hot @j`: whether the child fills a hot seat (else a cheap wallet
    /// only).
    pub hot_seat: bool,
    /// The new card's cold seat letters.
    pub cold: Vec<u8>,
    /// The cards given with `--sibling` or `--bundle-card`.
    pub given: Vec<&'static str>,
    /// Given cards without their hot seat's fingerprint (no TLV, no
    /// `--sibling-keys`): unconfirmed.
    pub no_fingerprint: Vec<&'static str>,
    /// `--compromised`.
    pub compromised: Vec<&'static str>,
    /// `--retire-child`.
    pub retire: Vec<&'static str>,
    /// `--first-hot-child A`.
    pub first: bool,
    /// `--hot-on`.
    pub hot_on: Vec<&'static str>,
    /// The device name `create` asks for.
    pub device: &'static str,
}

impl Step {
    /// A 24-word hot-seat step issuing `set` on seats B, C.
    pub fn new(set: Option<&'static str>, label: &'static str) -> Step {
        Step {
            set,
            label,
            length: ChildLength::Words24,
            hot_seat: true,
            cold: vec![1, 2],
            given: Vec::new(),
            no_fingerprint: Vec::new(),
            compromised: Vec::new(),
            retire: Vec::new(),
            first: false,
            hot_on: Vec::new(),
            device: "phone P",
        }
    }
    fn first(mut self) -> Step {
        self.first = true;
        self
    }
    fn given(mut self, g: &[&'static str]) -> Step {
        self.given.extend(g);
        self
    }
    fn compromised(mut self, g: &[&'static str]) -> Step {
        self.compromised.extend(g);
        self
    }
    fn retire(mut self, r: &[&'static str]) -> Step {
        self.retire.extend(r);
        self
    }
    fn hot_on(mut self, g: &[&'static str]) -> Step {
        self.hot_on.extend(g);
        self
    }
    fn cold(mut self, c: &[u8]) -> Step {
        self.cold = c.to_vec();
        self
    }
    fn device(mut self, d: &'static str) -> Step {
        self.device = d;
        self
    }
    fn words12(mut self) -> Step {
        self.length = ChildLength::Words12;
        self
    }
    fn cheap(mut self) -> Step {
        self.hot_seat = false;
        self
    }
    fn unconfirmed(mut self, g: &[&'static str]) -> Step {
        self.no_fingerprint.extend(g);
        self
    }

    fn inputs(&self) -> Value {
        let mut v = serde_json::Map::new();
        v.insert(
            "hot_child".into(),
            json!(format!("A:{}", self.length.words())),
        );
        v.insert("hot_seat".into(), json!(self.hot_seat));
        v.insert(
            "cold_letters".into(),
            json!(
                self.cold
                    .iter()
                    .map(|l| letter_char(*l).to_string())
                    .collect::<Vec<_>>()
            ),
        );
        let mut list = |k: &str, x: &[&str]| {
            if !x.is_empty() {
                v.insert(k.into(), json!(x));
            }
        };
        list("given", &self.given);
        list("given_without_fingerprint", &self.no_fingerprint);
        list("compromised", &self.compromised);
        list("retire_child", &self.retire);
        list("hot_on", &self.hot_on);
        if self.first {
            v.insert("first_hot_child".into(), json!("A"));
        }
        v.insert("device".into(), json!(self.device));
        Value::Object(v)
    }
}

/// The card a successful step issues.
fn issued(step: &Step, plan: &history::HotChildPlan) -> HistoryCard {
    let set = step.set.unwrap_or("new");
    let mut letters = step.cold.clone();
    if step.hot_seat {
        letters.push(plan.child_letter);
    }
    let mut k = HistoryCard::new(set, &letters);
    k.child = Some(ChildEntry {
        parent: plan.child.parent,
        child: Child {
            length: plan.child.length,
            index: plan.child.index as u8,
            child_letter: plan.child_letter,
        },
    });
    if step.hot_seat {
        k.fingerprints[letters.len() - 1] = Some(
            plan.seed
                .as_ref()
                .expect("a seed run derives its child")
                .master_fingerprint(),
        );
    }
    k.device = Some(step.device.to_owned());
    k
}

/// Runs `steps` in order: each step's outcome as JSON.
pub fn run_steps(steps: &[Step]) -> Result<Vec<Value>, Error> {
    let parent = parent_seed()?;
    let mut sets: BTreeMap<&str, HistoryCard> = BTreeMap::new();
    let mut out = Vec::new();
    for step in steps {
        let mut h = HotHistory::none();
        for g in &step.given {
            let mut k = sets
                .get(g)
                .cloned()
                .ok_or_else(|| Error::Manifest(format!("step {}: no set {g}", step.label)))?;
            if step.no_fingerprint.contains(g) {
                k.fingerprints = vec![None; k.seat_letters.len()];
            }
            h.other_card_letters.extend(k.seat_letters.iter().copied());
            h.cards.push(k);
        }
        h.compromised = step.compromised.iter().map(|s| (*s).to_owned()).collect();
        h.hot_on = step.hot_on.iter().map(|s| (*s).to_owned()).collect();
        h.retire = step
            .retire
            .iter()
            .map(|r| ChildRef::parse(r))
            .collect::<Result<_, _>>()?;
        if step.first {
            h.first_hot_child = Some(parent.letter());
        }
        let req = HotRequest {
            parent: &parent,
            length: step.length,
            taken: step
                .cold
                .iter()
                .enumerate()
                .map(|(j, l)| (*l, TakenBy::Seat(j as u8)))
                .collect(),
            hot_seat: step.hot_seat,
        };
        let result = history::plan_hot_child(&req, &h).and_then(|plan| {
            let mut seats: Vec<SeatKey> = step
                .cold
                .iter()
                .map(|l| SeatKey {
                    letter: Some(*l),
                    ..SeatKey::default()
                })
                .collect();
            let hot_seat = step.hot_seat.then(|| {
                seats.push(SeatKey {
                    letter: Some(plan.child_letter),
                    fingerprint: Some(
                        plan.seed
                            .as_ref()
                            .expect("a seed run derives its child")
                            .master_fingerprint(),
                    ),
                    ..SeatKey::default()
                });
                (seats.len() - 1) as u8
            });
            let guard = history::cross_card_guard(
                &seats,
                &[],
                hot_seat,
                Some((
                    plan.seed.as_ref().expect("a seed run derives its child"),
                    &plan.child,
                )),
                &h,
            )?;
            Ok((plan, guard))
        });
        let set = step.set.unwrap_or("new");
        let outcome = match result {
            Ok((plan, guard)) => {
                let v = json!({
                    "child": plan.child.text(),
                    "child_letter": letter_char(plan.child_letter).to_string(),
                    "from_search": plan.from_search,
                    "floor": plan.floors.floor,
                    "history_floor": plan.floors.history_floor,
                    "prints": plan.prints,
                    "guard": guard,
                    "screen": plan.screen_prints(set, step.device),
                    "creator_notes": plan.creator_notes(set, step.device),
                });
                if let Some(s) = step.set {
                    sets.insert(s, issued(step, &plan));
                }
                v
            }
            Err(e) => json!({ "refusal": e.to_string() }),
        };
        out.push(json!({
            "set": step.set,
            "label": step.label,
            "inputs": step.inputs(),
            "outcome": outcome,
        }));
    }
    Ok(out)
}

fn scenario(name: &'static str, steps: &[Step]) -> Result<M10bVector, Error> {
    Ok(M10bVector {
        name,
        trace_rows: vec![name],
        body: json!({
            "name": name,
            "trace_rows": [name],
            "kind": "history",
            "parent_tag": PARENT_TAG,
            "steps": run_steps(steps)?,
        }),
    })
}

/// Spec §5c "Test vector (r26 I-1, two thefts; r28)".
fn two_thefts() -> Result<M10bVector, Error> {
    let s = Step::new;
    scenario(
        "m10b_floor_vec_two_thefts",
        &[
            s(Some("S1"), "S1: --first-hot-child A").first(),
            s(Some("S2"), "S2 (S1's device stolen): --sibling S1 --compromised S1")
                .given(&["S1"])
                .compromised(&["S1"])
                .device("phone Q"),
            s(None, "S2 with --hot-on S1: refused")
                .given(&["S1"])
                .compromised(&["S1"])
                .hot_on(&["S1"]),
            s(
                Some("S3"),
                "S3 (S2's device stolen): --sibling S2 --compromised S2 --sibling S1 --compromised S1",
            )
            .given(&["S2", "S1"])
            .compromised(&["S2", "S1"])
            .device("phone R"),
            s(None, "S3 with --hot-on S2: refused")
                .given(&["S2", "S1"])
                .compromised(&["S2", "S1"])
                .hot_on(&["S2"]),
            s(None, "S3 with --hot-on S1: refused")
                .given(&["S2", "S1"])
                .compromised(&["S2", "S1"])
                .hot_on(&["S1"]),
            s(None, "S3 with --hot-on S1 beside --sibling S2 (S1 not compromised): refused, S2 is newer")
                .given(&["S2", "S1"])
                .hot_on(&["S1"]),
            s(None, "S3 with no history input: refused"),
            s(None, "S3 with --first-hot-child A beside --sibling S2: refused")
                .given(&["S2"])
                .first(),
        ],
    )
}

/// Spec §5c "Test vector (r28 I-1, a new set with no card on its paths;
/// r29 I-2)".
fn r28i1() -> Result<M10bVector, Error> {
    let s = Step::new;
    scenario(
        "m10b_floor_vec_r28i1",
        &[
            s(Some("S1"), "S1: --first-hot-child A").first(),
            s(
                Some("R1"),
                "R1 (S1's child stolen): --sibling S1 --compromised S1",
            )
            .given(&["S1"])
            .compromised(&["S1"])
            .device("phone Q"),
            s(None, "R1 with --hot-on S1: refused")
                .given(&["S1"])
                .compromised(&["S1"])
                .hot_on(&["S1"]),
            s(
                None,
                "a new vault on fresh rounds, no history input: refused",
            )
            .device("phone R"),
            s(None, "the new vault with --bundle-card R1")
                .given(&["R1"])
                .device("phone R"),
        ],
    )
}

/// Spec §5c "Test vector (r27 I-2, a retirement above a sibling's index;
/// r28 I-2)".
fn r27i2() -> Result<M10bVector, Error> {
    let s = Step::new;
    scenario(
        "m10b_floor_vec_r27i2",
        &[
            // T takes 24/2 (K and D taken on T), on phone P2.
            s(Some("T"), "T: --first-hot-child A, seats K and D")
                .first()
                .cold(&[10, 3])
                .device("phone P2"),
            s(
                Some("U"),
                "U (P1's A/24/5 stolen, its card lost): --sibling T --retire-child A/24/5",
            )
            .given(&["T"])
            .retire(&["A/24/5"])
            .device("phone P3"),
            s(
                None,
                "V for phone P2: --hot-on T beside --sibling U: refused",
            )
            .given(&["T", "U"])
            .hot_on(&["T"])
            .device("phone P2"),
            s(Some("V"), "V by the search: --sibling U")
                .given(&["U"])
                .device("phone P4"),
            s(Some("W"), "W: --sibling V alone")
                .given(&["V"])
                .device("phone P5"),
        ],
    )
}

/// Spec §5c "Test vector (r28, a length switch shares the floor)".
fn length_switch() -> Result<M10bVector, Error> {
    let s = Step::new;
    scenario(
        "m10b_floor_vec_length_switch",
        &[
            // The old card O takes 24/5 above a retirement of 4.
            s(Some("O"), "O: --retire-child A/24/4").retire(&["A/24/4"]),
            s(
                Some("R"),
                "R (A/24/5 stolen): --hot-child A:12 --sibling O --compromised O",
            )
            .words12()
            .given(&["O"])
            .compromised(&["O"])
            .device("phone Q"),
            s(None, "later --hot-child A:24 with --sibling R only")
                .given(&["R"])
                .device("phone R"),
            s(
                None,
                "later --hot-child A:24 with --retire-child A/12/6 alone",
            )
            .retire(&["A/12/6"])
            .device("phone R"),
        ],
    )
}

/// Spec §5c "Test vector (r29 I-1, a stale `--hot-on` history; r30 M-1)".
fn r29i1_stale() -> Result<M10bVector, Error> {
    let s = Step::new;
    scenario(
        "m10b_floor_vec_r29i1_stale",
        &[
            s(Some("S"), "S: --first-hot-child A, on phone P").first(),
            s(Some("T"), "T: --sibling S, on tablet Q")
                .given(&["S"])
                .device("tablet Q"),
            s(
                Some("V"),
                "V for phone P: --hot-on S --sibling S (T not given)",
            )
            .given(&["S"])
            .hot_on(&["S"]),
            s(None, "W: --sibling V alone")
                .given(&["V"])
                .device("phone W"),
            s(None, "W given T").given(&["V", "T"]).device("phone W"),
            s(None, "W with --retire-child A/24/1 (T's line)")
                .given(&["V"])
                .retire(&["A/24/1"])
                .device("phone W"),
            s(
                None,
                "tablet Q stolen: --sibling T --compromised T --retire-child A/24/1 beside V",
            )
            .given(&["T", "V"])
            .compromised(&["T"])
            .retire(&["A/24/1"])
            .device("phone X"),
            s(None, "the same with --hot-on T: refused")
                .given(&["T", "V"])
                .compromised(&["T"])
                .retire(&["A/24/1"])
                .hot_on(&["T"]),
            s(None, "given V alone").given(&["V"]).device("phone X"),
        ],
    )
}

/// Spec §5c "Test vector (r30 M-2, a cheap-wallet-only child on the lost
/// device)".
fn r30m2_cheap_only() -> Result<M10bVector, Error> {
    let s = Step::new;
    scenario(
        "m10b_floor_vec_r30m2_cheap_only",
        &[
            s(Some("S"), "S: --first-hot-child A, on phone P").first(),
            s(
                Some("U"),
                "U: a cheap-wallet-only card, --sibling S, for tablet Q",
            )
            .cheap()
            .given(&["S"])
            .device("tablet Q"),
            s(Some("V"), "V (stale): --hot-on S --sibling S")
                .given(&["S"])
                .hot_on(&["S"]),
            s(
                None,
                "tablet Q stolen: --retire-child A/24/1 (device Q's line) beside V",
            )
            .given(&["V"])
            .retire(&["A/24/1"])
            .device("phone X"),
            s(None, "given V alone").given(&["V"]).device("phone X"),
        ],
    )
}

/// Spec §5c "Test vector (r29 M-3, two sets in one first ceremony)".
fn r29m3_first_ceremony() -> Result<M10bVector, Error> {
    let s = Step::new;
    scenario(
        "m10b_floor_vec_r29m3_first_ceremony",
        &[
            // Index 0's letter, K, is taken on S.
            s(Some("S"), "S: --first-hot-child A, seats K and B")
                .first()
                .cold(&[10, 1]),
            s(None, "V: --first-hot-child A --sibling S: refused")
                .first()
                .given(&["S"])
                .device("phone V"),
            s(Some("V"), "V: --sibling S alone")
                .given(&["S"])
                .device("phone V"),
            s(
                None,
                "V with S unconfirmed (no TLV, no --sibling-keys) and --first-hot-child A",
            )
            .first()
            .given(&["S"])
            .unconfirmed(&["S"])
            .device("phone V"),
        ],
    )
}

/// Spec §5c "Test vector (r29 M-2, the hot/cold guardrail in the reverse
/// order; r30 M-3)": spending set S has child A/24/0, letter K, on phone P,
/// its fingerprint in S's TLV; a later vault C whose seed K is that child's
/// words.
fn hotcold_reverse() -> Result<M10bVector, Error> {
    let parent = parent_seed()?;
    let x = parent.bip85_child(ChildLength::Words24, 0)?;
    let s_plan = run_steps(&[Step::new(Some("S"), "S").first()])?;
    let mut s = HistoryCard::new("S", &[1, 2, x.letter()]);
    s.child = Some(ChildEntry {
        parent: parent.letter(),
        child: Child {
            length: ChildLength::Words24,
            index: 0,
            child_letter: x.letter(),
        },
    });
    s.fingerprints[2] = Some(x.master_fingerprint());
    s.device = Some("phone P".into());
    // C: seed K (the child's words) and seed B, cold.
    let b = Seed::from_entropy(
        SeedLanguage::English,
        &crate::corpus_m10a::test_entropy(1, "b", 32),
        "",
    )?;
    let seats = vec![
        SeatKey {
            letter: Some(x.letter()),
            fingerprint: Some(x.master_fingerprint()),
            ..SeatKey::default()
        },
        SeatKey {
            letter: Some(b.letter()),
            fingerprint: Some(b.master_fingerprint()),
            ..SeatKey::default()
        },
    ];
    let text = |r: Result<Vec<String>, Error>| match r {
        Ok(lines) => json!({ "lines": lines }),
        Err(e) => json!({ "refusal": e.to_string() }),
    };
    let mut h = HotHistory::none();
    h.cards = vec![s.clone()];
    let with_s = text(history::cross_card_guard(&seats, &[], None, None, &h));
    // With seed A in C's `--seeds`: the BIP-85 children rule (M10a), without
    // S.
    let set = crate::seeds::SeedSet {
        seeds: vec![parent.clone(), b.clone()],
        ..crate::seeds::SeedSet::default()
    };
    let children = text(crate::hot::child_on_cold_seat(
        Some(&set),
        &seats,
        &[],
        None,
        crate::Network::Testnet,
    ));
    // Neither S's TLV nor its `--sibling-keys`.
    let mut blind = s;
    blind.fingerprints = vec![None; 3];
    let mut h = HotHistory::none();
    h.cards = vec![blind];
    let letter_only = text(history::cross_card_guard(&seats, &[], None, None, &h));
    let name = "m10b_hotcold_vec_reverse";
    Ok(M10bVector {
        name,
        trace_rows: vec![name],
        body: json!({
            "name": name,
            "trace_rows": [name],
            "kind": "history",
            "parent_tag": PARENT_TAG,
            "steps": s_plan,
            "vault_c": {
                "seats": ["K (the words of child A/24/0)", "B"],
                "with_sibling_s": with_s,
                "with_seed_a_no_sibling": children,
                "with_s_no_fingerprint": letter_only,
            },
        }),
    })
}

/// Every M10b vector, in corpus order.
pub fn vectors() -> Result<Vec<M10bVector>, Error> {
    let out = vec![
        two_thefts()?,
        r28i1()?,
        r27i2()?,
        length_switch()?,
        r29i1_stale()?,
        r30m2_cheap_only()?,
        hotcold_reverse()?,
        r29m3_first_ceremony()?,
    ];
    let mut names = std::collections::BTreeSet::new();
    for v in &out {
        if !names.insert(v.name) {
            return Err(Error::Manifest(format!("vector {} appears twice", v.name)));
        }
    }
    Ok(out)
}
