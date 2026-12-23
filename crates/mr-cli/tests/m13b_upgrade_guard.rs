//! M13b stage 4: `mr upgrade`'s guardrails and deadline prints (spec §4,
//! §5, §5c, §6, §7 `upgrade`): (0, 0)'s deadlines with their dates, the
//! sweep message and its trigger, the heir's spend-today warning at epoch
//! 0, and the epoch-axis, table, guardrail and bundle flags `upgrade` takes
//! from `create`.
//!
//! Every key is a record of a public test seed (see `m13b_common`).

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{OLDER, card_strings, line_starting, lines, ok};
use m13b_common::*;
use mr_codec::Network;
use mr_codec::eval::Tip;
use mr_codec::header::OwnMark;

/// The owner-heir md1 with Δ = 52,560 blocks (as `create`'s guard tests).
fn oh() -> Up {
    let mut u = Up::new(OH);
    u.axis = vec!["--delta-blocks".into(), "52560".into()];
    u
}

/// The owner-heir md1 with its heir lock at `after(x)`.
fn oh_at(x: u32) -> Up {
    Up::new(&format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),after({x}))))"))
}

/// A rows file.
fn rows(name: &str, text: &str) -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    scratch(
        &format!("m13b-guard-{name}-{}-{k}.rows", std::process::id()),
        text,
    )
}

/// Asserts a guardrail refusal: exit 8 (errata E105), the text, and its override flag.
#[track_caller]
fn refused(o: &std::process::Output, text: &str, flag: &str) {
    code(o, 8);
    has(o, text);
    has(o, &format!("override: {flag}"));
}

fn tip() -> Tip {
    Tip {
        height: TIP.0,
        time: TIP.1,
    }
}

const SWEEP: &str = "every coin at (0, 0) is spendable by the heir path";

/// The sweep's `--seat-check` flags of an unkeyed `upgrade` card (errata
/// E57: every unkeyed seat the run's seeds do not fill), as printed after
/// `--keys MK1_PLATES`.
fn sweep_checks(u: &Up, o: &std::process::Output) -> String {
    let id = m13a_common::line_starting(o, "set id: ")["set id: ".len()..].to_owned();
    let mut s = String::new();
    // Each value over every seat's key (journeys r7 R7-2).
    let all: Vec<bitcoin::bip32::Xpub> = (0..u.n()).map(|j| u.xpub(j)).collect();
    for i in 0..u.n() {
        s.push_str(&format!(" --seat-check {id}:@{i}={}", sc_at(&id, i, &all)));
    }
    s
}

#[test]
fn m13b_upgrade_print_00_deadlines_sweep() {
    // A deadline already past ("reached", errata E52 R2-30), the sweep
    // message and the exact sweep; the card is issued all the same.
    let u = oh_at(900_000);
    let o = u.run();
    ok(&o);
    let ls = lines(&o);
    let at = ls
        .iter()
        .position(|l| l == "(0, 0) deadlines:")
        .expect("the deadlines");
    assert_eq!(
        ls[at + 1],
        format!(
            "  deadline: height 900,000 ({}): already past",
            mr_codec::tip::height_when(900_000, tip(), false)
        )
    );
    has(
        &o,
        "every coin at (0, 0) is spendable by the heir path now, and the old coordinator wallet may still receive there: sweep them into this card by §7a's steps; the card is issued all the same",
    );
    has(&o, "the sweep (§7a):");
    // The exact sweep (review M13b m-6): the minted card and the tip given.
    let card = card_strings(&o).join(" ");
    let (h, t) = TIP;
    let checks = sweep_checks(&u, &o);
    has(
        &o,
        &format!(
            "  (1) `mr current {card} --network testnet --height {h} --time {t} --lead 30 --slot 0 --min-lead 30` gives the receiving epoch E"
        ),
    );
    has(
        &o,
        &format!(
            "  (2) `mr address {card} --network testnet --epoch E --slot 0 --index I --height {h} --time {t} --keys MK1_PLATES{checks}` gives the destination"
        ),
    );
    has(
        &o,
        &format!(
            "  (3) `mr member {card} --network testnet --epoch 0 --slot 0 --for-spend --as descriptor --height {h} --time {t} --keys MK1_PLATES{checks}` gives the source: spend every coin at (0, 0) to the destination"
        ),
    );
    assert!(!card_strings(&o).is_empty(), "issued");
    // A deadline far ahead: its date, no sweep.
    let o = oh().run();
    ok(&o);
    has(
        &o,
        "  deadline: height 1,260,000 (estimated between 2034-11-27 and 2035-05-26)",
    );
    lacks(&o, SWEEP);
    // No absolute lock at (0, 0).
    let o = Up::new(MULTI).run();
    ok(&o);
    has(
        &o,
        "(0, 0) deadlines: none (member (0, 0) has no absolute lock)",
    );
}

