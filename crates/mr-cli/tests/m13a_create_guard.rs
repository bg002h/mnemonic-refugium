//! M13a stage 2: `mr create`'s guardrails and table prints (spec §4, §5,
//! §5a, §5b, §6, §7 `create` and its presets): every refusal names its
//! override flag; the own-wallet marks and the open-consent bit; the table,
//! its rows against the units, the scan cost, each slot's end and the
//! earliest epoch; the spending cost and minimum deposit; the signer
//! warnings (Jade, key caps, bare NUMS, the internal-key notice); the
//! preset privacy print and the preset weight vectors.
//!
//! Every key is a record of a public test seed (see `m13a_common`).

use crate::m11_common;
use crate::m13a_common;

use std::str::FromStr;

use m11_common::*;
use m13a_common::*;
use mr_codec::Network;
use mr_codec::header::OwnMark;

/// The OH card with Δ = 52,560 blocks.
fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

/// A rows file.
fn rows(name: &str, text: &str) -> String {
    // One file per call: tests run in parallel and may write one name.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    scratch(
        &format!("m13a-guard-{name}-{}-{k}.rows", std::process::id()),
        text,
    )
}

/// Asserts a guardrail refusal: exit 8 (errata E105), the text, and its override flag.
#[track_caller]
fn refused(o: &std::process::Output, text: &str, flag: &str) {
    code(o, 8);
    has(o, text);
    has(o, &format!("override: {flag}"));
    has(o, "why: ");
}

// ---- consents -----------------------------------------------------------------

#[test]
fn m13a_create_flag_accept_deadline() {
    // A shift of −5 epochs puts the heir's lock before the tip.
    let f = rows("shiftneg", "keep shift:-5\n");
    let o = oh().table(&["--slots", &f]).run();
    refused(
        &o,
        "`--slots` line 1 (slot 1), epoch 0: deadline: height 997,200 (reached): already past",
        "--accept-deadline",
    );
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--accept-deadline"])
        .run();
    ok(&o);
    has(&o, "slot 1, epoch 0: deadline: height 997,200");
    // Every deadline of the first receivable epoch is printed with a date.
    has(
        &o,
        "slot 0, epoch 0: deadline: height 1,260,000 (estimated between 2034-11-27 and 2035-05-26)",
    );
}

#[test]
fn m13a_create_flag_far_slot() {
    let f = rows("shift6", "keep shift:6\n");
    let o = oh().table(&["--slots", &f]).run();
    refused(
        &o,
        "`--slots` line 1 (slot 1): the @1 path opens 5.4 years later than at slot 0, estimated between 2040-08-07 and 2041-09-11 (block 1,575,360), epoch 0",
        "--far-slot",
    );
    let o = oh().table(&["--slots", &f]).with(&["--far-slot"]).run();
    ok(&o);
    // Every row prints each path's opening at the first receivable epoch.
    has(
        &o,
        "slot 1: the @1 path is estimated to open between 2040-08-07 and 2041-09-11 (block 1,575,360)",
    );
    has(
        &o,
        "slot 0: the @1 path is estimated to open between 2034-11-27 and 2035-05-26 (block 1,260,000)",
    );
}

/// A template whose heir deadline is 10,000 blocks ahead, and a row that
/// locks the owner's path for 7,000: a lock-up whose window is 3,000 blocks.
fn lockup() -> Cr {
    Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))")
        .with(&["--delta-blocks", "52560", "--reorder-slot"])
        .table(&["--slots", &rows("aw", "add-wait:7000 keep\n")])
}

#[test]
fn m13a_create_flag_lockup_slot() {
    let o = lockup().run();
    refused(
        &o,
        "`--slots` line 1 (slot 1) is a lock-up: no path spends without a lock, while slot 0 has one",
        "--lockup-slot",
    );
    // The refusal prints when each path opens.
    has(
        &o,
        "the @0 path is estimated to open between 2030-05-02 and 2030-05-07 (block 1,007,000)",
    );
    has(
        &o,
        "the @1 path is estimated to open between 2030-05-22 and 2030-05-29 (block 1,010,000)",
    );
}

