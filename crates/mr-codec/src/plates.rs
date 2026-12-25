//! Keys from mk1 plates and `[fingerprint/path]xpub` records (spec §2 "mk1
//! binding", "Records and surplus plates"; §4 "Key seating must be
//! unambiguous"; plan M10a).
//!
//! - A **plate** is an mk1 card, decoded with mk-codec 0.5; it carries its
//!   policy-id stubs, its origin fingerprint (optional), its origin path and
//!   its full xpub (real depth, parent fingerprint and child number).
//! - A **record** is `[fingerprint/path]xpub`, as `mk encode` takes it; it is
//!   a key only in `create`, `upgrade`, `decode` and `verify`, and in
//!   `member` and `address` only the confirmation of a seed's seat.
//! - The **stub** of a card is md-codec's form-aware (0, 0) identity: the
//!   first 4 bytes of the `WalletPolicyId` of a keyed md1, else of its
//!   `WalletDescriptorTemplateId` (mk-cli 0.12.1 `derive_stub_from_md1`),
//!   printed as 8 lower-case hex digits, the form `mk encode
//!   --policy-id-stub` takes. On a keyed card the stub check also accepts
//!   the template id ([`card_stubs`], spec §9 Q40, the owner's ruling
//!   "Accept both", 2026-10-04).
//! - [`seat_keys`] is §4's heir rule: set-aside by path, steps (1) to (3),
//!   and the named failure; in the recovery verbs it leaves undecided origin
//!   groups for `--try-seatings` instead of trusting canonical order.

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;
use md_codec::tag::Tag;
use md_codec::tree::{Body, Node};

use crate::Error;
use crate::Network;

/// The verb a seating runs in (spec §2, §4, §5c: the rules differ by verb).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SeatVerb {
    /// `create`.
    Create,
    /// `upgrade`.
    Upgrade,
    /// `decode`.
    Decode,
    /// `verify` (the default).
    #[default]
    Verify,
    /// `member` (without `--for-spend`).
    Member,
    /// `address`.
    Address,
    /// `export`.
    Export,
    /// `member --for-spend`.
    ForSpend,
}

impl SeatVerb {
    /// The verb's name as typed.
    pub fn name(self) -> &'static str {
        match self {
            SeatVerb::Create => "create",
            SeatVerb::Upgrade => "upgrade",
            SeatVerb::Decode => "decode",
            SeatVerb::Verify => "verify",
            SeatVerb::Member => "member",
            SeatVerb::Address => "address",
            SeatVerb::Export => "export",
            SeatVerb::ForSpend => "member --for-spend",
        }
    }

    /// A recovery verb (spec §4: "`export`, `--try-seatings`, `member
    /// --for-spend`"): a fingerprint is a loud warning, not a failure.
    pub fn is_recovery(self) -> bool {
        matches!(self, SeatVerb::Export | SeatVerb::ForSpend)
    }

    /// Whether a record is a key in this verb (spec §2).
    pub fn records_are_keys(self) -> bool {
        matches!(
            self,
            SeatVerb::Create | SeatVerb::Upgrade | SeatVerb::Decode | SeatVerb::Verify
        )
    }
}

/// Where a key came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySource {
    /// An mk1 plate, with its policy-id stubs.
    Plate {
        /// Its stubs.
        stubs: Vec<[u8; 4]>,
    },
    /// A `[fingerprint/path]xpub` record.
    Record,
}

/// One `--keys` input: a plate or a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyInput {
    /// Its position among the keys, from 1.
    pub position: usize,
    /// Plate or record.
    pub source: KeySource,
    /// Its origin (master) fingerprint, when it carries one.
    pub fingerprint: Option<Fingerprint>,
    /// Its origin path.
    pub path: DerivationPath,
    /// Its full xpub.
    pub xpub: Xpub,
}

impl KeyInput {
    /// Whether it is an mk1 plate.
    pub fn is_plate(&self) -> bool {
        matches!(self.source, KeySource::Plate { .. })
    }

    /// "plate k" or "record k".
    pub fn label(&self) -> String {
        format!("{} {}", self.kind(), self.position)
    }

    /// "plate" or "record".
    pub fn kind(&self) -> &'static str {
        if self.is_plate() { "plate" } else { "record" }
    }

    /// Its 33-byte compressed public key.
    pub fn key_bytes(&self) -> [u8; 33] {
        self.xpub.public_key.serialize()
    }
}

/// The flag a key value was given in (spec PR 44 (4)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyFlag {
    /// A `--keys` value.
    Keys,
    /// A `--sibling-keys` value.
    SiblingKeys,
    /// A `--keys-file` line.
    KeysFile,
}

impl KeyFlag {
    /// `<flag>` in the key texts (spec §7 `--keys` paragraph): the flag the
    /// value was given in, `--sibling-keys` for a value given there,
    /// `--keys` otherwise, a `--keys-file` line included.
    pub fn name(self) -> &'static str {
        match self {
            KeyFlag::SiblingKeys => "--sibling-keys",
            KeyFlag::Keys | KeyFlag::KeysFile => "--keys",
        }
    }

    /// A shell-quote hint with its example (`--keys "@0=…"`) naming the
    /// flag ([`KeyFlag::name`]).
    fn hint(self, text: &str) -> String {
        text.replacen("(`--keys \"", &format!("(`{} \"", self.name()), 1)
    }

    /// The advice of the no-hardened-step warning and of the stripped-record
    /// refusal: the shell-quote advice, or, for a `--keys-file` line, which
    /// no shell touched, "a `--keys-file` line is read as written: …" (spec
    /// PR 44 (4), review r169 N-3, r171 M-5). `warning` adds the warning's
    /// "if the path should be hardened, ".
    fn stripped_advice(self, warning: bool) -> String {
        match self {
            KeyFlag::KeysFile => format!(
                "a `--keys-file` line is read as written: {}write each hardened step with h or `'`",
                if warning {
                    "if the path should be hardened, "
                } else {
                    ""
                }
            ),
            _ => self.hint(STRIPPED_RECORD_HINT),
        }
    }
}

/// [`read_key`] for a value given in `flag` (spec PR 44 (4)): every key
/// text names `<flag>` ([`KeyFlag::name`]).
pub fn read_key_in(position: usize, strings: &[&str], flag: KeyFlag) -> Result<KeyInput, Error> {
    read_key_text(position, strings, flag).map_err(|e| match e {
        // A refusal that already ends with the stripped-record advice says
        // the same of the same mistake: not twice (errata E54 nits;
        // journey J4 N2).
        Error::KeyInput { position, reason }
            if looks_merged(strings) && !reason.ends_with(&flag.stripped_advice(false)) =>
        {
            Error::KeyInput {
                position,
                reason: format!("{reason}; {}", flag.hint(MERGED_RECORDS_HINT)),
            }
        }
        e => e,
    })
}

/// [`unhardened_record_warning`] for a value given in `flag` (spec PR 44
/// (4)).
pub fn unhardened_record_warning_in(k: &KeyInput, flag: KeyFlag) -> Option<String> {
    let steps: Vec<_> = k.path.into_iter().collect();
    (!k.is_plate() && !steps.is_empty() && steps.iter().all(|c| c.is_normal())).then(|| {
        format!(
            "key {}: the record's path has no hardened step, unlike every Refugium path `m/Pr'/coin'/(32·r + i)'` (spec §3); {}",
            k.position,
            flag.stripped_advice(true)
        )
    })
}

/// Reads one `--keys` value: an mk1 plate (one string, or a chunked
/// plate's strings) or one record. A refusal of strings that look like
/// shell-merged records ends with [`MERGED_RECORDS_HINT`].
pub fn read_key(position: usize, strings: &[&str]) -> Result<KeyInput, Error> {
    read_key_in(position, strings, KeyFlag::Keys)
}

/// Added to a refused key that looks like `[fingerprint/path]xpub` records
/// a shell merged (errata E52 R2-2): pasted unquoted, each `'` of a path
/// opens or closes a shell quote, so two records reach `mr` as one value
/// with their `'`s gone.
pub const MERGED_RECORDS_HINT: &str = "if a shell merged records, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)";

/// Whether a key's strings look like records a shell merged: a `]` more
/// than once, or a record whose path has no hardened step (every seat's
/// path is hardened, §3).
fn looks_merged(strings: &[&str]) -> bool {
    let joined = strings.join(" ");
    if joined.matches(']').count() > 1 {
        return true;
    }
    let Some((origin, _)) = joined
        .trim_start()
        .strip_prefix('[')
        .and_then(|r| r.split_once(']'))
    else {
        return false;
    };
    origin
        .split_once('/')
        .is_some_and(|(_, path)| !path.is_empty() && !path.contains(['\'', 'h', 'H']))
}

/// Added to the warning of a record whose path has no hardened step
/// ([`unhardened_record_warning`]; errata E52 review r1 fold M-2).
pub const STRIPPED_RECORD_HINT: &str = "if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)";

/// The warning a record whose path has steps but no hardened one draws
/// (errata E52 review r1 fold M-2): typed unquoted with an even number of
/// `'`s, a record reaches `mr` whole with its `'`s gone, parses, and is
/// refused later (no seat) with no word of the shell. Every Refugium
/// path, `m/Pr'/coin'/(32·r + i)'`, is hardened (spec §3, L3797-3806); a
/// card `upgrade` wrote from an md1 keeps that md1's paths ("Cards without
/// the convention", L3882-3884), so the record is read and only warned
/// of. Names the key by its position (errata E47). `None` for a plate, a
/// path with a hardened step, and the master's empty path.
pub fn unhardened_record_warning(k: &KeyInput) -> Option<String> {
    unhardened_record_warning_in(k, KeyFlag::Keys)
}

/// The bech32 data characters (BIP 173), lower case: no `1`, `b`, `i`,
/// `o`.
const BECH32_DATA: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";

/// mk-cli's display separators within a string besides whitespace (`mk
/// encode --separator hyphen|comma`), stripped on intake.
fn is_mk1_separator(c: char) -> bool {
    c == '-' || c == ','
}

/// Whether `s` starts with the mk1 HRP and separator, `mk1`, in either
/// case.
pub fn starts_mk1(s: &str) -> bool {
    s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("mk1"))
}

/// Whether a piece is display groups of an mk1 string and nothing else:
/// bech32 data characters (either case) and mk-cli's separators `-` and
/// `,`. A group holds no `1`, so it is never an mk1, ms1 or mr1 string's
/// start, nor a record (`[`), a binding (`@`) or a word with `b`, `i` or
/// `o`.
pub fn is_mk1_group(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| {
            is_mk1_separator(c) || (c.is_ascii() && BECH32_DATA.contains(c.to_ascii_lowercase()))
        })
}

/// The longest piece read as a mistyped display group (see
/// [`is_mistyped_mk1_group`]): `mk encode --group-size` prints groups of 5
/// by default and takes sizes up to this.
const MK1_GROUP_MAX: usize = 10;

/// Whether a piece is display groups of an mk1 string with a character
/// mistyped outside the mk1 alphabet (`b`, `i`, `o` or `1`; errata E53 M-m
/// and the fold of whole-diff review JF3-importants-r1 n1): short, all
/// letters, digits and mk-cli's separators, no string start (`mk1`, `ms1`,
/// `mr1`, `md1`). It joins the string before it, as a group does, so that
/// the string is refused with the character error an unbroken plate with
/// the same mistype gets, not as "neither an mk1 plate nor a record".
pub fn is_mistyped_mk1_group(s: &str) -> bool {
    let unbroken: String = s.chars().filter(|c| !is_mk1_separator(*c)).collect();
    let head: String = unbroken
        .chars()
        .take(3)
        .flat_map(char::to_lowercase)
        .collect();
    !is_mk1_group(s)
        && !unbroken.is_empty()
        && unbroken.len() <= MK1_GROUP_MAX
        && unbroken.chars().all(|c| c.is_ascii_alphanumeric())
        && !["mk1", "ms1", "mr1", "md1"].contains(&head.as_str())
        // A word of a seed phrase is seed material, named as such
        // (`looks_like_seed`), not a group.
        && crate::seeds::looks_like_seed(s).is_none()
}

