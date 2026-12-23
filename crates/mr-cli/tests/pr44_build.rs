//! Spec PR 44 ("Four build readings", §2, §5a, §6, §7) at the CLI:
//! `export` keeps each member the row check refuses at its epoch out of
//! every call and output, names such members per card and slot, prints a
//! member's descriptors only for a `--next` member target, and counts a
//! target as emitted only when its descriptors print; and the key texts a
//! `--sibling-keys` value or a `--keys-file` line can draw name that flag,
//! or the file line's form. Each test is one TRACE row (its name is the
//! row's).

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;

use std::process::Output;

use m11_common::*;
use m12_common::{
    CALL_FEED, OH, export, export_plates, export_tip, lines_with, plates, scan_objects,
};
use m13a_common::{Cr, card_strings, ok};
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;

/// `m11_cross`'s mixing card: slot 1 turns @1's block wait into a height
/// deadline beside its time deadline, a path with both kinds of `after()`
/// at every epoch (a row `create` refuses: a card of another release).
const MIX: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1950000000),older(144)))))";

/// The row check's cause for the mixing card's slot 1.
const MIX_CAUSE: &str = "the row creates timelock mixing on a path (a height and a time after(), or a block and a time older(); BIP 379)";

/// `m9_guard`'s INSANE template with a deadline: `keep off keep` leaves an
/// `or_d` whose X is never dissatisfiable, which does not type.
const INSANE: &str =
    "wsh(or_d(or_i(and_v(v:pk(@0),pk(@1)),pk(@2)),and_v(v:pk(@3),after(1260000))))";

/// The mixing card (S = 2; slot 1's members fail the row check at every
/// epoch). At [`TIP`] the default scan covers epochs 0 … 12.
fn mix() -> Fx {
    Fx::new(MIX)
        .axis(EpochAxis {
            delta_height: Some(52_560),
            delta_time: Some(15_778_800),
            anchor_height: Some(900_000),
            anchor_time: None,
        })
        .rows(&["keep to-deadline:0"])
}

/// The ill-typed card (S = 3): slot 1 is ill-typed at every epoch; slot 2
/// ends at epoch 20 (Δ = 16,384 blocks), so (21, 2) is invalid.
fn insane() -> Fx {
    Fx::new(INSANE)
        .axis(EpochAxis {
            delta_height: Some(16_384),
            ..HEIGHT
        })
        .rows(&["keep off keep", "keep keep shift:+30420"])
}

/// The card digest's first 8 hex digits.
fn d8(fx: &Fx) -> String {
    fx.card().digest().to_hex()[..8].to_owned()
}

/// The full skip line of slot `s` (no `--next` target among its members).
fn skip_line(fx: &Fx, s: usize, runs: &str, cause: &str) -> String {
    let d = d8(fx);
    format!(
        "skipped: slot {s} of card {d} at epochs {runs} (owner policy, which `create` refuses: {cause}): no call here takes them; keep this card: its skipped members may hold funds; for a member's descriptor, run `mr export SAME_ARGUMENTS --next 0:{d}:EPOCH/{s}`, EPOCH one of those epochs"
    )
}

/// The skip line ending at "may hold funds".
fn short_skip_line(fx: &Fx, s: usize, runs: &str, cause: &str) -> String {
    let d = d8(fx);
    format!(
        "skipped: slot {s} of card {d} at epochs {runs} (owner policy, which `create` refuses: {cause}): no call here takes them; keep this card: its skipped members may hold funds"
    )
}

/// The chain numbers of slot 1's members (S = 2): 2·(2e + 1) and its
/// change chain, for e in 0 … 12.
fn slot1_chains() -> Vec<u32> {
    (0..=12u32).flat_map(|e| [4 * e + 2, 4 * e + 3]).collect()
}

/// Whether `text` holds a descriptor key on one of slot 1's chains.
fn has_slot1_descriptor(text: &str) -> bool {
    slot1_chains()
        .iter()
        .any(|c| text.contains(&format!("/{c}/*")))
}

