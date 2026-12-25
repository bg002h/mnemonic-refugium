//! Helpers shared by the M13b test files: building an md1 card of public
//! test seeds, running `mr upgrade` on it, and the witnesses of its funded
//! seating.
//!
//! Every key is a device record `[fingerprint/path]xpub` of a synthetic
//! test seed (`corpus_m10a::test_entropy`, see `m11_common`) at the md1's
//! origin path for its seat. These seeds are public test data; no test
//! prints or snapshots their words.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::process::Output;

use bitcoin::bip32::{DerivationPath, Xpub};
use bitcoin::hex::DisplayHex;
use md_codec::{Descriptor, OriginPath, PathComponent, PathDecl, PathDeclPaths};
use mr_codec::Network;
use mr_codec::corpus_m6 as c6;
use mr_codec::corpus_m10a::SeedSpec;

use crate::m11_common::*;
use crate::m13a_common::{lines, record_of};

/// The owner-heir template (a height `after()` anchors the axis).
pub const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// A lockless 2-of-3.
pub const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// A tag for the owners' seeds.
pub const TAG: &str = "m13b";

/// Where the md1's keys sit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Paths {
    /// Seat i at `m/48'/1'/i'/2'` (a BIP 48 account per seat).
    PerSeat,
    /// Every seat at `m/48'/1'/0'/2'` (a BIP 48 multisig's usual path).
    Shared,
    /// Every seat at the one given path.
    SharedAt(DerivationPath),
    /// Seat i at the i-th given path.
    Divergent(Vec<DerivationPath>),
    /// The Refugium path convention written out, at `rounds` (seat → r).
    Convention(BTreeMap<u8, u32>),
    /// The convention written out with coin type `coin`.
    ConventionCoin(u32),
    /// No origin path at all ("supply on restore").
    Unspecified,
}

/// A seat's seed made otherwise than its owner's spec: the test entropy of
/// `letter`/`tag` (`bytes` long) read in `language`, with `passphrase`.
#[derive(Debug, Clone)]
pub struct Recipe {
    /// The entropy's letter.
    pub letter: u8,
    /// The entropy's tag.
    pub tag: String,
    /// The entropy's length in bytes (16: 12 words, 32: 24 words).
    pub bytes: usize,
    /// The word list.
    pub language: mr_codec::seeds::SeedLanguage,
    /// The BIP-39 passphrase.
    pub passphrase: String,
}

impl Recipe {
    /// Seat `letter`'s default entropy (tag [`TAG`], 24 words), read in
    /// `language` with `passphrase`.
    pub fn of(letter: u8, language: mr_codec::seeds::SeedLanguage, passphrase: &str) -> Recipe {
        Recipe {
            letter,
            tag: TAG.into(),
            bytes: 32,
            language,
            passphrase: passphrase.into(),
        }
    }

    /// The seed.
    pub fn seed(&self) -> mr_codec::seeds::Seed {
        crate::m13a_common::seed_in(
            self.letter,
            &self.tag,
            self.bytes,
            self.language,
            &self.passphrase,
        )
    }
}

/// The witness an `upgrade` run passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum W {
    /// The wallet's receive descriptor when the md1 has an unkeyed seat.
    Auto,
    /// None.
    Off,
    /// `--witness-descriptor` of the wallet's receive (or change) chain.
    Descriptor { change: bool },
    /// `--witness-descriptor` of the `<0;1>` pair.
    Multipath,
    /// `--witness-md1` of the fully keyed md1.
    Md1,
    /// `--funded-address <addr> --index I [--change]`.
    Funded { index: u32, change: bool },
    /// These arguments as they are.
    Raw(Vec<String>),
}