/// An mk1 plate's whitespace-separated pieces with each string's display
/// groups joined to it (errata E53 R3-1; journeys r3 J1 N1, J3 N1): `mk
/// encode` prints and plates engrave each string in groups (`--group-size`,
/// 5 by default; `mk1qp gylyp qqsqs …`, or `mk1qp-gylyp-…`), and mk-cli
/// strips the groups on intake. A piece that starts `mk1` starts a string,
/// its `-` and `,` dropped; a piece of groups alone ([`is_mk1_group`])
/// that follows an mk1 string is appended to it; any other piece is kept
/// as it is and ends the string, so an ms1 or mr1 string, a record or a
/// word is never joined to a plate (the key is then refused, unquoted).
pub fn join_mk1_groups(pieces: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(pieces.len());
    let mut in_mk1 = false;
    // Pieces so far that spell a proper prefix of `mk1` ("m", "mk"; `mk
    // encode --group-size 1` prints a string one character at a time),
    // and their text as given.
    let mut pending: Vec<&str> = Vec::new();
    let mut spelled = String::new();
    for (i, p) in pieces.iter().enumerate() {
        if !pending.is_empty() {
            let cand = format!("{spelled}{}", lower_unbroken(p));
            if "mk1".starts_with(&cand) {
                spelled = cand;
                pending.push(p);
                continue;
            }
            if cand.starts_with("mk1") {
                let whole = format!("{}{p}", pending.concat());
                out.extend(split_mk1_strings(&whole));
                in_mk1 = true;
                pending.clear();
                spelled.clear();
                continue;
            }
            for q in pending.drain(..) {
                out.push(q.to_owned());
            }
            spelled.clear();
            in_mk1 = false;
        }
        if starts_mk1_stripped(p) {
            out.extend(split_mk1_strings(p));
            in_mk1 = true;
        } else if spells_start_across(&pieces[i..]) {
            spelled = lower_unbroken(p);
            pending.push(p);
        } else if in_mk1 && has_separated_start(p) {
            // The last groups of a string and the start of the next, joined
            // by a separator inside one piece (`…xxxx,mk1q`; errata E54
            // "Minors review fold r1" M6).
            let mut parts = split_mk1_strings(p).into_iter();
            if let Some(first) = parts.next() {
                // A first part that starts another kind of string
                // (`ms1abc,mk1def`) is not the last groups of the plate
                // before: it stands alone, to be named (errata E54
                // "Minors review fold r2" N-b).
                let head: String = lower_unbroken(&first).chars().take(3).collect();
                match out.last_mut() {
                    Some(last) if !["ms1", "mr1", "md1"].contains(&head.as_str()) => {
                        last.push_str(&first);
                    }
                    _ => out.push(first),
                }
            }
            out.extend(parts);
        } else if in_mk1 && (is_mk1_group(p) || is_mistyped_mk1_group(p)) {
            if let Some(last) = out.last_mut() {
                last.extend(p.chars().filter(|c| !is_mk1_separator(*c)));
            }
        } else {
            out.push((*p).to_owned());
            in_mk1 = false;
        }
    }
    out.extend(pending.into_iter().map(str::to_owned));
    out
}

/// Whether the pieces from the first on spell `mk1` across a piece
/// boundary (`m`, `k`, `1`, or `mk`, `1…`): a string's data holds no `1`,
/// so this is the start of a string even inside one.
fn spells_start_across(pieces: &[&str]) -> bool {
    let mut acc = String::new();
    for (n, q) in pieces.iter().enumerate() {
        acc.push_str(&lower_unbroken(q));
        if acc.starts_with("mk1") {
            return n > 0;
        }
        if !"mk1".starts_with(&acc) {
            return false;
        }
    }
    false
}

