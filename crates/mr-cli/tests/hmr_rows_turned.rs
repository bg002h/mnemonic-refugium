//! Slot rows on a taproot block whose leaves the card stores in another order
//! than typed (spec §3 *Shapes*, canonical rule 9): a row's operations go with
//! the leaves they were written for, so the row does what `mr units` says of
//! the text as typed. On the three roads to such a block: a later `--shapes`
//! block, an addendum's only shape and a room successor's shapes.
//!
//! The expected member of each row is written by hand here, with each key as
//! its seed's letter: seat @0 is B's, @1 C's (the heir), @2 F's.

use crate::fj1_common::{
    Made, N_ROLES, create, create_output, err, key, made_from, mr, n, out, record_at, roles, s,
    seed, shapes, words,
};
use crate::root_fixtures::{tip_args, write_shapes_file};

/// The find's template: `mr units` calls F's key unit 0 and B's unit 1; the
/// card stores B's leaf first.
const T: &str = "tr(UNSPENDABLE(liana),{pk(@2),pk(@0)})";
/// An ordinary first block, seats @0 and @1.
const FIRST: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))\ndelta-blocks 52560";
/// The consents a brake or a removed key may ask for.
const CONSENTS: [&str; 7] = [
    "--hot-cold-seed",
    "--open-slot",
    "--reorder-slot",
    "--lockup-slot",
    "--lockup-no-window",
    "--far-slot",
    "--accept-late-unlock",
];

fn keys(round: u32) -> [String; 3] {
    [key('B', 0, round), key('C', 1, round), key('F', 2, round)]
}

/// `template` with the one-row rows file `row`, and a delta where it has a
/// deadline.
fn block(template: &str, row: &str) -> String {
    let f = write_shapes_file(&format!("{row}\n"));
    let delta = if template.contains("after(") {
        "\ndelta-blocks 52560"
    } else {
        ""
    };
    format!("{template}\nslots {f}{delta}")
}

/// A first card: [`FIRST`], then `b`; seat @2 only where `b` uses it.
fn later_args(b: &str) -> Vec<String> {
    let n = if b.contains("@2") { 3 } else { 2 };
    let mut a = s(&[
        "--shapes",
        &shapes(&[FIRST, b]),
        "--seat-map",
        &["B", "C", "F"][..n].join(","),
        "--keys",
    ]);
    a.extend(keys(0).into_iter().take(n));
    a.extend(roles(&N_ROLES[..n]));
    a.extend(s(&CONSENTS));
    a
}

/// An addendum of `parent` whose only shape is `b`.
fn addendum_args(parent: &Made, b: &str) -> Vec<String> {
    let mut a = s(&[
        "--addendum-to",
        &parent.value(),
        "--no-other-addenda",
        "--shapes",
        &shapes(&[b]),
        "--keys",
    ]);
    // An addendum takes keys for the seats its shape uses.
    let used = (0..3).filter(|i| b.contains(&format!("@{i}")));
    a.extend(used.map(|i| keys(0)[i].clone()));
    a.extend(roles(&N_ROLES));
    a.extend(s(&CONSENTS));
    a
}

/// A room successor of `parent` with the shapes `bs`.
fn room_args(parent: &Made, bs: &[&str]) -> Vec<String> {
    let mut a = s(&[
        "--supersedes",
        &parent.value(),
        "--no-other-addenda",
        "--room",
        "4",
        "--shapes",
        &shapes(bs),
        "--keys",
    ]);
    a.extend(keys(1));
    a.extend(roles(&N_ROLES));
    a.extend(s(&CONSENTS));
    a
}

/// A descriptor with each key as its seed's letter, the taproot key of nobody
/// as `U`, and no checksum.
fn plain(desc: &str) -> String {
    let mut t = desc.split('#').next().expect("a descriptor").to_owned();
    for (l, seat) in [('B', 0), ('C', 1), ('F', 2)] {
        let head = format!("[{}/", seed(l, seat).master_fingerprint());
        while let Some(at) = t.find(&head) {
            let end = t[at..].find([',', ')', '}']).expect("a key ends") + at;
            t.replace_range(at..end, &l.to_string());
        }
    }
    if let Some(at) = t.find("tr(tpub") {
        let end = t[at..].find([',', ')']).expect("a key ends") + at;
        t.replace_range(at + 3..end, "U");
    }
    t
}

