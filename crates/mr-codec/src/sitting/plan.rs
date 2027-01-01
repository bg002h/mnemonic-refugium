//! I1, the plan file (spec §4): the reader with §4.2's grammar and value
//! rules and §4.3's plan checks, and the writer.

use super::FileError;
use super::text::{self, KeySpec, Ln};

/// How a key gets its seed (`make`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Make {
    /// `make draws`.
    Draws,
    /// `make existing`: a brought seed (`key ?`).
    Existing,
    /// `make grown root <n>`.
    GrownRoot(u32),
}

/// A `seat @<j> <path>` (or `hot-seat`) line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    /// `<j>`, 0 to 255.
    pub seat: u32,
    /// The path as written, `m/270028h/<c>h/<k>h`.
    pub path: String,
}

/// A `root <n>` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    /// `<n>`.
    pub number: u32,
    /// The letters, strictly ascending; empty for `letters none`.
    pub letters: Vec<char>,
    /// `person`.
    pub person: String,
    /// `role`.
    pub role: String,
}

/// A `key <L|?>` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The letter A-P, `None` for `key ?`.
    pub letter: Option<char>,
    /// `person`.
    pub person: String,
    /// `role`.
    pub role: String,
    /// `make`.
    pub make: Make,
    /// The `seat` lines, in file order.
    pub seats: Vec<Seat>,
}

/// A `record-seed <name>` block (W1T §T19.7): a seat filled from a key
/// record typed in mr-gui; the sitting makes and plates nothing for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordSeed {
    /// The name after `record-seed`.
    pub person: String,
    /// `role`.
    pub role: String,
    /// The `seat` lines, in file order.
    pub seats: Vec<Seat>,
}

/// The form of the `hot` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotParent {
    /// `hot <L> <12|24>`, with its `hot-floor`.
    Letter {
        /// The parent's letter.
        letter: char,
        /// 12 or 24.
        words: u8,
        /// `hot-floor`: `None` for `none`, else 0 to 14.
        floor: Option<u8>,
    },
    /// `hot ?`, with its `hot-parent <name> <role>`.
    Brought {
        /// The brought key's person.
        person: String,
        /// The brought key's role.
        role: String,
    },
}

/// The `hot` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hot {
    /// The form and its own lines.
    pub parent: HotParent,
    /// `hot-holder`.
    pub holder: String,
    /// `hot-seat`, when given.
    pub seat: Option<Seat>,
    /// `hot-taken`, strictly ascending; empty for `none`.
    pub taken: Vec<char>,
    /// `hot-plate yes` is true.
    pub plate: bool,
    /// The `hot-path` lines, in file order.
    pub paths: Vec<String>,
}

/// An I1 plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// `network`: `main`, `signet`, `testnet` or `regtest`.
    pub network: String,
    /// `plan-id`, 8 lowercase hex.
    pub plan_id: String,
    /// The root blocks, in file order.
    pub roots: Vec<Root>,
    /// The key blocks, in file order.
    pub keys: Vec<Key>,
    /// The `record-seed` blocks, in file order.
    pub records: Vec<RecordSeed>,
    /// The `hot` block, when the plan has one.
    pub hot: Option<Hot>,
    /// The 1-based number of the `key A` block's first line, `None` when
    /// the plan has none. Set by [`parse`], never written by [`write()`].
    pub key_a_line: Option<u32>,
}

impl Plan {
    /// One-based place in file order among the keys of this person and role.
    /// A sole key or an absent index has no number. Use the parsed plan, before
    /// replacing person tokens with potentially identical display names.
    pub fn seed_number(&self, ix: usize) -> Option<usize> {
        let key = self.keys.get(ix)?;
        let same = |other: &Key| other.person == key.person && other.role == key.role;
        let before = self.keys[..ix].iter().filter(|other| same(other)).count();
        (before > 0 || self.keys[ix + 1..].iter().any(same)).then_some(before + 1)
    }
}

const MAGIC: &str = "refugium-plan";