/// A piece in lower case without mk-cli's separators.
fn lower_unbroken(p: &str) -> String {
    p.chars()
        .filter(|c| !is_mk1_separator(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether a piece, without its separators, starts `mk1` (`mk encode
/// --group-size 2` prints `mk-1q-pl-…`; errata E54 R4-6 (a)).
fn starts_mk1_stripped(p: &str) -> bool {
    lower_unbroken(p).starts_with("mk1")
}

/// Whether a separator in `p` is followed by the start of an mk1 string
/// (`xxxx,mk1q`): the piece ends one string and starts the next.
fn has_separated_start(p: &str) -> bool {
    let chars: Vec<char> = p.chars().collect();
    chars.iter().enumerate().any(|(i, &c)| {
        is_mk1_separator(c) && {
            let ahead: String = chars[i + 1..]
                .iter()
                .filter(|x| !is_mk1_separator(**x))
                .take(3)
                .flat_map(|x| x.to_lowercase())
                .collect();
            ahead == "mk1"
        }
    })
}

/// A piece that starts an mk1 string, split where a separator is followed
/// by the start of another (`mk1abc-mk1def`, or `…-mk-1q-…`: a string's
/// data holds no `1`), each string without its separators (errata E54
/// R4-6 (d)).
fn split_mk1_strings(p: &str) -> Vec<String> {
    let chars: Vec<char> = p.chars().collect();
    let mut out: Vec<String> = vec![String::new()];
    for (i, &c) in chars.iter().enumerate() {
        if is_mk1_separator(c) {
            let ahead: String = chars[i + 1..]
                .iter()
                .filter(|x| !is_mk1_separator(**x))
                .take(3)
                .flat_map(|x| x.to_lowercase())
                .collect();
            if ahead == "mk1" && out.last().is_some_and(|s| !s.is_empty()) {
                out.push(String::new());
            }
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

/// [`read_key`] without the merged-records hint.
fn read_key_text(position: usize, strings: &[&str], flag: KeyFlag) -> Result<KeyInput, Error> {
    let bad = |reason: String| Error::KeyInput { position, reason };
    match strings {
        [one] if one.trim_start().starts_with('[') => parse_record_in(position, one.trim(), flag),
        [] => Err(bad("no string given".into())),
        _ if strings
            .iter()
            .all(|s| s.trim().to_ascii_lowercase().starts_with("mk1")) =>
        {
            let trimmed: Vec<&str> = strings.iter().map(|s| s.trim()).collect();
            check_plate_strings(position, &trimmed)?;
            if let Some(n) = plates_in(&trimmed).filter(|n| *n > 1) {
                return Err(bad(format!(
                    "its strings belong to {n} plates: give each plate as its own quoted value"
                )));
            }
            if let Some(reason) = incomplete_plate(&trimmed, flag) {
                return Err(bad(reason));
            }
            let kc =
                mk_codec::decode(&trimmed).map_err(|e| {
                    match crate::error::mk_version_text(&e) {
                        Some(text) => Error::KeyUnread { position, text },
                        None => bad(format!("not a valid mk1 plate: {e}")),
                    }
                })?;
            Ok(KeyInput {
                position,
                source: KeySource::Plate {
                    stubs: kc.policy_id_stubs,
                },
                fingerprint: kc.origin_fingerprint,
                path: kc.origin_path,
                xpub: kc.xpub,
            })
        }
        _ => {
            // Seed material under `--keys` (errata E53 M-l; journey J7
            // M-5): named by its kind, never echoed.
            if strings.first().is_some_and(|s| {
                let t = s.trim_start();
                t.get(..3)
                    .is_some_and(|h| h.eq_ignore_ascii_case("mr1") || h.eq_ignore_ascii_case("md1"))
            }) {
                return Err(bad(format!(
                    "this value is an mr1 or md1 card string: a card is given as the verb's card, not in `{}`",
                    flag.name()
                )));
            }
            if let Some(what) = crate::seeds::looks_like_seed(&strings.join(" ")) {
                return Err(bad(format!(
                    "this value looks like {what}: seeds go in `--seeds`, and `{}` takes mk1 plates or `[fingerprint/path]xpub` records",
                    flag.name()
                )));
            }
            // A bare xpub, with no origin: a plate or a record carries it
            // (errata E54 nits; journey J1 N-a).
            if let [one] = strings {
                let t = one.trim();
                let t = t.split_once('=').map_or(t, |(_, k)| k);
                if t.len() > 100
                    && [
                        "xpub", "tpub", "ypub", "zpub", "upub", "vpub", "Ypub", "Zpub", "Upub",
                        "Vpub",
                    ]
                    .iter()
                    .any(|p| t.starts_with(p))
                {
                    return Err(bad(
                        "this value is an xpub without its `[fingerprint/path]` origin: give the device's full record, or its mk1 plate".into(),
                    ));
                }
            }
            if let [one] = strings {
                let t = one.trim();
                // 8 hex digits are a fingerprint cut from its record
                // (re-check r2 N-2).
                if t.len() == 8 && t.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(bad(format!(
                        "this value is 8 hex digits, a fingerprint on its own (not echoed): `{}` takes mk1 plates or `[fingerprint/path]xpub` records, with the fingerprint inside the brackets",
                        flag.name()
                    )));
                }
                // A lone word (`dave`) is read as seed words, the likeliest
                // thing typed there, or a stray group of an mk1 plate (re-check
                // r1 I-2, r2 N-2; journeys r7 R7-6).
                // A file line has no quotes: its groups go on one line
                // (journeys r8 R8-17; review JF8-D r1 N-1).
                if !t.is_empty() && t.chars().all(char::is_alphabetic) {
                    return Err(bad(format!(
                        "this value looks like seed words (1 word, not echoed): seeds go in `--seeds`, and `{}` takes mk1 plates or `[fingerprint/path]xpub` records; if it is a stray group of an mk1 plate, give the whole plate, {}",
                        flag.name(),
                        if flag == KeyFlag::KeysFile {
                            "its groups joined on one line"
                        } else {
                            "in quotes"
                        }
                    )));
                }
            }
            Err(bad(
                "neither an mk1 plate nor a `[fingerprint/path]xpub` record".into(),
            ))
        }
    }
}

/// How many plates the strings of one `--keys` value make (errata E54
/// R4-4): the distinct chunk-set ids of its chunked strings, and each
/// single-string plate as one. `None` when some string does not decode (the
/// plate's own refusal then speaks).
fn plates_in(strings: &[&str]) -> Option<usize> {
    use mk_codec::string_layer::{StringLayerHeader, decode_string};
    let mut sets: BTreeSet<u32> = BTreeSet::new();
    let mut single = 0usize;
    for s in strings {
        let d = decode_string(s).ok()?;
        match StringLayerHeader::from_5bit_symbols(d.data()).ok()?.0 {
            StringLayerHeader::Chunked { chunk_set_id, .. } => {
                sets.insert(chunk_set_id);
            }
            _ => single += 1,
        }
    }
    Some(sets.len() + single)
}

/// The refusal of a chunked plate given without some of its strings
/// (errata E53 R3-1; journeys r3 J3 N1, J5 M-3, J7 M-3): every string
/// verifies, all are chunks of one set, and fewer of its indexes are given
/// than its count. mk-codec's own text ("chunked-header malformed:
/// received 1 chunks, …") was cut to its head (errata E47), naming
/// neither the string nor the remedy. `None` otherwise (mk-codec's decode
/// then refuses or reads the plate).
fn incomplete_plate(strings: &[&str], flag: KeyFlag) -> Option<String> {
    use mk_codec::string_layer::{StringLayerHeader, decode_string};
    let mut set = None;
    let mut given: Vec<u8> = Vec::with_capacity(strings.len());
    for s in strings {
        let d = decode_string(s).ok()?;
        match StringLayerHeader::from_5bit_symbols(d.data()).ok()?.0 {
            StringLayerHeader::Chunked {
                chunk_set_id,
                total_chunks,
                chunk_index,
                ..
            } => {
                if *set.get_or_insert((chunk_set_id, total_chunks)) != (chunk_set_id, total_chunks)
                    || chunk_index >= total_chunks
                {
                    return None;
                }
                given.push(chunk_index);
            }
            _ => return None,
        }
    }
    let (_, total) = set?;
    given.sort_unstable();
    given.dedup();
    if given.len() >= usize::from(total) {
        return None;
    }
    let which = given
        .iter()
        .map(|i| (u16::from(*i) + 1).to_string())
        .collect::<Vec<_>>()
        .join(", ");
    // The "; in `--keys-file`, …" clause only when <flag> is `--keys`:
    // `--sibling-keys` has no file (spec PR 44 (4)).
    Some(format!(
        "{} {which} of a {total}-string mk1 plate, given without the plate's other strings: give every string of the plate: in `{}`, in one quoted value or as values one after another{}",
        if given.len() == 1 {
            "string"
        } else {
            "strings"
        },
        flag.name(),
        if flag == KeyFlag::SiblingKeys {
            ""
        } else {
            "; in `--keys-file`, on the lines that follow it"
        }
    ))
}

/// Verifies each string of an mk1 plate as typed (spec §3 L4011-4016: a
/// reading verb "verifies only and refuses a string that is not a valid
/// codeword; it never corrects silently"; errata E52 R2-5, journey J7 N1,
/// N7). `mk_codec::decode` corrects up to 4 substitutions per string, so a
/// mis-engraved plate read as the right key; each string is first decoded
/// at mk-codec's string layer (`string_layer::decode_string`, which reports
/// `corrections_applied`), and one that needed a correction, or is beyond
/// correction (more than 4 substitutions, or a character left out or
/// added), is refused,
/// naming the key and the string ([`Error::PlateChecksum`]). Any other
/// fault (case, HRP, a character outside the alphabet) is left to
/// `mk_codec::decode`'s own text.
fn check_plate_strings(position: usize, strings: &[&str]) -> Result<(), Error> {
    use mk_codec::string_layer::decode_string;
    // A character outside the alphabet is named by its string and place
    // first (journeys r7 R7-10).
    for (j, s) in strings.iter().enumerate() {
        if let Some(c) = s.chars().enumerate().skip(3).find_map(|(c, ch)| {
            (!crate::codex32::ALPHABET.contains(ch.to_ascii_lowercase())).then_some(c)
        }) {
            return Err(Error::PlateCharacter {
                position,
                string: j + 1,
                of: strings.len(),
                character: c + 1,
            });
        }
    }
    for (j, s) in strings.iter().enumerate() {
        let uncorrectable = match decode_string(s) {
            Ok(d) if d.corrections_applied == 0 => continue,
            Ok(_) => false,
            Err(mk_codec::Error::BchUncorrectable(_)) => true,
            // A character added or left out gives a length no mk1 string
            // has (errata E53 M-m; journey J1 N7): the same refusal a
            // deleted character gets, not mk-codec's raw "invalid
            // data-part length".
            Err(mk_codec::Error::InvalidStringLength(_)) => true,
            Err(_) => continue,
        };
        return Err(Error::PlateChecksum {
            position,
            string: j + 1,
            of: strings.len(),
            uncorrectable,
        });
    }
    Ok(())
}

/// Parses a `[fingerprint/path]xpub` record (the path with `'` or `h`).
pub fn parse_record(position: usize, s: &str) -> Result<KeyInput, Error> {
    parse_record_in(position, s, KeyFlag::Keys)
}

/// [`parse_record`] for a value given in `flag` (spec PR 44 (4)).
fn parse_record_in(position: usize, s: &str, flag: KeyFlag) -> Result<KeyInput, Error> {
    let bad = |reason: &str| Error::KeyInput {
        position,
        reason: format!("not a `[fingerprint/path]xpub` record: {reason}"),
    };
    let rest = s.strip_prefix('[').ok_or_else(|| bad("no `[`"))?;
    let (origin, xpub) = rest.split_once(']').ok_or_else(|| bad("no `]`"))?;
    let (fp, path) = match origin.split_once('/') {
        Some((fp, path)) => (fp, path),
        None => (origin, ""),
    };
    if fp.len() != 8 {
        // An origin path where the fingerprint goes (`[m/…]`, `[270028'/…]`,
        // the form a line with no fingerprint invites): name the form that
        // reads (journeys r7 R7-9).
        let steps = if fp == "m" {
            path.to_owned()
        } else {
            origin.to_owned()
        };
        let looks_path = fp == "m" || fp.ends_with('\'') || fp.ends_with('h');
        if looks_path && format!("m/{steps}").parse::<DerivationPath>().is_ok() {
            // `[m]` and `[m/]` are the master path: the form is `[FINGERPRINT]`
            // (re-check r1 N-2).
            let at = if steps.is_empty() {
                String::new()
            } else {
                format!("/{steps}")
            };
            return Err(bad(&format!(
                "the brackets begin with an origin path, not the master fingerprint: write `[FINGERPRINT{at}]`, or `[00000000{at}]` where the seat-key line gives no fingerprint (a card made with `--no-fingerprints`)"
            )));
        }
        return Err(bad("the fingerprint is not 8 hex digits"));
    }
    let fingerprint = Fingerprint::from_str(fp).map_err(|_| bad("the fingerprint is not hex"))?;
    // BIP 32 serialises a key's depth in one byte: a longer path is no
    // key's origin, and a path is quoted in refusals only within that
    // bound (errata E47, review M13a r6).
    if path.split('/').count() > 255 {
        return Err(bad(
            "the path has more than 255 components (BIP 32's depth)",
        ));
    }
    let path = if path.is_empty() {
        DerivationPath::master()
    } else {
        // A fault is named by its kind, never quoted (errata E47, E52
        // R2-42).
        if path == "m" || path.starts_with("m/") {
            return Err(bad(
                "the path begins with `m/` inside the brackets: write the steps alone, `[fingerprint/84h/0h/0h]`",
            ));
        }
        DerivationPath::from_str(&format!("m/{path}")).map_err(|_| {
            bad("the path is not a BIP 32 path: write steps as numbers, each with `'` or `h` when hardened, separated by `/`")
        })?
    };
    let xpub = Xpub::from_str(xpub.trim()).map_err(|_| {
        if xpub.contains('/') {
            bad(
                "the xpub is followed by a derivation suffix (such as `/<0;1>/*` or `/0/*`): give the account key alone",
            )
        } else {
            bad("the xpub does not read as an xpub (a character is mistyped, so its checksum fails): copy it again from the signer")
        }
    })?;
    // The xpub must sit at the record's path (spec §7 `create` L8805-8808:
    // "a key at any other path is refused, naming the path to export it
    // at"; errata E52 R2-3, journey J4 N1): its depth is the path's length
    // and its child number the path's last step, as mk-codec's encoder
    // requires of a plate (`bytecode/encode.rs`, `XpubOriginPathMismatch`;
    // the master's empty path: depth 0, child 0). A key elsewhere would
    // seat a card whose seat can never sign. The path and the xpub's depth
    // and child are public (errata E47).
    let depth = path.len();
    let child = path
        .into_iter()
        .last()
        .copied()
        .unwrap_or(ChildNumber::Normal { index: 0 });
    // A key at depth 0 with no parent under a path is a foreign key as
    // `mr` prints a seat no seed or plate gave (spec §7 `member`
    // L10031-10035: depth 0, parent fingerprint 0, child number 0), or a
    // master key labelled with a path: no device's export of that path, so
    // the refusal says so rather than "the device exported another path"
    // (errata E52, review r1 fold N-3).
    let no_parent = xpub.depth == 0
        && xpub.parent_fingerprint == Fingerprint::default()
        && xpub.child_number == ChildNumber::Normal { index: 0 };
    if depth > 0 && no_parent {
        return Err(Error::KeyInput {
            position,
            reason: format!(
                "the record's xpub is at depth 0 with no parent, not at {}: a key as `mr` prints a seat no seed or plate gave (a foreign key, spec §7 `member`), not a device's export; give the key its device exports at {}, or its plate",
                path_shown(&path),
                path_shown(&path)
            ),
        });
    }
    // A path with no hardened step beside an xpub whose last step is
    // hardened is the shell's work (errata E53 nit, journey J4 N4): say so
    // before "export the key at".
    if depth > 0
        && usize::from(xpub.depth) == depth
        && xpub.child_number != child
        && path.into_iter().all(|c| c.is_normal())
        && xpub.child_number.is_hardened()
    {
        return Err(Error::KeyInput {
            position,
            reason: format!(
                "the record's path has no hardened step, but its xpub's last step is hardened: {}",
                flag.stripped_advice(false)
            ),
        });
    }
    if usize::from(xpub.depth) != depth || xpub.child_number != child {
        return Err(Error::KeyInput {
            position,
            reason: format!(
                "the record's xpub is at depth {}, child {}, not at {} (depth {depth}, child {child}): the device exported another path; export the key at {}",
                xpub.depth,
                xpub.child_number,
                path_shown(&path),
                path_shown(&path)
            ),
        });
    }
    Ok(KeyInput {
        position,
        source: KeySource::Record,
        fingerprint: Some(fingerprint),
        path,
        xpub,
    })
}

/// A path as `m/…` with `'` steps (`m` for the master's).
fn path_shown(p: &DerivationPath) -> String {
    if p.is_master() {
        "m".to_owned()
    } else {
        format!("m/{p}")
    }
}

/// The card's stub: md-codec's form-aware identity of its (0, 0) md1 `d`
/// (spec §2), the stub `create`, `upgrade` and `decode` print for minting.
pub fn card_stub(d: &Descriptor) -> Result<[u8; 4], Error> {
    Ok(card_stubs(d)?.printed)
}

/// The stubs the (0, 0) stub check accepts on a card (spec §2 "mk1
/// binding"): the printed one, and on a keyed card its template id beside
/// its `WalletPolicyId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardStubs {
    /// The stub printed for minting: the `WalletPolicyId` of a keyed card,
    /// else the template id.
    pub printed: [u8; 4],
    /// The template id a keyed card also accepts; `None` on a keyless card,
    /// whose printed stub is its template id.
    pub template: Option<[u8; 4]>,
}

impl CardStubs {
    /// Whether a plate carrying `stub` matches.
    pub fn accepts(&self, stub: &[u8; 4]) -> bool {
        *stub == self.printed || self.template.as_ref() == Some(stub)
    }

    /// Whether a plate carrying `stubs` matches (any of them).
    pub fn matched_by(&self, stubs: &[[u8; 4]]) -> bool {
        stubs.iter().any(|s| self.accepts(s))
    }

    /// The expected stub as the refusals and warnings print it: one form on
    /// a keyless card; both on a keyed card, "\<policy\> (the
    /// `WalletPolicyId`) or \<template\> (the template id)" (spec §2:
    /// `--accept-stub-mismatch` "prints the expected stub (both forms on a
    /// keyed card)"; this message naming both stubs stays *default*, the
    /// acceptance being the owner's, §9 Q40).
    pub fn shown(&self) -> String {
        match self.template {
            None => stub_hex(&self.printed),
            Some(t) => format!(
                "{} (the `WalletPolicyId`) or {} (the template id)",
                stub_hex(&self.printed),
                stub_hex(&t)
            ),
        }
    }
}

impl From<[u8; 4]> for CardStubs {
    /// One accepted stub.
    fn from(printed: [u8; 4]) -> CardStubs {
        CardStubs {
            printed,
            template: None,
        }
    }
}

/// One shape's stubs and the card seats it uses (spec §3 *Shapes*,
/// "Plate stubs").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeStubs {
    /// The shape's stubs ([`card_stubs`] of its payload).
    pub stubs: CardStubs,
    /// The card seats the shape uses (shape 0: 0 … n₀ − 1); `None` for a
    /// stub given alone, which stands for every seat.
    pub seats: Option<Vec<u8>>,
}

/// The stubs of a card: one [`ShapeStubs`] per shape (spec §3 *Shapes*,
/// "Plate stubs": a plate passes the stub check when any stub it carries is
/// any shape's, and a seat's plate is minted with the distinct stubs of the
/// shapes that use the seat). A one-shape card's set is its shape 0's, the
/// (0, 0) md1's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardStubSet {
    /// Shape 0 first.
    pub shapes: Vec<ShapeStubs>,
}

impl CardStubSet {
    /// The stubs of the shapes given as (payload, card seats used), shape 0
    /// first.
    pub fn of_shapes(shapes: &[(&Descriptor, Vec<u8>)]) -> Result<CardStubSet, Error> {
        shapes
            .iter()
            .map(|(d, seats)| {
                Ok(ShapeStubs {
                    stubs: card_stubs(d)?,
                    seats: Some(seats.clone()),
                })
            })
            .collect::<Result<Vec<_>, Error>>()
            .map(|shapes| CardStubSet { shapes })
    }

    /// The stubs of a decoded card, every shape's: shape k's from its
    /// payload P⁺_k ([`crate::card::CardShape::descriptor`]) and the card
    /// seats it uses.
    pub fn of_card(card: &crate::card::Card) -> Result<CardStubSet, Error> {
        let shapes = (0..card.shape_count())
            .map(|k| card.shape(k).map(|s| (s.descriptor(), s.seats())))
            .collect::<Result<Vec<_>, Error>>()?;
        CardStubSet::of_shapes(&shapes)
    }

    /// Whether a plate carrying `stubs` matches: when any stub it carries
    /// is any shape's.
    pub fn matched_by(&self, stubs: &[[u8; 4]]) -> bool {
        self.shapes.iter().any(|s| s.stubs.matched_by(stubs))
    }

    /// The expected stubs as the refusals and warnings print them: one
    /// shape's as [`CardStubs::shown`]; several shapes' joined by " or ",
    /// each distinct form once, shape 0's first.
    pub fn shown(&self) -> String {
        let mut forms: Vec<String> = Vec::new();
        for s in &self.shapes {
            let f = s.stubs.shown();
            if !forms.contains(&f) {
                forms.push(f);
            }
        }
        forms.join(" or ")
    }

    /// The distinct stubs a plate of the card seats `seats` is minted with:
    /// each using shape's printed stub, in shape order (spec §3 *Shapes*).
    pub fn for_seats(&self, seats: &[u8]) -> Vec<[u8; 4]> {
        let mut out: Vec<[u8; 4]> = Vec::new();
        for s in &self.shapes {
            let uses = s
                .seats
                .as_ref()
                .is_none_or(|used| seats.iter().any(|i| used.contains(i)));
            if uses && !out.contains(&s.stubs.printed) {
                out.push(s.stubs.printed);
            }
        }
        out
    }

    /// [`CardStubSet::for_seats`] of one card seat.
    pub fn for_seat(&self, seat: u8) -> Vec<[u8; 4]> {
        self.for_seats(&[seat])
    }

    /// Every distinct printed stub, in shape order.
    pub fn printed(&self) -> Vec<[u8; 4]> {
        let mut out: Vec<[u8; 4]> = Vec::new();
        for s in &self.shapes {
            if !out.contains(&s.stubs.printed) {
                out.push(s.stubs.printed);
            }
        }
        out
    }
}

impl From<CardStubs> for CardStubSet {
    /// One shape's stubs, standing for every seat.
    fn from(stubs: CardStubs) -> CardStubSet {
        CardStubSet {
            shapes: vec![ShapeStubs { stubs, seats: None }],
        }
    }
}

impl From<[u8; 4]> for CardStubSet {
    /// One accepted stub.
    fn from(printed: [u8; 4]) -> CardStubSet {
        CardStubs::from(printed).into()
    }
}

/// The stubs of `d`'s (0, 0) stub check, the one place that decides the
/// accepted set (spec §2 "mk1 binding"; §9 Q40, ruled by the owner,
/// "Accept both", 2026-10-04; journeys r3 R2-X4): a keyless card's template id; a keyed card's `WalletPolicyId`,
/// printed for minting, or its template id, which md computes from the
/// template alone, so plates minted from the keyless md1 of the same
/// wallet carry it.
pub fn card_stubs(d: &Descriptor) -> Result<CardStubs, Error> {
    let md = |e: md_codec::Error| Error::Md(e.to_string());
    let first4 = |b: &[u8; 16]| [b[0], b[1], b[2], b[3]];
    let template = first4(
        md_codec::identity::compute_wallet_descriptor_template_id(d)
            .map_err(md)?
            .as_bytes(),
    );
    if d.is_wallet_policy() {
        let policy = first4(
            md_codec::identity::compute_wallet_policy_id(d)
                .map_err(md)?
                .as_bytes(),
        );
        Ok(CardStubs {
            printed: policy,
            template: Some(template),
        })
    } else {
        Ok(CardStubs {
            printed: template,
            template: None,
        })
    }
}

/// The "(0, 0) stub" line of `create` and `decode` (spec §2): a one-shape
/// card's is shape 0's stub, the `--policy-id-stub` of every `mk encode`
/// line; a card of several shapes lists every shape's, since a seat's `mk
/// encode` line carries the stub of each shape that uses it (FOLLOWUPS
/// `mr-mk-encode-stub-list`; the spec words no line for several shapes, so
/// this is the plainest).
pub fn stub_line(stubs: &CardStubSet) -> String {
    let printed = stubs.printed();
    if stubs.shapes.len() == 1 || printed.len() == 1 {
        let s = stub_hex(&printed[0]);
        return format!("(0, 0) stub: {s} (the `--policy-id-stub {s}` of every `mk encode` line)");
    }
    let parts: Vec<String> = stubs
        .shapes
        .iter()
        .enumerate()
        .map(|(k, sh)| format!("{} (shape {k}'s)", stub_hex(&sh.stubs.printed)))
        .collect();
    format!(
        "(0, 0) stub: {}; each `mk encode` line carries the `--policy-id-stub` of every shape that uses its seat",
        parts.join(", ")
    )
}

/// A stub as `mk encode --policy-id-stub` takes it: 8 lower-case hex digits.
pub fn stub_hex(stub: &[u8; 4]) -> String {
    bitcoin::hex::DisplayHex::to_lower_hex_string(&stub[..])
}

/// The advice of a refusing verb's stub-mismatch refusal
/// ([`Error::StubMismatch`]), naming only flags the verb has (review M11
/// m-6): every refusing verb takes `--accept-stub-mismatch`; only `upgrade`
/// takes a funded witness (`--funded-address`, spec §7 `upgrade`). The
/// remedy counts the `plates` the refusal names: "to use it" for one, "to
/// use them" for more (spec §2, PR 49 (7), journeys r5 J4 N2).
pub fn stub_advice(verb: SeatVerb, plates: usize) -> String {
    let them = if plates == 1 { "it" } else { "them" };
    let name = match verb {
        SeatVerb::Create => "mr create",
        SeatVerb::Upgrade => {
            return format!(
                "pass `--accept-stub-mismatch` to `mr upgrade` to use {them}, or confirm the keys with `--funded-address ADDRESS --index I`"
            );
        }
        SeatVerb::Member => "mr member",
        SeatVerb::Address => "mr address",
        SeatVerb::ForSpend => "mr member --for-spend",
        SeatVerb::Decode | SeatVerb::Verify | SeatVerb::Export => {
            return "re-mint the plates for this card".to_owned();
        }
    };
    format!("pass `--accept-stub-mismatch` to `{name}` to use {them}")
}

/// The stub check at (0, 0) (spec §2). A plate that carries none of
/// `expected`'s stubs ([`CardStubSet`]: every shape's, [`card_stubs`]: on a
/// keyed shape its `WalletPolicyId` or its template id) is a mismatch: refused in `create`, `upgrade`, `member`,
/// `address` and `member --for-spend` unless `accept`
/// (`--accept-stub-mismatch`) or `witness` (a funded witness) downgrades it
/// to a loud warning; a loud warning in `export` (and `decode`, which takes
/// no plates); in `verify` a failure with no override
/// ([`Error::StubMismatchVerify`], r43 I-3, r44 M-3: the plate must be
/// re-minted). A surplus plate is set aside before this check (the
/// seating's). Records carry no stub and are not checked. Returns the
/// warning lines.
pub fn check_stubs(
    expected: impl Into<CardStubSet>,
    keys: &[KeyInput],
    verb: SeatVerb,
    accept: bool,
    witness: bool,
) -> Result<Vec<String>, Error> {
    check_stubs_on(expected, keys, verb, accept, witness, &[])
}

/// [`check_stubs`] on a card that declares `card_fps` (its Fingerprints
/// TLV, `00000000` left out; empty without one): a mismatched plate whose
/// fingerprint is none of them looks like another card's plate, and the
/// warning, or `verify`'s refusal, says so (errata E52 R2-17, journey J7
/// N5). The seating itself is as spec §4 L4532-4550 has it.
pub fn check_stubs_on(
    expected: impl Into<CardStubSet>,
    keys: &[KeyInput],
    verb: SeatVerb,
    accept: bool,
    witness: bool,
    card_fps: &[Fingerprint],
) -> Result<Vec<String>, Error> {
    let expected: CardStubSet = expected.into();
    let foreign: Vec<String> = keys
        .iter()
        .filter_map(|k| match (&k.source, k.fingerprint) {
            (KeySource::Plate { stubs }, Some(f))
                if !expected.matched_by(stubs) && !card_fps.is_empty() && !card_fps.contains(&f) =>
            {
                Some(format!(
                    "{} looks like another card's plate (stub {}, fp {f}): check that you hold this card's kit",
                    k.label(),
                    stubs.iter().map(stub_hex).collect::<Vec<_>>().join(", ")
                ))
            }
            _ => None,
        })
        .collect();
    let bad: Vec<String> = keys
        .iter()
        .filter_map(|k| match &k.source {
            KeySource::Plate { stubs } if !expected.matched_by(stubs) => Some(format!(
                "{} carries {}",
                k.label(),
                stubs.iter().map(stub_hex).collect::<Vec<_>>().join(", ")
            )),
            _ => None,
        })
        .collect();
    if bad.is_empty() {
        return Ok(Vec::new());
    }
    let plates = bad.join("; ");
    let count = bad.len();
    if verb == SeatVerb::Verify {
        return Err(Error::StubMismatchVerify {
            expected: expected.shown(),
            plates,
            foreign: foreign.join("; "),
        });
    }
    let refusing = matches!(
        verb,
        SeatVerb::Create
            | SeatVerb::Upgrade
            | SeatVerb::Member
            | SeatVerb::Address
            | SeatVerb::ForSpend
    );
    if refusing && !accept && !witness {
        return Err(Error::StubMismatch {
            expected: expected.shown(),
            plates,
            advice: stub_advice(verb, count),
            foreign: foreign.join("; "),
        });
    }
    let why = if witness {
        ": the funded witness confirms the keys"
    } else if accept {
        ": accepted by `--accept-stub-mismatch`"
    } else {
        ""
    };
    let mut lines = vec![format!(
        "stub mismatch: this card's (0, 0) stub is {}; {plates}{why}",
        expected.shown()
    )];
    lines.extend(foreign);
    Ok(lines)
}

/// One slot of the §4 rule: a seat, its resolved origin path and the
/// fingerprint the card declares for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    /// The stored seat.
    pub seat: u8,
    /// Its origin path.
    pub path: DerivationPath,
    /// Its declared master fingerprint (the card's Fingerprints TLV).
    pub fingerprint: Option<Fingerprint>,
}

/// Whether `key` satisfies `slot` (spec §4: "its origin path equals the
/// slot's and, if the slot declares a fingerprint, the key's plate carries
/// that same fingerprint").
pub fn satisfies(key: &KeyInput, slot: &Slot) -> bool {
    key.path == slot.path && slot.fingerprint.is_none_or(|f| key.fingerprint == Some(f))
}

/// Refuses a key bound to `slot` that does not satisfy it ([`satisfies`]):
/// [`Error::BindingNotSatisfying`], naming its origin path when that
/// differs, else the fingerprint the slot declares.
pub fn check_satisfies(key: &KeyInput, slot: &Slot) -> Result<(), Error> {
    check_satisfies_in(key, slot, std::slice::from_ref(slot), None)
}

/// [`check_satisfies`] among all the card's `slots`: a key refused for its
/// fingerprint that another seat at its path declares names that seat (errata
/// E54 R4-11; journey J5 M3), and ends with the seat-key pointer (spec fold
/// "Seat advice simplified": "bind it `@<j>=`" dropped). With `md1`
/// (`upgrade`'s binding check, spec §7 `upgrade`, spec PR 69 (3), the
/// md1's keyed seats and their xpubs), a key at its slot's path refused at
/// a slot that declares `00000000` names the record that satisfies it,
/// written `[00000000/<path>]XPUB`; one that carries a fingerprint \<F\>,
/// not `00000000`, other than the \<C\> the md1 declares reads "(the md1
/// card declares fingerprint \<C\> for it, and this key carries \<F\>)", and
/// where \<F\> is the one the md1 declares for a seat at that path whose xpub
/// the md1 carries and this key is not, it says so; each ends with the
/// pointer.
pub fn check_satisfies_in(
    key: &KeyInput,
    slot: &Slot,
    slots: &[Slot],
    md1: Option<&[(u8, Xpub)]>,
) -> Result<(), Error> {
    if satisfies(key, slot) {
        return Ok(());
    }
    let zero = Fingerprint::from([0u8; 4]);
    let pointer = format!(": {}", crate::error::SEAT_KEY_POINTER);
    if key.path != slot.path {
        return Err(Error::BindingNotSatisfying {
            seat: slot.seat,
            bound: key.label(),
            why: format!(
                "its path is {}, the seat's {}",
                show_path(&key.path),
                show_path(&slot.path)
            ),
            tail: String::new(),
        });
    }
    let declared = slot.fingerprint.map(|f| f.to_string()).unwrap_or_default();
    // The seat at this path that declares the key's fingerprint, if any.
    let other = key.fingerprint.and_then(|kf| {
        slots
            .iter()
            .find(|s| s.seat != slot.seat && s.path == key.path && s.fingerprint == Some(kf))
            .map(|s| (kf, s.seat))
    });
    if let Some(keyed) = md1 {
        if slot.fingerprint == Some(zero) {
            let mut why = format!("the card declares fingerprint {declared} for it");
            if let Some((kf, j)) = other {
                why.push_str(&format!(
                    "; {} carries fingerprint {kf}, which the card declares for seat @{j}",
                    key.label()
                ));
            }
            return Err(Error::BindingNotSatisfying {
                seat: slot.seat,
                bound: key.label(),
                why,
                tail: format!(
                    ": give it as `[00000000/{}]XPUB`, the record its signer exports at {} with 00000000 in place of its fingerprint",
                    key.path,
                    show_path(&key.path)
                ),
            });
        }
        if let Some(kf) = key.fingerprint.filter(|f| *f != zero) {
            // Spec §7 `upgrade` (spec fold "Seat advice simplified"): the
            // md1's fingerprint and the key's; at a seat @<j> whose xpub the
            // md1 carries and this key is not, the swap form.
            let swap = other.and_then(|(_, j)| {
                keyed
                    .iter()
                    .find(|(s, x)| {
                        *s == j
                            && !(x.public_key == key.xpub.public_key
                                && x.chain_code == key.xpub.chain_code)
                    })
                    .map(|_| j)
            });
            let why = match swap {
                Some(j) => format!(
                    "the md1 card declares fingerprint {declared} for it, and this key carries {kf}, which the md1 declares for seat @{j}, whose xpub the md1 carries and this key is not"
                ),
                None if other.is_none() => format!(
                    "the md1 card declares fingerprint {declared} for it, and this key carries {kf}"
                ),
                None => format!(
                    "the card declares fingerprint {declared} for it; {} carries fingerprint {kf}, which the card declares for seat @{}",
                    key.label(),
                    other.map_or(0, |(_, j)| j)
                ),
            };
            return Err(Error::BindingNotSatisfying {
                seat: slot.seat,
                bound: key.label(),
                why,
                tail: pointer,
            });
        }
    }
    let mut why = format!("the card declares fingerprint {declared} for it");
    let mut tail = String::new();
    if let Some((kf, j)) = other {
        why.push_str(&format!(
            "; {} carries fingerprint {kf}, which the card declares for seat @{j}",
            key.label()
        ));
        tail = pointer;
    }
    Err(Error::BindingNotSatisfying {
        seat: slot.seat,
        bound: key.label(),
        why,
        tail,
    })
}

/// `m/<path>`, as the texts print a path.
pub fn show_path(p: &DerivationPath) -> String {
    if p.is_empty() {
        "m".into()
    } else {
        format!("m/{p}")
    }
}

fn falling(n: usize, k: usize) -> u128 {
    ((n - k + 1)..=n).fold(1u128, |acc, x| acc.saturating_mul(x as u128))
}

/// An origin group the rule left undecided in a recovery verb: its slots and
/// the keys that may fill them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginGroup {
    /// The path.
    pub path: DerivationPath,
    /// The undecided slots.
    pub seats: Vec<u8>,
    /// The keys (indexes into the keys given to [`seat_keys`]).
    pub keys: Vec<usize>,
}

