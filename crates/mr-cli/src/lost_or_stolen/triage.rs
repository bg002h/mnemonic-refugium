//! The triage (spec §5f *The triage, in this order*): every line on
//! stdout, in the spec's order, each item from its step's module.

use super::{Out, Run, gone, succ, sweep, verdict};
use mr_codec::lost::Held;
use mr_codec::lost_text;

/// The triage's lines, in the spec's order: the tip line, AT36, AT37,
/// then each later item (steps O, G, S and H).
pub(crate) fn lines(run: &Run) -> Vec<String> {
    let mut out = Out::default();
    out.push(mr_codec::tip::tip_line(run.tip));
    at36(run, &mut out);
    if run
        .siblings
        .iter()
        .any(|s| run.cards.iter().all(|c| c.digest() != s.digest()))
    {
        out.push(lost_text::SIBLINGS_NOT_JUDGED);
    }
    at37(run, &mut out);
    verdict::verdict(run, &mut out);
    gone::at43(run, &mut out);
    gone::at44(run, &mut out);
    verdict::at40(run, &mut out);
    verdict::sweep_order(run, &mut out);
    verdict::at41_at42(run, &mut out);
    verdict::at45_at46(run, &mut out);
    gone::at46(run, &mut out);
    succ::at47(run, &mut out);
    sweep::at48(run, &mut out);
    verdict::at49(run, &mut out);
    gone::at50(run, &mut out);
    verdict::at51(run, &mut out);
    out.lines
}

/// Item 2, AT36 (walk J-E3): the chain's room over the cards given (spec
/// §5d *The room signal*) is above 0.
fn at36(run: &Run, out: &mut Out) {
    if run.chain.room() > 0 {
        out.push(lost_text::AT36);
    }
}

/// Item 3, AT37 (walk J-A8): the seats `--held` names, ascending, or
/// "you hold no seat of this card" for `--held none`.
fn at37(run: &Run, out: &mut Out) {
    match &run.held {
        Held::None => out.push(lost_text::AT37_NONE),
        Held::Seats(seats) => {
            let v: Vec<String> = seats.iter().map(|i| format!("@{i}")).collect();
            out.push(lost_text::at37(&mr_codec::seeds::and_list(&v)));
        }
    }
}
