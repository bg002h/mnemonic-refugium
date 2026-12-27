//! Random passphrases, inside and outside 1 to 100 printable ASCII
//! characters: every verb that makes something against every verb that reads
//! what it made. What a making verb takes, every reading verb opens with the
//! same bytes; a passphrase outside the limit is refused by every verb that
//! makes something new, while the verbs that read an existing card (made here
//! from the keys alone, as an older `mr` or another signer could have) and
//! `child` open it. Public test seeds, signet and testnet only.
//!
//! `MR_PASSPHRASE_CASES` sets the number of cases, and `MR_PASSPHRASE_SEED`
//! the generator's seed.

use std::process::Output;

use bitcoin::secp256k1::Secp256k1;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::root::{Source, draws_entropy, root_master};
use mr_codec::seeds::{Seed, SeedLanguage, passphrase_has_edge};

use crate::m11_common::{err, out};
use crate::m13a_common::{Cr, card_strings, run_with_stdin};
use crate::m13b_common::Up;
use crate::root_fixtures::{self, FD92, FX1};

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
}

/// Characters a passphrase typed or pasted by a holder can hold, and no new
/// one may: controls, what an arrow key leaves, spaces and marks nobody sees,
/// letters with accents (whole and in two parts), and wider ones. No LF, and
/// no CR at the end: those end a typed line.
const ODD: &[&str] = &[
    "\t",
    "\u{1b}[D",
    "\u{1}",
    "\u{7f}",
    "\u{a0}",
    "\u{200b}",
    "\u{feff}",
    "\u{e9}",
    "e\u{301}",
    "\u{3000}",
    "\u{df}",
    "\u{1f511}",
    "\u{b4}",
];

/// A passphrase, half of them inside a new card's limit or near its length.
fn passphrase(r: &mut Rng) -> String {
    let len = match r.below(6) {
        0 => 1 + r.below(3),
        1 => 99 + r.below(4),
        _ => 1 + r.below(24),
    };
    let mut p: Vec<String> = (0..len)
        .map(|_| char::from(b' ' + r.below(95) as u8).to_string())
        .collect();
    if r.below(2) == 0 {
        for _ in 0..=r.below(2) {
            let at = r.below(p.len() + 1);
            p.insert(at, ODD[r.below(ODD.len())].to_owned());
        }
    }
    p.concat()
}

/// The rule, written apart from the program's own.
fn inside(p: &str) -> bool {
    (1..=100).contains(&p.chars().count()) && p.bytes().all(|b| (0x20..=0x7e).contains(&b))
}

struct Case {
    k: usize,
    pass: String,
    bad: Vec<String>,
}

impl Case {
    /// Notes a run whose exit is not `want`; the run's output is the passphrase's own.
    fn want(&mut self, what: &str, o: &Output, want: i32) -> bool {
        let got = o.status.code().unwrap_or(-1);
        if got != want {
            self.bad.push(format!(
                "case {} {:?}: {what}: exit {got}, not {want}: {}",
                self.k,
                self.pass,
                err(o)
                    .lines()
                    .filter(|l| l.starts_with("mr:"))
                    .collect::<Vec<_>>()
                    .join(" / ")
            ));
        }
        got == want
    }

