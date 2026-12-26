//! What a plate names, on random Refugiums: every printed `mk encode` line is
//! run, and every tie and address is compared with md's, which gets the
//! templates as they were typed and the keys, never `mr`'s card. Public test
//! seeds, testnet only.
//!
//! Each card is then given to `mr verify` with plates that are right, missing,
//! swapped, doubled, untied, relabelled, or another Refugium's of the same
//! shapes, and in a chain with the plates of the card before it. What `verify`
//! must say of them is worked out here once more, from md's ties alone
//! ([`judge`]).
//!
//! A second run draws addenda, with and without a new seat, and holds
//! `create`'s warning on them to the printed checks of the kits; `MR_TIE_ADDENDA` sets their
//! number.
//!
//! `MR_TIE_CASES` sets the number of cards and `MR_TIE_SEED` the generator's
//! seed; with `MR_TIE_CORE` a `bitcoin-cli` command line, up to
//! `MR_TIE_CORE_CASES` shapes are also compared with Bitcoin Core. Without md
//! the ties and addresses come from md-codec, in this process.

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, Output};

use mr_codec::corpus_m10a::SeedSpec;

use crate::fj1_common as c;
use crate::m11_common::{all, err, mr, out};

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
    /// True `p` times in 100.
    fn pct(&mut self, p: usize) -> bool {
        self.below(100) < p
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// The scripts a shape is drawn from, `A` to `D` its seats.
const SHAPES: &[&str] = &[
    "wsh(multi(2,A,B))",
    "wsh(multi(1,A,B))",
    "wsh(sortedmulti(2,A,B))",
    "sh(wsh(sortedmulti(2,A,B)))",
    "sh(sortedmulti(2,A,B))",
    "wsh(or_d(pk(A),and_v(v:pk(B),older(52560))))",
    "wsh(or_d(pk(A),and_v(v:pkh(B),after(1260000))))",
    "wsh(andor(pk(A),older(1008),pk(B)))",
    "tr(A,and_v(v:pk(B),older(52560)))",
    "tr(A,pk(B))",
    "wsh(multi(2,A,B,C))",
    "wsh(sortedmulti(2,A,B,C))",
    "wsh(sortedmulti(3,A,B,C))",
    "sh(wsh(multi(2,A,B,C)))",
    "tr(A,sortedmulti_a(2,B,C))",
    "tr(A,multi_a(2,B,C))",
    "tr(A,{and_v(v:pk(B),older(1008)),and_v(v:pk(C),older(52560))})",
    "wsh(or_d(multi(2,A,B),and_v(v:pkh(C),older(52560))))",
    "wsh(or_d(pk(A),and_v(v:multi(2,B,C),older(4032))))",
    "wsh(sortedmulti(2,A,B,C,D))",
    "wsh(multi(3,A,B,C,D))",
    "wsh(or_d(multi(2,A,B),and_v(v:multi(2,C,D),older(52560))))",
    "tr(A,sortedmulti_a(2,B,C,D))",
];

/// A shape: its script and the card seat of each of its letters.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Shape {
    script: &'static str,
    seats: Vec<u8>,
}

impl Shape {
    /// The script with `f(letter's place, card seat)` for each letter.
    fn text(&self, f: &dyn Fn(usize, u8) -> String) -> String {
        let mut t = String::new();
        let b = self.script.as_bytes();
        for (at, ch) in self.script.char_indices() {
            let alone = |i: Option<&u8>| i.is_none_or(|x| !x.is_ascii_alphanumeric());
            let lone = alone(at.checked_sub(1).and_then(|i| b.get(i))) && alone(b.get(at + 1));
            if ('A'..='D').contains(&ch) && lone {
                let j = usize::from(ch as u8 - b'A');
                t.push_str(&f(j, self.seats[j]));
            } else {
                t.push(ch);
            }
        }
        t
    }
}

/// The seats of a sorted multisig, all but a taproot key before it, in order.
impl Shape {
    fn ordered(&self) -> Shape {
        let mut s = self.clone();
        if s.script.contains("sortedmulti") {
            s.seats[usize::from(s.script.starts_with("tr("))..].sort_unstable();
        }
        s
    }
}

fn arity(script: &str) -> usize {
    ('A'..='D').filter(|l| script.contains(*l)).count()
}

/// The key at a seat: its holder's seed and its key round.
#[derive(Clone, Debug)]
struct Holder {
    seed: SeedSpec,
    round: u32,
}

/// The holders of a card's seats, by card seat.
type Holders = BTreeMap<u8, Holder>;

fn record(h: &Holder, seat: u8) -> String {
    c::record_at(&h.seed.seed().expect("seed"), seat, h.round)
}

fn seed_letter(h: &Holder) -> char {
    char::from(b'A' + h.seed.seed().expect("seed").letter())
}

/// What md says of a shape with every key.
#[derive(Clone, Debug)]
struct Wallet {
    tie: String,
    /// Receive 0, receive 1, change 0, change 1 on the shape's own chains.
    addresses: Vec<String>,
    /// Its descriptor on those chains, for Bitcoin Core: receive and change.
    descriptors: [String; 2],
}

fn md(args: &str) -> Option<String> {
    let bin =
        crate::jf8_pr64::tool_bin("MR_TEST_MD_BIN", "/scratch/cache/ci-tools/bin/md", "md-cli")?;
    let (rc, stdout, stderr) = crate::jf8_pr64::run_tool(&bin, &format!("md {args}"));
    assert_eq!(rc, 0, "md {args}: {stderr}");
    Some(stdout)
}

/// The wallet of `shape`, the card's shape `k`, with `keys`, or `None` when a
/// key is missing.
fn wallet(shape: &Shape, k: usize, keys: &Holders) -> Option<Wallet> {
    let recs: Vec<String> = shape
        .seats
        .iter()
        .map(|i| keys.get(i).map(|h| record(h, *i)))
        .collect::<Option<_>>()?;
    let typed = |chains: &str| {
        shape.text(&|j, i| format!("@{j}/{}/{chains}/*", &c::path(i, keys[&i].round)[2..]))
    };
    let flags: String = recs
        .iter()
        .enumerate()
        .map(|(j, r)| format!(" --key \"@{j}={r}\""))
        .collect::<Vec<_>>()
        .concat();
    let own = format!("<{};{}>", 2 * k, 2 * k + 1);
    let descriptors =
        [2 * k, 2 * k + 1].map(|ch| shape.text(&|j, _| format!("{}/{ch}/*", recs[j])));
    let bare: String = recs
        .iter()
        .enumerate()
        .map(|(j, r)| format!(" --key @{j}={}", c::xpub_of(r)))
        .collect::<Vec<_>>()
        .concat();
    let (tie, addresses) = if let Some(card) = md(&format!(
        "encode \"{}\"{bare} --network testnet",
        typed("<0;1>")
    )) {
        let strings: Vec<String> = card
            .split_whitespace()
            .filter(|w| w.starts_with("md1"))
            .map(str::to_owned)
            .collect();
        let read = md(&format!("inspect {} --json", strings.join(" "))).expect("md");
        let v: serde_json::Value = serde_json::from_str(&read).expect("JSON");
        let tie = v["wallet_tie"]
            .as_str()
            .unwrap_or_else(|| panic!("no tie: {read}"))
            .to_owned();
        let mut a = Vec::new();
        for chain in [0, 1] {
            let t = md(&format!(
                "address --template \"{}\"{flags} --network testnet --chain {chain} --count 2",
                typed(&own)
            ))
            .expect("md");
            a.extend(
                t.split_whitespace()
                    .filter(|w| ["tb1", "2", "m", "n"].iter().any(|p| w.starts_with(p)))
                    .filter(|w| w.len() > 25)
                    .map(str::to_owned),
            );
        }
        (tie, a)
    } else {
        in_process(&descriptors, shape, &recs)
    };
    assert_eq!(addresses.len(), 4, "{shape:?}: {addresses:?}");
    Some(Wallet {
        tie,
        addresses,
        descriptors,
    })
}

/// [`wallet`]'s two values without md: rust-miniscript's addresses, and the
/// tie of the descriptor's scripts as the mk1 format defines it.
fn in_process(own: &[String; 2], shape: &Shape, recs: &[String]) -> (String, Vec<String>) {
    use bitcoin::hashes::{Hash, sha256};
    use miniscript::{Descriptor, DescriptorPublicKey};
    use std::str::FromStr;
    let at = |d: &str, i: u32| {
        Descriptor::<DescriptorPublicKey>::from_str(d)
            .expect("a descriptor")
            .derive_at_index(i)
            .expect("an index")
    };
    let mut addresses = Vec::new();
    for d in own {
        for i in [0, 1] {
            addresses.push(
                at(d, i)
                    .address(bitcoin::Network::Testnet)
                    .expect("an address")
                    .to_string(),
            );
        }
    }
    let mut h = b"mk1 wallet tie".to_vec();
    h.push(2);
    for ch in [0, 1] {
        let d = tie_descriptor(shape, recs, ch);
        let s = Descriptor::<miniscript::DefiniteDescriptorKey>::from_str(&d)
            .expect("a descriptor")
            .script_pubkey();
        h.extend(compact(s.len()));
        h.extend(s.as_bytes());
    }
    let keys: BTreeSet<Vec<u8>> = recs
        .iter()
        .map(|r| {
            let x = bitcoin::bip32::Xpub::from_str(&c::xpub_of(r)).expect("xpub");
            [&x.chain_code.to_bytes()[..], &x.public_key.serialize()[..]].concat()
        })
        .collect();
    h.push(keys.len() as u8);
    for k in &keys {
        h.extend(k);
    }
    let t = sha256::Hash::hash(&h).to_byte_array();
    (
        mr_codec::ties::tie_hex(&[t[0], t[1], t[2], t[3]]),
        addresses,
    )
}

