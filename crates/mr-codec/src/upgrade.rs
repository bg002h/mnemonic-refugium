//! `upgrade`'s library half (spec §7 `upgrade`; plan M13b): reading the
//! md1 card, the refusals that make an upgrade unambiguous, the payload the
//! new card embeds, the (0, 0) equality proof and the seating witness.
//!
//! **Reading** ([`read_md1`]): one md1 string or a chunk set, decoded by
//! md-codec's strict decoder, with the input's payload bits kept so the
//! caller can say whether P differs from them (spec §7: "when P differs
//! from the input bits … `upgrade` says so").
//!
//! **Admission** ([`admit`]), in this order (errata E48): a placeholder
//! repeated in the md1 tree, before any miniscript parse, with the lexer's
//! text (spec §7 `create`, r44 M-1); a hash fragment, with `create`'s text
//! and no override (spec §4, r45 M-2); the md1 version `mr` reads; a TLV
//! tag outside §3's closed set, named; the use site `/<0;1>/*`; and
//! origin paths that are the Refugium path convention written out, which
//! the card writes as the flag and the rounds (spec §3), refused when their
//! coin type is another network's, naming both causes. The unspecified
//! origin ("supply on restore") is refused by the strict decode itself. Then
//! a mixed md1, whose Fingerprints TLV declares fingerprints for some seats
//! only, refused naming them, plainly (spec PR 67 (10); JF8 Part F's A2
//! fold).
//!
//! Every other §4 admission rule is the card's: the new card is encoded
//! and decoded through the whole checklist before anything is printed.

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;
use md_codec::bitstream::BitReader;
use md_codec::chunk::ChunkHeader;
use miniscript::ForEachKey;
use miniscript::descriptor::{Descriptor as MsDescriptor, DescriptorPublicKey};

use crate::card::{self, BitRun, Card};
use crate::header::SeatRound;
use crate::{Error, Network};

/// The md1 card `upgrade` was given: its decoded payload and the bits it
/// was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md1Input {
    /// The payload as md-codec's strict decoder reads it.
    pub descriptor: Descriptor,
    /// Whether its bits are exactly md-codec's unadmitted re-serialisation
    /// of the payload followed by the zero padding its form writes (0 to 4
    /// bits for one string, 0 to 7 for a chunk set).
    pub canonical: bool,
    /// Whether it was a chunk set.
    pub chunked: bool,
    /// For a chunk set, whether its strings are exactly those md-codec's
    /// `split` frames from its own bytes: the chunk count `split` chooses,
    /// each chunk's byte length, and each chunk string as `wrap_payload`
    /// writes it, header and all (so no other slices, and no other padding
    /// in a chunk: no non-zero bit and no surplus symbol). True for one
    /// string (spec §6 "Upgrade and old md1 copies", build readings of PR
    /// 50, item 2).
    pub split_framed: bool,
}

/// md-codec's error on the md1 input, with no quoted part (errata E47: an
/// md1 string is public, but a decode error may quote a part of it that
/// is not).
fn md1_err(e: md_codec::Error) -> Error {
    match e {
        md_codec::Error::MissingExplicitOrigin { idx } => Error::Md1OriginUnspecified(idx),
        md_codec::Error::WireVersionMismatch { got } => Error::UnknownMd1Version(got),
        md_codec::Error::VersionDisagrees { outer, inner } => {
            Error::Md1VersionDisagrees { outer, inner }
        }
        md_codec::Error::UnknownTlv { tag } => Error::UnknownTlv(tag),
        e => Error::Md1Unreadable(quiet(&e.to_string())),
    }
}

/// `t` with every quoted part left out.
fn quiet(t: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    for c in t.chars() {
        if c == '"' || c == '\'' || c == '`' {
            if !quoted {
                out.push('…');
            }
            quoted = !quoted;
            continue;
        }
        if !quoted {
            out.push(c);
        }
    }
    out
}

/// The chunk sets among md1 `strings` (errata E54 R4-7): each set's id,
/// its string count and the indexes given, in order of first appearance. A
/// string that is not a chunk, or does not read, is left out.
pub fn md1_chunk_sets(strings: &[&str]) -> Vec<(u32, u8, Vec<u8>)> {
    let mut out: Vec<(u32, u8, Vec<u8>)> = Vec::new();
    for s in strings {
        let Ok((b, n)) = md_codec::codex32::unwrap_string(s) else {
            continue;
        };
        if b.first().is_none_or(|b| (b >> 2) & 1 != 1) {
            continue;
        }
        let mut r = BitReader::with_bit_limit(&b, n);
        let Ok(h) = ChunkHeader::read(&mut r) else {
            continue;
        };
        match out.iter_mut().find(|(id, _, _)| *id == h.chunk_set_id) {
            Some((_, _, have)) => have.push(h.index),
            None => out.push((h.chunk_set_id, h.count, vec![h.index])),
        }
    }
    out
}

/// The version of a string's payload bytes (its first 5 bits), when it is not
/// one md-codec reads.
fn unread_version(bytes: &[u8]) -> Option<u8> {
    bytes
        .first()
        .map(|b| b >> 3)
        .filter(|&v| !md_codec::Header::is_supported_version(v))
}

/// How many md1 cards `strings` make: its chunk sets
/// ([`md1_chunk_sets`]) and each string that decodes and is no chunk. A
/// string that does not decode (a damaged one), or whose version is not read,
/// counts for nothing, so the
/// reader's own checksum error is the one reported (errata E54 R4-7 and
/// "Minors review fold r1" M1).
pub fn md1_card_count(strings: &[&str]) -> usize {
    let chunked: usize = md1_chunk_sets(strings)
        .iter()
        .map(|(_, _, have)| have.len())
        .sum();
    let decoding = strings
        .iter()
        .filter(|s| {
            md_codec::codex32::unwrap_string(s).is_ok_and(|(b, _)| unread_version(&b).is_none())
        })
        .count();
    md1_chunk_sets(strings).len() + decoding.saturating_sub(chunked)
}

