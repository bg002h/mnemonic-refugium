use std::collections::BTreeSet;

use crate::app::common::{Failure, Report};
use crate::app::io::Io;
use crate::app::request::MemberRequest;
use crate::app::seat::{self, SeatRun};
use mr_codec::header::OwnMark;
use mr_codec::plates::SeatVerb;
use mr_codec::render::{self, PolicyKey, SeatSource};
use mr_codec::seeds::SeedLanguage;
use mr_codec::{Network, cost, describe, guard, handout};

/// `--as`: the form `mr member` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberForm {
    /// Split-chain, checksummed descriptors (receive, change).
    Descriptor,
    /// The member's md1 card (chunked if needed).
    Md1,
    /// A BIP 388 wallet policy for signer registration.
    Policy,
}

/// A BIP 388 wallet policy for registration on a signer: the template and
/// the key information vector `Bip388Policy::for_registration` gave, as
/// `mr member --as policy` prints them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationPolicy {
    /// The wallet descriptor template: the `policy template: ` line's text.
    pub desc_template: String,
    /// The key information vector, `@0` first: the `policy key @<i>: `
    /// lines' texts, in order.
    pub keys_info: Vec<String>,
}

/// Runs `member`.
pub fn run(
    a: &MemberRequest,
    form: MemberForm,
    for_spend: bool,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<(u8, Option<RegistrationPolicy>), Failure> {
    if for_spend && form == MemberForm::Md1 {
        return Err(Failure::usage(
            "`--for-spend` refuses `--as md1`: an md1 card carries no not-for-receiving mark (§6)",
        ));
    }
    if a.next.is_some() && !for_spend {
        return Err(Failure::usage(
            "`--next` goes with `--for-spend`: it widens the range that the spend's import covers",
        ));
    }
    let range = mr_codec::export::spend_range(a.next.unwrap_or(0));
    let cards = crate::app::common::read_chain_cards(&a.card, &a.chain.card, network)?;
    let card = cards[0].clone();
    let use_ = if for_spend {
        crate::app::common::ChainUse::Warn
    } else {
        crate::app::common::ChainUse::Refuse
    };
    let ch = crate::app::common::chain_checks(&cards, use_, r)?;
    crate::app::common::chain_handout_steps(&ch, &cards, a.kits_updated.as_deref(), !for_spend, r)?;
    // Spec §7 `--network` (spec PR 35; `--for-spend` by spec PR 39, r147
    // M-2, *default*): a hand-out, or a `--for-spend` member whose
    // descriptor a wallet imports to spend, from a path-convention card that
    // fills a seat from its Pubkeys TLV needs `--network` given, before any
    // seat is filled.
    mr_codec::network::check_tlv_handout(&card, crate::app::common::network_given())?;
    // A card whose Pubkeys TLV keys every seat needs no keys (errata E48
    // (b)); `--as policy` still needs a seeded or plated seat, which the
    // registration check refuses without.
    if seat::no_keys(&a.keys, &a.seeds.view()) && !seat::fully_keyed(&card, network) {
        return Err(Failure::invalid(
            "member needs the keys: --keys MK1_PLATES or --seeds -",
        ));
    }
    // After the card is read, so a mistyped card gets its own error (review
    // M11 n-4).
    if a.compromised && !for_spend {
        return Err(Failure::refused(handout::COMPROMISED_MEMBER));
    }
    for w in &card.warnings {
        r.warn(w.to_string());
    }
    // Spec §3 *Shapes*: `--shape k`, T14 past the last shape.
    let shape = crate::app::common::card_shape(&card, a.shape)?;
    let printed_shape = crate::app::common::printed_shape(&card, a.shape);
    let shape_seats = shape.seats();
    // The shape's one mapping from its own `@j` to card seats (J3 Build
    // impact (13)): every key set, path and seat the shape's evaluator gives
    // is mapped by it before it is compared with the seeds' and plates'
    // seats or printed.
    let card_map = shape.card_seat_map();
    let from = r.out.len();
    // Spec §4: `member --for-spend` is a recovery route, so it warns of a
    // card that breaks owner policy, naming the member it skips.
    if for_spend {
        for l in guard::policy_warnings(shape.evaluator(), shape.table()).lines {
            r.warn(l);
        }
        // Spec §5a (spec PR 41 (1)): `member`, with or without
        // `--for-spend`, prints no written-form note; a member asked for
        // whose written form fails exits 1 with the per-member line, once
        // (review n-2 of the spec PR 40 build).
    }
    // What `member` prints besides its output form: stdout, or stderr with
    // --for-spend, whose stdout is the JSON alone.
    let mut info: Vec<String> = Vec::new();
    // Spec §7: "`decode`, `verify` and `member --for-spend` never run it
    // [the tip check], so recovery is never blocked by it": with
    // --for-spend only the tip line is printed.
    let tip = if for_spend {
        info.push(mr_codec::tip::tip_line(a.tip.tip()));
        a.tip.tip()
    } else {
        a.tip.check(network, true, &mut info, r)?
    };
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
    guard::row_check(ev, s, &[e])?;

    info.push(format!("set id: {}", card.set_id().to_hex()));
    info.push(format!("card digest: {}", card.digest().to_hex()));
    info.push(format!(
        "network: {network}, coin type {}",
        network.coin_type()
    ));
    // Plan D9 (c): the member line ends with the shape's display id. Every
    // line in card seats (J3 Build impact (14); J3-PLAN-OPEN Q3, B).
    let mut member: Vec<String> = describe::member_lines(ev, e, s)?
        .into_iter()
        .map(|l| shape.in_card_seats(&l))
        .collect();
    if let Some(head) = member.first_mut() {
        head.push_str(&format!("; {}", shape.label()));
    }
    info.extend(member);
    let (_, local_order) = render::renumber_member(shape.descriptor(), &m)?;
    // The member's keys by card seat (spec §3 *Shapes*: a shape's `@j` sits
    // at card seat `seats[j]`; shape 0's are the card seats).
    let order: Vec<u8> = local_order
        .iter()
        .map(|j| shape_seats.get(usize::from(*j)).copied().unwrap_or(*j))
        .collect();
    let map: Vec<PolicyKey> = order.iter().map(|c| PolicyKey::Card(*c)).collect();
    let key_map = if card.shape_count() == 1 {
        render::format_key_map(&map, card.descriptor().n)
    } else {
        key_map_of_shape(&map, &shape_seats)
    };
    info.extend(key_map.lines().map(str::to_owned));
    info.extend(
        describe::deadline_lines(ev, e, s, Some(tip))
            .into_iter()
            .map(|l| shape.in_card_seats(&l)),
    );

    // The hand-out guardrails (spec §6), every refusal at once, open first.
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
        for_spend,
        printed_shape,
    )?;
    io.record_handout_refusals(&crate::api::handout::refusals_of(&checks, &|t| {
        shape.in_card_seats(t)
    }));
    // The guardrails' texts name the shape's paths by their card seats (J3
    // Build impact (14)), as `create`'s do.
    if let Some(mut text) = checks.refusal().map(|t| shape.in_card_seats(&t)) {
        let strings = crate::app::common::canonical_card_strings(&a.card);
        let chain = crate::app::common::set_peer_strings(&cards, &a.chain.card);
        let min_lead = a.guards.min_lead.to_string();
        let call = handout::CardCall {
            strings: &strings,
            network,
            min_lead: (a.guards.min_lead != 30).then_some(min_lead.as_str()),
            accept_tip: a.tip.accept_tip,
            shape: printed_shape,
            chain: &chain,
        };
        if let Some(l) = handout::deadline_current_line(
            &checks.refusals,
            &call,
            tip,
            s,
            ev,
            a.guards.lead(),
            horizon,
            a.guards.min_lead_given,
        ) {
            text.push('\n');
            text.push_str(&l);
        }
        return Err(Failure::refused(text));
    }
    // The deadline guardrail's passing lines repeat the `slot S at epoch
    // E: deadline …` lines above (errata E52 R2-31): the §7a line (spec
    // L11230-11233, "`member` and `decode` print the deadline") is kept,
    // and a refusal or a consented warning keeps its own text.
    let said: Vec<String> = info.clone();
    info.extend(
        checks
            .lines
            .into_iter()
            .filter(|l| {
                let Some(rest) = l.strip_prefix("deadline: ") else {
                    return true;
                };
                let key = rest.split(" (").next().unwrap_or(rest);
                let line = format!("slot {s} at epoch {e}: deadline {key} (");
                !said.iter().any(|x| x.starts_with(&line))
            })
            .map(|l| shape.in_card_seats(&l)),
    );
    for w in checks.warnings {
        r.warn(shape.in_card_seats(&w));
    }
    info.extend(
        handout::path_opens_lines(ev, e, s, tip)?
            .into_iter()
            .map(|l| shape.in_card_seats(&l)),
    );
    if s == 0 {
        let any_marked =
            marks.is_some_and(|v| v.iter().any(|m| matches!(m, OwnMark::Marked { .. })));
        if any_marked {
            info.push(handout::SLOT0_WHOLE_TEMPLATE.to_owned());
        }
        info.extend(
            guard::unlocked_here_lines(ev)?
                .into_iter()
                .map(|l| shape.in_card_seats(&l)),
        );
    }

    // Cost, minimum deposit and the single-key warning (spec §7 `member`).
    let costs = cost::tree_costs(m.tree()?)?;
    // Each path named by its card seats, as `create` names it (J3 Build
    // impact (14)).
    let card_costs: Vec<cost::PathCost> = costs
        .iter()
        .map(|c| cost::PathCost {
            path: card_map.path_to_card(&c.path),
            quorum: card_map.quorum_to_card(&c.quorum),
            weight_wu: c.weight_wu,
        })
        .collect();
    info.extend(cost::cost_lines(&card_costs));
    let largest = costs.iter().map(|c| c.weight_wu).max().unwrap_or(0);
    info.push(cost::min_deposit_line(largest, a.min_deposit));

    // Seating (spec §5c, §4).
    let keys = a.keys.read_for(&card, r)?;
    let base = crate::app::create::seedrun::read_options(
        !a.seeds.seeds.is_empty(),
        &a.passphrase,
        &a.passphrase_flag,
    )?;
    let mut seeds = a.seeds.read_with(r, base, Failure::from)?;
    let seeds_given = seeds.is_some();
    let verb = if for_spend {
        SeatVerb::ForSpend
    } else {
        SeatVerb::Member
    };
    let read_as = seat::language_fold(&mut seeds, &[&card], network, &keys, verb, r)?;
    // The input positions of the seeds item 1 gave a passphrase (spec section
    // 18 item 7 (i): the recipe's `--passphrase-stdin` flags and gloss).
    let mut pp_positions: Vec<usize> = seeds
        .iter()
        .flat_map(|s| s.seeds.iter())
        .filter(|s| s.has_passphrase())
        .map(mr_codec::seeds::Seed::position)
        .collect();
    pp_positions.sort_unstable();
    // Those of them whose passphrase begins or ends with a space, a tab or a
    // byte-order mark: the recipe's commands carry `--passphrase-exact` too
    // (errata E196).
    let pp_edge: Vec<usize> = seeds
        .iter()
        .flat_map(|s| s.seeds.iter())
        .filter(|s| s.passphrase_has_edge())
        .map(mr_codec::seeds::Seed::position)
        .collect();
    let all_checks = if cards.len() > 1 {
        let ids: Vec<(String, usize)> = cards
            .iter()
            .map(|c| (c.set_id().to_hex(), c.seat_letters.len()))
            .collect();
        a.seat_checks.for_chain(&ids, for_spend, r)?
    } else {
        vec![a.seat_checks.for_card(&card, for_spend, r)?]
    };
    let checks = all_checks[0].clone();
    // The other cards' values come first (spec §13 item (1) (iii)): one that
    // differs is refused by its half before the positional card's untied
    // refusal, and a seat one ties is tied for the run (item (1) (i)), in
    // every form.
    let (ties, compared) = if cards.len() > 1 {
        seat::other_cards_checks(
            &cards,
            &all_checks,
            network,
            verb,
            &keys.inputs,
            seeds.as_ref().map(|s| &s.seeds[..]),
            r,
        )?
    } else {
        Default::default()
    };
    let (sc, seating) = seat::run(
        &SeatRun {
            card: &card,
            cards: &cards,
            network,
            keys: &keys,
            seeds: seeds.as_ref(),
            verb,
            accept_tie_mismatch: a.accept_tie_mismatch,
            given: crate::app::ties::Given {
                keys: &keys.inputs,
                seeds: seeds.as_ref().map(|s| &s.seeds[..]),
                verb,
            },
            accept_unconfirmed: a.accept_unconfirmed_seeds,
            seat_checks: Some(&checks),
            ties: &ties,
        },
        r,
    )?;
    seat::warn_other_card_keys(&cards, network, &keys.inputs, &compared, "member", r);
    for l in &seating.set_aside {
        r.warn(l.clone());
    }
    info.extend(seating.confirmation_report());
    let filled = seating.filled_shape_descriptor(shape.descriptor(), &shape_seats)?;
    // The seats the run signs with (errata E51 item 15): with --for-spend
    // the paths are listed by them, "key @i alone spends" names only them,
    // and migrate-on-spend goes to the owner's run alone.
    let seeds: BTreeSet<u8> = seating.seed_seats.iter().map(|x| x.seat).collect();
    let plates: BTreeSet<u8> = seating
        .seats
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let f = f.as_ref()?;
            (f.supplied && !seeds.contains(&(i as u8))).then_some(i as u8)
        })
        .collect();
    let signers = handout::signers(&seeds, &plates);
    let only = for_spend.then_some(&signers);
    for l in handout::single_key_lines_of(ev, e, s, tip, only, &card_map)? {
        r.warn(l);
    }
    if for_spend {
        info.extend(handout::spend_path_lines(
            ev,
            e,
            s,
            tip,
            &signers,
            !seeds.is_empty(),
            &card_map,
        )?);
    }

    let mut output: Vec<String> = Vec::new();
    let mut value: Option<RegistrationPolicy> = None;
    match form {
        MemberForm::Descriptor => {
            let rm = render::render_member(&filled, &m, network)?;
            // Hardened steps written `h`, as `export` writes them (spec
            // L10549), so one descriptor has one checksum in every verb
            // (errata E51 "fix-list Minors and Nits"; journeys J1 #17, J3
            // F8).
            let [receive, change] = rm.split_chain().map(|d| mr_codec::export::h_form(&d));
            if !for_spend {
                // An xpub whose parent fingerprint nobody stated is not a
                // device's text (E157). What to compare instead (J1 #6, J4
                // F7):
                // Each seat's seat check over every seat's key (spec §7
                // `member`, journeys r7 R7-2): `member` holds them all.
                let checks: Vec<String> = seating
                    .seat_checks()
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map(|(i, c)| format!("@{i} {c}"))
                    .collect();
                let unknown: Vec<String> = filled
                    .tlv
                    .pubkeys
                    .iter()
                    .flatten()
                    .filter(|(_, k)| k.parent_fingerprint == [0; 4])
                    .filter_map(|(j, _)| shape_seats.get(usize::from(*j)))
                    .map(|i| format!("@{i}"))
                    .collect();
                if !unknown.is_empty() {
                    r.note(format!(
                        "no parent fingerprint is known for {}: the xpub text there will not match a device's or an mk1 plate's",
                        unknown.join(", ")
                    ));
                }
                r.note(format!("compare seat checks: {}", checks.join(", ")));
            }
            if for_spend {
                let json = serde_json::json!([
                    {"desc": receive, "active": false, "timestamp": 0, "internal": false, "range": range},
                    {"desc": change, "active": false, "timestamp": 0, "internal": true, "range": range},
                ]);
                output.push(serde_json::to_string_pretty(&json).expect("JSON"));
            } else {
                output.push(format!("receive: {receive}"));
                output.push(format!("change: {change}"));
            }
        }
        MemberForm::Md1 => {
            let (d, local) = render::member_md1(shape.descriptor(), &m)?;
            let order: Vec<u8> = local
                .iter()
                .map(|j| shape_seats.get(usize::from(*j)).copied().unwrap_or(*j))
                .collect();
            let md1 = mr_codec::card::md1_card(&d)?;
            output.push("md1 card:".to_owned());
            output.extend(md1.strings.iter().map(|x| format!("  {x}")));
            if let Some(w) = md1.warning() {
                r.warn(w);
            }
            let (command, note) =
                md_lines(&d, &md1.strings, network, &order, &sc, &seating, &keys)?;
            let paths = sc.paths()?;
            let coin = mr_codec::network::coin_flag(
                order.iter().filter_map(|i| paths.get(usize::from(*i))),
                network.to_bitcoin().into(),
            );
            output.extend(command.map(|c| c + coin));
            if let Some(n) = note {
                r.note(n);
            }
        }
        MemberForm::Policy => {
            let policy = seating.bip388_policy_shape(&filled, &m, network, &shape_seats)?;
            for p in policy.seats() {
                let Some(k) = &p.key_info else { continue };
                let xpub = k.rsplit(']').next().unwrap_or(k);
                if p.seat_check.is_empty() {
                    r.note(format!("seat @{}: xpub text {xpub}", p.card));
                } else {
                    r.note(format!(
                        "seat @{}: xpub text {xpub}; seat check {}",
                        p.card, p.seat_check
                    ));
                }
                if p.source == SeatSource::CardOnly {
                    if p.seat_check.is_empty() {
                        r.note(format!(
                            "seat @{c}'s xpub text is the card's master form: it will not match seat @{c}'s mk1 plate or another participant's policy, by design",
                            c = p.card
                        ));
                    } else {
                        r.note(format!(
                            "seat @{c}'s xpub text is the card's master form: it will not match seat @{c}'s mk1 plate or another participant's policy, by design; compare its seat check {}",
                            p.seat_check,
                            c = p.card
                        ));
                    }
                }
            }
            // The map from the policy's key numbers to the card's seats
            // (errata E53 M-o; journeys r3 J1 N5, J4 M4): a signer shows
            // the policy's `@n` ("Key @n"), which is not the seat's number
            // when the member drops a seat or a `tr()` policy's internal
            // key is `@0`; a co-signer checks the key the map names.
            for (k, pk) in policy.map().iter().enumerate() {
                match pk {
                    PolicyKey::Liana => r.note(format!(
                        "policy key @{k} = UNSPENDABLE(liana), the internal key: no seat holds it, and no seed or plate is it; a signer shows it as Key @{k}"
                    )),
                    PolicyKey::Card(c) => {
                        let yours = policy
                            .seats()
                            .iter()
                            .any(|p| {
                                p.card == *c
                                    && (p.source == SeatSource::Seeded || seeds.contains(c))
                            });
                        r.note(format!(
                            "policy key @{k} = seat @{c}{}; a signer shows it as Key @{k}",
                            if yours { " (your seed)" } else { "" }
                        ));
                    }
                }
            }
            for l in policy.registration_note() {
                r.note(l);
            }
            let (template, keys_info, head) = match policy.for_registration() {
                Ok((t, k)) => {
                    let holders: Vec<String> = policy
                        .seats()
                        .iter()
                        .filter(|p| p.counts)
                        .map(|p| format!("@{}", p.card))
                        .collect();
                    // The seats the given seeds fill are the reader's own
                    // (errata E52 R2-41): a plate fills a seat for someone
                    // else's device.
                    let yours: Vec<String> = policy
                        .seats()
                        .iter()
                        .filter(|p| {
                            p.counts && (p.source == SeatSource::Seeded || seeds.contains(&p.card))
                        })
                        .map(|p| format!("@{}", p.card))
                        .collect();
                    value = Some(RegistrationPolicy {
                        desc_template: t.to_owned(),
                        keys_info: k.to_vec(),
                    });
                    (
                        t.to_owned(),
                        k.to_vec(),
                        // One signer holds one of the seats (errata E51
                        // "fix-list Minors and Nits"; journeys J2 F11, J4
                        // F5).
                        match holders.as_slice() {
                            [one] => {
                                format!("policy (for registration on a signer holding seat {one}):")
                            }
                            _ if !yours.is_empty() && yours.len() < holders.len() => format!(
                                "policy (for registration on a signer holding one of seats {}; your seed{}: {}):",
                                holders.join(", "),
                                if yours.len() == 1 { "" } else { "s" },
                                yours.join(", ")
                            ),
                            _ => format!(
                                "policy (for registration on a signer holding one of seats {}):",
                                holders.join(", ")
                            ),
                        },
                    )
                }
                Err(mr_codec::Error::NotRegistrableFingerprint { seats }) if for_spend => {
                    let (t, k) = policy.display_only();
                    r.warn(mr_codec::Error::NotRegistrableFingerprint { seats }.to_string());
                    (
                        t.to_owned(),
                        k.to_vec(),
                        "policy (for display only: never register it on a signer):".to_owned(),
                    )
                }
                Err(e) => return Err(e.into()),
            };
            output.push(head);
            output.push(format!("policy template: {template}"));
            for (i, k) in keys_info.iter().enumerate() {
                output.push(format!("policy key @{i}: {k}"));
            }
        }
    }

    if for_spend {
        r.note(handout::NOT_FOR_RECEIVING);
        // Plan D9 (b), (c): stdout is the JSON alone, so the shape is named
        // on stderr.
        r.note(shape.label());
        for l in info {
            r.note(l);
        }
        let own_checks: Vec<(u8, String)> = seating
            .seat_checks()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(i, c)| (i as u8, c))
            .collect();
        // The `mr member` run the recipe's steps name (errata E52 R2-S5):
        // the card, the tip and the kinds of key given, the keys by
        // placeholders in capitals.
        let tip_flags = format!("--height {} --time {}", a.tip.height, a.tip.time);
        let mut tail = vec![tip_flags];
        // The keys as given (public: they parsed as plates, records or
        // bindings), double-quoted so the line pastes into any shell; the
        // file as KEYS_FILE; the seeds as quoted placeholders, one per
        // seed (errata E53 M-p; journey J3 N3), `GIVEN_SEED_n`.
        if !a.keys.keys.is_empty() {
            tail.push(format!("--keys {}", quoted_keys(&a.keys.keys)));
        }
        if a.keys.keys_file.is_some() {
            tail.push("--keys-file KEYS_FILE".to_owned());
        }
        let n_seeds = a.seeds.view().count();
        let mut seeds_at = String::new();
        if n_seeds > 0 {
            // Named as `export`'s spend lines name them (spec PR 63 (9)(b)):
            // one blank, one name on an heir's path.
            let names: Vec<String> = (1..=n_seeds)
                .map(|k| mr_codec::export::given_seed_name(k, n_seeds))
                .collect();
            tail.push("--seeds -".to_owned());
            // Item 7 (i): `--passphrase-stdin <m>` for each seed given a
            // passphrase, right after `--seeds -`, and its gloss.
            let with: Vec<usize> = pp_positions
                .iter()
                .copied()
                .filter(|&k| k <= n_seeds)
                .collect();
            for k in &with {
                tail.push(format!("--passphrase-stdin {k}"));
            }
            if with.iter().any(|k| pp_edge.contains(k)) {
                tail.push("--passphrase-exact".to_owned());
            }
            let gloss = if with.is_empty() {
                String::new()
            } else {
                format!(
                    "; then, after the empty line that ends the seeds, the passphrase of {}, one line each, in that order",
                    with.iter()
                        .map(|&k| mr_codec::export::given_seed_name(k, n_seeds))
                        .collect::<Vec<_>>()
                        .join(" and of ")
                )
            };
            seeds_at = format!(" (at its seeds prompt, {}{gloss})", names.join(","));
        }
        // The run's `--seat-check` values, as `export`'s spend line keeps
        // them (journeys r8 R8-3): a seat this run ties by a value is tied
        // again at the recipe's import and registration steps.
        // On a chain run each card's values keep their own set id (a card
        // given twice counts once), and the run's other cards follow as
        // `--card` (spec §5d `<chain cards>`), so the recipe's commands run
        // as printed on an addendum or a successor.
        for (c, card_checks) in all_checks.iter().enumerate() {
            if (0..c).any(|e| cards[e].digest() == cards[c].digest()) {
                continue;
            }
            let set_id = cards[c].set_id().to_hex();
            for (i, (_, value)) in card_checks {
                tail.push(format!("--seat-check {set_id}:@{i}={value}"));
            }
        }
        let chain: Vec<Vec<String>> = a
            .chain
            .card
            .iter()
            .map(|v| crate::app::common::canonical_card_strings(std::slice::from_ref(v)))
            .collect();
        if !chain.is_empty() {
            tail.push(mr_codec::chain_text::chain_cards(&chain));
        }
        // The card's canonical strings, never the arguments as typed: a
        // grouped string typed in quotes would split when pasted (spec PR
        // 25, r90 M-4; as `address`'s `mr current` command).
        let call = handout::RecipeCall {
            network,
            head: format!(
                "mr member {}{} --network {network} --epoch {e} --slot {s} --for-spend{}{}{}",
                crate::app::common::canonical_card_strings(&a.card).join(" "),
                printed_shape.map_or(String::new(), |k| format!(" --shape {k}")),
                a.next.map_or(String::new(), |k| format!(" --next {k}")),
                if a.compromised { " --compromised" } else { "" },
                consent_flags(a, &read_as)
            ),
            tail: tail.join(" "),
            seeds_at,
            range,
        };
        // Who runs it, before the recipe that names the destination (errata
        // E53 R3-3): the heir's run sweeps to a wallet of its own, never to
        // `mr address`'s address.
        // A given seed that is the hot child itself (its own words, not
        // derived from a given parent): tested with the child set aside
        // and counted (spec §7 `member`, journeys r4 R4-14).
        let hot_own = sc.hot.as_ref().and_then(|h| {
            let seat = sc.letters.iter().position(|&l| l == h.child_letter)?;
            let seat = u8::try_from(seat).ok()?;
            // A given parent that derives the hot child counts it, "its
            // own words given or not" (spec §7 `member`): no own-words
            // test then.
            let on_seat = |x: &&mr_codec::seating::SeedSeat| x.seat == seat;
            let own = seating
                .seed_seats
                .iter()
                .filter(on_seat)
                .any(|x| x.child.is_none());
            let derived = seating
                .seed_seats
                .iter()
                .filter(on_seat)
                .any(|x| x.child.is_some());
            (own && !derived).then_some(seat)
        });
        let shape = if a.compromised {
            handout::HeirShape::Unknown
        } else {
            handout::heir_shape_hot(ev, tip, a.guards.lead(), &seeds, hot_own, &card_map)?
        };
        let to = match (a.compromised, shape) {
            (true, _) => handout::SweepTo::Compromised,
            (false, handout::HeirShape::Heir) => handout::SweepTo::Heir,
            (false, handout::HeirShape::NotHeir) => handout::SweepTo::Current,
            (false, handout::HeirShape::Unknown | handout::HeirShape::SetAside) => {
                handout::SweepTo::Unknown
            }
        };
        for l in handout::spend_recipe(
            ev,
            e,
            s,
            &own_checks,
            matches!(form, MemberForm::Policy),
            &call,
            to,
            &handout::Signing {
                signers: &signers,
                by_seeds: !seeds.is_empty(),
            },
            &card_map,
        )? {
            r.note(l);
        }
        if a.compromised {
            for l in handout::destination_rule() {
                r.note(l);
            }
            // Spec §7 `member` (journeys r5 reviews r164 M-3, r165 N-2):
            // `member` cannot know which child was lost, so every child
            // entry's cheap hot wallet gets its line, with `create`'s scan
            // command and this run's tip.
            let set_id = card.set_id().to_hex();
            for hot in handout::child_entries(card.header.bundle.as_deref().unwrap_or_default()) {
                r.note(handout::cheap_hot_wallet_line(
                    &hot, &set_id, network, tip, &card,
                ));
            }
        } else {
            match mr_codec::chain_text::retired_pair(&ch, &cards) {
                // An heir's step (3) names a wallet of their own already.
                Some(_) if matches!(shape, handout::HeirShape::Heir) => {}
                Some((d, live)) => {
                    r.warn(mr_codec::chain_text::for_spend_retired(&d, &live));
                }
                None if ev.axis().has_axis() => r.note(handout::MIGRATE_ON_SPEND),
                None => {}
            }
            match shape {
                handout::HeirShape::Heir => r.note(handout::HEIR_SWEEP),
                handout::HeirShape::SetAside => r.note(handout::HEIR_SWEEP_HOT_SET_ASIDE),
                _ => {}
            }
        }
    } else {
        r.lines(info);
        if printed_shape.is_some() {
            r.prefix_out_from(from, &shape.label(), &format!("shape {}: ", shape.index()));
        }
    }
    r.lines(output);
    // Spec §7 `member` (spec PR 24; journeys r6 J7 N-3): `create`'s Coldcard
    // line on stderr after the output of every run that prints a member,
    // never on a refusal.
    r.trailer_unless_usage(handout::COLDCARD_FIRST_MATCH);
    if !a.compromised && !for_spend {
        if let Some(hot) = &sc.hot {
            r.trailer.push(handout::compromised_reminder(hot));
        }
    }
    // Spec §7 `member` (journeys r6 R6-1, review r202 M-3): a run given
    // seeds, in every form, prints once on stderr after its output that
    // the output is not to be kept beside the seeds.
    if seeds_given {
        r.trailer.push(SEEDS_NOTE.to_owned());
    }
    Ok((crate::app::exit_codes::SUCCESS, value))
}

