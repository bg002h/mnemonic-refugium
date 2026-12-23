//! Journeys fix log, items 2-17 (phase JF, errata E51): the library rows.
//! Each batch appends its rows.

use crate::m9_common;

use std::collections::BTreeSet;

use m9_common::{hx, keys};
use mr_codec::eval::Evaluator;
use mr_codec::export as ex;
use mr_codec::hot::{SeatKey, same_seed_groups};
use mr_codec::paths::{Path, Quorum, quorum_text};

/// The most bytes one call's JSON may take: Core's request cap (32 MiB,
/// `MAX_SIZE`) less 4,096 for the JSON-RPC request around it.
const CALL_CAP: usize = ex::CORE_BODY_CAP - 4_096;

#[test]
fn jf4_call_batches_byte_cap() {
    // Owner ruling 2026-10-01 (errata E51 item 4): the printed calls read
    // their JSON through `bitcoin-cli -stdin`, which no shell-argument limit
    // bounds, so a call keeps up to 1,000 main objects (1,000,000 scripts)
    // again. The bytes are bounded by Core's request cap only (spec
    // L10858: "each well under the 32 MiB request cap").
    let obj =
        |i: usize, len: usize| ex::scan_object(&format!("wsh({i}{})", "x".repeat(len)), [0, 999]);
    // 1,200 objects of about 1.3 kB: split by the script count alone.
    let objs: Vec<String> = (0..1_200).map(|i| obj(i, 1_300)).collect();
    assert_eq!(
        ex::call_batches(&objs, ex::QUICK_WINDOW).unwrap(),
        vec![0..1000, 1000..1200]
    );
    // 10,000 probe objects of about 4 kB (a 32-seat descriptor is about
    // 4.5 kB) are 40 MB, past Core's cap: split by bytes, each call as full
    // as the cap lets it be, contiguous, every object once.
    let big: Vec<String> = (0..10_000).map(|i| obj(i, 4_000)).collect();
    let b = ex::call_batches(&big, ex::PROBE_SPAN).unwrap();
    assert_eq!(b.len(), 2, "{b:?}");
    let mut next = 0;
    for r in &b {
        assert_eq!(r.start, next, "contiguous");
        assert!(ex::call_array(&big[r.clone()]).len() <= CALL_CAP);
        next = r.end;
    }
    assert_eq!(next, big.len(), "every object in one call");
    let grown = ex::call_array(&big[b[0].start..=b[0].end]);
    assert!(grown.len() > CALL_CAP);
    // Small objects: the script count bounds a call (1,000 at 1,000
    // scripts each; 10,000 at 100).
    let small: Vec<String> = (0..2_500).map(|i| i.to_string()).collect();
    assert_eq!(
        ex::call_batches(&small, ex::QUICK_WINDOW).unwrap(),
        vec![0..1000, 1000..2000, 2000..2500]
    );
    assert_eq!(
        ex::call_batches(&small, ex::PROBE_SPAN).unwrap(),
        vec![0..2500]
    );
    assert!(ex::call_batches(&[], ex::QUICK_WINDOW).unwrap().is_empty());
}

#[test]
fn jf4_call_batches_oversize_object_refused() {
    // One object whose call alone is past Core's request cap could not run:
    // refused, never printed as a call (review r1-N-1). An object at the
    // cap is one call.
    let at = "a".repeat(CALL_CAP - 2);
    assert_eq!(
        ex::call_batches(&[at], ex::QUICK_WINDOW).unwrap(),
        vec![0..1]
    );
    let huge = vec!["a".repeat(10), "b".repeat(CALL_CAP - 1), "c".to_owned()];
    let e = ex::call_batches(&huge, ex::QUICK_WINDOW).unwrap_err();
    assert_eq!(
        e,
        mr_codec::Error::CallObjectTooLarge {
            bytes: CALL_CAP + 1
        }
    );
    assert_eq!(
        e.to_string(),
        "one scan object makes a call of 33,550,337 bytes, more than the 33,550,336 one Bitcoin Core request may carry (32 MiB, `MAX_SIZE`, less room for the request around it): `export` does not print a call that cannot run"
    );
}

