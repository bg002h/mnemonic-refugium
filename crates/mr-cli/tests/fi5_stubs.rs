//! Fold I, phase FI-5: the printed `mk encode` line carries every stub (spec
//! §3 *Shapes*, "Plate stubs" L10126–10127; FOLLOWUPS
//! `mr-mk-encode-stub-list`; plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md`
//! §3 FI-5).
//!
//! The card is the plan's J3 (§6): K = 3 shapes over seven card seats, made
//! by plain `create` with each seat's key from its root's child. The
//! expected stubs are read from the printed card: each shape's payload
//! through `plates::card_stub`, and the card seats it uses.

use mr_codec::Network;
use mr_codec::plates;

use crate::m11_common::code;
use crate::m13a_common::{card_strings, lines, run_with_stdin};
use crate::root_fixtures;

const NET: &str = "testnet";
const N: Network = Network::Testnet;

/// The `--policy-id-stub` values of one printed line, in order.
fn stubs_of(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut words = line.split_whitespace();
    while let Some(w) = words.next() {
        if w == "--policy-id-stub" {
            let v = words.next().expect("a stub follows the flag");
            out.push(v.trim_end_matches(['`', ')', ',']).to_owned());
        }
    }
    out
}

#[test]
fn fi_stubs_mk_encode_line_carries_every_stub() {
    // Spec L10126–10127: "a seat's mk1 plate is minted with the distinct
    // stubs of the shapes that use the seat (1 … 255 stubs; the printed
    // `mk encode` line must carry them all, FOLLOWUPS
    // `mr-mk-encode-stub-list`)". Every `mk encode` line `create` prints for
    // J3 carries, in shape order, the stub of each shape that uses its seat.
    let mut j = root_fixtures::j3();
    j.keys_from_children(N, "");
    let args = j.create_args(NET, false);
    let o = run_with_stdin(&args, "");
    code(&o, 0);
    let card = mr_codec::chunked::decode_strings(&card_strings(&o), N).expect("card decodes");
    assert_eq!(card.shape_count(), 3);
    // Per shape: its stub as the md1 of its payload prints, and its seats.
    let shapes: Vec<(String, Vec<u8>)> = (0..card.shape_count())
        .map(|k| {
            let s = card.shape(k).unwrap();
            let stub = plates::stub_hex(&plates::card_stub(s.descriptor()).unwrap());
            (stub, s.seats())
        })
        .collect();
    let want = |seat: u8| -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for (stub, seats) in &shapes {
            if seats.contains(&seat) && !v.contains(stub) {
                v.push(stub.clone());
            }
        }
        v
    };
    // J3's shapes differ, and seat @0 is in more than one of them.
    assert!(want(0).len() > 1, "{:?}", shapes);
    let printed: Vec<String> = lines(&o)
        .into_iter()
        .filter(|l| {
            l.starts_with("kit mk1 plate for seat ") || l.starts_with("extra plate for seat ")
        })
        .collect();
    assert!(
        !printed.is_empty(),
        "no mk encode line in:\n{}",
        lines(&o).join("\n")
    );
    let mut seen = Vec::new();
    for l in &printed {
        let seat: u8 = l
            .split("for seat ")
            .nth(1)
            .and_then(|r| r.split(':').next())
            .and_then(|n| n.trim().trim_start_matches('@').parse().ok())
            .unwrap_or_else(|| panic!("no seat in {l}"));
        assert_eq!(stubs_of(l), want(seat), "seat {seat}: {l}");
        seen.push(seat);
    }
    // A seat in several shapes is among the lines, so the test can fail.
    assert!(seen.iter().any(|&s| want(s).len() > 1), "{seen:?}");
}
