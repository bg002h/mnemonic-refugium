use crate::app::common::Failure;
use crate::app::common::Report;
use crate::app::common::read_card;
use crate::app::common::seating_card;
use crate::app::io::{Io, WatchDescriptor};
use crate::app::keys::Keys;
use crate::app::request::{ExportRequest, SeedRequest};
use mr_codec::card::Card;
use mr_codec::eval::Tip;
use mr_codec::export::{self as ex, EntryRef, EntrySeed, Next, Target};
use mr_codec::header::{AccountSeed, BundleEntry, ChildLength, OwnMark, letter_char};
use mr_codec::plates::{self, SeatVerb};
use mr_codec::seating::{
    self, ChildDecl, Enumerated, Filler, Seating, SeatingCard, SeatingInputs, SeedSeat,
};
use mr_codec::seeds::{Seed, SeedSet};
use mr_codec::tip::{TipMode, fmt_int};
use mr_codec::tree::AbsKind;
use mr_codec::{Network, guard, kits, render};

/// `--child <n>=<letter>/<len>/<i>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChildArg {
    /// The given seed's input position.
    pub n: usize,
    /// The parent's letter.
    pub parent: u8,
    /// The child's length.
    pub length: ChildLength,
    /// The child's index.
    pub index: u32,
}

impl ChildArg {
    /// `<len>/<i> of seed <letter>`.
    fn text(&self) -> String {
        format!(
            "child {}/{} of seed {}",
            self.length.words(),
            self.index,
            letter_char(self.parent)
        )
    }
}

/// How a card's epoch range was chosen.
enum Range {
    Default { horizon: u32, source: &'static str },
    Epochs,
    Exhaustive,
    Epochless,
}

/// Item 4's `<given>` for a seed (spec section 18 item 7 (d)).
fn given_clause(given: bool) -> &'static str {
    if given {
        "a passphrase was given"
    } else {
        "no passphrase was given"
    }
}

/// The input positions of the given seeds that were given a passphrase
/// (spec section 18 item 7 (i)), and of those whose passphrase begins or ends
/// with a space, a tab or a byte-order mark (errata E196); both ascending.
struct GivenPassphrases {
    given: Vec<usize>,
    edge: Vec<usize>,
}

fn passphrase_positions(seeds: Option<&SeedSet>) -> GivenPassphrases {
    let positions = |wanted: fn(&Seed) -> bool| {
        let mut v: Vec<usize> = seeds
            .into_iter()
            .flat_map(|s| s.seeds.iter())
            .filter(|s| wanted(s))
            .map(Seed::position)
            .collect();
        v.sort_unstable();
        v
    };
    GivenPassphrases {
        given: positions(Seed::has_passphrase),
        edge: positions(Seed::passphrase_has_edge),
    }
}

/// Whether any shape of `card` has an epoch axis (spec §3 *Shapes*: each
/// shape has its own deltas; §7 `export`: the tip / epoch group is required
/// for a card with an epoch axis).
fn card_has_axis(card: &Card) -> bool {
    (0..card.shape_count()).any(|k| {
        card.shape(k)
            .is_ok_and(|sh| sh.evaluator().axis().has_axis())
    })
}

/// The card's last valid epoch: the largest of its shapes' (spec §5: the
/// largest E_s).
fn card_last_epoch(card: &Card) -> u64 {
    (0..card.shape_count())
        .filter_map(|k| card.shape(k).ok())
        .map(|sh| sh.evaluator().set_last_valid_epoch().unwrap_or(0))
        .max()
        .unwrap_or(0)
}

/// Shape `sev`'s epochs in this run (spec §3 *Shapes*, §7 *Recovery*: the
/// recovery ranges run per shape): the run's `lo … hi` to the shape's own
/// last valid epoch, and in the default scan the shape's own e_hi (on a set
/// with addenda, the set-wide e_hi capped at the shape's last valid epoch).
/// `None` when the run's start lies past the shape's last valid epoch.
fn shape_range(
    range: &Range,
    sev: &mr_codec::eval::Evaluator,
    lo: u64,
    hi: u64,
    tip: Option<Tip>,
) -> Option<(u64, u64)> {
    let slast = sev.set_last_valid_epoch().unwrap_or(0);
    match range {
        Range::Epochless => Some((0, 0)),
        Range::Epochs | Range::Exhaustive => (lo <= slast).then(|| (lo, hi.min(slast))),
        Range::Default { horizon, .. } => Some((
            0,
            guard::e_hi(sev, tip.expect("the tip group was checked"), *horizon),
        )),
    }
}

/// One descriptor of the run.
#[derive(Clone)]
struct Desc {
    /// Its label line (printed before it).
    label: String,
    /// The descriptor.
    desc: String,
    /// The bundle entry (or discovery account) it belongs to.
    entry: Option<EntryRef>,
    /// The change chain (else the receive chain).
    change: bool,
    /// A child discovery account (left out of `--history` unless targeted).
    discovery: bool,
    /// A line printed after the label.
    note: Option<String>,
}

/// One card of the run.
struct CardRun {
    card: Card,
    number: usize,
    digest: String,
    /// Its strings as given (a spend line repeats them canonical).
    strings: Vec<String>,
}

/// One shape of a card, with what the row check refuses in it (spec §5a, §7
/// `export` *Members the row check refuses*; spec PR 44 (2)).
struct ShapeSkips {
    /// Its evaluator, with its set's peers.
    ev: mr_codec::eval::Evaluator,
    /// Its label, on a card of two or more shapes.
    label: Option<String>,
    /// The first epoch from which each slot's members are skipped.
    from: Vec<Option<u64>>,
    /// A bare `sh()` slot's own refusal (spec §5a, PR 52 item 10): its
    /// members are skipped at every epoch, past E_s too, never invalid.
    bare_sh: Vec<bool>,
}

impl ShapeSkips {
    fn of(ev: mr_codec::eval::Evaluator, label: Option<String>) -> ShapeSkips {
        let slots = 0..ev.slot_count();
        ShapeSkips {
            from: slots
                .clone()
                .map(|s| guard::row_check_skip(&ev, s))
                .collect(),
            bare_sh: slots
                .map(|s| guard::bare_sh_slot(&ev, s).is_some())
                .collect(),
            label,
            ev,
        }
    }

    /// Whether the row check refuses member (e, s).
    fn skipped(&self, e: u64, s: usize) -> bool {
        (self.ev.member_valid(e, s) || self.bare_sh[s]) && self.from[s].is_some_and(|f| e >= f)
    }
}

/// One seating to emit.
struct Choice {
    seats: Enumerated,
}

/// A `--child` declaration after its checks.
#[derive(Debug, Clone, Copy)]
struct Declared {
    arg: ChildArg,
    /// The card's Fingerprints TLV, or a merge with a given parent's child,
    /// confirms it.
    confirmed: bool,
}

