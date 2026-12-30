//! Rows of the errata E181 to E193 (TRACE section "Kits, pages, export and
//! repair"): the yearly move, the wallets of later epochs without `mr`, who
//! can spend without the creator, the heir file's limits, the version 0 PSBT,
//! the page "An heir spending", the extras' place, `repair`'s warning, a
//! height and a date that change places, and the lines beside them.

use std::process::Output;

use crate::e105_exit_codes::{flip, vector_chunks};
use crate::e163_items::{for_spend, one_owner, step_3};
use crate::fj1_common::*;
use crate::fj2_common::{
    child_of_words, create_in, fx, fx_stdin, procedure_page, ra, ra_args, rn, rn_args, root_stdin,
    root_with_letters,
};
use crate::fj3_common::{err_lines, g_replace, k_at72, out_lines};
use crate::m13a_common::{self, record_of as record_in, run_with_stdin, seed_in};
use crate::printed_roads::{remint, sheet_flags, sheet_note};
use crate::root_fixtures::{FX1, write_shapes_file};
use mr_codec::lost_text::yearly_move;
use mr_codec::seeds::SeedLanguage;

/// The stdout and stderr of a card's run, one text.
fn both(m: &Made) -> String {
    format!("{}\n{}", m.stdout, m.stderr)
}

/// `t` with every run of blanks one space.
fn squeezed(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A folder of this test's own under the target directory, empty.
fn folder(name: &str) -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("e181-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    d
}
// ---- errata E181: the yearly move -----------------------------------------

/// The yearly line of kit `name`, if it has one.
fn yearly(m: &Made, name: &str) -> Option<String> {
    let v: Vec<String> = m
        .notes(name)
        .into_iter()
        .filter(|l| l.starts_with("Yearly: move your coins "))
        .collect();
    assert!(v.len() < 2, "{v:#?}");
    v.into_iter().next()
}

/// The yearly line's command on `m` at (h, t), `k` for its `K`.
fn yearly_run(m: &Made, line: &str, k: usize, h: i64, t: i64) -> Output {
    let a = fill(
        &span_args(line, "mr current "),
        &[
            ("MR1_CARD", m.strings.clone()),
            ("K", s(&[&k.to_string()])),
            ("H", s(&[&h.to_string()])),
            ("T", s(&[&t.to_string()])),
        ],
    );
    run(&a)
}

#[test]
fn e181_creator_kit_says_move_yearly() {
    let m = n();
    let tail = |m: &Made, k: usize| {
        let v = without_refuges(&m.notes("alice"));
        v[v.len() - k..].to_vec()
    };
    let line = yearly_move(NET, 2);
    let end = tail(&m, 3);
    assert_eq!(end[..2], [k_at72().to_owned(), line.clone()]);
    holds(&end[2], "journal is kept with ");
    let end = tail(&n_room0(), 2);
    assert_eq!(end[0], line);
    holds(&end[1], "journal is kept with ");
    for name in ["bob", "carol"] {
        assert_eq!(yearly(&m, name), None);
    }
    // The text, word for word, on this card of two shapes.
    assert_eq!(
        line,
        "Yearly: move your coins before an heir or a co-signer can spend them without you; `mr` does not remind you. Run `mr current MR1_CARD --shape K --network testnet --height H --time T --lead 2y` once for each shape K from 0 to 1 with this card, until a successor card replaces it (an addendum does not: its own kit notes have this line where it needs one); H and T are the tip's `blocks` and `mediantime` from `bitcoin-cli getblockchaininfo`. Send every coin of this card at an older epoch than the one it names to a new address of that epoch (`mr address`). Where it says that a path opens so many blocks or days after each deposit, send each coin to a new address before half of that time has passed"
    );
    // Its command, as printed, for each shape.
    let (h, t) = crate::m11_common::TIP;
    for k in [0, 1] {
        let o = yearly_run(&m, &line, k, h, t);
        exit(&o, 0);
        holds(&out(&o), &format!("shape {k} (id "));
        lacks(&out(&o), &format!("shape {} (id ", 1 - k));
        if k == 1 {
            holds(&out(&o), " after each deposit confirms");
        }
    }
}

#[test]
fn e181_the_line_names_a_later_epoch_as_time_passes() {
    // One shape with epochs: the command has no `--shape`, and two steps
    // later it names a later epoch, whose address `mr address` gives.
    let m =
        one_owner("wsh(or_d(pk(@0),and_v(v:multi(1,@1,@2),after(1260000))))\ndelta-blocks 52560");
    let line = yearly(&m, "alice").expect("the line");
    assert_eq!(line, yearly_move(NET, 1));
    holds(
        &line,
        "Run `mr current MR1_CARD --network testnet --height H --time T --lead 2y` with this card, until ",
    );
    let (h, t) = crate::m11_common::TIP;
    let epoch = |o: &Output| -> u64 {
        exit(o, 0);
        let l = out_lines(o)
            .into_iter()
            .find_map(|l| l.strip_prefix("slot 0: epoch ").map(str::to_owned))
            .unwrap_or_else(|| panic!("no epoch in:\n{}", all(o)));
        l.parse().expect("a number")
    };
    let first = epoch(&yearly_run(&m, &line, 0, h, t));
    let (h2, t2) = (1_260_000 + 52_560, t + 600 * (1_260_000 + 52_560 - h));
    let later = epoch(&yearly_run(&m, &line, 0, h2, t2));
    assert!(later > first, "{first} {later}");
    let o = Cmd::new("address")
        .card(&m)
        .net()
        .with(&["--epoch", &later.to_string(), "--slot", "0", "--index", "0"])
        .with(&["--height", &h2.to_string(), "--time", &t2.to_string()])
        .seeds(&[words('B', 0)])
        .keys(&[m.plate(1), m.plate(2)])
        .checks(&m.seat_checks("alice"))
        .go();
    exit(&o, 0);
    address_of(&o);
}

#[test]
fn e181_an_addendum_has_a_line_of_its_own() {
    // Each card's kit notes speak of that card: the addendum's line runs on
    // the addendum alone.
    let n = n();
    let mut a = a_args(&n, &["--hot-cold-seed"]);
    let at = a.iter().position(|x| x == "--shapes").expect("--shapes");
    a[at + 1] = shapes(&["wsh(or_d(pk(@0),and_v(v:pk(@3),older(20000))))"]);
    let m = create(&a);
    let line = yearly(&m, "alice").expect("the line");
    assert_eq!(line, yearly_move(NET, 1));
    let (h, t) = crate::m11_common::TIP;
    let o = yearly_run(&m, &line, 0, h, t);
    exit(&o, 0);
    holds(&out(&o), "20,000 blocks");
    // Fixture A's one path needs alice: her kit has no line.
    assert_eq!(yearly(&crate::fj1_common::a(&n), "alice"), None);
}

#[test]
fn e181_no_line_without_a_later_path() {
    // Every path is open today; a later path that needs the creator; a
    // creator with no seat.
    for block in [
        "wsh(multi(2,@0,@1,@2))",
        "wsh(or_i(and_v(v:pk(@0),older(1000)),multi(2,@1,@2)))",
    ] {
        let m = one_owner(block);
        assert_eq!(yearly(&m, "alice"), None, "{block}");
    }
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))"]),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0)]);
    let with = |creator: &str| {
        let mut a = a.clone();
        a.extend(roles(&[creator, "bob=cosigner:B", "carol=heir:C"]));
        create(&a)
    };
    assert_eq!(yearly(&with("alice=creator"), "alice"), None);
    assert!(yearly(&with("alice=creator:B"), "alice").is_some());
}
// ---- errata E182: the wallets of later epochs without `mr` ----------------