impl OriginGroup {
    /// Its number of seatings: g!/(g − k)! for g keys and k slots, k!/(k −
    /// g)! when g < k (spec §7).
    pub fn count(&self) -> u128 {
        let (g, k) = (self.keys.len(), self.seats.len());
        if g >= k { falling(g, k) } else { falling(k, g) }
    }

    /// Its number of seatings that give distinct scripts (spec §7: "two
    /// seatings count once only when they differ by a permutation inside
    /// one sorted group whose placeholders occur nowhere else"): the ways
    /// to give its keys to its seats when the seats of one sorted group
    /// (`groups`, from [`sorted_groups`]) are one unordered bin. Equals
    /// [`OriginGroup::count`] when no sorted group holds two of its seats.
    pub fn count_sorted(&self, groups: &[BTreeSet<u8>]) -> u128 {
        let bins = seat_bins(&self.seats, groups);
        let (g, k) = (self.keys.len(), self.seats.len());
        // dp[m]: ways to place m of the g distinct keys into the bins so far
        // (order inside a bin not counted). With g ≥ k every seat is filled;
        // with g < k every key is placed and some seats stay empty.
        let choose = |n: usize, r: usize| -> u128 {
            (0..r).fold(1u128, |acc, i| {
                acc.saturating_mul((n - i) as u128) / (i as u128 + 1)
            })
        };
        let mut dp = vec![0u128; g + 1];
        dp[0] = 1;
        for b in &bins {
            let c = b.len();
            let mut next = vec![0u128; g + 1];
            for m in 0..=g {
                if dp[m] == 0 {
                    continue;
                }
                let ts: Vec<usize> = if g >= k { vec![c] } else { (0..=c).collect() };
                for t in ts {
                    if m + t <= g {
                        next[m + t] =
                            next[m + t].saturating_add(dp[m].saturating_mul(choose(g - m, t)));
                    }
                }
            }
            dp = next;
        }
        dp[if g >= k { k } else { g }]
    }
}