#[test]
fn jf4_stdin_call_printf_form() {
    // Review r3-I-1 (errata E51 item 4): a printed call is one line,
    // `printf '%s\n' '<json>' | bitcoin-cli [<options> ]-stdin <command>`,
    // which bash, zsh, dash and fish all run: `printf` is a builtin in each
    // (no `execve` argument limit), and fish, which has no here-documents,
    // reads single quotes literally but for `\'` and `\\`.
    let objs = vec![
        ex::scan_object(
            "wsh(pk([5bd0c5f2/270028h/1h/0h]tpubX/<0;1>/*))#abcdefgh",
            [0, 999],
        ),
        ex::scan_object("tr(x)", [900, 999]),
    ];
    let json = ex::call_array(&objs);
    assert_eq!(
        ex::stdin_call("", "scantxoutset start", &objs).unwrap(),
        format!("printf '%s\\n' '{json}' | bitcoin-cli -stdin scantxoutset start")
    );
    assert_eq!(
        ex::stdin_call("-rpcwallet=<name>", "importdescriptors", &objs).unwrap(),
        format!("printf '%s\\n' '{json}' | bitcoin-cli -rpcwallet=<name> -stdin importdescriptors")
    );
    // A JSON text holding a `'`, a `\` (a `"` in a descriptor is escaped
    // `\"`) or a line break is refused, never printed as a call.
    for bad in [
        ex::scan_object("wsh(pk(a'b))", [0, 999]),
        ex::scan_object("wsh(pk(a\"b))", [0, 999]),
        ex::scan_object("wsh(pk(a\\b))", [0, 999]),
        "{\"desc\": \"a\nb\"}".to_owned(),
        "{\"desc\": \"a\rb\"}".to_owned(),
    ] {
        let e =
            ex::stdin_call("", "scantxoutset start", &[objs[0].clone(), bad.clone()]).unwrap_err();
        assert_eq!(e, mr_codec::Error::CallNotShellSafe, "{bad}");
    }
    assert_eq!(
        mr_codec::Error::CallNotShellSafe.to_string(),
        "a call's JSON holds a `'`, a `\\` or a line break, which the printed call `printf '%s\\n' '<json>' | bitcoin-cli …` cannot carry in every shell (inside single quotes fish reads `\\'` and `\\\\` as escapes): `export` does not print a call that cannot run"
    );
}

// ---- item 13: the role table's threshold, codec side (review r1-M-1, r1-M-2, r1-N-3) ----

fn ev(text: &str) -> Evaluator {
    let axis = if text.contains("after(") {
        hx(52_560)
    } else {
        m9_common::NONE
    };
    m9_common::ev(text, axis, &[])
}

fn name(k: u8) -> String {
    format!("@{k}")
}

/// `@a,@a+1,…,@b-1` for a template.
fn seat_list(a: u8, b: u8) -> String {
    (a..b).map(name).collect::<Vec<_>>().join(",")
}

/// `@a, @a+1, …, @b-1` as the role table prints a group.
fn seat_text(a: u8, b: u8) -> String {
    (a..b).map(name).collect::<Vec<_>>().join(", ")
}

/// Each path of member (0, 0) with its role-table text, by keys.
fn texts(e: &Evaluator) -> Vec<(BTreeSet<u8>, bool, Option<String>)> {
    e.member_key_sets(0, 0)
        .unwrap()
        .iter()
        .map(|(p, q)| (p.keys.clone(), p.is_lockless(), q.text(&p.keys, &name)))
        .collect()
}

fn text_of(e: &Evaluator, k: &[u8], lockless: bool) -> Option<String> {
    texts(e)
        .into_iter()
        .find(|(ks, l, _)| *ks == keys(k) && *l == lockless)
        .unwrap_or_else(|| panic!("no path {k:?} lockless={lockless}: {:?}", texts(e)))
        .2
}

#[test]
fn jf13_key_sets_one_of_form() {
    // Two 1-of-2 multis side by side: four sets, not the six 2-subsets of
    // four seats, so no threshold form fits.
    let e = ev("wsh(and_v(v:multi(1,@0,@1),multi(1,@2,@3)))");
    assert_eq!(
        text_of(&e, &[0, 1, 2, 3], true).as_deref(),
        Some("one of @0 + @2 or @0 + @3 or @1 + @2 or @1 + @3")
    );
    // A thresh whose one child is an or_i: five 2-sets of four seats (@1
    // and @2 are one child, never both).
    let e = ev("wsh(thresh(2,pk(@0),a:or_i(pk(@1),pk(@2)),s:pk(@3)))");
    assert_eq!(
        text_of(&e, &[0, 1, 2, 3], true).as_deref(),
        Some("one of @0 + @1 or @0 + @2 or @0 + @3 or @1 + @3 or @2 + @3")
    );
    // The same beside a mandatory key: every set needs @0, yet the sets
    // are not every 2-subset of the rest.
    let e = ev("wsh(and_v(v:pk(@0),thresh(2,pk(@1),a:or_i(pk(@2),pk(@3)),s:pk(@4))))");
    assert_eq!(
        text_of(&e, &[0, 1, 2, 3, 4], true).as_deref(),
        Some("one of @0 + @1 + @2 or @0 + @1 + @3 or @0 + @1 + @4 or @0 + @2 + @4 or @0 + @3 + @4")
    );
}

#[test]
fn jf13_key_sets_liana_nests() {
    // Liana's recovery: a 2-of-3 primary, a 1-of-2 thresh after a delay.
    let e = ev("wsh(or_d(multi(2,@0,@1,@2),and_v(v:thresh(1,pkh(@3),a:pkh(@4)),older(52560))))");
    assert_eq!(
        text_of(&e, &[0, 1, 2], true).as_deref(),
        Some("2 of @0, @1, @2")
    );
    assert_eq!(text_of(&e, &[3, 4], false).as_deref(), Some("1 of @3, @4"));
    // A thresh with an `older` child: both keys now, either after it.
    let e = ev("wsh(thresh(2,pk(@0),s:pk(@1),sln:older(144)))");
    assert_eq!(text_of(&e, &[0, 1], true), None);
    assert_eq!(text_of(&e, &[0, 1], false).as_deref(), Some("1 of @0, @1"));
    // A 2-of-2 multi: every key signs, so the role table keeps "with".
    let e = ev("wsh(multi(2,@0,@1))");
    assert_eq!(text_of(&e, &[0, 1], true), None);
    // The owner-heir's single keys: none.
    let e = ev("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))");
    assert_eq!(text_of(&e, &[0], true), None);
}