/// Spec §7 `member` (journeys r6 R6-1, review r202 M-3, r203 M-4, N-4).
const SEEDS_NOTE: &str = "this output carries your seeds' keys: never keep it beside your seeds, since with them it tests the passphrase";

/// The consent flags of this run that a rerun needs (review r1 M-3):
/// `--open-slot` (still required under `--for-spend`),
/// `--accept-tie-mismatch` and `--accept-unconfirmed-seeds`, then the run's
/// `--seed-language n=lang` and `--accept-seed-language n` exactly as given
/// (review r2 M-1), each with its leading space. The other guard consents
/// are skipped under `--for-spend` (spec §7). A seed this run read in
/// another list ([`seat::language_fold`]) gets the flags that read it so
/// (errata E53 R3-7).
fn consent_flags(a: &MemberRequest, read_as: &[(usize, SeedLanguage)]) -> String {
    let mut s = String::new();
    for (on, flag) in [
        (a.guards.open_slot, " --open-slot"),
        (a.accept_tie_mismatch, " --accept-tie-mismatch"),
        (a.accept_unconfirmed_seeds, " --accept-unconfirmed-seeds"),
    ] {
        if on {
            s.push_str(flag);
        }
    }
    for (n, l) in &a.seeds.seed_language {
        s.push_str(&format!(" --seed-language {n}={}", l.token()));
    }
    for n in &a.seeds.accept_seed_language {
        s.push_str(&format!(" --accept-seed-language {n}"));
    }
    for (n, l) in read_as {
        s.push_str(&format!(
            " --seed-language {n}={} --accept-seed-language {n}",
            l.token()
        ));
    }
    s
}

