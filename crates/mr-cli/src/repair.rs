//! `mr repair <mr1 strings>` (spec §3 string layer, §7): corrects up to 4
//! substitutions per string, atomically over a chunk set, printing every
//! corrected position. Its exit code is errata E105's: 0 clean, 16 when
//! something was corrected, plus 4 for a string that is not chunked (no
//! oracle), plus 2 when the strings are no card; 2 when the call fails.
//!
//! After a repair it reads the strings as `decode` would (errata E51 item
//! 12): a card gets its set id and digest and the next step, `mr verify
//! --digest` (spec §3 L4028-4029); strings that pass the checksum but are
//! no card are said to be so, and a lone chunk is named with the chunks
//! missing; a set with chunks missing is corrected chunk by chunk (errata
//! E105). One corrected string that is not chunked and is no card adds 2
//! (errata E105, the exit-code spec's decision 6): spec §3 L4026-4027's
//! vector corrects to a string that is no card and exits 22. Any other
//! result that is no card (a whole chunk set, a clean string) prints
//! nothing and exits 2.

use mr_codec::Network;

use crate::common::{Failure, Report};
use crate::exit_codes;

/// Runs `repair`.
pub fn run(strings: &[String], network: Network, r: &mut Report) -> Result<u8, Failure> {
    // A chunked card given in one quoted value is split into its strings,
    // as every other verb reads it (errata E54 R4-7 (b); journey J2 F3).
    let strings = crate::common::card_strings(strings);
    let strings = strings.as_slice();
    if let Some(f) = crate::common::lone_mr1(strings) {
        return Err(Failure {
            code: exit_codes::INVALID,
            ..f
        });
    }
    let mut rep = mr_codec::repair::repair_card(strings).map_err(|e| {
        let mut text = own_text(&e);
        // The length a character left out or added is counted against (spec
        // §3 `repair`, journeys round 6 fix-list items, item 3).
        if let Some(n) = crate::common::refused_length(strings, &e, |e| {
            matches!(e, mr_codec::Error::Uncorrectable)
        }) {
            text.push_str(&format!(
                "; the string has {n} characters, `mr1` included: compare them with {}",
                crate::common::KIT_LENGTH_POINTER
            ));
        }
        // The string layer's length refusals gain the tails every reader's
        // do (spec §3 *Card length*, item 5 (a)).
        if let Some(tail) = crate::common::length_tail(strings, &e) {
            text.push_str(&tail);
        }
        text.push_str(&crate::common::chunk_tail(strings, &e));
        Failure::invalid(text)
    })?;
    let given = crate::common::network_given();
    refuse_unread(&mut rep, network)?;
    let (lines, decodes) = card_check(&rep, network, given);
    // Errata E105 (decision 6 as ruled 2026-11-26): strings that are no
    // card, other than one corrected string that is not chunked, print
    // nothing: the line that says so is the refusal, exit 2.
    if !rep.prints(decodes) {
        let text = lines.join("; ");
        return Err(Failure::invalid(
            text.strip_prefix("warning: ").unwrap_or(&text).to_owned(),
        ));
    }
    crate::out::Sink::stdout().text(format_args!("{}", rep.render_text()));
    // Where 0 is (spec §3: positions are 0-indexed after `mr1`; errata E52
    // R2-S7). The report on stdout is the pinned vector text, so the note is
    // on stderr.
    if rep.corrected() {
        r.trailer.push(
            "note: string numbers and positions count from 0; a position is a character after the `mr1`"
                .to_owned(),
        );
    }
    r.trailer.extend(lines);
    Ok(rep.exit_code_with(decodes))
}

/// More than 4 errors can be corrected to another valid string.
const CAVEAT: &str = "`mr repair` corrects up to 4 substitutions per string, and a string with more errors can be corrected to another valid string";

/// The warning after a correction that no whole chunk set checks.
fn corrected_warning() -> String {
    format!("warning: {CAVEAT}: compare every corrected position with the engraving")
}