/// A script's length as the tie's hash writes it.
fn compact(n: usize) -> Vec<u8> {
    bitcoin::consensus::encode::serialize(&bitcoin::VarInt(n as u64))
}

/// The script a tie hashes on chain `ch`: each key at index 0, the keys of a
/// sorted multisig at index 1, in the ascending order they have there.
fn tie_descriptor(shape: &Shape, recs: &[String], ch: u32) -> String {
    use bitcoin::bip32::{ChildNumber, Xpub};
    use std::str::FromStr;
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let sorted = shape.script.contains("sortedmulti");
    let xonly = shape.script.starts_with("tr(");
    let internal = usize::from(xonly && sorted);
    let child = |j: usize| {
        let i = u32::from(sorted && j >= internal);
        let x = Xpub::from_str(&c::xpub_of(&recs[j])).expect("xpub");
        let step = |n| ChildNumber::from_normal_idx(n).expect("an index");
        let k = x
            .derive_pub(&secp, &[step(ch), step(i)])
            .expect("child")
            .public_key;
        if xonly {
            k.x_only_public_key().0.to_string()
        } else {
            k.to_string()
        }
    };
    let mut keys: Vec<String> = (0..recs.len()).map(child).collect();
    if sorted {
        keys[internal..].sort();
    }
    let t = shape.text(&|j, _| keys[j].clone());
    t.replace("sortedmulti", "multi")
}

/// An mk1 plate as a run gets it.
#[derive(Clone, Debug)]
struct Plate {
    seat: u8,
    round: u32,
    ties: BTreeSet<String>,
    value: String,
    /// Its key: its record's xpub.
    key: String,
}

/// The plate that the printed command `cmd` makes, under mk where it is.
fn cut(cmd: &str, seat: u8, round: u32) -> Plate {
    let words = c::shell_words(cmd);
    let after = |f: &str| {
        words
            .iter()
            .zip(&words[1..])
            .filter(|(w, _)| *w == f)
            .map(|(_, v)| v.clone())
            .collect::<Vec<_>>()
    };
    let ties = after("--tie");
    assert_eq!(
        words.iter().filter(|w| *w == "--untied").count(),
        usize::from(ties.is_empty()),
        "{cmd}"
    );
    assert_eq!(after("--origin-path"), [c::path(seat, round)], "{cmd}");
    let value = crate::jf8_b_advice::follow(cmd);
    let read = mk_codec::decode(&value.split(' ').collect::<Vec<_>>()).expect("mk1");
    let on: BTreeSet<String> = read
        .wallet_ties
        .iter()
        .map(mr_codec::ties::tie_hex)
        .collect();
    assert_eq!(on, ties.into_iter().collect(), "{cmd}");
    Plate {
        seat,
        round,
        ties: on,
        value,
        key: after("--xpub")[0].clone(),
    }
}

/// `cmd` with other ties: `--untied` for none.
fn relabel(cmd: &str, ties: &[&str]) -> String {
    let words = cmd.split(' ').collect::<Vec<_>>();
    let mut o = Vec::new();
    let mut skip = false;
    for w in words {
        if skip {
            skip = false;
        } else if w == "--tie" {
            skip = true;
        } else if w != "--untied" {
            o.push(w.to_owned());
        }
    }
    if ties.is_empty() {
        o.push("--untied".to_owned());
    }
    for t in ties {
        o.push(format!("--tie {t}"));
    }
    o.join(" ")
}

/// A Refugium that `mr create` made.
struct Refugium {
    made: c::Made,
    shapes: Vec<Shape>,
    keys: Holders,
    wallets: Vec<Wallet>,
    /// The seats whose keys the card carries.
    keyed: BTreeSet<u8>,
    /// The printed command of each seat that has a plate.
    lines: BTreeMap<u8, String>,
}

impl Refugium {
    fn new(made: c::Made, shapes: Vec<Shape>, keys: Holders) -> Self {
        let wallets = shapes
            .iter()
            .enumerate()
            .map(|(k, s)| wallet(s, k, &keys).expect("every key"))
            .collect();
        let mut lines = BTreeMap::new();
        for l in made.stdout.lines() {
            let of = ["kit mk1 plate for seat @", "extra plate for seat @"];
            if let Some(rest) = of.iter().find_map(|x| l.strip_prefix(x)) {
                let seat = rest.split(':').next().unwrap().parse().unwrap();
                assert!(lines.insert(seat, c::mk_cmd_of(l)).is_none(), "{l}");
            }
        }
        Refugium {
            made,
            shapes,
            keys,
            wallets,
            keyed: BTreeSet::new(),
            lines,
        }
    }

    /// The ties a plate of `seat` must carry.
    fn ties_at(&self, seat: u8) -> BTreeSet<String> {
        self.shapes
            .iter()
            .zip(&self.wallets)
            .filter(|(s, _)| s.seats.contains(&seat))
            .map(|(_, w)| w.tie.clone())
            .collect()
    }

    fn plate(&self, seat: u8) -> Plate {
        cut(&self.lines[&seat], seat, self.keys[&seat].round)
    }

    fn plates(&self) -> Vec<Plate> {
        self.lines.keys().map(|i| self.plate(*i)).collect()
    }
}

/// The `--shapes` file of `shapes`.
fn shapes_file(shapes: &[Shape]) -> String {
    let blocks: Vec<String> = shapes
        .iter()
        .map(|s| {
            let t = s.text(&|_, i| format!("@{i}"));
            let epochs = if t.contains("after(") {
                "\ndelta-blocks 52560"
            } else {
                ""
            };
            format!("template {t}\nslots none{epochs}")
        })
        .collect();
    let blocks: Vec<&str> = blocks.iter().map(String::as_str).collect();
    c::shapes(&blocks)
}

/// `mr create`'s arguments for `shapes` over `keys`.
fn create_args(shapes: &[Shape], keys: &Holders, fingerprints: bool) -> Vec<String> {
    let letters: Vec<String> = keys.values().map(|h| seed_letter(h).to_string()).collect();
    let mut a = c::s(&["--shapes", &shapes_file(shapes), "--seat-map"]);
    a.push(letters.join(","));
    a.push("--keys".to_owned());
    a.extend(keys.iter().map(|(i, h)| format!("@{i}={}", record(h, *i))));
    a.extend(role_args(keys));
    if !fingerprints {
        a.push("--no-fingerprints".to_owned());
        a.extend(typed_letters(keys));
    }
    a
}

/// The consent to letters that no seed and no fingerprint checks.
fn typed_letters(keys: &Holders) -> Vec<String> {
    keys.keys()
        .flat_map(|i| ["--accept-typed-letter".to_owned(), format!("@{i}")])
        .collect()
}

/// One kit for each letter: the first is the creator's.
fn role_args(keys: &Holders) -> Vec<String> {
    let mut a = Vec::new();
    let letters: BTreeSet<char> = keys.values().map(seed_letter).collect();
    for (j, l) in letters.iter().enumerate() {
        a.push("--role".to_owned());
        a.push(format!(
            "p{j}={}:{l}",
            if j == 0 { "creator" } else { "cosigner" }
        ));
    }
    a
}

/// `mr create` with the consents it asks for.
fn create(mut a: Vec<String>) -> c::Made {
    for flag in ["--hot-cold-seed", "--small-delta"] {
        let o = c::create_output(&a);
        if o.status.code() == Some(0) {
            return c::made_from(&a, &o);
        }
        assert!(err(&o).contains(flag), "{a:?}\n{}", all(&o));
        a.push(flag.to_owned());
    }
    let o = c::create_output(&a);
    c::made_from(&a, &o)
}

fn draw_shapes(r: &mut Rng, n: usize) -> Vec<Shape> {
    loop {
        let mut v: Vec<Shape> = Vec::new();
        for _ in 0..1 + r.below(3) {
            let script = SHAPES[r.below(SHAPES.len())];
            if arity(script) > n {
                continue;
            }
            let mut seats: Vec<u8> = (0..n as u8).collect();
            r.shuffle(&mut seats);
            seats.truncate(arity(script));
            let s = Shape { script, seats };
            if !v.contains(&s) {
                v.push(s);
            }
        }
        // Card seats are numbered as the shapes first name them.
        let mut order: Vec<u8> = Vec::new();
        for i in v.iter().flat_map(|s| &s.seats) {
            if !order.contains(i) {
                order.push(*i);
            }
        }
        if order.len() != n {
            continue;
        }
        for i in v.iter_mut().flat_map(|s| s.seats.iter_mut()) {
            *i = order.iter().position(|x| x == i).expect("a seat") as u8;
        }
        // The card refuses two shapes that are one once their sorted keys are
        // put in order.
        let one: BTreeSet<Shape> = v.iter().map(Shape::ordered).collect();
        if one.len() == v.len() {
            return v;
        }
    }
}

fn draw_keys(r: &mut Rng, n: usize, tag: &str) -> Holders {
    let mut letters: Vec<u8> = (0..16).collect();
    r.shuffle(&mut letters);
    (0..n as u8)
        .map(|i| {
            let seed = SeedSpec::tag(letters[usize::from(i)], &format!("{tag}-{i}"));
            (i, Holder { seed, round: 0 })
        })
        .collect()
}

/// What `verify` must say of a run's plates.
#[derive(Debug, PartialEq, Eq, Default)]
struct Judged {
    /// The ties that are named, with how many of the shape's plates name them.
    right: BTreeSet<String>,
    /// Whether a shape's plates name other wallets only.
    wrong: bool,
    /// Whether no plate of some shape names a wallet.
    untied: bool,
}