/// The stdout lines.
fn out_lines(o: &Output) -> Vec<String> {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// `export` with the plate of seat 0 only (seat 1 missing) and the tip.
fn export_seat0(fx: &Fx, rest: &[&str]) -> Output {
    let p = fx.plate(0);
    let mut a: Vec<&str> = vec!["--keys", &p];
    a.extend_from_slice(rest);
    export_tip(fx, &a)
}

// ---- (2) the members the row check refuses: in no call or output -------------

/// §5a, §7 `export` (spec PR 44 (2), review r168 C-1, r169 I-1, r170 M-3):
/// a member the row check refuses at its epoch is put into no call: the
/// main and probe scans hold slot 0's members only, and `--history`'s
/// address-index list and Core imports neither.
#[test]
fn pr44_export_rowcheck_members_in_no_call() {
    let fx = mix();
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let objs = scan_objects(&out(&o));
    // Slot 0's 13 members, two descriptors each, in the main and probe
    // calls.
    assert_eq!(objs.len(), 2 * 13 * 2, "{}", out(&o));
    assert!(!has_slot1_descriptor(&out(&o)), "{}", out(&o));
    assert!(
        lines_with(&out(&o), "member (")
            .iter()
            .all(|l| l.contains(", 0) "))
    );
    let o = export_plates(&fx, &["--history"]);
    code(&o, 0);
    assert!(out(&o).contains("importdescriptors"), "{}", out(&o));
    assert!(!has_slot1_descriptor(&out(&o)), "{}", out(&o));
}

/// §7 `export` *Members the row check refuses* (spec PR 44 (2), review
/// r170 M-5, r171 M-1, M-6): one line per card and slot, on stdout and as
/// a warning on stderr, naming the epochs in runs and the row check's
/// cause, with the keep-the-card clause and the `--next` command.
#[test]
fn pr44_export_skip_line_stdout_stderr() {
    let fx = mix();
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    let line = skip_line(&fx, 1, "0 … 12", MIX_CAUSE);
    assert_eq!(
        out_lines(&o).iter().filter(|l| **l == line).count(),
        1,
        "{}",
        out(&o)
    );
    assert!(
        err(&o)
            .replace("\r\n", "\n")
            .lines()
            .any(|l| l == format!("warning: {line}")),
        "{}",
        err(&o)
    );
}

/// §7 `export` (spec PR 44 (2)): "The skip does not depend on the seating,
/// so the line is printed once per card and slot, not per seating".
#[test]
fn pr44_export_skip_line_once_with_seatings() {
    let mut fx = mix().no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let o = export(
        &fx,
        &["--epochs", "0..2", "--try-seatings", "--keys", &p[0], &p[1]],
    );
    code(&o, 0);
    assert!(out(&o).contains("seating 2 of 2"), "{}", out(&o));
    let line = skip_line(&fx, 1, "0 … 2", MIX_CAUSE);
    assert_eq!(
        out_lines(&o).iter().filter(|l| **l == line).count(),
        1,
        "{}",
        out(&o)
    );
    assert!(!has_slot1_descriptor(&out(&o)), "{}", out(&o));
}

/// §7 `--heir-file` (spec PR 44 (2), review r170 M-3, r172 N-5): the heir
/// file holds no skipped member's descriptor and names them by the skip
/// line ending at "may hold funds".
#[test]
fn pr44_export_heir_file_short_skip_line() {
    let fx = mix();
    let path = scratch("pr44_heir.txt", "");
    std::fs::remove_file(&path).expect("fresh path");
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    let text = std::fs::read_to_string(&path)
        .expect("heir file")
        .replace("\r\n", "\n");
    let short = short_skip_line(&fx, 1, "0 … 12", MIX_CAUSE);
    assert!(text.lines().any(|l| l == short), "{text}");
    assert!(!text.contains("for a member's descriptor"), "{text}");
    assert!(!has_slot1_descriptor(&text), "{text}");
    // Stdout keeps the full line.
    has(&o, &skip_line(&fx, 1, "0 … 12", MIX_CAUSE));
}

/// §7 `--heir-file` (spec PR 44 (2), review r171 N-5, r172 N-4): a run that
/// skips a slot for the row check prints the privacy line's variant.
#[test]
fn pr44_export_heir_privacy_variant() {
    let fx = mix();
    let path = scratch("pr44_heir_privacy.txt", "");
    std::fs::remove_file(&path).expect("fresh path");
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    has(
        &o,
        "privacy: this file holds every descriptor but the skipped members' (named in the file), and so every address of those descriptors, of these sets,",
    );
    // A card the row check passes keeps the line as it was.
    let fx = Fx::new(OH);
    let path = scratch("pr44_heir_privacy_oh.txt", "");
    std::fs::remove_file(&path).expect("fresh path");
    let o = export_plates(&fx, &["--heir-file", &path]);
    code(&o, 0);
    has(
        &o,
        "privacy: this file holds every descriptor, and so every address, of these sets,",
    );
}

/// §4, §5a (spec PR 44 (2); a build reading: §4's "every recovery verb
/// (`decode`, `verify`, `export`, `member --for-spend`) … prints a
/// warning", which the empty-scan cause line cites as "§4's 'owner
/// policy' warning above"): `export` prints §4's warning on stderr, with
/// the row check's new ending.
#[test]
fn pr44_export_prints_policy_warning() {
    let fx = mix();
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    has(
        &o,
        &format!(
            "slot 1, epoch 0: {MIX_CAUSE}: owner policy, which `create` refuses; recovery skips this row's members that fail it and derives the rest"
        ),
    );
}

/// §7 `export` "Recovery" (spec PR 44 (2), review r171 M-6, r172 M-5, r173
/// M-2): on a card with a row the row check refuses, the "finds nothing"
/// footer says not to take the run as empty, also in a run that does not
/// reach the slot; a card without such a row does not.
#[test]
fn pr44_export_empty_scan_cause_line() {
    let line = "  a row the row check refuses (§4's 'owner policy' warning above; a 'skipped: …' line where the run reaches its slot), or a slot whose written form fails (its 'note: … internal error' line above), is not scanned: do not take this run as empty, and keep this card";
    let fx = mix();
    let o = export_plates(&fx, &[]);
    code(&o, 0);
    assert!(out_lines(&o).iter().any(|l| l == line), "{}", out(&o));
    // A run whose target is slot 0's: no skip line, the footer line still.
    let o = export_plates(&fx, &["--next", "0:3/0"]);
    code(&o, 0);
    lacks(&o, "skipped: slot 1");
    assert!(out_lines(&o).iter().any(|l| l == line), "{}", out(&o));
    let o = export_plates(&Fx::new(OH), &[]);
    code(&o, 0);
    lacks(&o, "a row the row check refuses");
}

// ---- (2) `--next` member targets ----------------------------------------------

/// §7 `export` (spec PR 44 (2), review r170 I-1, I-2, M-7): a `--next`
/// member target the row check refuses prints its descriptors, receive and
/// change on lines of their own, under a head naming the cause, in no call;
/// beside a target the run scans, the run prints its calls.
#[test]
fn pr44_export_target_descriptor_lines() {
    let fx = mix();
    let d = d8(&fx);
    let o = export_plates(&fx, &["--next", "0:1/1", "--next", "0:0/0"]);
    code(&o, 0);
    let lines = out_lines(&o);
    let head = format!(
        "member (1, 1) [card {d}] is skipped (owner policy, which `create` refuses: {MIX_CAUSE}); its descriptors, for a recovery by hand with other tools:"
    );
    let i = lines
        .iter()
        .position(|l| *l == head)
        .unwrap_or_else(|| panic!("{}", out(&o)));
    let receive = lines[i + 1]
        .strip_prefix("  receive: ")
        .expect("receive line");
    let change = lines[i + 2]
        .strip_prefix("  change: ")
        .expect("change line");
    // Chain 6 (2·(2·1 + 1)) and its change chain 7, `h` steps, checksummed.
    assert!(
        receive.starts_with("wsh(") && receive.contains("/6/*"),
        "{receive}"
    );
    assert!(
        change.starts_with("wsh(") && change.contains("/7/*"),
        "{change}"
    );
    for x in [receive, change] {
        assert!(x.contains("270028h/1h/"), "{x}");
        assert_eq!(x.rsplit_once('#').map(|(_, c)| c.len()), Some(8), "{x}");
    }
    // In no call: the calls hold member (0, 0) only.
    let objs = scan_objects(&out(&o));
    assert_eq!(objs.len(), 4, "{}", out(&o));
    for ob in &objs {
        let desc = ob["desc"].as_str().unwrap();
        assert!(!desc.contains("/6/*") && !desc.contains("/7/*"), "{desc}");
    }
}

/// §7 `export` (spec PR 44 (2), review r172 M-2, r173 N-1): a run whose
/// only targets are members the row check refuses, which emits them, has
/// no call: it prints their lines, closes with "nothing to scan: the
/// members the `--next` targets name are skipped (above)" and exits 0.
#[test]
fn pr44_export_targets_only_run_exits_zero() {
    let fx = mix();
    let o = export_plates(&fx, &["--next", "0:1/1", "--next", "0:2/1"]);
    code(&o, 0);
    let lines = out_lines(&o);
    assert!(
        lines.iter().any(|l| l.starts_with("  receive: ")),
        "{}",
        out(&o)
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("nothing to scan: the members the `--next` targets name are skipped (above)")
    );
    assert!(!out(&o).contains(CALL_FEED), "{}", out(&o));
    lacks(&o, "a scan that finds nothing");
}

/// §7 `export` (spec PR 44 (2), review r172 N-5): in a run whose `--next`
/// targets include every skipped member of the slot in the run, the skip
/// line ends at "may hold funds".
#[test]
fn pr44_export_skip_line_short_for_targets() {
    let fx = mix();
    let o = export_plates(&fx, &["--next", "0:1/1", "--next", "0:2/1"]);
    code(&o, 0);
    let short = short_skip_line(&fx, 1, "1 … 2", MIX_CAUSE);
    assert!(out_lines(&o).iter().any(|l| *l == short), "{}", out(&o));
    lacks(&o, "for a member's descriptor");
}

/// §7 `export` (spec PR 44 (2), review r170 I-2, r172 M-1): a target whose
/// script md-codec does not write gets one head with its fixed <reason>,
/// "no descriptor can be written for it (it is not well-typed)", once per
/// target, whatever the seatings.
#[test]
fn pr44_export_no_descriptor_head_once() {
    let fx = insane();
    let d = d8(&fx);
    let o = export_plates(&fx, &["--next", "0:0/1", "--next", "0:0/0"]);
    code(&o, 0);
    let lines = out_lines(&o);
    let heads: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("member (0, 1) "))
        .collect();
    assert_eq!(heads.len(), 1, "{}", out(&o));
    assert!(
        heads[0].starts_with(&format!(
            "member (0, 1) [card {d}] is skipped (owner policy, which `create` refuses: the member is not valid miniscript policy: not well-typed: "
        )),
        "{}",
        heads[0]
    );
    assert!(
        heads[0].ends_with("); no descriptor can be written for it (it is not well-typed)"),
        "{}",
        heads[0]
    );
    lacks(&o, "skipped: member (0, 1)");
    // Under several seatings, still once.
    let mut fx = insane().no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let mut a: Vec<&str> = vec![
        "--epochs",
        "0..0",
        "--try-seatings",
        "--next",
        "0:0/1",
        "--next",
        "0:0/0",
        "--keys",
    ];
    a.extend(p.iter().map(String::as_str));
    let o = export(&fx, &a);
    code(&o, 0);
    assert!(out(&o).contains("seating 24 of 24"), "{}", out(&o));
    assert_eq!(
        out_lines(&o)
            .iter()
            .filter(|l| l.starts_with("member (0, 1) "))
            .count(),
        1,
        "{}",
        out(&o)
    );
}

