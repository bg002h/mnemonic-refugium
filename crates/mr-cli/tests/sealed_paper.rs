//! What a kit's paper says of a later day, followed with that paper alone:
//! the network and the plates of a re-mint, the check of a card made without
//! the hot child, the restore note of a kept seed, and words a reader of the
//! paper knows.

use crate::fj1_common as f;
use crate::m11_common::*;

/// The re-mint line of kit `name`.
fn note(m: &f::Made, name: &str) -> String {
    m.kit(name)
        .into_iter()
        .find(|l| l.contains("to re-mint this card if it is lost"))
        .unwrap_or_else(|| panic!("no re-mint line for {name}:\n{}", m.stdout))
}

/// An addendum's sheet names the network, and the run it describes makes the
/// same card with the first card's plates, whether the addendum has a new
/// seat or not. Where the cards declare the fingerprints of their seats, it
/// needs no flag for these plates, and the sheet names none (E175); where they
/// declare none, the sheet names the flag, and the run asks for it only when
/// no plate names the addendum's wallet.
#[test]
fn sealed_paper_addendum_sheet_takes_the_first_cards_plates() {
    const FLAG: &str = "--accept-tie-mismatch";
    for declared in [true, false] {
        let base = if declared { f::n() } else { f::np() };
        let mut no_new_seat = f::s(&[
            "--addendum-to",
            &base.value(),
            "--no-other-addenda",
            "--shapes",
            &f::shapes(&["wsh(multi(2,@0,@2))"]),
            "--keys",
        ]);
        no_new_seat.extend([f::key('B', 0, 0), f::key('F', 2, 0)]);
        no_new_seat.extend(f::roles(&f::N_ROLES));
        for (args, second, new_seat) in [(f::a_args(&base, &[]), 3, true), (no_new_seat, 2, false)]
        {
            let m = f::create(&args);
            for name in ["alice", "bob", "carol"] {
                let l = note(&m, name);
                assert!(l.contains("`--network testnet`, "), "{name}: {l}");
                assert_eq!(
                    l.contains(&format!(
                        "`{FLAG}` (only if the run refuses the mk1 plates minted for a card before this one)"
                    )),
                    !declared,
                    "{name}: {l}"
                );
                assert_eq!(l.contains(FLAG), !declared, "{name}: {l}");
                assert!(!l.contains("--accept-stub"), "{name}: {l}");
            }
            // Each seat by the plate minted for the first card that uses it.
            let plate = if new_seat {
                m.plate(second)
            } else {
                base.plate(second)
            };
            let at = args.iter().position(|x| x == "--keys").expect("--keys");
            let mut again = args.clone();
            again[at + 1] = format!("@0={}", base.plate(0));
            again[at + 2] = format!("@{second}={plate}");
            let o = f::create_output(&again);
            let refused = !declared && !new_seat;
            code(&o, i32::from(refused));
            assert_eq!(err(&o).contains(FLAG), refused, "{}", err(&o));
            again.push(FLAG.to_owned());
            assert_eq!(f::create(&again).strings, m.strings);
        }
    }
}

/// A first card's sheet names the network off mainnet and no tie flag.
#[test]
fn sealed_paper_first_sheet_names_the_network() {
    let l = note(&f::n(), "alice");
    assert!(l.contains("`--network testnet`, "), "{l}");
    assert!(!l.contains("--accept-tie-mismatch"), "{l}");
}

/// A later card's kit that holds kept seeds alone still says how a plate goes
/// onto a signer.
#[test]
fn sealed_paper_kept_seed_kit_has_the_restore_note() {
    let base = f::n();
    let m = f::a(&base);
    for name in ["bob", "carol"] {
        for made in [&base, &m] {
            let n = made
                .notes(name)
                .iter()
                .filter(|l| l.starts_with("to put a seed on a signer, enter its words"))
                .count();
            assert_eq!(n, 1, "{name}:\n{}", made.stdout);
        }
    }
}

/// The record item of the closing list names the run's own digest, so it says
/// when a re-mint may be recorded.
#[test]
fn sealed_paper_record_item_waits_for_the_kits_digest() {
    let base = f::n();
    for m in [&base, &f::a(&base)] {
        let l = m
            .lines()
            .into_iter()
            .find(|l| l.contains("record the set id "))
            .expect("the record item");
        assert!(
            l.ends_with(
                "; in a re-mint, only once the card check above passed with your kit's digest"
            ),
            "{l}"
        );
    }
}

/// The project's own labels stand in no kit note and in no help page.
#[test]
fn sealed_paper_and_help_hold_no_project_label() {
    let label = |t: &str| {
        t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .find(|w| {
                let digits = |p: &str| {
                    w.strip_prefix(p).is_some_and(|r| {
                        !r.is_empty()
                            && r.chars().next().is_some_and(|c| c.is_ascii_digit())
                            && r.len() <= 3
                    })
                };
                digits("T") || digits("SI-") || digits("AT") || w.starts_with("ST-")
            })
            .map(str::to_owned)
    };
    assert_eq!(label("until T8 has passed").as_deref(), Some("T8"));
    let base = f::n();
    for m in [&base, &f::a(&base)] {
        for name in ["alice", "bob", "carol"] {
            for l in m.notes(name) {
                assert_eq!(label(&l), None, "{l}");
                assert!(!l.contains('\u{a7}'), "{l}");
            }
        }
    }
    let top = mr(&f::s(&["--help"]));
    code(&top, 0);
    let t = out(&top);
    assert!(
        t.contains("A \u{a7} number in a message is a section of the format specification"),
        "{t}"
    );
    let verbs: Vec<String> = t
        .lines()
        .skip_while(|l| *l != "Commands:")
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .filter(|l| !l.starts_with("   "))
        .filter_map(|l| l.split_whitespace().next().map(str::to_owned))
        .collect();
    assert!(verbs.len() > 10, "{verbs:?}");
    for v in verbs {
        let o = mr(&f::s(&[&v, "--help"]));
        let t = out(&o);
        assert_eq!(label(&t), None, "{v}:\n{t}");
    }
}
