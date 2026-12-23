//! Helpers shared by the M12 test files: running `mr export` on the M11
//! fixtures (`m11_common`), and reading its calls back.
#![allow(dead_code)]

use std::process::Output;

use crate::m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};

/// The owner-heir template, anchored by its `after()` (Δ = 52,560 blocks).
pub const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
/// A lockless 2-of-3.
pub const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// A wait template, no epoch axis.
pub const OLDER: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
/// The Liana owner-heir `tr()` template.
pub const LIANA: &str = "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})";
/// A hot-seat template: a 2-of-3 of A, B, C and seat 3 (letter K) the hot
/// child 24/0 of seed A.
pub const HOT: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))";

/// `mr export <card> --network <fx's> <rest>`.
pub fn export(fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args("export", &fx.strings(), &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

/// `mr export <card> --network <fx's> --height --time <TIP> <rest>`.
pub fn export_tip(fx: &Fx, rest: &[&str]) -> Output {
    let mut r: Vec<String> = tip_args();
    r.extend(rest.iter().map(|s| (*s).to_owned()));
    let v: Vec<&str> = r.iter().map(String::as_str).collect();
    export(fx, &v)
}

/// `--seeds` of the owners at `seats`.
pub fn seeds(fx: &Fx, seats: &[usize]) -> String {
    let specs: Vec<&SeedSpec> = seats.iter().map(|&i| &fx.owners[i]).collect();
    seeds_arg(&specs)
}

/// `--keys` with every seat's plate.
pub fn plates(fx: &Fx) -> Vec<String> {
    (0..fx.owners.len() as u8).map(|i| fx.plate(i)).collect()
}

/// `export` with every seat's plate and the tip.
pub fn export_plates(fx: &Fx, rest: &[&str]) -> Output {
    let p = plates(fx);
    let mut a: Vec<&str> = vec!["--keys"];
    a.extend(p.iter().map(String::as_str));
    a.extend_from_slice(rest);
    export_tip(fx, &a)
}

/// How a printed call starts (errata E51 item 4, review r3-I-1): `printf
/// '%s\n' '<json>' | bitcoin-cli … -stdin <command>`, one line that bash,
/// zsh, dash and fish all run.
pub const CALL_FEED: &str = "printf '%s\\n' '";

/// Between a call's JSON and its `bitcoin-cli` command.
pub const CALL_PIPE: &str = "' | bitcoin-cli ";

/// Every printed `bitcoin-cli` call of `text`: its command (`bitcoin-cli …
/// -stdin <command>`) and its JSON text. A call is one line, `printf '%s\n'
/// '<json>' | bitcoin-cli … -stdin <command>`; neither the heredoc form
/// (`bitcoin-cli … <<'EOF'`, review r3-I-1: fish has no here-documents)
/// nor the one-argument form (`bitcoin-cli … '<json>'`) is a call any more.
pub fn call_blocks(text: &str) -> Vec<(String, String)> {
    let t = text.replace("\r\n", "\n");
    let mut v = Vec::new();
    for l in t.lines() {
        assert!(
            !l.starts_with("bitcoin-cli") && !l.contains("<<'EOF'") && l != "EOF",
            "not the printf form: {}",
            &l[..l.len().min(120)]
        );
        let Some(rest) = l.strip_prefix(CALL_FEED) else {
            continue;
        };
        let (json, cmd) = rest
            .rsplit_once(CALL_PIPE)
            .expect("the pipe to bitcoin-cli");
        assert!(
            !json.contains('\'') && !json.contains('\\'),
            "fish-safe JSON"
        );
        v.push((format!("bitcoin-cli {cmd}"), json.to_owned()));
    }
    v
}

/// The JSON arrays of every printed call of `text` whose command contains
/// `what` (`scantxoutset start`, `importdescriptors`).
pub fn calls(text: &str, what: &str) -> Vec<serde_json::Value> {
    call_blocks(text)
        .into_iter()
        .filter(|(c, _)| c.contains(what))
        .map(|(_, j)| serde_json::from_str(&j).expect("call JSON"))
        .collect()
}

/// The main calls of the stdout (every scan call whose objects end at a
/// window's top and start at its bottom).
pub fn scan_objects(text: &str) -> Vec<serde_json::Value> {
    calls(text, "scantxoutset start")
        .into_iter()
        .flat_map(|c| c.as_array().expect("array").clone())
        .collect()
}

/// The ranges of every scan object.
pub fn ranges(text: &str) -> Vec<[u64; 2]> {
    scan_objects(text)
        .iter()
        .map(|o| {
            let r = o["range"].as_array().expect("range");
            [r[0].as_u64().unwrap(), r[1].as_u64().unwrap()]
        })
        .collect()
}

/// The descriptors of the scan objects whose range is `r`.
pub fn descs_at(text: &str, r: [u64; 2]) -> Vec<String> {
    scan_objects(text)
        .iter()
        .filter(|o| o["range"] == serde_json::json!(r))
        .map(|o| o["desc"].as_str().unwrap().to_owned())
        .collect()
}

/// A bundle entry `<letter>:<p>:<n>`.
pub fn letter_entry(letter: u8, purpose: Purpose, account: u32) -> BundleEntry {
    BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter,
            child: None,
        },
        purpose,
        account,
    }
}

