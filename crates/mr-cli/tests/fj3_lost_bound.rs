//! FIX_xr_lost_bound (s13 I-1): `lost-or-stolen` on large cards. AT38's
//! smallest signing set and AT48's \<letters\> walk the seat sets of the
//! fewest size one at a time instead of building every subset (spec §5f
//! *AT38*, *AT48*), so a 32-seat (`MAX_SEATS`) card answers; AT48 lists
//! at most 9 sets and cuts 10 or more to the first 8 and a count. Every
//! card is `tr(NUMS, …)`, made by `mr create`, seat j the seed tagged
//! j % 16, with `--same-seed` past 16 seats (a seed at seats j and j + 16).

use crate::fj3_common::h_at48_lines;
use crate::m11_common::*;
use crate::m13a_common as c13;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::lost::{At, openings, shortfall};
use std::collections::BTreeSet;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// The bound every row here gives the verb or the call.
const BOUND: Duration = Duration::from_secs(60);

/// `tr(NUMS, body)` with `n` seats, made by `mr create`: the card and its
/// strings.
fn card(body: &str, n: usize) -> (mr_codec::card::Card, Vec<String>) {
    let mut c = c13::Cr::new(&format!("tr({NUMS},{body})"));
    c.owners = (0..n)
        .map(|j| SeedSpec::tag((j % 16) as u8, c13::TAG))
        .collect();
    if n > 16 {
        c = c.with(&["--same-seed"]);
    }
    if body.contains("older(") {
        c = c.with(&["--hot-cold-seed"]);
    }
    let o = c.run();
    assert_eq!(o.status.code(), Some(0), "create:\n{}", all(&o));
    (c13::minted(&o, Network::Testnet), c13::card_strings(&o))
}

/// "@a,…,@(b-1)".
fn keys(a: usize, b: usize) -> String {
    (a..b)
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn tip() -> mr_codec::eval::Tip {
    mr_codec::eval::Tip {
        height: TIP.0,
        time: TIP.1,
    }
}

/// `f` on its own thread, its answer within [`BOUND`] (else the row fails
/// with `what`).
fn within<T: Send + 'static>(what: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(BOUND) {
        Ok(x) => x,
        Err(_) => panic!("{what} did not answer within 60 s"),
    }
}

// ---- the bound (s13 I-1) ---------------------------------------------------

#[test]
fn fj3_lost_bound_openings_32_seats() {
    let (card, _) = card(&format!("multi_a(16,{})", keys(0, 32)), 32);
    let seats: BTreeSet<u8> = (1..32u8).collect();
    let o = within("lost::openings on a 32-seat multi_a(16) card", move || {
        openings(&card, 0, &seats, At::Zero, tip()).map(|o| o.signers)
    });
    assert_eq!(
        o,
        Some((1..17u8).collect()),
        "the lowest 16 surviving seats"
    );
}

#[test]
fn fj3_lost_bound_over_openings_32_seats() {
    let body = format!(
        "thresh(2,multi_a(16,{}),a:pk(@31),sln:older(100))",
        keys(0, 31)
    );
    let (card, _) = card(&body, 32);
    let q = card.evaluator().member_key_sets(0, 0).expect("key sets");
    assert!(
        q.iter()
            .any(|(_, q)| matches!(q, mr_codec::paths::Quorum::Over)),
        "{q:?}"
    );
    let seats: BTreeSet<u8> = (1..32u8).collect();
    let o = within("lost::openings on a 32-seat Quorum::Over card", move || {
        openings(&card, 0, &seats, At::Zero, tip()).map(|o| o.signers)
    });
    assert!(o.is_some(), "the survivors sign a path");
}

