//! Batch 1 (spec "Batch 1"; plan `design/PLAN_build_batch-1.md`): item
//! (1), the shape summary line `address` prints on a card with two or more
//! shapes; item (2), `create`'s taproot key-path notice and horizon line
//! for every shape of such a card (FOLLOWUPS
//! `mr-final-sweep-shape0-notices`); item (5), `address --compromised` on a
//! later shape (FOLLOWUPS `mr-address-compromised-shape-seats`).
//!
//! The cards are made by plain `create --shapes` on testnet with every
//! seat's key from fixture root FX2's child of its letter (as
//! `fi4_shapes.rs` makes journey J3); each display id is the one
//! `mr_codec` decodes from the printed card.

use std::process::Output;
use std::sync::OnceLock;

use mr_codec::Network;

use crate::m11_common::{code, err, lacks, mr, out};
use crate::m13a_common::{Cr, card_strings, run_with_stdin};
use crate::root_fixtures::{self, FX1, FX2, Journey};

const NET: &str = "testnet";
const N: Network = Network::Testnet;
/// The tr notice (`describe::TR_KEY_PATH_NOTICE`).
const NOTICE: &str = "the internal key can spend every member of this set at once, whatever the locks; this row constrains only the script paths";
/// The seat map of every card here (J3's): seats @0 … @6.
const SEAT_MAP: &str = "B,C,E,D,F,H,G";

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// `create --shapes` of `text` over the first `seats` letters of
/// [`SEAT_MAP`], keys from FX2's children, with `extra`.
fn create(text: &str, seats: usize, extra: &[&str]) -> Output {
    let map: Vec<&str> = SEAT_MAP.split(',').take(seats).collect();
    let mut letters = map.clone();
    letters.sort_unstable();
    let mut j = Journey {
        template: String::new(),
        shapes_file: Some(text.to_owned()),
        roots: vec![&FX2],
        roles: vec![format!("alice=creator:{}", letters.join(","))],
        seat_map: map.join(","),
        keys: Vec::new(),
        extra_args: s(extra),
    };
    j.keys_from_children(N, "");
    run_with_stdin(&j.create_args(NET, false), "")
}

fn mint(text: &str, seats: usize, extra: &[&str]) -> Vec<String> {
    let o = create(text, seats, extra);
    code(&o, 0);
    card_strings(&o)
}

/// The five-shape card of the three create presets, a lockless shape and
/// the taproot form of the third preset (`--hot-cold-seed`: owner-heir's
/// @0 spends alone and sits in the other shapes' quorums).
fn presets_card() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| {
        mint(
            "preset owner-heir\nslots none\n\npreset 2of3-heir\nslots none\n\npreset 3of5-2heirs\nslots none\n\ntemplate wsh(multi(2,@0,@1,@2))\nslots none\n\npreset 3of5-2heirs-tr\nslots none\n",
            7,
            &["--hot-cold-seed"],
        )
    })
}

/// Journey J3's three-shape card (`root_fixtures::j3`).
fn j3_card() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| {
        let mut j = root_fixtures::j3();
        j.keys_from_children(N, "");
        let o = run_with_stdin(&j.create_args(NET, false), "");
        code(&o, 0);
        card_strings(&o)
    })
}

/// Shape k's label, "shape k (id x)", from the decoded card.
fn label(card: &[String], k: usize) -> String {
    let c = mr_codec::chunked::decode_strings(card, N).expect("the card decodes");
    c.shape(k).expect("shape").label()
}

/// `address [--shape k] <card> --epoch e --slot 0 --index 0`, the tip, the
/// seeds of every seat (FX2's children, card-seat order), and `extra`.
fn address(card: &[String], shape: Option<usize>, epoch: u64, extra: &[&str]) -> Output {
    let mut a = vec!["address".to_owned()];
    if let Some(k) = shape {
        a.extend(["--shape".to_owned(), k.to_string()]);
    }
    a.extend(card.iter().cloned());
    a.extend(s(&[
        "--epoch",
        &epoch.to_string(),
        "--slot",
        "0",
        "--index",
        "0",
    ]));
    a.extend(["--network".to_owned(), NET.to_owned()]);
    a.extend(root_fixtures::tip_args(NET));
    let seeds: Vec<String> = SEAT_MAP
        .split(',')
        .map(|l| {
            let c = l.chars().next().expect("a letter");
            root_fixtures::child_seed(&FX2, c, N, "", "")
                .words_text()
                .to_string()
        })
        .collect();
    a.extend(["--seeds".to_owned(), seeds.join(",")]);
    a.extend(s(extra));
    mr(&a)
}

