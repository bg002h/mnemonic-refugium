//! Flag coverage: every verb × flag of the spec's §7 synopses has its own test
//! row (plan §3 M1; TRACE "Flag rows (Kind F)").
//!
//! The synopses are copied into `synopses.txt`. A flag `--foo-bar` of verb
//! `v` is covered by a test function named `m<phase>_<v>_flag_foo_bar` in any
//! file of this directory, the TRACE naming (`m11_member_flag_for_spend`).
//! The check landed in M1 ignored and is live from M11 for the verbs M11
//! implements (`verify`, `member`, `address`, `current`; `decode`, `repair`
//! and `units` have no flag); `export` joined in M12 and `create` in M13a;
//! `upgrade` (M13b) joins when its phase lands (FOLLOWUPS
//! `mr-flag-coverage-trace-names`).
//!
//! The matcher counts only a real test: a `fn` item line (not a comment or
//! a string) whose attributes include `#[test]` and no `#[ignore]`, named
//! `m<digits>[a|b]_<verb>_flag_<flag>` with a non-empty phase. Its self-test
//! (`flag_coverage_matcher_self_test`) pins each of those refusals.

use std::collections::BTreeSet;
use std::path::Path;

const VERBS: [&str; 10] = [
    "create", "upgrade", "verify", "decode", "repair", "member", "address", "current", "units",
    "export",
];

/// (verb, flag-as-snake-case) pairs from the synopses file.
fn synopsis_flags() -> Vec<(String, String)> {
    let text =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/synopses.txt"))
            .expect("tests/synopses.txt");
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text
        .replace("\r\n", "\n")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
    {
        let mut words = line.split_whitespace();
        assert_eq!(
            words.next(),
            Some("mr"),
            "synopsis starts with `mr`: {line}"
        );
        let verb = words.next().expect("verb").to_owned();
        let mut seen = BTreeSet::new();
        let bytes = line.as_bytes();
        let mut i = 0;
        while let Some(off) = line[i..].find("--") {
            let start = i + off + 2;
            let mut end = start;
            while end < bytes.len()
                && (bytes[end].is_ascii_lowercase()
                    || bytes[end].is_ascii_digit()
                    || bytes[end] == b'-')
            {
                end += 1;
            }
            // `--delta-…` names a family (`--delta-blocks`, `--delta-seconds`):
            // the trailing hyphen is dropped, giving the TRACE row `delta`.
            let flag = line[start..end].trim_end_matches('-').replace('-', "_");
            // A verb with two forms (spec PR 31: `verify --seat-lines`) has
            // two lines; a flag of both is counted once.
            if !flag.is_empty()
                && seen.insert(flag.clone())
                && !out.iter().any(|(v, f)| *v == verb && *f == flag)
            {
                out.push((verb.clone(), flag));
            }
            i = end.max(start);
        }
    }
    out
}

/// The verbs whose flag rows are live (M11's, M12's `export`, M13a's
/// `create`, M13b's `upgrade`).
const LIVE: [&str; 7] = [
    "verify", "member", "address", "current", "export", "create", "upgrade",
];

/// The names of the live tests in one source file: each `fn` item whose
/// attribute lines (the lines just above it, back to the previous item)
/// include `#[test]` and no `#[ignore`. A `fn` inside a comment or a string
/// is not an item line and never counts.
fn test_fns_in(src: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let (mut test, mut ignored) = (false, false);
    for line in src.replace("\r\n", "\n").lines() {
        let t = line.trim_start();
        if t.starts_with("#[") {
            test |= t.starts_with("#[test]");
            ignored |= t.starts_with("#[ignore");
            continue;
        }
        if t.starts_with("//") || t.is_empty() {
            continue;
        }
        let item = t.strip_prefix("pub ").unwrap_or(t);
        if let Some(rest) = item.strip_prefix("fn ") {
            if test && !ignored {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                names.insert(name);
            }
        }
        test = false;
        ignored = false;
    }
    names
}

/// The live tests of this directory's files.
fn test_fn_names() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            names.extend(test_fns_in(&std::fs::read_to_string(&path).unwrap()));
        }
    }
    names
}

