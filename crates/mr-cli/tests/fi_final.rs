//! Fold I, the final whole-diff review's fold (lens A, WA-C1 and WA-I1;
//! `design/agent-reports/whole-diff-mr-fold-I-final-A.md`): the heir
//! guardrails run over every shape of a K >= 2 card (spec §6 *Per shape*),
//! and the role table and the kit notes' first-receivable line name each
//! shape's own facts (spec §3 *Shapes*).

use std::process::Output;

use mr_codec::Network;

use crate::m11_common::{code, err, out};
use crate::m13a_common::run_with_stdin;
use crate::root_fixtures::{self, J1_TEMPLATE, J4_SHAPE_1, Journey};

const DEV: &str = "Alice's phone\n";

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// A `--shapes` file of `templates`, each block with `slots none`.
fn shapes_text(templates: &[&str]) -> String {
    templates
        .iter()
        .map(|t| format!("template {t}\nslots none"))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n"
}

/// Runs `j` on mainnet, with `--root -` when `root`, the keys from the
/// roots' children.
fn run(mut j: Journey, root: bool, extra: &[&str]) -> Output {
    j.keys_from_children(Network::Main, "");
    j.extra_args.extend(s(extra));
    let stdin = if root {
        format!("{}{DEV}", j.stdin(&[""]))
    } else {
        DEV.to_owned()
    };
    run_with_stdin(&j.create_args("main", root), &stdin)
}

/// J1's cast with the two-shape card of `templates` (heir Bob holds D, @1).
fn two_shapes(templates: [&str; 2]) -> Journey {
    Journey {
        template: templates[0].into(),
        shapes_file: Some(shapes_text(&templates)),
        ..root_fixtures::j1()
    }
}

/// An old-style template whose heir branch waits 52,560 blocks.
const OLD: &str = J1_TEMPLATE;
/// The heir's key spends at once.
const PK: &str = "wsh(or_d(pk(@0),pk(@1)))";
/// Heir-safe: the heir waits 26,280 blocks.
const OLD_2: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(26280))))";

// ---- WA-C1 -------------------------------------------------------------------

#[test]
fn fi_final_heir_spend_today_refused_in_any_shape() {
    // Spec §6 L19209: "Every guardrail below runs per shape, against that
    // shape's own slot 0"; §5c: "the heir never holds a path that spends
    // today". Heir Bob holds D (@1): shape 1's `pk(@1)` branch spends at
    // once, as shape 0's does in the one-shape card; the K = 1 refusal's
    // text, in either order, with and without `--root`.
    let want = "heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@1): the heir never holds a path that spends today";
    for root in [false, true] {
        for templates in [[OLD, PK], [PK, OLD]] {
            let o = run(two_shapes(templates), root, &[]);
            code(&o, 2);
            assert!(
                err(&o).contains(want),
                "{templates:?} root {root}:\n{}",
                err(&o)
            );
            assert!(!out(&o).contains("card digest:"), "{}", out(&o));
        }
        // The control: a second shape whose heir branch waits is issued.
        let o = run(two_shapes([OLD, OLD_2]), root, &[]);
        code(&o, 0);
    }
    // A later shape's own `@j` are not the card's: shape 1 here uses card
    // seats @1 (D, the heir's) and @2, written `@0`, `@1` in the shape; the
    // refusal names the card seat, `(@1)`.
    let j = Journey {
        template: OLD.into(),
        shapes_file: Some(shapes_text(&[OLD, "wsh(or_d(pk(@1),pk(@2)))"])),
        seat_map: "B,D,C".into(),
        roles: s(&["alice=creator:B,C,D", "bob=heir:D"]),
        ..root_fixtures::j1()
    };
    let o = run(j, false, &[]);
    code(&o, 2);
    assert!(err(&o).contains(want), "{}", err(&o));
}

#[test]
fn fi_final_heir_holds_hot_path_any_shape() {
    // Spec §6 L19308–19309 names "§5c's heir spend-today test and its `hot`
    // rerun" among the per-shape guardrails. J4's hot seat @2 sits in one
    // shape only; Bob lists `hot`, so his kit spends deposits through the
    // hot child at that shape's slot 0 and the rerun must fire whichever
    // shape holds it, with and without `--root`.
    let want = "heir bob's kit would spend deposits at slot 0 today through the hot child: rerun with `--heir-holds-hot-path` to hand it the hot path, or drop `hot`";
    let hot = |templates: [&str; 2], root: bool, extra: &[&str]| {
        let j = Journey {
            template: templates[0].into(),
            shapes_file: Some(shapes_text(&templates)),
            roles: s(&["alice=creator:B,D", "bob=heir:D,hot"]),
            ..root_fixtures::j4()
        };
        let mut j = j;
        j.keys_from_children(Network::Main, "");
        let mut a = j.create_args("main", root);
        a.extend(s(extra));
        if !root {
            // The hot seat's letter from the seeds, as `fi4_shapes` does.
            let at = a.iter().position(|x| x == "--seat-map").expect("seat map");
            a.drain(at..at + 2);
            let b = root_fixtures::child_seed(&root_fixtures::FX1, 'B', Network::Main, "", "");
            let d = root_fixtures::child_seed(&root_fixtures::FX1, 'D', Network::Main, "", "");
            a.push("--seeds".into());
            a.push(format!("{},{}", &*b.words_text(), &*d.words_text()));
        }
        let stdin = if root {
            format!("{}{DEV}", j.stdin(&[""]))
        } else {
            DEV.to_owned()
        };
        run_with_stdin(&a, &stdin)
    };
    for root in [false, true] {
        for templates in [[OLD, J4_SHAPE_1], [J4_SHAPE_1, OLD]] {
            let o = hot(templates, root, &[]);
            code(&o, 8);
            assert!(
                err(&o).contains(want),
                "{templates:?} root {root}:\n{}",
                err(&o)
            );
            assert!(!out(&o).contains("card digest:"), "{}", out(&o));
            // The flag admits it, in either order.
            code(&hot(templates, root, &["--heir-holds-hot-path"]), 0);
        }
    }
}