/// §7 `export` (spec PR 44 (2), review r169 M-7, r170 M-1, r171 N-4, r172
/// N-2): a card whose `--next` targets emit no member, none for want of a
/// seat, some of them skipped, is named by each target's cause, "card <c>:
/// no member the `--next` targets name is emitted: (<e>, <s>) <cause>; …";
/// in an empty run the refusal says "(each card's cause is named above)".
#[test]
fn pr44_export_mixed_target_naming() {
    let fx = insane();
    let o = export_plates(&fx, &["--next", "0:0/1", "--next", "0:21/2"]);
    code(&o, 2);
    has(
        &o,
        "card 1: no member the `--next` targets name is emitted: (0, 1) the row check refuses it (owner policy; no descriptor can be written for it); (21, 2) invalid",
    );
    assert!(
        err(&o).contains("(each card's cause is named above)"),
        "{}",
        err(&o)
    );
    lacks(&o, "targets name is valid");
    // The no-descriptor head prints before the refusal.
    has(&o, "member (0, 1) [card ");
}

/// §7 `export` (spec PR 44 (2), review r172 M-3, r173 N-2, M-1): a skipped
/// target never stands in for a member the card lacks a seat for: beside a
/// target with a seat missing the run is refused, and the skipped target
/// no seating fills gets one head naming the missing seat, before the
/// refusal.
#[test]
fn pr44_export_skipped_target_beside_seatless_refused() {
    let fx = mix();
    let d = d8(&fx);
    let o = export_seat0(&fx, &["--next", "0:1/1", "--next", "0:0/0"]);
    code(&o, 2);
    has(&o, "card 1: seat @1 (letter B");
    let head = format!(
        "member (1, 1) [card {d}] is skipped (owner policy, which `create` refuses: {MIX_CAUSE}); no descriptor can be written for it: no seating fills it (seat @1 missing)"
    );
    assert_eq!(
        out_lines(&o).iter().filter(|l| **l == head).count(),
        1,
        "{}",
        out(&o)
    );
    assert!(err(&o).contains("nothing to export"), "{}", err(&o));
    assert!(err(&o).contains("missing seats"), "{}", err(&o));
}