/// Asserts that `o` exited 0, that exactly one stdout line holds
/// " spending paths at (", that it is `want` and that the next stdout line
/// is the address line; and that no stderr line holds "spending paths".
#[track_caller]
fn summary_is(o: &Output, want: &str) {
    code(o, 0);
    let text = out(o);
    let ls: Vec<&str> = text.lines().collect();
    let at: Vec<usize> = (0..ls.len())
        .filter(|i| ls[*i].contains(" spending paths at ("))
        .collect();
    assert_eq!(at.len(), 1, "want one summary line in:\n{text}");
    assert_eq!(ls[at[0]], want, "in:\n{text}");
    assert!(
        ls.get(at[0] + 1)
            .is_some_and(|l| l.starts_with("address (")),
        "the address line does not follow the summary in:\n{text}"
    );
    assert!(!err(o).contains("spending paths"), "{}", err(o));
}

// ---- item (1): the shape summary ------------------------------------------

#[test]
fn b1_address_shape_summary_presets() {
    let card = presets_card();
    let want = [
        "B now; C after height 1,260,000",
        "2 of {B, C, E} now; D after height 1,260,000",
        "3 of {B, C, E, D, F} now; H 65,535 blocks (409 to 501 days) after each deposit confirms; G after height 1,260,000",
        "2 of {B, C, E} now",
        "3 of {B, C, E, D, F} now; H 65,535 blocks (409 to 501 days) after each deposit confirms; G after height 1,260,000",
    ];
    for (k, w) in want.iter().enumerate() {
        let o = address(card, Some(k), 0, &[]);
        summary_is(
            &o,
            &format!("{} spending paths at (0, 0): {w}", label(card, k)),
        );
    }
}

#[test]
fn b1_address_shape_summary_card_seats() {
    let card = j3_card();
    let want = [
        "2 of {B, C, E} now; D 52,560 blocks (328 to 402 days) after each deposit confirms",
        "3 of {B, C, E, F, H} now; G 52,560 blocks (328 to 402 days) after each deposit confirms",
        "2 of {F, H} now; D 52,560 blocks (328 to 402 days) after each deposit confirms",
    ];
    for (k, w) in want.iter().enumerate() {
        let o = address(card, Some(k), 0, &[]);
        summary_is(
            &o,
            &format!("{} spending paths at (0, 0): {w}", label(card, k)),
        );
    }
}

#[test]
fn b1_address_shape_summary_member_values() {
    let card = presets_card();
    let o = address(card, Some(1), 1, &[]);
    summary_is(
        &o,
        &format!(
            "{} spending paths at (1, 0): 2 of {{B, C, E}} now; D after height 1,312,560",
            label(card, 1)
        ),
    );
    let o = address(card, Some(2), 1, &[]);
    summary_is(
        &o,
        &format!(
            "{} spending paths at (1, 0): 3 of {{B, C, E, D, F}} now; H 65,535 blocks (409 to 501 days) after each deposit confirms; G after height 1,312,560",
            label(card, 2)
        ),
    );
}

#[test]
fn b1_address_shape_summary_default_shape() {
    let card = presets_card();
    let o = address(card, None, 0, &[]);
    summary_is(
        &o,
        &format!(
            "{} spending paths at (0, 0): B now; C after height 1,260,000",
            label(card, 0)
        ),
    );
}

#[test]
fn b1_address_shape_summary_one_shape_none() {
    let c = Cr::preset("owner-heir");
    let o = c.run();
    code(&o, 0);
    let card = card_strings(&o);
    let specs: Vec<_> = c.owners.iter().collect();
    let run = |shape: Option<&str>| {
        let mut a = vec!["address".to_owned()];
        if let Some(k) = shape {
            a.extend(["--shape".to_owned(), k.to_owned()]);
        }
        a.extend(card.iter().cloned());
        a.extend(s(&[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
            "--network",
            NET,
        ]));
        a.extend(crate::m11_common::tip_args());
        a.extend(["--seeds".to_owned(), crate::m11_common::seeds_arg(&specs)]);
        mr(&a)
    };
    let bare = run(None);
    let zero = run(Some("0"));
    for o in [&bare, &zero] {
        code(o, 0);
        lacks(o, "spending paths");
        assert_eq!(out(o).lines().count(), 7, "{}", out(o));
    }
    assert_eq!(out(&bare), out(&zero));
}