/// `held:<p>:<n>`.
pub fn held_entry(purpose: Purpose, account: u32) -> BundleEntry {
    BundleEntry::Account {
        seed: AccountSeed::Held,
        purpose,
        account,
    }
}

/// The child entry `<parent>/<len>/<i>:<p>:0` with child letter `child`.
pub fn child_entry(parent: u8, len: ChildLength, index: u8, child: u8, p: Purpose) -> BundleEntry {
    BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: parent,
            child: Some(Child {
                length: len,
                index,
                child_letter: child,
            }),
        },
        purpose: p,
        account: 0,
    }
}

/// The hot card: [`HOT`], seat 3 the child 24/0 of seed A (tag `A13`,
/// whose child 24/0 has letter K), with the entry `A/24/0:86:0`.
pub fn hot_fx() -> Fx {
    let mut fx = Fx::new(HOT);
    fx.owners[0] = SeedSpec::tag(0, "A13");
    fx.owners[3] = SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![child_entry(
        0,
        ChildLength::Words24,
        0,
        10,
        Purpose::Bip86,
    )]);
    fx
}

/// Stdout lines that start with `prefix`.
pub fn lines_with(text: &str, prefix: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .lines()
        .filter(|l| l.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}

/// Spec §5c r21 I3's binary tap tree: seats A (`@0`), the hot child K of A
/// (`@1`) and the heir H (`@2`).
pub const R21I3: &str = "tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})";

/// The r21 I3 card: seat 1 is child 24/0 of seed A (tag `A13`, letter K),
/// with the entry `A/24/0:86:0`; `fingerprints` false for the
/// `--no-fingerprints` card.
pub fn r21_fx(fingerprints: bool) -> Fx {
    let mut fx = Fx::new(R21I3);
    fx.owners = vec![
        SeedSpec::tag(0, "A13"),
        SeedSpec::child(0, "A13", 24, 0),
        SeedSpec::tag(7, TAG),
    ];
    fx.fingerprints = fingerprints;
    fx.bundle = Some(vec![child_entry(
        0,
        ChildLength::Words24,
        0,
        10,
        Purpose::Bip86,
    )]);
    fx
}

/// A seed's `--seeds` item: its ms1 plate, or a child's words.
pub fn seed_item(spec: &SeedSpec) -> String {
    if spec.0.matches('/').count() == 1 {
        ms1_of(spec)
    } else {
        spec.words().expect("words").to_string()
    }
}

/// `--seeds` of these specs.
pub fn seeds_of(specs: &[&SeedSpec]) -> String {
    specs
        .iter()
        .map(|s| seed_item(s))
        .collect::<Vec<_>>()
        .join(",")
}

/// A seed of letter `letter` (tag `<prefix><n>`, the first n that fits)
/// whose child 24/0 has (`want_k`) or has not letter K.
pub fn stranger(letter: u8, prefix: &str, want_k: bool) -> SeedSpec {
    for n in 0..500 {
        let spec = SeedSpec::tag(letter, &format!("{prefix}{n}"));
        let child = spec
            .seed()
            .expect("seed")
            .bip85_child(ChildLength::Words24, 0)
            .expect("child");
        if (child.letter() == 10) == want_k {
            return spec;
        }
    }
    panic!("no stranger found");
}

/// The number in the "seatings: N" line.
pub fn seating_count(text: &str) -> Vec<u128> {
    text.lines()
        .filter_map(|l| l.strip_prefix("seatings: "))
        .map(|r| {
            r.split(|c: char| !c.is_ascii_digit() && c != ',')
                .next()
                .unwrap()
                .replace(',', "")
                .parse()
                .expect("a count")
        })
        .collect()
}