/// `seats` split into bins: the seats of one sorted group together, every
/// other seat alone; in the seats' order.
pub fn seat_bins(seats: &[u8], groups: &[BTreeSet<u8>]) -> Vec<Vec<u8>> {
    let mut bins: Vec<Vec<u8>> = Vec::new();
    for &s in seats {
        match groups.iter().position(|g| g.contains(&s)) {
            Some(gi) => match bins
                .iter_mut()
                .find(|b| b.first().is_some_and(|f| groups[gi].contains(f)))
            {
                Some(b) => b.push(s),
                None => bins.push(vec![s]),
            },
            None => bins.push(vec![s]),
        }
    }
    bins
}

/// The seat check of a key placed at a seat beside the run's other seats'
/// keys, or the seats the run holds no key for ([`PlateSeating::check`]).
pub type SeatCheckAt<'a> = dyn Fn(u8, &Xpub) -> Result<String, Vec<u8>> + 'a;

/// The §4 rule's outcome over some slots and keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlateSeating {
    /// Each filled seat and the index of its key.
    pub filled: BTreeMap<u8, usize>,
    /// The keys set aside first, with the printed line.
    pub set_aside: Vec<(usize, String)>,
    /// Slots nothing filled.
    pub missing: Vec<u8>,
    /// Keys at a seat's path left over.
    pub surplus: Vec<usize>,
    /// Keys that satisfied two slots in step (1): (key, seat, seat).
    pub conflicts: Vec<(usize, u8, u8)>,
    /// Recovery verbs: the undecided groups.
    pub undecided: Vec<OriginGroup>,
    /// Loud warnings (recovery verbs: fingerprints).
    pub warnings: Vec<String>,
}

impl PlateSeating {
    /// The rule's failure (spec §4: "After (3) the rule **fails** unless every
    /// slot is filled by a key that satisfies it, every key is used once, and
    /// no key satisfied two slots in step (1); a failure names the gap").
    ///
    /// `seat_check` gives the seat check of a key placed at a seat beside
    /// the run's other seats' keys, or the seats the run holds no key for
    /// (the fingerprint-mismatch refusal's comparison, spec §4, journeys r7
    /// R7-1, R7-2).
    pub fn check(
        &self,
        keys: &[&KeyInput],
        slots: &[Slot],
        seat_check: &SeatCheckAt<'_>,
    ) -> Result<(), Error> {
        let fail = |gap: String| Err(Error::SeatingRule { gap });
        if let Some((k, a, b)) = self.conflicts.first() {
            return fail(format!(
                "{} satisfies the fingerprints of seats @{a} and @{b}: conflicting fingerprint",
                keys[*k].label()
            ));
        }
        if let Some(seat) = self.missing.first() {
            let p = slots
                .iter()
                .find(|s| s.seat == *seat)
                .map(|s| show_path(&s.path))
                .unwrap_or_default();
            return fail(format!("seat @{seat} ({p}): missing plate"));
        }
        if let Some(k) = self.surplus.first() {
            let key = keys[*k];
            let seat = slots
                .iter()
                .filter(|s| s.path == key.path)
                .map(|s| s.seat)
                .min()
                .unwrap_or_default();
            // A seat that declares `00000000` takes only a plate carrying
            // it (spec §4 step (1), §9 Q38; errata E51 "fix-list Minors and
            // Nits"): said, since no seating seats this plate there.
            let zero = Some(Fingerprint::from([0u8; 4]));
            if let Some(z) = slots
                .iter()
                .find(|s| s.path == key.path && s.fingerprint == zero && key.fingerprint != zero)
            {
                return Err(Error::SeatingRuleZeroFingerprint {
                    gap: format!(
                        "{} at seat @{}'s path {} carries {}, and the card declares master fingerprint 00000000 for seat @{}, which only a plate carrying 00000000 satisfies (§4); give the seat's mk1 plate minted from its key record",
                        key.label(),
                        z.seat,
                        show_path(&key.path),
                        key.fingerprint.map_or_else(
                            || "no fingerprint".to_owned(),
                            |f| format!("fingerprint {f}")
                        ),
                        z.seat
                    ),
                });
            }
            // A key whose fingerprint no seat at its path declares is no
            // seat's, and `--try-seatings` cannot seat it (errata E53 batch
            // N1, M-f; journeys J1 N4, J5 M-2): both fingerprints are named.
            let at: Vec<&Slot> = slots.iter().filter(|s| s.path == key.path).collect();
            let declared: Vec<Fingerprint> = at.iter().filter_map(|s| s.fingerprint).collect();
            if let Some(kf) = key.fingerprint.filter(|f| !declared.contains(f)) {
                let p = show_path(&key.path);
                let kind = if key.is_plate() { "plate" } else { "record" };
                // The likely causes, the key's seat check as data and the
                // seat-key pointer; never a re-mint: the card's fingerprint
                // copied onto another key would launder it (spec §4, journeys
                // r7 R7-1, review r233 M-2, r235 M-1; spec fold "Seat advice
                // simplified").
                let gap = match (&at[..], declared.first()) {
                    ([one], Some(cf)) => format!(
                        "{} at seat @{}'s path {p} carries fingerprint {kf}, but the card declares {cf} for seat @{}: most likely another wallet's {kind}, or the seat's seed exported without its passphrase; {}; {}",
                        key.label(),
                        one.seat,
                        one.seat,
                        compare_text(seat_check(one.seat, &key.xpub), one.seat, false),
                        crate::error::SEAT_KEY_POINTER,
                    ),
                    // Several seats share the path: each one's fingerprint,
                    // and the key's seat check at each (spec §4, review r275
                    // I-2: the plate's seat is then unknown).
                    (_, Some(_)) => {
                        let list: Vec<String> = at
                            .iter()
                            .filter_map(|s| s.fingerprint.map(|f| format!("@{} {f}", s.seat)))
                            .collect();
                        let seats: Vec<u8> = at
                            .iter()
                            .filter(|s| s.fingerprint.is_some())
                            .map(|s| s.seat)
                            .collect();
                        format!(
                            "{} carries fingerprint {kf}, which no seat at {p} declares ({}); {}; {}",
                            key.label(),
                            list.join(", "),
                            compare_texts(seat_check, &seats, &key.xpub),
                            crate::error::SEAT_KEY_POINTER,
                        )
                    }
                    _ => String::new(),
                };
                if !gap.is_empty() {
                    return Err(Error::SeatingRulePlate { gap });
                }
            }
            // A plate with no origin fingerprint at the path of a seat that
            // declares one satisfies none of them (§4 step (1)): `verify`
            // said so; so does every verb (errata E54 R4-10; journey J2
            // F2).
            if key.fingerprint.is_none() {
                // A seat a plate already fills is not asking for this one:
                // with every declared seat at the path filled, this plate is
                // surplus (errata E54 "Minors review fold r1" N2).
                let open: Vec<(u8, Fingerprint)> = at
                    .iter()
                    .filter(|s| !self.filled.contains_key(&s.seat))
                    .filter_map(|s| {
                        s.fingerprint
                            .filter(|f| Some(*f) != zero)
                            .map(|f| (s.seat, f))
                    })
                    .collect();
                if let Some(&(s0, cf)) = open.first() {
                    let p = show_path(&key.path);
                    // Never the card's fingerprint copied onto it: that
                    // would launder another wallet's key (spec §4, journeys
                    // r7 R7-1); the key's seat check at each such seat, as
                    // data, then the seat-key pointer (spec fold "Seat advice
                    // simplified", review r275 I-2).
                    let kind = if key.is_plate() { "plate" } else { "record" };
                    let seats: Vec<u8> = open.iter().map(|(s, _)| *s).collect();
                    return Err(Error::SeatingRulePlate {
                        gap: format!(
                            "{} at seat @{s0}'s path {p} carries no origin fingerprint, and the card declares {cf} for seat @{s0}: md cannot seat it, and it may be another wallet's {kind}; {}; {}",
                            key.label(),
                            compare_texts(seat_check, &seats, &key.xpub),
                            crate::error::SEAT_KEY_POINTER,
                        ),
                    });
                }
            }
            return fail(format!(
                "{} at seat @{seat}'s path {}: surplus plate",
                key.label(),
                show_path(&key.path)
            ));
        }
        Ok(())
    }

    /// The number of seatings of the undecided groups.
    pub fn count(&self) -> u128 {
        self.undecided.iter().map(OriginGroup::count).product()
    }
}

/// The line of a key at no slot's path (spec §4: "plate at \<path\>: no seat
/// of this card"): a seat's path under the other coin type is the plate or
/// record of the other network, which the line names with its flag (errata
/// E51 item 10; spec §7 L8536-8540). `fits`: another key given is at a
/// slot's path, so a rerun on the other network would break it (errata E56
/// R6-3).
pub fn no_seat_line(
    key: &KeyInput,
    slots: &[Slot],
    network: Network,
    fits: bool,
    rerun: Rerun,
) -> String {
    let other = other_coin_path(&key.path)
        .and_then(|q| slots.iter().find(|s| s.path == q))
        .map(|s| {
            let remedy = if fits {
                coin_odd_remedy(network)
            } else {
                coin_remedy(coin_of(&key.path), rerun).to_owned()
            };
            format!(
                " with `--network {network}`; it is seat @{}'s path {remedy}",
                s.seat
            )
        })
        .unwrap_or_default();
    format!(
        "{} at {}: no seat of this card{other}",
        if key.is_plate() {
            format!("input {}: plate", key.position)
        } else {
            key.kind().to_owned()
        },
        show_path(&key.path)
    )
}

/// The tail a seating puts on [`no_seat_line`] for a key at a pre-release
/// build's path (purpose 499') on a card whose seats, `slots` (every seat,
/// filled or not), are all on this release's paths: the key is named a
/// pre-release one, with the path of the one seat it would fill in this
/// release and how to replace it there (review JF5 minors r1 N4: with every
/// seat already filled by a seed, no missing seat's note names it). Empty
/// for any other key, and on a card any seat of which is not at this
/// release's purpose (an `upgrade`-issued card's explicit paths, at 499' or
/// at another purpose: no seat's path is this release's there; review B3N
/// r1 M-1).
pub fn pre_release_tail(key: &KeyInput, slots: &[Slot]) -> String {
    let first = |p: &DerivationPath, n: u32| {
        p.as_ref()
            .first()
            .is_some_and(|c| *c == ChildNumber::Hardened { index: n })
    };
    let old = crate::layout::PRE_RELEASE_PURPOSE;
    if !first(&key.path, old)
        || !slots
            .iter()
            .all(|s| first(&s.path, crate::layout::PURPOSE_NUMBER))
    {
        return String::new();
    }
    let rest = &key.path.as_ref()[1..];
    let seats: BTreeSet<u8> = slots
        .iter()
        .filter(|s| first(&s.path, crate::layout::PURPOSE_NUMBER) && s.path.as_ref()[1..] == *rest)
        .map(|s| s.seat)
        .collect();
    let head = format!(": its path is a pre-release build's (purpose {old}')");
    match (seats.len(), seats.first()) {
        (1, Some(&i)) => {
            let path = slots
                .iter()
                .find(|s| s.seat == i)
                .map(|s| show_path(&s.path))
                .unwrap_or_default();
            let remedy = if key.is_plate() {
                format!(
                    "to keep a plate for seat @{i}, re-mint it with the `mk encode` line `mr create` prints for that seat"
                )
            } else {
                format!("to keep a record for seat @{i}, export the key again at that path")
            };
            format!("{head}, and this release's path for seat @{i} is {path}: {remedy}")
        }
        _ => format!(
            "{head}, and this release's paths begin {}'",
            crate::layout::PURPOSE_NUMBER
        ),
    }
}