    /// No text says that the passphrase cannot be one.
    fn no_claim(&mut self, what: &str, o: &Output) {
        for bad in ["a passphrase holds none", "the passphrase has a"] {
            if err(o).contains(bad) {
                self.bad.push(format!(
                    "case {} {:?}: {what} says {bad:?}",
                    self.k, self.pass
                ));
            }
        }
    }
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// Every reading verb opens `card`, whose seat @0 is `seed`'s (letter A, its
/// words `words`), with the passphrase from stdin and from a file; `edge` adds
/// `--passphrase-exact` (errata E157).
#[allow(clippy::too_many_arguments)]
fn read_all(
    c: &mut Case,
    made_by: &str,
    card: &[String],
    net: &str,
    words: &str,
    tip: (i64, i64),
    edge: bool,
) {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "passphrase_random_{}_{}",
        std::process::id(),
        c.k
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let file = dir.join("passphrase");
    // One line end is the file's own.
    std::fs::write(&file, format!("{}\n", c.pass)).expect("write");
    let at = [
        "--height".to_owned(),
        tip.0.to_string(),
        "--time".to_owned(),
        tip.1.to_string(),
    ];
    for verb in ["verify", "member", "address", "export"] {
        let mut base = vec![verb.to_owned()];
        base.extend(card.iter().cloned());
        base.extend(strings(&["--network", net]));
        match verb {
            "member" => base.extend(strings(&["--accept-tip", "--epoch", "0", "--slot", "0"])),
            "address" => base.extend(strings(&[
                "--accept-tip",
                "--epoch",
                "0",
                "--slot",
                "0",
                "--index",
                "0",
            ])),
            _ => {}
        }
        if verb != "verify" {
            base.extend(at.clone());
        }
        base.extend(strings(&["--seeds", "-"]));
        if edge {
            base.push("--passphrase-exact".to_owned());
        }
        let mut by_stdin = base.clone();
        by_stdin.extend(strings(&["--passphrase-stdin", "1"]));
        let o = run_with_stdin(&by_stdin, &format!("{words}\n\n{}\n", c.pass));
        c.want(&format!("{made_by}, {verb} by stdin"), &o, 0);
        c.no_claim(verb, &o);
        let mut by_file = base;
        by_file.extend([
            "--passphrase-file".to_owned(),
            format!("1={}", file.display()),
        ]);
        let o = run_with_stdin(&by_file, &format!("{words}\n\n"));
        c.want(&format!("{made_by}, {verb} by file"), &o, 0);
        c.no_claim(verb, &o);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Both seats of the card are the one seed's, so the seed alone opens it.
const ONE_OWNER: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4320))))";

