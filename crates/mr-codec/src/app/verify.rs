use crate::app::common::Failure;
use crate::app::common::Report;
use crate::app::common::hex;
use crate::app::common::read_card;
use crate::app::io::Io;
use crate::app::request::VerifyRequest;
use crate::app::seat;
use crate::app::seat::{Counted, SeatRun};
use md_codec::Descriptor;
use mr_codec::card::resolved_paths;
use mr_codec::header::OwnMark;
use mr_codec::hot::derivation_path;
use mr_codec::plates::{SeatVerb, show_path};
use mr_codec::{Network, guard};

mod parentage;

/// Per seat, whether a descriptor declares a fingerprint and carries an
/// xpub: md-codec's policy id hashes these (its `compute_wallet_policy_id`
/// takes a presence byte per `@N`), so two descriptors of one wallet whose
/// presence differs are compared seat by seat ([`against_mixed`]; errata
/// E52 R2-14, "Minors M1: review r1 fold" M-1).
fn presence(d: &Descriptor) -> Vec<(bool, bool)> {
    let fps = d.tlv.fingerprints.as_deref().unwrap_or_default();
    let xpubs = d.tlv.pubkeys.as_deref().unwrap_or_default();
    (0..d.n)
        .map(|i| {
            (
                fps.iter().any(|(j, _)| *j == i),
                xpubs.iter().any(|(j, _)| *j == i),
            )
        })
        .collect()
}

/// An md1's identity as the mk1 stubs compute it (spec §2, §4): the
/// `WalletPolicyId` of a keyed md1, else its `WalletDescriptorTemplateId`.
/// `--against` compares it only between two keyed cards of the same
/// presence (journeys r5 R5-2); every other pair is compared per seat
/// ([`against_mixed`]).
fn md1_id(d: &Descriptor) -> Result<[u8; 16], Failure> {
    let e = |e: md_codec::Error| {
        Failure::invalid(format!(
            "md1: {}",
            crate::app::common::quiet_chars(&e.to_string())
        ))
    };
    Ok(if d.is_wallet_policy() {
        *md_codec::compute_wallet_policy_id(d).map_err(e)?.as_bytes()
    } else {
        *md_codec::identity::compute_wallet_descriptor_template_id(d)
            .map_err(e)?
            .as_bytes()
    })
}

/// `--against` when exactly one of the card and the md1 card is keyed
/// (errata E52 R2-14, journey J5 M-1), when both are keyed with another
/// presence, or when neither is (journeys r5 R5-2: the keyless id is the
/// template id, which leaves out origin paths and fingerprints): the
/// template ids are compared, then each seat: its xpubs where both carry one, else
/// its declared fingerprints (`00000000` declares none, E47) and its
/// resolved origin paths, on every seat not keyed identically on both sides
/// (the same seed at another path is another wallet; the template-id compare
/// has already resolved both sides' paths). A seat one
/// side keys that the other neither keys nor declares a fingerprint for
/// cannot be compared, and is refused with that reason rather than passed.
///
/// `seated` is the key the run seats at each seat (`verify`'s seeds and
/// plates, [`seated_keys`]); where the md1 card carries an xpub and this
/// card none, that key is compared with it, chain code and key alone, a
/// difference refused and a match counted as compared by xpub, and the
/// "cannot be compared" refusal skips such a seat (spec §7 `verify
/// --against`, journeys r8 R8-7, J8 N1, review r245 M-8).
///
/// Returns what identified a wallet: the seats compared by an xpub on both
/// sides, by a fingerprint on both sides, and, of the latter, those where
/// the md1 card carries an xpub this card does not (journeys r7 R7-5,
/// review r233 M-4).
fn against_mixed(
    d: &Descriptor,
    md1: &Descriptor,
    seated: &std::collections::BTreeMap<u8, bitcoin::bip32::Xpub>,
    seed_fps: &std::collections::BTreeMap<u8, [u8; 4]>,
) -> Result<Compared, Failure> {
    let e = |e: md_codec::Error| {
        Failure::invalid(format!(
            "md1: {}",
            crate::app::common::quiet_chars(&e.to_string())
        ))
    };
    let tid = |x: &Descriptor| {
        md_codec::identity::compute_wallet_descriptor_template_id(x)
            .map(|id| *id.as_bytes())
            .map_err(e)
    };
    let (mine, theirs) = (tid(d)?, tid(md1)?);
    if mine != theirs {
        return Err(Failure::no(format!(
            "member (0, 0) does not match the md1 card: its template id is {}, the md1 card's {}",
            hex(&mine),
            hex(&theirs)
        )));
    }
    let xpub = |x: &Descriptor, i: u8| {
        x.tlv
            .pubkeys
            .as_ref()
            .and_then(|v| v.iter().find(|(j, _)| *j == i).map(|(_, k)| *k))
    };
    let fp = |x: &Descriptor, i: u8| {
        x.tlv
            .fingerprints
            .as_ref()
            .and_then(|v| v.iter().find(|(j, _)| *j == i).map(|(_, f)| *f))
            .filter(|f| *f != [0u8; 4])
    };
    // Both descriptors resolve their origin paths: the template-id compare
    // above read the same `expand_per_at_n`, so neither can fail here.
    let to_failure = |x: mr_codec::Error| Failure::invalid(format!("md1: {x}"));
    let my_paths = resolved_paths(d).map_err(to_failure)?;
    let their_paths = resolved_paths(md1).map_err(to_failure)?;
    // A seat both sides key identically needs no path compare: the same
    // key is the same key. Every other seat compares its origin path (the
    // same seed at another path is another wallet; errata E52 R2-14 and
    // "Minors M1: review r3 fold", M-1), keyed, fingerprinted or neither.
    let mut same_key = vec![false; usize::from(d.n)];
    let mut compared = Compared::default();
    for i in 0..d.n {
        match (xpub(d, i), xpub(md1, i)) {
            (Some(a), Some(b)) => {
                if a != b {
                    return Err(Failure::no(format!(
                        "member (0, 0) does not match the md1 card at seat @{i}: their xpubs differ"
                    )));
                }
                // One key declared with two fingerprints is no match.
                if let (Some(a), Some(b)) = (fp(d, i), fp(md1, i)) {
                    if a != b {
                        return Err(Failure::no(format!(
                            "member (0, 0) does not match the md1 card at seat @{i}: its fingerprint is {}, the md1 card's {}",
                            hex(&a),
                            hex(&b)
                        )));
                    }
                }
                same_key[usize::from(i)] = true;
                compared.by_xpub += 1;
            }
            // The md1 card's xpub where this card has none, and the run
            // seats a key there: compared with that key (journeys r8
            // R8-7). A fingerprint both declare and that differs is
            // refused first, as without a key.
            (None, Some(theirs_xpub)) if seated.contains_key(&i) => {
                if let (Some(a), Some(b)) = (fp(d, i), fp(md1, i)) {
                    if a != b {
                        return Err(Failure::no(format!(
                            "member (0, 0) does not match the md1 card at seat @{i}: its fingerprint is {}, the md1 card's {}",
                            hex(&a),
                            hex(&b)
                        )));
                    }
                }
                let mine_key = &seated[&i];
                if mine_key.chain_code.as_bytes()[..] != theirs_xpub[..32]
                    || mine_key.public_key.serialize()[..] != theirs_xpub[32..]
                {
                    return Err(Failure::no(format!(
                        "member (0, 0) does not match the md1 card at seat @{i}: the key this run seats there is not the md1 card's xpub"
                    )));
                }
                same_key[usize::from(i)] = true;
                compared.by_xpub += 1;
            }
            (mine_key, theirs_key) => match (fp(d, i), fp(md1, i)) {
                (Some(a), Some(b)) if a == b => {
                    compared.by_fp += 1;
                    if theirs_key.is_some() && mine_key.is_none() {
                        compared.fp_only.push(i);
                    }
                    if mine_key.is_some() && theirs_key.is_none() && seed_fps.get(&i) != Some(&b) {
                        compared.mine_only.push(i);
                    }
                }
                (Some(a), Some(b)) if a != b => {
                    return Err(Failure::no(format!(
                        "member (0, 0) does not match the md1 card at seat @{i}: its fingerprint is {}, the md1 card's {}",
                        hex(&a),
                        hex(&b)
                    )));
                }
                (f_mine, f_theirs)
                    if (theirs_key.is_some() || mine_key.is_some())
                        && !(f_mine.is_some() && f_theirs.is_some()) =>
                {
                    let why = match (theirs_key.is_some(), f_mine.is_some(), f_theirs.is_some()) {
                        (true, true, _) => {
                            "the md1 card carries its xpub but declares no fingerprint, and this card only declares its fingerprint"
                        }
                        (true, false, _) => {
                            "the md1 card carries its xpub, and this card neither keys it nor declares its fingerprint"
                        }
                        (false, _, true) => {
                            "this card keys it but declares no fingerprint, and the md1 card only declares its fingerprint"
                        }
                        (false, _, false) => {
                            "this card keys it, and the md1 card neither carries its xpub nor declares its fingerprint"
                        }
                    };
                    return Err(Failure::invalid(format!(
                        "member (0, 0) cannot be compared with the md1 card at seat @{i}: {why}"
                    )));
                }
                _ => {}
            },
        }
    }
    for (i, (a, b)) in my_paths.iter().zip(&their_paths).enumerate() {
        if !same_key.get(i).copied().unwrap_or(false) && a != b {
            return Err(Failure::no(format!(
                "member (0, 0) does not match the md1 card at seat @{i}: its origin path is {}, the md1 card's {} (the same seed at another path is another wallet)",
                show_path(&derivation_path(a)),
                show_path(&derivation_path(b))
            )));
        }
    }
    Ok(compared)
}

/// What `--against` compared that identifies a wallet ([`against_mixed`]).
#[derive(Debug, Default)]
struct Compared {
    /// The seats compared by an xpub on both sides.
    by_xpub: usize,
    /// The seats compared by a fingerprint on both sides.
    by_fp: usize,
    /// Of those, the seats where the md1 card carries an xpub and this card
    /// none: the md1 card's xpub there is not checked.
    fp_only: Vec<u8>,
    /// Of those, the seats where this card carries an xpub and the md1
    /// card none: this card's xpub there is not checked.
    mine_only: Vec<u8>,
}