#[test]
fn fi_final_heir_holds_every_seat_of_one_shape_refused() {
    // Spec §5c L14457-14458: "an heir whose kit would hold every seat is
    // refused ("the heir never holds every seed", Q26)"; owner ruling
    // 2026-10-08 13:48 UTC, "Per shape": the rule runs on each shape, as
    // §6 L19209 has every guardrail do. Shape 1 uses card seat @2 (C)
    // alone, and Bob holds C: the K = 1 refusal's text, exit 1, no card,
    // with and without `--root`.
    let want = "heir bob's kit would hold every seat: the heir never holds every seed";
    let only_c = "wsh(and_v(v:pk(@2),older(52560)))";
    let j = || Journey {
        template: OLD.into(),
        shapes_file: Some(shapes_text(&[OLD, only_c])),
        seat_map: "B,D,C".into(),
        roles: s(&["alice=creator:B,D,C", "bob=heir:C"]),
        ..root_fixtures::j1()
    };
    for root in [false, true] {
        let o = run(j(), root, &[]);
        code(&o, 2);
        assert!(err(&o).contains(want), "root {root}:\n{}", err(&o));
        assert!(!out(&o).contains("card digest:"), "{}", out(&o));
    }
    // The control: Bob holds D, which is not every seat of either shape.
    let mut c = j();
    c.roles = s(&["alice=creator:B,D,C", "bob=heir:D"]);
    code(&run(c, false, &[]), 0);
    // K = 1 guard: a one-shape card whose heir holds every seat keeps the
    // same refusal and text.
    let one = Journey {
        roles: s(&["alice=creator:B,D", "bob=heir:B,D"]),
        ..root_fixtures::j1()
    };
    for root in [false, true] {
        let o = run(one.clone(), root, &[]);
        code(&o, 2);
        assert!(err(&o).contains(want), "K=1 root {root}:\n{}", err(&o));
    }
}

// ---- WA-I1 -------------------------------------------------------------------

/// J3 (FX2, three shapes) on mainnet, with `--root -` when `root`.
fn j3_run(root: bool) -> Output {
    let o = run(root_fixtures::j3(), root, &[]);
    code(&o, 0);
    o
}

/// The role table's line of seat `@i`.
fn role_line(o: &Output, i: usize) -> String {
    out(o)
        .lines()
        .find(|l| l.starts_with(&format!("  @{i} (typed @{i}): letter ")))
        .unwrap_or_else(|| panic!("no role-table line for @{i} in:\n{}", out(o)))
        .to_owned()
}

#[test]
fn fi_final_role_table_later_shape_seats_on_a_path() {
    // Spec §3 *Shapes* L10024: each shape is a complete wallet set; the role
    // table names each spending path a key appears in (§4). On a K >= 2
    // card an entry is named by its shape (plan D9 (b): `shape k: `), and a
    // seat that only a later shape uses is not "on no spending path".
    for root in [false, true] {
        let o = j3_run(root);
        // @4 and @5 (letters F, H): shape 1's 3-of-5 and shape 2's 2-of-2,
        // which every key signs ("with @5": §4's "a path every key of
        // which signs keeps 'alone' or 'with @1 + @2'").
        for (i, other) in [(4, 5), (5, 4)] {
            let l = role_line(&o, i);
            assert!(!l.contains("on no spending path"), "{l}");
            assert!(l.contains("shape 1: 3 of @0, @1, @2, @4, @5"), "{l}");
            assert!(l.contains(&format!("shape 2: with @{other}")), "{l}");
        }
        // @6 (letter G, Carol's heir seat): shape 1's `pkh(@6)` only.
        let l = role_line(&o, 6);
        assert!(!l.contains("on no spending path"), "{l}");
        assert!(l.contains("shape 1: alone after `older(52560)`"), "{l}");
        assert!(!l.contains("shape 0:") && !l.contains("shape 2:"), "{l}");
        // @0 sits in shape 0's 2-of-3 and shape 1's 3-of-5.
        let l = role_line(&o, 0);
        assert!(l.contains("shape 0: 2 of @0, @1, @2"), "{l}");
        assert!(l.contains("shape 1: 3 of @0, @1, @2, @4, @5"), "{l}");
        // No seat of the card is on no spending path.
        for i in 0..7 {
            assert!(!role_line(&o, i).contains("on no spending path"));
        }
    }
    // A one-shape card's entries carry no shape name.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    code(&o, 0);
    let l = role_line(&o, 1);
    assert!(
        l.contains("alone after `older(52560)`") && !l.contains("shape"),
        "{l}"
    );
}