/// The `md descriptor` command for the member's md1 card, or the note that
/// says why none is printed (spec §4 `member --as md1`, journeys r8 R8-12,
/// J1 M-1; md-cli 0.20.3 `seat/complete.rs`: md seats every slot or none,
/// refuses `--from-mk1` beside an md1 that carries keys, and `--key` beside
/// md1 strings):
///
/// - a card that keys every seat of the member: the plain `md descriptor
///   <md1 strings> --network N`, which md renders from the md1's own keys,
///   whatever the run gives;
/// - a card that keys no seat and plates that fill every seat: the
///   `--from-mk1` command ([`md_command`]);
/// - a keyless card where a seed or a hot child fills a seat: no command,
///   and a note naming those seats;
/// - a card that keys some seats but not all, when the run seats a plate:
///   no command, and a note naming the keyed seats; with no plate seated,
///   neither.
fn md_lines(
    d: &md_codec::Descriptor,
    md1: &[String],
    network: Network,
    order: &[u8],
    sc: &mr_codec::seating::SeatingCard,
    seating: &mr_codec::seating::Seating,
    keys: &crate::app::keys::Keys,
) -> Result<(Option<String>, Option<String>), Failure> {
    use mr_codec::seating::Filler;
    let seats_list = |v: &[usize]| -> String {
        let at: Vec<String> = v.iter().map(|mi| format!("@{mi}")).collect();
        mr_codec::seeds::and_list(&at)
    };
    let md_network = match network {
        Network::Main => "mainnet",
        n => n.as_str(),
    };
    let keyed: Vec<usize> = order
        .iter()
        .enumerate()
        .filter(|(_, ci)| sc.keyed_xpub(**ci).is_some())
        .map(|(mi, _)| mi)
        .collect();
    if keyed.len() == order.len() {
        return Ok((
            Some(format!(
                "md descriptor {} --network {md_network}",
                md1.join(" ")
            )),
            None,
        ));
    }
    let is_plate = |pos: usize| keys.inputs.get(pos - 1).is_some_and(|k| k.is_plate());
    let mut plated = 0usize;
    let mut other: Vec<(usize, String)> = Vec::new();
    for (mi, ci) in order.iter().enumerate() {
        let Some(Some(fill)) = seating.seats.get(usize::from(*ci)) else {
            continue;
        };
        match fill.filler {
            Filler::Key(pos) if is_plate(pos) => plated += 1,
            Filler::Key(_) | Filler::Seed(_) | Filler::Child { .. } => {
                other.push((mi, crate::app::seat::filler_text(fill.filler, &keys.inputs)));
            }
            Filler::PubkeysTlv => {}
        }
    }
    let see = "(`mr member --as descriptor` prints this member's descriptor)";
    if !keyed.is_empty() {
        if plated == 0 {
            return Ok((None, None));
        }
        return Ok((
            None,
            Some(format!(
                "no `md descriptor` command: md seats mk1 plates only into an md1 that keys no seat, and this card keys seat{} {} {see}",
                if keyed.len() == 1 { "" } else { "s" },
                seats_list(&keyed)
            )),
        ));
    }
    if !other.is_empty() {
        let seats: Vec<usize> = other.iter().map(|(mi, _)| *mi).collect();
        let by: Vec<String> = other.iter().map(|(_, t)| t.clone()).collect();
        let note = if let [(mi, by)] = other.as_slice() {
            format!(
                "no `md descriptor` command: md seats only mk1 plates, and seat @{mi} is filled by {by}: give seat @{mi}'s mk1 plate to get one {see}"
            )
        } else {
            format!(
                "no `md descriptor` command: md seats only mk1 plates, and seats {} are filled by {}: give those seats' mk1 plates to get one {see}",
                seats_list(&seats),
                mr_codec::seeds::and_list(&by)
            )
        };
        return Ok((None, Some(note)));
    }
    let command = md_command(d, md1, network, order, seating, keys)?;
    let note = command
        .as_ref()
        .is_some_and(|c| c.ends_with(MD_CONSENT))
        .then(|| MD_CONSENT_WHY.to_owned());
    Ok((command, note))
}