impl Compared {
    /// `verify`'s qualification of its pass (spec §7 `verify`, journeys r7
    /// R7-5, review r233 M-4), after "verify: passed, but ", or none. The
    /// fingerprint-only seats are named whenever there are any, whether or
    /// not another seat was compared by xpub (whole-round review r1 A I-1:
    /// a fingerprint beside an xpub ties no xpub, R7-1, so one seat
    /// compared by xpub hid a forged md1's other seats; the spec's "When
    /// no seat was compared by xpub" is a spec-thread item, errata E57).
    fn qualification(&self) -> Option<String> {
        if self.by_xpub == 0 && self.by_fp == 0 {
            return Some(AGAINST_TEMPLATE_ONLY.to_owned());
        }
        if self.fp_only.is_empty() && self.mine_only.is_empty() {
            return None;
        }
        let at = |v: &[u8]| -> Vec<String> { v.iter().map(|i| format!("@{i}")).collect() };
        if !self.fp_only.is_empty() && !self.mine_only.is_empty() {
            let mut all = [self.fp_only.clone(), self.mine_only.clone()].concat();
            all.sort_unstable();
            let side = |v: &[u8]| {
                let s = at(v);
                match s.as_slice() {
                    [one] => format!("xpub at {one} is"),
                    _ => format!("xpubs at {} are", mr_codec::seeds::and_list(&s)),
                }
            };
            return Some(format!(
                "the md1 card was compared at seats {} by fingerprint only: the md1 card's {} not checked, since this card carries none, and this card's {} not checked, since the md1 card carries none; compare those seats' seat checks with their holders'",
                mr_codec::seeds::and_list(&at(&all)),
                side(&self.fp_only),
                side(&self.mine_only)
            ));
        }
        if self.fp_only.is_empty() {
            let seats = at(&self.mine_only);
            return Some(match seats.as_slice() {
                [one] => format!(
                    "the md1 card was compared at seat {one} by fingerprint only: this card's xpub there is not checked, since the md1 card carries none; compare that seat's seat check with its holder's"
                ),
                _ => format!(
                    "the md1 card was compared at seats {} by fingerprint only: this card's xpubs there are not checked, since the md1 card carries none; compare those seats' seat checks with their holders'",
                    mr_codec::seeds::and_list(&seats)
                ),
            });
        }
        let seats: Vec<String> = at(&self.fp_only);
        Some(match seats.as_slice() {
            [one] => format!(
                "the md1 card was compared at seat {one} by fingerprint only: the md1 card's xpub there is not checked, since this card carries none; compare that seat's seat check with its holder's"
            ),
            _ => format!(
                "the md1 card was compared at seats {} by fingerprint only: the md1 card's xpubs there are not checked, since this card carries none; compare those seats' seat checks with their holders'",
                mr_codec::seeds::and_list(&seats)
            ),
        })
    }
}

fn read_md1(text: &str) -> Result<Descriptor, Failure> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    let r = match parts[..] {
        [] => return Err(Failure::invalid("--against needs an md1 card")),
        [one] => md_codec::decode_md1_string(one),
        _ => md_codec::chunk::reassemble(&parts),
    };
    r.map_err(|e| {
        Failure::invalid(format!(
            "--against: cannot read this md1 card: {}",
            crate::app::common::quiet_chars(&e.to_string())
        ))
    })
}

/// `--against`'s member (0, 0) check (spec §7 `verify`): the md1 card
/// compared, with its line and, when the compare left a wallet
/// unidentified, the qualification of `verify`'s pass
/// ([`Compared::qualification`], journeys r7 R7-5): none after two keyed
/// cards' policy ids. `seated` is the key the run seats at each seat
/// ([`seated_keys`]), which [`against_mixed`] compares with the md1 card's
/// xpub where this card keys none (journeys r8 R8-7).
fn check_against(
    d: &Descriptor,
    md1: &Descriptor,
    seated: &std::collections::BTreeMap<u8, bitcoin::bip32::Xpub>,
    seed_fps: &std::collections::BTreeMap<u8, [u8; 4]>,
) -> Result<(String, Option<String>), Failure> {
    // Spec §7 `verify` (journeys r5 R5-2): only two keyed cards of the
    // same presence compare `WalletPolicyId`s, which cover every seat's
    // origin path, fingerprint and xpub. Between two keyless cards the
    // keyless id is the template id, which leaves out origin paths and
    // fingerprints, so they are compared per seat, as across forms.
    let both_keyed = d.is_wallet_policy() && md1.is_wallet_policy();
    let neither_keyed = !d.is_wallet_policy() && !md1.is_wallet_policy();
    if both_keyed && presence(d) == presence(md1) {
        let (mine, theirs) = (md1_id(d)?, md1_id(md1)?);
        if mine != theirs {
            return Err(Failure::no(format!(
                "member (0, 0) does not match the md1 card: its id is {}, the md1 card's {}",
                hex(&mine),
                hex(&theirs)
            )));
        }
        return Ok(("(0, 0) matches the md1 card".to_owned(), None));
    }
    let compared = against_mixed(d, md1, seated, seed_fps)?;
    let line = if neither_keyed {
        "(0, 0) matches the md1 card: the same template, and each seat's origin path, and its fingerprint where both declare one"
    } else {
        "(0, 0) matches the md1 card: the same template, and each seat's xpub where both carry one, else its fingerprint, and its origin path (the two carry xpubs or fingerprints at different seats)"
    };
    Ok((line.to_owned(), compared.qualification()))
}

/// The key a run seats at each seat, for [`check_against`]: every filled
/// seat's xpub (the card's own, at a seat it keys, never differs from the
/// card's, which `--against` compares first).
fn seated_keys(
    seating: &mr_codec::seating::Seating,
) -> std::collections::BTreeMap<u8, bitcoin::bip32::Xpub> {
    seating
        .seats
        .iter()
        .enumerate()
        .filter_map(|(i, f)| Some((i as u8, f.as_ref()?.xpub)))
        .collect()
}

/// The master fingerprint of each seat a given seed (or its hot child)
/// filled or agreed with (`Seating::seed_seats`): that seed derives the
/// seat's key, so the card's xpub there is tied to its fingerprint
/// ([`against_mixed`]).
fn seed_fps(seating: &mr_codec::seating::Seating) -> std::collections::BTreeMap<u8, [u8; 4]> {
    seating
        .seed_seats
        .iter()
        .filter_map(|s| {
            let f = seating.seats.get(usize::from(s.seat))?.as_ref()?;
            Some((s.seat, f.master_fingerprint?.to_bytes()))
        })
        .collect()
}

/// `verify`'s qualification when `--against` compared nothing that
/// identifies a wallet (journeys r7 R7-5; errata E57).
const AGAINST_TEMPLATE_ONLY: &str = "the md1 card was compared by template and origin paths only: no seat has a fingerprint or xpub on both sides, so any wallet of this template matches";

/// Spec §7 `verify --seat-lines` (owner 2026-10-04, §5c *Heir card
/// modes*; its form and rules *default*): the seat-key check of a sealed
/// or executor-mode heir's kit. It reads no card: a card, `--keys`,
/// `--digest`, `--set-id` or `--against` given with it is refused. The
/// lines are a file, or the text itself when no file of that name exists;
/// a plate whose language is not recorded is searched by §1a's rule
/// against the lines, and a match is refused with its hint.
fn run_seat_lines(
    a: &VerifyRequest,
    lines: &str,
    network: Network,
    r: &mut Report,
) -> Result<u8, Failure> {
    if !a.card.is_empty()
        || !a.keys.keys.is_empty()
        || a.keys.keys_file.is_some()
        || a.digest.is_some()
        || a.set_id.is_some()
        || a.against.is_some()
        || a.hot_record.is_some()
        || !a.seat_checks.seat_check.is_empty()
    {
        return Err(Failure::usage(
            "`--seat-lines` reads no card: give it with `--seeds` alone",
        ));
    }
    if a.seeds.seeds.is_empty() {
        return Err(Failure::usage(
            "`--seat-lines` checks seeds: give the kit's seeds with `--seeds`",
        ));
    }
    // A placeholder of `mr`'s printed text pasted unchanged is named, not
    // looked up as a file name (journeys r8 R8-27), unless a file of that
    // name exists (review JF8-D r1 M-4).
    let from_stdin = lines == "-";
    if !from_stdin
        && mr_codec::guard::printed_placeholder(lines)
        && !std::path::Path::new(lines).exists()
    {
        return Err(Failure::invalid(format!(
            "`--seat-lines`: {}",
            mr_codec::guard::placeholder_text(
                lines,
                "the name of a file holding your kit's \"seat key:\" lines",
            )
        )));
    }
    // The file is named by its flag: a path is no public value (errata
    // E47).
    let path = std::path::Path::new(lines);
    let text = if from_stdin {
        read_capped_stdin()?
    } else if path.exists() {
        read_capped(path)?
    } else {
        zeroize::Zeroizing::new(lines.to_owned())
    };
    // A value that is no file and holds no line is most often a mistyped
    // file name (errata E55 R5-4 (b); journeys r5 J1 N-2, J2 N3): the
    // refusal names that, quoting nothing typed.
    // One leading byte-order mark of a file's or stdin's text is skipped
    // (FIX stdio contract D6, §6j J4); a second is a character. Taken from
    // the borrowed text, so the one copy below is the only new one.
    let body: &str = if from_stdin || path.exists() {
        text.strip_prefix('\u{feff}').unwrap_or(&text)
    } else {
        &text
    };
    let parsed = match mr_codec::seatkey::parse(&zeroize::Zeroizing::new(
        body.replace("\r\n", "\n"),
    )) {
        Err(mr_codec::Error::SeatLinesNone) if from_stdin => {
            return Err(Failure::invalid(format!(
                "no seat-key line given: stdin (`--seat-lines -`) holds no line that begins \"seat key:\"; only a sealed or executor-mode heir's kit notes carry them: with the card, check a seed with `mr verify {} --network {network} --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THEIR_SEEDS), KEY_1, KEY_2 and so on the plates of the seats those seeds do not fill",
                mr_codec::guard::CARD_PLACEHOLDER
            )));
        }
        Err(mr_codec::Error::SeatLinesNone) if !path.exists() => {
            return Err(Failure::invalid(
                "no seat-key line given: `--seat-lines` names no file that exists here, and its value holds no line that begins \"seat key:\"; check the file name",
            ));
        }
        // An existing file with no such line (errata E56 "Nits batch B";
        // journey J4 N2): only a sealed or executor-mode heir's kit notes
        // carry seat-key lines.
        Err(mr_codec::Error::SeatLinesNone) => {
            return Err(Failure::invalid(format!(
                "no seat-key line given: the file `--seat-lines` names holds no line that begins \"seat key:\"; only a sealed or executor-mode heir's kit notes carry them: with the card, check a seed with `mr verify {} --network {network} --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THEIR_SEEDS), KEY_1, KEY_2 and so on the plates of the seats those seeds do not fill",
                mr_codec::guard::CARD_PLACEHOLDER
            )));
        }
        other => other?,
    };
    let base = crate::app::create::seedrun::read_options(
        !a.seeds.seeds.is_empty(),
        &a.passphrase,
        &a.passphrase_flag,
    )?;
    let Some(set) = a.seeds.read_with(r, base, Failure::from)? else {
        return Err(Failure::usage(
            "`--seat-lines` checks seeds: give the kit's seeds with `--seeds`",
        ));
    };
    let matches = mr_codec::seatkey::language_matches(&set, &parsed, network);
    if let Some(first) = matches.first() {
        return Err(mr_codec::Error::SeedLanguageHint {
            seed: first.seed,
            seat: first.seat,
            language: first.language.display().to_owned(),
            token: first.language.token().to_owned(),
            also: matches.iter().skip(1).map(|m| m.hint()).collect(),
        }
        .into());
    }
    r.lines(mr_codec::seatkey::check(&parsed, &set, network)?);
    // Spec §7 `verify` (spec PR 37): this form checks only the seeds its
    // lines name.
    r.line("verify: passed for the seeds these lines name");
    Ok(crate::app::exit_codes::SUCCESS)
}

