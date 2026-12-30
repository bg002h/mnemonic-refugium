//! What `mr` prints for people to follow, followed: the re-mint sheets of
//! every kit with that kit's contents, an addendum's recovery lines, the
//! spend lines of a later index window, a passed date and the co-signer
//! page (errata E128).
//!
//! Addresses are judged by miniscript over the records the test derives
//! (`fj1_common::derive_receive0`), never by `mr` alone.

use crate::fj1_common as f;
use crate::m11_common::*;
use crate::m13a_common::{self as c13, Cr};

const DEV: &str = "Alice's phone\n";

/// A hot seat whose typed number (`@2`) is not its stored one (`@0`).
const T_OUT: &str =
    "wsh(or_i(and_v(v:pkh(@2),older(144)),or_d(multi(2,@0,@1),and_v(v:pkh(@3),after(1260000)))))";
/// `T_OUT` in the stored numbering.
const T_STORED: &str =
    "wsh(or_i(and_v(v:pkh(@0),older(144)),or_d(multi(2,@1,@2),and_v(v:pkh(@3),after(1260000)))))";

/// Kit `name`'s sheet and notes lines, their printed prefixes dropped.
fn kit(stdout: &str, name: &str) -> Vec<String> {
    let ls: Vec<&str> = stdout.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name} in:\n{stdout}"));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  ") || l.is_empty())
        .map(|l| {
            l.strip_prefix("  sheet in the bag: ")
                .or_else(|| l.strip_prefix("    "))
                .unwrap_or(l)
                .to_owned()
        })
        .collect()
}

pub(crate) fn sheet_note(stdout: &str, name: &str) -> String {
    kit(stdout, name)
        .into_iter()
        .find(|l| {
            l.starts_with("to re-mint this card if it is lost")
                || l.starts_with("if this card is lost:")
        })
        .unwrap_or_else(|| panic!("kit {name} has no re-mint line in:\n{stdout}"))
}

/// The flags a re-mint note gives, as printed: every backticked span after
/// its inputs begin that is a flag with a value, or one of `bare`.
pub(crate) fn sheet_flags(note: &str) -> Vec<String> {
    const BARE: [&str; 8] = [
        "--accept-tip",
        "--no-other-cards-on-these-paths",
        "--epochs",
        "--no-fingerprints",
        "--no-other-addenda",
        "--hot-cold-seed",
        "--heir-holds-hot-path",
        "--accept-set-end",
    ];
    let body = &note[note.find("and these: ").expect("the inputs")..];
    let mut v = Vec::new();
    for x in body.split('`').skip(1).step_by(2) {
        if x.starts_with("--")
            && (x.contains(' ') || BARE.contains(&x))
            && x != "--shapes FILE"
            && !x.contains("@<i>")
        {
            v.extend(f::shell_words(x));
        }
    }
    if let Some(at) = body.find("the template (`") {
        let t = &body[at + "the template (`".len()..];
        v.insert(0, t[..t.find('`').expect("a closed template")].to_owned());
    }
    v
}

fn field(o: &Output, name: &str) -> String {
    c13::line_starting(o, name)[name.len()..].to_owned()
}

use std::process::Output;

fn xpub_record(seed: &mr_codec::seeds::Seed, seat: u8) -> String {
    c13::record_of(seed, &format!("m/270028'/1'/{seat}'"), f::NET)
}

