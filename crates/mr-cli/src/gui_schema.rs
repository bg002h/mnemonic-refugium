//! `mr gui-schema` (hidden): one line of JSON describing `mr`'s visible
//! verbs, their flags and positionals, for mnemonic-gui's `mr` tab (spec §19,
//! erratum E109; the GUI tabs spec §3.3, §5 item 3, §6).
//!
//! The shape is the toolkit's version 5 on md's builder, minus every secret
//! marker: `mr`'s schema has no `secret` key and no `stdin_secret`. What the
//! schema leaves out is decided by three tables below, not guessed from
//! names, and `tests/gui_schema.rs` pins each of them.
//!
//! * [`GUI_EXCLUDED_VERBS`]: verbs left out as a hidden verb is.
//! * [`CLI_ONLY_FLAGS`]: (verb, flag) pairs left out (a seed, a root or a
//!   passphrase typed at a prompt or on stdin; `verify`'s parentage form).
//! * [`SECRET_FILE_FLAGS`]: the two file flags, emitted as ordinary flags
//!   (the table is a guard's exemption, not a JSON field).
//!
//! A nested verb `a b` is named `a-b` and its parent has no entry of its own.

use clap::{Arg, ArgAction, Command, ValueHint};
use serde_json::{Map, Value, json};

/// The envelope version (the toolkit's current emission).
const SCHEMA_VERSION: u64 = 5;

/// The `cli` field: the program's name.
const CLI_NAME: &str = "mr";

/// Verbs the schema leaves out entirely, as it leaves out a hidden verb:
/// `root` reads its draws and `child` its root on stdin with no flag, and the
/// GUI never shows either (spec §19 item 3, STOP-1 option C).
pub const GUI_EXCLUDED_VERBS: &[&str] = &["root", "child"];

/// (verb, flag) pairs left out of the schema (spec §19 item 4), the flag as
/// typed, `--` first.
pub const CLI_ONLY_FLAGS: &[(&str, &str)] = &[
    // A root, seeds or a passphrase typed at a prompt on stdin.
    ("create", "--root"),
    ("create", "--seeds"),
    ("create", "--passphrase"),
    ("upgrade", "--seeds"),
    ("upgrade", "--passphrase"),
    // Seeds or a passphrase typed on stdin.
    ("verify", "--seeds"),
    ("verify", "--passphrase-stdin"),
    ("member", "--seeds"),
    ("member", "--passphrase-stdin"),
    ("address", "--seeds"),
    ("address", "--passphrase-stdin"),
    ("export", "--seeds"),
    ("export", "--passphrase-stdin"),
    // The parentage form: `--hot-record` and every flag that needs it.
    ("verify", "--hot-record"),
    ("verify", "--hot-key"),
    ("verify", "--hot-parent-passphrase"),
    ("verify", "--passphrase"),
    ("verify", "--hot-parent-fp"),
    ("verify", "--sibling"),
    ("verify", "--sibling-keys"),
    ("verify", "--bundle-card"),
    ("verify", "--retire-child"),
    ("verify", "--compromised"),
    ("verify", "--first-hot-child"),
    ("verify", "--hot-on"),
];

/// The two flags that read a seed or a passphrase from a file. They are
/// emitted as ordinary flags; the table exempts them from the secret-word
/// guard of `tests/gui_schema.rs`.
pub const SECRET_FILE_FLAGS: &[&str] = &["--seeds-file", "--passphrase-file"];

/// The document for `root` (the whole `mr` command tree).
pub fn build_schema(root: &Command) -> Value {
    let globals: Vec<&Arg> = root
        .get_arguments()
        .filter(|a| a.is_global_set() && !is_help_or_version(a))
        .collect();
    let mut subs = Vec::new();
    collect(root, "", &globals, &mut subs);
    json!({
        "version": SCHEMA_VERSION,
        "cli": CLI_NAME,
        "subcommands": subs,
    })
}

fn is_help_or_version(arg: &Arg) -> bool {
    matches!(
        arg.get_action(),
        ArgAction::Help | ArgAction::HelpShort | ArgAction::HelpLong | ArgAction::Version
    )
}

/// Walks `parent`'s visible verbs in clap's order; a verb with visible
/// children has no entry of its own.
fn collect(parent: &Command, prefix: &str, globals: &[&Arg], out: &mut Vec<Value>) {
    for sub in parent.get_subcommands() {
        let name = sub.get_name();
        let flat = format!("{prefix}{name}");
        if sub.is_hide_set() || name == "help" || GUI_EXCLUDED_VERBS.contains(&flat.as_str()) {
            continue;
        }
        if sub.get_subcommands().any(|c| !c.is_hide_set()) {
            collect(sub, &format!("{flat}-"), globals, out);
        } else {
            out.push(verb_to_json(&flat, sub, globals));
        }
    }
}