/// The receive descriptor of member (0, `slot`) of `m`'s shape `k`, plain.
fn member(m: &Made, more: &[&Made], k: usize, slot: usize) -> String {
    let mut a = s(&["member", "--shape", &k.to_string()]);
    a.extend(m.strings.iter().cloned());
    for c in more {
        a.extend(["--card".to_owned(), c.value()]);
    }
    if !more.is_empty() {
        a.extend(["--kits-updated".to_owned(), m.digest.clone()]);
    }
    a.extend(s(&[
        "--network",
        "testnet",
        "--epoch",
        "0",
        "--slot",
        &slot.to_string(),
        "--seeds",
        &[words('B', 0), words('C', 1), words('F', 2)].join(","),
        "--open-slot",
        "--accept-deadline",
        "--reorder-slot",
        "--lockup-slot",
        "--lockup-no-window",
    ]));
    a.extend(tip_args("testnet"));
    let o = mr(&a);
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let text = out(&o);
    let d = text
        .lines()
        .find_map(|l| l.strip_prefix("receive: "))
        .unwrap_or_else(|| panic!("no receive line in:\n{text}"));
    plain(d)
}

/// Template, row, and the member the row makes of it, spelled by hand.
const CASES: [(&str, &str, &str); 7] = [
    // The lock beside the split belongs to no leaf: it is the last unit, and
    // stays the last one when the leaves turn.
    (
        "tr(UNSPENDABLE(liana),{and_v(or_c(pk(@2),v:older(4320)),and_v(v:pk(@1),after(1260000))),pk(@0)})",
        "keep keep off shift:+1",
        "tr(U,and_v(or_c(pk(F),v:older(4320)),and_v(v:pk(C),after(1312560))))",
    ),
    // F's leaf stays, B's goes.
    (T, "keep off", "tr(U,pk(F))"),
    (T, "off keep", "tr(U,pk(B))"),
    // F waits, B does not.
    (
        T,
        "add-wait:4320 keep",
        "tr(U,{pk(B),and_v(v:pk(F),older(4320))})",
    ),
    // The son @2 waits one epoch longer; the daughter @1 does not.
    (
        "tr(@0,{and_v(v:pk(@2),after(1260000)),and_v(v:pk(@1),after(1260000))})",
        "shift:+1 keep",
        "tr(B,{and_v(v:pk(C),after(1260000)),and_v(v:pk(F),after(1312560))})",
    ),
    // A nested tree, turned at both branches.
    (
        "tr(UNSPENDABLE(liana),{{pk(@2),and_v(v:pk(@1),older(52560))},pk(@0)})",
        "keep set-wait:1000 off",
        "tr(U,{and_v(v:pk(C),older(1000)),pk(F)})",
    ),
    // In the card's order already: nothing turns.
    (
        "tr(UNSPENDABLE(liana),{pk(@0),pk(@2)})",
        "keep off",
        "tr(U,pk(B))",
    ),
];

#[test]
fn hmr_turned_rows_on_a_later_shape() {
    let mut got = Vec::new();
    for (t, row, _) in CASES {
        let m = create(&later_args(&block(t, row)));
        got.push((t, row, member(&m, &[], 1, 1)));
    }
    assert_eq!(got, CASES.map(|(t, r, w)| (t, r, w.to_owned())));
}

#[test]
fn hmr_turned_rows_on_an_addendum() {
    let base = n();
    let mut got = Vec::new();
    for (t, row, _) in CASES {
        let b = block(t, row);
        let m = create(&addendum_args(&base, &b));
        got.push((t, row, member(&m, &[&base], 0, 1)));
    }
    assert_eq!(got, CASES.map(|(t, r, w)| (t, r, w.to_owned())));
}