/// The parentage form (spec §7 `verify`): the card's warnings, then
/// `--against`'s (0, 0) check first, in its card-form texts, its
/// qualification as a warning (whole-round review r1 A N-3: the run's last
/// line is the parentage pass, as beside an untied seat's line), then
/// [`parentage::run`].
fn run_parentage(
    a: &VerifyRequest,
    card: &mr_codec::card::Card,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<u8, Failure> {
    for w in &card.warnings {
        r.warn(w.to_string());
    }
    let md1 = match &a.against {
        Some(text) => {
            let md1 = read_md1(text)?;
            let (line, qualified) = check_against(
                card.descriptor(),
                &md1,
                &std::collections::BTreeMap::new(),
                &std::collections::BTreeMap::new(),
            )?;
            r.line(line);
            if let Some(q) = qualified {
                r.warn(q);
            }
            Some(md1)
        }
        None => None,
    };
    parentage::run(a, card, md1.as_ref(), network, r, io)
}

/// Runs `verify`.
pub fn run(
    a: &VerifyRequest,
    network: Network,
    r: &mut Report,
    io: &mut dyn Io,
) -> Result<u8, Failure> {
    if let Some(lines) = &a.seat_lines {
        return run_seat_lines(a, lines, network, r);
    }
    if a.hot_record.is_some() {
        let card = read_card(&a.card, network)?;
        return run_parentage(a, &card, network, r, io);
    }
    let cards = crate::app::common::read_chain_cards(&a.card, &a.chain.card, network)?;
    let card = cards[0].clone();
    let ch = crate::app::common::chain_checks(&cards, crate::app::common::ChainUse::Refuse, r)?;
    let ev = card.evaluator();
    let h = &card.header;
    let d = card.descriptor();
    for w in &card.warnings {
        r.warn(w.to_string());
    }
    // Spec §4: the recovery verbs' owner-policy warnings, over every shape
    // (plan D3a, owner ruling "Warn per shape").
    for k in 0..card.shape_count() {
        let shape = card.shape(k)?;
        for l in guard::policy_warnings(shape.evaluator(), shape.table()).lines {
            r.warn(l);
        }
    }
    // Spec §5a (spec PR 40 (3), spec PR 41 (1)): a written form that fails
    // its assertion is skipped and named, "note: " in place of "mr: ", by
    // its slot when the check runs once per slot; `verify` then exits 1, as
    // its check failed.
    let internal = guard::written_form_notes(ev);
    let failed = !internal.is_empty();
    for l in internal {
        r.note(l);
    }
    let set_id = card.set_id().to_hex();
    let digest = card.digest().to_hex();
    r.line(format!("set id: {set_id}"));
    r.line(format!("card digest: {digest}"));
    // Spec §5d: the room line (AT1 or AT2), then AT12's link lines.
    if let Some(l) = mr_codec::chain::room_line(&ch, &cards) {
        r.line(l);
    }
    for (newer, older) in ch.links() {
        let d = |i: usize| cards[i].digest().to_hex();
        r.line(match cards[newer].header.link {
            Some(mr_codec::header::CardLink::Successor { pred_digest, .. }) => {
                mr_codec::chain_text::at12_link_successor(&d(newer), &hex(&pred_digest))
            }
            _ => {
                // `x`: the older card's digest when its set id is the
                // addendum's `parent_set_id`, else (a successor whose
                // `pred_set_id` is it) that successor's `pred_digest`.
                let named = match (cards[newer].header.link, cards[older].header.link) {
                    (
                        Some(mr_codec::header::CardLink::Addendum { parent_set_id, .. }),
                        Some(mr_codec::header::CardLink::Successor { pred_digest, .. }),
                    ) if *cards[older].set_id().as_bytes() != parent_set_id => hex(&pred_digest),
                    _ => d(older),
                };
                mr_codec::chain_text::at12_link_addendum(&d(newer), &named)
            }
        });
    }
    let policy = md_codec::compute_wallet_policy_id(d);
    match &policy {
        Ok(id) => r.line(format!("(0, 0) policy id: {}", hex(id.as_bytes()))),
        Err(e) => r.line(format!("(0, 0) policy id: none ({e})")),
    }
    // The fields `--set-id` does not cover (spec §3).
    if let Some(y) = h.horizon {
        r.line(format!("horizon: {y} years"));
    } else if (0..card.shape_count())
        .filter_map(|k| card.shape(k).ok())
        .any(|x| x.evaluator().axis().has_axis())
    {
        r.line(format!(
            "horizon: {} years (the default: the card has no horizon field)",
            guard::DEFAULT_HORIZON_YEARS
        ));
    }
    // Each shape's own-wallet field (plan D3a); a card with two or more
    // shapes names the shape (plan D9 (b)).
    for k in 0..card.shape_count() {
        let shape = card.shape(k)?;
        let line = own_wallet_line(shape.own_wallet().map(Vec::as_slice));
        r.line(if card.shape_count() > 1 {
            format!("shape {k}: {line}")
        } else {
            line
        });
    }

    if let Some(want) = &a.set_id {
        if *want != set_id {
            // A value that is the card's digest is a swapped id (journeys
            // r7 J1 N-3): this card is then that set, so the refusal names
            // the value as its other id only (whole-round review r1 B M1).
            let why = if *want == digest {
                format!("{want} is this card's digest, not its set id: give it with `--digest`")
            } else {
                "this card is not that set".to_owned()
            };
            return Err(Failure::no(format!(
                "the set id is {set_id}, not {want}: {why}"
            )));
        }
        r.line("set id: matches");
    }
    if let Some(want) = &a.digest {
        if *want != digest {
            let why = if *want == set_id {
                format!("{want} is this card's set id, not its digest: give it with `--set-id`")
            } else {
                "this is not that engraving".to_owned()
            };
            return Err(Failure::no(format!(
                "the card digest is {digest}, not {want}: {why}"
            )));
        }
        r.line("card digest: matches");
    }
    // `--against` is read here, and compared once the run's seating is
    // known (a key the run seats where the md1 card carries an xpub is
    // compared with it, journeys r8 R8-7); its line stays at this place.
    let mut qualified: Option<String> = None;
    let against_at = r.out.len();
    let md1 = match &a.against {
        Some(text) => Some(read_md1(text)?),
        None => None,
    };

    // Every seat the card's Pubkeys TLV keys, with its seat check, which
    // covers every seat's key (spec §7 `member`, journeys r7 R7-2): on a
    // fully keyed card here; on a partly keyed one after seating, when the
    // run holds every seat's key; on a partly keyed card alone, without it.
    let sc = crate::app::common::chain_seating_card(&cards, 0, network);
    let n = card.seat_letters.len() as u8;
    let card_keys: Vec<Option<bitcoin::bip32::Xpub>> = (0..n).map(|i| sc.keyed_xpub(i)).collect();
    let card_checks = mr_codec::render::seat_checks_used(&sc.set_id, &card_keys, &sc.chain.unused);
    let keyed_line = |i: u8, checks: Option<&[String]>| match checks
        .and_then(|c| c.get(usize::from(i)))
        .filter(|c| !c.is_empty())
    {
        Some(c) => format!("seat @{i} (keyed by the card): {c}"),
        None => format!("seat @{i} (keyed by the card)"),
    };
    let keyed: Vec<u8> = (0..n)
        .filter(|i| card_keys[usize::from(*i)].is_some())
        .collect();
    let given = !a.keys.keys.is_empty() || a.keys.keys_file.is_some() || !a.seeds.seeds.is_empty();
    if card_checks.is_some() || !given {
        for &i in &keyed {
            r.line(keyed_line(i, card_checks.as_deref()));
        }
    }

    let mut keys = a.keys.read_for(&card, r)?;
    // The card form reads `passphrase` as `create` reads `--passphrase`
    // (W1T §T19.4): by `--seeds` position or letter, `create`'s refusals,
    // and `create`'s refusal of a passphrase with no seed.
    let base = crate::app::create::seedrun::read_options(
        !a.seeds.seeds.is_empty(),
        &a.passphrase,
        &a.passphrase_flag,
    )?;
    let mut seeds = a
        .seeds
        .read_with(r, base, Failure::from)
        .inspect_err(|_| r.out.clear())?;
    seat::language_fold(&mut seeds, &[&card], network, &keys, SeatVerb::Verify, r)?;
    // Spec §5d *`--seat-check` in a chain run*: a value without a set id
    // names the positional card; the other cards' values are checked after
    // (`other_card_seat_checks`).
    let all_checks: Vec<mr_codec::seatcheck::CardChecks> = if cards.len() > 1 {
        let ids: Vec<(String, usize)> = cards
            .iter()
            .map(|c| (c.set_id().to_hex(), c.seat_letters.len()))
            .collect();
        a.seat_checks.for_chain(&ids, false, r)?
    } else {
        vec![a.seat_checks.for_card(&card, false, r)?]
    };
    let checks = all_checks[0].clone();
    // What still reads the inputs as given (X5.1): the removal below leaves
    // them to AT12 and to the other cards' `--seat-check` values.
    let inputs_given = !keys.is_empty() || seeds.is_some();
    let keys_given: Vec<mr_codec::plates::KeyInput> = keys.inputs.clone();
    let seeds_given: Option<Vec<mr_codec::seeds::Seed>> = seeds.as_ref().map(|s| s.seeds.clone());
    // The cards after the first that some given value was compared with.
    let mut others = std::collections::BTreeSet::new();
    let mut counted = Counted::default();
    // Those of `counted` that a card after the first was compared with.
    let mut elsewhere = Counted::default();
    // The first card's unused seats whose report line does not send the
    // holder to another card.
    let mut silent = std::collections::BTreeSet::new();
    if cards.len() > 1 {
        let f = ChainFills::new(&cards, network)?;
        refuse_parents_plate(&f, &keys)?;
        let met = compare_other_cards_inputs(&f, &ch, network, &keys, seeds.as_ref(), r)?;
        remove_other_cards_inputs(&f, &mut keys, &mut seeds, &met.taken);
        others = met.cards;
        elsewhere = met.counted.clone();
        counted = met.counted;
    }
    // The untied seats (spec §5c, journeys r6 R6-1): a plate or record
    // alone fills each, and nothing on the card ties its key to this
    // wallet; the run then ends "verify: passed, but …", exit 0.
    let mut untied: Vec<u8> = Vec::new();
    // Whether the first card was compared with anything. A
    // `--seat-check` value that checks nothing, and a key or seed at no seat
    // a shape of the card uses, do not count; the branches below add what
    // the others did compare.
    let mut compared = a.set_id.is_some() || a.digest.is_some() || md1.is_some();
    // The first card's seats at which a given plate, record or seed was
    // compared (or fills the seat).
    let mut met_here = std::collections::BTreeSet::new();
    // The other cards' seats a `--seat-check` value covers.
    let mut by_value = std::collections::BTreeSet::new();
    if inputs_given {
        let run = SeatRun {
            card: &card,
            cards: &cards,
            network,
            keys: &keys,
            seeds: seeds.as_ref(),
            verb: SeatVerb::Verify,
            accept_stub_mismatch: false,
            accept_unconfirmed: false,
            seat_checks: None,
            ties: &[],
        };
        let (run_sc, mut seating) = seat::run(&run, r)?;
        if let Some(md1) = &md1 {
            let (line, q) = check_against(d, md1, &seated_keys(&seating), &seed_fps(&seating))?;
            r.out.insert(against_at, line);
            qualified = q;
        }
        for l in &seating.set_aside {
            r.line(l.clone());
        }
        let checks_now = seating.seat_checks();
        if card_checks.is_none() {
            for &i in &keyed {
                r.line(keyed_line(i, checks_now.as_deref()));
            }
        }
        if let Some(l) = seating.no_seat_check_line() {
            r.note(l);
        }
        // Per plate (and record), the seat it filled or confirmed (a keyed
        // seat's plate carries the card's key) and that seat's check.
        let (plate_lines, record_line) = seat::plate_lines(
            &keys,
            seating
                .seats
                .iter()
                .enumerate()
                .filter_map(|(i, f)| f.as_ref().map(|f| (i as u8, f.xpub))),
            checks_now.as_deref(),
        );
        r.lines(plate_lines);
        // Per given seed, each seat it filled or agreed with (errata E50),
        // with the seat's seat check (spec §7 `verify`, journeys r6 R6-1):
        // the owner checks a seed by its line, as a plate by its label.
        let seed_lines: Vec<String> = seating
            .seed_seats
            .iter()
            .map(|x| match seating.seat_check_of(x.seat) {
                Some(check) => format!("{}, {check}", x.line()),
                None => x.line(),
            })
            .collect();
        // Printed once, on stderr, after a seat check on a seed line, or on
        // a record's line of a run given no seed (spec §7 `verify`).
        // A run with no key for some seat prints no seat check, so no note
        // (journeys r7 R7-2).
        if checks_now.is_some() && (!seed_lines.is_empty() || (seeds.is_none() && record_line)) {
            r.note(seat::KEEP_APART);
        }
        r.lines(seed_lines);
        // The `--seat-check` values (spec §5c, §7): a differing one fails
        // the run, a matching one ties its seat.
        let warnings = seating
            .apply_seat_checks(&checks, false)
            .map_err(Failure::no)?;
        let paths = run_sc.paths()?;
        met_here.extend(seating.seed_seats.iter().map(|x| x.seat));
        met_here.extend((0..n).filter(|&i| {
            let at = usize::from(i);
            seating.seats[at].as_ref().is_some_and(|f| {
                keys.inputs
                    .iter()
                    .any(|k| k.path == paths[at] && seat::same_xpub(&k.xpub, &f.xpub))
            })
        }));
        let mut first = Counted::at_used_seats(&run_sc, &seating, &keys.inputs)?;
        first.values = seating.compared_checks(&checks);
        compared |= first.any();
        counted.extend(first);
        for w in warnings {
            r.warn(w);
        }
        // The other cards' `--seat-check` values (spec §13 item (1)): a seat
        // one ties is tied for this run before the report below says so and
        // before the closing line counts the untied; their refusal waits for
        // its place after AT11 and AT12.
        let other = other_card_seat_checks(
            &cards,
            &all_checks,
            network,
            &keys_given,
            seeds_given.as_deref(),
            r,
        );
        if let Ok((ties, compared)) = &other {
            seat::apply_ties(&mut seating, &run_sc, ties)?;
            elsewhere.extend(compared.counted.clone());
        }
        let mut report = seating.confirmation_report();
        silent = (0..n)
            .filter(|i| {
                run_sc.chain.unused.contains(i)
                    && report.get(usize::from(*i))
                        != Some(&mr_codec::chain_text::unused_parent_seat(*i))
            })
            .collect();
        if cards.len() > 1 {
            // A seat whose values were compared with a card that uses it:
            // the line does not advise that.
            let f = ChainFills::new(&cards, network)?;
            let seeds = seeds_given.as_deref().unwrap_or(&[]);
            for (i, l) in (0..n).zip(report.iter_mut()) {
                if *l == mr_codec::chain_text::unused_parent_seat(i)
                    && f.compared_elsewhere(network, i, &elsewhere, &keys_given, seeds)?
                {
                    *l = mr_codec::chain_text::unused_parent_seat_compared(i);
                }
            }
        }
        r.lines(report);
        // Spec §5d *Verify's seat-and-shape lines*: AT11, then (a chain run)
        // AT12's seat lines, then the other cards' `--seat-check` values.
        r.lines(at11_lines(&card, &seating));
        if cards.len() > 1 {
            r.lines(at12_seat_lines(
                &cards,
                &ch,
                network,
                seeds_given.as_deref().unwrap_or(&[]),
                &keys_given,
            )?);
        }
        let other = other?.1;
        by_value = other.seats;
        others.extend(other.cards);
        counted.extend(other.counted);
        untied.extend(seating.untied.iter().copied());
        // Every seed-supplied seat must be confirmed (spec §7 `verify`).
        let unconfirmed = seat::unconfirmed_seed_seats(&seating);
        if !unconfirmed.is_empty() {
            if keys.is_empty() {
                r.warn("seeds not confirmed against any key: add `--keys RECORDS_OR_PLATES` or your kit notes' `--seat-check` values");
            }
            // One seat or several, and the remedy a reader of a card can
            // act on: `--keys` (errata E52 R2-40; the card's fingerprints
            // are `create`'s choice, not a kit holder's).
            let one = unconfirmed.len() == 1;
            // On a card with no fingerprints a seed confirms no seat: name
            // where the device record comes from (journeys r7 R7-16).
            let at = if card.descriptor().tlv.fingerprints.is_none() {
                let paths = sc.paths()?;
                let shown: Vec<String> = unconfirmed
                    .iter()
                    .filter_map(|i| paths.get(usize::from(*i)))
                    .map(show_path)
                    .collect();
                format!(", exported at {},", mr_codec::seeds::and_list(&shown))
            } else {
                String::new()
            };
            return Err(Failure::invalid(format!(
                "seat{} {} {} not confirmed: give {} device record{}{at} or mk1 plate{} with `--keys`, or your kit notes' `--seat-check` values",
                if one { "" } else { "s" },
                seat::seats_text(&unconfirmed),
                if one { "is" } else { "are" },
                if one { "its" } else { "their" },
                if one { "" } else { "s" },
                if one { "" } else { "s" },
            )));
        }
    } else {
        if let Some(md1) = &md1 {
            let (line, q) = check_against(
                d,
                md1,
                &std::collections::BTreeMap::new(),
                &std::collections::BTreeMap::new(),
            )?;
            r.out.insert(against_at, line);
            qualified = q;
        }
        // No key or seed is given: a seat the card keys is filled by the
        // card's xpub, whose seat check a value must equal, as in `export`
        // (spec §5c: "a different one, at any filled seat, is refused";
        // review JF6 s50 r1 M-1), by the half that differs; a value for any
        // other seat checks nothing (spec §7), and on a partly keyed card,
        // which holds no key for some seat, no value is checked (journeys
        // r7 R7-2, review r233 M-1).
        if card_checks.is_none() && !keyed.is_empty() {
            let keyless: Vec<u8> = (0..n).filter(|i| !keyed.contains(i)).collect();
            r.note(mr_codec::render::no_seat_check_line(&keyless));
        }
        let fills: Vec<Option<mr_codec::seating::SeatFill>> = card_keys
            .iter()
            .map(|x| {
                x.map(|xpub| mr_codec::seating::SeatFill {
                    filler: mr_codec::seating::Filler::PubkeysTlv,
                    xpub,
                    master_fingerprint: None,
                    confirmations: Vec::new(),
                    label: String::new(),
                    supplied: false,
                    seed_fp: false,
                })
            })
            .collect();
        let mut held = mr_codec::seatcheck::CardChecks::new();
        for (i, (p, check)) in &checks {
            if sc.chain.unused.contains(i) {
                r.warn(mr_codec::chain_text::seat_check_unused_seat(*p, *i));
            } else if card_keys[usize::from(*i)].is_none() {
                r.warn(format!(
                    "seat @{i}: nothing fills it, so `--seat-check` value {p} checks nothing"
                ));
            } else {
                held.insert(*i, (*p, check.clone()));
            }
        }
        let v = mr_codec::seating::value_check(&fills, &sc.set_id, &held, false, &sc.chain.unused);
        if let Some(j) = v.keyless {
            for (p, _) in held.values() {
                r.warn(mr_codec::seating::no_key_warning(*p, j));
            }
        } else if !v.key.is_empty() {
            return Err(Failure::no(v.key.join("\n")));
        } else if !v.wallet.is_empty() {
            return Err(Failure::no(v.wallet.join("\n")));
        }
        if v.keyless.is_none() {
            compared |= !held.is_empty();
            counted.values.extend(held.values().map(|(p, _)| *p));
        }
        let other = other_card_seat_checks(&cards, &all_checks, network, &[], None, r)?.1;
        others.extend(other.cards);
        counted.extend(other.counted);
    }

    for k in 0..card.shape_count() {
        let shape = card.shape(k)?;
        if let Some(marks) = shape.own_wallet() {
            for l in guard::unneeded_consent_warning(shape.evaluator(), marks)?.lines {
                r.warn(l);
            }
        }
    }
    if failed {
        return Ok(crate::app::exit_codes::NO);
    }
    // What was given and compared with nothing: a line above, or one here,
    // names each.
    let left_keys: Vec<&mr_codec::plates::KeyInput> = keys_given
        .iter()
        .filter(|k| !counted.keys.contains(&k.position))
        .collect();
    let left_seeds: Vec<&mr_codec::seeds::Seed> = seeds_given
        .iter()
        .flatten()
        .filter(|s| !s.positions().iter().any(|p| counted.seeds.contains(p)))
        .collect();
    let some_left = !left_keys.is_empty()
        || !left_seeds.is_empty()
        || counted.values.len() < a.seat_checks.seat_check.len();
    if !left_keys.is_empty() || !left_seeds.is_empty() {
        r.lines(nothing_compared_lines(
            &ChainFills::new(&cards, network)?,
            &left_keys,
            &left_seeds,
            &silent,
        ));
    }
    // The seats at which nothing the holder holds was compared: the bare
    // "verify: passed" is for a run that compared a plate, record or seed at
    // every seat. Beside another ending they are named on a line above it.
    let unmet = seats_without_a_key(
        &ChainFills::new(&cards, network)?,
        &ch,
        &met_here,
        &by_value,
        &keys_given,
        seeds_given.as_deref().unwrap_or(&[]),
    )?;
    let passes = some_left || !untied.is_empty() || qualified.is_some();
    let any_met = compared || !others.is_empty() || !untied.is_empty();
    let first_met = compared || digest_names_first(&ch, &cards, &others);
    if !unmet.is_empty() && any_met && (passes || !first_met) {
        r.line(format!(
            "no plate, record or seed was compared at {}",
            seats_named(&unmet)
        ));
    }
    if !untied.is_empty() {
        // Nothing failed, but nothing ties these seats' keys to this
        // wallet: exit 0 (the spec's failures are a closed list), never the
        // bare "verify: passed" (spec §7 `verify`, journeys r6 R6-1). The
        // `--against` qualification is then a warning before it (journeys
        // r7 R7-5: one last line).
        if let Some(q) = qualified {
            r.warn(q);
        }
        r.line(closing_line(&untied, network));
        return Ok(crate::app::exit_codes::SUCCESS);
    }
    if let Some(q) = qualified {
        r.line(format!("verify: passed, but {q}"));
        return Ok(crate::app::exit_codes::SUCCESS);
    }
    let value_given = inputs_given || !a.seat_checks.seat_check.is_empty();
    let several = cards.len() > 1;
    if !unmet.is_empty() && first_met && !some_left {
        r.line(unmet_pass(&unmet));
        return Ok(crate::app::exit_codes::SUCCESS);
    }
    r.line(if some_left && (compared || !others.is_empty()) {
        NOT_EVERYTHING_PASS
    } else if first_met {
        "verify: passed"
    } else if !others.is_empty() {
        FIRST_CARD_PASS
    } else {
        match (value_given, several) {
            (false, false) => CARD_ONLY_PASS,
            (false, true) => CARDS_ONLY_PASS,
            (true, false) => CARD_NOTHING_PASS,
            (true, true) => CARDS_NOTHING_PASS,
        }
    });
    Ok(crate::app::exit_codes::SUCCESS)
}

/// The seats some shape of the first card or of another live card uses and at
/// which no given plate, record or seed was compared: the first card's as
/// "@1" (`met_here` holds its others), another card's, where the first card
/// does not use the same seat, as "@3 of card 2", its place in the run. A
/// seat of two cards is the same only where both have its letter and path and
/// declare the same key there; seats that declare nothing are never the same.
/// Another card's seat is compared where a given
/// key or seed has the xpub the card carries for it or, where it carries
/// none, a seed has the fingerprint it declares; `by_value` holds the seats a
/// matching `--seat-check` value of that card covers. Such a value alone, a
/// digest or an md1 card compares no plate.
fn seats_without_a_key(
    f: &ChainFills,
    ch: &mr_codec::chain::Chain,
    met_here: &std::collections::BTreeSet<u8>,
    by_value: &std::collections::BTreeSet<(usize, u8)>,
    keys: &[mr_codec::plates::KeyInput],
    seeds: &[mr_codec::seeds::Seed],
) -> Result<Vec<String>, Failure> {
    let hot = |c: usize, i: usize| {
        let letter = f.cards[c].seat_letters[i];
        f.scs[c].hot.filter(|h| h.child_letter == letter)
    };
    let same = |(c, i): (usize, usize), (d, j): (usize, usize)| {
        let at = |c: usize, i: usize| {
            let sc = &f.scs[c];
            (sc.keyed_xpub(i as u8), sc.fingerprint(i as u8))
        };
        let ((x, x_fp), (y, y_fp)) = (at(c, i), at(d, j));
        // Two seats that declare nothing cannot be shown to be one: a digest or
        // `--seat-check` value of one card says nothing of the other's key.
        let declares = x.is_some() || x_fp.is_some_and(|fp| fp.to_bytes() != [0u8; 4]);
        i == j
            && declares
            && f.cards[c].seat_letters[i] == f.cards[d].seat_letters[j]
            && f.paths[c][i] == f.paths[d][j]
            && hot(c, i) == hot(d, j)
            && x_fp == y_fp
            && match (x, y) {
                (Some(x), Some(y)) => seat::same_xpub(&x, &y),
                (x, y) => x.is_none() && y.is_none(),
            }
    };
    let met = |c: usize, i: usize| -> Result<bool, Failure> {
        let (sc, path, seat) = (&f.scs[c], &f.paths[c][i], i as u8);
        let own = sc.keyed_xpub(seat);
        if by_value.contains(&(c, seat))
            || own.is_some_and(|x| {
                keys.iter()
                    .any(|k| k.path == *path && seat::same_xpub(&x, &k.xpub))
            })
        {
            return Ok(true);
        }
        let slot = [mr_codec::plates::Slot {
            seat,
            path: path.clone(),
            fingerprint: sc.fingerprint(seat),
        }];
        for s in seeds {
            if seat::is_at_one_of(sc, f.network, s, &slot)? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let mut out = Vec::new();
    let mut seen: Vec<(usize, usize)> = Vec::new();
    for c in 0..f.cards.len() {
        if c > 0 && (ch.is_retired(c) || ch.dup_of(c).is_some()) {
            continue;
        }
        for i in (0..f.cards[c].seat_letters.len()).filter(|&i| f.uses(c, i)) {
            if seen.iter().any(|&s| same(s, (c, i))) {
                continue;
            }
            seen.push((c, i));
            if c == 0 {
                if !met_here.contains(&(i as u8)) {
                    out.push(format!("@{i}"));
                }
            } else if !met(c, i)? {
                out.push(format!("@{i} of card {}", c + 1));
            }
        }
    }
    Ok(out)
}

/// "seat @1", or "seats @1, @2".
fn seats_named(seats: &[String]) -> String {
    format!(
        "seat{} {}",
        if seats.len() == 1 { "" } else { "s" },
        seats.join(", ")
    )
}

/// `verify`'s pass when every value given was compared, but no plate, record
/// or seed at the seats `unmet`. A plate counts at another card's seat only
/// where that card carries its xpub, and one of a letter or path the first
/// card uses is read as the first card's: so such a seat is checked with its
/// own card first.
fn unmet_pass(unmet: &[String]) -> String {
    let (others, own): (Vec<&str>, Vec<&str>) = unmet
        .iter()
        .map(String::as_str)
        .partition(|s| s.contains(" of card "));
    let mut advice = Vec::new();
    if !own.is_empty() {
        let (seats, their) = match (own.len(), others.is_empty()) {
            (1, true) => (
                "that seat too".to_owned(),
                "its mk1 plate or device record with --keys, or its seed",
            ),
            (1, false) => (
                format!("seat {}", own[0]),
                "its mk1 plate or device record with --keys, or its seed",
            ),
            (_, true) => (
                "those seats too".to_owned(),
                "their mk1 plates or device records with --keys, or their seeds",
            ),
            (_, false) => (
                format!("seats {}", own.join(", ")),
                "their mk1 plates or device records with --keys, or their seeds",
            ),
        };
        advice.push(format!("To check {seats}, add {their} with --seeds"));
    }
    let mut cards: Vec<&str> = others.iter().filter_map(|s| s.rsplit(' ').next()).collect();
    cards.dedup();
    for c in cards {
        advice.push(format!(
            "To check the seats of card {c}, run `mr verify` again with card {c} first and the others with --card, and give the seeds, or the mk1 plates or device records, of card {c}'s seats, and its `--seat-check` values where its kit notes give them; each run checks the seats of its first card"
        ));
    }
    format!(
        "verify: passed, but no plate, record or seed was compared at {}: a wrong or missing key plate there would not show here. {}",
        seats_named(unmet),
        advice.join(". ")
    )
}

/// `verify`'s pass when some given value was compared and another was
/// compared with nothing; a line or warning above names each such one.
const NOT_EVERYTHING_PASS: &str =
    "verify: passed, but not everything you gave was compared: the lines above name what was not";

/// `verify`'s pass when only cards after the first were compared with a
/// given value, and nothing proves the first card ([`digest_names_first`]).
const FIRST_CARD_PASS: &str = "verify: passed, but the first card itself was compared with nothing: add --digest with its card digest from your kit notes or the kit sheet it came with";

/// `verify`'s pass when values were given and one card, compared with none
/// of them; a line or warning above names each.
const CARD_NOTHING_PASS: &str = "verify: passed, but only the card itself was read: nothing you gave was compared with it. The lines above say why";

/// [`CARD_NOTHING_PASS`] for a run given several cards (`--card`).
const CARDS_NOTHING_PASS: &str = "verify: passed, but only the cards themselves were read: nothing you gave was compared with them. The lines above say why";

/// Whether a card of `others` proves the first card: a successor names its
/// predecessor by the predecessor's digest, which covers every byte of it,
/// so a first card reached from a compared card by such links alone is the
/// card that one names. An addendum names its parent's set id only, which a
/// changed card can keep, and nothing names a later card.
fn digest_names_first(
    ch: &mr_codec::chain::Chain,
    cards: &[mr_codec::card::Card],
    others: &std::collections::BTreeSet<usize>,
) -> bool {
    others.iter().any(|&c| {
        let mut at = ch.dup_of(c).unwrap_or(c);
        // No card links back to itself: at most one step per card.
        for _ in 0..cards.len() {
            if at == 0 {
                return true;
            }
            match ch.link_of(at) {
                Some(older) if cards[at].header.is_successor() => at = older,
                _ => return false,
            }
        }
        false
    })
}

/// The lines that name each of `keys` and `seeds`, compared with nothing,
/// that seating does not name: one that fills no seat of the first card,
/// but a seat of another ([`remove_other_cards_inputs`]), or a seat of the
/// first that no shape uses and whose report line says it is confirmed
/// (`silent`: a seed and a key there agree with each other).
fn nothing_compared_lines(
    f: &ChainFills,
    keys: &[&mr_codec::plates::KeyInput],
    seeds: &[&mr_codec::seeds::Seed],
    silent: &std::collections::BTreeSet<u8>,
) -> Vec<String> {
    let line = |what: String, fills: &dyn Fn(usize, usize) -> bool| {
        let seats = |c: usize| (0..f.cards[c].seat_letters.len()).filter(move |&i| fills(c, i));
        let own: Vec<usize> = seats(0).collect();
        let quiet = own.iter().find(|&&i| silent.contains(&(i as u8)));
        if !own.is_empty() && quiet.is_none() {
            return None;
        }
        let mut all: Vec<(usize, usize)> = (1..f.cards.len())
            .flat_map(|c| seats(c).map(move |i| (c, i)))
            .collect();
        all.extend(quiet.map(|&i| (0, i)));
        let keyless = |c: usize, i: usize| f.scs[c].keyed_xpub(i as u8).is_none();
        let used = all.iter().find(|&&(c, i)| f.uses(c, i) && keyless(c, i));
        // A seat a shape uses and its card keys: the input was set aside
        // there, and the line that says so names it.
        if used.is_none() && all.iter().any(|&(c, i)| f.uses(c, i)) {
            return None;
        }
        let &(_, i) = used.or(all.first())?;
        let digest = used.map(|&(c, _)| f.cards[c].digest().to_hex());
        Some(mr_codec::chain_text::input_checks_nothing(
            i as u8,
            &what,
            digest.as_deref(),
        ))
    };
    let of_keys = keys
        .iter()
        .filter_map(|k| line(k.label(), &|c, i| f.key_fills(c, i, k)));
    let of_seeds = seeds.iter().filter_map(|s| {
        line(format!("seed {}", s.position()), &|c, i| {
            f.seed_fills(c, i, s)
        })
    });
    of_keys.chain(of_seeds).collect()
}

/// `verify`'s pass when one card was given and compared with nothing.
const CARD_ONLY_PASS: &str = "verify: passed, but only the card itself was read: nothing was given to compare it with. To check that it is the right card, add --digest with the card digest from your kit notes";

/// [`CARD_ONLY_PASS`] for a run given several cards (`--card`).
const CARDS_ONLY_PASS: &str = "verify: passed, but only the cards themselves were read: nothing was given to compare them with. To check that the first is the right card, add --digest with its card digest from your kit notes";

/// How a chain run's cards read the given inputs (spec §5d *Verify's
/// seat-and-shape lines*): each card's seating view, origin paths and the
/// stubs of every card given.
struct ChainFills<'c> {
    cards: &'c [mr_codec::card::Card],
    network: Network,
    scs: Vec<mr_codec::seating::SeatingCard>,
    paths: Vec<Vec<bitcoin::bip32::DerivationPath>>,
    stubs: Vec<mr_codec::plates::CardStubSet>,
}

impl<'c> ChainFills<'c> {
    fn new(cards: &'c [mr_codec::card::Card], network: Network) -> Result<Self, Failure> {
        let scs: Vec<_> = (0..cards.len())
            .map(|c| crate::app::common::chain_seating_card(cards, c, network))
            .collect();
        let paths = scs
            .iter()
            .map(|sc| sc.paths())
            .collect::<Result<Vec<_>, _>>()?;
        let stubs = cards
            .iter()
            .map(mr_codec::plates::CardStubSet::of_card)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ChainFills {
            cards,
            network,
            scs,
            paths,
            stubs,
        })
    }

    /// Whether the seed fills seat `i` of card `c`: that seat has its
    /// letter and, on a card declaring the seat's fingerprint (not
    /// `00000000`), its master fingerprint is that one.
    fn seed_fills(&self, c: usize, i: usize, seed: &mr_codec::seeds::Seed) -> bool {
        self.cards[c].seat_letters.get(i) == Some(&seed.letter())
            && match self.scs[c].fingerprint(i as u8) {
                Some(fp) if fp.to_bytes() != [0u8; 4] => seed.master_fingerprint() == fp,
                _ => true,
            }
    }

    /// Whether the plate or record fills seat `i` of card `c`: its origin
    /// path is that seat's and, for a plate, some card given matches one of
    /// its stubs.
    fn key_fills(&self, c: usize, i: usize, key: &mr_codec::plates::KeyInput) -> bool {
        self.paths[c].get(i) == Some(&key.path)
            && match &key.source {
                mr_codec::plates::KeySource::Record => true,
                mr_codec::plates::KeySource::Plate { stubs } => {
                    self.stubs.iter().any(|s| s.matched_by(stubs))
                }
            }
    }

    /// Whether some shape of card `c` uses seat `i`; those shapes.
    fn shapes_using(&self, c: usize, i: usize) -> Vec<usize> {
        (0..self.cards[c].shape_count())
            .filter(|&k| {
                self.cards[c]
                    .shape(k)
                    .is_ok_and(|s| s.seats().contains(&(i as u8)))
            })
            .collect()
    }

    /// Whether some shape of card `c` uses seat `i`.
    fn uses(&self, c: usize, i: usize) -> bool {
        !self.shapes_using(c, i).is_empty()
    }

    /// Whether the values given for seat `i` of the first card were compared
    /// with another card that uses the same seat (its letter and origin
    /// path): `met` holds each key and seed at it, and one of them is that
    /// card's there, or, where the card has neither key nor fingerprint for
    /// the seat, was compared by its seat check.
    fn compared_elsewhere(
        &self,
        network: Network,
        i: u8,
        met: &Counted,
        keys: &[mr_codec::plates::KeyInput],
        seeds: &[mr_codec::seeds::Seed],
    ) -> Result<bool, Failure> {
        let at = usize::from(i);
        let mut found = false;
        for c in 1..self.cards.len() {
            let letter = self.cards[c].seat_letters.get(at);
            if letter != self.cards[0].seat_letters.get(at)
                || self.paths[c].get(at) != self.paths[0].get(at)
                || !self.uses(c, at)
            {
                continue;
            }
            let sc = &self.scs[c];
            let path = &self.paths[c][at];
            let xpub = sc.keyed_xpub(i);
            let slot = [mr_codec::plates::Slot {
                seat: i,
                path: path.clone(),
                fingerprint: sc.fingerprint(i),
            }];
            let bare = xpub.is_none() && slot[0].fingerprint.is_none();
            let alone = self.paths[c].iter().filter(|p| *p == path).count() == 1;
            for k in keys.iter().filter(|k| k.path == *path) {
                if !met.keys.contains(&k.position) {
                    return Ok(false);
                }
                found |= match xpub {
                    Some(x) => seat::same_xpub(&x, &k.xpub),
                    None => alone,
                };
            }
            let hot = sc.hot.filter(|h| Some(&h.child_letter) == letter);
            for s in seeds {
                let own = Some(&s.letter()) == letter;
                if !own && hot.is_none_or(|h| h.parent != s.letter()) {
                    continue;
                }
                if !met.seeds.contains(&s.position()) {
                    return Ok(false);
                }
                found |= bare && own || seat::is_at_one_of(sc, network, s, &slot)?;
            }
        }
        Ok(found)
    }
}

/// AT10 in a run given an addendum and another card, but not the addendum's
/// parent (spec §5d *The stub check across a chain*): a plate at a seat's
/// path of that addendum that carries no stub of a card given, but the key a
/// given card carries for a seat there (where none carries one, the master
/// fingerprint one declares), is the parent's plate, and right: the parent
/// card is asked for, never a new plate. Led by the addendum's place when it
/// is not the first card. Another such plate meets §2's stub check.
fn refuse_parents_plate(f: &ChainFills, keys: &crate::app::keys::Keys) -> Result<(), Failure> {
    use mr_codec::plates::{KeyInput, KeySource};
    let given = |k: &KeyInput| match &k.source {
        KeySource::Plate { stubs } => f.stubs.iter().any(|s| s.matched_by(stubs)),
        KeySource::Record => false,
    };
    // One that another plate at its path makes surplus is set aside, and one
    // without an origin fingerprint is refused for that (spec §4) where a
    // card declares fingerprints.
    let fps = f.scs.iter().any(|sc| sc.has_fingerprints());
    let failing: Vec<&KeyInput> = keys
        .inputs
        .iter()
        .filter(|k| k.is_plate() && !given(k) && (k.fingerprint.is_some() || !fps))
        .filter(|k| !keys.inputs.iter().any(|o| given(o) && o.path == k.path))
        .collect();
    let is_a_seats = |k: &KeyInput| {
        let at: Vec<(usize, u8)> = (0..f.cards.len())
            .flat_map(|c| (0..f.paths[c].len()).map(move |i| (c, i)))
            .filter(|&(c, i)| f.paths[c][i] == k.path)
            .map(|(c, i)| (c, i as u8))
            .collect();
        let xpubs: Vec<_> = at
            .iter()
            .filter_map(|&(c, i)| f.scs[c].keyed_xpub(i))
            .collect();
        if xpubs.is_empty() {
            at.iter()
                .filter_map(|&(c, i)| f.scs[c].fingerprint(i))
                .any(|d| d.to_bytes() != [0u8; 4] && k.fingerprint == Some(d))
        } else {
            xpubs.iter().any(|x| seat::same_xpub(x, &k.xpub))
        }
    };
    for c in (0..f.cards.len()).filter(|&c| f.scs[c].chain.parent_missing) {
        let seat = (0..f.paths[c].len()).find(|&i| {
            failing
                .iter()
                .any(|k| k.path == f.paths[c][i] && is_a_seats(k))
        });
        if let Some(i) = seat {
            let mut e = Failure::from(mr_codec::Error::AddendumPlateNoStub(i as u8));
            if c > 0 {
                e.message = format!("card {}: {}", c + 1, e.message);
            }
            return Err(e);
        }
    }
    Ok(())
}

/// What [`compare_other_cards_inputs`] compared.
struct Met {
    /// The cards, by run order.
    cards: std::collections::BTreeSet<usize>,
    /// The keys and seeds.
    counted: Counted,
    /// The seeds those cards took, one set aside there included.
    taken: std::collections::BTreeSet<usize>,
}

/// Spec §5d *Seating in a chain run*: a key or seed at no seat a shape of
/// the positional card uses, but at a seat a shape of another card uses, is
/// compared with that card's xpub there, and a different key refused, as
/// `verify` of that card alone does it ([`seat::compare_as_alone`]). A key
/// is at a seat by its origin path, a seed by its letter, the parent's for
/// the hot seat. At a seat the other card carries no xpub for, only a seed
/// whose master fingerprint is the one that card declares there counts as
/// compared; check ordinary seeds as on that card alone. At a hot seat the parent's child, or the child's own seed,
/// is compared with that fingerprint, and another one refused the same way.
fn compare_other_cards_inputs(
    f: &ChainFills,
    ch: &mr_codec::chain::Chain,
    network: Network,
    keys: &crate::app::keys::Keys,
    seeds: Option<&mr_codec::seeds::SeedSet>,
    r: &mut Report,
) -> Result<Met, Failure> {
    let mut met = Met {
        cards: Default::default(),
        counted: Counted::default(),
        taken: Default::default(),
    };
    let seats = |c: usize| (0..f.cards[c].seat_letters.len()).filter(move |&i| f.uses(c, i));
    let letter = |c: usize, i: usize| f.cards[c].seat_letters[i];
    let first: Vec<usize> = seats(0).collect();
    let seeds: Vec<&mr_codec::seeds::Seed> = seeds
        .iter()
        .flat_map(|s| &s.seeds)
        .filter(|s| {
            !first.iter().any(|&i| letter(0, i) == s.letter())
                && f.scs[0].hot.is_none_or(|h| h.parent != s.letter())
        })
        .collect();
    for c in (1..f.cards.len()).filter(|&c| ch.dup_of(c).is_none()) {
        let only: Vec<usize> = seats(c)
            .filter(|&i| !first.iter().any(|&j| f.paths[0][j] == f.paths[c][i]))
            .collect();
        let (keyed, keyless): (Vec<usize>, Vec<usize>) = only
            .into_iter()
            .partition(|&i| f.scs[c].keyed_xpub(i as u8).is_some());
        for s in &seeds {
            if keyless.iter().any(|&i| {
                f.seed_fills(c, i, s)
                    && f.scs[c].fingerprint(i as u8) == Some(s.master_fingerprint())
            }) {
                met.cards.insert(c);
                met.counted.seeds.insert(s.position());
                met.taken.insert(s.position());
            }
        }
        let mine: Vec<&mr_codec::plates::KeyInput> = keys
            .inputs
            .iter()
            .filter(|k| keyed.iter().any(|&i| f.paths[c][i] == k.path))
            .collect();
        // The hot seat, compared by its xpub or, where the card has none, by
        // the fingerprint it declares for the child: the parent's child, or
        // the child's own seed.
        let declared = |i: usize| {
            f.scs[c]
                .fingerprint(i as u8)
                .is_some_and(|fp| fp.to_bytes() != [0u8; 4])
        };
        let hot = f.scs[c].hot.filter(|h| {
            keyed.iter().any(|&i| letter(c, i) == h.child_letter)
                || keyless
                    .iter()
                    .any(|&i| letter(c, i) == h.child_letter && declared(i))
        });
        let its: Vec<mr_codec::seeds::Seed> = seeds
            .iter()
            .filter(|s| {
                hot.is_some_and(|h| [h.parent, h.child_letter].contains(&s.letter()))
                    || keyed.iter().any(|&i| letter(c, i) == s.letter())
                    || keyless.iter().any(|&i| {
                        declared(i)
                            && letter(c, i) == s.letter()
                            && f.scs[c].hot.is_none_or(|h| letter(c, i) != h.child_letter)
                    })
            })
            .map(|s| (*s).clone())
            .collect();
        if mine.is_empty() && its.is_empty() {
            continue;
        }
        met.taken.extend(its.iter().map(|s| s.position()));
        let given = crate::app::keys::Keys {
            bindings: keys
                .bindings
                .iter()
                .filter(|&(&i, p)| {
                    mine.iter().any(|k| {
                        k.position == *p && f.paths[c].get(usize::from(i)) == Some(&k.path)
                    })
                })
                .map(|(&i, &p)| (i, p))
                .collect(),
            inputs: mine.iter().map(|k| (*k).clone()).collect(),
            ..Default::default()
        };
        let set = (!its.is_empty()).then(|| mr_codec::seeds::SeedSet {
            seeds: its,
            ..Default::default()
        });
        let met_seeds = seat::compare_as_alone(f.cards, c, network, &given, set, r)?;
        // A key a shared path leaves to a seat with no xpub is not compared.
        let same = |k: &mr_codec::plates::KeyInput| {
            keyed.iter().any(|&i| {
                f.paths[c][i] == k.path
                    && f.scs[c]
                        .keyed_xpub(i as u8)
                        .is_some_and(|x| seat::same_xpub(&x, &k.xpub))
            })
        };
        let met_keys: Vec<usize> = given
            .inputs
            .iter()
            .filter(|k| same(k))
            .map(|k| k.position)
            .collect();
        if !met_seeds.is_empty() || !met_keys.is_empty() {
            met.cards.insert(c);
        }
        met.counted.keys.extend(met_keys);
        met.counted.seeds.extend(met_seeds);
    }
    Ok(met)
}

/// X5.1: a key not bound by `@i=` that fills no seat of the positional card
/// but fills a seat of another card given, and a seed whose letter is on no
/// seat of the positional card (and is not its hot parent's) but fills a
/// seat of another card or was compared with one (`met`, seed positions:
/// another card's hot parent), are removed from the run's inputs, to be
/// reported by AT12 (`Keys::inputs` keeps each key's position as typed).
fn remove_other_cards_inputs(
    f: &ChainFills,
    keys: &mut crate::app::keys::Keys,
    seeds: &mut Option<mr_codec::seeds::SeedSet>,
    met: &std::collections::BTreeSet<usize>,
) {
    let cards = f.cards;
    let m0 = cards[0].seat_letters.len();
    let elsewhere = |fills: &dyn Fn(usize, usize) -> bool| {
        (1..cards.len()).any(|c| (0..cards[c].seat_letters.len()).any(|i| fills(c, i)))
    };
    let bound: std::collections::BTreeSet<usize> = keys.bindings.values().copied().collect();
    keys.inputs.retain(|k| {
        bound.contains(&k.position)
            || (0..m0).any(|i| f.key_fills(0, i, k))
            || !elsewhere(&|c, i| f.key_fills(c, i, k))
    });
    if let Some(set) = seeds.as_mut() {
        let hot_parent = f.scs[0].hot.map(|h| h.parent);
        set.seeds.retain(|sd| {
            cards[0].seat_letters.contains(&sd.letter())
                || hot_parent == Some(sd.letter())
                || !(met.contains(&sd.position()) || elsewhere(&|c, i| f.seed_fills(c, i, sd)))
        });
    }
}

/// AT11 (spec §5d *Verify's seat-and-shape lines*): for each seat of the
/// positional card a given input fills, in ascending seat order, the shapes
/// of the card that use it.
fn at11_lines(card: &mr_codec::card::Card, seating: &mr_codec::seating::Seating) -> Vec<String> {
    (0..seating.seats.len())
        .filter(|&i| {
            seating.seats[i]
                .as_ref()
                .is_some_and(|f| f.filler != mr_codec::seating::Filler::PubkeysTlv)
                || seating.seed_seats.iter().any(|x| usize::from(x.seat) == i)
        })
        .map(|i| {
            let shapes: Vec<usize> = (0..card.shape_count())
                .filter(|&k| card.shape(k).is_ok_and(|s| s.seats().contains(&(i as u8))))
                .collect();
            mr_codec::chain_text::at11(
                i as u8,
                mr_codec::header::letter_char(card.seat_letters[i]),
                &shapes,
            )
        })
        .collect()
}

/// AT12's seat lines (spec §5d *Verify's seat-and-shape lines*), for a
/// chain run: per seat, per given input (seeds, then keys, as given before
/// the removal of X5.1), the live cards it fills the seat on, else the
/// retired ones; within a seat the "still live" lines first, then the
/// "replaced" lines, each by card in the order given, a line printed once.
fn at12_seat_lines(
    cards: &[mr_codec::card::Card],
    ch: &mr_codec::chain::Chain,
    network: Network,
    seeds_given: &[mr_codec::seeds::Seed],
    keys_given: &[mr_codec::plates::KeyInput],
) -> Result<Vec<String>, Failure> {
    let f = ChainFills::new(cards, network)?;
    let d = |c: usize| cards[c].digest().to_hex();
    let letter = |c: usize, i: usize| mr_codec::header::letter_char(cards[c].seat_letters[i]);
    let top = cards
        .iter()
        .map(|c| c.seat_letters.len())
        .max()
        .unwrap_or(0);
    let mut printed: Vec<String> = Vec::new();
    for i in 0..top {
        let mut live: Vec<(usize, String)> = Vec::new();
        let mut replaced: Vec<(usize, String)> = Vec::new();
        let fills_any = |g: usize, c: usize| {
            if g < seeds_given.len() {
                f.seed_fills(c, i, &seeds_given[g])
            } else {
                f.key_fills(c, i, &keys_given[g - seeds_given.len()])
            }
        };
        for g in 0..seeds_given.len() + keys_given.len() {
            let uses = |c: usize| {
                if i < cards[c].seat_letters.len() && fills_any(g, c) {
                    f.shapes_using(c, i)
                } else {
                    Vec::new()
                }
            };
            let lives: Vec<usize> = (0..cards.len())
                .filter(|&c| !ch.is_retired(c) && !uses(c).is_empty())
                .collect();
            for &c in &lives {
                live.push((
                    c,
                    mr_codec::chain_text::at12_still_live(i as u8, letter(c, i), &d(c), &uses(c)),
                ));
            }
            if lives.is_empty() {
                for c in (0..cards.len()).filter(|&c| ch.is_retired(c) && !uses(c).is_empty()) {
                    let base = ch.live_base_of(c).expect("a retired card has a live base");
                    replaced.push((
                        c,
                        mr_codec::chain_text::at12_replaced(i as u8, letter(c, i), &d(base), &d(c)),
                    ));
                }
            }
        }
        live.sort_by_key(|(c, _)| *c);
        replaced.sort_by_key(|(c, _)| *c);
        for (_, line) in live.into_iter().chain(replaced) {
            if !printed.contains(&line) {
                printed.push(line);
            }
        }
    }
    Ok(printed)
}

/// X4: the other cards' `--seat-check` values of a chain run, each checked
/// as a one-card run of its card checks it ([`seat::other_cards_checks`]).
fn other_card_seat_checks(
    cards: &[mr_codec::card::Card],
    all: &[mr_codec::seatcheck::CardChecks],
    network: Network,
    keys_given: &[mr_codec::plates::KeyInput],
    seeds_given: Option<&[mr_codec::seeds::Seed]>,
    r: &mut Report,
) -> Result<(Vec<seat::Tie>, seat::ComparedChecks), Failure> {
    if cards.len() > 1 {
        return seat::other_cards_checks(
            cards,
            all,
            network,
            SeatVerb::Verify,
            keys_given,
            seeds_given,
            r,
        );
    }
    Ok((Vec::new(), Default::default()))
}

/// The heir clause both forms of [`closing_line`] end with (spec §7
/// `verify`, review r204 M-1, M-2), its command with the card's network off
/// mainnet.
fn heir_fallback(network: Network) -> String {
    let on = network.off_main_flag();
    format!(
        "for a sealed or executor-mode heir's seat, the seat check printed by `mr verify MR1_CARD{on} --seeds - --keys KIT_PLATES \"HEIR_RECORD\"` (at its seeds prompt, KIT_SEEDS; HEIR_RECORD the record form of the xpub on the heir's seat-key line, brought from the heir's kit, and KIT_SEEDS and KIT_PLATES this kit's seeds and plates), or re-minted kit notes; a line with no fingerprint, on a card made with `--no-fingerprints`, gives the record `[00000000/PATH]XPUB`, 00000000 standing for the missing fingerprint)"
    )
}

/// `verify`'s closing line on a run that passes with untied seats (spec §7
/// `verify`, journeys r6 R6-1).
fn closing_line(untied: &[u8], network: Network) -> String {
    let heir = heir_fallback(network);
    if let [i] = untied {
        format!(
            "verify: passed, but seat @{i} is only filled: nothing on this card ties its key to this wallet; compare its seat check with its holder's, and give your kit notes' `--seat-check` value for it, or, for an extra plate, the value on its label (if they give none, the value `mr verify` with that seat's seed prints on its seed line, or on its device record's line (where this card declares no master fingerprint for that seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); {heir}"
        )
    } else {
        format!(
            "verify: passed, but seats {} are only filled: nothing on this card ties their keys to this wallet; compare their seat checks with their holders', and give your kit notes' `--seat-check` values for them, or, for extra plates, the values on their labels (if they give none, the values `mr verify` with those seats' seeds prints on their seed lines, or on their device records' lines (where this card declares no master fingerprint for a seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); {heir}",
            untied
                .iter()
                .map(|i| format!("@{i}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// The own-wallet field, which `--set-id` does not cover (spec §3).
fn own_wallet_line(marks: Option<&[OwnMark]>) -> String {
    let Some(marks) = marks else {
        return "own wallet: none (the card has no own-wallet field)".into();
    };
    let v: Vec<String> = marks
        .iter()
        .enumerate()
        .filter_map(|(i, m)| match m {
            OwnMark::Marked { open_consent } => Some(format!(
                "row {} (open-consent bit {})",
                i + 1,
                if *open_consent { "set" } else { "clear" }
            )),
            OwnMark::Unmarked => None,
        })
        .collect();
    if v.is_empty() {
        "own wallet: no row marked".into()
    } else {
        format!("own wallet: {}", v.join(", "))
    }
}

/// The most a `--seat-lines` file may hold (review N-5): a kit's lines are
/// a few hundred bytes each, so 1 MiB is far beyond any real file, and the
/// bound stops a device path that never ends.
const SEAT_LINES_MAX: u64 = 1 << 20;

/// Reads the `--seat-lines` file, refusing one over [`SEAT_LINES_MAX`]
/// (the read stops one byte past the bound, so no file is read whole).
fn read_capped(path: &std::path::Path) -> Result<zeroize::Zeroizing<String>, Failure> {
    use std::io::Read;
    let cannot =
        |e: std::io::Error| Failure::io(format!("`--seat-lines`: cannot read the file: {e}"));
    let mut buf = zeroize::Zeroizing::new(Vec::new());
    std::fs::File::open(path)
        .map_err(cannot)?
        .take(SEAT_LINES_MAX + 1)
        .read_to_end(&mut buf)
        .map_err(cannot)?;
    capped_text(buf)
}

/// [`read_capped`] for `--seat-lines -`: stdin, with the same cap.
fn read_capped_stdin() -> Result<zeroize::Zeroizing<String>, Failure> {
    let buf = crate::app::common::stdin_bytes(Some(SEAT_LINES_MAX))
        .map_err(|e| Failure::io(format!("`--seat-lines`: cannot read the file: {e}")))?;
    // Stdin is read to its end (FIX stdio contract D5).
    crate::app::common::note_stdin_whole_text("`--seat-lines`");
    capped_text(zeroize::Zeroizing::new(buf))
}

fn capped_text(buf: zeroize::Zeroizing<Vec<u8>>) -> Result<zeroize::Zeroizing<String>, Failure> {
    if buf.len() as u64 > SEAT_LINES_MAX {
        return Err(Failure::invalid(
            "`--seat-lines`: the file is over 1 MiB: give a kit's seat-key lines only",
        ));
    }
    // The file is a kit's seat-key lines (public), but the whole kit notes
    // may be given, so the text is held zeroising (review N-5).
    std::str::from_utf8(&buf)
        .map(|s| zeroize::Zeroizing::new(s.to_owned()))
        .map_err(|_| {
            Failure::invalid(
                "`--seat-lines`: cannot read the file: stream did not contain valid UTF-8",
            )
        })
}

#[cfg(test)]
mod grade_ver1_texts {
    use super::Compared;
    #[test]
    fn grade_ver1_single_and_mixed() {
        let c = Compared {
            by_xpub: 0,
            by_fp: 1,
            fp_only: vec![],
            mine_only: vec![2],
        };
        assert_eq!(
            c.qualification().unwrap(),
            "the md1 card was compared at seat @2 by fingerprint only: this card's xpub there is not checked, since the md1 card carries none; compare that seat's seat check with its holder's"
        );
        let c = Compared {
            by_xpub: 1,
            by_fp: 3,
            fp_only: vec![0, 3],
            mine_only: vec![1],
        };
        assert_eq!(
            c.qualification().unwrap(),
            "the md1 card was compared at seats @0, @1 and @3 by fingerprint only: the md1 card's xpubs at @0 and @3 are not checked, since this card carries none, and this card's xpub at @1 is not checked, since the md1 card carries none; compare those seats' seat checks with their holders'"
        );
        let c = Compared {
            by_xpub: 0,
            by_fp: 2,
            fp_only: vec![],
            mine_only: vec![],
        };
        assert_eq!(c.qualification(), None);
    }
}

/// FIX stdio contract D5, review I-1: `--seat-lines -` notes that stdin was
/// read to its end. One test per nextest process (first-wins `OnceLock`); a
/// terminal stdin notes nothing, so the test skips there.
#[cfg(test)]
mod seat_lines_stdin_whole_text {
    #[test]
    fn d5_seat_lines_dash_notes_whole_text() {
        use std::io::IsTerminal;
        crate::app::common::clear_noted_here();
        if std::io::stdin().is_terminal() {
            // Terminal stdin: nothing to assert (nextest and CI give a null stdin, so the assert always runs there).
            return;
        }
        let _ = super::read_capped_stdin();
        assert_eq!(
            crate::app::common::noted_here().as_deref(),
            Some("`--seat-lines`")
        );
    }
}