#[test]
fn b1_address_shape_summary_not_on_refusal() {
    let card = presets_card();
    let o = address(card, Some(1), 0, &["--compromised"]);
    code(&o, 2);
    lacks(&o, "spending paths");
}

// ---- item (2): create's notice and horizon line on every shape -----------

/// A one-line rows file (`--shapes`' `slots FILE`).
fn rows_file(text: &str) -> String {
    root_fixtures::write_shapes_file(text)
}

/// The stderr lines that hold the tr notice.
fn notices(o: &Output) -> Vec<String> {
    err(o)
        .lines()
        .filter(|l| l.contains(NOTICE))
        .map(str::to_owned)
        .collect()
}

#[test]
fn b1_create_tr_notice_each_shape() {
    let f = rows_file("keep scale:-1\n");
    let text = format!(
        "template tr(@0,{{pk(@1),and_v(v:pk(@2),older(52560))}})\nslots {f}\n\ntemplate tr(@3,{{pk(@1),and_v(v:pk(@2),older(52560))}})\nslots {f}\n"
    );
    let o = create(&text, 4, &[]);
    code(&o, 0);
    assert_eq!(
        notices(&o),
        vec![
            format!("warning: shape 0: {NOTICE}"),
            format!("warning: shape 1: {NOTICE}"),
        ],
        "{}",
        err(&o)
    );
}

#[test]
fn b1_create_tr_notice_later_shape_only() {
    let f = rows_file("keep scale:-1\n");
    let text = format!(
        "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\ndelta-blocks 52560\nslots none\n\ntemplate tr(@2,{{pk(@0),and_v(v:pk(@1),older(52560))}})\nslots {f}\n"
    );
    let o = create(&text, 3, &[]);
    code(&o, 0);
    assert_eq!(
        notices(&o),
        vec![format!("warning: shape 1: {NOTICE}")],
        "{}",
        err(&o)
    );
}

#[test]
fn b1_create_horizon_line_each_shape() {
    let text = "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\ndelta-blocks 52560\nslots none\n\ntemplate wsh(or_d(pk(@0),and_v(v:pkh(@2),after(1260000))))\ndelta-blocks 65536\nslots none\n\ntemplate wsh(multi(2,@1,@2))\nslots none\n";
    let o = create(text, 3, &["--horizon", "12"]);
    code(&o, 0);
    let text = out(&o);
    let ls: Vec<&str> = text.lines().collect();
    let at = |p: &str| {
        ls.iter()
            .position(|l| l.starts_with(p))
            .unwrap_or_else(|| panic!("no line {p:?} in:\n{text}"))
    };
    let (b0, b1, b2, end) = (
        at("shape 0 (id "),
        at("shape 1 (id "),
        at("shape 2 (id "),
        at("card length: "),
    );
    let horizon: Vec<usize> = (0..ls.len())
        .filter(|i| ls[*i].starts_with("horizon: "))
        .collect();
    assert_eq!(horizon.len(), 2, "{text}");
    assert!(b0 < horizon[0] && horizon[0] < b1, "{text}");
    assert!(b1 < horizon[1] && horizon[1] < b2, "{text}");
    assert!(horizon.iter().all(|i| *i < b2 || *i > end), "{text}");
    // Each line is the one a one-shape card of that template and delta
    // prints (`m13a_create_flag_horizon`'s form).
    assert_eq!(
        ls[horizon[0]],
        "horizon: 12 years: the heir's default scan covers epochs 0 … 9 (20 descriptors, about 64 s)",
        "{text}"
    );
    assert_eq!(
        ls[horizon[1]],
        "horizon: 12 years: the heir's default scan covers epochs 0 … 8 (18 descriptors, about 63 s)",
        "{text}"
    );
}

// ---- item (5): `--compromised` on a later shape ---------------------------

/// FX1's child `letter` on testnet, as words (J4's seats B and D).
fn fx1(letter: char) -> String {
    root_fixtures::child_seed(&FX1, letter, N, "", "")
        .words_text()
        .to_string()
}

