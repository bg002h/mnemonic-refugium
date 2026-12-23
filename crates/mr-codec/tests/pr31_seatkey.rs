//! Spec PR 31 (owner rulings 2026-10-04): the library side of heir card
//! modes (spec §5c *Heir card modes*): `--heir-card`'s refusals in their
//! order, and the seat-key line as the kit notes print it and `verify
//! --seat-lines` reads it. Spec line numbers are of the spec at `384a9a1`.

use std::str::FromStr;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpub};
use mr_codec::Error;
use mr_codec::kits::{CardMode, heir_card_modes, parse_role};
use mr_codec::seatkey::{self, SeatKeyLine};

fn roles() -> Vec<mr_codec::kits::RoleDecl> {
    [
        "alice=creator:A,B",
        "bob=heir:C",
        "dave=heir:D",
        "carol=helper",
    ]
    .iter()
    .map(|r| parse_role(r).unwrap())
    .collect()
}

fn modes(vals: &[&str]) -> Result<std::collections::BTreeMap<String, CardMode>, Error> {
    let v: Vec<String> = vals.iter().map(|s| (*s).to_owned()).collect();
    heir_card_modes(&v, &roles())
}

/// Spec §5c (L6860-L6867): the values parse to modes, an heir no value
/// names is left to the default (sealed), and the five refusals come in
/// the spec's order, each check over every value before the next.
#[test]
fn pr31_kits_heir_card_modes_order() {
    let m = modes(&["bob=executor:carol", "dave=open"]).unwrap();
    assert_eq!(m["bob"], CardMode::Executor("carol".into()));
    assert_eq!(m["dave"], CardMode::Open);
    assert_eq!(modes(&["bob=sealed"]).unwrap()["bob"], CardMode::Sealed);
    assert!(modes(&[]).unwrap().is_empty());
    let why = |vals: &[&str]| modes(vals).unwrap_err().to_string();
    assert_eq!(why(&["bob"]), "`--heir-card` value 1: not <name>=<mode>");
    assert_eq!(
        why(&["bob=x", "dave"]),
        "`--heir-card` value 2: not <name>=<mode>"
    );
    assert_eq!(
        why(&["eve=open", "bob=x"]),
        "`--heir-card` value 2: unknown mode (sealed, executor:<helper> or open)"
    );
    assert_eq!(
        why(&["bob=executor:alice", "carol=open"]),
        "`--heir-card` value 2: names no heir role (heir roles: bob, dave)"
    );
    assert_eq!(
        why(&["bob=open", "bob=executor:alice"]),
        "`--heir-card` value 2: the executor names no helper role and no executor role without letters (helper roles and executor roles without letters: carol)"
    );
    assert_eq!(
        why(&["bob=open", "dave=open", "bob=sealed"]),
        "`--heir-card` value 3: bob already has a card mode"
    );
    // The bare `executor` and an empty helper.
    assert_eq!(
        why(&["bob=executor"]),
        "`--heir-card` value 1: unknown mode (sealed, executor:<helper> or open)"
    );
    assert_eq!(
        why(&["bob=executor:"]),
        "`--heir-card` value 1: the executor names no helper role and no executor role without letters (helper roles and executor roles without letters: carol)"
    );
}

const XPUB: &str = "tpubDDJ4MyVvHCQtsG4w3ZrFa1i625svWBSuweq4ti2njuHExRe76au3XZjfjWrU4r6NSLhCa86oWbN6FcxvLCryaxJREKk5oKGCRt69kRxpgQK";

