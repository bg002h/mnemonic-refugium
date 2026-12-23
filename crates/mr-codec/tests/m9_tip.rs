//! M9: the tip (spec §7 "The `mr` tool"): the per-network anchor, the
//! 180-day check, the refusal below the anchor, and the proof that no code
//! reads the machine's clock.

use crate::m9_common;

use m9_common::*;
use mr_codec::guard::{Guard, Outcome};
use mr_codec::tip::{self, Anchor, TipMode, check_tip, check_tip_against, tip_line};
use mr_codec::{Error, Network};

/// This release's mainnet anchor: block 840,000 (2024-04-20 00:09:27 UTC,
/// 1,713,571,767), a default (errata E27).
const MAIN: Anchor = Anchor {
    height: 840_000,
    time: 1_713_571_767,
};

/// Spec §7 L4851: each network has its own anchor, regtest has none, and off
/// mainnet the check only warns.
#[test]
fn m9_tip_offmainnet_warn_only() {
    assert_eq!(tip::anchor(Network::Main), Some(MAIN));
    assert_eq!(
        tip::anchor(Network::Signet),
        Some(Anchor {
            height: 0,
            time: 1_598_918_400
        })
    );
    assert_eq!(
        tip::anchor(Network::Testnet),
        Some(Anchor {
            height: 0,
            time: 1_296_688_602
        })
    );
    assert_eq!(tip::anchor(Network::Regtest), None);
    // A tip years off its anchor: refused on mainnet, a warning elsewhere,
    // nothing on regtest.
    let off = tip_at(850_000, 1_900_000_000);
    let v = check_tip(Network::Main, off, TipMode::Refuse).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    for net in [Network::Signet, Network::Testnet] {
        let v = check_tip(net, tip_at(100, 1_900_000_000), TipMode::Refuse).unwrap();
        assert_eq!(v.outcome, Outcome::Warn, "{net:?}");
        assert!(v.apply(false).is_ok());
    }
    let v = check_tip(Network::Regtest, off, TipMode::Refuse).unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    // `export` runs it as a warning only, on mainnet too.
    let v = check_tip(Network::Main, off, TipMode::WarnOnly).unwrap();
    assert_eq!(v.outcome, Outcome::Warn);
    // Below the anchor off mainnet: a warning, not a refusal.
    let v = check_tip_against(
        Some(MAIN),
        false,
        tip_at(839_999, 1_713_571_167),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Warn);
}

/// Identifiers that name a clock or a date library, spelt so this file
/// does not contain them as identifiers.
fn clock_idents() -> Vec<String> {
    [
        ["System", "Time"].concat(),
        ["Inst", "ant"].concat(),
        ["UNIX", "_EPOCH"].concat(),
        ["clock", "_gettime"].concat(),
        ["getti", "meofday"].concat(),
        ["chr", "ono"].concat(),
        ["ji", "ff"].concat(),
        ["human", "time"].concat(),
        ["coarse", "time"].concat(),
        ["qua", "nta"].concat(),
    ]
    .to_vec()
}

/// Crates that read a clock or format dates: none may be a dependency.
fn clock_crates() -> Vec<String> {
    let mut v = clock_idents();
    v.retain(|c| c.chars().all(|ch| ch.is_ascii_lowercase()));
    v.extend([
        ["ti", "me"].concat(),
        ["inst", "ant"].concat(),
        ["chr", "ono-tz"].concat(),
        ["ti", "me-macros"].concat(),
    ]);
    v
}