#[test]
fn m13b_upgrade_sweep_trigger_text() {
    // 30 days are 4,320 blocks at the lead's 10 minutes a block.
    let edge = 1_000_000 + 4_320;
    // Exactly --min-lead after the tip: no sweep.
    let o = oh_at(edge).run();
    ok(&o);
    lacks(&o, SWEEP);
    // Less than --min-lead after it: "from <date>".
    let o = oh_at(edge - 1).run();
    ok(&o);
    has(
        &o,
        &format!(
            "{SWEEP} from block 1,004,319 (estimated between 2030-04-15 and 2030-04-18), and the old coordinator wallet may still receive there"
        ),
    );
    has(&o, "--lead 30 --slot 0 --min-lead 30");
    // Under --min-lead 0: a height deadline at the tip fires ("now"; E48
    // (a): Core's IsFinalTx makes it final in the next block), one after
    // it does not, and one before it does ("now").
    let o = oh_at(1_000_000).with(&["--min-lead", "0"]).run();
    ok(&o);
    has(&o, &format!("{SWEEP} now,"));
    let o = oh_at(1_000_001).with(&["--min-lead", "0"]).run();
    ok(&o);
    lacks(&o, SWEEP);
    let o = oh_at(999_999).with(&["--min-lead", "0"]).run();
    ok(&o);
    has(&o, &format!("{SWEEP} now,"));
    has(&o, "--lead 0 --slot 0 --min-lead 0");
}

#[test]
fn m13b_upgrade_heir_spends_today_warn() {
    // At epoch 0, past its deadline, the heir's kit spends (0, 0) today:
    // `upgrade` only warns (it is the funded wallet), and issues the card.
    let o = oh_at(900_000)
        .roles(&["alice=creator:A,B", "bob=heir:B"])
        .run();
    ok(&o);
    has(
        &o,
        "heir bob: the heir's kit spends the funds at (0, 0) today: sweep them, §6",
    );
    assert!(
        err(&o).contains("heir bob: the heir's kit spends the funds at (0, 0) today"),
        "a warning"
    );
    // Not when the deadline is ahead.
    let o = oh().roles(&["alice=creator:A,B", "bob=heir:B"]).run();
    ok(&o);
    lacks(&o, "spends the funds at (0, 0) today");
}

// ---- the epoch axis and the tip ----------------------------------------------

#[test]
fn m13b_upgrade_flag_epochs() {
    let o = Up::new(OLDER)
        .with(&["--delta-blocks", "52560", "--anchor-height", "1100000"])
        .run();
    code(&o, 2);
    has(
        &o,
        "`--delta-blocks`: no slot of this table has a height after(), so the delta is used by no slot, a likely mistake; `--epochs` admits it (anchor-only epochs, §4)",
    );
    let o = Up::new(OLDER)
        .with(&[
            "--delta-blocks",
            "52560",
            "--anchor-height",
            "1100000",
            "--epochs",
        ])
        .run();
    ok(&o);
}