/// Reads an md1 card: one string, or every string of a chunk set (spec §7
/// `upgrade <md1 card>`). Refuses what md-codec's strict decoder refuses; an
/// unresolved origin is [`Error::Md1OriginUnspecified`].
pub fn read_md1(strings: &[&str]) -> Result<Md1Input, Error> {
    let first = strings
        .first()
        .ok_or(Error::Md1Unreadable("no string".into()))?;
    let (bytes0, bits0) = md_codec::codex32::unwrap_string(first).map_err(md1_err)?;
    // Every string's version before any chunk flag or set rule: after the
    // checksums, the first version not read is the refusal (the version rule).
    let read = strings
        .iter()
        .map(|s| md_codec::codex32::unwrap_string(s).map_err(md1_err))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(v) = read.iter().find_map(|(b, _)| unread_version(b)) {
        return Err(Error::UnknownMd1Version(v));
    }
    let chunked = bytes0.first().is_some_and(|b| (b >> 2) & 1 == 1);
    let mut split_framed = true;
    let (bytes, bit_len, pad_max) = if chunked {
        let mut parts: Vec<(ChunkHeader, Vec<u8>, String)> = Vec::with_capacity(strings.len());
        for s in strings {
            let (b, n) = md_codec::codex32::unwrap_string(s).map_err(md1_err)?;
            let mut r = BitReader::with_bit_limit(&b, n);
            let h = ChunkHeader::read(&mut r).map_err(md1_err)?;
            let count = n.saturating_sub(38) / 8;
            let mut v = Vec::with_capacity(count);
            for _ in 0..count {
                v.push(r.read_bits(8).map_err(md1_err)? as u8);
            }
            let text = crate::codex32::strip_separators(s).to_ascii_lowercase();
            parts.push((h, v, text));
        }
        // The chunk set's own checks (one set, every index once, its id).
        md_codec::chunk::reassemble(strings).map_err(md1_err)?;
        parts.sort_by_key(|(h, _, _)| h.index);
        let all: Vec<u8> = parts
            .iter()
            .flat_map(|(_, v, _)| v.iter().copied())
            .collect();
        split_framed = split_frames(&all, &parts);
        let n = all.len() * 8;
        (all, n, 7)
    } else {
        if strings.len() > 1 {
            // A string that does not decode is the reader's checksum error,
            // as `md1_card_count` counts only decoding strings (errata E54
            // "Minors review fold r2" M-b).
            for s in strings {
                md_codec::codex32::unwrap_string(s).map_err(md1_err)?;
            }
            return Err(Error::Md1Unreadable(
                "several strings that are not one chunk set".into(),
            ));
        }
        (bytes0, bits0, 4)
    };
    let run = BitRun::new(&bytes, bit_len)?;
    card::md1_version(&run)?;
    let descriptor = md_codec::decode_payload(&bytes, bit_len).map_err(md1_err)?;
    let (pb, pn) = md_codec::encode_payload_unadmitted(&descriptor).map_err(md1_err)?;
    let p = BitRun::new(&pb, pn)?;
    let canonical = run.starts_with(&p)
        && run.bit_len() - p.bit_len() <= pad_max
        && (p.bit_len()..run.bit_len()).all(|i| run.bit(i) == Some(false));
    Ok(Md1Input {
        descriptor,
        canonical,
        chunked,
        split_framed,
    })
}

/// Whether a chunk set's `parts` (each chunk's header, its payload bytes
/// and its string, separators left out, lower case, in index order) are
/// what md-codec's `split` frames from `all`, their bytes in order: the
/// count it chooses (one chunk per 320 payload bits), its byte slices, and
/// each string exactly as `wrap_payload` writes the chunk ([`Md1Input::split_framed`]).
fn split_frames(all: &[u8], parts: &[(ChunkHeader, Vec<u8>, String)]) -> bool {
    let count = (all.len() * 8)
        .div_ceil(md_codec::chunk::SINGLE_STRING_PAYLOAD_BIT_LIMIT)
        .max(1);
    if parts.len() != count {
        return false;
    }
    let per = all.len().div_ceil(count);
    parts.iter().enumerate().all(|(i, (h, v, text))| {
        let start = (i * per).min(all.len());
        let end = ((i + 1) * per).min(all.len());
        if usize::from(h.count) != count || usize::from(h.index) != i || v[..] != all[start..end] {
            return false;
        }
        let mut w = md_codec::bitstream::BitWriter::new();
        if h.write(&mut w).is_err() {
            return false;
        }
        for b in v {
            w.write_bits(u64::from(*b), 8);
        }
        md_codec::codex32::wrap_payload(&w.into_bytes(), 38 + 8 * v.len()).is_ok_and(|x| x == *text)
    })
}

/// An md1 card `upgrade` admits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    /// The md1 payload (its TLVs as given).
    pub descriptor: Descriptor,
    /// Each stored seat's resolved origin path.
    pub paths: Vec<DerivationPath>,
    /// The rounds when the paths are the path convention written out (the
    /// card then sets the flag, spec §3); `None` otherwise.
    pub convention: Option<Vec<u32>>,
    /// The seats the md1's Pubkeys TLV keys, with their xpubs.
    pub keyed: Vec<(u8, Xpub)>,
    /// The md1's Fingerprints TLV, by stored seat, when it has one.
    pub fingerprints: Option<Vec<Option<Fingerprint>>>,
}

impl Admitted {
    /// The number of seats.
    pub fn n(&self) -> u8 {
        self.descriptor.n
    }

    /// Whether the Pubkeys TLV keys every seat.
    pub fn fully_keyed(&self) -> bool {
        self.keyed.len() == usize::from(self.n())
    }

    /// Seat `i`'s xpub from the Pubkeys TLV.
    pub fn keyed_xpub(&self, i: u8) -> Option<Xpub> {
        self.keyed.iter().find(|(s, _)| *s == i).map(|(_, x)| *x)
    }

    /// Seat `i`'s fingerprint from the md1's Fingerprints TLV.
    pub fn fingerprint(&self, i: u8) -> Option<Fingerprint> {
        self.fingerprints
            .as_ref()
            .and_then(|v| v.get(usize::from(i)).copied().flatten())
    }

    /// The rounds field the card writes under the convention: seats with a
    /// round above 0.
    pub fn rounds_field(&self) -> Option<Vec<SeatRound>> {
        let r = self.convention.as_ref()?;
        let v: Vec<SeatRound> = r
            .iter()
            .enumerate()
            .filter(|(_, r)| **r > 0)
            .map(|(i, r)| SeatRound {
                seat: i as u8,
                round: *r,
            })
            .collect();
        (!v.is_empty()).then_some(v)
    }
}