/// §7 `export` (spec PR 44 (2), review pr44 r1 M-2): a skipped `--next`
/// member target beside a bundle account target is not a targets-only run:
/// the account's descriptors are in the run's calls, the skipped target's
/// lines print, and the run does not close with "nothing to scan".
#[test]
fn pr44_export_skipped_target_beside_account_target() {
    let mut fx = mix();
    fx.bundle = Some(vec![m12_common::held_entry(
        mr_codec::header::Purpose::Bip84,
        0,
    )]);
    let s = m12_common::seeds(&fx, &[0, 1]);
    let o = export_plates(
        &fx,
        &["--seeds", &s, "--next", "0:1/1", "--next", "0:held:84:0"],
    );
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    assert!(!t.contains("nothing to scan"), "{t}");
    assert!(t.contains(CALL_FEED), "{t}");
    // The account's descriptors are scanned; the skipped target's are not.
    let objs = scan_objects(&t);
    assert!(!objs.is_empty(), "{t}");
    for ob in &objs {
        let desc = ob["desc"].as_str().unwrap();
        assert!(desc.starts_with("wpkh("), "{desc}");
    }
    assert!(
        out_lines(&o)
            .iter()
            .any(|l| l.starts_with("  receive: wsh(")),
        "{t}"
    );
}