/// The verdict on every shape of `cards` with the keys of `plates`, by the
/// rules of the spec (§2, §5d), from md's ties.
fn judge(cards: &[&Refugium], plates: &[Plate]) -> Judged {
    let given = |seat: u8, round: u32| {
        plates
            .iter()
            .find(|p| p.seat == seat && p.round == round)
            .map(|p| p.key.clone())
    };
    // Each shape: its tie with these keys, its keys, its plates, and whether
    // its card carries every key.
    type Drawn<'a> = (
        Option<String>,
        Option<BTreeSet<String>>,
        Vec<&'a Plate>,
        bool,
    );
    let mut shapes: Vec<Drawn> = Vec::new();
    for card in cards {
        for (k, s) in card.shapes.iter().enumerate() {
            let keys: Option<BTreeSet<String>> = s
                .seats
                .iter()
                .map(|i| {
                    let own = || c::xpub_of(&record(&card.keys[i], *i));
                    given(*i, card.keys[i].round).or_else(|| card.keyed.contains(i).then(own))
                })
                .collect();
            let own = keys.as_ref().is_some_and(|ks| {
                *ks == s
                    .seats
                    .iter()
                    .map(|i| c::xpub_of(&record(&card.keys[i], *i)))
                    .collect()
            });
            // The tie of other keys than the card's is not needed: no plate
            // here names it.
            let tie = keys.as_ref().map(|_| {
                if own {
                    card.wallets[k].tie.clone()
                } else {
                    "another".to_owned()
                }
            });
            let at = plates
                .iter()
                .filter(|p| {
                    s.seats
                        .iter()
                        .any(|i| p.seat == *i && p.round == card.keys[i].round)
                })
                .collect();
            let full = s.seats.iter().all(|i| card.keyed.contains(i));
            shapes.push((tie, keys, at, full));
        }
    }
    let named = |(tie, _, at, _): &Drawn| {
        tie.as_ref()
            .map_or(0, |t| at.iter().filter(|p| p.ties.contains(t)).count())
    };
    let mut out = Judged::default();
    let mut groups: Vec<BTreeSet<String>> = Vec::new();
    for s in &shapes {
        let k = named(s);
        if k > 0 {
            out.right.insert(format!(
                "the key plates name this wallet: {} ({k} of {})",
                s.0.as_ref().expect("known"),
                s.2.len()
            ));
            groups.push(s.1.clone().expect("known"));
        }
    }
    // Joined until none share a key.
    while let Some((i, j)) = (0..groups.len())
        .flat_map(|i| (i + 1..groups.len()).map(move |j| (i, j)))
        .find(|(i, j)| !groups[*i].is_disjoint(&groups[*j]))
    {
        let g = groups.remove(j);
        groups[i].extend(g);
    }
    for s in &shapes {
        let (tie, keys, at, full) = s;
        if named(s) > 0 || at.is_empty() || *full {
            continue;
        }
        if let Some(ks) = keys {
            if groups.iter().any(|g| ks.is_subset(g)) {
                continue;
            }
        }
        if at.iter().all(|p| p.ties.is_empty()) {
            out.untied = true;
        } else if tie.is_some() {
            out.wrong = true;
        }
    }
    out
}

/// What a `verify` run said of the plates.
fn said(o: &Output) -> Judged {
    let t = out(o);
    Judged {
        right: t
            .lines()
            .filter(|l| l.starts_with("the key plates name this wallet: "))
            .map(str::to_owned)
            .collect(),
        wrong: err(o).contains("key plates of another wallet may be among these: "),
        untied: t
            .lines()
            .any(|l| l.starts_with("the key plates") && l.contains(" name no wallet: ")),
    }
}

fn verify(cards: &[&Refugium], plates: &[String]) -> Output {
    let mut a = vec!["verify".to_owned()];
    a.extend(cards[0].made.strings.iter().cloned());
    a.extend(c::s(&["--network", "testnet"]));
    for x in &cards[1..] {
        a.extend(["--card".to_owned(), x.made.value()]);
    }
    a.push("--keys".to_owned());
    a.extend(plates.iter().cloned());
    mr(&a)
}

/// Runs `verify` and compares its verdict with [`judge`]'s.
fn compare(what: &str, cards: &[&Refugium], plates: &[Plate]) -> Judged {
    let values: Vec<String> = plates.iter().map(|p| p.value.clone()).collect();
    let o = verify(cards, &values);
    let want = judge(cards, plates);
    let code = o.status.code();
    assert_eq!(code, Some(i32::from(want.wrong)), "{what}\n{}", all(&o));
    if want.wrong {
        // The refusal stands alone.
        assert!(said(&o).wrong, "{what}\n{}", all(&o));
        assert!(!out(&o).contains("verify: passed"), "{what}\n{}", all(&o));
    } else {
        assert_eq!(said(&o), want, "{what}\n{}", all(&o));
    }
    want
}

fn refused(what: &str, o: &Output) {
    assert_ne!(o.status.code(), Some(0), "{what}\n{}", all(o));
    assert!(
        o.status.code().is_some_and(|x| x < 64),
        "{what}\n{}",
        all(o)
    );
    assert!(!out(o).contains("verify: passed"), "{what}\n{}", all(o));
}

/// `mr address` of the first two addresses on both chains of shape `k`.
fn addresses(card: &Refugium, k: usize, plates: &[Plate], checks: &[String]) -> Vec<String> {
    let mut v = Vec::new();
    for change in [false, true] {
        for i in ["0", "1"] {
            let mut a = vec!["address".to_owned()];
            a.extend(card.made.strings.iter().cloned());
            a.extend(c::s(&[
                "--network",
                "testnet",
                "--epoch",
                "0",
                "--slot",
                "0",
            ]));
            a.extend(c::s(&["--index", i]));
            if card.shapes.len() > 1 {
                a.extend(["--shape".to_owned(), k.to_string()]);
            }
            if change {
                a.push("--change".to_owned());
            }
            for x in checks {
                a.extend(["--seat-check".to_owned(), x.clone()]);
            }
            a.extend(c::tip());
            a.push("--keys".to_owned());
            a.extend(plates.iter().map(|p| p.value.clone()));
            let o = mr(&a);
            assert_eq!(o.status.code(), Some(0), "shape {k}\n{}", all(&o));
            v.push(c::address_of(&o));
        }
    }
    v
}

/// The addresses of `w` under Bitcoin Core, by the command line `cli`.
fn core_addresses(cli: &str, w: &Wallet) -> Vec<String> {
    let ask = |args: &[&str]| -> serde_json::Value {
        let mut words = cli.split(' ');
        let o = Command::new(words.next().expect("a program"))
            .args(words)
            .args(args)
            .output()
            .expect("bitcoin-cli");
        assert!(o.status.success(), "{args:?}: {}", all(&o));
        serde_json::from_slice(&o.stdout).expect("JSON")
    };
    let mut v = Vec::new();
    for d in &w.descriptors {
        let info = ask(&["getdescriptorinfo", d]);
        let sum = info["checksum"].as_str().expect("a checksum");
        let a = ask(&["deriveaddresses", &format!("{d}#{sum}"), "[0,1]"]);
        v.extend(
            a.as_array()
                .expect("addresses")
                .iter()
                .map(|x| x.as_str().expect("text").to_owned()),
        );
    }
    v
}

type Counts = BTreeMap<&'static str, usize>;

/// The text of AT10.
const AT10: &str = "no plate names this addendum's wallets: the plates were made for the parent card; give the parent card with --card, and with --keys the mk1 plate of each new seat as well, your own new seat's too, and no record of a seat whose plate you give: the older plates name the older card";