/// The admission of an md1 card for `upgrade` on `network`, in the order
/// of the module doc.
pub fn admit(input: &Md1Input, network: Network) -> Result<Admitted, Error> {
    let d = &input.descriptor;
    card::check_repeated_placeholder(&d.tree)?;
    if let Some(f) = crate::template::hash_fragment_in_tree(&d.tree) {
        return Err(Error::HashFragment(f));
    }
    if d.tlv.use_site_path_overrides.is_some() {
        return Err(Error::UseSiteOverrideTlv);
    }
    if let Some((tag, _, _)) = d.tlv.unknown.first() {
        return Err(Error::UnknownTlv(*tag));
    }
    if d.use_site_path != md_codec::use_site_path::UseSitePath::standard_multipath() {
        return Err(Error::UseSiteNotStandard(card::use_site_text(
            &d.use_site_path,
        )));
    }
    let resolved = card::resolved_paths(d)?;
    let convention = match card::convention_form(d)? {
        None => None,
        Some((coin, rounds)) => {
            if coin != network.coin_type() {
                return Err(Error::Md1ConventionOtherNetwork {
                    coin,
                    network: network.to_string(),
                });
            }
            Some(rounds)
        }
    };
    let keyed = d
        .tlv
        .pubkeys
        .iter()
        .flatten()
        .map(|(i, b)| {
            let path = crate::hot::derivation_path(&resolved[usize::from(*i)]);
            Ok((*i, keyed_xpub(b, &path, network)?))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let fingerprints: Option<Vec<Option<Fingerprint>>> = d.tlv.fingerprints.as_ref().map(|v| {
        (0..d.n)
            .map(|i| {
                v.iter()
                    .find(|(k, _)| *k == i)
                    .map(|(_, f)| Fingerprint::from(*f))
            })
            .collect()
    });
    // A mixed md1, whose Fingerprints TLV declares fingerprints for some
    // seats only, is refused, naming the seats it leaves out and the ones it
    // declares (spec §5c *Fingerprints on every card*, §7 `upgrade`'s order
    // of admission: after the path convention's network and the unspecified
    // origin; spec PR 67 (10), ruled "Refuse mixed md1"), ending with the
    // seat-key pointer (spec fold "Seat advice simplified"): md's route,
    // followed at a keyed seat holding another seed's key, issued a wrong
    // card.
    if let Some(v) = &fingerprints {
        let (declared, missing): (Vec<u8>, Vec<u8>) =
            (0..d.n).partition(|&i| v[usize::from(i)].is_some());
        if !missing.is_empty() {
            return Err(Error::Md1FingerprintsMixed {
                seats: missing,
                declared,
            });
        }
    }
    Ok(Admitted {
        descriptor: d.clone(),
        paths: resolved.iter().map(crate::hot::derivation_path).collect(),
        convention,
        keyed,
        fingerprints,
    })
}

/// \<the md route\> (spec §5c *If a seat's key is in doubt*), printed only by
/// the kept texts whose fingerprints `mr` proves (§4 *A seed that disproves
/// a declared fingerprint* in `upgrade`, and the derived hot child's form;
/// restored from build `d5e3616f` by the spec fold "Seat advice
/// simplified"): `md encode "TEMPLATE" --key @i=XPUB_i --fingerprint
/// @i=FP_i … --network <md-net>`, TEMPLATE double-quoted and left for the
/// user to fill in from `md inspect`, one `--key` per seat the md1 keys
/// (`keyed`, its xpub filled in for `network`; none for a seat it does not
/// key), and one `--fingerprint` per seat, `fps`'s value filled in; ended by
/// `--accept-coin-type-mismatch` when one of the md1's `paths` carries the
/// other network's coin type, which `md encode` refuses without it.
pub fn md_route(
    keyed: &[(u8, Xpub)],
    fps: &[Fingerprint],
    paths: &[DerivationPath],
    network: Network,
) -> String {
    let coin = if paths
        .iter()
        .any(|p| crate::plates::coin_of(p).is_some_and(|c| c != network.coin_type()))
    {
        " --accept-coin-type-mismatch"
    } else {
        ""
    };
    let mut args = String::new();
    for (i, fp) in fps.iter().enumerate() {
        if let Some((_, x)) = keyed.iter().find(|(s, _)| usize::from(*s) == i) {
            args.push_str(&format!(" --key @{i}={x}"));
        }
        args.push_str(&format!(" --fingerprint @{i}={fp}"));
    }
    let md_net = match network {
        Network::Main => "mainnet",
        n => n.as_str(),
    };
    format!(
        "`md inspect MD1_STRINGS` prints its template and each seat's origin path, and `md encode \"TEMPLATE\"{args} --network {md_net}{coin}` re-encodes it, MD1_STRINGS the md1's strings, TEMPLATE the template `md inspect` prints with each `@i` followed by seat @i's origin path as its `origins:` line prints it, without the `m/` and without a bracketed fingerprint (`@0/48'/0'/0'/2'/<0;1>/*`), in double quotes, since a `'` ends a single-quoted word, XPUB_i the xpub the md1 carries for seat @i, filled in by `mr` for the run's network (no `--key` for a seat the md1 does not key), and FP_i that seat's master fingerprint, filled in by `mr`; re-encoding changes no script and moves no funds"
    )
}

/// A Pubkeys TLV entry as the xpub at `path` (depth and child number from
/// the path, parent fingerprint 0, as md-codec assembles it).
fn keyed_xpub(entry: &[u8; 65], path: &DerivationPath, network: Network) -> Result<Xpub, Error> {
    let bad = |e: String| Error::Md1Unreadable(format!("a Pubkeys TLV entry: {}", quiet(&e)));
    let public_key =
        bitcoin::secp256k1::PublicKey::from_slice(&entry[32..]).map_err(|e| bad(e.to_string()))?;
    let mut cc = [0u8; 32];
    cc.copy_from_slice(&entry[..32]);
    let steps: Vec<_> = path.into_iter().copied().collect();
    Ok(Xpub {
        network: network.to_bitcoin().into(),
        depth: steps.len() as u8,
        parent_fingerprint: Fingerprint::default(),
        child_number: steps
            .last()
            .copied()
            .unwrap_or(bitcoin::bip32::ChildNumber::Normal { index: 0 }),
        public_key,
        chain_code: bitcoin::bip32::ChainCode::from(cc),
    })
}

/// Writes `d`'s origin paths in the one form a card of `upgrade` holds
/// (spec §3 *Cards without the convention*): each key's resolved path
/// written out, once for all where they are equal, else one for each key,
/// and no OriginPathOverrides TLV. md1 spells one wallet's paths in several
/// ways, and a set id covers the payload, so without this one wallet would
/// make cards that differ.
fn one_path_form(d: &mut Descriptor) -> Result<(), Error> {
    let paths = card::resolved_paths(d)?;
    d.path_decl.paths = match paths.split_first() {
        Some((first, rest)) if rest.iter().all(|p| p == first) => {
            md_codec::PathDeclPaths::Shared(first.clone())
        }
        _ => md_codec::PathDeclPaths::Divergent(paths),
    };
    d.tlv.origin_path_overrides = None;
    Ok(())
}

/// The payload the new card embeds (spec §7 `upgrade`): the md1's decoded
/// payload, with the convention's paths (and no OriginPathOverrides TLV)
/// when its paths are the convention written out, else its origin paths in
/// one form ([`one_path_form`]), and the Fingerprints TLV `add` when the md1
/// lacked one.
pub fn payload(
    md1: &Admitted,
    add: Option<&[Fingerprint]>,
    network: Network,
) -> Result<Descriptor, Error> {
    let mut d = md1.descriptor.clone();
    if md1.convention.is_some() {
        let r = md1.rounds_field();
        d = card::with_convention_paths(&d, r.as_deref(), network)?;
        d.tlv.origin_path_overrides = None;
    } else {
        one_path_form(&mut d)?;
    }
    if let Some(fps) = add {
        if d.tlv.fingerprints.is_none() {
            d.tlv.fingerprints = Some(
                fps.iter()
                    .enumerate()
                    .map(|(i, f)| (i as u8, f.to_bytes()))
                    .collect(),
            );
        }
    }
    Ok(d)
}

/// Why P differs from the md1's input bits (spec §7 `upgrade`, errata
/// E48): each cause, in a fixed order; none when P equals them.
pub fn p_differs(input: &Md1Input, md1: &Admitted, fingerprints_added: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    if md1.convention.is_some() {
        out.push(
            "the path convention's flag, purpose number and rounds replace its origin paths (§3)",
        );
    } else {
        let mut d = md1.descriptor.clone();
        if one_path_form(&mut d).is_ok() && d != md1.descriptor {
            out.push(
                "its origin paths are written in the one form `upgrade` writes (the shared path where all are equal, else one path for each seat)",
            );
        }
    }
    if fingerprints_added {
        out.push("a Fingerprints TLV is added");
    }
    if !input.canonical {
        out.push(
            "its bits are not md-codec's canonical encoding of its payload (e.g. a non-minimal varint), and P is",
        );
    }
    out
}

/// The keep line's cause: the given md1 declares its origin paths in
/// another form than the printed one (spec §6 "Upgrade and old md1
/// copies", build readings of PR 50, item 2).
pub const KEEP_CAUSE_PATHS: &str = "your card declares its origin paths in another form";

/// The keep line's cause: the given md1's bits are not md-codec's
/// canonical encoding of its payload.
pub const KEEP_CAUSE_BITS: &str =
    "your card's bits are not md-codec's canonical encoding of its payload";

/// The keep line's cause: the given md1's chunking.
pub const KEEP_CAUSE_CHUNKING: &str = "the chunking";

/// The causes of `upgrade`'s keep line (spec §6 "Upgrade and old md1
/// copies", build readings of PR 50, item 2), in this order: the paths
/// (only when P⁺ writes the seats' origin paths in another form than the
/// given md1, `payload(md1, None, network)` ≠ the md1's payload), the bits
/// ([`Md1Input::canonical`]), then the chunking, when the `given` strings
/// differ from the `printed` ones (separators left out, any case), the
/// given md1 is a chunk set, and either the printed md1 is one string or
/// the given strings are not `split`'s framing ([`Md1Input::split_framed`]).
/// The added Fingerprints TLV is the keep line's other form, not a cause.
pub fn keep_causes(
    given: &[&str],
    input: &Md1Input,
    md1: &Admitted,
    printed: &[String],
    network: Network,
) -> Result<Vec<&'static str>, Error> {
    let mut out = Vec::new();
    if payload(md1, None, network)? != md1.descriptor {
        out.push(KEEP_CAUSE_PATHS);
    }
    if !input.canonical {
        out.push(KEEP_CAUSE_BITS);
    }
    let norm = |s: &str| crate::codex32::strip_separators(s).to_ascii_lowercase();
    let g: std::collections::BTreeSet<String> = given.iter().map(|s| norm(s)).collect();
    let p: std::collections::BTreeSet<String> = printed.iter().map(|s| norm(s)).collect();
    if g != p && input.chunked && (printed.len() == 1 || !input.split_framed) {
        out.push(KEEP_CAUSE_CHUNKING);
    }
    Ok(out)
}

/// The (0, 0) proof (spec §7 `upgrade`): the identities it compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZeroZero {
    /// The template id (hex), the md1's and member (0, 0)'s.
    pub template_id: String,
    /// The md1's policy id (hex).
    pub md1_policy_id: String,
    /// Member (0, 0)'s policy id (hex), as the new card carries it.
    pub card_policy_id: String,
}