/// Runs `export`.
pub fn run(
    a: &ExportRequest,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<u8, Failure> {
    let (k, targets) = next_targets(&a.next)?;
    // Review M12 I-3: the heir file's header covers the whole run.
    if a.heir_file.is_some() && !targets.is_empty() {
        return Err(Failure::usage(
            "the heir file covers the whole run: give --heir-file without a --next target",
        ));
    }
    // The heir file's path is checked before anything is printed (review
    // r1-I-1).
    if let Some(p) = a.heir_file.as_deref() {
        io.heir_file_check(p)?;
    }
    // The cards, one engraving once (spec §7: "two cards with the same
    // digest are one engraving, scanned once").
    let mut runs: Vec<CardRun> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let more: Vec<Vec<String>> = a
        .more
        .iter()
        .map(|v| crate::app::common::card_value_strings(v))
        .collect();
    for (i, strings) in std::iter::once(&a.card).chain(more.iter()).enumerate() {
        // With `--card`, a card that cannot be read is named as the other
        // card-level lines name it (review JF6 s55 r1 B M-2).
        let card = read_card(strings, network).map_err(|mut f| {
            if !more.is_empty() {
                f.message = format!("card {}: {}", i + 1, f.message);
            }
            f
        })?;
        // Spec §7 `--network` (§9 Q47, *default*, build review M-4 of the
        // PR 34/35 build): `export`'s descriptors are what a watch-only
        // wallet imports, inactive, to watch, so a path-convention card that
        // fills a seat from its Pubkeys TLV needs `--network` given, exit 8,
        // before any seat is filled.
        mr_codec::network::check_tlv_handout(&card, crate::app::common::network_given()).map_err(
            |e| {
                let mut f = Failure::from(e);
                // Named as a card that cannot be read is (review JF6 s55 r2-A
                // N-2).
                if !more.is_empty() {
                    f.message = format!("card {}: {}", i + 1, f.message);
                }
                f
            },
        )?;
        let digest = card.digest().to_hex();
        if let Some(same) = runs.iter().find(|c| c.digest == digest) {
            notes.push(format!(
                "card {} is card {} (the same digest): scanned once",
                i + 1,
                same.number
            ));
            continue;
        }
        runs.push(CardRun {
            card,
            number: i + 1,
            digest,
            strings: strings.clone(),
        });
    }
    // Spec §5d *`export` on a chain*: the chain is read over the cards run
    // (a card given twice read once); `export` refuses nothing on it.
    let all: Vec<Card> = runs.iter().map(|c| c.card.clone()).collect();
    let ch = mr_codec::chain::Chain::read_all(&all);
    for w in ch.warnings() {
        r.warn(w.to_string());
    }
    if let Some(l) = mr_codec::chain::room_line(&ch, &all) {
        r.first_notes(vec![l]);
    }
    // The `--seat-check` values, each card's by its set id (spec §7,
    // journeys r6 R6-1, review r200 I-1).
    let seat_checks = a.seat_checks.resolve(
        &runs
            .iter()
            .map(|c| (c.card.set_id().to_hex(), c.card.seat_letters.len()))
            .collect::<Vec<_>>(),
        true,
        r,
    )?;
    // Every card fully keyed by its Pubkeys TLV needs no keys (errata E48
    // (b)); a card with a seat it does not key does.
    if crate::app::seat::no_keys(&a.keys, &a.seeds.view())
        && runs
            .iter()
            .any(|c| !crate::app::seat::fully_keyed(&c.card, network))
    {
        return Err(Failure::invalid(
            "export needs the keys: --keys MK1_PLATES or --seeds -",
        ));
    }
    let tip = match (a.height, a.time) {
        (Some(h), Some(t)) => Some(Tip {
            height: i64::from(h),
            time: i64::from(t),
        }),
        _ => None,
    };
    // The tip / epoch group (spec §7): required with an epoch axis.
    if tip.is_none()
        && a.epochs.is_none()
        && !a.exhaustive
        && runs.iter().any(|c| card_has_axis(&c.card))
    {
        return Err(Failure::invalid(
            "this card has an epoch axis: give the tip (--height H --time T: `blocks` and `mediantime` in your node's `bitcoin-cli getblockchaininfo`), --epochs a..b or --exhaustive",
        ));
    }
    // An `--epochs` start past a card's last valid epoch is refused before
    // any line (errata E51 "fix-list Minors and Nits", journey J5 F6;
    // review r1-M-3), every card checked before the first is printed.
    let any_axis = runs.iter().any(|c| card_has_axis(&c.card));
    if let Some((x, y)) = a.epochs {
        // Beside a card with epochs, one without them is scanned at its epoch
        // 0, which the range must hold.
        if let Some(c) = runs
            .iter()
            .find(|c| any_axis && x > 0 && !card_has_axis(&c.card))
        {
            return Err(Failure::invalid(format!(
                "card {} has no epoch axis: its only epoch is 0, so a range over these cards starts at 0: give `--epochs 0..{y}`",
                c.number
            )));
        }
        for c in &runs {
            if !card_has_axis(&c.card) {
                continue;
            }
            let last = card_last_epoch(&c.card);
            if x > last {
                let which = if runs.len() == 1 {
                    "this card".to_owned()
                } else {
                    format!("card {}", c.number)
                };
                return Err(Failure::invalid(format!(
                    "epoch {x} does not exist on {which}: its last valid epoch is {last}"
                )));
            }
        }
    }
    let keys = a.keys.read_for(&runs[0].card, r)?;
    // Spec §7: a seventeenth seed is refused, naming the cap and that
    // `held` covers at most 16 seeds (r10 M3, §9 Q32).
    let base = crate::app::create::seedrun::read_options(
        !a.seeds.seeds.is_empty(),
        &a.passphrase,
        &a.passphrase_flag,
    )?;
    let mut seeds = a.seeds.read_with(r, base, |e| match e {
        mr_codec::Error::SeedCount(n) => Failure::invalid(format!(
            "{} seeds after merging: export takes at most 16 seeds, and a `held` entry covers at most 16 seeds; run export once per group of at most 16, the card's own seeds in one group and the others in further groups",
            fmt_int(n as i128)
        )),
        e => e.into(),
    })?;
    // A `0x00` plate read in the wrong list (errata E53 R3-7): warned, and
    // read in the list a card's fingerprint names.
    let cards: Vec<&Card> = runs.iter().map(|c| &c.card).collect();
    let read_as =
        crate::app::seat::language_fold(&mut seeds, &cards, network, &keys, SeatVerb::Export, r)?;
    let declared = check_children(&a.child, &runs, seeds.as_ref(), network, r)?;
    let seed_total = seeds.as_ref().map_or(0, |s| s.seeds.len());

    // Each member target names one card, and a member on it (review M12
    // m-2); the entry targets narrow the bundle and discovery accounts.
    let digests: Vec<String> = runs.iter().map(|c| c.digest.clone()).collect();
    let mut member_targets: Vec<(usize, u64, usize)> = Vec::new();
    let mut entry_targets: Vec<EntryRef> = Vec::new();
    for t in &targets {
        match t {
            Target::Member {
                prefix,
                epoch,
                slot,
            } => {
                let ci = ex::resolve_prefix(prefix.as_deref(), &digests)?;
                // A target names that member of every shape that has it
                // (spec §3 *Shapes*: `export` scans every shape's members);
                // it is refused only where no shape has it.
                let card = &runs[ci].card;
                let (mut slots, mut last) = (0, 0);
                for k in 0..card.shape_count() {
                    let ev = card.shape(k)?.evaluator();
                    slots = slots.max(ev.slot_count());
                    last = last.max(ev.set_last_valid_epoch().unwrap_or(0));
                }
                let on_a_shape = (0..card.shape_count()).any(|k| {
                    card.shape(k).is_ok_and(|sh| {
                        let ev = sh.evaluator();
                        *slot < ev.slot_count() && *epoch <= ev.set_last_valid_epoch().unwrap_or(0)
                    })
                });
                if !on_a_shape {
                    return Err(Failure::invalid(format!(
                        "member ({epoch}, {slot}) is not on card {}: slots 0 … {}, epochs 0 … {last}",
                        runs[ci].number,
                        slots - 1
                    )));
                }
                member_targets.push((ci, *epoch, *slot));
            }
            Target::Entry(e) => entry_targets.push(*e),
        }
    }
    let narrowed = !targets.is_empty();

    // Spec §5d: the chain lines come first, when some card given is linked.
    if all.iter().any(|c| c.header.link.is_some()) {
        let d = |i: usize| all[i].digest().to_hex();
        for i in ch.live_bases() {
            r.line(mr_codec::chain_text::export_live(
                &d(i),
                &all[i].set_id().to_hex(),
            ));
        }
        for i in (0..all.len()).filter(|&i| ch.is_retired(i)) {
            let by: Vec<String> = ch.live_bases_of(i).into_iter().map(d).collect();
            r.line(mr_codec::chain_text::export_retired(
                &d(i),
                &all[i].set_id().to_hex(),
                &by,
            ));
        }
        for i in (0..all.len()).filter(|&i| all[i].header.is_successor()) {
            if let Some(rep) = mr_codec::chain::report(&all, i) {
                for c in rep.carried {
                    r.line(mr_codec::chain_text::export_carried(
                        c.k,
                        &c.id,
                        &d(i),
                        c.j,
                        &c.holder,
                    ));
                }
            }
        }
    }
    // Errata E165: a card given replaced one that was not given.
    let replaced_missing: Vec<String> = mr_codec::lost::all_replaced_not_given(&all, &ch)
        .into_iter()
        .map(|(i, p)| {
            mr_codec::chain_text::export_replaced_not_given(
                &all[i].digest().to_hex(),
                &bitcoin::hex::DisplayHex::to_lower_hex_string(&p[..]),
            )
        })
        .collect();
    for l in &replaced_missing {
        r.warn(l.clone());
    }
    // The output begins with each card's bundle list as a checklist.
    for c in &runs {
        if let Some(b) = &c.card.header.bundle {
            r.lines(kits::bundle_checklist(b));
        }
    }
    for n in notes {
        r.line(n);
    }

    // The tip check, as a warning only (spec §7). A tip no chain can have
    // dates nothing (review r1-M-1): its heights are printed undated.
    let date_tip = tip.filter(|t| mr_codec::tip::impossible_tip(network, *t).is_none());
    if tip.is_some() && date_tip.is_none() {
        r.warn("heights are printed without dates: this tip is not one a chain can have, so no date is estimated from it");
    }
    if let Some(t) = tip {
        let v = mr_codec::tip::check_tip(network, t, TipMode::WarnOnly)?;
        // `export` rejects `--accept-tip`: its warning does not suggest it
        // (errata E52 R2-45).
        let mut it = mr_codec::tip::without_accept_tip(v.apply(true)?).into_iter();
        if let Some(first) = it.next() {
            r.line(first);
        }
        for l in it {
            r.warn(l);
        }
    }

    // The heir file's header (spec §7 `--heir-file`).
    // The network, in the heir file's head and on stdout (errata E52
    // R2-1): every printed call carries its chain option. The notes on
    // that option (the testnet note, the bitcoin.conf note: review r1 fold
    // I-1) speak of the calls, so stdout prints them only once the run is
    // known to print calls (review r1 fold N-1, below); a refused run
    // writes no heir file.
    let net_line = ex::network_line(network);
    let mut call_notes: Vec<String> = Vec::new();
    if network == Network::Testnet {
        call_notes.push(ex::TESTNET4_NOTE.to_owned());
    }
    call_notes.extend(ex::conf_note_lines(network));
    r.line(net_line.clone());
    let mut net_lines = vec![net_line];
    net_lines.extend(call_notes.iter().cloned());
    let mut head: Vec<String> = vec![
        "mr export heir file: a pre-exported fallback: the scan calls need no `mr` tool, the spend lines run `mr member`".to_owned(),
        match tip {
            Some(t) => format!(
                "tip: height {}, time {}",
                fmt_int(i128::from(t.height)),
                t.time
            ),
            None => "tip: not given".to_owned(),
        },
    ];
    head.splice(1..1, net_lines);
    let mut descs: Vec<Desc> = Vec::new();
    // Each emitting card's (and seating's) ready spend line (errata E54
    // R4-1).
    let mut spend: Vec<String> = Vec::new();
    // Each card that emits no member for want of a seat, and why (errata
    // E51, journeys J3 F3, J4 F8, J7 F2/F11).
    let mut unscanned: Vec<(usize, String)> = Vec::new();
    // Whether `--try-seatings` alone would seat every card of `unscanned`.
    let mut flag_seats_them = true;
    // Each card whose range or targets hold no valid member (review r1-M-4),
    // or whose targets emit none, named by their causes (spec PR 44 (2)).
    let mut no_member: Vec<(usize, String)> = Vec::new();
    // The missing-seat lines of a card whose skipped targets no seating
    // fills, printed for their remedy without the missing-seat refusal
    // (spec §7 `export`, review r171 M-2).
    let mut seat_notes: Vec<(usize, String)> = Vec::new();
    // The cards whose run printed the rerun line "these plates are for
    // <network>; rerun with …": their seats' notes drop the rerun tail on
    // stderr, the line's stream, and keep it on stdout and in the heir file
    // (spec §7 `--network`, spec PR 63 (9)(a)).
    let mut rerun_cards: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    // The heads (and descriptor lines) of the `--next` member targets the
    // row check refuses (spec §7 `export` *Members the row check refuses*),
    // printed with the descriptor list, or before a refusal.
    let mut target_lines: Vec<String> = Vec::new();
    // Whether some target the row check refuses is emitted (its receive and
    // change lines print under some seating).
    let mut targets_emitted = false;
    // Whether the run skips a slot's members for the row check (the heir
    // file's privacy line, spec PR 44 (2)).
    let mut row_check_skipped = false;
    // The cards whose valid members are all skipped (spec §7 `export`, PR 48
    // (10)): a range card ("no member in epochs … is scanned") or a card of
    // `--next` targets all skipped; the empty run's head is chosen on them.
    let mut q10_cards: Vec<usize> = Vec::new();
    for (ci, c) in runs.iter().enumerate() {
        let card = &c.card;
        // One set-wide e_hi on a set with addenda (spec §7 *Recovery*; J1 plan Q15).
        let ev_set = mr_codec::chain::set_evaluator(&all, ci, 0)?;
        let ev = &ev_set;
        let d8 = c.digest[..8].to_owned();
        // In a run of several cards each card-level warning and note names
        // its card (spec PR 48 (11): the set-aside plates' tag, §4's
        // warnings, §5a's written-form note), so the same text for two cards
        // prints once per card; a one-card run is untagged.
        let card_tag = if runs.len() > 1 {
            format!("card {} [{d8}]: ", c.number)
        } else {
            String::new()
        };
        // The card's own §4 warnings (a hash fragment, seats sharing an
        // origin path; review r1 M-2) and §7's coin-type warning take the
        // tag too (spec PR 54, build readings of PRs 51 and 52, item 4: its
        // text says "this card's", and the `--network` it advises may suit
        // one card of the run and not another).
        for w in &card.warnings {
            r.warn(format!("{card_tag}{w}"));
        }
        // Spec §4: a recovery verb reads a card that breaks owner policy
        // and warns, with the consequence (spec PR 44 (2): `export` too,
        // whose empty-scan cause line cites this warning).
        for l in guard::policy_warnings(ev, &card.header.table).lines {
            r.warn(format!("{card_tag}{l}"));
        }
        // Each shape's members the row check refuses (errata E117).
        let mut refused: Vec<ShapeSkips> = Vec::with_capacity(card.shape_count());
        for k in 0..card.shape_count() {
            let shape_ev = mr_codec::chain::set_evaluator(&all, ci, k)?;
            if k > 0 {
                let shape = card.shape(k)?;
                for line in guard::policy_warnings(&shape_ev, shape.table()).lines {
                    r.warn(format!(
                        "{card_tag}{}: {}",
                        shape.label(),
                        shape.in_card_seats(&line)
                    ));
                }
            }
            refused.push(ShapeSkips::of(
                shape_ev,
                (card.shape_count() > 1)
                    .then(|| card.shape(k).map(|x| x.label()))
                    .transpose()?,
            ));
        }
        let card_line = format!(
            "card {}: set id {}, card digest {}",
            c.number,
            card.set_id().to_hex(),
            c.digest
        );
        head.push(card_line.clone());
        r.line(card_line);
        let rule_from = r.out.len();
        let no_checks = mr_codec::seatcheck::CardChecks::new();
        let (sc, mut seating) = seat(&all, ci, network, &keys, seeds.as_ref(), &declared, r)?;
        if seating.warnings.iter().any(|w| plates::is_rerun_note(w)) {
            rerun_cards.insert(c.number);
        }
        // The `--seat-check` values (spec §5c, §7 `--seat-check`, journeys
        // r7 R7-2): on the rule's seating, a differing one refuses, by its
        // half, and a matching one ties its seat; with undecided seats they
        // are checked against each candidate seating ([`seatings`]). An
        // untied seat without one is printed, never refused.
        let card_checks = seat_checks.get(ci).cloned().unwrap_or_default();
        let several = !seating.undecided.is_empty() || !seating.candidates.is_empty();
        if !several && !card_checks.is_empty() {
            for w in seating
                .apply_seat_checks(&card_checks, true)
                .map_err(Failure::no)?
            {
                r.warn(w);
            }
        }
        // The rule line and, with bindings, the bound line (review M12 r2
        // n-r2-3): every line `seat` printed.
        let rule_lines: Vec<String> = r.out[rule_from..].to_vec();
        // The range.
        let axis = card_has_axis(card);
        let last = card_last_epoch(card);
        let (range, lo, hi) = if !axis {
            if let Some((x, y)) = a.epochs {
                if (x, y) != (0, 0) {
                    if !any_axis {
                        return Err(Failure::invalid(
                            "this card has no epoch axis: its only epoch is 0; use --epochs 0..0",
                        ));
                    }
                    r.warn(format!(
                        "`--epochs`: card {} has no epoch axis: only its epoch 0 is scanned",
                        c.number
                    ));
                }
            }
            (Range::Epochless, 0, 0)
        } else if let Some((x, y)) = a.epochs {
            // A start past the card's end was refused before any line
            // (below the tip group); an end past it is clamped and said
            // (errata E51 "fix-list Minors and Nits"; journey J5 F6).
            if y > last {
                r.warn(format!(
                    "`--epochs` ends past the card's last valid epoch {last}: the scan stops there"
                ));
            }
            (Range::Epochs, x, y.min(last))
        } else if a.exhaustive {
            (Range::Exhaustive, 0, last)
        } else {
            let t = tip.expect("the tip group was checked");
            let (horizon, source) = match (a.horizon, card.header.horizon) {
                (Some(h), _) => (h, "--horizon"),
                (None, Some(h)) => (u32::from(h), "the card's horizon field"),
                (None, None) => (guard::DEFAULT_HORIZON_YEARS, "the default"),
            };
            let hi = guard::e_hi(ev, t, horizon);
            (Range::Default { horizon, source }, 0, hi)
        };
        let mut shape_ranges: Vec<Option<(u64, u64)>> = Vec::new();
        for k in 0..card.shape_count() {
            let sev = mr_codec::chain::set_evaluator(&all, ci, k)?;
            shape_ranges.push(shape_range(&range, &sev, lo, hi, tip));
        }
        let hi = match range {
            Range::Default { .. } => shape_ranges
                .iter()
                .flatten()
                .map(|x| x.1)
                .max()
                .unwrap_or(0),
            _ => hi,
        };
        let per_shape = axis && card.shape_count() > 1;
        if let Range::Default { horizon, source } = &range {
            let h = format!(
                "horizon: {horizon} year{} ({source})",
                if *horizon == 1 { "" } else { "s" }
            );
            head.push(h.clone());
            r.line(h);
        }
        let clamped = format!("--epochs, clamped to the card's last valid epoch {last}");
        let how = match range {
            Range::Default { .. } => "the default scan: e_hi at this tip and horizon",
            Range::Epochs if a.epochs.is_some_and(|(_, y)| y > last) => clamped.as_str(),
            Range::Epochs => "--epochs",
            Range::Exhaustive => "--exhaustive: every valid epoch",
            Range::Epochless => "this card has no epoch axis",
        };
        let mut line = format!("epochs {lo} … {hi} ({how})");
        if !per_shape {
            if let Some(d) = deadline_span(card.evaluator(), lo, hi, date_tip) {
                line.push_str(&format!("; {d}"));
            }
        }
        head.push(line.clone());
        r.line(line);
        if per_shape {
            for (k, sr) in shape_ranges.iter().enumerate() {
                let shape = card.shape(k)?;
                let sev = shape.evaluator();
                let label = shape.label();
                let l = match (sev.axis().has_axis(), *sr) {
                    (false, Some(_)) => {
                        format!("{label}: epoch 0 only (this shape has no epoch axis)")
                    }
                    (false, None) => {
                        format!(
                            "{label}: not scanned: this shape has no epoch axis, so its only epoch is 0"
                        )
                    }
                    (true, None) => format!(
                        "{label}: not scanned: its last valid epoch is {}",
                        sev.set_last_valid_epoch().unwrap_or(0)
                    ),
                    (true, Some((slo, shi))) => {
                        let mut l = format!("{label}: epochs {slo} … {shi}");
                        if let Some(d) = deadline_span(sev, slo, shi, date_tip) {
                            l.push_str(&format!("; {d}"));
                        }
                        l
                    }
                };
                head.push(l.clone());
                r.line(l);
            }
        }

        // The members: every one of the range, or the targets' on this
        // card (none for an entry-only run).
        let pairs: Vec<(Vec<u64>, Vec<usize>)> = if narrowed {
            member_targets
                .iter()
                .filter(|(t, _, _)| *t == ci)
                .filter(|&&(_, e, s)| {
                    s < ev.slot_count() && e <= ev.set_last_valid_epoch().unwrap_or(0)
                })
                .map(|&(_, e, s)| (vec![e], vec![s]))
                .collect()
        } else {
            shape_ranges[0]
                .map(|(slo, shi)| ((slo..=shi).collect(), (0..ev.slot_count()).collect()))
                .into_iter()
                .collect()
        };
        // Every shape's members (spec §3 *Shapes*: `export` scans every
        // shape's members, and its recovery ranges run per shape): each
        // shape's range is `shape_ranges[k]`.
        let mut shape_pairs: Vec<Vec<(Vec<u64>, Vec<usize>)>> = vec![pairs.clone()];
        for (k, &sr) in shape_ranges.iter().enumerate().skip(1) {
            let sev_set = mr_codec::chain::set_evaluator(&all, ci, k)?;
            let sev = &sev_set;
            let slast = sev.set_last_valid_epoch().unwrap_or(0);
            shape_pairs.push(if narrowed {
                member_targets
                    .iter()
                    .filter(|(t, _, _)| *t == ci)
                    .filter(|&&(_, e, s)| s < sev.slot_count() && e <= slast)
                    .map(|&(_, e, s)| (vec![e], vec![s]))
                    .collect()
            } else {
                sr.map(|(slo, shi)| ((slo..=shi).collect(), (0..sev.slot_count()).collect()))
                    .into_iter()
                    .collect()
            });
        }
        let members: u64 = shape_pairs
            .iter()
            .enumerate()
            .map(|(k, ps)| {
                let sev = card.shape(k).map_or(ev, |x| x.evaluator());
                ps.iter()
                    .map(|(e, s)| count_members(sev, e, s, &member_skips(sev, s)))
                    .sum::<u64>()
            })
            .sum();
        // The `--next` member targets the row check refuses, once each, and
        // those of them whose script md-codec writes (spec PR 44 (2)).
        // Each is (shape, epoch, slot): a target names its member in every
        // shape (errata E117).
        let mut skipped_targets: Vec<(usize, u64, usize)> = Vec::new();
        if narrowed {
            for (k, ps) in shape_pairs.iter().enumerate() {
                for (epochs, slots) in ps {
                    let t = (k, epochs[0], slots[0]);
                    if refused[k].skipped(t.1, t.2) && !skipped_targets.contains(&t) {
                        skipped_targets.push(t);
                    }
                }
            }
        }
        let reasons: Vec<Option<&'static str>> = skipped_targets
            .iter()
            .map(|&(k, e, s)| {
                refused[k]
                    .ev
                    .member(e, s)
                    .ok()
                    .and_then(|m| m.tree().ok().and_then(guard::no_descriptor_reason))
            })
            .collect();
        let writable = reasons.iter().filter(|r| r.is_none()).count() as u64;
        // Seating (spec §5c, §4).
        let pp_positions = passphrase_positions(seeds.as_ref());
        let before = r.out.len();
        let choices = seatings(
            &card_tag,
            &sc,
            &seating,
            if several { &card_checks } else { &no_checks },
            &keys,
            a.try_seatings,
            members,
            members + writable,
            &declared,
            card.shape_count(),
            a.accept_unconfirmed_seeds,
            &pp_positions,
            &ex::spend_next(k, a.history),
            r,
        )?;
        judge_plates(
            &all,
            ci,
            network,
            &sc,
            &seating,
            &choices,
            crate::app::ties::Given {
                keys: &keys.inputs,
                seeds: seeds.as_ref().map(|s| &s.seeds[..]),
                verb: SeatVerb::Export,
            },
            r,
        )?;
        // Review M12 m-6: the heir file carries the card's rule and seat
        // outcome, so a card with no members says why.
        head.extend(rule_lines);
        head.extend(r.out[before..].iter().cloned());
        let emitted_before = descs.len();
        // Spec §5a (spec PR 40 (3), spec PR 41 (1)): each written-form note
        // of this card, once, whatever the number of `--next` targets
        // (review n-3 of the spec PR 40 build).
        for note in card_notes(ev, &pairs) {
            r.note(match note.strip_prefix("note: ") {
                Some(rest) => format!("note: {card_tag}{rest}"),
                None => note,
            });
        }
        // The members the row check refuses, one line per shape and slot
        // (spec §7 `export` *Members the row check refuses*, errata E117), on
        // stdout and stderr; the heir file's ends at "may hold funds", as
        // does the line of a run whose targets are the slot's skipped
        // members (a narrowed run's members are its targets).
        for (sk, ps) in refused.iter().zip(&shape_pairs) {
            let mut rc_epochs: std::collections::BTreeMap<usize, std::collections::BTreeSet<u64>> =
                std::collections::BTreeMap::new();
            for (epochs, slots) in ps {
                for &s in slots {
                    for &e in epochs {
                        if sk.skipped(e, s) {
                            rc_epochs.entry(s).or_default().insert(e);
                        }
                    }
                }
            }
            for (s, es) in rc_epochs {
                let es: Vec<u64> = es.into_iter().collect();
                let cause = guard::row_check_cause(&sk.ev, es[0], s).unwrap_or_default();
                let runs_of = runs_text(&es);
                let shape = sk.label.as_deref();
                let line = ex::row_check_skip_line(s, &d8, shape, &runs_of, &cause, narrowed);
                r.line(line.clone());
                r.warn(line);
                head.push(ex::row_check_skip_line(
                    s, &d8, shape, &runs_of, &cause, true,
                ));
                row_check_skipped = true;
            }
        }
        for (k, ps) in shape_pairs.iter().enumerate() {
            let shape = card.shape(k)?;
            for (epochs, slots) in ps {
                member_descs(
                    &shape,
                    &seating.letters,
                    &d8,
                    &choices,
                    epochs,
                    slots,
                    date_tip,
                    network,
                    r,
                    &mut descs,
                )?;
            }
        }
        // One spend line per seating, and on a card of two or more shapes
        // per shape, the tag naming it (plan D9 (a), RA5-M2).
        let shaped = card.shape_count() > 1;
        let spend_shapes: Vec<Option<usize>> = if shaped {
            (0..card.shape_count()).map(Some).collect()
        } else {
            vec![None]
        };
        if descs.len() > emitted_before {
            let many = choices.len() > 1;
            // Spec §5d *`export` on a chain*: a spend line of a card whose
            // set has an addendum among the cards given ends with `--card
            // <strings>` for every other card of that set given, in run
            // order, so it runs as printed (`member` reads the set's e_hi
            // from them; whole-diff r1 b1 I-2).
            let given: Vec<&mr_codec::card::Card> = runs.iter().map(|x| &x.card).collect();
            let peers = mr_codec::chain::set_peers(&given, ci);
            let next_flag = ex::spend_next(k, a.history);
            let chain_flag = if !peers.is_empty() {
                format!(
                    " {}",
                    mr_codec::chain_text::chain_cards(
                        &peers
                            .iter()
                            .map(|&j| crate::app::common::canonical_card_strings(&runs[j].strings))
                            .collect::<Vec<_>>()
                    )
                )
            } else {
                String::new()
            };
            for (k, choice) in choices.iter().enumerate() {
                if !choice.seats.missing().is_empty() {
                    continue;
                }
                for sk in &spend_shapes {
                    let shape_tag = match sk {
                        Some(j) => format!(", {}", card.shape(*j)?.label()),
                        None => String::new(),
                    };
                    let tag = if many {
                        format!("[card {d8}, seating {}{shape_tag}]", k + 1)
                    } else {
                        format!("[card {d8}{shape_tag}]")
                    };
                    let command = spend_command(
                        &c.strings,
                        &choice.seats,
                        &seating.seed_seats,
                        &keys,
                        &a.seeds,
                        &read_as,
                        network,
                        &card.set_id().to_hex(),
                        &card_checks,
                        *sk,
                        &sc,
                        &pp_positions,
                    ) + &next_flag
                        + &chain_flag;
                    let (used, bound) = stem_inputs(&choice.seats, &seating.seed_seats);
                    let child = choice.seats.seats.iter().flatten().any(|f| {
                        matches!(f.filler, Filler::Child { parent: n, .. }
                        if declared.iter().any(|d| d.arg.n == n))
                    });
                    spend.push(ex::spend_header_with(
                        &tag,
                        &given_seed_notes(&used, seeds.as_ref(), seed_total),
                        command.len(),
                        child,
                        !bound.is_empty(),
                        &passphrase_names(&used, &pp_positions.given, seed_total),
                    ));
                    spend.push(command);
                }
            }
        }
        if members > 0 && descs.len() == emitted_before {
            for l in unscanned_lines(&sc, &seating, &choices, seeds.as_ref(), false) {
                unscanned.push((c.number, l));
            }
            flag_seats_them &= choices.is_empty() && only_undecided(&seating, &keys.inputs);
        }
        // The heads of the targets the row check refuses (spec §7 `export`
        // *Members the row check refuses*): a <reason> head once per target;
        // else per seating, the descriptors' head with the receive and
        // change lines, or the seating's missing seats, while the target is
        // emitted under some seating; its descriptors are filled as
        // `member_descs` fills a member's, its shape's own `@j` at its card
        // seat; a target no seating fills gets one
        // head naming every seat some seating lacks. Each shape's member is
        // a target of its own, its tag naming the shape (errata E117).
        let many = choices.len() > 1;
        let mut card_emitted = 0usize;
        let mut unfilled = false;
        for (&(shape_k, e, s), reason) in skipped_targets.iter().zip(&reasons) {
            let (ev, shape) = (&refused[shape_k].ev, card.shape(shape_k)?);
            let shape_tag = refused[shape_k]
                .label
                .as_ref()
                .map_or(String::new(), |l| format!(", {l}"));
            let one_tag = format!("[card {d8}{shape_tag}]");
            let cause = guard::row_check_cause(ev, e, s).unwrap_or_default();
            if let Some(reason) = reason {
                target_lines.push(ex::skipped_target_head(
                    e,
                    s,
                    &one_tag,
                    &cause,
                    &ex::TargetHead::Reason(reason),
                ));
                continue;
            }
            let m = ev.member(e, s)?;
            let mut per: Vec<String> = Vec::new();
            let mut emitted = false;
            let mut lacking: std::collections::BTreeSet<u8> = std::collections::BTreeSet::new();
            for (k, choice) in choices.iter().enumerate() {
                let tag = if many {
                    format!("[card {d8}, seating {}{shape_tag}]", k + 1)
                } else {
                    one_tag.clone()
                };
                let missing = choice.seats.missing();
                if !missing.is_empty() {
                    lacking.extend(missing.iter().copied());
                    per.push(ex::skipped_target_head(
                        e,
                        s,
                        &tag,
                        &cause,
                        &ex::TargetHead::Missing(missing),
                    ));
                    continue;
                }
                let filled = choice.seats.filled_shape_descriptor(
                    shape.descriptor(),
                    &seating.letters,
                    &shape.seats(),
                )?;
                match render::render_member(&filled, &m, network) {
                    Ok(rm) => {
                        let [rc, ch] = rm.split_chain();
                        per.push(ex::skipped_target_head(
                            e,
                            s,
                            &tag,
                            &cause,
                            &ex::TargetHead::Descriptors,
                        ));
                        per.push(format!("  receive: {}", ex::h_form(&rc)));
                        per.push(format!("  change: {}", ex::h_form(&ch)));
                        emitted = true;
                    }
                    Err(err) => per.push(format!("skipped: member ({e}, {s}) {tag}: {err}")),
                }
            }
            if emitted {
                target_lines.extend(per);
                card_emitted += 1;
                continue;
            }
            // No seating was enumerated: the undecided seats lack a
            // seating, named as undecided, beside the seats nothing fills
            // (spec PR 48 (9); a build reading).
            let mut undecided: Vec<u8> = Vec::new();
            if choices.is_empty() {
                lacking.extend(seating.missing());
                undecided = seating
                    .undecided
                    .iter()
                    .flat_map(|g| g.seats.iter().copied())
                    .collect::<std::collections::BTreeSet<u8>>()
                    .into_iter()
                    .collect();
            }
            if lacking.is_empty() && undecided.is_empty() {
                target_lines.extend(per);
            } else {
                unfilled = true;
                target_lines.push(ex::skipped_target_head(
                    e,
                    s,
                    &one_tag,
                    &cause,
                    &ex::TargetHead::NoSeating {
                        missing: lacking.into_iter().collect(),
                        undecided,
                    },
                ));
            }
        }
        targets_emitted |= card_emitted > 0;
        // The missing-seat lines of a card whose members are all skipped,
        // for their remedy, without the want-of-seat refusal (spec §7
        // `export`, review r171 M-2, r187 M-4): a seat some seating lacks
        // for a target no seating fills, or, with no seating enumerated, a
        // seat nothing fills (or undecided); none but the set-aside line
        // is no missing seat.
        let seat_lines = |fallback: bool| -> Vec<String> {
            let v = unscanned_lines(&sc, &seating, &choices, seeds.as_ref(), fallback);
            if v.iter().any(|l| !l.starts_with("plates were set aside")) {
                v
            } else {
                Vec::new()
            }
        };
        if members == 0 && card_emitted == 0 && shape_pairs.iter().any(|p| !p.is_empty()) {
            // A card whose targets emit no member, none for want of a seat,
            // some of them skipped, is named by each target's cause (spec
            // §7 `export`, review r169 M-7, r170 M-1, r171 N-4; spec PR 48
            // (10): a written-form cause keeps the card).
            let shape_skips: Vec<Vec<(u64, usize, String)>> = refused
                .iter()
                .map(|x| member_skips(&x.ev, &(0..x.ev.slot_count()).collect::<Vec<_>>()))
                .collect();
            let cause = |k: usize, e: u64, s: usize| -> Option<&'static str> {
                let (ev, skips) = (&refused[k].ev, &shape_skips[k]);
                match ev.slot_refusal(s) {
                    Some(mr_codec::Error::NoSpendingPath { .. }) => {
                        Some("its row leaves no spending path")
                    }
                    Some(_) => Some("its written form fails (an internal error; keep this card)"),
                    None if refused[k].bare_sh[s] => Some(
                        "the row check refuses it (owner policy; no descriptor can be written for it)",
                    ),
                    None if !ev.member_valid(e, s) => Some("invalid"),
                    None if skipped_member(skips, e, s) => {
                        Some("its written form fails (an internal error; keep this card)")
                    }
                    None if refused[k].skipped(e, s) => Some(
                        "the row check refuses it (owner policy; no descriptor can be written for it)",
                    ),
                    None if no_path_slot(ev, s) => Some("its row leaves no spending path"),
                    None => None,
                }
            };
            // Every (shape, epochs, slots) of the run.
            let every = || {
                shape_pairs
                    .iter()
                    .enumerate()
                    .flat_map(|(k, ps)| ps.iter().map(move |(es, ss)| (k, es, ss)))
            };
            let skipped_kind = narrowed
                && every()
                    .any(|(k, es, ss)| !matches!(cause(k, es[0], ss[0]), None | Some("invalid")));
            // A range card whose valid members are all skipped (spec §7
            // `export`, PR 48 (10)): whether some member of the range is
            // skipped, and whether one of them is not a no-path row's (its
            // line then keeps "keep this card"). A slot with its own
            // refusal counts as skipped at each epoch of the range (a build
            // reading: its members are invalid by its refusal).
            let mut range_skips = false;
            let mut range_keep = false;
            if !narrowed {
                for (k, es, ss) in every() {
                    let (ev, skips) = (&refused[k].ev, &shape_skips[k]);
                    for &s in ss {
                        let kind = match ev.slot_refusal(s) {
                            Some(mr_codec::Error::NoSpendingPath { .. }) => Some(false),
                            Some(_) => Some(true),
                            None if refused[k].bare_sh[s] => Some(true),
                            None if no_path_slot(ev, s) => {
                                es.iter().any(|&e| ev.member_valid(e, s)).then_some(false)
                            }
                            None => es
                                .iter()
                                .any(|&e| {
                                    ev.member_valid(e, s)
                                        && (skipped_member(skips, e, s) || refused[k].skipped(e, s))
                                })
                                .then_some(true),
                        };
                        if let Some(keep) = kind {
                            range_skips = true;
                            range_keep |= keep;
                        }
                    }
                }
            }
            if skipped_kind {
                // Each target once, as `skipped_targets` (review pr44 r1 N-5).
                let mut seen: Vec<(usize, u64, usize)> = Vec::new();
                let causes: Vec<String> = every()
                    .filter(|(k, es, ss)| {
                        let t = (*k, es[0], ss[0]);
                        !seen.contains(&t) && {
                            seen.push(t);
                            true
                        }
                    })
                    .filter_map(|(k, es, ss)| {
                        let of = refused[k]
                            .label
                            .as_ref()
                            .map_or(String::new(), |l| format!("of {l} "));
                        cause(k, es[0], ss[0]).map(|c| format!("({}, {}) {of}{c}", es[0], ss[0]))
                    })
                    .collect();
                no_member.push((
                    c.number,
                    format!(
                        "no member the `--next` targets name is emitted: {}",
                        causes.join("; ")
                    ),
                ));
                q10_cards.push(c.number);
                for l in seat_lines(unfilled || choices.is_empty()) {
                    seat_notes.push((c.number, l));
                }
            } else if range_skips {
                let mut l = format!(
                    "no member in epochs {lo} … {hi} is scanned: each valid one is skipped (`mr decode` on the card names each slot's cause)"
                );
                if range_keep {
                    l.push_str("; keep this card: its skipped members may hold funds");
                }
                no_member.push((c.number, l));
                q10_cards.push(c.number);
                for l in seat_lines(true) {
                    seat_notes.push((c.number, l));
                }
            } else {
                no_member.push((
                    c.number,
                    if narrowed {
                        "no member the `--next` targets name is valid".to_owned()
                    } else {
                        format!("no member is valid in epochs {lo} … {hi}")
                    },
                ));
            }
        } else if unfilled && members == 0 {
            // A skipped target no seating fills beside an emitted one: its
            // seats' remedy, without the refusal (review r171 M-2).
            for l in unscanned_lines(&sc, &seating, &choices, seeds.as_ref(), false) {
                seat_notes.push((c.number, l));
            }
        }
    }

    // Bundle-list accounts (spec §3, §7).
    let mut discovery_line: Option<String> = None;
    // Printed once the run is known to scan (review r2-N-4): a refused run
    // does not quote a scan it does not print.
    let mut discovery_print: Option<String> = None;
    if !narrowed || !entry_targets.is_empty() {
        if let Some(set) = &seeds {
            for c in &runs {
                bundle_accounts(c, set, &declared, network, r, &mut descs)?;
            }
            if !a.no_child_discovery {
                // `--history` leaves them out (below): its count line too
                // (review M12 n-6).
                let line = discovery(&runs, set, network, &mut descs)?;
                if !a.history || narrowed {
                    discovery_print = Some(line.clone());
                }
                // The heir file lists the discovery accounts (review M12
                // I-1), so it carries their count line (r2 n-r2-4).
                discovery_line = Some(line);
            }
        }
    }

    // Narrow to the targets: the targeted members (already the only ones)
    // and the named entries.
    if narrowed {
        descs.retain(|d| {
            d.entry.is_none() || entry_targets.iter().any(|e| d.entry.as_ref() == Some(e))
        });
        for e in &entry_targets {
            if !descs.iter().any(|d| d.entry.as_ref() == Some(e)) {
                // An entry the card lists, which only the seeds fail to
                // derive, is not "no entry of the cards" (errata E53 nit;
                // journey J6 N5).
                let on_card = runs.iter().any(|c| {
                    c.card.header.bundle.iter().flatten().any(|b| {
                        matches!(b, BundleEntry::Account { seed, purpose, account }
                            if entry_ref(seed, *purpose, *account) == *e)
                    })
                });
                if on_card {
                    let letter = match e.seed {
                        EntrySeed::Held => None,
                        EntrySeed::Letter(l) | EntrySeed::Child(l, ..) => Some(l),
                    };
                    // A given seed of the entry's letter is named, with
                    // what it lacks (errata E54 R4-26; journey J6 N4).
                    let given = letter.zip(seeds.as_ref()).and_then(|(l, set)| {
                        set.with_letter(l)
                            .first()
                            .map(|sd| (l, sd.position(), sd.has_passphrase()))
                    });
                    let why = match (given, e.seed) {
                        (Some((l, n, pp)), EntrySeed::Child(_, len, i)) => format!(
                            "seed {n} (letter {}) is given, but its child {}/{i} is not this entry's (a wrong seed or a wrong passphrase? check the seed words and its passphrase ({})): give the child's own words with `--seeds` and `--child N={}/{}/{i}`",
                            letter_char(l),
                            len.words(),
                            given_clause(pp),
                            letter_char(l),
                            len.words()
                        ),
                        (Some((l, n, pp)), _) => format!(
                            "seed {n} (letter {}) is given, but it does not derive this entry (a wrong seed or a wrong passphrase? check the seed words and its passphrase ({}))",
                            letter_char(l),
                            given_clause(pp)
                        ),
                        (None, _) => {
                            let who = match letter {
                                None => "the held seed".to_owned(),
                                Some(l) => format!("seed {}", letter_char(l)),
                            };
                            format!(
                                "{who} is not among the given seeds (a seed with a passphrase derives it only with its passphrase: `--passphrase-stdin N`)"
                            )
                        }
                    };
                    return Err(Failure::no(format!(
                        "the bundle entry `{}` is on the given card, but no given seed derives it: {why}",
                        e.text()
                    )));
                }
                return Err(Failure::no(format!(
                    "no bundle entry of the given cards is `{}` for the given seeds",
                    e.text()
                )));
            }
        }
    }

    // The calls. `--history` leaves the discovery accounts out (spec §7,
    // r26 M4) unless a target names one; the heir file's quick calls keep
    // them (review M12 I-1).
    let all_descs = descs.clone();
    if a.history && !narrowed {
        descs.retain(|d| !d.discovery);
    }

    // A run that scans none of a card's members, or nothing at all, is
    // refused, naming each missing seat and what fills it, with no calls,
    // no "finds nothing" footer and no heir file (errata E51). The bundle
    // and discovery accounts are "never used for seating" (spec
    // L10444-10445): they do not stand in for a card's members (review
    // r1-I-2), and an entry `--next` target (L10716-10731) scans one alone.
    // The check reads the descriptors the run scans, after `--history`
    // has left the discovery accounts out (review r1-I-1).
    // A run with no call at all that emits at least one member, all of
    // them targets the row check refuses, is not empty (spec §7 `export`,
    // review r172 M-2, r173 N-1): their lines, no call, and exit 0.
    if unscanned.is_empty() && descs.is_empty() && targets_emitted {
        r.lines(target_lines);
        for (n, l) in seat_notes.iter().chain(&no_member) {
            r.line(format!("card {n}: {l}"));
            // As the refusal path below: the stderr copy only when stdout is
            // redirected (review pr44 r1 N-2).
            if remedy_copy_on_stderr(io.stdout_is_terminal()) {
                r.warn(stderr_copy(&rerun_cards, *n, &format!("card {n}: {l}")));
            }
        }
        r.line("nothing to scan: the members the `--next` targets name are skipped (above)");
        return Ok(crate::app::exit_codes::SUCCESS);
    }
    if !unscanned.is_empty() || descs.is_empty() {
        // The skipped targets' heads print before the refusal (spec §7
        // `export`, review r171 I-1).
        r.lines(target_lines);
        for (n, l) in seat_notes.iter().chain(&unscanned).chain(&no_member) {
            r.line(format!("card {n}: {l}"));
            // Also on stderr when stdout is redirected: such a run shows
            // its refusal's "named above" (errata E52 R2-19); on a terminal
            // both streams are one screen and the lines print once (review
            // r1 N-2).
            if remedy_copy_on_stderr(io.stdout_is_terminal()) {
                r.warn(stderr_copy(&rerun_cards, *n, &format!("card {n}: {l}")));
            }
        }
        let accounts = all_descs.iter().any(|d| d.entry.is_some());
        let mut m = if !unscanned.is_empty() && !all_descs.is_empty() {
            let mut cards: Vec<usize> = unscanned.iter().map(|(n, _)| *n).collect();
            cards.dedup();
            let one = cards.len() == 1;
            let list = cards
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let mut m = format!(
                "nothing to export for card{} {list}: no member of {} derives from the keys and seeds given (each missing seat is named above)",
                if one { "" } else { "s" },
                if one { "it" } else { "them" }
            );
            if runs.len() > 1 {
                m.push_str(&format!(
                    "; give the missing seats, or leave {} out of the run",
                    if one { "that card" } else { "those cards" }
                ));
            }
            if accounts {
                m.push_str("; the bundle and discovery accounts are never used for seating, so they do not stand in for its members: to scan one of them alone, name it with `--next 0:ENTRY` (an entry as the checklist prints it, or a discovery account's `LETTER/LEN/I:P:0`)");
                // A `--next` target is refused beside `--heir-file` (above):
                // the remedy says so (review r2-M-1).
                if a.heir_file.is_some() {
                    m.push_str(", without `--heir-file`, which covers the whole run");
                }
            }
            m
        } else if !q10_cards.is_empty() && unscanned.is_empty() && seat_notes.is_empty() {
            // A card whose valid members are all skipped, no seat of any
            // card missing (spec §7 `export`, PR 48 (10), review r187 M-5,
            // r190 M-2, r191 M-2): the keys and seeds are not blamed.
            "nothing to export: no member of the given cards is scanned (each card's cause is named above)".to_owned()
        } else {
            let mut m = "nothing to export: no descriptor of the given cards, their seatings or bundle entries derives from the keys and seeds given".to_owned();
            // A card's own missing-seat lines count as a seat missing, as a
            // want-of-seat card's do (spec PR 48 (10), review r189 I-1).
            let seat_missing = !unscanned.is_empty() || !seat_notes.is_empty();
            match (!seat_missing, no_member.is_empty()) {
                (false, true) => m.push_str(" (each card's missing seats are named above)"),
                (true, false) => m.push_str(" (each card's cause is named above)"),
                (false, false) => {
                    m.push_str(" (each card's missing seats or cause are named above)")
                }
                (true, true) => {}
            }
            m
        };
        // `--history` left discovery accounts out of the run (review
        // r2-N-2: said in either case, so the refusal of the I-1 run says
        // it too).
        if a.history && !narrowed && all_descs.iter().any(|d| d.discovery) {
            m.push_str("; `--history` leaves the discovery accounts out: to scan one's history, name it with `--next 0:LETTER/LEN/I:P:0`");
            // As the accounts sentence (review r3-N-3).
            if a.heir_file.is_some() {
                m.push_str(", without `--heir-file`, which covers the whole run");
            }
        }
        if a.heir_file.is_some() {
            m.push_str("; no heir file is written (`--heir-file`)");
        }
        // A choice that `--try-seatings` makes is a refusal (exit-code
        // ruling 7); keys and seeds that do not suffice are not.
        if !unscanned.is_empty() && no_member.is_empty() && flag_seats_them {
            return Err(Failure::refused(m));
        }
        return Err(Failure::invalid(m));
    }
    // A card with no valid member beside a run that scans says why, on
    // stdout, as a warning and in the heir file's head (review r2-M-2).
    // A range card here is one whose valid members are all skipped (spec
    // PR 48 (10)): over a full range a card always has a valid member
    // (validity is monotone in e, an `--epochs` start past the card's last
    // valid epoch is refused, and epoch 0 of every deriving slot is valid);
    // its line is at the heir file's head too (review r188 M-5).
    for (n, l) in &no_member {
        let l = format!("card {n}: {l}");
        r.line(l.clone());
        r.warn(l.clone());
        head.push(l);
    }
    for (n, l) in &seat_notes {
        let l = format!("card {n}: {l}");
        r.line(l.clone());
        if remedy_copy_on_stderr(io.stdout_is_terminal()) {
            r.warn(stderr_copy(&rerun_cards, *n, &l));
        }
    }
    // The run prints calls: the notes on their chain option (review r1
    // fold N-1).
    // Spec §5d: AT13, then AT75, before the first call.
    if ch.room() > 0 || all.iter().any(|c| c.header.is_successor()) {
        r.line(mr_codec::chain_text::AT13);
    }
    if all.iter().any(|c| c.header.link.is_some()) {
        r.line(mr_codec::chain_text::AT75);
    }
    r.lines(call_notes);
    if let Some(l) = discovery_print {
        r.line(l);
    }

    io.record_descriptors(
        &descs
            .iter()
            .map(|d| WatchDescriptor {
                label: d.label.clone(),
                descriptor: d.desc.clone(),
                change: d.change,
                discovery: d.discovery,
            })
            .collect::<Vec<_>>(),
    );
    list_descs(&descs, false, r);
    r.lines(target_lines);
    if a.history {
        history_calls(&descs, k, &targets, a.exhaustive, false, network, r)?;
        spend_block(&spend, r);
    } else {
        quick_calls(&descs, k, &targets, false, false, &spend, network, r)?;
    }
    // `--exhaustive` can print hundreds of megabytes: say so before they
    // are written (errata E52 R2-35).
    if let Some(w) = exhaustive_size_warning(a.exhaustive, &r.out, io.stdout_is_terminal()) {
        r.warn(w);
    }
    let marked: Vec<usize> = runs
        .iter()
        .flat_map(|c| {
            c.card
                .header
                .own_wallet
                .iter()
                .flatten()
                .enumerate()
                .filter(|(_, m)| matches!(m, OwnMark::Marked { .. }))
                .map(|(i, _)| i + 1)
                .collect::<Vec<_>>()
        })
        .collect();
    let epochless = runs.iter().any(|c| !card_has_axis(&c.card));
    let epochless_shape = runs.iter().any(|c| {
        card_has_axis(&c.card)
            && (0..c.card.shape_count()).any(|k| {
                c.card
                    .shape(k)
                    .is_ok_and(|sh| !sh.evaluator().axis().has_axis())
            })
    });
    let mut nothing: Vec<String> = Vec::new();
    for c in &runs {
        let last = card_last_epoch(&c.card);
        let hot = seating_card(&c.card, network).hot.is_some();
        // A card any of whose rows the row check refuses never finds
        // nothing, whatever the run's `--epochs` (spec PR 44 (2)).
        // A slot whose written form fails keeps the card too (spec PR 48
        // (10), review r188 I-2).
        // Slot 0 counts as a row for a bare `sh()` slot's own refusal (spec
        // §5a, PR 52 item 10).
        // Every shape counts (errata E117).
        let mut refused = false;
        for k in 0..c.card.shape_count() {
            let shape = c.card.shape(k)?;
            let ev = shape.evaluator();
            refused |= (0..ev.slot_count()).any(|s| guard::row_check_skip(ev, s).is_some())
                || !guard::written_form_notes(ev).is_empty();
        }
        nothing.extend(ex::nothing_found_lines(last, &c.digest, hot, refused));
    }
    if let Some(path) = &a.heir_file {
        // Window 0, with the window rule in place of every `mr` command:
        // the quick scan's main and probe calls over every descriptor and,
        // with `--history`, both history outputs (spec §7 `--heir-file`).
        let mut f = Report::default();
        f.lines(head);
        if let Some(l) = discovery_line {
            f.line(l);
        }
        list_descs(&all_descs, true, &mut f);
        if ch.room() > 0 || all.iter().any(|c| c.header.is_successor()) {
            f.line(mr_codec::chain_text::AT13);
        }
        quick_calls(&all_descs, 0, &[], true, a.history, &spend, network, &mut f)?;
        if a.history {
            history_calls(&descs, 0, &[], a.exhaustive, true, network, &mut f)?;
        }
        // `export`'s `--history` advice, and where this file's reader finds
        // what `--history` gives (errata E114; review heir-window s1 I1, I2).
        f.line(ex::HEIR_FILE_LIMITS);
        f.lines(nothing.clone());
        f.line(ex::heir_history_advice(
            a.history,
            epochless,
            epochless_shape,
            &marked,
        ));
        f.line(ex::window_rule(a.history));
        // The file's reader may not have this run's output (errata E165).
        f.lines(replaced_missing.clone());
        let mut text = f.out.join("\n");
        text.push('\n');
        // The file is named by its flag: a path is no public value (errata
        // E47).
        // Private to its owner (0600 on unix, as `md … --out` writes), and a
        // file already there is replaced and said so (errata E51 "fix-list
        // Minors and Nits"; journey J1 #11): the file holds every address.
        // A regular file is made private and replaced; a FIFO or device is
        // written through untouched (review r1-I-1).
        let replaced = io.heir_file_write(path, text.as_bytes())?;
        r.line(if replaced {
            "heir file written (the `--heir-file` path, replacing the file that was there)"
        } else {
            "heir file written (the `--heir-file` path)"
        });
        r.warn(ex::privacy(row_check_skipped));
    }
    // A `--history` run has run it already (journey r4 J7 N-2).
    if !a.history {
        r.line(ex::history_advice(epochless, epochless_shape, &marked));
    }
    r.lines(nothing);
    // Errata E165: said again where the reader of an empty scan looks last.
    r.lines(replaced_missing);
    Ok(crate::app::exit_codes::SUCCESS)
}

