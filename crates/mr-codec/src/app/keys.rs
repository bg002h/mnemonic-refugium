//! `--keys` and `--keys-file` (spec §7): mk1 plates and
//! `[fingerprint/path]xpub` records, each optionally bound `@i=`.
//!
//! A `--keys` value is one key: an mk1 plate (a chunked plate's strings
//! separated by spaces) or a record, optionally prefixed `@i=`. A
//! `--keys-file` holds one key per line (`@i=<card>`, or the key alone),
//! a chunked plate's further strings on the lines that follow it; blank
//! lines and lines starting with `#` are skipped. File keys come after the
//! `--keys` values, in file order.
//!
//! A plate is read as `mk encode` prints and a plate engraves it (errata
//! E53 R3-1): each string's display groups (`mk1qp gylyp …`, `-` or `,`
//! separated) are joined to it ([`mr_codec::plates::join_mk1_groups`]),
//! in a value and on a line; a value or line of groups alone continues the
//! plate before it (a shell split the value, or an engraving's rows); and
//! consecutive values that are strings of one chunk set are one key.

use std::collections::BTreeMap;
use std::path::Path;

use mr_codec::plates::{KeyFlag, KeyInput, read_key_in, unhardened_record_warning_in};
use mr_codec::seatkey::CutFp;

use crate::app::common::{Failure, Report};

/// The keys of a run, by position (from 1), and the `@i=` bindings.
#[derive(Debug, Default)]
pub struct Keys {
    /// Every key, in order.
    pub inputs: Vec<KeyInput>,
    /// Stored seat → the position of the key bound to it.
    pub bindings: BTreeMap<u8, usize>,
    /// Each key's first string, in order (a plate's chunk-set id is read
    /// from it).
    pub firsts: Vec<String>,
    /// Each plate's canonical mk1 bytecode (`None` for a record): md's `#k`
    /// order key (`member --as md1`).
    pub bytecodes: Vec<Option<Vec<u8>>>,
    /// Each key's strings as given (a plate's mk1 strings are public:
    /// `member --as md1` prints them in the `md descriptor` command it
    /// builds).
    pub texts: Vec<Vec<String>>,
}

impl Keys {
    /// Whether no key was given.
    pub fn is_empty(&self) -> bool {
        self.inputs.is_empty()
    }
}

/// Splits `@i=<rest>`. A refusal names the key by `what` (its flag and
/// position), never its text (errata E47).
fn binding<'a>(s: &'a str, what: &str) -> Result<(Option<u8>, &'a str), Failure> {
    let t = s.trim();
    let Some(rest) = t.strip_prefix('@') else {
        return Ok((None, t));
    };
    let (i, key) = rest
        .split_once('=')
        .ok_or_else(|| Failure::invalid(format!("{what}: a binding is `@i=KEY`")))?;
    let seat = i
        .parse::<u8>()
        .ok()
        .filter(|_| !i.is_empty() && (i == "0" || !i.starts_with('0')))
        .ok_or_else(|| Failure::invalid(format!("{what}: `@i` takes a seat number")))?;
    Ok((Some(seat), key.trim()))
}