/// An addendum to `card` and the plates of both, with `card` given and not.
fn addendum(
    r: &mut Rng,
    card: &Refugium,
    plates: &[Plate],
    tag: &str,
    did: &mut dyn FnMut(&'static str, usize),
) {
    let n = card.keys.len() as u8;
    let old = r.below(usize::from(n)) as u8;
    let two: Vec<&'static str> = SHAPES.iter().copied().filter(|x| arity(x) == 2).collect();
    let mut seats = vec![old, n];
    r.shuffle(&mut seats);
    let shape = Shape {
        script: two[r.below(two.len())],
        seats,
    };
    let what = format!("{tag}: {:?}, addendum {shape:?}", card.shapes);
    let free: Vec<u8> = (0..16)
        .filter(|l| {
            !card
                .keys
                .values()
                .any(|h| h.seed.seed().expect("seed").letter() == *l)
        })
        .collect();
    let new = Holder {
        seed: SeedSpec::tag(free[r.below(free.len())], &format!("{tag}-addendum")),
        round: 0,
    };
    let keys: Holders = [(old, card.keys[&old].clone()), (n, new)].into();
    let epochs = if shape.script.contains("after(") {
        "\ndelta-blocks 52560"
    } else {
        ""
    };
    let block = format!(
        "template {}\nslots none{epochs}",
        shape.text(&|_, i| format!("@{i}"))
    );
    let mut a = c::s(&["--addendum-to", &card.made.value(), "--no-other-addenda"]);
    a.extend(c::s(&["--shapes", &c::shapes(&[&block]), "--word1"]));
    a.push(format!(
        "@{n}={}",
        keys[&n].seed.seed().expect("seed").word1()
    ));
    a.push("--keys".to_owned());
    a.extend(keys.iter().map(|(i, h)| format!("@{i}={}", record(h, *i))));
    // Every letter of the set has a kit.
    let mut set = card.keys.clone();
    set.extend(keys.clone());
    a.extend(role_args(&set));
    let add = Refugium::new(create(a), vec![shape], keys);
    did("addenda", 1);
    for (seat, cmd) in &add.lines {
        let p = cut(cmd, *seat, 0);
        assert_eq!(p.ties, add.ties_at(*seat), "{what}\n{cmd}");
        did("printed lines run", 1);
        did("ties compared with md", p.ties.len());
    }
    let own = add.plate(n);
    let bare = cut(&relabel(&add.lines[&n], &[]), n, 0);
    for new in [&own, &bare] {
        let mut ps = plates.to_vec();
        ps.push(new.clone());
        r.shuffle(&mut ps);
        let j = compare(&what, &[&add, card], &ps);
        did(
            if j.wrong {
                "an addendum with its parent, the new plate untied, refused"
            } else {
                "an addendum with its parent and its own plate"
            },
            1,
        );
    }
    // Without the parent.
    let at = plates.iter().find(|p| p.seat == old).expect("it");
    let o = verify(&[&add], &[at.value.clone(), bare.value.clone()]);
    assert_eq!(o.status.code(), Some(2), "{what}\n{}", all(&o));
    assert!(
        err(&o).lines().any(|l| l == format!("mr: {AT10}")),
        "{what}"
    );
    did("an addendum without its parent, asked for", 1);
    let o = verify(&[&add], &[at.value.clone(), own.value.clone()]);
    assert_eq!(o.status.code(), Some(0), "{what}\n{}", all(&o));
    assert_eq!(
        err(&o).contains(" names another wallet ("),
        at.ties.is_disjoint(&add.ties_at(old)),
        "{what}\n{}",
        all(&o)
    );
    let bare_old = cut(&relabel(&card.lines[&old], &[]), old, 0);
    let j = compare(&what, &[&add], &[bare_old, bare.clone()]);
    assert!(j.untied && !j.wrong, "{what}");
    did("an addendum without its parent, passed", 2);
}

/// A card that `mr upgrade` makes of an md1 card with some or all of its keys.
fn upgraded(seed: u64) -> Counts {
    use crate::m13b_common::{Paths, Up};
    let r = &mut Rng(seed);
    let mut n_of: Counts = BTreeMap::new();
    let mut did = |k: &'static str, n: usize| *n_of.entry(k).or_default() += n;
    let script = SHAPES[r.below(SHAPES.len())];
    let n = arity(script);
    let shape = Shape {
        script,
        seats: (0..n as u8).collect(),
    };
    let tag = format!("tie-up-{seed}");
    let keys = draw_keys(r, n, &tag);
    let theirs = draw_keys(r, n, &format!("{tag}-other"));
    let mut up = Up::new(&shape.text(&|_, i| format!("@{i}")));
    up.paths = Paths::ConventionCoin(1);
    up.owners = keys.values().map(|h| h.seed.clone()).collect();
    up.keyed = (0..n as u8).filter(|_| r.pct(60)).collect();
    if r.pct(40) {
        up = up.fully_keyed();
    }
    let what = format!("upgrade {seed}: {shape:?}, keyed {:?}", up.keyed);
    let o = up.run();
    let mut card = Refugium::new(
        c::made_from(&up.args(), &o),
        vec![shape.clone()],
        keys.clone(),
    );
    card.keyed = up.keyed.iter().copied().collect();
    let full = card.keyed.len() == n;
    did(
        if full {
            "upgraded cards with every key"
        } else {
            "upgraded cards with some keys or none"
        },
        1,
    );
    let tie = card.wallets[0].tie.clone();
    for (seat, cmd) in &card.lines {
        let p = cut(cmd, *seat, 0);
        assert_eq!(p.ties, card.ties_at(*seat), "{what}\n{cmd}");
        did("printed lines run", 1);
        did("ties compared with md", p.ties.len());
    }
    let name = wallet(&shape, 0, &theirs).expect("every key").tie;
    let plate = |h: &Holders, i: u8, ties: &[&str]| {
        let rec = record(&h[&i], i);
        let cmd = format!(
            "mk encode --xpub {} --origin-fingerprint {} --origin-path \"{}\"",
            c::xpub_of(&rec),
            &rec[1..9],
            c::path(i, 0)
        );
        cut(&relabel(&cmd, ties), i, 0)
    };
    for _ in 0..4 {
        // A plate at every seat that the card does not key, and at some that
        // it does.
        let seats: Vec<u8> = (0..n as u8)
            .filter(|i| !card.keyed.contains(i) || r.pct(50))
            .collect();
        let ps: Vec<Plate> = seats
            .into_iter()
            .map(|i| match r.below(3) {
                0 => plate(&keys, i, &[&tie]),
                1 => plate(&keys, i, &[&name]),
                _ => plate(&keys, i, &[]),
            })
            .collect();
        if ps.is_empty() {
            continue;
        }
        let j = compare(&what, &[&card], &ps);
        assert!(!(full && (j.wrong || j.untied)), "{what}");
        did(
            match (full, j.wrong) {
                (true, _) => "right keys on a card with every key",
                (false, false) => "right keys on an upgraded card, passed",
                (false, true) => "right keys that name another wallet on an upgraded card, refused",
            },
            1,
        );
    }
    // Another key at one seat, keyed or not.
    let at = r.below(n) as u8;
    let ps: Vec<String> = (0..n as u8)
        .map(|i| {
            if i == at {
                plate(&theirs, i, &[&tie]).value
            } else {
                plate(&keys, i, &[&tie]).value
            }
        })
        .collect();
    refused(&what, &verify(&[&card], &ps));
    did("another key on a plate that names an upgraded card", 1);
    n_of
}

/// One card, its plates, and every run on them.
fn case(seed: u64, core: Option<&str>) -> Counts {
    let r = &mut Rng(seed);
    let mut n_of: Counts = BTreeMap::new();
    let mut did = |k: &'static str, n: usize| *n_of.entry(k).or_default() += n;
    let n = 2 + r.below(4);
    let shapes = draw_shapes(r, n);
    let fps = r.pct(50);
    let tag = format!("tie-{seed}");
    let keys = draw_keys(r, n, &tag);
    let card = Refugium::new(
        create(create_args(&shapes, &keys, fps)),
        shapes.clone(),
        keys.clone(),
    );
    did("cards", 1);
    did("shapes", shapes.len());
    let mut plates = card.plates();
    assert_eq!(plates.len(), n, "{}", card.made.stdout);
    for p in &plates {
        assert_eq!(p.ties, card.ties_at(p.seat), "seat {}", p.seat);
        did("printed lines run", 1);
        did("ties compared with md", p.ties.len());
    }
    let what = format!("case {seed}: {shapes:?}, fingerprints {fps}");
    r.shuffle(&mut plates);
    let values = |ps: &[Plate]| ps.iter().map(|p| p.value.clone()).collect::<Vec<_>>();

    // All of them.
    let j = compare(&what, &[&card], &plates);
    assert_eq!(j.right.len(), card.wallets.len(), "{what}");
    did("right plates pass", 1);
    // One missing.
    let gone = r.below(n);
    let mut some = plates.clone();
    some.remove(gone);
    refused(&what, &verify(&[&card], &values(&some)));
    did("a plate missing", 1);
    // One doubled.
    let mut twice = values(&plates);
    twice.push(twice[r.below(n)].clone());
    let o = verify(&[&card], &twice);
    refused(&what, &o);
    assert!(
        err(&o).contains("the same key is given twice; drop one"),
        "{what}"
    );
    did("a plate doubled", 1);
    // Two swapped.
    let (a, b) = (r.below(n), r.below(n - 1));
    let b = if b >= a { b + 1 } else { b };
    let bound: Vec<String> = plates
        .iter()
        .enumerate()
        .map(|(j, p)| {
            let at = if j == a {
                plates[b].seat
            } else if j == b {
                plates[a].seat
            } else {
                p.seat
            };
            format!("@{at}={}", p.value)
        })
        .collect();
    refused(&what, &verify(&[&card], &bound));
    did("two plates swapped", 1);
    // None, and some, name a wallet.
    let bare = |p: &Plate| cut(&relabel(&card.lines[&p.seat], &[]), p.seat, p.round);
    let untied: Vec<Plate> = plates.iter().map(bare).collect();
    let j = compare(&what, &[&card], &untied);
    assert!(j.untied && j.right.is_empty(), "{what}");
    did("untied plates", 1);
    let mixed: Vec<Plate> = plates
        .iter()
        .map(|p| if r.pct(50) { bare(p) } else { p.clone() })
        .collect();
    compare(&what, &[&card], &mixed);
    did("some plates untied", 1);

    // Another Refugium of the same shapes.
    let theirs = draw_keys(r, n, &format!("{tag}-other"));
    let other = Refugium::new(
        create(create_args(&shapes, &theirs, fps)),
        shapes.clone(),
        theirs,
    );
    let foreign = other.plates();
    let checks: Vec<String> = c::sheet_values(&card.made.stdout).into_values().collect();
    let o = verify(&[&card], &values(&foreign));
    if fps {
        refused(&what, &o);
    } else {
        // They name the wallet that they make, and no seat is confirmed.
        assert_eq!(o.status.code(), Some(0), "{what}\n{}", all(&o));
        assert!(!out(&o).lines().any(|l| l == "verify: passed"), "{what}");
        let mut a = vec!["address".to_owned()];
        a.extend(card.made.strings.iter().cloned());
        a.extend(c::s(&[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
        ]));
        a.extend(c::s(&["--index", "0"]));
        if shapes.len() > 1 {
            a.extend(c::s(&["--shape", "0"]));
        }
        a.extend(c::tip());
        a.push("--keys".to_owned());
        a.extend(values(&foreign));
        let without = mr(&a);
        assert_ne!(without.status.code(), Some(0), "{what}\n{}", all(&without));
        for x in &checks {
            a.extend(["--seat-check".to_owned(), x.clone()]);
        }
        let with = mr(&a);
        assert_ne!(with.status.code(), Some(0), "{what}\n{}", all(&with));
    }
    did("another Refugium's plates", 1);
    // One of its plates in place of the card's own.
    let at = r.below(n);
    let mut one = plates.clone();
    one[at] = foreign[usize::from(plates[at].seat)].clone();
    assert_eq!(one[at].seat, plates[at].seat);
    if fps {
        refused(&what, &verify(&[&card], &values(&one)));
    } else {
        let j = compare(&what, &[&card], &one);
        assert!(j.wrong, "{what}");
    }
    did("one of another Refugium's plates", 1);
    // Its names on this card's keys.
    let named: Vec<Plate> = plates
        .iter()
        .map(|p| {
            if r.pct(40) {
                let t: Vec<String> = other.ties_at(p.seat).into_iter().collect();
                let t: Vec<&str> = t.iter().map(String::as_str).collect();
                cut(&relabel(&card.lines[&p.seat], &t), p.seat, p.round)
            } else {
                p.clone()
            }
        })
        .collect();
    let j = compare(&what, &[&card], &named);
    did(
        if j.wrong {
            "another Refugium's names on the right keys, refused"
        } else {
            "another Refugium's names on some right keys, passed"
        },
        1,
    );

    // The first two addresses, receive and change.
    for (k, w) in card.wallets.iter().enumerate() {
        let got = addresses(&card, k, &plates, &checks);
        assert_eq!(got, w.addresses, "{what}, shape {k}");
        did("addresses compared with md", got.len());
        if let Some(cli) = core {
            assert_eq!(got, core_addresses(cli, w), "{what}, shape {k}");
            did("addresses compared with Bitcoin Core", got.len());
            did("shapes compared with Bitcoin Core", 1);
        }
    }

    // A successor with one new key, and the card it retires.
    let lost = r.below(n) as u8;
    let mut keys2 = keys.clone();
    let mut fresh = draw_keys(r, 1, &format!("{tag}-new"));
    let mut h = fresh.remove(&0).expect("a holder");
    while keys.values().any(|x| seed_letter(x) == seed_letter(&h)) {
        let l = r.below(16) as u8;
        h.seed = SeedSpec::tag(l, &format!("{tag}-new"));
    }
    h.round = 1;
    keys2.insert(lost, h);
    let mut a = c::s(&["--supersedes", &card.made.value(), "--no-other-addenda"]);
    a.extend(c::s(&["--replace", &format!("@{lost}"), "--word1"]));
    a.push(format!(
        "@{lost}={}",
        keys2[&lost].seed.seed().expect("seed").word1()
    ));
    a.push("--keys".to_owned());
    a.extend(keys2.iter().map(|(i, h)| format!("@{i}={}", record(h, *i))));
    a.extend(role_args(&keys2));
    let next = Refugium::new(create(a), shapes.clone(), keys2);
    did("successors", 1);
    for (seat, cmd) in &next.lines {
        let p = cut(cmd, *seat, next.keys[seat].round);
        assert_eq!(p.ties, next.ties_at(*seat), "{what}\n{cmd}");
        did("printed lines run", 1);
        did("ties compared with md", p.ties.len());
    }
    let new = next.plate(lost);
    let new_bare = cut(&relabel(&next.lines[&lost], &[]), lost, 1);
    let mut kept: Vec<Plate> = plates.iter().filter(|p| p.seat != lost).cloned().collect();
    for (own, retired) in [(true, false), (false, false), (true, true), (false, true)] {
        let mut ps = kept.clone();
        ps.push(if own { new.clone() } else { new_bare.clone() });
        if retired {
            ps.push(plates.iter().find(|p| p.seat == lost).expect("it").clone());
        }
        r.shuffle(&mut ps);
        let first_new = r.pct(50) || !retired;
        let cards = if first_new {
            [&next, &card]
        } else {
            [&card, &next]
        };
        let j = compare(&what, &cards, &ps);
        did(
            match (own, j.wrong) {
                (true, _) => "a chain with the new card's own plate",
                (false, false) => "a chain with the new plate untied, passed",
                (false, true) => "a chain with the new plate untied, refused",
            },
            1,
        );
    }
    // An addendum: a shape of one seat of the card and a new one.
    addendum(r, &card, &plates, &tag, &mut did);
    // The new card alone with a retired plate in the new one's place.
    kept.push(plates.iter().find(|p| p.seat == lost).expect("it").clone());
    refused(&what, &verify(&[&next], &values(&kept)));
    did("a retired card's plates alone", 1);
    n_of
}

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |v| v.parse().expect("a number"))
}

