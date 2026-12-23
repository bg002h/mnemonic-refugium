//! mr#278 review s1 I1, Brian 2026-12-06 (memory chain-tip-confirm-stale-approval-1206 and
//! brought-seed-external-and-tip-check-1206): one row per trigger and one per non-trigger.
use super::*;
use std::collections::VecDeque;

/// The approval: block 850,000, median block time 2030-03-17 12:00 UTC (day 21990).
const D0: i64 = 21_990;
const A: Approved = Approved {
    height: 850_000,
    median_time: D0 * 86_400 + 43_200,
    typed: false,
};
const OWNER_HEIR_POLICY: &str = "preset owner-heir\nslots none\nname Family";
const TEMPLATE_POLICY: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(870000))))\nslots none\nname Family";

#[test]
fn rv_tip_day_text_and_parse_round_trip() {
    assert_eq!(parse_day("2030-03-17"), Some(D0));
    assert_eq!(day_text(D0), "2030-03-17");
    assert_eq!(parse_day("1970-01-01"), Some(0));
    for bad in [
        "2030-3-17",
        "17/03/2030",
        "2030-02-30",
        "2030-13-01",
        "",
        "2030-03-17x",
    ] {
        assert_eq!(parse_day(bad), None, "{bad}");
    }
}

#[test]
fn rv_tip_absolute_locks_come_from_templates_and_presets() {
    assert_eq!(absolute_locks(TEMPLATE_POLICY), vec![870_000]);
    // A preset's template holds its own `after(1260000)`.
    assert_eq!(absolute_locks(OWNER_HEIR_POLICY), vec![1_260_000]);
    assert!(
        absolute_locks("template wsh(or_d(pk(@0),and_v(v:pkh(@1),older(65535))))\nname X")
            .is_empty()
    );
    assert!(absolute_locks("template wsh(pk(@0))\nslots none\nname X").is_empty());
    assert_eq!(
        absolute_locks("template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1900000000))))"),
        vec![1_900_000_000]
    );
}

// ---- the typing-mistake question: triggers ----

#[test]
fn rv_tip_asks_when_the_typed_height_is_below_the_approved_height() {
    assert_eq!(
        doubts(&A, A.height - 1, D0),
        vec![Doubt::HeightBelowApproved]
    );
}

#[test]
fn rv_tip_asks_when_the_typed_date_is_before_the_approval() {
    assert_eq!(
        doubts(&A, A.height, D0 - 1),
        vec![Doubt::DateBeforeApproval]
    );
}

#[test]
fn rv_tip_asks_when_height_and_date_disagree_by_more_than_the_tolerance() {
    // Seven days after the approval (noon to noon): 1,008 blocks; tolerance max(144, 20%) = 201.
    assert_eq!(
        doubts(&A, A.height + 1_008 + 202, D0 + 7),
        vec![Doubt::HeightAndDateDisagree]
    );
    // And the other way: far fewer blocks than the days say.
    assert_eq!(
        doubts(&A, A.height + 1_008 - 202, D0 + 7),
        vec![Doubt::HeightAndDateDisagree]
    );
    // One day after: 144 blocks expected, tolerance the 144 floor.
    assert_eq!(
        doubts(&A, A.height + 144 + 145, D0 + 1),
        vec![Doubt::HeightAndDateDisagree]
    );
}

// ---- non-triggers: no question ----

#[test]
fn rv_tip_does_not_ask_for_the_same_height_and_day() {
    assert!(doubts(&A, A.height, D0).is_empty());
}

#[test]
fn rv_tip_does_not_ask_within_the_tolerance() {
    // On the edge of the tolerance, a week on: 20% of 1,008 is 201.6, so 201 blocks is within.
    assert!(doubts(&A, A.height + 1_008 + 201, D0 + 7).is_empty());
    assert!(doubts(&A, A.height + 1_008 - 201, D0 + 7).is_empty());
    // One day on: the 144-block floor is the tolerance.
    assert!(doubts(&A, A.height + 144 + 144, D0 + 1).is_empty());
    assert!(doubts(&A, A.height + 144 - 144, D0 + 1).is_empty());
    // A hundred days on: 20% of 14,400 is 2,880.
    assert!(doubts(&A, A.height + 14_400 + 2_880, D0 + 100).is_empty());
    assert!(doubts(&A, A.height + 14_400 - 2_880, D0 + 100).is_empty());
}