#[test]
fn m13a_create_flag_lockup_no_window() {
    let o = lockup().with(&["--lockup-slot"]).run();
    refused(
        &o,
        "`--slots` line 1 (slot 1), epoch 0: the @0 path opens 3,000 blocks before the @1 path, less than --min-lead",
        "--lockup-no-window",
    );
    let o = lockup()
        .with(&["--lockup-slot", "--lockup-no-window"])
        .run();
    ok(&o);
    // The smallest safe gap, per lock-up row.
    has(&o, "deposit at least 84 days before the deadline");
}

#[test]
fn m13a_create_flag_reorder_slot() {
    // A row whose heir path opens before the owner's (spec §6).
    let c = Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))")
        .with(&[
            "--delta-blocks",
            "52560",
            "--lockup-slot",
            "--lockup-no-window",
        ])
        .table(&["--slots", &rows("aw2", "add-wait:7000 keep\n")]);
    let o = c.run();
    refused(
        &o,
        "`--slots` line 1 (slot 1): the order of paths changes",
        "--reorder-slot",
    );
    has(
        &o,
        "the @1 path opens before the @0 path, which opens first at slot 0",
    );
    ok(&c.with(&["--reorder-slot"]).run());
}

/// `3of5-2heirs` with `classic` needs `--reorder-slot` (spec §7 presets).
#[test]
fn m13a_create_classic_3of5_needs_reorder() {
    let c = Cr::preset("3of5-2heirs").table(&["--preset", "classic"]);
    let o = c.run();
    refused(&o, "the order of paths changes", "--reorder-slot");
    ok(&c.with(&["--reorder-slot"]).run());
}

#[test]
fn m13a_create_vec_min_lead6_reorder_refused() {
    // Spec §6 (r37 N-1): P = and_v(v:pk(@0),older(900)), Q =
    // and_v(v:pk(@1),and_v(v:after(h + 2360),older(4195476))), the row
    // set-wait:1000 on P's older(), `--min-lead 6`: every closure vertex a
    // tie, the centroid inverts.
    let t = "wsh(or_i(and_v(v:pk(@0),older(900)),and_v(v:pk(@1),and_v(v:after(1002360),older(4195476)))))";
    let c = Cr::new(t)
        .with(&["--min-lead", "6", "--delta-blocks", "65536"])
        .table(&["--slots", &rows("sw", "set-wait:1000 keep\n")]);
    let o = c.run();
    refused(
        &o,
        "`--slots` line 1 (slot 1): the order of paths changes",
        "--reorder-slot",
    );
    has(
        &o,
        "the @1 path opens before the @0 path, which opens first at slot 0: epochs 0",
    );
    ok(&c.with(&["--reorder-slot"]).run());
}

#[test]
fn m13a_create_flag_accept_set_end() {
    // A time delta cannot cover a 10-year horizon at this tip (2030).
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
    let c = Cr::new(t).with(&["--delta-seconds", "31536000"]);
    let o = c.run();
    refused(
        &o,
        "the time delta's deadlines end at epoch 6 (time 2,139,216,000, ≈ 2037-10-15), before the tip plus the horizon (10 years): use heights",
        "--accept-set-end",
    );
    let o = c.with(&["--accept-set-end"]).run();
    ok(&o);
    has(
        &o,
        "time locks end at epoch 6 (≈ 2037-10-15): funds at this row then leave by a new set, §7a",
    );
}

#[test]
fn m13a_create_flag_accept_anchor() {
    // An anchor-only height delta whose D(0) is before the tip.
    let c = Cr::new(OLDER).with(&[
        "--epochs",
        "--delta-blocks",
        "52560",
        "--anchor-height",
        "990000",
    ]);
    let o = c.run();
    refused(
        &o,
        "the height anchor 990,000 (≈ 2030-01-14) is before the tip",
        "--accept-anchor",
    );
    ok(&c.with(&["--accept-anchor"]).run());
    // Beyond the tip plus the horizon.
    let o = Cr::new(OLDER)
        .with(&[
            "--epochs",
            "--delta-blocks",
            "52560",
            "--anchor-height",
            "1700000",
        ])
        .run();
    refused(
        &o,
        "is beyond the tip plus the horizon (10 years)",
        "--accept-anchor",
    );
}