/// md's own consent, as [`md_command`] adds it.
const MD_CONSENT: &str = " --accept-tie-mismatch";
/// Why the md command carries [`MD_CONSENT`]: the holder is to know what the
/// flag lifts, and that this run has judged the plates.
const MD_CONSENT_WHY: &str = "the md command carries --accept-tie-mismatch: the key plates name the wallet they were made for, not this member's own, and md refuses such plates without it. mr has judged the same plates in this run: if it warned of them, settle that first";

/// The `md descriptor` command that seats the member's md1 card with the
/// plates that filled its keys (spec §4): `md descriptor <md1 strings>
/// --network N --from-mk1 <plate strings> --seat '@i=<chunk-set-id>[#k]'
/// …`, `@i` in the member's numbering (errata E52 R2-S2: the bare
/// `md … --seat` lines could not be run; J1 ran this form and it matches).
/// `#k` is md's ordinal: where plates of distinct cards share a chunk-set
/// id, md auto-partitions them and numbers them from 1 in ascending order
/// of their canonical mk1 bytecode (`mk_codec::bytecode::encode_bytecode`),
/// whatever order they were given in (descriptor-mnemonic md-cli
/// `seat::partition::order_and_seat`, at the md-codec rev this build
/// pins). `None` when no plate filled a key. One line of single-quoted
/// words: it pastes into bash, zsh, dash and fish alike. Called by
/// [`md_lines`] only for a keyless card whose every seat a plate fills.
///
/// A plate names the wallet of member (0, 0) on the first chain pair. Where
/// the plates name wallets and none names this member's, md would refuse
/// them: the command then carries md's own consent, since this run has
/// judged the same plates against (0, 0).
fn md_command(
    d: &md_codec::Descriptor,
    md1: &[String],
    network: Network,
    order: &[u8],
    seating: &mr_codec::seating::Seating,
    keys: &crate::app::keys::Keys,
) -> Result<Option<String>, Failure> {
    let directives = seat_directives(order, seating, keys);
    if directives.is_empty() {
        return Ok(None);
    }
    let mut plates: Vec<usize> = Vec::new();
    for (_, pos) in &directives {
        if !plates.contains(pos) {
            plates.push(*pos);
        }
    }
    let strings: Vec<&str> = plates
        .iter()
        .flat_map(|pos| keys.texts[pos - 1].iter().map(String::as_str))
        .collect();
    let md_network = match network {
        Network::Main => "mainnet",
        n => n.as_str(),
    };
    let named: Vec<[u8; 4]> = plates
        .iter()
        .filter_map(|pos| match &keys.inputs.get(pos - 1)?.source {
            mr_codec::plates::KeySource::Plate { ties } => Some(ties.clone()),
            mr_codec::plates::KeySource::Record => None,
        })
        .flatten()
        .collect();
    let own = mr_codec::ties::shape_tie(d, order, &|i| {
        seating
            .seats
            .get(usize::from(i))
            .and_then(|f| f.as_ref().map(|f| f.xpub))
    })?;
    let consent = match own.known() {
        Some(t) if !named.is_empty() && !named.contains(&t) => MD_CONSENT,
        _ => "",
    };
    Ok(Some(format!(
        "md descriptor {} --network {md_network} --from-mk1 {} {}{consent}",
        md1.join(" "),
        strings.join(" "),
        directives
            .iter()
            .map(|(d, _)| format!("--seat '{d}'"))
            .collect::<Vec<_>>()
            .join(" ")
    )))
}