fn hex(b: &[u8]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(b)
}

/// Spec §7 `upgrade`: "proves member (0, 0) decodes to the same descriptor
/// as the given md1 wallet (same template id, and the same policy id unless
/// `upgrade` added fingerprints)". Member (0, 0)'s tree must be the md1's,
/// its use site `/<0;1>/*`, its template id the md1's, and its policy id
/// the md1's unless `fingerprints_added`. Refuses otherwise
/// ([`Error::Upgrade00Mismatch`], naming what differs).
pub fn check_00(md1: &Descriptor, c: &Card, fingerprints_added: bool) -> Result<ZeroZero, Error> {
    let m = c.evaluator().member(0, 0)?;
    let tree = crate::render::renderable_tree(&m)?;
    let d = c.descriptor();
    if *tree != md1.tree || d.tree != md1.tree {
        return Err(Error::Upgrade00Mismatch("its script tree".into()));
    }
    if d.use_site_path != md1.use_site_path {
        return Err(Error::Upgrade00Mismatch("its use-site path".into()));
    }
    let tid = |x: &Descriptor| {
        md_codec::identity::compute_wallet_descriptor_template_id(x)
            .map(|i| hex(i.as_bytes()))
            .map_err(|e| Error::Md(e.to_string()))
    };
    let pid = |x: &Descriptor| {
        md_codec::compute_wallet_policy_id(x)
            .map(|i| hex(i.as_bytes()))
            .map_err(|e| Error::Md(e.to_string()))
    };
    let (t0, t1) = (tid(md1)?, tid(d)?);
    if t0 != t1 {
        return Err(Error::Upgrade00Mismatch("its template id".into()));
    }
    if card::resolved_paths(md1)? != card::resolved_paths(d)? {
        return Err(Error::Upgrade00Mismatch("its origin paths".into()));
    }
    let (p0, p1) = (pid(md1)?, pid(d)?);
    if !fingerprints_added && p0 != p1 {
        return Err(Error::Upgrade00Mismatch("its policy id".into()));
    }
    Ok(ZeroZero {
        template_id: t0,
        md1_policy_id: p0,
        card_policy_id: p1,
    })
}

/// A witness of the funded seating (spec §4, §7 `upgrade`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Witness {
    /// `--witness-md1`: a keyed md1 card of the wallet.
    Md1(Descriptor),
    /// `--witness-descriptor`: the wallet's descriptor (either chain of a
    /// split-chain pair, or the `<0;1>` pair), parsed and split into its
    /// single-path descriptors when read ([`read_descriptor_witness`]).
    Descriptor(Vec<MsDescriptor<DescriptorPublicKey>>),
    /// `--funded-address <addr> --index I [--change]`.
    Funded {
        /// The address.
        address: String,
        /// Its index.
        index: u32,
        /// On the change chain.
        change: bool,
    },
}