#[test]
fn jf13_key_sets_past_cap_threshold() {
    // r1-M-1: an 8-of-16 has C(16, 8) = 12,870 sets, past MAX_KEY_SETS,
    // yet it is one multi: "8 of" from the node, never "with".
    const { assert!(12_870 > mr_codec::paths::MAX_KEY_SETS) };
    let e = ev(&format!("wsh(multi(8,{}))", seat_list(0, 16)));
    let ks = e.member_key_sets(0, 0).unwrap();
    assert_eq!(ks.len(), 1);
    assert!(matches!(ks[0].1, Quorum::Groups { .. }), "{:?}", ks[0].1);
    assert_eq!(
        ks[0].1.text(&ks[0].0.keys, &name),
        Some(format!("8 of {}", seat_text(0, 16)))
    );
    // Beside a mandatory key, and as a thresh of single keys.
    let e = ev(&format!(
        "wsh(and_v(v:pk(@0),multi(8,{})))",
        seat_list(1, 17)
    ));
    assert_eq!(
        text_of(&e, &(0..17).collect::<Vec<_>>(), true),
        Some(format!("@0 + 8 of {}", seat_text(1, 17)))
    );
    let subs: Vec<String> = (1..16).map(|k| format!("s:pk(@{k})")).collect();
    let e = ev(&format!("wsh(thresh(8,pk(@0),{}))", subs.join(",")));
    assert_eq!(
        text_of(&e, &(0..16).collect::<Vec<_>>(), true),
        Some(format!("8 of {}", seat_text(0, 16)))
    );
}

#[test]
fn jf13_key_sets_past_cap_no_form() {
    // A thresh with an `older` child past the cap: no k-of form is read
    // from the tree, so the text claims only a quorum over the path's
    // seats.
    let subs: Vec<String> = (1..15).map(|k| format!("s:pk(@{k})")).collect();
    let e = ev(&format!(
        "wsh(thresh(8,pk(@0),{},sln:older(144)))",
        subs.join(",")
    ));
    let all: Vec<u8> = (0..15).collect();
    let want = Some(format!(
        "a quorum over {} (too many signing sets to list)",
        seat_text(0, 15)
    ));
    assert_eq!(text_of(&e, &all, true), want);
    assert_eq!(text_of(&e, &all, false), want);
}

fn path_of(e: &Evaluator, k: &[u8], lockless: bool) -> Path {
    e.member_key_sets(0, 0)
        .unwrap()
        .into_iter()
        .map(|(p, _)| p)
        .find(|p| p.keys == keys(k) && p.is_lockless() == lockless)
        .unwrap()
}

#[test]
fn jf13_min_signers_within_past_cap() {
    // r1-M-1: the `--same-seed` quorum check past the cap asks the tree
    // whether one seed's seats sign a path alone.
    let e = ev(&format!("wsh(multi(8,{}))", seat_list(0, 16)));
    let p = path_of(&e, &(0..16).collect::<Vec<_>>(), true);
    assert_eq!(
        e.min_signers_within(0, &p, &(0..8).collect()).unwrap(),
        Some(8)
    );
    assert_eq!(
        e.min_signers_within(0, &p, &(0..7).collect()).unwrap(),
        None
    );
    // The thresh with an `older` child: eight keys now, seven after it.
    let subs: Vec<String> = (1..15).map(|k| format!("s:pk(@{k})")).collect();
    let e = ev(&format!(
        "wsh(thresh(8,pk(@0),{},sln:older(144)))",
        subs.join(",")
    ));
    let all: Vec<u8> = (0..15).collect();
    let now = path_of(&e, &all, true);
    let later = path_of(&e, &all, false);
    let seven: BTreeSet<u8> = (0..7).collect();
    assert_eq!(e.min_signers_within(0, &now, &seven).unwrap(), None);
    assert_eq!(e.min_signers_within(0, &later, &seven).unwrap(), Some(7));
    assert_eq!(
        e.min_signers_within(0, &now, &(0..8).collect()).unwrap(),
        Some(8)
    );
    // An or_d's two alternatives are two paths: seats of one never sign
    // the other.
    let e = ev("wsh(or_d(multi(2,@0,@1,@2),and_v(v:multi(2,@3,@4),older(52560))))");
    let primary = path_of(&e, &[0, 1, 2], true);
    let heirs = path_of(&e, &[3, 4], false);
    assert_eq!(
        e.min_signers_within(0, &primary, &keys(&[0, 2])).unwrap(),
        Some(2)
    );
    assert_eq!(
        e.min_signers_within(0, &heirs, &keys(&[0, 1, 2])).unwrap(),
        None
    );
    assert_eq!(
        e.min_signers_within(0, &heirs, &keys(&[3, 4])).unwrap(),
        Some(2)
    );
}

