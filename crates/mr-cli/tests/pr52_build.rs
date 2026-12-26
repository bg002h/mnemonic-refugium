//! Spec PR 52 ("Build readings of PRs 48 and 49, Q1 to Q9, bare sh() and
//! nested segwit cost", §4, §5a, §5b, §7) at the CLI: `current`'s cap line
//! on a slot valid past e_hi (item 1), the unneeded `--accept-typed-letter`
//! texts in §7's order (item 6), a bare `sh()` that holds only what Core
//! parses there (item 10), and the spending cost of a bare `sh()` and of
//! the nested segwit forms (items 11 and 12). Each test is one TRACE row
//! (its name is the row's).

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use std::process::Output;

use m11_common::*;
use m12_common::{export, plates};
use m13a_common as c13;
use m13a_common::Cr;
use m13b_common::Up;

/// The recovery cause of the rule (spec §5a).
const CAUSE: &str = "its bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it";

/// §4's ending for the slot's own refusal (review r213 M-1).
const ENDING: &str = ": owner policy, which `create` refuses; recovery skips every member of this slot and derives the rest";

/// The `mr units` and `decode` mark (spec §5a).
const MARK: &str = "refused by the member row check (its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it)";

/// A bare `sh()` of miniscript: the template of spec PR 48's fixture, a card
/// from elsewhere (`create` refuses it now).
const SH: &str = "sh(or_d(multi(1,@0,@1,@2,@3,@4,@5,@6,@7,@8,@9,@10,@11,@12,@13),and_v(v:pkh(@14),and_v(v:older(16),and_v(v:older(17),after(8250000))))))";

/// A small bare `sh()` of miniscript.
const SH_MS: &str = "sh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// The [`SH`] card, slot 1 ending three epochs before slot 0
/// (`shift:+3` on the deadline's branch), so a range passes its E_s.
fn sh_card() -> Fx {
    Fx::new(SH).rows(&["keep shift:+3"])
}

/// The card digest's first 8 hex digits.
fn d8(fx: &Fx) -> String {
    fx.card().digest().to_hex()[..8].to_owned()
}