/// Seeds A (parent), B (alice), C (bob) and the hot child 24/0 of A at
/// stored seat @0, typed @2. `kid` is bob's role.
fn hot_card(bob: &str, extra: &[&str]) -> (Cr, Output, mr_codec::seeds::Seed) {
    let mut c = Cr::new(T_OUT)
        .hot_seat(2)
        .seeds_of(&[0, 1, 3])
        .roles(&["alice=creator:A,B", bob])
        .with(&[
            "--delta-blocks",
            "52560",
            "--hot",
            "@2",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
        .with(extra);
    c.seat_map_off = true;
    let o = c.run_in(DEV);
    code(&o, 0);
    let a = c.owners[0].seed().expect("seed A");
    let card = c13::minted(&o, f::NET);
    let h = mr_codec::history::HistoryCard::from_card(&card, &[]).expect("a history card");
    let e = h.child.expect("a hot child");
    let child = a
        .bip85_child(e.child.length, u32::from(e.child.index))
        .expect("the child");
    (c, o, child)
}

/// The mk1 plate `o` prints for a kit's seat.
fn plate(o: &Output, seat: u8) -> String {
    let l = c13::line_starting(o, &format!("kit mk1 plate for seat @{seat}"));
    f::plate_of(l.split('`').nth(1).expect("a command"))
}

/// `mr create` (testnet) with a sheet's flags and `keys`.
pub(crate) fn remint(flags: &[String], keys: &[String], seeds: Option<&str>) -> Output {
    let mut a = vec!["create".to_owned()];
    a.extend(flags.iter().cloned());
    a.push("--keys".to_owned());
    a.extend(keys.iter().cloned());
    if let Some(x) = seeds {
        a.extend(f::s(&["--seeds", x]));
    }
    c13::run_with_stdin(&a, DEV)
}

#[test]
fn pr_remint_hot_seat_is_given_by_its_typed_number() {
    let (c, o, _) = hot_card("bob=heir:D", &[]);
    let note = sheet_note(&out(&o), "alice");
    assert!(note.contains("with `--hot @2`"), "{note}");
    let keys: Vec<String> = [0, 1, 3]
        .iter()
        .map(|&j| format!("@{j}={}", c.record(j)))
        .collect();
    let again = remint(
        &sheet_flags(&note),
        &keys,
        Some(&seeds_arg(&[&c.owners[0], &c.owners[1]])),
    );
    code(&again, 0);
    assert_eq!(c13::card_strings(&again), c13::card_strings(&o));
}

/// A kit that lacks the hot child's parent seed: its sheet names no hot flag,
/// and what it gives makes a card of the same wallet from that kit alone.
fn same_wallet(bob: &str, extra: &[&str], lists_hot: bool) {
    let (c, o, child) = hot_card(bob, extra);
    let t = out(&o);
    let note = sheet_note(&t, "bob");
    assert!(
        note.starts_with("if this card is lost: every other copy of it is the same card")
            && note.contains("only a person who holds seed A can make this card again"),
        "{note}"
    );
    for flag in ["--hot ", "--hot-child", "--first-hot-child", "--heir-holds"] {
        assert!(!note.contains(flag), "{flag}: {note}");
    }
    let nofp = extra.contains(&"--no-fingerprints");
    let zero = |r: String| {
        if nofp {
            format!("[00000000{}", &r[9..])
        } else {
            r
        }
    };
    // Only what bob's kit holds: his own keys, and the plates of the rest.
    let hot = if lists_hot {
        zero(xpub_record(&child, 0))
    } else {
        plate(&o, 0)
    };
    let mut keys = vec![
        format!("@2={hot}"),
        format!("@0={}", plate(&o, 1)),
        format!("@1={}", plate(&o, 2)),
    ];
    keys.push(if bob.contains('D') {
        format!("@3={}", zero(c.record(3)))
    } else {
        format!("@3={}", plate(&o, 3))
    });
    let new = remint(&sheet_flags(&note), &keys, None);
    code(&new, 0);
    let id = field(&new, "set id: ");
    assert_eq!(id, field(&o, "set id: "));
    assert!(
        note.contains(&format!("only if its set id is {id}")),
        "{note}"
    );
    assert_ne!(field(&new, "card digest: "), field(&o, "card digest: "));
    // The new card's address, by miniscript over the seeds' own records.
    let mut seeds = Vec::new();
    if bob.contains('D') {
        seeds.push(seeds_arg(&[&c.owners[3]]));
    }
    if lists_hot {
        seeds.push(child.words_text().to_string());
    }
    let mut a = args(
        "address",
        &c13::card_strings(&new),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--index",
            "0",
        ],
    );
    a.extend(tip_args());
    a.extend(f::s(&["--seeds", &seeds.join(","), "--keys"]));
    a.extend(
        keys.iter()
            .map(|k| k[3..].to_owned())
            .filter(|k| k.starts_with("mk1")),
    );
    // The hot seat's plate names no seed: the values the new sheet gives.
    a.extend(f::made_from(&[], &new).seat_check_args("bob"));
    if nofp {
        a.push("--accept-unconfirmed-seeds".to_owned());
    }
    let addr = mr(&a);
    code(&addr, 0);
    let seats = [
        (0, xpub_record(&child, 0)),
        (
            1,
            c13::record_of(&c.owners[0].seed().unwrap(), "m/270028'/1'/1'", f::NET),
        ),
        (
            2,
            c13::record_of(&c.owners[1].seed().unwrap(), "m/270028'/1'/2'", f::NET),
        ),
        (
            3,
            c13::record_of(&c.owners[3].seed().unwrap(), "m/270028'/1'/3'", f::NET),
        ),
    ];
    assert_eq!(
        f::address_of(&addr),
        f::derive_receive0(T_STORED, &seats, 0)
    );
}

#[test]
fn pr_remint_without_the_parent_seed_makes_the_same_wallet() {
    same_wallet("bob=heir:D", &[], false);
    same_wallet("bob=heir:D", &["--heir-card", "bob=open"], false);
    same_wallet("bob=cosigner:D", &[], false);
    same_wallet("bob=heir:D,hot", &["--heir-holds-hot-path"], true);
}

#[test]
fn pr_remint_without_the_parent_seed_no_fingerprints() {
    same_wallet("bob=heir:D", &["--no-fingerprints"], false);
}

#[test]
fn pr_remint_names_epochs_and_the_bundles_accounts() {
    let c = Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))")
        .roles(&["alice=creator:A", "bob=heir:B"])
        .with(&[
            "--epochs",
            "--delta-blocks",
            "52560",
            "--anchor-height",
            "1000000",
            "--bundle-account",
            "A:84:0",
            "--bundle-account",
            "held:49:7",
        ]);
    let o = c.run_in(DEV);
    code(&o, 0);
    for name in ["alice", "bob"] {
        let note = sheet_note(&out(&o), name);
        assert!(
            note.contains(
                "the bundle (2 entries: `--bundle-account A:84:0`, `--bundle-account held:49:7`)"
            ),
            "{note}"
        );
        let again = remint(
            &sheet_flags(&note),
            &[format!("@0={}", c.record(0)), format!("@1={}", c.record(1))],
            None,
        );
        code(&again, 0);
        assert_eq!(c13::card_strings(&again), c13::card_strings(&o));
    }
}

