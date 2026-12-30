//! A shape read slot by slot (spec §5f *Paths*, errata E159): slots that
//! read the same are one group and get one line; when a shape has several
//! groups each line names its slots. AT43 (`gone.rs`) and AT48 (`sweep.rs`)
//! both read a shape through this module.

use mr_codec::lost::{self, Opening, Shortfall};

use super::Run;

/// A seat set read at one member (e, s) of a shape.
#[derive(Clone)]
pub(super) struct Reading {
    /// The slot s.
    pub(super) slot: usize,
    /// The epoch e.
    pub(super) epoch: u64,
    /// The set's openings (`lost::openings_list`), the first the least.
    pub(super) openings: Vec<Opening>,
    /// Whether AT43's openings read otherwise (by their forms) once each
    /// set of missing copies tried is found (errata E161), in the order
    /// tried; empty when the shape uses no missing seat, and for AT48.
    pub(super) found: Vec<bool>,
    /// AT48's "With \<letters\>" shortfall; `None` for AT43.
    pub(super) short: Option<Shortfall>,
}

/// [`Reading::mark`]: each opening's path and form, `found`, and the
/// shortfall's path and number of seats.
type Mark = (Vec<(usize, lost::Form)>, Vec<bool>, Option<(usize, usize)>);

impl Reading {
    /// What decides that every member between two members reads the same:
    /// each opening's path and form, and the shortfall's path and seats
    /// (each lock value is non-decreasing in e, spec §5, so a path reads
    /// the same at every member between two at which it reads the same, and
    /// a path another one precedes at both ends is preceded between them).
    /// While `openings` reads the same, a set of `found` reads otherwise
    /// when some path it signs is neither preceded nor equalled by one of
    /// them; that path's locks only rise, so this turns from true to false
    /// at most once, and equal answers at two members hold between them.
    fn mark(&self) -> Mark {
        (
            self.openings
                .iter()
                .map(|o| (o.path_index, o.form))
                .collect(),
            self.found.clone(),
            self.short
                .as_ref()
                .map(|x| (x.path_index, x.alternatives.first().map_or(0, |a| a.len()))),
        )
    }
}

/// Slots of a shape that read the same.
pub(super) struct Group {
    /// The slots, ascending.
    pub(super) slots: Vec<usize>,
    /// The reading of the lowest of them.
    pub(super) reading: Reading,
}

/// The [`Reading`]s of shape `k` of card `c` at the members (e_s, s), s
/// each slot with a valid member, ascending; `read` reads one member.
pub(super) fn readings(
    run: &Run,
    c: usize,
    k: usize,
    read: &dyn Fn(u64, usize) -> Reading,
) -> Vec<Reading> {
    let card = &run.cards[c];
    let Ok(shape) = card.shape(k) else {
        return Vec::new();
    };
    (0..shape.evaluator().slot_count())
        .filter_map(|s| lost::slot_epochs(card, k, s, run.tip).map(|x| read(x.e_s, s)))
        .collect()
}

/// `readings` grouped by the text `text` gives each, in the order of each
/// group's lowest slot.
pub(super) fn groups(readings: Vec<Reading>, text: &dyn Fn(&Reading) -> String) -> Vec<Group> {
    let mut out: Vec<(String, Group)> = Vec::new();
    for r in readings {
        let t = text(&r);
        match out.iter_mut().find(|(x, _)| *x == t) {
            Some((_, g)) => g.slots.push(r.slot),
            None => out.push((
                t,
                Group {
                    slots: vec![r.slot],
                    reading: r,
                },
            )),
        }
    }
    out.into_iter().map(|(_, g)| g).collect()
}

/// Whether a valid member (e, s), e ≠ e_s, of shape `k` of card `c` reads
/// otherwise than (e_s, s) (spec §5f *Paths*, the older-epoch line;
/// J3-OPEN-R1 Q4, option A): `text` of its reading differs. Read at (0, s)
/// and (E_s, s) first; when an end has the same text by another path, at
/// every member up to it.
pub(super) fn could_change(
    run: &Run,
    c: usize,
    k: usize,
    readings: &[Reading],
    read: &dyn Fn(u64, usize) -> Reading,
    text: &dyn Fn(&Reading) -> String,
) -> bool {
    let card = &run.cards[c];
    readings.iter().any(|base| {
        let Some(x) = lost::slot_epochs(card, k, base.slot, run.tip) else {
            return false;
        };
        let t = text(base);
        let mark = base.mark();
        [(0, 0..base.epoch), (x.last, base.epoch + 1..x.last)]
            .into_iter()
            .filter(|(end, _)| *end != base.epoch)
            .any(|(end, mut between)| {
                let r = read(end, base.slot);
                text(&r) != t
                    || (r.mark() != mark && between.any(|e| text(&read(e, base.slot)) != t))
            })
    })
}
