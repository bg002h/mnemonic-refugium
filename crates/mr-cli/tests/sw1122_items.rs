//! FIX sweep-1122 (errata E93, E94, E95): the rows of TRACE section "FIX
//! sweep-1122 (errata E93, E94, E95)". `fj3_at66_runs_as_printed` is in
//! `fj3_pages.rs`. Fixtures are TRACE's (`p13s_at4_passphrase_unchecked_runs`
//! for item 1, `fj1_common::hs` and NS below for item 2).

use crate::b3_items::{clause_verify, co_pair};
use crate::fj1_common::*;
use crate::p13s_items::{s2_rb, s2_rb_typo};

/// [`crate::fj1_common::add_seats_args`] with `--hot-cold-seed`: the base
/// cards here give @0 a path alone, and the addendum puts it in a quorum.
fn add_seats_args(
    base: &Made,
    cards: &[&Made],
    keep: (char, u8),
    seats: &[(char, u8)],
    rs: &[&str],
) -> Vec<String> {
    let mut v = crate::fj1_common::add_seats_args(base, cards, keep, seats, rs);
    v.push("--hot-cold-seed".to_owned());
    v
}

// ---- item 1: verify's only-filled line names the kept record -------------

const SINGULAR: &str = "or on its device record's line (where this card declares no master fingerprint for that seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); for a sealed or executor-mode heir's seat";
const PLURAL: &str = "or on their device records' lines (where this card declares no master fingerprint for a seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); for a sealed or executor-mode heir's seat";

fn last_line(o: &std::process::Output) -> String {
    out(o).lines().last().unwrap_or_default().to_owned()
}

#[test]
fn sw1122_verify_only_filled_kept_record_text() {
    let (_, cona) = co_pair(true);
    let line = at5_line(&cona, 0, 2);
    // Singular: seat @0 only filled (RB′), seat @2 tied by its record.
    let o = clause_verify(
        &line,
        &[words('C', 1), words('F', 2)],
        &[
            format!("@0={}", s2_rb_typo()),
            format!("@2={}", rec('F', 2, 0)),
        ],
    );
    exit(&o, 0);
    holds(
        &out(&o),
        "record 1 → seat @0, sc:61f4-7211-c89b-4cd5-c75f-3c3e-e110-ba4d",
    );
    let last = last_line(&o);
    assert!(
        last.starts_with("verify: passed, but seat @0 is only filled:"),
        "{last}"
    );
    assert_eq!(last.matches(SINGULAR).count(), 1, "{last}");
    // Plural: seed C only.
    let o = clause_verify(
        &line,
        &[words('C', 1)],
        &[
            format!("@0={}", s2_rb_typo()),
            format!("@2={}", rec('F', 2, 0)),
        ],
    );
    exit(&o, 0);
    let last = last_line(&o);
    assert!(
        last.starts_with("verify: passed, but seats @0, @2 are only filled:"),
        "{last}"
    );
    assert_eq!(last.matches(PLURAL).count(), 1, "{last}");
}

#[test]
fn sw1122_verify_only_filled_kept_record_runs() {
    let (_, cona) = co_pair(true);
    let line = at5_line(&cona, 0, 2);
    let seeds = [words('C', 1), words('F', 2)];
    let keys = [format!("@0={}", s2_rb()), format!("@2={}", rec('F', 2, 0))];
    let sc = "sc:3872-4e54-8d63-55af-fde5-6d07-49ed-5d67";
    let o = clause_verify(&line, &seeds, &keys);
    exit(&o, 0);
    holds(&out(&o), &format!("record 1 → seat @0, {sc}"));
    // The same run with the seat check the run printed.
    let mut w = span_args(
        &line[line
            .find("first run `mr verify ")
            .expect("AT5's `mr verify` step")..],
        "mr verify ",
    );
    w.push("--seeds".to_owned());
    w.extend(seeds.iter().cloned());
    w.push("--keys".to_owned());
    w.extend(keys.iter().cloned());
    w.extend(s(&["--seat-check", &format!("@0={sc}")]));
    let o = run(&w);
    exit(&o, 0);
    has_line(
        &out(&o),
        "seat @0: filled by record 1, tied by `--seat-check`",
    );
    // Seed C fills only the parent card's seat @1, where neither card has an
    // xpub or a fingerprint to compare it with.
    has_line(
        &out(&o),
        "seat @1: in no shape of this card, which needs no key there; check this seat's seed or plate with a card that uses it",
    );
    assert_eq!(
        last_line(&o),
        "verify: passed, but not everything you gave was compared: the lines above name what was not"
    );
}

// ---- item 2: an addendum refuses an heir that lists the hot parent -------

