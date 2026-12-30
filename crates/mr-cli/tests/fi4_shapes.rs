//! Fold I, phase FI-4 (plan `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3
//! FI-4; spec §3 *Shapes* L10021–10158, §6 *Per shape* L18349–18352, §7
//! `create` *Shapes and root mode* L20611–20620): shapes in the guardrails
//! and verbs (item (2)), `verify` per shape (plan D3a) and the display id
//! (plan D9).
//!
//! The cards are the plan's §6 journeys (`root_fixtures`), made by plain
//! `create` with each seat's key from its root's child (no `--root`: FI-6).
//! J4 and J4d take their hot seat's letter from the seeds, as `m13a`'s hot
//! cards do: the seat map's `hot` token is FI-6's. Each display id `<x_k>`
//! is the one `mr_codec` decodes from the printed card, the function
//! `fi_card_identity_matches_independent_script` pins against the identity
//! script (D4).

use std::process::Output;
use std::sync::OnceLock;

use mr_codec::Network;
use mr_codec::seeds::Seed;

use crate::m11_common::{code, err, has, lacks, mr, out};
use crate::m13a_common::{card_strings, run_with_stdin};
use crate::m13b_common::{Paths, Up};
use crate::root_fixtures::{self, FX1, J4_SHAPE_1, Journey};

const NET: &str = "testnet";
const N: Network = Network::Testnet;
/// The hot device's name, `create`'s question on stdin.
const DEV: &str = "Alice's phone\n";

// ---- helpers --------------------------------------------------------------

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// The tip the journeys' testnet `create` passes.
fn tip() -> Vec<String> {
    root_fixtures::tip_args(NET)
}

/// Seed `letter`'s child of FX1 on testnet (J1's and J4's seats).
fn fx1(letter: char) -> Seed {
    root_fixtures::child_seed(&FX1, letter, N, "", "")
}

/// `--seeds` with FX1's children B and D.
fn seeds_bd() -> Vec<String> {
    vec![
        "--seeds".into(),
        format!("{},{}", &*fx1('B').words_text(), &*fx1('D').words_text()),
    ]
}

/// A journey's `create` arguments on testnet, keys from FX1's children.
fn create_args(mut j: Journey) -> Vec<String> {
    j.keys_from_children(N, "");
    j.create_args(NET, false)
}

/// J4-style arguments: the hot seat's letter from the seeds (no
/// `--seat-map`; its `hot` token is FI-6's), seed B the hot child's parent.
fn hot_args(j: Journey) -> Vec<String> {
    let mut a = create_args(j);
    let at = a.iter().position(|x| x == "--seat-map").expect("seat map");
    a.drain(at..at + 2);
    a.extend(seeds_bd());
    a
}

/// Runs `create` with `args` and the hot device's name on stdin.
pub(crate) fn create(args: &[String]) -> Output {
    run_with_stdin(args, DEV)
}

/// Mints `args`: the card's strings.
fn mint(args: &[String]) -> Vec<String> {
    let o = create(args);
    code(&o, 0);
    card_strings(&o)
}

fn card_of(strings: &[String]) -> mr_codec::card::Card {
    mr_codec::chunked::decode_strings(strings, N).expect("the card decodes")
}

/// Shape k's display id, hex.
fn x(strings: &[String], k: usize) -> String {
    let c = card_of(strings);
    let id = c.shape(k).expect("shape").display_id();
    format!("{:02x}{:02x}{:02x}{:02x}", id[0], id[1], id[2], id[3])
}

fn j1_card() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| mint(&create_args(root_fixtures::j1())))
}

fn j1d_card() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| mint(&create_args(root_fixtures::j1d())))
}

fn j4_card() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| mint(&hot_args(root_fixtures::j4())))
}

fn j4d_create() -> &'static Output {
    static C: OnceLock<Output> = OnceLock::new();
    C.get_or_init(|| create(&hot_args(root_fixtures::j4d())))
}

fn j4d_card() -> Vec<String> {
    code(j4d_create(), 0);
    card_strings(j4d_create())
}

fn j3_card() -> &'static [String] {
    static C: OnceLock<Vec<String>> = OnceLock::new();
    C.get_or_init(|| mint(&create_args(root_fixtures::j3())))
}

/// `mr <verb> [--shape k] <card> <rest…> --network testnet`.
fn verb(name: &str, shape: Option<usize>, card: &[String], rest: &[String]) -> Output {
    let mut a = vec![name.to_owned()];
    if let Some(k) = shape {
        a.extend(["--shape".to_owned(), k.to_string()]);
    }
    a.extend(card.iter().cloned());
    a.extend(rest.iter().cloned());
    a.extend(["--network".to_owned(), NET.to_owned()]);
    mr(&a)
}

/// `address … --epoch 0 --slot 0 --index 0`, the tip, seeds B and D.
fn address(shape: Option<usize>, card: &[String], extra: &[&str]) -> Output {
    let mut rest = s(&["--epoch", "0", "--slot", "0", "--index", "0"]);
    rest.extend(tip());
    rest.extend(seeds_bd());
    rest.extend(s(extra));
    verb("address", shape, card, &rest)
}

/// `member … --epoch 0 --slot 0`, the tip, seeds B and D.
fn member(shape: Option<usize>, card: &[String], extra: &[&str]) -> Output {
    let mut rest = s(&["--epoch", "0", "--slot", "0"]);
    rest.extend(tip());
    rest.extend(seeds_bd());
    rest.extend(s(extra));
    verb("member", shape, card, &rest)
}

fn current(shape: Option<usize>, card: &[String], extra: &[&str]) -> Output {
    let mut rest = tip();
    rest.extend(s(&["--lead", "30d"]));
    rest.extend(s(extra));
    verb("current", shape, card, &rest)
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// The runnable `mr member|address|current|units` commands of `text` (plan
/// D9 (a), RB5-I3): a line, or a backticked span in one, beginning with the
/// verb (after any indentation or `(n) ` step marker) whose next token is a
/// card string or a card placeholder.
fn runnable(text: &str) -> Vec<String> {
    let mut v = Vec::new();
    let is_cmd = |t: &str| -> bool {
        let t = t.trim_start();
        let t = match t.strip_prefix('(') {
            Some(r) => r.split_once(") ").map_or(t, |(n, rest)| {
                if n.chars().all(|c| c.is_ascii_digit()) {
                    rest
                } else {
                    t
                }
            }),
            None => t,
        };
        ["mr member ", "mr address ", "mr current ", "mr units "]
            .iter()
            .any(|p| {
                t.strip_prefix(p).is_some_and(|rest| {
                    let tok = rest.split_whitespace().next().unwrap_or("");
                    tok.to_ascii_lowercase().starts_with("mr1")
                        || tok == "MR1_CARD"
                        || tok == mr_codec::guard::CARD_PLACEHOLDER
                })
            })
    };
    for l in text.lines() {
        let mut found = false;
        for (i, span) in l.split('`').enumerate() {
            if i % 2 == 1 && is_cmd(span) {
                v.push(span.to_owned());
                found = true;
            }
        }
        if !found && is_cmd(l) {
            v.push(l.trim().to_owned());
        }
    }
    v
}

/// Splits a printed command line as a POSIX shell would (single and double
/// quotes; no expansion).
fn shell_words(line: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut cur = String::new();
    let mut any = false;
    let mut q: Option<char> = None;
    for c in line.chars() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), c) => cur.push(c),
            (None, '\'' | '"') => {
                q = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    v.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        v.push(cur);
    }
    v
}

/// Runs a printed `mr …` command (its first word dropped).
fn rerun(cmd: &str, subst: &[(&str, String)]) -> Output {
    let mut c = cmd.to_owned();
    // `--seeds -` takes the GIVEN_SEED_n the substitutions name, typed at
    // its prompt (errata E92).
    let names: Vec<&str> = subst
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| k.starts_with("GIVEN_SEED_"))
        .collect();
    if c.contains("--seeds -") && !names.is_empty() {
        c = c.replacen("--seeds -", &format!("--seeds \"{}\"", names.join(",")), 1);
    }
    for (from, to) in subst {
        c = c.replace(from, to);
    }
    let w = shell_words(&c);
    assert_eq!(w.first().map(String::as_str), Some("mr"), "{cmd}");
    mr(&w[1..])
}

/// The `desc` values of `importdescriptors` JSON.
fn descs(json: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(json).expect("JSON");
    v.as_array()
        .expect("array")
        .iter()
        .map(|o| o["desc"].as_str().expect("desc").to_owned())
        .collect()
}