/// The origin path of a key, a plate or a record, without its "m/".
fn origin(key: &str) -> String {
    if let Some(rest) = key.strip_prefix('[') {
        let path = rest.split(']').next().expect("a record");
        return path.split_once('/').expect("a path").1.to_owned();
    }
    let read = mk_codec::decode(&key.split(' ').collect::<Vec<_>>()).expect("mk1");
    let path = read.origin_path.to_string();
    path.trim_start_matches("m/").to_owned()
}

/// Who holds which seeds of a set: a kit's name, and its letters' seats.
type People = Vec<(String, Vec<u8>)>;

/// `people` as a card of `m` seats lists them: a role names no seed of
/// another seat.
fn listed(people: &People, m: u8) -> People {
    people
        .iter()
        .map(|(name, at)| {
            let on = at.iter().copied().filter(|i| *i < m).collect();
            (name.clone(), on)
        })
        .filter(|(name, on): &(String, Vec<u8>)| !on.is_empty() || name == "aid")
        .collect()
}

/// `--role` for each of `people`; one with no seat is a helper.
fn people_args(people: &People, keys: &Holders) -> Vec<String> {
    let mut a = Vec::new();
    for (j, (name, seats)) in people.iter().enumerate() {
        let letters: Vec<String> = seats
            .iter()
            .map(|i| seed_letter(&keys[i]).to_string())
            .collect();
        a.push("--role".to_owned());
        a.push(match (j, letters.is_empty()) {
            (_, true) => format!("{name}=helper"),
            (0, _) => format!("{name}=creator:{}", letters.join(",")),
            _ => format!("{name}=cosigner:{}", letters.join(",")),
        });
    }
    a
}

/// `n` shapes over some of `seats`, none of them one of `old`; the first
/// uses `must` when it is given.
fn more_shapes(r: &mut Rng, n: usize, seats: u8, must: Option<u8>, old: &[Shape]) -> Vec<Shape> {
    let mut out: Vec<Shape> = Vec::new();
    while out.len() < n {
        let script = SHAPES[r.below(SHAPES.len())];
        if arity(script) > usize::from(seats) || (r.pct(60) && arity(script) > 2) {
            continue;
        }
        let mut at: Vec<u8> = (0..seats).collect();
        r.shuffle(&mut at);
        at.truncate(arity(script));
        if let Some(i) = must.filter(|i| out.is_empty() && !at.contains(i)) {
            at[0] = i;
        }
        let s = Shape { script, seats: at };
        if !old.iter().chain(&out).any(|x| x.ordered() == s.ordered()) {
            out.push(s);
        }
    }
    out
}

/// A key of a new seat: its letter is none of `keys`'.
fn new_holder(r: &mut Rng, keys: &Holders, tag: &str) -> Holder {
    let mut h = draw_keys(r, 1, tag).remove(&0).expect("it");
    while keys.values().any(|x| seed_letter(x) == seed_letter(&h)) {
        h.seed = SeedSpec::tag(r.below(16) as u8, tag);
    }
    h
}

/// Without fingerprints a seed's seat is confirmed by its record, as the
/// kit's notes ask, or by the seat's own plate where the kit has it.
fn own_records(
    people: &People,
    keys: &Holders,
    fps: bool,
    mut kits: BTreeMap<String, crate::tie_new_seat::Kit>,
    round: u32,
) -> BTreeMap<String, crate::tie_new_seat::Kit> {
    for (name, at) in people.iter().filter(|_| !fps) {
        let Some(k) = kits.get_mut(name) else {
            continue;
        };
        let has: BTreeSet<String> = k.plates.iter().map(|p| origin(p)).collect();
        for i in at {
            for round in 0..=round {
                if !has.contains(&c::path(*i, round)[2..]) {
                    let seed = keys[i].seed.clone();
                    k.plates.push(record(&Holder { seed, round }, *i));
                }
            }
        }
        k.checks.clear();
    }
    kits
}

/// `args` run until `create` takes them, with one more consent flag at each
/// try; each refusal goes into `what`.
fn with_consent(
    args: &[String],
    what: &mut String,
    run: &dyn Fn(&[String]) -> std::process::Output,
) -> Option<c::Made> {
    let mut a = args.to_vec();
    for flag in ["", "--hot-cold-seed", "--small-delta"] {
        if !flag.is_empty() {
            a.push(flag.to_owned());
        }
        let o = run(&a);
        if o.status.code() == Some(0) {
            return Some(c::made_from(&a, &o));
        }
        what.push_str(&format!("\n{}", err(&o)));
    }
    None
}

/// The shapes of a first card over `n` seats, often two with no common key.
fn shapes_often_apart(r: &mut Rng, n: usize) -> Vec<Shape> {
    if n < 4 || !r.pct(60) {
        return draw_shapes(r, n);
    }
    let mut of = |from: u8, to: u8| {
        let fit = |x: &&&str| arity(x) == usize::from(to - from);
        let all: Vec<&'static str> = SHAPES.iter().filter(fit).copied().collect();
        let script = all[r.below(all.len())];
        let seats = (from..to).collect();
        Shape { script, seats }
    };
    vec![of(0, 2), of(2, n as u8)]
}

