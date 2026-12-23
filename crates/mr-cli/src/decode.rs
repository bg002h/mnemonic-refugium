//! `mr decode <mr1>` (spec §7 `decode`): everything a card holds, from the
//! card alone (it takes no keys and no tip).

use mr_codec::eval::Tip;
use mr_codec::{Network, describe, guard, kits, plates, tip};

use crate::common::{Failure, Report, hex};

/// Runs `decode`.
pub fn run(
    strings: &[String],
    chain: &[String],
    network: Network,
    r: &mut Report,
) -> Result<u8, Failure> {
    let cards = crate::common::read_chain_cards(strings, chain, network)?;
    let card = cards[0].clone();
    let ch = crate::common::chain_checks(&cards, crate::common::ChainUse::Warn, r)?;
    let h = &card.header;
    let d = card.descriptor();
    for w in &card.warnings {
        r.warn(w.to_string());
    }
    // Spec §4: a recovery verb reads a card that breaks owner policy and
    // warns, naming the member it skips; every shape's (spec §3 *Shapes*).
    for k in 0..card.shape_count() {
        let shape = card.shape(k)?;
        for l in guard::policy_warnings(shape.evaluator(), shape.table()).lines {
            r.warn(l);
        }
        // Spec §5a (spec PR 40 (3), spec PR 41 (1)): a written form that
        // fails its assertion is named, by its slot when the check runs once
        // per slot, "note: " in place of "mr: ".
        for l in guard::written_form_notes(shape.evaluator()) {
            r.note(l);
        }
    }

    // Spec §3 *Shapes* (plan D9 (c)): one heading per shape block.
    let shape0 = card.shape(0)?;
    r.line(shape0.label());
    template_lines(&shape0, r);
    let any_axis = (0..card.shape_count())
        .filter_map(|k| card.shape(k).ok())
        .any(|x| x.evaluator().axis().has_axis());
    if let Some(y) = h.horizon {
        r.line(format!("horizon: {y} years"));
    } else if any_axis {
        r.line(format!(
            "horizon: {} years (the default: the card has no horizon field)",
            guard::DEFAULT_HORIZON_YEARS
        ));
    }

    r.line(format!("set id: {}", card.set_id().to_hex()));
    match md_codec::compute_wallet_policy_id(d) {
        Ok(id) => r.line(format!("(0, 0) policy id: {}", hex(id.as_bytes()))),
        Err(e) => r.line(format!("(0, 0) policy id: none ({e})")),
    }
    r.line(format!("card digest: {}", card.digest().to_hex()));
    // Spec §5d: the link line (AT8/AT9's reading is below), the room line
    // (AT1 or AT2) and a successor's report.
    match &card.header.link {
        Some(mr_codec::header::CardLink::Successor {
            pred_digest,
            pred_set_id,
        }) => r.line(mr_codec::chain_text::decode_link_successor(
            &hex(pred_digest),
            &hex(pred_set_id),
        )),
        Some(mr_codec::header::CardLink::Addendum {
            parent_set_id,
            sigma_base,
            n_new,
        }) => {
            let m = card.seat_letters.len();
            let new_seats: Vec<u8> = (m - usize::from(*n_new)..m).map(|i| i as u8).collect();
            let first = u32::from(*sigma_base);
            r.line(mr_codec::chain_text::decode_link_addendum(
                &hex(parent_set_id),
                first as u16,
                (first + card.header.slot_sum() - 1) as u16,
                &new_seats,
            ));
        }
        None => {}
    }
    if let Some(l) = mr_codec::chain::room_line(&ch, &cards) {
        r.line(l);
    }
    if let Some(rep) = mr_codec::chain::report(&cards, 0) {
        for l in rep.lines {
            r.line(l);
        }
    }
    // The network the card was read on (errata E52 R2-S1; `member` prints
    // the same line), and what it means for the dates below.
    r.line(format!(
        "network: {network}, coin type {}",
        network.coin_type()
    ));
    match network {
        Network::Main => {}
        Network::Signet => r.line(
            "heights are dated from signet's genesis block at 9 minutes per block: the dates are rough, since test chains do not keep 10-minute blocks (give a tip to `member` or `address` for a closer date)",
        ),
        Network::Testnet | Network::Regtest => r.line(
            "heights are not dated on this network: test chains do not keep 10-minute blocks (give a tip to `member` or `address` for a rough date)",
        ),
    }
    r.line(plates::stub_line(&plates::CardStubSet::of_card(&card)?));
    let md1 = card.md1_00()?;
    r.line("(0, 0) md1 card:");
    for s in &md1.strings {
        r.line(format!("  {s}"));
    }
    if let Some(w) = md1.warning() {
        r.warn(w);
    }
    r.line(describe::seat_map_line(h, &card.seat_letters));
    // The hot seat, named (errata E52 R2-S8): the seat whose letter is the
    // child entry's child letter (spec §5c).
    if let Some(hot) = mr_codec::seating::SeatingCard::of(&card, network).hot {
        if let Some(seat) = card
            .seat_letters
            .iter()
            .position(|l| *l == hot.child_letter)
        {
            r.line(format!(
                "@{seat} is the hot seat (child {}/{} of seed {}, letter {})",
                hot.length.words(),
                hot.index,
                mr_codec::header::letter_char(hot.parent),
                mr_codec::header::letter_char(hot.child_letter)
            ));
        }
    }
    // An addendum's shape 0 writes its mapping (§5d): its TLVs are keyed by
    // its own `@j`, so its seats are read in card seats too (J3 Build impact
    // (14)).
    let mapped = card.shape_count() > 1 || card.header.shape0_mapping.is_some();
    if mapped {
        // The card's seats, over every shape (spec §3 *Shapes*: one seat
        // list).
        let cs = card.card_seats();
        r.line(fingerprints_line_of(&cs.fingerprints));
        let each: Vec<String> = cs
            .paths
            .iter()
            .enumerate()
            .map(|(i, p)| format!("@{i} {}", mr_codec::card::path_text(p)))
            .collect();
        r.line(format!("seat origin paths: {}", each.join(", ")));
    } else {
        r.line(fingerprints_line(d, card.seat_letters.len()));
    }
    if let Some(paths) = (!mapped)
        .then(|| mr_codec::card::resolved_paths(d).ok())
        .flatten()
    {
        // The rounds, when the paths have the convention's form (journey
        // r4 J1 N-f).
        let rounds = mr_codec::card::convention_form(d).ok().flatten();
        let each: Vec<String> = paths
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let round = rounds
                    .as_ref()
                    .and_then(|(_, rs)| rs.get(i))
                    .map_or(String::new(), |x| format!(" (round {x})"));
                format!("@{i} {}{round}", mr_codec::card::path_text(p))
            })
            .collect();
        r.line(format!("seat origin paths: {}", each.join(", ")));
    }

    shape_lines(&shape0, network, r);
    for k in 1..card.shape_count() {
        let shape = card.shape(k)?;
        r.line(shape.label());
        template_lines(&shape, r);
        shape_lines(&shape, network, r);
    }

    for k in 0..card.shape_count() {
        let shape = card.shape(k)?;
        if let Some(marks) = shape.own_wallet() {
            let v = guard::unneeded_consent_warning(shape.evaluator(), marks)?;
            for l in v.lines {
                r.warn(l);
            }
        }
    }
    if let Some(b) = &h.bundle {
        r.lines(kits::bundle_checklist(b));
    }
    Ok(crate::exit_codes::SUCCESS)
}