/// The "without `mr`" lines of alice's kit notes.
fn by_hand(m: &Made) -> Vec<String> {
    m.notes("alice")
        .into_iter()
        .filter(|l| l.starts_with("without `mr`, shape "))
        .collect()
}

/// The text of `l` between `a` and the next `b`.
fn between<'a>(l: &'a str, a: &str, b: &str) -> &'a str {
    let i = l.find(a).unwrap_or_else(|| panic!("no {a:?} in {l}")) + a.len();
    let j = l[i..].find(b).unwrap_or_else(|| panic!("no {b:?} in {l}"));
    &l[i..i + j]
}

/// `text` with each number after `head` passed through `f`.
fn numbers(text: &str, head: &str, f: impl Fn(i64) -> String) -> String {
    let mut parts = text.split(head);
    let mut out_ = parts.next().expect("a part").to_owned();
    for p in parts {
        let n = p.chars().take_while(char::is_ascii_digit).count();
        out_.push_str(head);
        out_.push_str(&f(p[..n].parse().expect("a number")));
        out_.push_str(&p[n..]);
    }
    out_
}

/// The addresses of the receive and change chains that the line `l` gives for epoch `e` and
/// slot `slot`, from its own words and the seats' records alone.
fn from_line(l: &str, records: &[String], e: i64, slot: i64) -> Vec<String> {
    let c: i64 = l
        .split_once(", C = ")
        .and_then(|(_, x)| x.split([';', '(']).next())
        .expect("C")
        .trim()
        .split(" + ")
        .map(|x| match x.split_once(" × ") {
            Some((k, "E")) => k.parse::<i64>().expect("a number") * e,
            Some((k, "S")) => k.parse::<i64>().expect("a number") * slot,
            _ => x.parse().expect("a number"),
        })
        .sum();
    let step = |what: &str| {
        l.split("; add ").skip(1).find_map(|x| {
            let (d, rest) = x.split_once(" × E to every ").expect("a step");
            rest.starts_with(what)
                .then(|| d.parse::<i64>().expect("a number"))
        })
    };
    let (height, time) = (step("height in an `after()`"), step("time in an `after()`"));
    let open = l.contains("but leave `after(1)` and `after(500000000)` as they are");
    let script = numbers(between(l, ": `", "`"), "after(", |v| {
        let d = if v < 500_000_000 { height } else { time };
        let v = match v {
            1 | 500_000_000 if open => v,
            v => v + d.unwrap_or(0) * e,
        };
        v.to_string()
    });
    (c..c + 2)
        .map(|c| {
            let mut t = numbers(&script, "@", |i| format!("<{i}>"));
            for (i, r) in records.iter().enumerate() {
                t = t.replace(&format!("@<{i}>"), &format!("{r}/{c}/*"));
            }
            if t.contains("UNSPENDABLE(liana)") {
                t = t.replace(
                    "UNSPENDABLE(liana)",
                    &format!("{}/{c}/*", liana(l, records)),
                );
            }
            addresses(&t)
        })
        .collect()
}

/// The `UNSPENDABLE(liana)` key by the line's words.
fn liana(l: &str, records: &[String]) -> bitcoin::bip32::Xpub {
    use bitcoin::hashes::{Hash, sha256};
    let mut keys = Vec::new();
    for x in l
        .rsplit("in this order: ")
        .next()
        .expect("seats")
        .split(", ")
    {
        let i: usize = x
            .strip_prefix('@')
            .expect("a seat")
            .parse()
            .expect("a seat");
        keys.extend_from_slice(&account_key(&records[i]).key[32..]);
    }
    bitcoin::bip32::Xpub {
        network: bitcoin::NetworkKind::Test,
        depth: 0,
        parent_fingerprint: Default::default(),
        child_number: bitcoin::bip32::ChildNumber::from(0),
        public_key: between(l, "its public key is ", ",")
            .parse()
            .expect("a key"),
        chain_code: sha256::Hash::hash(&keys).to_byte_array().into(),
    }
}

/// The first two addresses of the descriptor `d`: `mr` writes a seat's xpub
/// from the card, which keeps no parent fingerprint, so the texts differ.
fn addresses(d: &str) -> String {
    let d: miniscript::Descriptor<miniscript::DescriptorPublicKey> =
        d.parse().unwrap_or_else(|e| panic!("{d}: {e}"));
    [0, 1]
        .map(|i| {
            d.derive_at_index(i)
                .expect("an index")
                .address(bitcoin::Network::Testnet)
                .expect("an address")
                .to_string()
        })
        .join(" ")
}

/// A card with a root of letters B, C and D: `head` its template or
/// `--shapes` arguments, `map` the letters of the card's seats in order.
struct Rooted {
    m: Made,
    words: String,
}

fn rooted(head: &[&str], map: &str) -> Rooted {
    rooted_at(head, map, &[0, 1, 2])
}

/// [`rooted`], the card's seat i being the template's typed `@<typed[i]>`.
fn rooted_at(head: &[&str], map: &str, typed: &[u8]) -> Rooted {
    let words = root_with_letters("BCD");
    let mut a = s(head);
    a.extend(s(&["--root", "-", "--root-first-card", "--seat-map", map]));
    a.push("--keys".to_owned());
    for (i, l) in map.split(',').enumerate() {
        let l = l.chars().next().expect("a letter");
        let seat = u8::try_from(i).expect("a seat");
        a.push(format!(
            "@{}={}",
            typed[i],
            record_at(&child_of_words(&words, l), seat, 0)
        ));
    }
    let mut rs = vec!["alice=creator:B", "bob=heir:C"];
    if map.contains('D') {
        rs.push("carol=heir:D");
    }
    a.extend(roles(&rs));
    a.push("--hot-cold-seed".to_owned());
    let m = create_in(&a, &root_stdin(&words));
    Rooted { m, words }
}