/// Reads `--witness-descriptor` (errata E48 (1): before any line is
/// printed; review M13b m-1): the descriptor, split into its single-path
/// descriptors. A text that does not parse, or does not split, is refused
/// by its flag, never quoted ([`Error::UpgradeWitnessUnreadable`]).
pub fn read_descriptor_witness(text: &str) -> Result<Witness, Error> {
    let bad = || Error::UpgradeWitnessUnreadable("`--witness-descriptor`".into());
    let theirs: MsDescriptor<DescriptorPublicKey> = text.trim().parse().map_err(|_| {
        // A body that reads without its `#checksum` is a checksum fault, not
        // an unreadable witness (errata E53 nit, journey J5 N-2); nothing
        // is echoed.
        match text.trim().split_once('#') {
            Some((body, _)) if body.parse::<MsDescriptor<DescriptorPublicKey>>().is_ok() => {
                Error::UpgradeWitnessChecksum
            }
            _ => bad(),
        }
    })?;
    let singles = theirs.into_single_descriptors().map_err(|_| bad())?;
    Ok(Witness::Descriptor(singles))
}

/// The network kind of each extended key of `text`, a descriptor
/// [`read_descriptor_witness`] took, in the order written (a key written
/// twice counts twice). The parsed descriptor walks a `tr()`'s keys in
/// another order, and a key is named by its place in the text the user typed.
pub fn descriptor_key_kinds(text: &str) -> Vec<bitcoin::NetworkKind> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|t| t.parse::<Xpub>().ok())
        .map(|x| x.network)
        .collect()
}

impl Witness {
    /// The witness as its flag names it.
    pub fn name(&self) -> String {
        match self {
            Witness::Md1(_) => "`--witness-md1`".into(),
            Witness::Descriptor(_) => "`--witness-descriptor`".into(),
            Witness::Funded { index, change, .. } => format!(
                "`--funded-address` at index {index} of the {} chain",
                if *change { "change" } else { "receive" }
            ),
        }
    }
}

/// The card's payload keyed with `xpubs` by stored seat.
fn keyed(c: &Card, xpubs: &[Xpub]) -> Descriptor {
    let mut d = c.descriptor().clone();
    d.tlv.pubkeys = Some(
        xpubs
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let mut b = [0u8; 65];
                b[..32].copy_from_slice(x.chain_code.as_bytes());
                b[32..].copy_from_slice(&x.public_key.serialize());
                (i as u8, b)
            })
            .collect(),
    );
    d
}

/// Member (0, 0) of `c` rendered with `xpubs` by stored seat.
fn render_00(
    c: &Card,
    xpubs: &[Xpub],
    network: Network,
) -> Result<crate::render::RenderedMember, Error> {
    let d = keyed(c, xpubs);
    let m = c.evaluator().member(0, 0)?;
    crate::render::render_member(&d, &m, network)
}

/// Whether member (0, 0) of `c`, keyed with `xpubs`, is what `w` shows.
fn matches(c: &Card, xpubs: &[Xpub], w: &Witness, network: Network) -> Result<bool, Error> {
    match w {
        Witness::Md1(x) => {
            let want: Vec<[u8; 65]> = xpubs
                .iter()
                .map(|x| {
                    let mut b = [0u8; 65];
                    b[..32].copy_from_slice(x.chain_code.as_bytes());
                    b[32..].copy_from_slice(&x.public_key.serialize());
                    b
                })
                .collect();
            let got = x.tlv.pubkeys.clone().unwrap_or_default();
            Ok(got.len() == want.len()
                && got
                    .iter()
                    .all(|(i, b)| want.get(usize::from(*i)).is_some_and(|w| w == b)))
        }
        Witness::Descriptor(singles) => {
            let rm = render_00(c, xpubs, network)?;
            let addr = |d: &MsDescriptor<DescriptorPublicKey>, i: u32| {
                d.derive_at_index(i)
                    .ok()
                    .and_then(|x| x.address(network.to_bitcoin()).ok())
                    .map(|a| a.to_string())
            };
            let ours = [false, true]
                .into_iter()
                .map(|ch| {
                    Ok([
                        rm.address(ch, 0)?.to_string(),
                        rm.address(ch, 1)?.to_string(),
                    ])
                })
                .collect::<Result<Vec<_>, Error>>()?;
            Ok(singles.iter().enumerate().all(|(k, s)| {
                let theirs = [addr(s, 0), addr(s, 1)];
                let fits = |o: &[String; 2]| {
                    theirs[0].as_ref() == Some(&o[0]) && theirs[1].as_ref() == Some(&o[1])
                };
                if singles.len() == 2 {
                    fits(&ours[k])
                } else {
                    fits(&ours[0]) || fits(&ours[1])
                }
            }))
        }
        Witness::Funded {
            address,
            index,
            change,
        } => {
            let rm = render_00(c, xpubs, network)?;
            Ok(rm.address(*change, *index)?.to_string() == *address)
        }
    }
}

/// A descriptor as its template: the text without its checksum, every key
/// expression (key, origin and use-site path) read as `K`.
fn descriptor_template(d: &MsDescriptor<DescriptorPublicKey>) -> String {
    let mut text = d.to_string();
    if let Some((body, _)) = text.split_once('#') {
        text = body.to_owned();
    }
    let mut keys: Vec<String> = Vec::new();
    d.for_each_key(|k| {
        keys.push(k.to_string());
        true
    });
    // The longest first, so no key is a part of another's text.
    keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    keys.dedup();
    for k in keys {
        text = text.replace(&k, "K");
    }
    text
}

/// Spec §4 "the bindings must also reproduce the md1 wallet's own
/// addresses": for a fully keyed md1, member (0, 0) of `c` keyed with
/// `xpubs` (by stored seat) derives the md1 wallet's receive and change
/// addresses at index 0; refuses otherwise ([`Error::Upgrade00Mismatch`],
/// "its addresses").
pub fn reproduce_addresses(
    md1: &Descriptor,
    c: &Card,
    xpubs: &[Xpub],
    network: Network,
) -> Result<(), Error> {
    let rm = render_00(c, xpubs, network)?;
    // The md1 wallet's own keys and paths over the same tree (checked by
    // [`check_00`] first), rendered by the one renderer.
    let m = c.evaluator().member(0, 0)?;
    let theirs = crate::render::render_member(md1, &m, network)?;
    for change in [false, true] {
        if theirs.address(change, 0)?.to_string() != rm.address(change, 0)?.to_string() {
            return Err(Error::Upgrade00Mismatch("its addresses".into()));
        }
    }
    Ok(())
}