/// An addendum with a new seat or none, in a chain of two or three cards:
/// `create` warns of it exactly when the printed check of a kit is refused,
/// and names those kits. Both ways out that a warning names make kits that
/// pass: the successor, run as printed, and an addendum in which each refused
/// shape itself has a new seat.
fn addendum_checks(seed: u64) -> Counts {
    use crate::tie_new_seat::{kit_names, new_stores, refused, stores, warned};
    let r = &mut Rng(seed);
    let mut n_of: Counts = BTreeMap::new();
    let mut did = |k: &'static str, n: usize| *n_of.entry(k).or_default() += n;
    let n = 3 + r.below(3);
    let tag = format!("tie-none-{seed}");
    let mut shapes = shapes_often_apart(r, n);
    let fps = r.pct(60);
    let mut keys = draw_keys(r, n, &tag);
    let mut seats: Vec<u8> = (0..n as u8).collect();
    r.shuffle(&mut seats);
    let holders = 2 + r.below(n - 1);
    let mut people: People = (0..holders)
        .map(|j| (format!("p{j}"), vec![seats[j]]))
        .collect();
    for i in &seats[holders..] {
        let j = r.below(holders);
        people[j].1.push(*i);
    }
    if r.pct(30) {
        people.push(("aid".to_owned(), Vec::new()));
    }
    let mut a = create_args(&shapes, &keys, fps);
    while let Some(at) = a.iter().position(|x| x == "--role") {
        a.drain(at..at + 2);
    }
    a.extend(people_args(&people, &keys));
    let mut cards = vec![create(a)];
    let mut seeds: Vec<(usize, String, Vec<String>)> = Vec::new();
    let words = |keys: &Holders, i: u8| {
        let s = keys[&i].seed.seed().expect("seed");
        s.words_text().to_string()
    };
    for (name, at) in &people {
        let own = at.iter().map(|i| words(&keys, *i)).collect::<Vec<_>>();
        if !own.is_empty() {
            seeds.push((0, name.clone(), own));
        }
    }
    let mut what = format!("addendum {seed}: {shapes:?}, {people:?}, fingerprints {fps}");
    // Half of the time an addendum before it, half of these with a new seat.
    let before = r.pct(50);
    let mut m = 0;
    // The last addendum's shapes, its new seat, and the seats before it.
    let mut drawn: Vec<Shape> = Vec::new();
    let mut newest: Option<u8> = None;
    let mut kept = 0;
    for last in [false, true] {
        if !last && !before {
            continue;
        }
        let mut a = c::s(&["--addendum-to", &cards[0].value()]);
        if cards.len() == 1 {
            a.push("--no-other-addenda".to_owned());
        }
        for x in &cards[1..] {
            a.extend(["--card".to_owned(), x.value()]);
        }
        let old = keys.len() as u8;
        let new = r.pct(50);
        if new {
            let h = new_holder(r, &keys, &format!("{tag}-new{old}"));
            let w = h.seed.seed().expect("seed").word1().to_owned();
            a.extend(["--word1".to_owned(), format!("@{old}={w}")]);
            keys.insert(old, h);
            let name = if r.pct(50) {
                let name = if last { "newest" } else { "late" };
                people.push((name.to_owned(), vec![old]));
                name.to_owned()
            } else {
                let j = r.below(holders);
                people[j].1.push(old);
                people[j].0.clone()
            };
            seeds.push((cards.len(), name, vec![words(&keys, old)]));
        }
        let count = if last && new && r.pct(80) {
            2
        } else {
            1 + r.below(2)
        };
        let add = more_shapes(r, count, keys.len() as u8, new.then_some(old), &shapes);
        a.extend([
            "--shapes".to_owned(),
            shapes_file(&add),
            "--keys".to_owned(),
        ]);
        let used: BTreeSet<u8> = add.iter().flat_map(|s| s.seats.clone()).collect();
        a.extend(
            keys.iter()
                .filter(|(i, _)| used.contains(i))
                .map(|(i, h)| format!("@{i}={}", record(h, *i))),
        );
        m = used.last().map_or(0, |i| i + 1);
        a.extend(people_args(&listed(&people, m), &keys));
        what.push_str(&format!("; then {add:?}, new seat {new}"));
        cards.push(create(a));
        if last {
            (drawn, newest, kept) = (add.clone(), new.then_some(old), old);
        }
        shapes.extend(add);
    }
    let rows: Vec<_> = seeds
        .iter()
        .map(|(at, name, w)| (*at, name.as_str(), w.clone()))
        .collect();
    let chain: Vec<&c::Made> = cards.iter().collect();
    let made = chain.last().expect("the addendum");
    let sort = if newest.is_some() {
        "addenda with a new seat"
    } else {
        "addenda with no new seat"
    };
    did(sort, 1);
    let names = |v: Vec<String>| -> BTreeSet<String> {
        v.iter()
            .map(|b| {
                assert!(
                    b.contains(": Some(1) mr: ") && b.contains("key plates of another wallet"),
                    "{what}\n{b}"
                );
                b.split(": ").next().expect("a name").to_owned()
            })
            .collect()
    };
    let bad = names(refused(
        &chain,
        &own_records(&people, &keys, fps, stores(&chain, &rows, false), 0),
    ));
    let fresh = names(refused(
        &chain,
        &own_records(&people, &keys, fps, new_stores(&chain, &rows), 0),
    ));
    let said: BTreeSet<String> = warned(&made.stderr).into_iter().collect();
    // `create` judges the kit that its sheets list. So not a holder of a seed
    // too that the addendum's roles cannot list, nor a kit that came with an
    // earlier addendum, whose plates that card's run made with its names on.
    let more: BTreeSet<String> = people
        .iter()
        .filter(|(name, at)| name == "late" || at.iter().any(|i| *i >= m))
        .map(|(name, _)| name.clone())
        .collect();
    let sure = |v: &BTreeSet<String>| -> BTreeSet<String> { v - &more };
    assert_eq!(sure(&said), sure(&bad), "{what}\n{}", made.stderr);
    assert!(sure(&fresh).is_subset(&said), "{what}: {fresh:?}, {said:?}");
    for name in kit_names(made).iter().filter(|n| more.contains(*n)) {
        did(
            match (said.contains(name), bad.contains(name)) {
                (true, false) => "a kit that the sheets do not show whole: named, and passes",
                (false, true) => "a kit that the sheets do not show whole: refused, not named",
                _ => "a kit that the sheets do not show whole: as `create` says",
            },
            1,
        );
    }
    did("kits' checks run", 2 * kit_names(made).len());
    for name in kit_names(made) {
        let notes = made.notes(&name);
        let noted = notes
            .iter()
            .any(|l| l.contains("No plate of this kit cures it"));
        assert_eq!(noted, said.contains(&name), "{what}: {name}");
    }
    if said.is_empty() {
        did("no kit refused, no warning", 1);
        return n_of;
    }
    let sort = if newest.is_some() {
        "a kit refused, and the warning, with a new seat"
    } else {
        "a kit refused, and the warning, with no new seat"
    };
    did(sort, 1);
    // "that shape has no new seat".
    let why = made
        .stderr
        .lines()
        .find(|l| l.starts_with("warning: at the kit"))
        .expect("the warning");
    let named: Vec<bool> = (0..drawn.len())
        .map(|k| why.contains(&format!("shape {k} (seat")))
        .collect();
    for (x, _) in drawn.iter().zip(&named).filter(|(_, n)| **n) {
        assert!(!x.seats.iter().any(|i| Some(*i) == newest), "{what}\n{why}");
    }
    did("kits refused", said.len());
    did(
        "refused at some kits only",
        usize::from(said.len() < kit_names(made).len()),
    );
    did("refused for new kits too", usize::from(fresh == said));
    // The successor.
    let printed = c::span_args(&made.stderr, "mr create --supersedes ");
    let next: Holders = keys
        .iter()
        .map(|(i, h)| {
            let seed = h.seed.clone();
            let round = u32::from(*i < kept);
            (*i, Holder { seed, round })
        })
        .collect();
    let mut rest = c::tip();
    rest.push("--no-other-cards-on-these-paths".to_owned());
    rest.extend(people_args(&people, &next));
    rest.push("--keys".to_owned());
    let value = |i: u8| format!("@{i}={}", record(&next[&i], i));
    rest.extend((0..kept).map(value));
    if !fps {
        rest.extend(typed_letters(&next));
    }
    let (at_key, at_word) = (format!("@{kept}=KEY"), format!("@{kept}=WORD1"));
    let mut swaps = vec![("<file>", shapes_file(&shapes))];
    if let Some(i) = newest {
        let w = next[&i].seed.seed().expect("seed").word1().to_owned();
        swaps.push((&at_key, value(i)));
        swaps.push((&at_word, format!("@{i}={w}")));
    }
    let run = |rest: &[String]| {
        let run = crate::fj2_common::fill_printed(&printed, &swaps, rest);
        crate::fj2_common::run_words(&run, c::DEVICE)
    };
    let next = with_consent(&rest, &mut what, &run).unwrap_or_else(|| panic!("{what}"));
    let mut chain: Vec<&c::Made> = cards[..cards.len() - 1].iter().collect();
    chain.push(&next);
    let stays: Vec<&c::Made> = chain
        .iter()
        .copied()
        .filter(|x| {
            let line = format!("No successor cures card {}: ", x.digest);
            made.stderr.lines().any(|l| l.starts_with(&line))
        })
        .collect();
    let fine: Vec<&c::Made> = chain
        .iter()
        .copied()
        .filter(|x| !stays.iter().any(|y| y.digest == x.digest))
        .collect();
    for kits in [stores(&chain, &rows, false), new_stores(&chain, &rows)] {
        let kits = own_records(&people, &keys, fps, kits, 1);
        // What came with a card that is left out is left out too.
        let mut rest = kits.clone();
        for k in rest.values_mut().filter(|_| !stays.is_empty()) {
            let came = |p: &String| kept > n as u8 && origin(p) == c::path(n as u8, 0)[2..];
            k.plates.retain(|p| !came(p));
        }
        let v = refused(&fine, &rest);
        assert!(v.is_empty(), "{what}\n{}", v.join("\n"));
        did("kits' checks run after the successor", kits.len());
        // With an earlier addendum that is refused: for that card alone.
        if !stays.is_empty() {
            for b in refused(&chain, &kits) {
                assert!(
                    b.contains(": Some(1) mr: card 3: key plates of another wallet"),
                    "{what}\n{b}"
                );
            }
        }
    }
    did("successors as the warning prints them", 1);
    did(
        "successors after an addendum that stays refused",
        stays.len(),
    );
    // The other way: each refused shape itself gets the new seat. A shape of
    // four seats has no larger one here.
    let four = drawn
        .iter()
        .zip(&named)
        .any(|(x, n)| *n && x.seats.len() > 3);
    if !stays.is_empty() || four {
        return n_of;
    }
    let to = newest.unwrap_or(kept);
    if newest.is_none() {
        keys.insert(to, new_holder(r, &keys, &format!("{tag}-new{to}")));
        people.push(("newest".to_owned(), vec![to]));
    }
    let mut rows = rows;
    let own = [words(&keys, to)].to_vec();
    if newest.is_none() {
        rows.push((cards.len() - 1, "newest", own));
    }
    let add: Vec<Shape> = drawn
        .iter()
        .zip(&named)
        .map(|(x, n)| {
            if !n {
                return x.clone();
            }
            let mut seats = x.seats.clone();
            seats.insert(r.below(seats.len() + 1), to);
            let fit = |y: &&&str| arity(y) == seats.len();
            let all: Vec<&'static str> = SHAPES.iter().filter(fit).copied().collect();
            let script = all[r.below(all.len())];
            Shape { script, seats }
        })
        .collect();
    let mut a = c::s(&["--addendum-to", &cards[0].value()]);
    if cards.len() == 2 {
        a.push("--no-other-addenda".to_owned());
    }
    for x in &cards[1..cards.len() - 1] {
        a.extend(["--card".to_owned(), x.value()]);
    }
    let w = keys[&to].seed.seed().expect("seed").word1().to_owned();
    a.extend(["--word1".to_owned(), format!("@{to}={w}")]);
    a.extend([
        "--shapes".to_owned(),
        shapes_file(&add),
        "--keys".to_owned(),
    ]);
    let used: BTreeSet<u8> = add.iter().flat_map(|s| s.seats.clone()).collect();
    a.extend(
        used.iter()
            .map(|i| format!("@{i}={}", record(&keys[i], *i))),
    );
    a.extend(people_args(&people, &keys));
    let other = with_consent(&a, &mut what, &|a| c::create_output(a));
    let other = other.unwrap_or_else(|| panic!("{what}"));
    what.push_str(&format!("; the other way {add:?}"));
    assert_eq!(warned(&other.stderr), Vec::<String>::new(), "{what}");
    let mut chain: Vec<&c::Made> = cards[..cards.len() - 1].iter().collect();
    chain.push(&other);
    for kits in [stores(&chain, &rows, false), new_stores(&chain, &rows)] {
        let v = refused(&chain, &own_records(&people, &keys, fps, kits, 0));
        assert!(v.is_empty(), "{what}\n{}", v.join("\n"));
    }
    did("addenda whose refused shapes got a new seat", 1);
    n_of
}