#[test]
fn m13b_upgrade_flag_delta() {
    // `--delta-blocks`.
    let o = oh().run();
    ok(&o);
    assert_eq!(
        minted_card(&o, Network::Testnet).header.axis.delta_height,
        Some(52_560)
    );
    has(&o, "1 epoch ≈ 347 … 383 days");
    // `--delta-seconds`, anchored.
    let mut u = Up::new(OLDER);
    u.axis = vec![
        "--epochs".into(),
        "--accept-set-end".into(),
        "--delta-seconds".into(),
        "31536000".into(),
        "--anchor-time".into(),
        "1960000000".into(),
    ];
    let o = u.run();
    ok(&o);
    assert_eq!(
        minted_card(&o, Network::Testnet).header.axis.delta_time,
        Some(31_536_000)
    );
    // A template with an after() and no delta has nothing to move it by.
    let mut u = oh();
    u.axis = Vec::new();
    code(&u.run(), 2);
}

#[test]
fn m13b_upgrade_flag_height() {
    let o = oh().run();
    ok(&o);
    has(&o, "tip = 1,000,000, ≈ ");
    let mut a = oh().args();
    let k = a.iter().position(|x| x == "--height").unwrap();
    a.drain(k..k + 2);
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "upgrade needs the tip: --height H --time T (the tool never reads the machine's clock; they are `blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`)",
    );
}

#[test]
fn m13b_upgrade_flag_time() {
    let mut a = oh().args();
    let k = a.iter().position(|x| x == "--time").unwrap();
    a.drain(k..k + 2);
    let o = mr(&a);
    code(&o, 2);
    has(&o, "upgrade needs the tip: --height H --time T");
    let mut u = oh();
    u.tip = (1_000_000, 1_900_086_400);
    has(&u.run(), "tip = 1,000,000, ≈ 2030-03-18");
}

#[test]
fn m13b_upgrade_flag_min_lead() {
    // `--min-lead 0` is admitted, as in `create`.
    let o = oh().with(&["--min-lead", "0"]).run();
    ok(&o);
    has(&o, "(≥ 0 days)");
    ok(&oh().with(&["--min-lead", "30d"]).run());
    code(&oh().with(&["--min-lead", "x"]).run(), 64);
}

#[test]
fn m13b_upgrade_flag_accept_tip() {
    let mut u = oh();
    u.network = Network::Signet;
    // A time after signet's genesis block (2020-09-01): an earlier one is
    // refused on every network, `--accept-tip` or not (errata E51 item 8).
    u.tip = (1_000_000, 1_700_000_000);
    let o = u.run();
    ok(&o);
    has(&o, "disagree by");
    ok(&u.with(&["--accept-tip"]).run());
}

#[test]
fn m13b_upgrade_flag_accept_stub_mismatch() {
    // A plate whose stub is not the card's is refused, unless the flag.
    let mut u = oh();
    let kc = mk_codec::KeyCard::new(
        vec![[0xde, 0xad, 0xbe, 0xef]],
        Some(u.seed(0).master_fingerprint()),
        u.path(0),
        u.xpub(0),
    );
    u.record_over
        .insert(0, mk_codec::encode(&kc).unwrap().join(" "));
    let o = u.run();
    code(&o, 1);
    has(&o, "carries deadbeef");
    has(&o, "`--accept-stub-mismatch`");
    let o = u.with(&["--accept-stub-mismatch"]).run();
    ok(&o);
    has(&o, "accepted by `--accept-stub-mismatch`");
}

// ---- the table ---------------------------------------------------------------

#[test]
fn m13b_upgrade_flag_slots() {
    let f = rows("slots", "keep scale:-1\nkeep set-wait:1008\n");
    let o = Up::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))")
        .table(&["--slots", &f])
        .run();
    ok(&o);
    assert_eq!(minted_card(&o, Network::Testnet).header.slots, 3);
    let o = oh().table(&["--slots", "/nonexistent/m13b.rows"]).run();
    code(&o, 32);
    has(&o, "`--slots`: cannot read the file");
    // The table is mandatory, with no silent default.
    let o = oh().table(&[]).run();
    code(&o, 64);
    has(
        &o,
        "upgrade needs a slot table: --slots FILE (one row per line, one operation per unit in `mr units` order) or --preset none|classic; there is no default (§5b)",
    );
}

#[test]
fn m13b_upgrade_flag_preset() {
    let o = oh().table(&["--preset", "classic"]).run();
    ok(&o);
    assert!(minted_card(&o, Network::Testnet).header.slots > 1);
    let o = oh().table(&["--preset", "fancy"]).run();
    code(&o, 2);
    has(&o, "the slot-table presets are none and classic");
}