/// Rust source with comments, strings and char literals blanked, so only
/// code is scanned.
fn code_only(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < b.len() {
                if b[i] == '/' && b.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if b[i] == '*' && b.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push(' ');
        } else if c == 'r' && (next == Some('"') || next == Some('#')) {
            // A raw string: r"…", r#"…"#.
            let mut j = i + 1;
            let mut hashes = 0;
            while j < b.len() && b[j] == '#' {
                hashes += 1;
                j += 1;
            }
            if j < b.len() && b[j] == '"' {
                j += 1;
                loop {
                    if j >= b.len() {
                        break;
                    }
                    if b[j] == '"' && (0..hashes).all(|k| b.get(j + 1 + k) == Some(&'#')) {
                        j += 1 + hashes;
                        break;
                    }
                    j += 1;
                }
                out.push(' ');
                i = j;
            } else {
                out.push(c);
                i += 1;
            }
        } else if c == '"' {
            i += 1;
            while i < b.len() && b[i] != '"' {
                if b[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i += 1;
            out.push(' ');
        } else if c == '\'' && b.get(i + 2) == Some(&'\'') {
            i += 3;
            out.push(' ');
        } else if c == '\'' && next == Some('\\') {
            i += 2;
            while i < b.len() && b[i] != '\'' {
                i += 1;
            }
            i += 1;
            out.push(' ');
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The clock reads in Rust source `src`, identifier by identifier: a clock
/// or date-library identifier anywhere (so an alias `use … as X` is caught
/// at its import), `std::time::` / `core::time::` naming anything but
/// `Duration`, `libc::time`, and a path rooted at the `time` crate.
fn clock_reads(src: &str) -> Vec<String> {
    let code = code_only(src);
    // Tokens: identifiers, `::`, and single punctuation.
    let mut toks: Vec<String> = Vec::new();
    let cs: Vec<char> = code.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_alphanumeric() || c == '_' {
            let st = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_') {
                i += 1;
            }
            toks.push(cs[st..i].iter().collect());
        } else if c == ':' && cs.get(i + 1) == Some(&':') {
            toks.push("::".into());
            i += 2;
        } else if c.is_whitespace() {
            i += 1;
        } else {
            toks.push(c.to_string());
            i += 1;
        }
    }
    let idents = clock_idents();
    let time = ["ti", "me"].concat();
    let mut hits = Vec::new();
    for (k, t) in toks.iter().enumerate() {
        if idents.contains(t) {
            hits.push(t.clone());
        }
        let prev = |n: usize| k.checked_sub(n).map(|j| toks[j].as_str());
        let next = |n: usize| toks.get(k + n).map(String::as_str);
        if *t == time && next(1) == Some("::") {
            match (prev(1), prev(2)) {
                (Some("::"), Some("std" | "core")) => {
                    if next(2) != Some("Duration") {
                        hits.push(format!(
                            "{}::{time}::{}",
                            prev(2).unwrap_or(""),
                            next(2).unwrap_or("")
                        ));
                    }
                }
                (Some("::"), Some("libc")) => hits.push(format!("libc::{time}")),
                // `a::b::time::…` is some module's item; `::time::…`
                // (after `use`, a bracket or an operator) is the crate.
                (Some("::"), Some(p2))
                    if p2 != "use" && p2.chars().all(|ch| ch.is_alphanumeric() || ch == '_') => {}
                (Some("::"), _) => hits.push(format!("::{time}::{}", next(2).unwrap_or(""))),
                _ => hits.push(format!("{time}::{}", next(2).unwrap_or(""))),
            }
        }
        if *t == time && prev(1) == Some("::") && prev(2) == Some("libc") && next(1) != Some("::") {
            hits.push(format!("libc::{time}"));
        }
    }
    hits
}

/// The dependencies a manifest (or a lock file's packages) names that are
/// clock or date crates.
fn clock_deps(manifest: &str) -> Vec<String> {
    let bad = clock_crates();
    let mut in_deps = false;
    let mut hits = Vec::new();
    for line in manifest.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            let sec = l.trim_matches(|c| c == '[' || c == ']');
            in_deps = sec.ends_with("dependencies") || sec == "package";
            // `[dependencies.x]` tables.
            if let Some(name) = sec
                .rsplit("dependencies.")
                .next()
                .filter(|_| sec.contains("dependencies."))
            {
                if bad.iter().any(|b| b == name) {
                    hits.push(name.to_owned());
                }
            }
            continue;
        }
        if !in_deps {
            continue;
        }
        let Some((key, value)) = l.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"');
        // `name = "x"` in a lock file's [[package]], or a dependency key.
        let name = if key == "name" {
            value.trim().trim_matches('"').to_owned()
        } else {
            key.to_owned()
        };
        if bad.contains(&name) {
            hits.push(name.clone());
        }
        // `alias = { package = "x" }`.
        if let Some(pk) = value.split("package").nth(1) {
            let pk: String = pk
                .trim_start_matches([' ', '=', '"'])
                .chars()
                .take_while(|c| *c != '"')
                .collect();
            if bad.contains(&pk) {
                hits.push(pk);
            }
        }
    }
    hits
}

