//! The M13a confirmation review r6 fold
//! (`design/agent-reports/whole-diff-mr-M13a-r6.md`): every public typed
//! value `mr` quotes has a bounded shape (errata E47), so a secret pasted
//! into its slot is never quoted back. A digest prefix is 8 to 16
//! lower-case hex digits (r6-i-1); a placeholder or a bare integer is
//! quoted only as a number of its bounded width (r6-n-2); a line that says
//! "(not echoed)" prints no value (r6-n-1).
//!
//! Every phrase and key here is public test data (`test_entropy`, or a
//! string of a key's form made from it), fed to `mr` only as input.

use crate::m11_common;
use crate::m13a_common;
use crate::m13a_guard;

use m11_common::*;
use m13a_common::*;
use m13a_guard::*;

/// Every shape the guard plants: r4's, the grouped ms1 and diluted
/// phrases, the key shapes (bare 64-digit hex among them), the glued CJK
/// phrases and a phrase of each list; and hex of 17 digits, one more than a
/// card digest has (a digest prefix, but no card's).
fn every_shape() -> Vec<Planted> {
    let h = hex64();
    let mut v = vec![planted(
        "hex of 17 digits",
        h[..17].to_owned(),
        vec![h[..17].to_owned()],
        Find::Folded,
    )];
    v.extend(guard_shapes());
    v.extend(key_shapes());
    v.extend(cjk_glued_shapes());
    v.extend(language_shapes());
    v
}

/// The refusal for a malformed `--next` target, whatever its prefix.
const TARGET_GRAMMAR: &str = "the prefix 8 to 16 lower-case hex digits";

// ---- r6-i-1: a digest prefix is 8 to 16 hex digits -----------------------------

#[test]
fn m13a_fold_r6_next_prefix_one_card() {
    guard(
        &[case("export --next prefix, one card", |x| {
            next_prefix(x, false)
        })],
        &every_shape(),
    );
}

#[test]
fn m13a_fold_r6_next_prefix_two_cards() {
    guard(
        &[case("export --next prefix, two cards", |x| {
            next_prefix(x, true)
        })],
        &every_shape(),
    );
}

#[test]
fn m13a_fold_r6_next_prefix_bounded() {
    let a = Fx::new(OH);
    let digest = a.card().digest().to_hex();
    assert_eq!(digest.len(), 16, "a card digest is 16 hex digits");
    // The library's grammar: 8 to 16 lower-case hex digits.
    let parse = |p: &str| mr_codec::export::parse_next(&format!("1:{p}:0/0"));
    assert!(parse(&digest[..8]).is_ok());
    assert!(parse(&digest).is_ok());
    assert!(parse(&digest[..7]).is_err());
    let long = format!("{digest}0");
    let e = parse(&long).expect_err("17 digits").to_string();
    assert!(e.contains(TARGET_GRAMMAR), "{e}");
    // `resolve_prefix` never quotes more than 16 digits, whoever calls it.
    let e = mr_codec::export::resolve_prefix(Some(&long), std::slice::from_ref(&digest))
        .expect_err("no card")
        .to_string();
    assert!(!e.contains(&long), "{e}");
    assert!(e.contains("17 hex digits; a card digest has 16"), "{e}");
    let other = "0123456789abcdef";
    let e = mr_codec::export::resolve_prefix(Some(other), std::slice::from_ref(&digest))
        .expect_err("no card")
        .to_string();
    assert!(e.contains(&format!("`{other}` is the start of no given card's digest")));
    // The CLI: the whole digest names the card; 17 digits are refused by
    // the grammar (an error the argument parser finds: exit 2), unquoted.
    let run = |p: &str| next_prefix(p, true);
    let o = mr(&run(&digest));
    let t = text(&o);
    assert_eq!(o.status.code(), Some(0), "{t}");
    let o = mr(&run(&long));
    let t = text(&o);
    assert_eq!(o.status.code(), Some(64), "{t}");
    assert!(t.contains(TARGET_GRAMMAR), "{t}");
    assert!(!t.contains(&long), "{t}");
    // A 16-digit prefix of no card is a public typed value: quoted.
    let o = mr(&run(other));
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(
        t.contains(&format!("`{other}` is the start of no given card's digest")),
        "{t}"
    );
}

// ---- the audit: a number is quoted only within its width -----------------------