#[test]
fn m13b_upgrade_flag_anchor_height() {
    let o = Up::new(OLDER)
        .with(&[
            "--epochs",
            "--delta-blocks",
            "52560",
            "--anchor-height",
            "1200000",
        ])
        .run();
    ok(&o);
    assert_eq!(
        minted_card(&o, Network::Testnet).header.axis.anchor_height,
        Some(1_200_000)
    );
    // Refused beside a height after(): the template's is the anchor.
    let o = oh().with(&["--anchor-height", "1200000"]).run();
    code(&o, 2);
    has(&o, "`--anchor-height`: the template has a height after()");
}

#[test]
fn m13b_upgrade_flag_anchor_time() {
    let o = Up::new(OLDER)
        .with(&[
            "--epochs",
            "--accept-set-end",
            "--delta-seconds",
            "31536000",
            "--anchor-time",
            "1960000000",
        ])
        .run();
    ok(&o);
    assert_eq!(
        minted_card(&o, Network::Testnet).header.axis.anchor_time,
        Some(1_960_000_000)
    );
}

#[test]
fn m13b_upgrade_flag_horizon() {
    let o = oh().with(&["--horizon", "12"]).run();
    ok(&o);
    assert_eq!(minted_card(&o, Network::Testnet).header.horizon, Some(12));
    has(
        &o,
        "horizon: 12 years: the heir's default scan covers epochs 0 … ",
    );
    let o = oh().with(&["--horizon", "10"]).run();
    code(&o, 2);
}

// ---- the guardrails --------------------------------------------------------------

#[test]
fn m13b_upgrade_flag_accept_deadline() {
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
}

#[test]
fn m13b_upgrade_flag_small_delta() {
    let mut u = oh();
    u.axis = vec!["--delta-blocks".into(), "10000".into()];
    let o = u.run();
    refused(&o, "10,000", "--small-delta");
    let o = u.with(&["--small-delta"]).run();
    ok(&o);
    assert_eq!(
        minted_card(&o, Network::Testnet).header.axis.delta_height,
        Some(10_000)
    );
}

#[test]
fn m13b_upgrade_flag_far_slot() {
    let f = rows("shift6", "keep shift:6\n");
    let o = oh().table(&["--slots", &f]).run();
    refused(
        &o,
        "the @1 path opens 5.4 years later than at slot 0",
        "--far-slot",
    );
    ok(&oh().table(&["--slots", &f]).with(&["--far-slot"]).run());
}

/// A heir deadline 10,000 blocks ahead, and a row that locks the owner's
/// path for 7,000: a lock-up whose window is 3,000 blocks.
fn lockup() -> Up {
    let mut u = oh_at(1_010_000);
    u.axis = vec!["--delta-blocks".into(), "52560".into()];
    u.with(&["--reorder-slot"])
        .table(&["--slots", &rows("aw", "add-wait:7000 keep\n")])
}

#[test]
fn m13b_upgrade_flag_lockup_slot() {
    let o = lockup().run();
    refused(
        &o,
        "`--slots` line 1 (slot 1) is a lock-up: no path spends without a lock, while slot 0 has one",
        "--lockup-slot",
    );
    ok(&lockup()
        .with(&["--lockup-slot", "--lockup-no-window"])
        .run());
}

#[test]
fn m13b_upgrade_flag_lockup_no_window() {
    let o = lockup().with(&["--lockup-slot"]).run();
    refused(
        &o,
        "the @0 path opens 3,000 blocks before the @1 path, less than --min-lead",
        "--lockup-no-window",
    );
    ok(&lockup()
        .with(&["--lockup-slot", "--lockup-no-window"])
        .run());
}

#[test]
fn m13b_upgrade_flag_reorder_slot() {
    let mut u = oh_at(1_010_000);
    u.axis = vec![
        "--delta-blocks".into(),
        "52560".into(),
        "--lockup-slot".into(),
        "--lockup-no-window".into(),
    ];
    let u = u.table(&["--slots", &rows("aw2", "add-wait:7000 keep\n")]);
    let o = u.run();
    refused(
        &o,
        "`--slots` line 1 (slot 1): the order of paths changes",
        "--reorder-slot",
    );
    ok(&u.with(&["--reorder-slot"]).run());
}

