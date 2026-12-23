//! The M13a confirmation review r4 fold
//! (`design/agent-reports/whole-diff-mr-M13a-r4.md`): one output choke
//! point for every verb (r4-i-1, r4-i-2), a user-chosen label that looks
//! like a secret refused (r4-m-1), the Chinese glued-letter case (r4-m-2),
//! ordinary compound names quoted (r4-n-1), and `--slots` operation names
//! in any case (r4-n-2).
//!
//! Every phrase and key here is public test data (`test_entropy`, or a
//! string of a key's form made from it), fed to `mr` only as input; no test
//! asserts that one is present in the output.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::corpus_m10a::{SeedSpec, test_entropy};
use mr_codec::seeds::{Seed, SeedLanguage};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

// ---- helpers -----------------------------------------------------------------

/// Both streams, with Windows line ends made plain.
fn text(o: &std::process::Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// The owner-heir template, typed in order.
fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

/// A public test phrase's words in `l` (`bytes` bytes of entropy), NFKD.
fn words(l: SeedLanguage, bytes: usize, n: u8) -> Vec<String> {
    Seed::from_entropy(l, &test_entropy(n, "m13a-r4", bytes), "")
        .expect("seed")
        .words_text()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// NFKD and lower case.
fn norm(s: &str) -> String {
    s.nfkd().flat_map(char::to_lowercase).collect()
}

/// The word tokens of `s` (letters, digits and combining marks), NFKD
/// lower case.
fn tokens(s: &str) -> std::collections::BTreeSet<String> {
    norm(s)
        .split(|c: char| !(c.is_alphanumeric() || is_combining_mark(c)))
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A string of `n` base58 characters made from public test entropy.
fn b58(tag: &str, n: usize) -> String {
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

/// A planted secret: the value as typed, and the pieces that must not be
/// shown (by whole token for `latin`, by substring otherwise).
#[derive(Clone)]
struct Planted {
    name: &'static str,
    value: String,
    pieces: Vec<String>,
    latin: bool,
}

/// The pieces of `p` that `shown` holds and `base` does not.
fn shown(p: &Planted, shown: &str, base: &str) -> Vec<String> {
    let (st, bt) = (tokens(shown), tokens(base));
    let (sn, bn) = (norm(shown), norm(base));
    p.pieces
        .iter()
        .map(|w| norm(w))
        .filter(|w| {
            if p.latin {
                st.contains(w) && !bt.contains(w)
            } else {
                sn.contains(w.as_str()) && !bn.contains(w.as_str())
            }
        })
        .collect()
}

/// A tprv of the form (111 base58 characters).
fn tprv() -> String {
    format!("tprv8ZgxMBicQKsP{}", b58("tprv", 95))
}

/// Hex of 32 bytes of public test entropy.
fn hex64() -> String {
    use std::fmt::Write;
    test_entropy(7, "m13a-r4-hex", 32)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// A WIF of the form (52 base58 characters, testnet compressed).
fn wif() -> String {
    format!("c{}", b58("wif", 51))
}

/// A public test seed's ms1 string.
fn ms1() -> String {
    ms1_of(&SeedSpec::tag(5, "m13a-r4"))
}

/// The reviewer's shapes (r4-i-1, r4-i-2).
fn planted() -> Vec<Planted> {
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
    let windows: Vec<String> = en.windows(3).map(|w| w.concat()).collect();
    let mut en_run_pieces = vec![en_run.clone()];
    en_run_pieces.extend(windows);
    let ko_run = ko.concat();
    let mut ko_pieces = vec![ko_run.clone()];
    ko_pieces.extend(ko.iter().cloned());
    let mut typo_pieces = en.clone();
    typo_pieces.extend(typo.iter().cloned());
    let fr_nfc: String = fr.join(" ").nfc().collect();
    vec![
        Planted {
            name: "chinese no spaces",
            value: zh.concat(),
            pieces: zh,
            latin: false,
        },
        Planted {
            name: "english run together",
            value: en_run,
            pieces: en_run_pieces,
            latin: false,
        },
        Planted {
            name: "one typo per word",
            value: typo.join(" "),
            pieces: typo_pieces,
            latin: true,
        },
        Planted {
            name: "french nfc",
            value: fr_nfc,
            pieces: fr,
            latin: true,
        },
        Planted {
            name: "korean run together",
            value: ko_run,
            pieces: ko_pieces,
            latin: false,
        },
        Planted {
            name: "tprv with a full stop",
            value: format!("{}.", tprv()),
            pieces: vec![tprv()],
            latin: false,
        },
        Planted {
            name: "ms1 in quotes",
            value: format!("\"{}\"", ms1()),
            pieces: vec![ms1()],
            latin: false,
        },
        Planted {
            name: "hex in brackets",
            value: format!("({})", hex64()),
            pieces: vec![hex64()],
            latin: false,
        },
        Planted {
            name: "wif with junk",
            value: format!("{}!x", wif()),
            pieces: vec![wif()],
            latin: false,
        },
    ]
}

/// Runs each of `cases` (a label and the arguments for a value) with
/// every planted secret, and with `zzzz` for the baseline, in parallel:
/// each run is refused and shows no piece of its secret.
#[track_caller]
fn guard(cases: &[Case], secrets: &[Planted]) {
    let jobs: Vec<(usize, Option<usize>)> = (0..cases.len())
        .flat_map(|c| {
            std::iter::once((c, None)).chain((0..secrets.len()).map(move |s| (c, Some(s))))
        })
        .collect();
    let results: std::sync::Mutex<Vec<Ran>> = std::sync::Mutex::new(Vec::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..12 {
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
        let base = text(get(c, None));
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

/// A labelled invocation: the arguments for a planted value.
type Case = (&'static str, Box<dyn Fn(&str) -> Vec<String> + Sync>);

/// A run: (case, planted secret or the baseline), and its output.
type Ran = ((usize, Option<usize>), std::process::Output);

fn case(label: &'static str, f: impl Fn(&str) -> Vec<String> + Sync + 'static) -> Case {
    (label, Box::new(f))
}

/// `create` with the template `t` and nothing else it needs past the
/// template's parse.
fn create_template(t: &str) -> Vec<String> {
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

/// A scratch file holding `x` (named by a hash of it, so parallel runs do
/// not share one).
fn file(prefix: &str, x: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut h);
    scratch(
        &format!("m13a-r4-{prefix}-{:016x}.txt", h.finish()),
        &format!("{x}\n"),
    )
}

/// `args` for a card verb: the verb, the card's strings, then `rest`.
fn verb(v: &str, card: &[String], rest: &[&str]) -> Vec<String> {
    let mut a = vec![v.to_owned()];
    a.extend(card.iter().cloned());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    a.extend(["--network".to_owned(), "testnet".to_owned()]);
    a
}

// ---- r4-i-1: clap's usage errors ----------------------------------------------

#[test]
fn m13a_fold_r4_clap_chinese_no_space() {
    let p: Vec<Planted> = planted()
        .into_iter()
        .filter(|p| p.name == "chinese no spaces")
        .collect();
    guard(
        &[
            case("create positional", |x| oh().with(&[x]).args()),
            case("create unknown flag", |x| {
                oh().with(&[&format!("--{x}")]).args()
            }),
            case("create --min-lead", |x| {
                oh().with(&["--min-lead", x]).args()
            }),
        ],
        &p,
    );
}

#[test]
fn m13a_fold_r4_clap_run_together_and_typos() {
    let p: Vec<Planted> = planted()
        .into_iter()
        .filter(|p| {
            matches!(
                p.name,
                "english run together" | "one typo per word" | "korean run together"
            )
        })
        .collect();
    guard(
        &[
            case("create positional", |x| oh().with(&[x]).args()),
            case("create unknown flag", |x| {
                oh().with(&[&format!("--{x}")]).args()
            }),
            case("create --min-lead", |x| {
                oh().with(&["--min-lead", x]).args()
            }),
            case("units --network", |x| {
                vec!["units".into(), "--network".into(), x.to_owned()]
            }),
        ],
        &p,
    );
}

#[test]
fn m13a_fold_r4_clap_keys_with_punctuation() {
    let mut p: Vec<Planted> = planted()
        .into_iter()
        .filter(|p| {
            matches!(
                p.name,
                "tprv with a full stop" | "ms1 in quotes" | "hex in brackets" | "wif with junk"
            )
        })
        .collect();
    // `x=<key>;` and `(<key>)` shapes too.
    p.push(Planted {
        name: "tprv as x=…;",
        value: format!("x={};", tprv()),
        pieces: vec![tprv()],
        latin: false,
    });
    p.push(Planted {
        name: "hex with a full stop",
        value: format!("{}.", hex64()),
        pieces: vec![hex64()],
        latin: false,
    });
    guard(
        &[
            case("create positional", |x| oh().with(&[x]).args()),
            case("create unknown flag", |x| {
                oh().with(&[&format!("--{x}")]).args()
            }),
            case("create --min-lead", |x| {
                oh().with(&["--min-lead", x]).args()
            }),
        ],
        &p,
    );
}

// ---- r4-i-2: a template's parse error -----------------------------------------

#[test]
fn m13a_fold_r4_template_phrase_stray_token() {
    let en = words(SeedLanguage::English, 16, 2);
    let mut typo = en.clone();
    typo[5].push('q');
    let shapes: Vec<Planted> = [
        ("phrase then x", format!("{} x", en.join(" "))),
        ("x then phrase", format!("x {}", en.join(" "))),
        ("one typo", typo.join(" ")),
    ]
    .into_iter()
    .map(|(name, value)| Planted {
        name,
        value,
        pieces: en.iter().chain(typo.iter()).cloned().collect(),
        latin: true,
    })
    .collect();
    guard(
        &[
            case("create in pk", |x| {
                create_template(&format!("wsh(pk(@0 {x}))"))
            }),
            case("create in front", |x| {
                create_template(&format!("{x} wsh(pk(@0))"))
            }),
            case("create in and_v", |x| {
                create_template(&format!("wsh(and_v(v:pk(@0),{x}))"))
            }),
            case("units in pk", |x| {
                vec!["units".into(), format!("wsh(pk(@0 {x}))")]
            }),
            case("units in front", |x| {
                vec!["units".into(), format!("{x} wsh(pk(@0))")]
            }),
        ],
        &shapes,
    );
}

#[test]
fn m13a_fold_r4_template_key_punctuation() {
    let p: Vec<Planted> = planted()
        .into_iter()
        .filter(|p| {
            matches!(
                p.name,
                "tprv with a full stop" | "ms1 in quotes" | "hex in brackets" | "wif with junk"
            )
        })
        .collect();
    guard(
        &[
            case("create in pk", |x| {
                create_template(&format!("wsh(pk(@0 {x}))"))
            }),
            case("create x=…;", |x| {
                create_template(&format!("wsh(and_v(v:pk(@0),x={x};))"))
            }),
            case("create after a comma", |x| {
                create_template(&format!("wsh(and_v(v:pk(@0),{x}))"))
            }),
            case("units in pk", |x| {
                vec!["units".into(), format!("wsh(pk(@0 {x}))")]
            }),
        ],
        &p,
    );
}

#[test]
fn m13a_fold_r4_template_cjk_character() {
    // `wsh(pk(<phrase>))`: the parser names the first bad character; no
    // character of a Chinese or Korean phrase, nor a letter of an accented
    // one, is shown.
    let mut p = Vec::new();
    for (name, l) in [
        ("chinese", SeedLanguage::ChineseSimplified),
        ("traditional", SeedLanguage::ChineseTraditional),
        ("korean", SeedLanguage::Korean),
        ("japanese", SeedLanguage::Japanese),
    ] {
        let w = words(l, 16, 6);
        let pieces: Vec<String> = w
            .iter()
            .flat_map(|x| x.nfc().map(|c| c.to_string()).collect::<Vec<_>>())
            .collect();
        p.push(Planted {
            name,
            value: w.join(" ").nfc().collect(),
            pieces,
            latin: false,
        });
    }
    guard(
        &[
            case("create", |x| create_template(&format!("wsh(pk({x}))"))),
            case("units", |x| vec!["units".into(), format!("wsh(pk({x}))")]),
        ],
        &p,
    );
}

// ---- the structural guard: every verb, every refusal shape --------------------

#[test]
fn m13a_fold_r4_guard_every_verb() {
    let card = Fx::new(OH).strings();
    let c = card.clone();
    let cases: Vec<Case> = vec![
        // The top level.
        case("mr <x>", |x| vec![x.to_owned()]),
        case("mr --<x>", |x| vec![format!("--{x}")]),
        case("mr --network <x> units", |x| {
            vec!["--network".into(), x.to_owned(), "units".into()]
        }),
        // create.
        case("create positional", |x| oh().with(&[x]).args()),
        case("create --<x>", |x| oh().with(&[&format!("--{x}")]).args()),
        case("create --min-lead", |x| {
            oh().with(&["--min-lead", x]).args()
        }),
        case("create --round", |x| {
            oh().with(&["--round", &format!("@0={x}")]).args()
        }),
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
        case("create --slots line", |x| {
            oh().table(&["--slots", &file("slots", x)]).args()
        }),
        case("create --keys-file line", |x| {
            oh().with(&["--keys-file", &file("keys", x)]).args()
        }),
        case("create --keys", |x| oh().with(&["--keys", x]).args()),
        // units.
        case("units bare", |x| vec!["units".into(), x.to_owned()]),
        case("units template", |x| {
            vec!["units".into(), format!("wsh(pk(@0 {x}))")]
        }),
        case("units --<x>", |x| vec!["units".into(), format!("--{x}")]),
        // The card verbs.
        case("decode positional", |x| vec!["decode".into(), x.to_owned()]),
        case("decode --<x>", {
            let c = c.clone();
            move |x| verb("decode", &c, &[&format!("--{x}")])
        }),
        case("repair positional", |x| vec!["repair".into(), x.to_owned()]),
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
        case("verify --keys", {
            let c = c.clone();
            move |x| verb("verify", &c, &["--keys", x])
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
        case("export --next", {
            let c = c.clone();
            move |x| verb("export", &c, &["--next", x])
        }),
        case("export --keys-file", {
            let c = c.clone();
            move |x| verb("export", &c, &["--keys-file", &file("ekeys", x)])
        }),
        case("upgrade --network", |x| {
            vec!["upgrade".into(), "--network".into(), x.to_owned()]
        }),
        case("upgrade --network=", |x| {
            vec!["upgrade".into(), "x".into(), format!("--network={x}")]
        }),
    ];
    guard(&cases, &planted());
}

/// The files of the CLI's source, with their text.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let name = p
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((
                    name,
                    std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n"),
                ));
            }
        }
    }
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for root in [manifest.join("src"), manifest.join("../mr-codec/src/app")] {
        if root.is_dir() {
            walk(&root, &root, &mut out);
        }
    }
    // design/SPEC_mr_codec_api.md P2: the code moved into `mr-codec`'s `app`
    // tree is scanned as the CLI file it came from.
    let mut joined: std::collections::BTreeMap<String, String> = Default::default();
    for (name, text) in out {
        joined.entry(name).or_default().push_str(&text);
    }
    joined.into_iter().collect()
}

#[test]
fn m13a_fold_r4_single_writer_source_scan() {
    // Every byte `mr` writes goes through `out.rs`: no other file names a
    // standard stream or a printing macro.
    let banned = [
        "std::io::stdout",
        "std::io::stderr",
        "io::stdout(",
        "io::stderr(",
        "println!",
        "eprintln!",
        "print!(",
        "eprint!(",
        "dbg!(",
        ".print()",
        "write_fmt",
    ];
    let src = sources();
    assert!(src.iter().any(|(n, _)| n == "out.rs"), "no out.rs");
    let mut hits = Vec::new();
    for (name, text) in &src {
        if name == "out.rs" {
            continue;
        }
        for b in banned {
            if text.contains(b) {
                hits.push(format!("{name}: {b}"));
            }
        }
    }
    assert!(hits.is_empty(), "a write outside out.rs: {hits:?}");
    // The exceptions are closed: the seed-print channel (spec §5c's "seed
    // n read as" lines, a seed's word 1, the hot child's words) is written
    // by `Report::write` only, and `Failure::keep` (the `--word1`
    // nearest-words refusal, E29) is set in one place.
    let uses = |pat: &str| -> Vec<String> {
        src.iter()
            .filter(|(_, t)| t.contains(pat))
            .map(|(n, t)| format!("{n}:{}", t.matches(pat).count()))
            .collect()
    };
    assert_eq!(uses("secret_line("), ["common.rs:1", "out.rs:1"]);
    assert_eq!(uses("keep: Some("), ["common.rs:1"]);
}

// ---- r4-m-1: a user-chosen label that looks like a secret ----------------------

#[test]
fn m13a_fold_r4_role_name_secret_refused() {
    let en = words(SeedLanguage::English, 16, 2);
    let es = words(SeedLanguage::Spanish, 16, 2);
    for name in [tprv(), ms1(), hex64(), wif(), es.join("-"), en.concat()] {
        let o = oh().roles(&[&format!("{name}=creator:A,B")]).run();
        let t = text(&o);
        assert_eq!(o.status.code(), Some(2), "{t}");
        assert!(!norm(&t).contains(&norm(&name)), "{t}");
        assert!(t.contains("a name is a free label"), "{t}");
        assert!(t.contains("not echoed"), "{t}");
    }
    // An ordinary name, and one of two list words, are kept.
    for name in ["carol", "home-safe", "jean-pierre"] {
        let o = oh().roles(&[&format!("{name}=creator:A,B")]).run();
        let t = text(&o);
        assert_eq!(o.status.code(), Some(0), "{t}");
        assert!(t.contains(&format!("kit {name}")), "{t}");
    }
}

#[test]
fn m13a_fold_r4_device_name_secret_refused() {
    let c = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    let en = words(SeedLanguage::English, 16, 2);
    for name in [tprv(), en.join(" "), ms1()] {
        let o = c.run_in(&format!("{name}\n"));
        let t = text(&o);
        assert_eq!(o.status.code(), Some(2), "{t}");
        assert!(!norm(&t).contains(&norm(&name)), "{t}");
        assert!(t.contains("a name is a free label"), "{t}");
    }
    let o = c.run_in("Alice's phone\n");
    assert_eq!(o.status.code(), Some(0), "{}", text(&o));
    has(&o, "device Alice's phone");
}

// ---- r4-m-2 (b): a Chinese phrase with a letter on every other word -----------

#[test]
fn m13a_fold_r4_chinese_glued_letters() {
    let zh = words(SeedLanguage::ChineseSimplified, 16, 1);
    let every_other: Vec<String> = zh
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i % 2 == 1 {
                format!("{w}q")
            } else {
                w.clone()
            }
        })
        .collect();
    let every: Vec<String> = zh.iter().map(|w| format!("{w}q")).collect();
    let shapes = [
        ("every other, spaced", every_other.join(" ")),
        ("every, spaced", every.join(" ")),
        ("every, run together", every.concat()),
        ("every other, run together", every_other.concat()),
    ];
    let p: Vec<Planted> = shapes
        .into_iter()
        .map(|(name, value)| Planted {
            name,
            value,
            pieces: zh.clone(),
            latin: false,
        })
        .collect();
    guard(
        &[
            case("--role", |x| {
                oh().with(&["--role", &format!("carol=cosigner:{x}")])
                    .args()
            }),
            case("--round", |x| {
                oh().with(&["--round", &format!("@0={x}")]).args()
            }),
            case("positional", |x| oh().with(&[x]).args()),
        ],
        &p,
    );
}

// (The rows `m13a_fold_r4_compound_names_quoted` and
// `m13a_fold_r4_slots_capital_ops_quoted`, r4-n-1 and r4-n-2, are retired
// by the M13a review r5 fold: under errata E47's allowlist no refused
// value is quoted.)

// ---- the exceptions and public values survive the choke point -------------------

#[test]
fn m13a_fold_r4_word1_nearest_kept() {
    // Spec §5c / E29: the `--word1` refusal names the nearest list words.
    let o = oh().with(&["--word1", "@0=abandonn"]).run();
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(t.contains("nearest: abandon"), "{t}");
    assert!(!t.contains("abandonn"), "{t}");
}

#[test]
fn m13a_fold_r4_public_values_kept() {
    // A card's digest given to `verify --digest` and printed back, and
    // the card's strings, are public: printed whole.
    let fx = Fx::new(OH);
    let card = fx.strings();
    let o = mr(&verb("verify", &card, &[]));
    code(&o, 0);
    let digest = out(&o)
        .lines()
        .find_map(|l| l.strip_prefix("card digest: "))
        .expect("a digest line")
        .to_owned();
    let o = mr(&verb("verify", &card, &["--digest", &digest]));
    code(&o, 0);
    has(&o, &format!("card digest: {digest}"));
    let o = mr(&verb("decode", &card, &[]));
    code(&o, 0);
    let o = mr(&verb("repair", &card, &[]));
    code(&o, 0);
    for s in &card {
        has(&o, s);
    }
    // A minted card's own strings, printed by `create`, are kept.
    let o = oh().run();
    ok(&o);
    assert!(!card_strings(&o).is_empty());
}