#[test]
fn hmr_turned_rows_on_a_room_successor() {
    let base = n();
    let mut got = Vec::new();
    for (t, row, _) in CASES {
        let b = block(t, row);
        let m = create(&room_args(&base, &[FIRST, &b]));
        got.push((t, row, member(&m, &[&base], 1, 1)));
    }
    assert_eq!(got, CASES.map(|(t, r, w)| (t, r, w.to_owned())));
    // Shape 0 of a successor is turned too.
    let zero = block("tr(@0,{pk(@2),and_v(v:pk(@1),older(52560))})", "keep off");
    let m = create(&room_args(&base, &[&zero]));
    assert_eq!(member(&m, &[&base], 0, 1), "tr(B,pk(F))");
}

/// A taproot tree with every branch's two sides in text order, so two texts
/// that differ in the order of the leaves alone are equal.
fn unordered(t: &str) -> String {
    let Some(open) = t.find('{') else {
        return t.to_owned();
    };
    let close = t.rfind('}').expect("a closed tree");
    fn tree(t: &str) -> String {
        let Some(inner) = t.strip_prefix('{').and_then(|x| x.strip_suffix('}')) else {
            return t.to_owned();
        };
        let mut depth = 0;
        let at = inner
            .find(|c| {
                match c {
                    '(' | '{' => depth += 1,
                    ')' | '}' => depth -= 1,
                    _ => {}
                }
                c == ',' && depth == 0
            })
            .expect("two sides");
        let mut v = [tree(&inner[..at]), tree(&inner[at + 1..])];
        v.sort();
        format!("{{{},{}}}", v[0], v[1])
    }
    format!(
        "{}{}{}",
        &t[..open],
        tree(&t[open..=close]),
        &t[close + 1..]
    )
}

#[test]
fn hmr_a_row_gives_the_same_script_on_shape_1_as_on_shape_0() {
    // Shape 0 of a first card keeps the typed order, so its rows were always
    // read as typed.
    const L: &str = "UNSPENDABLE(liana)";
    let templates = [
        format!("tr({L},{{pk(@2),pk(@0)}})"),
        format!("tr({L},{{pk(@0),pk(@2)}})"),
        format!("tr({L},{{and_v(v:pk(@1),older(52560)),pk(@0)}})"),
        "tr(@0,{and_v(v:pk(@2),older(5000)),and_v(v:pk(@1),older(6000))})".to_owned(),
        "tr(@2,{pk(@1),and_v(v:pk(@0),older(5000))})".to_owned(),
    ];
    let rows = [
        "keep off",
        "off keep",
        "keep add-wait:4320",
        "add-wait:4320 keep",
    ];
    let letters = ['B', 'C', 'F'];
    let (mut compared, mut refused) = (0, 0);
    for t in &templates {
        // The seats in the order of their first occurrence.
        let mut order: Vec<usize> = Vec::new();
        for at in t.match_indices('@').map(|(i, _)| i) {
            let j = usize::from(t.as_bytes()[at + 1] - b'0');
            if !order.contains(&j) {
                order.push(j);
            }
        }
        for row in rows {
            let f = write_shapes_file(&format!("{row}\n"));
            let map: Vec<String> = order.iter().map(|j| letters[*j].to_string()).collect();
            let mut a = s(&[t, "--slots", &f, "--seat-map", &map.join(","), "--keys"]);
            for (i, j) in order.iter().enumerate() {
                a.push(format!(
                    "@{j}={}",
                    record_at(&seed(letters[*j], *j), i as u8, 0)
                ));
            }
            a.extend(s(&["--role", &format!("alice=creator:{}", map.join(","))]));
            a.extend(s(&CONSENTS));
            // A row the one refuses, the other refuses with the same words.
            let zero = create_output(&a);
            // One creator holds every seed, as on the other card.
            let mut one = later_args(&block(t, row));
            let at = one.iter().position(|x| x == "--role").expect("roles");
            let end = one.iter().rposition(|x| x == "--role").expect("roles") + 2;
            let seats = if t.contains("@2") { "B,C,F" } else { "B,C" };
            one.splice(at..end, roles(&[&format!("alice=creator:{seats}")]));
            let one = create_output(&one);
            assert_eq!(zero.status.code(), one.status.code(), "{t} with `{row}`");
            if zero.status.code() != Some(0) {
                let why = |o| err(o).split("unit ").last().map(str::to_owned);
                assert_eq!(why(&zero), why(&one), "{t} with `{row}`");
                refused += 1;
                continue;
            }
            let (zero, one) = (made_from(&a, &zero), made_from(&a, &one));
            assert_eq!(
                unordered(&member(&zero, &[], 0, 1)),
                unordered(&member(&one, &[], 1, 1)),
                "{t} with `{row}`"
            );
            compared += 1;
        }
    }
    // `add-wait` on a leaf that has an `older()` is refused.
    assert_eq!((compared, refused), (16, 4));
}