/// One key from its text (whitespace-separated strings), named by `what`
/// in a refusal; `flag` the flag it was given in, which its texts name
/// (spec PR 44 (4)).
fn one(
    keys: &mut Keys,
    text: &str,
    what: &str,
    flag: KeyFlag,
    typed: bool,
    card_fps: Option<&[Option<CutFp>]>,
    r: &mut Report,
) -> Result<(), Failure> {
    let (seat, key) = binding(text, what)?;
    let position = keys.inputs.len() + 1;
    // A placeholder of `mr`'s printed text pasted unchanged is named
    // (journeys r7 R7-11): no plate or record is one word of capitals and
    // `_`.
    if mr_codec::guard::printed_placeholder(key) {
        // A seat-check placeholder gets its own remedy inside
        // `placeholder_text` (review JF8-C r1 M-3, r2 M-2).
        let text = mr_codec::guard::placeholder_text(
            key,
            "the mk1 plates or `[fingerprint/path]xpub` records, each in quotes",
        );
        return Err(Failure::invalid(format!("{what}: key {position}: {text}")));
    }
    // A kit's seat-key line, tested before seed material and refused by
    // name with the record it spells (spec §7, journeys r6 R6-6).
    if key
        .trim_start()
        .get(..mr_codec::seatkey::PREFIX.len())
        .is_some_and(|h| h.eq_ignore_ascii_case(mr_codec::seatkey::PREFIX))
        || mr_codec::seatkey::unlabelled_line(key)
    {
        return Err(Failure::invalid(
            match mr_codec::seatkey::as_record(key, seat, typed, card_fps) {
                Ok(rec) => format!(
                    "{what}: key {position}: this is a seat-key line from a kit's notes, not a key: give it as the record \"{rec}\""
                ),
                Err(fault) => format!(
                    "{what}: key {position}: this is a seat-key line from a kit's notes, not a key, and {fault}"
                ),
            },
        ));
    }
    let joined = pieces(key);
    let parts: Vec<&str> = joined.iter().map(String::as_str).collect();
    let k = read_key_in(position, &parts, flag).map_err(|e| {
        let mut text = format!("{what}: {}", crate::app::common::public_text(&e));
        // A string beyond correction gains the typed string's character
        // count (spec §3 *Error correction*, journeys r8 R8-19, J7 F4).
        if let mr_codec::Error::PlateChecksum {
            string,
            uncorrectable: true,
            ..
        } = &e
        {
            if let Some(s) = parts.get(string - 1) {
                text.push_str(&crate::app::common::plate_length_tail(*string, s));
            }
        }
        Failure::invalid(text)
    })?;
    // A record a shell stripped of its `'`s (errata E52 review r1 fold M-2).
    if let Some(w) = unhardened_record_warning_in(&k, flag) {
        r.warn(format!("{what}: {w}"));
    }
    if let Some(seat) = seat {
        if keys.bindings.insert(seat, position).is_some() {
            return Err(Failure::usage(format!(
                "`@{seat}=` is given twice: bind each seat once"
            )));
        }
    }
    keys.inputs.push(k);
    keys.bytecodes.push(
        parts
            .first()
            .is_some_and(|p| is_mk1(p))
            .then(|| mk_codec::decode(&parts).ok())
            .flatten()
            .and_then(|kc| mk_codec::bytecode::encode_bytecode(&kc).ok()),
    );
    keys.texts
        .push(parts.iter().map(|p| (*p).to_owned()).collect());
    keys.firsts
        .push(parts.first().copied().unwrap_or_default().to_owned());
    Ok(())
}

fn is_mk1(s: &str) -> bool {
    mr_codec::plates::starts_mk1(s)
}

/// A key's text (after its binding) as strings: whitespace-separated, each
/// mk1 string's display groups joined to it.
fn pieces(key: &str) -> Vec<String> {
    let raw: Vec<&str> = key.split_whitespace().collect();
    mr_codec::plates::join_mk1_groups(&raw)
}

/// Groups alone ([`groups_only`]) as the characters they hold, without
/// whitespace or mk-cli's separators.
fn unbroken(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != ',')
        .collect()
}

/// Whether a value or line is display groups of an mk1 string alone (no
/// binding, no string start): it is never a key by itself, and continues
/// the plate before it.
fn groups_only(text: &str) -> bool {
    let t = text.trim();
    // `m k 1 q p …` (`--group-size 1`) spells the start of a string.
    !t.is_empty()
        && !pieces(t).first().is_some_and(|p| is_mk1(p))
        && t.split_whitespace().all(|p| {
            mr_codec::plates::is_mk1_group(p) || mr_codec::plates::is_mistyped_mk1_group(p)
        })
}

/// Whether the key `text` (with its binding, if any) is an mk1 plate.
fn is_plate_text(text: &str) -> bool {
    let (_, key) = binding(text, "").unwrap_or((None, text));
    pieces(key).first().is_some_and(|p| is_mk1(p))
}

/// The chunk set (id, count) and index of each string of `text`, when
/// every string is a readable chunk ([`header`]); `None` otherwise.
fn chunks(text: &str) -> Option<(u32, u8, Vec<u8>)> {
    use mk_codec::string_layer::StringLayerHeader;
    let (_, key) = binding(text, "").unwrap_or((None, text));
    let mut set = None;
    let mut idx = Vec::new();
    for p in pieces(key) {
        match header(&p)? {
            StringLayerHeader::Chunked {
                chunk_set_id,
                total_chunks,
                chunk_index,
                ..
            } => {
                if *set.get_or_insert((chunk_set_id, total_chunks)) != (chunk_set_id, total_chunks)
                {
                    return None;
                }
                idx.push(chunk_index);
            }
            _ => return None,
        }
    }
    let (id, total) = set?;
    Some((id, total, idx))
}

