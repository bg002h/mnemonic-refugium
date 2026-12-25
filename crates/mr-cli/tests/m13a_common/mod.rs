//! Helpers shared by the M13a test files: running `mr create` from a typed
//! template and public test seeds, and reading its card back.
//!
//! Every key is a device record `[fingerprint/path]xpub` of a synthetic
//! test seed (`corpus_m10a::test_entropy`, see `m11_common`), at the path
//! convention's path of the typed placeholder's stored seat. These seeds are
//! public test data; no test prints or snapshots their words.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::process::Output;

use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::template::{Keys, parse_template};

use crate::m11_common::*;

/// The owner-heir template (a height `after()` anchors the axis).
pub const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// The owner-heir template typed out of first-appearance order.
pub const OH_SWAPPED: &str = "wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))";
/// A lockless 2-of-3.
pub const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// A wait template, no epoch axis.
pub const OLDER: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
/// The Liana owner-heir `tr()` template.
pub const LIANA: &str = "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})";
/// A tag for the owners' seeds.
pub const TAG: &str = "m13a";

/// A `create` run.
#[derive(Debug, Clone)]
pub struct Cr {
    /// The template as typed (or empty with `preset`).
    pub template: String,
    /// `--scheme`.
    pub preset: Option<String>,
    /// The owner of each typed `@j`, in typed order.
    pub owners: Vec<SeedSpec>,
    /// Typed `@j` → round.
    pub rounds: BTreeMap<u32, u32>,
    /// The network.
    pub network: Network,
    /// The slot-table arguments (default `--preset none`).
    pub table: Vec<String>,
    /// The tip.
    pub tip: (i64, i64),
    /// `--role` values (default: `alice=creator:<every letter>`).
    pub roles: Option<Vec<String>>,
    /// `--seat-map` (default: the owners' letters by stored seat); `None`
    /// with `seat_map_off`.
    pub seat_map_off: bool,
    /// The sibling arguments (default `--no-other-cards-on-these-paths`).
    pub sibling: Vec<String>,
    /// Keys to leave out (typed `@j`).
    pub no_key: Vec<u32>,
    /// Keys given without their binding (typed `@j`).
    pub unbound: Vec<u32>,
    /// Keys given at another path (typed `@j` → path).
    pub key_path: BTreeMap<u32, String>,
    /// Whether the records carry fingerprints.
    pub record_fingerprints: bool,
    /// Further arguments.
    pub extra: Vec<String>,
    /// Typed `@j` → a record given in place of its owner's.
    pub record_over: BTreeMap<u32, String>,
    /// Typed `@j` → a letter in place of its owner's.
    pub letter_over: BTreeMap<u32, char>,
}

impl Cr {
    /// `create <template>` with one default owner per typed `@j` (letter j,
    /// tag [`TAG`]).
    pub fn new(template: &str) -> Cr {
        let n = seats_of(template);
        Cr {
            template: template.into(),
            preset: None,
            owners: (0..n).map(|j| SeedSpec::tag(j, TAG)).collect(),
            rounds: BTreeMap::new(),
            network: Network::Testnet,
            table: vec!["--preset".into(), "none".into()],
            tip: TIP,
            roles: None,
            seat_map_off: false,
            sibling: vec!["--no-other-cards-on-these-paths".into()],
            no_key: Vec::new(),
            unbound: Vec::new(),
            key_path: BTreeMap::new(),
            record_fingerprints: true,
            extra: Vec::new(),
            record_over: BTreeMap::new(),
            letter_over: BTreeMap::new(),
        }
    }

    /// `create --scheme <name>` (its template is the preset's).
    pub fn preset(name: &str) -> Cr {
        let t = preset_template(name);
        let mut c = Cr::new(t);
        c.template = String::new();
        c.preset = Some(name.into());
        c
    }

    /// The typed template (the preset's when one is given).
    pub fn typed(&self) -> String {
        match &self.preset {
            Some(p) => preset_template(p).to_owned(),
            None => self.template.clone(),
        }
    }

    /// Adds arguments.
    pub fn with(mut self, extra: &[&str]) -> Cr {
        self.extra.extend(extra.iter().map(|s| (*s).to_owned()));
        self
    }

    /// Sets the slot-table arguments.
    pub fn table(mut self, table: &[&str]) -> Cr {
        self.table = table.iter().map(|s| (*s).to_owned()).collect();
        self
    }

    /// Sets the roles.
    pub fn roles(mut self, roles: &[&str]) -> Cr {
        self.roles = Some(roles.iter().map(|s| (*s).to_owned()).collect());
        self
    }