#[test]
fn m13a_create_flag_small_delta() {
    // The rule, not the parser: `--delta-blocks` given once (review M13a
    // m-4).
    let c = Cr::new(OH).with(&["--delta-blocks", "10000"]);
    let o = c.run();
    refused(&o, "10,000", "--small-delta");
    let o = c.with(&["--small-delta"]).run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.axis.delta_height,
        Some(10_000)
    );
}

#[test]
fn m13a_create_small_delta_print() {
    let o = Cr::new(OH)
        .with(&["--delta-blocks", "10000", "--small-delta"])
        .run();
    ok(&o);
    let l = line_starting(&o, "the heir's default scan: ");
    assert!(l.contains("epochs, "), "{l}");
    assert!(l.contains("; the exhaustive scan: "), "{l}");
}

#[test]
fn m13a_create_suggest_delta_default() {
    // The refusal and every run with another delta suggest the default.
    let o = Cr::new(OH).with(&["--delta-blocks", "10000"]).run();
    has(&o, "the suggested delta is 52,560 blocks (or 31,536,000 s)");
    // `oh()` gives Δ 52,560, the suggestion itself.
    let o = oh().run();
    lacks(&o, "the suggested delta is");
    // Not with the suggested delta itself.
    let o = Cr::preset("owner-heir").run();
    lacks(&o, "the suggested delta is");
}

#[test]
fn m13a_create_flag_min_deposit() {
    let a = oh().run();
    let b = oh().with(&["--min-deposit", "250000"]).run();
    ok(&b);
    has(
        &b,
        "member (0, 0): minimum sensible deposit 250,000 sat (set by `--min-deposit`; the reference is 85,500 sat)",
    );
    has(&a, "member (0, 0): minimum sensible deposit ≈ 85,500 sat");
    // It writes nothing on the card.
    assert_eq!(card_strings(&a), card_strings(&b));
}

// ---- own-wallet rows ------------------------------------------------------------

#[test]
fn m13a_create_flag_open_slot() {
    // A marked row that opens the heir's path is refused without the flag.
    let f = rows("open", "keep open\n");
    let c = oh().table(&["--slots", &f]).with(&["--own-wallet", "1"]);
    let o = c.run();
    refused(
        &o,
        "`--slots` line 1 (slot 1) (own wallet): open",
        "--open-slot",
    );
    has(&o, "the @1 path opens within the short-delay threshold");
    let o = c.with(&["--open-slot"]).run();
    ok(&o);
    has(&o, "sets row 1's open-consent bit");
    // An unmarked open row is printed, never refused, at create.
    let o = oh().table(&["--slots", &f]).run();
    ok(&o);
    has(
        &o,
        "slot 1: open at epoch 0 for a deposit at the tip (not refused here; `member` and `address` refuse it without `--open-slot`)",
    );
}

#[test]
fn m13a_create_sets_consent_bit() {
    let f = rows("open2", "keep open\n");
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "1", "--open-slot"])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.own_wallet,
        Some(vec![OwnMark::Marked { open_consent: true }])
    );
    has(&o, "  own wallet: yes (open-consent bit set)");
    // A marked row that is not open gets no bit, even with the flag.
    let f = rows("shift1", "keep shift:1\n");
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "1", "--open-slot"])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.own_wallet,
        Some(vec![OwnMark::Marked {
            open_consent: false
        }])
    );
}