#[test]
fn jf13_min_signers_within_path_restriction_and_andor() {
    // r2-s2 I-3: a restricted path counts only its own leaves, so the seats of a
    // sibling alternative with the same lock set never sign it.
    let e = ev("wsh(or_d(multi(2,@0,@1,@2),multi(2,@3,@4,@5)))");
    let left = path_of(&e, &[0, 1, 2], true);
    let right = path_of(&e, &[3, 4, 5], true);
    assert_eq!(
        e.min_signers_within(0, &left, &keys(&[3, 4])).unwrap(),
        None
    );
    assert_eq!(
        e.min_signers_within(0, &right, &keys(&[0, 1])).unwrap(),
        None
    );
    assert_eq!(
        e.min_signers_within(0, &right, &keys(&[3, 4])).unwrap(),
        Some(2)
    );
    // r2-s2 I-4: an andor tree is counted, not refused as unsupported.
    let e = ev("wsh(andor(pk(@0),pk(@1),pk(@2)))");
    let xy = path_of(&e, &[0, 1], true);
    let z = path_of(&e, &[2], true);
    assert_eq!(
        e.min_signers_within(0, &xy, &keys(&[0, 1])).unwrap(),
        Some(2)
    );
    assert_eq!(e.min_signers_within(0, &xy, &keys(&[0, 2])).unwrap(), None);
    assert_eq!(e.min_signers_within(0, &z, &keys(&[2])).unwrap(), Some(1));
}

#[test]
fn jf13_quorum_text_one_of_truncated() {
    // r1-N-3: a long "one of" list stops after eight sets and says how
    // many there are.
    let ring: Vec<BTreeSet<u8>> = {
        let mut v: Vec<BTreeSet<u8>> = (0..10u8).map(|i| keys(&[i, (i + 1) % 10])).collect();
        v.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
        v
    };
    let all = keys(&(0..10).collect::<Vec<_>>());
    assert_eq!(
        quorum_text(&all, &ring, &name).as_deref(),
        Some(
            "one of @0 + @1 or @0 + @9 or @1 + @2 or @2 + @3 or @3 + @4 or @4 + @5 or @5 + @6 or @6 + @7 or … (10 signing sets in all)"
        )
    );
    // Eight sets print in full.
    assert!(!quorum_text(&all, &ring[..8], &name).unwrap().contains('…'));
}

#[test]
fn jf13_same_seed_groups_not_transitive() {
    // r1-N-3: with a fingerprint unknown the test is not transitive. a and
    // c have different fingerprints (two seeds); b, fingerprint unknown,
    // shares a's letter and c's. b may be one seed with either: two
    // groups, a's and c's, never one group of three.
    let fp = |x: u8| Some(bitcoin::bip32::Fingerprint::from([x, 0, 0, 0]));
    let seat = |f, l| SeatKey {
        letter: Some(l),
        fingerprint: f,
        xpub: None,
    };
    let seats = [seat(fp(1), 0), seat(None, 0), seat(fp(2), 0)];
    assert_eq!(same_seed_groups(&seats), vec![vec![0, 1], vec![1, 2]]);
    // Equal fingerprints are transitive: one group.
    let seats = [
        seat(fp(1), 0),
        seat(fp(1), 1),
        seat(fp(1), 2),
        seat(fp(3), 0),
    ];
    assert_eq!(same_seed_groups(&seats), vec![vec![0, 1, 2]]);
}

// ---- item 8: a swapped `--height`/`--time` (journey J5 F5) ----

/// Each network's genesis block time (Bitcoin Core `src/kernel/chainparams.cpp`,
/// `CreateGenesisBlock(nTime, …)` of `CMainParams`, `CTestNetParams`,
/// `SigNetParams`, `CRegTestParams`).
const GENESIS: [(mr_codec::Network, i64); 4] = [
    (mr_codec::Network::Main, 1_231_006_505),
    (mr_codec::Network::Testnet, 1_296_688_602),
    (mr_codec::Network::Signet, 1_598_918_400),
    (mr_codec::Network::Regtest, 1_296_688_602),
];

/// A tip at or past every anchor (mainnet's is 840,000).
const HIGH: i64 = 900_000;

#[test]
fn jf8_check_tip_height_threshold() {
    // A height at or past 500,000,000 is not a block height: Core's
    // LOCKTIME_THRESHOLD (`src/script/script.h`; BIP 65, BIP 113) reads
    // such an nLockTime as a unix time. Refused on every network, with no
    // override, naming the flags to swap.
    use mr_codec::tip::{TipMode, check_tip, genesis_time};
    use mr_codec::{Error, eval::Tip};
    for (net, g) in GENESIS {
        assert_eq!(genesis_time(net), g, "{net}");
        let t = Tip {
            height: 1_759_300_000,
            time: 1_900_000_000,
        };
        let e = check_tip(net, t, TipMode::Refuse).unwrap_err();
        assert!(matches!(e, Error::TipNotAHeight { .. }), "{net}: {e:?}");
        let s = e.to_string();
        assert!(
            s.contains("tip height 1,759,300,000 is not a block height"),
            "{s}"
        );
        assert!(s.contains("500,000,000"), "{s}");
        assert!(s.contains("swap `--height` and `--time`"), "{s}");
        let t = Tip {
            height: 500_000_000,
            ..t
        };
        assert!(matches!(
            check_tip(net, t, TipMode::Refuse),
            Err(Error::TipNotAHeight { .. })
        ));
        // Just below the threshold: not this refusal.
        let t = Tip {
            height: 499_999_999,
            ..t
        };
        assert!(
            !matches!(
                check_tip(net, t, TipMode::Refuse),
                Err(Error::TipNotAHeight { .. })
            ),
            "{net}"
        );
    }
}