#[test]
fn m13b_upgrade_flag_open_slot() {
    let f = rows("open", "keep open\n");
    let u = oh().table(&["--slots", &f]).with(&["--own-wallet", "1"]);
    let o = u.run();
    refused(
        &o,
        "`--slots` line 1 (slot 1) (own wallet): open",
        "--open-slot",
    );
    let o = u.with(&["--open-slot"]).run();
    ok(&o);
    has(&o, "sets row 1's open-consent bit");
}

#[test]
fn m13b_upgrade_flag_accept_set_end() {
    let mut u = Up::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))");
    u.axis = vec!["--delta-seconds".into(), "31536000".into()];
    let o = u.run();
    refused(
        &o,
        "the time delta's deadlines end at epoch 6 (time 2,139,216,000, ≈ 2037-10-15), before the tip plus the horizon (10 years): use heights",
        "--accept-set-end",
    );
    ok(&u.with(&["--accept-set-end"]).run());
}

#[test]
fn m13b_upgrade_flag_accept_anchor() {
    let u = Up::new(OLDER).with(&[
        "--epochs",
        "--delta-blocks",
        "52560",
        "--anchor-height",
        "990000",
    ]);
    let o = u.run();
    refused(
        &o,
        "the height anchor 990,000 (≈ 2030-01-14) is before the tip",
        "--accept-anchor",
    );
    ok(&u.with(&["--accept-anchor"]).run());
}

#[test]
fn m13b_upgrade_flag_own_wallet() {
    let f = rows("two", "keep shift:1\nkeep shift:2\n");
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "2"])
        .run();
    ok(&o);
    assert_eq!(
        minted_card(&o, Network::Testnet).header.own_wallet,
        Some(vec![
            OwnMark::Unmarked,
            OwnMark::Marked {
                open_consent: false
            }
        ])
    );
    let o = oh()
        .table(&["--slots", &f])
        .with(&["--own-wallet", "0"])
        .run();
    code(&o, 2);
    has(&o, "`--own-wallet 0`: slot 0 is the creator's own wallet");
}

// ---- the bundle ------------------------------------------------------------------

#[test]
fn m13b_upgrade_flag_bundle_account() {
    let o = oh()
        .with(&[
            "--bundle-account",
            "held:84:0",
            "--bundle-account",
            "B:44:3",
        ])
        .run();
    ok(&o);
    let entries: Vec<String> = minted_card(&o, Network::Testnet)
        .header
        .bundle
        .clone()
        .unwrap()
        .iter()
        .map(mr_codec::kits::entry_text)
        .collect();
    assert_eq!(entries, ["B:44:3", "held:84:0"]);
    let o = oh().with(&["--bundle-account", "Z:84:0"]).run();
    code(&o, 2);
    has(&o, "`--bundle-account` value 1: expected SEED:PURPOSE:N");
}

#[test]
fn m13b_upgrade_flag_bundle_card() {
    // Another md1 card of the owner's, listed in the bundle (and a sibling
    // on other origin paths).
    let mut other = Up::new(MULTI);
    other.owners = (0..3)
        .map(|i| mr_codec::corpus_m10a::SeedSpec::tag(i, "m13b-bundle"))
        .collect();
    let mut u = oh();
    u.sibling = vec![
        "--bundle-card".into(),
        other.md1().join(" "),
        "--no-other-cards-on-these-paths".into(),
    ];
    let o = u.run();
    ok(&o);
    let entries: Vec<String> = minted_card(&o, Network::Testnet)
        .header
        .bundle
        .clone()
        .unwrap()
        .iter()
        .map(mr_codec::kits::entry_text)
        .collect();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].starts_with("md1 "), "{entries:?}");
    let _ = line_starting(&o, "set id: ");
}

// ---- spec PR 24 (journeys r3) -----------------------------------------------------