#[test]
fn m13a_fold_r6_bare_integer_bounded() {
    // A bare integer as a card argument: quoted with the hint when it is a
    // number of at most 20 digits that fits 64 bits (an epoch's width),
    // and otherwise named by its count of digits.
    let o = mr(&["member", "12", "--epoch", "0", "--slot", "0"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(
        t.contains("`12` is not an mr1 string; epoch and slot are named flags"),
        "{t}"
    );
    let long = "123456789012345678901234567890123456789";
    let o = mr(&["member", long, "--epoch", "0", "--slot", "0"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(!t.contains(long), "{t}");
    assert!(!t.contains(&long[..21]), "{t}");
    assert!(
        t.contains("a number of 39 digits is not an mr1 string; epoch and slot are named flags"),
        "{t}"
    );
}

#[test]
fn m13a_fold_r6_placeholder_digits_bounded() {
    // r6-n-2: `@<digits>` is quoted only when it is a number of at most 10
    // digits that fits 32 bits; otherwise the placeholder is named by its
    // character.
    let o = mr(&["units", "wsh(pk(@99))"]);
    let t = text(&o);
    assert_eq!(o.status.code(), Some(2), "{t}");
    assert!(
        t.contains("@99 is out of range: a card holds at most 32 keys"),
        "{t}"
    );
    for digits in [
        "4294967296",
        "12345678901234567890123456789012345678901234567890",
        "0000000000000000000000000000000000000000000000000001",
    ] {
        let tmpl = format!("wsh(pk(@{digits}))");
        for args in [vec!["units".to_owned(), tmpl.clone()], {
            let mut a = vec!["create".to_owned(), tmpl.clone()];
            a.extend(["--network", "testnet", "--preset", "none"].map(str::to_owned));
            a
        }] {
            let o = mr(&args);
            let t = text(&o);
            assert_eq!(o.status.code(), Some(2), "{t}");
            assert!(!t.contains(digits), "{t}");
            assert!(!t.contains(&digits[..4]), "{t}");
            assert!(t.contains("template: at character 8: "), "{t}");
        }
    }
}

// ---- r6-n-1: "(not echoed)" prints no value --------------------------------------

/// `create <OH> <flag> <v>`: clap checks the value before anything else.
fn create_flag(flag: &str, v: &str) -> Vec<String> {
    ["create", OH, flag, v].map(str::to_owned).to_vec()
}

#[test]
fn m13a_fold_r6_not_echoed_holds_no_value() {
    let card = Fx::new(OH).strings();
    let v = "4294967296";
    let cases: Vec<(Vec<String>, &str)> = vec![
        (create_flag("--time", v), "'--time <T>'"),
        (create_flag("--anchor-time", v), "'--anchor-time <A>'"),
        (create_flag("--horizon", v), "'--horizon <years>'"),
        (
            verb("export", &card, &["--height", "1", "--time", v]),
            "'--time <T>'",
        ),
        (
            verb(
                "address",
                &card,
                &["--epoch", "0", "--slot", "0", "--index", v],
            ),
            "'--index <I>'",
        ),
    ];
    for (a, flag) in cases {
        let o = mr(&a);
        let t = text(&o);
        // Errata E105: a setting's bad value is 64, an input's 2.
        let input = mr_cli::INPUT_FLAGS
            .iter()
            .any(|f| flag.starts_with(&format!("'{f} ")));
        let want = if input { 2 } else { 64 };
        assert_eq!(o.status.code(), Some(want), "{t}");
        assert!(t.contains(&format!("invalid value for {flag}")), "{t}");
        // `--index` says its own range (re-check r1 M-4).
        let range = if flag == "'--index <I>'" {
            "not in 0 … 2,147,483,647"
        } else {
            "not in 0 … 4,294,967,295"
        };
        assert!(t.contains(&format!("(not echoed): {range}")), "{t}");
        assert!(!t.contains(v), "{t}");
        assert!(!t.contains("4294967295"), "{t}");
    }
    // `--epochs b..a`: said without the numbers (a setting: 64, errata E105).
    let o = mr(&verb("export", &card, &["--epochs", "31..27"]));
    let t = text(&o);
    assert_eq!(o.status.code(), Some(64), "{t}");
    assert!(
        t.contains("(not echoed): the first epoch must not exceed the second"),
        "{t}"
    );
    assert!(!t.contains("31"), "{t}");
    // No line that says "(not echoed)" holds a run of 5 digits or more.
    for a in [
        create_flag("--time", "99999999999999999999999"),
        create_flag("--delta-blocks", "-123456"),
        create_flag("--delta-blocks", "=123456789012"),
        verb("export", &card, &["--epochs", "123456789..0"]),
        verb(
            "member",
            &card,
            &["--epoch", "123456789012345678901234", "--slot", "0"],
        ),
    ] {
        let o = mr(&a);
        let t = text(&o);
        // Errata E105: 2 for an input's value, 64 for a setting's (the
        // codes are pinned above; this loop is about the echo).
        assert!(matches!(o.status.code(), Some(2 | 64)), "{t}");
        for l in t.lines().filter(|l| l.contains("(not echoed)")) {
            let run = l
                .split(|c: char| !c.is_ascii_digit())
                .map(str::len)
                .max()
                .unwrap_or(0);
            assert!(run < 5, "{l}");
        }
    }
}

// ---- r6-n-3: one way to count a flag's values ------------------------------------

#[test]
fn m13a_fold_r6_flag_value_k_everywhere() {
    let bad = "mr1pqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq";
    let mut c = oh();
    c.sibling = vec!["--sibling".into(), bad.into()];
    let o = c.run();
    let t = text(&o);
    assert!(t.contains("`--sibling` value 1: "), "{t}");
    assert!(!t.contains("` number "), "{t}");
    let o = oh().with(&["--bundle-card", bad]).run();
    let t = text(&o);
    assert!(t.contains("`--bundle-card` value 1: "), "{t}");
    assert!(!t.contains("` number "), "{t}");
    let o = oh()
        .seeds_of(&[0, 1])
        .with(&["--passphrase", "no-equals-sign"])
        .run();
    let t = text(&o);
    assert!(
        t.contains("`--passphrase` value 1: type the passphrase at its prompt, never on the command line: give `--passphrase N=-` (N the seed's position in `--seeds`, from 1) or `--passphrase L=-` (L its letter)"),
        "{t}"
    );
    assert!(!t.contains("` number "), "{t}");
}

// ---- r6-n-4: one position in a template refusal ----------------------------------

#[test]
fn m13a_fold_r6_template_one_position() {
    for tmpl in [
        "wsh(and_v(v:pk(@0),pk(é)))",
        "wsh(pk(@0)é)",
        "wsh(and_v(v:pk(@0),olderé(5)))",
    ] {
        for a in [vec!["units".to_owned(), tmpl.to_owned()], {
            let mut a = vec!["create".to_owned(), tmpl.to_owned()];
            a.extend(["--network", "testnet", "--preset", "none"].map(str::to_owned));
            a
        }] {
            let o = mr(&a);
            let t = text(&o);
            assert_eq!(o.status.code(), Some(2), "{t}");
            assert!(t.contains("template: at character "), "{t}");
            assert!(!t.contains("(position "), "{t}");
            assert!(!t.contains("position "), "{t}");
        }
    }
}

// (The row `m13a_fold_r6_label_diluted_refused`, r6-m-2, is retired by the
// M13a review r7 fold: a label is bounded by its structure, at most 5 words
// and 40 characters, not by a count of seed words; its probes and names are
// rows of `m13a_fold_r7.rs`.)

// ---- the audit: a derivation path is bounded by BIP 32's depth ------------------

#[test]
fn m13a_fold_r6_record_path_bounded() {
    // A `[fingerprint/path]xpub` record's path is quoted in refusals (a
    // key at no seat's path); BIP 32 serialises a key's depth in one byte,
    // so a path of more than 255 components is no key's origin and is
    // refused unquoted.
    let fx = Fx::new(OH);
    let path = |n: usize| vec!["7"; n].join("/");
    // The xpub at that path (errata E52 R2-3: a record's xpub must sit at
    // its path).
    let dp: bitcoin::bip32::DerivationPath = format!("m/{}", path(255)).parse().unwrap();
    let x255 = fx.owners[0]
        .seed()
        .unwrap()
        .xpub_at(&dp, fx.network)
        .unwrap();
    let x = fx.xpub(0).to_string();
    let ok = mr_codec::plates::parse_record(1, &format!("[0123abcd/{}]{x255}", path(255)));
    assert!(ok.is_ok(), "{ok:?}");
    let e = mr_codec::plates::parse_record(1, &format!("[0123abcd/{}]{x}", path(256)))
        .expect_err("256 components")
        .to_string();
    assert!(
        e.contains("the path has more than 255 components (BIP 32's depth)"),
        "{e}"
    );
    assert!(!e.contains("7/7"), "{e}");
}