#[test]
fn fj3_lost_bound_tie_past_cap() {
    // {1 of @0…@15} and {10 of @16…@31}: more than MAX_KEY_SETS key sets,
    // and the first 4,096 11-seat sets in seat order hold two or more of
    // @0…@15, so none signs: the set is the one left by dropping seats from
    // the highest while the rest still sign with 11.
    let body = format!(
        "and_v(v:multi_a(1,{}),multi_a(10,{}))",
        keys(0, 16),
        keys(16, 32)
    );
    let (card, _) = card(&body, 32);
    let q = card.evaluator().member_key_sets(0, 0).expect("key sets");
    assert!(
        q.iter()
            .all(|(_, q)| !matches!(q, mr_codec::paths::Quorum::Sets(_))),
        "{q:?}"
    );
    let seats: BTreeSet<u8> = (0..32u8).collect();
    let o = within("lost::openings past the cap", move || {
        openings(&card, 0, &seats, At::Zero, tip()).map(|o| o.signers)
    });
    assert_eq!(o, Some([0u8].into_iter().chain(16..26).collect()));
}

#[test]
fn fj3_lost_bound_tie_past_cap_fewest() {
    // {16 of @0…@28} and {3 of @29…@31}: past the cap, and the 3-seat set is
    // the fewest: the greedy drops seats from the highest only while the
    // rest still sign with 3, so it keeps {29, 30, 31} (dropping while the
    // rest merely sign would leave 16 seats).
    let body = format!(
        "thresh(1,multi_a(16,{}),a:multi_a(3,{}))",
        keys(0, 29),
        keys(29, 32)
    );
    let (card, _) = card(&body, 32);
    let q = card.evaluator().member_key_sets(0, 0).expect("key sets");
    assert!(
        q.iter()
            .all(|(_, q)| !matches!(q, mr_codec::paths::Quorum::Sets(_))),
        "{q:?}"
    );
    let seats: BTreeSet<u8> = (0..32u8).collect();
    let o = within("lost::openings past the cap, fewest seats", move || {
        openings(&card, 0, &seats, At::Zero, tip()).map(|o| o.signers)
    });
    assert_eq!(o, Some([29u8, 30, 31].into_iter().collect()));
}

#[test]
fn fj3_lost_bound_walk_later_combination() {
    // The renumbered row's shape on 30 seats: {4 of @1…@20} and {@0 with 3
    // of @21…@29} are more than MAX_KEY_SETS key sets; the first 4-subset in
    // seat order that signs is {0, 21, 22, 23}, the 3,571st, so the walk
    // finds it before the cap (past it the greedy would give {1, 2, 3, 4}).
    let s0 = format!("tr({NUMS},multi_a(2,{}))", keys(0, 30));
    let s1 = format!(
        "tr({NUMS},thresh(1,multi_a(4,{}),a:and_b(pk(@0),a:multi_a(3,{}))))",
        keys(1, 21),
        keys(21, 30)
    );
    let mut c = c13::Cr::new(&s0);
    c.owners = (0..30)
        .map(|j| SeedSpec::tag((j % 16) as u8, c13::TAG))
        .collect();
    c = c.with(&["--same-seed"]);
    c.table = Vec::new();
    let mut a = c.args();
    a[1] = "--shapes".to_owned();
    a.insert(2, crate::fj1_common::shapes(&[&s0, &s1]));
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(&a)
        .output()
        .expect("run mr");
    assert_eq!(o.status.code(), Some(0), "create:\n{}", all(&o));
    let card = c13::minted(&o, Network::Testnet);
    let seats: BTreeSet<u8> = (0..30u8).collect();
    let o = within("lost::openings, a signing set before the cap", move || {
        openings(&card, 1, &seats, At::Zero, tip()).map(|o| o.signers)
    });
    assert_eq!(o, Some([0u8, 21, 22, 23].into_iter().collect()));
}

#[test]
fn fj3_lost_bound_internal_key_gone() {
    // tr(@0, pk(@1)): the key path signs with @0 alone, the script path
    // with @1 alone; without its own key neither signs (AT38's
    // `min_signers_within` reads the key path from the internal key's seat).
    let mut c = c13::Cr::new("tr(@0,pk(@1))");
    c.owners = (0..2).map(|j| SeedSpec::tag(j as u8, c13::TAG)).collect();
    let o = c.run();
    assert_eq!(o.status.code(), Some(0), "create:\n{}", all(&o));
    let card = c13::minted(&o, Network::Testnet);
    let ev = card.evaluator();
    let paths = ev.member_paths(0, 0).expect("paths");
    let key = paths.iter().find(|p| p.key_path).expect("the key path");
    let script = paths.iter().find(|p| !p.key_path).expect("the script path");
    let at = |p: &mr_codec::paths::Path, s: &[u8]| {
        let g: BTreeSet<u8> = s.iter().copied().collect();
        ev.min_signers_within(0, p, &g).expect("answers")
    };
    assert_eq!(at(key, &[1]), None, "the key path without @0");
    assert_eq!(at(key, &[0]), Some(1));
    assert_eq!(at(script, &[0]), None, "the script path without @1");
    assert_eq!(at(script, &[1]), Some(1));
}

