//! Helpers shared by the M11 test files: running the `mr` binary, and
//! building cards, seeds and plates from public test data.
//!
//! Every card here is built through mr-codec's own writer
//! (`chunked::encode_card_strings`) from the synthetic seeds of the M10a
//! corpus (`corpus_m10a::test_entropy`: `SHA-256("mr-m10a-test-seed/" ‖
//! letter ‖ tag)` with the top nibble set to the letter), so a seed's letter
//! is the letter it was made for. These seeds are public test data; no test
//! prints or snapshots their words.
#![allow(dead_code)]

use std::process::Output;

use bitcoin::bip32::{DerivationPath, Xpub};
use mr_codec::Network;
use mr_codec::corpus_m10a::{SeatCase, SeedSpec, test_entropy};
use mr_codec::eval::{EpochAxis, Row};
use mr_codec::header::{BundleEntry, Header, OwnMark, SeatMap, SeatRound, SlotTable};
use mr_codec::plates::SeatVerb;
use mr_codec::rows::Preset;

/// The tag of the default owners' seeds.
pub const TAG: &str = "m11";

/// <the seat-key pointer> every seat and key refusal ends with (spec §5c
/// *If a seat's key is in doubt*; spec fold "Seat advice simplified").
pub const POINTER: &str = "see \"If a seat's key is in doubt\" in `mr --help`";

/// Δ = 52,560 blocks, anchored by the template's own `after()`.
pub const HEIGHT: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

/// Δ = 52,560 blocks anchored in the header at 900,000.
pub const HEIGHT_ANCHORED: EpochAxis = EpochAxis {
    delta_height: Some(52_560),
    delta_time: None,
    anchor_height: Some(900_000),
    anchor_time: None,
};

/// No epoch axis.
pub const NO_AXIS: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: None,
    anchor_height: None,
    anchor_time: None,
};

/// A testnet tip near the template deadlines' era: height 1,000,000 at a
/// time consistent with the testnet anchor is not needed off mainnet (the
/// tip check only warns there), so a plain pair is used.
pub const TIP: (i64, i64) = (1_000_000, 1_900_000_000);

/// The `--height`/`--time` arguments of [`TIP`].
pub fn tip_args() -> Vec<String> {
    vec![
        "--height".into(),
        TIP.0.to_string(),
        "--time".into(),
        TIP.1.to_string(),
    ]
}

/// Runs `mr` with `args`.
pub fn mr<S: AsRef<str>>(args: &[S]) -> Output {
    let args: Vec<String> = args.iter().map(|a| a.as_ref().to_owned()).collect();
    crate::seeds_stdin::run(&args, "")
}

/// Stdout as text.
pub fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Stderr as text.
pub fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Stdout then stderr.
pub fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
}

/// Asserts the exit code, showing the output on failure.
#[track_caller]
pub fn code(o: &Output, want: i32) {
    assert_eq!(
        o.status.code(),
        Some(want),
        "stdout:\n{}\nstderr:\n{}",
        out(o),
        err(o)
    );
}

/// Asserts that the output (stdout and stderr) contains `needle`.
#[track_caller]
pub fn has(o: &Output, needle: &str) {
    let a = all(o);
    assert!(a.contains(needle), "missing {needle:?} in:\n{a}");
}

/// `mr`'s output without the commit it names beside its version, which the
/// library does not know.
pub fn without_commit(text: &str) -> String {
    text.replace(&format!(" ({})", mr_cli::GIT_COMMIT), "")
}

/// The release as `mr`'s re-mint sheet names it: with the commit, or alone in
/// a build that does not know its commit.
pub fn sheet_release() -> String {
    let v = env!("CARGO_PKG_VERSION");
    match mr_cli::GIT_COMMIT {
        "unknown" => v.to_owned(),
        c => format!("{v} ({c})"),
    }
}

/// Asserts that the output does not contain `needle`.
#[track_caller]
pub fn lacks(o: &Output, needle: &str) {
    let a = all(o);
    assert!(!a.contains(needle), "unexpected {needle:?} in:\n{a}");
}