fn rust_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        if p.is_dir() {
            rust_sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Spec §7 L4853: the tool never reads the machine's clock.
#[test]
fn m9_tip_never_reads_clock() {
    // The scanner catches every planted read, and passes what is not one,
    // so a clean scan is not vacuous.
    let t = ["ti", "me"].concat();
    let st = ["System", "Time"].concat();
    let ins = ["Inst", "ant"].concat();
    for planted in [
        format!("use std::{t}::{ins} as Clock;\nfn f() {{ Clock::now(); }}"),
        format!("use std::{t}::{st};"),
        format!("fn f() {{ let _ = std::{t}::{st}::now(); }}"),
        format!("use std::{t}::*;"),
        format!("use std::{t}::{{Duration, {ins}}};"),
        format!("use core::{t}::{ins};"),
        format!(
            "fn f() {{ unsafe {{ libc::{}(0, p) }} }}",
            ["clock", "_gettime"].concat()
        ),
        format!("fn f() {{ unsafe {{ libc::{t}(p) }} }}"),
        format!("use {}::Timestamp;", ["ji", "ff"].concat()),
        format!("fn f() {{ {}::Utc::now() }}", ["chr", "ono"].concat()),
        format!("fn f() {{ {t}::OffsetDateTime::now_utc() }}"),
        format!("use ::{t}::OffsetDateTime;"),
    ] {
        assert!(!clock_reads(&planted).is_empty(), "missed: {planted}");
    }
    for clean in [
        format!("use std::{t}::Duration;\nfn f() {{ std::{t}::Duration::from_secs(1); }}"),
        format!("// {st}::now() in a comment\nfn f() {{}}"),
        format!("fn f() {{ let s = \"{st}\"; }}"),
        format!("/* {ins} */ fn f() {{ let tip_time = 1; crate::tip::x(); }}"),
        format!("fn f() {{ let s = r#\"{st}\"#; }}"),
    ] {
        assert_eq!(clock_reads(&clean), Vec::<String>::new(), "{clean}");
    }
    let dep = |sec: &str, line: &str| format!("[{sec}]\n{line}\n");
    for (sec, line) in [
        (
            "dependencies",
            format!("{} = \"0.1\"", ["ji", "ff"].concat()),
        ),
        ("dev-dependencies", format!("{t} = {{ version = \"0.3\" }}")),
        (
            "workspace.dependencies",
            format!("{} = \"0.4\"", ["chr", "ono"].concat()),
        ),
        (
            "build-dependencies",
            format!("clk = {{ package = \"{}\" }}", ["qua", "nta"].concat()),
        ),
        ("[package]", format!("name = \"{t}\"")),
    ] {
        let text = if sec.starts_with('[') {
            format!("[{sec}]\n{line}\n")
        } else {
            dep(sec, &line)
        };
        assert!(!clock_deps(&text).is_empty(), "missed: {text}");
    }
    assert!(clock_deps("[dependencies]\nserde = \"1\"\n[package]\nname = \"mr-codec\"").is_empty());

    // Every source file and build script of every crate of the workspace,
    // every manifest, and the lock file.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let mut files = Vec::new();
    let mut manifests = vec![root.join("Cargo.toml")];
    for krate in std::fs::read_dir(root.join("crates")).unwrap() {
        let k = krate.unwrap().path();
        let src = k.join("src");
        if src.is_dir() {
            rust_sources(&src, &mut files);
        }
        let build = k.join("build.rs");
        if build.is_file() {
            files.push(build);
        }
        let manifest = k.join("Cargo.toml");
        if manifest.is_file() {
            manifests.push(manifest);
        }
    }
    assert!(
        files.len() >= 30,
        "the scan found only {} source files",
        files.len()
    );
    assert!(manifests.len() >= 3, "{manifests:?}");
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        assert_eq!(clock_reads(&text), Vec::<String>::new(), "{}", f.display());
    }
    for m in &manifests {
        let text = std::fs::read_to_string(m).unwrap();
        assert_eq!(clock_deps(&text), Vec::<String>::new(), "{}", m.display());
    }
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
    assert!(lock.contains("[[package]]"));
    assert_eq!(clock_deps(&lock), Vec::<String>::new(), "Cargo.lock");
    // And the tip check takes its tip: the same inputs, the same verdict.
    let t = tip_at(850_000, 1_719_571_767);
    assert_eq!(
        check_tip(Network::Main, t, TipMode::Refuse),
        check_tip(Network::Main, t, TipMode::Refuse)
    );
}

