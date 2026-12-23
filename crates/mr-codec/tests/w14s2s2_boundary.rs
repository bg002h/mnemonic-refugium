//! W14S2 S2 item 4's typed field: `current::Answer::boundary` and
//! `current::Boundary` (spec §16, item 4; plan `w14s2s2_plan_boundary_typed_legs`).
//! The cards are the ones `mr create` prints for the spec's fixtures (signet).

use mr_codec::Network;
use mr_codec::card::Card;
use mr_codec::current::{self, Boundary, Outcome, Query};
use mr_codec::eval::Tip;
use mr_codec::kits;

fn card(strings: &[&str]) -> Card {
    let parts: Vec<&str> = strings.iter().flat_map(|s| s.split_whitespace()).collect();
    if let [one] = parts.as_slice() {
        return mr_codec::card::decode_string(one, Network::Signet).expect("card decodes");
    }
    mr_codec::chunked::decode_chunks(&parts, Network::Signet).expect("card decodes")
}

fn ask(c: &Card, tip: Tip) -> current::Answer {
    let ev = mr_codec::chain::set_evaluator(std::slice::from_ref(c), 0, 0).expect("evaluator");
    let q = Query {
        slot: 0,
        tip,
        lead: 30 * 86_400,
        lead_text: "30d",
        min_lead: 30 * 86_400,
        min_lead_text: "30",
        min_lead_given: false,
        min_lead_days: false,
        beyond_horizon: false,
        horizon_years: 10,
    };
    match current::answer(&ev, &q).expect("answers") {
        Outcome::Answer(a) => a,
        o => panic!("not an answer: {o:?}"),
    }
}

const AT_B: Tip = Tip {
    height: 371_180,
    time: 1_821_908_000,
};
const BEFORE_B: Tip = Tip {
    height: 371_179,
    time: 1_821_907_400,
};
const TIP: Tip = Tip {
    height: 323_000,
    time: 1_793_000_000,
};

fn card_v() -> Card {
    card(&[
        "mr1p6lzvqgqy9qzz9u34gvsqrq78l27ejqyrpqqxpxpgv5e5khqqqpn2sefnfwwqqqythsq3nmqn77yp mr1p6lzvqgx7d3xd9axddsqp5gtpcqqqlllsc3q2smdwfzrvj2rdfsaye8feyfsn85ql4f9d678zhzev",
        "",
    ])
}

#[test]
fn w14s2s2_current_answer_boundary() {
    let want = Boundary {
        height: 371_180,
        path_i: 3,
        path_j: 4,
    };
    let c = card_v();
    for tip in [BEFORE_B, AT_B] {
        let a = ask(&c, tip);
        assert_eq!(a.epoch, 0);
        assert_eq!(a.boundary, Some(want));
    }
    let a = ask(&c, AT_B);
    assert!(
        a.warnings.iter().any(|w| w.contains("passed its boundary")),
        "{:?}",
        a.warnings
    );
}

#[test]
fn w14s2s2_plan_boundary_typed_legs() {
    let veb = card(&[
        "mr1pltluqgqy9qzz9u34gvsqrq78l27ejqyrpqqxpxpgv5e5khqqqr0xcefnfw7z6vpalett2lg mr1pltluqgyuqqqdumzv6tmvqqdzzcp3zq4pk6ujyxey5x6np6fjwnjgnpx0gqvkfmdm32n94yf ",
        "",
    ]);
    let b = ask(&veb, TIP).boundary;
    assert_eq!(
        b,
        Some(Boundary {
            height: 371_180,
            path_i: 2,
            path_j: 4
        })
    );
    // `Boundary` is `Copy`: copy one and read both paths.
    let copy = b.unwrap();
    let again = copy;
    assert_eq!((copy.path_i, again.path_j), (2, 4));
    let vna = card(&[
        "mr1pk9kcsgqy9qzqygqps0rl40veqqyrpqqxpxpgv5e5khqqgp6nqefnfwwqqg7tq07gann00s mr1pk9kcsgyqphnvfnf0wqqq8lluxygz5xmtjgsmyjsm2v8fxf6wfzvyeaq5t8chnqhy583n ",
        "",
    ]);
    assert_eq!(ask(&vna, TIP).boundary, None);
    let noaxis = card(&["mr1pp2qspqsr6hkvspqqgqpsg5z6q4pk6ujq7mpqhsct5fv7k"]);
    assert_eq!(ask(&noaxis, TIP).boundary, None);
}

/// Item 4's ending (b): a later epoch e' with no boundary of its own
/// (ruling S21; plan row `w14s2s2_plan_ending_b_no_boundary`).
#[test]
fn w14s2s2_plan_ending_b_no_boundary() {
    let got = kits::boundary_ending(Some(kits::LaterEpoch {
        epoch: 1,
        boundary: None,
    }));
    assert_eq!(
        got,
        ", so for a coin deposited from then on pass `--epoch 1` to `mr address`"
    );
}
