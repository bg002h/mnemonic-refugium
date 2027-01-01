//! The advice for a hot child must cover every live card regardless of which
//! card is named first.

use std::process::Command;

const BASE: &str = include_str!("fixtures/loss_order/hot.card");
const SHORT: &str = include_str!("fixtures/loss_order/hot-short.card");
const OTHER: &str = include_str!("fixtures/loss_order/hot-addendum.card");
const SUCCESSOR: &str = include_str!("fixtures/loss_order/hot-successor.card");

fn invoke(first: &str, second: &str, item: &[&str], held: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["lost-or-stolen", "--network", "testnet", first.trim()])
        .args(item)
        .args([
            "--card",
            second.trim(),
            "--held",
            held,
            "--height",
            "1000000",
            "--time",
            "1900000000",
        ])
        .output()
        .expect("run mr")
}

fn run(first: &str, second: &str, item: &[&str], held: &str) -> String {
    let output = invoke(first, second, item, held);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf8")
}

#[test]
fn hot_advice_on_a_live_chain_covers_the_same_shapes_in_each_order() {
    for cards in [
        [BASE, SHORT, OTHER],
        [SHORT, BASE, OTHER],
        [OTHER, BASE, SHORT],
    ] {
        // The third card is another live addendum of the same set.
        let output = Command::new(env!("CARGO_BIN_EXE_mr"))
            .args([
                "lost-or-stolen",
                "--network",
                "testnet",
                cards[0].trim(),
                "hot",
            ])
            .args(["--card", cards[1].trim(), "--card", cards[2].trim()])
            .args([
                "--held",
                "none",
                "--height",
                "1000000",
                "--time",
                "1900000000",
            ])
            .output()
            .expect("run mr");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let all = String::from_utf8(output.stdout).expect("utf8");
        assert!(all.contains("shape 1 of card f5b4b4fb96333161"), "{all}");
        assert!(
            all.lines().any(|line| line.starts_with("sweep order:")
                && line.contains("shape 1 of card f5b4b4fb96333161")),
            "{all}"
        );
        assert!(
            !all.contains("no seat of the live chain uses the hot device"),
            "{all}"
        );
    }
    // Each base card's positional `hot` names its own child. A successor
    // deliberately names a different child from its predecessor.
    let successor = run(SUCCESSOR, BASE, &["hot"], "none");
    assert!(
        successor.contains("the hot wallet that is child 24/1 of seed B"),
        "{successor}"
    );
    let predecessor = run(BASE, SUCCESSOR, &["hot"], "none");
    assert!(
        predecessor.contains("the hot wallet that is child 24/0 of seed B"),
        "{predecessor}"
    );
}

#[test]
fn hot_child_advice_covers_the_live_base_in_both_orders() {
    for held in ["none", "@0,@1"] {
        for (item, at_risk) in [
            (&["hot"][..], true),
            (&["--destroyed", "hot"][..], false),
            (&["hot", "ms1@0"][..], true),
        ] {
            for (first, second) in [(BASE, SHORT), (SHORT, BASE)] {
                let text = run(first, second, item, held);
                let sweep = text.lines().find(|line| line.starts_with("sweep order:"));
                assert_eq!(
                    sweep.is_some_and(|line| line.contains("shape 1 of card f5b4b4fb96333161")),
                    at_risk,
                    "{item:?}, {held}: {text}"
                );
                if item == ["hot"] {
                    assert!(
                        !text.contains("no seat of the live chain uses the hot device"),
                        "{text}"
                    );
                    assert!(text.contains("successor"), "{text}");
                }
            }
        }
    }
}

#[test]
fn held_seat_must_exist_on_the_positional_card() {
    let rejected = invoke(SHORT, BASE, &["hot"], "@2");
    assert_eq!(rejected.status.code(), Some(2));
    assert!(rejected.stdout.is_empty());
    assert_eq!(
        String::from_utf8(rejected.stderr).unwrap().trim(),
        "mr: `@2`: card 1113b11c66bfb1be has no seat @2; its seats are @0 and @1"
    );
    let accepted = run(BASE, SHORT, &["hot"], "@2");
    assert!(accepted.lines().any(|line| line == "you hold seats @2"));
    assert!(accepted.contains("by its J path"));
}

#[test]
fn predecessor_warning_distinguishes_the_live_device() {
    for item in [&["hot"][..], &["--destroyed", "hot"][..]] {
        let result = invoke(BASE, SUCCESSOR, item, "none");
        assert!(result.status.success());
        let warning = String::from_utf8(result.stderr).unwrap();
        let line = warning
            .lines()
            .find(|line| line.contains("card f5b4b4fb96333161 is retired"))
            .expect("retirement warning");
        assert!(line.contains("names its hot child B/24/0"));
        assert!(line.contains("live chain's hot child is now B/24/1"));
        assert!(line.contains("run this again with the live card 8cc49fbc9df2ae16"));
    }
}

/// A base card whose hot child's parent seed, E, fills no seat, and an
/// addendum that ends before the hot seat.
const PARENT: &str = include_str!("fixtures/loss_order/parent.card");
const PARENT_SHORT: &str = include_str!("fixtures/loss_order/parent-short.card");

#[test]
fn a_stolen_hot_parent_that_fills_no_seat_is_replaced_in_both_orders() {
    for items in [
        &["@E"][..],
        &["ms1@E"][..],
        &["signer@E"][..],
        &["hot", "@E"][..],
        &["ms1@E", "--destroyed", "signer@E"][..],
    ] {
        for (first, second) in [(PARENT, PARENT_SHORT), (PARENT_SHORT, PARENT)] {
            let text = run(first, second, items, "none");
            assert!(
                text.contains("--replace @2 --hot-child A:24 --first-hot-child A"),
                "{items:?}: {text}"
            );
            assert!(!text.contains("--hot-child E:24"), "{items:?}: {text}");
            assert!(
                !text.contains("the successor takes the next hot child of E"),
                "{items:?}: {text}"
            );
            assert!(!text.contains("from E's same child"), "{items:?}: {text}");
        }
    }
}

#[test]
fn a_destroyed_hot_parent_that_fills_no_seat_is_gone_in_both_orders() {
    let parent = ["--destroyed", "ms1@E", "--destroyed", "signer@E"];
    let all = [&parent[..], &["--destroyed", "hot"][..]].concat();
    for (first, second) in [(PARENT, PARENT_SHORT), (PARENT_SHORT, PARENT)] {
        let text = run(first, second, &all, "none");
        assert!(
            text.contains(
                "shape 1 of card 976b04bf198e7f6d: still spendable now by B (its B path)"
            ),
            "{text}"
        );
        assert!(
            text.contains("then make a successor replacing seats @2"),
            "{text}"
        );
        assert!(!text.contains("every shape spends as before"), "{text}");
        assert!(!text.contains("from E's same child"), "{text}");
        for items in [&parent[..], &all[..]] {
            let text = run(first, second, items, "none");
            assert!(
                text.contains("--replace @2 --hot-child A:24 --first-hot-child A"),
                "{items:?}: {text}"
            );
        }
    }
}

#[test]
fn the_hot_line_names_the_same_remedy_in_both_orders() {
    // The parent B fills seat @0 and is stolen too.
    for (first, second) in [(BASE, SHORT), (SHORT, BASE)] {
        let text = run(first, second, &["hot", "ms1@0"], "none");
        assert!(
            text.contains("from the successor's new hot child (below), never B's same child"),
            "{text}"
        );
    }
}
