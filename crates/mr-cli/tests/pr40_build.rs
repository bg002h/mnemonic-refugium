//! Spec PR 40 (three build readings for the cheapest form, §5a) and the
//! spec PR 39 build review's Minors at the CLI: the bare-constant warning's
//! texts, word for word, on stderr, one per constant in pre-order; and (N-6)
//! `export` and `member` on an explicit-path card with no `--network` are
//! not refused. Each test is one TRACE row.
//!
//! Every card is built from public test seeds (`m11_common`); no test prints
//! or snapshots seed words.

use crate::m11_common;
use crate::m13b_common;

use std::process::Output;

use m11_common::*;
use m13b_common as c13b;
use mr_codec::corpus_m10a::SeedSpec;

fn text(o: &Output) -> String {
    format!("{}\n{}", out(o), err(o)).replace("\r\n", "\n")
}

/// The bare-constant warning lines `create <template>` prints on stderr, in
/// order (the run stops at the missing tip; the warnings print first).
fn bare_lines(template: &str) -> Vec<String> {
    let o = mr(&["create", template]);
    err(&o)
        .lines()
        .filter(|l| l.contains("template has a bare 0 or 1"))
        .map(str::to_owned)
        .collect()
}

fn at_unit(n: usize) -> String {
    format!("warning: template has a bare 0 or 1 at unit {n}: Coldcard's parser refuses it")
}

const OUTSIDE: &str =
    "warning: template has a bare 0 or 1 outside every branch: Coldcard's parser refuses it";

/// §5a L6638-6640 (spec PR 40 (1)): `create` warns "on stderr, \"warning:
/// template has a bare 0 or 1 at unit <n>: Coldcard's parser refuses it\",
/// once for each such constant, in the template's pre-order"; outside
/// every branch, "warning: template has a bare 0 or 1 outside every
/// branch: Coldcard's parser refuses it"; a branchless template's
/// whole-script root unit by its number; a template with no miniscript
/// never.
#[test]
fn pr40_create_bare_warning_texts() {
    assert_eq!(
        bare_lines("wsh(or_d(pk(@0),andor(pk(@1),0,pk(@2))))"),
        vec![at_unit(1)]
    );
    assert_eq!(
        bare_lines("wsh(or_d(pk(@0),and_b(and_b(pk(@1),a:0),a:0)))"),
        vec![at_unit(1), at_unit(1)]
    );
    assert_eq!(
        bare_lines("wsh(and_v(v:and_b(pk(@0),a:0),or_d(pk(@1),andor(pk(@2),0,pk(@3)))))"),
        vec![OUTSIDE.to_owned(), at_unit(1)]
    );
    assert_eq!(
        bare_lines("wsh(and_v(v:and_b(pk(@0),a:0),and_v(v:or_d(pk(@1),pk(@2)),older(144))))"),
        vec![OUTSIDE.to_owned()]
    );
    assert_eq!(bare_lines("wsh(and_b(pk(@0),a:0))"), vec![at_unit(0)]);
    assert!(bare_lines("wpkh(@0)").is_empty());
    // On stderr only.
    let o = mr(&["create", "wsh(and_b(pk(@0),a:0))"]);
    assert!(!out(&o).contains("template has a bare 0 or 1"));
}

/// §5a L6637-6638 (spec PR 40 (1)): `upgrade` warns as `create` does, word
/// for word.
#[test]
fn pr40_upgrade_bare_warning_texts() {
    for (t, want) in [
        ("wsh(or_d(pk(@0),andor(pk(@1),0,pk(@2))))", vec![at_unit(1)]),
        (
            "wsh(or_d(pk(@0),and_b(and_b(pk(@1),a:0),a:0)))",
            vec![at_unit(1), at_unit(1)],
        ),
        (
            "wsh(and_v(v:and_b(pk(@0),a:0),or_d(pk(@1),andor(pk(@2),0,pk(@3)))))",
            vec![OUTSIDE.to_owned(), at_unit(1)],
        ),
    ] {
        let o = c13b::Up::new(t).run_in("");
        let lines: Vec<String> = err(&o)
            .lines()
            .filter(|l| l.contains("template has a bare 0 or 1"))
            .map(str::to_owned)
            .collect();
        assert_eq!(lines, want, "{t}: {}", text(&o));
    }
}

/// `address`'s fixture of the spec §7 `--network` vector "the r24 M1
/// testnet card (explicit paths) … warned and handed out": the shared-letter
/// BIP 48 card A, C1, C2 at `m/48'/1'/0'/2'`, its `@0` and `@1` keyed by
/// the md1's Pubkeys TLV.
fn explicit_fx() -> Fx {
    let mut fx = Fx::new("wsh(multi(2,@0,@1,@2))").keyed(&[0, 1]);
    fx.owners = vec![
        SeedSpec::tag(0, c13b::TAG),
        SeedSpec::tag(2, "m13b-c1"),
        SeedSpec::tag(2, "m13b-c2"),
    ];
    fx.shared_path = true;
    fx
}

const REFUSAL: &str = "neither the card nor its xpubs record a network";

/// §7 `--network` L10909-10910 (review N-6): "A card with explicit paths is
/// not refused": `export` of the r24 M1 testnet card with no `--network`.
#[test]
fn pr39m_export_explicit_paths_no_network_not_refused() {
    let fx = explicit_fx();
    let seeds = seeds_arg(&[&fx.owners[1], &fx.owners[2]]);
    let mut a = args("export", &fx.strings(), &[]);
    a.extend(
        [
            "--seeds",
            &seeds,
            "--epochs",
            "0..0",
            "--no-child-discovery",
        ]
        .iter()
        .map(|s| (*s).to_owned()),
    );
    let o = mr(&a);
    assert!(!text(&o).contains(REFUSAL), "{}", text(&o));
    code(&o, 0);
}

/// §7 `--network` L10909-10910 (review N-6): "A card with explicit paths is
/// not refused": plain `member` and `member --for-spend` of the r24 M1
/// testnet card with no `--network`.
#[test]
fn pr39m_member_explicit_paths_no_network_not_refused() {
    let fx = explicit_fx();
    let seeds = seeds_arg(&[&fx.owners[1], &fx.owners[2]]);
    for extra in [&[][..], &["--for-spend"][..]] {
        let mut a = args("member", &fx.strings(), &[]);
        a.extend(tip_args());
        a.extend(
            [
                "--epoch",
                "0",
                "--slot",
                "0",
                "--seeds",
                &seeds,
                "--accept-tip",
            ]
            .iter()
            .map(|s| (*s).to_owned()),
        );
        a.extend(extra.iter().map(|s| (*s).to_owned()));
        let o = mr(&a);
        assert!(!text(&o).contains(REFUSAL), "{extra:?}: {}", text(&o));
        code(&o, 0);
    }
}
