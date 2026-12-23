//! M15's signet rehearsal, the half that needs no device: every `mr` step of
//! `scripts/signet-rehearsal/run.sh` before a signer is touched, on signet,
//! with the owner's seed partition (README of that directory).
//!
//! The seeds are the seven public single-word 24-word BIP-39 phrases the
//! rehearsal uses (each word 24 times; publishing them was approved by the
//! owner, 2026-10-03). Each phrase is derived here from its word's index in
//! the English list (`seed`), and `m15_offline_partition_seeds` checks it.
//! Keys sit at `m/Pr'/1'/j'` for seat j, as a device exports them.
//!
//! What this pins (TRACE M15 rows it prepares, not closes; the rows need the
//! devices): the create flags the script passes, the plates minted from the
//! `mk encode` call `create` prints, member / address / policy for (0, 0)
//! and a later member (`--beyond-horizon`), the Coldcard import descriptor
//! built from the policy (its address must be `mr`'s), the three Q13 cards
//! (`m15_signet_q13_pruned_addwait_multiseat`), the heir card with a near
//! `after()` lock (`m15_signet_rehearsal`), and the refusals the script's
//! review rounds hit. No network, no Core, no bash: it runs on every CI OS.
use crate::m11_common;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use m11_common::{all, card_set_id, code, has, mr, out, sc_at, scratch};
use miniscript::{Descriptor, DescriptorPublicKey};
use mr_codec::Network;
use mr_codec::layout::PURPOSE_NUMBER;
use mr_codec::seeds::{Seed, SeedLanguage};
use mr_codec::tree::NUMS_X_ONLY_HEX;
use std::process::Output;

/// A fixed signet tip (height, median time past) near the node's at writing.
pub(crate) const TIP: (u32, u32) = (324_700, 1_790_985_704);

/// The partition: (word, its index in the English list, seed letter).
pub(crate) const PARTITION: [(&str, u16, u8); 7] = [
    ("bacon", 138, b'B'),
    ("flag", 705, b'F'),
    ("gas", 768, b'G'),
    ("slice", 1627, b'M'),
    ("summer", 1737, b'N'),
    ("they", 1796, b'O'),
    ("zebra", 2044, b'P'),
];

/// The 24-word phrase of one word repeated: its entropy is the word's 11-bit
/// index 24 times, cut to 256 bits (the last 8 bits are the checksum).
pub(crate) fn seed(word: &str) -> Seed {
    let (_, index, _) = *PARTITION.iter().find(|p| p.0 == word).expect("word");
    let mut bits: Vec<bool> = Vec::with_capacity(264);
    for _ in 0..24 {
        bits.extend((0..11).rev().map(|b| (index >> b) & 1 == 1));
    }
    let entropy: Vec<u8> = bits[..256]
        .chunks(8)
        .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
        .collect();
    Seed::from_entropy(SeedLanguage::English, &entropy, "").expect("seed")
}

fn path(j: u8) -> DerivationPath {
    format!("m/{PURPOSE_NUMBER}'/1'/{j}'")
        .parse()
        .expect("path")
}

/// Seat j's device record `[fp/Pr'/1'/j']tpub` (`h` for hardened, as
/// `run.sh` writes it from `hwi getxpub`), from `word`'s seed.
pub(crate) fn record(word: &str, j: u8) -> (Fingerprint, Xpub, String) {
    let s = seed(word);
    let x = s.xpub_at(&path(j), Network::Signet).expect("xpub");
    let fp = s.master_fingerprint();
    (fp, x, format!("@{j}=[{fp}/{PURPOSE_NUMBER}h/1h/{j}h]{x}"))
}

fn tip() -> Vec<String> {
    vec![
        "--height".into(),
        TIP.0.to_string(),
        "--time".into(),
        TIP.1.to_string(),
    ]
}