/// Whether the `--keys` value `next` (its groups joined) continues the key
/// `last` (errata E53 R3-1; journeys r3 J3 N1, J5 M-3): `next` is unbound,
/// and its strings are of the same chunk set as `last`'s plate, which does
/// not yet decode, at indexes `last` does not hold and within its count.
fn continues(last: &str, next: &str) -> bool {
    let next = next.trim();
    if next.starts_with('@') || !is_plate_text(last) {
        return false;
    }
    // A plate with a string that fails its checksum: a string after it that
    // reads as a later chunk (index above 0) cannot start a plate, so it
    // continues this one while every header the plate's strings still read
    // names its set and count, as the quoted plate reads (review JF6 minors
    // r1 M-3; review JF6 fold-ab r1 M-1, M-2: never another plate's chunk,
    // and every later string of a longer plate). It bounds the plate by the
    // later chunks' count itself: [`plate_open`] reads a damaged header.
    let (_, key) = binding(last, "").unwrap_or((None, last));
    if let Some((nid, ntotal, add)) = chunks(next) {
        if joins_damaged(key, nid, ntotal, &add) {
            return true;
        }
    }
    if !plate_open(last) {
        return false;
    }
    // A lone mk1 string that does not verify is taken for the open plate's
    // string: the plate's own refusal then names its checksum, not "given
    // without the plate's other strings" (errata E54 R4-6 (c); journey J7
    // M-5).
    if damaged_lone_string(next) {
        return true;
    }
    let (Some((id, total, have)), Some((nid, ntotal, add))) = (chunks(last), chunks(next)) else {
        return false;
    };
    id == nid
        && total == ntotal
        && add.iter().all(|i| !have.contains(i))
        && have.len() + add.len() <= usize::from(total)
}

/// Whether the later chunks `add` of set (`id`, `total`) continue the plate
/// `key`, one of whose strings fails its checksum: `add` holds no chunk 0,
/// every string of `key` whose header reads is a chunk of that set at an
/// index `add` does not repeat, and the set's count is not exceeded. The
/// index of a string that fails its checksum is not trusted (the character
/// itself left out, the next one is read for it). A string that fails its
/// checksum and reads as no possible chunk (a set of
/// fewer than 2, an index past its count: a character left out of its
/// header shifts it) names no set and is passed over.
fn joins_damaged(key: &str, id: u32, total: u8, add: &[u8]) -> bool {
    use mk_codec::string_layer::StringLayerHeader;
    let parts = pieces(key);
    let ok = |p: &str| mk_codec::string_layer::decode_string(p).is_ok();
    if parts.iter().all(|p| ok(p))
        || add.contains(&0)
        || parts.len() + add.len() > usize::from(total)
    {
        return false;
    }
    parts.iter().all(|p| match header(p) {
        None => true,
        Some(StringLayerHeader::Chunked {
            total_chunks,
            chunk_index,
            ..
        }) if !ok(p) && (total_chunks < 2 || chunk_index >= total_chunks) => true,
        Some(StringLayerHeader::Chunked {
            chunk_set_id,
            total_chunks,
            chunk_index,
            ..
        }) => {
            chunk_set_id == id && total_chunks == total && (!ok(p) || !add.contains(&chunk_index))
        }
        Some(_) => false,
    })
}

/// Whether `text` is one mk1 string (its groups joined) whose checksum does
/// not verify.
fn damaged_lone_string(text: &str) -> bool {
    let p = pieces(text);
    match p.as_slice() {
        [one] => is_mk1(one) && mk_codec::string_layer::decode_string(one).is_err(),
        _ => false,
    }
}

/// An mk1 string's string-layer header, when its checksum verifies (or
/// corrects), else as its characters spell it, unverified: the header is
/// only used to group, and the plate's strings are verified when it is
/// read. A string beyond correction still groups by the header it carries
/// (review r2 N-2: a plate of such strings no longer draws in the next
/// plate's), unless the damage is in the header itself.
fn header(s: &str) -> Option<mk_codec::string_layer::StringLayerHeader> {
    use mk_codec::string_layer::{ALPHABET, StringLayerHeader, decode_string};
    if let Ok(d) = decode_string(s) {
        return StringLayerHeader::from_5bit_symbols(d.data())
            .ok()
            .map(|(h, _)| h);
    }
    let data = s.get(3..)?.to_ascii_lowercase();
    let symbols: Vec<u8> = data
        .bytes()
        .map(|c| ALPHABET.iter().position(|&x| x == c).map(|v| v as u8))
        .collect::<Option<_>>()?;
    StringLayerHeader::from_5bit_symbols(&symbols)
        .ok()
        .map(|(h, _)| h)
}