#[test]
fn m13a_create_flag_own_wallet() {
    let f = rows("two", "keep shift:1\nkeep shift:2\n");
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "2"])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.own_wallet,
        Some(vec![
            OwnMark::Unmarked,
            OwnMark::Marked {
                open_consent: false
            }
        ])
    );
    // Slot 0 is the creator's own wallet, never marked; a slot the table
    // lacks is refused.
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "0"])
        .run();
    code(&o, 2);
    has(&o, "`--own-wallet 0`: slot 0 is the creator's own wallet");
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "3"])
        .run();
    code(&o, 2);
    has(&o, "`--own-wallet 3`: this table has slots 0 … 2");
    // Without the flag the card carries no own-wallet field.
    let o = oh().table(&["--slots", &f]).run();
    assert_eq!(minted(&o, Network::Testnet).header.own_wallet, None);
}

#[test]
fn m13a_create_own_wallet_marks() {
    // The marks are printed with the table, and the mark is the reorder
    // consent: a marked row's inversion only warns.
    let f = rows("marks", "add-wait:7000 keep\n");
    let o = Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1010000))))")
        .with(&[
            "--delta-blocks",
            "52560",
            "--lockup-slot",
            "--lockup-no-window",
            "--own-wallet",
            "1",
        ])
        .table(&["--slots", &f])
        .run();
    ok(&o);
    has(&o, "  own wallet: yes (open-consent bit clear)");
    has(
        &o,
        "slot 1 is its own wallet: the mark consents to the new order, so this only warns",
    );
}

// ---- the table and the axis -----------------------------------------------------

#[test]
fn m13a_create_print_table_meaning() {
    let f = rows("meaning", "keep shift:1\n");
    let o = oh().table(&["--slots", &f]).run();
    ok(&o);
    // The file is named by its flag, not its path (review M13a r5, E47).
    has(&o, "slot table (the `--slots` rows file): 2 slots");
    has(&o, "slot 0: keep keep (the template as written)");
    has(&o, "slot 1: keep shift:+1");
    has(&o, "  unit 1 shift:+1: every after() moves +1 epoch");
    has(&o, "  locks at epoch 0: after(1312560)");
    let o = oh().table(&["--preset", "classic"]).run();
    has(&o, "slot table (preset classic): 17 slots");
}

#[test]
fn m13a_create_print_table_fixed() {
    let o = oh().run();
    ok(&o);
    // Spec §5a (fold J, slice J1, Build impact (16)): the line J1 rewords.
    has(
        &o,
        "the slot table can never change for this set: a new slot needs a new shape, on an addendum card while the set has room, or a room successor or a new set on new origin paths (new mk1 plates and a new card, §4, §5d)",
    );
}

#[test]
fn m13a_create_echo_rows_units() {
    let f = rows("echo", "keep off\nkeep shift:1\n");
    let o = oh().table(&["--slots", &f]).run();
    ok(&o);
    has(
        &o,
        "slot 1: off: unit 1 = `and_v(v:pkh(@1),after(1260000))`",
    );
    has(
        &o,
        "slot 2: shift:+1: unit 1 = `and_v(v:pkh(@1),after(1260000))`",
    );
}

#[test]
fn m13a_create_print_length_scan_cost() {
    let o = oh().run();
    ok(&o);
    let symbols: usize = card_strings(&o).iter().map(|s| s.len()).sum();
    has(
        &o,
        &format!("card length: {symbols} characters, `mr1` included, in 1 string"),
    );
    has(
        &o,
        "the heir's default scan (horizon 10 years): epochs 0 … ",
    );
    has(&o, "descriptors for 1 slot, ");
    has(&o, "the exhaustive scan: ");
    // A chunked card counts its chunks.
    let text: String = (1..=30).fold(String::new(), |mut t, k| {
        t.push_str(&format!("keep shift:{k}\n"));
        t
    });
    let f = rows("len", &text);
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--far-slot", "--accept-late-unlock"])
        .run();
    ok(&o);
    let n = card_strings(&o).len();
    assert!(n > 1);
    has(&o, &format!(" characters, `mr1` included, in {n} chunks: "));
    has(&o, "descriptors for 31 slots, ");
}

