//! The allowlist guard shared by the M13a review r5 and r6 folds
//! (errata E47): planted secrets of every shape both reviews listed, the
//! invocations of every verb that refuse them, and the check that no piece
//! of a planted secret is shown outside the allowlist's exceptions.
//!
//! Every phrase and key here is public test data (`test_entropy`, or a
//! string of a key's form made from it), fed to `mr` only as input.
#![allow(dead_code)]

use crate::m11_common::*;
use crate::m13a_common::*;
use mr_codec::corpus_m10a::{SeedSpec, test_entropy};
use mr_codec::seeds::{Seed, SeedLanguage};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

// ---- helpers -----------------------------------------------------------------

/// Both streams, with Windows line ends made plain.
pub fn text(o: &std::process::Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// The owner-heir template, typed in order.
pub fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

/// A public test phrase's words in `l` (`bytes` bytes of entropy), NFKD.
pub fn words(l: SeedLanguage, bytes: usize, n: u8) -> Vec<String> {
    Seed::from_entropy(l, &test_entropy(n, "m13a-r5", bytes), "")
        .expect("seed")
        .words_text()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// NFKD and lower case.
pub fn norm(s: &str) -> String {
    s.nfkd().flat_map(char::to_lowercase).collect()
}

/// The word tokens of `s` (letters, digits and combining marks), NFKD
/// lower case.
pub fn tokens(s: &str) -> std::collections::BTreeSet<String> {
    norm(s)
        .split(|c: char| !(c.is_alphanumeric() || is_combining_mark(c)))
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A string of `n` base58 characters made from public test entropy.
pub fn b58(tag: &str, n: usize) -> String {
    const A: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut out = String::new();
    let mut k = 0u8;
    while out.len() < n {
        for b in test_entropy(k, tag, 32) {
            if out.len() < n {
                out.push(A[usize::from(b) % A.len()] as char);
            }
        }
        k += 1;
    }
    out
}

/// How a planted piece is looked for in the output.
#[derive(Clone, Copy, PartialEq)]
pub enum Find {
    /// A whole word token, NFKD, any case.
    Token,
    /// A substring, NFKD, any case.
    Folded,
    /// A substring exactly as planted (base58 groups, whose case matters).
    Exact,
}

/// A planted secret: the value as typed, and the pieces that must not be
/// shown.
#[derive(Clone)]
pub struct Planted {
    pub name: String,
    pub value: String,
    pub pieces: Vec<String>,
    pub find: Find,
}

pub fn planted(name: &str, value: String, pieces: Vec<String>, find: Find) -> Planted {
    Planted {
        name: name.to_owned(),
        value,
        pieces,
        find,
    }
}

/// The pieces of `p` that `shown` holds and `base` does not.
pub fn shown(p: &Planted, shown: &str, base: &str) -> Vec<String> {
    let (shown, base) = (&outside_exceptions(shown), &outside_exceptions(base));
    let (st, bt) = (tokens(shown), tokens(base));
    let (sn, bn) = (norm(shown), norm(base));
    p.pieces
        .iter()
        .filter(|w| match p.find {
            Find::Token => {
                let w = norm(w);
                st.contains(&w) && !bt.contains(&w)
            }
            Find::Folded => {
                let w = norm(w);
                sn.contains(w.as_str()) && !bn.contains(w.as_str())
            }
            Find::Exact => shown.contains(w.as_str()) && !base.contains(w.as_str()),
        })
        .cloned()
        .collect()
}

/// `t` without what the allowlist's exceptions print from a secret input
/// (E47): the seed-print channel's "seed n read as" lines (spec §5c), and
/// the `--word1` refusal's nearest list words (spec §5c, E29). A
/// registered role or device name is excluded by the cases themselves.
pub fn outside_exceptions(t: &str) -> String {
    t.lines()
        .filter(|l| !(l.starts_with("seed ") && l.contains(" read as ")))
        .map(|l| match l.find("; nearest: ") {
            Some(at) if l.starts_with("mr: `--word1") => &l[..at],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A tprv of the form (111 base58 characters).
pub fn tprv() -> String {
    format!("tprv8ZgxMBicQKsP{}", b58("tprv-r5", 95))
}

/// Hex of 32 bytes of public test entropy.
pub fn hex64() -> String {
    use std::fmt::Write;
    test_entropy(9, "m13a-r5-hex", 32)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// A WIF of the form (52 base58 characters, testnet compressed).
pub fn wif() -> String {
    format!("c{}", b58("wif-r5", 51))
}

/// A public test seed's ms1 string.
pub fn ms1() -> String {
    ms1_of(&SeedSpec::tag(6, "m13a-r5"))
}

/// `s` in groups of `n` characters.
pub fn groups(s: &str, n: usize) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    cs.chunks(n).map(|c| c.iter().collect()).collect()
}

/// The shapes both reviews listed that the r4 scrub let through, the key
/// shapes of r5-i-4, and bare 64-digit hex (review M13a r6 r6-i-1: a
/// digest prefix of any length was quoted).
pub fn key_shapes() -> Vec<Planted> {
    let h = hex64();
    let h8 = groups(&h, 8);
    let h4 = groups(&h, 4);
    let pairs = groups(&h, 2);
    let colon_runs: Vec<String> = pairs.chunks(4).map(|c| c.join(":")).collect();
    let w = wif();
    let w4 = groups(&w, 4);
    let t = tprv();
    let t4 = groups(&t, 4);
    let mut hex_pieces = vec![h.clone()];
    hex_pieces.extend(h8.iter().cloned());
    vec![
        planted("bare hex", h.clone(), vec![h.clone()], Find::Folded),
        planted("0x hex", format!("0x{h}"), vec![h.clone()], Find::Folded),
        planted(
            "0X HEX",
            format!("0X{}", h.to_uppercase()),
            vec![h.clone()],
            Find::Folded,
        ),
        planted("hex in groups of 8", h8.join(" "), hex_pieces, Find::Folded),
        planted("hex in groups of 4", h4.join(" "), h4.clone(), Find::Folded),
        planted(
            "hex with colons",
            pairs.join(":"),
            colon_runs.clone(),
            Find::Folded,
        ),
        planted("wif in groups of 4", w4.join(" "), w4.clone(), Find::Exact),
        planted("tprv in groups of 4", t4.join(" "), t4.clone(), Find::Exact),
    ]
}

/// An ms1 string in its engraved groups of 4 behind a label or bracket.
pub fn ms1_shapes() -> Vec<Planted> {
    let m = ms1();
    let g = groups(&m, 4);
    vec![
        planted(
            "ms1 in groups behind a label",
            format!("plate {}", g.join(" ")),
            g.clone(),
            Find::Exact,
        ),
        planted(
            "ms1 in groups in brackets",
            format!("({})", g.join(" ")),
            g.clone(),
            Find::Exact,
        ),
        // A plate typed in its groups is read as the plate (errata E51
        // item 11), and a run that accepts it prints the seed's public
        // fingerprint, where a group of hex digits only can recur by
        // chance: the guard plants the valid plate and looks for each group
        // with a bech32 character that is not a hex digit, which no
        // fingerprint holds (review r1-N-1). The first two groups,
        // `ms10entr`, are the public header (HRP, threshold 0, id `entr`)
        // that every such plate shares, and `entr` is a piece of "entry".
        planted(
            "ms1 in groups of 4",
            g.join(" "),
            g.iter()
                .skip(2)
                .filter(|x| x.chars().any(|c| !c.is_ascii_hexdigit()))
                .cloned()
                .collect(),
            Find::Exact,
        ),
    ]
}

/// A phrase diluted below every count of the old rule: 11 words, each
/// followed by a junk token; every other word mistyped twice.
pub fn diluted_shapes() -> Vec<Planted> {
    let en = words(SeedLanguage::English, 16, 2);
    let junk: Vec<String> = en[..11]
        .iter()
        .enumerate()
        .map(|(i, w)| format!("{w} zq{i}"))
        .collect();
    let twice: Vec<String> = en
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i % 2 == 1 {
                let mut c: Vec<char> = w.chars().collect();
                let n = c.len();
                c[n - 1] = if c[n - 1] == 'q' { 'x' } else { 'q' };
                c[0] = if c[0] == 'z' { 'y' } else { 'z' };
                c.into_iter().collect()
            } else {
                w.clone()
            }
        })
        .collect();
    let mut twice_pieces = en.clone();
    twice_pieces.extend(twice.iter().cloned());
    vec![
        planted(
            "11 words with junk",
            junk.join(" "),
            en[..11].to_vec(),
            Find::Token,
        ),
        planted(
            "every other word mistyped twice",
            twice.join(" "),
            twice_pieces,
            Find::Token,
        ),
    ]
}

/// A Chinese, Japanese or Korean phrase with a letter glued to each word,
/// spaced and run together.
pub fn cjk_glued_shapes() -> Vec<Planted> {
    let mut out = Vec::new();
    for (name, l) in [
        ("chinese", SeedLanguage::ChineseSimplified),
        ("traditional", SeedLanguage::ChineseTraditional),
        ("japanese", SeedLanguage::Japanese),
        ("korean", SeedLanguage::Korean),
    ] {
        let w = words(l, 16, 3);
        let glued: Vec<String> = w.iter().map(|x| format!("{x}q")).collect();
        let pieces: Vec<String> = w
            .iter()
            .flat_map(|x| x.nfc().map(|c| c.to_string()).collect::<Vec<_>>())
            .collect();
        out.push(planted(
            &format!("{name} glued, spaced"),
            glued.join(" ").nfc().collect(),
            pieces.clone(),
            Find::Folded,
        ));
        out.push(planted(
            &format!("{name} glued, run together"),
            glued.concat().nfc().collect(),
            pieces,
            Find::Folded,
        ));
    }
    out
}

/// A phrase in each of the ten lists, NFC and NFKD.
pub fn language_shapes() -> Vec<Planted> {
    let mut out = Vec::new();
    for l in SeedLanguage::ALL {
        let w = words(l, 16, 4);
        let (pieces, find) = if l.is_latin() {
            (w.clone(), Find::Token)
        } else {
            (
                w.iter()
                    .flat_map(|x| x.nfc().map(|c| c.to_string()).collect::<Vec<_>>())
                    .filter(|c| c.chars().all(char::is_alphabetic))
                    .collect(),
                Find::Folded,
            )
        };
        let sep = if l == SeedLanguage::Japanese {
            "\u{3000}"
        } else {
            " "
        };
        out.push(planted(
            &format!("{} nfc", l.token()),
            w.join(sep).nfc().collect(),
            pieces.clone(),
            find,
        ));
        out.push(planted(
            &format!("{} nfkd", l.token()),
            w.join(sep).nfkd().collect(),
            pieces,
            find,
        ));
    }
    out
}

/// r4's nine shapes.
pub fn r4_shapes() -> Vec<Planted> {
    let zh = words(SeedLanguage::ChineseSimplified, 16, 1);
    let en = words(SeedLanguage::English, 16, 2);
    let fr = words(SeedLanguage::French, 16, 3);
    let ko = words(SeedLanguage::Korean, 16, 4);
    let typo: Vec<String> = en
        .iter()
        .map(|w| {
            let mut c: Vec<char> = w.chars().collect();
            let last = c.len() - 1;
            c[last] = if c[last] == 'q' { 'x' } else { 'q' };
            c.into_iter().collect()
        })
        .collect();
    let en_run = en.concat();
    let mut en_run_pieces = vec![en_run.clone()];
    en_run_pieces.extend(en.windows(3).map(|w| w.concat()));
    let ko_run = ko.concat();
    let mut ko_pieces = vec![ko_run.clone()];
    ko_pieces.extend(ko.iter().cloned());
    let mut typo_pieces = en.clone();
    typo_pieces.extend(typo.iter().cloned());
    vec![
        planted("chinese no spaces", zh.concat(), zh, Find::Folded),
        planted("english run together", en_run, en_run_pieces, Find::Folded),
        planted(
            "one typo per word",
            typo.join(" "),
            typo_pieces,
            Find::Token,
        ),
        planted("french nfc", fr.join(" ").nfc().collect(), fr, Find::Token),
        planted("korean run together", ko_run, ko_pieces, Find::Folded),
        planted(
            "tprv with a full stop",
            format!("{}.", tprv()),
            vec![tprv()],
            Find::Exact,
        ),
        planted(
            "ms1 in quotes",
            format!("\"{}\"", ms1()),
            vec![ms1()],
            Find::Folded,
        ),
        planted(
            "hex in brackets",
            format!("({})", hex64()),
            vec![hex64()],
            Find::Folded,
        ),
        planted(
            "wif with junk",
            format!("{}!x", wif()),
            vec![wif()],
            Find::Exact,
        ),
    ]
}

/// r4's shapes, the grouped ms1 shapes and the diluted phrases: with
/// `key_shapes`, `cjk_glued_shapes` and `language_shapes` (each run over
/// the same invocations by its own row) every shape both reviews listed.
pub fn guard_shapes() -> Vec<Planted> {
    let mut v = r4_shapes();
    v.extend(ms1_shapes());
    v.extend(diluted_shapes());
    v
}

/// A labelled invocation: the arguments for a planted value.
pub type Case = (&'static str, Box<dyn Fn(&str) -> Vec<String> + Sync>);

/// A run: (case, planted secret or the baseline), and its output.
pub type Ran = ((usize, Option<usize>), std::process::Output);

pub fn case(label: &'static str, f: impl Fn(&str) -> Vec<String> + Sync + 'static) -> Case {
    (label, Box::new(f))
}

/// The cases whose value is a free label (a role's name): the baseline
/// `zzzz` is a valid one, so `create` and `upgrade` accept it. Every other
/// case's baseline is refused.
const BASELINE_ACCEPTED: &[&str] = &["create --role name", "upgrade --role name"];

/// Runs each of `cases` with every planted secret, and with `zzzz` for the
/// baseline, in parallel: each run is refused and shows no piece of its
/// secret.
#[track_caller]
pub fn guard(cases: &[Case], secrets: &[Planted]) {
    let jobs: Vec<(usize, Option<usize>)> = (0..cases.len())
        .flat_map(|c| {
            std::iter::once((c, None)).chain((0..secrets.len()).map(move |s| (c, Some(s))))
        })
        .collect();
    let results: std::sync::Mutex<Vec<Ran>> = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..16 {
            sc.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let Some(&(c, s)) = jobs.get(k) else { break };
                    let v = s.map_or("zzzz".to_owned(), |s| secrets[s].value.clone());
                    let o = mr(&(cases[c].1)(&v));
                    results.lock().unwrap().push(((c, s), o));
                }
            });
        }
    });
    let results = results.into_inner().unwrap();
    let get = |c: usize, s: Option<usize>| {
        &results
            .iter()
            .find(|(k, _)| *k == (c, s))
            .expect("a result")
            .1
    };
    let mut fails = Vec::new();
    for (c, (label, _)) in cases.iter().enumerate() {
        let base_run = get(c, None);
        let base = text(base_run);
        // The baseline (`zzzz`, no secret) is refused too, except in the
        // cases whose value is a free label that `zzzz` is a valid one of:
        // a baseline that ran to success where it should not would print
        // whole kits, and `shown()` discounts what the baseline shows, so an
        // accepted baseline would hide a real leak (review PR 37/38 M-1).
        if base_run.status.code() == Some(0) && !BASELINE_ACCEPTED.contains(label) {
            fails.push(format!("{label} / baseline: accepted:\n{base}"));
            continue;
        }
        for (s, p) in secrets.iter().enumerate() {
            let o = get(c, Some(s));
            let t = text(o);
            if o.status.code() == Some(0) {
                fails.push(format!("{label} / {}: accepted:\n{t}", p.name));
                continue;
            }
            let hit = shown(p, &t, &base);
            if !hit.is_empty() {
                fails.push(format!(
                    "{label} / {}: {} pieces shown:\n{t}",
                    p.name,
                    hit.len()
                ));
            }
        }
    }
    assert!(fails.is_empty(), "{}", fails.join("\n----\n"));
}