/// §7 `export` (spec PR 44 (2), review pr44 r1 M-2, r173 M-1): with
/// `--try-seatings`, a skipped target gets, under each seating with a seat
/// missing, a head naming it ("seat @<i> missing"), and under each seating
/// that fills it, its receive and change lines; a target no seating fills
/// gets the one "no seating fills it" head instead.
#[test]
fn pr44_export_per_seating_missing_head() {
    let mut fx = Fx::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:pk(@2),and_v(v:after(1950000000),older(144))))))",
    )
    .axis(EpochAxis {
        delta_height: Some(52_560),
        delta_time: Some(15_778_800),
        anchor_height: Some(900_000),
        anchor_time: None,
    })
    .rows(&["keep to-deadline:0"])
    .no_fingerprints();
    fx.shared_path = true;
    let d = d8(&fx);
    let p = plates(&fx);
    let sd = m12_common::seeds(&fx, &[0, 1, 2]);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..2",
            "--try-seatings",
            "--seeds",
            &sd,
            "--keys",
            &p[0],
            &p[1],
            "--next",
            "0:1/1",
            "--accept-unconfirmed-seeds",
        ],
    );
    code(&o, 0);
    has(&o, W6);
    let lines = out_lines(&o);
    // Heads are matched by their seating tag, not by seating number: the
    // seating order is not the rule (PR 44 Minors re-check, Nit 3).
    let head_pre = format!("member (1, 1) [card {d}, seating ");
    let cause = format!("] is skipped (owner policy, which `create` refuses: {MIX_CAUSE}); ");
    let heads: Vec<(usize, String, &str)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let rest = l.strip_prefix(&head_pre)?;
            let close = rest.find(&cause)?;
            let tag = rest[..close].to_owned();
            assert!(tag.parse::<u32>().is_ok(), "{l}");
            Some((i, tag, &rest[close + cause.len()..]))
        })
        .collect();
    // Eight seatings, one head each: the plates' placements leave a seat
    // missing in six, and two fill it.
    assert_eq!(heads.len(), 8, "{}", out(&o));
    let mut tags: Vec<&String> = heads.iter().map(|(_, t, _)| t).collect();
    tags.sort();
    tags.dedup();
    assert_eq!(tags.len(), 8, "{}", out(&o));
    let mut missing = 0;
    let mut filled = 0;
    for (i, _, tail) in &heads {
        if let Some(seat) = tail
            .strip_prefix("no descriptor can be written for it: seat @")
            .and_then(|t| t.strip_suffix(" missing"))
        {
            assert!(matches!(seat, "0" | "1" | "2"), "{tail}");
            missing += 1;
        } else {
            assert_eq!(
                *tail,
                "its descriptors, for a recovery by hand with other tools:",
                "{}",
                out(&o)
            );
            assert!(
                lines[i + 1].starts_with("  receive: wsh("),
                "{}",
                lines[i + 1]
            );
            assert!(
                lines[i + 2].starts_with("  change: wsh("),
                "{}",
                lines[i + 2]
            );
            filled += 1;
        }
    }
    assert_eq!((missing, filled), (6, 2), "{}", out(&o));
    assert!(!out(&o).contains("no seating fills it"), "{}", out(&o));
}