#[test]
fn m13a_create_print_last_valid_epoch() {
    let o = oh().run();
    ok(&o);
    // Every set with an epoch axis ends, and the tool says so (a warning).
    let e = err(&o);
    assert!(
        e.contains("warning: slot 0 ends at epoch 9,488 (height 499,949,280, estimated after the year 9999)"),
        "{e}"
    );
    // An epoch-less card never ends.
    let o = Cr::new(MULTI).run();
    ok(&o);
    has(
        &o,
        "warning: one epoch (no delta): this set never ends, and funds sent to it are found by scanning its 1 slot",
    );
}

#[test]
fn m13a_create_print_earliest_epoch() {
    let o = oh().run();
    ok(&o);
    has(&o, "earliest epoch the tool will hand out (≥ 30 days): 0");
    has(
        &o,
        "choose your receiving epoch with `mr current MR1_CARD --network testnet --height HEIGHT --time TIME --lead LEAD`, HEIGHT and TIME the chain tip's and LEAD your lead",
    );
    let o = oh().with(&["--min-lead", "0"]).run();
    has(&o, "earliest epoch the tool will hand out (≥ 0 days): 0");
    // A deadline closer than the lead moves the first receivable epoch.
    let o = Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1002000))))")
        .with(&["--delta-blocks", "52560"])
        .run();
    ok(&o);
    has(&o, "earliest epoch the tool will hand out (≥ 30 days): 1");
}

#[test]
fn m13a_create_print_time_ends_2038() {
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
    let o = Cr::new(t)
        .with(&["--delta-seconds", "31536000", "--accept-set-end"])
        .run();
    ok(&o);
    has(
        &o,
        "a time delta: this set's time locks end by 2038-01-19 in this release (§5); `create` suggests heights",
    );
    lacks(&oh().run(), "time locks end by 2038-01-19");
}

#[test]
fn m13a_create_print_s1_nodelta() {
    let o = Cr::new(MULTI).run();
    ok(&o);
    has(
        &o,
        "with one slot and no delta this card describes one wallet, member (0, 0): the mr1 card is that wallet, the (0, 0) md1 card below, plus a header; the md1 card alone loses the seat map",
    );
    // Not with two slots.
    let f = rows("s2", "add-wait:1000\n");
    let o = Cr::new(MULTI)
        .table(&["--slots", &f])
        .with(&["--lockup-slot"])
        .run();
    ok(&o);
    lacks(&o, "this card describes one wallet");
}

// ---- warnings -------------------------------------------------------------------

#[test]
fn m13a_create_tr_internal_key_notice() {
    // A spendable internal key and a row that tunes a lock.
    let t = "tr(@0,{pk(@1),and_v(v:pk(@2),older(52560))})";
    let f = rows("tr", "keep scale:-1\n");
    let o = Cr::new(t).table(&["--slots", &f]).run();
    ok(&o);
    has(
        &o,
        "warning: the internal key can spend every member of this set at once, whatever the locks; this row constrains only the script paths",
    );
    // Not under the Liana key.
    let o = Cr::new(LIANA).with(&["--delta-blocks", "52560"]).run();
    ok(&o);
    lacks(&o, "the internal key can spend every member");
}

#[test]
fn m13a_create_bare_nums_warn() {
    // The bare NUMS point, written as its x-only key (spec §4).
    let t = "tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,{pk(@0),and_v(v:pk(@1),older(52560))})";
    let o = Cr::new(t).run();
    ok(&o);
    has(
        &o,
        "warning: a bare NUMS internal key is not a BIP 388 key: Ledger and BitBox02 cannot register this policy; use `UNSPENDABLE(liana)`",
    );
    lacks(
        &Cr::new(LIANA).with(&["--delta-blocks", "52560"]).run(),
        "bare NUMS",
    );
}

#[test]
fn m13a_create_jade_tapleaf_warn() {
    let o = Cr::preset("owner-heir-tr").run();
    ok(&o);
    has(
        &o,
        "warning: Jade cannot sign this set's tap leaves: use Jade only with a `wsh()` set",
    );
    lacks(&Cr::preset("owner-heir").run(), "Jade cannot sign");
}