/// Whether a missing-seat line is also a warning on stderr: when stdout is
/// not a terminal (errata E52 R2-19 and review r1 N-2).
fn remedy_copy_on_stderr(stdout_is_terminal: bool) -> bool {
    !stdout_is_terminal
}

#[cfg(test)]
mod remedy_tests {
    #[test]
    fn jf2_n2_remedy_lines_once_on_terminal() {
        // A terminal shows stdout and stderr together: one copy. A
        // redirected stdout leaves the stderr copy the only one seen.
        assert!(!super::remedy_copy_on_stderr(true));
        assert!(super::remedy_copy_on_stderr(false));
    }
}

/// Why a card emits no member (errata E51): each seat missing from every
/// seating, with its letter, the fingerprint the card declares, its origin
/// path and the flags that fill it (the hot seat also by its parent or
/// `--child`); undecided seats; and plates set aside.
fn unscanned_lines(
    sc: &SeatingCard,
    seating: &Seating,
    choices: &[Choice],
    seeds: Option<&SeedSet>,
    fallback: bool,
) -> Vec<String> {
    let mut v = Vec::new();
    let mut missing: std::collections::BTreeSet<u8> =
        choices.iter().flat_map(|c| c.seats.missing()).collect();
    // With no seating enumerated (a card no member of which is emitted), the
    // seats nothing fills (spec PR 48 (10)).
    if fallback && choices.is_empty() {
        missing.extend(seating.missing());
    }
    let paths = sc.paths().ok();
    for i in missing {
        let letter = sc.letters[usize::from(i)];
        let l = letter_char(letter);
        let mut what = format!("letter {l}");
        if let Some(fp) = sc.fingerprint(i) {
            what.push_str(&format!(", fingerprint {fp}"));
        }
        if let Some(p) = paths.as_ref().and_then(|p| p.get(usize::from(i))) {
            what.push_str(&format!(", origin {}", m_path(p)));
        }
        let mut line = format!(
            "seat @{i} ({what}) is missing: give its mk1 plate with `--keys`, or seed {l} with `--seeds`; {}",
            mr_codec::error::kit_copy_text(i)
        );
        if let Some(h) = sc.hot.filter(|h| h.child_letter == letter) {
            let p = letter_char(h.parent);
            let (len, idx) = (h.length.words(), h.index);
            // A seed of the parent's letter was given and did not seat the
            // hot child: giving it again does not help (errata E52 R2-18).
            let parent_given = seeds.and_then(|s| {
                let parents = s.with_letter(h.parent);
                (!parents.is_empty()).then(|| parents.iter().any(|sd| sd.has_passphrase()))
            });
            if let Some(pp) = parent_given {
                line.push_str(&format!(
                    "; it is the hot child {len}/{idx} of seed {p}: seed {p} was given, but its child is not this seat's (a wrong seed or a wrong passphrase? check the seed words and its passphrase ({})): give the child's own words with `--seeds` and `--child N={p}/{len}/{idx}`",
                    given_clause(pp)
                ));
            } else {
                line.push_str(&format!(
                    "; it is the hot child {len}/{idx} of seed {p}: give seed {p} with `--seeds`, or the child's own words with `--seeds` and `--child N={p}/{len}/{idx}`"
                ));
            }
        }
        // The keys of another round of this seat that were set aside, named
        // here too: this line is on stdout and in the heir file, which the
        // warning on stderr does not reach (errata E55 R5-10; journey J7
        // M-4). Selected by the seat each note names, not by its text: the
        // other network's note reads "this seat's path" (journeys r7 R7-15).
        for (note, _) in seating
            .earlier_notes
            .iter()
            .zip(&seating.earlier_note_seats)
            .filter(|(_, s)| usize::from(**s) == usize::from(i))
        {
            line.push_str("; ");
            line.push_str(note);
        }
        v.push(line);
    }
    if choices.is_empty() {
        let undecided: std::collections::BTreeSet<u8> = seating
            .undecided
            .iter()
            .flat_map(|g| g.seats.iter().copied())
            .collect();
        if !undecided.is_empty() {
            let u: Vec<u8> = undecided.into_iter().collect();
            v.push(format!(
                "{} undecided: rerun with `--try-seatings`, or bind each with `@i=`",
                crate::app::seat::seats_are(&u)
            ));
        }
    }
    if !seating.set_aside.is_empty() {
        v.push(
            "plates were set aside (above): a plate of another card, account or network (check `--network`), or of an earlier or later set of this card's seats, fills no seat"
                .to_owned(),
        );
    }
    v
}