/// §7 `export` (spec PR 44 (2), review pr44 r1 N-4; PR 44 Minors re-check
/// Nit 2): a targets-only run (no scanned member) over the K! bound is
/// refused with the count and the bound, and without the "the scan would
/// take <time> per window" clause: it has no scan to time.
#[test]
fn pr44_export_targets_only_bound_no_scan_time() {
    let mut fx = Fx::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:pk(@2),and_v(v:after(1950000000),older(144))))))",
    )
    .axis(EpochAxis {
        delta_height: Some(52_560),
        delta_time: Some(15_778_800),
        anchor_height: Some(900_000),
        anchor_time: None,
    })
    .rows(&["keep to-deadline:0"])
    .no_fingerprints();
    fx.shared_path = true;
    let p = plates(&fx);
    let sd = m12_common::seeds(&fx, &[0, 1, 2]);
    let o = export(
        &fx,
        &[
            "--epochs",
            "0..2",
            "--try-seatings",
            "1",
            "--seeds",
            &sd,
            "--keys",
            &p[0],
            &p[1],
            "--next",
            "0:1/1",
        ],
    );
    code(&o, 8);
    has(
        &o,
        "8 seatings exceed the bound 1! = 1: raise K with `--try-seatings K`",
    );
    lacks(&o, "the scan would take");
}

/// §7 `export` (spec PR 44 (2), review pr44 r1 N-5; PR 44 Minors re-check
/// Nit 2): the per-target cause list of "no member the `--next` targets
/// name is emitted" names each target once, a doubled `--next` included.
#[test]
fn pr44_export_cause_list_each_target_once() {
    let fx = insane();
    let o = export_plates(
        &fx,
        &["--next", "0:0/1", "--next", "0:0/1", "--next", "0:21/2"],
    );
    code(&o, 2);
    has(
        &o,
        "card 1: no member the `--next` targets name is emitted: (0, 1) the row check refuses it (owner policy; no descriptor can be written for it); (21, 2) invalid",
    );
}

/// §7 `export` (spec PR 44 (2), review r171 M-2): a card whose only target
/// is skipped and filled by no seating is named by its cause, not refused
/// for want of a seat; its missing seat still gets the missing-seat line,
/// for its remedy; the refusal's head names both, "(each card's missing
/// seats or cause are named above)" (spec PR 48 (10), review r189 I-1,
/// M-1: the card's own missing-seat lines count as a seat missing).
#[test]
fn pr44_export_skipped_target_seat_lines_without_refusal() {
    let fx = mix();
    let o = export_seat0(&fx, &["--next", "0:1/1"]);
    code(&o, 2);
    has(
        &o,
        "card 1: no member the `--next` targets name is emitted: (1, 1) the row check refuses it (owner policy; no descriptor can be written for it)",
    );
    has(&o, "card 1: seat @1 (letter B");
    assert!(
        err(&o).contains("(each card's missing seats or cause are named above)"),
        "{}",
        err(&o)
    );
    lacks(&o, "nothing to export for card 1");
}