/// Compares every printed slot of `x` at epochs 0, 1 and 3 with `mr member`;
/// returns the slots with a rule and those only `mr` gives.
fn compare(x: &Rooted) -> (usize, usize) {
    let m = &x.m;
    // The seats as the notes list them: number, letter, origin path.
    let mut records = Vec::new();
    let mut seeds = Vec::new();
    for l in m.notes("alice") {
        let Some(p) = l
            .strip_prefix("seat @")
            .filter(|l| l.contains("): origin path "))
        else {
            continue;
        };
        let i: usize = p
            .split(' ')
            .next()
            .expect("a seat")
            .parse()
            .expect("a seat");
        assert_eq!(i, records.len(), "the seats in order");
        let letter = between(p, "letter ", ")").chars().next().expect("a letter");
        let path = p.rsplit("origin path ").next().expect("a path");
        let child = child_of_words(&x.words, letter);
        records.push(record_in(&child, path, NET));
        seeds.push(child.words_text().to_string());
    }
    let ls = by_hand(m);
    assert!(!ls.is_empty(), "no line in:\n{}", m.stdout);
    let (mut ruled, mut only) = (0, 0);
    for l in &ls {
        let shape = between(l, "shape ", ",");
        let slots: Vec<i64> = between(l, ", slot", ": ")
            .trim_start_matches('s')
            .split(',')
            .map(|x| x.trim().parse().expect("a slot"))
            .collect();
        if l.contains("only `mr` gives these wallets") {
            only += slots.len();
            continue;
        }
        let epochs: &[i64] = if l.contains(" × E") {
            &[0, 1, 3]
        } else {
            &[0]
        };
        for &slot in &slots {
            ruled += 1;
            for &e in epochs {
                // A member of an `open` slot is spent with this consent.
                let open = l.contains("after(1)");
                let o = Cmd::new("member")
                    .card(m)
                    .net()
                    .with(if open { &["--open-slot"] } else { &[] })
                    .with(&["--shape", shape, "--epoch", &e.to_string()])
                    .with(&["--slot", &slot.to_string()])
                    .with(&["--for-spend", "--as", "descriptor"])
                    .seeds(&seeds)
                    .tip()
                    .go();
                exit(&o, 0);
                let v: serde_json::Value =
                    serde_json::from_str(&out(&o)).unwrap_or_else(|x| panic!("{x}:\n{}", all(&o)));
                let mrs: Vec<String> = v
                    .as_array()
                    .expect("an array")
                    .iter()
                    .map(|d| addresses(d["desc"].as_str().expect("a descriptor")))
                    .collect();
                assert_eq!(from_line(l, &records, e, slot), mrs, "e {e} s {slot}: {l}");
            }
        }
    }
    (ruled, only)
}

#[test]
fn e182_by_hand_lines_make_mrs_descriptors() {
    let delta = ["--delta-blocks", "52560"];
    // The shape by name; its slots 15 and 16 are open in every epoch.
    let x = rooted(
        &[
            &["--scheme", "owner-heir", "--preset", "classic"][..],
            &delta,
        ]
        .concat(),
        "B,C",
    );
    assert_eq!(compare(&x), (17, 0));
    assert_eq!(by_hand(&x.m).len(), 2);
    let x = rooted(
        &[&["--scheme", "owner-heir", "--preset", "none"][..], &delta].concat(),
        "B,C",
    );
    assert_eq!(compare(&x), (1, 0));
    // A template typed out of order: @1 and @0 change places on the card.
    let x = rooted_at(
        &[
            &[
                "wsh(or_d(pk(@1),and_v(v:pk(@0),after(1260000))))",
                "--preset",
                "none",
            ][..],
            &delta,
        ]
        .concat(),
        "B,C",
        &[1, 0],
    );
    assert_eq!(compare(&x), (1, 0));
    // Several shapes, one with epochs, one with an own order of the seats;
    // then the two units of time.
    let f = write_shapes_file(
        "template wsh(or_d(pk(@0),and_v(v:pk(@1),after(1260000))))\nslots classic\ndelta-blocks 52560\n\ntemplate wsh(multi(2,@2,@0))\nslots none\n",
    );
    let x = rooted(&["--shapes", &f], "B,C,D");
    assert_eq!(compare(&x), (18, 0));
    let x = rooted(
        &[
            "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(1260000)),and_v(v:pk(@2),after(1950000000)))))",
            "--preset",
            "none",
            "--delta-blocks",
            "52560",
            "--delta-seconds",
            "31536000",
            "--accept-set-end",
        ],
        "B,C,D",
    );
    assert_eq!(compare(&x), (1, 0));
}

/// A card whose slots a rows file of `rows` gives, its seats' letters `map`.
fn rows_card(name: &str, template: &str, rows: &str, map: &str) -> Rooted {
    let d = folder(name);
    let f = d.join("rows.txt");
    std::fs::write(&f, rows).expect("the rows file");
    let x = rooted(
        &[
            template,
            "--slots",
            &f.to_string_lossy(),
            "--delta-blocks",
            "52560",
            "--accept-deadline",
            "--reorder-slot",
        ],
        map,
    );
    let _ = std::fs::remove_dir_all(&d);
    x
}

#[test]
fn e182_only_mr_gives_a_clamped_lock() {
    // `shift:-20` puts the lock below block 1 in the first epochs.
    let x = rows_card(
        "clamped",
        "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1010000))))",
        "keep shift:-20\nkeep open\n",
        "B,C",
    );
    assert_eq!(compare(&x), (2, 1));
    has_line(
        &by_hand(&x.m).join("\n"),
        "without `mr`, shape 0, slot 1: only `mr` gives these wallets: a lock of theirs does not move by the same step in every epoch",
    );
    // A lock moved to block 1 in epoch 0 grows with the epoch (slot 1); beside
    // an `open` lock, which does not, the two read the same (slot 2).
    let x = rows_card(
        "at-one",
        "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(1051201)),and_v(v:pk(@2),after(1260000)))))",
        "keep shift:-20 keep\nkeep shift:-20 open\n",
        "B,C,D",
    );
    assert_eq!(compare(&x), (2, 1));
    holds(&by_hand(&x.m)[2], ", slot 2: only `mr` gives these wallets");
}

#[test]
fn e182_the_liana_key_of_a_slot_that_drops_a_leaf() {
    let x = rows_card(
        "liana",
        "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@1),after(1260000))})",
        "keep off\n",
        "B,C",
    );
    assert_eq!(compare(&x), (2, 0));
    // Slot 1's script holds seat @0 alone; its key is over both leaves.
    let l = by_hand(&x.m).remove(1);
    assert_eq!(between(&l, ": `", "`"), "tr(UNSPENDABLE(liana),pk(@0))");
    assert!(
        l.ends_with("one after another in this order: @0, @1"),
        "{l}"
    );
}

/// The paragraph of the sheet "Recovery without mr".
const NOT_THE_WALLET: &str = "**The words bring back the keys, not the wallet.** Every epoch and every slot of a card is a wallet of its own, with other key numbers and other locks. A signer's standard wallet, or a wallet made from the card's template as it is written, can show nothing while coins lie in a later epoch: that does not mean that they are gone. If you can get `mr` anywhere, `mr export` looks in all of them. If not, make these wallets one after another in a program that takes descriptors, as the lines \"without `mr`, shape …\" in the creator's kit notes of each card say.";