/// Whether every seat is filled, or undecided with keys enough at its origin
/// path: `--try-seatings` then finds whole seatings of the keys and seeds
/// given.
fn only_undecided(seating: &Seating, keys: &[plates::KeyInput]) -> bool {
    let enough = |g: &plates::OriginGroup| g.keys.len() >= g.seats.len();
    !seating.undecided.is_empty()
        && seating.missing().is_empty()
        && seating.undecided.iter().all(|g| {
            enough(g)
                || seating
                    .group_seeds
                    .iter()
                    .filter_map(|s| s.rest(g, keys))
                    .any(|(_, left)| enough(&left))
        })
}

/// A path written from the master, `m/…`.
fn m_path(p: &bitcoin::bip32::DerivationPath) -> String {
    let s = p.to_string();
    if s.starts_with('m') {
        s
    } else {
        format!("m/{s}")
    }
}

/// The members of `slots` whose written form fails its assertion by the
/// row check of that member (spec §5a: `export` "skips that member, which
/// has no script it may write, and derives the others, and the recovery
/// verbs name it"; review m-3 of the spec PR 40 build): (epoch, slot, recovery's
/// note). A failure found once per slot is the slot's refusal instead,
/// which skips the slot ([`mr_codec::eval::Evaluator::slot_refusal`]).
pub(crate) fn member_skips(
    ev: &mr_codec::eval::Evaluator,
    slots: &[usize],
) -> Vec<(u64, usize, String)> {
    #[allow(unused_mut)]
    let mut skips: Vec<(u64, usize, String)> = slots
        .iter()
        .filter_map(|&s| guard::written_form_member(ev, s).map(|(e, note)| (e, s, note)))
        .collect();
    // The stand-in for a lowering that fails at one member only (no real
    // lowering reaches it: the written form has the checked form's lock
    // kinds, spec §5a "the written form is never larger"): the members a
    // test names are skipped as that finding skips them.
    #[cfg(any(test, debug_assertions))]
    TEST_MEMBER_SKIPS.with(|t| {
        skips.extend(
            t.borrow()
                .iter()
                .filter(|(_, s, _)| slots.contains(s))
                .cloned(),
        )
    });
    skips
}