/// `mr VERB --network signet ARGS… --height H --time T`.
fn run(verb: &str, args: &[String]) -> Output {
    let mut a = vec![verb.to_owned(), "--network".into(), "signet".into()];
    a.extend_from_slice(args);
    a.extend(tip());
    mr(&a)
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// A card made the way `run.sh`'s card stage makes it, with its plates.
pub(crate) struct Card {
    name: String,
    pub(crate) strings: Vec<String>,
    plates: String,
    /// Seat j's device record `[fp/Pr'/1'/j']tpub` (as `member --as policy`
    /// prints it), built by the test from the seat's own seed.
    seats: Vec<String>,
    /// The card's slot count S (a member's first chain is `2 * ((S + 16) *
    /// e + s)`, `create`'s room of 16 slots included).
    slots: u32,
    /// Each seat's kit-note `--seat-check` value, `@j=sc:…` (errata E57:
    /// the plates alone fill every seat, so `member` and `address` take
    /// them).
    checks: Vec<String>,
}

impl Card {
    /// `create` with the script's flags; then each `kit mk1 plate for seat
    /// @j:` line's `mk encode` call is checked against the seat's record and
    /// minted with mk-codec, as `mk encode` would.
    pub(crate) fn create(
        name: &str,
        words: &[&str],
        template: &[&str],
        roles: &[&str],
        extra: &[&str],
    ) -> Card {
        let recs: Vec<_> = words
            .iter()
            .enumerate()
            .map(|(j, w)| record(w, j as u8))
            .collect();
        let keys = scratch(
            &format!("m15-offline-{name}-keys.txt"),
            &recs.iter().fold(String::new(), |mut acc, r| {
                acc.push_str(&r.2);
                acc.push('\n');
                acc
            }),
        );
        let letters: Vec<String> = words
            .iter()
            .map(|w| char::from(PARTITION.iter().find(|p| p.0 == *w).expect("word").2).to_string())
            .collect();
        let mut a = strs(template);
        a.extend(strs(&[
            "--keys-file",
            &keys,
            "--no-other-cards-on-these-paths",
        ]));
        for r in roles {
            a.extend(strs(&["--role", r]));
        }
        a.extend(strs(&["--seat-map", &letters.join(",")]));
        a.extend(strs(extra));
        // These cards are the fold I identity vectors' (Δ 65,536, the input
        // of `scripts/fold-i-identity.py`) and `GOLDEN`'s: a preset run
        // without `--delta-blocks` makes a card of Δ 52,560 since W-14 stage
        // 2 (tag d), so a preset run here gives the Δ it always had.
        if template.contains(&"--scheme") && !extra.contains(&"--delta-blocks") {
            a.extend(strs(&["--delta-blocks", "65536"]));
        }
        let o = run("create", &a);
        code(&o, 0);
        let text = out(&o).replace("\r\n", "\n");
        let strings = card_strings(&text);
        assert!(!strings.is_empty(), "no card in:\n{text}");
        let mut plates = String::new();
        for (j, (fp, x, _)) in recs.iter().enumerate() {
            let line = text
                .lines()
                .find(|l| l.starts_with(&format!("kit mk1 plate for seat @{j}: `mk encode")))
                .unwrap_or_else(|| panic!("no kit plate line for seat @{j}:\n{text}"));
            let want = format!(
                "`mk encode --xpub {x} --origin-fingerprint {fp} --origin-path \"m/{PURPOSE_NUMBER}'/1'/{j}'\" --policy-id-stub "
            );
            assert!(line.contains(&want), "seat @{j}: {line}\nwant {want}");
            let stub_hex = line
                .split("--policy-id-stub ")
                .nth(1)
                .and_then(|r| r.split('`').next())
                .expect("stub");
            assert!(
                stub_hex.len() == 8 && stub_hex.bytes().all(|b| b.is_ascii_hexdigit()),
                "seat @{j}: stub is 8 hex characters, got {stub_hex:?}"
            );
            let stub: [u8; 4] = (0..4)
                .map(|i| u8::from_str_radix(&stub_hex[2 * i..2 * i + 2], 16).expect("hex"))
                .collect::<Vec<_>>()
                .try_into()
                .expect("4 bytes");
            let kc = mk_codec::KeyCard::new(vec![stub], Some(*fp), path(j as u8), *x);
            plates.push_str(&format!(
                "@{j}={}\n",
                mk_codec::encode(&kc).expect("mk1").join(" ")
            ));
        }
        let plates = scratch(&format!("m15-offline-{name}-plates.txt"), &plates);
        let seats = recs
            .iter()
            .enumerate()
            .map(|(j, (fp, x, _))| format!("[{fp}/{PURPOSE_NUMBER}'/1'/{j}']{x}"))
            .collect();
        // classic is 16 rows plus slot 0 (chain <66;67> for (1, 0) with the
        // 16 slots of room); --reorder-slot
        // adds one; a rows file here holds one row.
        let slots = if extra.contains(&"--slots") {
            2
        } else if extra.contains(&"classic") {
            17 + u32::from(extra.contains(&"--reorder-slot"))
        } else {
            1
        };
        // Each value over every seat's key (journeys r7 R7-2).
        let id = card_set_id(&strings);
        let xs: Vec<bitcoin::bip32::Xpub> = recs.iter().map(|(_, x, _)| *x).collect();
        let checks = (0..xs.len())
            .map(|j| format!("@{j}={}", sc_at(&id, j as u8, &xs)))
            .collect();
        Card {
            name: name.into(),
            strings,
            plates,
            seats,
            slots,
            checks,
        }
    }

    /// `VERB CARD --keys-file PLATES --epoch e --slot s REST…`.
    fn member_run(&self, verb: &str, e: u32, s: u32, rest: &[&str]) -> Output {
        let mut a = self.strings.clone();
        a.extend(strs(&[
            "--keys-file",
            &self.plates,
            "--epoch",
            &e.to_string(),
            "--slot",
            &s.to_string(),
        ]));
        for c in &self.checks {
            a.extend(strs(&["--seat-check", c]));
        }
        a.extend(strs(rest));
        run(verb, &a)
    }

    /// Receive or change address `index` of member (e, s).
    pub(crate) fn address(
        &self,
        e: u32,
        s: u32,
        index: u32,
        change: bool,
        hand: &[&str],
    ) -> String {
        let i = index.to_string();
        let mut rest = vec!["--index", &i];
        if change {
            rest.push("--change");
        }
        rest.extend_from_slice(hand);
        let o = self.member_run("address", e, s, &rest);
        code(&o, 0);
        let kind = if change { "change" } else { "receive" };
        // Plan D9 (c): the display id inside the parenthesis, the address
        // after "): ".
        let prefix = format!("address ({kind}, index {index}, shape 0 (id ");
        out(&o)
            .lines()
            .find_map(|l| {
                l.trim_end()
                    .strip_prefix(&prefix)
                    .and_then(|r| r.split_once("): "))
                    .map(|(_, a)| a.to_owned())
            })
            .unwrap_or_else(|| panic!("no {kind} address in:\n{}", all(&o)))
    }

    /// The policy (template, key records) of member (e, s), and the Coldcard
    /// import descriptor `run.sh` builds from it (each `@i/` replaced by
    /// `record_i/`). Each printed key must be its seat's record as the test
    /// built it from the seed (a `tr()` template's `@0` is the internal key,
    /// so seats start at `@1` there), and the descriptor's receive and change
    /// address 0 (miniscript) must be `mr address`'s.
    pub(crate) fn policy(&self, e: u32, s: u32, hand: &[&str]) -> (String, Vec<String>) {
        let mut rest = vec!["--as", "policy"];
        rest.extend_from_slice(hand);
        let o = self.member_run("member", e, s, &rest);
        code(&o, 0);
        let text = out(&o);
        let template = text
            .lines()
            .find_map(|l| {
                l.trim_end()
                    .strip_prefix("policy template: ")
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| panic!("no policy template:\n{text}"));
        let keys: Vec<String> = text
            .lines()
            .filter_map(|l| l.trim_end().strip_prefix("policy key @").map(str::to_owned))
            .collect();
        let mut desc = template.clone();
        for k in keys.iter().rev() {
            let (i, rec) = k.split_once(": ").expect("key line");
            desc = desc.replace(&format!("@{i}/"), &format!("{rec}/"));
        }
        assert!(
            !desc.contains('@'),
            "{}: unsubstituted placeholder in {desc}",
            self.name
        );
        let offset = usize::from(template.starts_with("tr(@0/"));
        for k in &keys {
            let (i, rec) = k.split_once(": ").expect("key line");
            let i: usize = i.parse().expect("key index");
            if i < offset {
                // tr(): `@0` is the internal key: no origin, not a seat, and the
                // BIP-341 NUMS point (nobody holds its secret).
                assert!(!rec.starts_with('['), "{}: internal key {rec}", self.name);
                assert!(
                    !self.seats.iter().any(|r| r.ends_with(rec)),
                    "{}",
                    self.name
                );
                let x: Xpub = rec.parse().expect("internal key xpub");
                assert_eq!(
                    x.public_key.x_only_public_key().0.to_string(),
                    NUMS_X_ONLY_HEX,
                    "{}: the internal key is the NUMS point",
                    self.name
                );
            }
            if i >= offset {
                assert_eq!(
                    rec,
                    self.seats[i - offset],
                    "{}: policy key @{i} is not seat {}'s record",
                    self.name,
                    i - offset
                );
            }
        }
        // Every card here is made by `create`, which reserves 16 slots of
        // room (spec §3 *Shapes*; plan fold I D8): S_total = S + 16, and
        // member (e, s) is at c = 2·(S_total·e + s).
        let chain = 2 * ((self.slots + 16) * e + s);
        assert!(
            template.contains(&format!("/<{};{}>/*", chain, chain + 1)),
            "{}: member ({e}, {s}) is at chain pair <{chain};{}> in {template}",
            self.name,
            chain + 1
        );
        let d: Descriptor<DescriptorPublicKey> =
            desc.parse().unwrap_or_else(|e| panic!("{desc}: {e}"));
        let singles = d.into_single_descriptors().expect("multipath");
        assert_eq!(singles.len(), 2, "{}: one <M;N> pair", self.name);
        for (chain, change) in [(0, false), (1, true)] {
            let a = singles[chain]
                .derive_at_index(0)
                .expect("index 0")
                .address(miniscript::bitcoin::Network::Signet)
                .expect("address")
                .to_string();
            assert_eq!(
                a,
                self.address(e, s, 0, change, hand),
                "{}: Coldcard file vs mr (change: {change})",
                self.name
            );
        }
        (template, keys)
    }

    /// `member --for-spend` succeeds and prints importdescriptors JSON.
    fn for_spend(&self, e: u32, s: u32, hand: &[&str]) {
        let mut rest = vec!["--for-spend"];
        rest.extend_from_slice(hand);
        let o = self.member_run("member", e, s, &rest);
        code(&o, 0);
        let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("importdescriptors JSON");
        assert_eq!(
            v.as_array().map(Vec::len),
            Some(2),
            "{}: receive and change",
            self.name
        );
        // run.sh's display stage: Core derives the address from the import
        // descriptor, here miniscript from `desc` (checksum stripped).
        for (i, change) in [false, true].into_iter().enumerate() {
            assert_eq!(v[i]["internal"], change, "{}: internal flag", self.name);
            let desc = v[i]["desc"].as_str().expect("desc");
            let d: Descriptor<DescriptorPublicKey> = desc
                .split('#')
                .next()
                .expect("desc")
                .parse()
                .unwrap_or_else(|e| panic!("{desc}: {e}"));
            let a = d
                .derive_at_index(0)
                .expect("index 0")
                .address(miniscript::bitcoin::Network::Signet)
                .expect("address")
                .to_string();
            assert_eq!(
                a,
                self.address(e, s, 0, change, hand),
                "{}: import JSON entry {i} (change: {change})",
                self.name
            );
        }
    }
}

/// The card strings under `card:` or `card (N chunks):`.
fn card_strings(text: &str) -> Vec<String> {
    let mut on = false;
    let mut v = Vec::new();
    for l in text.lines() {
        let t = l.trim();
        if !on {
            on = l == "card:" || (l.starts_with("card (") && l.ends_with(" chunks):"));
            continue;
        }
        // The strings are the indented lines under the heading: a sealed
        // heir's bag label further down names "the mr1 card" (spec PR 31,
        // §5c L6800-L6805).
        if t.is_empty() || !l.starts_with("  ") {
            break;
        }
        v.extend(
            t.split_whitespace()
                .filter(|w| w.starts_with("mr1"))
                .map(str::to_owned),
        );
    }
    v
}

pub(crate) const OWNER_HEIR: [&str; 2] = ["owner=creator:B", "heir=heir:P"];

/// (case, member, receive 0, change 0): the addresses the rehearsal funds.
type Golden = (&'static str, &'static str, &'static str, &'static str);

/// Pinned from `mr` at 7a06160, re-pinned by the spec PR 34/35 build (the
/// keys at the purpose number 270028', spec PR 35), by the spec PR 39
/// build (`q13-addwait` only: the added wait's cheapest form, written
/// `andor(pk(@0),older(3),…)`, a new script, spec §5a), and by fold I's
/// FI-1 (the two `1:0` rows only: `create` reserves 16 slots of room, so
/// member (1, 0) moves to chain 2·(S + 16), 66 and 68, the values
/// `scripts/fold-i-identity.py` computes; each address derived by
/// `fi_card_create_epoch1_chain_moves_by_room` with miniscript from the
/// template at `/<c;c+1>/*`). Every member here also goes through
/// `Card::policy`, which checks the printed keys against the test's own
/// records and derives receive and change address 0 with miniscript.
pub(crate) const GOLDEN: &[Golden] = &[
    (
        "owner-heir",
        "0:0",
        "tb1qpa9tgjmjwlauwrnny0c5g5am9xgxmcznk4pgyx5pav2gavml3tlstfsw2n",
        "tb1q5nr3sedf2y56hzvylf9kcrgdnyg0hzgtgeqel2nl3ttvn4qxa77saxhleq",
    ),
    (
        "owner-heir",
        "1:0",
        "tb1qwdxdwjntty0agkkjmz2w7k6crjzl5payztgcfaen9nshynnl7ktsfr0yku",
        "tb1qdy24e6vcq58k3pv6j27v3y94sd95d9meuhgwjrya5zyf9cqzq7wq9a66pp",
    ),
    (
        "owner-heir-tr",
        "0:0",
        "tb1pwckdgdt5agnv4cvydrl9m6zuzqwntv923p64ejxxp4wjjy260lwqaykkjk",
        "tb1pghpvg78y0zphvqeeccmukmv7dsgyww5udntmcpz7juxzgkfn3p4ss32jns",
    ),
    (
        "2of3-heir",
        "0:0",
        "tb1q0ydxqjrc4zmzmk50cqu3z9038auy3l3wkfhvghqdn0cvu3p45a5s6f2gj6",
        "tb1q06vq603w6254m4vuhe78rkt9suwvmnwvf46w0fsx37gldzmcpt3q5neq68",
    ),
    (
        "3of5-2heirs",
        "0:0",
        "tb1qp6eeawmaz2y6ke7pfqp4ft2wwr5pplu2hgt35vz99xer8l099sasjjqkfj",
        "tb1qddq4qnxgcl84y45vdz0072mcwlf95afu4ce8l3fav48m40afdpdqg9r5t7",
    ),
    (
        "3of5-2heirs",
        "1:0",
        "tb1qe6vqq3snr5m5pg2k3mjdf2gwe34xz5zeevkesvaydvrmvyvrs5ts9jd9dh",
        "tb1qtrzv77c6nksnaa3r0n7qrfcttyvqkt28kx9m6ckj07qj6yhevvuqyyll4t",
    ),
    (
        "q13-pruned",
        "0:1",
        "tb1qcfa0tkq9re5puqnjnlfqwwngtqquvaahn980h782wgvfcxumeh9sn6hd2w",
        "tb1qyc0y08t22uzu5efrkyqnwepkuccck5hpxu6fnlavpp667j42d06qzm2k64",
    ),
    (
        "q13-addwait",
        "0:1",
        "tb1q5yg3d8hns2x6ch0qpfe73hkusg2tyrc807gg75kwlxkl84husguq46xl85",
        "tb1qmf9hr5m24cmpdt6pu3kayaqfhc7nefqnjs2n7z0eeafgnar30tjsz8ylue",
    ),
    (
        "q13-twoseat",
        "0:1",
        "tb1qg6wfe9ewhepkwcr34ypm22lxksy48ml0fx4ctmktewpafgv3nmmqam4qsx",
        "tb1qd6zchr5uwm7e6uucsumjv9m8dyxgfkew3h99m4d7w29y3yrfrz0sc2p9va",
    ),
    (
        "heir",
        "0:0",
        "tb1qlrs8ewx0vfnxxmf99gynfg000jnhq2ax9d6m9am87y6kkzvzp5kq6sun6v",
        "tb1q9a7p2m8pjsthfjgal4efzmksx8hz5p35ezanmdmhsrk8d55kdnyqdv9gmf",
    ),
];

#[test]
fn m15_offline_partition_seeds() {
    for (w, _, letter) in PARTITION {
        let s = seed(w);
        assert_eq!(
            s.words_text().as_str(),
            vec![w; 24].join(" "),
            "{w}: a valid single-word phrase"
        );
        assert_eq!(s.letter(), letter - b'A', "{w}: seed letter (0 = A)");
    }
}

#[test]
fn m15_offline_presets_and_q13() {
    let got = presets_and_q13();
    let want: Vec<(String, String, String, String)> = GOLDEN
        .iter()
        .map(|g| (g.0.into(), g.1.into(), g.2.into(), g.3.into()))
        .collect();
    assert_eq!(got, want, "pinned rehearsal addresses");
}

/// Every rehearsal member `m15_offline_presets_and_q13` pins, as (case,
/// member, receive 0, change 0), each checked on the way as that test
/// checks it.
pub(crate) fn presets_and_q13() -> Vec<(String, String, String, String)> {
    let mut got: Vec<(String, String, String, String)> = Vec::new();
    let mut note = |case: &str, c: &Card, e: u32, s: u32, hand: &[&str]| {
        c.for_spend(e, s, hand);
        got.push((
            case.into(),
            format!("{e}:{s}"),
            c.address(e, s, 0, false, hand),
            c.address(e, s, 0, true, hand),
        ));
    };
    let classic = ["--preset", "classic"];

    // owner-heir: (0, 0), then (1, 0) beyond the heir's default scan.
    let oh = Card::create(
        "oh",
        &["bacon", "zebra"],
        &["--scheme", "owner-heir"],
        &OWNER_HEIR,
        &classic,
    );
    for (e, s, hand) in [(0, 0, &[][..]), (1, 0, &["--beyond-horizon"][..])] {
        let (t, k) = oh.policy(e, s, hand);
        assert!(t.starts_with("wsh(or_d(pk(@0/<"), "{t}");
        assert_eq!(k.len(), 2);
        note("owner-heir", &oh, e, s, hand);
    }
    let o = oh.member_run("address", 1, 0, &["--index", "0"]);
    code(&o, 8);
    has(&o, "beyond the heir's default scan");

    let tr = Card::create(
        "tr",
        &["bacon", "zebra"],
        &["--scheme", "owner-heir-tr"],
        &OWNER_HEIR,
        &classic,
    );
    let (t, k) = tr.policy(0, 0, &[]);
    assert!(
        t.starts_with("tr(@0/<0;1>/*,"),
        "the internal key is policy key @0: {t}"
    );
    assert_eq!(k.len(), 3, "the internal key, then the two seats: {k:?}");
    note("owner-heir-tr", &tr, 0, 0, &[]);

    let p23 = Card::create(
        "p23",
        &["bacon", "flag", "gas", "zebra"],
        &["--scheme", "2of3-heir"],
        &["owner=creator:B,F,G", "heir=heir:P"],
        &classic,
    );
    assert_eq!(p23.policy(0, 0, &[]).1.len(), 4);
    note("2of3-heir", &p23, 0, 0, &[]);

    let p35 = Card::create(
        "p35",
        &["bacon", "flag", "gas", "slice", "summer", "they", "zebra"],
        &["--scheme", "3of5-2heirs"],
        &[
            "owner=creator:B,F,G",
            "cosigner4=cosigner:M",
            "cosigner5=cosigner:N",
            "heir1=heir:O",
            "heir2=heir:P",
        ],
        &["--preset", "classic", "--reorder-slot"],
    );
    assert_eq!(p35.policy(0, 0, &[]).1.len(), 7);
    note("3of5-2heirs", &p35, 0, 0, &[]);
    p35.policy(1, 0, &["--beyond-horizon"]);
    note("3of5-2heirs", &p35, 1, 0, &["--beyond-horizon"]);

    // Q13: slot 0 is implicit, so a rows file holds slot 1's row only.
    let pruned_rows = scratch("m15-offline-pruned.txt", "keep off\n");
    let pruned = Card::create(
        "pruned",
        &["bacon", "zebra"],
        &["--scheme", "owner-heir"],
        &OWNER_HEIR,
        &["--slots", &pruned_rows],
    );
    let (t, k) = pruned.policy(0, 1, &[]);
    assert_eq!(t, "wsh(pk(@0/<2;3>/*))", "the heir branch is removed");
    assert_eq!(k.len(), 1, "only the owner's key is in the pruned member");
    note("q13-pruned", &pruned, 0, 1, &[]);

    let addwait_rows = scratch("m15-offline-addwait.txt", "add-wait:3 keep\n");
    let lockup = ["--lockup-slot"];
    let addwait = Card::create(
        "addwait",
        &["bacon", "zebra"],
        &["--scheme", "owner-heir"],
        &OWNER_HEIR,
        &["--slots", &addwait_rows, "--lockup-slot"],
    );
    let (t, _) = addwait.policy(0, 1, &lockup);
    assert!(
        t.contains("older(3)"),
        "the owner's path waits 3 blocks: {t}"
    );
    let o = addwait.member_run("address", 0, 1, &["--index", "0"]);
    code(&o, 8);
    has(&o, "slot 1 is a lock-up");
    note("q13-addwait", &addwait, 0, 1, &lockup);

    let twoseat = Card::create(
        "twoseat",
        &["bacon", "bacon", "gas", "zebra"],
        &["--scheme", "2of3-heir"],
        &["owner=creator:B,G", "heir=heir:P"],
        &["--preset", "classic", "--same-seed"],
    );
    let (_, k) = twoseat.policy(0, 1, &[]);
    let fp0 = seed("bacon").master_fingerprint().to_string();
    assert_eq!(
        k.iter().filter(|r| r.contains(&format!("[{fp0}/"))).count(),
        2,
        "one seed in two seats: {k:?}"
    );
    note("q13-twoseat", &twoseat, 0, 1, &[]);

    // The heir card: a deadline 20 blocks past the tip, reachable on signet.
    let l = TIP.0 + 20;
    let tmpl = format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),after({l}))))");
    let deadline = ["--accept-deadline"];
    let heir = Card::create(
        "heir",
        &["bacon", "zebra"],
        &[tmpl.as_str()],
        &OWNER_HEIR,
        &[
            "--preset",
            "none",
            "--delta-blocks",
            "16384",
            "--small-delta",
        ],
    );
    let (t, _) = heir.policy(0, 0, &deadline);
    assert!(t.contains(&format!("after({l})")), "{t}");
    let o = heir.member_run("address", 0, 0, &["--index", "0"]);
    code(&o, 8);
    has(&o, "closer than --min-lead");
    note("heir", &heir, 0, 0, &deadline);

    got
}