/// `member`'s `receive: ` and `change: ` descriptors.
fn receive_change(o: &Output) -> Vec<String> {
    let text = out(o);
    ["receive: ", "change: "]
        .iter()
        .map(|p| {
            text.lines()
                .find_map(|l| l.strip_prefix(p))
                .unwrap_or_else(|| panic!("no {p:?} line in:\n{text}"))
                .to_owned()
        })
        .collect()
}

/// A shapes-file block: `template t`, `slots none` and `extra` lines.
pub(crate) fn block(t: &str, extra: &[&str]) -> String {
    let mut v = vec![format!("template {t}"), "slots none".to_owned()];
    v.extend(extra.iter().map(|x| (*x).to_owned()));
    v.join("\n")
}

/// J1's arguments with its template replaced by `--shapes` of `blocks`, on
/// seats B, D and seat @2 (letter C, the owner's own seed), keys at every
/// seat.
pub(crate) fn three_seat_args(blocks: &[String], extra: &[&str]) -> Vec<String> {
    three_seat_args_roles(blocks, extra, &["alice=creator:B,C,D", "bob=heir:D"])
}

/// [`three_seat_args`] with `roles`.
fn three_seat_args_roles(blocks: &[String], extra: &[&str], roles: &[&str]) -> Vec<String> {
    let mut j = root_fixtures::j1();
    j.shapes_file = Some(blocks.join("\n\n") + "\n");
    j.seat_map = "B,D,C".into();
    j.roles = s(roles);
    let mut a = create_args(j);
    a.extend(s(extra));
    a
}

const OLDER: &str = "older(52560)";

// ---- the `--shapes` file, `--room` ----------------------------------------

#[test]
fn fi_shapes_file_template_or_preset_blocks() {
    // Spec §7 L20612–20615: `--shapes <file>`, one block per shape,
    // `template` in card seats or `preset`; exclusive with the positional
    // template. Block 0 by preset (owner-heir), block 1 by template.
    let shape_1 = J4_SHAPE_1.replace(OLDER, "after(1260000)");
    let blocks = [
        "preset owner-heir\nslots none\ndelta-blocks 52560".to_owned(),
        block(&shape_1, &["delta-blocks 52560"]),
    ];
    let a = three_seat_args(&blocks, &[]);
    let o = create(&a);
    code(&o, 0);
    let card = card_of(&card_strings(&o));
    assert_eq!(card.shape_count(), 2);
    let d = verb("decode", None, &card_strings(&o), &[]);
    code(&d, 0);
    has(
        &d,
        "template: wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
    );
    has(&d, &format!("template: {shape_1}"));
    // The positional template with `--shapes`: refused (usage).
    let mut b = a.clone();
    b.insert(1, root_fixtures::J1_TEMPLATE.to_owned());
    code(&mr(&b), 64);
    // A block with both a template and a preset, and one with neither:
    // refused, nothing minted.
    for bad in [
        format!(
            "template {}\npreset owner-heir\nslots none",
            root_fixtures::J1_TEMPLATE
        ),
        "slots none".to_owned(),
    ] {
        let o = create(&three_seat_args(&[bad, blocks[1].clone()], &[]));
        assert_ne!(o.status.code(), Some(0), "{}", err(&o));
        lacks(&o, "card digest:");
    }
}

#[test]
fn fi_shapes_room_flag_create_and_upgrade() {
    // Spec L10035: `create` reserves 16 by default, `upgrade` 0, `--room n`
    // either; L10156: `upgrade` reserves no room unless given `--room <n>`.
    let room = |strings: &[String]| card_of(strings).header.room;
    assert_eq!(room(j1_card()), 16);
    for n in ["0", "4"] {
        let mut a = create_args(root_fixtures::j1());
        a.extend(s(&["--room", n]));
        assert_eq!(room(&mint(&a)), n.parse::<u16>().unwrap());
    }
    let mut u = Up::new(crate::m13b_common::OH);
    u.paths = Paths::Convention(Default::default());
    let o = u.run();
    code(&o, 0);
    assert_eq!(room(&card_strings_on(&o)), 0);
    let u4 = u.with(&["--room", "4"]);
    let o = u4.run();
    code(&o, 0);
    assert_eq!(room(&card_strings_on(&o)), 4);
}

/// An `upgrade` run's card strings (its `card:` block).
fn card_strings_on(o: &Output) -> Vec<String> {
    crate::m13b_common::card_of(o)
}

#[test]
fn fi_shapes_room_0_vs_16_members() {
    // Spec L10031–10035: c = 2·(S_total·e + σ), room in [Σ S_k, S_total):
    // room 0 and room 16 give the same epoch-0 members and different
    // epoch-1 members.
    let mut a = create_args(root_fixtures::j1d());
    a.extend(s(&["--room", "0"]));
    let r0 = card_of(&mint(&a));
    let r16 = card_of(j1d_card());
    assert_eq!(r16.header.room, 16);
    let chain =
        |c: &mr_codec::card::Card, e: u64| c.evaluator().member(e, 0).expect("member").chain;
    assert_eq!(chain(&r0, 0), chain(&r16, 0));
    assert_eq!(chain(&r0, 0), 0);
    assert_eq!(chain(&r0, 1), 2, "S_total 1: c = 2·(1·1 + 0)");
    assert_eq!(chain(&r16, 1), 34, "S_total 17: c = 2·(17·1 + 0)");
    // The same through `member`: epoch 1's chain line.
    let m = |strings: &[String]| {
        let mut rest = s(&["--epoch", "1", "--slot", "0", "--for-spend"]);
        rest.extend(tip());
        rest.extend(seeds_bd());
        verb("member", None, strings, &rest)
    };
    let o0 = m(&card_strings_from(&r0));
    let o16 = m(j1d_card());
    code(&o0, 0);
    code(&o16, 0);
    has(&o0, "member (1, 0): chain 2,");
    has(&o16, "member (1, 0): chain 34,");
}

/// A decoded card's strings, re-encoded.
fn card_strings_from(c: &mr_codec::card::Card) -> Vec<String> {
    mr_codec::chunked::encode_card_strings(&c.header, c.descriptor(), N).expect("encodes")
}

// ---- T13, T14 -------------------------------------------------------------

#[test]
fn fi_shapes_t13_hot_seat_in_two_shapes() {
    // Spec L20990: "seat @<i> is the hot seat and appears in shapes <j> and
    // <k>" (P). The hot seat @2 in shape 0 and in shape 1.
    let mut j = root_fixtures::j4();
    j.template = J4_SHAPE_1.into();
    j.shapes_file = Some(format!(
        "{}\n\n{}\n",
        block(J4_SHAPE_1, &[]),
        block("wsh(or_d(pk(@2),and_v(v:pkh(@1),older(52560))))", &[])
    ));
    let o = create(&hot_args(j));
    code(&o, 2);
    has(&o, "seat @2 is the hot seat and appears in shapes 0 and 1");
    lacks(&o, "card digest:");
}

#[test]
fn fi_shapes_t14_lists_display_ids_and_seats() {
    // Spec L10042–10043: T14 (usage) "this card has <K> shapes: give
    // `--shape` 0 … <K−1>", listing each shape's display id and the seats it
    // uses.
    let card = j4_card();
    for o in [
        address(Some(2), card, &[]),
        member(Some(2), card, &[]),
        current(Some(2), card, &[]),
        verb("units", Some(2), card, &[]),
    ] {
        code(&o, 2);
        has(&o, "this card has 2 shapes: give `--shape` 0 … 1");
        let e = err(&o);
        for (k, seats) in [(0, "@0, @1"), (1, "@0, @1, @2")] {
            let head = format!("shape {k} (id {})", x(card, k));
            assert!(
                e.lines().any(|l| l.contains(&head) && l.contains(seats)),
                "{head} with seats {seats} in:\n{e}"
            );
        }
    }
}

// ---- D9: the shape on every K ≥ 2 line, the display id on every card ------

/// Asserts that every stdout line of `o` either carries `shape k (id x)`
/// or begins `shape k: `, except the lines `bare` accepts.
#[track_caller]
fn every_line_names(o: &Output, k: usize, id: &str, bare: impl Fn(&str) -> bool) {
    let head = format!("shape {k} (id {id})");
    let prefix = format!("shape {k}: ");
    let text = out(o);
    assert!(!text.trim().is_empty(), "empty stdout");
    for l in text.lines() {
        assert!(
            l.contains(&head) || l.starts_with(&prefix) || bare(l),
            "line {l:?} names no shape in:\n{text}"
        );
    }
}