/// Whether a bare mk1 line can only start a plate: a single string, or
/// chunk 0 of a set.
fn starts_plate(h: Option<mk_codec::string_layer::StringLayerHeader>) -> bool {
    use mk_codec::string_layer::StringLayerHeader;
    match h {
        Some(StringLayerHeader::Chunked { chunk_index, .. }) => chunk_index == 0,
        Some(_) => true,
        None => false,
    }
}

/// Whether the plate `key` (a keys-file key so far) still needs strings:
/// it is an mk1 plate that does not decode, and fewer strings than the
/// chunk count its readable strings declare (review r1 N-1: a string
/// beyond correction never decodes, and must not draw in the next
/// plate's lines).
fn plate_open(key: &str) -> bool {
    use mk_codec::string_layer::StringLayerHeader;
    let (_, key) = binding(key, "").unwrap_or((None, key));
    let joined = pieces(key);
    let parts: Vec<&str> = joined.iter().map(String::as_str).collect();
    if !parts.first().is_some_and(|p| is_mk1(p)) || mk_codec::decode(&parts).is_ok() {
        return false;
    }
    let total = parts.iter().find_map(|p| match header(p) {
        Some(StringLayerHeader::Chunked { total_chunks, .. }) => Some(usize::from(total_chunks)),
        Some(_) => Some(1),
        None => None,
    });
    total.is_none_or(|t| parts.len() < t)
}