/// Spec §7 L4857: a tip whose height and time disagree with the anchor,
/// extrapolated at 10 minutes per block, by more than 180 days is refused.
#[test]
fn m9_tip_check_180_days() {
    // 10,000 blocks after the anchor: 1,713,571,767 + 6,000,000 =
    // 1,719,571,767 expected. 180 days = 15,552,000 s.
    let exp = 1_719_571_767;
    let at = |t: i64| check_tip(Network::Main, tip_at(850_000, t), TipMode::Refuse).unwrap();
    for t in [exp, exp + 15_552_000, exp - 15_552_000] {
        assert_eq!(at(t).outcome, Outcome::Pass, "{t}");
    }
    for t in [exp + 15_552_001, exp - 15_552_001] {
        let v = at(t);
        assert_eq!(v.outcome, Outcome::Refuse, "{t}");
        assert_eq!(v.guard, Guard::Tip);
        assert_eq!(v.flag(), Some("--accept-tip"));
        assert!(matches!(v.apply(false), Err(Error::Guardrail { .. })));
    }
    // A transposed digit (805,000 for 850,000) is caught.
    let v = check_tip(Network::Main, tip_at(805_000, exp), TipMode::Refuse);
    assert!(v.is_err() || v.unwrap().outcome == Outcome::Refuse);
    // Against a given anchor, exactly.
    let a = Anchor {
        height: 100,
        time: 1_000_000,
    };
    let v = check_tip_against(
        Some(a),
        true,
        tip_at(200, 1_000_000 + 60_000 + 15_552_000),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    let v = check_tip_against(
        Some(a),
        true,
        tip_at(200, 1_000_000 + 60_000 + 15_552_001),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    // Extreme inputs do not panic.
    for t in [
        tip_at(i64::MAX, i64::MIN),
        tip_at(i64::MIN, i64::MAX),
        tip_at(i64::MAX, i64::MAX),
    ] {
        let _ = check_tip(Network::Main, t, TipMode::Refuse);
        let _ = tip_line(t);
    }
}

/// Spec §7 L4862: a tip below the anchor's height is refused, no override.
#[test]
fn m9_tip_below_anchor_refused() {
    assert_eq!(
        check_tip(
            Network::Main,
            tip_at(839_999, 1_713_571_167),
            TipMode::Refuse
        ),
        Err(Error::TipBelowAnchor {
            height: 839_999,
            anchor_height: 840_000
        })
    );
    assert_eq!(
        Error::TipBelowAnchor {
            height: 839_999,
            anchor_height: 840_000
        }
        .to_string(),
        "tip height 839,999 is below this release's anchor height 840,000, which is impossible \
         for a current tip"
    );
    // At the anchor: fine.
    let v = check_tip(
        Network::Main,
        tip_at(840_000, 1_713_571_767),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Pass);
    // `export` warns only.
    let v = check_tip(
        Network::Main,
        tip_at(839_999, 1_713_571_167),
        TipMode::WarnOnly,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Warn);
}

/// Spec §7 L4873: the refusal names the anchor's age and says to use a
/// current release or `--accept-tip`.
#[test]
fn m9_tip_refusal_anchor_age() {
    // 10,000 blocks after the anchor, the time 20,000,000 s ahead of the
    // extrapolated 1,719,571,767: 20,000,000 / 86,400 = 231 days off; the
    // anchor is 26,000,000 s = 300 days old at this tip.
    let t = tip_at(850_000, 1_739_571_767);
    let v = check_tip(Network::Main, t, TipMode::Refuse).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines,
        vec![
            "tip height 850,000 and time 1,739,571,767 disagree by 231 days with this release's \
             anchor (height 840,000, 2024-04-20) extrapolated at 10 minutes per block, more than \
             180 days"
                .to_owned(),
            "this release's anchor is 300 days old at this tip, which does not explain a gap \
             of 231 days: check `--height` and `--time` (`blocks` and `mediantime` in your \
             node's `bitcoin-cli getblockchaininfo`) or `--accept-tip`"
                .to_owned(),
            "tip = 850,000, ≈ 2025-02-14; this must be the current tip".to_owned(),
        ]
    );
}

/// The disagreement line names its unit: it ends "more than 180 days", not
/// "more than 180".
#[test]
fn tip_warning_names_days_unit() {
    // 20,000,000 s ahead of the extrapolated time: 231 days off, past 180.
    let t = tip_at(850_000, 1_739_571_767);
    let v = check_tip(Network::Main, t, TipMode::Refuse).unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    assert_eq!(
        v.lines[0],
        "tip height 850,000 and time 1,739,571,767 disagree by 231 days with this release's \
         anchor (height 840,000, 2024-04-20) extrapolated at 10 minutes per block, more than \
         180 days"
    );
}

/// Spec §7 L4877: `--accept-tip` prints "an heir's default scan may not reach
/// members funded with this tip"; every verb prints the tip line.
#[test]
fn m9_tip_accept_tip_print() {
    let v = check_tip(
        Network::Main,
        tip_at(850_000, 1_739_571_767),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(
        v.on_override,
        vec!["an heir's default scan may not reach members funded with this tip".to_owned()]
    );
    let printed = v.apply(true).unwrap();
    assert_eq!(printed.last().unwrap(), &v.on_override[0]);
    // 1,719,571,767 = 2024-06-28.
    assert_eq!(
        tip_line(tip_at(850_000, 1_719_571_767)),
        "tip = 850,000, ≈ 2024-06-28; this must be the current tip"
    );
    let ok = check_tip(
        Network::Main,
        tip_at(850_000, 1_719_571_767),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(ok.lines, vec![tip_line(tip_at(850_000, 1_719_571_767))]);
}

/// Spec §7 L5955: `--time` takes any u32; the 0x7FFF_FFFF bound is for lock
/// values, never the tip; the tip check and the guardrails accept a tip
/// after 2038-01-19.
#[test]
fn m9_tip_time_u32() {
    // Tip time 2,200,000,000 (2039-09-18): 486,428,233 s after the anchor,
    // 810,713 blocks at 600 s: height 1,650,713 is consistent.
    let t = tip_at(1_650_713, 2_200_000_000);
    let v = check_tip(Network::Main, t, TipMode::Refuse).unwrap();
    assert_eq!(v.outcome, Outcome::Pass, "{:?}", v.lines);
    assert_eq!(
        tip_line(t),
        "tip = 1,650,713, ≈ 2039-09-18; this must be the current tip"
    );
    // The largest u32 is held without overflow.
    let _ = check_tip(
        Network::Main,
        tip_at(1_650_713, i64::from(u32::MAX)),
        TipMode::Refuse,
    );
    // The guardrails on a height card answer as at any tip: OWNER_HEIR, Δ =
    // 52,560: the first receivable epoch is the first D(e) ≥ 1,650,713 +
    // 4,320 = 1,655,033: e = 8 (1,680,480; e = 7 gives 1,627,920).
    let e = ev(OWNER_HEIR, hx(52_560), &["keep shift:+1"]);
    assert_eq!(e.try_first_receivable_epoch(t, L30), Ok(Some(8)));
    let c = ctx(t, mr_codec::guard::Verb::Create);
    assert_eq!(mr_codec::guard::first_epochs(&e, &c), Ok(vec![8]));
    assert_eq!(
        mr_codec::guard::far_lock_verdict(&e, 1, &c)
            .unwrap()
            .outcome,
        Outcome::Pass
    );
}

/// Spec §7 L5962: a tip time above 0x7FFF_FFFF finds no receivable epoch for
/// a slot whose member carries a time lock; a time delta at such a tip is
/// refused, the §5 horizon refusal naming 2038.
#[test]
fn m9_guard_tip_post2038_time_slot() {
    // after(1800000000), Δ = 31,536,000: the last in-range epoch is 11
    // (2,146,896,000 = 2038-01-12). At tip time 2,200,000,000 no epoch is
    // receivable.
    let time = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))";
    let e = ev(time, tx(31_536_000), &["keep shift:+1"]);
    let t = tip_at(1_650_713, 2_200_000_000);
    assert_eq!(e.try_first_receivable_epoch(t, L30), Ok(None));
    let c = ctx(t, mr_codec::guard::Verb::Create);
    assert_eq!(
        mr_codec::guard::first_epochs(&e, &c),
        Err(Error::NoReceivableEpoch)
    );
    // The writer refuses with no override.
    assert_eq!(
        mr_codec::guard::writer_policy(&walk(time), tx(31_536_000), rows(&["keep shift:+1"]), &c)
            .map(|_| ()),
        Err(Error::NoReceivableEpoch)
    );
    // The horizon refusal fires and names 2038.
    let v = mr_codec::guard::set_end_verdict(&e, t, 10);
    assert_eq!(v.outcome, Outcome::Refuse);
    assert!(
        v.lines
            .iter()
            .any(|l| l.contains("the time delta's deadlines end at epoch 11")
                && l.contains("2038-01-12")),
        "{:?}",
        v.lines
    );
}
