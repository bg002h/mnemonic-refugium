//! Two parent fingerprints of one key, on random cards (errata E157, *Two
//! sources*): whatever the card and the given keys state as a key's parent,
//! the addresses, the exit status and the seat ties are the same, each printed
//! xpub carries the parent the erratum picks, and the warning is printed
//! exactly where two known parents differ and no seed or hot child gives the
//! signer's own (in `upgrade`, where a seed only checks a key, also beside
//! one).
//!
//! Each card is an md1 card upgraded by `mr`. A run is compared, line for
//! line, with the same run on the same card with every given key stating the
//! signer's own parent, and that one with the run on the card whose parents
//! are all the signer's own. The keys come from ms-cli and the md1 cards and
//! addresses from md-cli (`MR_TEST_MS_BIN`, `MR_TEST_MD_BIN`), so `mr` is not
//! the oracle for a key or an address; a tool that is not there is replaced in
//! process (mr-codec's derivation, md-codec). The seeds are published BIP-39
//! test entropies; testnet only.
//!
//! `MR_PARENTS_CASES` sets the number of cards and `MR_PARENTS_SEED` the
//! generator's start value, printed on every run.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Output};

use bitcoin::bip32::{DerivationPath, Xpub};
use mr_codec::Network;
use mr_codec::header::ChildLength;
use mr_codec::seeds::{Seed, SeedLanguage};

use crate::fj1_common as c;
use crate::m11_common::{all, err, out};

const START: u64 = 0x0157_2026_1231_0001;
const CARDS: usize = 24;
const THREADS: usize = 4;
/// The runs of the four reading verbs on each card.
const ROUNDS: usize = 2;
const PATH: &str = "m/48'/1'/0'/2'";

/// Published BIP-39 test entropies, 24 words, each of another seed letter.
const ENTROPY: [&str; 6] = [
    "0000000000000000000000000000000000000000000000000000000000000000",
    "68a79eaca2324873eacc50cb9c6eca8cc68ea5d936f98787c60c7ebc74e6ce7c",
    "7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f",
    "8080808080808080808080808080808080808080808080808080808080808080",
    "9f6a2878b2520799a44ef18bc7df394e7061a224d2c33cd015b157d746869863",
    "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
];

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// 0 … n - 1.
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// What a source states as a key's parent fingerprint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum P {
    Own,
    Unknown,
    Cafe,
    Beef,
}

const PARENTS: [P; 4] = [P::Own, P::Unknown, P::Cafe, P::Beef];

fn any_parent(r: &mut Rng) -> P {
    PARENTS[r.below(4)]
}

/// How a seat's key is given to a run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Form {
    /// Not at all: the card holds the key.
    Nothing,
    Plate(P),
    Record(P),
    /// Its seed (at the hot seat, the hot child's words).
    Seed,
    PlateAndSeed(P),
    /// The seed of the hot child's parent.
    ParentSeed,
    PlateAndParentSeed(P),
}

impl Form {
    fn given(self) -> Option<P> {
        match self {
            Form::Plate(p)
            | Form::Record(p)
            | Form::PlateAndSeed(p)
            | Form::PlateAndParentSeed(p) => Some(p),
            Form::Nothing | Form::Seed | Form::ParentSeed => None,
        }
    }
    /// A seed or hot child derives the seat's key.
    fn derives(self) -> bool {
        matches!(
            self,
            Form::Seed | Form::PlateAndSeed(_) | Form::ParentSeed | Form::PlateAndParentSeed(_)
        )
    }
    /// The same form, every source stating the signer's own parent.
    fn all_own(self) -> Form {
        match self {
            Form::Plate(_) => Form::Plate(P::Own),
            Form::Record(_) => Form::Record(P::Own),
            Form::PlateAndSeed(_) => Form::PlateAndSeed(P::Own),
            Form::PlateAndParentSeed(_) => Form::PlateAndParentSeed(P::Own),
            f => f,
        }
    }
}

/// The parent a source states: its own, or the given key's where it states
/// none (`upgrade`'s `mk encode` line, and every other printed xpub of a
/// given key when the given one is unknown).
fn known_first(first: P, second: P) -> P {
    if first == P::Unknown { second } else { first }
}

/// Two known parents that differ.
fn differ(a: P, b: P) -> bool {
    a != P::Unknown && b != P::Unknown && a != b
}

struct Seat {
    seed: Seed,
    fp: String,
    /// The xpub at [`PATH`], with the signer's own parent.
    xpub: Xpub,
}