/// A card to build.
#[derive(Debug, Clone)]
pub struct Fx {
    /// The template, typed in stored order.
    pub template: String,
    /// Each seat's seed.
    pub owners: Vec<SeedSpec>,
    /// Whether the card carries the Fingerprints TLV.
    pub fingerprints: bool,
    /// The seats the Pubkeys TLV keys.
    pub keyed: Vec<u8>,
    /// The epoch axis.
    pub axis: EpochAxis,
    /// Rows 1 … S − 1 (ignored when `preset` is set).
    pub rows: Vec<String>,
    /// A preset table.
    pub preset: Option<Preset>,
    /// The own-wallet field.
    pub own_wallet: Option<Vec<OwnMark>>,
    /// The bundle list.
    pub bundle: Option<Vec<BundleEntry>>,
    /// The horizon field.
    pub horizon: Option<u8>,
    /// The seat map (the owners' letters when `None`).
    pub letters: Option<Vec<u8>>,
    /// The rounds field.
    pub rounds: Option<Vec<SeatRound>>,
    /// The network the card's paths are built for.
    pub network: Network,
    /// Every seat at one shared origin path, `m/48'/1'/0'/2'` (an
    /// `upgrade`-issued card's md1 paths), without the path convention.
    pub shared_path: bool,
    /// Whether its plates name no wallet (else the wallet of its owners' keys).
    pub untied: bool,
}

impl Fx {
    /// `template` with one default owner per seat (seat i: letter i, tag
    /// [`TAG`]), fingerprints, nothing keyed, no rows, and the height axis
    /// when the template has an `after()` (else none).
    pub fn new(template: &str) -> Fx {
        let n = seats_of(template);
        Fx {
            template: template.into(),
            owners: (0..n).map(|i| SeedSpec::tag(i, TAG)).collect(),
            fingerprints: true,
            keyed: Vec::new(),
            axis: if template.contains("after(") {
                HEIGHT
            } else {
                NO_AXIS
            },
            rows: Vec::new(),
            preset: None,
            own_wallet: None,
            bundle: None,
            horizon: None,
            letters: None,
            rounds: None,
            network: Network::Testnet,
            shared_path: false,
            untied: false,
        }
    }

    /// With rows 1 … S − 1.
    pub fn rows(mut self, rows: &[&str]) -> Fx {
        self.rows = rows.iter().map(|r| (*r).to_owned()).collect();
        self
    }

    /// With the seats `keyed` keyed by the Pubkeys TLV.
    pub fn keyed(mut self, keyed: &[u8]) -> Fx {
        self.keyed = keyed.to_vec();
        self
    }

    /// Every seat keyed.
    pub fn fully_keyed(mut self) -> Fx {
        self.keyed = (0..self.owners.len() as u8).collect();
        self
    }

    /// Its plates name no wallet.
    pub fn untied(mut self) -> Fx {
        self.untied = true;
        self
    }

    /// Without the Fingerprints TLV.
    pub fn no_fingerprints(mut self) -> Fx {
        self.fingerprints = false;
        self
    }

    /// With an epoch axis.
    pub fn axis(mut self, axis: EpochAxis) -> Fx {
        self.axis = axis;
        self
    }

    /// On a network.
    pub fn network(mut self, network: Network) -> Fx {
        self.network = network;
        self
    }

    fn seat_case(&self) -> SeatCase {
        let mut c = SeatCase::new(&self.template, self.owners.clone(), SeatVerb::Verify);
        c.fingerprints = self.fingerprints;
        c.keyed = self.keyed.clone();
        c.letters = self.letters.clone();
        c.network = self.network;
        c.shared_path = self.shared_path;
        c
    }

    /// The card's payload (P⁺'s form) and seat letters.
    pub fn descriptor(&self) -> (md_codec::Descriptor, Vec<u8>) {
        let sc = self.seat_case().card().expect("fixture card");
        let mut d = sc.descriptor;
        if let Some(r) = &self.rounds {
            d = mr_codec::card::with_convention_paths(&d, Some(r), self.network)
                .expect("round paths");
        }
        (d, sc.letters)
    }

