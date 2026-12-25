//! `mr upgrade` against `mr verify --seeds`, on random cases: right and
//! wrong fingerprints, letters and bindings, with and without seeds. Public
//! test seeds, testnet only.
//!
//! Each case knows whose key every seat of the card holds, so it knows what
//! a right card says (each seat's letter and master fingerprint). A card that
//! `upgrade` issues is given to `mr verify` with every holder's seed, and the
//! two judges must agree. `MR_UPGRADE_CASES` sets the number of cases, and
//! `MR_UPGRADE_SEED` the generator's seed.

use std::collections::BTreeMap;
use std::process::Output;

use bitcoin::bip32::Fingerprint;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

use crate::jf8_e_pr69::text;
use crate::m11_common::{mr, seeds_arg};
use crate::m13b_common::{self, Paths, Up, W};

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
}

const TEMPLATES: &[&str] = &[
    "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
    "wsh(sortedmulti(2,@0,@1))",
    "wsh(sortedmulti(2,@0,@1,@2))",
    "wsh(multi(2,@0,@1,@2))",
    "tr(@0,and_v(v:pk(@1),after(1260000)))",
    "tr(@0,sortedmulti_a(2,@1,@2))",
];

/// A case: the run, and whose key each seat of its card holds.
struct Case {
    up: Up,
    /// Card seat → the owner of the key there.
    holder: Vec<u8>,
    /// The owners whose seeds are given.
    seeded: Vec<u8>,
    /// Whether `--accept-typed-letter` names every seat.
    accepted: bool,
    what: Vec<String>,
}

impl Case {
    /// Whether a given seed proves seat `i`'s letter.
    fn proved(&self, i: u8) -> bool {
        self.seeded.contains(&self.holder[usize::from(i)])
    }

    /// Whether seat `i`'s letter is typed, no seed proves it, and another
    /// such seat has its origin path (errata E-LTR-1).
    fn one_path(&self, i: u8) -> bool {
        !self.proved(i)
            && (0..self.up.n())
                .any(|k| k != i && !self.proved(k) && self.up.path(k) == self.up.path(i))
    }
}

/// How the md1 (and the seat's own record) misstates seat `i`'s fingerprint.
fn wrong_fp(r: &mut Rng, up: &Up, i: u8) -> ([u8; 4], &'static str) {
    let j = (i + 1 + r.below(usize::from(up.n()) - 1) as u8) % up.n();
    match r.below(4) {
        0 => (
            up.seed(j).master_fingerprint().to_bytes(),
            "another seat's fingerprint",
        ),
        1 => (
            up.xpub(i).fingerprint().to_bytes(),
            "its xpub's own fingerprint",
        ),
        2 => ([0; 4], "00000000"),
        _ => {
            let mut f = up.seed(i).master_fingerprint().to_bytes();
            f[r.below(4)] ^= 1 << r.below(8);
            (f, "a mistyped fingerprint")
        }
    }
}