/// An `upgrade` run over an md1 card built from test seeds.
#[derive(Debug, Clone)]
pub struct Up {
    /// The md1's template, in stored order.
    pub template: String,
    /// Each stored seat's seed.
    pub owners: Vec<SeedSpec>,
    /// Where the keys sit.
    pub paths: Paths,
    /// Whether the md1 carries a Fingerprints TLV.
    pub md1_fps: bool,
    /// Stored seat → the fingerprint its Fingerprints TLV declares in place
    /// of its seed's (`None`: no entry for the seat), when `md1_fps`.
    pub fp_over: BTreeMap<u8, Option<[u8; 4]>>,
    /// The seats the md1's Pubkeys TLV keys.
    pub keyed: Vec<u8>,
    /// The network.
    pub network: Network,
    /// The slot-table arguments (default `--preset none`).
    pub table: Vec<String>,
    /// The epoch-axis arguments (default: `--delta-blocks 65536` for a
    /// template with an `after()`, none otherwise).
    pub axis: Vec<String>,
    /// The tip.
    pub tip: (i64, i64),
    /// `--role` values (default: `alice=creator:<every letter>`).
    pub roles: Option<Vec<String>>,
    /// Leave `--seat-map` out.
    pub seat_map_off: bool,
    /// The sibling arguments (default `--no-other-cards-on-these-paths`).
    pub sibling: Vec<String>,
    /// Seats given no `--keys` (a keyed seat is never given one unless
    /// listed in `keys_for_keyed`).
    pub no_key: Vec<u8>,
    /// Keyed seats given `--keys` all the same.
    pub keys_for_keyed: Vec<u8>,
    /// Stored seat → the record given in place of its owner's.
    pub record_over: BTreeMap<u8, String>,
    /// Whether the records carry fingerprints.
    pub record_fingerprints: bool,
    /// The witness.
    pub witness: W,
    /// The seats the witness sees in another order: seat i shows the key of
    /// seat `witness_perm[i]` (empty: the true seating).
    pub witness_perm: Vec<u8>,
    /// Further arguments.
    pub extra: Vec<String>,
    /// Stored seat → a seed made otherwise than its owner's spec.
    pub seed_over: BTreeMap<u8, Recipe>,
    /// The hot seat: its key is a BIP-85 child of a parent seed.
    pub hot: Option<Hot>,
    /// Pass the consent that two or more typed letters need (errata E139),
    /// as the default run gives no cold seat's seed ([`Up::letter_consents`]).
    pub consent: bool,
}

/// A hot seat: stored seat `seat` holds child 24/`index` of `parent`.
#[derive(Debug, Clone)]
pub struct Hot {
    /// The stored seat.
    pub seat: u8,
    /// The parent seed.
    pub parent: SeedSpec,
    /// The child's index.
    pub index: u32,
    /// Pass `--seeds <parent>` (and the `--hot` flags).
    pub flags: bool,
}

impl Up {
    /// An `upgrade` of `template` with one default owner per seat (seat i:
    /// letter i, tag [`TAG`]), a BIP 48 account per seat, the md1's
    /// Fingerprints TLV, nothing keyed, the wallet's descriptor as witness.
    pub fn new(template: &str) -> Up {
        let n = seats_of(template);
        Up {
            template: template.into(),
            owners: (0..n).map(|i| SeedSpec::tag(i, TAG)).collect(),
            paths: Paths::PerSeat,
            md1_fps: true,
            fp_over: BTreeMap::new(),
            keyed: Vec::new(),
            network: Network::Testnet,
            table: vec!["--preset".into(), "none".into()],
            axis: if template.contains("after(") {
                vec!["--delta-blocks".into(), "65536".into()]
            } else {
                Vec::new()
            },
            tip: TIP,
            roles: None,
            seat_map_off: false,
            sibling: vec!["--no-other-cards-on-these-paths".into()],
            no_key: Vec::new(),
            keys_for_keyed: Vec::new(),
            record_over: BTreeMap::new(),
            record_fingerprints: true,
            witness: W::Auto,
            witness_perm: Vec::new(),
            extra: Vec::new(),
            seed_over: BTreeMap::new(),
            hot: None,
            consent: true,
        }
    }

    /// Stored seat `seat` holds the hot child of `parent`, at the index
    /// `--hot-child`'s search takes with `--first-hot-child`: the first whose
    /// child's letter is free (neither the parent's nor another seat's).
    /// The run passes `--hot @seat --hot-child <P>:24 --first-hot-child <P>
    /// --seeds <parent>` and no `--keys` for the seat.
    pub fn hot(mut self, seat: u8, parent: SeedSpec) -> Up {
        let p = parent.seed().expect("parent");
        let taken: Vec<u8> = (0..self.n())
            .filter(|&i| i != seat)
            .map(|i| self.seed(i).letter())
            .chain([p.letter()])
            .collect();
        let index = (0..)
            .find(|&i| {
                let c = p
                    .bip85_child(mr_codec::header::ChildLength::Words24, i)
                    .expect("child");
                !taken.contains(&c.letter())
            })
            .unwrap();
        self.hot = Some(Hot {
            seat,
            parent,
            index,
            flags: true,
        });
        self.no_key.push(seat);
        self
    }