#[test]
fn hmr_turned_shape_says_so_and_prints_the_stored_one() {
    let b = block(T, "add-wait:4320 keep");
    let args = later_args(&b);
    let m = create(&args);
    let line = "shape 1: the card stores this template as tr(UNSPENDABLE(liana),{pk(@0),pk(@2)}) (the leaf with the lowest seat first): typed unit 0 is unit 1, typed unit 1 is unit 0. Each row's operations moved with their units, so a row does what it says of the template as typed; every template, unit and row of this shape printed from here on is the stored one; to make again a card that `mr` 0.1.0-alpha.6 or earlier made of this block, put this template in the shapes file and leave the rows file as it was, for that version did not move the rows (they did what that card's slot table says)";
    assert_eq!(
        m.lines().iter().filter(|l| *l == line).count(),
        1,
        "{}",
        m.stdout
    );
    let after = &m.stdout[m.stdout.find(line).expect("the line") + line.len()..];
    assert!(!after.contains("{pk(@2),pk(@0)}"), "{after}");
    // The kit's shapes file and rows, typed in again, make the same card.
    let notes = m.notes("alice");
    let at = |head: &str| {
        notes
            .iter()
            .position(|l| l.starts_with(head))
            .unwrap_or_else(|| panic!("no {head:?} in:\n{}", notes.join("\n")))
    };
    let lines_after = |at: usize| -> Vec<String> {
        notes[at + 1..]
            .iter()
            .take_while(|l| l.is_empty() || l.starts_with("  "))
            .map(|l| l.trim_start().to_owned())
            .collect()
    };
    let file = lines_after(at(
        "the shapes file, in full, each template as the card stores it",
    ));
    let rows = lines_after(at("the rows file `"));
    assert_eq!(rows, ["keep add-wait:4320"]);
    // The sheet's `slots` line names that file, not the one the run read.
    let given = b.lines().nth(1).expect("a slots line");
    let stored = format!("{given}.stored1");
    assert!(file.contains(&stored), "{file:?}");
    assert!(!file.iter().any(|l| l == given), "{file:?}");
    let rows = write_shapes_file(&(rows.join("\n") + "\n"));
    // Matched as a whole line: the path starts with a drive letter on Windows.
    let file: Vec<String> = file
        .iter()
        .map(|l| {
            if *l == stored {
                format!("slots {rows}")
            } else {
                l.clone()
            }
        })
        .collect();
    let mut again = args.clone();
    again[1] = write_shapes_file(&(file.join("\n") + "\n"));
    let again = create(&again);
    assert_eq!(again.digest, m.digest);
    assert!(!again.stdout.contains("the card stores this template as"));
    assert!(again.stdout.contains("every block verbatim"));
}