/// Each seat's master fingerprint from the Fingerprints TLV (errata E49), a
/// declared `00000000` and a seat the TLV leaves out printed as none: §7a
/// "Hot device lost or stolen" has the owner "check each of your cards' seat
/// fingerprints against the lost children's", and `decode` is the verb that
/// prints what a card holds.
fn fingerprints_line(d: &md_codec::Descriptor, seats: usize) -> String {
    let Some(v) = &d.tlv.fingerprints else {
        return "seat fingerprints: none (the card has no Fingerprints TLV)".to_owned();
    };
    let each: Vec<String> = (0..seats)
        .map(|i| match v.iter().find(|(k, _)| usize::from(*k) == i) {
            // A declared `00000000` is no fingerprint (errata E47's reading).
            Some((_, f)) if *f == [0; 4] => format!("@{i} none (00000000)"),
            Some((_, f)) => format!("@{i} {}", hex(f)),
            None => format!("@{i} none"),
        })
        .collect();
    format!(
        "seat fingerprints (the Fingerprints TLV): {}",
        each.join(", ")
    )
}

/// A shape's template (in card seats), Δ and anchor lines (spec §3
/// *Shapes*: `decode` prints each shape's display id, template, deltas and
/// anchors).
fn template_lines(shape: &mr_codec::card::CardShape<'_>, r: &mut Report) {
    let ev = shape.evaluator();
    r.line(format!(
        "template: {}",
        shape.in_card_seats(&describe::template_text(ev.walk()))
    ));
    let axis = ev.axis();
    r.line(describe::delta_line(&axis));
    if axis.has_axis() {
        r.line(guard::delta_duration(&axis));
    }
    r.lines(describe::anchor_lines(ev));
}