#[test]
fn e182_sheet_says_epochs_are_other_wallets() {
    holds(
        &squeezed(&procedure_page("recovery-without-mr")),
        NOT_THE_WALLET,
    );
    let m = rn();
    let notes = m.notes("alice");
    holds(&squeezed(&notes.join("\n")), NOT_THE_WALLET);
    // The line, whole, right after the sheet; no other kit has it.
    let at = notes
        .iter()
        .position(|l| l.starts_with("without `mr`, shape "))
        .expect("the line");
    assert_eq!(notes[at - 1], "the notes are kept apart from the plate.");
    assert_eq!(
        notes[at],
        "without `mr`, shape 0, slot 0: `wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))`, each @i the key of seat @i (by the seat's own number, not the typed one; these notes give its origin path) with `/<C;C+1>/*` after it, C = 0"
    );
    lacks(&m.notes("bob").join("\n"), "without `mr`, shape ");
    // A set without a root has neither.
    lacks(&n().stdout, "without `mr`, shape ");
}

#[test]
fn e182_later_card_has_the_line_too() {
    // An addendum: one shape of its own, at chains 2 and 3 of the set.
    let m = ra(&rn());
    let ls = by_hand(&m);
    assert_eq!(ls.len(), 1, "{ls:#?}");
    let records = [
        crate::fj2_common::fxrec(&FX1, 'B', 0, 0),
        String::new(),
        rec('G', 2, 0),
    ];
    let o = Cmd::new("member")
        .card(&m)
        .net()
        .with(&["--epoch", "0", "--slot", "0"])
        .with(&["--for-spend", "--as", "descriptor"])
        .seeds(&[fx(&FX1, 'B').words_text().to_string(), words('G', 2)])
        .tip()
        .go();
    exit(&o, 0);
    let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("JSON");
    let mrs: Vec<String> = v
        .as_array()
        .expect("an array")
        .iter()
        .map(|d| addresses(d["desc"].as_str().expect("a descriptor")))
        .collect();
    assert_eq!(from_line(&ls[0], &records, 0, 0), mrs);
    assert!(ls[0].ends_with(", C = 2"), "{}", ls[0]);
}
// ---- errata E183: who can spend without the creator ------------------------

#[test]
fn e183_two_heirs_without_the_creator() {
    let part = " can be spent without ";
    let m = one_owner("wsh(multi(2,@0,@1,@2))");
    let line = "  spending path 1 of refuge 0 can be spent without alice: bob and carol together can do it, any time";
    has_line(&m.stdout, line);
    for name in ["alice", "bob", "carol"] {
        holds(&m.notes(name).join("\n"), line);
    }
    for block in [
        // alice has no key of the later path: her cell says so.
        "wsh(or_d(pk(@0),and_v(v:multi(2,@1,@2),older(52560))))",
        // Nobody can without her.
        "wsh(multi(3,@0,@1,@2))",
    ] {
        lacks(&one_owner(block).stdout, part);
    }
    // bob holds both other seats: his cell says "alone".
    let mut a = s(&[
        "--shapes",
        &shapes(&["wsh(multi(2,@0,@1,@2))"]),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C,F"]));
    let o = create_output(&a);
    lacks(&all(&o), part);
}
// ---- errata E184: `--hot-cold-seed` in the inputs with no hot child -------

/// The three shapes of a card whose cold seat @1 is alone on one and in a
/// quorum on another.
const COLD_TWICE: [&str; 3] = [
    "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(52560))))",
    "wsh(or_d(pk(@1),and_v(v:pk(@2),older(52560))))",
    "wsh(or_d(pk(@3),and_v(v:pk(@2),older(52560))))",
];

/// The card of [`COLD_TWICE`] with the hot seat @3, seeds B and F alice's.
fn cold_twice() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&COLD_TWICE),
        "--seat-map",
        "B,F,C,hot",
        "--hot-child",
        "B:24",
        "--hot",
        "@3",
        "--first-hot-child",
        "B",
        "--seeds",
        &words('B', 0),
        "--keys",
    ]);
    a.extend([key('B', 0, 0), key('F', 1, 0), key('C', 2, 0)]);
    a.extend(roles(&["alice=creator:B,F,hot", "bob=heir:C"]));
    a.push("--hot-cold-seed".to_owned());
    create(&a)
}

#[test]
fn e184_plain_remint_keeps_hot_cold_seed() {
    let m = cold_twice();
    let note = sheet_note(&m.stdout, "bob");
    holds(&note, "`--hot-cold-seed`");
    lacks(&note, "--hot-child");
    let mut flags = sheet_flags(&note);
    // The sheet names the shapes file by its block; here it is typed.
    flags.extend(s(&["--shapes", &shapes(&COLD_TWICE)]));
    let hot = record_at(&child(&seed('B', 0), 0), 3, 0);
    let keys = [
        key('B', 0, 0),
        key('F', 1, 0),
        key('C', 2, 0),
        format!("@3={hot}"),
    ];
    let o = remint(&flags, &keys, None);
    exit(&o, 0);
    holds(&out(&o), &format!("set id: {}", m.set_id));
}
// ---- errata E185: what the heir file does not hold ------------------------

/// `mr export` over `cards` with bob's plate and `--heir-file` at `path`.
fn heir_file(cards: &[&Made], path: &std::path::Path) -> (Output, String) {
    let mut c = Cmd::new("export").card(cards[0]);
    for x in &cards[1..] {
        c = c.flag_card(x);
    }
    let o = c
        .net()
        .seeds(&[words('B', 0), words('C', 1), words('F', 2), words('G', 3)][..cards.len() + 2])
        .with(&["--no-child-discovery", "--heir-file"])
        .with(&[&path.to_string_lossy()])
        .tip()
        .go();
    exit(&o, 0);
    let t = std::fs::read_to_string(path).expect("the heir file");
    (o, t)
}