/// 24 addenda in the suite; `MR_TIE_ADDENDA=1200` for the large run.
#[test]
fn addenda_warn_when_a_check_is_refused() {
    let cases = number("MR_TIE_ADDENDA", 24);
    let total = on_random(cases, &|_, seed| addendum_checks(seed));
    let of = |k| total.get(k).copied().unwrap_or(0);
    let sorts = ["addenda with no new seat", "addenda with a new seat"];
    assert_eq!(sorts.map(of).iter().sum::<usize>() as u64, cases);
    assert!(of("a kit refused, and the warning, with no new seat") > 0);
    assert!(of("a kit refused, and the warning, with a new seat") > 0);
    assert!(of("no kit refused, no warning") > 0);
}

/// The plate that a card of `cards`, the newest first, has its reader mint
/// for `seat` with the key of `record`.
fn minted(cards: &[c::Made], seat: u8, record: &str) -> Option<String> {
    let head = format!("kit mk1 plate for seat @{seat}: `mk encode ");
    let xpub = record.split(']').next_back().expect("a record");
    let lines = cards.iter().rev().flat_map(c::Made::lines);
    let mut own = lines.filter(|l| l.starts_with(&head) && l.contains(xpub));
    own.next().map(|l| c::plate_of(&c::mk_cmd_of(&l)))
}