// `cfg(test)` only: member-level written-form findings `member_skips` adds
// to the card's own, per thread.
#[cfg(any(test, debug_assertions))]
thread_local! {
    pub static TEST_MEMBER_SKIPS: std::cell::RefCell<Vec<(u64, usize, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Whether slot s's row leaves no spending path while the slot has no
/// refusal of its own (spec PR 48 (10)): a key-path-only `tr()` whose
/// internal key is unspendable. The row's ops remove the same leaves at
/// every epoch, so it is read at epoch 0, valid in every deriving slot (a
/// build reading).
pub(crate) fn no_path_slot(ev: &mr_codec::eval::Evaluator, s: usize) -> bool {
    guard::no_path_member(ev, 0, s)
}

/// Whether member (e, s) is one of `skips` ([`member_skips`]).
fn skipped_member(skips: &[(u64, usize, String)], e: u64, s: usize) -> bool {
    skips.iter().any(|(se, ss, _)| *se == e && *ss == s)
}

/// The valid members among `epochs` × `slots`, less a slot with no
/// members ([`mr_codec::eval::Evaluator::slot_refusal`]), the members in
/// `skips` ([`member_skips`]) and the members the row check refuses
/// ([`guard::row_check_skip`], spec PR 44 (2)), and the members of a row
/// with no spending path that is not the slot's refusal (a key-path-only
/// `tr()` whose internal key is unspendable, [`guard::no_path_member`],
/// spec PR 48 (10)): the members a run scans.
pub fn count_members(
    ev: &mr_codec::eval::Evaluator,
    epochs: &[u64],
    slots: &[usize],
    skips: &[(u64, usize, String)],
) -> u64 {
    let mut n = 0u64;
    for &s in slots {
        if ev.slot_refusal(s).is_some() || no_path_slot(ev, s) {
            continue;
        }
        let rc = guard::row_check_skip(ev, s);
        n += epochs
            .iter()
            .filter(|&&e| {
                ev.member_valid(e, s) && !skipped_member(skips, e, s) && rc.is_none_or(|f| e < f)
            })
            .count() as u64;
    }
    n
}

/// The stdout lines naming the skipped members of `epochs` × `slots`, per
/// slot: a slot with no members by its slot, "skipped: slot S: no members
/// (WHY)" (a written form that fails once per slot named by its slot, spec
/// PR 41 (1)); a member in `skips` by its epoch, "skipped: member (E, S):
/// WHY" (review m-3 of the spec PR 40 build); the invalid members by their
/// epochs.
pub fn skipped_lines(
    ev: &mr_codec::eval::Evaluator,
    epochs: &[u64],
    slots: &[usize],
    skips: &[(u64, usize, String)],
) -> Vec<String> {
    let mut v = Vec::new();
    for &s in slots {
        if let Some(e) = ev.slot_refusal(s) {
            v.push(format!("skipped: slot {s}: no members ({e})"));
            continue;
        }
        // A bare `sh()` slot's own refusal (spec §5a, PR 52 item 10): its
        // members, past E_s too, are named by the caller's "skipped:" line
        // for the row check, never as invalid.
        if guard::bare_sh_slot(ev, s).is_some() {
            continue;
        }
        for (e, _, note) in skips
            .iter()
            .filter(|(e, ss, _)| *ss == s && epochs.contains(e))
        {
            let why = note.strip_prefix("note: ").unwrap_or(note);
            v.push(format!("skipped: member ({e}, {s}): {why}"));
        }
        let bad: Vec<u64> = epochs
            .iter()
            .copied()
            .filter(|&e| !ev.member_valid(e, s))
            .collect();
        if !bad.is_empty() {
            v.push(format!(
                "skipped: slot {s} at epochs {} (invalid members)",
                runs_text(&bad)
            ));
        }
    }
    v
}

/// The written-form notes of a card's slots among `pairs`, each slot once,
/// in slot order ([`guard::written_form_note`]: "note: " in place of "mr:
/// ", the slot named when the check runs once per slot).
fn card_notes(ev: &mr_codec::eval::Evaluator, pairs: &[(Vec<u64>, Vec<usize>)]) -> Vec<String> {
    let slots: std::collections::BTreeSet<usize> =
        pairs.iter().flat_map(|(_, s)| s.iter().copied()).collect();
    slots
        .into_iter()
        .filter_map(|s| guard::written_form_note(ev, s))
        .collect()
}

/// `--child`'s checks (spec §7 `export`, r23 M7, r24 M6, r25 N5): each
/// declaration names a given seed and a child entry of a given card; the
/// seed must have the entry's child letter and, where the card's
/// Fingerprints TLV keys a seat of that letter, its fingerprint.
fn check_children(
    decls: &[ChildArg],
    runs: &[CardRun],
    seeds: Option<&SeedSet>,
    network: Network,
    r: &mut Report,
) -> Result<Vec<Declared>, Failure> {
    if decls.is_empty() {
        return Ok(Vec::new());
    }
    let Some(set) = seeds else {
        return Err(Failure::usage(
            "--child names a given seed: it needs --seeds",
        ));
    };
    let given = set
        .seeds
        .iter()
        .flat_map(|s| s.positions().iter().copied())
        .max()
        .unwrap_or(0);
    let mut out = Vec::new();
    for d in decls {
        let n = d.n;
        let Some(seed) = set.seeds.iter().find(|s| s.positions().contains(&n)) else {
            return Err(Failure::invalid(format!(
                "`--child {n}=…`: there is no seed {n} ({} given)",
                fmt_int(given as i128)
            )));
        };
        // The entry, on some card.
        let mut child_letter = None;
        for c in runs {
            for e in c.card.header.bundle.iter().flatten() {
                if let BundleEntry::Account {
                    seed:
                        AccountSeed::Letter {
                            letter,
                            child: Some(ch),
                        },
                    ..
                } = e
                {
                    if *letter == d.parent
                        && ch.length == d.length
                        && u32::from(ch.index) == d.index
                    {
                        child_letter = Some(ch.child_letter);
                    }
                }
            }
        }
        let Some(k) = child_letter else {
            return Err(Failure::invalid(format!(
                "no card's bundle list names {}",
                d.text()
            )));
        };
        let (l, x) = (letter_char(d.parent), letter_char(seed.letter()));
        if seed.letter() == d.parent {
            return Err(Failure::no(format!(
                "seed {n} has letter {l}, the parent's, which a child never has: seed {n} is not {}",
                d.text()
            )));
        }
        // Spec §7 `export` (journeys r6 R6-10): both refusals say how the
        // child is re-derived.
        let rederive = format!(
            "(a child derived without the parent's passphrase, or with a wrong one, is another seed: re-derive child {}/{} from seed {l} with its passphrase, if it has one, at m/83696968'/39'/0'/{}'/{}')",
            d.length.words(),
            d.index,
            d.length.words(),
            d.index
        );
        if seed.letter() != k {
            return Err(Failure::no(format!(
                "seed {n} has letter {x}, but {} has letter {} on this card: seed {n} is not that child {rederive}",
                d.text(),
                letter_char(k)
            )));
        }
        let mut confirmed = false;
        for c in runs {
            let sc = crate::app::common::seating_card(&c.card, network);
            let Some(h) = sc.hot else { continue };
            if (h.parent, h.length, h.index) != (d.parent, d.length, d.index) {
                continue;
            }
            if !sc.has_fingerprints() {
                continue;
            }
            for (i, &sl) in sc.letters.iter().enumerate() {
                if sl != k {
                    continue;
                }
                match sc.fingerprint(i as u8) {
                    Some(fp) if fp == seed.master_fingerprint() => confirmed = true,
                    Some(_) => {
                        return Err(Failure::no(format!(
                            "seed {n} is not the hot child of set {} {rederive}",
                            c.card.set_id().to_hex()
                        )));
                    }
                    None => {}
                }
            }
        }
        // A given parent-letter seed whose child is not seed n.
        for p in set.with_letter(d.parent) {
            let kid = p.bip85_child(d.length, d.index)?;
            let m = p.position();
            if kid.same_seed(seed) {
                confirmed = true;
            } else if kid.letter() == k {
                r.warn(format!(
                    "seed {m} has letter {l} but its child {}/{} is not seed {n}: seed {n} is used, as you declared; if seed {m} is the parent, drop `--child`",
                    d.length.words(),
                    d.index
                ));
            } else {
                r.warn(format!(
                    "seed {m} has letter {l} but its child {}/{} has letter {}, not {}: seed {m} is not this card's parent, or its passphrase is wrong (a BIP-85 child depends on its parent's passphrase)",
                    d.length.words(),
                    d.index,
                    letter_char(kid.letter()),
                    letter_char(k)
                ));
            }
        }
        if !confirmed {
            r.line(format!(
                "seed {n} taken as {} on your word: check the plate's label",
                d.text()
            ));
        }
        out.push(Declared { arg: *d, confirmed });
    }
    Ok(out)
}

/// `--next` may be repeated with one k (spec §7): the run's window and its
/// targets, whose descriptors the run emits together (review M12 I-4).
fn next_targets(v: &[Next]) -> Result<(u64, Vec<Target>), Failure> {
    let Some(first) = v.first() else {
        return Ok((0, Vec::new()));
    };
    // One text for both (E46; review M12 r2 m-r2-2).
    if v.iter().any(|n| n.k != first.k) || (v.len() > 1 && v.iter().any(|n| n.target.is_none())) {
        return Err(Failure::usage(
            "--next may be repeated only with one k, each value naming a target",
        ));
    }
    let mut targets: Vec<Target> = Vec::new();
    for t in v.iter().filter_map(|n| n.target.clone()) {
        if !targets.contains(&t) {
            targets.push(t);
        }
    }
    Ok((first.k, targets))
}

/// The deadlines of epochs `lo` and `hi`, per kind with a deadline function.
fn deadline_span(
    ev: &mr_codec::eval::Evaluator,
    lo: u64,
    hi: u64,
    tip: Option<Tip>,
) -> Option<String> {
    let mut parts = Vec::new();
    for k in [AbsKind::Height, AbsKind::Time] {
        let (Some(a), Some(b)) = (ev.deadline(k, lo), ev.deadline(k, hi)) else {
            continue;
        };
        let at = |v: i64| match k {
            AbsKind::Height => {
                let n = fmt_int(i128::from(v));
                match tip {
                    Some(t) => format!("height {n} ({})", mr_codec::tip::height_when(v, t, false)),
                    None => format!("height {n}"),
                }
            }
            AbsKind::Time => mr_codec::tip::format_date(v),
        };
        parts.push(format!("deadlines from {} to {}", at(a), at(b)));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// A seat's filler as the binding list names it. A child `--child`
/// declares is a given seed itself (the library's `Filler::Child` then
/// carries the declared seed's position, not a parent's): "seed n".
fn filler_text(f: Filler, keys: &Keys, declared: &[Declared]) -> String {
    match f {
        Filler::Child { parent: n, .. } if declared.iter().any(|d| d.arg.n == n) => {
            format!("seed {n}")
        }
        f => crate::app::seat::filler_text(f, &keys.inputs),
    }
}

/// The `@i=` binding list of a seating: "@0=seed 1, @1=plate 2".
fn binding_list(s: &Seating, keys: &Keys, declared: &[Declared]) -> String {
    (0..s.seats.len())
        .map(|i| {
            let what = match &s.seats[i] {
                Some(f) => filler_text(f.filler, keys, declared),
                None if s.candidates.contains_key(&(i as u8))
                    || s.undecided.iter().any(|g| g.seats.contains(&(i as u8))) =>
                {
                    "undecided".to_owned()
                }
                None => "missing".to_owned(),
            };
            format!("@{i}={what}")
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Seats one card for `export`, prints the rule's binding list and, with
/// `@i=` bindings, the bound list beside it (spec §4: bindings "that may
/// differ from" the rule).
fn seat(
    cards: &[Card],
    ci: usize,
    network: Network,
    keys: &Keys,
    seeds: Option<&SeedSet>,
    declared: &[Declared],
    r: &mut Report,
) -> Result<(SeatingCard, Seating), Failure> {
    let sc = crate::app::common::chain_seating_card(cards, ci, network);
    let mut inputs = SeatingInputs::new(SeatVerb::Export);
    inputs.seeds = seeds;
    inputs.keys = &keys.inputs;
    if let Some(h) = sc.hot {
        inputs.child = declared
            .iter()
            .find(|d| {
                d.arg.parent == h.parent && d.arg.length == h.length && d.arg.index == h.index
            })
            .map(|d| ChildDecl { seed: d.arg.n });
    }
    let mut seating = match seating::seat_reporting(&sc, &inputs) {
        Ok(x) => x,
        Err(f) => {
            // The seating's warnings before its refusal (errata E50), the
            // seats' notes without the rerun tail beside the rerun line (spec
            // PR 63 (9)(a)).
            let rerun = f.warnings.iter().any(|w| plates::is_rerun_note(w));
            for w in f.warnings {
                r.warn(if rerun && !plates::is_rerun_note(&w) {
                    plates::without_rerun(&w)
                } else {
                    w
                });
            }
            return Err(f.error.into());
        }
    };
    r.line(format!("rule: {}", binding_list(&seating, keys, declared)));
    if !keys.bindings.is_empty() {
        for w in seating.apply_bindings(&sc, &keys.bindings, &keys.inputs)? {
            r.warn(w);
        }
        r.line(format!("bound: {}", binding_list(&seating, keys, declared)));
    }
    Ok((sc, seating))
}

/// What the key plates say of the wallet they name ([`mr_codec::ties`]) for
/// the shapes of card `ci`, the other cards' shapes counting for the
/// verdict: a warning at most, but for an addendum whose plates were made
/// for its parent card. With several seatings each one's line follows its
/// number, and the warning that no plate names the wallet comes only when
/// it holds in every seating.
#[allow(clippy::too_many_arguments)]
fn judge_plates(
    cards: &[Card],
    ci: usize,
    network: Network,
    sc: &SeatingCard,
    seating: &Seating,
    choices: &[Choice],
    given: crate::app::ties::Given,
    r: &mut Report,
) -> Result<(), Failure> {
    let undecided = !seating.undecided.is_empty() || !seating.candidates.is_empty();
    let fills: Vec<&[Option<mr_codec::seating::SeatFill>]> = if !choices.is_empty() {
        choices.iter().map(|c| &c.seats.seats[..]).collect()
    } else if undecided {
        // No seating is taken, so there is no wallet to name.
        return Ok(());
    } else {
        vec![&seating.seats[..]]
    };
    let mut said = Vec::with_capacity(fills.len());
    for f in &fills {
        let first = crate::app::ties::held(sc, f)?;
        let Some(j) = crate::app::ties::judged(cards, ci, network, &first, given)? else {
            return Ok(());
        };
        let names = j
            .shapes
            .iter()
            .zip(j.judge())
            .any(|(s, v)| s.card == ci && matches!(v, mr_codec::ties::Verdict::Right(_)));
        said.push((
            j.report(SeatVerb::Export, &|c| c == ci, false, false),
            names,
        ));
    }
    if said.iter().all(|(s, _)| s.refusal.is_some()) {
        if let Some(e) = said.swap_remove(0).0.refusal {
            return Err(e.into());
        }
    }
    let many = said.len() > 1;
    let named = said.iter().any(|(_, names)| *names);
    let mut seen = std::collections::BTreeSet::new();
    for (k, (s, names)) in said.into_iter().enumerate() {
        // A seating that no plate names, beside one that a plate names, is
        // only a wrong try.
        if many && named && !names {
            continue;
        }
        for n in s.notes {
            r.note(n);
        }
        for w in s.warnings {
            r.warn(w);
        }
        for l in s.lines {
            if many && names {
                r.line(format!("seating {}: {l}", k + 1));
            } else if seen.insert(l.clone()) {
                r.line(l);
            }
        }
    }
    Ok(())
}

/// A stdout line's stderr copy (errata E52 R2-19): on a card whose run
/// printed the rerun line, without the seats' rerun tail (spec §7
/// `--network`, spec PR 63 (9)(a)), which stdout keeps.
fn stderr_copy(rerun_cards: &std::collections::BTreeSet<usize>, n: usize, l: &str) -> String {
    if rerun_cards.contains(&n) {
        plates::without_rerun(l)
    } else {
        l.to_owned()
    }
}

/// The seat report, then every seating to emit (spec §7, §5c): the count,
/// with its descriptors and scan time, checked against K! before any
/// seating is enumerated; without `--try-seatings` a card with undecided
/// plates emits nothing and says so.
#[allow(clippy::too_many_arguments)]
fn seatings(
    card_tag: &str,
    sc: &SeatingCard,
    seating: &Seating,
    checks: &mr_codec::seatcheck::CardChecks,
    keys: &Keys,
    try_k: Option<u32>,
    members: u64,
    emitted: u64,
    declared: &[Declared],
    shapes: usize,
    accept_unconfirmed: bool,
    with_passphrase: &GivenPassphrases,
    next: &str,
    r: &mut Report,
) -> Result<Vec<Choice>, Failure> {
    let plates_too = try_k.is_some();
    let undecided: Vec<u8> = seating
        .undecided
        .iter()
        .flat_map(|g| g.seats.iter().copied())
        .collect::<std::collections::BTreeSet<u8>>()
        .into_iter()
        .collect();
    let k = try_k.unwrap_or(plates::DEFAULT_K);
    let count = seating.count_with(plates_too);
    // The seatings the run enumerates, with the `--seat-check` values
    // applied, are known before the first line is printed: a seat a value
    // confirms (spec §18 item 6) prints as confirmed.
    let pre = (plates::check_bound(count, k).is_ok() && (plates_too || undecided.is_empty()))
        .then(|| filter_seatings(sc, seating, checks, keys, plates_too, count));
    let filtered = pre.as_ref().and_then(|p| p.as_ref().ok());
    let (cand_confirmed, unconfirmed) = unconfirmed_seats(sc, seating, filtered, checks);
    let confirmed_set: std::collections::BTreeSet<u8> = cand_confirmed.keys().copied().collect();
    // The seats' notes beside the rerun line drop their rerun tail (spec
    // PR 63 (9)(a)).
    let rerun = seating.warnings.iter().any(|w| plates::is_rerun_note(w));
    for w in &seating.warnings {
        // A candidate's warning is not printed for a seat a value confirms.
        if confirmed_set
            .iter()
            .any(|s| w.starts_with(&format!("seat @{s}, letter ")) && w.contains(" there as "))
        {
            continue;
        }
        r.warn(if rerun && !plates::is_rerun_note(w) {
            plates::without_rerun(w)
        } else {
            w.clone()
        });
    }
    // A run of several cards names the card of each set-aside key (errata
    // E55 nits; journey J1 N-8).
    for l in &seating.set_aside {
        r.warn(format!("{card_tag}{l}"));
    }
    // Seats a seed fills, or a `00000000` seat seeds are tried at, that
    // nothing confirms (spec §18 item 6).
    if !unconfirmed.is_empty() {
        if !accept_unconfirmed {
            // The seats nothing fills too, so one run names all that is owed.
            for i in seating.missing() {
                r.warn(format!(
                    "{card_tag}seat @{i} has no key yet: give its mk1 plate or its seed too"
                ));
            }
            return Err(mr_codec::Error::ExportSeatsUnconfirmed {
                seats: unconfirmed
                    .iter()
                    .map(|i| format!("@{i}"))
                    .collect::<Vec<_>>()
                    .join(", "),
            }
            .into());
        }
        r.warn(mr_codec::seating::unconfirmed_seeds_warning(
            true,
            sc.network,
            &with_passphrase.given,
            !with_passphrase.edge.is_empty(),
        ));
    }
    r.lines(seating.confirmation_report().into_iter().map(|l| {
        confirmed_set
            .iter()
            .find(|s| l == format!("seat @{s}: undecided"))
            .map_or(l.clone(), |s| {
                format!(
                    "seat @{s}: confirmed by `--seat-check` value {}",
                    cand_confirmed[s]
                )
            })
    }));
    if let Some(l) = seating.no_seat_check_line_but(&confirmed_set) {
        r.note(l);
    }
    // Each undecided plate at an untied-possible seat (review JF6 s50 r1
    // M-2; errata E56), without a seat check: a seating places its key
    // (journeys r7 R7-2).
    r.lines(seating.undecided_plate_lines(sc, &keys.inputs)?);
    // A seed seated as a fingerprint-failing candidate is marked on stdout
    // (and so in the heir file's head), not only on stderr (errata E52, M2
    // review r1 Minor 1).
    r.lines(
        seating
            .candidate_notes
            .iter()
            .filter(|n| {
                !confirmed_set
                    .iter()
                    .any(|s| n.starts_with(&format!("candidate: seat @{s},")))
            })
            .cloned(),
    );
    if !plates_too && !undecided.is_empty() {
        r.line(format!(
            "{} undecided: the plates at their origin path carry nothing that seats them; rerun with `--try-seatings` to export every seating, or bind each with `@i=`; nothing is emitted for this card",
            crate::app::seat::seats_are(&undecided)
        ));
        return Ok(Vec::new());
    }
    // No member of this card is emitted (an entry target): nothing to
    // bound or enumerate (review M12 m-5). `emitted` adds to the scanned
    // `members` the `--next` targets the row check refuses whose script
    // md-codec writes (spec PR 44 (2)); the scan line counts the scanned.
    if emitted == 0 {
        return Ok(Vec::new());
    }
    // The scan of `n` seatings' descriptors: (descriptors, scripts, time).
    let scan = |n: u128| {
        let descs = u128::from(members) * 2 * n;
        let per = u64::try_from(descs).unwrap_or(u64::MAX);
        let scripts = per.saturating_mul(ex::QUICK_WINDOW + ex::PROBE_SPAN);
        let calls = ex::batch_count(per, ex::QUICK_WINDOW) + ex::batch_count(per, ex::PROBE_SPAN);
        (
            descs,
            scripts,
            ex::duration_text(ex::scan_seconds(scripts, calls)),
        )
    };
    if let Err(e) = plates::check_bound(count, k) {
        // A run with no scanned member (targets only) has no scan to time
        // (review pr44 r1 N-4).
        // `TooManySeatings`: a limit `--try-seatings` lifts (8, errata E105).
        if members == 0 {
            return Err(Failure::with_code(e.exit_class(), format!("{e}")));
        }
        let (_, _, time) = scan(count);
        return Err(Failure::with_code(
            e.exit_class(),
            format!("{e}; the scan would take {time} per window"),
        ));
    }
    let (all, count) = match pre {
        Some(p) => {
            let fl = p?;
            for w in fl.warns {
                r.warn(w);
            }
            for n in fl.notes {
                r.note(n);
            }
            (fl.kept, fl.count)
        }
        None => unreachable!("emitted != 0 and the bound held"),
    };
    // Only a seating with every seat filled emits (review M12 r2 m-r2-1).
    let emitting = all.iter().filter(|e| e.missing().is_empty()).count() as u128;
    let (descs, scripts, time) = scan(emitting);
    let silent = if emitting < count {
        let n = count - emitting;
        format!(
            " ({} of the {} seatings {} a seat missing and {} nothing)",
            fmt_int(n as i128),
            fmt_int(count as i128),
            if n == 1 { "leaves" } else { "leave" },
            if n == 1 { "emits" } else { "emit" }
        )
    } else {
        String::new()
    };
    r.line(format!(
        "seatings: {}: {} descriptors{silent}, {} scripts per window, {time}",
        fmt_int(count as i128),
        fmt_int(descs as i128),
        fmt_int(i128::from(scripts))
    ));
    // A single decided seating is not labelled, with `--try-seatings` too
    // (spec §7, *default*, E46).
    let labelled = all.len() > 1 || (plates_too && !undecided.is_empty());
    let n = all.len();
    let mut out = Vec::with_capacity(n);
    for (i, e) in all.into_iter().enumerate() {
        if labelled {
            r.line(format!(
                "seating {} of {n}: {}",
                i + 1,
                seating_label(&e, keys, declared)
            ));
            // A runnable `mr member` line: on a card of two or more shapes
            // one per shape, each carrying its `--shape k` (plan D9 (a)).
            let per_shape: Vec<Option<usize>> = if shapes > 1 {
                (0..shapes).map(Some).collect()
            } else {
                vec![None]
            };
            for sk in per_shape {
                r.line(format!(
                    "  stem: {}{next}",
                    stem(
                        &e,
                        &seating.seed_seats,
                        keys,
                        sc.network,
                        sk,
                        with_passphrase
                    )
                ));
            }
        }
        out.push(Choice { seats: e });
    }
    Ok(out)
}

/// The seatings a run enumerates, with the `--seat-check` values applied, and
/// what that says (printed where the original run printed it).
struct Filtered {
    kept: Vec<Enumerated>,
    count: u128,
    warns: Vec<String>,
    notes: Vec<String>,
}

/// The enumerate and `--seat-check` filter of [`seatings`] (spec §7
/// `--seat-check`, journeys r7 R7-2, review r233 I-3): a seating at which a
/// value differs is dropped, and the run refuses only when none is left.
fn filter_seatings(
    sc: &SeatingCard,
    seating: &Seating,
    checks: &mr_codec::seatcheck::CardChecks,
    keys: &Keys,
    plates_too: bool,
    count: u128,
) -> Result<Filtered, Failure> {
    let mut all = seating.enumerate(sc, &keys.inputs, plates_too)?;
    let mut count = count;
    let mut warns = Vec::new();
    let mut notes = Vec::new();
    // Spec §4 *Bindings*: a seating with one key at two seats is no wallet of
    // the card.
    let clash = all
        .iter()
        .find_map(|e| mr_codec::seating::one_key_at_two_seats(sc, &e.seats));
    if let Some(p) = clash {
        let n_all = all.len();
        all.retain(|e| mr_codec::seating::one_key_at_two_seats(sc, &e.seats).is_none());
        if all.is_empty() {
            return Err(Failure::invalid(mr_codec::seating::one_key_text(p)));
        }
        let d = n_all - all.len();
        notes.push(format!(
            "{d} of {n_all} candidate seatings left out: {} one key at two seats, which no wallet of this card does",
            if d == 1 { "it puts" } else { "they put" }
        ));
        count = all.len() as u128;
    }
    if !checks.is_empty() {
        let n_all = all.len();
        let mut kept = Vec::with_capacity(n_all);
        let mut dropped_by_key: Vec<bool> = Vec::new();
        let mut single = None;
        for e in all {
            let v = mr_codec::seating::value_check(
                &e.seats,
                &sc.set_id,
                checks,
                n_all == 1,
                &sc.chain.unused,
            );
            if v.differs() {
                dropped_by_key.push(!v.key.is_empty());
                single = Some(v);
            } else {
                kept.push(e);
            }
        }
        if kept.is_empty() && n_all > 0 {
            // One candidate: §5c's per-half texts (review r235 N-5, r236
            // M-5); several: one text that names no candidate.
            if n_all == 1 {
                if let Some(v) = single {
                    let lines = if v.key.is_empty() { v.wallet } else { v.key };
                    return Err(Failure::no(lines.join("\n")));
                }
            }
            let tail = if dropped_by_key.iter().all(|&k| k) {
                mr_codec::error::LEAVE_OUT
            } else {
                "; some seating matches every given key half, so a key at another seat may be forged: do not deposit until each holder's full value matches"
            };
            return Err(Failure::no(format!(
                "`--seat-check`: all {n_all} candidate seatings dropped: no seating of the given plates gives these values; they were made for another wallet, or a plate is not this wallet's; compare each seat's value with its holder's{tail}"
            )));
        }
        // A value no kept candidate can check (every one lacks a key)
        // is ignored with the spec's warning, once.
        for w in mr_codec::seating::candidate_warnings(kept.iter().map(|e| &e.seats[..]), checks) {
            warns.push(w);
        }
        let d = n_all - kept.len();
        if d > 0 {
            notes.push(format!(
                "`--seat-check`: {d} of {n_all} candidate seatings dropped: a value differs"
            ));
            count = kept.len() as u128;
        }
        all = kept;
    }
    Ok(Filtered {
        kept: all,
        count,
        warns,
        notes,
    })
}

/// The seats a run's kept seatings fill with a seed (or a seed's child) that
/// nothing confirms, in seat order, and the `00000000` candidate seats a
/// `--seat-check` value confirms in every kept seating, with the value's
/// position (spec §18 item 6). A seed whose fingerprint the card declares
/// (not `00000000`) at the seat is confirmed. Empty when the run enumerated
/// nothing.
fn unconfirmed_seats(
    sc: &SeatingCard,
    seating: &Seating,
    filtered: Option<&Filtered>,
    checks: &mr_codec::seatcheck::CardChecks,
) -> (std::collections::BTreeMap<u8, usize>, Vec<u8>) {
    let mut confirmed = std::collections::BTreeMap::new();
    let mut unconfirmed = std::collections::BTreeSet::new();
    let Some(fl) = filtered else {
        return (confirmed, Vec::new());
    };
    let mut first = true;
    let mut cand_seen = std::collections::BTreeSet::new();
    let mut common: std::collections::BTreeMap<u8, usize> = std::collections::BTreeMap::new();
    for e in &fl.kept {
        let v =
            mr_codec::seating::value_check(&e.seats, &sc.set_id, checks, false, &sc.chain.unused);
        let p = v.matched.first().copied();
        let mut here = std::collections::BTreeMap::new();
        for (i, f) in e.seats.iter().enumerate() {
            let i = i as u8;
            let Some(f) = f else { continue };
            if sc.chain.unused.contains(&i)
                || !matches!(
                    f.filler,
                    mr_codec::seating::Filler::Seed(_) | mr_codec::seating::Filler::Child { .. }
                )
                || !f.confirmations.is_empty()
                || (f.master_fingerprint.is_some()
                    && sc.fingerprint(i).is_some_and(|d| {
                        d.to_bytes() != [0u8; 4] && Some(d) == f.master_fingerprint
                    }))
            {
                continue;
            }
            match p {
                Some(p) if seating.candidates.contains_key(&i) => {
                    cand_seen.insert(i);
                    here.insert(i, p);
                }
                Some(_) => {}
                None => {
                    unconfirmed.insert(i);
                }
            }
        }
        if first {
            common = here;
            first = false;
        } else {
            common.retain(|i, p| here.get(i).is_some_and(|q| q == p));
        }
    }
    // A candidate seat confirmed in every kept seating prints as confirmed;
    // one confirmed in only some stays unconfirmed.
    for (i, p) in &common {
        confirmed.insert(*i, *p);
    }
    unconfirmed.extend(cand_seen.into_iter().filter(|i| !confirmed.contains_key(i)));
    (confirmed, unconfirmed.into_iter().collect())
}

/// "@0=plate 1, @1=seed 2 (fp); leaves out plate 3".
fn seating_label(e: &Enumerated, keys: &Keys, declared: &[Declared]) -> String {
    let mut parts = Vec::new();
    for (i, f) in e.seats.iter().enumerate() {
        let at = format!("@{i}=");
        let text = match e.picks.iter().find(|p| p.starts_with(&at)) {
            Some(p) => p.clone(),
            None => match f {
                Some(f) => format!("{at}{}", filler_text(f.filler, keys, declared)),
                None => format!("{at}missing"),
            },
        };
        parts.push(text);
    }
    let mut label = parts.join(", ");
    if !e.notes.is_empty() {
        label.push_str("; ");
        label.push_str(&e.notes.join("; "));
    }
    label
}

/// A label as a placeholder in capitals, `plate 1` → `PLATE_1` (errata
/// E51: `<…>` is a redirection in every shell).
fn placeholder(label: &str) -> String {
    label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// What a seating's `member --for-spend` command needs: the seeds it seats,
/// by position in `--seeds`, and each seat a key fills, with the key's
/// position.
fn stem_inputs(e: &Enumerated, seed_seats: &[SeedSeat]) -> (Vec<usize>, Vec<(usize, usize)>) {
    let mut bound = Vec::new();
    let mut seeds: Vec<usize> = Vec::new();
    for (i, f) in e.seats.iter().enumerate() {
        match f.as_ref().map(|f| f.filler) {
            Some(Filler::Key(_)) | Some(Filler::PubkeysTlv) => {
                if let Some(Filler::Key(k)) = f.as_ref().map(|f| f.filler) {
                    bound.push((i, k));
                }
                // Journeys r5 R5-1: a given seed that agreed with the key
                // filling this seat from a non-seed source (an executor's
                // kit holds a plate of the heir's own seat; or the card's
                // Pubkeys TLV keys it, review r1 I-1) is kept on the line,
                // as `member --for-spend` takes it: without it the recipe
                // counts the plate or the card's key as the signer and
                // loses the heir's shape.
                // A seed given twice is named once, at its first position:
                // a later position's line says "agrees with seed N", which
                // no header note explains (PR 43 review r2 M-4).
                for x in seed_seats.iter().filter(|x| {
                    usize::from(x.seat) == i
                        && x.agrees_with
                            .as_deref()
                            .is_some_and(|w| !w.starts_with("seed "))
                }) {
                    if !seeds.contains(&x.seed) {
                        seeds.push(x.seed);
                    }
                }
            }
            Some(Filler::Seed(n)) | Some(Filler::Child { parent: n, .. }) => {
                if !seeds.contains(&n) {
                    seeds.push(n);
                }
            }
            _ => {}
        }
    }
    // In `--seeds` order, not seat order (errata E55 nits; journey J3 N1).
    seeds.sort_unstable();
    (seeds, bound)
}

/// ` --passphrase-stdin <m>` for each of the seeds a line types (`seeds`,
/// ascending input positions) that item 1 gave a passphrase (`with`), `<m>`
/// the seed's position among the seeds the line types, ascending (spec
/// section 18 item 7 (i)): never `--passphrase-file`, a path or a value.
/// Then ` --passphrase-exact`, once, where one of those passphrases begins or
/// ends with a space, a tab or a byte-order mark (errata E196).
fn passphrase_flags(seeds: &[usize], with: &GivenPassphrases) -> String {
    let mut out = String::new();
    for (m, _) in seeds
        .iter()
        .enumerate()
        .filter(|(_, n)| with.given.contains(n))
    {
        out.push_str(&format!(" --passphrase-stdin {}", m + 1));
    }
    if seeds.iter().any(|n| with.edge.contains(n)) {
        out.push_str(" --passphrase-exact");
    }
    out
}

/// The GIVEN_SEED names of the seeds a line types that carry a passphrase
/// flag, in the line's order ([`passphrase_flags`]).
fn passphrase_names(seeds: &[usize], with: &[usize], total: usize) -> Vec<String> {
    seeds
        .iter()
        .filter(|n| with.contains(n))
        .map(|&n| ex::given_seed_name(n, total))
        .collect()
}

/// ` --seeds -`, or nothing (errata E92); the seeds the line takes are
/// [`given_seed_notes`]'s.
fn given_seeds_flag(seeds: &[usize]) -> String {
    if seeds.is_empty() {
        return String::new();
    }
    " --seeds -".to_owned()
}

/// What the GIVEN_SEED placeholders of a spend line stand for (review
/// JF4-importants-r1 M4): "GIVEN_SEED_1 is seed 1 (letter B, fp 587b44d1)",
/// the letter and master fingerprint being public (errata E47). A heir file
/// is read long after the run, when `--seeds` is no longer at hand.
fn given_seed_notes(used: &[usize], set: Option<&SeedSet>, total: usize) -> String {
    used.iter()
        .filter_map(|&n| {
            let s = set?.seeds.iter().find(|s| s.position() == n)?;
            Some(format!(
                "{} is seed {n} (letter {}, fp {})",
                ex::given_seed_name(n, total),
                letter_char(s.letter()),
                s.master_fingerprint()
            ))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The ready `member --for-spend` command stem of a seating, on the run's
/// `network` (E51 items 9, 10, 11 r1-M-1; review r2-N-4 of items 12, 15,
/// 16). A seed is named by its position in `--seeds`, GIVEN_SEED_n, apart
/// from the kits' SEED_L, a seed by its letter (review r2-N-3).
fn stem(
    e: &Enumerated,
    seed_seats: &[SeedSeat],
    keys: &Keys,
    network: mr_codec::Network,
    shape: Option<usize>,
    with_passphrase: &GivenPassphrases,
) -> String {
    let (seeds, bound) = stem_inputs(e, seed_seats);
    let mut s = format!(
        "mr member {}{} --network {network} --for-spend --epoch EPOCH --slot SLOT",
        mr_codec::guard::CARD_PLACEHOLDER,
        shape.map_or(String::new(), |k| format!(" --shape {k}"))
    );
    s.push_str(&given_seeds_flag(&seeds));
    s.push_str(&passphrase_flags(&seeds, with_passphrase));
    if !bound.is_empty() {
        s.push_str(" --keys ");
        s.push_str(
            &bound
                .iter()
                .map(|&(i, k)| {
                    format!(
                        "@{i}={}",
                        placeholder(&crate::app::seat::filler_text(Filler::Key(k), &keys.inputs))
                    )
                })
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    s
}

/// The seed-language flags a spend line needs (errata E54 R4-1): the run's
/// `--seed-language n=lang` and `--accept-seed-language n`, and each
/// language [`crate::app::seat::language_fold`] read a seed in (as `member`'s
/// rerun line, errata E53 R3-7), for the seeds the line gives, renumbered
/// to their positions in its `--seeds`.
fn language_flags(
    seeds: &[usize],
    args: &SeedRequest,
    read_as: &[(usize, mr_codec::seeds::SeedLanguage)],
) -> String {
    let at = |n: usize| seeds.iter().position(|&x| x == n).map(|p| p + 1);
    let mut s = String::new();
    // A flag is printed once per seed (review JF4-importants-r1 N1).
    let mut accepted: Vec<usize> = Vec::new();
    for (n, l) in &args.seed_language {
        if let Some(p) = at(*n) {
            s.push_str(&format!(" --seed-language {p}={}", l.token()));
        }
    }
    for n in &args.accept_seed_language {
        if let Some(p) = at(*n) {
            if !accepted.contains(&p) {
                accepted.push(p);
                s.push_str(&format!(" --accept-seed-language {p}"));
            }
        }
    }
    for (n, l) in read_as {
        if let Some(p) = at(*n) {
            if args.seed_language.iter().any(|(m, _)| m == n) {
                continue;
            }
            s.push_str(&format!(" --seed-language {p}={}", l.token()));
            if !accepted.contains(&p) {
                accepted.push(p);
                s.push_str(&format!(" --accept-seed-language {p}"));
            }
        }
    }
    s
}

/// A key as one double-quoted `@i=` binding of a spend line (errata E54
/// R4-1): its strings as read (public: they parsed as a plate; `export`
/// takes no record), joined by spaces, an mk1 string lower-cased as `mk
/// encode` prints it (so a plate typed in capitals or in groups gives the
/// same line); a key with a character a shell could read is written as its
/// placeholder, `@i=PLATE_1` (review JF4-importants-r1 N2).
fn bound_key(i: usize, k: usize, keys: &Keys) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || " -_.".contains(c);
    match keys.texts.get(k - 1) {
        Some(t) if !t.is_empty() && t.iter().all(|x| x.chars().all(safe)) => {
            let t: Vec<String> = t
                .iter()
                .map(|x| {
                    if plates::starts_mk1(x) {
                        x.to_ascii_lowercase()
                    } else {
                        x.clone()
                    }
                })
                .collect();
            format!("\"@{i}={}\"", t.join(" "))
        }
        _ => format!(
            "\"@{i}={}\"",
            placeholder(&crate::app::seat::filler_text(Filler::Key(k), &keys.inputs))
        ),
    }
}

/// The ready `mr member … --for-spend` line of a seating (errata E54 R4-1;
/// the [`stem`] of `--try-seatings` with everything filled in that the run
/// knows): the card's canonical strings, as `member`'s rerun line and
/// `address`'s `mr current` command give them, so it runs as printed; the
/// epoch, slot and tip as EPOCH, SLOT, HEIGHT and TIME; the seeds the
/// seating seats as GIVEN_SEED_n in one double-quoted value; each key that
/// fills a seat bound to it, `"@i=<its strings>"`. One line, no `$(…)`, no
/// heredoc, no `<…>`: it pastes into bash, zsh, dash and fish alike. Each
/// seat it binds a key to that the run was given a `--seat-check` value for
/// keeps the value, `--seat-check SETID:@i=sc:…`, so the spend run ties the
/// seat as this one did (spec §7 `--seat-check`: it "ties the seat on every
/// run"; journeys r7 J1 N-1).
#[allow(clippy::too_many_arguments)]
fn spend_command(
    card: &[String],
    e: &Enumerated,
    seed_seats: &[SeedSeat],
    keys: &Keys,
    seed_args: &SeedRequest,
    read_as: &[(usize, mr_codec::seeds::SeedLanguage)],
    network: Network,
    set_id: &str,
    checks: &mr_codec::seatcheck::CardChecks,
    shape: Option<usize>,
    sc: &SeatingCard,
    with_passphrase: &GivenPassphrases,
) -> String {
    let (seeds, bound) = stem_inputs(e, seed_seats);
    let mut s = format!(
        "mr member {}{} --network {network} --for-spend --epoch EPOCH --slot SLOT --height HEIGHT --time TIME",
        crate::app::common::canonical_card_strings(card).join(" "),
        shape.map_or(String::new(), |k| format!(" --shape {k}"))
    );
    s.push_str(&given_seeds_flag(&seeds));
    s.push_str(&language_flags(&seeds, seed_args, read_as));
    let pp = passphrase_flags(&seeds, with_passphrase);
    s.push_str(&pp);
    if !bound.is_empty() {
        s.push_str(" --keys ");
        s.push_str(
            &bound
                .iter()
                .map(|&(i, k)| bound_key(i, k, keys))
                .collect::<Vec<_>>()
                .join(" "),
        );
        for &(i, _) in &bound {
            if let Some((_, value)) = u8::try_from(i).ok().and_then(|i| checks.get(&i)) {
                s.push_str(&format!(" --seat-check {set_id}:@{i}={value}"));
            }
        }
    }
    // Spec section 18 item 7 (i): a line that carries a passphrase flag also
    // carries each `--seat-check` value the run applied that confirmed a
    // seat a seed it types fills, once each and as the run gave it, so its
    // `member --for-spend` run refuses a mistyped passphrase as this run did.
    if !pp.is_empty() {
        let tied =
            mr_codec::seating::value_check(&e.seats, &sc.set_id, checks, false, &sc.chain.unused)
                .tied;
        for (i, f) in e.seats.iter().enumerate() {
            let seed_of = match f.as_ref().map(|f| f.filler) {
                Some(Filler::Seed(n)) | Some(Filler::Child { parent: n, .. }) => n,
                _ => continue,
            };
            let Ok(j) = u8::try_from(i) else { continue };
            if seeds.contains(&seed_of) && tied.contains(&j) && !bound.iter().any(|&(b, _)| b == i)
            {
                if let Some((_, value)) = checks.get(&j) {
                    s.push_str(&format!(" --seat-check {set_id}:@{i}={value}"));
                }
            }
        }
    }
    s
}

/// Every member (e, s) of the chosen epochs and slots under each seating,
/// labelled; invalid members are skipped and named.
#[allow(clippy::too_many_arguments)]
fn member_descs(
    shape: &mr_codec::card::CardShape<'_>,
    letters: &[u8],
    d8: &str,
    choices: &[Choice],
    epochs: &[u64],
    slots: &[usize],
    tip: Option<Tip>,
    network: Network,
    r: &mut Report,
    out: &mut Vec<Desc>,
) -> Result<(), Failure> {
    let ev = shape.evaluator();
    // What each slot's label adds: its row, and open or lock-up.
    let mut slot_note: Vec<String> = Vec::new();
    for s in 0..ev.slot_count() {
        let mut t = String::new();
        if s > 0 {
            t.push_str(&format!("; row: {}", ev.row(s)));
        }
        if matches!(guard::is_lockup(ev, s), Ok(true)) {
            t.push_str(" (lock-up)");
        }
        if matches!(guard::open_somewhere(ev, s), Ok(Some(true))) {
            t.push_str(" (open: not for receiving)");
        }
        slot_note.push(t);
    }
    // The skipped members, per slot (spec §5a, spec PR 41 (1): a written
    // form that fails once per slot skips the slot, named by its slot; one
    // member's, that member, named by its epoch). The notes on stderr are
    // the run's, once per card (`card_notes`).
    let skips = member_skips(ev, slots);
    r.lines(skipped_lines(ev, epochs, slots, &skips));
    // The members the row check refuses, named per card and slot by the
    // caller (spec §7 `export` *Members the row check refuses*): no call or
    // output takes them.
    let rc_from: Vec<Option<u64>> = (0..ev.slot_count())
        .map(|s| guard::row_check_skip(ev, s))
        .collect();
    let many = choices.len() > 1;
    for (k, choice) in choices.iter().enumerate() {
        let missing = choice.seats.missing();
        if !missing.is_empty() {
            let seats: Vec<String> = missing.iter().map(|i| format!("seat {i}")).collect();
            r.line(format!(
                "seating {} of {}: {} missing: no descriptor is emitted for it",
                k + 1,
                choices.len(),
                seats.join(", ")
            ));
            continue;
        }
        let filled =
            choice
                .seats
                .filled_shape_descriptor(shape.descriptor(), letters, &shape.seats())?;
        for &e in epochs {
            for &s in slots {
                if ev.slot_refusal(s).is_some()
                    || skipped_member(&skips, e, s)
                    || !ev.member_valid(e, s)
                    || rc_from[s].is_some_and(|f| e >= f)
                {
                    continue;
                }
                let m = ev.member(e, s)?;
                let rm = match render::render_member(&filled, &m, network) {
                    Ok(x) => x,
                    Err(err) => {
                        r.line(format!("skipped: member ({e}, {s}): {err}"));
                        continue;
                    }
                };
                let tag = if many {
                    format!("[card {d8}, seating {}]", k + 1)
                } else {
                    format!("[card {d8}]")
                };
                // The member's chains (errata E54 R4-1): a scan hit's
                // `/c/i` names its member.
                // Plan D9 (c): the shape's display id ends the head.
                let label = format!(
                    "member ({e}, {s}) {tag}: {}; {}{}; {}",
                    ex::chain_text(m.chain),
                    ex::member_unlocks(ev, e, s, tip, &shape.card_seat_map())?,
                    slot_note[s],
                    shape.label()
                );
                let [rc, ch] = rm.split_chain();
                for (i, d) in [rc, ch].into_iter().enumerate() {
                    out.push(Desc {
                        label: if i == 0 { label.clone() } else { String::new() },
                        desc: ex::h_form(&d),
                        entry: None,
                        change: i == 1,
                        discovery: false,
                        note: None,
                    });
                }
            }
        }
    }
    Ok(())
}

/// "21 … 22, 25".
fn runs_text(v: &[u64]) -> String {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        parts.push(if i == j {
            v[i].to_string()
        } else {
            format!("{} … {}", v[i], v[j])
        });
        i = j + 1;
    }
    parts.join(", ")
}

/// An entry's sources, its notes, and the given parents' children that are
/// not the entry's (errata E51 item 5).
type EntrySources = (Vec<Source>, Vec<String>, Vec<String>);

/// One account source of a kind-2 entry.
struct Source {
    label: String,
    seed: Seed,
}

/// "1 and 2", "1, 2 and 3".
fn and_list(v: &[usize]) -> String {
    match v {
        [] => String::new(),
        [one] => one.to_string(),
        [init @ .., last] => format!(
            "{} and {last}",
            init.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The seeds a kind-2 entry covers (spec §7), each labelled, and the notes
/// its line carries: for `held` every given seed, with the group advice;
/// for a letter every seed of that letter (none, or two, named; a letter no
/// seat uses names an extra seed); for a child entry the child of every
/// given seed of the parent's letter and every seed `--child` declares to
/// be it, or, with neither, how to give it.
fn entry_sources(
    seed: &AccountSeed,
    set: &SeedSet,
    declared: &[Declared],
    sc: &SeatingCard,
) -> Result<EntrySources, Failure> {
    let seat_letters = &sc.letters;
    let label = |s: &Seed| {
        format!(
            "seed {} (letter {}, {})",
            s.position(),
            letter_char(s.letter()),
            s.master_fingerprint()
        )
    };
    let mut notes = Vec::new();
    // A parent's derived child that is not the entry's: its wallet is not
    // printed (errata E51, journeys J6 F2).
    let mut not_child: Vec<String> = Vec::new();
    let sources = match seed {
        AccountSeed::Held => {
            notes.push(
                "`held` covers every given seed, and export takes at most 16 seeds: holding more, run export once per group of at most 16 seeds, the card's own seeds in one group and the others in further groups".to_owned(),
            );
            set.seeds
                .iter()
                .map(|s| Source {
                    label: label(s),
                    seed: s.clone(),
                })
                .collect()
        }
        AccountSeed::Letter {
            letter,
            child: None,
        } => {
            let l = letter_char(*letter);
            let with = set.with_letter(*letter);
            let positions: Vec<usize> = with.iter().map(|s| s.position()).collect();
            match positions.len() {
                0 => notes.push(format!("no given seed has letter {l}")),
                1 => {}
                _ => notes.push(format!(
                    "seeds {} both have letter {l}: letters should be distinct across every seed you hold (§5c); each is scanned",
                    and_list(&positions)
                )),
            }
            if !seat_letters.contains(letter) {
                for n in &positions {
                    notes.push(format!(
                        "letter {l} fills no seat of this card: seed {n} is an extra seed (a Lightning seed, say)"
                    ));
                }
            }
            with.into_iter()
                .map(|s| Source {
                    label: label(s),
                    seed: s.clone(),
                })
                .collect()
        }
        AccountSeed::Letter {
            letter,
            child: Some(c),
        } => {
            let l = letter_char(*letter);
            let index = u32::from(c.index);
            let mut v: Vec<Source> = Vec::new();
            // The hot seat's fingerprint, when this entry is the hot seat's
            // (its child letter a seat's, spec L326 "the hot seat is the
            // seat of that letter") and the card's Fingerprints TLV declares
            // it: the derived child must have it (review r1-M-2). A card
            // has one child entry and its letter on one seat (spec §3), so
            // no other seat is read; any other entry is checked by letter.
            let hot_seat = sc
                .hot
                .filter(|h| {
                    h.parent == *letter
                        && h.length == c.length
                        && h.index == index
                        && h.child_letter == c.child_letter
                })
                .and_then(|h| seat_letters.iter().position(|sl| *sl == h.child_letter))
                .and_then(|i| u8::try_from(i).ok());
            let hot_fp = hot_seat.and_then(|i| sc.fingerprint(i));
            for p in set.with_letter(*letter) {
                let kid = p.bip85_child(c.length, index)?;
                let why = if kid.letter() != c.child_letter {
                    Some(format!(
                        "has letter {}, not {}",
                        letter_char(kid.letter()),
                        letter_char(c.child_letter)
                    ))
                } else {
                    hot_fp
                        .filter(|fp| *fp != kid.master_fingerprint())
                        .map(|fp| {
                            format!(
                                "has fingerprint {}, not the hot seat's {fp}",
                                kid.master_fingerprint()
                            )
                        })
                };
                if let Some(why) = why {
                    let remedy = if p.has_passphrase() {
                        format!("check the passphrase given for seed {}", p.position())
                    } else {
                        format!("give it with `--passphrase-stdin {}`", p.position())
                    };
                    not_child.push(format!(
                        "seed {n} has letter {l} but its child {}/{index} {why}: it is not this entry's child, so its wallet is not printed; seed {n} is not this card's parent, or its passphrase is wrong (a BIP-85 child depends on its parent's passphrase: {remedy}): give the child's own words with `--seeds` and `--child N={l}/{}/{index}`",
                        c.length.words(),
                        c.length.words(),
                        n = p.position()
                    ));
                    continue;
                }
                v.push(Source {
                    label: format!(
                        "child {}/{index} of seed {l} (seed {}, {})",
                        c.length.words(),
                        p.position(),
                        kid.master_fingerprint()
                    ),
                    seed: kid,
                });
            }
            let decls: Vec<&Declared> = declared
                .iter()
                .filter(|d| {
                    d.arg.parent == *letter && d.arg.length == c.length && d.arg.index == index
                })
                .collect();
            for d in &decls {
                let Some(s) = set.seeds.iter().find(|s| s.positions().contains(&d.arg.n)) else {
                    continue;
                };
                // Merged with a child derived from a given parent.
                if v.iter().any(|x| x.seed.same_seed(s)) {
                    continue;
                }
                v.push(Source {
                    label: format!(
                        "seed {} (declared {}{}, {})",
                        d.arg.n,
                        d.arg.text(),
                        if d.confirmed { "" } else { ", on your word" },
                        s.master_fingerprint()
                    ),
                    seed: s.clone(),
                });
            }
            // The hot child's own words given without `--child` and seated
            // at the hot seat by the card's fingerprint are the entry's
            // source (errata E52 R2-21): the fingerprint is the card's own
            // proof they are the child.
            if let (Some(fp), Some(seat)) = (hot_fp, hot_seat) {
                for p in &set.seeds {
                    if p.letter() == c.child_letter
                        && p.master_fingerprint() == fp
                        && !v.iter().any(|x| x.seed.same_seed(p))
                    {
                        v.push(Source {
                            label: format!(
                                "seed {} (the hot seat's own words, fp {fp}; it filled hot seat @{seat} by the card's fingerprint)",
                                p.position()
                            ),
                            seed: p.clone(),
                        });
                    }
                }
            }
            if v.is_empty() && not_child.is_empty() {
                notes.push(format!(
                    "seed {l} not given: if you hold this child's own plate, rerun with `--child N={l}/{}/{index}`",
                    c.length.words()
                ));
            }
            v
        }
    };
    Ok((sources, notes, not_child))
}

/// The accounts of one card's bundle list for the given seeds (spec §3,
/// §7), each with its first receive address and restore text.
fn bundle_accounts(
    c: &CardRun,
    set: &SeedSet,
    declared: &[Declared],
    network: Network,
    r: &mut Report,
    out: &mut Vec<Desc>,
) -> Result<(), Failure> {
    let Some(entries) = &c.card.header.bundle else {
        return Ok(());
    };
    let sc = crate::app::common::seating_card(&c.card, network);
    let d8 = &c.digest[..8];
    for e in entries {
        let BundleEntry::Account {
            seed,
            purpose,
            account,
        } = e
        else {
            continue;
        };
        let eref = entry_ref(seed, *purpose, *account);
        r.line(format!(
            "entry {} [card {d8}]: {}",
            eref.text(),
            kits::checklist_item(e)
        ));
        let purposes = match seed {
            AccountSeed::Letter { child: Some(_), .. } => ex::child_purposes(*purpose),
            _ => vec![*purpose],
        };
        let (sources, notes, not_child) = entry_sources(seed, set, declared, &sc)?;
        for n in notes {
            r.line(format!("  {n}"));
        }
        for n in not_child {
            r.line(format!("  {n}"));
            // The seating's warning already gave this diagnosis for the
            // seed: stderr says it once (errata E52 R2-48).
            let head = n
                .split_once(": it is not this entry's child")
                .map_or(n.as_str(), |(h, _)| h);
            if !r
                .warnings
                .iter()
                .any(|w| w.starts_with(&format!("{head}: ")))
            {
                r.warn(n);
            }
        }
        let (letter, child) = match seed {
            AccountSeed::Held => (None, None),
            AccountSeed::Letter { letter, child } => (
                Some(*letter),
                child.map(|ch| (ch.length, u32::from(ch.index))),
            ),
        };
        for src in sources {
            for p in &purposes {
                let acct = ex::account(&src.seed, *p, *account, network)?;
                let line = format!(
                    "entry {} [card {d8}]: {}, BIP {} account {}",
                    eref.text(),
                    src.label,
                    p.number(),
                    account
                );
                r.line(format!(
                    "  {line}: first receive address {}",
                    acct.first_address
                ));
                for (i, d) in acct.descriptors.iter().enumerate() {
                    out.push(Desc {
                        label: if i == 0 { line.clone() } else { String::new() },
                        desc: d.clone(),
                        entry: Some(eref),
                        change: i == 1,
                        discovery: false,
                        note: None,
                    });
                }
            }
            let l = letter.unwrap_or_else(|| src.seed.letter());
            // One restore line per purpose printed, the written purpose
            // first (spec §7, spec PR 24; errata E53 R3-6).
            for p in &purposes {
                r.line(format!("  {}", ex::restore_text(*p, *account, l, child)));
            }
        }
    }
    Ok(())
}

/// A bundle entry as `--next` names it.
fn entry_ref(seed: &AccountSeed, purpose: mr_codec::header::Purpose, account: u32) -> EntryRef {
    EntryRef {
        seed: match seed {
            AccountSeed::Held => EntrySeed::Held,
            AccountSeed::Letter {
                letter,
                child: None,
            } => EntrySeed::Letter(*letter),
            AccountSeed::Letter {
                letter,
                child: Some(ch),
            } => EntrySeed::Child(*letter, ch.length, u32::from(ch.index)),
        },
        purpose,
        account,
    }
}

/// The child discovery scan (spec §7, stress-2 I3): account 0 of every
/// given seed's BIP-85 children 0 … 15 of both lengths at all four
/// purposes, less the child a child entry names; never used for seating.
fn discovery(
    runs: &[CardRun],
    set: &SeedSet,
    network: Network,
    out: &mut Vec<Desc>,
) -> Result<String, Failure> {
    // The spec thread's default (E46): skip only the accounts a child entry
    // already scans, account 0 at the purposes it derives; an entry at
    // another account leaves the child's account 0 to discovery (review
    // M12 m-3).
    let mut named: Vec<(u8, ChildLength, u32, mr_codec::header::Purpose)> = Vec::new();
    for c in runs {
        for e in c.card.header.bundle.iter().flatten() {
            if let BundleEntry::Account {
                seed:
                    AccountSeed::Letter {
                        letter,
                        child: Some(ch),
                    },
                purpose,
                account: 0,
            } = e
            {
                for p in ex::child_purposes(*purpose) {
                    named.push((*letter, ch.length, u32::from(ch.index), p));
                }
            }
        }
    }
    let mut accounts = 0u64;
    for s in &set.seeds {
        let l = s.letter();
        for length in [ChildLength::Words12, ChildLength::Words24] {
            for i in 0..ex::DISCOVERY_CHILDREN {
                if ex::PURPOSES
                    .iter()
                    .all(|p| named.contains(&(l, length, i, *p)))
                {
                    continue;
                }
                let kid = s.bip85_child(length, i)?;
                for p in ex::PURPOSES {
                    if named.contains(&(l, length, i, p)) {
                        continue;
                    }
                    let acct = ex::account(&kid, p, 0, network)?;
                    accounts += 1;
                    let eref = EntryRef {
                        seed: EntrySeed::Child(l, length, i),
                        purpose: p,
                        account: 0,
                    };
                    let note = format!(
                        "  on a hit: {}{HISTORY_ALONE}{}",
                        ex::discovery_hit(length, i, l, p),
                        ex::next_line_history(&eref)
                    );
                    for (j, d) in acct.descriptors.iter().enumerate() {
                        out.push(Desc {
                            label: if j == 0 {
                                ex::discovery_label(length, i, l, p)
                            } else {
                                String::new()
                            },
                            desc: d.clone(),
                            entry: Some(eref),
                            change: j == 1,
                            discovery: true,
                            note: (j == 0).then(|| note.clone()),
                        });
                    }
                }
            }
        }
    }
    let descs = accounts * 2;
    let scripts = descs * ex::QUICK_WINDOW;
    let calls = ex::batch_count(descs, ex::QUICK_WINDOW);
    Ok(format!(
        "child discovery: {} accounts, {} descriptors, {} scripts per window, {}; `--no-child-discovery` leaves it out",
        fmt_int(i128::from(accounts)),
        fmt_int(i128::from(descs)),
        fmt_int(i128::from(scripts)),
        ex::duration_text(ex::scan_seconds(scripts, calls))
    ))
}

/// The stdout size from which `--exhaustive` warns (1 MB).
const EXHAUSTIVE_WARN_BYTES: usize = 1_000_000;

/// The warning an `--exhaustive` run draws when its stdout `lines` are
/// large: their size, the number of call lines, and `> FILE` (errata E52
/// R2-35; the call lines are the ones that start `printf `).
fn exhaustive_size_warning(
    exhaustive: bool,
    lines: &[String],
    on_terminal: bool,
) -> Option<String> {
    if !exhaustive {
        return None;
    }
    let bytes: usize = lines.iter().map(|l| l.len() + 1).sum();
    if bytes < EXHAUSTIVE_WARN_BYTES {
        return None;
    }
    let calls = lines.iter().filter(|l| l.starts_with("printf ")).count();
    let mb = bytes as f64 / 1_000_000.0;
    let size = if mb >= 10.0 {
        format!("{} MB", fmt_int(mb.round() as i128))
    } else {
        format!("{mb:.1} MB")
    };
    // Standard output that is already a file or a pipe is not printed to a
    // screen: the hint then says to keep it (errata E53 nit; journey J3 N8).
    let keep = if on_terminal {
        "): save it with `> FILE` rather than printing it, then `grep '^printf ' FILE > calls.sh` copies the calls"
    } else {
        "), which is not a terminal here: keep that output as a file, then `grep '^printf ' FILE > calls.sh` copies the calls"
    };
    Some(format!(
        "`--exhaustive` writes about {size} to stdout ({} call line{}{keep}",
        fmt_int(calls as i128),
        if calls == 1 { "" } else { "s" },
    ))
}

/// Between a discovery account's hit text and its own `--history` command.
const HISTORY_ALONE: &str = "; its history alone: ";

/// The quick scan's window k: the descriptors, then the main and probe
/// calls, batched, each probe call with its `--next` command.
#[allow(clippy::too_many_arguments)]
fn quick_calls(
    descs: &[Desc],
    k: u64,
    targets: &[Target],
    heir: bool,
    history: bool,
    spend: &[String],
    network: Network,
    r: &mut Report,
) -> Result<(), Failure> {
    let n = descs.len() as u64;
    // Each call names the run's `--network` (errata E52 R2-1) and waits for its
    // answer: a scan of many descriptors can pass 15 minutes.
    let opts = ex::call_options(network, ex::NO_CLIENT_TIMEOUT);
    let [lo, hi] = ex::quick_range(k);
    let [plo, phi] = ex::probe_range(k);
    // Each call reads its JSON from stdin (errata E51 item 4, owner ruling
    // 2026-10-01): up to 1,000 descriptors a main call.
    let main_objs: Vec<String> = descs
        .iter()
        .map(|d| ex::scan_object(&d.desc, [lo, hi]))
        .collect();
    let probe_objs: Vec<String> = descs
        .iter()
        .map(|d| ex::scan_object(&d.desc, [plo, phi]))
        .collect();
    let main = ex::call_batches(&main_objs, ex::QUICK_WINDOW)?;
    let probe = ex::call_batches(&probe_objs, ex::PROBE_SPAN)?;
    let scripts = n * ex::QUICK_WINDOW;
    let pscripts = n * ex::PROBE_SPAN;
    let secs = ex::scan_seconds(scripts + pscripts, (main.len() + probe.len()) as u64);
    r.line(format!(
        "this run: {} descriptors, {} scripts per window in {} main call{} and {} probe script{} in {} probe call{}; {}",
        fmt_int(i128::from(n)),
        fmt_int(i128::from(scripts)),
        main.len(),
        if main.len() == 1 { "" } else { "s" },
        fmt_int(i128::from(pscripts)),
        if pscripts == 1 { "" } else { "s" },
        probe.len(),
        if probe.len() == 1 { "" } else { "s" },
        ex::duration_text(secs)
    ));
    r.line(format!(
        "scan window {k}: indexes {lo} … {hi} (probe {plo} … {phi})"
    ));
    r.line(ex::CORE_VERSIONS.to_owned());
    // How to run a long call line (review r3-M-1). The heir file of a
    // `--history` run holds the import calls too, with the wallet's name to
    // replace (errata E52 R2-33).
    r.line(
        if history {
            ex::CALLS_AS_SCRIPT_WALLET
        } else {
            ex::CALLS_AS_SCRIPT
        }
        .to_owned(),
    );
    for (i, b) in main.iter().enumerate() {
        let objs = &main_objs[b.clone()];
        let c = (b.len() as u64) * ex::QUICK_WINDOW;
        r.line(format!(
            "main call {} of {}: {} descriptors, {} scripts, {}",
            i + 1,
            main.len(),
            fmt_int(b.len() as i128),
            fmt_int(i128::from(c)),
            ex::duration_text(ex::scan_seconds(c, 1))
        ));
        r.line(ex::stdin_call(&opts, "scantxoutset start", objs)?);
    }
    for (i, b) in probe.iter().enumerate() {
        let objs = &probe_objs[b.clone()];
        let c = (b.len() as u64) * ex::PROBE_SPAN;
        r.line(format!(
            "probe call {} of {}: {} descriptors, {} scripts, {}",
            i + 1,
            probe.len(),
            fmt_int(b.len() as i128),
            fmt_int(i128::from(c)),
            ex::duration_text(ex::scan_seconds(c, 1))
        ));
        r.line(ex::stdin_call(&opts, "scantxoutset start", objs)?);
        if !heir {
            r.line(ex::next_line(k + 1, targets));
        }
    }
    r.line(ex::READ_RESULTS.to_owned());
    r.line(ex::SUCCESS_FALSE.to_owned());
    r.line(ex::parse_error(network));
    r.line(ex::CONFIRMED_ONLY.to_owned());
    r.line(ex::FUNDS_NOT_ALL.to_owned());
    // After the cautions an heir must read first (review JF4-importants-r1
    // N6).
    spend_block(spend, r);
    // After the spend block, so the cautions an heir must read first stay
    // next to it (fj1/jf4 pins); a run for the heir file never prints it.
    if !heir && k < ex::MAX_WINDOW {
        r.line(format!(
            "if the window is empty, higher indexes may still hold funds; stop after two empty windows in a row (past them, run `--history`). To search the next index window: mr export SAME_ARGUMENTS {}",
            ex::next_args(k + 1, targets)
        ));
    }
    Ok(())
}

/// How a scan hit maps to its member, and each card's (and seating's)
/// ready spend line (errata E54 R4-1); nothing when the run lists no
/// member.
fn spend_block(spend: &[String], r: &mut Report) {
    if spend.is_empty() {
        return;
    }
    r.line(ex::HIT_TO_MEMBER.to_owned());
    // On a card of two or more shapes the line is picked by card and shape
    // (plan D9 (a), RA5-M2).
    let shaped = spend
        .iter()
        .any(|l| l.starts_with("spend line of [card ") && l.contains(", shape "));
    r.line(if shaped {
        ex::SPEND_LINE_HOW.replacen(
            "of that member's card (and seating)",
            "of that member's card, shape (and seating)",
            1,
        )
    } else {
        ex::SPEND_LINE_HOW.to_owned()
    });
    r.lines(spend.iter().cloned());
}

/// The run's descriptors, each after its label.
fn list_descs(descs: &[Desc], heir: bool, r: &mut Report) {
    r.line("descriptors:".to_owned());
    for d in descs {
        if !d.label.is_empty() {
            r.line(d.label.clone());
        }
        match (&d.note, heir) {
            (Some(n), false) => r.line(n.clone()),
            // The heir file keeps a discovery account's hit text and drops
            // its `mr` command (review M12 r2 n-r2-4).
            (Some(n), true) => {
                if let Some((hit, _)) = n.split_once(HISTORY_ALONE) {
                    r.line(hit.to_owned());
                }
            }
            (None, _) => {}
        }
        r.line(format!("  {}", d.desc));
    }
}

/// `--history`'s two outputs (spec §7): the address-index window k, and (in
/// window 0, or for a target at k = 0) the Core rescan.
fn history_calls(
    descs: &[Desc],
    k: u64,
    targets: &[Target],
    exhaustive: bool,
    heir: bool,
    network: Network,
    r: &mut Report,
) -> Result<(), Failure> {
    let range = ex::history_range(k);
    let gap = ex::gap_rule_line(k, targets);
    r.line(if heir {
        gap.replace(&ex::gap_continuation(k, targets), "")
    } else {
        gap
    });
    r.line(ex::GAP20_NOTE.to_owned());
    let [lo, hi] = range;
    for d in descs {
        if !d.label.is_empty() {
            r.line(d.label.clone());
        }
        let chain = if d.change { "change" } else { "receive" };
        let addrs = ex::addresses(&d.desc, range, network)?;
        r.line(format!(
            "  {chain}, indexes {lo} … {hi}: {}",
            addrs.join(" ")
        ));
    }
    if k != 0 {
        r.line("the Core rescan needs no --next: it is printed with window 0".to_owned());
        return Ok(());
    }
    r.lines(ex::rescan_prerequisites(network));
    r.line(ex::CORE_VERSIONS.to_owned());
    // Each import reads its JSON from stdin (errata E51 item 4).
    let all: Vec<String> = descs.iter().map(|d| ex::import_object(&d.desc)).collect();
    let batches = ex::call_batches(&all, ex::CORE_RANGE[1] + 1)?;
    if exhaustive {
        r.lines(ex::exhaustive_import_lines(batches.len() as u64));
    }
    // The heir file's quick calls, before these, carry the note (review
    // r3-M-1): once per output.
    if !heir {
        r.line(ex::CALLS_AS_SCRIPT_WALLET.to_owned());
    }
    r.line(ex::WALLET_PLACEHOLDER_NOTE.to_owned());
    for (i, b) in batches.iter().enumerate() {
        let objs = &all[b.clone()];
        r.line(format!(
            "import {} of {}: {} descriptors, {} scripts",
            i + 1,
            batches.len(),
            fmt_int(b.len() as i128),
            fmt_int(b.len() as i128 * 1_000)
        ));
        r.line(ex::stdin_call(
            &ex::call_options(
                network,
                &format!(
                    "{} -rpcwallet={}",
                    ex::NO_CLIENT_TIMEOUT,
                    ex::WALLET_PLACEHOLDER
                ),
            ),
            "importdescriptors",
            objs,
        )?);
    }
    r.lines(ex::rescan_rule(network));
    Ok(())
}