#[test]
fn fi_shapes_shape_flag_on_every_k2_line() {
    // Spec L10040–10041, L10153–10155 (D9 (a), (b)).
    // `create` on J4d: exactly 2 runnable commands, `mr current` with
    // `--shape 0` and with `--shape 1`; the kit sheets hold none.
    let c = j4d_create();
    code(c, 0);
    let (yearly, cmds): (Vec<String>, Vec<String>) = runnable(&out(c))
        .into_iter()
        .partition(|l| l.ends_with(" --lead 2y"));
    assert_eq!(yearly.len(), 1, "{yearly:?}");
    assert!(yearly[0].contains(" --shape K "), "{yearly:?}");
    assert_eq!(cmds.len(), 2, "{cmds:?}");
    for k in 0..2 {
        assert_eq!(
            cmds.iter()
                .filter(|l| l.starts_with("mr current ") && l.contains(&format!(" --shape {k} ")))
                .count(),
            1,
            "{cmds:?}"
        );
    }
    let card = j4_card();
    let x1 = x(card, 1);
    let chain = card_of(card)
        .shape(1)
        .unwrap()
        .evaluator()
        .member(0, 0)
        .unwrap()
        .chain;
    // `address --shape 1`.
    let o = address(Some(1), card, &[]);
    code(&o, 0);
    let text = out(&o);
    let want = format!("member (0, 0): chain {chain}, receive chain; shape 1 (id {x1})");
    assert!(lines(&text).contains(&want.as_str()), "{want} in:\n{text}");
    let addr = text
        .lines()
        .find_map(|l| l.strip_prefix(&format!("address (receive, index 0, shape 1 (id {x1})): ")))
        .unwrap_or_else(|| panic!("no address line in:\n{text}"));
    assert!(!addr.contains(' '), "the address is the last token: {addr}");
    every_line_names(&o, 1, &x1, |_| false);
    // `current`, `units`, `member --as descriptor` (the default).
    every_line_names(
        &{
            let o = current(Some(1), card, &[]);
            code(&o, 0);
            o
        },
        1,
        &x1,
        |_| false,
    );
    every_line_names(
        &{
            let o = verb("units", Some(1), card, &[]);
            code(&o, 0);
            o
        },
        1,
        &x1,
        |_| false,
    );
    let o = member(Some(1), card, &[]);
    code(&o, 0);
    assert!(
        out(&o)
            .lines()
            .any(|l| l.starts_with("member (0, 0): ")
                && l.ends_with(&format!("; shape 1 (id {x1})"))),
        "{}",
        out(&o)
    );
    every_line_names(&o, 1, &x1, |l| {
        l.starts_with("receive: ") || l.starts_with("change: ")
    });
}

#[test]
fn fi_shapes_display_id_on_a_one_shape_card() {
    // Spec L10125 (D9 (c), owner 00:11 ruling "Every card"): K = 1 too.
    let card = j1_card();
    let x0 = x(card, 0);
    let o = address(None, card, &[]);
    code(&o, 0);
    let text = out(&o);
    let want = format!("member (0, 0): chain 0, receive chain; shape 0 (id {x0})");
    assert!(lines(&text).contains(&want.as_str()), "{want} in:\n{text}");
    let addr = text
        .lines()
        .find_map(|l| l.strip_prefix(&format!("address (receive, index 0, shape 0 (id {x0})): ")))
        .unwrap_or_else(|| panic!("no address line in:\n{text}"));
    assert!(!addr.contains(' '));
    assert!(!text.lines().any(|l| l.starts_with("shape 0: ")), "{text}");
    // `current`: the heading right after its `tip = …` line.
    let o = current(None, card, &[]);
    code(&o, 0);
    let text = out(&o);
    let ls = lines(&text);
    let t = ls
        .iter()
        .position(|l| l.starts_with("tip = "))
        .unwrap_or_else(|| panic!("no tip line in:\n{text}"));
    assert_eq!(
        ls.get(t + 1).copied(),
        Some(format!("shape 0 (id {x0})").as_str())
    );
    assert!(!text.lines().any(|l| l.starts_with("shape 0: ")), "{text}");
    // `decode`: one heading.
    let o = verb("decode", None, card, &[]);
    code(&o, 0);
    assert_eq!(
        out(&o)
            .lines()
            .filter(|l| *l == format!("shape 0 (id {x0})"))
            .count(),
        1
    );
}

/// `export` of `card` with seeds B and D, over epochs 0 … 1 on a card
/// with an epoch axis.
fn export(card: &[String]) -> Output {
    let mut rest = Vec::new();
    if card_of(card).evaluator().axis().has_axis() {
        rest.extend(s(&["--epochs", "0..1"]));
    }
    rest.extend(seeds_bd());
    verb("export", None, card, &rest)
}

#[test]
fn fi_shapes_display_id_beside_every_address_member_and_block() {
    // Spec L10125 (K = 2): `export`'s member blocks and `decode`'s shape
    // headings, each with its shape's id.
    let card = j4_card();
    let ids = [x(card, 0), x(card, 1)];
    let o = export(card);
    code(&o, 0);
    let text = out(&o);
    // The member blocks' heads (the prose above them names "member (E,
    // S)" too).
    let heads: Vec<&str> = text.lines().filter(|l| l.starts_with("member (")).collect();
    assert!(!heads.is_empty(), "{text}");
    for (k, id) in ids.iter().enumerate() {
        assert!(
            heads
                .iter()
                .any(|l| l.ends_with(&format!("; shape {k} (id {id})"))),
            "a member block of shape {k} in:\n{text}"
        );
    }
    for l in &heads {
        assert!(
            (0..2).any(|k| l.ends_with(&format!("; shape {k} (id {})", ids[k]))),
            "{l}"
        );
    }
    let o = verb("decode", None, card, &[]);
    code(&o, 0);
    for (k, id) in ids.iter().enumerate() {
        has(&o, &format!("shape {k} (id {id})"));
    }
}

#[test]
fn fi_shapes_machine_output_stays_parseable_on_k2() {
    // Spec L10153–10155 (RA4-I1): machine-readable stdout stays bare.
    let card = j4_card();
    let x1 = x(card, 1);
    let o = member(Some(1), card, &["--for-spend", "--as", "descriptor"]);
    code(&o, 0);
    let got = descs(&out(&o));
    let plain = member(Some(1), card, &[]);
    code(&plain, 0);
    assert_eq!(got, receive_change(&plain));
    assert!(
        err(&o)
            .lines()
            .any(|l| l.contains(&format!("shape 1 (id {x1})"))),
        "{}",
        err(&o)
    );
    // `--as md1`: md1 strings of shape 1's member (3 keys, shape 0 has 2).
    let o = member(Some(1), card, &["--as", "md1"]);
    code(&o, 0);
    let text = out(&o);
    let md1: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("  "))
        .filter(|l| l.starts_with("md1"))
        .collect();
    assert!(!md1.is_empty(), "{text}");
    let d = mr_codec::upgrade::read_md1(&md1).expect("md1 decodes");
    assert_eq!(d.descriptor.n, 3);
    // `--as descriptor`'s and `--as policy`'s lines carry no prefix.
    for l in out(&plain).lines() {
        if l.contains("receive: ") || l.contains("change: ") {
            assert!(
                l.starts_with("receive: ") || l.starts_with("change: "),
                "{l}"
            );
        }
    }
    let o = member(Some(1), card, &["--as", "policy"]);
    code(&o, 0);
    let text = out(&o);
    assert!(
        text.lines().any(|l| l.starts_with("policy template: ")),
        "{text}"
    );
    assert!(
        !text
            .lines()
            .any(|l| l.starts_with("shape 1: policy template")),
        "{text}"
    );
}