/// An addendum after successors that retire seeds, its keys given as
/// records, as the plates of the cards before it, or as untied plates. A key
/// of a seed that a card of the chain names, at a new seat of another letter,
/// makes no card, whatever its plate names; with the right keys the run makes
/// the card that the records make, asks for the consent only over plates that
/// name another wallet, and warns of exactly the kits whose printed check is
/// refused.
fn after_retired_seeds(seed: u64) -> Counts {
    use crate::tie_new_seat::{kit_names, printed, refused, stores, warned};
    let r = &mut Rng(seed);
    let mut n_of: Counts = BTreeMap::new();
    let mut did = |k: &'static str, n: usize| *n_of.entry(k).or_default() += n;
    let n = 3 + r.below(3);
    let tag = format!("tie-retired-{seed}");
    let mut keys = draw_keys(r, n, &tag);
    // Every key that a card of the chain has had: a new seed's letter is
    // none of theirs.
    let mut all = keys.clone();
    let mut people: People = (0..n as u8).map(|i| (format!("p{i}"), vec![i])).collect();
    let words = |h: &Holder| h.seed.seed().expect("seed").words_text().to_string();
    let word1 = |h: &Holder| h.seed.seed().expect("seed").word1().to_owned();
    let mut seeds: Vec<(usize, String, Vec<String>)> = keys
        .iter()
        .map(|(i, h)| (0, format!("p{i}"), vec![words(h)]))
        .collect();
    let shapes = shapes_often_apart(r, n);
    let mut a = create_args(&shapes, &keys, true);
    while let Some(at) = a.iter().position(|x| x == "--role") {
        a.drain(at..at + 2);
    }
    a.extend(people_args(&people, &keys));
    let mut cards = vec![create(a)];
    let mut what = format!("retired {seed}: {shapes:?}");
    for link in 1..1 + r.below(3) {
        let i = r.below(n) as u8;
        let mut h = new_holder(r, &all, &format!("{tag}-r{link}"));
        h.round = keys[&i].round + 1;
        all.insert(100 + link as u8, h.clone());
        seeds.push((link, format!("p{i}"), vec![words(&h)]));
        let live = cards.last().expect("a card").value();
        let mut a = c::s(&["--supersedes", &live, "--no-other-addenda"]);
        for x in &cards[..link - 1] {
            a.extend(["--card".to_owned(), x.value()]);
        }
        if link > 1 {
            a.push("--no-other-retired-cards".to_owned());
        }
        a.extend(["--replace".to_owned(), format!("@{i}")]);
        a.extend(["--word1".to_owned(), format!("@{i}={}", word1(&h))]);
        keys.insert(i, h);
        a.push("--keys".to_owned());
        a.extend(keys.iter().map(|(i, h)| format!("@{i}={}", record(h, *i))));
        a.extend(people_args(&people, &keys));
        what.push_str(&format!("; seat {i} replaced"));
        cards.push(create(a));
        did("successors that retire a seed", 1);
    }
    let new = r.pct(70).then_some(n as u8);
    let count = 1 + r.below(2);
    let add = more_shapes(r, count, n as u8 + u8::from(new.is_some()), new, &shapes);
    let mut a = c::s(&["--addendum-to", &cards[cards.len() - 1].value()]);
    a.push("--no-other-addenda".to_owned());
    for x in &cards[..cards.len() - 1] {
        a.extend(["--card".to_owned(), x.value()]);
    }
    if cards.len() > 1 {
        a.push("--no-other-retired-cards".to_owned());
    }
    // The seeds that no seat has any more, and the live ones.
    let live: BTreeSet<String> = keys.values().map(words).collect();
    let (now, gone): (Vec<_>, Vec<_>) = all
        .values()
        .cloned()
        .partition(|h| live.contains(&words(h)));
    if let Some(i) = new {
        let h = new_holder(r, &all, &format!("{tag}-new"));
        a.extend(["--word1".to_owned(), format!("@{i}={}", word1(&h))]);
        seeds.push((cards.len(), "newest".to_owned(), vec![words(&h)]));
        people.push(("newest".to_owned(), vec![i]));
        keys.insert(i, h);
    }
    a.extend(["--shapes".to_owned(), shapes_file(&add)]);
    let used: BTreeSet<u8> = add.iter().flat_map(|s| s.seats.clone()).collect();
    let m = used.last().expect("a seat") + 1;
    a.extend(people_args(&listed(&people, m), &keys));
    what.push_str(&format!("; then {add:?}, new seat {new:?}"));
    // `a` with the consents that its shapes need, and its keys as `how` says.
    let mut consent: Vec<String> = Vec::new();
    let run = |given: &BTreeMap<u8, String>, more: &[String]| {
        let mut b = a.clone();
        b.extend_from_slice(more);
        b.push("--keys".to_owned());
        b.extend(given.iter().map(|(i, k)| format!("@{i}={k}")));
        (c::create_output(&b), b)
    };
    let records: BTreeMap<u8, String> = used.iter().map(|i| (*i, record(&keys[i], *i))).collect();
    let made = loop {
        let (o, b) = run(&records, &consent);
        if o.status.code() == Some(0) {
            break c::made_from(&b, &o);
        }
        let ask = ["--hot-cold-seed", "--small-delta"]
            .into_iter()
            .find(|f| err(&o).contains(f) && !consent.iter().any(|x| x == f));
        consent.push(
            ask.unwrap_or_else(|| panic!("{what}\n{}", err(&o)))
                .to_owned(),
        );
    };
    did(
        match (new.is_some(), gone.is_empty()) {
            (true, false) => "addenda with a new seat after a retired seed",
            (true, true) => "addenda with a new seat, no seed retired",
            (false, false) => "addenda with no new seat after a retired seed",
            (false, true) => "addenda with no new seat, no seed retired",
        },
        1,
    );
    // Each key as its record, as the plate of a card before, or untied.
    let untied = |record: &str| {
        let (own, xpub) = record[1..].split_once(']').expect("a record");
        let (fp, path) = own.split_once('/').expect("a path");
        c::plate_of(&format!(
            "mk encode --xpub {xpub} --origin-fingerprint {fp} --origin-path \"m/{path}\" --untied"
        ))
    };
    let tied: BTreeMap<u8, String> = records
        .iter()
        .map(|(i, k)| (*i, minted(&cards, *i, k).unwrap_or_else(|| untied(k))))
        .collect();
    let plain: BTreeMap<u8, String> = records.iter().map(|(i, k)| (*i, untied(k))).collect();
    let said = warned(&made.stderr);
    let flag = "--accept-tie-mismatch".to_owned();
    for (sort, given) in [("records", &records), ("tied", &tied), ("untied", &plain)] {
        let (mut o, _) = run(given, &consent);
        if o.status.code() == Some(1) {
            // Only plates that name a wallet, none of them a shape's own.
            assert_eq!(sort, "tied", "{what}\n{}", err(&o));
            assert!(
                err(&o).contains("key plates of another wallet"),
                "{what}\n{}",
                err(&o)
            );
            did("refused over plates of a card before", 1);
            let mut more = consent.clone();
            more.push(flag.clone());
            o = run(given, &more).0;
        }
        let again = c::made_from(&[], &o);
        assert_eq!(again.strings, made.strings, "{what}, {sort}");
        assert_eq!(warned(&again.stderr), said, "{what}, {sort}");
        did("cards made with the right keys", 1);
        // A seed of the chain at the new seat: its own old one, or a live one.
        let Some(i) = new else { continue };
        for (of, h) in [&gone, &now]
            .into_iter()
            .enumerate()
            .filter(|(_, v)| !v.is_empty())
            .map(|(of, v)| (of, v[r.below(v.len())].clone()))
            .collect::<Vec<_>>()
        {
            let old = record(
                &Holder {
                    round: 0,
                    ..h.clone()
                },
                i,
            );
            let mut given = given.clone();
            given.insert(i, if sort == "records" { old } else { untied(&old) });
            for consented in [false, true] {
                let mut more = consent.clone();
                more.extend(consented.then(|| flag.clone()));
                let o = run(&given, &more).0;
                assert_eq!(o.status.code(), Some(2), "{what}, {sort}\n{}", err(&o));
                let text = format!(
                    "seat @{i}: this key's fingerprint {} is seed {}'s, which card ",
                    c::fp(&h.seed.seed().expect("seed")),
                    seed_letter(&h)
                );
                assert!(err(&o).contains(&text), "{what}, {sort}\n{}", err(&o));
                assert!(!out(&o).contains("card digest"), "{what}, {sort}");
                assert_eq!(warned(&err(&o)), Vec::<String>::new(), "{what}, {sort}");
                did(
                    [
                        "refused: a retired seed's key",
                        "refused: a live seed's key",
                    ][of],
                    1,
                );
            }
        }
    }
    // The printed commands: every plate minted, every kit's check run.
    let rows: Vec<_> = seeds
        .iter()
        .map(|(at, name, w)| (*at, name.as_str(), w.clone()))
        .collect();
    let mut chain: Vec<&c::Made> = cards.iter().collect();
    chain.push(&made);
    let bad: Vec<String> = refused(&chain, &stores(&chain, &rows, false))
        .iter()
        .map(|b| {
            assert!(
                b.contains(": Some(1) mr: ") && b.contains("key plates of another wallet"),
                "{what}\n{b}"
            );
            b.split(": ").next().expect("a name").to_owned()
        })
        .collect();
    // The sheets list no holder of a seat that the addendum leaves out.
    let on = |name: &&String| {
        let mut of = people.iter().filter(|(x, _)| x == *name);
        of.any(|(_, at)| at.iter().all(|i| *i < m))
    };
    let set = |v: &[String]| -> BTreeSet<String> { v.iter().filter(on).cloned().collect() };
    assert_eq!(set(&said), set(&bad), "{what}\n{}", made.stderr);
    did("kits' checks run", kit_names(&made).len());
    // Every command that the addendum prints for a plate or a kit's check,
    // and the older cards' line for a newer one, run as printed.
    for l in made.lines().iter().filter(|l| l.contains(": `mk encode ")) {
        // A key that this run lacks: its holder's record gives the XPUB.
        let mut cmd = c::mk_cmd_of(l);
        if cmd.contains("--xpub XPUB") {
            let own = c::shell_words(&cmd);
            let of = |f: &str| own[own.iter().position(|w| w == f).expect(f) + 1].clone();
            let (path, fp) = (of("--origin-path"), of("--origin-fingerprint"));
            let last = path.rsplit('/').next().expect("a path");
            let at: u32 = last.trim_end_matches('\'').parse().expect("an index");
            let h = all
                .values()
                .chain(keys.values())
                .find(|h| c::fp(&h.seed.seed().expect("seed")) == fp)
                .unwrap_or_else(|| panic!("{what}: no seed has {fp}: {l}"));
            let seed = h.seed.clone();
            let k = record(
                &Holder {
                    seed,
                    round: at / 32,
                },
                (at % 32) as u8,
            );
            cmd = cmd.replace("XPUB", k.split(']').next_back().expect("a record"));
            did("of these, for a key that the run lacks", 1);
        }
        crate::jf8_b_advice::follow(&cmd);
        did("printed mk lines run", 1);
    }
    let (last, old) = chain.split_last().expect("the addendum");
    let kits = stores(&chain, &rows, false);
    for name in kit_names(last) {
        let newer = old
            .iter()
            .filter(|x| kit_names(x).contains(&name))
            .flat_map(|x| x.notes(&name))
            .filter(|l| l.starts_with("When a newer card for this set"));
        let own = last.notes(&name).into_iter();
        for l in own
            .filter(|l| l.starts_with("your check: `mr verify"))
            .chain(newer)
        {
            let o = c::run(&printed(&l, "verify", last, old, &kits[&name]));
            let want = i32::from(bad.contains(&name));
            assert_eq!(o.status.code(), Some(want), "{what}: {l}\n{}", err(&o));
            did("printed mr lines run", 1);
        }
    }
    did("addenda with a warning", usize::from(!said.is_empty()));
    did("addenda with none", usize::from(said.is_empty()));
    n_of
}

/// 24 addenda in the suite; `MR_TIE_RETIRED=600` for the large run.
#[test]
fn addenda_after_retired_seeds() {
    let total = on_random(number("MR_TIE_RETIRED", 24), &|_, seed| {
        after_retired_seeds(seed)
    });
    for k in [
        "addenda with a new seat after a retired seed",
        "addenda with no new seat after a retired seed",
        "refused over plates of a card before",
        "refused: a retired seed's key",
        "refused: a live seed's key",
        "addenda with a warning",
        "addenda with none",
    ] {
        assert!(total.get(k).is_some_and(|n| *n > 0), "none: {k}");
    }
}

/// 24 cards in seconds; `MR_TIE_CASES=3000` for the large run.
#[test]
fn mr_ties_on_random_refugiums() {
    let cases = number("MR_TIE_CASES", 24);
    let core = std::env::var("MR_TIE_CORE").ok();
    let core_cases = number("MR_TIE_CORE_CASES", 200);
    // One card in six comes of an md1 card.
    let total = on_random(cases, &|i, seed| match i % 6 {
        5 => upgraded(seed),
        _ => case(seed, core.as_deref().filter(|_| i < core_cases)),
    });
    let cards: usize = total
        .iter()
        .filter(|(k, _)| **k == "cards" || k.starts_with("upgraded cards"))
        .map(|(_, n)| n)
        .sum();
    assert_eq!(cards as u64, cases);
}

/// `run` on `cases` seeds from `MR_TIE_SEED`'s on, over the cores; what they
/// did, printed.
fn on_random(cases: u64, run: &(dyn Fn(u64, u64) -> Counts + Sync)) -> Counts {
    let first = number("MR_TIE_SEED", 1);
    let next = std::sync::atomic::AtomicU64::new(0);
    let total = std::sync::Mutex::new(Counts::new());
    let failed = std::sync::Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= cases {
                        return;
                    }
                    let seed = first.wrapping_mul(1_000_003).wrapping_add(i);
                    let one = std::panic::AssertUnwindSafe(|| run(i, seed));
                    match std::panic::catch_unwind(one) {
                        Ok(n) => {
                            let mut t = total.lock().expect("lock");
                            for (k, v) in n {
                                *t.entry(k).or_default() += v;
                            }
                        }
                        Err(_) => failed.lock().expect("lock").push(seed),
                    }
                }
            });
        }
    });
    let total = total.into_inner().expect("lock");
    for (k, n) in &total {
        println!("{n:7}  {k}");
    }
    let failed = failed.into_inner().expect("lock");
    assert!(failed.is_empty(), "{} cases: {failed:?}", failed.len());
    total
}
