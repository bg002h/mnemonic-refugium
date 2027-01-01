//! `mr gui-schema` (spec §19, erratum E109): the hidden verb that prints the
//! verbs and flags as one line of JSON for mnemonic-gui. TRACE section "`mr
//! gui-schema` (§19)", phase GS. The rows live here, but
//! `gs_builder_synthetic` (a unit test in `src/gui_schema.rs`) and
//! `gs_passphrase_file_counts_across_files` (in `fix_seeds_file.rs`, whose
//! private helpers and unix modes it needs).

use clap::CommandFactory;
use mr_cli::gui_schema::{CLI_ONLY_FLAGS, GUI_EXCLUDED_VERBS, SECRET_FILE_FLAGS};
use serde_json::Value;
use std::collections::BTreeSet;
use std::process::{Command, Output};

const VERBS: [&str; 12] = [
    "create",
    "upgrade",
    "verify",
    "decode",
    "repair",
    "member",
    "address",
    "current",
    "units",
    "export",
    "lost-or-stolen",
    "procedure",
];

fn mr(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run mr")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).expect("utf-8 stdout")
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).expect("utf-8 stderr")
}

/// `mr gui-schema`'s stdout, which must be one line of JSON.
fn raw() -> String {
    let o = mr(&["gui-schema"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    stdout(&o)
}

fn doc() -> Value {
    serde_json::from_str(&raw()).expect("the document is JSON")
}

fn verb<'a>(d: &'a Value, name: &str) -> &'a Value {
    d["subcommands"]
        .as_array()
        .expect("subcommands")
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("no verb {name}"))
}

fn flag<'a>(d: &'a Value, v: &str, f: &str) -> Option<&'a Value> {
    verb(d, v)["flags"]
        .as_array()
        .expect("flags")
        .iter()
        .find(|x| x["name"] == f)
}