fn run_case(k: usize, seed: u64) -> (bool, Vec<String>) {
    let mut r = Rng(seed ^ (k as u64).wrapping_mul(0x0123_4567_89ab_cdef));
    let pass = passphrase(&mut r);
    let takes = inside(&pass);
    // A space at an end needs the flag; it lifts nothing else.
    let edge = passphrase_has_edge(&pass);
    let mut c = Case {
        k,
        pass: pass.clone(),
        bad: Vec::new(),
    };
    let made = if takes { 0 } else { 8 };
    let twice = format!("{pass}\n{pass}\n");

    // `create --seeds -`, and the same card from its keys alone.
    let owner = SeedSpec::with_passphrase(0, "m13a", &pass);
    let words = owner.words().expect("words").to_string();
    let mut cr = Cr::new(ONE_OWNER);
    cr.owners = vec![owner.clone(), owner.clone()];
    let mut a = cr.args();
    if edge {
        a.push("--passphrase-exact".to_owned());
    }
    let mut from_seed = a.clone();
    from_seed.extend(strings(&["--seeds", "-", "--passphrase", "1=-"]));
    let o = run_with_stdin(&from_seed, &format!("{words}\n\n{twice}"));
    let net = cr.network.to_string();
    if c.want("create", &o, made) && takes {
        read_all(
            &mut c,
            "create",
            &card_strings(&o),
            &net,
            &words,
            cr.tip,
            edge,
        );
    }
    if !takes {
        a.retain(|x| x != "--passphrase-exact");
        a.extend(strings(&[
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ]));
        let o = run_with_stdin(&a, "");
        if c.want("create from the keys", &o, 0) {
            read_all(
                &mut c,
                "keys",
                &card_strings(&o),
                &net,
                &words,
                cr.tip,
                edge,
            );
        }
    }

    // `upgrade --seeds -`.
    let mut up = Up::new(ONE_OWNER).no_consent();
    up.owners = vec![owner.clone(), owner];
    let mut a = up.args();
    a.extend(strings(&["--seeds", "-", "--passphrase", "1=-"]));
    if edge {
        a.push("--passphrase-exact".to_owned());
    }
    let o = run_with_stdin(&a, &format!("{words}\n\n{twice}"));
    if c.want("upgrade", &o, made) && takes {
        let net = up.network.to_string();
        read_all(
            &mut c,
            "upgrade",
            &card_strings(&o),
            &net,
            &words,
            up.tip,
            edge,
        );
    }

    // `root`, and `child` on the root it made.
    let mut a = strings(&["root", "--letters", "B,D", "--from", "dice"]);
    if edge {
        a.push("--passphrase-exact".to_owned());
    }
    let o = run_with_stdin(&a, &format!("{}\n\n{twice}", FD92.input));
    c.want("root", &o, made);
    let e = draws_entropy(Source::Dice, FD92.input, 0x5000).expect("FD92");
    let fp = root_master(&e, &pass)
        .expect("master")
        .fingerprint(&Secp256k1::new())
        .to_string();
    if takes && !err(&o).contains(&fp) {
        c.bad.push(format!("case {k} {pass:?}: root: another root"));
    }
    let root = Seed::from_entropy(SeedLanguage::English, &e[..], "")
        .expect("root")
        .words_text();
    let mut a = strings(&["child", "--letters", "B"]);
    if edge {
        a.push("--passphrase-exact".to_owned());
    }
    let o = run_with_stdin(&a, &format!("{}\n\n{twice}", root.as_str()));
    c.want("child", &o, 0);
    let warned = err(&o).contains("the root's passphrase") && err(&o).contains("cannot go on a");
    if !err(&o).contains(&fp) || warned == takes {
        c.bad.push(format!(
            "case {k} {pass:?}: child: another root, or a warning in the wrong place"
        ));
    }

    // `create --root -`, and `child --check` on its card (an outsider's from
    // the keys alone).
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Signet, &pass);
    let mut a = j.create_args("signet", true);
    if edge {
        a.push("--passphrase-exact".to_owned());
    }
    let typed = format!("{}\n\n{twice}", FX1.words);
    let mut o = run_with_stdin(&a, &typed);
    let mut card = c.want("create --root", &o, made);
    if !takes {
        let mut a = j.create_args("signet", false);
        a.extend(strings(&[
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ]));
        o = run_with_stdin(&a, "");
        card = c.want("root's card from the keys", &o, 0);
    }
    if card {
        let mut a = strings(&["child", "--check", "--network", "signet"]);
        if edge {
            a.push("--passphrase-exact".to_owned());
        }
        a.extend(card_strings(&o));
        let o = run_with_stdin(&a, &typed);
        c.want("child --check", &o, 0);
        c.no_claim("child --check", &o);
        if !out(&o).contains("letter B: matched") {
            c.bad
                .push(format!("case {k} {pass:?}: child --check: no match"));
        }
    }
    (takes, c.bad)
}

#[test]
fn passphrase_random_made_is_read() {
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let cases = env("MR_PASSPHRASE_CASES").unwrap_or(48) as usize;
    let seed = env("MR_PASSPHRASE_SEED").unwrap_or(1225);
    let threads = 6;
    let all: Vec<(bool, Vec<String>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|t| {
                s.spawn(move || {
                    (t..cases)
                        .step_by(threads)
                        .map(|k| run_case(k, seed))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let inside = all.iter().filter(|(t, _)| *t).count();
    println!(
        "TALLY cases {cases}, seed {seed}: {inside} inside the limit, {} outside",
        cases - inside
    );
    assert!(
        cases < 48 || (inside > 0 && inside < cases),
        "one side only"
    );
    let bad: Vec<&String> = all.iter().flat_map(|(_, b)| b).collect();
    assert!(bad.is_empty(), "{} faults:\n{bad:#?}", bad.len());
}