/// Whether `name` is the row of `verb --flag`: `m<phase>_<verb>_flag_<flag>`,
/// the phase digits with an optional `a` or `b`.
fn is_row(name: &str, verb: &str, flag: &str) -> bool {
    let suffix = format!("_{verb}_flag_{flag}");
    let Some(phase) = name.strip_prefix('m').and_then(|n| n.strip_suffix(&suffix)) else {
        return false;
    };
    let digits = phase
        .strip_suffix('a')
        .or_else(|| phase.strip_suffix('b'))
        .unwrap_or(phase);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// The synopses file parses: all ten verbs (verify in two forms), and the flag counts
/// it yields. Live from M1, so a bad re-copy of the synopses fails at once.
#[test]
fn flag_coverage_synopses_parse() {
    let flags = synopsis_flags();
    let verbs: BTreeSet<&str> = flags.iter().map(|(v, _)| v.as_str()).collect();
    // decode, repair and units have no flag.
    for v in VERBS {
        if !["decode", "repair", "units"].contains(&v) {
            assert!(verbs.contains(v), "verb {v} has flags in the synopses");
        }
    }
    assert!(verbs.iter().all(|v| VERBS.contains(v)), "{verbs:?}");
    let count = |v: &str| flags.iter().filter(|(x, _)| x == v).count();
    // Spec PR 31: `--heir-card` (create, upgrade); `verify --network
    // --seat-lines`. Spec PR 32: `--check-all-epochs` (create, upgrade).
    // Spec PR 45 and 47: `--hot-record`, `--hot-key`,
    // `--hot-parent-passphrase` and `--hot-parent-fp` (create, upgrade), and
    // verify's parentage form (those four and seven history flags). Spec
    // PR 51: the parentage form's `--passphrase`.
    assert_eq!(count("create"), 57);
    assert_eq!(count("upgrade"), 57);
    assert_eq!(count("verify"), 22);
    assert_eq!(count("member"), 24);
    assert_eq!(count("address"), 24);
    assert_eq!(count("current"), 7);
    assert_eq!(count("export"), 17);
    assert!(flags.contains(&("upgrade".into(), "delta".into())));
    assert!(flags.contains(&("create".into(), "no_other_cards_on_these_paths".into())));
    assert!(flags.contains(&("upgrade".into(), "no_other_cards_on_these_paths".into())));
    assert!(flags.contains(&("upgrade".into(), "index".into())));
}

#[test]
fn flag_coverage_every_synopsis_flag_has_a_row() {
    let names = test_fn_names();
    let flags: Vec<(String, String)> = synopsis_flags()
        .into_iter()
        .filter(|(verb, _)| LIVE.contains(&verb.as_str()))
        .collect();
    // verify 22, member 24, address 24, current 7, export 17, create 57,
    // upgrade 57.
    assert_eq!(flags.len(), 208);
    let missing: Vec<String> = flags
        .into_iter()
        .filter(|(verb, flag)| !names.iter().any(|n| is_row(n, verb, flag)))
        .map(|(verb, flag)| format!("{verb} --{}", flag.replace('_', "-")))
        .collect();
    assert!(
        missing.is_empty(),
        "verb × flag with no test row: {missing:#?}"
    );
}

#[test]
fn flag_coverage_matcher_self_test() {
    let src = concat!(
        "// fn m11_current_flag_commented() {}\n",
        "#[test]\n",
        "fn m11_current_flag_real() {\n",
        "    let s = \"fn m11_current_flag_in_string\";\n",
        "}\n",
        "#[test]\n",
        "#[ignore = \"later\"]\n",
        "fn m11_current_flag_ignored() {}\n",
        "fn m11_current_flag_helper() {}\n",
        "#[test]\r\n",
        "pub fn m11_current_flag_crlf() {}\r\n",
    );
    let names = test_fns_in(src);
    assert_eq!(
        names,
        BTreeSet::from([
            "m11_current_flag_real".to_owned(),
            "m11_current_flag_crlf".to_owned()
        ])
    );
    assert!(is_row("m11_current_flag_lead", "current", "lead"));
    assert!(is_row("m10a_current_flag_lead", "current", "lead"));
    assert!(!is_row("m_current_flag_lead", "current", "lead"));
    assert!(!is_row("ma_current_flag_lead", "current", "lead"));
    assert!(!is_row("m11x_current_flag_lead", "current", "lead"));
    assert!(!is_row("m11_current_flag_lead_x", "current", "lead"));
    assert!(!is_row("x11_current_flag_lead", "current", "lead"));
    // A missing row is reported.
    let none = BTreeSet::new();
    assert!(!none.iter().any(|n: &String| is_row(n, "current", "lead")));
}