impl Seat {
    fn parent(&self, p: P) -> [u8; 4] {
        match p {
            P::Own => self.xpub.parent_fingerprint.to_bytes(),
            P::Unknown => [0; 4],
            P::Cafe => [0xca, 0xfe, 0xca, 0xfe],
            P::Beef => [0xbe, 0xef, 0xbe, 0xef],
        }
    }
    fn hex(&self, p: P) -> String {
        bitcoin::bip32::Fingerprint::from(self.parent(p)).to_string()
    }
    fn xpub_text(&self, p: P) -> String {
        let mut x = self.xpub;
        x.parent_fingerprint = self.parent(p).into();
        x.to_string()
    }
    fn record(&self, p: P) -> String {
        format!("[{}/{}]{}", self.fp, &PATH[2..], self.xpub_text(p))
    }
    fn plate(&self, p: P) -> String {
        c::plate_of(&format!(
            "mk encode --xpub {} --origin-fingerprint {} --origin-path \"{PATH}\" --untied",
            self.xpub_text(p),
            self.fp
        ))
    }
    fn letter(&self) -> char {
        (b'A' + self.seed.letter()) as char
    }
    fn words(&self) -> String {
        self.seed.words_text().to_string()
    }
}

struct Tools {
    md: Option<PathBuf>,
    ms: Option<PathBuf>,
}

fn tool(bin: &PathBuf, args: &[String]) -> String {
    let o = Command::new(bin).args(args).output().expect("run the tool");
    assert!(o.status.success(), "{args:?}: {}", all(&o));
    out(&o)
}

impl Tools {
    fn find() -> Tools {
        let bin = |var, name: &str, package| {
            crate::jf8_pr64::tool_bin(var, &format!("/scratch/cache/ci-tools/bin/{name}"), package)
        };
        Tools {
            md: bin("MR_TEST_MD_BIN", "md", "md-cli"),
            ms: bin("MR_TEST_MS_BIN", "ms", "ms-cli"),
        }
    }

    fn seat(&self, seed: Seed) -> Seat {
        let path: DerivationPath = PATH.parse().expect("a path");
        let (fp, xpub) = match &self.ms {
            None => (
                seed.master_fingerprint().to_string(),
                seed.xpub_at(&path, Network::Testnet).expect("xpub"),
            ),
            Some(ms) => {
                let mut a = c::s(&["derive", "--phrase"]);
                a.push(seed.words_text().to_string());
                a.extend(c::s(&[
                    "--origin-path",
                    "bip48-p2wsh",
                    "--network",
                    "testnet",
                    "--allow-argv-secret",
                    "--json",
                ]));
                let v: serde_json::Value = serde_json::from_str(&tool(ms, &a)).expect("JSON");
                assert_eq!(v["account_path"], PATH);
                (
                    v["master_fingerprint"].as_str().expect("fp").to_owned(),
                    v["account_xpub"]
                        .as_str()
                        .expect("xpub")
                        .parse()
                        .expect("xpub"),
                )
            }
        };
        Seat { seed, fp, xpub }
    }

    /// The md1 card of `seats`, seat i stating parent `parents[i]`.
    fn md1(&self, template: &str, seats: &[Seat], parents: &[P]) -> Vec<String> {
        if let Some(md) = &self.md {
            let mut a = c::s(&["encode", template, "--network", "testnet", "--path", PATH]);
            for (i, (s, p)) in seats.iter().zip(parents).enumerate() {
                a.extend(["--key".into(), format!("@{i}={}", s.xpub_text(*p))]);
                a.extend(["--fingerprint".into(), format!("@{i}={}", s.fp)]);
            }
            return tool(md, &a).split_whitespace().map(str::to_owned).collect();
        }
        let n = u8::try_from(seats.len()).expect("few seats");
        let h = |value| md_codec::PathComponent {
            hardened: true,
            value,
        };
        let mut d = mr_codec::corpus_m6::with_decl(
            &mr_codec::corpus_m6::raw_keyless(&template.replace("/<0;1>/*", "")),
            md_codec::PathDecl {
                n,
                paths: md_codec::PathDeclPaths::Shared(md_codec::OriginPath {
                    components: vec![h(48), h(1), h(0), h(2)],
                }),
            },
        );
        d.tlv.fingerprints = Some(
            (0..n)
                .zip(seats)
                .map(|(i, s)| (i, s.seed.master_fingerprint().to_bytes()))
                .collect(),
        );
        d.tlv.pubkeys = Some(
            (0..n)
                .zip(seats.iter().zip(parents))
                .map(|(i, (s, p))| {
                    let x = s.xpub_text(*p).parse().expect("an xpub");
                    (i, md_codec::AccountKey::from_xpub(&x))
                })
                .collect(),
        );
        mr_codec::card::md1_card(&d).expect("md1 card").strings
    }