    /// The header.
    pub fn header(&self, d: &md_codec::Descriptor, letters: &[u8]) -> Header {
        let units = mr_codec::walk::unit_walk(d).expect("walk").units.len() as u8;
        let (table, slots) = match self.preset {
            Some(p) => (SlotTable::Preset(p.id()), {
                let u = mr_codec::walk::unit_walk(d).expect("walk").units;
                p.slots(&u) as u8
            }),
            None if self.rows.is_empty() => (SlotTable::Preset(Preset::None.id()), 1),
            None => {
                let rs: Vec<Row> = self
                    .rows
                    .iter()
                    .map(|r| r.parse().unwrap_or_else(|e| panic!("{r}: {e}")))
                    .collect();
                let s = rs.len() as u8 + 1;
                (SlotTable::Rows(rs), s)
            }
        };
        Header {
            axis: self.axis,
            horizon: self.horizon,
            units,
            slots,
            table,
            own_wallet: self.own_wallet.clone(),
            seat_map: SeatMap::from_letters(letters.to_vec()),
            bundle: self.bundle.clone(),
            path_convention: !self.shared_path,
            rounds: self.rounds.clone(),
            more_shapes: Vec::new(),
            room: 0,
            link: None,
            shape0_mapping: None,
        }
    }

    /// The card's strings (one, or a chunk set).
    pub fn strings(&self) -> Vec<String> {
        let (d, letters) = self.descriptor();
        let h = self.header(&d, &letters);
        mr_codec::chunked::encode_card_strings(&h, &d, self.network).expect("fixture encodes")
    }

    /// The decoded card.
    pub fn card(&self) -> mr_codec::card::Card {
        mr_codec::chunked::decode_strings(&self.strings(), self.network).expect("decodes")
    }

    /// Seat `i`'s origin path.
    pub fn path(&self, i: u8) -> DerivationPath {
        let (d, _) = self.descriptor();
        mr_codec::card::resolved_paths(&d)
            .expect("paths")
            .iter()
            .map(mr_codec::hot::derivation_path)
            .nth(usize::from(i))
            .expect("seat")
    }

    /// The wallet the card and its owners' keys make: its tie.
    pub fn tie(&self) -> [u8; 4] {
        self.tie_with(&[])
    }

    /// [`Fx::tie`] with other keys at the seats `over`.
    pub fn tie_with(&self, over: &[(u8, Xpub)]) -> [u8; 4] {
        let (d, _) = self.descriptor();
        let seats: Vec<u8> = (0..d.n).collect();
        let key = |i: u8| {
            let own = || self.xpub(i);
            Some(
                over.iter()
                    .find(|(j, _)| *j == i)
                    .map_or_else(own, |(_, x)| *x),
            )
        };
        mr_codec::ties::shape_tie(&d, &seats, &key)
            .expect("tie")
            .known()
            .expect("every key")
    }

    /// Seat `i`'s owner's xpub at the seat's path.
    pub fn xpub(&self, i: u8) -> Xpub {
        self.owners[usize::from(i)]
            .seed()
            .expect("seed")
            .xpub_at(&self.path(i), self.network)
            .expect("xpub")
    }

    /// Seat `i`'s mk1 plate (its owner's key, fingerprint and the card's
    /// tie), as one `--keys` value (its strings joined by a space).
    pub fn plate(&self, i: u8) -> String {
        self.plate_of(i, &self.owners[usize::from(i)].clone(), true, None)
    }

    /// Seat `i`'s owner's untied plate.
    pub fn untied_plate(&self, i: u8, fingerprint: bool) -> String {
        self.untied_plate_of(i, &self.owners[usize::from(i)], fingerprint)
    }

    /// `owner`'s untied plate at seat `i`'s path.
    pub fn untied_plate_of(&self, i: u8, owner: &SeedSpec, fingerprint: bool) -> String {
        let seed = owner.seed().expect("seed");
        let path = self.path(i);
        let xpub = seed.xpub_at(&path, self.network).expect("xpub");
        let fp = fingerprint.then(|| seed.master_fingerprint());
        let kc = mk_codec::KeyCard::new(Vec::new(), fp, path, xpub);
        mk_codec::encode(&kc).expect("mk1").join(" ")
    }

    /// `owner`'s mk1 plate at seat `i`'s path, naming `tie` (`None`: the
    /// wallet of the card and its owners' keys).
    pub fn plate_of(
        &self,
        i: u8,
        owner: &SeedSpec,
        fingerprint: bool,
        tie: Option<[u8; 4]>,
    ) -> String {
        let seed = owner.seed().expect("seed");
        let path = self.path(i);
        let xpub = seed.xpub_at(&path, self.network).expect("xpub");
        let fp = fingerprint.then(|| seed.master_fingerprint());
        let ties = match tie {
            None if self.untied => Vec::new(),
            tie => vec![tie.unwrap_or_else(|| self.tie())],
        };
        let kc = mk_codec::KeyCard::new(ties, fp, path, xpub);
        mk_codec::encode(&kc).expect("mk1").join(" ")
    }