/// A shape's units, slot table, set end and deadlines (spec §3 *Shapes*).
fn shape_lines(shape: &mr_codec::card::CardShape<'_>, network: Network, r: &mut Report) {
    let ev = shape.evaluator();
    let axis = ev.axis();
    r.line("units:");
    r.lines(
        describe::unit_lines(shape.descriptor(), ev.walk())
            .into_iter()
            .map(|l| format!("  {}", shape.in_card_seats(&l))),
    );

    let slots = ev.slot_count();
    r.line(format!("slots ({slots}):"));
    let marks = shape.own_wallet().map(Vec::as_slice);
    for s in 0..slots {
        r.lines(
            describe::slot_lines(ev, s, marks)
                .into_iter()
                .map(|l| format!("  {}", shape.in_card_seats(&l))),
        );
    }

    // Each slot's end (spec §6 "Every set with an epoch axis ends"): heights
    // dated from the anchor of mainnet, whose heights map onto the
    // calendar, and of signet, whose blocks are on time (roughly: errata
    // E52 R2-S1); testnet3's min-difficulty blocks decouple height from
    // time (R2-27), so its heights stay undated.
    let reference = matches!(network, Network::Main | Network::Signet)
        .then(|| tip::anchor(network))
        .flatten()
        .map(|a| Tip {
            height: a.height,
            time: a.time,
        });
    if axis.has_axis() {
        r.line("set end:");
        r.lines(
            guard::set_end_warning(ev, reference)
                .lines
                .into_iter()
                .map(|l| format!("  {l}")),
        );
    } else {
        r.line("set end: one epoch, never ends");
        r.warn(guard::epochless_never_ends(slots));
    }

    // §7a "Track deadlines by hand": each slot's deadlines at epoch 0.
    r.line("deadlines at epoch 0 (spec §7a, track deadlines by hand):");
    for s in 0..slots {
        if ev.slot_refusal(s).is_some() {
            continue;
        }
        r.lines(
            describe::deadline_lines(ev, 0, s, reference)
                .into_iter()
                .map(|l| format!("  {}", shape.in_card_seats(&l))),
        );
    }
}

/// [`fingerprints_line`] over a card's seats ([`mr_codec::card::CardSeats`]).
fn fingerprints_line_of(fps: &[Option<bitcoin::bip32::Fingerprint>]) -> String {
    if fps.iter().all(Option::is_none) {
        return "seat fingerprints: none (the card has no Fingerprints TLV)".to_owned();
    }
    let each: Vec<String> = fps
        .iter()
        .enumerate()
        .map(|(i, f)| match f {
            Some(f) if f.to_bytes() == [0; 4] => format!("@{i} none (00000000)"),
            Some(f) => format!("@{i} {f}"),
            None => format!("@{i} none"),
        })
        .collect();
    format!(
        "seat fingerprints (the Fingerprints TLV): {}",
        each.join(", ")
    )
}