/// A case. `r2` draws what was added later, so that `r`'s cases stay.
fn case(r: &mut Rng, r2: &mut Rng) -> Case {
    let t = TEMPLATES[r.below(TEMPLATES.len())];
    let mut up = Up::new(t);
    let n = up.n();
    let mut what = vec![t.to_owned()];
    if r.pct(60) {
        up.paths = Paths::Shared;
        what.push("one path".into());
    }
    // Two seeds of one letter.
    if r.pct(10) {
        let i = r.below(usize::from(n));
        let j = (i + 1) % usize::from(n);
        let l = up.owners[j].seed().unwrap().letter();
        up.owners[i] = SeedSpec::tag(l, "m13b-second");
        what.push(format!("seats {i} and {j} have two seeds of one letter"));
    }
    let honest = up.clone();
    up.keyed = (0..n).filter(|_| r.pct(50)).collect();
    if r.pct(25) {
        up = up.fully_keyed();
    }
    what.push(format!("keyed {:?}", up.keyed));
    if r.pct(10) {
        up.md1_fps = false;
        what.push("md1 without fingerprints".into());
    }
    // The records, by seat.
    let mut holder: Vec<u8> = (0..n).collect();
    for i in 0..n {
        if up.keyed.contains(&i) && r.pct(25) {
            up.keys_for_keyed.push(i);
            what.push(format!("a record at the keyed seat {i}"));
        }
        if r.pct(25) {
            let (f, why) = wrong_fp(r, &honest, i);
            what.push(format!("seat {i}: the md1 declares {why}"));
            up.fp_over.insert(i, Some(f));
            // The record typed to agree with it, half the time.
            if r.pct(60) {
                what.push(format!("seat {i}: its record says the same"));
                let rec = honest.record(i);
                let at = rec.find('/').unwrap();
                up.record_over
                    .insert(i, format!("[{}{}", Fingerprint::from(f), &rec[at..]));
            }
        }
    }
    // Two seats swapped: the md1's fingerprints, the records, or both.
    if r.pct(20) {
        let i = r.below(usize::from(n)) as u8;
        let j = (i + 1) % n;
        let (fps, recs) = (r.pct(80), r.pct(80));
        if fps {
            for (a, b) in [(i, j), (j, i)] {
                up.fp_over
                    .insert(a, Some(honest.seed(b).master_fingerprint().to_bytes()));
            }
            what.push(format!(
                "seats {i} and {j}: the md1's fingerprints are swapped"
            ));
        }
        if recs && up.paths == Paths::Shared {
            up.record_over.insert(i, honest.record(j));
            up.record_over.insert(j, honest.record(i));
            what.push(format!("seats {i} and {j}: the records are swapped"));
            if !up.keyed.contains(&i) && !up.keyed.contains(&j) {
                holder.swap(usize::from(i), usize::from(j));
            }
        }
    }
    // The letters, typed.
    let mut map: Vec<char> = (0..n).map(|i| honest.letter(i)).collect();
    if r.pct(30) {
        let i = r.below(usize::from(n));
        map[i] = (b'A' + r.below(4) as u8) as char;
        what.push("one letter typed at random".into());
    }
    if r2.pct(25) {
        let i = r2.below(usize::from(n));
        let j = (i + 1) % usize::from(n);
        map.swap(i, j);
        what.push(format!("the letters of seats {i} and {j} are swapped"));
    }
    up.seat_map_off = true;
    // One creator whose kit holds every seed: a letter two seats take with
    // two fingerprints is named by each.
    let fp = |i: u8| {
        if up.md1_fps {
            let f = up.fp_over.get(&i).copied().flatten();
            return f.map_or_else(|| honest.seed(i).master_fingerprint(), Fingerprint::from);
        }
        up.record(i)[1..9].parse::<Fingerprint>().unwrap()
    };
    let mut named: BTreeMap<char, std::collections::BTreeSet<Fingerprint>> = BTreeMap::new();
    for i in 0..n {
        named.entry(map[usize::from(i)]).or_default().insert(fp(i));
    }
    let names: Vec<String> = named
        .iter()
        .flat_map(|(l, f)| {
            f.iter()
                .map(|f| match named[l].len() {
                    1 => l.to_string(),
                    _ => format!("{l}#{f}"),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let map: Vec<String> = map.iter().map(char::to_string).collect();
    up.extra.extend(["--seat-map".into(), map.join(",")]);
    what.push(format!("map {}", map.join(",")));
    up = up.roles(&[&format!("alice=creator:{}", names.join(","))]);
    // The seeds given.
    let seeded: Vec<u8> = if r.pct(50) {
        (0..n).filter(|_| r.pct(50)).collect()
    } else {
        Vec::new()
    };
    if !seeded.is_empty() {
        let s: Vec<&SeedSpec> = seeded
            .iter()
            .map(|i| &honest.owners[usize::from(*i)])
            .collect();
        up.extra.extend(["--seeds".into(), seeds_arg(&s)]);
        what.push(format!("seeds of {seeded:?}"));
    }
    if r.pct(10) {
        up.extra.push("--no-fingerprints".into());
        what.push("--no-fingerprints".into());
    }
    let accepted = r.pct(50);
    if accepted {
        for i in 0..n {
            up.extra
                .extend(["--accept-typed-letter".into(), format!("@{i}")]);
        }
        what.push("every typed letter accepted".into());
    }
    if (0..n).any(|i| !up.keyed.contains(&i)) || r.pct(20) {
        up.witness = W::Raw(if r.pct(50) {
            what.push("the wallet's descriptor".into());
            vec![
                "--witness-descriptor".into(),
                honest.wallet_descriptor(false),
            ]
        } else {
            what.push("a funded address".into());
            vec![
                "--funded-address".into(),
                honest.address(0, false),
                "--index".into(),
                "0".into(),
            ]
        });
    }
    Case {
        up,
        holder,
        seeded,
        accepted,
        what,
    }
}

/// What is false on the issued card, by seat.
struct Wrong {
    letter: Vec<u8>,
    fingerprint: Vec<u8>,
}

fn wrong(c: &Case, card: &mr_codec::card::Card) -> Wrong {
    let d = card.descriptor();
    let letters = &card.seat_letters;
    let mut w = Wrong {
        letter: Vec::new(),
        fingerprint: Vec::new(),
    };
    for i in 0..c.up.n() {
        let s = c.up.owners[usize::from(c.holder[usize::from(i)])]
            .seed()
            .unwrap();
        if letters[usize::from(i)] != s.letter() {
            w.letter.push(i);
        }
        let f = d
            .tlv
            .fingerprints
            .iter()
            .flatten()
            .find(|(k, _)| *k == i)
            .map(|(_, f)| *f);
        if f.is_some_and(|f| f != [0; 4] && f != s.master_fingerprint().to_bytes()) {
            w.fingerprint.push(i);
        }
    }
    w
}

/// `mr verify` of `card` with every holder's seed, and each seat's key as
/// the card asks for it where a seed alone fills no seat.
fn judge(c: &Case, o: &Output, card: &mr_codec::card::Card) -> Output {
    let mut a = vec!["verify".to_owned()];
    a.extend(m13b_common::card_of(o));
    a.extend(["--network".into(), "testnet".into(), "--seeds".into()]);
    let mut specs: BTreeMap<String, &SeedSpec> = BTreeMap::new();
    for s in &c.up.owners {
        specs.insert(s.0.clone(), s);
    }
    a.push(seeds_arg(&specs.into_values().collect::<Vec<_>>()));
    let fps = &card.descriptor().tlv.fingerprints;
    let mut keys = Vec::new();
    for i in 0..c.up.n() {
        let declared = fps.iter().flatten().find(|(k, _)| *k == i).map(|(_, f)| *f);
        let h = c.holder[usize::from(i)];
        let s = c.up.owners[usize::from(h)].seed().unwrap();
        let x = s.xpub_at(&c.up.path(i), Network::Testnet).unwrap();
        match declared {
            Some([0, 0, 0, 0]) => keys.push(format!("@{i}=[00000000/{}]{x}", c.up.path(i))),
            None => keys.push(format!(
                "@{i}=[{}/{}]{x}",
                s.master_fingerprint(),
                c.up.path(i)
            )),
            Some(_) => {}
        }
    }
    if !keys.is_empty() {
        a.push("--keys".into());
        a.extend(keys);
    }
    mr(&a)
}

/// Whether recovery finds and mends the wrong letters of `card`: `member
/// --for-spend` with every holder's seed seats each by its fingerprint and
/// says that the card's letter is wrong.
fn mended(c: &Case, o: &Output, wrong: &[u8]) -> bool {
    let mut a = vec!["member".to_owned()];
    a.extend(m13b_common::card_of(o));
    a.extend(["--network".into(), "testnet".into(), "--seeds".into()]);
    let mut specs: BTreeMap<String, &SeedSpec> = BTreeMap::new();
    for s in &c.up.owners {
        specs.insert(s.0.clone(), s);
    }
    a.push(seeds_arg(&specs.into_values().collect::<Vec<_>>()));
    a.extend(["--epoch", "0", "--slot", "0", "--for-spend"].map(str::to_owned));
    a.extend(crate::m11_common::tip_args());
    let v = mr(&a);
    let t = text(&v);
    v.status.success()
        && wrong
            .iter()
            .all(|i| t.contains("card letter ") && t.contains(&format!(" for seat {i}, seed ")))
}

/// One case's outcome.
#[derive(Debug)]
struct Outcome {
    exit: i32,
    issued: bool,
    /// Why it is wrong, for a wrong card issued.
    classes: Vec<String>,
    /// A card issued though letters at one path had neither a proof nor the
    /// consent.
    no_consent: bool,
    judged: Option<i32>,
    report: String,
}

fn run_case(k: usize, seed: u64) -> Outcome {
    let mut r = Rng(seed ^ (k as u64).wrapping_mul(0xa076_1d64_78bd_642f));
    let mut r2 = Rng(!r.0);
    let c = case(&mut r, &mut r2);
    let fps_on = !c.up.extra.iter().any(|a| a == "--no-fingerprints");
    let pairs: Vec<u8> = (0..c.up.n()).filter(|i| c.one_path(*i)).collect();
    let o = c.up.run();
    let t = text(&o);
    let exit = o.status.code().unwrap_or(-1);
    let issued = exit == 0;
    let mut classes = Vec::new();
    let mut no_consent = false;
    let mut judged = None;
    let mut report = format!("case {k}: {}\n", c.what.join("; "));
    if issued {
        let card = m13b_common::minted_card(&o, Network::Testnet);
        let w = wrong(&c, &card);
        for i in &w.fingerprint {
            let said = t.contains(&format!("seat {i}: the md1 declares "))
                || (t.contains(&format!("seat @{i}: master fingerprint"))
                    && t.contains("was not checked"));
            classes.push(format!(
                "fingerprint, {} seat, {}",
                if c.up.keyed.contains(i) {
                    "keyed"
                } else {
                    "unkeyed"
                },
                if said { "said" } else { "NOT SAID" }
            ));
        }
        let zero = card
            .descriptor()
            .tlv
            .fingerprints
            .iter()
            .flatten()
            .any(|(_, f)| *f == [0; 4]);
        for i in &w.letter {
            let line = t
                .lines()
                .find(|l| l.contains(&format!("seat {i}: letter ")) && l.contains("typed, not"));
            classes.push(format!(
                "letter, {}",
                match line {
                    None => "NOT SAID",
                    Some(l) if l.contains("cannot be corrected at recovery") => {
                        if c.accepted {
                            "accepted by flag"
                        } else {
                            "NO CONSENT"
                        }
                    }
                    Some(_) if pairs.contains(i) => {
                        if c.accepted {
                            "one path, accepted by flag"
                        } else {
                            "one path, NO CONSENT"
                        }
                    }
                    // A wrong fingerprint or a `00000000` elsewhere on the
                    // card stops the recovery run for a reason of its own.
                    Some(_) if zero || !w.fingerprint.is_empty() => "alone at its path, said",
                    Some(_) if mended(&c, &o, &w.letter) => "alone at its path, said and mended",
                    Some(_) => "alone at its path, NOT MENDED",
                }
            ));
        }
        no_consent = fps_on && !pairs.is_empty() && !c.accepted;
        let v = judge(&c, &o, &card);
        judged = v.status.code();
        report.push_str(&format!(
            "upgrade:\n{}\nverify exit {judged:?}:\n{}\n",
            t,
            text(&v)
        ));
    } else {
        report.push_str(&format!("exit {exit}: {t}\n"));
        // The consent is asked for only where it is needed: never of a run
        // that gave it, nor where a seed proves every letter but one.
        if t.contains("share the origin path") {
            classes.push(if c.accepted || pairs.is_empty() || !fps_on {
                "CONSENT ASKED FOR NOTHING".into()
            } else {
                "letters at one path".into()
            });
        } else if exit == 8 && t.contains("typed, not checked against a seed") {
            classes.push("a letter that recovery cannot correct".into());
        }
    }
    Outcome {
        exit,
        issued,
        classes,
        no_consent,
        judged,
        report,
    }
}

#[test]
fn upgrade_random_judged_by_verify() {
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let cases = env("MR_UPGRADE_CASES").unwrap_or(120) as usize;
    let seed = env("MR_UPGRADE_SEED").unwrap_or(1225);
    let threads = 6;
    let mut all: Vec<(usize, Outcome)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    (t..cases)
                        .step_by(threads)
                        .map(|k| (k, run_case(k, seed)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    all.sort_by_key(|(k, _)| *k);
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut shown: BTreeMap<String, usize> = BTreeMap::new();
    let mut bad = Vec::new();
    for (k, o) in &all {
        let key = match (o.issued, o.classes.is_empty(), o.judged) {
            (false, true, _) => format!("refused, exit {}", o.exit),
            (false, false, _) => {
                format!("refused, exit {}: {}", o.exit, o.classes.join(" + "))
            }
            (true, true, Some(0)) => "issued, right, verify passes".into(),
            (true, false, Some(j)) if j != 0 => {
                format!("issued, WRONG, verify refuses: {}", o.classes.join(" + "))
            }
            (true, r, j) => format!(
                "JUDGES DISAGREE: right {r}, verify exit {j:?}: {}",
                o.classes.join(" + ")
            ),
        };
        let key = if o.no_consent {
            format!("{key}; letters at one path, NO CONSENT")
        } else {
            key
        };
        *tally.entry(key.clone()).or_default() += 1;
        // A wrong letter or fingerprint that nothing in the run can check is
        // issued with a line that says so (errata E98, E125; the consent of
        // `--accept-typed-letter`, which seats that share an origin path need
        // too: errata E-LTR-1); any other wrong card, any card on which the
        // judges disagree, and a consent asked for nothing fail.
        if ["NOT SAID", "NO CONSENT", "NOT MENDED", "FOR NOTHING"]
            .iter()
            .any(|w| key.contains(w))
            || key.starts_with("JUDGES")
        {
            bad.push(*k);
        }
        let n = shown.entry(key.clone()).or_default();
        if *n < 3 {
            *n += 1;
            println!("### {key}\n{}", o.report);
        }
    }
    for (k, n) in &tally {
        println!("TALLY {n:5} {k}");
    }
    println!("TALLY cases {cases}, seed {seed}");
    assert!(bad.is_empty(), "{} cases: {bad:?}", bad.len());
}