#[test]
fn jf8_check_tip_time_before_genesis() {
    // A time before the network's genesis block is no tip's median time
    // past (a swapped pair gives one: J5 F5, "--time 916000").
    use mr_codec::tip::{TipMode, check_tip};
    use mr_codec::{Error, eval::Tip};
    for (net, g) in GENESIS {
        let e = check_tip(
            net,
            Tip {
                height: HIGH,
                time: g - 1,
            },
            TipMode::Refuse,
        )
        .unwrap_err();
        assert!(matches!(e, Error::TipBeforeGenesis { .. }), "{net}: {e:?}");
        let s = e.to_string();
        assert!(s.contains("is before this network's genesis block"), "{s}");
        assert!(s.contains("swap `--height` and `--time`"), "{s}");
        // At the genesis time: not this refusal.
        assert!(
            !matches!(
                check_tip(
                    net,
                    Tip {
                        height: HIGH,
                        time: g
                    },
                    TipMode::Refuse
                ),
                Err(Error::TipBeforeGenesis { .. })
            ),
            "{net}"
        );
    }
    // J5 F5's swapped pair on signet: the height is named first.
    let e = check_tip(
        mr_codec::Network::Signet,
        Tip {
            height: 1_759_300_000,
            time: 916_000,
        },
        TipMode::Refuse,
    )
    .unwrap_err();
    assert!(matches!(e, Error::TipNotAHeight { .. }), "{e:?}");
}

#[test]
fn jf8_check_tip_impossible_warn_only() {
    // `export` runs the tip check as a warning only (spec §7 L8588-8591:
    // recovery is never blocked by it): an impossible tip warns there.
    use mr_codec::guard::Outcome;
    use mr_codec::tip::{TipMode, check_tip};
    let v = check_tip(
        mr_codec::Network::Signet,
        mr_codec::eval::Tip {
            height: 1_759_300_000,
            time: 916_000,
        },
        TipMode::WarnOnly,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Warn);
    assert!(
        v.lines
            .iter()
            .any(|l| l.contains("is not a block height") && l.contains("--height")),
        "{:?}",
        v.lines
    );
    assert!(
        !v.lines.iter().any(|l| l.contains("days old")),
        "{:?}",
        v.lines
    );
}

// ---- item 17: the lock-up window verdict, its epochs in ranges (J5 F2) ----

#[test]
fn jf17_lockup_window_runs_collapsed() {
    // The long-sleep template with the owner after 9,000 blocks from each
    // deposit and @1 after 10,000: a short window at every epoch of the row.
    // One line per pair of paths, its epochs as ranges, its windows as a
    // range (spec §6 L7994-7998 refuses "a lock-up row"; the reorder
    // test's prints merge epochs the same way).
    use mr_codec::guard::{self, Outcome, Verb};
    let e = m9_common::ev(
        m9_common::LONG_SLEEP,
        hx(52_560),
        &["add-wait:9000 keep keep"],
    );
    let c = m9_common::ctx(m9_common::tip(1_200_000), Verb::Create);
    let v = guard::lockup_window_verdict(&e, 1, &c).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(
        v.lines.len() <= 4,
        "{} lines: {:?}",
        v.lines.len(),
        &v.lines[..v.lines.len().min(6)]
    );
    let short: Vec<&String> = v
        .lines
        .iter()
        .filter(|l| l.contains("less than --min-lead"))
        .collect();
    assert!(!short.is_empty(), "{:?}", v.lines);
    for l in &short {
        assert!(l.starts_with("slot 1, epochs 0-"), "{l}");
    }
    assert!(
        v.lines.last().unwrap().starts_with("deposit at least "),
        "{:?}",
        v.lines
    );
}

#[test]
fn jf17_lockup_window_epochs_text_runs() {
    // Review r1-N-3: the epochs of a line are runs of consecutive epochs,
    // split where one is missing, each epoch once, in order.
    use mr_codec::guard::epochs_text;
    assert_eq!(epochs_text(&[0, 1, 2, 5, 7, 8]), "0-2, 5, 7-8");
    assert_eq!(epochs_text(&[0, 5, 6, 7, 100]), "0, 5-7, 100");
    assert_eq!(epochs_text(&[3, 3, 3]), "3");
    assert_eq!(epochs_text(&[9, 8, 8, 7]), "7-9");
}

// ---- item 9: the closing checklist's `mr verify` lines name the card (J7 F1) ----