    /// Typed `@j` → stored `@i`.
    pub fn typed_to_stored(&self) -> BTreeMap<u32, u8> {
        parse_template(&self.typed(), Keys::Synthetic, self.network)
            .expect("template")
            .typed_to_stored
    }

    /// Typed `@j`'s path under the convention.
    pub fn path(&self, j: u32) -> String {
        let i = self.typed_to_stored()[&j];
        let r = self.rounds.get(&j).copied().unwrap_or(0);
        let p = mr_codec::card::convention_path(i, r, self.network).expect("path");
        mr_codec::card::path_text(&p)
    }

    /// Typed `@j`'s owner's record at its path.
    pub fn record(&self, j: u32) -> String {
        if let Some(r) = self.record_over.get(&j) {
            return r.clone();
        }
        let seed = self.owners[j as usize].seed().expect("seed");
        let path = self
            .key_path
            .get(&j)
            .cloned()
            .unwrap_or_else(|| self.path(j));
        let dp: bitcoin::bip32::DerivationPath = path.parse().expect("path");
        let xpub = seed.xpub_at(&dp, self.network).expect("xpub");
        let origin = path.trim_start_matches("m/");
        if self.record_fingerprints {
            format!("[{}/{origin}]{xpub}", seed.master_fingerprint())
        } else {
            format!("[00000000/{origin}]{xpub}")
        }
    }

    /// Typed `@j`'s owner's letter.
    pub fn letter(&self, j: u32) -> char {
        if let Some(l) = self.letter_over.get(&j) {
            return *l;
        }
        (b'A' + self.owners[j as usize].seed().expect("seed").letter()) as char
    }

    /// The owners' letters by stored seat, `A,B`.
    pub fn seat_map(&self) -> String {
        let t2s = self.typed_to_stored();
        let mut by_stored: Vec<(u8, char)> =
            t2s.iter().map(|(j, i)| (*i, self.letter(*j))).collect();
        by_stored.sort();
        by_stored
            .iter()
            .map(|(_, l)| l.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Every distinct letter, `A,B`.
    pub fn letters(&self) -> String {
        let mut v: Vec<char> = (0..self.owners.len() as u32)
            .map(|j| self.letter(j))
            .collect();
        v.sort();
        v.dedup();
        v.iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The argument list.
    pub fn args(&self) -> Vec<String> {
        let mut a = vec!["create".to_owned()];
        match &self.preset {
            Some(p) => a.extend(["--scheme".to_owned(), p.clone()]),
            None => a.push(self.template.clone()),
        }
        a.extend(["--network".to_owned(), self.network.to_string()]);
        a.extend([
            "--height".to_owned(),
            self.tip.0.to_string(),
            "--time".to_owned(),
            self.tip.1.to_string(),
        ]);
        let keys: Vec<String> = (0..self.owners.len() as u32)
            .filter(|j| !self.no_key.contains(j))
            .map(|j| {
                if self.unbound.contains(&j) {
                    self.record(j)
                } else {
                    format!("@{j}={}", self.record(j))
                }
            })
            .collect();
        if !keys.is_empty() {
            a.push("--keys".into());
            a.extend(keys);
        }
        for (j, r) in &self.rounds {
            a.extend(["--round".to_owned(), format!("@{j}={r}")]);
        }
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
        a.extend(self.extra.iter().cloned());
        a
    }

    /// Runs it.
    pub fn run(&self) -> Output {
        mr(&self.args())
    }

    /// Runs it with `stdin` as its standard input (the questions `create`
    /// asks: the own-card question, a no-seat parent's passphrase, the hot
    /// device's name).
    pub fn run_in(&self, stdin: &str) -> Output {
        run_with_stdin(&self.args(), stdin)
    }

    /// A hot seat at typed `@j`: its key is the child's, which `create`
    /// derives, so no `--keys @j=` and no `--seat-map` (the seeds give the
    /// letters).
    pub fn hot_seat(mut self, j: u32) -> Cr {
        self.no_key.push(j);
        self.seat_map_off = true;
        self
    }

    /// `--seeds` with the owners of typed `@j` in `js`.
    pub fn seeds_of(self, js: &[u32]) -> Cr {
        let specs: Vec<SeedSpec> = js
            .iter()
            .map(|j| self.owners[*j as usize].clone())
            .collect();
        let refs: Vec<&SeedSpec> = specs.iter().collect();
        let v = seeds_arg(&refs);
        self.with(&["--seeds", &v])
    }
}

/// Runs `mr` with `args` and `stdin` as its standard input.
pub fn run_with_stdin(args: &[String], stdin: &str) -> Output {
    crate::seeds_stdin::run(args, stdin)
}

/// A template preset's `wsh()` or `-tr` template (spec §7 presets).
pub fn preset_template(name: &str) -> &'static str {
    match name {
        "owner-heir" => "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        "owner-heir-tr" => "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})",
        "2of3-heir" => {
            "wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))"
        }
        "2of3-heir-tr" => {
            "tr(UNSPENDABLE(liana),{thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pk(@3),after(1260000))})"
        }
        "3of5-2heirs" => {
            "wsh(or_d(thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),or_i(and_v(v:pkh(@5),older(65535)),and_v(v:pkh(@6),after(1260000)))))"
        }
        "3of5-2heirs-tr" => {
            "tr(UNSPENDABLE(liana),{thresh(3,pk(@0),s:pk(@1),s:pk(@2),s:pk(@3),s:pk(@4)),{and_v(v:pk(@5),older(65535)),and_v(v:pk(@6),after(1260000))}})"
        }
        other => panic!("no preset {other}"),
    }
}