/// The two `create` cards whose epoch-1 `GOLDEN` rows FI-1 moves (plan
/// §3 FI-1 "Addresses"): (scratch name, identity-vector name, words,
/// template, roles, table), as `m15_offline_presets_and_q13` makes them.
#[allow(clippy::type_complexity)]
pub(crate) const MOVED: [(&str, &str, &[&str], &[&str], &[&str], &[&str]); 2] = [
    (
        "oh",
        "m15-owner-heir",
        &["bacon", "zebra"],
        &["--scheme", "owner-heir"],
        &OWNER_HEIR,
        &["--preset", "classic"],
    ),
    (
        "p35",
        "m15-3of5-2heirs",
        &["bacon", "flag", "gas", "slice", "summer", "they", "zebra"],
        &["--scheme", "3of5-2heirs"],
        &[
            "owner=creator:B,F,G",
            "cosigner4=cosigner:M",
            "cosigner5=cosigner:N",
            "heir1=heir:O",
            "heir2=heir:P",
        ],
        &["--preset", "classic", "--reorder-slot"],
    ),
];

/// Receive (or change) address 0 of `template` (a `member --as policy`
/// template) with its keys `keys` (`i: record` lines) and every `/<x;y>/*`
/// written `/<c;c+1>/*` by the caller's chain `c`, derived with miniscript.
pub(crate) fn derive(template: &str, keys: &[String], c: u32, change: bool) -> String {
    let mut desc = String::new();
    let mut rest = template;
    while let Some(at) = rest.find("/<") {
        desc.push_str(&rest[..at]);
        let end = rest[at..].find(">/*").expect("a <M;N> pair") + at + 3;
        desc.push_str(&format!("/<{c};{}>/*", c + 1));
        rest = &rest[end..];
    }
    desc.push_str(rest);
    for k in keys.iter().rev() {
        let (i, rec) = k.split_once(": ").expect("key line");
        desc = desc.replace(&format!("@{i}/"), &format!("{rec}/"));
    }
    let d: Descriptor<DescriptorPublicKey> = desc.parse().unwrap_or_else(|e| panic!("{desc}: {e}"));
    let singles = d.into_single_descriptors().expect("multipath");
    singles[usize::from(change)]
        .derive_at_index(0)
        .expect("index 0")
        .address(miniscript::bitcoin::Network::Signet)
        .expect("address")
        .to_string()
}