/// Spec §6 (r51 M-1): whether every coin at (0, 0) is spendable by the heir
/// path, now or soon: `Some("now")` when an absolute (0, 0) deadline is
/// past, `Some("from <date>")` (the earliest such deadline's date) when one
/// is less than `lead` after the tip and none is past, and `None` otherwise
/// (a deadline exactly `lead` after the tip does not fire). A height
/// deadline at the tip is past (errata E48 (a), the spec thread's answer):
/// Core's `IsFinalTx` takes a height `nLockTime` below the next block's
/// height as final, so at most the tip's height spends in the next block.
/// A time deadline is past only before the tip's time (BIP 113: the next
/// block's cutoff is the tip's median time past, and the lock must be
/// below it), so one at the tip under a lead of 0 does not fire.
pub fn sweep_00(
    ev: &crate::eval::Evaluator,
    tip: crate::eval::Tip,
    lead: crate::eval::Lead,
) -> Result<Option<String>, Error> {
    use crate::paths::LockKind;
    let mut past = false;
    let mut soon: Option<(i128, String)> = None;
    for p in ev.member_paths(0, 0)? {
        for l in p.locks.iter().filter(|l| l.kind.is_absolute()) {
            let v = i128::from(l.value);
            let (now, need, at, date) = match l.kind {
                LockKind::Height => (
                    i128::from(tip.height),
                    i128::from(lead.blocks),
                    crate::tip::height_time_i128(v, tip),
                    // Not past, so above the tip: the date band (W-14
                    // stage 2).
                    format!(
                        "block {} ({})",
                        crate::tip::fmt_int(v),
                        crate::tip::band_text(v, tip)
                    ),
                ),
                _ => (
                    i128::from(tip.time),
                    i128::from(lead.seconds),
                    v,
                    crate::tip::format_date(l.value),
                ),
            };
            let is_past = match l.kind {
                LockKind::Height => v <= now,
                _ => v < now,
            };
            if is_past {
                past = true;
            } else if v - now < need && soon.as_ref().is_none_or(|(t, _)| at < *t) {
                soon = Some((at, date));
            }
        }
    }
    Ok(if past {
        Some("now".into())
    } else {
        soon.map(|(_, d)| format!("from {d}"))
    })
}

/// The most seats whose permutations [`check_witness`] tries to name the
/// witnessed seating (6! = 720 renderings).
pub const WITNESS_SEARCH_SEATS: usize = 6;

/// The indexes [`check_witness`] searches, on both chains, for the
/// address a `--funded-address` gives under the rule's seating (errata E51
/// item 16: a mistyped `--index` or a missing `--change`).
pub const WITNESS_SEARCH_INDEXES: u32 = 1000;

/// The spec's remedy where no typo fits (spec §7 `upgrade`, L9640-9642).
const NEW_ACCOUNT: &str = "`upgrade` works only when the funded seating is the one the rule gives: the fix is a new md1 card or `create` on a new account (§4)";

/// Checks the witness `w` against member (0, 0) of the new card `c` under
/// the rule's seating `xpubs` (by stored seat; `labels` names each seat's
/// key in the texts; `md1` the md1 card being upgraded). On a mismatch it
/// names the witnessed seating beside the rule's when a permutation of the
/// keys fits the witness (at most [`WITNESS_SEARCH_SEATS`] seats; past
/// that, "not searched"), and says the witness is no seating of these keys
/// otherwise ([`Error::UpgradeWitnessMismatch`]). Its remedy (errata E51
/// item 16 and its review r1-M-2, r1-M-3) names the flag a typo would fix
/// and only a typo that is possible: a funded address the rule's seating
/// derives on the other chain (`--change`) or at another index below
/// [`WITNESS_SEARCH_INDEXES`] (`--index`); `--keys`' `@i=` bindings where
/// a permutation fits that the bindings could have chosen (`rebindable`)
/// or, past the search, where none was searched and two seats could swap
/// keys (`any_swappable`); else the spec's new md1
/// card or new account (L9625-9642), the genuine "funded under another
/// seating" case among them.
pub fn check_witness(
    c: &Card,
    xpubs: &[Xpub],
    labels: &[String],
    md1: &Admitted,
    w: &Witness,
    network: Network,
) -> Result<(), Error> {
    if let Witness::Md1(x) = w {
        let t = |d: &Descriptor| {
            md_codec::identity::compute_wallet_descriptor_template_id(d)
                .map(|i| *i.as_bytes())
                .map_err(|e| Error::Md(e.to_string()))
        };
        if t(x)? != t(c.descriptor())? {
            return Err(Error::UpgradeWitnessMismatch {
                witness: w.name(),
                witnessed: "another template".into(),
                rule: seating_text(labels, &(0..labels.len()).collect::<Vec<_>>()),
                fix: "`--witness-md1` is another wallet's md1 card: give a keyed md1 card of this wallet".into(),
            });
        }
        if x.tlv
            .pubkeys
            .as_ref()
            .is_none_or(|p| p.len() != xpubs.len())
        {
            return Err(Error::UpgradeWitnessUnreadable(
                "`--witness-md1` (it must key every seat)".into(),
            ));
        }
    }
    // A witness descriptor of another template (a lock, a threshold or a
    // script shape that differs) is another wallet's descriptor, whatever
    // its addresses: told before the seating is searched, as a
    // `--witness-md1` of another template is (errata E55 R5-14; journey J5
    // M2).
    if let Witness::Descriptor(singles) = w {
        let ours = descriptor_template(&render_00(c, xpubs, network)?.receive);
        if singles.iter().any(|s| descriptor_template(s) != ours) {
            return Err(Error::UpgradeWitnessMismatch {
                witness: w.name(),
                witnessed: "another template".into(),
                rule: seating_text(labels, &(0..labels.len()).collect::<Vec<_>>()),
                fix: "`--witness-descriptor` is another wallet's descriptor (its template differs from the md1 card's): give this wallet's descriptor".into(),
            });
        }
    }
    if matches(c, xpubs, w, network)? {
        return Ok(());
    }
    let n = xpubs.len();
    let rule: Vec<usize> = (0..n).collect();
    let searched = n <= WITNESS_SEARCH_SEATS;
    let mut witnessed = None;
    if searched {
        let mut perm = rule.clone();
        while next_permutation(&mut perm) {
            let xs: Vec<Xpub> = perm.iter().map(|&k| xpubs[k]).collect();
            if matches(c, &xs, w, network)? {
                witnessed = Some(perm.clone());
                break;
            }
        }
    }
    // Past the search, the bindings are named only where two seats could
    // swap keys (review r2-N-2).
    let bindings = any_swappable(md1, n);
    let unsearched = format!(
        "other seatings of these keys were not searched (more than {WITNESS_SEARCH_SEATS} seats)"
    );
    // A seat's key from `--keys` (its label "record …" or "plate …"): the
    // export may be another key, such as one made without the wallet's
    // passphrase (spec §7 `upgrade`, mr-batch-2 item (9)).
    let from_keys = labels
        .iter()
        .any(|l| l.starts_with("record ") || l.starts_with("plate "));
    let check_keys = format!(
        "check that `--keys` holds this wallet's keys (an export made without the wallet's passphrase, or with a wrong one, is another key: {})",
        crate::error::SEAT_KEY_POINTER
    );
    // The unsearched `--funded-address` remedies name the key check too when
    // a seat's key came from `--keys` (spec §7 `upgrade`, mr-batch-3 item
    // (5)): `check_keys` without its leading "check ".
    let funded_checks = if from_keys {
        let k = check_keys.strip_prefix("check ").unwrap_or(&check_keys);
        format!("`--funded-address`, `--index` and {k}")
    } else {
        "`--funded-address` and `--index`".to_owned()
    };
    let fix = match (&witnessed, w) {
        (Some(perm), _) if rebindable(md1, perm) => "the witness fits these keys bound otherwise: if `--keys`' `@i=` bindings are mistyped, bind each key as the witnessed seating does; if the heir's seating rule then refuses that seating, the fix is a new md1 card or `create` on a new account (§4)".to_owned(),
        (Some(_), _) => NEW_ACCOUNT.to_owned(),
        (None, Witness::Funded { index, change, .. }) => {
            match funded_elsewhere(c, xpubs, w, network)? {
                Some(f) => f,
                None if searched => format!(
                    "no seating of the given keys derives this address at index {index} of the {} chain, and the rule's seating derives it at no index 0 to {} of either chain: check `--funded-address`, `--index` and that `--keys` holds this wallet's keys; if they do, {NEW_ACCOUNT}",
                    if *change { "change" } else { "receive" },
                    WITNESS_SEARCH_INDEXES - 1
                ),
                None if bindings => format!(
                    "the rule's seating derives this address at no index 0 to {} of either chain, and {unsearched}: check `--keys`' `@i=` bindings, {funded_checks}; if they are right, {NEW_ACCOUNT}",
                    WITNESS_SEARCH_INDEXES - 1
                ),
                None => format!(
                    "the rule's seating derives this address at no index 0 to {} of either chain, and {unsearched}: check {funded_checks}; if they are right, {NEW_ACCOUNT}",
                    WITNESS_SEARCH_INDEXES - 1
                ),
            }
        }
        (None, _) if (searched || !bindings) && from_keys => {
            format!("{check_keys}; if it does, {NEW_ACCOUNT}")
        }
        (None, _) if searched || !bindings => NEW_ACCOUNT.to_owned(),
        (None, _) if from_keys => format!(
            "{unsearched}: {check_keys} and its `@i=` bindings; if they are right, {NEW_ACCOUNT}"
        ),
        (None, _) => format!(
            "{unsearched}: check `--keys`' `@i=` bindings; if they are right, {NEW_ACCOUNT}"
        ),
    };
    Err(Error::UpgradeWitnessMismatch {
        witness: w.name(),
        witnessed: match &witnessed {
            Some(perm) => seating_text(labels, perm),
            None if searched => "no seating of the given keys".into(),
            None => format!("not searched (more than {WITNESS_SEARCH_SEATS} seats)"),
        },
        rule: seating_text(labels, &rule),
        fix,
    })
}