    /// `--accept-typed-letter` for every seat, written out: for a run whose
    /// further arguments keep the default from adding it
    /// ([`Up::letter_consents`]).
    pub fn accept_letters(mut self) -> Up {
        for i in 0..self.n() {
            self.extra
                .extend(["--accept-typed-letter".to_owned(), format!("@{i}")]);
        }
        self
    }

    /// Every seat keyed by the md1's Pubkeys TLV.
    pub fn fully_keyed(mut self) -> Up {
        self.keyed = (0..self.owners.len() as u8).collect();
        self
    }

    /// Adds arguments.
    pub fn with(mut self, extra: &[&str]) -> Up {
        self.extra.extend(extra.iter().map(|s| (*s).to_owned()));
        self
    }

    /// Sets the slot-table arguments.
    pub fn table(mut self, table: &[&str]) -> Up {
        self.table = table.iter().map(|s| (*s).to_owned()).collect();
        self
    }

    /// Sets the roles.
    pub fn roles(mut self, roles: &[&str]) -> Up {
        self.roles = Some(roles.iter().map(|s| (*s).to_owned()).collect());
        self
    }

    /// The number of seats.
    pub fn n(&self) -> u8 {
        self.owners.len() as u8
    }

    fn h(v: u32) -> PathComponent {
        PathComponent {
            hardened: true,
            value: v,
        }
    }

    /// `p` as an md1 origin path.
    fn origin(p: &DerivationPath) -> OriginPath {
        OriginPath {
            components: p
                .into_iter()
                .map(|c| match *c {
                    bitcoin::bip32::ChildNumber::Hardened { index } => PathComponent {
                        hardened: true,
                        value: index,
                    },
                    bitcoin::bip32::ChildNumber::Normal { index } => PathComponent {
                        hardened: false,
                        value: index,
                    },
                })
                .collect(),
        }
    }

    /// The md1's path declaration.
    fn decl(&self) -> PathDecl {
        let n = self.n();
        let path = |c: &[u32]| OriginPath {
            components: c.iter().map(|v| Up::h(*v)).collect(),
        };
        let pr = mr_codec::layout::PURPOSE_NUMBER;
        match &self.paths {
            Paths::PerSeat => c6::bip48_paths(n),
            Paths::Shared => PathDecl {
                n,
                paths: PathDeclPaths::Shared(path(&[48, 1, 0, 2])),
            },
            Paths::SharedAt(p) => PathDecl {
                n,
                paths: PathDeclPaths::Shared(Up::origin(p)),
            },
            Paths::Divergent(v) => PathDecl {
                n,
                paths: PathDeclPaths::Divergent(v.iter().map(Up::origin).collect()),
            },
            Paths::Convention(r) => PathDecl {
                n,
                paths: if n == 1 {
                    PathDeclPaths::Shared(path(&[
                        pr,
                        self.network.coin_type(),
                        32 * r.get(&0).copied().unwrap_or(0),
                    ]))
                } else {
                    PathDeclPaths::Divergent(
                        (0..n)
                            .map(|i| {
                                path(&[
                                    pr,
                                    self.network.coin_type(),
                                    32 * r.get(&i).copied().unwrap_or(0) + u32::from(i),
                                ])
                            })
                            .collect(),
                    )
                },
            },
            Paths::ConventionCoin(coin) => PathDecl {
                n,
                paths: PathDeclPaths::Divergent(
                    (0..n).map(|i| path(&[pr, *coin, u32::from(i)])).collect(),
                ),
            },
            Paths::Unspecified => PathDecl {
                n,
                paths: PathDeclPaths::Shared(OriginPath {
                    components: Vec::new(),
                }),
            },
        }
    }