const HOT_PATH: &str = "mr: heir bob lists seed E, the hot child's parent: that heir would hold the hot path through the parent";
const BIP85_D: &str = "mr: heir bob lists seed D, the hot child's parent: seed D would be a BIP-85 root in an heir's kit, which holds the cheap hot wallet today (§1a)";
const BIP85_E: &str = "mr: heir bob lists seed E, the hot child's parent: seed E would be a BIP-85 root in an heir's kit, which holds the cheap hot wallet today (§1a)";

fn last_err(o: &std::process::Output) -> String {
    err(o).lines().last().unwrap_or_default().to_owned()
}

/// NS (`hot_child_letter` D) or NS2 (E): J1's template, hot child with no
/// hot seat, `rs` the roles.
fn ns_args(hot_parent: char, rs: &[&str]) -> Vec<String> {
    let seat = if hot_parent == 'D' { 1 } else { NO_SEAT };
    let mut v = s(&[
        "--shapes",
        &shapes(&[crate::root_fixtures::J1_TEMPLATE]),
        "--seat-map",
        "B,D",
        "--hot-child",
        &format!("{hot_parent}:24"),
        "--first-hot-child",
        &hot_parent.to_string(),
        "--seeds",
        &words(hot_parent, seat),
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(roles(rs));
    v
}

#[test]
fn sw1122_addendum_heir_lists_hot_parent_hot_seat() {
    // Control: the base card refuses it.
    let o = create_output(&hs_args(&["alice=creator:B,D,E", "bob=heir:D,E"]));
    exit(&o, 2);
    assert_eq!(last_err(&o), HOT_PATH);
    let hs = hs();
    for rs in [
        ["alice=creator:B,D,F", "bob=heir:D,E"],
        ["alice=creator:B,D,E,F", "bob=heir:D,E"],
    ] {
        let o = create_output(&add_seats_args(&hs, &[], ('B', 0), &[('F', 3)], &rs));
        exit(&o, 2);
        assert_eq!(last_err(&o), HOT_PATH, "{rs:?}");
    }
    // Controls: an heir that does not list the parent; an executor that does.
    let o = create_output(&add_seats_args(
        &hs,
        &[],
        ('B', 0),
        &[('F', 3)],
        &["alice=creator:B,D,E,F", "bob=heir:D"],
    ));
    exit(&o, 0);
    let o = create_output(&add_seats_args(
        &hs,
        &[],
        ('B', 0),
        &[('F', 3)],
        &["alice=creator:B,D,E,F", "bob=executor:D,E"],
    ));
    exit(&o, 0);
}

#[test]
fn sw1122_addendum_hot_parent_unlisted_still_mints() {
    // FIX 2.1 reader 6: `HotParentUnlisted` reads `card.hot` only, so an
    // addendum no role of which lists the hot parent E still exits 0.
    let hs = hs();
    let o = create_output(&add_seats_args(
        &hs,
        &[],
        ('B', 0),
        &[('F', 3)],
        &["alice=creator:B,D,F", "bob=heir:D"],
    ));
    exit(&o, 0);
}

#[test]
fn sw1122_addendum_heir_lists_hot_parent_no_hot_seat() {
    // Control: the base card refuses it.
    let o = create_output(&ns_args('D', &["alice=creator:B,D", "bob=heir:D"]));
    exit(&o, 2);
    assert_eq!(last_err(&o), BIP85_D);
    let ns = create(&ns_args('D', &["alice=creator:B,D"]));
    let o = create_output(&add_seats_args(
        &ns,
        &[],
        ('B', 0),
        &[('F', 2)],
        &["alice=creator:B,D,F", "bob=heir:D"],
    ));
    exit(&o, 2);
    assert_eq!(last_err(&o), BIP85_D);
    // Control: no heir.
    let o = create_output(&add_seats_args(
        &ns,
        &[],
        ('B', 0),
        &[('F', 2)],
        &["alice=creator:B,D,F"],
    ));
    exit(&o, 0);
}

#[test]
fn sw1122_addendum_names_seatless_hot_parent() {
    let ns2 = create(&ns_args('E', &["alice=creator:B,D,E"]));
    let o = create_output(&add_seats_args(
        &ns2,
        &[],
        ('B', 0),
        &[('F', 2)],
        &["alice=creator:B,D,E,F"],
    ));
    exit(&o, 0);
    let o = create_output(&add_seats_args(
        &ns2,
        &[],
        ('B', 0),
        &[('F', 2)],
        &["alice=creator:B,D,F", "bob=heir:E"],
    ));
    exit(&o, 2);
    assert_eq!(last_err(&o), BIP85_E);
}