/// The heir's §4 rule over `slots` and `keys`, in the card's network: first
/// the set-aside (a key at no slot's path, "plate at \<path\>: no seat of this
/// card"; a key whose xpub cannot be the key at its path in `network`,
/// [`xpub_gap`]), then steps (1), (2) and (3). In a recovery verb (`recovery`) a
/// missing or different fingerprint is a loud warning, and canonical order
/// is not trusted: each origin group still undecided is left to
/// `--try-seatings`. Duplicate keys are refused first. Its set-aside lines
/// name a rerun in the bare form ([`seat_keys_in`] names the form).
pub fn seat_keys(
    slots: &[Slot],
    keys: &[&KeyInput],
    network: Network,
    recovery: bool,
) -> Result<PlateSeating, Error> {
    seat_keys_in(slots, keys, network, recovery, Rerun::Bare)
}

/// [`seat_keys`], its set-aside lines naming a rerun in `rerun`'s form (spec
/// §7 `--network` *The tip in a rerun*, text (a)).
pub fn seat_keys_in(
    slots: &[Slot],
    keys: &[&KeyInput],
    network: Network,
    recovery: bool,
    rerun: Rerun,
) -> Result<PlateSeating, Error> {
    for (i, a) in keys.iter().enumerate() {
        for b in &keys[i + 1..] {
            if a.key_bytes() == b.key_bytes() {
                return Err(Error::DuplicatePlateKey {
                    a: a.label(),
                    b: b.label(),
                });
            }
        }
    }
    let mut out = PlateSeating::default();
    let mut live: BTreeSet<usize> = BTreeSet::new();
    let fits = keys.iter().any(|k| slots.iter().any(|s| s.path == k.path));
    for (k, key) in keys.iter().enumerate() {
        if slots.iter().any(|s| s.path == key.path) {
            // An xpub that cannot be the key at its own origin path is set
            // aside here, not seated to be refused at registration (the M10a
            // fold, CD m-5).
            if let Some(gap) = xpub_gap(&key.xpub, &key.path, network, key.fingerprint) {
                out.set_aside.push((
                    k,
                    format!(
                        "{} at {}: {gap}: set aside, not seated",
                        key.label(),
                        show_path(&key.path)
                    ),
                ));
                continue;
            }
            live.insert(k);
        } else {
            out.set_aside
                .push((k, no_seat_line(key, slots, network, fits, rerun)));
        }
    }
    if recovery {
        for &k in &live {
            let key = keys[k];
            let declared: Vec<Fingerprint> = slots
                .iter()
                .filter(|s| s.path == key.path)
                .filter_map(|s| s.fingerprint)
                .collect();
            if declared.is_empty() {
                continue;
            }
            match key.fingerprint {
                None => out.warnings.push(format!(
                    "{} carries no fingerprint, and the card declares one for {}: it is seated by origin path only",
                    key.label(),
                    show_path(&key.path)
                )),
                Some(f) if !declared.contains(&f) => out.warnings.push(format!(
                    "{} carries fingerprint {f}, which no seat at {} declares: it is seated by origin path only",
                    key.label(),
                    show_path(&key.path)
                )),
                _ => {}
            }
        }
    }
    let mut open: Vec<&Slot> = slots.iter().collect();
    // (1) A slot that declares a fingerprint takes the one key that
    // satisfies it; a key that is the one for two such slots is a conflict.
    let mut step1: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    for s in open.iter().filter(|s| s.fingerprint.is_some()) {
        let sat: Vec<usize> = live
            .iter()
            .copied()
            .filter(|&k| satisfies(keys[k], s))
            .collect();
        if let [k] = sat[..] {
            step1.entry(k).or_default().push(s.seat);
        }
    }
    let mut conflicted = BTreeSet::new();
    for (k, seats) in &step1 {
        if seats.len() > 1 {
            out.conflicts.push((*k, seats[0], seats[1]));
            conflicted.insert(*k);
        } else {
            out.filled.insert(seats[0], *k);
            live.remove(k);
        }
    }
    live.retain(|k| !conflicted.contains(k));
    open.retain(|s| !out.filled.contains_key(&s.seat));
    // (2) A slot satisfied by exactly one remaining key takes it (by origin
    // path alone in a recovery verb).
    // On an origin path several seats share, a key whose fingerprint differs
    // from the one a slot declares decides no seat there: it is left to the
    // candidate seatings (spec §4, r43 I-4).
    let shared = |s: &Slot| slots.iter().filter(|o| o.path == s.path).count() > 1;
    let sat = |key: &KeyInput, s: &Slot| {
        if recovery {
            key.path == s.path
        } else {
            satisfies(key, s)
        }
    };
    let decides = |key: &KeyInput, s: &Slot| {
        sat(key, s)
            && !(recovery
                && shared(s)
                && matches!((key.fingerprint, s.fingerprint), (Some(p), Some(c)) if p != c))
    };
    loop {
        let mut took = false;
        for s in &open {
            let fits: Vec<usize> = live.iter().copied().filter(|&k| sat(keys[k], s)).collect();
            let fits: Vec<usize> = match fits[..] {
                [k] if !decides(keys[k], s) => Vec::new(),
                _ => fits,
            };
            if let [k] = fits[..] {
                out.filled.insert(s.seat, k);
                live.remove(&k);
                took = true;
            }
        }
        open.retain(|s| !out.filled.contains_key(&s.seat));
        if !took {
            break;
        }
    }
    // (3) Canonical order within each origin; a recovery verb leaves the
    // group undecided instead.
    let paths: BTreeSet<DerivationPath> = open.iter().map(|s| s.path.clone()).collect();
    for p in paths {
        let mut group: Vec<&Slot> = open.iter().copied().filter(|s| s.path == p).collect();
        group.sort_by_key(|s| s.seat);
        let mut ks: Vec<usize> = live
            .iter()
            .copied()
            .filter(|&k| group.iter().any(|s| sat(keys[k], s)))
            .collect();
        ks.sort_by_key(|&k| keys[k].key_bytes());
        if recovery {
            if ks.is_empty() {
                out.missing.extend(group.iter().map(|s| s.seat));
            } else {
                out.undecided.push(OriginGroup {
                    path: p.clone(),
                    seats: group.iter().map(|s| s.seat).collect(),
                    keys: ks.clone(),
                });
                for k in &ks {
                    live.remove(k);
                }
            }
            continue;
        }
        let mut ki = ks.into_iter().peekable();
        for s in group {
            match ki.peek() {
                Some(&k) if satisfies(keys[k], s) => {
                    out.filled.insert(s.seat, k);
                    live.remove(&k);
                    ki.next();
                }
                _ => out.missing.push(s.seat),
            }
        }
    }
    out.missing.sort_unstable();
    out.surplus = live.into_iter().collect();
    Ok(out)
}

/// Why `xpub` cannot be the key at origin `path` of a master with
/// fingerprint `master` in `network` (render's seat check, spec §5c): another
/// network; with a non-empty path, a depth other than its length or a child
/// number other than its last component, and at depth 1 a parent
/// fingerprint other than the master's; with an empty path, not a master
/// key. `None` when it can be.
pub fn xpub_gap(
    xpub: &Xpub,
    path: &DerivationPath,
    network: Network,
    master: Option<Fingerprint>,
) -> Option<String> {
    if xpub.network != network.to_bitcoin().into() {
        return Some(format!("an xpub of another network than {network:?}"));
    }
    let comps = path.as_ref();
    match comps.last() {
        None => (xpub.depth != 0
            || xpub.child_number != (ChildNumber::Normal { index: 0 })
            || xpub.parent_fingerprint != Fingerprint::default())
        .then(|| {
            format!(
                "depth {}, child number {} and parent fingerprint {}, but its origin is the master key",
                xpub.depth, xpub.child_number, xpub.parent_fingerprint
            )
        }),
        Some(last) => {
            if usize::from(xpub.depth) != comps.len() {
                Some(format!(
                    "depth {}, but its origin path has {} components",
                    xpub.depth,
                    comps.len()
                ))
            } else if xpub.child_number != *last {
                Some(format!(
                    "child number {}, but its origin path ends in {last}",
                    xpub.child_number
                ))
            } else {
                match (comps.len(), master) {
                    (1, Some(f)) if xpub.parent_fingerprint != f => Some(format!(
                        "parent fingerprint {}, but the master fingerprint is {f}",
                        xpub.parent_fingerprint
                    )),
                    _ => None,
                }
            }
        }
    }
}

/// A path's SLIP-44 coin type, its second component when that is `0'` or
/// `1'` (spec §3: "0 on mainnet, 1 on signet, testnet and regtest").
pub fn coin_of(p: &DerivationPath) -> Option<u32> {
    match p.as_ref().get(1) {
        Some(ChildNumber::Hardened { index }) if *index <= 1 => Some(*index),
        _ => None,
    }
}

/// The path with the other coin type, when it has one ([`coin_of`]).
pub fn other_coin_path(p: &DerivationPath) -> Option<DerivationPath> {
    let c = coin_of(p)?;
    let mut v: Vec<ChildNumber> = p.as_ref().to_vec();
    v[1] = ChildNumber::Hardened { index: 1 - c };
    Some(DerivationPath::from(v))
}

/// The form of a rerun a verb prints (spec §7 `--network` *The tip in a
/// rerun*, mr-batch-3 item (7)): a verb that takes a tip names it, since the
/// bare rerun followed with the run's own tip is refused on the tip;
/// `verify`, `lost-or-stolen`, `decode` and an `export` run without
/// `--height`, whose bare rerun runs, keep the bare form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rerun {
    /// "rerun with `--network …`" alone.
    Bare,
    /// "rerun with `--network …` and <the network's> tip in `--height` and
    /// `--time`".
    Tip,
}

/// "on \<network\>: rerun with `--network …`" for a path of coin type
/// `coin` (errata E51 item 10), in `rerun`'s form (text (a) of spec §7
/// `--network` *The tip in a rerun*).
pub fn coin_remedy(coin: Option<u32>, rerun: Rerun) -> &'static str {
    match (coin, rerun) {
        (Some(0), Rerun::Bare) => "on mainnet: rerun with `--network main`",
        (Some(0), Rerun::Tip) => {
            "on mainnet: rerun with `--network main` and a mainnet tip in `--height` and `--time`"
        }
        (_, Rerun::Bare) => {
            "on a test network: rerun with `--network signet`, `--network testnet` or \
             `--network regtest`"
        }
        (_, Rerun::Tip) => {
            "on a test network: rerun with `--network signet`, `--network testnet` or \
             `--network regtest` and that network's tip in `--height` and `--time`"
        }
    }
}

/// `create`'s lead when every key it refuses for its path is at its seat's
/// path under the other coin type (spec §4 *Admission*, mr-batch-2 item
/// (8)): `Some(0)` the mainnet lead and every other value the test-network
/// one, as [`coin_remedy`] decides; each ends "; ", the keys' lines
/// following it on the same line.
pub fn create_coin_lead(coin: Option<u32>) -> &'static str {
    match coin {
        Some(0) => {
            "every key is at its seat's path on mainnet: if this card is for mainnet, rerun with \
             `--network main` and a mainnet tip in `--height` and `--time`; if not, export each key \
             again at the seat's path this line names for it; "
        }
        _ => {
            "every key is at its seat's path on a test network: if this card is for one, rerun \
             with `--network signet`, `--network testnet` or `--network regtest` and that \
             network's tip in `--height` and `--time`; if not, export each key again at the \
             seat's path this line names for it; "
        }
    }
}

/// `create`'s text after "this record's path " for a `--hot-key` record at
/// the other coin type (spec §5c (d), mr-batch-2 item (8), must-decide
/// B2-MD1): `Some(0)` the mainnet text and every other value the
/// test-network text, as [`coin_remedy`] decides. `verify`'s parentage
/// check, which takes no tip, has [`verify_hot_key_coin_remedy`]'s.
pub fn hot_key_coin_remedy(coin: Option<u32>) -> &'static str {
    match coin {
        Some(0) => {
            "on mainnet: export the hot child's records again at the paths this line names for \
             them; if this card is for mainnet instead, export every key and every `--hot-key` \
             record again on mainnet and rerun with `--network main` and a mainnet tip in \
             `--height` and `--time`"
        }
        _ => {
            "on a test network: export the hot child's records again at the paths this line \
             names for them; if this card is for a test network instead, export every key and \
             every `--hot-key` record again on it and rerun with `--network signet`, `--network \
             testnet` or `--network regtest` and that network's tip in `--height` and `--time`"
        }
    }
}

/// `verify`'s text after "this record's path " for a `--hot-key` record at
/// the other coin type (spec §5c (d), mr-batch-3 item (6), errata E61 item 5):
/// `Some(0)` the mainnet text and every other value the test-network text, as
/// [`coin_remedy`] decides. `verify`'s parentage check takes no tip, so its
/// rerun names none; and it names the records' re-export first, as
/// [`hot_key_coin_remedy`] does, since [`coin_remedy`]'s bare rerun loops on an
/// export split across coin types (each rerun's refusal names the other's).
pub fn verify_hot_key_coin_remedy(coin: Option<u32>) -> &'static str {
    match coin {
        Some(0) => {
            "on mainnet: export the hot child's records again at the paths this line names for \
             them; if this card is for mainnet instead, export every `--hot-key` record again on \
             mainnet and rerun with `--network main`"
        }
        _ => {
            "on a test network: export the hot child's records again at the paths this line \
             names for them; if this card is for a test network instead, export every \
             `--hot-key` record again on it and rerun with `--network signet`, `--network \
             testnet` or `--network regtest`"
        }
    }
}