/// Stdout's lines, with `\r\n` normalised.
pub fn lines(o: &Output) -> Vec<String> {
    out(o)
        .replace("\r\n", "\n")
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// The minted card's strings: the indented `mr1` lines after `card:`.
pub fn card_strings(o: &Output) -> Vec<String> {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with("card:") || l.starts_with("card ("))
        .unwrap_or_else(|| panic!("no card in:\n{}", all(o)));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  mr1"))
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The minted card, decoded.
pub fn minted(o: &Output, network: Network) -> mr_codec::card::Card {
    mr_codec::chunked::decode_strings(&card_strings(o), network).expect("the card decodes")
}

/// The stdout line that starts with `prefix`.
pub fn line_starting(o: &Output, prefix: &str) -> String {
    lines(o)
        .into_iter()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starting {prefix:?} in:\n{}", all(o)))
}

/// Asserts the create succeeded.
#[track_caller]
pub fn ok(o: &Output) {
    code(o, 0);
}

/// A seed's record `[fingerprint/path]xpub` at `path`.
pub fn record_of(seed: &mr_codec::seeds::Seed, path: &str, network: Network) -> String {
    let dp: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&dp, network).expect("xpub");
    format!(
        "[{}/{}]{xpub}",
        seed.master_fingerprint(),
        path.trim_start_matches("m/")
    )
}

/// The test seed `letter`/`tag` in `language`, with `passphrase`.
pub fn seed_in(
    letter: u8,
    tag: &str,
    bytes: usize,
    language: mr_codec::seeds::SeedLanguage,
    passphrase: &str,
) -> mr_codec::seeds::Seed {
    mr_codec::seeds::Seed::from_entropy(
        language,
        &mr_codec::corpus_m10a::test_entropy(letter, tag, bytes),
        passphrase,
    )
    .expect("seed")
}

/// Stderr's lines, with `\r\n` normalised.
pub fn err_lines(o: &Output) -> Vec<String> {
    err(o)
        .replace("\r\n", "\n")
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// Each shape's wallet tie and card seats, by md-codec from the printed card
/// and the xpubs of the run's printed `mk encode` lines (every seat has one).
pub fn shape_ties(o: &Output, network: mr_codec::Network) -> Vec<(String, Vec<u8>)> {
    let card = mr_codec::chunked::decode_strings(&card_strings(o), network).expect("card decodes");
    let keys: std::collections::BTreeMap<u8, bitcoin::bip32::Xpub> = lines(o)
        .into_iter()
        .filter_map(|l| {
            let at = l.find("plate for seat @")? + "plate for seat @".len();
            let seat = l[at..]
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse()
                .ok()?;
            let x = l.split("--xpub ").nth(1)?.split(' ').next()?.parse().ok()?;
            Some((seat, x))
        })
        .collect();
    (0..card.shape_count())
        .map(|k| {
            let s = card.shape(k).expect("a shape");
            let mut d = s.descriptor().clone();
            let seats = s.seats();
            d.tlv.pubkeys = Some(
                (0u8..)
                    .zip(&seats)
                    .map(|(j, i)| {
                        let x = keys[i];
                        let mut b = [0u8; 65];
                        b[..32].copy_from_slice(x.chain_code.as_bytes());
                        b[32..].copy_from_slice(&x.public_key.serialize());
                        (j, b)
                    })
                    .collect(),
            );
            let t = md_codec::compute_wallet_tie(&d).expect("a tie");
            (mr_codec::ties::tie_hex(&t), seats)
        })
        .collect()
}