/// The names under `Commands:` of `mr --help`, in order, `help` left out.
fn help_verbs() -> Vec<String> {
    let o = mr(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    stdout(&o)
        .lines()
        .skip_while(|l| *l != "Commands:")
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .filter(|n| *n != "help")
        .map(str::to_owned)
        .collect()
}

#[test]
fn gs_verb_prints_one_json_line() {
    let o = mr(&["gui-schema"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert_eq!(stderr(&o), "");
    let out = stdout(&o);
    assert!(out.ends_with('\n'), "ends in a line feed");
    assert_eq!(out.matches('\n').count(), 1, "one line");
    let v: Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!(v["version"], 5);
    assert_eq!(v["cli"], "mr");
}

#[test]
fn gs_help_and_hidden() {
    for a in [&["--help"][..], &["help"][..]] {
        let o = mr(a);
        assert_eq!(o.status.code(), Some(0), "{a:?}");
        assert!(!stdout(&o).contains("gui-schema"), "{a:?} lists gui-schema");
    }
    let o = mr(&["gui-schema", "--help"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let out = stdout(&o);
    assert_eq!(
        out.lines().next(),
        Some("Print the verbs and flags as one line of JSON for mnemonic-gui (developer verb)")
    );
    assert!(out.contains("Usage: mr gui-schema [OPTIONS]"), "{out}");
    assert!(out.contains("--network <NETWORK>"), "{out}");
}

#[test]
fn gs_extra_argument_refused() {
    for a in ["x", "--bogus"] {
        let o = mr(&["gui-schema", a]);
        assert_eq!(o.status.code(), Some(64), "{a}");
        assert!(
            stderr(&o).contains("error: unexpected argument at position 2 (not echoed)"),
            "{a}: {}",
            stderr(&o)
        );
        assert_eq!(stdout(&o), "", "{a}");
    }
}

#[test]
fn gs_network_ignored() {
    let base = mr(&["gui-schema"]);
    for a in [
        &["--network", "signet", "gui-schema"][..],
        &["gui-schema", "--network", "regtest"][..],
    ] {
        let o = mr(a);
        assert_eq!(o.status.code(), Some(0), "{a:?}: {}", stderr(&o));
        assert_eq!(o.stdout, base.stdout, "{a:?}");
    }
}

#[test]
fn gs_every_visible_verb_once() {
    let d = doc();
    let names: Vec<&str> = d["subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    let want: Vec<String> = help_verbs()
        .into_iter()
        .filter(|n| n != "root" && n != "child")
        .collect();
    assert_eq!(names, want);
    assert_eq!(names, VERBS);
    assert!(!names.contains(&"gui-schema") && !names.contains(&"vectors"));
}

#[test]
fn gs_object_keys_and_no_secret() {
    let d = doc();
    let keys = |v: &Value| -> BTreeSet<String> { v.as_object().unwrap().keys().cloned().collect() };
    let set = |a: &[&str]| -> BTreeSet<String> { a.iter().map(|s| (*s).to_owned()).collect() };
    assert_eq!(keys(&d), set(&["cli", "subcommands", "version"]));
    for s in d["subcommands"].as_array().unwrap() {
        assert_eq!(
            keys(s),
            set(&["conditional_rules", "flags", "name", "positionals"])
        );
        assert_eq!(s["conditional_rules"], serde_json::json!([]));
        for f in s["flags"].as_array().unwrap() {
            let k = keys(f);
            assert!(
                k.is_superset(&set(&["choices", "kind", "name", "required"])),
                "{f}"
            );
            assert!(
                k.is_subset(&set(&[
                    "choices",
                    "kind",
                    "name",
                    "required",
                    "default_value",
                    "global"
                ])),
                "{f}"
            );
        }
        for p in s["positionals"].as_array().unwrap() {
            assert_eq!(keys(p), set(&["name", "repeating", "required"]), "{p}");
        }
    }
    let out = raw();
    assert!(!out.contains("\"secret\""), "a secret key");
    assert!(!out.contains("stdin_secret"), "a stdin_secret key");
}

#[test]
fn gs_network_last_and_global() {
    let d = doc();
    let want: Value = serde_json::from_str(
        r#"{"choices":["main","signet","testnet","regtest"],"default_value":"main","global":true,"kind":"dropdown","name":"--network","required":false}"#,
    )
    .unwrap();
    for v in VERBS {
        let flags = verb(&d, v)["flags"].as_array().unwrap();
        assert_eq!(flags.last().unwrap(), &want, "{v}");
        assert_eq!(
            flags.iter().filter(|f| f["name"] == "--network").count(),
            1,
            "{v}"
        );
        assert_eq!(
            flags.iter().filter(|f| f.get("global").is_some()).count(),
            1,
            "{v}"
        );
    }
}

#[test]
fn gs_step1_positionals() {
    let d = doc();
    let p = |name: &str, repeating: bool, required: bool| serde_json::json!([{"name": name, "repeating": repeating, "required": required}]);
    for v in ["decode", "member", "address", "current", "export"] {
        assert_eq!(verb(&d, v)["positionals"], p("mr1", true, true), "{v}");
    }
    assert_eq!(verb(&d, "verify")["positionals"], p("mr1", true, false));
    assert_eq!(
        verb(&d, "repair")["positionals"],
        p("mr1 strings", true, true)
    );
    assert_eq!(
        verb(&d, "units")["positionals"],
        p("template|mr1", true, false)
    );
    assert_eq!(
        verb(&d, "lost-or-stolen")["positionals"],
        p("mr1 strings and ITEMs", true, false)
    );
    assert_eq!(
        verb(&d, "procedure")["positionals"],
        p("name", false, false)
    );
}

#[test]
fn gs_root_child_excluded() {
    let set: BTreeSet<&str> = GUI_EXCLUDED_VERBS.iter().copied().collect();
    assert_eq!(GUI_EXCLUDED_VERBS.len(), 2);
    assert_eq!(set, BTreeSet::from(["root", "child"]));
    let d = doc();
    for s in d["subcommands"].as_array().unwrap() {
        assert!(s["name"] != "root" && s["name"] != "child");
    }
    let out = raw();
    assert!(!out.contains("\"name\":\"root\""));
    assert!(!out.contains("\"name\":\"child\""));
    // Flags only those verbs have.
    assert!(!out.contains("\"--from\""), "a root flag");
    assert!(!out.contains("\"--letters\""), "a child flag");
    assert!(!out.contains("stdin_secret"));
}

/// The snapshot, plus the file it is pinned to: the body and one line feed
/// are the 21,573 bytes of `design/gui-schema-mr-expected.json` (20,799
/// before errata E113 added `--accept-disproved-card` to `create` and
/// `upgrade`, 20,961 before errata E120 added `--passphrase-exact` there,
/// 21,119 before errata E128 added `--next` to `member`, 21,185 before errata
/// E153 named `--accept-tie-mismatch`, 21,181 before errata E163 added
/// `--accept-kept-seed` to `create`, 21,257 before errata E196 added
/// `--passphrase-exact` to `verify`, `member`, `address` and `export`).
#[test]
fn gs_output_snapshot() {
    let out = raw();
    let file = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../design/gui-schema-mr-expected.json"),
    )
    .expect("the expected file");
    assert_eq!(
        out.as_bytes(),
        &file[..],
        "design/gui-schema-mr-expected.json"
    );
    assert_eq!(file.len(), 21_573);
    insta::assert_snapshot!(out.trim_end_matches('\n'));
}

/// The 25 pairs of §19 item 4, written out one by one.
fn item4_pairs() -> BTreeSet<(String, String)> {
    let mut s = BTreeSet::new();
    let mut add = |v: &str, fs: &[&str]| {
        for f in fs {
            s.insert((v.to_owned(), (*f).to_owned()));
        }
    };
    add("create", &["--root", "--seeds", "--passphrase"]);
    add("upgrade", &["--seeds", "--passphrase"]);
    add("verify", &["--seeds", "--passphrase-stdin"]);
    add(
        "verify",
        &[
            "--hot-record",
            "--hot-key",
            "--hot-parent-passphrase",
            "--passphrase",
            "--hot-parent-fp",
            "--sibling",
            "--sibling-keys",
            "--bundle-card",
            "--retire-child",
            "--compromised",
            "--first-hot-child",
            "--hot-on",
        ],
    );
    for v in ["member", "address", "export"] {
        add(v, &["--seeds", "--passphrase-stdin"]);
    }
    s
}

#[test]
fn gs_cli_only_flags_exact() {
    let got: BTreeSet<(String, String)> = CLI_ONLY_FLAGS
        .iter()
        .map(|(v, f)| ((*v).to_owned(), (*f).to_owned()))
        .collect();
    assert_eq!(CLI_ONLY_FLAGS.len(), 25, "no duplicate");
    assert_eq!(got, item4_pairs());
    let d = doc();
    for (v, f) in CLI_ONLY_FLAGS {
        let help = stdout(&mr(&[v, "--help"]));
        assert!(help.contains(f), "{v} --help does not name {f}");
        assert!(flag(&d, v, f).is_none(), "{v} emits {f}");
    }
}

#[test]
fn gs_secret_file_flags_exact() {
    let set: BTreeSet<&str> = SECRET_FILE_FLAGS.iter().copied().collect();
    assert_eq!(SECRET_FILE_FLAGS.len(), 2);
    assert_eq!(set, BTreeSet::from(["--seeds-file", "--passphrase-file"]));
    let d = doc();
    let seeds: Value = serde_json::from_str(
        r#"{"choices":null,"kind":"path","name":"--seeds-file","required":false}"#,
    )
    .unwrap();
    let pass: Value = serde_json::from_str(
        r#"{"choices":null,"kind":"text","name":"--passphrase-file","required":false}"#,
    )
    .unwrap();
    for v in VERBS {
        let has_seeds = ["create", "upgrade", "verify", "member", "address", "export"].contains(&v);
        let has_pass = ["verify", "member", "address", "export"].contains(&v);
        assert_eq!(
            flag(&d, v, "--seeds-file"),
            has_seeds.then_some(&seeds),
            "{v}"
        );
        assert_eq!(
            flag(&d, v, "--passphrase-file"),
            has_pass.then_some(&pass),
            "{v}"
        );
    }
}

#[test]
fn gs_seed_language_rows() {
    let d = doc();
    let lang: Value = serde_json::from_str(
        r#"{"choices":null,"kind":"text","name":"--seed-language","required":false}"#,
    )
    .unwrap();
    let acc: Value = serde_json::from_str(
        r#"{"choices":null,"kind":"number","name":"--accept-seed-language","required":false}"#,
    )
    .unwrap();
    for v in ["verify", "member", "address", "export"] {
        assert_eq!(flag(&d, v, "--seed-language"), Some(&lang), "{v}");
        assert_eq!(flag(&d, v, "--accept-seed-language"), Some(&acc), "{v}");
    }
}

/// The 34 public flags of §19 item 8, written out by verb.
fn public_flags() -> BTreeSet<(String, String)> {
    let mut s = BTreeSet::new();
    let mut add = |v: &str, fs: &[&str]| {
        for f in fs {
            s.insert((v.to_owned(), (*f).to_owned()));
        }
    };
    add(
        "create",
        &[
            "--root-record",
            "--root-label-set-id",
            "--root-first-card",
            "--root-letters",
            "--same-seed",
            "--accept-kept-seed",
            "--seed-language",
            "--accept-seed-language",
            "--hot-parent-passphrase",
            "--hot-parent-fp",
            "--hot-cold-seed",
            "--passphrase-exact",
        ],
    );
    add(
        "upgrade",
        &[
            "--passphrase-exact",
            "--same-seed",
            "--seed-language",
            "--accept-seed-language",
            "--hot-parent-passphrase",
            "--hot-parent-fp",
            "--hot-cold-seed",
        ],
    );
    add(
        "verify",
        &[
            "--seed-language",
            "--accept-seed-language",
            "--passphrase-exact",
        ],
    );
    for v in ["member", "address", "export"] {
        add(
            v,
            &[
                "--seed-language",
                "--accept-seed-language",
                "--accept-unconfirmed-seeds",
                "--passphrase-exact",
            ],
        );
    }
    add("lost-or-stolen", &["--root-letters", "--held"]);
    s
}

/// A flag that looks like it reads a secret: its long name holds `seed`,
/// `pass`, `root` or `secret`, or its clap help or long help holds `stdin`,
/// `prompt` or `passphrase` (any case).
fn looks_secret(name: &str, help: &str) -> bool {
    let n = name.to_lowercase();
    // The shared sentence W1 (FIX in-dash-stdin) says a flag's `-` reads
    // stdin; it makes no flag secret-reading, so it is not matched.
    let h = help
        .to_lowercase()
        .replace("`-` reads stdin; a file named `-` is `./-`", "");
    ["seed", "pass", "root", "secret"]
        .iter()
        .any(|w| n.contains(w))
        || ["stdin", "prompt", "passphrase"]
            .iter()
            .any(|w| h.contains(w))
}

#[test]
fn gs_secret_word_guard() {
    assert_eq!(public_flags().len(), 36);
    let d = doc();
    let root = mr_cli::Cli::command();
    let mut emitted_all = BTreeSet::new();
    for s in d["subcommands"].as_array().unwrap() {
        let vname = s["name"].as_str().unwrap();
        let cmd = root
            .find_subcommand(vname)
            .unwrap_or_else(|| panic!("no clap verb {vname}"));
        for f in s["flags"].as_array().unwrap() {
            let fname = f["name"].as_str().unwrap();
            let long = fname.trim_start_matches("--");
            // The global `--network` lives on the root.
            let arg = cmd
                .get_arguments()
                .chain(root.get_arguments())
                .find(|a| a.get_long() == Some(long))
                .unwrap_or_else(|| panic!("{vname} {fname}: no clap arg"));
            let help = format!(
                "{} {}",
                arg.get_help().map(|h| h.to_string()).unwrap_or_default(),
                arg.get_long_help()
                    .map(|h| h.to_string())
                    .unwrap_or_default()
            );
            emitted_all.insert((vname.to_owned(), fname.to_owned()));
            if !looks_secret(fname, &help) {
                continue;
            }
            let key = (vname.to_owned(), fname.to_owned());
            assert!(
                SECRET_FILE_FLAGS.contains(&fname) || public_flags().contains(&key),
                "{vname} {fname} looks like it reads a secret and is not reviewed"
            );
        }
    }
    let missing: Vec<_> = public_flags().difference(&emitted_all).cloned().collect();
    assert!(missing.is_empty(), "listed but not emitted: {missing:?}");
}