#[test]
fn fi_final_first_receivable_line_per_shape() {
    // Spec §3 *Shapes* L10040: "Every `member`, `address` or `current` line
    // `create` or a kit sheet prints on a K ≥ 2 card carries its `--shape
    // k`". Each kit's "the first receivable at this run's tip" line is one
    // per shape, `shape k: `, in card seats with shape k's own timing, so
    // Carol (heir G, @6, only in shape 1) reads her own path.
    let o = j3_run(false);
    let text = out(&o);
    let kit_lines: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("the first receivable at this run's tip"))
        .collect();
    assert!(!kit_lines.is_empty(), "{text}");
    assert!(
        kit_lines
            .iter()
            .all(|l| l.trim_start().starts_with("shape ")),
        "every first-receivable line names its shape: {kit_lines:#?}"
    );
    let carol: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("kit carol"))
        .filter(|l| l.contains("the first receivable at this run's tip"))
        .take(3)
        .map(str::trim_start)
        .collect();
    let want = [
        "shape 0: member (0, 0), the first receivable at this run's tip: 2 of @0, @1, @2 any time; @3 each UTXO's confirmation + 52,560 blocks (328 to 402 days)",
        "shape 1: member (0, 0), the first receivable at this run's tip: 3 of @0, @1, @2, @4, @5 any time; @6 each UTXO's confirmation + 52,560 blocks (328 to 402 days)",
        "shape 2: member (0, 0), the first receivable at this run's tip: @4, @5 any time; @3 each UTXO's confirmation + 52,560 blocks (328 to 402 days)",
    ];
    assert_eq!(carol, want, "{text}");
}

#[test]
fn fi_final_checklist_migrate_on_spend_any_shape() {
    // Spec §7 `create` "The closing checklist" / §7a "Migrate on spend": an
    // epoch-less card has no older epoch to spend from (errata E53 nit); a
    // card whose shape 1 has an epoch axis does, though shape 0 has none.
    let want = "migrate on spend: when you spend from an older epoch anyway";
    let card = |second: &str| Journey {
        template: OLD.into(),
        shapes_file: Some(format!(
            "template {OLD}\nslots none\n\n{second}\nslots none\n"
        )),
        ..root_fixtures::j1()
    };
    let with_axis = format!(
        "template {}\ndelta-blocks 52560",
        root_fixtures::OH_TEMPLATE
    );
    let o = run(card(&with_axis), false, &[]);
    code(&o, 0);
    assert!(out(&o).contains(want), "{}", out(&o));
    // No axis in either shape: no line.
    let o = run(card(&format!("template {OLD_2}")), false, &[]);
    code(&o, 0);
    assert!(!out(&o).contains(want), "{}", out(&o));
}

#[test]
fn fi_final_kit_notes_per_shape_consents_and_hot_note() {
    // Spec §6 *Per shape* / §7 `create` kit notes: the hand-out consents are
    // one line per row of every shape (`shape <k>: `, plan D9 (b)); the hot
    // child's note names the shape that holds the hot seat (J4: shape 1).
    let o = j3_run(false);
    for l in [
        "shape 0: slot 0: a hand-out needs no consent",
        "shape 1: slot 0: a hand-out needs no consent",
        "shape 2: slot 0: a hand-out needs no consent",
    ] {
        assert!(out(&o).lines().any(|x| x.trim_start() == l), "{l}");
    }
    // A one-shape card's line is bare.
    let mut j = root_fixtures::j1();
    j.keys_from_children(Network::Main, "");
    let o = run_with_stdin(&j.create_args("main", false), "");
    code(&o, 0);
    assert!(
        out(&o)
            .lines()
            .any(|x| x.trim_start() == "slot 0: a hand-out needs no consent")
    );
    // J4 with Bob listing `hot` (admitted by the flag): the hot seat @2 is
    // in shape 1 only.
    let mut j = root_fixtures::j4();
    j.roles = s(&["alice=creator:B,D", "bob=heir:D,hot"]);
    let o = run(j, true, &["--heir-holds-hot-path"]);
    code(&o, 0);
    assert!(
        out(&o).contains(
            "this kit's hot child spends the hot path in shape 1, at slot 0, every deposit there, and the cheap hot wallet today"
        ),
        "{}",
        out(&o)
    );
    assert!(!out(&o).contains("this kit's hot child spends the cheap hot wallet today"));
}