/// `text` without the rerun tail of each [`coin_remedy`] it carries: "on a
/// test network" or "on mainnet" alone. A run that prints [`network_note`]'s
/// rerun line names the network once, so a seat's note on the same stream
/// drops its ": rerun with …" (spec §7 `--network`, spec PR 63 (9)(a);
/// journeys r7 J3 §5).
pub fn without_rerun(text: &str) -> String {
    let mut t = text.to_owned();
    // The tip form first: the bare form is its prefix.
    for rerun in [Rerun::Tip, Rerun::Bare] {
        for coin in [Some(0), Some(1)] {
            let full = coin_remedy(coin, rerun);
            if let Some((place, _)) = full.split_once(": rerun with ") {
                t = t.replace(full, place);
            }
        }
    }
    t
}

/// Whether `w` is [`network_note`]'s rerun line ("these plates are for
/// \<network\>; rerun with `--network …`"), which a run prints when no key
/// is at a seat's path on its network: the seats' notes on its stream then
/// drop their rerun tail ([`without_rerun`]).
pub fn is_rerun_note(w: &str) -> bool {
    [
        "these plates are",
        "this record is",
        "these records are",
        "these keys are",
    ]
    .iter()
    .any(|h| w.starts_with(&format!("{h} for ")))
        && w.contains("; rerun with")
}

/// "on mainnet" or "on a test network": where `network`'s keys are.
fn coin_place(network: Network) -> &'static str {
    if network == Network::Main {
        "on mainnet"
    } else {
        "on a test network"
    }
}

/// The remedy for a key at a seat's path under the other coin type when
/// other keys given are at the run's network: "on <the key's network>,
/// while the other keys are on <the run's>: keep `--network` as it is" (a
/// rerun on the key's network would break the keys that fit; errata E56
/// R6-3; journeys r6 J1 M-1, J6 F4).
pub fn coin_odd_remedy(network: Network) -> String {
    let odd = if network == Network::Main {
        "on a test network"
    } else {
        "on mainnet"
    };
    format!(
        "{odd}, while the other keys are {}: keep `--network` as it is",
        coin_place(network)
    )
}

/// The second remedy a mixed-network refusal or note adds when the run's
/// network may be the wrong one ([`names_both_remedies`]): "; or, if this
/// wallet is \<the odd keys' network\>, rerun with `--network …` and export
/// the other keys again there" (review JF6 minors r1 N-1); in `rerun`'s
/// `Tip` form "rerun with `--network …` and <that network's> tip in
/// `--height` and `--time`, and export the other keys again there" (text (b)
/// of spec §7 `--network` *The tip in a rerun*).
pub fn coin_rerun_alternative(network: Network, rerun: Rerun) -> String {
    let (odd, flags, tip) = if network == Network::Main {
        (
            "on a test network",
            "`--network signet`, `--network testnet` or `--network regtest`",
            " and that network's tip in `--height` and `--time`,",
        )
    } else {
        (
            "on mainnet",
            "`--network main`",
            " and a mainnet tip in `--height` and `--time`,",
        )
    };
    let tip = if rerun == Rerun::Tip { tip } else { "" };
    format!(
        "; or, if this wallet is {odd}, rerun with {flags}{tip} and export the other keys again there"
    )
}

/// Whether a mixed-network text names both remedies (review JF6 minors r1
/// N-1): `--network` was not given (the default may be the wrong one), or
/// the `odd` keys of the other network outnumber the `seated` ones.
pub fn names_both_remedies(given: bool, odd: usize, seated: usize) -> bool {
    !given || odd > seated
}

/// The note when every set-aside plate is at a slot's path under the other
/// coin type (spec §7: "these plates are for \<network\>; rerun with
/// `--network …`"). When `seated` keys are at the run's `network` a rerun
/// would break them: the note then names the odd keys and keeps the flag
/// as it is (errata E56 R6-3), in the singular for one key, and adds the
/// rerun as a second remedy when [`names_both_remedies`] (`given`: whether
/// the run was given `--network`).
pub fn network_note(
    slots: &[Slot],
    set_aside: &[&KeyInput],
    seated: usize,
    network: Network,
    given: bool,
    rerun: Rerun,
) -> Option<String> {
    if set_aside.is_empty()
        || !set_aside
            .iter()
            .all(|k| other_coin_path(&k.path).is_some_and(|q| slots.iter().any(|s| s.path == q)))
    {
        return None;
    }
    let coins: BTreeSet<u32> = set_aside.iter().filter_map(|k| coin_of(&k.path)).collect();
    // The kind of key named: plates, records, or both (errata E55 nits;
    // journey J4 N8).
    let records = set_aside.iter().filter(|k| !k.is_plate()).count();
    let one = set_aside.len() == 1;
    if seated > 0 {
        let (this, are, it) = match (records, one) {
            (0, true) => ("this plate", "is", "it"),
            (0, false) => ("these plates", "are", "them"),
            (_, true) => ("this record", "is", "it"),
            (r, false) if r == set_aside.len() => ("these records", "are", "them"),
            _ => ("these keys", "are", "them"),
        };
        let odd = if network == Network::Main {
            "a test network"
        } else {
            "mainnet"
        };
        return Some(format!(
            "{this} {are} for {odd}, while the other keys are {}: keep `--network` as it is, and export {it} again at the seat's path {}{}",
            coin_place(network),
            coin_place(network),
            if names_both_remedies(given, set_aside.len(), seated) {
                coin_rerun_alternative(network, rerun)
            } else {
                String::new()
            }
        ));
    }
    let (this, are) = if records == 0 {
        ("these plates", "are")
    } else if records == set_aside.len() && records == 1 {
        ("this record", "is")
    } else if records == set_aside.len() {
        ("these records", "are")
    } else {
        ("these keys", "are")
    };
    // Text (c) of spec §7 `--network` *The tip in a rerun*: in the tip form
    // the rerun names the tip, "a mainnet tip" for coin type 0.
    let tip = |whose: &str| match rerun {
        Rerun::Bare => String::new(),
        Rerun::Tip => format!(" and {whose} in `--height` and `--time`"),
    };
    Some(match coins.into_iter().collect::<Vec<_>>()[..] {
        [0] => format!(
            "{this} {are} for mainnet; rerun with `--network main`{}",
            tip("a mainnet tip")
        ),
        [1] => format!(
            "{this} {are} for a test network; rerun with `--network signet`, `--network testnet` or `--network regtest`{}",
            tip("that network's tip")
        ),
        _ => format!(
            "{this} {are} for another network; rerun with its `--network`{}",
            tip("that network's tip")
        ),
    })
}

/// `--try-seatings [K]`'s bound: `count` seatings pass when at most K!
/// (spec §7; K = 4 by default).
pub fn check_bound(count: u128, k: u32) -> Result<(), Error> {
    // Stops once K! reaches the count (at most 35 steps, since 35! exceeds
    // `u128`), so any K is answered at once (the M10a fold, CD m-2).
    let mut bound = 1u128;
    for x in 1..=u128::from(k) {
        if bound >= count {
            return Ok(());
        }
        bound = bound.saturating_mul(x);
        if bound == u128::MAX {
            break;
        }
    }
    if count <= bound {
        Ok(())
    } else {
        Err(Error::TooManySeatings { count, k, bound })
    }
}

/// The default K of `--try-seatings` (spec §7: "K = 4 by default, i.e.
/// 24").
pub const DEFAULT_K: u32 = 4;

/// The placeholder groups a binding comparison ignores permutation in (spec
/// §4): each `sortedmulti` or `sortedmulti_a` whose placeholders occur
/// nowhere else in the template.
pub fn sorted_groups(d: &Descriptor) -> Result<Vec<BTreeSet<u8>>, Error> {
    fn walk(n: &Node, groups: &mut Vec<Vec<u8>>, all: &mut Vec<u8>) {
        match &n.body {
            Body::MultiKeys { indices, .. } => {
                if matches!(n.tag, Tag::SortedMulti | Tag::SortedMultiA) {
                    groups.push(indices.clone());
                }
                all.extend(indices.iter().copied());
            }
            Body::KeyArg { index } => all.push(*index),
            Body::Children(c) | Body::Variable { children: c, .. } => {
                for x in c {
                    walk(x, groups, all);
                }
            }
            Body::Tr { internal_key, tree } => {
                if let md_codec::tree::InternalKey::Slot(i) = internal_key {
                    all.push(*i);
                }
                if let Some(t) = tree {
                    walk(t, groups, all);
                }
            }
            _ => {}
        }
    }
    let mut groups = Vec::new();
    let mut all = Vec::new();
    walk(&d.tree, &mut groups, &mut all);
    Ok(groups
        .into_iter()
        .filter(|g| {
            g.iter()
                .all(|i| all.iter().filter(|&&x| x == *i).count() == 1)
        })
        .map(|g| g.into_iter().collect())
        .collect())
}