    /// Seat `i`'s origin path.
    pub fn path(&self, i: u8) -> DerivationPath {
        let d = self.decl();
        let p = match &d.paths {
            PathDeclPaths::Shared(p) => p.clone(),
            PathDeclPaths::Divergent(v) => v[usize::from(i)].clone(),
        };
        mr_codec::hot::derivation_path(&p)
    }

    /// Seat `i`'s owner's seed.
    pub fn seed(&self, i: u8) -> mr_codec::seeds::Seed {
        if let Some(h) = self.hot.as_ref().filter(|h| h.seat == i) {
            return h
                .parent
                .seed()
                .expect("parent")
                .bip85_child(mr_codec::header::ChildLength::Words24, h.index)
                .expect("child");
        }
        if let Some(r) = self.seed_over.get(&i) {
            return r.seed();
        }
        self.owners[usize::from(i)].seed().expect("seed")
    }

    /// Seat `i`'s owner's xpub at the seat's path.
    pub fn xpub(&self, i: u8) -> Xpub {
        self.seed(i)
            .xpub_at(&self.path(i), self.network)
            .expect("xpub")
    }

    /// The md1 descriptor with every seat keyed (`keyed` ignored).
    pub fn keyed_descriptor(&self) -> Descriptor {
        self.descriptor_with(&(0..self.n()).collect::<Vec<_>>(), self.md1_fps)
    }

    /// The md1 descriptor.
    pub fn descriptor(&self) -> Descriptor {
        self.descriptor_with(&self.keyed, self.md1_fps)
    }

    fn descriptor_with(&self, keyed: &[u8], fps: bool) -> Descriptor {
        // md-codec's descriptor route takes no `UNSPENDABLE(liana)`: such a
        // template goes through `mr`'s template parser, its TLVs dropped.
        let raw = if self.template.contains("UNSPENDABLE(") {
            let mut d = mr_codec::template::parse_template(
                &self.template,
                mr_codec::template::Keys::Synthetic,
                self.network,
            )
            .expect("template")
            .descriptor;
            d.tlv = md_codec::TlvSection::new_empty();
            d
        } else {
            c6::raw_keyless(&self.template)
        };
        let mut d = c6::with_decl(&raw, self.decl());
        if fps {
            d.tlv.fingerprints = Some(
                (0..self.n())
                    .filter_map(|i| match self.fp_over.get(&i) {
                        Some(f) => f.map(|f| (i, f)),
                        None => Some((i, self.seed(i).master_fingerprint().to_bytes())),
                    })
                    .collect(),
            );
        }
        let pks: Vec<(u8, [u8; 65])> = keyed
            .iter()
            .map(|&i| {
                let x = self.xpub(i);
                let mut b = [0u8; 65];
                b[..32].copy_from_slice(x.chain_code.as_bytes());
                b[32..].copy_from_slice(&x.public_key.serialize());
                (i, b)
            })
            .collect();
        if !pks.is_empty() {
            d.tlv.pubkeys = Some(pks);
        }
        d
    }

    /// The md1 card's strings.
    pub fn md1(&self) -> Vec<String> {
        md1_strings(&self.descriptor())
    }

    /// The wallet's receive (or change) descriptor, with the witness's seat
    /// order.
    pub fn wallet_descriptor(&self, change: bool) -> String {
        let d = self.witness_keyed();
        md_codec::to_miniscript::to_miniscript_descriptor_with_network(
            &d,
            u32::from(change),
            self.network.to_bitcoin(),
        )
        .expect("descriptor")
        .to_string()
    }

    /// The wallet's `<0;1>` descriptor.
    pub fn wallet_multipath(&self) -> String {
        let r = self.wallet_descriptor(false);
        let body = r.split('#').next().unwrap().replace("/0/*", "/<0;1>/*");
        body
    }

    /// The keyed md1 descriptor as the witness shows it (`witness_perm`).
    fn witness_keyed(&self) -> Descriptor {
        let mut d = self.keyed_descriptor();
        if !self.witness_perm.is_empty() {
            let pks = d.tlv.pubkeys.clone().unwrap();
            d.tlv.pubkeys = Some(
                (0..self.n())
                    .map(|i| (i, pks[usize::from(self.witness_perm[usize::from(i)])].1))
                    .collect(),
            );
        }
        d
    }