/// Refuses a master fingerprint that the seats' own keys and paths disprove
/// (errata E135; `create` too, E150): no seed is needed to see it.
/// `seats` holds each seat's origin path, its key and the fingerprint the new
/// card would declare for it (`None` on a card without fingerprints, and in
/// `create` at a seat kept from an earlier card). In order, by seat:
///
/// - the fingerprint is the seat's own xpub's, at a path below the master
///   key ([`Error::UpgradeFingerprintOfXpub`]);
/// - two seats have one fingerprint and one path, and two keys
///   ([`Error::UpgradeOneFingerprintTwoKeys`]).
///
/// `00000000` decides nothing (§9 Q38).
pub fn check_card_fingerprints(
    seats: &[(DerivationPath, Xpub, Option<Fingerprint>)],
) -> Result<(), Error> {
    let real = |f: &Option<Fingerprint>| f.filter(|f| *f != Fingerprint::default());
    for (i, (path, key, f)) in seats.iter().enumerate() {
        let Some(f) = real(f) else { continue };
        if !path.is_master() && f == key.fingerprint() {
            return Err(Error::UpgradeFingerprintOfXpub {
                seat: i as u8,
                fingerprint: f.to_string(),
                path: crate::plates::show_path(path),
            });
        }
    }
    for (b, (path, key, f)) in seats.iter().enumerate() {
        let Some(f) = real(f) else { continue };
        let a = seats[..b].iter().position(|(p, k, g)| {
            real(g) == Some(f)
                && p == path
                && (k.public_key != key.public_key || k.chain_code != key.chain_code)
        });
        if let Some(a) = a {
            return Err(Error::UpgradeOneFingerprintTwoKeys {
                a: a as u8,
                b: b as u8,
                fingerprint: f.to_string(),
                path: crate::plates::show_path(path),
            });
        }
    }
    Ok(())
}

/// What [`check_witness_fingerprints`] leaves to say on a run it lets pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WitnessFingerprints {
    /// The seats the md1 does not key and no seed proves, for whose key the
    /// witness shows no fingerprint: each with the card's.
    pub unchecked: Vec<(u8, Fingerprint)>,
    /// The seats whose fingerprint a seed proves and the witness gives
    /// otherwise: each with the card's and the witness's.
    pub disproved: Vec<(u8, Fingerprint, Fingerprint)>,
}