#[test]
fn fj3_lost_bound_tie_past_cap_renumbered() {
    let s0 = format!("tr({NUMS},multi_a(2,{}))", keys(0, 32));
    let s1 = format!(
        "tr({NUMS},thresh(1,multi_a(4,{}),a:and_b(pk(@0),a:multi_a(3,{}))))",
        keys(1, 21),
        keys(21, 32)
    );
    let mut c = c13::Cr::new(&s0);
    c.owners = (0..32)
        .map(|j| SeedSpec::tag((j % 16) as u8, c13::TAG))
        .collect();
    c = c.with(&["--same-seed"]);
    c.table = Vec::new();
    let mut a = c.args();
    a[1] = "--shapes".to_owned();
    a.insert(2, crate::fj1_common::shapes(&[&s0, &s1]));
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(&a)
        .output()
        .expect("run mr");
    assert_eq!(o.status.code(), Some(0), "create:\n{}", all(&o));
    let card = c13::minted(&o, Network::Testnet);
    let seats: BTreeSet<u8> = (0..32u8).collect();
    let o = within("lost::openings on a renumbered shape", move || {
        openings(&card, 1, &seats, At::Zero, tip()).map(|o| o.signers)
    });
    assert_eq!(o, Some((1..5u8).collect()));
}

#[test]
fn fj3_lost_bound_shortfall_32_seats() {
    let (card, _) = card(&format!("multi_a(16,{})", keys(0, 32)), 32);
    let draw: BTreeSet<u8> = (0..32u8).collect();
    let x = within("lost::shortfall on a 32-seat multi_a(16) card", move || {
        shortfall(&card, 0, &BTreeSet::new(), &draw, tip())
    })
    .expect("the seats sign the multi_a");
    assert_eq!(x.alternatives.len(), mr_codec::paths::MAX_KEY_SETS);
    assert_eq!(x.alternatives[0], (0..16u8).collect::<BTreeSet<u8>>());
    assert_eq!(
        x.alternatives[1],
        (0..15u8).chain([16]).collect::<BTreeSet<u8>>(),
        "in ascending order of their seats"
    );
}

#[test]
fn fj3_lost_bound_shortfall_sparse_32_seats() {
    let body = format!(
        "and_v(v:multi_a(1,{}),multi_a(13,{}))",
        keys(0, 16),
        keys(16, 32)
    );
    let (card, _) = card(&body, 32);
    let draw: BTreeSet<u8> = (1..32u8).filter(|j| *j != 16).collect();
    let x = within("lost::shortfall on a sparse 32-seat card", move || {
        shortfall(&card, 0, &BTreeSet::new(), &draw, tip())
    })
    .expect("the seats sign the path");
    assert_eq!(x.alternatives.len(), 1575);
    assert_eq!(
        x.alternatives[0],
        [1u8].into_iter().chain(17..30).collect::<BTreeSet<u8>>()
    );
}

#[test]
fn fj3_lost_bound_shortfall_held_key() {
    let body = format!("and_v(v:pk(@0),multi_a(8,{}))", keys(1, 17));
    let (card, _) = card(&body, 17);
    let u: BTreeSet<u8> = [0u8, 2, 3, 4, 5, 6, 7].into_iter().collect();
    let draw: BTreeSet<u8> = (8..17u8).collect();
    let x = within("lost::shortfall with a held single key", move || {
        shortfall(&card, 0, &u, &draw, tip())
    })
    .expect("the seats sign the path");
    assert_eq!(x.alternatives.len(), 36, "{:?}", x.alternatives.first());
    assert_eq!(
        x.alternatives[0],
        [8u8, 9].into_iter().collect::<BTreeSet<u8>>()
    );
}