    /// Seat `i`'s kit-note `--seat-check` value without the set id,
    /// `@i=sc:…` (its owner's key; errata E57: every unkeyed seat a plate
    /// alone fills needs one in `member` and `address`).
    pub fn seat_check(&self, i: u8) -> String {
        format!("@{i}={}", self.sc(i))
    }

    /// Seat `i`'s device record `[fp/path]xpub`.
    pub fn record(&self, i: u8) -> String {
        let seed = self.owners[usize::from(i)].seed().expect("seed");
        let path = self.path(i);
        let xpub = seed.xpub_at(&path, self.network).expect("xpub");
        format!(
            "[{}/{}]{xpub}",
            seed.master_fingerprint(),
            path.to_string().trim_start_matches("m/")
        )
    }

    /// Seat `i`'s owner's seed as an ms1 plate.
    pub fn ms1(&self, i: u8) -> String {
        ms1_of(&self.owners[usize::from(i)])
    }
}

/// The ms1 `0x00` plate of a test seed (`<letter>/<tag>` specs only).
pub fn ms1_of(spec: &SeedSpec) -> String {
    // An ms1 plate carries no passphrase: a `#<passphrase>` spec's plate is
    // its words' (the seed given without its passphrase).
    let bare = spec.0.split_once('#').map_or(spec.0.as_str(), |(b, _)| b);
    let (l, tag) = bare.split_once('/').expect("spec");
    let letter = l.as_bytes()[0] - b'A';
    assert!(!tag.contains('/'), "ms1_of takes a parent spec");
    ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Entr(test_entropy(letter, tag, 32)),
    )
    .expect("ms1")
}

/// The number of distinct `@i` in a template.
pub fn seats_of(template: &str) -> u8 {
    let mut seen = std::collections::BTreeSet::new();
    let b = template.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'@' {
            let mut j = i + 1;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            seen.insert(template[i + 1..j].to_owned());
            i = j;
        } else {
            i += 1;
        }
    }
    seen.len() as u8
}

/// Spec §7 `member` (journeys r7 R7-2): seat `i`'s seat check under the set
/// id `set_id` (16 hex digits), `keys` every seat's key in stored order,
/// computed here from the spec's bytes, apart from mr-codec: the key half
/// SHA-256("mr1/sc-key" ‖ set id ‖ i ‖ cc_i ‖ key_i), the wallet half
/// SHA-256("mr1/sc-wallet" ‖ set id ‖ i ‖ n ‖ cc_0 ‖ key_0 ‖ … ), 8 bytes
/// each, in eight groups of four.
pub fn sc_at(set_id: &str, i: u8, keys: &[Xpub]) -> String {
    use bitcoin::hashes::{Hash, sha256};
    let id: Vec<u8> = (0..8)
        .map(|k| u8::from_str_radix(&set_id[2 * k..2 * k + 2], 16).expect("set id"))
        .collect();
    let entry = |x: &Xpub| {
        let mut v = x.chain_code.to_bytes().to_vec();
        v.extend(x.public_key.serialize());
        v
    };
    let mut k = b"mr1/sc-key".to_vec();
    k.extend(&id);
    k.push(i);
    k.extend(entry(&keys[usize::from(i)]));
    let mut w = b"mr1/sc-wallet".to_vec();
    w.extend(&id);
    w.push(i);
    w.push(keys.len() as u8);
    for x in keys {
        w.extend(entry(x));
    }
    let hk = sha256::Hash::hash(&k).to_byte_array();
    let hw = sha256::Hash::hash(&w).to_byte_array();
    let hex = format!(
        "{}{}",
        bitcoin::hex::DisplayHex::to_lower_hex_string(&hk[..8]),
        bitcoin::hex::DisplayHex::to_lower_hex_string(&hw[..8])
    );
    let groups: Vec<&str> = (0..8).map(|g| &hex[4 * g..4 * g + 4]).collect();
    format!("sc:{}", groups.join("-"))
}

/// The set id of a testnet card given as its strings.
pub fn card_set_id<S: AsRef<str>>(strings: &[S]) -> String {
    let v: Vec<String> = strings.iter().map(|x| x.as_ref().to_owned()).collect();
    mr_codec::chunked::decode_strings(&v, Network::Testnet)
        .expect("card")
        .set_id()
        .to_hex()
}