#[test]
fn hmr_turned_row_refusal_names_the_typed_unit() {
    // `scale` fits unit 0 as typed, @1's `older()`; on unit 1 it fits nothing.
    let t = "tr(UNSPENDABLE(liana),{and_v(v:pk(@1),older(52560)),pk(@0)})";
    let m = create(&later_args(&block(t, "scale:-1 keep")));
    assert_eq!(
        member(&m, &[], 1, 1),
        "tr(U,{pk(B),and_v(v:pk(C),older(26280))})"
    );
    for a in [
        later_args(&block(t, "keep scale:-1")),
        addendum_args(&n(), &block(t, "keep scale:-1")),
    ] {
        let o = create_output(&a);
        assert_eq!(o.status.code(), Some(2), "{}", err(&o));
        assert!(
            err(&o).contains("slot 1, unit 1: scale:-1: "),
            "{}",
            err(&o)
        );
    }
}

// ---- the re-mint sheet, typed in again --------------------------------------

/// The rows files a re-mint sheet prints, by name, and its shapes file's lines.
type Sheet = (std::collections::BTreeMap<String, Vec<String>>, Vec<String>);

/// Kit `who`'s sheet. Every rows file it prints is one that a `slots` line of
/// its shapes file names, and every one named there is printed.
fn sheet(m: &Made, who: &str) -> Sheet {
    let head = format!("kit {who} (");
    let notes: Vec<String> = m
        .stdout
        .lines()
        .skip_while(|l| !l.starts_with(&head))
        .skip(1)
        .take_while(|l| l.is_empty() || l.starts_with("  "))
        .map(|l| {
            l.strip_prefix("  sheet in the bag: ")
                .or_else(|| l.strip_prefix("    "))
                .unwrap_or(l)
                .to_owned()
        })
        .collect();
    let body = |at: usize| -> Vec<String> {
        notes[at + 1..]
            .iter()
            .take_while(|l| l.is_empty() || l.starts_with("  "))
            .map(|l| l.trim_start().to_owned())
            .collect()
    };
    let at = notes
        .iter()
        .position(|l| l.starts_with("the shapes file, in full, "))
        .unwrap_or_else(|| panic!("no shapes file for {who} in:\n{}", notes.join("\n")));
    let shapes = body(at);
    let mut files = std::collections::BTreeMap::new();
    for (i, l) in notes.iter().enumerate() {
        let Some(x) = l
            .strip_prefix("the rows file `")
            .or_else(|| l.strip_prefix("the slot rows file `"))
        else {
            continue;
        };
        let name = x[..x.find('`').expect("a closed name")].to_owned();
        assert!(files.insert(name, body(i)).is_none(), "{who}: {l} twice");
    }
    let named: std::collections::BTreeSet<&str> = shapes
        .iter()
        .filter_map(|l| l.strip_prefix("slots "))
        .filter(|f| !["none", "classic"].contains(f))
        .collect();
    assert_eq!(
        files.keys().map(String::as_str).collect::<Vec<_>>(),
        named.into_iter().collect::<Vec<_>>(),
        "{who}'s sheet"
    );
    (files, shapes)
}

/// Types every kit's sheet of the card that `args` makes in again, and the
/// sheet of the card that comes of it: always the same card.
fn retype(what: &str, args: &[String]) -> Made {
    let m = create(args);
    let at = args.iter().position(|a| a == "--shapes").expect("a file") + 1;
    for who in args
        .windows(2)
        .filter(|w| w[0] == "--role")
        .map(|w| w[1].split_once('=').expect("a role").0)
    {
        let mut from = m.clone();
        for _ in 0..2 {
            let (files, shapes) = sheet(&from, who);
            let text: Vec<String> = shapes
                .iter()
                .map(|l| match l.strip_prefix("slots ").map(|f| files.get(f)) {
                    Some(Some(rows)) => {
                        format!("slots {}", write_shapes_file(&(rows.join("\n") + "\n")))
                    }
                    _ => l.clone(),
                })
                .collect();
            let mut again = args.to_vec();
            again[at] = write_shapes_file(&(text.join("\n") + "\n"));
            from = create(&again);
            assert_eq!(from.digest, m.digest, "{what}: {who}'s sheet");
            assert_eq!(from.strings, m.strings, "{what}: {who}'s sheet");
        }
    }
    m
}