/// The lines of the sheet's verbatim block whose head starts with `head`.
fn block(lines: &[String], head: &str) -> Option<String> {
    let at = lines.iter().position(|l| l.starts_with(head))?;
    let v: Vec<&str> = lines[at + 1..]
        .iter()
        .take_while(|l| l.is_empty() || l.starts_with("  "))
        .map(|l| l.strip_prefix("  ").unwrap_or(l))
        .collect();
    Some(format!("{}\n", v.join("\n")))
}

fn rows_card(rows: &str) -> (Output, String, Vec<String>) {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "printed-roads-{}-{}",
        std::process::id(),
        rows.len()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let name = dir.join("rows.txt");
    std::fs::write(&name, rows).unwrap();
    let text = format!(
        "template wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\nslots {}\ndelta-blocks 52560\n\ntemplate wsh(or_d(pk(@0),and_v(v:pkh(@2),older(52560))))\nslots none\n",
        name.display()
    );
    let file = dir.join("shapes.txt");
    std::fs::write(&file, text).unwrap();
    let keys = vec![f::key('B', 0, 0), f::key('C', 1, 0), f::key('F', 2, 0)];
    let mut a = f::s(&["create", "--shapes", file.to_str().unwrap()]);
    a.extend(f::s(&[
        "--network",
        "testnet",
        "--seat-map",
        "B,C,F",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(f::roles(&["alice=creator:B", "bob=heir:C,F"]));
    a.extend(tip_args());
    a.push("--keys".to_owned());
    a.extend(keys.iter().cloned());
    let o = c13::run_with_stdin(&a, DEV);
    code(&o, 0);
    // Years later: only the kits are left.
    std::fs::remove_dir_all(&dir).unwrap();
    (o, name.display().to_string(), keys)
}

#[test]
fn pr_remint_sheet_holds_the_rows_files_the_shapes_file_names() {
    let (o, name, keys) = rows_card("# by date\nkeep shift:+2\n\nkeep open\n");
    for who in ["alice", "bob"] {
        let sheet = kit(&out(&o), who);
        let shapes = block(&sheet, "the shapes file, in full, every block verbatim").unwrap();
        let rows = block(&sheet, &format!("the slot rows file `{name}` ")).unwrap();
        assert_eq!(rows, "keep shift:+2\nkeep open\n");
        let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("printed-roads-new-{}-{who}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // As the head says: the new place of the file in the `slots` line.
        let new = dir.join("rows.txt");
        std::fs::write(&new, rows).unwrap();
        let file = dir.join("FILE");
        std::fs::write(&file, shapes.replace(&name, new.to_str().unwrap())).unwrap();
        let mut flags = f::s(&["--shapes", file.to_str().unwrap()]);
        flags.extend(sheet_flags(&sheet_note(&out(&o), who)));
        let again = remint(&flags, &keys, None);
        std::fs::remove_dir_all(&dir).unwrap();
        code(&again, 0);
        assert_eq!(c13::card_strings(&again), c13::card_strings(&o));
    }
}

#[test]
fn pr_remint_sheet_says_which_rows_file_is_missing() {
    let long = format!("keep{}shift:+2\nkeep open\n", " ".repeat(5_000));
    let (o, name, _) = rows_card(&long);
    for who in ["alice", "bob"] {
        let sheet = kit(&out(&o), who);
        assert!(!sheet.iter().any(|l| l.contains("in full")), "{sheet:#?}");
        let head = sheet
            .iter()
            .find(|l| l.starts_with("the shapes file, every block verbatim"))
            .expect("the block's head");
        assert!(
            head.contains(&format!("missing here, too long for this sheet: the slot rows of `{name}` (2 rows). Keep a copy of that file with this kit")),
            "{head}"
        );
        assert!(block(&sheet, "the slot rows file `").is_none());
        let note = sheet_note(&out(&o), who);
        assert!(
            note.contains("too long for this sheet: keep a copy with this kit"),
            "{note}"
        );
    }
}

// ---- an addendum's recovery lines ------------------------------------------

/// The printed `mr verify` and `mr export` of `line`, run with the things its
/// reader holds: both exit 0. Returns the export.
pub fn follow_recovery(
    line: &str,
    m: &f::Made,
    chain: &[&f::Made],
    seed: &str,
    plates: &[String],
    checks: &[String],
) -> Output {
    let fills = |ph: &'static str| -> Vec<(&'static str, Vec<String>)> {
        vec![
            ("MR1_CARD", m.strings.clone()),
            ("THEIR_KIT_MK1_PLATES", plates.to_vec()),
            ("EXECUTOR_KIT_PLATES", plates.to_vec()),
            ("THEIR_KIT_SEAT_CHECKS", f::check_args(checks)),
            ("EXECUTOR_KIT_SEAT_CHECKS", f::check_args(checks)),
            ("HEIGHT", vec![TIP.0.to_string()]),
            ("TIME", vec![TIP.1.to_string()]),
            (ph, vec![seed.to_owned()]),
        ]
    };
    let v = mr(&f::fill(&f::span_args(line, "mr verify "), &fills("-")));
    code(&v, 0);
    let words = f::span_args(line, "mr export ");
    let mut n = 0;
    let words: Vec<String> = words
        .iter()
        .map(|w| {
            if w == "CHAIN_CARD" {
                n += 1;
                chain[n - 1].value()
            } else {
                w.clone()
            }
        })
        .collect();
    assert_eq!(n, chain.len(), "one --card for each other card: {line}");
    let mut a = f::fill(&words, &fills("THEIR_OWN_SEED"));
    a.push("--no-child-discovery".to_owned());
    let o = mr(&a);
    code(&o, 0);
    o
}

/// alice (B) at @0 and bob (C) at @1; then a shape for both and carol (F).
fn base_and_addendum(mode: &[&str]) -> (f::Made, f::Made) {
    let mut a = f::s(&[
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        "--delta-blocks",
        "52560",
        "--preset",
        "none",
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([f::key('B', 0, 0), f::key('C', 1, 0)]);
    let helper: &[&str] = if mode.iter().any(|m| m.contains("executor")) {
        &["helen=helper"]
    } else {
        &[]
    };
    let mut rs = vec!["alice=creator:B", "bob=heir:C"];
    rs.extend(helper);
    a.extend(f::roles(&rs));
    a.extend(f::s(mode));
    let base = f::create(&a);
    let mut b = f::s(&[
        "--addendum-to",
        &base.value(),
        "--no-other-addenda",
        "--shapes",
        &f::shapes(&[
            "wsh(or_i(pk(@0),or_i(and_v(v:pkh(@1),after(1261000)),and_v(v:pkh(@2),after(1271000)))))\nslots none\ndelta-blocks 52560",
        ]),
        "--word1",
        &format!("@2={}", f::word1('F', 2)),
        "--keys",
    ]);
    b.extend([f::key('B', 0, 0), f::key('C', 1, 0), f::key('F', 2, 0)]);
    rs.insert(2, "carol=heir:F");
    b.extend(f::roles(&rs));
    b.extend(f::s(mode));
    let add = f::create(&b);
    (base, add)
}

/// Kit `name`'s own mk1 plates: the kit lines' plates of the seats it lists.
fn bag_label(m: &f::Made, name: &str) -> String {
    m.kit(name)
        .into_iter()
        .find(|l| l.starts_with("  bag label: "))
        .unwrap_or_else(|| panic!("no bag label for {name}"))
}

#[test]
fn pr_addendum_recovery_lines_run_with_what_the_heir_holds() {
    let (base, add) = base_and_addendum(&[]);
    // bob has the base card's kit already: its plate of @0, this one's of @2.
    let label = bag_label(&add, "bob");
    assert!(
        label.contains(&format!("and 1 mk1 plate (if this kit is new to this set, also a copy of card {} and 1 more mk1 plate), for heir bob", base.digest)),
        "{label}"
    );
    assert!(
        label.contains(&format!(
            "CHAIN_CARD the strings of card {} (set {})",
            base.digest, base.set_id
        )),
        "{label}"
    );
    let plates = [base.plate(0), add.plate(2)];
    let mut checks = base.seat_checks("bob");
    checks.extend(add.seat_checks("bob"));
    let o = follow_recovery(&label, &add, &[&base], &f::words('C', 1), &plates, &checks);
    has(&o, &base.set_id);
    has(&o, &add.set_id);

    // carol is new to the set: the plates her kit is told to hold.
    let label = bag_label(&add, "carol");
    let minted = |seat: u8, rec: Option<&str>| {
        let l = add
            .stdout
            .lines()
            .find(|l| l.starts_with(&format!("if new to this set, mk1 plate for seat @{seat} ")))
            .unwrap_or_else(|| panic!("no new-kit plate of seat @{seat}"));
        f::mk_plate(&f::mk_cmd_of(l), rec)
    };
    let plates = [minted(0, None), minted(1, Some(&f::rec('C', 1, 0)))];
    follow_recovery(
        &label,
        &add,
        &[&base],
        &f::words('F', 2),
        &plates,
        &add.seat_checks("carol"),
    );

    // The open form of the same line, in the kit.
    let (base, add) = base_and_addendum(&["--heir-card", "bob=open"]);
    let note = add
        .notes("bob")
        .into_iter()
        .find(|l| l.starts_with("to find this set's funds, run "))
        .expect("the open heir's line");
    let mut checks = base.seat_checks("bob");
    checks.extend(add.seat_checks("bob"));
    follow_recovery(
        &note,
        &add,
        &[&base],
        &f::words('C', 1),
        &[base.plate(0), add.plate(2)],
        &checks,
    );

    // An executor who holds bob's plates of both cards.
    let (base, add) = base_and_addendum(&["--heir-card", "bob=executor:helen"]);
    let note = add
        .notes("helen")
        .into_iter()
        .find(|l| l.starts_with("executor for heir bob"))
        .expect("the executor's line");
    let mut checks = base.seat_checks("helen");
    checks.extend(add.seat_checks("helen"));
    follow_recovery(
        &note,
        &add,
        &[&base],
        &f::words('C', 1),
        &[base.plate(0), add.plate(2)],
        &checks,
    );
    // A first card's lines take no other card.
    assert!(!base.stdout.contains("CHAIN_CARD"));
}

// ---- the index window of a spend ---------------------------------------------

/// The two `range`s of a `member --for-spend` JSON.
fn ranges(o: &Output) -> Vec<[u64; 2]> {
    let v: serde_json::Value = serde_json::from_str(&out(o)).expect("the JSON");
    v.as_array()
        .expect("an array")
        .iter()
        .map(|x| serde_json::from_value(x["range"].clone()).expect("a range"))
        .collect()
}

fn owner_heir() -> f::Made {
    let mut a = f::s(&[
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        "--delta-blocks",
        "52560",
        "--preset",
        "none",
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([f::key('B', 0, 0), f::key('C', 1, 0)]);
    a.extend(f::roles(&["alice=creator:B", "bob=heir:C"]));
    f::create(&a)
}

/// Runs a printed spend line as bob: his seed at its prompt, the member and
/// the tip filled in.
fn run_spend_line(line: &str) -> Output {
    run_spend_line_at(line, ("GIVEN_SEED_1", f::words('C', 1)), "0")
}

/// Runs a printed spend line of epoch 0 and `slot`, its seeds filled in.
fn run_spend_line_at(line: &str, seeds: (&'static str, String), slot: &str) -> Output {
    let words = f::shell_words(line.strip_prefix("mr ").expect("a command"));
    mr(&f::fill(
        &words,
        &[
            (seeds.0, vec![seeds.1]),
            ("EPOCH", f::s(&["0"])),
            ("SLOT", f::s(&[slot])),
            ("HEIGHT", vec![TIP.0.to_string()]),
            ("TIME", vec![TIP.1.to_string()]),
        ],
    ))
}

#[test]
fn pr_spend_line_of_a_later_window_covers_it() {
    let m = owner_heir();
    let export = |next: &[&str]| {
        let mut a = args(
            "export",
            &m.strings,
            &["--network", "testnet", "--no-child-discovery"],
        );
        a.extend(tip_args());
        a.extend(f::s(next));
        a.extend(f::s(&["--seeds", &f::words('C', 1), "--keys", &m.plate(0)]));
        let o = mr(&a);
        code(&o, 0);
        o
    };
    let spend = |o: &Output| -> String {
        let t = out(o);
        let ls: Vec<&str> = t.lines().collect();
        let at = ls
            .iter()
            .position(|l| l.starts_with("spend line of "))
            .expect("a spend line");
        crate::seeds_stdin::restore_given(ls[at + 1], ls[at])
    };
    for (next, flag, want) in [
        (&[][..], None, [0, 999]),
        (&["--next", "1"][..], Some(" --next 1"), [0, 1_999]),
        (&["--next", "3:0/0"][..], Some(" --next 3"), [0, 3_999]),
        // Window 60 of the address-index output: indexes 1,200 … 1,219.
        (
            &["--history", "--next", "60"][..],
            Some(" --next 1"),
            [0, 1_999],
        ),
    ] {
        let o = export(next);
        let line = spend(&o);
        match flag {
            Some(x) => assert!(line.contains(x), "{line}"),
            None => assert!(!line.contains("--next"), "{line}"),
        }
        let o = run_spend_line(&line);
        code(&o, 0);
        assert_eq!(ranges(&o), [want; 2]);
        let e = err(&o);
        assert!(
            e.contains(&format!(
                "the JSON covers indexes {} to {} of the member's receive and change chains",
                want[0], want[1]
            )),
            "{e}"
        );
        // The recipe's own runs keep the window.
        if let Some(x) = flag {
            for l in e.lines().filter(|l| l.contains("`mr member ")) {
                assert!(l.contains(x), "{l}");
            }
        }
    }
}

/// The spend line of a member of an open slot: `export` says that the recipe
/// asks for `--open-slot`, and the line runs with that flag added, not without.
#[test]
fn pr_spend_line_of_an_open_slot_runs_as_its_text_says() {
    let rows = crate::root_fixtures::write_shapes_file("keep open\n");
    let mut a = f::s(&[
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        "--delta-blocks",
        "52560",
        "--slots",
        &rows,
        "--open-slot",
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([f::key('B', 0, 0), f::key('C', 1, 0)]);
    a.extend(f::roles(&["alice=creator:B,C"]));
    let m = f::create(&a);
    let seeds = [f::words('B', 0), f::words('C', 1)];
    let mut a = args(
        "export",
        &m.strings,
        &["--network", "testnet", "--no-child-discovery"],
    );
    a.extend(tip_args());
    a.extend(["--seeds".to_owned(), seeds.join(",")]);
    let o = mr(&a);
    code(&o, 0);
    let t = out(&o);
    let how = "prints the spend's recipe (for a member of an open slot it asks for `--open-slot`: add that to the line)";
    assert!(t.contains(how), "{t}");
    let ls: Vec<&str> = t.lines().collect();
    let at = ls
        .iter()
        .position(|l| l.starts_with("spend line of "))
        .expect("a spend line");
    let line = crate::seeds_stdin::restore_given(ls[at + 1], ls[at]);
    let given = || ("GIVEN_SEED_1,GIVEN_SEED_2", seeds.join(","));
    let o = run_spend_line_at(&line, given(), "1");
    assert_ne!(o.status.code(), Some(0), "{line}");
    assert!(err(&o).contains("--open-slot"), "{}", err(&o));
    let line = format!("{line} --open-slot");
    code(&run_spend_line_at(&line, given(), "1"), 0);
}

#[test]
fn m11_member_flag_next() {
    assert_eq!(mr_codec::export::spend_range(0), [0, 999]);
    assert_eq!(mr_codec::export::spend_range(999), [0, 999_999]);
    // Core takes at most 1,000,000 indexes in one range.
    assert_eq!(mr_codec::export::spend_range(1_000), [1_000, 1_000_999]);
    assert_eq!(
        mr_codec::export::spend_range(mr_codec::export::MAX_WINDOW)[1],
        2_147_482_999
    );
    let m = owner_heir();
    for (v, why) in [
        ("0", "k is at least 1 (window 0 is the run without --next)"),
        ("1:0/0", "`member` takes a window number alone"),
        ("2147483", "k is at most 2,147,482"),
        ("x", "k is a window number"),
    ] {
        let mut a = args(
            "member",
            &m.strings,
            &[
                "--network",
                "testnet",
                "--epoch",
                "0",
                "--slot",
                "0",
                "--for-spend",
                "--next",
                v,
            ],
        );
        a.extend(tip_args());
        let o = mr(&a);
        code(&o, 64);
        has(&o, why);
    }
    // Only with `--for-spend`.
    let mut a = args(
        "member",
        &m.strings,
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--next",
            "1",
        ],
    );
    a.extend(tip_args());
    code(&mr(&a), 64);
}

// ---- a passed date -------------------------------------------------------------

/// The `--for-spend` path line of bob's seat with a date lock at `T` and the
/// tip `after` seconds past it.
fn date_line(after: i64) -> String {
    let t = TIP.1 + 86_400;
    let mut a = f::s(&[
        "--shapes",
        &f::shapes(&[&format!(
            "wsh(or_d(pk(@0),and_v(v:pkh(@1),after({t}))))\nslots none\ndelta-seconds 31536000"
        )]),
        "--seat-map",
        "B,C",
        "--accept-set-end",
        "--accept-deadline",
        "--keys",
    ]);
    a.extend([f::key('B', 0, 0), f::key('C', 1, 0)]);
    a.extend(f::roles(&["alice=creator:B", "bob=heir:C"]));
    let m = f::create(&a);
    let v = args(
        "member",
        &m.strings,
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--height",
            "1000500",
            "--time",
            &(t + after).to_string(),
            "--seeds",
            &f::words('C', 1),
            "--keys",
            &m.plate(0),
        ],
    );
    let o = mr(&v);
    code(&o, 0);
    err(&o)
        .lines()
        .find(|l| l.trim_start().starts_with("path @1: "))
        .expect("bob's path")
        .trim_start()
        .to_owned()
}

#[test]
fn pr_a_passed_date_is_open_now() {
    const OPEN: &str = "path @1: your seeds sign it; open now";
    const NEAR: &str = "path @1: your seeds sign it; open now, if `--time` is the tip's `mediantime` (it runs about an hour behind the clock, and nodes refuse the spend as non-final until it is past the lock)";
    for near in [1, 900, 7_199] {
        assert_eq!(date_line(near), NEAR, "{near} s after");
    }
    for far in [7_200, 86_400, 400 * 86_400] {
        assert_eq!(date_line(far), OPEN, "{far} s after");
    }
    for before in [0, -1, -900] {
        let l = date_line(before);
        assert!(
            l.starts_with("path @1: your seeds sign it; opens ")
                && l.ends_with(" (less than 1 hour)"),
            "{before}: {l}"
        );
    }
}

// ---- the co-signer page --------------------------------------------------------

#[test]
fn pr_the_cosigner_pages_registration_command_runs() {
    let mut a = f::s(&[
        "wsh(multi(2,@0,@1))",
        "--preset",
        "none",
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    a.extend([f::key('B', 0, 0), f::key('C', 1, 0)]);
    a.extend(f::roles(&["alice=creator:B", "carl=cosigner:C"]));
    let m = f::create(&a);
    let page = mr(&["procedure", "for-a-co-signer"]);
    code(&page, 0);
    let flat = out(&page).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(!flat.contains("your kit notes give the command"), "{flat}");
    let words = f::fill(
        &f::span_args(&flat, "mr member "),
        &[
            ("MR1_CARD", m.strings.clone()),
            ("NET", f::s(&["testnet"])),
            ("E", f::s(&["0"])),
            ("S", f::s(&["0"])),
            ("H", vec![TIP.0.to_string()]),
            ("T", vec![TIP.1.to_string()]),
            ("YOUR_SEED", vec![f::words('C', 1)]),
            ("THEIR_SEEDS", vec![f::words('C', 1)]),
            ("THEIR_KIT_MK1_PLATES", vec![m.plate(0)]),
            ("THEIR_KIT_SEAT_CHECKS", m.seat_check_args("carl")),
        ],
    );
    let o = mr(&words);
    code(&o, 0);
    has(&o, "policy template: ");
}

// ---- the re-mint lines of other cards with a hot child ---------------------------

#[test]
fn pr_remint_without_the_parent_seed_on_shapes_and_later_cards() {
    // A first card of a shapes file: the file, and a seat line for the
    // former hot seat that says what this kit holds.
    let hn = f::hn();
    let sheet = kit(&hn.stdout, "bob");
    assert!(
        sheet
            .iter()
            .any(|l| l == mr_codec::error::REMINT_FIRST_SAME_WALLET),
        "{sheet:#?}"
    );
    assert!(
        sheet
            .iter()
            .any(|l| l.starts_with("seat @2 (letter ") && l.ends_with("): mk1 plate")),
        "{sheet:#?}"
    );
    let shapes = block(&sheet, "the shapes file, in full, every block verbatim").unwrap();
    let mut flags = f::s(&["--shapes", &scratch("pr-hn-shapes", &shapes)]);
    flags.extend(sheet_flags(&sheet_note(&hn.stdout, "bob")));
    let keys = [
        format!("@0={}", hn.plate(0)),
        f::key('D', 1, 0),
        format!("@2={}", hn.plate(2)),
    ];
    let new = remint(&flags, &keys, None);
    code(&new, 0);
    assert_eq!(field(&new, "set id: "), hn.set_id);

    // A successor with a new hot child: bound to the cards it follows, so
    // bob's kit makes no card, and says so with no command that must fail.
    let hn1 = f::hn1(&hn);
    let sheet = kit(&hn1.stdout, "bob");
    let note = sheet_note(&hn1.stdout, "bob");
    assert!(
        note.ends_with("and this kit makes no card alone. Its seeds and plates still spend with any copy of the card"),
        "{note}"
    );
    assert!(!note.contains("`mr create"), "{note}");
    assert!(
        !sheet.iter().any(|l| l.contains("--hot-child")),
        "{sheet:#?}"
    );
    // Alice holds the parent seed: her notes stay the re-mint lines.
    assert!(sheet_note(&hn1.stdout, "alice").contains("`--hot-child B:24`"));

    // A successor that keeps the hot seat: bob's own lines make it again,
    // the hot seat's key from the plate he holds.
    let k1 = crate::root_fixtures::own_seed('K', 1, "");
    let (x0, _, _) = f::hot_children();
    let mut v = f::s(&["--supersedes", &hn.value(), "--no-other-addenda"]);
    v.extend(f::roles(&["alice=creator:B,K", "bob=heir:K"]));
    let word1 = format!("@1={}", k1.word1());
    v.extend(f::s(&["--replace", "@1", "--word1", &word1, "--keys"]));
    v.extend([
        f::key('B', 0, 0),
        f::key('K', 1, 1),
        format!("@2={}", c13::record_of(&x0, "m/270028'/1'/2'", f::NET)),
    ]);
    let kept = f::create(&v);
    let note = sheet_note(&kept.stdout, "bob");
    assert!(
        note.contains("or the seat's mk1 plate in a kit that holds one"),
        "{note}"
    );
    let mut flags = f::s(&["--supersedes", &hn.value(), "--word1", &word1]);
    flags.extend(sheet_flags(&note));
    let keys = [
        format!("@0={}", hn.plate(0)),
        f::key('K', 1, 1),
        format!("@2={}", hn.plate(2)),
    ];
    // HN's plates name HN's wallets, and the new card's are made after them:
    // plates of seats that stay, with their declared fingerprints (E175). The
    // flag that the note lists for a card without fingerprints does no harm.
    for _ in 0..2 {
        let again = remint(&flags, &keys, None);
        code(&again, 0);
        assert_eq!(c13::card_strings(&again), kept.strings);
        flags.push("--accept-tie-mismatch".to_owned());
    }
}

#[test]
fn pr_remint_without_the_parent_seed_on_an_upgraded_card() {
    let up = crate::m13b_common::Up::new(crate::m13b_common::OH)
        .hot(
            0,
            mr_codec::corpus_m10a::SeedSpec::tag(0, crate::m13b_common::TAG),
        )
        .roles(&["alice=creator:A", "bob=heir:B"]);
    let o = up.run_in(DEV);
    code(&o, 0);
    let note = sheet_note(&out(&o), "bob");
    assert!(!note.contains("--hot"), "{note}");
    let mut a = vec!["upgrade".to_owned()];
    a.extend(up.md1());
    a.extend(sheet_flags(&note));
    a.extend(up.witness_args());
    a.extend(f::s(&[
        "--keys",
        &format!("@0={}", plate(&o, 0)),
        &format!("@1={}", up.record(1)),
    ]));
    let new = c13::run_with_stdin(&a, DEV);
    code(&new, 0);
    assert_eq!(field(&new, "set id: "), field(&o, "set id: "));
}

/// A run refused for a seat that nothing confirms names the seats that have no
/// key too, so that the next run has them all.
#[test]
fn pr_export_unconfirmed_seat_names_the_missing_ones() {
    let m = f::np();
    let mut a = args(
        "export",
        &m.strings,
        &["--network", "testnet", "--seeds", &f::words('B', 0)],
    );
    a.extend(tip_args());
    let o = mr(&a);
    code(&o, 8);
    let e = err(&o);
    assert!(e.contains("mr: seat @0 is unconfirmed: "), "{e}");
    for i in [1, 2] {
        let l = format!("seat @{i} has no key yet: give its mk1 plate or its seed too");
        assert_eq!(e.matches(&l).count(), 1, "{e}");
    }
    assert!(!e.contains("seat @0 has no key yet"), "{e}");
}