#[test]
fn fi_shapes_every_printed_mr_command_carries_its_shape() {
    // Spec L10040–10041, L10155 (RA4-I2, RB5-I3): on J4d every runnable
    // command for a shape-k member carries `--shape <k>`; the K = 1 guard
    // J1d prints the same lines with none.
    let card = j4d_card();
    let guard = j1d_card();
    let lead = ["--min-lead", "2000"];
    // `create`'s report: 2, one per shape (the other row asserts the
    // kit sheets hold none).
    let (yearly, c): (Vec<String>, Vec<String>) = runnable(&out(j4d_create()))
        .into_iter()
        .partition(|l| l.ends_with(" --lead 2y"));
    assert_eq!(yearly.len(), 1, "{yearly:?}");
    assert_eq!(c.len(), 2, "{c:?}");
    assert!(yearly[0].contains(" --shape K "), "{yearly:?}");
    let gc = runnable(&out(&create(&create_args(root_fixtures::j1d()))));
    assert_eq!(gc.len(), 2, "{gc:?}");
    assert!(gc.iter().all(|l| !l.contains("--shape")), "{gc:?}");
    // `member --for-spend`: the recipe's 2 `mr member` lines.
    let spend = member(Some(1), &card, &["--for-spend"]);
    code(&spend, 0);
    let recipe = runnable(&err(&spend));
    assert_eq!(recipe.len(), 2, "{recipe:?}");
    assert!(
        recipe.iter().all(|l| l.contains(" --shape 1 ")),
        "{recipe:?}"
    );
    let g = member(None, guard, &["--for-spend"]);
    code(&g, 0);
    let gr = runnable(&err(&g));
    assert_eq!(gr.len(), 2, "{gr:?}");
    assert!(gr.iter().all(|l| !l.contains("--shape")));
    // `export`: one spend line per header, each with its shape.
    let ex = export(&card);
    code(&ex, 0);
    let text = out(&ex);
    let ls = lines(&text);
    let mut per_shape = [0usize; 2];
    let mut spend_1: Option<String> = None;
    for (i, l) in ls.iter().enumerate() {
        if !l.starts_with("spend line of ") {
            continue;
        }
        let k = (0..2)
            .find(|k| l.contains(&format!("shape {k} (id ")))
            .unwrap_or_else(|| panic!("a header with no shape: {l}"));
        per_shape[k] += 1;
        let next = ls.get(i + 1).expect("the spend line");
        let cmds = runnable(next);
        assert_eq!(cmds.len(), 1, "{next}");
        assert!(cmds[0].contains(&format!(" --shape {k} ")), "{next}");
        if k == 1 {
            spend_1 = Some(cmds[0].clone());
        }
    }
    assert!(per_shape.iter().all(|n| *n >= 1), "{per_shape:?}\n{text}");
    let gex = export(guard);
    code(&gex, 0);
    for l in runnable(&out(&gex)) {
        assert!(!l.contains("--shape"), "{l}");
    }
    // `address` and `member` past (0, 0)'s deadline: 1 `mr current` each.
    for o in [
        address(Some(1), &card, &lead),
        member(Some(1), &card, &lead),
    ] {
        code(&o, 8);
        let c = runnable(&err(&o));
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(
            c[0].starts_with("mr current ") && c[0].contains(" --shape 1 "),
            "{c:?}"
        );
    }
    for o in [address(None, guard, &lead), member(None, guard, &lead)] {
        code(&o, 8);
        let c = runnable(&err(&o));
        assert_eq!(c.len(), 1, "{c:?}");
        assert!(!c[0].contains("--shape"));
    }
    // The kit sheets: no runnable command (asserted, so a new one shows).
    let all = out(j4d_create());
    let kits_at = all.find("kit").unwrap_or(0);
    assert!(
        runnable(&all[kits_at..])
            .iter()
            .all(|l| l.starts_with("mr current "))
    );
    // Re-run: the recipe's span prints shape 1's descriptors.
    let span = recipe
        .iter()
        .find(|l| l.contains("--for-spend"))
        .expect("the recipe's span");
    let span = span.split(" > ").next().unwrap();
    let seeds = vec![
        ("GIVEN_SEED_1", fx1('B').words_text().to_string()),
        ("GIVEN_SEED_2", fx1('D').words_text().to_string()),
    ];
    let tipv = tip();
    let o = rerun(span, &seeds);
    code(&o, 0);
    let want = member(Some(1), &card, &["--for-spend"]);
    assert_eq!(descs(&out(&o)), descs(&out(&want)));
    // A shape-1 `export` spend line, EPOCH and SLOT filled.
    let line = spend_1.expect("a shape-1 spend line");
    let mut sub = vec![
        ("EPOCH", "0".to_owned()),
        ("SLOT", "0".to_owned()),
        ("HEIGHT", tipv[1].clone()),
        ("TIME", tipv[3].clone()),
    ];
    sub.extend(seeds.iter().cloned());
    let o = rerun(&line, &sub);
    code(&o, 0);
    assert_eq!(descs(&out(&o)), descs(&out(&want)));
    // The `mr current` line from `address --shape 1`, run, answers shape 1.
    let a = address(Some(1), &card, &lead);
    let cur = runnable(&err(&a)).remove(0);
    let o = rerun(&cur, &[("--lead L", "--lead 30d".to_owned())]);
    code(&o, 0);
    // The printed line carries the run's `--min-lead 2000`.
    let mine = current(Some(1), &card, &["--slot", "0", "--min-lead", "2000"]);
    code(&mine, 0);
    let epoch = |o: &Output| {
        out(o)
            .lines()
            .find_map(|l| l.split_once("slot 0: epoch ").map(|(_, e)| e.to_owned()))
            .unwrap_or_else(|| panic!("no epoch in:\n{}", out(o)))
    };
    assert_eq!(epoch(&o), epoch(&mine));
}

#[test]
fn fi_shapes_export_spend_header_names_the_shape() {
    // Spec L10125, L10155 (RA5-M2).
    let card = j4_card();
    let d8 = &card_of(card).digest().to_hex()[..8];
    let o = export(card);
    code(&o, 0);
    let text = out(&o);
    for k in 0..2 {
        let a = format!("spend line of [card {d8}, shape {k} (id {})]", x(card, k));
        let b = format!(", shape {k} (id {})]", x(card, k));
        assert!(
            text.contains(&a)
                || text.lines().any(|l| l
                    .starts_with(&format!("spend line of [card {d8}, seating "))
                    && l.contains(&b)),
            "{a} in:\n{text}"
        );
    }
    has(&o, "of that member's card, shape (and seating)");
    // K = 1: unchanged.
    let card = j1_card();
    let d8 = &card_of(card).digest().to_hex()[..8];
    let o = export(card);
    code(&o, 0);
    has(&o, &format!("spend line of [card {d8}]"));
    has(&o, mr_codec::export::SPEND_LINE_HOW);
    lacks(&o, "shape (and seating)");
}

#[test]
fn fi_shapes_deadline_spend_names_the_shape() {
    // Spec L10040, L10153 (RA5-M4, RB6-I1).
    let lead = ["--min-lead", "2000"];
    let o = address(Some(1), &j4d_card(), &lead);
    code(&o, 8);
    has(
        &o,
        "to spend from this member rather than hand it out, run `mr member` with `--for-spend` and `--shape 1`, which skips this guardrail",
    );
    let o = address(None, j1d_card(), &lead);
    code(&o, 8);
    has(&o, mr_codec::handout::DEADLINE_SPEND);
}

#[test]
fn fi_shapes_address_weaker_shape_line() {
    // Spec §3 *Shapes* (build readings of fold I, item (4); owner
    // 2026-10-08 05:00 UTC, "Drop it for now"): `address --shape k` prints
    // no weaker-shape line. J3's three-shape card, `--seeds` with FX2's
    // children of the seat letters in card-seat order (`address` refuses
    // `--keys @i=`): for each k, exit 0, its own address line on stdout,
    // and no line on stdout or stderr holding another shape's "(id x_j)".
    let card = j3_card();
    let ids: Vec<String> = (0..3).map(|k| x(card, k)).collect();
    let seeds: Vec<String> = ['B', 'C', 'E', 'D', 'F', 'H', 'G']
        .iter()
        .map(|&l| {
            root_fixtures::child_seed(&root_fixtures::FX2, l, N, "", "")
                .words_text()
                .to_string()
        })
        .collect();
    for k in 0..3 {
        let mut rest = s(&["--epoch", "0", "--slot", "0", "--index", "0"]);
        rest.extend(tip());
        rest.extend(["--seeds".to_owned(), seeds.join(",")]);
        let o = verb("address", Some(k), card, &rest);
        code(&o, 0);
        let line = format!("address (receive, index 0, shape {k} (id {})): ", ids[k]);
        assert!(
            out(&o).lines().any(|l| l.starts_with(&line)),
            "no {line:?} line on stdout:\n{}",
            out(&o)
        );
        for j in (0..3).filter(|&j| j != k) {
            let other = format!("(id {})", ids[j]);
            for (stream, text) in [("stdout", out(&o)), ("stderr", err(&o))] {
                assert!(
                    !text.lines().any(|l| l.contains(&other)),
                    "shape {k}: {stream} holds {other}:\n{text}"
                );
            }
        }
    }
}