    /// The md1 wallet's receive address at `index`.
    fn address(&self, md1: &[String], index: u32) -> String {
        if let Some(md) = &self.md {
            let mut a = c::s(&["address"]);
            a.extend_from_slice(md1);
            a.extend(c::s(&["--network", "testnet", "--index"]));
            a.push(index.to_string());
            return tool(md, &a).trim().to_owned();
        }
        let strings: Vec<&str> = md1.iter().map(String::as_str).collect();
        let d = md_codec::chunk::reassemble(&strings).expect("md1");
        md_codec::to_miniscript::to_miniscript_descriptor_with_network(
            &d,
            0,
            bitcoin::Network::Testnet,
        )
        .expect("descriptor")
        .derive_at_index(index)
        .expect("derive")
        .address(bitcoin::Network::Testnet)
        .expect("address")
        .to_string()
    }
}

/// What the runs saw, so that a generator that stops reaching a case fails.
type Seen = BTreeMap<String, usize>;

fn count(seen: &mut Seen, what: impl Into<String>) {
    *seen.entry(what.into()).or_default() += 1;
}

struct Card {
    /// "start value …, card …", for a failure.
    name: String,
    template: String,
    seats: Vec<Seat>,
    /// The hot seat, the seed of its child's parent and the child's index.
    hot: Option<(usize, Seed, u32)>,
    roles: Vec<String>,
}