/// A two-shape card with J4's hot child (`--hot-child B:24 --hot @2`):
/// shape 0 `shape0` (`slots none`), shape 1 `shape1` with the one-row rows
/// file `rows`, `--seat-map seat_map` (`hot` at @2), every listed letter
/// the creator's, keys from FX1's children (C, in no FX1 mask, the
/// owner's own seed), seeds B and D, and `extra`.
pub(crate) fn hot_card(
    shape0: &str,
    shape1: &str,
    rows: &str,
    seat_map: &str,
    extra: &[&str],
) -> Vec<String> {
    let f = rows_file(rows);
    let mut letters: Vec<&str> = seat_map.split(',').filter(|l| *l != "hot").collect();
    letters.sort_unstable();
    let mut j = Journey {
        template: shape0.to_owned(),
        shapes_file: Some(format!(
            "template {shape0}\nslots none\n\ntemplate {shape1}\nslots {f}\n"
        )),
        roots: vec![&FX1],
        roles: vec![format!("alice=creator:{}", letters.join(","))],
        seat_map: seat_map.to_owned(),
        keys: Vec::new(),
        extra_args: s(&[
            "--hot-child",
            "B:24",
            "--hot",
            "@2",
            "--first-hot-child",
            "B",
        ]),
    };
    j.extra_args.extend(s(extra));
    j.keys_from_children(N, "");
    let mut a = j.create_args(NET, false);
    a.extend(["--seeds".to_owned(), format!("{},{}", fx1('B'), fx1('D'))]);
    let o = run_with_stdin(&a, "Alice's phone\n");
    code(&o, 0);
    card_strings(&o)
}

/// `address --shape 1 <card> --epoch 0 --slot <slot> --index 0
/// --compromised`, the tip, seeds B and D: its stderr.
pub(crate) fn compromised(card: &[String], slot: usize) -> String {
    let mut a = s(&["address", "--shape", "1"]);
    a.extend(card.iter().cloned());
    a.extend(s(&[
        "--epoch",
        "0",
        "--slot",
        &slot.to_string(),
        "--index",
        "0",
    ]));
    a.extend(s(&["--network", NET, "--compromised"]));
    a.extend(root_fixtures::tip_args(NET));
    a.extend(["--seeds".to_owned(), format!("{},{}", fx1('B'), fx1('D'))]);
    let o = mr(&a);
    code(&o, 2);
    // J1 re-pin (AT1, plan P.6): a first card with room 16 prints AT1 first
    // on stderr; the rest is the refusal as before.
    let set_id = mr_codec::chunked::decode_strings(card, N)
        .expect("the card decodes")
        .set_id()
        .to_hex();
    let at1 = format!("{}\n", mr_codec::chain_text::at1(16, &set_id));
    let e = err(&o);
    e.strip_prefix(&at1)
        .unwrap_or_else(|| panic!("AT1 first on stderr: {e}"))
        .to_owned()
}

/// The retired refusal with its row-paths line `paths`, as `mr` prints it.
fn retired(paths: &str) -> String {
    format!(
        "mr: {}\nthis row leaves these paths: {paths}; funds here pass to whoever can satisfy one of them\n",
        mr_codec::handout::RETIRED_ADDRESS
    )
}

fn compromised_text() -> String {
    format!("mr: {}\n", mr_codec::handout::COMPROMISED_ADDRESS)
}

#[test]
fn b1_address_compromised_later_shape_letters() {
    // Shape 1's own @0, @1, @2 are card seats @1 (D), @0 (B), @2 (hot); its
    // row 1 switches the hot path off.
    let card = hot_card(
        root_fixtures::J1_TEMPLATE,
        "wsh(or_d(pk(@1),or_i(and_v(v:pkh(@0),older(52560)),pk(@2))))",
        "keep keep off\n",
        "B,D,hot",
        &[],
    );
    assert_eq!(compromised(&card, 0), compromised_text());
    assert_eq!(
        compromised(&card, 1),
        retired(
            "path 1: D alone; path 2: B 52,560 blocks (328 to 402 days) after each deposit confirms"
        )
    );
}

#[test]
fn b1_address_compromised_later_shape_hot_seat() {
    // Shape 1's own @0 is the hot seat (card @2), @1 is card @0 (B); row 1
    // switches the hot path off and leaves B's waiting path.
    let card = hot_card(
        root_fixtures::J1_TEMPLATE,
        "wsh(or_d(pk(@2),and_v(v:pkh(@0),older(52560))))",
        "off keep\n",
        "B,D,hot",
        &["--lockup-slot", "--reorder-slot"],
    );
    assert_eq!(compromised(&card, 0), compromised_text());
    assert_eq!(
        compromised(&card, 1),
        retired("path 1: B 52,560 blocks (328 to 402 days) after each deposit confirms")
    );
}