// ---- guardrails per shape, `--hot-cold-seed` card-wide --------------------

#[test]
fn fi_shapes_guardrails_per_shape() {
    // Spec §6 L18349–18352: every guardrail runs per shape, against that
    // shape's own slot 0. Shape 1's delta below 16,384 blocks: the minimum
    // delta refuses it (shape 0's 52,560 passes), `--small-delta` admits it.
    let oh = root_fixtures::OH_TEMPLATE;
    let shape_1 = J4_SHAPE_1.replace(OLDER, "after(1260000)");
    let blocks = [
        block(oh, &["delta-blocks 52560"]),
        block(&shape_1, &["delta-blocks 4320"]),
    ];
    let o = create(&three_seat_args(&blocks, &[]));
    code(&o, 8);
    has(&o, "--small-delta");
    lacks(&o, "card digest:");
    code(&create(&three_seat_args(&blocks, &["--small-delta"])), 0);
    // The same delta on shape 0 only is refused the same way.
    let swapped = [
        block(oh, &["delta-blocks 4320"]),
        block(&shape_1, &["delta-blocks 52560"]),
    ];
    let o = create(&three_seat_args(&swapped, &[]));
    code(&o, 8);
    has(&o, "--small-delta");
    // Both at 52,560: issued.
    let fine = [
        block(oh, &["delta-blocks 52560"]),
        block(&shape_1, &["delta-blocks 52560"]),
    ];
    code(&create(&three_seat_args(&fine, &[])), 0);
}

#[test]
fn fi_shapes_hot_cold_seed_card_wide() {
    // Spec L18352: `--hot-cold-seed` stays card-wide. Seat @0 alone spends
    // now in shape 0 and sits in a 2-of-2 quorum in shape 1: no one shape
    // has both, the card has.
    let blocks = [
        block(root_fixtures::J1_TEMPLATE, &[]),
        block(
            "wsh(or_d(multi(2,@0,@2),and_v(v:pkh(@1),older(52560))))",
            &[],
        ),
    ];
    let o = create(&three_seat_args(&blocks, &[]));
    code(&o, 8);
    has(&o, "--hot-cold-seed");
    lacks(&o, "card digest:");
    let o = create(&three_seat_args(&blocks, &["--hot-cold-seed"]));
    code(&o, 0);
    has(&o, "`--hot-cold-seed`: seat @0's seed alone spends now");
}

// ---- decode, export, capacity, sorting, upgrade ---------------------------

#[test]
fn fi_shapes_decode_prints_each_shape_and_letters() {
    // Spec L10151–10152: `decode` prints each shape (its display id,
    // template, deltas, anchors and slot table) and the seat letters.
    let card = j4d_card();
    let c = card_of(&card);
    let o = verb("decode", None, &card, &[]);
    code(&o, 0);
    let text = out(&o);
    let ls = lines(&text);
    let shape_1 = J4_SHAPE_1.replace(OLDER, "after(1260000)");
    for (k, t) in [(0, root_fixtures::OH_TEMPLATE.to_owned()), (1, shape_1)] {
        let head = format!("shape {k} (id {})", x(&card, k));
        let at = ls
            .iter()
            .position(|l| *l == head)
            .unwrap_or_else(|| panic!("{head} in:\n{text}"));
        let block: Vec<&str> = ls[at + 1..]
            .iter()
            .take_while(|l| !l.starts_with("shape "))
            .copied()
            .collect();
        assert!(
            block.contains(&format!("template: {t}").as_str()),
            "{block:?}"
        );
        assert!(block.iter().any(|l| l.starts_with("delta: ")), "{block:?}");
        assert!(block.iter().any(|l| l.starts_with("slots (")), "{block:?}");
    }
    let letters: Vec<char> = c
        .seat_letters
        .iter()
        .map(|l| mr_codec::header::letter_char(*l))
        .collect();
    assert_eq!(letters.len(), 3);
    let map = text
        .lines()
        .find(|l| l.starts_with("seat map") || l.starts_with("seat letters"))
        .unwrap_or_else(|| panic!("a seat map line in:\n{text}"));
    for (i, l) in letters.iter().enumerate() {
        assert!(map.contains(&format!("@{i}")) && map.contains(*l), "{map}");
    }
}

#[test]
fn fi_shapes_export_every_shape_ranges_per_shape() {
    // Spec L10155: `export` scans every shape's members, and its recovery
    // ranges run per shape. J4d: shape 0's chains 0 and 1, shape 1's 2 and
    // 3 at epoch 0; at epoch 1 c = 2·(S_total + σ), S_total = 18.
    let card = j4d_card();
    let c = card_of(&card);
    assert_eq!(c.header.s_total(), 18);
    let o = export(&card);
    code(&o, 0);
    let text = out(&o);
    for chain in [0u32, 2, 36, 38] {
        assert!(
            text.contains(&format!("/{chain}/*")),
            "chain {chain} in:\n{text}"
        );
    }
    for k in 0..2 {
        assert!(
            text.lines().any(|l| l.contains("member (1, 0)")
                && l.ends_with(&format!("; shape {k} (id {})", x(&card, k)))),
            "member (1, 0) of shape {k} in:\n{text}"
        );
    }
}