/// Refuses a witness that gives, for a seat's key, another master
/// fingerprint than the new card `c` declares for that seat
/// ([`Error::UpgradeWitnessFingerprint`]; errata E121): the addresses agree
/// whatever the fingerprints say, so [`check_witness`] does not see it. `xpubs` are
/// the seats' keys, `proven` the seats whose fingerprint a given seed or the
/// derived hot child proves (the witness's is then the wrong one, and is
/// returned). A key written below its seat's path is compared as its seat's.
/// Not compared: `00000000` on either side (it decides nothing, §9 Q38), a
/// card without fingerprints, a descriptor key with no origin, with an origin
/// that has no path, or whose origin path is not its seat's and whose
/// fingerprint is its xpub's own (a wallet that knows only the xpub writes
/// that), and a funded address, which shows none.
pub fn check_witness_fingerprints(
    c: &Card,
    xpubs: &[Xpub],
    proven: &[bool],
    md1: &Admitted,
    w: &Witness,
) -> Result<WitnessFingerprints, Error> {
    let zero = Fingerprint::default();
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let mut said = WitnessFingerprints::default();
    let Some(declared) = &c.descriptor().tlv.fingerprints else {
        return Ok(said);
    };
    // Each seat's fingerprint as the witness gives it.
    let mut shown: Vec<Option<Fingerprint>> = vec![None; xpubs.len()];
    match w {
        Witness::Md1(x) => {
            for (i, f) in x.tlv.fingerprints.iter().flatten() {
                if let Some(slot) = shown.get_mut(usize::from(*i)) {
                    *slot = Some(Fingerprint::from(*f));
                }
            }
        }
        Witness::Descriptor(singles) => {
            for s in singles {
                s.for_each_key(|k| {
                    if let DescriptorPublicKey::XPub(k) = k {
                        if let Some((f, path)) = &k.origin {
                            let same = |y: &Xpub| {
                                y.public_key == k.xkey.public_key
                                    && y.chain_code == k.xkey.chain_code
                            };
                            let own = path.is_empty() || *f == k.xkey.fingerprint();
                            for (i, x) in xpubs.iter().enumerate() {
                                let Some(seat) = md1.paths.get(i) else {
                                    continue;
                                };
                                let steps: &[bitcoin::bip32::ChildNumber] = path.as_ref();
                                let below = steps.strip_prefix(seat.as_ref()).is_some_and(|rest| {
                                    !rest.is_empty()
                                        && x.derive_pub(&secp, &rest).is_ok_and(|c| same(&c))
                                });
                                if (same(x) && (seat == path || !own)) || below {
                                    shown[i] = Some(*f);
                                }
                            }
                        }
                    }
                    true
                });
            }
        }
        Witness::Funded { .. } => {}
    }
    let mut seats = Vec::new();
    for (i, f) in declared {
        let u = usize::from(*i);
        let f = Fingerprint::from(*f);
        let proven = proven.get(u).copied().unwrap_or(false);
        match shown.get(u).copied().flatten().filter(|g| *g != zero) {
            _ if f == zero => {}
            None if !proven && md1.keyed_xpub(*i).is_none() => said.unchecked.push((*i, f)),
            Some(g) if f != g && proven => said.disproved.push((*i, f, g)),
            Some(g) if f != g => {
                seats.push(format!("seat @{i}: {f} on the card, {g} in the witness"));
            }
            _ => {}
        }
    }
    if seats.is_empty() {
        return Ok(said);
    }
    Err(Error::UpgradeWitnessFingerprint {
        witness: w.name(),
        seats: seats.join("; "),
        fix: if md1.fully_keyed() {
            "rerun without the witness: this md1 card carries every key"
        } else {
            "give a funded address of this wallet in its place: `--funded-address ADDRESS --index I`"
        },
    })
}

/// Whether `--keys`' `@i=` bindings could have chosen the seating `perm`
/// (seat i holds key `perm[i]`; review r1-M-2 of errata E51 item 16):
/// every moved seat could hold the key of the seat it takes
/// ([`swappable`]). Otherwise a key bound to the wrong seat is refused on
/// its path, its fingerprint or the md1's own key before the witness is
/// read, and a witness under `perm` was funded under another seating.
fn rebindable(md1: &Admitted, perm: &[usize]) -> bool {
    perm.iter()
        .enumerate()
        .all(|(i, &k)| i == k || swappable(md1, i, k))
}

/// Whether seats `i` and `k` could take each other's keys through
/// `--keys`' `@i=` bindings: one origin path, the same declared md1
/// fingerprint (or none), and neither keyed by the md1's Pubkeys TLV,
/// whose keys `upgrade` keeps (review r2-M-2 of E51 items 12, 15, 16).
fn swappable(md1: &Admitted, i: usize, k: usize) -> bool {
    let (Ok(a), Ok(b)) = (u8::try_from(i), u8::try_from(k)) else {
        return false;
    };
    md1.paths.get(i) == md1.paths.get(k)
        && md1.fingerprint(a) == md1.fingerprint(b)
        && md1.keyed_xpub(a).is_none()
        && md1.keyed_xpub(b).is_none()
}

/// Whether any two seats are [`swappable`]: past the search, only then can
/// a binding typo be what put the witness under another seating (review
/// r2-N-2 of E51 items 12, 15, 16).
fn any_swappable(md1: &Admitted, n: usize) -> bool {
    (0..n).any(|i| (i + 1..n).any(|k| swappable(md1, i, k)))
}

/// For a `--funded-address` witness that the rule's seating does not
/// derive where given: the remedy when it derives it on the other chain at
/// the same index, or at another index below [`WITNESS_SEARCH_INDEXES`]
/// (receive chain first, then change, by index). `None` otherwise, and for
/// the other witnesses.
fn funded_elsewhere(
    c: &Card,
    xpubs: &[Xpub],
    w: &Witness,
    network: Network,
) -> Result<Option<String>, Error> {
    let Witness::Funded {
        address,
        index,
        change,
    } = w
    else {
        return Ok(None);
    };
    let rm = render_00(c, xpubs, network)?;
    let chain = |ch: bool| if ch { "change" } else { "receive" };
    let at = |ch: bool, i: u32| -> Result<bool, Error> {
        Ok(rm.address(ch, i)?.to_string() == *address)
    };
    if at(!change, *index)? {
        return Ok(Some(format!(
            "the rule's seating derives this address at index {index} of the {} chain: {} `--change`",
            chain(!change),
            if *change { "drop" } else { "add" }
        )));
    }
    for ch in [false, true] {
        for i in 0..WITNESS_SEARCH_INDEXES {
            if (ch, i) == (*change, *index) || (ch, i) == (!*change, *index) || !at(ch, i)? {
                continue;
            }
            let flag = match (ch, *change) {
                (true, false) => " and `--change`",
                (false, true) => " without `--change`",
                _ => "",
            };
            return Ok(Some(format!(
                "the rule's seating derives this address at index {i} of the {} chain: rerun with `--index {i}`{flag}",
                chain(ch)
            )));
        }
    }
    Ok(None)
}

/// `@0=<label> @1=<label> …` for the seating `perm` (seat i holds key
/// `perm[i]`).
fn seating_text(labels: &[String], perm: &[usize]) -> String {
    perm.iter()
        .enumerate()
        .map(|(i, &k)| format!("@{i}={}", labels[k]))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The next permutation in lexicographic order; `false` after the last.
fn next_permutation(v: &mut [usize]) -> bool {
    let n = v.len();
    if n < 2 {
        return false;
    }
    let mut i = n - 1;
    while i > 0 && v[i - 1] >= v[i] {
        i -= 1;
    }
    if i == 0 {
        return false;
    }
    let mut j = n - 1;
    while v[j] <= v[i - 1] {
        j -= 1;
    }
    v.swap(i - 1, j);
    v[i..].reverse();
    true
}

/// A funded address as a public typed value: an address of `network`
/// (errata E47: it is quoted only once it parsed).
pub fn parse_address(text: &str, network: Network) -> Option<String> {
    let a: bitcoin::Address<bitcoin::address::NetworkUnchecked> = text.trim().parse().ok()?;
    a.require_network(network.to_bitcoin())
        .ok()
        .map(|a| a.to_string())
}