/// Spec §7 `address` (batch 1, item (5); ruled, owner, 2026-10-11): the
/// refusal at a shape the hot seat is not in.
const NO_HOT_PATH_1: &str = "mr: shape 1 has no hot path: this card's hot key spends no member of it, but this card is compromised (a lost hot child on one of its cold seats, §7a, would be the thief's key there); take the destination from a new set or another card (§7a)\n";

#[test]
fn b1_address_compromised_shape_without_hot_seat() {
    // The hot seat (@2) is in shape 0 only; shape 1 has no hot path, so
    // none of its rows switches it off: its own text at every row, neither
    // the compromised nor the retired one.
    let card = hot_card(
        root_fixtures::J4_SHAPE_1,
        "wsh(or_d(pk(@3),or_i(and_v(v:pkh(@0),older(52560)),pk(@1))))",
        "keep keep off\n",
        "B,D,hot,C",
        &[],
    );
    assert_eq!(compromised(&card, 0), NO_HOT_PATH_1);
    assert_eq!(compromised(&card, 1), NO_HOT_PATH_1);
}

// ---- review r1 I-1: a part that needs nothing (spec §7 `address`) ---------

/// `address --shape 1 <card> --epoch 0 --slot <slot> --index 0`, the tip,
/// seeds B and D, and `extra`.
fn summary_at(card: &[String], slot: usize, extra: &[&str]) -> Output {
    let mut a = s(&["address", "--shape", "1"]);
    a.extend(card.iter().cloned());
    a.extend(s(&[
        "--epoch",
        "0",
        "--slot",
        &slot.to_string(),
        "--index",
        "0",
    ]));
    a.extend(s(&["--network", NET]));
    a.extend(root_fixtures::tip_args(NET));
    a.extend(["--seeds".to_owned(), format!("{},{}", fx1('B'), fx1('D'))]);
    a.extend(s(extra));
    mr(&a)
}

#[test]
fn b1_address_shape_summary_open_or() {
    // Shape 1's @0, @1 are card seats @0 (B), @1 (D); its row 1 opens the
    // lock, so at slot 1 B alone spends one block after a deposit confirms.
    let card = hot_card(
        root_fixtures::J4_SHAPE_1,
        "wsh(and_v(v:pk(@0),or_d(pk(@1),older(52560))))",
        "keep open\n",
        "B,D,hot",
        &["--hot-cold-seed"],
    );
    let l = label(&card, 1);
    summary_is(
        &summary_at(&card, 0, &[]),
        &format!(
            "{l} spending paths at (0, 0): B and (D or 52,560 blocks (328 to 402 days) after each deposit confirms)"
        ),
    );
    summary_is(
        &summary_at(&card, 1, &["--open-slot"]),
        &format!("{l} spending paths at (0, 1): B now"),
    );
}

#[test]
fn b1_address_shape_summary_open_thresh() {
    // The decaying-multisig idiom: row 1 opens the `sln:` lock, so at slot
    // 1 B or D alone spends; at slot 0 the line is as before.
    let card = hot_card(
        root_fixtures::J4_SHAPE_1,
        "wsh(thresh(2,pk(@0),s:pk(@1),sln:older(52560)))",
        "open\n",
        "B,D,hot",
        &["--hot-cold-seed"],
    );
    let l = label(&card, 1);
    summary_is(
        &summary_at(&card, 0, &[]),
        &format!(
            "{l} spending paths at (0, 0): 2 of {{B, D, (nobody or 52,560 blocks (328 to 402 days) after each deposit confirms)}}"
        ),
    );
    summary_is(
        &summary_at(&card, 1, &["--open-slot"]),
        &format!("{l} spending paths at (0, 1): 1 of {{B, D}} now"),
    );
}

// ---- review r2 K-2: lists in braces (spec §7 `address`) -------------------