fn verb_to_json(flat: &str, sub: &Command, globals: &[&Arg]) -> Value {
    let mut flags = Vec::new();
    let mut positionals = Vec::new();
    for arg in sub.get_arguments() {
        if arg.is_hide_set() || is_help_or_version(arg) {
            continue;
        }
        if arg.is_positional() {
            positionals.push(positional_to_json(arg));
        } else if globals.iter().any(|g| g.get_id() == arg.get_id()) {
            // A global arg clap copied into this verb: emitted once, below.
        } else if let Some(n) = flag_name(arg) {
            if !CLI_ONLY_FLAGS.contains(&(flat, n.as_str())) {
                flags.push(flag_to_json(arg, &n, false));
            }
        }
    }
    for g in globals.iter().filter(|g| !g.is_hide_set()) {
        if let Some(n) = flag_name(g) {
            flags.push(flag_to_json(g, &n, true));
        }
    }
    json!({
        "name": flat,
        "flags": flags,
        "positionals": positionals,
        "conditional_rules": [],
    })
}

/// `--` and the long name; `-` and the short name when there is no long one
/// (no `mr` flag is short-only); none for a positional.
fn flag_name(arg: &Arg) -> Option<String> {
    match (arg.get_long(), arg.get_short()) {
        (Some(l), _) => Some(format!("--{l}")),
        (None, Some(s)) => Some(format!("-{s}")),
        (None, None) => None,
    }
}

fn flag_to_json(arg: &Arg, name: &str, global: bool) -> Value {
    // `--network`'s parser is a function, so clap lists no values: the GUI's
    // own dropdown (tabs spec §3.3), on every verb.
    if global && arg.get_id() == "network" {
        return json!({
            "choices": ["main", "signet", "testnet", "regtest"],
            "default_value": "main",
            "global": true,
            "kind": "dropdown",
            "name": "--network",
            "required": false,
        });
    }
    let (kind, choices) = classify_kind(arg);
    let mut o = Map::new();
    o.insert("name".into(), Value::String(name.to_owned()));
    o.insert("required".into(), Value::Bool(arg.is_required_set()));
    o.insert("kind".into(), Value::String(kind.to_owned()));
    o.insert("choices".into(), choices);
    if let Some(d) = default_value(arg, kind) {
        o.insert("default_value".into(), d);
    }
    if global {
        o.insert("global".into(), Value::Bool(true));
    }
    Value::Object(o)
}

fn positional_to_json(arg: &Arg) -> Value {
    let name = arg
        .get_value_names()
        .and_then(|v| v.first())
        .map_or_else(|| arg.get_id().as_str(), |n| n.as_str());
    let repeating = matches!(arg.get_action(), ArgAction::Append)
        || arg.get_num_args().is_some_and(|n| n.max_values() > 1);
    json!({
        "name": name,
        "repeating": repeating,
        "required": arg.is_required_set(),
    })
}

/// A flag's clap default in the shape of its kind: a number for `number`, a
/// string otherwise, nothing for a boolean or when clap has none.
fn default_value(arg: &Arg, kind: &str) -> Option<Value> {
    if kind == "boolean" {
        return None;
    }
    let first = arg.get_default_values().first()?.to_str()?;
    if kind == "number" {
        if let Ok(n) = first.parse::<i64>() {
            return Some(Value::from(n));
        }
    }
    Some(Value::String(first.to_owned()))
}