#[test]
fn m13b_upgrade_stub_keyed_template_id() {
    // A keyed md1 (seat 0 keyed): the card's printed stub stays its
    // `WalletPolicyId`, and a plate carrying the template id (minted from
    // the keyless md1 of the same wallet, journeys r3 J5) is accepted at
    // (0, 0) with no override (spec §2 "mk1 binding", §9 Q40, the owner's ruling).
    let mut u = oh();
    u.keyed = vec![0];
    let tid = template_id(&u.descriptor())[..8].to_owned();
    let pid = policy_id(&u.descriptor())[..8].to_owned();
    assert_ne!(tid, pid);
    let plate = |u: &Up, stub: [u8; 4]| {
        let kc = mk_codec::KeyCard::new(
            vec![stub],
            Some(u.seed(1).master_fingerprint()),
            u.path(1),
            u.xpub(1),
        );
        mk_codec::encode(&kc).unwrap().join(" ")
    };
    let bytes = |h: &str| -> [u8; 4] {
        let v: Vec<u8> = (0..4)
            .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        [v[0], v[1], v[2], v[3]]
    };
    for stub in [&pid, &tid] {
        let mut v = u.clone();
        v.record_over.insert(1, plate(&u, bytes(stub)));
        let o = v.run();
        ok(&o);
        lacks(&o, "stub mismatch");
        // The printed stub for minting stays the `WalletPolicyId`.
        has(
            &o,
            &format!("(0, 0) stub: {pid} (the `--policy-id-stub {pid}` of every `mk encode` line)"),
        );
    }
    // A plate carrying neither form is refused; `--accept-stub-mismatch`
    // prints the expected stub in both forms and the plate's.
    let mut v = u.clone();
    v.record_over.insert(1, plate(&u, [0xde, 0xad, 0xbe, 0xef]));
    let o = v.run();
    code(&o, 1);
    has(
        &o,
        &format!(
            "its (0, 0) stub is {pid} (the `WalletPolicyId`) or {tid} (the template id); plate 1 carries deadbeef: pass `--accept-stub-mismatch` to `mr upgrade` to use it"
        ),
    );
    let o = v.with(&["--accept-stub-mismatch"]).run();
    ok(&o);
    has(
        &o,
        &format!(
            "stub mismatch: this card's (0, 0) stub is {pid} (the `WalletPolicyId`) or {tid} (the template id); plate 1 carries deadbeef: accepted by `--accept-stub-mismatch`"
        ),
    );
}

/// LONG_SLEEP (the owner, a waiting heir @1, a deadline heir @2), Δ =
/// 52,560 blocks, row 1 `keep keep shift:+1`, `--min-lead 70` (10,080
/// blocks), at `tip` (m9_guard_upgrade_epoch0_checks at the CLI).
fn long_sleep(tip: i64) -> Up {
    let mut u = Up::new(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))",
    );
    u.axis = vec!["--delta-blocks".into(), "52560".into()];
    u.tip = (tip, TIP.1);
    u.table(&["--slots", &rows("ls", "keep keep shift:+1\n")])
        .with(&["--min-lead", "70"])
}

#[test]
fn m13b_upgrade_epoch0_window_tests_skip_slot1() {
    // Spec §5 (journeys r3, retiring r11 N3's epoch-0 run): at tip
    // 1,265,000 the first receivable epoch is 1 (D(0) = 1,260,000 is past),
    // and row 1's reorder inverts only at epoch 0, where no upgraded coin
    // sits. `upgrade` runs §6's open, reorder, far-lock and lock-up window
    // tests on rows of slot 1 and up from the first receivable epoch on, as
    // `create` does: the card is issued without `--reorder-slot`.
    let o = long_sleep(1_265_000).run();
    ok(&o);
    lacks(&o, "the order of paths changes");
    lacks(&o, "override: --reorder-slot");
    has(&o, "earliest epoch the tool will hand out (≥ 70 days): 1");
    // The checks that still run at epoch 0 do: (0, 0)'s deadline is past,
    // so the sweep message is printed.
    has(&o, SWEEP);
}