/// The refusals `run.sh`'s review rounds hit, kept as `mr`'s contract.
#[test]
fn m15_offline_refusals() {
    // A device record at the wrong account (seat @1 at account 0).
    let (_, _, r0) = record("bacon", 0);
    let (fp, x, _) = record("zebra", 0);
    let keys = scratch(
        "m15-offline-wrong-account.txt",
        &format!("{r0}\n@1=[{fp}/{PURPOSE_NUMBER}h/1h/0h]{x}\n"),
    );
    let mut a = strs(&[
        "--scheme",
        "owner-heir",
        "--keys-file",
        &keys,
        "--no-other-cards-on-these-paths",
    ]);
    for r in OWNER_HEIR {
        a.extend(strs(&["--role", r]));
    }
    a.extend(strs(&["--seat-map", "B,P", "--preset", "classic"]));
    let o = run("create", &a);
    code(&o, 2);
    has(&o, "not at this seat's path");

    // member and address take plates, not records.
    let oh = Card::create(
        "refusals",
        &["bacon", "zebra"],
        &["--scheme", "owner-heir"],
        &OWNER_HEIR,
        &["--preset", "classic"],
    );
    let recs = scratch(
        "m15-offline-records.txt",
        &format!("{}\n{}\n", record("bacon", 0).2, record("zebra", 1).2),
    );
    let mut a = oh.strings.clone();
    a.extend(strs(&[
        "--keys-file",
        &recs,
        "--epoch",
        "0",
        "--slot",
        "0",
        "--for-spend",
    ]));
    let o = run("member", &a);
    code(&o, 2);
    has(&o, "takes mk1 plates as keys");

    // A rows file whose first row repeats slot 0 is refused.
    let rows = scratch("m15-offline-keep-keep.txt", "keep keep\n");
    let mut a = strs(&[
        "--scheme",
        "owner-heir",
        "--keys-file",
        &recs,
        "--no-other-cards-on-these-paths",
    ]);
    for r in OWNER_HEIR {
        a.extend(strs(&["--role", r]));
    }
    a.extend(strs(&["--seat-map", "B,P", "--slots", &rows]));
    let o = run("create", &a);
    code(&o, 2);
    has(&o, "all keep");
}
