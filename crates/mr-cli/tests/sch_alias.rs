//! `--scheme` and its hidden alias `--template-preset` (errata E108; TRACE
//! section "Flag rename `--scheme` (errata E108)"). `mr create` and `mr
//! units` name a preset with `--scheme <name>`; the old spelling still
//! parses, gives byte-identical output and exit code, and is not in any
//! help.

use crate::fj1_common::{exit, holds, lacks, run, s};
use crate::m11_common::{err, out};
use std::process::Output;

/// Seed A of TRACE fixture Q (fp 73c5da0a).
const Q_A: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// Seed H of fixture Q (fp b8688df1).
const Q_H: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
/// Fixture Q's key K0.
const Q_K0: &str = "@0=[73c5da0a/270028'/1'/0']tpubDCmd3DF5NCwVU66Y91PuGZPQTX2syRoWJ7uKava8bwmUEQii1FbxG3A15or8SqKqRL46RRd2jdy95CkoUNXFZ5e7bqHh4nMQvefXGQ8hC39";
/// Fixture Q's key K1.
const Q_K1: &str = "@1=[b8688df1/270028'/1'/1']tpubDDBaBg1mkcLSAHWW7W3VH5hHaXpugFPDdvbYM1hXFgsyxsw8HJsuDWaTGkk8JthcLHojk6CZwxoMWq2KfNRcgsctVFjXeh4BoVv4h3YveNa";

/// QOH's command (TRACE fixture Q, regtest) with the preset given as
/// `flag name`.
fn qoh(flag: &str, name: &str) -> Vec<String> {
    let mut a = s(&["create", flag, name]);
    a.extend(s(&[
        "--network",
        "regtest",
        "--height",
        "973352",
        "--time",
        "1793000000",
        "--preset",
        "none",
        "--no-other-cards-on-these-paths",
        "--accept-12-word",
        "1",
        "--accept-12-word",
        "2",
        "--keys",
        Q_K0,
        Q_K1,
        "--seeds",
        &format!("{Q_A},{Q_H}"),
        "--role",
        "alice=creator:A",
        "--role",
        "bob=heir:H",
    ]));
    a
}

/// Asserts `a` and `b` have the same exit code, stdout and stderr, byte for
/// byte, and returns `a`.
fn same(a: Output, b: &Output, what: &str) -> Output {
    assert_eq!(a.status.code(), b.status.code(), "{what}: exit code");
    assert_eq!(a.stdout, b.stdout, "{what}: stdout");
    assert_eq!(a.stderr, b.stderr, "{what}: stderr");
    a
}

#[test]
fn m13a_create_flag_scheme() {
    // `create --scheme owner-heir` mints the preset's card; the alias gives
    // the same bytes and exit code, and the kit notes name `--scheme`.
    let o = same(
        run(&qoh("--scheme", "owner-heir")),
        &run(&qoh("--template-preset", "owner-heir")),
        "owner-heir",
    );
    exit(&o, 0);
    holds(&out(&o), "`--scheme owner-heir`");
    lacks(&out(&o), "--template-preset");
    // An unknown name: exit 2 (errata E105: invalid), the refusal names
    // `--scheme`, both spellings.
    let o = same(
        run(&qoh("--scheme", "nope")),
        &run(&qoh("--template-preset", "nope")),
        "nope",
    );
    exit(&o, 2);
    holds(&err(&o), "mr: `--scheme`: the presets are owner-heir");
    lacks(&err(&o), "--template-preset");
    // Beside a positional template: clap's conflict, exit 64 (errata E105:
    // usage), names
    // `--scheme <name>` whichever spelling was typed.
    let mut a = qoh("--scheme", "owner-heir");
    let mut b = qoh("--template-preset", "owner-heir");
    a.insert(1, "wsh(pk(@0))".to_owned());
    b.insert(1, "wsh(pk(@0))".to_owned());
    let o = same(run(&a), &run(&b), "conflict");
    exit(&o, 64);
    holds(&err(&o), "'--scheme <name>'");
    lacks(&err(&o), "template-preset");
}

#[test]
fn sch_units_scheme_alias_same_output() {
    // `units --scheme <name>` and `units --template-preset <name>`: the same
    // bytes and exit code, for each preset and for an unknown name.
    for name in ["owner-heir", "2of3-heir-tr", "3of5-2heirs"] {
        let o = same(
            run(&s(&["units", "--scheme", name, "--network", "testnet"])),
            &run(&s(&[
                "units",
                "--template-preset",
                name,
                "--network",
                "testnet",
            ])),
            name,
        );
        exit(&o, 0);
    }
    let o = same(
        run(&s(&["units", "--scheme", "nope"])),
        &run(&s(&["units", "--template-preset", "nope"])),
        "nope",
    );
    exit(&o, 2);
    holds(&err(&o), "`--scheme`: the presets are owner-heir");
    // No input: the usage error (exit 64) names `--scheme NAME`.
    let o = run(&s(&["units"]));
    exit(&o, 64);
    holds(&err(&o), "(or give --scheme NAME instead)");
    lacks(&err(&o), "template-preset");
}

#[test]
fn sch_help_names_scheme_not_template_preset() {
    // `--scheme <name>` is in `create`'s and `units`' help; the hidden alias
    // is in no help (nor in `mr --help` or `upgrade --help`).
    for verb in ["create", "units"] {
        let o = run(&s(&[verb, "--help"]));
        exit(&o, 0);
        holds(&out(&o), "--scheme <name>");
        lacks(&out(&o), "template-preset");
        lacks(&out(&o), "template_preset");
    }
    for args in [vec!["--help"], vec!["upgrade", "--help"]] {
        let o = run(&s(&args));
        exit(&o, 0);
        lacks(&out(&o), "template-preset");
    }
}

#[test]
fn sch_typo_tip_names_scheme() {
    // A mistyped flag near the alias (`--template` from `md` or the
    // toolkit, `--templat`, `--template-prese`) on `create` and `units`:
    // exit 64 (errata E105: usage), the tip names `--scheme` once and never
    // the hidden alias.
    for verb in ["create", "units"] {
        for typo in ["--template", "--templat", "--template-prese"] {
            let o = run(&s(&[verb, typo, "x"]));
            exit(&o, 64);
            holds(&err(&o), "tip: a similar argument exists: '--scheme'");
            lacks(&err(&o), "template-preset");
        }
    }
}