/// Each `@i=<chunk-set-id>[#k]` directive with the position of the plate
/// that gives it.
fn seat_directives(
    order: &[u8],
    seating: &mr_codec::seating::Seating,
    keys: &crate::app::keys::Keys,
) -> Vec<(String, usize)> {
    use mr_codec::seating::Filler;
    let plate = |pos: usize| -> Option<(u32, Option<Vec<u8>>)> {
        let k = keys.inputs.get(pos - 1)?;
        if !k.is_plate() {
            return None;
        }
        let id = mr_codec::plates::chunk_set_id(keys.firsts.get(pos - 1)?)?;
        Some((id, keys.bytecodes.get(pos - 1).cloned().flatten()))
    };
    let mut seated = Vec::new();
    for (mi, ci) in order.iter().enumerate() {
        let Some(Some(fill)) = seating.seats.get(usize::from(*ci)) else {
            continue;
        };
        if let Filler::Key(pos) = fill.filler {
            seated.push((mi, pos));
        }
    }
    directive_texts(&seated, &plate)
}

/// The directives of `seated` (member seat, plate position) pairs: `plate`
/// gives a position's chunk-set id and canonical bytecode (`None` for a
/// record or a single-string plate).
fn directive_texts(
    seated: &[(usize, usize)],
    plate: &dyn Fn(usize) -> Option<(u32, Option<Vec<u8>>)>,
) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for &(mi, pos) in seated {
        let Some((id, bytecode)) = plate(pos) else {
            continue;
        };
        // The distinct cards that share the id among the plates the
        // command carries, in md's order (review M3 r1 M-3: a surplus
        // plate given but not printed is no carrier).
        let mut same: Vec<Vec<u8>> = seated
            .iter()
            .filter_map(|&(_, p)| plate(p))
            .filter(|(i, _)| *i == id)
            .filter_map(|(_, b)| b)
            .collect();
        same.sort();
        same.dedup();
        let ord = match bytecode {
            Some(b) if same.len() > 1 => {
                let k = same.iter().position(|x| *x == b).unwrap_or(0) + 1;
                format!("#{k}")
            }
            _ => String::new(),
        };
        out.push((format!("@{mi}={id:05x}{ord}"), pos));
    }
    out
}