/// `mr lost-or-stolen <strings> <items> --network testnet --height H
/// --time T`, killed past [`BOUND`] (the row then fails).
fn los_within(strings: &[String], items: &str) -> Output {
    let mut a: Vec<String> = vec!["lost-or-stolen".to_owned()];
    a.extend(strings.iter().cloned());
    a.extend(items.split_whitespace().map(str::to_owned));
    a.extend(["--network".to_owned(), "testnet".to_owned()]);
    a.extend(tip_args());
    let child = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(&a)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run mr");
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    match rx.recv_timeout(BOUND) {
        Ok(o) => o.expect("mr's output"),
        Err(_) => {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
            panic!("mr lost-or-stolen did not answer within 60 s")
        }
    }
}

/// AT48's one line of a run (one compromised shape).
#[track_caller]
fn at48(o: &Output) -> String {
    assert_eq!(o.status.code(), Some(0), "{}", all(o));
    let v = h_at48_lines(o);
    assert_eq!(v.len(), 1, "{}", all(o));
    v[0].clone()
}

// ---- AT48's <letters> -------------------------------------------------------

#[test]
fn fj3_at48_letters_nine_in_full() {
    let (_, s) = card(&format!("multi_a(1,{})", keys(0, 10)), 10);
    assert_eq!(
        at48(&los_within(&s, "ms1@0 --held none")),
        "you cannot sweep shape 0 now with the seeds you hold. With B or C or D or E or F or G or H or I or J as well (from their holders or the estate), you can sweep it now by its 1 of {A, B, C, D, E, F, G, H, I, J} path."
    );
}

#[test]
fn fj3_at48_letters_cut_one_seat() {
    let (_, s) = card(&format!("multi_a(1,{})", keys(0, 11)), 11);
    assert_eq!(
        at48(&los_within(&s, "ms1@0 --held none")),
        "you cannot sweep shape 0 now with the seeds you hold. With B or C or D or E or F or G or H or I or one of 2 other seats as well (from their holders or the estate), you can sweep it now by its 1 of {A, B, C, D, E, F, G, H, I, J, K} path."
    );
}

#[test]
fn fj3_at48_letters_cut_thousands() {
    let (_, s) = card(&format!("multi_a(5,{})", keys(0, 15)), 15);
    assert_eq!(
        at48(&los_within(&s, "ms1@0 --held none")),
        "you cannot sweep shape 0 now with the seeds you hold. With B, C, D, E and F or B, C, D, E and G or B, C, D, E and H or B, C, D, E and I or B, C, D, E and J or B, C, D, E and K or B, C, D, E and L or B, C, D, E and M or one of 1,994 other sets of 5 seats as well (from their holders or the estate), you can sweep it now by its 5 of {A, B, C, D, E, F, G, H, I, J, K, L, M, N, O} path."
    );
}

#[test]
fn fj3_at48_letters_cut_held_seats() {
    let (_, s) = card(&format!("multi_a(8,{})", keys(0, 16)), 16);
    assert_eq!(
        at48(&los_within(&s, "ms1@0 --held @1,@2,@3,@4,@5,@6")),
        "you cannot sweep shape 0 now with the seeds you hold. With H and I or H and J or H and K or H and L or H and M or H and N or H and O or H and P or one of 28 other sets of 2 seats as well (from their holders or the estate), you can sweep it now by its 8 of {A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P} path."
    );
}

#[test]
fn fj3_at48_letters_cut_at_cap() {
    let (_, s) = card(&format!("multi_a(16,{})", keys(0, 32)), 32);
    let first = "B, C, D, E, F, G, H, I, J, K, L, M, N, O, P and";
    let sets: Vec<String> = ["B", "C", "D", "E", "F", "G", "H", "I"]
        .iter()
        .map(|l| format!("{first} {l}"))
        .collect();
    assert_eq!(
        at48(&los_within(&s, "ms1@0 --held none")),
        format!(
            "you cannot sweep shape 0 now with the seeds you hold. With {} or one of at least 4,088 other sets of 16 seats as well (from their holders or the estate), you can sweep it now by its 16 of {{A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P}} path.",
            sets.join(" or ")
        )
    );
}