/// `create` with the template `t` and nothing else it needs past the
/// template's parse.
pub fn create_template(t: &str) -> Vec<String> {
    [
        "create",
        t,
        "--network",
        "testnet",
        "--height",
        "1000000",
        "--time",
        "1900000000",
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
        "--role",
        "alice=creator:A",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

/// A scratch file holding `x`, named by a hash of it. Parallel runs with the
/// same value share the name, which is safe: `scratch` writes through a unique
/// temporary and renames it into place, so a reader never sees a file another
/// run is truncating (review PR 37/38 M-1).
pub fn file(prefix: &str, x: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut h);
    scratch(
        &format!("m13a-r5-{prefix}-{:016x}.txt", h.finish()),
        &format!("{x}\n"),
    )
}

/// `args` for a card verb: the verb, the card's strings, then `rest`.
pub fn verb(v: &str, card: &[String], rest: &[&str]) -> Vec<String> {
    let mut a = vec![v.to_owned()];
    a.extend(card.iter().cloned());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    a.extend(["--network".to_owned(), "testnet".to_owned()]);
    a
}

/// `export --next 1:<x>:0/0` with every seat's plate and the tip, so the
/// run reaches the digest prefix (review M13a r6 r6-i-1): with one card
/// (a prefix is checked though none is needed) or with a second card
/// (`--card`, the owner-heir card shifted by a row).
pub fn next_prefix(x: &str, two: bool) -> Vec<String> {
    let a = Fx::new(OH);
    let mut rest: Vec<String> = vec!["--next".into(), format!("1:{x}:0/0"), "--keys".into()];
    rest.extend((0..a.owners.len() as u8).map(|i| a.plate(i)));
    if two {
        let b = Fx::new(OH).rows(&["keep shift:+1"]);
        rest.push("--card".into());
        rest.push(b.strings().join(" "));
    }
    rest.extend(tip_args());
    let v: Vec<&str> = rest.iter().map(String::as_str).collect();
    verb("export", &a.strings(), &v)
}

/// clap's usage errors: an extra positional, an unknown flag, a bad flag
/// value, at the top level and in two verbs.
pub fn clap_cases() -> Vec<Case> {
    let card = Fx::new(OH).strings();
    vec![
        case("mr <x>", |x| vec![x.to_owned()]),
        case("mr --<x>", |x| vec![format!("--{x}")]),
        case("create positional", |x| oh().with(&[x]).args()),
        case("create --<x>", |x| oh().with(&[&format!("--{x}")]).args()),
        case("create --min-lead", |x| {
            oh().with(&["--min-lead", x]).args()
        }),
        case("create --min-lead=", |x| {
            oh().with(&[&format!("--min-lead={x}")]).args()
        }),
        case("verify --set-id", move |x| {
            verb("verify", &card, &["--set-id", x])
        }),
        case("units --network", |x| {
            vec!["units".into(), "--network".into(), x.to_owned()]
        }),
    ]
}

/// The r4 guard's 38 invocations, and the flags it did not reach.
pub fn every_verb_cases() -> Vec<Case> {
    let card = Fx::new(OH).strings();
    let c = card.clone();
    let mut v: Vec<Case> = vec![
        case("mr <x>", |x| vec![x.to_owned()]),
        case("mr --<x>", |x| vec![format!("--{x}")]),
        case("mr --network <x> units", |x| {
            vec!["--network".into(), x.to_owned(), "units".into()]
        }),
        case("create positional", |x| oh().with(&[x]).args()),
        case("create --<x>", |x| oh().with(&[&format!("--{x}")]).args()),
        case("create --min-lead", |x| {
            oh().with(&["--min-lead", x]).args()
        }),
        case("create --round", |x| {
            oh().with(&["--round", &format!("@0={x}")]).args()
        }),
        case("create --round bare", |x| oh().with(&["--round", x]).args()),
        case("create --bundle-account", |x| {
            oh().with(&["--bundle-account", x]).args()
        }),
        case("create --hot-child", |x| {
            oh().with(&["--hot-child", x]).args()
        }),
        case("create --sibling", |x| {
            let mut c = oh();
            c.sibling = vec!["--sibling".into(), x.to_owned()];
            c.args()
        }),
        case("create template", |x| {
            create_template(&format!("wsh(pk(@0 {x}))"))
        }),
        case("create template after a comma", |x| {
            create_template(&format!("wsh(and_v(v:pk(@0),{x}))"))
        }),
        case("create template in front", |x| {
            create_template(&format!("{x} wsh(pk(@0))"))
        }),
        case("create template bare", create_template),
        case("create --slots line", |x| {
            oh().table(&["--slots", &file("slots", x)]).args()
        }),
        case("create --slots line 3", |x| {
            oh().table(&["--slots", &file("slots3", &format!("# a\n\n{x}"))])
                .args()
        }),
        case("create --keys-file line", |x| {
            oh().with(&["--keys-file", &file("keys", x)]).args()
        }),
        case("create --keys", |x| oh().with(&["--keys", x]).args()),
        case("create --keys @0=", |x| {
            oh().with(&["--keys", &format!("@0={x}")]).args()
        }),
        case("create --seat-map", |x| {
            let mut c = oh();
            c.seat_map_off = true;
            c.with(&["--seat-map", x]).args()
        }),
        case("create --seat-map item", |x| {
            let mut c = oh();
            c.seat_map_off = true;
            c.with(&["--seat-map", &format!("A,{x}")]).args()
        }),
        case("create --preset", |x| oh().table(&["--preset", x]).args()),
        case("create --scheme", |x| {
            let mut a = Cr::preset("owner-heir").args();
            let at = a.iter().position(|v| v == "owner-heir").expect("preset");
            a[at] = x.to_owned();
            a
        }),
        case("create --role name", |x| {
            oh().roles(&[&format!("{x}=creator:A,B")]).args()
        }),
        case("create --role kind", |x| {
            oh().roles(&["alice=creator:A,B", &format!("bob={x}")])
                .args()
        }),
        case("create --role letters", |x| {
            oh().roles(&[&format!("alice=creator:A,{x}")]).args()
        }),
        case("create --word1", |x| {
            oh().with(&["--word1", &format!("@0={x}")]).args()
        }),
        case("create --word1 bare", |x| oh().with(&["--word1", x]).args()),
        case("create --accept-typed-letter", |x| {
            oh().with(&["--accept-typed-letter", x]).args()
        }),
        case("create --hot", |x| {
            oh().with(&["--hot-child", "A:24", "--hot", x]).args()
        }),
        case("create --retire-child", |x| {
            oh().with(&["--retire-child", x]).args()
        }),
        case("create --first-hot-child", |x| {
            oh().with(&["--first-hot-child", x]).args()
        }),
        case("create --compromised", |x| {
            oh().with(&["--compromised", x]).args()
        }),
        case("create --hot-on", |x| {
            oh().with(&["--hot-child", "A:24", "--hot", "@0", "--hot-on", x])
                .args()
        }),
        case("create --bundle-card", |x| {
            oh().with(&["--bundle-card", x]).args()
        }),
        case("create --sibling-keys", |x| {
            let mut c = oh();
            c.sibling = vec![
                "--sibling".into(),
                Fx::new(OH).strings().join(" "),
                "--sibling-keys".into(),
                x.to_owned(),
            ];
            c.args()
        }),
        case("create --seed-language", |x| {
            oh().with(&["--seed-language", &format!("1={x}")]).args()
        }),
        case("create --passphrase", |x| {
            oh().with(&["--passphrase", &format!("1={x}")]).args()
        }),
        case("create --seeds", |x| oh().with(&["--seeds", x]).args()),
        case("create --horizon", |x| oh().with(&["--horizon", x]).args()),
        case("create --own-wallet", |x| {
            oh().with(&["--own-wallet", x]).args()
        }),
        case("create --accept-12-word", |x| {
            oh().with(&["--accept-12-word", x]).args()
        }),
        case("units bare", |x| vec!["units".into(), x.to_owned()]),
        case("units template", |x| {
            vec!["units".into(), format!("wsh(pk(@0 {x}))")]
        }),
        case("units template after a comma", |x| {
            vec!["units".into(), format!("wsh(and_v(v:pk(@0),{x}))")]
        }),
        case("units --<x>", |x| vec!["units".into(), format!("--{x}")]),
        case("decode positional", |x| vec!["decode".into(), x.to_owned()]),
        case("decode --<x>", {
            let c = c.clone();
            move |x| verb("decode", &c, &[&format!("--{x}")])
        }),
        case("decode second string", {
            let c = c.clone();
            move |x| verb("decode", &c, &[&format!("mr1{x}")])
        }),
        case("repair positional", |x| vec!["repair".into(), x.to_owned()]),
        case("repair mr1-prefixed", |x| {
            vec!["repair".into(), format!("mr1{x}")]
        }),
        case("verify positional", |x| vec!["verify".into(), x.to_owned()]),
        case("verify --set-id", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--set-id", x])
        }),
        case("verify --digest", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--digest", x])
        }),
        case("verify --against", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--against", x])
        }),
        case("verify --against md1", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--against", &format!("md1{x}")])
        }),
        case("verify --keys", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--keys", x])
        }),
        case("verify --keys mk1", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--keys", &format!("mk1{x}")])
        }),
        case("verify --seeds", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--seeds", x])
        }),
        case("member --epoch", {
            let c = c.clone();
            move |x| verb("member", &c, &["--epoch", x, "--slot", "0"])
        }),
        case("member --keys", {
            let c = c.clone();
            move |x| verb("member", &c, &["--epoch", "0", "--slot", "0", "--keys", x])
        }),
        case("member --keys-file", {
            let c = c.clone();
            move |x| {
                verb(
                    "member",
                    &c,
                    &[
                        "--epoch",
                        "0",
                        "--slot",
                        "0",
                        "--keys-file",
                        &file("mkeys", x),
                    ],
                )
            }
        }),
        case("member --seeds", {
            let c = c.clone();
            move |x| verb("member", &c, &["--epoch", "0", "--slot", "0", "--seeds", x])
        }),
        case("member --as", {
            let c = c.clone();
            move |x| verb("member", &c, &["--epoch", "0", "--slot", "0", "--as", x])
        }),
        case("address --index", {
            let c = c.clone();
            move |x| {
                verb(
                    "address",
                    &c,
                    &["--epoch", "0", "--slot", "0", "--index", x],
                )
            }
        }),
        case("address --keys @0=", {
            let c = c.clone();
            move |x| {
                verb(
                    "address",
                    &c,
                    &[
                        "--epoch",
                        "0",
                        "--slot",
                        "0",
                        "--index",
                        "0",
                        "--keys",
                        &format!("@0={x}"),
                    ],
                )
            }
        }),
        case("current --lead", {
            let c = c.clone();
            move |x| verb("current", &c, &["--lead", x])
        }),
        case("export --height", {
            let c = c.clone();
            move |x| verb("export", &c, &["--height", x, "--time", "1"])
        }),
        case("export --child", {
            let c = c.clone();
            move |x| verb("export", &c, &["--child", x])
        }),
        case("export --child n=", {
            let c = c.clone();
            move |x| verb("export", &c, &["--child", &format!("1={x}")])
        }),
        case("export --next", {
            let c = c.clone();
            move |x| verb("export", &c, &["--next", x])
        }),
        case("export --next target", {
            let c = c.clone();
            move |x| verb("export", &c, &["--next", &format!("1:{x}")])
        }),
        case("export --next prefix, one card", |x| next_prefix(x, false)),
        case("export --next prefix, two cards", |x| next_prefix(x, true)),
        case("export --epochs", {
            let c = c.clone();
            move |x| verb("export", &c, &["--epochs", x])
        }),
        case("export --card", {
            let c = c.clone();
            move |x| verb("export", &c, &["--card", x])
        }),
        case("export --keys-file", {
            let c = c.clone();
            move |x| verb("export", &c, &["--keys-file", &file("ekeys", x)])
        }),
        case("export --seeds", {
            let c = c.clone();
            move |x| verb("export", &c, &["--seeds", x])
        }),
        case("upgrade --network", |x| {
            vec!["upgrade".into(), "--network".into(), x.to_owned()]
        }),
        case("upgrade --network=", |x| {
            vec!["upgrade".into(), "x".into(), format!("--network={x}")]
        }),
    ];
    v.extend(upgrade_cases());
    v.shrink_to_fit();
    v
}