    /// The wallet's address at `index`.
    pub fn address(&self, index: u32, change: bool) -> String {
        let d = self.witness_keyed();
        let ms = md_codec::to_miniscript::to_miniscript_descriptor_with_network(
            &d,
            u32::from(change),
            self.network.to_bitcoin(),
        )
        .expect("descriptor");
        ms.derive_at_index(index)
            .expect("derive")
            .address(self.network.to_bitcoin())
            .expect("address")
            .to_string()
    }

    /// Seat `i`'s owner's record at the seat's path.
    pub fn record(&self, i: u8) -> String {
        if let Some(r) = self.record_over.get(&i) {
            return r.clone();
        }
        let r = record_of(&self.seed(i), &self.path(i).to_string(), self.network);
        if self.record_fingerprints {
            r
        } else {
            let end = r.find('/').unwrap();
            format!("[00000000{}", &r[end..])
        }
    }

    /// Seat `i`'s owner's mk1 plate at the seat's path, with or without its
    /// origin fingerprint, carrying the md1's keyless stub (as one `--keys`
    /// value, its strings joined by a space).
    pub fn plate(&self, i: u8, fingerprint: bool) -> String {
        let seed = self.seed(i);
        let fp = fingerprint.then(|| seed.master_fingerprint());
        let stub = mr_codec::plates::card_stub(&self.descriptor()).expect("stub");
        let kc = mk_codec::KeyCard::new(vec![stub], fp, self.path(i), self.xpub(i));
        mk_codec::encode(&kc).expect("mk1").join(" ")
    }

    /// A record of another seed of seat `i`'s letter at the seat's path.
    pub fn record_other(&self, i: u8) -> String {
        let s = SeedSpec::tag(self.seed(i).letter(), "m13b-other")
            .seed()
            .expect("seed");
        record_of(&s, &self.path(i).to_string(), self.network)
    }

    /// Seat `i`'s owner's letter.
    pub fn letter(&self, i: u8) -> char {
        (b'A' + self.seed(i).letter()) as char
    }