/// `wsh(multi(2,@0,…,@15))`: 16 keys.
fn sixteen() -> String {
    let keys: Vec<String> = (0..16).map(|i| format!("@{i}")).collect();
    format!("wsh(multi(2,{}))", keys.join(","))
}

#[test]
fn m13a_create_jade_15keys_warn() {
    let o = Cr::new(&sixteen()).run();
    ok(&o);
    has(
        &o,
        "warning: Jade cannot register this set (more than 15 keys)",
    );
    // 15 placeholders and the Liana internal key are 16 keys too (r38
    // N-11).
    let keys: Vec<String> = (0..15).map(|i| format!("@{i}")).collect();
    let t = format!("tr(UNSPENDABLE(liana),multi_a(2,{}))", keys.join(","));
    let o = Cr::new(&t).run();
    ok(&o);
    has(&o, "Jade cannot register this set (more than 15 keys)");
    has(
        &o,
        "the policy has 16 keys, the `UNSPENDABLE(liana)` internal key included",
    );
    // 15 keys alone do not.
    let keys: Vec<String> = (0..15).map(|i| format!("@{i}")).collect();
    let o = Cr::new(&format!("wsh(multi(2,{}))", keys.join(","))).run();
    ok(&o);
    lacks(&o, "more than 15 keys");
    has(&o, "the policy has 15 keys");
}

#[test]
fn m13a_create_print_key_count_signer_caps() {
    let o = Cr::new(OH).with(&["--delta-blocks", "52560"]).run();
    has(&o, "the policy has 2 keys");
    lacks(&o, "Ledger registers at most 15 keys");
    let o = Cr::preset("owner-heir-tr").run();
    has(
        &o,
        "the policy has 3 keys, the `UNSPENDABLE(liana)` internal key included",
    );
    let o = Cr::new(&sixteen()).run();
    has(&o, "the policy has 16 keys");
    has(
        &o,
        "Ledger registers at most 15 keys (`MAX_N_KEYS_IN_WALLET_POLICY`), BitBox02 at most 20 (`MAX_KEYS`), Coldcard at most 15 in a `multi`/`sortedmulti` (`MAX_SIGNERS`), 20 in `wsh()` miniscript and 34 in `tr()` (`MAX_TR_SIGNERS`)",
    );
}

/// A chain of `n − 1` `or_d`s over `n` keys: depth `n + 2`.
fn chain(n: usize) -> String {
    let mut s = format!("pk(@{})", n - 1);
    for i in (0..n - 1).rev() {
        s = format!("or_d(pk(@{i}),{s})");
    }
    format!("wsh({s})")
}

#[test]
fn m13a_create_jade_len_depth_warn() {
    // libwally 1.5.6's `wally_descriptor_get_depth` (the `wallycore`
    // package, policy-template parse), read into these vectors: the
    // depth is taken from libwally, not re-derived.
    for (policy, depth) in [
        ("wsh(pk(@0/**))", 3),
        ("wsh(multi(2,@0/**,@1/**,@2/**))", 3),
        ("sh(wsh(pk(@0/**)))", 4),
        ("wsh(andor(pk(@0/**),older(5),pk(@1/**)))", 4),
        ("wsh(and_v(v:pk(@0/**),and_v(v:pk(@1/**),older(5))))", 5),
        ("wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),after(1260000))))", 5),
        (
            "wsh(or_d(pk(@0/<2;3>/*),and_v(v:pkh(@1/<2;3>/*),after(1325536))))",
            5,
        ),
        (
            "wsh(or_d(thresh(2,pk(@0/**),s:pk(@1/**),s:pk(@2/**)),and_v(v:pkh(@3/**),after(1260000))))",
            5,
        ),
        (
            "wsh(or_d(thresh(3,pk(@0/**),s:pk(@1/**),s:pk(@2/**),s:pk(@3/**),s:pk(@4/**)),or_i(and_v(v:pkh(@5/**),older(65535)),and_v(v:pkh(@6/**),after(1260000)))))",
            6,
        ),
        (
            "wsh(or_d(pk(@0/**),or_d(pk(@1/**),or_d(pk(@2/**),or_d(pk(@3/**),or_d(pk(@4/**),or_d(pk(@5/**),or_d(pk(@6/**),or_d(pk(@7/**),or_d(pk(@8/**),or_d(pk(@9/**),or_d(pk(@10/**),pk(@11/**)))))))))))))",
            14,
        ),
    ] {
        assert_eq!(mr_codec::render::jade_depth(policy), depth, "{policy}");
    }
    // Depth 12 passes; depth 13 warns, per member.
    let o = Cr::new(&chain(10)).run();
    ok(&o);
    lacks(&o, "Jade cannot register member");
    let o = Cr::new(&chain(11)).run();
    ok(&o);
    has(
        &o,
        "warning: Jade cannot register member (0, 0): depth 13 (limit 12)",
    );
    // Every member over: the summary line.
    has(&o, "warning: Jade cannot register any member of this set");
}