const RULE_NETWORK: &str = "network is main, signet, testnet or regtest";
const RULE_PLAN_ID: &str = "plan-id is 8 lowercase hex digits";
const RULE_ROOT: &str = "root is a decimal number with no leading zero";
const RULE_LETTERS: &str = "letters is the letters B to P, comma-separated, in ascending order with none repeated, or none";
const RULE_PERSON: &str = "person is a name of 1 to 64 bytes with no space, comma, colon, # or =";
const RULE_ROLE: &str = "role is creator, cosigner, heir or executor";
const RULE_KEY: &str = "key is a letter A to P, or ?";
const RULE_MAKE: &str =
    "make is draws, existing or grown root <n> (n a decimal number with no leading zero)";
const RULE_SEAT: &str = "seat is @<j> and a path: a seat number 0 to 255 with no leading zero, then m/270028h/<c>h/<k>h (k from 0 to 2147483647, no leading zero)";
const RULE_HOT: &str = "hot is a letter A to P and 12 or 24, or ? alone";
const RULE_HOT_HOLDER: &str =
    "hot-holder is a name of 1 to 64 bytes with no space, comma, colon, # or =";
const RULE_HOT_PARENT: &str =
    "hot-parent is a person's name and a role (creator, cosigner or executor)";
const RULE_HOT_SEAT: &str = "hot-seat is @<j> and a path: a seat number 0 to 255 with no leading zero, then m/270028h/<c>h/<k>h (k from 0 to 2147483647, no leading zero)";
const RULE_HOT_FLOOR: &str = "hot-floor is none or 0 to 14";
const RULE_HOT_TAKEN: &str = "hot-taken is the letters A to P, comma-separated, in ascending order with none repeated, or none";
const RULE_HOT_PLATE: &str = "hot-plate is yes or no";
const RULE_HOT_PATH: &str = "hot-path is a path";

const INDEX_MAX: u64 = (1 << 31) - 1;

const fn k(key: &'static str, repeats: bool, required: bool) -> KeySpec {
    KeySpec {
        key,
        repeats,
        required,
    }
}

const HEADER: [KeySpec; 2] = [k("network", false, true), k("plan-id", false, true)];
const ROOT: [KeySpec; 4] = [
    k("root", false, true),
    k("letters", false, true),
    k("person", false, true),
    k("role", false, true),
];
const KEY: [KeySpec; 5] = [
    k("key", false, true),
    k("person", false, true),
    k("role", false, true),
    k("make", false, true),
    k("seat", true, true),
];
const RECORD: [KeySpec; 3] = [
    k("record-seed", false, true),
    k("role", false, true),
    k("seat", true, true),
];
const HOT_LETTER: [KeySpec; 7] = [
    k("hot", false, true),
    k("hot-holder", false, true),
    k("hot-seat", false, false),
    k("hot-floor", false, true),
    k("hot-taken", false, true),
    k("hot-plate", false, true),
    k("hot-path", true, false),
];
const HOT_BROUGHT: [KeySpec; 7] = [
    k("hot", false, true),
    k("hot-holder", false, true),
    k("hot-parent", false, true),
    k("hot-seat", false, false),
    k("hot-taken", false, true),
    k("hot-plate", false, true),
    k("hot-path", true, false),
];

fn value<'a>(ln: &Ln<'a>) -> &'a str {
    ln.split().1.unwrap_or("")
}

fn letter(s: &str, lowest: char) -> Option<char> {
    let mut it = s.chars();
    let c = it.next()?;
    (it.next().is_none() && (lowest..='P').contains(&c)).then_some(c)
}

fn person_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.contains([' ', ',', ':', '#', '='])
}

fn role_ok(s: &str) -> bool {
    matches!(s, "creator" | "cosigner" | "heir" | "executor")
}