/// What the repaired strings are, as stderr lines (errata E51 item 12): a
/// card (its set id, digest and next step), one chunk of a chunked card, or
/// no card. The card is read without the network check, which `repair` has
/// no use for; the command printed carries `--network` as typed, else a
/// placeholder. With the lines, whether the strings are a card or chunks of
/// one (errata E105: a result that is no card adds 2 to the exit code).
fn card_check(
    rep: &mr_codec::repair::Repair,
    network: Network,
    given: bool,
) -> (Vec<String>, bool) {
    let fixed = rep.corrected();
    if let Some(e) = &rep.refused {
        let mut lines = vec![corrected_but(e)];
        let read = readable_strings(rep);
        if !read.is_empty() && read.len() < rep.strings.len() {
            // Reuse the ordinary warning for the readable subset. It is already
            // checksum-correct, so this cannot recurse into a corrected refusal.
            if let Ok(group) = mr_codec::repair::repair_card(&read) {
                if group.incomplete() || !group.decodes(network) {
                    lines.extend(card_check(&group, network, given).0);
                }
            }
        }
        return (lines, false);
    }
    // Two or more chunks of one set, chunks missing (errata E105): each was
    // corrected as a chunk; the card is checked when the set is whole.
    if let mr_codec::repair::Form::Chunks { count, missing } = &rep.form {
        if rep.strings.len() >= 2 && !missing.is_empty() {
            let mut have: Vec<u8> = (0..*count).filter(|i| !missing.contains(i)).collect();
            have.sort_unstable();
            let (noun, verb) = if missing.len() == 1 {
                ("chunk", "is")
            } else {
                ("chunks", "are")
            };
            let mut l = vec![format!(
                "warning: these strings are chunks {} of a {count}-chunk card (chunks are numbered from 0), not the whole card: {noun} {} {verb} missing; give all {count} chunks to one `mr repair` call to check the card",
                runs(&have),
                runs(missing)
            )];
            if fixed {
                l.push(corrected_warning());
            }
            return (l, true);
        }
    }
    let decoded = mr_codec::chunked::decode_strings(&rep.strings, network);
    let decodes = rep.incomplete() || decoded.is_ok();
    let lines = match decoded {
        Ok(card) => {
            // Placeholders in capitals, never `<…>`: pasted unedited, `<`
            // is a redirection in every shell (errata E51, the wallet
            // placeholder).
            let (net, say) = if given {
                (network.to_string(), "")
            } else {
                (
                    "NETWORK".to_owned(),
                    "NETWORK the card's network (as `--network` takes it), ",
                )
            };
            let mut l = vec![
                format!(
                    "the {}card decodes: set id {}, card digest {}",
                    if fixed { "repaired " } else { "" },
                    card.set_id().to_hex(),
                    card.digest().to_hex()
                ),
                format!(
                    "next: check it against the digest recorded for this card{}: `mr verify {} --network {net} --digest DIGEST`, {say}DIGEST the card digest recorded for it",
                    if fixed {
                        ", then engrave the corrected characters"
                    } else {
                        ""
                    },
                    rep.strings.join(" ")
                ),
            ];
            if fixed && rep.form == mr_codec::repair::Form::Single {
                l.insert(1, corrected_warning());
            }
            l
        }
        Err(mr_codec::Error::LoneChunk { index, count }) => {
            let missing: Vec<u8> = (0..count).filter(|i| *i != index).collect();
            let (noun, verb) = if missing.len() == 1 {
                ("chunk", "is")
            } else {
                ("chunks", "are")
            };
            let mut l = vec![format!(
                "warning: this string is chunk {index} of a {count}-chunk card (chunks are numbered from 0), not a card on its own: {noun} {} {verb} missing; give all {count} chunks to one `mr repair` call",
                runs(&missing)
            )];
            if fixed {
                l.push(corrected_warning());
            }
            l
        }
        Err(e) if unread(&e) => vec![own_text(&e)],
        Err(e) => {
            let one = rep.strings.len() == 1;
            let what = match (one, fixed) {
                (true, true) => "the corrected string passes",
                (true, false) => "the string passes",
                (false, true) => "the corrected strings pass",
                (false, false) => "the strings pass",
            };
            // A card whose purpose field does not read as 270028 is a
            // pre-release card or a damaged one, never an engraving to
            // check: the refusal says to re-mint it (errata E55 R5-3).
            // A header that ends inside the purpose number field is the third
            // form of it (errata E56 "Nits batch B"; journey J7 N-6).
            let truncated = matches!(
                e,
                mr_codec::Error::HeaderTruncated(mr_codec::header::PURPOSE_FIELD)
            );
            let pre_release = truncated
                || matches!(
                    e,
                    mr_codec::Error::PurposeNumber(_)
                        | mr_codec::Error::NonMinimalVarint(mr_codec::header::PURPOSE_FIELD)
                );
            // The caveat stays when characters were changed: more than 4
            // errors can be corrected to another valid string (review r1 M2).
            let caveat = CAVEAT;
            let check = if pre_release && fixed {
                format!(": {caveat}")
            } else if pre_release {
                String::new()
            } else {
                format!(
                    ": check {} character by character against the engraving: {caveat}",
                    if one { "it" } else { "them" },
                )
            };
            vec![format!(
                "warning: {what} the checksum but {} not a card ({}){check}",
                if one { "is" } else { "are" },
                own_text(&e),
            )]
        }
    };
    (lines, decodes)
}