/// md's kind order: `boolean`, `dropdown` (clap lists possible values),
/// `path` (a file or path hint or a `PathBuf`), `number` (an integer), `text`.
fn classify_kind(arg: &Arg) -> (&'static str, Value) {
    use std::any::TypeId;
    if matches!(
        arg.get_action(),
        ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count
    ) {
        return ("boolean", Value::Null);
    }
    let parser = arg.get_value_parser();
    if let Some(pvs) = parser.possible_values() {
        let choices: Vec<Value> = pvs
            .map(|v| Value::String(v.get_name().to_owned()))
            .collect();
        if !choices.is_empty() {
            return ("dropdown", Value::Array(choices));
        }
    }
    if matches!(
        arg.get_value_hint(),
        ValueHint::FilePath | ValueHint::DirPath | ValueHint::AnyPath | ValueHint::ExecutablePath
    ) {
        return ("path", Value::Null);
    }
    let tid = parser.type_id();
    if tid == TypeId::of::<std::path::PathBuf>() {
        return ("path", Value::Null);
    }
    let ints = [
        TypeId::of::<u8>(),
        TypeId::of::<u16>(),
        TypeId::of::<u32>(),
        TypeId::of::<u64>(),
        TypeId::of::<u128>(),
        TypeId::of::<usize>(),
        TypeId::of::<i8>(),
        TypeId::of::<i16>(),
        TypeId::of::<i32>(),
        TypeId::of::<i64>(),
        TypeId::of::<i128>(),
        TypeId::of::<isize>(),
    ];
    if ints.iter().any(|t| tid == *t) {
        return ("number", Value::Null);
    }
    ("text", Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{Arg, ArgAction};

    /// §19 item 2, row `gs_builder_synthetic`: hidden args and verbs left
    /// out, a global arg last on every verb, a nested verb flattened to
    /// `a-b` with no entry for its parent.
    #[test]
    fn gs_builder_synthetic() {
        let root = clap::Command::new("mr")
            .arg(Arg::new("net").long("net").global(true).default_value("a"))
            .subcommand(
                clap::Command::new("shown")
                    .arg(Arg::new("vis").long("vis"))
                    .arg(Arg::new("h2").long("h2").hide(true))
                    .arg(Arg::new("p").hide(true))
                    .arg(
                        Arg::new("n")
                            .long("n")
                            .value_parser(clap::value_parser!(u32))
                            .default_value("7"),
                    )
                    .arg(Arg::new("pos").num_args(1..).action(ArgAction::Append)),
            )
            .subcommand(clap::Command::new("gone").hide(true))
            .subcommand(
                clap::Command::new("sysw")
                    .arg(Arg::new("lost").long("lost"))
                    .subcommand(
                        clap::Command::new("pack").arg(
                            Arg::new("in")
                                .long("in")
                                .value_parser(clap::value_parser!(std::path::PathBuf)),
                        ),
                    ),
            );
        let want = r#"{"cli":"mr","subcommands":[{"conditional_rules":[],"flags":[{"choices":null,"kind":"text","name":"--vis","required":false},{"choices":null,"default_value":7,"kind":"number","name":"--n","required":false},{"choices":null,"default_value":"a","global":true,"kind":"text","name":"--net","required":false}],"name":"shown","positionals":[{"name":"pos","repeating":true,"required":false}]},{"conditional_rules":[],"flags":[{"choices":null,"kind":"path","name":"--in","required":false},{"choices":null,"default_value":"a","global":true,"kind":"text","name":"--net","required":false}],"name":"sysw-pack","positionals":[]}],"version":5}"#;
        assert_eq!(build_schema(&root).to_string(), want);
    }

    /// §19 item 2: a hidden global arg is left out; a positional is
    /// `repeating` for an Append action or for more than one value; the
    /// document is the same for a built tree (clap copies a global arg and
    /// gives a SetTrue flag a "false" default only after `build`).
    #[test]
    fn gs_builder_hidden_global_repeating_built() {
        let root = clap::Command::new("mr-built")
            .arg(Arg::new("net").long("net").global(true).default_value("a"))
            .arg(Arg::new("hg").long("hg").global(true).hide(true))
            .subcommand(
                clap::Command::new("v1")
                    .arg(Arg::new("f").long("f").action(ArgAction::SetTrue))
                    .arg(Arg::new("many").num_args(1..)),
            )
            .subcommand(clap::Command::new("v2").arg(Arg::new("app").action(ArgAction::Append)))
            .subcommand(clap::Command::new("v3").arg(Arg::new("one")));
        let d = build_schema(&root);
        let s = d["subcommands"].as_array().unwrap();
        for v in s {
            let flags: Vec<&str> = v["flags"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f["name"].as_str().unwrap())
                .collect();
            assert!(!flags.contains(&"--hg"), "{v}");
            assert_eq!(flags.iter().filter(|n| **n == "--net").count(), 1, "{v}");
            assert_eq!(*flags.last().unwrap(), "--net", "{v}");
        }
        let rep = |i: usize| s[i]["positionals"][0]["repeating"].as_bool().unwrap();
        assert!(rep(0), "num_args(1..) without Append");
        assert!(rep(1), "Append without num_args");
        assert!(!rep(2), "a single value");
        assert!(s[0]["flags"][0].get("default_value").is_none(), "{}", s[0]);
        let mut built = root.clone();
        built.build();
        assert_eq!(build_schema(&built).to_string(), d.to_string());
    }
}