/// A record's `[fp/path]xpub` xpub.
pub fn record_xpub(rec: &str) -> Xpub {
    rec.split(']')
        .nth(1)
        .expect("record")
        .parse()
        .expect("xpub")
}

impl Fx {
    /// Every seat's owner's xpub, in stored order.
    pub fn xpubs(&self) -> Vec<Xpub> {
        (0..self.owners.len() as u8).map(|i| self.xpub(i)).collect()
    }

    /// Seat `i`'s seat check over the owners' keys ([`sc_at`]).
    pub fn sc(&self, i: u8) -> String {
        sc_at(&self.card().set_id().to_hex(), i, &self.xpubs())
    }

    /// Seat `i`'s seat check over the owners' keys with the seats of `over`
    /// given other keys ([`sc_at`]).
    pub fn sc_with(&self, i: u8, over: &[(u8, Xpub)]) -> String {
        let mut keys = self.xpubs();
        for (j, x) in over {
            keys[usize::from(*j)] = *x;
        }
        sc_at(&self.card().set_id().to_hex(), i, &keys)
    }
}

/// A test seed of `letter` other than the default owner's (tag `tag`).
pub fn other(letter: u8, tag: &str) -> SeedSpec {
    SeedSpec::tag(letter, tag)
}

/// `--seeds` of ms1 plates, comma-joined.
pub fn seeds_arg(specs: &[&SeedSpec]) -> String {
    specs
        .iter()
        .map(|s| ms1_of(s))
        .collect::<Vec<_>>()
        .join(",")
}

/// A file under the test target's scratch directory.
///
/// The write is atomic: the contents go to a name unique to this process and
/// call, then `rename` puts them at `name`. A parallel test (a thread of this
/// process or another test binary) that writes the same `name` therefore never
/// truncates a file `mr` is reading in another; a reader sees one writer's
/// whole contents or the other's, never an empty or partial file.
pub fn scratch(name: &str, contents: &str) -> String {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let p = dir.join(name);
    let tmp = dir.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    std::fs::write(&tmp, contents).expect("write scratch file");
    std::fs::rename(&tmp, &p).expect("rename scratch file into place");
    p.to_string_lossy().into_owned()
}

/// A scratch file removed when it drops, a panic's unwinding included, so a
/// failing test leaves no seeds file in `CARGO_TARGET_TMPDIR`
/// (secret row bsff-fixture-seeds).
pub struct ScratchFile {
    path: String,
}

impl ScratchFile {
    /// Writes `contents` as [`scratch`] does and guards the file.
    pub fn new(name: &str, contents: &str) -> ScratchFile {
        ScratchFile {
            path: scratch(name, contents),
        }
    }

    /// The file's path.
    pub fn path(&self) -> &str {
        &self.path
    }
}

impl Drop for ScratchFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// `["--network", "testnet"]`.
pub fn testnet() -> Vec<String> {
    vec!["--network".into(), "testnet".into()]
}

/// Builds an argument list: the verb, the card's strings, then `rest`.
pub fn args(verb: &str, card: &[String], rest: &[&str]) -> Vec<String> {
    let mut a = vec![verb.to_owned()];
    a.extend(card.iter().cloned());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    a
}

/// A committed corpus vector.
pub fn vector(name: &str) -> serde_json::Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mr-codec/tests/vectors")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(&p).expect("vector")).expect("json")
}

/// `address`'s line for a one-shape card's member (plan D9 (c)): `address
/// (<kind>, index <i>, shape 0 (id <x>)): <addr>`, `x` the card's display id.
pub fn address_line(card: &mr_codec::card::Card, kind: &str, index: u32, addr: &str) -> String {
    let label = card.shape(0).expect("shape 0").label();
    format!("address ({kind}, index {index}, {label}): {addr}")
}

/// Asserts that stdout holds `address`'s line of a one-shape card's member
/// (plan D9 (c)) whose address starts with `addr` (any, when empty).
#[track_caller]
pub fn has_address(o: &Output, kind: &str, index: u32, addr: &str) {
    let head = format!("address ({kind}, index {index}, shape 0 (id ");
    let text = out(o);
    assert!(
        text.lines().any(|l| l
            .strip_prefix(&head)
            .and_then(|r| r.split_once(")): "))
            .is_some_and(|(id, a)| id.len() == 8 && a.starts_with(addr))),
        "missing {head}…): {addr} in:\n{}",
        all(o)
    );
}
