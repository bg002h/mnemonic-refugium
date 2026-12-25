use crate::app::common::Failure;
use crate::app::common::Report;
use crate::app::io::Io;
use crate::app::request::{AddressRequest, FirstReceivableEpochRequest};
use crate::app::seat;
use crate::app::seat::SeatRun;
use mr_codec::header::OwnMark;
use mr_codec::plates::SeatVerb;
use mr_codec::{Network, cost, guard, handout, render};

/// Runs `address`.
pub fn run(
    a: &AddressRequest,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<u8, Failure> {
    let cards = crate::app::common::read_chain_cards(&a.card, &a.chain.card, network)?;
    let card = cards[0].clone();
    let ch = crate::app::common::chain_checks(&cards, crate::app::common::ChainUse::Refuse, r)?;
    crate::app::common::chain_handout_steps(&ch, &cards, a.kits_updated.as_deref(), true, r)?;
    // A card whose Pubkeys TLV keys every seat needs no keys (errata E48
    // (b)); the card is read first to tell.
    if seat::no_keys(&a.keys, &a.seeds.view()) {
        // Spec §7 `--network` (spec PR 35): before the usage error, as
        // after the card is read below.
        mr_codec::network::check_tlv_handout(&card, crate::app::common::network_given())?;
        if !seat::fully_keyed(&card, network) {
            return Err(Failure::invalid(
                "address needs the keys: --keys MK1_PLATES or --seeds -",
            ));
        }
    }
    // Spec §7 `--network` (spec PR 35): a hand-out from a path-convention
    // card that fills a seat from its Pubkeys TLV needs `--network` given,
    // exit 8, before any seat is filled.
    mr_codec::network::check_tlv_handout(&card, crate::app::common::network_given())?;
    for w in &card.warnings {
        r.warn(w.to_string());
    }
    // Spec §3 *Shapes*: `--shape k`, T14 past the last shape.
    let shape = crate::app::common::card_shape(&card, a.shape)?;
    let printed_shape = crate::app::common::printed_shape(&card, a.shape);
    let mut from = r.out.len();
    let mut info: Vec<String> = Vec::new();
    let tip = a.tip.check(network, true, &mut info, r)?;
    r.lines(std::mem::take(&mut info));
    // One set-wide e_hi on a set with addenda (spec §7 *Recovery*; J1 plan Q15).
    let ev_set = mr_codec::chain::set_evaluator(&cards, 0, shape.index())?;
    let ev = &ev_set;
    let (e, s) = (a.epoch, a.slot);
    let m = ev.member(e, s)?;
    // A bare `sh()` slot's own refusal (spec §5a), ranked before an invalid
    // member's: the same at every epoch of the slot.
    if let Some(err) = guard::bare_sh_slot(ev, s) {
        return Err(err.into());
    }
    if !m.valid {
        return Err(mr_codec::Error::InvalidMember { epoch: e, slot: s }.into());
    }
    let sc = crate::app::common::seating_card(&card, network);

    // `--compromised` refuses at every row (spec §7 `address`, §7a).
    if a.compromised {
        // Batch 1, item (5): the hot seat as the run's shape numbers it (its
        // own `@j`, which the paths below use). A shape the hot seat is not
        // in has no hot path, and its own text (ruled, owner, 2026-10-11).
        let hot_card = sc
            .hot
            .and_then(|h| card.seat_letters.iter().position(|l| *l == h.child_letter));
        let hot_seat = hot_card.and_then(|c| {
            shape
                .seats()
                .iter()
                .position(|x| usize::from(*x) == c)
                .map(|j| j as u8)
        });
        if hot_card.is_some() && hot_seat.is_none() {
            return Err(Failure::invalid(handout::no_hot_path_address(
                shape.index(),
            )));
        }
        // The hot path is the path the hot key alone signs (spec §5c); a row
        // switches it `off` when member (e, 0) has it and member (e, s) does
        // not (spec §7 `address`).
        let alone = |slot: usize, h: u8| -> bool {
            ev.member_paths(e, slot)
                .map(|v| v.iter().any(|p| p.keys.len() == 1 && p.keys.contains(&h)))
                .unwrap_or(false)
        };
        let off = hot_seat.is_some_and(|h| alone(0, h) && !alone(s, h));
        if off {
            let paths = handout::row_paths_line(ev, e, s, &shape_letters(&card, &shape), tip)?;
            return Err(Failure::invalid(format!(
                "{}\n{paths}",
                handout::RETIRED_ADDRESS
            )));
        }
        return Err(Failure::invalid(handout::COMPROMISED_ADDRESS));
    }
    guard::row_check(ev, s, &[e])?;

    r.line(format!("set id: {}", card.set_id().to_hex()));
    r.line(format!("card digest: {}", card.digest().to_hex()));
    // Plan D9 (c): the shape's display id at the end of the member line.
    r.line(format!(
        "member ({e}, {s}): chain {}, {} chain; {}",
        m.chain,
        if a.change { "change" } else { "receive" },
        shape.label()
    ));

    // The hand-out guardrails, every refusal printed, the open one first;
    // at a row other than 0 the open refusal names the slot-0 paths the row
    // locks and the rows that qualify (spec §7 `address`).
    let marks = shape.own_wallet().map(Vec::as_slice);
    let mark = match s {
        0 => OwnMark::Unmarked,
        _ => marks
            .and_then(|v| v.get(s - 1))
            .copied()
            .unwrap_or(OwnMark::Unmarked),
    };
    let horizon = card
        .header
        .horizon
        .map_or(guard::DEFAULT_HORIZON_YEARS, u32::from);
    let checks = handout::checks(
        ev,
        e,
        s,
        tip,
        a.guards.lead(),
        horizon,
        mark,
        &a.guards.consents(),
        false,
        printed_shape,
    )?;
    io.record_handout_refusals(&crate::api::handout::refusals_of(&checks, &|t| {
        shape.in_card_seats(t)
    }));
    if !checks.refusals.is_empty() {
        // The set's other cards given, which each printed `mr current`
        // command ends with (spec §5d *`export` on a chain*).
        let chain = crate::app::common::set_peer_strings(&cards, &a.chain.card);
        let min_lead = a.guards.min_lead.to_string();
        let mut text = Vec::new();
        // Each text names the shape's paths by their card seats (J3 Build
        // impact (14)), as `create`'s do.
        for f in &checks.refusals {
            text.push(shape.in_card_seats(&f.to_string()));
            if matches!(f, mr_codec::Error::Guardrail { guard: "open", .. }) {
                let strings = crate::app::common::canonical_card_strings(&a.card);
                let call = handout::CardCall {
                    strings: &strings,
                    network,
                    min_lead: (a.guards.min_lead != 30).then_some(min_lead.as_str()),
                    accept_tip: a.tip.accept_tip,
                    shape: printed_shape,
                    chain: &chain,
                };
                text.extend(
                    handout::migrating_lines(ev, e, s, tip, &call)?
                        .into_iter()
                        .map(|l| shape.in_card_seats(&l)),
                );
            }
        }
        let strings = crate::app::common::canonical_card_strings(&a.card);
        let call = handout::CardCall {
            strings: &strings,
            network,
            min_lead: (a.guards.min_lead != 30).then_some(min_lead.as_str()),
            accept_tip: a.tip.accept_tip,
            shape: printed_shape,
            chain: &chain,
        };
        text.extend(handout::deadline_current_line(
            &checks.refusals,
            &call,
            tip,
            s,
            ev,
            a.guards.lead(),
            horizon,
            crate::app::common::min_lead_given(),
        ));
        return Err(Failure::refused(text.join("\n")));
    }
    r.lines(checks.lines.iter().map(|l| shape.in_card_seats(l)));
    for w in checks.warnings {
        r.warn(shape.in_card_seats(&w));
    }
    r.lines(
        handout::path_opens_lines(ev, e, s, tip)?
            .iter()
            .map(|l| shape.in_card_seats(l)),
    );
    if s == 0 {
        let any_marked =
            marks.is_some_and(|v| v.iter().any(|m| matches!(m, OwnMark::Marked { .. })));
        if any_marked {
            r.line(handout::SLOT0_WHOLE_TEMPLATE);
        }
        r.lines(
            guard::unlocked_here_lines(ev)?
                .iter()
                .map(|l| shape.in_card_seats(l)),
        );
    }
    let costs = cost::tree_costs(m.tree()?)?;
    let largest = costs.iter().map(|c| c.weight_wu).max().unwrap_or(0);
    r.line(cost::min_deposit_line(largest, a.min_deposit));
    for l in handout::single_key_lines(ev, e, s, tip, &shape.card_seat_map())? {
        r.warn(l);
    }
    if a.index >= 1000 {
        r.warn(handout::index_warning(a.index));
    }

    let keys = a.keys.read_for(&card, r)?;
    let base = crate::app::create::seedrun::read_options(
        !a.seeds.seeds.is_empty(),
        &a.passphrase,
        &a.passphrase_flag,
    )?;
    let mut seeds = a.seeds.read_with(r, base, Failure::from)?;
    seat::language_fold(&mut seeds, &[&card], network, &keys, SeatVerb::Address, r)?;
    let all_checks = if cards.len() > 1 {
        let ids: Vec<(String, usize)> = cards
            .iter()
            .map(|c| (c.set_id().to_hex(), c.seat_letters.len()))
            .collect();
        a.seat_checks.for_chain(&ids, false, r)?
    } else {
        vec![a.seat_checks.for_card(&card, false, r)?]
    };
    let checks = all_checks[0].clone();
    // The other cards' values come first (spec §13 item (1) (iii)): one that
    // differs is refused by its half before the positional card's untied
    // refusal, and a seat one ties is tied for the run (item (1) (i)).
    let (ties, compared) = if cards.len() > 1 {
        seat::other_cards_checks(
            &cards,
            &all_checks,
            network,
            SeatVerb::Address,
            &keys.inputs,
            seeds.as_ref().map(|s| &s.seeds[..]),
            r,
        )?
    } else {
        Default::default()
    };
    let (_, seating) = seat::run(
        &SeatRun {
            card: &card,
            cards: &cards,
            network,
            keys: &keys,
            seeds: seeds.as_ref(),
            verb: SeatVerb::Address,
            accept_tie_mismatch: a.accept_tie_mismatch,
            given: crate::app::ties::Given {
                keys: &keys.inputs,
                seeds: seeds.as_ref().map(|s| &s.seeds[..]),
                verb: SeatVerb::Address,
            },
            accept_unconfirmed: a.accept_unconfirmed_seeds,
            seat_checks: Some(&checks),
            ties: &ties,
        },
        r,
    )?;
    seat::warn_other_card_keys(&cards, network, &keys.inputs, &compared, "address", r);
    for l in &seating.set_aside {
        r.warn(l.clone());
    }
    // What the key plates say of the wallet they name is the card's, so it
    // stands before the lines that a shape's label leads.
    let said = seating.tie_lines.len();
    r.out.splice(from..from, seating.tie_lines.iter().cloned());
    from += said;
    let filled = seating.filled_shape_descriptor(shape.descriptor(), &shape.seats())?;
    let addr = render::render_member(&filled, &m, network)?.address(a.change, a.index)?;
    // Spec §7 `address` (batch 1, item (1)): on a card with two or more
    // shapes, the shape summary of member (e, s), just before the address
    // line.
    if printed_shape.is_some() {
        r.line(handout::shape_summary_line(
            &shape.label(),
            ev,
            e,
            s,
            &shape_letters(&card, &shape),
            tip,
        )?);
    }
    io.record_address(&addr.to_string());
    // Plan D9 (c): the display id inside the parenthesis, the address the
    // last token.
    r.line(format!(
        "address ({}, index {}, {}): {addr}",
        if a.change { "change" } else { "receive" },
        a.index,
        shape.label()
    ));
    if printed_shape.is_some() {
        r.prefix_out_from(from, &shape.label(), &format!("shape {}: ", shape.index()));
    }
    // Spec §5c, §7 `address` (journeys r6 J7 N-3): on every run that prints
    // an address, never on a refusal.
    r.trailer.push(handout::CHECK_ON_SIGNER.to_owned());
    if let Some(hot) = &sc.hot {
        r.trailer.push(handout::compromised_reminder(hot));
    }
    Ok(crate::app::exit_codes::SUCCESS)
}

/// The body of `api::first_receivable_epoch` (API §3.10): `Ok(None)` when no
/// epoch of the set is receivable at the tip (errata E89), not a refusal.
pub fn first_receivable_epoch(
    a: &FirstReceivableEpochRequest,
    network: Network,
    r: &mut Report,
) -> Result<Option<u64>, Failure> {
    let cards = crate::app::common::read_chain_cards(&a.card, &a.chain.card, network)?;
    let ch = crate::app::common::chain_checks(&cards, crate::app::common::ChainUse::Refuse, r)?;
    // Not a hand-out: this writes the AT1/AT2 note only (no AT6, no AT3).
    crate::app::common::chain_handout_steps(&ch, &cards, None, false, r)?;
    for w in &cards[0].warnings {
        r.warn(w.to_string());
    }
    let shape = crate::app::common::card_shape(&cards[0], a.shape)?;
    let mut info: Vec<String> = Vec::new();
    let tip = a.tip.check(network, true, &mut info, r)?;
    r.lines(info);
    let ev = mr_codec::chain::set_evaluator(&cards, 0, shape.index())?;
    Ok(ev.try_first_receivable_epoch(tip, mr_codec::eval::Lead::from_days(a.min_lead))?)
}

/// The letter of each of `shape`'s own seats `@j`: its card seat's letter in
/// the seat map (`u8::MAX`, printed `?`, for a seat past the map, which an
/// admitted card never has). The counting tree and the paths name a shape's
/// keys by its own `@j` (spec §3 *Shapes*; batch 1, items (1) and (5)).
fn shape_letters(card: &mr_codec::card::Card, shape: &mr_codec::card::CardShape<'_>) -> Vec<u8> {
    shape
        .seats()
        .iter()
        .map(|c| {
            card.seat_letters
                .get(usize::from(*c))
                .copied()
                .unwrap_or(u8::MAX)
        })
        .collect()
}