#[test]
fn m13b_upgrade_epoch0_window_tests_first_epoch0() {
    // When epoch 0 is the first receivable epoch the tests run there, as in
    // `create`: the heir deadline 10,000 blocks ahead and a row that locks
    // the owner's path for 7,000 invert the order from epoch 0 on.
    let mut u = oh_at(1_010_000);
    u.axis = vec![
        "--delta-blocks".into(),
        "52560".into(),
        "--lockup-slot".into(),
        "--lockup-no-window".into(),
    ];
    let u = u.table(&["--slots", &rows("aw0", "add-wait:7000 keep\n")]);
    let o = u.run();
    refused(
        &o,
        "the @1 path opens before the @0 path, which opens first at slot 0: epochs 0-",
        "--reorder-slot",
    );
}

#[test]
fn m13b_upgrade_epoch0_validity_refused() {
    // §5a's validity refusal still covers every member, epoch 0 included,
    // when the first receivable epoch is later (spec §5, journeys r3): a
    // row whose epoch-0 member is invalid (D(9489) = 500,001,840, a height
    // past 499,999,999) is refused, with no override.
    let mut u = long_sleep(1_265_000);
    u.table = vec!["--slots".into(), rows("ls9489", "keep keep shift:+9489\n")];
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "`--slots` line 1 (slot 1) has no valid epoch: its member at epoch 0 is invalid: its `after(",
    );
    lacks(&o, "override:");
}

#[test]
fn m13b_upgrade_kitnote_open_epoch0_skipped() {
    // Spec PR 24 review r1 I-1: the creator's kit note runs the open test
    // as `upgrade`'s open verdict does, not at epoch 0 on a row of slot 1
    // and up. Row `keep to-deadline:0 keep` at tip 1,265,000 (first
    // receivable epoch 1) is open only at epoch 0: "slot 1: a hand-out
    // needs no consent", as `create` says (spec PR 32: with the cap's
    // suffix, e₂ = ⌊(1,265,000 + 1,197,600 − 1,260,000) / 52,560⌋ + 1 =
    // 23).
    let mut u = long_sleep(1_265_000);
    u.table = vec!["--slots".into(), rows("ltd0", "keep to-deadline:0 keep\n")];
    u.extra.retain(|x| x != "--min-lead" && x != "70");
    let o = u.run();
    ok(&o);
    assert!(
        lines(&o).iter().any(|l| l.trim()
            == "slot 1: a hand-out needs no consent, checked to epoch 23; a later epoch \
                    is checked at hand-out, which may then need `--reorder-slot`"),
        "{}",
        out(&o)
    );
    lacks(&o, "slot 1: a hand-out needs `--open-slot`");
}

#[test]
fn m13b_upgrade_epoch0_far_lock_cross_kind() {
    // Spec PR 24 review r2 I-r2-1 (m9_guard_upgrade_epoch0_far_lock_cross_kind
    // at the CLI): the @1 path's time deadline D_t(4) is 6.0 years past the
    // tip at epoch 0, where slot 0's height lock is past, but 4.3 years past
    // slot 0's D_h(1) at the first receivable epoch 1. `upgrade` does not
    // run the far-lock test at epoch 0 on row 1: the card is issued without
    // `--far-slot`, and nothing names epoch 0.
    let mut u = Up::new("wsh(and_v(v:after(1000000),or_d(pk(@0),pkh(@1))))");
    u.axis = vec![
        "--delta-blocks".into(),
        "157680".into(),
        "--delta-seconds".into(),
        "31557600".into(),
        "--anchor-time".into(),
        "1763115200".into(),
    ];
    u.tip = (1_001_000, 1_700_000_000);
    let u = u.table(&[
        "--slots",
        &rows("xk", "keep add-deadline-time:4 to-wait:10\n"),
    ]);
    let o = u.run();
    ok(&o);
    has(&o, "earliest epoch the tool will hand out (≥ 30 days): 1");
    has(
        &o,
        "slot 1: the @1 path opens at time 1,920,903,200 (≈ 2030-11-14)",
    );
    lacks(&o, "years later than at slot 0");
    lacks(&o, "override: --far-slot");
    lacks(&o, ", epoch 0");
}