/// Spec §5c (L6837-L6847): the line as printed, with and without its
/// fingerprint, the hot seat's form, and a seat in the typed numbering,
/// read back; text around the lines is ignored (§7 `verify`
/// L11889-L11892), and a line that begins "seat key:" but does not read
/// as one is named by its number.
#[test]
fn pr31_seatkey_line_round_trip() {
    let xpub = Xpub::from_str(XPUB).unwrap();
    let fp = Fingerprint::from_str("6d4a0b8f").unwrap();
    let a = seatkey::line_text(2, "letter C", "m/270028'/1'/2'", &xpub, Some(fp));
    assert_eq!(
        a,
        format!(
            "seat key: seat @2 (letter C): origin path m/270028'/1'/2', xpub {XPUB}, fingerprint 6d4a0b8f"
        )
    );
    let b = seatkey::line_text(
        1,
        "hot child 24/3 of seed A, letter K",
        "m/270028'/1'/1'",
        &xpub,
        None,
    );
    let typed = "seat key: seat @0 (typed @1, letter B): origin path m/270028'/1'/0', xpub "
        .to_owned()
        + XPUB;
    let text = format!("kit notes\n    {a}\r\nnetwork: testnet\n{b}\n{typed}\n");
    let got = seatkey::parse(&text.replace("\r\n", "\n")).unwrap();
    assert_eq!(
        got,
        vec![
            SeatKeyLine {
                line: 2,
                seat: 2,
                letter: 2,
                hot: false,
                path: DerivationPath::from_str("m/270028'/1'/2'").unwrap(),
                xpub,
                fingerprint: Some(fp),
            },
            SeatKeyLine {
                line: 4,
                seat: 1,
                letter: 10,
                hot: true,
                path: DerivationPath::from_str("m/270028'/1'/1'").unwrap(),
                xpub,
                fingerprint: None,
            },
            SeatKeyLine {
                line: 5,
                seat: 0,
                letter: 1,
                hot: false,
                path: DerivationPath::from_str("m/270028'/1'/0'").unwrap(),
                xpub,
                fingerprint: None,
            },
        ]
    );
    assert!(matches!(
        seatkey::parse("set id 01\nnetwork: testnet"),
        Err(Error::SeatLinesNone)
    ));
    for bad in [
        "seat key: seat @2 (letter Q): origin path m/1', xpub x",
        "seat key: seat @2 (letter C): origin path m/270028'/1'/2'",
        &format!(
            "seat key: seat @2 (letter C): origin path m/270028'/1'/2', xpub {XPUB}, fingerprint 6d4a"
        ),
        &format!("seat key: seat @2 (C): origin path m/270028'/1'/2', xpub {XPUB}"),
    ] {
        assert!(
            matches!(
                seatkey::parse(&format!("x\n{bad}")),
                Err(Error::SeatLineMalformed { line: 2, .. })
            ),
            "{bad}"
        );
    }
}

/// Whole-diff review N-1: a line's seat number is tied to its origin path
/// (the convention's last index mod 32) and the hot line's words to their
/// printed form, so a line edited from `@2` to `@0` is refused, naming its
/// number; a path off the convention is left to the xpub check.
#[test]
fn pr31_seatkey_line_seat_follows_path() {
    let line = |seat: u8, who: &str, path: &str| {
        format!("seat key: seat @{seat} ({who}): origin path {path}, xpub {XPUB}")
    };
    let ok = |t: String| seatkey::parse(&t).is_ok();
    assert!(ok(line(2, "letter C", "m/270028'/1'/2'")));
    assert!(ok(line(2, "letter C", "m/270028'/1'/34'")));
    assert!(ok(line(2, "letter C", "m/48'/1'/7'")));
    for bad in [
        line(0, "letter C", "m/270028'/1'/2'"),
        line(3, "letter C", "m/270028'/1'/34'"),
        line(2, "hot child 12/x of seed A, letter C", "m/270028'/1'/2'"),
        line(2, "hot child 12/0 of seed Z, letter C", "m/270028'/1'/2'"),
        line(2, "hot child twelve", "m/270028'/1'/2'"),
    ] {
        assert!(
            matches!(
                seatkey::parse(&format!("x\n{bad}")),
                Err(Error::SeatLineMalformed { line: 2, .. })
            ),
            "{bad}"
        );
    }
    assert!(ok(line(
        2,
        "hot child 12/0 of seed A, letter C",
        "m/270028'/1'/2'"
    )));
}