#[test]
fn e185_heir_file_says_its_limits() {
    let d = folder("heir");
    let n = n();
    let (o, t) = heir_file(&[&n], &d.join("one.txt"));
    let ls = lines(&t);
    let at = |want: &str| {
        let v: Vec<usize> = (0..ls.len()).filter(|&i| ls[i].starts_with(want)).collect();
        assert!(!v.is_empty(), "no {want:?} in:\n{t}");
        v
    };
    let call = at("printf ")[0];
    assert!(at(mr_codec::chain_text::AT13)[0] < call);
    let limits = "this file holds only the cards and the epochs named at its top. Coins on a card made later, or received in a later epoch, are in none of its calls, and finding nothing here does not show that there are none. Before you rely on this file, run `mr export` again with every mr1 card of this set that you can find, at today's height and time (`--heir-file` then writes a new file)";
    let none = "a scan that finds nothing is not proof of absence";
    let order = [
        *at("printf ").last().expect("a call"),
        at(limits)[0],
        at(none)[0],
        at("run `--history` as well for")[0],
    ];
    assert!(order.is_sorted(), "{order:?}\n{t}");
    // Stdout says the "nothing found" lines too, and not the file's own.
    holds(&out(&o), none);
    lacks(&out(&o), limits);
    // The file says them once for each card.
    let a = a(&n);
    let (_, t) = heir_file(&[&n, &a], &d.join("two.txt"));
    assert_eq!(t.lines().filter(|l| l.starts_with(none)).count(), 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn e185_the_rerun_finds_a_later_card() {
    let d = folder("rerun");
    let n = n();
    let (_, before) = heir_file(&[&n], &d.join("heir.txt"));
    let a = a(&n);
    lacks(&before, &a.digest);
    // The file's advice: every card, a new file under the same name.
    let (_, after) = heir_file(&[&n, &a], &d.join("heir.txt"));
    holds(&after, &a.digest);
    assert!(after.matches("\nprintf ").count() >= before.matches("\nprintf ").count());
    let _ = std::fs::remove_dir_all(&d);
}
// ---- errata E186: a version 0 PSBT ----------------------------------------

/// A `walletcreatefundedpsbt` command of the recipe.
fn funded(input: &str, locktime: &str, version_0: bool) -> String {
    format!(
        "    bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named walletcreatefundedpsbt inputs='[{{\"txid\":\"TXID\",\"vout\":VOUT{input}}}]' outputs='{{\"DESTINATION\":TOTAL}}'{locktime} options='{{\"add_inputs\":false,\"subtractFeeFromOutputs\":[0],\"changeAddress\":\"DESTINATION\",\"fee_rate\":FEE_RATE}}'{}",
        if version_0 { " psbt_version=0" } else { "" }
    )
}

/// The `sendall` command of the recipe.
fn sendall(input: &str, locktime: &str) -> String {
    format!(
        "    bitcoin-cli -testnet -rpcwallet=WALLET_NAME -named sendall recipients='[\"DESTINATION\"]' options='{{\"inputs\":[{{\"txid\":\"TXID\",\"vout\":VOUT{input}}}]{locktime},\"psbt\":true,\"fee_rate\":FEE_RATE}}'"
    )
}

#[test]
fn e186_each_path_has_a_version_0_command() {
    let seeds = [words('B', 0), words('C', 1), words('F', 2)];
    let cmds = |block: &str| {
        let o = for_spend(&one_owner(block), &seeds);
        exit(&o, 0);
        let ls = step_3(&o);
        let mut v = Vec::new();
        for i in 1..ls.len() {
            // Two commands under each path's own line.
            if ls[i].starts_with("    bitcoin-cli ") && ls[i - 1].starts_with("    bitcoin-cli ") {
                assert!(!ls[i - 2].starts_with("    bitcoin-cli "), "{ls:#?}");
                v.push([ls[i - 1].clone(), ls[i].clone()]);
            }
        }
        let n = ls
            .iter()
            .filter(|l| l.starts_with("    bitcoin-cli "))
            .count();
        assert_eq!(n, 2 * v.len(), "{ls:#?}");
        (ls[0].clone(), v)
    };
    let why = " Each path has two commands that make the same sweep: run one. Core 32 and later return a PSBT of version 2 from the first, and some signers and programs refuse that, Core 31 and earlier among them; the second, with `psbt_version=0`, returns a version 0 PSBT. Core 31 and earlier do not know `psbt_version`: there run the first, which returns version 0.";
    let (text, v) = cmds(
        "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(1260000)),and_v(v:pk(@2),older(4320)))))\ndelta-blocks 52560",
    );
    assert_eq!(
        text,
        format!(
            "(3) sweep with `sendall`, the simpler no-change sweep: two commands per path below, under that path's lock fields (DESTINATION is the address `mr address` gave; the wallet only watches, so `psbt` makes it return a PSBT to sign; FEE_RATE is the fee rate in sat/vB, which `sendall` needs on a node with no fee estimates). In both commands, write in `inputs` one object per UTXO of the member (step (2)'s `txid` and `vout`, the `sequence` as printed): without `inputs`, `sendall` sweeps every UTXO of the wallet, other members' too.{why} In the second, TOTAL is the sum of the `amount`s step (2) lists for those UTXOs, in BTC: Core refuses a TOTAL that is too high, and with one that is too low the rest goes to DESTINATION as a second output. Or build the spend by hand with `walletcreatefundedpsbt`, every UTXO of the member an input (\"add_inputs\": false) and one output with \"subtractFeeFromOutputs\": [0], so there is no change, with a \"fee_rate\" in sat/vB (a node with no fee estimates refuses the call without one), passing the chosen path's lock fields explicitly (Core defaults `locktime` to 0, which fails every after() path):"
        )
    );
    assert_eq!(
        v,
        [
            [sendall("", ""), funded("", "", true)],
            [
                sendall("", ",\"locktime\":1260000"),
                funded("", " locktime=1260000", true)
            ],
            [
                sendall(",\"sequence\":4320", ""),
                funded(",\"sequence\":4320", "", true)
            ],
        ]
    );
    // A taproot script path has its input's weight in both.
    let (text, v) = cmds(
        "tr(@0,{and_v(v:pk(@1),older(4320)),and_v(v:pk(@2),after(1200000))})\nepochs\ndelta-blocks 52560",
    );
    holds(&text, &format!("{why} The commands:"));
    holds(
        &text,
        " The key path has `sendall` first: without `inputs`, ",
    );
    holds(
        &text,
        " A path through a script has `walletcreatefundedpsbt` in both, with each input's `weight`: ",
    );
    holds(
        &text,
        " In every `walletcreatefundedpsbt`, TOTAL is the sum of ",
    );
    let both = |i: &str, l: &str| [funded(i, l, false), funded(i, l, true)];
    assert_eq!(
        v,
        [
            [sendall("", ""), funded("", "", true)],
            both(",\"sequence\":4320,\"weight\":336", ""),
            both(",\"weight\":337", " locktime=1200000"),
        ]
    );
}
// ---- errata E187: the page "An heir spending" ------------------------------

#[test]
fn e187_heir_page_followed_to_the_node() {
    let page = squeezed(&procedure_page("an-heir-spending"));
    let m = rn();
    let plate = m
        .stderr
        .lines()
        .find_map(|l| l.split_once("kit bob, ms1 plate of D: engrave this ms1 string:"))
        .map(|(_, p)| p.trim().to_owned())
        .expect("bob's plate");
    let (h, t) = crate::m11_common::TIP;
    let dir = folder("page");
    // The page's `verify` and `export` lines, filled from bob's bag.
    let args = |prefix: &str| {
        let c = page
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|c| c.starts_with(prefix))
            .find(|c| c.contains("MR1_CARD --network NET --"))
            .unwrap_or_else(|| panic!("no {prefix} on the page:\n{page}"));
        let c = c.replace("<the bag's mk1 plates>", "PLATES").replace(
            "<the --seat-check arguments on the bag's sheet, each with its flag>",
            "CHECKS",
        );
        let w = shell_words(&c);
        fill(
            &w[1..],
            &[
                ("MR1_CARD", m.strings.clone()),
                ("NET", s(&["testnet"])),
                ("DIGEST", vec![m.digest.clone()]),
                ("PLATES", vec![m.plate(0)]),
                ("CHECKS", m.seat_check_args("bob")),
                ("H", s(&[&h.to_string()])),
                ("T", s(&[&t.to_string()])),
            ],
        )
    };
    let o = run(&args("mr verify MR1_CARD --network NET --digest"));
    exit(&o, 0);
    let mut a = args("mr export ");
    assert!(a.contains(&"--seat-check".to_owned()), "{a:?}");
    assert_eq!(a.split_off(a.len() - 2), s(&[">", "FILE"]));
    let o = run_with_stdin(&a, &format!("{plate}\n\n"));
    exit(&o, 0);
    lacks(&err(&o), "untied");
    let file = out(&o);
    // The page's own line takes the calls out of FILE, and a shell reads them.
    holds(
        &page,
        "`grep '^printf ' FILE > calls.sh`, then `sh calls.sh`",
    );
    #[cfg(unix)]
    {
        std::fs::write(dir.join("FILE"), &file).expect("FILE");
        let o = std::process::Command::new("sh")
            .args(["-c", "grep '^printf ' FILE > calls.sh && sh -n calls.sh"])
            .current_dir(&dir)
            .output()
            .expect("sh runs");
        assert!(o.status.success(), "{}", all(&o));
        let calls = std::fs::read_to_string(dir.join("calls.sh")).expect("calls.sh");
        assert!(calls.lines().count() >= 2, "{calls}");
        assert!(
            calls.lines().all(|l| l.contains(" | bitcoin-cli ")),
            "{calls}"
        );
    }
    // Then FILE's own `mr member` line: the JSON on stdout, the recipe on
    // stderr.
    let l = file
        .lines()
        .find(|l| l.trim_start().starts_with("mr member ") && l.contains("--for-spend"))
        .unwrap_or_else(|| panic!("no `mr member` line in:\n{file}"));
    let a = fill(
        &shell_words(l.trim())[1..],
        &[
            ("EPOCH", s(&["0"])),
            ("SLOT", s(&["0"])),
            ("HEIGHT", s(&[&h.to_string()])),
            ("TIME", s(&[&t.to_string()])),
        ],
    );
    let o = run_with_stdin(&a, &format!("{plate}\n\n"));
    exit(&o, 0);
    serde_json::from_str::<serde_json::Value>(&out(&o)).expect("import.json is JSON");
    holds(&err(&o), "(3) sweep with ");
    // No seed in the three files.
    let words = fx(&FX1, 'D').words_text().to_string();
    let words: Vec<&str> = words.split(' ').collect();
    for t in [&file, &out(&o), &err(&o)] {
        for w in words.windows(3) {
            lacks(t, &w.join(" "));
        }
        lacks(t, &plate);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
// ---- errata E188: storage in a set made with a root -----------------------

const NEVER_STORE_ROOT: &str = "never store an mk1 plate with the root plate that made its seed, or with its own seed's ms1 plate: they burn together, and together they give an offline test of that plate's passphrase";
const EXTRA_ROOT: &str = "if a root plate or its passphrase is lost, or an ms1 plate, give the extra plate of every seat whose seed it held to `--keys`";

/// `rn`'s arguments with alice alone.
fn rn_alone() -> Made {
    let a = g_replace(
        &rn_args(),
        &roles(&["alice=creator:B,D", "bob=heir:D"]),
        &roles(&["alice=creator:B,D"]),
    );
    create_in(&a, &fx_stdin(&FX1))
}

#[test]
fn e188_addendum_extra_plate_goes_to_the_extras_place() {
    let n = rn_alone();
    let a = g_replace(
        &ra_args(&n, &[]),
        &roles(&["alice=creator:B,D", "bob=heir:D", "gina=cosigner:G"]),
        &roles(&["alice=creator:B,D,G"]),
    );
    let m = create_in(&a, "");
    let t = both(&m);
    let l = t
        .lines()
        .find(|l| l.starts_with("extra mk1 plate for seat @2 (seed G): "))
        .unwrap_or_else(|| panic!("no extra plate of @2 in:\n{t}"));
    holds(
        l,
        "store it at the extras' place, apart from every root plate and every ms1 plate of yours",
    );
    lacks(&t, "seed B's ms1 plate");
    assert_eq!(count_line(&t, NEVER_STORE_ROOT), 1, "{t}");
    lacks(&t, mr_codec::kits::NEVER_STORE);
}

#[test]
fn e188_root_run_names_the_root_plate() {
    let t = both(&rn_alone());
    has_line(&t, NEVER_STORE_ROOT);
    holds(&t, EXTRA_ROOT);
    lacks(&t, mr_codec::kits::NEVER_STORE);
    lacks(&t, mr_codec::kits::EXTRA_PLATES_NOTE);
    // A set without a root keeps the other texts.
    let mut a = n_args(&[]);
    a = g_replace(&a, &roles(&N_ROLES), &roles(&["alice=creator:B,C,F"]));
    let t = both(&create(&a));
    has_line(&t, mr_codec::kits::NEVER_STORE);
    holds(&t, mr_codec::kits::EXTRA_PLATES_NOTE);
    lacks(&t, NEVER_STORE_ROOT);
    lacks(&t, EXTRA_ROOT);
}

/// A `--root` card on which alice's @0 and @1, both made by the root, must
/// sign together; and the root's words.
fn two_of_the_root() -> (Made, String) {
    let words = root_with_letters("BC");
    let mut a = s(&[
        "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),older(52560))))",
        "--preset",
        "none",
        "--root",
        "-",
        "--root-first-card",
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    for (i, l) in [(0, 'B'), (1, 'C')] {
        a.push(format!(
            "@{i}={}",
            record_at(&child_of_words(&words, l), i, 0)
        ));
    }
    a.push(key('F', 2, 0));
    a.extend(roles(&["alice=creator:B,C", "bob=heir:F"]));
    (create_in(&a, &root_stdin(&words)), words)
}

#[test]
fn e188_held_help_names_root_seats() {
    let o = run(&s(&["lost-or-stolen", "--help"]));
    exit(&o, 0);
    holds(
        &squeezed(&out(&o)),
        "seats of the positional card; the hot seat: its device, its own ms1 plate, or its parent seed), or none. A root's plate that you still have, with its passphrase if it has one, counts as a plate of every seed that root made. Reads ",
    );
    holds(
        &squeezed(&procedure_page("something-is-lost-or-stolen-first-steps")),
        "SEATS the seats whose seeds you hold now, as a plate or on a signer of yours (as `@0,@2`, or `none`; the hot seat: its device, its own ms1 plate, or its parent seed; a root's plate that you still have, with its passphrase if it has one, counts as a plate of every seed that root made; a sweep asks for those seeds' own words, not the root's: steps 1 and 2 of `mr procedure restoring-from-the-root-plate` print them, also after a theft), NET ",
    );
    // @0 and @1, both made by the root, must sign together. The root plate is
    // stolen and alice's signers hold both seeds; or it is at hand but may have
    // been copied; or the signer of @0 is stolen and the root plate is not: in
    // each case she holds @0 and @1, and can sweep.
    let (m, words) = two_of_the_root();
    let sweep = |item: &[&str], held: &str| {
        let o = Cmd::new("lost-or-stolen")
            .card(&m)
            .with(item)
            .with(&["--held", held, "--root-letters", "B,C"])
            .net()
            .tip()
            .go();
        exit(&o, 0);
        let t = all(&o);
        let can = t.contains("you can sweep shape 0 now with the seeds you hold");
        let cannot = t.contains("you cannot sweep shape 0 now with the seeds you hold");
        assert!(can != cannot, "{t}");
        can
    };
    for item in ["root", "signer@0"] {
        assert!(sweep(&[item], "@0,@1"), "{item}");
        assert!(!sweep(&[item], "none"), "{item}");
    }
    // The words that the page sends her for: the sweep takes those that `mr
    // child` prints from the root plate, and not the root's.
    let o = run_with_stdin(
        &[
            s(&["child", "--network", "testnet", "--letters", "B,C"]),
            m.strings.clone(),
        ]
        .concat(),
        &root_stdin(&words),
    );
    exit(&o, 0);
    let printed = err(&o);
    let own = ['B', 'C'].map(|l| child_of_words(&words, l).words_text().to_string());
    for w in &own {
        holds(&printed, w);
    }
    let member = |seeds: &[String]| {
        Cmd::new("member")
            .card(&m)
            .net()
            .with(&[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--for-spend",
                "--compromised",
            ])
            .tip()
            .seeds(seeds)
            .with(&["--keys", &m.plate(2)])
            .go()
    };
    exit(&member(&own), 0);
    let o = member(&[words]);
    exit(&o, 2);
    holds(&err(&o), "seat @0, letter B: no seed and no plate given");
    // Both are stolen: the signer of @1 alone cannot.
    assert!(!sweep(&["root", "signer@0"], "@1"));
    // Both signers are stolen too, and each seed has an ms1 plate of its own.
    assert!(sweep(&["root", "signer@0", "signer@1"], "@0,@1"));
}
// ---- errata E189: `repair`'s warning ---------------------------------------

#[test]
fn e189_every_unchecked_correction_warns() {
    const WARNING: &str = "warning: `mr repair` corrects up to 4 substitutions per string, and a string with more errors can be corrected to another valid string: compare every corrected position with the engraving";
    let repair = |v: &[String]| {
        let o = run(&[s(&["repair"]), v.to_vec(), s(&["--network", "testnet"])].concat());
        let ls = err_lines(&o);
        let n = ls
            .iter()
            .filter(|l| l.contains("a string with more errors"))
            .count();
        (o, ls, n)
    };
    // A one-string card: between what it decodes to and what to do next.
    let one = n1p().strings;
    assert_eq!(one.len(), 1);
    let (o, ls, n) = repair(&[flip(&one[0], 9)]);
    exit(&o, 20);
    assert_eq!(n, 1, "{ls:#?}");
    let at = ls.iter().position(|l| l == WARNING).expect("the warning");
    holds(&ls[at - 1], "the repaired card decodes: ");
    assert!(ls[at + 1].starts_with("next: "), "{ls:#?}");
    // One chunk, and a set with a chunk missing.
    let card = vector_chunks("m8_chunk_vec_chunked_card");
    let bad = flip(&card[0], 12);
    for v in [vec![bad.clone()], vec![bad.clone(), card[1].clone()]] {
        let (o, ls, n) = repair(&v);
        exit(&o, 16);
        assert_eq!(n, 1, "{ls:#?}");
        assert!(ls.contains(&WARNING.to_owned()), "{ls:#?}");
    }
    // The whole set checks itself; so does what needed no correction.
    let mut whole = card.clone();
    whole[0] = bad;
    for (v, want) in [
        (whole, 16),
        (card.clone(), 0),
        (one.clone(), 0),
        (card[..1].to_vec(), 0),
    ] {
        let (o, ls, n) = repair(&v);
        exit(&o, want);
        assert_eq!(n, 0, "{ls:#?}");
    }
    // A string of a version this release does not read: its one line only.
    let (o, ls, n) = repair(&s(&[version_2()]));
    exit(&o, 22);
    assert_eq!(n, 0, "{ls:#?}");
    assert_eq!(
        ls.iter().filter(|l| l.contains("corrected, but")).count(),
        1,
        "{ls:#?}"
    );
    // A corrected string that is no card says it in its own line.
    let (o, ls, n) = repair(&s(&["mr1pqpqqqqqqqqqqqqqkp84zc4lkrsth"]));
    exit(&o, 22);
    assert_eq!(n, 1, "{ls:#?}");
    assert!(!ls.contains(&WARNING.to_owned()), "{ls:#?}");
}

/// The damaged version 2 string of the shared vectors.
fn version_2() -> &'static str {
    include_str!("../../../testdata/version-rule.tsv")
        .lines()
        .find_map(|l| l.strip_prefix("mr1-repair-2\t"))
        .and_then(|l| l.split('\t').nth(2))
        .expect("the vector")
}
// ---- errata E190: a height and a date that change places ------------------

/// `create` of one card with a height path (@1) and a date path (@2).
fn two_units(date: i64, seconds: i64) -> Output {
    let mut a = s(&[
        &format!(
            "wsh(or_d(pk(@0),or_i(and_v(v:pk(@1),after(1000000)),and_v(v:pk(@2),after({date})))))"
        ),
        "--preset",
        "none",
        "--delta-blocks",
        "52560",
        "--delta-seconds",
        &seconds.to_string(),
        "--seat-map",
        "B,C,F",
    ]);
    a.extend(s(&["--height", "925000", "--time", "1767225600"]));
    a.push("--keys".to_owned());
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C", "carol=heir:F"]));
    crate::fj2_common::run_create(&a, DEVICE)
}

/// The warnings on the two paths' order.
fn swaps(o: &Output) -> Vec<String> {
    exit(o, 0);
    err_lines(o)
        .into_iter()
        .filter(|l| l.contains("by the estimate spending path"))
        .collect()
}

#[test]
fn e190_height_and_date_change_places() {
    let o = two_units(1_815_225_600, 26_000_000);
    assert_eq!(
        swaps(&o),
        [
            "warning: refuge 0: by the estimate spending path 2 opens before spending path 3 in epoch 0, and after it from epoch 1 on: a step of 52,560 blocks is about 31,536,000 seconds, and the time step is 26,000,000 seconds. To keep the order, give both paths a height or both a date, or make the time step (`delta-seconds`) 31536000 seconds"
        ]
    );
    // The two locks of epoch 1: the date is the earlier one.
    let m = made_from(&[], &o);
    let o = Cmd::new("member")
        .card(&m)
        .net()
        .with(&["--epoch", "1", "--slot", "0", "--height", "925000"])
        .with(&["--time", "1767225600"])
        .seeds(&[words('B', 0), words('C', 1), words('F', 2)])
        .go();
    exit(&o, 0);
    holds(&out(&o), "after(1052560)");
    holds(&out(&o), "after(1841225600)");
    // The advice, followed.
    assert_eq!(swaps(&two_units(1_815_225_600, 31_536_000)), [""; 0]);
}

#[test]
fn e190_the_date_first() {
    let ls = swaps(&two_units(1_811_225_600, 33_000_000));
    assert_eq!(ls.len(), 1, "{ls:#?}");
    holds(
        &ls[0],
        "spending path 3 opens before spending path 2 in epoch 0, and after it from epoch 1 on: ",
    );
    assert_eq!(swaps(&two_units(1_811_225_600, 31_536_000)), [""; 0]);
}

#[test]
fn e190_past_the_horizon_no_warning() {
    // 1,000 seconds an epoch: the order holds for centuries.
    assert_eq!(swaps(&two_units(1_815_225_600, 31_535_000)), [""; 0]);
}
// ---- errata E191: the shape without a cold owner key -----------------------

#[test]
fn e191_names_the_shape_without_a_cold_key() {
    let t = both(&cold_twice());
    holds(&t, "warning: shape 2 has no cold owner key");
    lacks(&t, "this set has no cold owner key");
}
// ---- errata E192: `ms encode` for a seed in another list ------------------

#[test]
fn e192_ms_encode_names_the_language() {
    let spanish = seed_in(0, m13a_common::TAG, 32, SeedLanguage::Spanish, "");
    let l = (b'A' + spanish.letter()) as char;
    let card = |seeds: &str, extra: &[&str]| {
        let mut a = s(&[
            "wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))",
            "--preset",
            "none",
            "--seat-map",
            &format!("{l},C"),
        ]);
        a.push("--keys".to_owned());
        a.push(format!("@0={}", record_at(&spanish, 0, 0)));
        a.push(key('C', 1, 0));
        a.extend(roles(&[&format!("alice=creator:{l}"), "bob=heir:C"]));
        a.extend(s(extra));
        create_in(&a, seeds)
    };
    let mint = |m: &Made, l: char| {
        let head = format!("ms1 plate of seed {l}: to mint it, run ");
        let t = both(m);
        t.lines()
            .find(|x| x.contains(&head))
            .unwrap_or_else(|| panic!("no {head:?} in:\n{t}"))
            .to_owned()
    };
    let given = format!("{}\n{}\n\n", spanish.words_text().as_str(), words('C', 1));
    let m = card(&given, &["--seeds", "-", "--accept-seed-language", "1"]);
    holds(
        &mint(&m, l),
        "run `ms encode --phrase - --language spanish`, type seed ",
    );
    holds(&mint(&m, 'C'), "run `ms encode --phrase -`, type seed ");
    // The same card with no seed given: the program cannot know the list.
    let m = card("", &[]);
    holds(&mint(&m, l), "run `ms encode --phrase -`, type seed ");
    // Every list's name is one `ms` reads.
    for (i, name) in ms_codec::consts::MNEM_LANGUAGE_NAMES.iter().enumerate() {
        let of = SeedLanguage::ALL[i];
        assert_eq!(of.token(), *name);
    }
}
// ---- errata E193: the lines beside them -----------------------------------

#[test]
fn e193_hot_child_words_are_where_the_line_says() {
    let printed = "they are printed on stderr with the hot-child line, not here)";
    let not = "this run does not print them: take them from the hot device, or from another ms1 plate of this child)";
    let rs = ["alice=creator:B,D,hot", "bob=heir:D"];
    let first = create(&hn_args(&rs, &[]));
    let t = both(&first);
    let child_words = child(&seed('B', 0), 0).words_text().to_string();
    holds(&t, printed);
    lacks(&t, not);
    holds(&first.stderr, &child_words);
    // A second set on the same hot device: its run prints no words.
    let mut a = s(&[
        "--shapes",
        &hn_shapes(),
        "--seat-map",
        "B,D,hot",
        "--hot-child",
        "B:24",
        "--hot",
        "@2",
        "--hot-on",
        &first.set_id,
        "--sibling",
        &first.value(),
        "--sibling-keys",
        &key('B', 0, 0),
        &key('D', 1, 0),
        "--round",
        "1",
        "--seeds",
        &words('B', 0),
        "--keys",
    ]);
    a.extend([key('B', 0, 1), key('D', 1, 1)]);
    a.extend(roles(&rs));
    let m = create(&a);
    let t = both(&m);
    holds(&t, not);
    lacks(&t, printed);
    lacks(&t, &child_words);
}

#[test]
fn e193_offline_page_names_the_input_that_ends_by_itself() {
    // `mr child` at a terminal: `fi3_root_child`'s E-SIT-84 rows.
    holds(
        &squeezed(&procedure_page("the-offline-computer")),
        "Each input ends with an empty line (`mr child` at a terminal goes on by itself once the root is complete); the passphrase is asked only after the input is accepted.",
    );
}

#[test]
fn e193_an_old_plate_is_not_called_invalid() {
    let m = n();
    let verify = |plate: &str| {
        Cmd::new("verify")
            .card(&m)
            .net()
            .keys(&[plate.to_owned()])
            .go()
    };
    let row = |id: &str| -> Vec<&'static str> {
        include_str!("../../../testdata/version-rule.tsv")
            .lines()
            .map(|l| l.split('\t').collect::<Vec<_>>())
            .find(|f| f[0] == id)
            .expect("a row")
    };
    let o = verify(&row("mk1-version-0-set")[3].replace(',', " "));
    exit(&o, 2);
    has_line(
        &err(&o),
        "mr: `--keys` value 1: key 1: mk1 version 0 is not one this release reads (it reads 1)",
    );
    lacks(&all(&o), "not a valid mk1 plate");
    // A fault of the plate itself is still called one.
    let f = row("mk1-ties-descending");
    let o = verify(&f[3].replace(',', " "));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: `--keys` value 1: key 1: not a valid mk1 plate: {}",
            f[4]
        ),
    );
}

#[test]
fn e193_remint_sheet_names_the_commit() {
    let m = n();
    let v = crate::m11_common::sheet_release();
    for name in ["alice", "bob"] {
        holds(
            &m.kit(name).join("\n"),
            &format!("this run's tip, with `mr` {v}: re-mint at that tip with that release, "),
        );
    }
    let o = run(&s(&["--version"]));
    exit(&o, 0);
    let v = env!("CARGO_PKG_VERSION");
    assert_eq!(
        out(&o).trim(),
        format!("mr {v} ({})", mr_cli::GIT_COMMIT),
        "`mr --version` names the commit in every build"
    );
}