/// `a` without `flag` and the `values` values after it.
pub fn without(a: &[String], flag: &str, values: usize) -> Vec<String> {
    let mut a = a.to_vec();
    let at = a.iter().position(|v| v == flag).expect("flag");
    a.drain(at..=at + values);
    a
}

/// `a` with `rest` appended.
pub fn plus(a: &[String], rest: &[&str]) -> Vec<String> {
    let mut a = a.to_vec();
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    a
}

/// `upgrade`'s failure paths (M13b): an owner-heir md1 with its witness,
/// every slot a user fills planted in turn (the md1 strings, the witness
/// flags, the keys, letters, roles, seeds, the hot flags, the sibling and
/// the slot table).
pub fn upgrade_cases() -> Vec<Case> {
    use crate::m13b_common::Up;
    let up = Up::new(OH);
    let base = up.args();
    let n = up.md1().len();
    let addr = up.address(0, false);
    let b = move || base.clone();
    let wd = {
        let b = b.clone();
        move || without(&b(), "--witness-descriptor", 1)
    };
    vec![
        case("upgrade md1", {
            let b = b.clone();
            move |x| {
                let mut a = b();
                a.splice(1..=n, [x.to_owned()]);
                a
            }
        }),
        case("upgrade md1 second string", {
            let b = b.clone();
            move |x| {
                let mut a = b();
                a.insert(n + 1, x.to_owned());
                a
            }
        }),
        case("upgrade --<x>", {
            let b = b.clone();
            move |x| plus(&b(), &[&format!("--{x}")])
        }),
        case("upgrade --witness-md1", {
            let wd = wd.clone();
            move |x| plus(&wd(), &["--witness-md1", x])
        }),
        case("upgrade --witness-descriptor", {
            let wd = wd.clone();
            move |x| plus(&wd(), &["--witness-descriptor", x])
        }),
        case("upgrade --funded-address", {
            let wd = wd.clone();
            move |x| plus(&wd(), &["--funded-address", x, "--index", "0"])
        }),
        case("upgrade --index", {
            let wd = wd.clone();
            move |x| plus(&wd(), &["--funded-address", &addr, "--index", x])
        }),
        case("upgrade --keys", {
            let b = b.clone();
            move |x| plus(&b(), &["--keys", x])
        }),
        case("upgrade --keys @0=", {
            let b = b.clone();
            move |x| {
                let mut a = b();
                let at = a.iter().position(|v| v.starts_with("@0=")).expect("@0=");
                a[at] = format!("@0={x}");
                a
            }
        }),
        case("upgrade --keys-file line", {
            let b = b.clone();
            move |x| plus(&b(), &["--keys-file", &file("ukeys", x)])
        }),
        case("upgrade --seat-map", {
            let b = b.clone();
            move |x| plus(&without(&b(), "--seat-map", 1), &["--seat-map", x])
        }),
        case("upgrade --role name", {
            let b = b.clone();
            move |x| plus(&b(), &["--role", &format!("{x}=helper")])
        }),
        case("upgrade --role letters", {
            let b = b.clone();
            move |x| {
                plus(
                    &without(&b(), "--role", 1),
                    &["--role", &format!("alice=creator:A,{x}")],
                )
            }
        }),
        case("upgrade --word1", {
            let b = b.clone();
            move |x| plus(&b(), &["--word1", &format!("@0={x}")])
        }),
        case("upgrade --seeds", {
            let b = b.clone();
            move |x| plus(&b(), &["--seeds", x])
        }),
        case("upgrade --passphrase", {
            let b = b.clone();
            move |x| plus(&b(), &["--passphrase", &format!("1={x}")])
        }),
        case("upgrade --hot-child", {
            let b = b.clone();
            move |x| plus(&b(), &["--hot-child", x])
        }),
        case("upgrade --hot", {
            let b = b.clone();
            move |x| plus(&b(), &["--hot-child", "A:24", "--hot", x])
        }),
        case("upgrade --sibling", {
            let b = b.clone();
            move |x| {
                plus(
                    &without(&b(), "--no-other-cards-on-these-paths", 0),
                    &["--sibling", x],
                )
            }
        }),
        case("upgrade --bundle-account", {
            let b = b.clone();
            move |x| plus(&b(), &["--bundle-account", x])
        }),
        case("upgrade --slots line", {
            let b = b.clone();
            move |x| {
                plus(
                    &without(&b(), "--preset", 1),
                    &["--slots", &file("uslots", x)],
                )
            }
        }),
    ]
}