/// Checks `@i=` bindings against the heir's rule (spec §4). A binding naming
/// no given key, no slot, or a key already bound to another seat is refused
/// first ([`Error::BindingRefused`]). In `member` and
/// `address` a binding that differs from the rule (permutation within one
/// sorted group aside) is refused ([`Error::BindingDiffers`]); in `create`
/// and `upgrade` likewise ([`Error::RuleSeatsDifferently`]); in `export` and
/// `member --for-spend` it is accepted and the rule's list is returned
/// beside it. A bound key that does not satisfy its slot is refused in every
/// verb ([`Error::BindingNotSatisfying`]), except that in `export` and
/// `member --for-spend` a plate at its slot's path whose fingerprint differs
/// from the declared one is accepted, its seat fingerprint-disputed, with
/// the warning [`fingerprint_disputes`] gives (spec §4, r44 M-7).
pub fn check_bindings(
    slots: &[Slot],
    keys: &[&KeyInput],
    bindings: &BTreeMap<u8, usize>,
    groups: &[BTreeSet<u8>],
    network: Network,
    verb: SeatVerb,
) -> Result<Vec<String>, Error> {
    let mut bound_to: BTreeMap<usize, u8> = BTreeMap::new();
    for (&seat, &k) in bindings {
        let refuse = |reason: String| Err(Error::BindingRefused { seat, reason });
        if k >= keys.len() {
            return refuse(format!(
                "no key {} was given ({} keys)",
                k.saturating_add(1),
                keys.len()
            ));
        }
        if !slots.iter().any(|s| s.seat == seat) {
            return refuse(format!(
                "the seating rule has no seat @{seat} (its seats are {})",
                slots
                    .iter()
                    .map(|s| format!("@{}", s.seat))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if let Some(other) = bound_to.insert(k, seat) {
            return refuse(format!(
                "{} is bound to @{other} too: a key fills one seat",
                keys[k].label()
            ));
        }
    }
    // In a recovery verb a bound plate at its seat's path whose fingerprint
    // differs from the declared one is seated with the card's fingerprint,
    // the seat fingerprint-disputed (spec §4, r44 M-7).
    let disputes = if verb.is_recovery() {
        fingerprint_disputes(slots, keys, bindings)
    } else {
        Vec::new()
    };
    for (&seat, &k) in bindings {
        let slot = slots.iter().find(|s| s.seat == seat);
        let key = keys[k];
        if let Some(slot) = slot {
            if !disputes.iter().any(|(d, _)| *d == seat) {
                check_satisfies_in(
                    key,
                    slot,
                    slots,
                    (verb == SeatVerb::Upgrade).then_some(&[][..]),
                )?;
            }
        }
    }
    let rule = seat_keys(slots, keys, network, false)?;
    let mut lines: Vec<String> = disputes.into_iter().map(|(_, w)| w).collect();
    let group_of = |seat: u8| groups.iter().find(|g| g.contains(&seat));
    for (&seat, &k) in bindings {
        let Some(&r) = rule.filled.get(&seat) else {
            continue;
        };
        if r == k {
            continue;
        }
        // A permutation within one sorted group changes no script.
        if let Some(g) = group_of(seat) {
            let bound: BTreeSet<usize> =
                g.iter().filter_map(|s| bindings.get(s)).copied().collect();
            let ruled: BTreeSet<usize> = g
                .iter()
                .filter_map(|s| rule.filled.get(s))
                .copied()
                .collect();
            if bound == ruled {
                continue;
            }
        }
        let (bound, ruled) = (keys[k].label(), keys[r].label());
        match verb {
            SeatVerb::Member | SeatVerb::Address => {
                return Err(Error::BindingDiffers {
                    seat,
                    bound,
                    rule: ruled,
                });
            }
            SeatVerb::Create | SeatVerb::Upgrade => {
                return Err(Error::RuleSeatsDifferently {
                    seat,
                    bound,
                    rule: ruled,
                });
            }
            _ => {
                if !lines
                    .iter()
                    .any(|l| l.starts_with("the seating rule's bindings:"))
                {
                    lines.push(format!(
                        "the seating rule's bindings: {}",
                        rule.filled
                            .iter()
                            .map(|(s, k)| format!("@{s}={}", keys[*k].label()))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ));
                }
            }
        }
    }
    Ok(lines)
}

/// The seats a seating (a candidate seating, or `@i=` bindings) places a
/// key at whose fingerprint differs from the one the card declares there:
/// each fingerprint-disputed seat with its warning (spec §4, r44 M-7).
pub fn fingerprint_disputes(
    slots: &[Slot],
    keys: &[&KeyInput],
    seating: &BTreeMap<u8, usize>,
) -> Vec<(u8, String)> {
    let mut out = Vec::new();
    for (&seat, &k) in seating {
        let (Some(slot), Some(key)) = (slots.iter().find(|s| s.seat == seat), keys.get(k)) else {
            continue;
        };
        let (Some(pf), Some(cf)) = (key.fingerprint, slot.fingerprint) else {
            continue;
        };
        if pf != cf && key.path == slot.path {
            out.push((
                seat,
                format!(
                    "seat {seat}: {} carries fingerprint {pf}, but the card declares {cf}: the card's fingerprint is used",
                    key.label()
                ),
            ));
        }
    }
    out
}

/// A key's seat check at a seat, as the plate refusals print it before the
/// seat-key pointer, as data, not a remedy (spec §4 *Foreign plates* and the
/// fingerprint-less plate text; journeys r7 R7-1, R7-2; spec fold "Seat
/// advice simplified", review r275 I-2): "its seat check at seat @\<i\> is
/// \<x\>", or, when the run holds no key for the seats `Err`, "its seat
/// check needs every seat's key: rerun with seat @\<j\>'s plate or seed"
/// ("its seat check at seat @\<i\> needs …" with `at`, where the seat is
/// not otherwise named).
pub fn compare_text(check: Result<String, Vec<u8>>, seat: u8, at: bool) -> String {
    match check {
        Ok(x) => format!("its seat check at seat @{seat} is {x}"),
        Err(missing) => {
            let rerun = match missing.as_slice() {
                [j] => format!("seat @{j}'s plate or seed"),
                _ => {
                    let seats: Vec<String> = missing.iter().map(|j| format!("@{j}")).collect();
                    format!(
                        "the plates or seeds of seats {}",
                        crate::seeds::and_list(&seats)
                    )
                }
            };
            let whose = if at {
                format!("its seat check at seat @{seat}")
            } else {
                "its seat check".to_owned()
            };
            format!("{whose} needs every seat's key: rerun with {rerun}")
        }
    }
}

/// The seat checks of a key at each of `seats`, joined by "; " (one per
/// seat where several share its path, spec §4, review r275 I-2).
pub fn compare_texts(seat_check: &SeatCheckAt<'_>, seats: &[u8], xpub: &Xpub) -> String {
    seats
        .iter()
        .map(|&s| compare_text(seat_check(s, xpub), s, true))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Splits `keys` by verb (spec §2): the keys that may fill seats, and the
/// records that only confirm (`member`, `address`). A record in `export` or
/// `member --for-spend` is refused ([`Error::RecordNotAKey`]).
pub fn keys_for(
    keys: &[KeyInput],
    verb: SeatVerb,
) -> Result<(Vec<&KeyInput>, Vec<&KeyInput>), Error> {
    keys_for_card(keys, verb, None, &[], true)
}

/// [`keys_for`] with the card's (0, 0) stub, so that the refusal of a record
/// carries the ready `mk encode` command that mints its plate (errata E53
/// batch N1, M-j); `fingerprints` is whether the card carries any, a plate
/// of a card without them carrying none.
pub fn keys_for_card<'k>(
    keys: &'k [KeyInput],
    verb: SeatVerb,
    stub: Option<&CardStubSet>,
    paths: &[DerivationPath],
    fingerprints: bool,
) -> Result<(Vec<&'k KeyInput>, Vec<&'k KeyInput>), Error> {
    let mut seat = Vec::new();
    let mut confirm = Vec::new();
    for k in keys {
        if k.is_plate() || verb.records_are_keys() {
            seat.push(k);
        } else if matches!(verb, SeatVerb::Member | SeatVerb::Address) {
            confirm.push(k);
        } else {
            return Err(Error::RecordNotAKey {
                position: k.position,
                verb: verb.name(),
                // A ready command only for a record at one of the card's
                // seat paths: a plate minted elsewhere is refused in turn
                // (journeys r7 R7-12).
                mint: if paths.is_empty() || paths.contains(&k.path) {
                    stub.map(|set| {
                        let (fp, stubs) = record_mint(k, set, paths, fingerprints);
                        mint_command(&k.xpub, fp, &k.path, &stubs)
                    })
                    .unwrap_or_default()
                } else {
                    off_seat_note(&k.path, paths)
                },
            });
        }
    }
    Ok((seat, confirm))
}

/// What `mk encode` takes, beside the record's xpub and path, to mint the
/// plate of record `k` on a card whose seats sit at `paths`: its
/// fingerprint (none on a card without fingerprints, journeys r8 R8-8) and
/// the stubs of every shape that uses a seat at its path (spec §3
/// *Shapes*, "Plate stubs"). The one source of [`Error::RecordNotAKey`]'s
/// command and of `api::record_plates`.
pub fn record_mint(
    k: &KeyInput,
    set: &CardStubSet,
    paths: &[DerivationPath],
    fingerprints: bool,
) -> (Option<Fingerprint>, Vec<[u8; 4]>) {
    let fp = if fingerprints { k.fingerprint } else { None };
    let seats: Vec<u8> = paths
        .iter()
        .enumerate()
        .filter(|(_, p)| **p == k.path)
        .map(|(i, _)| i as u8)
        .collect();
    let stubs = if seats.is_empty() {
        set.printed()
    } else {
        set.for_seats(&seats)
    };
    (fp, stubs)
}

/// What a record at no seat path of the card is (journeys r7 R7-12): a
/// pre-release build's (purpose 499'), a seat's of another round (an
/// earlier or a later set), or no seat's.
fn off_seat_note(path: &DerivationPath, paths: &[DerivationPath]) -> String {
    use bitcoin::bip32::ChildNumber;
    let p = show_path(path);
    let steps = path.as_ref();
    if steps.first().is_some_and(|c| {
        *c == ChildNumber::Hardened {
            index: crate::layout::PRE_RELEASE_PURPOSE,
        }
    }) {
        // The seat and path, as `member` and `address` name them (journeys
        // r8 R8-25): the one seat whose path equals the key's past the
        // purpose, on a card every seat of which is at this release's
        // purpose; else the purpose alone.
        let old = crate::layout::PRE_RELEASE_PURPOSE;
        let new = crate::layout::PURPOSE_NUMBER;
        let first = |q: &DerivationPath, n: u32| {
            q.as_ref()
                .first()
                .is_some_and(|c| *c == ChildNumber::Hardened { index: n })
        };
        let seats: Vec<usize> = paths
            .iter()
            .enumerate()
            .filter(|(_, q)| first(q, new) && q.as_ref()[1..] == steps[1..])
            .map(|(i, _)| i)
            .collect();
        let all_new = paths.iter().all(|q| first(q, new));
        return match (all_new, seats[..].first(), seats.len()) {
            (true, Some(&i), 1) => format!(
                "its path {p} is a pre-release build's (purpose {old}'), and this release's path for seat @{i} is {}: export seat @{i}'s key again at that path and mint its plate from that, the `mk encode` line `mr create` prints for the seat, and give that plate",
                show_path(&paths[i])
            ),
            (true, _, _) => format!(
                "its path {p} is a pre-release build's (purpose {old}'), and this release's paths begin {new}': export the seat's key again at its path and mint its plate from that, the `mk encode` line `mr create` prints for the seat, and give that plate"
            ),
            _ => format!(
                "its path {p} is a pre-release build's (purpose {old}'): mint the seat's plate again at the seat's path on this card, the `mk encode` line `mr create` prints for the seat, and give that plate"
            ),
        };
    }
    let last = |s: &[ChildNumber]| match s.last() {
        Some(ChildNumber::Hardened { index }) => Some(*index),
        _ => None,
    };
    if let Some(x) = last(steps) {
        for (i, seat) in paths.iter().enumerate() {
            let own = seat.as_ref();
            if own.len() == steps.len()
                && own[..own.len() - 1] == steps[..steps.len() - 1]
                && last(own).is_some_and(|y| y % 32 == x % 32 && y / 32 != x / 32)
            {
                let y = last(own).unwrap_or(0);
                let set = if x / 32 < y / 32 {
                    "an earlier"
                } else {
                    "a later"
                };
                return format!(
                    "its path {p} is seat @{i}'s in round {}, and this card's seat @{i} is at round {} ({}): a record of {set} set; give this set's plate of seat @{i}",
                    x / 32,
                    y / 32,
                    show_path(seat)
                );
            }
        }
    }
    format!("its path {p} is no seat's path of this card")
}

/// The ready `mk encode` command that mints the mk1 plate of `xpub` at
/// `path` with `stubs` (the distinct stubs of the shapes that use the seat,
/// [`CardStubSet::for_seats`]; a one-shape card's is its (0, 0) stub), one
/// `--policy-id-stub` each, in order (mk-cli reads the flag repeated and the
/// order is on the wire; spec §3 *Shapes*, FOLLOWUPS `mr-mk-encode-stub-list`):
/// the fingerprint as the key declares it, or `--privacy-preserving` when it
/// declares none. The same command `create` prints for its kit plates
/// (spec §7 `create`, L9140).
pub fn mint_command(
    xpub: &Xpub,
    fingerprint: Option<Fingerprint>,
    path: &DerivationPath,
    stubs: &[[u8; 4]],
) -> String {
    let origin = match fingerprint {
        Some(f) => format!("--origin-fingerprint {f}"),
        None => "--privacy-preserving".to_owned(),
    };
    format!(
        "`mk encode --xpub {xpub} {origin} --origin-path \"{}\" {}`",
        show_path(path),
        stub_flags(stubs)
    )
}

/// `--policy-id-stub S` for each of `stubs`, in order, separated by spaces.
pub fn stub_flags(stubs: &[[u8; 4]]) -> String {
    stubs
        .iter()
        .map(|s| format!("--policy-id-stub {}", stub_hex(s)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The hint for a key bound to seat `seat` that sits at another seat's
/// path: "; it is seat @1's path: bind it `@1=`" (errata E53 batch N1, M-g;
/// journey J1 N6; kept, spec §5c *If a seat's key is in doubt*), or, at a
/// path several seats share, "; it is the path of seats @1 and @2: \<the
/// seat-key pointer\>". Empty when no other seat has that path. `paths` are the
/// seats' origin paths in the numbering the binding is written in.
pub fn bind_hint(path: &DerivationPath, seat: u8, paths: &[DerivationPath]) -> String {
    let others: Vec<u8> = paths
        .iter()
        .enumerate()
        .filter(|(i, p)| *i != usize::from(seat) && *p == path)
        .map(|(i, _)| i as u8)
        .collect();
    match others[..] {
        [] => String::new(),
        [j] => format!("; it is seat @{j}'s path: bind it `@{j}=`"),
        // Several seats share the path: which is the key's, `mr` cannot
        // tell (spec §4; spec fold "Seat advice simplified").
        _ => {
            let list: Vec<String> = others.iter().map(|j| format!("@{j}")).collect();
            format!(
                "; it is the path of seats {}: {}",
                crate::seeds::and_list(&list),
                crate::error::SEAT_KEY_POINTER
            )
        }
    }
}

/// Why a key bound to seat `seat` is refused for its path: "record 1 is at
/// m/…, not at seat @0's path m/…" and, when the key's path is another
/// seat's, where it belongs (errata E53 batch N1, M-g; spec §4: an `@i=`
/// binding names a key at the seat's own origin path).
pub fn path_reason(
    key: &KeyInput,
    seat: u8,
    seat_path: &DerivationPath,
    paths: &[DerivationPath],
) -> String {
    format!(
        "{} is at {}, not at seat @{seat}'s path {}{}",
        key.label(),
        show_path(&key.path),
        show_path(seat_path),
        bind_hint(&key.path, seat, paths)
    )
}

/// [`Error::BindingRefused`] for every binding refused for its path, the
/// first seat first, the others after it ("…; `@1=`: record 2 is at …").
pub fn binding_path_error(reasons: &[(u8, String)], first: u8) -> Error {
    let mut it = reasons.iter();
    let (seat, mut reason) = it
        .next()
        .map_or((first, String::new()), |(s, r)| (*s, r.clone()));
    for (s, r) in it {
        reason.push_str(&format!("; `@{s}=`: {r}"));
    }
    Error::BindingRefused { seat, reason }
}

/// An mk1 plate's 20-bit chunk-set id, read from the string-layer header of
/// one of its strings (`None` for a single-string plate, which has none),
/// as md prints it beside each card and takes in `--seat '@i=<id>'`. Spec
/// §4 (L4611) quotes the directive in its bare form, "Seating reaches stock
/// `md` as printed `md … --seat '@i=<chunk-set-id>[#k]'` directives"; the
/// line `member --as md1` prints is the whole `md descriptor <md1 strings>
/// --network N --from-mk1 <plates> --seat '@i=<id>[#k]' …` command (errata
/// E52 R2-S2, batch A N-3: the spec text is not amended).
pub fn chunk_set_id(mk1_string: &str) -> Option<u32> {
    use mk_codec::string_layer::{StringLayerHeader, decode_string};
    let d = decode_string(mk1_string.trim()).ok()?;
    match StringLayerHeader::from_5bit_symbols(d.data()).ok()?.0 {
        StringLayerHeader::Chunked { chunk_set_id, .. } => Some(chunk_set_id),
        _ => None,
    }
}
