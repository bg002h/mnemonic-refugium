//! E45 build follow-ups folded with M12 (spec SPEC_ERRATA E45, build
//! impact (5) and (6)): `current` prints the earlier slots' answers and
//! refusals before a later slot ends the run, and the usage errors (exit 2)
//! are the spec's closed list, every other refused argument exiting 1.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;

use m11_common::*;
use mr_codec::eval::EpochAxis;
use mr_codec::header::OwnMark;
use std::process::Output;

const OH_TIME: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
const TIME_AXIS: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: Some(15_778_800),
    anchor_height: None,
    anchor_time: None,
};

fn current(fx: &Fx, rest: &[&str]) -> Output {
    let mut a = args("current", &fx.strings(), &[]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

fn marked(mut fx: Fx) -> Fx {
    let n = fx.rows.len();
    fx.own_wallet = Some(vec![
        OwnMark::Marked {
            open_consent: false,
        };
        n
    ]);
    fx
}

#[test]
fn m12_fold_current_refusals_before_run_end() {
    // Slot 0 answered, marked row 1 refused (it ends within the heir's
    // scan), marked row 2 leaves no spending path and ends the run: slot 0's
    // answer and row 1's refusal both print before the run ends.
    let fx = marked(Fx::new(m12_common::OH).rows(&["keep shift:-24", "off off"]));
    let o = current(&fx, &["--lead", "1y"]);
    code(&o, 10);
    has(&o, "slot 0: epoch ");
    has(
        &o,
        "wallet at slot 1: within the heir's scan this slot gives no lead of `--min-lead` 30d (the default) (the longest is none): move to a new set",
    );
    // The ending refusal of a marked row is labelled like its other
    // refusals (review M12 r2 n-r2-1).
    has(&o, "wallet at slot 2: the row leaves no spending path");
    // Slot 0 refused, marked row 1 leaves no path: slot 0's refusal prints.
    let fx = marked(Fx::new(OH_TIME).axis(TIME_AXIS).rows(&["off off"]));
    let o = current(&fx, &["--lead", "10y"]);
    code(&o, 10);
    // Its text names its slot, so it takes no "slot 0: " label.
    has(&o, "mr: no epoch of slot 0 meets lead 10y");
    has(&o, "wallet at slot 1: the row leaves no spending path");
    // The refusals print in slot order, the ending error last.
    let e = err(&o);
    let (r0, r1) = (
        e.find("no epoch of slot 0").unwrap(),
        e.find("leaves no spending path").unwrap(),
    );
    assert!(r0 < r1, "{e}");
}

/// Every `.rs` file under `dir`, recursively (review M12 r2 n-r2-2), by
/// its path relative to `dir`, sorted.
fn sources(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    // design/SPEC_mr_codec_api.md P2: the code moved into `mr-codec`'s `app`
    // tree is scanned as the CLI file it came from.
    for root in [dir.to_path_buf(), dir.join("../../mr-codec/src/app")] {
        if !root.is_dir() {
            continue;
        }
        let mut stack = vec![root.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let name = p
                        .strip_prefix(&root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    let text = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
                    out.push((name, text));
                }
            }
        }
    }
    let mut joined: std::collections::BTreeMap<String, String> = Default::default();
    for (name, text) in out {
        joined.entry(name).or_default().push_str(&text);
    }
    joined.into_iter().collect()
}

/// Every `Failure::usage` site in the CLI's source, by the first string
/// literal after it (the message's opening words).
fn usage_sites() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    for (name, text) in sources(&dir) {
        let mut rest = text.as_str();
        while let Some(i) = rest.find("Failure::usage(") {
            rest = &rest[i + "Failure::usage(".len()..];
            // A site with no literal after it in its file (a constant's
            // name, errata E105's `lost_or_stolen` sites) is "".
            let Some(q) = rest.find('"') else {
                out.push((name.clone(), String::new()));
                continue;
            };
            let lit = &rest[q + 1..];
            let end = lit.find('"').unwrap();
            out.push((name.clone(), lit[..end].to_owned()));
        }
    }
    out
}