/// §7 SAME_ARGUMENTS (spec PR 44 (2), review r171 M-1, r172 M-4): the help
/// defines SAME_ARGUMENTS as the run's arguments less its `--next`,
/// `--heir-file` and `--history` values.
#[test]
fn pr44_export_same_arguments_help() {
    let o = mr(&["export", "--help"]);
    code(&o, 0);
    let t: String = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        t.contains("SAME_ARGUMENTS, in a command `export` prints, is this run's arguments less its --next, --heir-file and --history values"),
        "{t}"
    );
}

/// §5a, §7 `member`, `address` (spec PR 44 (2), review r168 I-1; as
/// built): `member`, with or without `--for-spend`, and `address` refuse
/// a member the row check refuses, exit 1.
#[test]
fn pr44_member_address_refuse_rowcheck_member() {
    let fx = mix();
    let sd = seeds_arg(&fx.owners.iter().collect::<Vec<_>>());
    let mut tip = tip_args();
    tip.extend(["--network".to_owned(), "testnet".to_owned()]);
    for (verb, extra) in [
        ("member", vec![]),
        ("member", vec!["--for-spend"]),
        ("address", vec!["--index", "0"]),
    ] {
        let mut rest: Vec<&str> = vec!["--epoch", "1", "--slot", "1", "--seeds", &sd];
        rest.extend(extra.iter().copied());
        rest.extend(tip.iter().map(String::as_str));
        let o = mr(&args(verb, &fx.strings(), &rest));
        code(&o, 2);
        assert!(
            err(&o).contains(&format!("slot 1, epoch 1: {MIX_CAUSE}")),
            "{verb} {extra:?}: {}",
            err(&o)
        );
    }
}

// ---- (4) the key texts of a `--sibling-keys` value and a file line ---------

/// A `create` run with a `--sibling` card of other seeds and `value` as
/// its `--sibling-keys` value.
fn sibling_keys(value: &str) -> Output {
    let mut other = Cr::new(m12_common::MULTI);
    other.owners = (0..3).map(|j| SeedSpec::tag(j, "other")).collect();
    let o = other.run();
    ok(&o);
    let card = card_strings(&o).join(" ");
    let mut c = Cr::new(m12_common::MULTI);
    c.sibling = vec![
        "--sibling".into(),
        card,
        "--sibling-keys".into(),
        value.into(),
    ];
    c.run()
}

/// The testnet record of `spec`'s seed at `path` (no `m/`), with its
/// fingerprint.
fn record_at(spec: &SeedSpec, path: &str) -> String {
    let seed = spec.seed().expect("seed");
    let dp: bitcoin::bip32::DerivationPath = format!("m/{path}").parse().unwrap();
    let x = seed.xpub_at(&dp, mr_codec::Network::Testnet).expect("xpub");
    format!("[{}/{path}]{x}", seed.master_fingerprint())
}