    /// The owners' letters by stored seat, `A,B`.
    pub fn seat_map(&self) -> String {
        (0..self.n())
            .map(|i| self.letter(i).to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Every distinct letter, `A,B`.
    pub fn letters(&self) -> String {
        let mut v: Vec<char> = (0..self.n()).map(|i| self.letter(i)).collect();
        v.sort();
        v.dedup();
        v.iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The witness arguments.
    pub fn witness_args(&self) -> Vec<String> {
        let unkeyed = (0..self.n()).any(|i| !self.keyed.contains(&i));
        match &self.witness {
            W::Off => Vec::new(),
            W::Raw(v) => v.clone(),
            W::Auto if !unkeyed || self.paths == Paths::Unspecified => Vec::new(),
            W::Auto => vec!["--witness-descriptor".into(), self.wallet_descriptor(false)],
            W::Descriptor { change } => vec![
                "--witness-descriptor".into(),
                self.wallet_descriptor(*change),
            ],
            W::Multipath => vec!["--witness-descriptor".into(), self.wallet_multipath()],
            W::Md1 => {
                let d = self.witness_keyed();
                vec!["--witness-md1".into(), md1_strings(&d).join(" ")]
            }
            W::Funded { index, change } => {
                let mut v = vec![
                    "--funded-address".into(),
                    self.address(*index, *change),
                    "--index".into(),
                    index.to_string(),
                ];
                if *change {
                    v.push("--change".into());
                }
                v
            }
        }
    }

    /// The run without the default consent: `upgrade` asks for it (errata
    /// E139; its own rows: `upgrade_letter_consent.rs`).
    pub fn no_consent(mut self) -> Up {
        self.consent = false;
        self
    }

    /// The consents the default run needs: `--accept-typed-letter` for every
    /// seat but the hot one, where they are two or more. None where the
    /// further arguments name what decides about letters themselves: a seed,
    /// a first word, a consent, or a card without fingerprints.
    fn letter_consents(&self) -> Vec<String> {
        const OWN: [&str; 5] = [
            "--seeds",
            "--seeds-file",
            "--word1",
            "--accept-typed-letter",
            "--no-fingerprints",
        ];
        if !self.consent || self.extra.iter().any(|a| OWN.contains(&a.as_str())) {
            return Vec::new();
        }
        let given = self
            .extra
            .windows(2)
            .find(|w| w[0] == "--hot")
            .map(|w| w[1].clone());
        let hot = given.or(self
            .hot
            .as_ref()
            .filter(|h| h.flags)
            .map(|h| format!("@{}", h.seat)));
        let cold: Vec<String> = (0..self.n())
            .map(|i| format!("@{i}"))
            .filter(|j| Some(j) != hot.as_ref())
            .collect();
        if cold.len() < 2 {
            return Vec::new();
        }
        cold.into_iter()
            .flat_map(|j| ["--accept-typed-letter".to_owned(), j])
            .collect()
    }

    /// The argument list.
    pub fn args(&self) -> Vec<String> {
        let mut a = vec!["upgrade".to_owned()];
        a.extend(self.md1());
        a.extend(["--network".to_owned(), self.network.to_string()]);
        a.extend([
            "--height".to_owned(),
            self.tip.0.to_string(),
            "--time".to_owned(),
            self.tip.1.to_string(),
        ]);
        let keys: Vec<String> = (0..self.n())
            .filter(|i| !self.no_key.contains(i))
            .filter(|i| !self.keyed.contains(i) || self.keys_for_keyed.contains(i))
            .map(|i| format!("@{i}={}", self.record(i)))
            .collect();
        if !keys.is_empty() {
            a.push("--keys".into());
            a.extend(keys);
        }
        a.extend(self.axis.iter().cloned());
        a.extend(self.table.iter().cloned());
        a.extend(self.sibling.iter().cloned());
        if !self.seat_map_off {
            a.extend(["--seat-map".to_owned(), self.seat_map()]);
        }
        match &self.roles {
            Some(rs) => {
                for r in rs {
                    a.extend(["--role".to_owned(), r.clone()]);
                }
            }
            None => a.extend([
                "--role".to_owned(),
                format!("alice=creator:{}", self.letters()),
            ]),
        }
        a.extend(self.witness_args());
        if let Some(h) = self.hot.as_ref().filter(|h| h.flags) {
            let p = (b'A' + h.parent.seed().expect("parent").letter()) as char;
            a.extend([
                "--hot".to_owned(),
                format!("@{}", h.seat),
                "--hot-child".to_owned(),
                format!("{p}:24"),
                "--first-hot-child".to_owned(),
                p.to_string(),
                "--seeds".to_owned(),
                seeds_arg(&[&h.parent]),
            ]);
        }
        a.extend(self.letter_consents());
        a.extend(self.extra.iter().cloned());
        a
    }

    /// Runs it, answering `stdin` (the hot device's name).
    pub fn run_in(&self, stdin: &str) -> Output {
        crate::m13a_common::run_with_stdin(&self.args(), stdin)
    }

    /// Runs it.
    pub fn run(&self) -> Output {
        mr(&self.args())
    }
}

/// An md1 descriptor as its card's strings (md-codec's unadmitted encoder).
pub fn md1_strings(d: &Descriptor) -> Vec<String> {
    mr_codec::card::md1_card(d).expect("md1 card").strings
}

/// The minted card's strings: the indented `mr1` lines after `card:`.
pub fn card_of(o: &Output) -> Vec<String> {
    crate::m13a_common::card_strings(o)
}

/// The minted card, decoded.
pub fn minted_card(o: &Output, network: Network) -> mr_codec::card::Card {
    crate::m13a_common::minted(o, network)
}

/// The template id of `d` (hex).
pub fn template_id(d: &Descriptor) -> String {
    md_codec::identity::compute_wallet_descriptor_template_id(d)
        .unwrap()
        .as_bytes()
        .to_lower_hex_string()
}

/// The policy id of `d` (hex).
pub fn policy_id(d: &Descriptor) -> String {
    md_codec::compute_wallet_policy_id(d)
        .unwrap()
        .as_bytes()
        .to_lower_hex_string()
}

/// Whether stdout has a line equal to `want`.
pub fn has_line(o: &Output, want: &str) -> bool {
    lines(o).iter().any(|l| l == want)
}