/// Groups a keys file's lines into keys, each with the line it starts on
/// (from 1): a line that starts with `@` or `[` starts a key; a line of an
/// mk1 string's display groups alone continues that string (an
/// engraving's rows; errata E53 R3-1); a bare mk1 line continues the
/// previous plate while that plate needs strings ([`plate_open`]) unless
/// it is a plate's first string (a single string, or chunk 0), and starts
/// a new one otherwise. Each line's groups are joined to their string
/// first ([`pieces`]).
fn file_keys(text: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut open = false;
    // The lines that hold a key's text, with their numbers (from 1): the
    // lookahead of a plate's next string reads them as `--keys` values.
    let lines: Vec<(usize, String)> = text
        .replace("\r\n", "\n")
        .lines()
        .enumerate()
        .map(|(n, line)| (n + 1, line.trim().to_owned()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let texts: Vec<String> = lines.iter().map(|(_, l)| l.clone()).collect();
    for (at, (n, l)) in lines.iter().enumerate() {
        let (n, l) = (*n - 1, l.as_str());
        if groups_only(l) {
            // Groups of 1 or 2 characters, one per line, as `--keys` values
            // read them (journeys r8 R8-17): a plate's string started by
            // `m`, `k`, `1` (`mk`, `1`) is read as `merged` reads it, the
            // first line of a file included.
            if let Some((_, last)) = out
                .last_mut()
                .filter(|(_, k)| is_plate_text(k) || spells_mk1_start(k))
            {
                let starts = starts_next_string(last, l) || spells_mk1_next(&texts, at);
                if !starts && !last_string_verifies(last) {
                    last.push_str(&unbroken(l));
                    open = plate_open(last);
                    continue;
                }
                if starts && plate_open(last) {
                    last.push(' ');
                    last.push_str(&unbroken(l));
                    open = plate_open(last);
                    continue;
                }
            }
        }
        let (bind, key) = match l.strip_prefix('@').and_then(|r| r.split_once('=')) {
            Some((i, k)) => (format!("@{i}="), k),
            None => (String::new(), l),
        };
        let l = format!("{bind}{}", pieces(key).join(" "));
        // A bare string of the open plate's chunk set continues it, in
        // either order (errata E54 R4-6 (b); journey J3 M6).
        if open && bind.is_empty() {
            if let Some((_, last)) = out.last_mut().filter(|(_, k)| continues(k, &l)) {
                last.push(' ');
                last.push_str(&l);
                open = plate_open(last);
                continue;
            }
        }
        let first = l.split_whitespace().next().unwrap_or_default();
        let starts = l.starts_with('@')
            || l.starts_with('[')
            || !open
            || !is_mk1(first)
            || starts_plate(header(first));
        if starts {
            out.push((n + 1, l));
        } else if let Some((_, last)) = out.last_mut() {
            last.push(' ');
            last.push_str(&l);
        }
        open = out.last().is_some_and(|(_, k)| plate_open(k));
    }
    out.into_iter().flat_map(split_plates).collect()
}

/// A file key whose strings all verify and belong to more than one chunk
/// set, as the groups of one string a line join the next string to an
/// open plate before its header is read, cut into one key per run of a
/// set: a plate given without a string then reads as the `--keys` values
/// read it, "string 1 of a 2-string mk1 plate, given without the plate's
/// other strings", not "its strings belong to 2 plates" (review JF8-D r1
/// N-1). The binding stays with the first.
fn split_plates((n, text): (usize, String)) -> Vec<(usize, String)> {
    use mk_codec::string_layer::StringLayerHeader;
    let (bind, key) = match text.strip_prefix('@').and_then(|r| r.split_once('=')) {
        Some((i, k)) => (format!("@{i}="), k),
        None => (String::new(), text.as_str()),
    };
    let ps = pieces(key);
    let sets: Option<Vec<(u32, u8)>> = ps
        .iter()
        .map(|p| {
            mk_codec::string_layer::decode_string(p).ok()?;
            match header(p)? {
                StringLayerHeader::Chunked {
                    chunk_set_id,
                    total_chunks,
                    ..
                } => Some((chunk_set_id, total_chunks)),
                _ => None,
            }
        })
        .collect();
    let Some(sets) = sets.filter(|v| v.windows(2).any(|w| w[0] != w[1])) else {
        return vec![(n, text)];
    };
    let mut out: Vec<(usize, String)> = Vec::new();
    for (k, p) in ps.iter().enumerate() {
        if k > 0 && sets[k] == sets[k - 1] {
            if let Some((_, last)) = out.last_mut() {
                last.push(' ');
                last.push_str(p);
                continue;
            }
        }
        let b = if out.is_empty() { bind.as_str() } else { "" };
        out.push((n, format!("{b}{p}")));
    }
    out
}

/// One key of the `--keys` values: the values that make it up (0-based
/// positions), and its text with the groups joined.
pub struct Merged {
    /// The first value's number (from 1).
    pub first: usize,
    /// The key's text, a shell-split plate's groups joined to its string.
    pub text: String,
    /// The positions (from 0) of the values that make up the key.
    pub values: Vec<usize>,
}

impl Merged {
    /// A refusal that names "key K, string N of M" names the value that
    /// holds string N, not the key's first (journey r4 J3 N3).
    fn relabel(&self, mut f: Failure, flag: &str, values: &[String]) -> Failure {
        let first = crate::app::common::nth(flag, self.first);
        let Some(rest) = f.message.strip_prefix(&format!("{first}: key ")) else {
            return f;
        };
        let Some(n) = rest
            .split_once(", string ")
            .and_then(|(_, t)| t.split_once(' '))
            .and_then(|(n, _)| n.parse::<usize>().ok())
        else {
            return f;
        };
        let mut seen = 0usize;
        for &v in &self.values {
            let t = &values[v];
            let held = if v == self.values[0] {
                pieces(binding(t, "").map_or(t.as_str(), |(_, k)| k)).len()
            } else if groups_only(t) {
                0
            } else {
                pieces(t).len()
            };
            seen += held;
            if n <= seen {
                let own = crate::app::common::nth(flag, v + 1);
                f.message = f.message.replacen(&first, &own, 1);
                return f;
            }
        }
        f
    }
}

/// Whether `text` so far is a proper prefix of `mk1` (`m`, `mk`): an unquoted
/// plate in display groups of 1 or 2 (`m k 1 q p …`, `mk 1q px …`) starts
/// with values that are not yet an mk1 string, and the groups after them
/// continue it (errata E55 R5-9; journeys r5 J3 M1, J4 N6).
fn spells_mk1_start(text: &str) -> bool {
    // A bound value (`@0=mk`) spells it after its binding, as
    // `starts_next_string` and `is_plate_text` read it (review r1 M1).
    let (_, key) = binding(text, "").unwrap_or((None, text));
    let t = key.trim().to_ascii_lowercase();
    !t.is_empty() && t.len() < 3 && "mk1".starts_with(&t)
}

/// Whether the groups `v` begin the next string of the plate `last`: its
/// last string is complete (its checksum verifies) and `v` is the start of
/// `mk1` (`m`, `mk`), as in a plate in display groups of 1 or 2 (errata E55
/// R5-9). A string that does not verify gets the groups appended, as before.
fn starts_next_string(last: &str, v: &str) -> bool {
    let (_, key) = binding(last, "").unwrap_or((None, last));
    let done = pieces(key)
        .last()
        .is_some_and(|p| is_mk1(p) && mk_codec::string_layer::decode_string(p).is_ok());
    done && spells_mk1_start(&unbroken(v))
}

/// Whether the last string of the plate `last` already decodes: it takes
/// no further groups, so a later word (`dave`, `seat`) is a value of its
/// own, never that string's damage (journeys r7 R7-6; a chance mid-string
/// verify is about 2^-60). A string mk-codec's BCH corrects decodes too
/// (whole-round review r1 B N5); `plates::check_plate_strings` refuses it
/// later, naming the string.
fn last_string_verifies(last: &str) -> bool {
    let (_, key) = binding(last, "").unwrap_or((None, last));
    pieces(key)
        .last()
        .is_some_and(|p| is_mk1(p) && mk_codec::string_layer::decode_string(p).is_ok())
}

/// Whether the values from `k` on, joined, begin `mk1`: a plate's next string
/// in display groups of 1 or 2 (`m k 1 q …`, `mk 1q …`). A `1` is never a data
/// character of a string, so a run of groups spelling `mk1` starts a new
/// string whether or not the string before it verifies (errata E56 R6-7;
/// journey J7 M-1: a string 1 beyond correction swallowed string 2's `mk`).
fn spells_mk1_next(values: &[String], k: usize) -> bool {
    let mut t = String::new();
    for v in &values[k..] {
        if !groups_only(v) {
            break;
        }
        t.push_str(&unbroken(v).to_ascii_lowercase());
        if t.len() >= 3 {
            break;
        }
    }
    t.starts_with("mk1")
}

/// The `--keys` values as keys: values of groups alone continue the plate
/// string before them (a shell split an unquoted grouped plate); then
/// consecutive values of one chunk set are one key, named by its first
/// value (errata E53 R3-1).
pub fn merged(values: &[String]) -> Vec<Merged> {
    let mut strings: Vec<(usize, String, Vec<usize>)> = Vec::with_capacity(values.len());
    for (k, v) in values.iter().enumerate() {
        match strings.last_mut() {
            Some((_, last, vs))
                if groups_only(v)
                    && (is_plate_text(last) || spells_mk1_start(last))
                    && !last_string_verifies(last)
                    && !starts_next_string(last, v)
                    && !spells_mk1_next(values, k) =>
            {
                last.push_str(&unbroken(v));
                vs.push(k);
            }
            _ => strings.push((k + 1, v.clone(), vec![k])),
        }
    }
    let mut grouped: Vec<Merged> = Vec::with_capacity(strings.len());
    for (k, v, vs) in strings {
        match grouped.last_mut() {
            Some(m) if continues(&m.text, &v) => {
                m.text.push(' ');
                m.text.push_str(v.trim());
                m.values.extend(vs);
            }
            _ => grouped.push(Merged {
                first: k,
                text: v,
                values: vs,
            }),
        }
    }
    grouped
}

/// Reads the values of `flag` (`--keys`, `--sibling-keys`), then
/// `--keys-file`. Warnings go to `r`.
pub fn read(
    flag: &str,
    values: &[String],
    file: Option<&Path>,
    r: &mut Report,
) -> Result<Keys, Failure> {
    read_as(flag, values, file, false, r)
}

/// [`read`], `typed` on a `create` run: a seat-key line's record names
/// its typed number (spec §7, journeys r6 R6-6).
pub fn read_as(
    flag: &str,
    values: &[String],
    file: Option<&Path>,
    typed: bool,
    r: &mut Report,
) -> Result<Keys, Failure> {
    read_with(flag, values, file, typed, None, r)
}

/// [`read_as`] with the run's card's fingerprints by seat (`00000000` on a
/// card with none): a seat-key line given without its fingerprint takes its
/// seat's (journeys r7 R7-8).
pub fn read_with(
    flag: &str,
    values: &[String],
    file: Option<&Path>,
    typed: bool,
    card_fps: Option<&[Option<CutFp>]>,
    r: &mut Report,
) -> Result<Keys, Failure> {
    let mut keys = Keys::default();
    // Every key text names the flag the value was given in (spec PR 42 (1),
    // spec PR 44 (4)).
    let kind = if flag == "--sibling-keys" {
        KeyFlag::SiblingKeys
    } else {
        KeyFlag::Keys
    };
    let all = merged(values);
    for (n, m) in all.iter().enumerate() {
        // A seat-key line typed without quotes reaches here as its words,
        // `seat` then `key:` and the rest: named as one, and told to be
        // quoted (re-check r1 I-2; journeys r7 R7-6).
        let word = |t: &str| {
            let t = t.trim();
            binding(t, "").map_or(t.to_owned(), |(_, k)| k.to_owned())
        };
        // The line copied from `seat @n` on (R7-7's form) is the same
        // (re-check r2 M-4).
        let at_seat = |t: &str| {
            t.trim()
                .strip_prefix('@')
                .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
        };
        if word(&m.text).eq_ignore_ascii_case("seat")
            && all.get(n + 1).is_some_and(|next| {
                word(&next.text).eq_ignore_ascii_case("key:") || at_seat(&next.text)
            })
        {
            return Err(Failure::invalid(format!(
                "{}: key {}: this is the start of a seat-key line from a kit's notes, which the shell split at its spaces: quote it whole, in one pair of quotes, and `mr` gives it as the record it spells",
                crate::app::common::nth(flag, m.first),
                keys.inputs.len() + 1
            )));
        }
        one(
            &mut keys,
            &m.text,
            &crate::app::common::nth(flag, m.first),
            kind,
            typed,
            card_fps,
            r,
        )
        .map_err(|f| {
            // A later value can be unread while an earlier plate is
            // incomplete. Report that version without guessing its layout
            // or accepting it as part of the earlier key.
            if plate_open(&m.text) {
                if let Some(next) = all.get(n + 1) {
                    if is_plate_text(&next.text) && !next.text.trim_start().starts_with('@') {
                        let parts = pieces(&next.text);
                        let refs: Vec<_> = parts.iter().map(String::as_str).collect();
                        if let Err(mr_codec::Error::KeyUnread { text, .. }) =
                            read_key_in(keys.inputs.len() + 1, &refs, kind)
                        {
                            return Failure::invalid(format!(
                                "{}: {text}",
                                crate::app::common::nth(flag, next.first)
                            ));
                        }
                    }
                }
            }
            m.relabel(f, flag, values)
        })?;
    }
    if let Some(p) = file {
        // A placeholder of `mr`'s printed text pasted unchanged (`KEYS_FILE`)
        // is named, not looked up as a file name (journeys r8 R8-27), unless
        // a file of that name exists (review JF8-D r1 M-4).
        if let Some(name) = p
            .to_str()
            .filter(|n| mr_codec::guard::printed_placeholder(n) && !p.exists())
        {
            return Err(Failure::invalid(format!(
                "`--keys-file`: {}",
                mr_codec::guard::placeholder_text(
                    name,
                    "the name of a file holding the mk1 plates or records",
                )
            )));
        }
        // The file is named by its flag: a path is no public value
        // (errata E47).
        let cannot = |e: &dyn std::fmt::Display| {
            Failure::io(format!("`--keys-file`: cannot read the file: {e}"))
        };
        let text = if p.as_os_str() == "-" {
            let bytes = crate::app::common::stdin_bytes(None).map_err(|e| cannot(&e))?;
            // Stdin is read to its end (FIX stdio contract D5).
            crate::app::common::note_stdin_whole_text("`--keys-file`");
            String::from_utf8(bytes).map_err(|_| cannot(&"stream did not contain valid UTF-8"))?
        } else {
            std::fs::read_to_string(p).map_err(|e| cannot(&e))?
        };
        // One leading byte-order mark is skipped (FIX stdio contract D6,
        // §6j J4).
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        for (n, k) in file_keys(text) {
            one(
                &mut keys,
                &k,
                &format!("`--keys-file` line {n}"),
                KeyFlag::KeysFile,
                typed,
                card_fps,
                r,
            )?;
        }
    }
    Ok(keys)
}