#[test]
fn jf9_unengraved_verify_lines_name_card() {
    // Spec §6 L8226-8236: the checklist's `mr verify` lines are commands to
    // run; `verify` takes the card (§7 L9864 `mr verify <mr1> …`), so each
    // names it. Review r1-M-1/M-2: by a placeholder that is a plain word in
    // every shell (`<mr1>` is a redirection), MR1_CARD, as `repair`'s
    // NETWORK and DIGEST are, and with the run's `--network`, since a
    // path-convention card read without it is refused (E51 item 10).
    use mr_codec::guard::{self, Unengraved};
    let u = Unengraved {
        set_id: "a1b2c3d4e5f60718".into(),
        digest: "0011223344556677".into(),
        extra_plate_seeds: vec!['B'],
        non_english: Vec::new(),
        replaces_set: false,
        network: mr_codec::Network::Signet,
        passphrase_seeds: Vec::new(),
        closed_heirs: false,
        sealed_heir: false,
        executor_heir: false,
        untied_possible: false,
        device_record: true,
        keys_may_be_empty: false,
        zero_seats: Vec::new(),
        root: false,
        new_roles: false,
        seedless_creator: false,
        one_seed_card: false,
    };
    let lines = guard::unengraved_lines(&u);
    let verify: Vec<&String> = lines.iter().filter(|l| l.contains("`mr verify")).collect();
    assert_eq!(verify.len(), 5, "{lines:?}");
    for l in verify {
        assert!(l.contains("`mr verify MR1_CARD --network signet --"), "{l}");
        assert!(!l.contains("<mr1>"), "{l}");
    }
    assert!(
        lines.contains(
            &"this set is unrecoverable until this card is engraved and `mr verify MR1_CARD \
          --network signet --set-id a1b2c3d4e5f60718 --seeds - --keys \
          \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings, SEEDS_YOU_HOLD every seed your role lists, one seed per line (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), and KEY_1, KEY_2 and so on the record or plate of each seat, one quoted value each"
                .to_owned()
        ),
        "{lines:?}"
    );
    assert!(lines.contains(
        &"each co-signer, and each heir whose card is open, runs `mr verify MR1_CARD --network signet --seeds - \
          --keys THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED) at their kit, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments their kit notes give, each with its flag"
            .to_owned()
    ));
}

// ---- item 11: an ms1 seed typed in its engraved groups (J7 F7) ----

use mr_codec::seeds::{SeedOptions, read_seeds};

/// A public test plate: ms1 `0x00` of 32 bytes of entropy `byte`, `byte+1`, ….
fn ms1_plate(byte: u8) -> String {
    ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Entr((0..32).map(|i| byte.wrapping_add(i)).collect()),
    )
    .expect("ms1")
}

/// `s` in groups of `n` characters joined by `sep`, as `ms encode`'s
/// engraving card prints it (`--group-size`, `--separator`).
fn grouped(s: &str, n: usize, sep: &str) -> String {
    s.as_bytes()
        .chunks(n)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join(sep)
}

fn fp_of(inputs: &[&str]) -> Vec<String> {
    read_seeds(inputs, &SeedOptions::default())
        .unwrap_or_else(|e| panic!("{e}"))
        .seeds
        .iter()
        .map(|s| s.master_fingerprint().to_string())
        .collect()
}

#[test]
fn jf11_ms1_engraved_groups_read() {
    // `ms encode`'s engraving card groups the string (default 5 characters,
    // space; or hyphen), and ms-cli strips display separators on intake; a
    // plate retyped as engraved reads as its unbroken string. Upper case is
    // BIP 93's handwritten form ("MUST be entirely uppercase or entirely
    // lowercase").
    let plain = ms1_plate(7);
    let want = fp_of(&[&plain]);
    for n in [4, 5, 8] {
        for sep in [" ", "-", "  ", " - ", "\n", "\t"] {
            let g = grouped(&plain, n, sep);
            assert_eq!(fp_of(&[&g]), want, "{n} {sep:?}");
            let up = grouped(&plain.to_uppercase(), n, sep);
            assert_eq!(fp_of(&[&up]), want, "upper {n} {sep:?}");
        }
    }
}

#[test]
fn jf11_ms1_comma_groups_joined() {
    // `--separator comma` groups with commas, and `--seeds` splits on
    // commas: the pieces that follow an ms1 piece, each a run of bech32
    // characters with no space (never a seed by itself), are its groups.
    let a = ms1_plate(7);
    let b = ms1_plate(90);
    let want = fp_of(&[&a, &b]);
    let ga = grouped(&a, 5, ",");
    let gb = grouped(&b, 5, ",");
    let joined = format!("{ga},{gb}");
    let pieces: Vec<&str> = joined.split(',').collect();
    assert_eq!(fp_of(&pieces), want);
    // Words after a comma-grouped plate stay a seed of their own.
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                 abandon abandon about";
    let mut with_words: Vec<&str> = ga.split(',').collect();
    with_words.push(words);
    let s = read_seeds(&with_words, &SeedOptions::default()).unwrap();
    assert_eq!(s.seeds.len(), 2);
    assert_eq!(s.at_position(2).map(|x| x.word_count()), Some(12));
}