#[test]
fn fi_shapes_capacity_text_per_shape() {
    // Spec L10085–10089: each P_k keeps its cap and the card its 64-chunk
    // cap; `create` refuses past either with the capacity text. Eight
    // shapes over 16 seats, each a chain of 15 single keys and an heir key
    // (16 units, the most a template has) with 31 rows, each adding a wait
    // to every single key: the card exceeds 64 × 45 bytes.
    let mut t = "and_v(v:pkh(@15),older(52560))".to_owned();
    for i in (0..15).rev() {
        t = format!("or_d(pk(@{i}),{t})");
    }
    let t = format!("wsh({t})");
    let rows: Vec<String> = (1..32)
        .map(|r| {
            (0..16)
                .map(|u| {
                    if u == 15 {
                        "keep".to_owned()
                    } else {
                        format!("add-wait:{}", r * 16 + u + 1)
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let rows_file = root_fixtures::write_shapes_file(&(rows.join("\n") + "\n"));
    let blocks: Vec<String> = (0..8)
        .map(|_| format!("template {t}\nslots {rows_file}"))
        .collect();
    let letters: Vec<char> = ('A'..='P').collect();
    let mut j = root_fixtures::j1();
    j.shapes_file = Some(blocks.join("\n\n") + "\n");
    j.seat_map = letters
        .iter()
        .map(char::to_string)
        .collect::<Vec<_>>()
        .join(",");
    j.roles = vec![format!("alice=creator:{}", j.seat_map)];
    j.keys = (0..16usize)
        .map(|i| {
            let seed = root_fixtures::own_seed(letters[i], i, "");
            format!("@{i}={}", root_fixtures::record(&seed, i, N))
        })
        .collect();
    let mut a = j.create_args(NET, false);
    // 8 × 32 slots: S_total's 256 leaves no room.
    a.extend(s(&[
        "--room",
        "0",
        "--reorder-slot",
        "--far-slot",
        "--lockup-slot",
        "--lockup-no-window",
    ]));
    let o = create(&a);
    code(&o, 2);
    has(&o, "header and pad");
    has(&o, "64 × 45");
    lacks(&o, "card digest:");
}

#[test]
fn fi_shapes_create_sorts_keys_branches_and_units() {
    // Spec L10111–10113: `create` sorts `sortedmulti` keys and tap branches
    // into rules 4 and 9's order, renumbers units to tap-leaf order, then
    // numbers local `@j` by first occurrence.
    let blocks = [
        block(root_fixtures::J1_TEMPLATE, &[]),
        block("wsh(sortedmulti(1,@2,@0))", &[]),
        block("tr(@1,{pk(@2),and_v(v:pk(@0),older(52560))})", &[]),
    ];
    // No heir: shape 2's internal key @1 is D's, which spends at once, and
    // the heir guardrail now runs over every shape (final review, WA-C1).
    let o = create(&three_seat_args_roles(
        &blocks,
        &[],
        &["alice=creator:B,C,D"],
    ));
    code(&o, 0);
    let card = card_strings(&o);
    let c = card_of(&card);
    assert_eq!(c.shape_count(), 3);
    // Shape 1: the keys ascend by card seat, local @j by first occurrence.
    assert_eq!(c.shape(1).unwrap().seats(), vec![0, 2]);
    // Shape 2: the branch holding card seat 0 first; @1 the internal key.
    assert_eq!(c.shape(2).unwrap().seats(), vec![1, 0, 2]);
    let d = verb("decode", None, &card, &[]);
    code(&d, 0);
    has(&d, "template: wsh(sortedmulti(1,@0,@2))");
    has(&d, "template: tr(@1,{and_v(v:pk(@0),older(52560)),pk(@2)})");
    // Units in tap-leaf order: shape 2's unit 0 is the leaf holding @0.
    let u = verb("units", Some(2), &card, &[]);
    code(&u, 0);
    let text = out(&u);
    let unit_lines: Vec<&str> = text.lines().filter(|l| l.contains("unit ")).collect();
    assert!(!unit_lines.is_empty(), "{text}");
    assert!(
        unit_lines[0].contains("older(52560)"),
        "unit 0 is the first leaf's: {unit_lines:?}"
    );
}

// ---- `verify` per shape (D3a) ---------------------------------------------

/// A three-shape card over four card seats (shape 0 J1's template on @0,
/// @1; shapes 1 and 2 on @0, @2 and @0, @3), built by the codec; shape
/// `dup`'s slot table holds two equal rows, which owner policy refuses
/// (`create` never writes it), so the recovery verbs warn.
fn codec_card(dup: Option<usize>, fingerprints: bool) -> (Vec<String>, Vec<Seed>) {
    use mr_codec::corpus_m10a::SeedSpec;
    use mr_codec::eval::{EpochAxis, Row};
    use mr_codec::header::{Header, SeatMap, ShapeHeader, SlotTable};
    use mr_codec::rows::Preset;
    let owners: Vec<Seed> = (0..4u8)
        .map(|i| SeedSpec::tag(4 + i, "fi4").seed().expect("seed"))
        .collect();
    let local = |t: &str, seats: &[u8]| {
        let mut d = mr_codec::corpus_m6::keyless(t);
        d.tlv.fingerprints = fingerprints.then(|| {
            seats
                .iter()
                .enumerate()
                .map(|(j, &s)| {
                    (
                        j as u8,
                        owners[usize::from(s)].master_fingerprint().to_bytes(),
                    )
                })
                .collect()
        });
        mr_codec::card::with_convention_seat_paths(&d, seats, None, N).expect("paths")
    };
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
    let ds = [local(t, &[0, 1]), local(t, &[0, 2]), local(t, &[0, 3])];
    let units =
        |d: &md_codec::Descriptor| mr_codec::walk::unit_walk(d).expect("walk").units.len() as u8;
    let table = |k: usize| -> (u8, SlotTable) {
        if dup == Some(k) {
            let r = "keep off".parse::<Row>().expect("row");
            (3, SlotTable::Rows(vec![r.clone(), r]))
        } else {
            (1, SlotTable::Preset(Preset::None.id()))
        }
    };
    let shape = |k: usize, mapping: &[u8]| {
        let (slots, table) = table(k);
        ShapeHeader {
            axis: EpochAxis::none(),
            units: units(&ds[k]),
            slots,
            table,
            own_wallet: None,
            n: ds[k].n,
            mapping: mapping.to_vec(),
        }
    };
    let (slots, t0) = table(0);
    let h = Header {
        axis: EpochAxis::none(),
        horizon: None,
        units: units(&ds[0]),
        slots,
        table: t0,
        own_wallet: None,
        seat_map: SeatMap::from_letters(owners.iter().map(Seed::letter).collect()),
        bundle: None,
        path_convention: true,
        rounds: None,
        more_shapes: vec![shape(1, &[0, 2]), shape(2, &[0, 3])],
        room: 0,
        link: None,
        shape0_mapping: None,
    };
    let strings = mr_codec::chunked::encode_card_shapes(&h, &ds, N).expect("K = 3 card");
    (strings, owners)
}

fn verify_card(dup: Option<usize>) -> (Vec<String>, Vec<String>) {
    let (strings, owners) = codec_card(dup, true);
    let records = (0..4u8)
        .map(|i| {
            let p = mr_codec::card::convention_path(i, 0, N).expect("path");
            let path = mr_codec::card::path_text(&p);
            let dp: bitcoin::bip32::DerivationPath = path.parse().expect("path");
            let xpub = owners[usize::from(i)].xpub_at(&dp, N).expect("xpub");
            format!(
                "[{}/{}]{xpub}",
                owners[usize::from(i)].master_fingerprint(),
                path.trim_start_matches("m/")
            )
        })
        .collect();
    (strings, records)
}

fn verify(dup: Option<usize>) -> Output {
    let (card, records) = verify_card(dup);
    let mut rest = vec!["--keys".to_owned()];
    rest.extend(records);
    verb("verify", None, &card, &rest)
}

/// The owner-policy warnings of `o`'s stderr.
fn policy_warnings(o: &Output) -> Vec<String> {
    err(o)
        .lines()
        .filter(|l| l.contains("owner policy, which `create` refuses"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn fi_verify_warns_per_shape_only_shape_1_trips() {
    // Spec §6 L18349 (D3a, owner "Warn per shape"): `verify` runs the
    // owner-policy warnings over every shape.
    let o = verify(Some(1));
    code(&o, 0);
    assert_eq!(policy_warnings(&o).len(), 1, "{}", err(&o));
    assert!(policy_warnings(&verify(None)).is_empty());
}

#[test]
fn fi_verify_warns_per_shape_only_shape_2_trips() {
    let o = verify(Some(2));
    code(&o, 0);
    assert_eq!(policy_warnings(&o).len(), 1, "{}", err(&o));
}

#[test]
fn fi_verify_one_shape_card_output_byte_unchanged() {
    // D3a (guard): on a K = 1 card `verify`'s output is HEAD's, byte for
    // byte (ids masked).
    let card = j1_card();
    let mut j = root_fixtures::j1();
    j.keys_from_children(N, "");
    let mut rest = vec!["--keys".to_owned()];
    rest.extend(
        j.keys
            .iter()
            .map(|k| k.split_once('=').map_or(k.clone(), |(_, r)| r.to_owned())),
    );
    let o = verb("verify", None, card, &rest);
    code(&o, 0);
    let c = card_of(card);
    let mask = |t: String| {
        t.replace(&c.set_id().to_hex(), "<set id>")
            .replace(&c.digest().to_hex(), "<digest>")
    };
    // J1 re-pin (AT1, plan P.6): the room line, right after the digest.
    let at1 = "this set may have addenda: 16 slots of room are free; an addendum card, if one exists, names set <set id>; keep every card of this set together in every kit and give each to `mr` with `--card`\n";
    let want = VERIFY_J1_STDOUT.replacen(
        "card digest: <digest>\n",
        &format!("card digest: <digest>\n{at1}"),
        1,
    );
    // J1 re-pin (AT11, plan P.6): the seat-and-shape lines, right after the
    // per-seat report.
    let at11 = "seat @0 (letter B): sits in shape 0\nseat @1 (letter D): sits in shape 0\n";
    let want = want.replacen(
        "verify: passed, but",
        &format!("{at11}verify: passed, but"),
        1,
    );
    assert_eq!(mask(out(&o)), want);
}

/// `verify --keys` of J1's card (its fixture keys, testnet) at HEAD
/// `7bef1ca8`, copied as a literal, the set id and digest masked. W-14 stage
/// 1: walk 2b moves FX1's D, so the policy id and both seat checks are the
/// stage 1 code's, measured from this test's own output (the spec prints
/// none of them); every other byte is `7bef1ca8`'s.
const VERIFY_J1_STDOUT: &str = r#"set id: <set id>
card digest: <digest>
(0, 0) policy id: cdffad4f9361bc75c24d33a1bf7a1b22
own wallet: none (the card has no own-wallet field)
record 1 → seat @0, sc:109e-3326-57ed-2ff5-0586-3eb2-c600-eb72
record 2 → seat @1, sc:9e20-4507-268e-b676-ff4c-8930-c3c7-09fe
seat @0: filled by record 1, sc:109e-3326-57ed-2ff5-0586-3eb2-c600-eb72 (nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes or bag sheet give for set <set id>, seat @0, or compare this seat check with the seat holder's before any deposit)
seat @1: filled by record 2, sc:9e20-4507-268e-b676-ff4c-8930-c3c7-09fe (nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes or bag sheet give for set <set id>, seat @1, or compare this seat check with the seat holder's before any deposit)
verify: passed, but seats @0, @1 are only filled: nothing on this card ties their keys to this wallet; compare their seat checks with their holders', and give your kit notes' `--seat-check` values for them, or, for extra plates, the values on their labels (if they give none, the values `mr verify` with those seats' seeds prints on their seed lines, or on their device records' lines (where this card declares no master fingerprint for a seat, only the device record this kit keeps for it, never a new export: nothing checks a new export's passphrase there, and a wrong one gives another key that its own value ties); for a sealed or executor-mode heir's seat, the seat check printed by `mr verify MR1_CARD --network testnet --seeds - --keys KIT_PLATES "HEIR_RECORD"` (at its seeds prompt, KIT_SEEDS; HEIR_RECORD the record form of the xpub on the heir's seat-key line, brought from the heir's kit, and KIT_SEEDS and KIT_PLATES this kit's seeds and plates), or re-minted kit notes; a line with no fingerprint, on a card made with `--no-fingerprints`, gives the record `[00000000/PATH]XPUB`, 00000000 standing for the missing fingerprint)
"#;

// ---- gaps the first FI-4 build left: shape 0 only on a K >= 2 card --------

#[test]
fn fi_shapes_export_next_target_per_shape() {
    // Spec L10154–10156: `export` scans every shape's members, and its
    // recovery ranges run per shape. A `--next` member target (e, s) names
    // that member of every shape that has it, so an heir sweeping a shape-1
    // member gets shape 1's descriptors (J4: shape 0 and shape 1 each have
    // member (0, 0)).
    let card = j4_card();
    let ids = [x(card, 0), x(card, 1)];
    let d8 = card_of(card).digest().to_hex();
    let mut rest = s(&["--next", &format!("0:{}:0/0", &d8[..8])]);
    rest.extend(seeds_bd());
    let o = verb("export", None, card, &rest);
    code(&o, 0);
    let text = out(&o);
    for (k, id) in ids.iter().enumerate() {
        assert!(
            text.lines().any(|l| l.starts_with("member (0, 0)")
                && l.ends_with(&format!("; shape {k} (id {id})"))),
            "member (0, 0) of shape {k} in:\n{text}"
        );
    }
    // The chains: shape 0's (0, 0) is chain 0, shape 1's chain 2.
    for chain in [0u32, 2] {
        assert!(
            text.contains(&format!("/{chain}/*")),
            "chain {chain}:\n{text}"
        );
    }
}

#[test]
fn fi_shapes_export_stem_per_shape() {
    // Spec L10154–10156 and plan D9 (a): the `stem:` line of a labelled
    // seating is a runnable `mr member` command, so on a card of K >= 2
    // shapes it is printed once per shape, each with ` --shape <k>`; the
    // K = 1 line is unchanged (`m12_export_seating_labels`). Seat @0's
    // letter is held by two seeds (no fingerprints), so there are 2
    // seatings.
    use mr_codec::corpus_m10a::SeedSpec;
    let (card, owners) = codec_card(None, false);
    let alt = SeedSpec::tag(4, "fi4-alt").seed().expect("seed");
    let words: Vec<String> = owners
        .iter()
        .chain(std::iter::once(&alt))
        .map(|sd| sd.words_text().to_string())
        .collect();
    let mut rest = s(&["--epochs", "0..0", "--no-child-discovery", "--seeds"]);
    rest.push(words.join(","));
    rest.push("--accept-unconfirmed-seeds".to_owned());
    let o = verb("export", None, &card, &rest);
    code(&o, 0);
    has(&o, W6);
    let text = out(&o);
    assert!(text.contains("seating 2 of 2"), "{text}");
    let stems: Vec<&str> = text
        .lines()
        .filter(|l| l.trim_start().starts_with("stem: "))
        .collect();
    assert_eq!(stems.len(), 6, "2 seatings x 3 shapes: {stems:?}");
    for (i, l) in stems.iter().enumerate() {
        let k = i % 3;
        assert!(
            l.contains(&format!("mr member MR1_CARD --shape {k} --network ")),
            "{l}"
        );
    }
}

#[test]
fn fi_shapes_create_signer_prints_per_shape() {
    // Spec §6 L18349 ("Every guardrail below runs per shape") and plan D9
    // (b): `create`'s signer lines are printed per shape; a later shape's
    // are named `shape <k>: ` and in card seats, as its cost lines are.
    // J4: shape 0 has 2 keys, shape 1 has 3.
    let text = out(j4d_create());
    code(j4d_create(), 0);
    assert!(
        text.lines().any(|l| l == "the policy has 2 keys"),
        "shape 0's line:\n{text}"
    );
    assert!(
        text.lines().any(|l| l == "shape 1: the policy has 3 keys"),
        "shape 1's line:\n{text}"
    );
    // K = 1: one line, bare.
    let g = out(&create(&create_args(root_fixtures::j1d())));
    assert_eq!(g.matches("the policy has").count(), 1, "{g}");
    assert!(!g.contains("shape 0: the policy has"), "{g}");
}

/// Two shapes over card seats B, D, B: seats @0 and @2 are one seed (the
/// letter B), co-required in shape 1's `multi(2,@0,@2)` only.
fn same_seed_shape_1_args() -> Vec<String> {
    let blocks = [
        block(root_fixtures::J1_TEMPLATE, &[]),
        block("wsh(multi(2,@0,@2))", &[]),
    ];
    let mut j = root_fixtures::j1();
    j.shapes_file = Some(blocks.join("\n\n") + "\n");
    j.seat_map = "B,D,B".into();
    j.roles = s(&["alice=creator:B,D", "bob=heir:D"]);
    let mut a = create_args(j);
    // The card-wide hot/cold-seed guardrail (spec §6) is not under test.
    a.push("--hot-cold-seed".to_owned());
    a
}

#[test]
fn fi_shapes_create_same_seed_guard_and_quorum_per_shape() {
    // Spec §6 L18349 ("every guardrail runs per shape, against that
    // shape's own slot 0"): the same-seed guardrail (refusal, `--same-seed`
    // to accept) and the same-seed quorum line run on shape 1 as on shape
    // 0, in card seats.
    let a = same_seed_shape_1_args();
    let o = create(&a);
    code(&o, 8);
    has(&o, "seats @0 and @2 hold one seed");
    lacks(&o, "card digest:");
    let mut b = a.clone();
    b.push("--same-seed".to_owned());
    let o = create(&b);
    code(&o, 0);
    let e = err(&o);
    assert!(
        e.lines()
            .any(|l| l.contains("shape 1: seats @0 and @2 hold one seed")
                && l.contains("inside one multi fragment")),
        "{e}"
    );
    assert!(
        e.lines()
            .any(|l| l.contains("shape 1: seats @0 and @2 hold one seed")
                && l.contains("which alone meets the quorum @0 + @2")),
        "{e}"
    );
}

#[test]
fn fi_shapes_units_shape_flag_with_template_refused() {
    // Spec L10153: `units` takes `--shape k`, which picks a shape of a
    // card. A template (or an md1) is no card: `--shape` is refused with a
    // usage error, not ignored.
    let o = verb("units", Some(1), &s(&[root_fixtures::J1_TEMPLATE]), &[]);
    code(&o, 2);
    assert!(out(&o).is_empty(), "{}", out(&o));
    has(&o, "`--shape` picks a shape of an mr1 card");
    // The card path still honours it.
    code(&verb("units", Some(1), j4_card(), &[]), 0);
}

#[test]
fn fi_shapes_upgrade_room_non_convention_md1_refused() {
    // Spec §3 *Verbs* (build readings of fold I, item (11)): "`--room` on
    // an md1 card without the path convention is refused", usage (exit 2),
    // before anything is encoded; canonical rule 2 (the shape table's room
    // needs the path convention).
    let o = Up::new(crate::m13b_common::OH).with(&["--room", "4"]).run();
    code(&o, 2);
    lacks(&o, "card digest:");
    has(&o, "`--room` needs the path convention");
    // Without `--room`, the same md1 upgrades.
    code(&Up::new(crate::m13b_common::OH).run(), 0);
}

// ---- FIX xr create shapes (xhigh review s14 C-1 with Q1, I-1, I-2) --------

/// The `card digest:` line's value.
fn digest_line(text: &str) -> String {
    text.lines()
        .find_map(|l| l.strip_prefix("card digest: "))
        .expect("a card digest line")
        .to_owned()
}

/// J1 (testnet) with `file` as its `--shapes` file, typed `@0` and `@1`'s
/// keys swapped when `swap` (typed @1 is then stored seat 0, first
/// occurrence, and its key is the record at seat 0's path).
fn j1_shapes(file: &str, swap: bool) -> Journey {
    let mut j = root_fixtures::j1();
    j.shapes_file = Some(file.to_owned());
    j.keys_from_children(N, "");
    if swap {
        j.keys = j
            .keys
            .iter()
            .map(|k| match k.split_once('=') {
                Some(("@0", r)) => format!("@1={r}"),
                Some(("@1", r)) => format!("@0={r}"),
                _ => k.clone(),
            })
            .collect();
    }
    j
}

#[test]
fn fi_shapes_remint_file_runs_as_printed() {
    // Spec §7 *Re-mint lines on a shapes or root-mode card*: the re-mint
    // sheet's shapes file is printed "every block verbatim", so `create`
    // given it as printed mints the same card; here a one-block file whose
    // shape 0 is typed out of first-occurrence order.
    let t0 = "wsh(or_d(pk(@1),and_v(v:pkh(@0),older(52560))))";
    let file = format!("template {t0}\nslots none\n");
    let j = j1_shapes(&file, true);
    let o = run_with_stdin(&j.create_args(NET, false), DEV);
    code(&o, 0);
    let text = out(&o);
    let ls: Vec<&str> = text.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.trim_start().starts_with("the shapes file, in full"))
        .expect("the re-mint sheet's shapes file");
    // Kit notes print at 4 spaces, the file's lines 2 more; a blank line of
    // the file is a note of its own.
    let mut sheet = String::new();
    for l in &ls[at + 1..] {
        let l = l.strip_prefix("    ").unwrap_or(l);
        if l.is_empty() {
            sheet.push('\n');
            continue;
        }
        let Some(b) = l.strip_prefix("  ") else { break };
        sheet.push_str(b);
        sheet.push('\n');
    }
    assert_eq!(
        sheet, file,
        "the sheet's shapes file is not the file as given"
    );
    // The sheet in the heir's bag prints the same file.
    let bag: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("  sheet in the bag: "))
        .collect();
    let at = bag
        .iter()
        .position(|l| l.starts_with("the shapes file, in full"))
        .expect("the bag sheet's shapes file");
    let mut bag_file = String::new();
    for l in &bag[at + 1..] {
        if l.is_empty() {
            bag_file.push('\n');
            continue;
        }
        let Some(b) = l.strip_prefix("  ") else { break };
        bag_file.push_str(b);
        bag_file.push('\n');
    }
    assert_eq!(
        bag_file, file,
        "the bag sheet's shapes file is not the file as given"
    );
    // `create` given the sheet's file as printed mints the same card.
    let mut again = j.clone();
    again.shapes_file = Some(sheet);
    let o2 = run_with_stdin(&again.create_args(NET, false), DEV);
    code(&o2, 0);
    assert_eq!(digest_line(&out(&o2)), digest_line(&text));
}

#[test]
fn fi_shapes_block_slots_classic_warns_of_repeats() {
    // Spec §5b: a `--shapes` block's `slots classic` warns as `--preset
    // classic` does, naming `slots none` and `slots FILE`, prefixed
    // `shape <k>: ` on a card of two or more shapes.
    let t0 = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
    let t1 = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(60000))))";
    let run = |file: String| {
        let j = j1_shapes(&file, false);
        run_with_stdin(&j.create_args(NET, false), DEV)
    };
    // One shape.
    let o = run(format!("template {t0}\nslots classic\n"));
    code(&o, 0);
    has(
        &o,
        "warning: `slots classic` repeats rows on this template: slot 16 repeats slot 15;",
    );
    has(
        &o,
        "`slots none` gives one slot, and `slots FILE` a table whose rows differ",
    );
    lacks(&o, "`--preset none`");
    // Shape 0 of two.
    let o = run(format!(
        "template {t0}\nslots classic\n\ntemplate {t1}\nslots none\n"
    ));
    code(&o, 0);
    has(
        &o,
        "warning: shape 0: `slots classic` repeats rows on this template: slot 16 repeats slot 15;",
    );
    // Shape 1 of two.
    let o = run(format!(
        "template {t0}\nslots none\n\ntemplate {t1}\nslots classic\n"
    ));
    code(&o, 0);
    has(
        &o,
        "warning: shape 1: `slots classic` repeats rows on this template: slot 16 repeats slot 15;",
    );
    lacks(&o, "warning: `--preset classic`");
    // A carry-over successor (S of N, no `--shapes`) whose block 0, or whose
    // block 1, has `slots classic` prints no such warning, as before.
    for which in 0..2 {
        use crate::fj1_common::{
            N_BLOCKS, N_ROLES, create_output, key, made_from, roles, s_args, shapes,
        };
        let c = |i: usize| format!("template {}\nslots classic", N_BLOCKS[i]);
        let (x0, x1) = if which == 0 {
            (
                "template wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:pk(@2),older(52560)))))\nslots classic".to_string(),
                N_BLOCKS[1].to_owned(),
            )
        } else {
            (N_BLOCKS[0].to_owned(), c(1))
        };
        let mut a = s(&[
            "--shapes",
            &shapes(&[&x0, &x1]),
            "--seat-map",
            "B,C,F",
            "--keys",
        ]);
        a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
        a.extend(roles(&N_ROLES));
        a.push("--hot-cold-seed".to_owned());
        let n = made_from(&a, &create_output(&a));
        let o = create_output(&s_args(&n, &s(&["--no-other-addenda"]), "bob=heir:C", &[]));
        code(&o, 0);
        lacks(&o, "`slots classic` repeats rows");
    }
}

#[test]
fn fi_shapes_block_0_out_of_order_refused_with_later_blocks() {
    // Spec §3 *Shapes* (FIX xr create shapes item 2, Q1): on a first card a
    // `--shapes` file of two or more blocks whose block 0 is out of
    // first-occurrence order is refused; a one-block file is renumbered as
    // before.
    let t0 = "wsh(or_d(pk(@1),and_v(v:pkh(@0),older(52560))))";
    let t1 = "wsh(or_d(pk(@1),and_v(v:pkh(@0),older(60000))))";
    let two = format!("template {t0}\nslots none\n\ntemplate {t1}\nslots none\n");
    let j = j1_shapes(&two, true);
    let o = run_with_stdin(&j.create_args(NET, false), DEV);
    code(&o, 2);
    has(
        &o,
        "mr: `--shapes` block 0 is the card's shape 0, which must use exactly @0 … @1 in order of first occurrence when later blocks follow (§3 *Shapes*); this block reads @1, @0: number the seats again so that block 0 reads @0 … @1 in that order, and give every later block and every `@j` of the command (`--keys`, `--round`, `--word1`, `--hot`, `--accept-typed-letter`) the same number for the same seat",
    );
    lacks(&o, "card digest:");
    // One block: renumbered by first occurrence, as before.
    let j = j1_shapes(&format!("template {t0}\nslots none\n"), true);
    let o = run_with_stdin(&j.create_args(NET, false), DEV);
    code(&o, 0);
    has(&o, "(typed @1)");
}

#[test]
fn api_member_policy_shape_one_matches_cli() {
    // API §3.12: shape 1 of the J4 card through `Seating::bip388_policy_shape`,
    // the call's stdout and stderr equal `mr member --shape 1 … --as policy`'s.
    use mr_codec::api::{self, MemberRequest, ScriptedIo, SeedRequest, TipRequest};
    let card = j4_card();
    let o = member(Some(1), card, &["--as", "policy"]);
    code(&o, 0);
    let mut seeds = SeedRequest::default();
    seeds.seeds = vec![seeds_bd().pop().expect("the seeds value")];
    let req = MemberRequest {
        card: card.to_vec(),
        shape: Some(1),
        epoch: 0,
        slot: 0,
        tip: TipRequest {
            height: 1_000_000,
            time: 1_900_000_000,
            accept_tip: false,
        },
        seeds,
        ..Default::default()
    };
    let got = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || api::member_policy(req, N, &mut ScriptedIo::new("")))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(got.code(), 0);
    assert_eq!(out(&o), got.stdout());
    assert_eq!(err(&o), got.stderr().as_str());
    let value = got.result.unwrap().1.expect("the policy");
    assert_eq!(
        value.desc_template,
        "wsh(or_d(pk(@0/<2;3>/*),or_i(and_v(v:pkh(@1/<2;3>/*),older(52560)),pk(@2/<2;3>/*))))"
    );
    let text = out(&o);
    assert_eq!(value.keys_info.len(), 3);
    for (i, k) in value.keys_info.iter().enumerate() {
        let line = format!("policy key @{i}: {k}");
        assert!(text.lines().any(|l| l == line), "{line}\n{text}");
    }
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