#[test]
fn rv_tip_asks_past_the_percentage_tolerance_on_a_long_gap() {
    assert_eq!(
        doubts(&A, A.height + 14_400 + 2_881, D0 + 100),
        vec![Doubt::HeightAndDateDisagree]
    );
}

// ---- the warning: triggers ----

#[test]
fn rv_tip_warns_when_the_approval_is_ten_thousand_blocks_behind() {
    let locks = [1_260_000];
    assert_eq!(
        warnings(&A, A.height + 10_000, D0 + 70, &locks),
        vec![Warning::Stale { blocks: 10_000 }]
    );
}

#[test]
fn rv_tip_warns_when_a_height_lock_opens_in_fewer_than_144_blocks() {
    let locks = [870_000];
    // An approval close to the lock, so the stale warning is not also due.
    let near = Approved {
        height: 869_000,
        ..A
    };
    assert_eq!(
        warnings(&near, 870_000 - 143, D0 + 7, &locks),
        vec![Warning::Soon { lock: 870_000 }]
    );
    // Already open counts: its heir could spend now.
    assert_eq!(
        warnings(&near, 870_001, D0 + 7, &locks),
        vec![Warning::Soon { lock: 870_000 }]
    );
}

#[test]
fn rv_tip_warns_when_a_time_lock_opens_in_fewer_than_144_blocks_of_time() {
    // A lock at 2030-03-24 12:00 UTC (day D0 + 7 at noon): typed day D0 + 7 is noon, so it is open.
    let lock = (D0 + 7) * 86_400 + 43_200;
    assert_eq!(
        warnings(&A, A.height + 1_008, D0 + 7, &[lock]),
        vec![Warning::Soon { lock }]
    );
    // Five hours (30 blocks) after noon of the typed day is within 144 blocks.
    let later = lock + 5 * 3_600;
    assert_eq!(
        warnings(&A, A.height + 1_008, D0 + 7, &[later]),
        vec![Warning::Soon { lock: later }]
    );
}

// ---- the warning: non-triggers ----

#[test]
fn rv_tip_does_not_warn_just_under_ten_thousand_blocks() {
    let locks = [1_260_000];
    assert!(warnings(&A, A.height + 9_999, D0 + 70, &locks).is_empty());
}

#[test]
fn rv_tip_does_not_warn_when_a_lock_is_144_blocks_or_more_away() {
    let near = Approved {
        height: 869_000,
        ..A
    };
    assert!(warnings(&near, 870_000 - 144, D0 + 7, &[870_000]).is_empty());
    let lock = (D0 + 9) * 86_400 + 43_200;
    // Two days short: 288 blocks of time.
    assert!(warnings(&A, A.height + 1_008, D0 + 7, &[lock]).is_empty());
}

#[test]
fn rv_tip_does_not_warn_without_locks_near_or_a_stale_approval() {
    assert!(warnings(&A, A.height + 500, D0 + 4, &[1_260_000]).is_empty());
    assert!(warnings(&A, A.height, D0, &[]).is_empty());
}

// ---- the step itself ----

struct Script {
    said: Vec<String>,
    answers: VecDeque<String>,
}

impl Script {
    fn new(answers: &[&str]) -> Self {
        Script {
            said: Vec::new(),
            answers: answers.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
    fn text(&self) -> String {
        self.said.join("\n")
    }
}

impl Ui for Script {
    fn say(&mut self, text: &str) {
        self.said.push(text.to_owned());
    }
    fn ask(&mut self) -> Option<String> {
        self.answers.pop_front()
    }
}

/// A policy whose one lock is a height 100 blocks past the approved height.
const NEAR_POLICY: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(850100))))\nslots none\nname Family";
/// A policy whose one lock is a time on the approval's own day (2030-03-17), 34 blocks after noon.
const TIME_POLICY: &str =
    "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1900000000))))\nslots none\nname Family";
/// B3's instruction line (D11).
const B3_ASK: &str =
    "Is this today's block height and date? Press Enter if yes, or e to change them.";
/// B3d's instruction line.
const B3D_ASK: &str = "Is this a typing mistake? Type y to type them again, or n to keep them.";

#[test]
fn rv_tip_step_is_skipped_without_an_absolute_lock() {
    let mut ui = Script::new(&[]);
    assert_eq!(
        confirm(&mut ui, &A, "template wsh(pk(@0))\nname X"),
        Some(())
    );
    assert!(ui.said.is_empty(), "{}", ui.text());
}