#[test]
fn jf11_ms1_grouped_refusal_no_echo() {
    // A typo in a grouped plate is refused as the unbroken one is; no
    // group of it is quoted (errata E47: a secret is never echoed).
    let plain = ms1_plate(7);
    let mut bad: Vec<char> = plain.chars().collect();
    let i = 20;
    bad[i] = if bad[i] == 'q' { 'p' } else { 'q' };
    let bad: String = bad.into_iter().collect();
    let g = grouped(&bad, 5, " ");
    let e = read_seeds(&[&g], &SeedOptions::default())
        .expect_err("refused")
        .to_string();
    assert!(e.starts_with("seed 1: "), "{e}");
    assert!(!e.contains("string length"), "{e}");
    for grp in g.split(' ').skip(1) {
        if grp.len() >= 4 {
            assert!(!e.contains(grp), "{grp} echoed in {e}");
        }
    }
    // Mixed case stays refused (BIP 93).
    let k = plain[3..]
        .find(|c: char| c.is_ascii_lowercase())
        .expect("a letter")
        + 3;
    let mut mixed = plain.clone();
    mixed.replace_range(k..=k, &plain[k..=k].to_uppercase());
    assert!(read_seeds(&[&grouped(&mixed, 5, " ")], &SeedOptions::default()).is_err());
}

// ---- review r1 of items 9, 10, 11 (whole-diff-mr-JF-items-9-10-11-r1) ----

#[test]
fn jf11_ms1_short_groups_read() {
    // Review r1-N-2: ms-cli takes any `--group-size`; at 1 and 2 the plate
    // never starts with a contiguous `ms1`, and is still read as the plate,
    // with a space, a hyphen or a comma between the groups.
    let plain = ms1_plate(7);
    let want = fp_of(&[&plain]);
    for n in [1, 2, 3] {
        for sep in [" ", "-", " - "] {
            let g = grouped(&plain, n, sep);
            assert_eq!(fp_of(&[&g]), want, "{n} {sep:?}");
            let up = grouped(&plain.to_uppercase(), n, sep);
            assert_eq!(fp_of(&[&up]), want, "upper {n} {sep:?}");
        }
        let g = grouped(&plain, n, ",");
        let pieces: Vec<&str> = g.split(',').collect();
        assert_eq!(fp_of(&pieces), want, "{n} comma");
        // Two plates, comma-grouped, one after the other.
        let b = ms1_plate(90);
        let two = format!("{g},{}", grouped(&b, n, ","));
        let pieces: Vec<&str> = two.split(',').collect();
        assert_eq!(fp_of(&pieces), fp_of(&[&plain, &b]), "{n} two");
    }
}

#[test]
fn jf11_ms1_mixed_case_fixed_text() {
    // Review r1-N-3: a plate that mixes cases is refused with a fixed text,
    // quoting no character of it (errata E47; BIP 93: "entirely uppercase
    // or entirely lowercase").
    let plain = ms1_plate(7).to_uppercase();
    let mut g: Vec<String> = grouped(&plain, 4, ",")
        .split(',')
        .map(String::from)
        .collect();
    let k = (2..g.len())
        .find(|&k| g[k].chars().any(|c| c.is_ascii_alphabetic()))
        .expect("a group with a letter");
    g[k] = g[k].to_lowercase();
    let pieces: Vec<&str> = g.iter().map(String::as_str).collect();
    let e = read_seeds(&pieces, &SeedOptions::default())
        .expect_err("refused")
        .to_string();
    assert_eq!(
        e,
        "seed 1: the plate mixes upper and lower case (BIP 93: a codex32 string is entirely \
         one or the other): type it again in one case: all lower case, as `ms encode` \
         prints it"
    );
}

#[test]
fn jf17_lockup_window_one_epoch_two_paths() {
    // Review r1-N-4: two paths with the same keys (@2 and @3 by `older()`,
    // and by `after()`), both short at the one epoch of the row (a delta so
    // long that epoch 1's `after()` would pass the height range): one line,
    // "epoch 0", its windows as a range, never "epochs 0".
    use mr_codec::guard::{self, Outcome, Verb};
    let e = m9_common::ev(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),thresh(3,pk(@2),s:pk(@3),sln:older(10500),sln:after(1260000)))))",
        hx(498_800_000),
        &["add-wait:9000 keep keep"],
    );
    let c = m9_common::ctx(m9_common::tip(1_250_000), Verb::Create);
    let v = guard::lockup_window_verdict(&e, 1, &c).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(
        v.lines.contains(
            &"slot 1, epoch 0: the @0 path opens 1,000 to 1,500 blocks before the @2, @3 path, \
              less than --min-lead"
                .to_owned()
        ),
        "{:?}",
        v.lines
    );
    assert!(
        !v.lines.iter().any(|l| l.contains("epochs")),
        "{:?}",
        v.lines
    );
}