/// One run's output without what the parents may change: the parents inside
/// the xpubs, the descriptor checksums and the lines about parents. `ids` is
/// given to compare two cards: their strings, ids, digests and seat checks go
/// too, all of them of the card's bytes, parents included.
fn normal(card: &Card, text: &str, ids: Option<&[String; 3]>) -> String {
    let mut t = text.to_owned();
    for (i, s) in card.seats.iter().enumerate() {
        for p in PARENTS {
            t = t.replace(&s.xpub_text(p), &format!("XPUB{i}"));
        }
    }
    if let Some(ids) = ids {
        t = t
            .replace(&ids[0], "SET-ID")
            .replace(&ids[1], "DIGEST")
            .replace(&ids[2], "SHAPE-ID")
            // "[card <8 hex>]" beside a member of a kit.
            .replace(&format!("[card {}]", &ids[1][..8]), "[card]");
        let mut parts = t.split("sc:");
        let mut out = parts.next().unwrap_or_default().to_owned();
        for p in parts {
            let n = p
                .bytes()
                .take_while(|b| b.is_ascii_hexdigit() || *b == b'-')
                .count();
            out.push_str("sc:SEAT-CHECK");
            out.push_str(&p[n..]);
        }
        // The mr1 and md1 strings inside a printed command.
        t = out
            .split('\n')
            .map(|l| {
                l.split(' ')
                    .map(
                        |w| match w.len() > 20 && (w.starts_with("mr1") || w.starts_with("md1")) {
                            true => "CARD-STRING",
                            false => w,
                        },
                    )
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    t.lines()
        .filter(|l| {
            !((l.starts_with("  mr1") || l.starts_with("  md1")) && !l.trim().contains(' '))
        })
        .filter(|l| !l.contains("states the parent fingerprint"))
        .filter(|l| !l.starts_with("no parent fingerprint is known for "))
        .map(|l| {
            // A descriptor's checksum is 8 characters after `#`.
            let mut parts = l.split('#');
            let mut line = parts.next().unwrap_or_default().to_owned();
            for p in parts {
                let sum = p.len() >= 8 && p.bytes().take(8).all(|b| b.is_ascii_alphanumeric());
                line.push('#');
                line.push_str(if sum { &p[8..] } else { p });
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The two normalised outputs are the same, else the first line that differs.
fn same(got: &str, base: &str, what: &str) {
    if got != base {
        let first = got.lines().zip(base.lines()).find(|(a, b)| a != b);
        panic!("{what}: first difference {first:?}\n{got}");
    }
}

/// Every xpub of seat `i` in `text`, and its entry in every md1 card there,
/// states the parent `want[i]`; with `must`, each seat's xpub is there.
fn printed(card: &Card, text: &str, want: &[P], must: bool, what: &str) {
    for (i, (s, want)) in card.seats.iter().zip(want).enumerate() {
        let w = s.xpub_text(*want);
        for p in PARENTS {
            let x = s.xpub_text(p);
            assert!(
                x == w || !text.contains(&x),
                "{what}: seat @{i} prints parent {p:?}, not {want:?}\n{text}"
            );
        }
        assert!(!must || text.contains(&w), "{what}: seat @{i}\n{text}");
    }
}

/// The md1 cards printed in `text`, each a block of indented strings, state
/// the parent `want[i]` for seat i: how many there were.
fn printed_md1(card: &Card, text: &str, want: &[P], what: &str) -> usize {
    let mut blocks: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.lines() {
        match line
            .strip_prefix("  md1")
            .filter(|rest| !rest.contains(' '))
        {
            Some(_) => blocks.last_mut().expect("a block").push(line.trim()),
            None => blocks.push(Vec::new()),
        }
    }
    blocks.retain(|b| !b.is_empty());
    for block in &blocks {
        let d = md_codec::chunk::reassemble(block).expect("a printed md1 card");
        for (_, key) in d.tlv.pubkeys.iter().flatten() {
            let i = card
                .seats
                .iter()
                .position(|s| s.xpub.public_key.serialize() == key.key[32..])
                .expect("a seat's key");
            assert_eq!(
                key.parent_fingerprint,
                card.seats[i].parent(want[i]),
                "{what}: seat @{i} in a printed md1 card"
            );
        }
    }
    blocks.len()
}

/// The lines about two parents, in the order of their text.
fn warnings(o: &Output) -> Vec<String> {
    let mut v: Vec<String> = all(o)
        .lines()
        .filter(|l| l.contains("states the parent fingerprint"))
        .map(str::to_owned)
        .collect();
    v.sort();
    v
}

/// The warning of errata E157, *Two sources*.
fn warning(seat: usize, from: &str, a: &str, rest: &str, b: &str, md1: bool) -> String {
    let (used, then) = if md1 {
        (
            "the md1 card",
            "; if the signer shows the other one, make the md1 card again with the signer's own xpub before you engrave",
        )
    } else {
        (from, "")
    };
    format!(
        "warning: seat @{seat}: {from} states the parent fingerprint {a}, {rest} states {b}: the key and the addresses are the same, but only one of the two xpub texts is the signer's own: compare them with the signer; {used}'s is used{then}"
    )
}

/// An `mr` run: `args`, then one `--keys` value for each of `keys`, the
/// seeds typed at their prompt ahead of `stdin`.
fn mr(mut args: Vec<String>, keys: &[String], seeds: &[String], stdin: &str) -> Output {
    if !keys.is_empty() {
        args.push("--keys".into());
        args.extend_from_slice(keys);
    }
    if !seeds.is_empty() {
        args.push("--seeds".into());
        args.extend_from_slice(seeds);
    }
    crate::m13a_common::run_with_stdin(&args, stdin)
}

struct Upgraded {
    md1: Vec<String>,
    card: Vec<String>,
    /// Set id and card digest.
    ids: [String; 3],
    output: Output,
}

impl Card {
    /// A card drawn from `r`.
    fn draw(tools: &Tools, r: &mut Rng, name: String) -> Card {
        let mut pool: Vec<Seed> = ENTROPY
            .iter()
            .map(|h| {
                let bytes: Vec<u8> = (0..h.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&h[i..i + 2], 16).expect("hex"))
                    .collect();
                Seed::from_entropy(SeedLanguage::English, &bytes, "").expect("seed")
            })
            .collect();
        r.shuffle(&mut pool);
        let n = 2 + r.below(3);
        // A hot key is alone in its branch: a hot card's first seat, with a
        // recovery branch of the others. A cold card is a plain quorum, or
        // at random has a recovery branch for its last seat.
        let is_hot = r.below(3) == 0;
        let branched = !is_hot && r.below(3) == 0;
        let keys = |from: usize, to: usize| {
            (from..to)
                .map(|i| format!("@{i}/<0;1>/*"))
                .collect::<Vec<_>>()
                .join(",")
        };
        let (template, heirs_from) = if is_hot {
            let k = 1 + r.below(n - 1);
            let recovery = format!("multi({k},{})", keys(1, n));
            (
                format!("wsh(or_d(pk(@0/<0;1>/*),and_v(v:{recovery},after(1260000))))"),
                1,
            )
        } else if branched {
            let k = 1 + r.below(n - 1);
            let quorum = format!("multi({k},{})", keys(0, n - 1));
            let recovery = format!("pkh(@{}/<0;1>/*)", n - 1);
            (
                format!("wsh(or_d({quorum},and_v(v:{recovery},after(1260000))))"),
                n - 1,
            )
        } else {
            let k = 1 + r.below(n);
            let multi = ["multi", "sortedmulti"][r.below(2)];
            (format!("wsh({multi}({k},{}))", keys(0, n)), n)
        };
        let mut owners: Vec<Seed> = pool.drain(..n).collect();
        let mut letters: Vec<char> = owners.iter().map(|s| (b'A' + s.letter()) as char).collect();
        let hot = is_hot.then(|| {
            let seat = 0;
            // The seat's person holds the parent; the key is its child's.
            let parent = owners.remove(seat);
            let taken: Vec<u8> = owners
                .iter()
                .map(Seed::letter)
                .chain([parent.letter()])
                .collect();
            let index = (0..)
                .find(|&i| {
                    let child = parent.bip85_child(ChildLength::Words24, i).expect("child");
                    !taken.contains(&child.letter())
                })
                .expect("a free letter");
            let child = parent
                .bip85_child(ChildLength::Words24, index)
                .expect("child");
            owners.insert(seat, child);
            letters[seat] = (b'A' + parent.letter()) as char;
            (seat, parent, index)
        });
        let roles = letters
            .iter()
            .zip(["alice", "bob", "carol", "dan"])
            .enumerate()
            .map(|(i, (l, who))| {
                let role = match i {
                    0 => "creator",
                    i if i >= heirs_from => "heir",
                    _ => "cosigner",
                };
                format!("{who}={role}:{l}")
            })
            .collect();
        Card {
            name,
            template,
            seats: owners.into_iter().map(|s| tools.seat(s)).collect(),
            hot,
            roles,
        }
    }

    fn is_hot(&self, i: usize) -> bool {
        self.hot.as_ref().is_some_and(|h| h.0 == i)
    }

    /// `upgrade` of the md1 card stating `parents`, each seat's key given as
    /// `forms` say.
    fn upgrade(&self, tools: &Tools, parents: &[P], forms: &[Form]) -> Upgraded {
        let md1 = tools.md1(&self.template, &self.seats, parents);
        let mut a = c::s(&["upgrade"]);
        a.extend_from_slice(&md1);
        a.extend(c::s(&[
            "--network",
            "testnet",
            "--preset",
            "none",
            "--no-other-cards-on-these-paths",
        ]));
        a.extend(crate::root_fixtures::tip_args("testnet"));
        if self.template.contains("after(") {
            a.extend(c::s(&["--delta-blocks", "65536"]));
        }
        let map: Vec<String> = self.seats.iter().map(|s| s.letter().to_string()).collect();
        a.extend(["--seat-map".into(), map.join(",")]);
        for role in &self.roles {
            a.extend(["--role".into(), role.clone()]);
        }
        let cold: Vec<usize> = (0..self.seats.len()).filter(|&i| !self.is_hot(i)).collect();
        if cold.len() >= 2 {
            for i in &cold {
                a.extend(["--accept-typed-letter".into(), format!("@{i}")]);
            }
        }
        let (mut keys, mut seeds) = (Vec::new(), Vec::new());
        if let Some((seat, parent, _)) = &self.hot {
            let l = (b'A' + parent.letter()) as char;
            a.extend([
                "--hot".into(),
                format!("@{seat}"),
                "--hot-child".into(),
                format!("{l}:24"),
                "--first-hot-child".into(),
                l.to_string(),
            ]);
            seeds.push(parent.words_text().to_string());
        }
        for (i, (s, f)) in self.seats.iter().zip(forms).enumerate() {
            match *f {
                Form::Plate(p) => keys.push(format!("@{i}={}", s.plate(p))),
                Form::Record(p) => keys.push(format!("@{i}={}", s.record(p))),
                Form::Nothing => {}
                Form::Seed => seeds.push(s.words()),
                Form::PlateAndSeed(p) => {
                    keys.push(format!("@{i}={}", s.plate(p)));
                    seeds.push(s.words());
                }
                other => panic!("{other:?} at upgrade"),
            }
        }
        let output = mr(a, &keys, &seeds, c::DEVICE);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}: upgrade {parents:?} {forms:?}\n{}",
            self.name,
            all(&output)
        );
        let card = crate::m13a_common::card_strings(&output);
        let mut a = c::s(&["verify"]);
        a.extend_from_slice(&card);
        a.extend(c::s(&["--network", "testnet"]));
        let v = mr(a, &[], &[], "");
        let id = |prefix: &str| {
            out(&v)
                .lines()
                .find_map(|l| l.strip_prefix(prefix))
                .unwrap_or_else(|| panic!("no {prefix}: {}", all(&v)))
                .to_owned()
        };
        let listing = out(&output);
        let at = listing.find("shape 0, id ").expect("the refuge's shape id") + 12;
        let ids = [
            id("set id: "),
            id("card digest: "),
            listing[at..at + 8].to_owned(),
        ];
        Upgraded {
            md1,
            card,
            ids,
            output,
        }
    }

    /// The `upgrade` with drawn parents against the same with every parent
    /// the signer's own.
    fn check_upgrade(
        &self,
        tools: &Tools,
        r: &mut Rng,
        seen: &mut Seen,
    ) -> (Vec<P>, Upgraded, Upgraded) {
        let n = self.seats.len();
        let parents: Vec<P> = (0..n).map(|_| any_parent(r)).collect();
        let forms: Vec<Form> = (0..n)
            .map(|i| match r.below(5) {
                _ if self.is_hot(i) => Form::Nothing,
                0 => Form::Nothing,
                1 => Form::Plate(any_parent(r)),
                2 => Form::Record(any_parent(r)),
                3 => Form::Seed,
                _ => Form::PlateAndSeed(any_parent(r)),
            })
            .collect();
        let own: Vec<Form> = forms.iter().map(|f| f.all_own()).collect();
        let base = self.upgrade(tools, &vec![P::Own; n], &own);
        let same_md1 = self.upgrade(tools, &parents, &own);
        let got = self.upgrade(tools, &parents, &forms);
        let what = format!("{}: upgrade {parents:?} {forms:?}", self.name);
        assert_eq!(got.card, same_md1.card, "{what}: one md1, one card");
        let mut want = Vec::new();
        let mut shown = Vec::new();
        let mut number = 0;
        for (i, s) in self.seats.iter().enumerate() {
            let given = if self.is_hot(i) {
                Some((P::Own, "the hot child's key".to_owned()))
            } else {
                forms[i].given().map(|g| {
                    number += 1;
                    let kind = match forms[i] {
                        Form::Record(_) => "record",
                        _ => "plate",
                    };
                    (g, format!("{kind} {number}"))
                })
            };
            let m = parents[i];
            shown.push(known_first(m, given.as_ref().map_or(P::Unknown, |g| g.0)));
            if let Some((g, from)) = given {
                if differ(m, g) {
                    want.push(warning(
                        i,
                        "the md1 card",
                        &s.hex(m),
                        &from,
                        &s.hex(g),
                        true,
                    ));
                    count(seen, format!("upgrade warns, hot {}", self.is_hot(i)));
                    // A seed beside a card-held key only checks it here.
                    if matches!(forms[i], Form::PlateAndSeed(_)) {
                        count(seen, "upgrade warns beside a seed");
                    }
                }
            }
        }
        want.sort();
        assert_eq!(warnings(&got.output), want, "{what}\n{}", all(&got.output));
        // The card states the md1's; its `mk encode` lines that, or the
        // given key's where the md1 states none.
        let strings: Vec<&str> = got.card.iter().map(String::as_str).collect();
        let minted = mr_codec::chunked::decode_strings(&strings, Network::Testnet)
            .expect("the card decodes");
        let keys = minted.descriptor().tlv.pubkeys.clone().expect("Pubkeys");
        for (i, key) in keys {
            let i = usize::from(i);
            assert_eq!(
                key.parent_fingerprint,
                self.seats[i].parent(parents[i]),
                "{what}"
            );
        }
        let printed_out = out(&got.output);
        let lines: Vec<&str> = printed_out
            .lines()
            .filter(|l| l.contains("mk encode --xpub "))
            .collect();
        for _ in &lines {
            count(seen, "mk encode line");
        }
        let lines = lines.join("\n");
        printed(self, &lines, &shown, false, &what);
        for _ in 0..printed_md1(self, &out(&got.output), parents.as_slice(), &what) {
            count(seen, "md1 card printed by upgrade");
        }
        for (stream, text) in [("stdout", out as fn(&Output) -> String), ("stderr", err)] {
            let what = format!("{what}: {stream}");
            same(
                &normal(self, &text(&got.output), None),
                &normal(self, &text(&same_md1.output), None),
                &what,
            );
            same(
                &normal(self, &text(&same_md1.output), Some(&same_md1.ids)),
                &normal(self, &text(&base.output), Some(&base.ids)),
                &what,
            );
        }
        (parents, base, got)
    }

    /// The four reading verbs on the card, against the card and keys whose
    /// parents are all the signer's own.
    #[allow(clippy::too_many_arguments)]
    fn check_read(
        &self,
        tools: &Tools,
        r: &mut Rng,
        seen: &mut Seen,
        parents: &[P],
        base: &Upgraded,
        got: &Upgraded,
    ) {
        let drawn: Vec<Form> = (0..self.seats.len())
            .map(|i| {
                let g = any_parent(r);
                if self.is_hot(i) {
                    match r.below(7) {
                        0 => Form::Nothing,
                        1 => Form::Plate(g),
                        2 => Form::Record(g),
                        3 => Form::Seed,
                        4 => Form::PlateAndSeed(g),
                        5 => Form::ParentSeed,
                        _ => Form::PlateAndParentSeed(g),
                    }
                } else {
                    match r.below(5) {
                        0 => Form::Nothing,
                        1 => Form::Plate(g),
                        2 => Form::Record(g),
                        3 => Form::Seed,
                        _ => Form::PlateAndSeed(g),
                    }
                }
            })
            .collect();
        let index = u32::try_from(r.below(5)).expect("small");
        let address = tools.address(&base.md1, index);
        assert_eq!(
            tools.address(&got.md1, index),
            address,
            "{}: md's address",
            self.name
        );
        let slot = ["--epoch", "0", "--slot", "0"];
        for verb in ["verify", "export", "member", "address"] {
            // `export` takes plates only.
            let forms: Vec<Form> = drawn
                .iter()
                .map(|f| match *f {
                    Form::Record(p) if verb == "export" => Form::Plate(p),
                    f => f,
                })
                .collect();
            let run = |u: &Upgraded, forms: &[Form]| {
                let mut a = c::s(&[verb]);
                a.extend_from_slice(&u.card);
                a.extend(c::s(&["--network", "testnet"]));
                if verb != "verify" {
                    a.extend(crate::root_fixtures::tip_args("testnet"));
                }
                if verb == "member" {
                    a.extend(c::s(&slot));
                    a.extend(c::s(&["--as", "descriptor"]));
                }
                if verb == "address" {
                    a.extend(c::s(&slot));
                    a.extend(["--index".into(), index.to_string()]);
                }
                let (mut keys, mut seeds) = (Vec::new(), Vec::new());
                for (i, (s, f)) in self.seats.iter().zip(forms).enumerate() {
                    match *f {
                        Form::Plate(p) | Form::PlateAndSeed(p) | Form::PlateAndParentSeed(p) => {
                            keys.push(format!("@{i}={}", s.plate(p)))
                        }
                        Form::Record(p) => keys.push(format!("@{i}={}", s.record(p))),
                        Form::Nothing | Form::Seed | Form::ParentSeed => {}
                    }
                    match (*f, &self.hot) {
                        (Form::Seed | Form::PlateAndSeed(_), _) => seeds.push(s.words()),
                        (Form::ParentSeed | Form::PlateAndParentSeed(_), Some(h)) => {
                            seeds.push(h.1.words_text().to_string());
                        }
                        _ => {}
                    }
                }
                mr(a, &keys, &seeds, "")
            };
            let own: Vec<Form> = forms.iter().map(|f| f.all_own()).collect();
            // The all-own card and keys; the drawn card with the signer's own
            // keys; the drawn card with the drawn keys.
            let (b, a, o) = (run(base, &own), run(got, &own), run(got, &forms));
            let what = format!("{}: {verb}, card {parents:?}, keys {forms:?}", self.name);
            assert_eq!(b.status.code(), Some(0), "{what}: all own\n{}", all(&b));
            assert_eq!(a.status.code(), b.status.code(), "{what}\n{}", all(&a));
            assert_eq!(o.status.code(), b.status.code(), "{what}\n{}", all(&o));
            // A record only confirms in `member` and `address`: the card's
            // parent stays.
            let confirms = matches!(verb, "member" | "address");
            let mut want = Vec::new();
            let mut shown = Vec::new();
            let mut number = 0;
            for (i, s) in self.seats.iter().enumerate() {
                let (f, card) = (forms[i], parents[i]);
                let given = f.given().map(|g| {
                    number += 1;
                    let kind = match f {
                        Form::Record(_) => "record",
                        _ => "plate",
                    };
                    (g, format!("{kind} {number}"))
                });
                let supplies = given.filter(|_| !(confirms && matches!(f, Form::Record(_))));
                shown.push(match &supplies {
                    _ if f.derives() => P::Own,
                    Some((g, _)) => known_first(*g, card),
                    None => card,
                });
                if let Some((g, from)) = supplies {
                    if differ(g, card) {
                        if f.derives() {
                            count(
                                seen,
                                format!("{verb}: two parents, a seed, {f:?}")
                                    .replace(&format!("({g:?})"), ""),
                            );
                        } else {
                            want.push(warning(
                                i,
                                &from,
                                &s.hex(g),
                                "the card",
                                &s.hex(card),
                                false,
                            ));
                            count(seen, format!("{verb} warns"));
                        }
                    }
                    count(seen, format!("card {card:?}, given {g:?}"));
                }
                let known_record = matches!(f, Form::Record(p) if p != P::Unknown);
                if confirms && known_record && card == P::Unknown {
                    count(seen, format!("{verb}: a known record, the card 00000000"));
                }
            }
            want.sort();
            assert_eq!(warnings(&o), want, "{what}\n{}", all(&o));
            assert!(warnings(&b).is_empty(), "{what}: all own\n{}", all(&b));
            if matches!(verb, "export" | "member") {
                printed(self, &out(&o), &shown, true, &what);
            }
            for _ in 0..printed_md1(self, &out(&o), &shown, &what) {
                count(seen, format!("md1 card printed by {verb}"));
            }
            if verb == "member" {
                let unknown: Vec<String> = shown
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| **p == P::Unknown)
                    .map(|(i, _)| format!("@{i}"))
                    .collect();
                let said = err(&o)
                    .lines()
                    .find_map(|l| l.strip_prefix("no parent fingerprint is known for "))
                    .map(|l| l.split(':').next().unwrap_or_default().to_owned());
                assert_eq!(
                    said,
                    (!unknown.is_empty()).then(|| unknown.join(", ")),
                    "{what}"
                );
            }
            if verb == "address" {
                assert!(out(&o).contains(&address), "{what}: {address}\n{}", all(&o));
            }
            for (stream, text) in [("stdout", out as fn(&Output) -> String), ("stderr", err)] {
                let what = format!("{what}: {stream}");
                // On one card nothing but the xpubs' parents and the lines
                // about them depends on the keys given.
                same(
                    &normal(self, &text(&o), None),
                    &normal(self, &text(&a), None),
                    &what,
                );
                same(
                    &normal(self, &text(&a), Some(&got.ids)),
                    &normal(self, &text(&b), Some(&base.ids)),
                    &what,
                );
            }
        }
    }
}

#[test]
fn two_parent_fingerprints_change_no_address_tie_or_exit_status() {
    let start = std::env::var("MR_PARENTS_SEED")
        .ok()
        .map_or(START, |s| s.parse().expect("MR_PARENTS_SEED"));
    let cards = std::env::var("MR_PARENTS_CASES")
        .ok()
        .map_or(CARDS, |s| s.parse().expect("MR_PARENTS_CASES"));
    let tools = Tools::find();
    println!(
        "start value {start}, {cards} cards; md-cli {}, ms-cli {}",
        tools.md.is_some(),
        tools.ms.is_some()
    );
    let one = |k: usize, seen: &mut Seen| {
        let mut r = Rng(start.wrapping_add((k as u64).wrapping_mul(0x1000_0001)));
        let card = Card::draw(&tools, &mut r, format!("start value {start}, card {k}"));
        count(
            seen,
            format!("{} seats, hot {}", card.seats.len(), card.hot.is_some()),
        );
        let (parents, base, got) = card.check_upgrade(&tools, &mut r, seen);
        for _ in 0..ROUNDS {
            card.check_read(&tools, &mut r, seen, &parents, &base, &got);
        }
    };
    let mut seen = Seen::new();
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..THREADS)
            .map(|t| {
                let one = &one;
                s.spawn(move || {
                    let mut seen = Seen::new();
                    for k in (t..cards).step_by(THREADS) {
                        one(k, &mut seen);
                    }
                    seen
                })
            })
            .collect();
        for t in threads {
            for (what, n) in t.join().expect("a card failed") {
                *seen.entry(what).or_default() += n;
            }
        }
    });
    println!("{seen:#?}");
    if start != START || cards != CARDS {
        return;
    }
    // The fixed run reaches every case.
    let mut reach = c::s(&[
        "mk encode line",
        "upgrade warns, hot false",
        "upgrade warns, hot true",
        "upgrade warns beside a seed",
        "member: a known record, the card 00000000",
        "address: a known record, the card 00000000",
        "verify warns",
        "export warns",
        "member warns",
        "address warns",
    ]);
    for verb in ["verify", "export", "member", "address"] {
        reach.push(format!("{verb}: two parents, a seed, PlateAndSeed"));
        reach.push(format!("{verb}: two parents, a seed, PlateAndParentSeed"));
    }
    for card in PARENTS {
        for given in PARENTS {
            reach.push(format!("card {card:?}, given {given:?}"));
        }
    }
    for what in reach {
        assert!(seen.contains_key(&what), "never drawn: {what}\n{seen:#?}");
    }
}