/// A first block with a rows file of its own.
fn first_with_rows() -> String {
    format!(
        "{}\nslots {}",
        FIRST.replace("\ndelta-blocks 52560", ""),
        write_shapes_file("# later\nkeep shift:+1\n\nkeep shift:+2\n")
    ) + "\ndelta-blocks 52560"
}

/// `later_args` of the blocks `bs`, all three seats used.
fn first_card(bs: &[&str]) -> Vec<String> {
    let mut a = later_args(T);
    a[1] = shapes(bs);
    a
}

#[test]
fn hmr_sheet_typed_again_first_card() {
    // Block 0 of a first card is not turned; it alone, typed out of order, is
    // numbered again.
    for (t, row, _) in CASES.into_iter().filter(|(t, ..)| t.contains("@1")) {
        let mut order: Vec<usize> = Vec::new();
        for at in t.match_indices('@').map(|(i, _)| i) {
            let j = usize::from(t.as_bytes()[at + 1] - b'0');
            if !order.contains(&j) {
                order.push(j);
            }
        }
        let map: Vec<String> = order.iter().map(|j| ["B", "C", "F"][*j].into()).collect();
        let mut a = s(&["--shapes", &shapes(&[&block(t, row)]), "--seat-map"]);
        a.extend([map.join(","), "--keys".to_owned()]);
        for (i, j) in order.iter().enumerate() {
            let l = ['B', 'C', 'F'][*j];
            a.push(format!("@{j}={}", record_at(&seed(l, *j), i as u8, 0)));
        }
        a.extend(roles(&N_ROLES));
        a.extend(s(&CONSENTS));
        let m = retype(t, &a);
        assert!(!m.stdout.contains(".stored"), "{t}");
    }
}

#[test]
fn hmr_sheet_typed_again_later_shape() {
    let zero = first_with_rows();
    for (t, row, _) in CASES {
        let m = retype(t, &first_card(&[&zero, &block(t, row)]));
        let turned = m.stdout.contains(" is unit ");
        assert_eq!(turned, !t.contains("{pk(@0),pk(@2)}"), "{t}");
        assert_eq!(m.stdout.contains(".stored1`"), turned, "{t}");
    }
}

#[test]
fn hmr_sheet_typed_again_addendum() {
    let base = n();
    for (t, row, _) in CASES {
        let m = retype(t, &addendum_args(&base, &block(t, row)));
        let turned = !t.contains("{pk(@0),pk(@2)}");
        assert_eq!(m.stdout.contains(".stored0`"), turned, "{t}");
    }
}

#[test]
fn hmr_sheet_typed_again_room_successor() {
    let base = n();
    let zero = block("tr(@0,{pk(@2),and_v(v:pk(@1),older(52560))})", "keep off");
    retype("shape 0", &room_args(&base, &[&zero]));
    let zero = first_with_rows();
    for (t, row, _) in CASES {
        let m = retype(t, &room_args(&base, &[&zero, &block(t, row)]));
        let turned = !t.contains("{pk(@0),pk(@2)}");
        assert_eq!(m.stdout.contains(".stored1`"), turned, "{t}");
    }
}

#[test]
fn hmr_sheet_one_rows_file_for_two_blocks() {
    let f = write_shapes_file("off add-wait:4320\n");
    // Block 1 is turned, block 2 is not: the sheet prints both orders.
    let b1 = format!("{T}\nslots {f}");
    let b2 = format!("tr(UNSPENDABLE(liana),{{pk(@0),and_v(v:pk(@2),pk(@1))}})\nslots {f}");
    let m = retype("one file", &first_card(&[FIRST, &b1, &b2]));
    let (files, _) = sheet(&m, "alice");
    assert_eq!(files[&f], ["off add-wait:4320"]);
    assert_eq!(files[&format!("{f}.stored1")], ["add-wait:4320 off"]);
    // Block 2's file already has the name that block 1's would get.
    let taken = format!("{f}.stored1");
    std::fs::write(&taken, "keep off\n").expect("a rows file");
    let b2 = b2.replace(&f, &taken);
    let m = retype("a taken name", &first_card(&[FIRST, &b1, &b2]));
    let (files, _) = sheet(&m, "alice");
    assert_eq!(files[&taken], ["keep off"]);
    assert_eq!(
        files[&format!("{f}.stored1.stored1")],
        ["add-wait:4320 off"]
    );
}