/// M-2 (B3): Enter confirms the approval's own height and date: HEIGHT_ASK and DATE_ASK are not
/// shown, no doubt arises, and the confirmed tip is the approved one (a lock 100 blocks past the
/// approved height is "soon"; a typed 0 would call it far off).
#[test]
fn moh_b3_enter_confirms_approved_tip() {
    let mut ui = Script::new(&[""]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    let t = ui.text();
    assert_eq!(
        ui.said,
        vec![
            "Block 850,000 \u{b7} 2030-03-17. From the desktop's node when you approved.",
            B3_ASK
        ],
        "{t}"
    );
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
    // The second sentence for a height typed on the desktop.
    let typed = Approved { typed: true, ..A };
    let mut ui = Script::new(&[""]);
    assert_eq!(confirm(&mut ui, &typed, TEMPLATE_POLICY), Some(()));
    assert_eq!(
        ui.said[0],
        "Block 850,000 \u{b7} 2030-03-17. Typed on the desktop when you approved."
    );
    // The confirmed tip is the approved one: B3w's soon line comes from it.
    let mut ui = Script::new(&["", ACK]);
    assert_eq!(confirm(&mut ui, &A, NEAR_POLICY), Some(()));
    let t = ui.text();
    assert!(!t.contains(HEIGHT_ASK) && !t.contains(DATE_ASK), "{t}");
    assert!(
        t.contains("Lock at block 850,100 is open or opens within 144 blocks. Too soon? Type stop, else KEEP APPROVED LOCKS."),
        "{t}"
    );
    // `?` explains and asks again; any other answer asks again.
    let mut ui = Script::new(&["?", "x", ""]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    let t = ui.text();
    assert!(
        t.contains("A wrong height or date changes when the heir can spend. The sitting never changes an approved lock."),
        "{t}"
    );
    assert_eq!(t.matches(B3_ASK).count(), 3, "{t}");
    // The old screen's lines are gone.
    assert!(
        !t.contains("CHAIN TIP CHECK") && !t.contains("Chain tip:"),
        "{t}"
    );
    // End of input at B3 stops.
    assert_eq!(confirm(&mut Script::new(&[]), &A, TEMPLATE_POLICY), None);
}

/// M-3 (B3, B3d): `e` asks height then date; the 12-06 doubts keep their lines; B3d asks y or n
/// only when a doubt arose, and `n` keeps what was typed.
#[test]
fn moh_b3_edit_asks_and_doubts() {
    let mut ui = Script::new(&["e", "849000", "2030-03-17", "y", "850010", "2030-03-17"]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    let t = ui.text();
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
    assert_eq!(t.matches(HEIGHT_ASK).count(), 2, "{t}");
    assert_eq!(t.matches(DATE_ASK).count(), 2, "{t}");
    assert_eq!(t.matches(B3D_ASK).count(), 1, "{t}");
    assert!(
        t.contains("What you typed does not fit the approval:"),
        "{t}"
    );
    assert!(
        t.contains("- the height you typed (849,000) is below the approved height (850,000)."),
        "{t}"
    );
    assert!(
        !t.contains("Type y to enter the height and date again"),
        "{t}"
    );
    // `n` keeps the typed values (no lock changes).
    let mut ui = Script::new(&["e", "850000", "2030-03-16", "n"]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    let t = ui.text();
    assert!(
        t.contains(B3D_ASK) && t.contains("before the approval"),
        "{t}"
    );
    assert_eq!(t.matches(HEIGHT_ASK).count(), 1, "{t}");
    // A typed value that fits asks nothing more, and the doubts do not run on Enter.
    let mut ui = Script::new(&["e", "851100", "2030-03-24"]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    assert!(!ui.text().contains(B3D_ASK), "{}", ui.text());
    let mut ui = Script::new(&[""]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    assert!(!ui.text().contains(B3D_ASK), "{}", ui.text());
    // A non-digit height or a bad date asks again, as today.
    let mut ui = Script::new(&["e", "abc", "850010", "17/03/2030", "2030-03-17"]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    let t = ui.text();
    assert!(t.contains("Type the block height as digits only"), "{t}");
    assert!(t.contains("Type the date as four digits"), "{t}");
    // End of input at the typing question stops.
    let mut ui = Script::new(&["e", "849000", "2030-03-17"]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), None);
}

/// M-4 (B3w): one instruction line per warning; `?` shows today's full text and the added
/// sentence; `KEEP APPROVED LOCKS` goes on (upper case only, anything else asks again); `stop`
/// ends as a typed stop (exit 130) with nothing delivered.
#[test]
fn moh_b3w_stale_and_soon_lines() {
    let stale = "Approval is 10,000 blocks old. To count locks from today, type stop and approve again. Else type KEEP APPROVED LOCKS.";
    let mut ui = Script::new(&["e", "860000", "2030-05-26", "keep approved locks", ACK]);
    assert_eq!(confirm(&mut ui, &A, OWNER_HEIR_POLICY), Some(()));
    let t = ui.text();
    assert_eq!(t.matches(stale).count(), 2, "{t}");
    assert!(!t.contains("WARNING"), "{t}");
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
    // `?`: today's full text, then the sentence.
    let mut ui = Script::new(&["e", "860000", "2030-05-26", "?", ACK]);
    assert_eq!(confirm(&mut ui, &A, OWNER_HEIR_POLICY), Some(()));
    let t = ui.text();
    assert!(t.contains("WARNING: THIS APPROVAL IS 10,000 BLOCKS OLD. The wallet's locks were set from block height 850,000."), "{t}");
    assert!(
        t.contains("Then approve the wallet again on the desktop; no backup exists yet."),
        "{t}"
    );
    // The height lock and the time lock.
    // 19,900 blocks on: the stale line, then the soon line, each asked on its own.
    let mut ui = Script::new(&["e", "869900", "2030-08-04", ACK, ACK]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), Some(()));
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
    assert!(
        ui.text().contains("Approval is 19,900 blocks old."),
        "{}",
        ui.text()
    );
    assert!(ui.text().contains("Lock at block 870,000 is open or opens within 144 blocks. Too soon? Type stop, else KEEP APPROVED LOCKS."), "{}", ui.text());
    let mut ui = Script::new(&["", ACK]);
    assert_eq!(confirm(&mut ui, &A, TIME_POLICY), Some(()));
    assert!(ui.text().contains("Lock on 2030-03-17 is open or opens within a day. Too soon? Type stop, else KEEP APPROVED LOCKS."), "{}", ui.text());
    // `stop`: a typed stop (exit 130), nothing more asked.
    crate::wipe::reset_typed_stop();
    let mut ui = Script::new(&["e", "860000", "2030-05-26", "stop", ACK]);
    assert_eq!(confirm(&mut ui, &A, OWNER_HEIR_POLICY), None);
    assert_eq!(crate::wipe::stop_code(), 130);
    assert_eq!(ui.answers.len(), 1, "{:?}", ui.answers);
    // The end of input at a warning is not a typed stop.
    crate::wipe::reset_typed_stop();
    let mut ui = Script::new(&["e", "860000", "2030-05-26"]);
    assert_eq!(confirm(&mut ui, &A, OWNER_HEIR_POLICY), None);
    assert_eq!(crate::wipe::stop_code(), 2);
}

/// M-16 (D11): every policy with an absolute lock gets B3, not only `preset owner-heir`.
#[test]
fn moh_tipcheck_prefilled_for_any_lock() {
    for policy in [TEMPLATE_POLICY, OWNER_HEIR_POLICY, TIME_POLICY] {
        let mut ui = Script::new(&["", ACK]);
        assert_eq!(confirm(&mut ui, &A, policy), Some(()), "{policy}");
        let t = ui.text();
        assert!(t.contains(B3_ASK), "{policy}: {t}");
        assert!(!t.contains(HEIGHT_ASK), "{policy}: {t}");
    }
}

#[test]
fn rv_tip_step_stale_warning_needs_the_typed_acknowledgement() {
    // 10,000 blocks on (about 70 days): the locks stay; the user types the words, after one miss.
    let mut ui = Script::new(&["e", "860000", "2030-05-26", "yes", ACK]);
    assert_eq!(confirm(&mut ui, &A, OWNER_HEIR_POLICY), Some(()));
    let t = ui.text();
    assert!(t.contains("Approval is 10,000 blocks old"), "{t}");
    assert!(t.contains(&format!("Else type {ACK}")), "{t}");
    assert!(ui.answers.is_empty(), "{:?}", ui.answers);
}

#[test]
fn rv_tip_step_ends_at_the_end_of_input() {
    let mut ui = Script::new(&["e", "850010"]);
    assert_eq!(confirm(&mut ui, &A, TEMPLATE_POLICY), None);
}