#[test]
fn jf10_coin_type_warns_not_refuses() {
    // Review r1-I-2 (plan D7: "Read-side verbs work on any network"; spec
    // §7 L8541-8546): a card whose explicit paths carry the other network's
    // coin type is read on the network given, with a warning naming the
    // coin type and the network; a path-convention card read with no
    // `--network` is still refused.
    use mr_codec::Network;
    use mr_codec::card::Warning;
    let w = Warning::CoinType {
        coin: 0,
        network: Network::Signet,
        given: true,
        rerun: mr_codec::plates::Rerun::Bare,
    };
    assert_eq!(
        w.to_string(),
        "this card's origin paths carry coin type 0' (mainnet), but --network is signet: the \
         card is read on signet, as given; if the wallet is on mainnet, rerun with `--network \
         main`"
    );
    let w = Warning::CoinType {
        coin: 1,
        network: Network::Main,
        given: false,
        rerun: mr_codec::plates::Rerun::Bare,
    };
    assert_eq!(
        w.to_string(),
        "this card's origin paths carry coin type 1' (signet, testnet and regtest), but \
         --network is main (the default): the card is read on main; if the wallet is on \
         signet, testnet or regtest, rerun with `--network signet`, `--network testnet` or \
         `--network regtest`"
    );
}

// ---- review r2-N-3 of items 12, 15, 16: a remedy's flag fragment in capitals ----

/// The backquoted spans of `text`.
fn spans(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

#[test]
fn jf9_remedy_fragments_capital_placeholders() {
    // Review r2-N-3 of items 12, 15, 16 (errata E51, "printed placeholders
    // in capitals"): a remedy's flag fragment whose every placeholder is one
    // value to fill in is pasteable, so it names it in capitals (`<` and `>`
    // are redirections); a grammar (alternatives, optional parts, a seat
    // variable `@j`) keeps `<…>`.
    use mr_codec::Error;
    let texts = [
        Error::SeedWordsAmbiguous {
            n: 3,
            lists: "English, French".into(),
        }
        .to_string(),
        Error::SeedWordsLetterAmbiguous {
            n: 3,
            lists: "English, French".into(),
            letters: "K and L".into(),
        }
        .to_string(),
        Error::SeedMergeLetters {
            first: 2,
            n: 3,
            a: 'A',
            b: 'B',
        }
        .to_string(),
        Error::PassphraseLetter {
            letter: 'A',
            count: 2,
        }
        .to_string(),
        Error::UpgradeNoWitness("@0, @1".into()).to_string(),
        mr_codec::plates::stub_advice(mr_codec::plates::SeatVerb::Upgrade, 2),
    ];
    for t in &texts {
        for s in spans(t) {
            assert!(!s.contains('<') && !s.contains('>'), "{s:?} in {t}");
        }
    }
    assert!(
        texts[0].ends_with("add `--seed-language 3=LANGUAGE`"),
        "{}",
        texts[0]
    );
    assert!(
        texts[1].ends_with("add `--seed-language 3=LANGUAGE`"),
        "{}",
        texts[1]
    );
    assert!(
        texts[2].contains("with `--seed-language N=LANGUAGE`"),
        "{}",
        texts[2]
    );
    assert!(
        texts[3].ends_with("give it by position, `--passphrase N=`"),
        "{}",
        texts[3]
    );
    assert!(
        texts[4].contains(
            "`--witness-md1 KEYED_MD1`, `--witness-descriptor DESCRIPTOR` or `--funded-address ADDRESS --index I`"
        ),
        "{}",
        texts[4]
    );
    assert!(
        texts[5].ends_with("`--funded-address ADDRESS --index I`"),
        "{}",
        texts[5]
    );
}

// ---- fix-list Minors and Nits (errata E51 "fix-list Minors and Nits") ----

#[test]
fn jfm_msg_hot_search_names_retire_child() {
    // J6 F5: "let the search take another child" names `--retire-child`.
    let e = mr_codec::Error::HotChildOnSiblingSeat {
        words: 24,
        index: 1,
        parent: 'C',
        id: "2c38fd11".into(),
        seat: 0,
    };
    assert!(
        e.to_string()
            .ends_with("let the search take another child: pass `--retire-child C/24/1`"),
        "{e}"
    );
}

#[test]
fn jfm_msg_horizon_refusal_names_export_range() {
    // J2 F17: where `export`'s range at the tip passes the hand-out limit,
    // the refusal says why.
    let e = m9_common::ev(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(952560))))",
        hx(26_280),
        &[],
    );
    let t = m9_common::tip(928_800);
    let v = mr_codec::guard::beyond_horizon_verdict(&e, 23, t, 10);
    assert_eq!(v.lines.len(), 2, "{:#?}", v.lines);
    assert!(
        v.lines[1].starts_with("`export` at this tip scans epochs 0 … 2"),
        "{:#?}",
        v.lines
    );
}

// ---- fix-list Nits (errata E51 "fix-list Minors and Nits") ----

#[test]
fn jfn_capacity_refusal_sums() {
    // J2 F13: the parts sum to the content (the header's part carries the
    // pad), the excess is said, and the fingerprint lever's size.
    let e = mr_codec::Error::CardOverCapacity {
        content_bytes: 3_108,
        header_bytes: 1_197,
        payload_bytes: 1_911,
        fingerprints: true,
    };
    assert_eq!(
        e.to_string(),
        "this card's content is 3,108 bytes (header and pad 1,197 bytes, payload P 1,911 bytes), 228 bytes over the chunked capacity of 64 × 45 = 2,880 bytes: shrink the slot table (fewer rows or the `classic` preset), or leave out the Fingerprints TLV (4 bytes a seat) with `--no-fingerprints`"
    );
}