#[test]
fn m13a_create_preset_menu_privacy() {
    let o = Cr::preset("owner-heir").run();
    ok(&o);
    has(
        &o,
        "privacy: every preset's lock is `after(1260000)` plus a multiple of Δ (52,560 blocks unless `--delta-blocks` is given), and heir 1's lock `older(65535)`, so a spend that reveals the script marks the wallet as a Refugium preset and gives its epoch",
    );
    lacks(&o, "heir 1's `older(65535)` does not move with the epoch");
    let o = Cr::preset("3of5-2heirs-tr").run();
    ok(&o);
    has(
        &o,
        "heir 1's `older(65535)` does not move with the epoch: the quorum must spend or refresh each UTXO within about 410 days",
    );
    // The menu, with the privacy line, beside an unknown name.
    let mut a = Cr::preset("owner-heir").args();
    a[2] = "no-such".into();
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "3of5-2heirs (3-of-5, or heir 1 after older(65535) (per UTXO: the quorum refreshes each within about 410 days), or heir 2 after the deadline)",
    );
    has(&o, "privacy: every preset's lock is `after(1260000)`");
    // A template typed out is no preset: no privacy line.
    lacks(&oh().run(), "privacy: every preset's lock");
}

/// A test key: a small scalar's public key.
fn pk(i: u8) -> String {
    let secp = bitcoin::secp256k1::Secp256k1::signing_only();
    let mut b = [0u8; 32];
    b[31] = i + 1;
    let sk = bitcoin::secp256k1::SecretKey::from_slice(&b).unwrap();
    bitcoin::PublicKey::new(sk.public_key(&secp)).to_string()
}

#[test]
fn m13a_create_vec_preset_weights() {
    // Spec §7 presets: "max satisfaction weights 177, 364, 545 WU (`wsh`)
    // and 172, 373, 512 WU (`tr`, unchanged by the internal key)".
    const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";
    for (name, want) in [
        ("owner-heir", 177),
        ("2of3-heir", 364),
        ("3of5-2heirs", 545),
        ("owner-heir-tr", 172),
        ("2of3-heir-tr", 373),
        ("3of5-2heirs-tr", 512),
    ] {
        let mut t = preset_template(name).replace("UNSPENDABLE(liana)", NUMS);
        for i in (0..7u8).rev() {
            let k = if name.ends_with("-tr") {
                pk(i)[2..].to_owned()
            } else {
                pk(i)
            };
            t = t.replace(&format!("@{i}"), &k);
        }
        let d = miniscript::Descriptor::<miniscript::DescriptorPublicKey>::from_str(&t)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let wu = d.max_weight_to_satisfy().unwrap().to_wu();
        assert_eq!(wu, want, "{name}");
        // `create` runs the preset, and its spending cost passes the
        // self-check against that weight (errata E28's backstop for a
        // `thresh`).
        ok(&Cr::preset(name).run());
    }
}
