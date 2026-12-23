//! The approval `refugium-offline-sitting-3` route (spec `SPEC_backup_workflow_v0_1.md` 3.2, MR-1).
//! Everything here runs only when `Offline::load` saw format `-3`; the `-1` and text-plan paths are
//! untouched until MR-2.
use crate::offline::Offline;
use crate::sit::Refusal;
use crate::{marker, net, wipe};
use mr_cli::exit_codes as X;
use mr_codec::sitting::plan::Plan;
use std::path::Path;

/// RF-M3: a plan with a `record-seed` block is refused, exit 8, before any prompt.
pub(crate) fn check_plan(path: &Path, plan: &Plan) -> Result<(), Refusal> {
    if plan.records.is_empty() {
        return Ok(());
    }
    Err(Refusal(
        format!(
            "mr-sitting: {} has a seat filled from a key record. This version makes or reads every seed in the sitting: approve the Refugium again in Refugium Wallet.",
            path.display()
        ),
        X::REFUSED,
    ))
}

/// RF-M12: the `--hand-back` path exists (exit 8, before any prompt).
pub(crate) fn handback_refusal(hand_back: &Path, approval: &Offline) -> Refusal {
    let id = approval.id();
    Refusal(
        format!(
            "mr-sitting: {} is the hand-back of an earlier sitting of this approval that reached delivery, and mr-sitting never overwrites one. Open Refugium Wallet first: if it shows this Refugium, or if you still have that sitting's result file (refugium-result-{id}.json), do not run this sitting again: take that result to Refugium Wallet and keep every plate and paper made in that sitting. Only if neither exists: destroy that sitting's plates and paper of the seeds made in it (a plate or paper made there for a seed you brought is still a backup of that seed: keep it unless you still hold that seed's own backup), destroy that sitting's recovery sheet if one was made and delete every photo of it, move every file of that sitting that is still in this folder out of it (refugium-handback-{id}.txt and, if they exist, refugium-result-{id}.json, the refugium-closing-in/out-{id} files and their .kits.json, .holder-kits.json, .creator-check.json), then run this command again.",
            hand_back.display()
        ),
        X::REFUSED,
    )
}

/// The stop of 3.5 at the end of input (exit 2, 128+signal), as at ST-NET-01.
fn end_of_input() -> Refusal {
    Refusal(
        format!("{}\n{}", wipe::pre_session_stop_text(), wipe::ST_END_19),
        wipe::stop_code(),
    )
}

/// SI-0 marker: the notice screens SI-0a, SI-0b and SI-0c, then the `started` line (OPEN-1 at start).
/// `Err` ends the run with the refusal (a typed stop is exit 130 with no text; end of input is the
/// stop of 3.5).
pub(crate) fn start_marker(approval: &Offline) -> Result<(), Refusal> {
    let Some(path) = marker::path(approval.id()) else {
        return warn_and_wait("no home folder", approval);
    };
    if let Some(n) = marker::notice(&marker::read(&path)) {
        let mut say = |t: &str| eprintln!("{t}");
        let mut ask = net::ask_line;
        match marker::run_notice(&n, &mut say, &mut ask) {
            marker::Answer::GoOn => {}
            marker::Answer::Stop => return Err(Refusal(String::new(), 130)),
            marker::Answer::EndOfInput => return Err(end_of_input()),
        }
    }
    match marker::append(&path, "started") {
        Ok(()) => Ok(()),
        Err(e) => warn_and_wait(&format!("{}: {e}", path.display()), approval),
    }
}

/// OPEN-1 at `started`: the warning, then "press Enter to go on"; end of input is the stop.
fn warn_and_wait(why: &str, _approval: &Offline) -> Result<(), Refusal> {
    eprintln!(
        "warning: mr-sitting cannot keep its power-loss note ({why}): if this computer loses power, the next sitting of this approval cannot tell whether this one delivered."
    );
    eprintln!("{}", net::UI_GO_ON);
    match net::ask_line() {
        Some(_) => Ok(()),
        None => Err(end_of_input()),
    }
}