#[test]
fn hmr_sheet_prints_turned_rows_at_any_length() {
    // Rows longer than the sheet takes: the turned ones are in no file the
    // maker has, so they are printed; the given ones are named.
    let gap = " ".repeat(5_000);
    let f1 = write_shapes_file(&format!("keep{gap}add-wait:4320\nkeep off\n"));
    let f2 = write_shapes_file(&format!("add-wait:4320{gap}keep\n"));
    let b1 = format!("{T}\nslots {f1}");
    let b2 = format!("tr(UNSPENDABLE(liana),{{pk(@0),and_v(v:pk(@2),pk(@1))}})\nslots {f2}");
    let m = create(&first_card(&[FIRST, &b1, &b2]));
    let notes = m.notes("alice");
    let has = |x: &str| {
        assert!(
            notes.iter().any(|l| l.contains(x)),
            "{x}\n{}",
            notes.join("\n")
        )
    };
    has(&format!(
        "the shapes file (`--shapes FILE`) and the slot rows file it names, `{f1}.stored1` (2 rows), all printed below in full; and the slot rows file it also names, `{f2}` (1 row), too long for this sheet: keep a copy with this kit"
    ));
    has(&format!(
        "the shapes file, each template as the card stores it (give it to `create` as `--shapes FILE`); missing here, too long for this sheet: the slot rows of `{f2}` (1 row). Keep a copy of that file with this kit"
    ));
    let at = notes
        .iter()
        .position(|l| l.starts_with("the rows file `"))
        .expect("the turned rows");
    assert_eq!(
        notes[at + 1..at + 3],
        ["  add-wait:4320 keep", "  off keep"]
    );
}

/// The digest `mr` 0.1.0-alpha.6 gave the card of [`T`] and `add-wait:4320
/// keep` as block 1 of a first card, as an addendum and as block 1 of a room
/// successor: it did not move the rows with the leaves.
const ALPHA6: [&str; 3] = ["9e18774107233de2", "3fa506077ec1cfbb", "edac3fbe11419233"];

#[test]
fn hmr_turned_shape_says_how_to_make_an_alpha6_card_again() {
    let (row, base) = ("add-wait:4320 keep", n());
    let head = "the card stores this template as ";
    let tail = "to make again a card that `mr` 0.1.0-alpha.6 or earlier made of this block, put this template in the shapes file and leave the rows file as it was";
    let runs = |b: &str| {
        [
            later_args(b),
            addendum_args(&base, b),
            room_args(&base, &[FIRST, b]),
        ]
    };
    for (args, want) in runs(&block(T, row)).iter().zip(ALPHA6) {
        // The sheet as alpha.6 printed it: another card, and the way to that one.
        let m = create(args);
        assert_ne!(m.digest, want);
        let line = m
            .stdout
            .lines()
            .find(|l| l.contains(tail))
            .expect("the way to an alpha.6 card");
        let at = line.find(head).expect("the template") + head.len();
        let stored = line[at..].split(" (the leaf").next().expect("a template");
        // Done as told: that template, the rows file as it was.
        let i = args.iter().position(|a| a == "--shapes").expect("a file") + 1;
        let file = std::fs::read_to_string(&args[i]).expect("the shapes file");
        let mut again = args.clone();
        again[i] = write_shapes_file(&file.replace(T, stored));
        assert_eq!(create(&again).digest, want);
    }
    // Rows that no file holds were never read in the typed order.
    let m = create(&later_args(&format!("{T}\nslots none")));
    assert!(m.stdout.contains(head) && !m.stdout.contains(tail));
}