/// Stdout's lines.
fn out_lines(o: &Output) -> Vec<String> {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// A `--slots` file of `rows`.
fn slots_file(name: &str, rows: &str) -> String {
    scratch(name, rows)
}

// ---- item 10: create and upgrade ------------------------------------------------

#[test]
fn pr52_create_bare_sh_miniscript_template_refused() {
    // §5a: `create` refuses a template whose bare `sh()` body holds
    // miniscript, naming slot 0 and `wsh()`, exit 1.
    let o = Cr::new(SH_MS).with(&["--delta-blocks", "52560"]).run();
    code(&o, 2);
    has(
        &o,
        "mr: slot 0: the template's bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it: write the template in `wsh()`",
    );
    lacks(&o, "set id:");
}

#[test]
fn pr52_upgrade_bare_sh_miniscript_md1_refused() {
    // §5a: `upgrade` of an md1 card of `sh()` miniscript, its own ending.
    let o = Up::new(SH_MS).run();
    code(&o, 2);
    has(
        &o,
        "mr: slot 0: the template's bare `sh()` body is not a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core cannot scan it: `upgrade` makes no card of it; move its funds to a set whose template is in `wsh()`",
    );
}

#[test]
fn pr52_create_lock_row_on_sh_multi_refused() {
    // §5a: a lock row on `sh(multi(…))`, whatever its operation, refused
    // with the row's text, its `--slots` line named.
    let rows = slots_file("pr52_shmulti.slots", "add-wait:144\n");
    let o = Cr::new("sh(multi(2,@0,@1,@2))")
        .table(&["--slots", &rows])
        .run();
    code(&o, 2);
    has(
        &o,
        "mr: `--slots` line 1 (slot 1): its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it: a bare `sh()` takes no lock; write the template in `wsh()`",
    );
}

#[test]
fn pr52_upgrade_lock_row_on_sh_multi_refused() {
    // §5a (and Q9's `upgrade` text test): `upgrade`'s row text.
    let rows = slots_file("pr52_shmulti_up.slots", "add-wait:144\n");
    let o = Up::new("sh(multi(2,@0,@1,@2))")
        .table(&["--slots", &rows])
        .run();
    code(&o, 2);
    has(
        &o,
        "mr: `--slots` line 1 (slot 1): its bare `sh()` body would not be a plain `pk`, `pkh`, `multi` or `sortedmulti`, so Bitcoin Core could not scan it: a bare `sh()` takes no lock; use `--preset none`, or move to a set whose template is in `wsh()`",
    );
}

#[test]
fn pr52_create_plain_bare_sh_bodies_mint() {
    // §5a, §7 *Spending cost* (items 10, 11): a lock-free `sh(multi(…))`,
    // `sh(sortedmulti(…))`, `sh(pk(…))` and `sh(pkh(…))` mint with `--preset
    // none`, each costed as a bare `sh()` path (297.0, 297.0, 150.0 and
    // 174.0 vB), the refusal never given.
    for (t, vb) in [
        ("sh(multi(2,@0,@1,@2))", "297.0 vB"),
        ("sh(sortedmulti(2,@0,@1,@2))", "297.0 vB"),
        ("sh(pk(@0))", "150.0 vB"),
        ("sh(pkh(@0))", "174.0 vB"),
    ] {
        let o = Cr::new(t).run();
        code(&o, 0);
        let who = if t.contains("multi") {
            "  the 2 of @0, @1, @2 path"
        } else {
            "  the @0 path"
        };
        let line = c13::line_starting(&o, who);
        assert!(line.contains(&format!("path: {vb};")), "{t}: {line}");
        lacks(&o, "bare `sh()`");
        lacks(&o, "self-check");
    }
}

#[test]
fn pr52_upgrade_md1_sh_pkh_upgrades() {
    // §5a: an md1 `sh(pkh(…))` wallet upgrades with `--preset none`.
    let o = Up::new("sh(pkh(@0))").run();
    code(&o, 0);
    has(&o, "174.0 vB");
    lacks(&o, "bare `sh()`");
}

#[test]
fn pr52_classic_on_bare_sh_refused_text() {
    // §5b (review r211 M-4): `classic` on a bare `sh()` template points to
    // `none` and `wsh()` only, in `create` and `upgrade`.
    let text = "`classic` gives this template no locks: use `--preset none`, or write it in `wsh()` to add locks";
    let o = Cr::new("sh(multi(2,@0,@1,@2))")
        .table(&["--preset", "classic"])
        .run();
    code(&o, 2);
    has(&o, text);
    lacks(&o, "add-wait or add-deadline rows");
    let o = Up::new("sh(multi(2,@0,@1,@2))")
        .table(&["--preset", "classic"])
        .run();
    code(&o, 2);
    has(&o, text);
}

#[test]
fn pr52_units_decode_bare_sh_marks() {
    // §5a (review r212 N-5): `mr units` and `decode` mark add-wait and
    // add-deadline on `sh(multi(…))`'s unit with the bare-`sh()` cause.
    let o = mr(&["units", "sh(multi(2,@0,@1,@2))"]);
    code(&o, 0);
    let marks = out_lines(&o)
        .into_iter()
        .filter(|l| l.contains(MARK))
        .count();
    assert!(marks >= 2, "{}", out(&o));
    lacks(&o, "its P2SH script would be over 520 bytes");
    let fx = Fx::new("sh(multi(2,@0,@1,@2))");
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    code(&o, 0);
    has(&o, MARK);
}

// ---- item 10: a card from elsewhere --------------------------------------------

#[test]
fn pr52_bare_sh_card_from_elsewhere_warned() {
    // §5a, §4 (review r212 M-1): `decode` and `verify` warn per slot, slot 0
    // counting as a row, with the slot's ending.
    let fx = sh_card();
    for verb in ["decode", "verify"] {
        let o = mr(&args(verb, &fx.strings(), &["--network", "testnet"]));
        assert!(o.status.code() != Some(2), "{verb}: {}", err(&o));
        has(&o, &format!("slot 0: {CAUSE}{ENDING}"));
        has(&o, &format!("slot 1: {CAUSE}{ENDING}"));
    }
    // A lock row on a plain `sh(multi(…))` names its own slot only.
    let fx = Fx::new("sh(multi(2,@0,@1,@2))")
        .axis(HEIGHT_ANCHORED)
        .rows(&["add-deadline-height:1"]);
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    has(&o, &format!("slot 1: {CAUSE}{ENDING}"));
    lacks(&o, &format!("slot 0: {CAUSE}"));
}

#[test]
fn pr52_bare_sh_card_export_skips_every_epoch() {
    // §5a, §7 `export` (review r211 M-6, Q3): the slot's members are skipped
    // at every epoch of the range, past E_s as at E_s, never invalid; slot 0
    // counts as a row; the card is kept ("finds nothing" refused).
    let fx = sh_card();
    let ev = fx.card().evaluator().clone();
    let e1 = ev.last_valid_epoch(1).unwrap();
    let e0 = ev.last_valid_epoch(0).unwrap();
    assert!(e1 < e0);
    let to = e1 + 2;
    let range = format!("0..{to}");
    let p = plates(&fx);
    let mut rest: Vec<&str> = vec!["--epochs", &range, "--keys"];
    rest.extend(p.iter().map(String::as_str));
    let o = export(&fx, &rest);
    let d = d8(&fx);
    for s in [0, 1] {
        let head = format!("skipped: slot {s} of card {d} at epochs 0 … ");
        let tail = format!(
            " (owner policy, which `create` refuses: {CAUSE}): no call here takes them; keep this card: its skipped members may hold funds"
        );
        let lines = out_lines(&o);
        let line = lines
            .iter()
            .find(|l| l.starts_with(&head))
            .unwrap_or_else(|| panic!("slot {s}: {}", out(&o)));
        let rest = &line[head.len()..];
        let (last, after) = rest.split_once(' ').expect("the run's end");
        let last: u64 = last.replace(',', "").parse().expect("an epoch");
        assert!(last > e1, "past slot 1's E_s: {line}");
        assert!(
            after.starts_with(tail.trim_start()) || format!(" {after}").starts_with(&tail),
            "{line}"
        );
    }
    lacks(&o, "invalid members");
    has(&o, &format!("slot 0: {CAUSE}{ENDING}"));
    lacks(&o, "importdescriptors");
}

#[test]
fn pr52_bare_sh_card_member_address_refused() {
    // §5a: `member` (with and without `--for-spend`) and `address` refuse a
    // member of such a slot with the slot's refusal, exit 1, past E_s too
    // (ranked before invalidity).
    let fx = sh_card();
    let ev = fx.card().evaluator().clone();
    let past = ev.last_valid_epoch(1).unwrap() + 1;
    let p = plates(&fx);
    let mut tip = tip_args();
    tip.extend(["--network".to_owned(), "testnet".to_owned()]);
    for epoch in ["0".to_owned(), past.to_string()] {
        for (verb, extra) in [
            ("member", vec![]),
            ("member", vec!["--for-spend"]),
            ("address", vec!["--index", "0"]),
        ] {
            let mut rest: Vec<&str> = vec!["--epoch", &epoch, "--slot", "1"];
            rest.extend(extra.iter().copied());
            rest.extend(tip.iter().map(String::as_str));
            rest.push("--keys");
            rest.extend(p.iter().map(String::as_str));
            let o = mr(&args(verb, &fx.strings(), &rest));
            code(&o, 2);
            assert!(
                err(&o).contains(&format!("mr: slot 1: {CAUSE}")),
                "{verb} {extra:?} {epoch}: {}",
                err(&o)
            );
            lacks(&o, "is not valid");
        }
    }
}

// ---- item 12: nested segwit ------------------------------------------------------

#[test]
fn pr52_create_sh_wsh_and_sh_wpkh_cost_lines() {
    // §7 *Spending cost* (item 12): `sh(wsh(pk(@0)))` 414 WU, 103.5 vB, and
    // `sh(wpkh(@0))` 364 WU, 91 vB; the bare-`sh()` refusal never given.
    for (t, vb) in [("sh(wsh(pk(@0)))", "103.5 vB"), ("sh(wpkh(@0))", "91.0 vB")] {
        let o = Cr::new(t).run();
        code(&o, 0);
        let line = c13::line_starting(&o, "  the @0");
        assert!(line.contains(&format!("path: {vb};")), "{t}: {line}");
        lacks(&o, "bare `sh()`");
    }
}

#[test]
fn pr52_create_sh_wsh_lock_row_mints() {
    // §5a (item 12): a nested `sh(wsh(…))` template takes a lock row.
    let rows = slots_file("pr52_shwsh.slots", "keep shift:-1\n");
    let o = Cr::new("sh(wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000)))))")
        .with(&["--delta-blocks", "52560"])
        .table(&["--slots", &rows])
        .run();
    code(&o, 0);
    lacks(&o, "bare `sh()`");
}

#[test]
fn pr52_upgrade_md1_sh_wsh_upgrades() {
    // §5a (item 12): an md1 `sh(wsh(…))` wallet upgrades.
    let o = Up::new("sh(wsh(multi(2,@0,@1,@2)))").run();
    code(&o, 0);
    lacks(&o, "bare `sh()`");
}

// ---- item 1: `current` -----------------------------------------------------------

#[test]
fn pr52_current_slot_valid_one_past_ehi_capped() {
    // §7 `current` (item 1, review r212 M-4): a slot whose E_s is e_hi + 1
    // is answered at e_hi with the cap line for a lead no epoch meets; the
    // same card's slot ending at e_hi (one more epoch of shift) refuses.
    use mr_codec::eval::Tip;
    let base = Fx::new(c13::OH);
    let ev = base.card().evaluator().clone();
    let less = Tip {
        height: TIP.0 - mr_codec::guard::MARGIN_BLOCKS as i64,
        time: TIP.1 - mr_codec::guard::MARGIN_SECONDS as i64,
    };
    let hi = mr_codec::guard::e_hi(&ev, less, mr_codec::guard::DEFAULT_HORIZON_YEARS);
    let e0 = ev.last_valid_epoch(0).unwrap();
    assert!(e0 > hi + 1);
    let k = e0 - (hi + 1);
    let run = |k: u64| {
        let fx = Fx::new(c13::OH).rows(&[&format!("keep shift:+{k}")]);
        assert_eq!(
            fx.card().evaluator().last_valid_epoch(1),
            Some(e0 - k),
            "shift {k}"
        );
        let mut a = args("current", &fx.strings(), &["--network", "testnet"]);
        a.extend(tip_args());
        a.extend(["--lead", "9999y", "--slot", "1"].map(str::to_owned));
        mr(&a)
    };
    let o = run(k);
    code(&o, 0);
    has(&o, "the most the heir's default scan covers");
    let o = run(k + 1);
    code(&o, 8);
    has(&o, "no epoch of slot 1 meets lead 9999y");
    lacks(&o, "the most the heir's default scan covers");
}

// ---- item 6: the unneeded `--accept-typed-letter` texts --------------------------

#[test]
fn pr52_typed_letter_fingerprint_text_with_word1() {
    // §7 `create` (item 6, review r211 N-3): with no given seed checking the
    // seat and a card with fingerprints, the fingerprint text, `--word1 @j`
    // given or not; the `--word1` text only on a card with none.
    let mut c = c13::Cr::preset("owner-heir");
    c.seat_map_off = true;
    let o = c
        .with(&[
            "--word1",
            "@0=abandon",
            "--word1",
            "@1=bacon",
            "--accept-typed-letter",
            "@0",
        ])
        .run();
    code(&o, 0);
    has(
        &o,
        "warning: `--accept-typed-letter @0`: this card carries fingerprints, so a wrong letter of seat @0 can be corrected at recovery; the flag changes nothing",
    );
    lacks(&o, "is given by `--word1 @0`");
}

#[test]
fn pr52_typed_letter_unneeded_by_word1_warned_upgrade() {
    // §7 `create` (item 6): in `upgrade`, a no-fingerprint card whose seat
    // `--word1` alone confirms, the flag given, warned with the `--word1`
    // text, exit 0. The other seats' seeds are given: of two or more typed
    // letters `--word1` confirms none (errata E139).
    let mut u = Up::new(m13b_common::MULTI);
    u.md1_fps = false;
    u.seat_map_off = true;
    let w = format!("@0={}", u.seed(0).word1());
    let s = crate::m11_common::seeds_arg(&[&u.owners[1], &u.owners[2]]);
    let o = u
        .with(&[
            "--no-fingerprints",
            "--word1",
            &w,
            "--seeds",
            &s,
            "--accept-typed-letter",
            "@0",
        ])
        .run();
    code(&o, 0);
    has(
        &o,
        "warning: `--accept-typed-letter @0`: seat @0's letter is given by `--word1 @0`; the flag changes nothing",
    );
    lacks(&o, "this card carries fingerprints");
}

// ---- item 7: `upgrade`'s deadline guardrail on a lock `open` set --------------
//
// Rewritten by spec PR 54 (build readings of PRs 51 and 52, item 6):
// `upgrade` takes `create`'s E47 exception, its deadline test at the first
// receivable epoch leaving out every lock that `open` set, on every row;
// the hand-out re-tests such a lock.

/// The OH `upgrade` with Δ = 52,560 blocks.
fn oh_up() -> Up {
    let mut u = Up::new(m13b_common::OH);
    u.axis = vec!["--delta-blocks".into(), "52560".into()];
    u
}

/// The deadline guardrail's line for slot 1's `open` lock (§6: "(any
/// time, an open row)"), refused as already past.
const OPEN_LOCK_PAST: &str =
    "`--slots` line 1 (slot 1), epoch 0: deadline: height 1 (any time, an open row): already past";

/// The line a refusal of only an `open` row's lock adds when the open test
/// refused the member (§6, errata E52 R2-24).
const OPEN_LOCK_NOTE: &str = "(the open row's lock: `--open-slot` lifts this too)";

/// `mr address --epoch 0 --slot 1 --index 0` of an `upgrade`d card, with
/// the md1's plates, at `u`'s tip, and `extra`.
fn address_of(u: &Up, card: &[String], extra: &[&str]) -> Output {
    let mut a = args("address", card, &["--network", "testnet"]);
    a.extend([
        "--height".to_owned(),
        u.tip.0.to_string(),
        "--time".to_owned(),
        u.tip.1.to_string(),
    ]);
    a.extend(["--epoch", "0", "--slot", "1", "--index", "0", "--keys"].map(str::to_owned));
    a.extend((0..u.n()).map(|i| u.plate(i, true)));
    // Errata E57: the plates alone fill every seat: their kit-note values,
    // each over every seat's key (journeys r7 R7-2).
    let id = card_set_id(card);
    let all: Vec<bitcoin::bip32::Xpub> = (0..u.n()).map(|j| u.xpub(j)).collect();
    for i in 0..u.n() {
        a.extend([
            "--seat-check".to_owned(),
            format!("@{i}={}", sc_at(&id, i, &all)),
        ]);
    }
    a.extend(extra.iter().map(|x| (*x).to_owned()));
    mr(&a)
}

#[test]
fn pr52_upgrade_open_lock_deadline_refused_without_open_slot() {
    // §6 (spec PR 54 item 6, reversing this row's PR 52 item 7 reading):
    // at `upgrade` an unmarked `open` row's lock, already past, is left
    // out of the deadline test, so the run passes without `--open-slot`,
    // exit 0, with no open-lock note and no "override: --open-slot". At
    // hand-out, where `address` runs the open refusal and the deadline
    // guardrail again, that row's member is refused with the note and
    // "override: --open-slot", and handed out with `--open-slot`. (The
    // row's name is kept; its `upgrade` half is now a negative test.)
    let open = slots_file("pr52_up_open_refused.slots", "keep open\n");
    let u = oh_up().table(&["--slots", &open]);
    let o = u.run();
    code(&o, 0);
    lacks(&o, OPEN_LOCK_PAST);
    lacks(&o, "`--open-slot` lifts this");
    lacks(&o, "override: --open-slot");
    let card = m13b_common::card_of(&o);
    let a = address_of(&u, &card, &[]);
    code(&a, 8);
    has(&a, OPEN_LOCK_NOTE);
    has(&a, "override: --open-slot");
    lacks(&a, "override: --accept-deadline");
    code(&address_of(&u, &card, &["--open-slot"]), 0);
}

#[test]
fn pr52_upgrade_open_slot_lifts_open_lock_deadline() {
    // §6, §7 `create` (spec PR 54 item 6, reversing PR 52 Build impact
    // (7)): an `--open-slot` that would lift only an `open` lock lifts
    // nothing at `upgrade`, so it is warned as unneeded, exit 0. (The
    // row's name is kept.)
    let open = slots_file("pr52_up_open_lifted.slots", "keep open\n");
    let o = oh_up()
        .table(&["--slots", &open])
        .with(&["--open-slot"])
        .run();
    code(&o, 0);
    lacks(&o, OPEN_LOCK_PAST);
    has(
        &o,
        "warning: `--open-slot`: no row of this card needs it at `upgrade`; the flag changes nothing",
    );
}

#[test]
fn pr52_upgrade_marked_open_row_without_bit_refused() {
    // §6 (spec PR 54 item 6): a marked `open` row is still refused at
    // `upgrade` by the open test without `--open-slot`, exit 1; with
    // `--open-slot` the run passes, sets the row's open-consent bit, and
    // the flag is not warned as unneeded.
    let open = slots_file("pr52_up_open_marked.slots", "keep open\n");
    let o = oh_up()
        .table(&["--slots", &open])
        .with(&["--own-wallet", "1"])
        .run();
    code(&o, 8);
    has(&o, "override: --open-slot");
    lacks(&o, OPEN_LOCK_PAST);
    let o = oh_up()
        .table(&["--slots", &open])
        .with(&["--own-wallet", "1", "--open-slot"])
        .run();
    code(&o, 0);
    lacks(&o, OPEN_LOCK_PAST);
    lacks(&o, "`--open-slot`: no row of this card needs it");
    let card = m13b_common::minted_card(&o, mr_codec::Network::Testnet);
    assert_eq!(
        card.header.own_wallet,
        Some(vec![mr_codec::header::OwnMark::Marked {
            open_consent: true
        }])
    );
}