#[test]
fn b1_address_shape_summary_braces() {
    // A plain four-shape card, no rows: shape 0 a multi of every seat, then
    // review r2 K-2's two probes and an `andor` within an `and`. The three
    // lines are compared as one list first, so a failure shows all three.
    let card = mint(
        "template wsh(multi(2,@0,@1,@2,@3))\nslots none\n\ntemplate wsh(and_v(v:multi(1,@0,@1),pk(@2)))\nslots none\n\ntemplate wsh(and_v(v:pk(@3),or_d(multi(2,@0,@1),pk(@2))))\nslots none\n\ntemplate wsh(and_v(v:pk(@3),andor(pk(@0),older(4320),pk(@1))))\nslots none\n",
        4,
        &[],
    );
    let want: Vec<String> = [
        "1 of {B, C} and E now",
        "D and (2 of {B, C} or E) now",
        "D and ((B 4,320 blocks (27 to 33 days) after each deposit confirms) or C)",
    ]
    .iter()
    .enumerate()
    .map(|(i, w)| format!("{} spending paths at (0, 0): {w}", label(&card, i + 1)))
    .collect();
    let outs: Vec<Output> = (1..=3).map(|k| address(&card, Some(k), 0, &[])).collect();
    let got: Vec<String> = outs
        .iter()
        .map(|o| {
            out(o)
                .lines()
                .find(|l| l.contains(" spending paths at ("))
                .unwrap_or("")
                .to_owned()
        })
        .collect();
    assert_eq!(got, want);
    for (o, w) in outs.iter().zip(&want) {
        summary_is(o, w);
    }
}

#[test]
fn b1_address_compromised_row_paths_braces() {
    // The row-paths line of `--compromised` at a row that switches the hot
    // path off follows the summary's rule (owner, 2026-10-12, set braces):
    // a list in braces, an `and` joined by " and ", parentheses where an
    // `and` and an `or` mix and around an `and` or `or` member, an `and`
    // within an `and` without them. The
    // eight lines are compared as one list, so a failure shows all eight.
    let cases: [(&str, &str, &str, &str); 8] = [
        (
            "wsh(or_d(pk(@2),and_v(v:multi(1,@0,@1),pk(@3))))",
            "off keep\n",
            "B,D,hot,E",
            "path 1: 1 of {B, D} and E",
        ),
        (
            "wsh(or_d(pk(@2),and_v(v:multi(2,@0,@1),older(52560))))",
            "off keep\n",
            "B,D,hot",
            "path 1: 2 of {B, D} 52,560 blocks (328 to 402 days) after each deposit confirms",
        ),
        (
            "wsh(or_d(pk(@2),and_v(v:pk(@0),or_d(multi(1,@1,@3),older(52560)))))",
            "off keep keep\n",
            "B,D,hot,E",
            "path 1: B and (1 of {D, E} or 52,560 blocks (328 to 402 days) after each deposit confirms)",
        ),
        (
            "wsh(or_d(pk(@2),thresh(2,multi(1,@0,@1),s:pk(@3),sln:older(52560))))",
            "off keep\n",
            "B,D,hot,E",
            "path 1: 2 of {1 of {B, D}, E, (nobody or 52,560 blocks (328 to 402 days) after each deposit confirms)}",
        ),
        (
            "wsh(or_d(pk(@2),and_v(v:pk(@3),andor(pk(@0),older(52560),pk(@1)))))",
            "off keep keep\n",
            "B,D,hot,E",
            "path 1: E and ((B 52,560 blocks (328 to 402 days) after each deposit confirms) or D)",
        ),
        (
            "wsh(or_d(pk(@2),and_v(v:pk(@0),pk(@1))))",
            "off keep\n",
            "B,D,hot",
            "path 1: B and D",
        ),
        (
            "wsh(or_d(pk(@2),and_v(v:pk(@0),and_v(v:pk(@1),pk(@3)))))",
            "off keep\n",
            "B,D,hot,E",
            "path 1: B and D and E",
        ),
        (
            "wsh(or_d(pk(@2),thresh(2,pk(@0),a:and_b(pk(@1),s:pk(@3)),a:pk(@4))))",
            "off keep\n",
            "B,D,hot,E,F",
            "path 1: 2 of {B, (D and E), F}",
        ),
    ];
    let errs: Vec<String> = cases
        .iter()
        .map(|(shape1, rows, seat_map, _)| {
            let card = hot_card(
                root_fixtures::J1_TEMPLATE,
                shape1,
                rows,
                seat_map,
                &["--hot-cold-seed", "--lockup-slot", "--reorder-slot"],
            );
            compromised(&card, 1)
        })
        .collect();
    let got: Vec<&str> = errs
        .iter()
        .map(|e| {
            e.lines()
                .find(|l| l.starts_with("this row leaves these paths: "))
                .unwrap_or("")
        })
        .collect();
    let want: Vec<String> = cases
        .iter()
        .map(|c| {
            format!(
                "this row leaves these paths: {}; funds here pass to whoever can satisfy one of them",
                c.3
            )
        })
        .collect();
    assert_eq!(got, want);
    for (e, c) in errs.iter().zip(&cases) {
        assert_eq!(*e, retired(c.3));
    }
}