/// The `--keys` values as a recipe line prints them (errata E53 M-p, E54
/// R4-4): each double-quoted, its whitespace collapsed to single spaces
/// (a plate as `mk encode` prints it holds a newline), when it holds only
/// characters a plate, record or binding has (none a shell reads inside
/// double quotes); otherwise one placeholder per value, `MK1_PLATE_k`
/// (`--for-spend` takes plates, never records), after the value's `@i=`
/// binding if it has one.
fn quoted_keys(keys: &[String]) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || " @=[]/'-,:_.".contains(c);
    // One value per key, its pieces as typed: an unquoted grouped plate is
    // one value, not one per shell word (journey r4 J3 N1).
    crate::app::keys::merged(keys)
        .iter()
        .enumerate()
        .map(|(k, m)| {
            let v = m
                .values
                .iter()
                .map(|&i| keys[i].as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
            if v.chars().all(safe) {
                format!("\"{v}\"")
            } else {
                let bound = v
                    .split_once('=')
                    .filter(|(b, _)| {
                        b.strip_prefix('@')
                            .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
                    })
                    .map_or(String::new(), |(b, _)| format!("{b}="));
                format!("\"{bound}MK1_PLATE_{}\"", k + 1)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// [`render::format_key_map`] for a shape of a card with two or more shapes
/// (spec §3 *Shapes*): the member's keys by card seat, and each card seat
/// of the shape the member drops.
fn key_map_of_shape(map: &[PolicyKey], seats: &[u8]) -> String {
    let mut lines: Vec<String> = map
        .iter()
        .enumerate()
        .map(|(m, k)| match k {
            PolicyKey::Card(c) => format!("member @{m} = card @{c}"),
            PolicyKey::Liana => format!("member @{m} = UNSPENDABLE(liana)"),
        })
        .collect();
    let mut sorted = seats.to_vec();
    sorted.sort_unstable();
    for c in sorted {
        if !map.contains(&PolicyKey::Card(c)) {
            lines.push(format!("card @{c} is dropped by this row"));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod md_command_tests {
    use super::{directive_texts, quoted_keys};

    #[test]
    fn jf4_4_unsafe_key_value_is_one_placeholder_each() {
        // J1 M-b: a value a shell could read is a placeholder of its own
        // (after its `@i=` binding), not one for the whole list, and never
        // names records (`--for-spend` refuses them).
        let v = ["@0=$(x)".to_owned(), "mk1abc".to_owned(), "a;b".to_owned()];
        assert_eq!(
            quoted_keys(&v),
            "\"@0=MK1_PLATE_1\" \"mk1abc\" \"MK1_PLATE_3\""
        );
        let w = ["mk1abc\ndef".to_owned()];
        assert_eq!(quoted_keys(&w), "\"mk1abc def\"");
    }

    /// Plates by position: (chunk-set id, canonical bytecode).
    fn plates(v: &[(u32, u8)]) -> impl Fn(usize) -> Option<(u32, Option<Vec<u8>>)> + '_ {
        move |pos| v.get(pos - 1).map(|(id, b)| (*id, Some(vec![*b])))
    }

    #[test]
    fn jf2_m3r1_m3_ordinal_ranked_over_printed_plates() {
        // Review M3 r1 M-3: two distinct cards share chunk-set id 7, but
        // only plate 1 filled a seat, so the command carries one of them:
        // `md` sees one carrier of the id and takes no `#k`.
        let v = [(7, 2), (7, 1)];
        let d = directive_texts(&[(0, 1)], &plates(&v));
        assert_eq!(d, [("@0=00007".to_owned(), 1)]);
        // Both seated: md numbers them by bytecode order whatever the
        // order given.
        let d = directive_texts(&[(0, 1), (1, 2)], &plates(&v));
        assert_eq!(
            d,
            [("@0=00007#2".to_owned(), 1), ("@1=00007#1".to_owned(), 2)]
        );
    }
}