#[test]
fn m12_fold_usage_error_closed_list() {
    // Errata E105 (the exit-code spec's decision 2): usage (64) is a check of
    // the command line alone; E45's entries that read a card or an input
    // (member/address with no keys, a malformed `@i=`, `--against`, the
    // `--seat-check` values, T14's `--shape`, a secret given as a value, the
    // record flags read again) moved to 2 or 8. Each site is found by the first
    // string literal after it ("" for none in its file).
    let want: Vec<(&str, &str)> = vec![
        // FIX stdio contract D5 (§6j J2): a question asked after a
        // whole-text stdin reader read stdin.
        (
            "common.rs",
            "{a} and `{}`'s questions both read stdin, and stdin can be read once. Give {a} a file.",
        ),
        (
            "common.rs",
            "`--seeds-file` is given {} times, more than {SEEDS_FILE_COUNT_MAX}: put several seeds in one file, one per line",
        ),
        (
            "create.rs",
            "`--round @{}=` is given twice: give each seat's round once",
        ),
        (
            "create.rs",
            "`--round R` is given twice: give every seat's round once, or each seat's with `--round @j=R`",
        ),
        (
            "create.rs",
            "`--round R` sets every seat's round: give it alone, or each seat's with `--round @j=R`",
        ),
        (
            "create.rs",
            "{verb} needs a slot table: --slots FILE (one row per line, one operation per unit in `mr units` order) or --preset none|classic; there is no default (§5b)",
        ),
        (
            "create.rs",
            "`{aflag}` without `{dflag}`: an anchor anchors its kind's delta",
        ),
        ("create.rs", "create needs a template, or --scheme NAME"),
        (
            "create.rs",
            "the sibling question is mandatory: pass every existing mr1 or md1 card of yours on these origin paths with --sibling CARD, or attest there is none with --no-other-cards-on-these-paths",
        ),
        (
            "create.rs",
            "{verb} needs a --role per participant: NAME=creator|heir|cosigner|executor:SEEDS, NAME=creator, NAME=executor or NAME=helper",
        ),
        (
            "create.rs",
            "`--word1 @{}=` is given twice: give each seat's word once",
        ),
        ("create/chainrun.rs", "template"),
        ("create/chainrun.rs", "--replace"),
        ("create/chainrun.rs", "--replace"),
        ("create/chainrun.rs", "--replace"),
        (
            "create/chainrun.rs",
            "a room successor without `--shapes` was refused above",
        ),
        (
            "create/hotrun.rs",
            "`--first-hot-child {l}` needs `--hot-child {l}:WORDS` (WORDS: 12 or 24): it attests the history of the hot child's parent",
        ),
        (
            "create/rootrun.rs",
            "`--root-label-set-id` labels a root plate: give it with `--root -`",
        ),
        (
            "create/rootrun.rs",
            "a `--root` run takes `--seat-map` with every cold seat's letter (`hot` for the hot seat: `create` prints the letter the search took)",
        ),
        ("create/rootrun.rs", "--sibling"),
        ("create/rootrun.rs", "--sibling"),
        (
            "create/seedrun.rs",
            "`{flag}`: no --seeds given; a passphrase belongs to a seed given with --seeds",
        ),
        (
            "create/seedrun.rs",
            "`--passphrase`: no --seeds given; a passphrase belongs to a seed given with --seeds",
        ),
        (
            "create/seedrun.rs",
            "`--accept-12-word {n}`: no --seeds given",
        ),
        (
            "create/sibling.rs",
            "`--sibling-keys` binds to the `--sibling` or `--bundle-card` before it: give the card first",
        ),
        (
            "export.rs",
            "the heir file covers the whole run: give --heir-file without a --next target",
        ),
        ("export.rs", "--child names a given seed: it needs --seeds"),
        (
            "export.rs",
            "--next may be repeated only with one k, each value naming a target",
        ),
        ("keys.rs", "`@{seat}=` is given twice: bind each seat once"),
        ("lost_or_stolen.rs", "sibling <k>: "),
        ("lost_or_stolen.rs", ""),
        ("lost_or_stolen.rs", ""),
        (
            "member.rs",
            "`--for-spend` refuses `--as md1`: an md1 card carries no not-for-receiving mark (§6)",
        ),
        // Errata E-PRT-1: `member --next` widens a spend's import only.
        (
            "member.rs",
            "`--next` goes with `--for-spend`: it widens the range that the spend's import covers",
        ),
        // Fold I (spec §7 `mr root`): a flip count other than 237, read
        // from stdin ("usage, \"coins: give exactly 237 flips …\"").
        // Fold J, slice J1 (spec §7 `mr procedure`): an unknown page name,
        // `mr_codec::chain_text::unknown_procedure`, built outside the call.
        (
            "passphrase.rs",
            "`{flag}`: no --seeds given; a passphrase belongs to a seed given with --seeds",
        ),
        ("procedure.rs", ""),
        ("root.rs", "`--letters none` names no letter: give it alone"),
        ("seat.rs", "--seed-language {n}=…: no --seeds given"),
        ("seat.rs", "--accept-seed-language {n}: no --seeds given"),
        // FIX stdio contract D4 (§6j J2): two stdin readers where one reads
        // the whole text.
        (
            "stdin_once.rs",
            "{} and {} both read stdin, and stdin can be read once. {advice}",
        ),
        (
            "verify.rs",
            "`--seat-lines` reads no card: give it with `--seeds` alone",
        ),
        (
            "verify.rs",
            "`--seat-lines` checks seeds: give the kit's seeds with `--seeds`",
        ),
        (
            "verify.rs",
            "`--seat-lines` checks seeds: give the kit's seeds with `--seeds`",
        ),
    ];
    let got = usage_sites();
    let got: Vec<(&str, &str)> = got.iter().map(|(f, m)| (f.as_str(), m.as_str())).collect();
    assert_eq!(got, want, "a Failure::usage site outside the closed list");
    // Exit 64 (2 before errata E105) is reached only through
    // `Failure::usage` and the parser: the code itself is named nowhere else
    // (review M12 r2 n-r2-2; `main.rs` hands clap's errors to `lib.rs`).
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let named: Vec<String> = sources(&dir)
        .into_iter()
        .filter(|(_, t)| t.contains("exit_codes::USAGE") || t.contains("USAGE:"))
        .map(|(n, _)| n)
        .collect();
    assert_eq!(
        named,
        ["common.rs", "exit_codes.rs", "lib.rs"],
        "exit code 2 named outside the parser path"
    );
    // Nor passed as a bare literal 2 to an exit constructor (review M12 r3
    // n-r3-2): `code: 2`, `ExitCode::from(2)`, `exit(2)`, `Ok(2)`.
    let literal: Vec<String> = sources(&dir)
        .into_iter()
        .filter(|(_, t)| {
            let t: String = t.chars().filter(|c| !c.is_whitespace()).collect();
            ["code:2", "ExitCode::from(2", "exit(2", "Ok(2"]
                .iter()
                .any(|p| {
                    t.match_indices(p).any(|(at, m)| {
                        !t[at + m.len()..].starts_with(|c: char| c.is_ascii_digit() || c == '.')
                    })
                })
        })
        .map(|(n, _)| n)
        .collect();
    assert!(
        literal.is_empty(),
        "exit code 2 as a bare literal in {literal:?}"
    );

    // `export`'s refused arguments are not on the list: exit 1 (2 since
    // errata E105: an insufficient input).
    let fx = m12_common::r21_fx(false);
    let o = m12_common::export_tip(&fx, &[]);
    code(&o, 2);
    has(&o, "export needs the keys: --keys MK1_PLATES or --seeds -");
    let fx = Fx::new(m12_common::OH);
    let p = m12_common::plates(&fx);
    let o = m12_common::export(&fx, &["--keys", &p[0], &p[1]]);
    code(&o, 2);
    has(&o, "this card has an epoch axis: give the tip");
    // Listed ones stay 2 (member with no keys; a repeated binding).
    let fx = Fx::new(m12_common::OH);
    let mut a = args("member", &fx.strings(), &["--epoch", "0", "--slot", "0"]);
    a.extend(["--network".to_owned(), fx.network.to_string()]);
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 2);
    has(&o, "member needs the keys");
}