fn yes_no(v: &str) -> Option<bool> {
    match v {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

fn letters_value(s: &str, lowest: char) -> Option<Vec<char>> {
    if s == "none" {
        return Some(Vec::new());
    }
    let mut out: Vec<char> = Vec::new();
    for part in s.split(',') {
        let c = letter(part, lowest)?;
        if out.last().is_some_and(|p| *p >= c) {
            return None;
        }
        out.push(c);
    }
    Some(out)
}

fn plan_err(line: usize, reason: String) -> FileError {
    text::error(line, reason)
}

/// The coin type of `network`: 0 on `main`, 1 otherwise.
fn coin(network: &str) -> u64 {
    if network == "main" { 0 } else { 1 }
}

/// A `seat` or `hot-seat` value `@<j> <path>`: ST-FILE-09 for any bad form,
/// ST-PLAN-10 for a path whose coin is not the network's.
fn seat_value(ln: &Ln<'_>, network: &str, rule: &str) -> Result<Seat, FileError> {
    let v = value(ln);
    let bad = || text::bad_value(ln, rule);
    let (j, path) = v.split_once(' ').ok_or_else(bad)?;
    let seat = j
        .strip_prefix('@')
        .and_then(|j| text::decimal(j, 255))
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(bad)?;
    let rest = path.strip_prefix("m/270028h/").ok_or_else(bad)?;
    let (c, kk) = rest.split_once('/').ok_or_else(bad)?;
    let c = c
        .strip_suffix('h')
        .and_then(|c| text::decimal(c, INDEX_MAX))
        .ok_or_else(bad)?;
    kk.strip_suffix('h')
        .and_then(|kk| text::decimal(kk, INDEX_MAX))
        .ok_or_else(bad)?;
    let want = coin(network);
    if c != want {
        return Err(plan_err(
            ln.no,
            format!("path {path} has coin {c}h, but network {network} uses {want}h"),
        ));
    }
    Ok(Seat {
        seat,
        path: path.to_owned(),
    })
}

/// Line numbers the §4.3 checks name.
struct RootAt {
    root: usize,
    letters: usize,
}

struct KeyAt {
    first: usize,
    make: usize,
    seats: Vec<usize>,
}

struct RecordAt {
    first: usize,
    seats: Vec<usize>,
}

struct HotAt {
    first: usize,
    holder: usize,
    parent: usize,
    seat: usize,
}

fn parse_root(block: &[Ln<'_>]) -> Result<(Root, RootAt), FileError> {
    let seen = text::walk_block(block, &ROOT, block[0].no)?;
    let mut root = Root {
        number: 0,
        letters: Vec::new(),
        person: String::new(),
        role: String::new(),
    };
    let mut at = RootAt {
        root: block[0].no,
        letters: 0,
    };
    for (i, ln) in &seen {
        let v = value(ln);
        match *i {
            0 => {
                root.number = text::decimal(v, INDEX_MAX)
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| text::bad_value(ln, RULE_ROOT))?;
            }
            1 => {
                at.letters = ln.no;
                root.letters =
                    letters_value(v, 'B').ok_or_else(|| text::bad_value(ln, RULE_LETTERS))?;
            }
            2 => {
                if !person_ok(v) {
                    return Err(text::bad_value(ln, RULE_PERSON));
                }
                root.person = v.to_owned();
            }
            _ => {
                if !role_ok(v) {
                    return Err(text::bad_value(ln, RULE_ROLE));
                }
                root.role = v.to_owned();
            }
        }
    }
    Ok((root, at))
}

fn parse_key(block: &[Ln<'_>], network: &str) -> Result<(Key, KeyAt), FileError> {
    let seen = text::walk_block(block, &KEY, block[0].no)?;
    let mut key = Key {
        letter: None,
        person: String::new(),
        role: String::new(),
        make: Make::Draws,
        seats: Vec::new(),
    };
    let mut at = KeyAt {
        first: block[0].no,
        make: 0,
        seats: Vec::new(),
    };
    for (i, ln) in &seen {
        let v = value(ln);
        match *i {
            0 => {
                key.letter = if v == "?" {
                    None
                } else {
                    Some(letter(v, 'A').ok_or_else(|| text::bad_value(ln, RULE_KEY))?)
                };
            }
            1 => {
                if !person_ok(v) {
                    return Err(text::bad_value(ln, RULE_PERSON));
                }
                key.person = v.to_owned();
            }
            2 => {
                if !role_ok(v) {
                    return Err(text::bad_value(ln, RULE_ROLE));
                }
                key.role = v.to_owned();
            }
            3 => {
                at.make = ln.no;
                let parts: Vec<&str> = v.split(' ').collect();
                key.make = match parts.as_slice() {
                    ["draws"] => Make::Draws,
                    ["existing"] => Make::Existing,
                    ["grown", "root", n] => text::decimal(n, INDEX_MAX)
                        .and_then(|n| u32::try_from(n).ok())
                        .map(Make::GrownRoot)
                        .ok_or_else(|| text::bad_value(ln, RULE_MAKE))?,
                    ["grown", "seed", l] if letter(l, 'A').is_some() => {
                        return Err(plan_err(
                            ln.no,
                            "make grown seed is not built yet (W-14 stage 5a)".to_owned(),
                        ));
                    }
                    _ => return Err(text::bad_value(ln, RULE_MAKE)),
                };
                if (key.make == Make::Existing) != key.letter.is_none() {
                    return Err(plan_err(
                        ln.no,
                        "make existing needs key ?, and key ? needs make existing".to_owned(),
                    ));
                }
            }
            _ => {
                at.seats.push(ln.no);
                key.seats.push(seat_value(ln, network, RULE_SEAT)?);
            }
        }
    }
    Ok((key, at))
}

/// A `record-seed` block (§T19.7): the key block's value rules.
fn parse_record(block: &[Ln<'_>], network: &str) -> Result<(RecordSeed, RecordAt), FileError> {
    let seen = text::walk_block(block, &RECORD, block[0].no)?;
    let mut rec = RecordSeed {
        person: String::new(),
        role: String::new(),
        seats: Vec::new(),
    };
    let mut at = RecordAt {
        first: block[0].no,
        seats: Vec::new(),
    };
    for (i, ln) in &seen {
        let v = value(ln);
        match *i {
            0 => {
                if !person_ok(v) {
                    return Err(text::bad_value(ln, RULE_PERSON));
                }
                rec.person = v.to_owned();
            }
            1 => {
                if !role_ok(v) {
                    return Err(text::bad_value(ln, RULE_ROLE));
                }
                rec.role = v.to_owned();
            }
            _ => {
                at.seats.push(ln.no);
                rec.seats.push(seat_value(ln, network, RULE_SEAT)?);
            }
        }
    }
    Ok((rec, at))
}

/// The `hot` line's value: `?` alone, or `<L> <12|24>`.
fn hot_form(v: &str) -> Option<Result<(char, u8), ()>> {
    if v == "?" {
        return Some(Err(()));
    }
    let (l, n) = v.split_once(' ')?;
    let words = match n {
        "12" => 12u8,
        "24" => 24u8,
        _ => return None,
    };
    Some(Ok((letter(l, 'A')?, words)))
}

fn parse_hot(block: &[Ln<'_>], network: &str) -> Result<(Hot, HotAt), FileError> {
    let first = block[0];
    let form = hot_form(value(&first)).ok_or_else(|| text::bad_value(&first, RULE_HOT))?;
    let spec: &[KeySpec] = if form.is_ok() {
        &HOT_LETTER
    } else {
        &HOT_BROUGHT
    };
    let seen = text::walk_block(block, spec, first.no)?;
    let mut hot = Hot {
        parent: match form {
            Ok((letter, words)) => HotParent::Letter {
                letter,
                words,
                floor: None,
            },
            Err(()) => HotParent::Brought {
                person: String::new(),
                role: String::new(),
            },
        },
        holder: String::new(),
        seat: None,
        taken: Vec::new(),
        plate: false,
        paths: Vec::new(),
    };
    let mut at = HotAt {
        first: first.no,
        holder: 0,
        parent: 0,
        seat: 0,
    };
    let mut seat_path: Option<String> = None;
    for (_, ln) in &seen {
        let v = value(ln);
        let (key, _) = ln.split();
        match key {
            "hot" => {}
            "hot-holder" => {
                if !person_ok(v) {
                    return Err(text::bad_value(ln, RULE_HOT_HOLDER));
                }
                at.holder = ln.no;
                hot.holder = v.to_owned();
            }
            "hot-parent" => {
                at.parent = ln.no;
                match v.split_once(' ') {
                    Some((p, "heir")) if person_ok(p) => {
                        return Err(plan_err(
                            ln.no,
                            format!(
                                "hot-parent {p} heir: the phone wallet's parent cannot be an heir, because mr create refuses such a card; give the parent the role cosigner or executor, on this line and on its key ? block's role line"
                            ),
                        ));
                    }
                    Some((p, r)) if person_ok(p) && role_ok(r) => {
                        hot.parent = HotParent::Brought {
                            person: p.to_owned(),
                            role: r.to_owned(),
                        };
                    }
                    _ => return Err(text::bad_value(ln, RULE_HOT_PARENT)),
                }
            }
            "hot-seat" => {
                at.seat = ln.no;
                let s = seat_value(ln, network, RULE_HOT_SEAT)?;
                seat_path = Some(s.path.clone());
                hot.seat = Some(s);
            }
            "hot-floor" => {
                let f = if v == "none" {
                    None
                } else {
                    Some(
                        text::decimal(v, 14)
                            .and_then(|n| u8::try_from(n).ok())
                            .ok_or_else(|| text::bad_value(ln, RULE_HOT_FLOOR))?,
                    )
                };
                if let HotParent::Letter { floor, .. } = &mut hot.parent {
                    *floor = f;
                }
            }
            "hot-taken" => {
                hot.taken =
                    letters_value(v, 'A').ok_or_else(|| text::bad_value(ln, RULE_HOT_TAKEN))?;
            }
            "hot-plate" => {
                hot.plate = yes_no(v).ok_or_else(|| text::bad_value(ln, RULE_HOT_PLATE))?;
            }
            _ => {
                let c = coin(network);
                let place = hot.paths.len();
                let refused = |id: &str| -> FileError {
                    match id {
                        "23" => plan_err(
                            ln.no,
                            format!(
                                "the hot-path lines are m/86h, m/84h, m/49h, m/44h (each /{c}h/0h), in that order, then the hot seat's path if hot-seat is given"
                            ),
                        ),
                        _ => plan_err(
                            ln.no,
                            format!(
                                "the last hot-path must be hot-seat's path {}",
                                seat_path.as_deref().unwrap_or("")
                            ),
                        ),
                    }
                };
                if v.is_empty() {
                    return Err(text::bad_value(ln, RULE_HOT_PATH));
                }
                match place {
                    0..=3 => {
                        let purpose = [86, 84, 49, 44][place];
                        if v != format!("m/{purpose}h/{c}h/0h") {
                            return Err(refused("23"));
                        }
                    }
                    4 => match &seat_path {
                        None => return Err(refused("23")),
                        Some(p) if p != v => return Err(refused("24")),
                        Some(_) => {}
                    },
                    _ => return Err(refused("23")),
                }
                hot.paths.push(v.to_owned());
            }
        }
    }
    let c = coin(network);
    if hot.paths.len() < 4 {
        return Err(plan_err(
            first.no,
            format!(
                "the hot-path lines are m/86h, m/84h, m/49h, m/44h (each /{c}h/0h), in that order, then the hot seat's path if hot-seat is given"
            ),
        ));
    }
    if let (Some(p), 4) = (&seat_path, hot.paths.len()) {
        return Err(plan_err(
            first.no,
            format!("the last hot-path must be hot-seat's path {p}"),
        ));
    }
    Ok((hot, at))
}

/// Reads a plan: every rule of §4.1 and §4.2, then §4.3's checks.
pub fn parse(bytes: &[u8]) -> Result<Plan, FileError> {
    let all = text::lines(bytes)?;
    let first = all[0];
    if first != format!("{MAGIC} 1") {
        let newer = first
            .strip_prefix(MAGIC)
            .and_then(|r| r.strip_prefix(' '))
            .filter(|v| text::decimal(v, u64::MAX).is_some_and(|n| n > 1));
        return Err(match newer {
            Some(v) => text::newer_version(v),
            None => text::bad_magic(MAGIC),
        });
    }
    let mut blocks: Vec<Vec<Ln<'_>>> = vec![Vec::new()];
    for (i, text) in all.iter().enumerate() {
        if text.is_empty() {
            blocks.push(Vec::new());
        } else {
            blocks
                .last_mut()
                .expect("a block")
                .push(Ln { no: i + 1, text });
        }
    }
    let mut it = blocks.into_iter();
    let head = it.next().expect("the header block");
    let seen = text::walk_block(&head[1..], &HEADER, 1)?;
    let get = |i: usize| {
        seen.iter()
            .find(|(j, _)| *j == i)
            .map(|(_, l)| *l)
            .expect("a required key")
    };
    let (net_ln, id_ln) = (get(0), get(1));
    let network = value(&net_ln);
    if !matches!(network, "main" | "signet" | "testnet" | "regtest") {
        return Err(text::bad_value(&net_ln, RULE_NETWORK));
    }
    let plan_id = value(&id_ln);
    if !text::lower_hex(plan_id, 8) {
        return Err(text::bad_value(&id_ln, RULE_PLAN_ID));
    }
    let mut plan = Plan {
        network: network.to_owned(),
        plan_id: plan_id.to_owned(),
        roots: Vec::new(),
        keys: Vec::new(),
        records: Vec::new(),
        hot: None,
        key_a_line: None,
    };
    let (mut root_at, mut key_at, mut rec_at, mut hot_at): (
        Vec<RootAt>,
        Vec<KeyAt>,
        Vec<RecordAt>,
        Option<HotAt>,
    ) = (Vec::new(), Vec::new(), Vec::new(), None);
    let mut stage = 0u8;
    for block in it {
        let (word, _) = block[0].split();
        let want = match word {
            "root" => 0u8,
            "key" => 1,
            "record-seed" => 2,
            "hot" => 3,
            _ => return Err(text::unknown_block(block[0].no)),
        };
        // After the `hot` block (stage 4) nothing may follow.
        if want < stage {
            return Err(text::plan_blocks_out_of_order(block[0].no));
        }
        stage = if want == 3 { 4 } else { want };
        match want {
            0 => {
                let (r, a) = parse_root(&block)?;
                plan.roots.push(r);
                root_at.push(a);
            }
            1 => {
                let (kk, a) = parse_key(&block, network)?;
                if kk.letter == Some('A') && plan.key_a_line.is_none() {
                    plan.key_a_line = u32::try_from(a.first).ok();
                }
                plan.keys.push(kk);
                key_at.push(a);
            }
            2 => {
                let (r, a) = parse_record(&block, network)?;
                plan.records.push(r);
                rec_at.push(a);
            }
            _ => {
                let (h, a) = parse_hot(&block, network)?;
                plan.hot = Some(h);
                hot_at = Some(a);
            }
        }
    }
    check(&plan, &root_at, &key_at, &rec_at, hot_at.as_ref())?;
    Ok(plan)
}

/// §4.3's checks, items 1, 2, 3 and 5 in that order; the first refusal.
fn check(
    plan: &Plan,
    root_at: &[RootAt],
    key_at: &[KeyAt],
    rec_at: &[RecordAt],
    hot_at: Option<&HotAt>,
) -> Result<(), FileError> {
    // Item 1.
    for (i, r) in plan.roots.iter().enumerate() {
        if u64::from(r.number) != i as u64 + 1 {
            return Err(plan_err(
                root_at[i].root,
                "root numbers run 1, 2, 3 and so on, in order".to_owned(),
            ));
        }
    }
    for (kk, at) in plan.keys.iter().zip(key_at) {
        if matches!(kk.make, Make::GrownRoot(n) if !plan.roots.iter().any(|r| r.number == n)) {
            let Make::GrownRoot(n) = kk.make else {
                unreachable!()
            };
            return Err(plan_err(
                at.make,
                format!(
                    "key {} grows from root {n}, which this plan does not have",
                    kk.letter.unwrap_or('?')
                ),
            ));
        }
    }
    // Item 2: ids 12, 11, 13, 27.
    let grows = |r: u32, l: char| {
        plan.keys
            .iter()
            .any(|kk| kk.make == Make::GrownRoot(r) && kk.letter == Some(l))
    };
    for (kk, at) in plan.keys.iter().zip(key_at) {
        if let Make::GrownRoot(n) = kk.make {
            let root = plan.roots.iter().find(|r| r.number == n).expect("checked");
            let l = kk.letter.expect("grown keys have a letter");
            if !root.letters.is_empty() && !root.letters.contains(&l) {
                return Err(plan_err(
                    at.make,
                    format!("key {l} grows from root {n}, whose letters do not list {l}"),
                ));
            }
        }
    }
    for (r, at) in plan.roots.iter().zip(root_at) {
        for l in &r.letters {
            if !grows(r.number, *l) {
                return Err(plan_err(
                    at.letters,
                    format!(
                        "root {} lists letter {l}, but no key grows from root {} at {l}",
                        r.number, r.number
                    ),
                ));
            }
        }
    }
    for (r, at) in plan.roots.iter().zip(root_at) {
        if r.letters.is_empty()
            && !plan
                .keys
                .iter()
                .any(|kk| kk.make == Make::GrownRoot(r.number))
        {
            return Err(plan_err(
                at.root,
                format!("root {} (letters none) grows no key", r.number),
            ));
        }
    }
    for (kk, at) in plan.keys.iter().zip(key_at) {
        if matches!(kk.make, Make::GrownRoot(_)) && kk.letter == Some('A') {
            return Err(plan_err(
                at.make,
                "key A cannot grow from a root: a root's children are B to P".to_owned(),
            ));
        }
    }
    // Item 3: ids 15, 16, 19.
    for (i, kk) in plan.keys.iter().enumerate() {
        let l = kk.letter.unwrap_or('?');
        if kk.letter.is_some() && plan.keys[..i].iter().any(|p| p.letter == kk.letter) {
            return Err(plan_err(
                key_at[i].first,
                format!("letter {l} is given to two keys"),
            ));
        }
    }
    let mut seats: Vec<u32> = Vec::new();
    for (kk, at) in plan.keys.iter().zip(key_at) {
        for (s, line) in kk.seats.iter().zip(&at.seats) {
            if seats.contains(&s.seat) {
                return Err(plan_err(*line, format!("seat @{} is given twice", s.seat)));
            }
            seats.push(s.seat);
        }
    }
    for (r, at) in plan.records.iter().zip(rec_at) {
        for (s, line) in r.seats.iter().zip(&at.seats) {
            if seats.contains(&s.seat) {
                return Err(plan_err(*line, format!("seat @{} is given twice", s.seat)));
            }
            seats.push(s.seat);
        }
    }
    if let (Some(h), Some(at)) = (&plan.hot, hot_at) {
        if let Some(s) = h.seat.as_ref().filter(|s| seats.contains(&s.seat)) {
            return Err(plan_err(
                at.seat,
                format!("seat @{} is given twice", s.seat),
            ));
        }
    }
    for (i, r) in plan.records.iter().enumerate() {
        let twice = plan
            .keys
            .iter()
            .map(|p| (&p.person, &p.role))
            .chain(plan.records[..i].iter().map(|p| (&p.person, &p.role)))
            .any(|(person, role)| *person == r.person && *role == r.role);
        if twice {
            return Err(plan_err(
                rec_at[i].first,
                format!(
                    "{} has two keys for role {}: one key per person and role",
                    r.person, r.role
                ),
            ));
        }
    }
    // Item 5: ids 21, 29, 22, 30, 20.
    if let (Some(h), Some(at)) = (&plan.hot, hot_at) {
        let parent = match &h.parent {
            HotParent::Letter { letter, .. } => {
                let found = plan.keys.iter().find(|kk| kk.letter == Some(*letter));
                match found {
                    Some(p) if p.role == "heir" => {
                        return Err(plan_err(
                            at.first,
                            format!(
                                "hot {letter}: key {letter} has the role heir, and the phone wallet's parent cannot be an heir, because mr create refuses such a card; give key {letter} the role cosigner or executor"
                            ),
                        ));
                    }
                    Some(p) => p,
                    None => {
                        return Err(plan_err(
                            at.first,
                            format!(
                                "the phone wallet's parent, seed {letter}, is not a key of this plan"
                            ),
                        ));
                    }
                }
            }
            HotParent::Brought { person, role } => {
                let mut candidates = plan
                    .keys
                    .iter()
                    .filter(|k| k.make == Make::Existing && &k.person == person && &k.role == role);
                let found = candidates.next();
                if candidates.next().is_some() {
                    return Err(plan_err(
                        at.parent,
                        format!(
                            "hot-parent {person} {role} fits more than one brought key of this plan, so the phone wallet's parent is not certain"
                        ),
                    ));
                }
                match found {
                    Some(p) => p,
                    None => {
                        return Err(plan_err(
                            at.parent,
                            format!("hot-parent {person} {role} names no brought key of this plan"),
                        ));
                    }
                }
            }
        };
        if parent.person != h.holder {
            return Err(plan_err(
                at.holder,
                format!(
                    "the phone wallet's parent is {}'s seed, not {}'s: a phone wallet grows only from its holder's own seed",
                    parent.person, h.holder
                ),
            ));
        }
    }
    Ok(())
}

fn join_letters(l: &[char]) -> String {
    if l.is_empty() {
        "none".to_owned()
    } else {
        l.iter().map(char::to_string).collect::<Vec<_>>().join(",")
    }
}

/// Writes a plan; `write(&parse(b)?) == b` for every valid file.
pub fn write(p: &Plan) -> Vec<u8> {
    let mut s = String::new();
    let mut line = |t: String| {
        s.push_str(&t);
        s.push('\n');
    };
    line(format!("{MAGIC} 1"));
    line(format!("network {}", p.network));
    line(format!("plan-id {}", p.plan_id));
    for r in &p.roots {
        line(String::new());
        line(format!("root {}", r.number));
        line(format!("letters {}", join_letters(&r.letters)));
        line(format!("person {}", r.person));
        line(format!("role {}", r.role));
    }
    for kk in &p.keys {
        line(String::new());
        line(format!("key {}", kk.letter.unwrap_or('?')));
        line(format!("person {}", kk.person));
        line(format!("role {}", kk.role));
        line(match kk.make {
            Make::Draws => "make draws".to_owned(),
            Make::Existing => "make existing".to_owned(),
            Make::GrownRoot(n) => format!("make grown root {n}"),
        });
        for s in &kk.seats {
            line(format!("seat @{} {}", s.seat, s.path));
        }
    }
    for r in &p.records {
        line(String::new());
        line(format!("record-seed {}", r.person));
        line(format!("role {}", r.role));
        for s in &r.seats {
            line(format!("seat @{} {}", s.seat, s.path));
        }
    }
    if let Some(h) = &p.hot {
        line(String::new());
        match &h.parent {
            HotParent::Letter { letter, words, .. } => line(format!("hot {letter} {words}")),
            HotParent::Brought { .. } => line("hot ?".to_owned()),
        }
        line(format!("hot-holder {}", h.holder));
        if let HotParent::Brought { person, role } = &h.parent {
            line(format!("hot-parent {person} {role}"));
        }
        if let Some(sd) = &h.seat {
            line(format!("hot-seat @{} {}", sd.seat, sd.path));
        }
        if let HotParent::Letter { floor, .. } = &h.parent {
            line(match floor {
                None => "hot-floor none".to_owned(),
                Some(f) => format!("hot-floor {f}"),
            });
        }
        line(format!("hot-taken {}", join_letters(&h.taken)));
        line(format!("hot-plate {}", if h.plate { "yes" } else { "no" }));
        for path in &h.paths {
            line(format!("hot-path {path}"));
        }
    }
    s.into_bytes()
}