/// §7 `--keys` paragraph (spec PR 44 (4)): a `--sibling-keys` value that
/// looks like seed material names `--sibling-keys`, not `--keys`.
#[test]
fn pr44_sibling_keys_seed_material_names_flag() {
    let o = sibling_keys(&ms1_of(&SeedSpec::tag(0, "pr44")));
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys` value 1: key 1: this value looks like an ms1 string (not echoed): seeds go in `--seeds`, and `--sibling-keys` takes mk1 plates or `[fingerprint/path]xpub` records",
    );
    lacks(&o, "`--keys` takes");
}

/// §7 (spec PR 44 (4)): the missing-strings refusal of a `--sibling-keys`
/// value names `--sibling-keys` and has no "; in `--keys-file`, …" clause.
#[test]
fn pr44_sibling_keys_missing_strings_no_file_clause() {
    let plate = Fx::new(m12_common::MULTI).plate(0);
    let first = plate.split(' ').next().unwrap().to_owned();
    let o = sibling_keys(&first);
    code(&o, 2);
    let e = err(&o);
    assert!(
        e.contains("`--sibling-keys` value 1: key 1: string 1 of a 2-string mk1 plate, given without the plate's other strings: give every string of the plate: in `--sibling-keys`, in one quoted value or as values one after another\n"),
        "{e}"
    );
    assert!(!e.contains("--keys-file"), "{e}");
}

/// §2, §7 (spec PR 44 (4), review r170 M-8): a `--sibling-keys` record a
/// shell stripped of its `'`s is refused with the advice's example naming
/// `--sibling-keys`; two records a shell merged get the merged-records
/// hint naming it too.
#[test]
fn pr44_sibling_keys_hints_name_flag() {
    let rec = record_at(&SeedSpec::tag(0, "pr44"), "270028'/1'/0'");
    let o = sibling_keys(&rec.replace('\'', ""));
    code(&o, 2);
    has(
        &o,
        "`--sibling-keys` value 1: key 1: the record's path has no hardened step, but its xpub's last step is hardened: if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--sibling-keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)",
    );
    let merged = format!("{} @1={}x", rec.replace('\'', ""), rec.replace('\'', ""));
    let o = sibling_keys(&merged);
    code(&o, 2);
    has(
        &o,
        "; if a shell merged records, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--sibling-keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)",
    );
    lacks(&o, "(`--keys \"@0");
}

/// §2 (spec PR 44 (4)): a `--sibling-keys` record at a path with no
/// hardened step is warned of with the example naming `--sibling-keys`.
#[test]
fn pr44_sibling_keys_unhardened_warning_names_flag() {
    let rec = record_at(&SeedSpec::tag(0, "pr44"), "0/0/0");
    let o = sibling_keys(&rec);
    assert!(
        err(&o).replace("\r\n", "\n").lines().any(|l| l == "warning: `--sibling-keys` value 1: key 1: the record's path has no hardened step, unlike every Refugium path `m/Pr'/coin'/(32·r + i)'` (spec §3); if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--sibling-keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)"),
        "{}",
        err(&o)
    );
}

/// `verify` of the owner-heir card with a `--keys-file` of `lines`.
fn verify_keys_file(name: &str, lines: &str) -> Output {
    let fx = Fx::new(OH);
    let path = scratch(name, lines);
    let mut a = args("verify", &fx.strings(), &["--keys-file", &path]);
    a.extend(testnet());
    mr(&a)
}

/// §2 (spec PR 44 (4), review r169 N-3): a `--keys-file` line's record at a
/// path with no hardened step is warned of in the file line's form: "…
/// (spec §3); a `--keys-file` line is read as written: if the path should
/// be hardened, write each hardened step with h or `'`".
#[test]
fn pr44_keys_file_unhardened_warning_file_form() {
    let rec = record_at(&SeedSpec::tag(0, "pr44"), "0/0/0");
    let o = verify_keys_file("pr44_unhardened.keys", &format!("{rec}\n"));
    assert!(
        err(&o).replace("\r\n", "\n").lines().any(|l| l == "warning: `--keys-file` line 1: key 1: the record's path has no hardened step, unlike every Refugium path `m/Pr'/coin'/(32·r + i)'` (spec §3); a `--keys-file` line is read as written: if the path should be hardened, write each hardened step with h or `'`"),
        "{}",
        err(&o)
    );
    lacks(&o, "shell");
}

/// §2 (spec PR 44 (4), review r171 M-5): a `--keys-file` line's record whose
/// path has no hardened step but whose xpub's last step is hardened is
/// refused in the file line's form, with no shell advice.
#[test]
fn pr44_keys_file_stripped_refusal_file_form() {
    let rec = record_at(&SeedSpec::tag(0, "pr44"), "270028'/1'/0'").replace('\'', "");
    let o = verify_keys_file("pr44_stripped.keys", &format!("{rec}\n"));
    code(&o, 2);
    has(
        &o,
        "`--keys-file` line 1: key 1: the record's path has no hardened step, but its xpub's last step is hardened: a `--keys-file` line is read as written: write each hardened step with h or `'`",
    );
    lacks(&o, "shell");
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