/// Whether a refusal is of a version or a field this release does not read:
/// no advice follows it, for the string may be a sound card of another
/// release.
fn unread(e: &mr_codec::Error) -> bool {
    use mr_codec::Error as E;
    match e {
        E::InString { error, .. } => unread(error),
        E::UnknownVersion(_)
        | E::VersionDisagrees { .. }
        | E::UnknownMd1Version(_)
        | E::UnknownTlv(_) => true,
        _ => false,
    }
}

/// The line under corrected strings that are not read.
fn corrected_but(e: &mr_codec::Error) -> String {
    let e = match e {
        mr_codec::Error::InString { error, .. } => error,
        e => e,
    };
    format!("mr: repair: corrected, but {}", own_text(e))
}

fn readable_strings(rep: &mr_codec::repair::Repair) -> Vec<&String> {
    rep.strings
        .iter()
        .filter(|s| {
            mr_codec::codex32::unwrap(s)
                .is_ok_and(|d| d.first() == Some(&mr_codec::layout::VERSION))
        })
        .collect()
}

/// A corrected card that is not read for its version or a field is printed
/// with that reason. Strings of a read version beside a string that is not
/// read are still a card or refused: a whole set of them that is no card
/// fails the call, as it does alone.
fn refuse_unread(rep: &mut mr_codec::repair::Repair, network: Network) -> Result<(), Failure> {
    if !rep.corrected() {
        return Ok(());
    }
    if rep.refused.is_none() {
        match mr_codec::chunked::decode_strings(&rep.strings, network) {
            Err(e) if unread(&e) => rep.refused = Some(e),
            _ => {}
        }
        return Ok(());
    }
    let read = readable_strings(rep);
    if read.len() < 2 || mr_codec::chunked::check_set(&read).is_err() {
        return Ok(());
    }
    match mr_codec::chunked::decode_strings(&read, network) {
        Err(e) if !unread(&e) => Err(Failure::invalid(format!(
            "the strings pass the checksum but are not a card ({}): check the readable strings character by character against the engraving",
            own_text(&e)
        ))),
        _ => Ok(()),
    }
}

/// A refusal's public text, said inside `mr repair`: the numbering note
/// does not point at the verb it is in (errata E56 "Nits batch B"; journey
/// J7 N-1).
fn own_text(e: &mr_codec::Error) -> String {
    crate::common::public_text(e).replace(", as in `mr repair`)", ")")
}

/// Sorted numbers as runs: "1", "1-8", "0, 2-5".
fn runs(v: &[u8]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        out.push(if j == i {
            v[i].to_string()
        } else {
            format!("{}-{}", v[i], v[j])
        });
        i = j + 1;
    }
    out.join(", ")
}
