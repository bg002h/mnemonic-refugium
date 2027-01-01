//! Phase 0 of W1 (`design/SPEC_mr_sitting.md` §2.2, §4.1, §5, §14.2): the I2
//! hand-back's reader and writer. The rows are `design/TRACE_mr_sitting.md`'s.

use mr_codec::sitting::FileError;
use mr_codec::sitting::handback::{self, Child, HandBack, Key, Record, Root};

/// J1's hand-back, the literal file (`fixtures/j1-lf.handback`).
const J1: &str = include_str!("fixtures/j1-lf.handback");

const B_XPUB: &str = "tpubDCp3wZvQmRg5iEaY56JPt1xnX7nEE8xFzn8fX5yZmwTC8Qp5NAp52KnE9tbqYqSeV76iHe9TLZtQKD6xoVbwBM9jyJLNiGUEoU8Anv3saCV";
const D_XPUB: &str = "tpubDC6dDj85nGwmN9agYt8kWTn5nXp59M1UEXJjT5VcsYys4XSnmxZS3YD3ygHsXLWuGh48yS34DJHg3GCcyVg146Xdddzyc2KN6rzbwxjB6VH";

fn err(bytes: &[u8]) -> FileError {
    match handback::parse(bytes) {
        Ok(_) => panic!(
            "the file parsed, but a FileError was expected: {}",
            String::from_utf8_lossy(bytes)
        ),
        Err(e) => e,
    }
}

/// J1 with the one line `from` (a whole line) replaced by `to`.
fn changed(from: &str, to: &str) -> String {
    let want = format!("{from}\n");
    assert!(J1.contains(&want), "J1 has no line {from:?}");
    J1.replacen(&want, &format!("{to}\n"), 1)
}

fn line_of(text: &str, whole: &str) -> usize {
    text.lines()
        .position(|l| l == whole)
        .unwrap_or_else(|| panic!("no line {whole:?}"))
        + 1
}

#[test]
fn ms_rr_handback_reader() {
    let h = handback::parse(J1.as_bytes()).expect("J1 parses");
    let want = HandBack {
        network: "signet".into(),
        plan_id: "00000001".into(),
        plan_sha256: "0".repeat(64),
        made_by_version: "0.1.0".into(),
        made_by_commit: "00000000".into(),
        networked: false,
        roots: vec![Root {
            number: 1,
            letters: vec!['B', 'D'],
            children: vec![
                Child {
                    letter: 'B',
                    index: 274147,
                    fingerprint: "b38db19b".into(),
                },
                Child {
                    letter: 'D',
                    index: 274131,
                    fingerprint: "fef1645d".into(),
                },
            ],
            verified: true,
        }],
        keys: vec![
            Key {
                letter: 'B',
                person: "alice".into(),
                role: "creator".into(),
                fingerprint: "b38db19b".into(),
                records: vec![Record {
                    seat: 0,
                    fingerprint: "b38db19b".into(),
                    path: "270028h/1h/0h".into(),
                    xpub: B_XPUB.into(),
                }],
                verified: true,
            },
            Key {
                letter: 'D',
                person: "bob".into(),
                role: "heir".into(),
                fingerprint: "fef1645d".into(),
                records: vec![Record {
                    seat: 1,
                    fingerprint: "fef1645d".into(),
                    path: "270028h/1h/1h".into(),
                    xpub: D_XPUB.into(),
                }],
                verified: true,
            },
        ],
        hot: None,
        practice: false,
    };
    assert_eq!(h, want);
    assert_eq!(handback::write(&h), J1.as_bytes(), "write(parse(b)) == b");

    let v2 = J1.replacen("refugium-handback 1", "refugium-handback 2", 1);
    let e = err(v2.as_bytes());
    assert_eq!(e.line, 1);
    assert_eq!(
        e.to_string(),
        "version 2 is newer than this release reads (1): use a newer release of mr and mr-sitting"
    );
    rr_text_legs();
    record_run_legs();
    upgrade_leg();
    hot_record_leg();
}

#[test]
fn ms_rr_handback_strict() {
    let what = |e: &FileError, line: usize, why: &str| {
        assert_eq!(e.line, line, "line of {e}");
        assert_eq!(e.to_string(), why);
    };

    // Root blocks are numbered 1, 2, … in file order (§5: one per plan
    // root, plan order; §14.3 numbers a record root by its `<n>`).
    what(
        &err(changed("root 1", "root 2").as_bytes()),
        8,
        "root: root is the block's place among the root blocks (1, then 2, and so on), with no leading zero",
    );

    // A record whose fingerprint is not its key block's (§5: the key's
    // records are with the key's passphrase, at its fingerprint).
    let rec_d = J1
        .lines()
        .find(|l| l.starts_with("record @1=[fef1645d/"))
        .expect("key D's record");
    let bad = rec_d.replacen("[fef1645d/", "[0badf00d/", 1);
    what(
        &err(changed(rec_d, &bad).as_bytes()),
        25,
        &format!("record: {RULE_RECORD}"),
    );

    // ST-FILE-01, the eight `<what>`s.
    let mut bad_utf8 = J1.as_bytes().to_vec();
    let at = J1.find("alice").unwrap();
    bad_utf8[at] = 0xff;
    what(&err(&bad_utf8), 15, "not this file's text: not UTF-8");
    let bom = format!("\u{feff}{J1}");
    what(
        &err(bom.as_bytes()),
        1,
        "not this file's text: a byte-order mark",
    );
    let tab = changed("person alice", "person\talice");
    what(&err(tab.as_bytes()), 15, "not this file's text: a tab");
    let cr = changed("person alice", "person alice\r");
    what(
        &err(cr.as_bytes()),
        15,
        "not this file's text: a carriage return",
    );
    let sp = changed("person alice", "person alice ");
    what(
        &err(sp.as_bytes()),
        15,
        "not this file's text: a space at the end of the line",
    );
    let no_lf = J1.strip_suffix('\n').unwrap();
    what(
        &err(no_lf.as_bytes()),
        26,
        "not this file's text: no line end at the end of the file",
    );
    let two = J1.replacen("verified yes\n\nkey B", "verified yes\n\n\nkey B", 1);
    what(
        &err(two.as_bytes()),
        14,
        "not this file's text: two empty lines in a row",
    );
    let end = format!("{J1}\n");
    what(
        &err(end.as_bytes()),
        27,
        "not this file's text: an empty line at the end",
    );

    // ST-FILE-02, ST-FILE-03.
    let magic = changed("refugium-handback 1", "refugium-handbacks 1");
    what(
        &err(magic.as_bytes()),
        1,
        "it must start with refugium-handback 1",
    );

    // ST-FILE-04, ST-FILE-05 (a repeated `child` is not one).
    let unknown = changed("person alice", "nickname alice");
    what(&err(unknown.as_bytes()), 15, "unknown line");
    let twice = changed("network signet", "network signet\nnetwork signet");
    what(
        &err(twice.as_bytes()),
        3,
        "network is given twice in this block",
    );
    let child_twice = changed(
        "child D 274131 fef1645d",
        "child D 274131 fef1645d\nchild D 274131 fef1645d",
    );
    let h = handback::parse(child_twice.as_bytes()).expect("a repeated child parses");
    assert_eq!(h.roots[0].children.len(), 3);
    assert_eq!(handback::write(&h), child_twice.as_bytes());

    // ST-FILE-06 at the block's first line, ST-FILE-07, ST-FILE-08.
    let no_verified = J1.replacen(
        "child D 274131 fef1645d\nverified yes\n",
        "child D 274131 fef1645d\n",
        1,
    );
    what(
        &err(no_verified.as_bytes()),
        8,
        "this block has no verified line",
    );
    let keys_block = changed("key B", "keys B");
    what(&err(keys_block.as_bytes()), 14, "unknown block");
    let (head, rest) = J1.split_once("root 1\n").unwrap();
    let (root_part, key_part) = rest.split_once("key B\n").unwrap();
    let swapped = format!(
        "{head}key B\n{}root 1\n{}",
        key_part.trim_end_matches('\n').to_owned() + "\n\n",
        root_part.trim_end_matches('\n').to_owned() + "\n"
    );
    let at = line_of(&swapped, "root 1");
    what(
        &err(swapped.as_bytes()),
        at,
        "blocks are out of order: the header, then roots, then keys, then the phone wallet",
    );

    // ST-FILE-10 at the line that should have come first.
    let order = J1.replacen(
        "role creator\nfingerprint b38db19b\n",
        "fingerprint b38db19b\nrole creator\n",
        1,
    );
    what(
        &err(order.as_bytes()),
        17,
        "role must come before fingerprint in this block",
    );

    // ST-FILE-09: the value's rule, the build's one constant per key.
    let net = changed("network signet", "network mainnet");
    what(
        &err(net.as_bytes()),
        2,
        "network: network is main, signet, testnet or regtest",
    );
    let lead = changed("child B 274147 b38db19b", "child B 0274147 b38db19b");
    let e = err(lead.as_bytes());
    assert_eq!(e.line, 10);
    assert!(e.to_string().starts_with("child: child is "), "{e}");
    let made = changed(
        "made-by mr-sitting 0.1.0 (00000000)",
        "made-by mr-sitting 0.1.0 (0000000G)",
    );
    let e = err(made.as_bytes());
    assert_eq!(e.line, 5);
    assert!(e.to_string().starts_with("made-by: made-by is "), "{e}");
    let id = changed("plan-id 00000001", "plan-id 0000000A");
    assert_eq!(err(id.as_bytes()).line, 3);
    xpub_kind_legs();
    value_rule_legs();
}

/// E-SIT-95: no reason of a sitting file repeats a value or an unknown word of the file.
#[test]
fn ms_file_refusal_repeats_no_text() {
    // Neither a name, a number nor a word of any grammar; long, as a private key is.
    let secret = "SECRET,word".repeat(10);
    let mut hb = handback::parse(J1.as_bytes()).expect("J1");
    hb.practice = true;
    hb.hot = Some(handback::Hot {
        letter: 'B',
        words: 24,
        index: 7,
        word1: "C".into(),
        parent_passphrase: false,
        seat: Some(1),
        keys: vec![format!("[fef1645d/270028h/1h/1h]{D_XPUB}")],
        verified: Some(true),
    });
    let hb = String::from_utf8(handback::write(&hb)).unwrap();
    let (a, c, e) = ("ab".repeat(32), "cd".repeat(32), "ef".repeat(32));
    let i8 = format!(
        "refugium-closing-in 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {a}\nhandback-sha256 {c}\ncard {I8_CARD}\n"
    );
    let i9 = format!(
        "refugium-closing-out 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {a}\nclosing-in-sha256 {e}\nresult pass\n"
    );
    let plates = payload::write(&payload_of(Plate::Key('C'), "SEED C: DEVICE")).unwrap();
    let plates = String::from_utf8(plates).unwrap();
    type Read = fn(&[u8]) -> Option<FileError>;
    let files: [(&str, Read); 7] = [
        (PLAN_FULL, |b| plan::parse(b).err()),
        (PLAN_HOTQ, |b| plan::parse(b).err()),
        (PLAN_C_REC, |b| plan::parse(b).err()),
        (&hb, |b| handback::parse(b).err()),
        (&i8, |b| closing::parse_i8(b).err()),
        (&i9, |b| closing::parse_i9(b).err()),
        (&plates, |b| payload::parse(b).err()),
    ];
    for (file, read) in files {
        assert!(read(file.as_bytes()).is_none(), "{file}");
        let lines: Vec<&str> = file.lines().collect();
        for (i, line) in lines.iter().enumerate().filter(|(_, l)| !l.is_empty()) {
            let key = line.split(' ').next().unwrap();
            // The line as a stranger, with a value and alone; the key with that value.
            for bad in [
                format!("{secret} x"),
                secret.clone(),
                format!("{key} {secret}"),
            ] {
                let mut changed = lines.clone();
                changed[i] = &bad;
                let text = changed.join("\n") + "\n";
                let Some(e) = read(text.as_bytes()) else {
                    // Any one word is a card here; the program that reads it judges it.
                    assert_eq!(bad, format!("card {secret}"), "taken: {file}");
                    continue;
                };
                assert!(!e.to_string().contains("SECRET"), "{e}");
                assert_eq!(e.line, i + 1, "{bad}: {e}");
            }
        }
    }
}

// ---- ms_rr_handback_strict: the xpub-kind legs (record-network ruling (b)) ----

fn main_kind_of(x: &str) -> String {
    use std::str::FromStr;
    let mut k = bitcoin::bip32::Xpub::from_str(x).expect("xpub");
    k.network = bitcoin::NetworkKind::Main;
    k.to_string()
}

const RULE_RECORD: &str = "record is @<j>=[<fp>/<path>]<xpub>: a seat number 0 to 255, the block's fingerprint (8 lowercase hex digits), a path with h for hardened steps, and an extended public key of the network (tpub on a test network, xpub on main)";
const RULE_HOT_KEY: &str = "hot-key is [<fp>/<path>]<xpub>: an 8-digit lowercase hex fingerprint, a path with h for hardened steps, and an extended public key of the network (tpub on a test network, xpub on main)";

/// `ms_rr_handback_strict`'s xpub-kind legs (TRACE row `ms_rr_handback_strict`), run at its end.
fn xpub_kind_legs() {
    let rec_d = format!("record @1=[fef1645d/270028h/1h/1h]{D_XPUB}");
    let rec_b = format!("record @0=[b38db19b/270028h/1h/0h]{B_XPUB}");
    // (k1) a signet hand-back, key D's record xpub re-encoded for main.
    let d_main = format!("record @1=[fef1645d/270028h/1h/1h]{}", main_kind_of(D_XPUB));
    let k1 = changed(&rec_d, &d_main);
    let e = err(k1.as_bytes());
    assert_eq!(
        (e.line, e.to_string()),
        (25, format!("record: {RULE_RECORD}"))
    );
    // (k2) `network main` alone: the first record line (B's tpub).
    let k2 = changed("network signet", "network main");
    let e = err(k2.as_bytes());
    assert_eq!(
        (e.line, e.to_string()),
        (18, format!("record: {RULE_RECORD}"))
    );
    // (k3) `network main` and every record re-encoded for main: parses.
    let b_main = format!("record @0=[b38db19b/270028h/1h/0h]{}", main_kind_of(B_XPUB));
    let k3 = k2.replacen(&rec_b, &b_main, 1).replacen(&rec_d, &d_main, 1);
    let hb = handback::parse(k3.as_bytes()).expect("an all-main hand-back parses");
    assert_eq!(hb.network, "main");
    // (k4) a signet hand-back whose hot block's hot-key is main's kind.
    let mut hb = handback::parse(J1.as_bytes()).expect("J1");
    let hk = format!("[fef1645d/270028h/1h/1h]{}", main_kind_of(D_XPUB));
    hb.hot = Some(handback::Hot {
        letter: 'B',
        words: 24,
        index: 7,
        word1: "C".into(),
        parent_passphrase: false,
        seat: Some(1),
        keys: vec![hk.clone()],
        verified: Some(true),
    });
    let bytes = handback::write(&hb);
    let text = String::from_utf8(bytes.clone()).unwrap();
    let line = line_of(&text, &format!("hot-key {hk}"));
    let e = err(&bytes);
    assert_eq!(
        (e.line, e.to_string()),
        (line, format!("hot-key: {RULE_HOT_KEY}"))
    );
    // (k4 control) the same hot-key at signet's kind parses.
    let mut ok = hb.clone();
    ok.hot.as_mut().unwrap().keys = vec![format!("[fef1645d/270028h/1h/1h]{D_XPUB}")];
    handback::parse(&handback::write(&ok)).expect("a signet hot-key parses");
}

// ---- ms_rr_handback_strict: value-rule edges (ST-FILE-09; mutation survivors, batch 1) ----

/// `ms_rr_handback_strict`'s value-rule legs (TRACE row `ms_rr_handback_strict`), run at its end:
/// the index bound (RULE_CHILD "0 to 2147483647"), a letter's width and range, a
/// bracket record's fingerprint, and a person's length and characters (RULE_PERSON
/// "1 to 64 bytes with no space, comma, colon, # or =").
fn value_rule_legs() {
    let refused = |text: &str, line: usize, starts: &str| {
        let e = err(text.as_bytes());
        assert_eq!(e.line, line, "line of {e}");
        assert!(e.to_string().starts_with(starts), "{e}");
    };
    // The index bound: 2147483647 is the last index, 2147483648 is refused.
    let top = changed("child B 274147 b38db19b", "child B 2147483647 b38db19b");
    let h = handback::parse(top.as_bytes()).expect("index 2147483647 parses");
    assert_eq!(h.roots[0].children[0].index, 2_147_483_647);
    refused(
        &changed("child B 274147 b38db19b", "child B 2147483648 b38db19b"),
        10,
        "child: child is a letter B to P",
    );
    // A letter is one character in range: A, Q and a two-character value are refused.
    for bad in ["A", "Q", "BB"] {
        refused(
            &changed(
                "child B 274147 b38db19b",
                &format!("child {bad} 274147 b38db19b"),
            ),
            10,
            "child: child is a letter B to P",
        );
    }
    // A bracket record's fingerprint is 8 lowercase hex digits (a hot-key has no
    // block fingerprint to be compared with, so only this rule refuses it).
    let mut hb = handback::parse(J1.as_bytes()).expect("J1");
    let hot = |key: String| handback::Hot {
        letter: 'B',
        words: 24,
        index: 7,
        word1: "C".into(),
        parent_passphrase: false,
        seat: Some(1),
        keys: vec![key],
        verified: Some(true),
    };
    hb.hot = Some(hot(format!("[FEF1645D/270028h/1h/1h]{D_XPUB}")));
    let bytes = handback::write(&hb);
    let text = String::from_utf8(bytes.clone()).unwrap();
    let line = line_of(&text, &format!("hot-key [FEF1645D/270028h/1h/1h]{D_XPUB}"));
    refused(&text, line, "hot-key: hot-key is ");
    // A child's fingerprint is 8 lowercase hex digits (ST-FILE-09, RULE_CHILD: "a letter B to P,
    // an index ..., and the fingerprint"): uppercase, 7 and 9 digits and a non-hex digit are refused.
    for bad in ["B38DB19B", "b38db19", "b38db19bb", "b38db19g"] {
        refused(
            &changed("child B 274147 b38db19b", &format!("child B 274147 {bad}")),
            10,
            "child: child is a letter B to P",
        );
    }
    // `hot` takes 12 as well as 24 words (RULE_HOT: "12 or 24"), and a second `hot` block is out
    // of order (ST-FILE-08: "the header, then roots, then keys, then the phone wallet").
    let mut hb12 = handback::parse(J1.as_bytes()).expect("J1");
    hb12.hot = Some(handback::Hot {
        letter: 'B',
        words: 12,
        index: 7,
        word1: "C".into(),
        parent_passphrase: false,
        seat: Some(1),
        keys: vec![format!("[fef1645d/270028h/1h/1h]{D_XPUB}")],
        verified: Some(true),
    });
    let text12 = String::from_utf8(handback::write(&hb12)).unwrap();
    let h12 = handback::parse(text12.as_bytes()).expect("a 12-word hot parses");
    assert_eq!(h12.hot.as_ref().map(|h| h.words), Some(12));
    let at = text12.find("\nhot ").expect("a hot block") + 1;
    let twice = format!("{text12}\n{}", &text12[at..]);
    let second = twice.lines().count() - text12[at..].lines().count() + 1;
    let e = err(twice.as_bytes());
    assert_eq!(e.line, second, "line of {e}");
    assert_eq!(
        e.to_string(),
        "blocks are out of order: the header, then roots, then keys, then the phone wallet"
    );
    // A person: 64 bytes parse; empty, 65 bytes and each forbidden character are refused.
    let long = "a".repeat(64);
    let h = handback::parse(changed("person alice", &format!("person {long}")).as_bytes())
        .expect("a 64-byte person parses");
    assert_eq!(h.keys[0].person, long);
    refused(
        &changed("person alice", "person"),
        15,
        "person: person is a name",
    );
    let too_long = "a".repeat(65);
    refused(
        &changed("person alice", &format!("person {too_long}")),
        15,
        "person: person is a name",
    );
    for bad in ["al ice", "al,ice", "al:ice", "al#ice", "al=ice"] {
        refused(
            &changed("person alice", &format!("person {bad}")),
            15,
            "person: person is a name",
        );
    }
}

// ---- in-process `create` runs (the mutation gate runs `mr-codec`'s tests only) ----

const ROOT1: &str = "anxiety ability own sphere oyster original advance lottery borrow vehicle wrong damage above vault spread sphere defense adult genius match reflect round crucial blanket";

/// Runs `f` on a thread of `mr_codec::par::STACK_BYTES` (the codec's calling convention).
fn on_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// Root 1's child `letter` on signet, with no passphrase (FX1, walk 2b).
fn child_of(letter: char) -> mr_codec::seeds::Seed {
    let entropy = mr_codec::root::read_root(1, ROOT1).unwrap();
    let master = mr_codec::root::root_master(&entropy, "").unwrap();
    let child = mr_codec::bip85::grown(
        &master,
        mr_codec::root::coin(mr_codec::Network::Signet),
        letter as u8 - b'A',
    )
    .unwrap();
    mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &mr_codec::root::words_entropy(&child.words).unwrap(),
        "",
    )
    .unwrap()
}

/// `--keys` value `@seat=[fp/path]xpub` of J1's child `letter` at seat `seat`.
fn key_of(letter: char, seat: u8) -> String {
    let path = format!("m/270028'/1'/{seat}'");
    let xpub = child_of(letter)
        .xpub_at(&path.parse().unwrap(), mr_codec::Network::Signet)
        .unwrap();
    format!(
        "@{seat}=[{}/{}]{xpub}",
        child_of(letter).master_fingerprint(),
        &path[2..]
    )
}

/// J1's `create` request (alice creator B,D; bob heir D; seats @0 B, @1 D), without a root source.
fn j1_request() -> mr_codec::api::CreateRequest {
    let mut r = mr_codec::api::CreateRequest::default();
    r.template = Some("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))".into());
    r.preset = Some("none".into());
    r.height = Some(1_000_000);
    r.time = Some(1_900_000_000);
    r.no_other_cards_on_these_paths = true;
    r.root_first_card = true;
    r.role = strs(&["alice=creator:B,D", "bob=heir:D"]);
    r.seat_map = Some("B,D".into());
    r.keys.keys = vec![key_of('B', 0), key_of('D', 1)];
    r
}

/// The stdout and stderr lines and the exit code of one run, `--root -` (`hb` None) or
/// `--root-record` on the hand-back text `hb`.
struct Run {
    code: u8,
    out: Vec<String>,
    err: Vec<String>,
    /// The refusal's message (`mr: <message>`), when the run failed.
    fail: Option<String>,
    /// The hand-back's path, for a `--root-record` run.
    path: String,
    /// What `Io` printed at once on stderr (warnings, before the report).
    io_err: String,
}

fn run_j1(
    hb: Option<String>,
    tweak: impl FnOnce(&mut mr_codec::api::CreateRequest) + Send + 'static,
) -> Run {
    run_j1_in(hb, "", tweak)
}

fn run_j1_in(
    hb: Option<String>,
    stdin: &'static str,
    tweak: impl FnOnce(&mut mr_codec::api::CreateRequest) + Send + 'static,
) -> Run {
    on_stack(move || {
        use mr_codec::api::{self, Stream};
        let mut r = j1_request();
        let input;
        let mut shown = String::new();
        match hb {
            None => {
                r.root = vec!["-".into()];
                input = format!("{ROOT1}\n\n\n\n");
            }
            Some(text) => {
                input = stdin.to_owned();
                let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sitting_rr");
                std::fs::create_dir_all(&dir).unwrap();
                let path = dir.join(format!("hb-{:?}.txt", std::thread::current().id()));
                std::fs::write(&path, text).unwrap();
                shown = path.to_string_lossy().into_owned();
                r.root_record = Some(path);
            }
        }
        tweak(&mut r);
        let mut io = api::ScriptedIo::new(&input);
        let o = api::create(r, mr_codec::Network::Signet, &mut io);
        let lines = |s: Stream| -> Vec<String> {
            o.report
                .printed()
                .iter()
                .filter(|p| p.stream == s)
                .map(|p| p.text.to_string())
                .collect()
        };
        Run {
            code: o.code(),
            out: lines(Stream::Stdout),
            err: lines(Stream::Stderr),
            fail: o.result.as_ref().err().map(|f| f.message.clone()),
            path: shown,
            io_err: io.stderr().to_owned(),
        }
    })
}

// ---- ms_rr_handback_reader: the texts of `create --root-record` and `mr child` ----
//
// Batch 1 of the W1p0 mutation survivors. `mr-codec`'s own tests are the only ones the
// mutation gate runs, and `error.rs`'s ST-RR-01 .. ST-RR-19, ST-C-03, ST-C-04 and
// `chain_text.rs`'s AT28, AT29 and the successor's rehearsal line are pinned end to end only
// by `mr-cli`'s rows (`ms_rr_file_refusals` and the others), so these legs pin each text here,
// as the spec's row words it (`design/SPEC_mr_sitting.md` §15, `design/SPEC_refugium_mr1.md`
// §5e), at one example.

/// `base` with each `(from, to)` span replaced once, in order (each span must occur).
fn spans(base: &str, edits: &[(&str, &str)]) -> String {
    let mut t = base.to_owned();
    for (from, to) in edits {
        assert!(t.contains(from), "no span {from:?} in {t:?}");
        t = t.replacen(from, to, 1);
    }
    t
}

/// `ms_rr_handback_reader`'s text legs (TRACE row `ms_rr_handback_reader`), run at its end.
fn rr_text_legs() {
    use mr_codec::chain_text as ct;
    use mr_codec::error as e;
    let p = "/x/hb.txt";
    // ST-RR-01 .. ST-RR-06.
    assert_eq!(
        e::rr_cannot_read(p, "No such file (os error 2)"),
        "`--root-record` file: cannot read the file: No such file (os error 2)"
    );
    assert_eq!(
        e::rr_does_not_parse(p, 7, "network: network is main, signet, testnet or regtest"),
        "`--root-record` file line 7: network: network is main, signet, testnet or regtest"
    );
    assert_eq!(
        e::rr_wrong_network(p, "main", "signet"),
        "`--root-record` file: this hand-back is for network main; this run is on signet"
    );
    assert_eq!(
        e::rr_no_root(p),
        "`--root-record` file: this hand-back has no root: give its keys with `--keys-file`, without `--root-record` and `--root-first-card`"
    );
    assert_eq!(
        e::rr_not_together(p, 9, "root 1 lists letter B, but has no child B line"),
        "`--root-record` file line 9: the hand-back does not hold together: root 1 lists letter B, but has no child B line"
    );
    assert_eq!(
        e::rr_record_check(
            p,
            1,
            'D',
            2,
            "its fingerprint is 0badf00d; the hand-back's is fef1645d"
        ),
        "seat @1 (letter D) is root 2's child D by the hand-back file, but the key given for seat @1 is not the hand-back's: its fingerprint is 0badf00d; the hand-back's is fef1645d. Give each seat of a root's seed the key of the hand-back's record line for that seat"
    );
    // ST-RR-07: K41's pointer ends it.
    let pointer = e::t8_line(2, "signet", "B,D")
        .rsplit_once("keep the paper root; ")
        .expect("T8's tail")
        .1
        .to_owned();
    assert_eq!(
        e::rr_not_verified(2),
        format!(
            "root 2's plate is not checked yet: the hand-back says verified no. Before any deposit, on the computer that ran the sitting, type the plate as engraved into `mr-sitting verify --plan PLAN --hand-back HAND_BACK --root 2`, PLAN and HAND_BACK being that sitting's files; it must exit 0. If it does not: deposit nothing, destroy nothing and keep the plate; {pointer}"
        )
    );
    // ST-RR-08: K42's text (a first card) with its three spans changed.
    let k42 = e::t20_line("signet", "6f8e5cf1e2829654");
    let a = spans(
        &k42,
        &[
            (
                "not the file given to `create`, which `create` already checked",
                "not the hand-back's records given to `create`",
            ),
            (
                "SEEDS_YOU_HOLD every word set `mr child` printed for this card, and every other seed your role lists",
                "SEEDS_YOU_HOLD every seed your role lists",
            ),
        ],
    );
    let from = "for a word set `mr child` printed";
    let at = a.find(from).expect("the third span's start");
    let endmark = "with other keys";
    let end = at + a[at..].find(endmark).expect("the third span's end") + endmark.len();
    assert_eq!(
        e::rr_t20_line("signet", "6f8e5cf1e2829654"),
        format!(
            "{}for a seed a root made, check that root's plate with `mr-sitting verify`, typing it from the steel, with that sitting's plan and hand-back{}",
            &a[..at],
            &a[end..]
        )
    );
    // ST-RR-10, ST-RR-11 (both forms), ST-RR-13, ST-RR-19.
    assert_eq!(
        e::rr_kit_letter_line("bob", 'D'),
        "for bob's kit: letter D; load it on a new or empty signer, and on no other unless its own seed is backed up, with the passphrase it was given when it was made, or with none if it was given none"
    );
    assert_eq!(
        e::rr_has_no_key_tail(p, 1, 'D', true),
        "`mr` never generates a seed: the hand-back file holds seat @1's key in key D's record lines; give it to `create` with the other records"
    );
    assert_eq!(
        e::rr_has_no_key_tail(p, 1, 'D', false),
        "`mr` never generates a seed: the hand-back file has no record for seat @1: that sitting's plan did not seat key D there; re-plan in mr-gui"
    );
    let first_sitting = e::destroy_line()
        .strip_prefix(e::DESTROY_LINE_BODY)
        .expect("the destroy line is its body and a pointer")
        .to_owned();
    assert_eq!(
        e::rr_destroy_line(),
        format!(
            "destroy nothing until the closing checklist's `verify` lines pass; then destroy every paper copy of words or of an ms1 string the mr-sitting session showed, and every plate that failed its check and was engraved again (grind or cut through every character); never a plate that passed its check, in the session or later (each root's plate, each seed's own plate, the hot child's plate): each is a root or a seed of this set; {first_sitting}"
        )
    );
    assert_eq!(
        e::rr_hot_search_refused(p, 'B', 1),
        "`--root-record` file: seed B is root 1's child: this run makes no hot child of it; give the one the sitting made, from the hand-back's `hot` block, with `--hot-record`, `--hot-key`, `--hot-parent-passphrase` and `--hot-parent-fp`"
    );
    // ST-RR-15 .. ST-RR-18: the shipped texts with their spans changed.
    assert_eq!(
        e::rr_root_rehearsal_line(1, "signet", "B,D"),
        spans(
            &e::root_rehearsal_line(1, "signet", "B,D"),
            &[(
                "at its prompt and its passphrase from memory (none if it has none), must exit 0",
                "at its prompt and its passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none), must exit 0"
            )]
        )
    );
    let roots: Vec<ct::RootCardLetters> = vec![(1, vec![1])];
    for one in [true, false] {
        assert_eq!(
            e::rr_j11_line("signet", &roots, one),
            spans(
                &e::j11_line("signet", &roots, one),
                &[(
                    "typed at its prompt",
                    "typed at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none)"
                )]
            )
        );
    }
    assert_eq!(
        e::rr_remint_mismatch_line("signet", 1),
        spans(
            &e::remint_mismatch_line("signet", 1),
            &[(
                "these words carry none",
                "give each with the passphrase that seed was given when it was made, in `--passphrase <n>=-`, or with none if it was given none"
            )]
        )
    );
    assert_eq!(
        e::rr_remint_child_source(1, "signet", 'D', "m/270028'/1'/1'"),
        spans(
            &e::remint_child_source(1, "signet", 'D', "m/270028'/1'/1'"),
            &[
                (
                    " given in `--seeds`; ",
                    " given in `--seeds` (with `--passphrase <n>=-` if that seed was given its own passphrase); "
                ),
                (
                    "(no passphrase)",
                    "(with the passphrase that seed was given when it was made, or with none if it was given none)"
                ),
            ]
        )
    );
    // ST-C-03, ST-C-04 (`mr child`'s asked letter, spec §14.9 items 3 and 4).
    assert_eq!(
        e::child_pass_prompt('D'),
        "seed D's own passphrase, if it was given one (empty for none; not shown):"
    );
    assert_eq!(
        e::child_pass_still_no_match('D', 1),
        "letter D (seat @1): not a child of this root with the passphrase typed for seed D either; a mistyped passphrase gives another fingerprint: run again and type it"
    );
    // AT29, AT28 (both forms), the successor's rehearsal line (SPEC_refugium_mr1 §5e).
    let net = mr_codec::Network::Signet;
    assert_eq!(
        ct::at29(1, 3, "m/270028'/1'/1'", net),
        "seat @1 (letter D) is root-made and on no signer of yours: get its key at m/270028'/1'/1' in one of two ways: take the root plate out, run `mr child --network signet --letters D`, load the words on a new or empty signer, or on one whose every other seed is written down elsewhere, at this sitting with the passphrase that seed was given when it was made, or with none if it was given none, export the key, and wipe that signer; or ask its holder to export it from their own plate"
    );
    let tail = "each run must pass. If a run fails, a key was exported with the wrong passphrase or from another seed: export it again with the passphrase that seed was given when it was made, or with none if it was given none, and run `create` again. Then put each root plate back";
    let ask = "typing that plate at its prompt and, if `mr child` asks, each grown seed's own passphrase (empty for none)";
    let new = vec!["MR1NEW".to_owned()];
    assert_eq!(
        ct::at28(&roots_bd(), false, net, &new, &[]),
        format!(
            "before you engrave this card or deposit anything: take out each root plate below in turn and run its command, {ask}: with root 1's plate, `mr child --check --network signet --letters B,D MR1NEW `; {tail}"
        )
    );
    assert_eq!(
        ct::at28(&roots_bd(), true, net, &new, &[vec!["MR1OLD".to_owned()]]),
        format!(
            "before you engrave this card or deposit anything: this run read `--root-letters` as one root, so if the line \"later cards …\" in the kit notes of this set's newest card says this set has two or more roots, stop and run `create` again with that line's `--root-letters` values as printed; otherwise take out each root plate below in turn and run its command, {ask}: with root 1's plate, `mr child --check --network signet --letters B,D MR1NEW --card MR1OLD`; {tail}"
        )
    );
    let wipe = mr_codec::error::WIPE_LINE;
    let rehearsing =
        mr_codec::error::procedure_pointer(mr_codec::error::Procedure::RehearsingTheRoot);
    assert_eq!(
        ct::successor_rehearsal_line(net, &[(2, vec![5]), (1, vec![1, 3])]),
        format!(
            "rehearse yearly, on the offline computer, each root plate named here in turn, its ms1 string at the prompt and that root's passphrase from memory (none if it has none), and, if `mr child` asks, each grown seed's own passphrase from memory (empty for none): with root 1's plate, `mr child --check --network signet --letters B,D MR1_CARD`; with root 2's plate, `mr child --check --network signet --letters F MR1_CARD`; each run must exit 0 (it prints no words). If a run fails, or you cannot recall a passphrase: keep every signer, wipe none of them and deposit nothing more to this card's shapes; {rehearsing}. Then wipe the offline computer: {wipe}"
        )
    );
}

fn roots_bd() -> Vec<mr_codec::chain_text::RootCardLetters> {
    vec![(1, vec![1, 3])]
}

// ---- ms_rr_handback_reader: J1's `--root-record` run, in process ----------------------
//
// `create --root-record` on J1's hand-back (`fixtures/j1-lf.handback`) against the same card's
// `--root -` run (SPEC_mr_sitting §14.3 .. §14.6; ST-RR-07, ST-RR-09, ST-RR-10, ST-RR-11,
// ST-RR-13, ST-RR-15 .. ST-RR-18). The expected lines are the texts of `error.rs` (pinned
// literally in `rr_text_legs`), so what is checked here is that the run prints each one, in the
// place the spec names, and prints nothing else in its place.

impl Run {
    /// How many stdout lines are `text` (a kit-notes line, or a closing-checklist line `- text`).
    fn count(&self, text: &str) -> usize {
        self.out
            .iter()
            .filter(|l| l.trim().trim_start_matches("- ") == text)
            .count()
    }
}

fn record_run_legs() {
    use mr_codec::chain_text as ct;
    use mr_codec::error as e;
    let net = "signet";
    let root = run_j1(None, |_| {});
    let rec = run_j1(Some(J1.to_owned()), |_| {});
    assert_eq!((root.code, rec.code), (0, 0));
    let set_id = rec
        .out
        .iter()
        .find_map(|l| l.strip_prefix("set id: "))
        .expect("a set id line")
        .to_owned();
    let path = |i: u8| {
        mr_codec::card::path_text(
            &mr_codec::card::convention_path(i, 0, mr_codec::Network::Signet).unwrap(),
        )
    };
    let own: Vec<ct::RootCardLetters> = vec![(1, vec![1])];
    let all: Vec<ct::RootCardLetters> = vec![(1, vec![1, 3])];
    let base = mr_codec::root::base(mr_codec::root::coin(mr_codec::Network::Signet));

    // The record run: ST-RR-09, -10, -13, -15, -16, -17, -18 in the places of K44, K46, K45,
    // K63, K66, K68, K67; K41 and the ms1 plate lines are not printed (`verified yes`).
    assert_eq!(rec.count(e::EXPORT_PASSPHRASE_AS_MADE), 1);
    assert_eq!(rec.count(&e::rr_root_rehearsal_line(1, net, "B,D")), 1);
    assert_eq!(rec.count(&e::rr_kit_letter_line("bob", 'D')), 1);
    assert_eq!(
        rec.count(&e::rr_destroy_line()),
        2,
        "kit notes and closing checklist"
    );
    assert_eq!(rec.count(&e::rr_j11_line(net, &own, true)), 1);
    assert_eq!(rec.count(&e::rr_remint_mismatch_line(net, base)), 1);
    for (i, l) in [(0u8, 'B'), (1, 'D')] {
        let line = format!(
            "seat @{i} (letter {l}): {}",
            e::rr_remint_child_source(1, net, l, &path(i))
        );
        assert_eq!(rec.count(&line), 1, "{line}");
    }
    assert_eq!(
        rec.count(&e::rr_t20_line(net, &set_id)),
        1,
        "ST-RR-08 in K42's place"
    );
    assert_eq!(rec.count(&e::t20_line(net, &set_id)), 0);
    assert!(
        !rec.out.iter().any(|l| l.contains("is not checked yet")),
        "no ST-RR-07 for `verified yes`"
    );
    assert!(
        !rec.err
            .iter()
            .chain(&rec.out)
            .any(|l| l.contains("engrave this ms1 string")),
        "a record run prints no ms1 plate line (§14.6)"
    );
    // The kit notes' root lines and the closing lines every root run has, in a record run too.
    for line in [
        e::root_plate_note(1),
        e::WIPE_LINE.to_owned(),
        e::AT31.to_owned(),
        e::later_card_line(&[(1, vec![1, 3])]),
        e::layout_note(1),
        e::offline_guessing_note(1, false),
        e::SECOND_CARD_COPY.to_owned(),
    ] {
        assert_eq!(rec.count(&line), 1, "{line}");
    }
    let shown: Vec<&str> = rec
        .out
        .iter()
        .flat_map(|l| l.split('\n'))
        .map(str::trim)
        .collect();
    for item in e::no_mr_sheet() {
        for line in item.split('\n').map(str::trim) {
            assert!(shown.contains(&line), "the no-`mr` sheet's {line:?}");
        }
    }
    let _ = &all;

    // The `--root -` run prints K41 (T8), K44, K45, K46, K63, K66, K67 and K68 as shipped, and the
    // ms1 plates of the run (kit bob's, root 1's).
    assert_eq!(
        root.count(&e::t8_line(1, net, "B,D")),
        2,
        "T8: kit notes and closing checklist"
    );
    assert_eq!(root.count(e::EXPORT_NO_PASSPHRASE), 1);
    assert_eq!(root.count(&e::root_rehearsal_line(1, net, "B,D")), 1);
    assert_eq!(root.count(&e::destroy_line()), 2);
    assert_eq!(root.count(&e::j11_line(net, &own, true)), 1);
    assert_eq!(root.count(&e::remint_mismatch_line(net, base)), 1);
    assert_eq!(root.count("for bob's kit: letter D, no passphrase"), 1);
    for (i, l) in [(0u8, 'B'), (1, 'D')] {
        let line = format!(
            "seat @{i} (letter {l}): {}",
            e::remint_child_source(1, net, l, &path(i))
        );
        assert_eq!(root.count(&line), 1, "{line}");
    }
    assert_eq!(
        root.err
            .iter()
            .filter(|l| l.contains("engrave this ms1 string"))
            .count(),
        2,
        "kit bob's plate and root 1's"
    );
    for line in [
        e::root_plate_note(1),
        e::WIPE_LINE.to_owned(),
        e::AT31.to_owned(),
        e::later_card_line(&[(1, vec![1, 3])]),
    ] {
        assert_eq!(root.count(&line), 1, "{line}");
    }

    // ST-RR-07: `verified no` prints it in the closing checklist and in the kit notes, and K41's
    // line (T8) is not printed for the record run.
    let no = J1.replacen(
        "child D 274131 fef1645d\nverified yes\n",
        "child D 274131 fef1645d\nverified no\n",
        1,
    );
    let rec_no = run_j1(Some(no), |_| {});
    assert_eq!(rec_no.code, 0);
    assert_eq!(rec_no.count(&e::rr_not_verified(1)), 2);
    assert_eq!(rec_no.count(&e::t8_line(1, net, "B,D")), 0);

    // ST-RR-11: the "has no key" refusal's tail, the hand-back's form (record run) and the
    // shipped root form (`--root -`).
    let lead = format!(
        "@1 has no key: give it as `--keys @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its signer exports at {}; ",
        path(1)
    );
    let drop_d =
        |r: &mut mr_codec::api::CreateRequest| r.keys.keys.retain(|k| !k.starts_with("@1="));
    let rec_miss = run_j1(Some(J1.to_owned()), drop_d);
    assert_eq!(rec_miss.code, 2);
    assert_eq!(
        rec_miss.fail.as_deref(),
        Some(
            format!(
                "{lead}{}",
                e::rr_has_no_key_tail(&rec_miss.path, 1, 'D', true)
            )
            .as_str()
        )
    );
    let root_miss = run_j1(None, drop_d);
    assert_eq!(root_miss.code, 2);
    assert_eq!(
        root_miss.fail.as_deref(),
        Some(format!("{lead}{}", e::has_no_key_root_tail(net, 1, 'D', &path(1))).as_str())
    );

    // ST-RR-11, the hand-back's form when the key block holds no record for the seat: "has no
    // record for seat @1", not "holds seat @1's key" (`RecordFile::has_record`).
    let rec_d = J1
        .lines()
        .find(|l| l.starts_with("record @1=[fef1645d/"))
        .expect("key D's record");
    let no_rec_line = format!("{rec_d}\n");
    let no_record = J1.replacen(&no_rec_line, "", 1);
    assert_ne!(no_record, J1);
    let rec_none = run_j1(Some(no_record), drop_d);
    assert_eq!(rec_none.code, 2);
    assert_eq!(
        rec_none.fail.as_deref(),
        Some(
            format!(
                "{lead}{}",
                e::rr_has_no_key_tail(&rec_none.path, 1, 'D', false)
            )
            .as_str()
        )
    );

    // ST-RR-06 for the xpub alone (§14.5: "(fingerprint, path, xpub)"): the same public key with
    // another chain code, and the same chain code with another public key, are not the record's.
    {
        use bitcoin::bip32::Xpub;
        let d: Xpub = D_XPUB.parse().unwrap();
        let b: Xpub = B_XPUB.parse().unwrap();
        for other in [
            Xpub {
                chain_code: b.chain_code,
                ..d
            },
            Xpub {
                public_key: b.public_key,
                ..d
            },
        ] {
            let given = format!("@1=[fef1645d/270028h/1h/1h]{other}");
            let r = run_j1(Some(J1.to_owned()), move |r| r.keys.keys[1] = given);
            assert_eq!(r.code, 1);
            assert_eq!(
                r.fail.as_deref(),
                Some(
                    e::rr_record_check(
                        &r.path,
                        1,
                        'D',
                        1,
                        "the fingerprints match, but the path or the xpub differs"
                    )
                    .as_str()
                )
            );
        }
    }

    // T20c's fact line (§7 `create` *Root mode: keys*: "when seat's key is another child of the
    // root"): seat @0's key is child D's, with D's fingerprint (or none), gives the fact line; with
    // another fingerprint, or D's fingerprint and a key D does not derive, it does not.
    {
        let d = child_of('D');
        let d_fp = d.master_fingerprint().to_string();
        let xp = |path: &str| {
            d.xpub_at(&path.parse().unwrap(), mr_codec::Network::Signet)
                .unwrap()
        };
        let fact = "seat @0's key is root 1's child D's";
        let run0 = |given: String| {
            let r = run_j1(None, move |r| r.keys.keys[0] = given);
            assert_eq!(r.code, 2, "{:?}", r.fail);
            r.fail.expect("a refusal")
        };
        let own = run0(format!(
            "@0=[{d_fp}/270028h/1h/0h]{}",
            xp("m/270028'/1'/0'")
        ));
        assert!(own.contains(fact), "{own}");
        let other_fp = run0(format!(
            "@0=[deadbeef/270028h/1h/0h]{}",
            xp("m/270028'/1'/0'")
        ));
        assert!(
            other_fp.contains("seat @0 (letter B) is root 1's child B"),
            "{other_fp}"
        );
        assert!(!other_fp.contains(fact), "{other_fp}");
        let not_derived = run0(format!(
            "@0=[{d_fp}/270028h/1h/0h]{}",
            xp("m/270028'/2'/0'")
        ));
        assert!(
            not_derived.contains("seat @0 (letter B) is root 1's child B"),
            "{not_derived}"
        );
        assert!(!not_derived.contains(fact), "{not_derived}");
    }

    // §14.4 / §7 mask checks, a record child: a `--seeds` seed at a letter a plate names warns
    // when it is not that child (its master fingerprint is not the `child` line's), and the
    // child's own words do not.
    {
        let stale = |seed: &mr_codec::seeds::Seed| {
            let words = seed.words_text().to_string();
            // The seed's own key at its letter's seat, so that the run reaches the mask checks.
            let seat = usize::from(seed.letter() / 2);
            let path = format!("m/270028'/1'/{seat}'");
            let xpub = seed
                .xpub_at(&path.parse().unwrap(), mr_codec::Network::Signet)
                .unwrap();
            let given = format!(
                "@{seat}=[{}/{}]{xpub}",
                seed.master_fingerprint(),
                &path[2..]
            );
            let r = run_j1(Some(J1.to_owned()), move |r| {
                r.seeds.seeds = vec![words];
                r.keys.keys[seat] = given;
            });
            let letter = char::from(b'A' + seed.letter());
            (
                r.io_err
                    .lines()
                    .any(|l| l == e::seed_stale_warning(1, letter, 1)),
                format!("{:?} {:?} {}", r.code, r.fail, r.io_err),
            )
        };
        let (warned, err) = stale(&child_of('D'));
        assert!(!warned, "the child's own words warn: {err}");
        let parent = child_of('B');
        let stranger = (0..256u32)
            .map(|i| {
                parent
                    .bip85_child(mr_codec::header::ChildLength::Words24, i)
                    .expect("child")
            })
            .find(|c| matches!(c.letter(), 1 | 3))
            .expect("a seed at B or D that is not root 1's child");
        let (warned, err) = stale(&stranger);
        assert!(warned, "a stranger at a named letter does not warn: {err}");
    }

    // ST-RR-19 names the root of the parent's `child` line (`RecordFile::child_root`): root 2 when
    // the letter's child line is in the second root block.
    {
        let mut hb = handback::parse(J1.as_bytes()).expect("J1");
        let mut second = hb.roots[0].clone();
        second.number = 2;
        second.letters = vec!['D'];
        second.children = vec![second.children[1].clone()];
        hb.roots[0].letters = vec!['B'];
        hb.roots[0].children.truncate(1);
        hb.roots.push(second);
        let shapes =
            std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sitting_rr_shapes_search.txt");
        std::fs::create_dir_all(shapes.parent().unwrap()).unwrap();
        std::fs::write(
            &shapes,
            "template wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),pk(@2))))\nslots none\n",
        )
        .unwrap();
        let text = String::from_utf8(handback::write(&hb)).unwrap();
        let o = run_j1_in(Some(text), "", move |r| {
            r.template = None;
            r.preset = None;
            r.shapes = Some(shapes);
            r.seat_map = Some("B,D,hot".into());
            r.hot_child = Some("D:24".into());
            r.hot = Some("@2".into());
        });
        assert_eq!(o.code, 2, "{:?}", o.fail);
        assert_eq!(
            o.fail.as_deref(),
            Some(e::rr_hot_search_refused(&o.path, 'D', 2).as_str())
        );
    }

    // An heir's ms1 plate carries a passphrase note (K46, "no passphrase"; ST-RR-10) and a
    // co-signer's does not: a root-made seed on a co-signer's seat (`--accept-grown-cosigner`).
    let cosigner = run_j1(None, |r| {
        r.template = Some("wsh(multi(2,@0,@1))".into());
        r.role = strs(&["alice=creator:B", "dan=cosigner:D"]);
        r.accept_grown_cosigner = true;
    });
    assert_eq!(cosigner.code, 0);
    assert!(cosigner.out.iter().any(|l| l == "kit dan (co-signer):"));
    assert!(
        !cosigner.out.iter().any(|l| l.contains("dan's kit")),
        "no K46 line in a co-signer's kit"
    );
}

// ---- ms_rr_handback_reader: `upgrade`'s run, in process ------------------------------

/// `create::run_upgrade` on the owner-heir md1 card (a BIP 48 account per seat, testnet): it
/// exits 0 and prints the card it minted (SPEC_refugium_mr1 §7 `upgrade`: "`upgrade` is
/// `create` over the md1 card's descriptor").
fn upgrade_leg() {
    use mr_codec::api::{Report, ScriptedIo, Stream};
    use mr_codec::app::create::{run_upgrade, uprun::UpgradeRaw};
    use mr_codec::corpus_m6 as c6;
    let (code, shown) = on_stack(|| {
        let net = mr_codec::Network::Testnet;
        let mut d = c6::with_decl(
            &c6::raw_keyless("wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))"),
            c6::bip48_paths(2),
        );
        // A keyed md1 card: both seats' chain code and key in its Pubkeys TLV.
        d.tlv.pubkeys = Some(
            [(0u8, 'B'), (1, 'D')]
                .iter()
                .map(|&(i, l)| {
                    let x = child_of(l)
                        .xpub_at(&format!("m/48'/1'/{i}'/2'").parse().unwrap(), net)
                        .unwrap();
                    (i, md_codec::AccountKey::from_xpub(&x))
                })
                .collect(),
        );
        let raw = UpgradeRaw {
            md1: mr_codec::card::md1_card(&d).unwrap().strings,
            ..UpgradeRaw::default()
        };
        let mut req = mr_codec::api::CreateRequest::default();
        req.preset = Some("none".into());
        req.height = Some(1_000_000);
        req.time = Some(1_900_000_000);
        req.no_other_cards_on_these_paths = true;
        req.delta_blocks = Some(65_536);
        req.role = strs(&["alice=creator:B,D"]);
        req.seat_map = Some("B,D".into());
        req.accept_typed_letter = strs(&["@0", "@1"]);
        for (i, l) in [(0u8, 'B'), (1, 'D')] {
            let path = format!("m/48'/1'/{i}'/2'");
            let seed = child_of(l);
            let xpub = seed.xpub_at(&path.parse().unwrap(), net).unwrap();
            req.keys.keys.push(format!(
                "@{i}=[{}/{}]{xpub}",
                seed.master_fingerprint(),
                &path[2..]
            ));
        }
        let mut report = Report::default();
        let result = run_upgrade(&req, &raw, net, &mut report, &mut ScriptedIo::new(""));
        let shown: Vec<String> = report
            .printed()
            .iter()
            .filter(|p| p.stream == Stream::Stdout)
            .map(|p| p.text.to_string())
            .collect();
        (result.map_err(|f| f.message), shown)
    });
    assert_eq!(code, Ok(0));
    assert!(
        shown.iter().any(|l| l
            == "md1 card, in the stored numbering: wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))"),
        "{shown:?}"
    );
    assert!(shown.iter().any(|l| l.starts_with("card digest: ")));
}

// ---- ms_rr_handback_reader: J4's hot child by `--hot-record`, in process --------------

/// A record run whose hand-back has a `hot` block (ST-RR-18's neighbour, §14.4: "the hot record
/// route"): the hot child comes from `--hot-record`, so no `engrave this ms1 string` line is
/// printed for it (§14.6: the session showed and engraved every plate).
fn hot_record_leg() {
    use mr_codec::header::ChildLength;
    let parent = child_of('B');
    let (index, child) = (0..64u32)
        .map(|i| {
            (
                i,
                parent.bip85_child(ChildLength::Words24, i).expect("child"),
            )
        })
        .find(|(_, c)| !matches!(c.letter(), 0..=3))
        .expect("a hot child");
    let records: Vec<String> = [
        "m/86'/1'/0'",
        "m/84'/1'/0'",
        "m/49'/1'/0'",
        "m/44'/1'/0'",
        "m/270028'/1'/2'",
    ]
    .iter()
    .map(|p| {
        let x = child
            .xpub_at(&p.parse().unwrap(), mr_codec::Network::Signet)
            .unwrap();
        format!(
            "[{}/{}]{x}",
            child.master_fingerprint(),
            p.trim_start_matches("m/")
        )
    })
    .collect();
    let mut hb = handback::parse(J1.as_bytes()).expect("J1");
    hb.hot = Some(handback::Hot {
        letter: 'B',
        words: 24,
        index,
        word1: char::from(b'A' + child.letter()).to_string(),
        parent_passphrase: false,
        seat: Some(2),
        keys: records.iter().map(|r| r.replace('\'', "h")).collect(),
        verified: Some(true),
    });
    let shapes = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sitting_rr_shapes.txt");
    std::fs::create_dir_all(shapes.parent().unwrap()).unwrap();
    std::fs::write(
        &shapes,
        "template wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))\nslots none\n\ntemplate wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),pk(@2))))\nslots none\n",
    )
    .unwrap();
    let word1 = child.word1().to_owned();
    let parent_fp = parent.master_fingerprint().to_string();
    let text = String::from_utf8(handback::write(&hb)).unwrap();
    // The hot child's device name is asked on stdin after the roots (none here).
    let o = run_j1_in(Some(text), "Alice's phone\n", move |r| {
        r.template = None;
        r.preset = None;
        r.shapes = Some(shapes);
        r.seat_map = Some("B,D,hot".into());
        r.hot_child = Some("B:24".into());
        r.hot = Some("@2".into());
        r.first_hot_child = vec!["B".into()];
        r.hot_record = vec![format!("B/24/{index}={word1}")];
        r.hot_key = records;
        r.hot_parent_passphrase = Some("no".into());
        r.hot_parent_fp = Some(parent_fp);
    });
    assert_eq!(o.code, 0, "{:?}", o.fail);
    assert!(
        !o.err
            .iter()
            .chain(&o.out)
            .any(|l| l.contains("engrave this ms1 string")),
        "no `engrave this ms1 string` line in a record run with a hot child: {:?}",
        o.err
    );
}

// ---- W1 phase 2 (spec §4, §6, §7, §12.4; plan S1): I1, I3, I8, I9 ----------

use mr_codec::sitting::closing::{self, ClosingIn, ClosingOut};
use mr_codec::sitting::payload::{self, Payload, Plate};
use mr_codec::sitting::plan::{self, HotParent, Make};

const PLAN_FULL: &str = include_str!("../../mr-sitting/tests/fixtures/plan-full.txt");
const PLAN_C: &str = include_str!("../../mr-sitting/tests/fixtures/plan-c.txt");
const PLAN_C_MAIN: &str = include_str!("../../mr-sitting/tests/fixtures/plan-c-main.txt");
const PLAN_K: &str = include_str!("../../mr-sitting/tests/fixtures/plan-k.txt");
const PLAN_KB: &str = include_str!("../../mr-sitting/tests/fixtures/plan-kb.txt");
const PLAN_ROOT: &str = include_str!("../../mr-sitting/tests/fixtures/plan-root.txt");
const PLAN_ROOT_E: &str = include_str!("../../mr-sitting/tests/fixtures/plan-root-e.txt");
const PLAN_HOTQ: &str = include_str!("../../mr-sitting/tests/fixtures/plan-hotq.txt");
const PLAN_NONE2: &str = include_str!("../../mr-sitting/tests/fixtures/plan-none2.txt");

fn perr(text: &str) -> FileError {
    match plan::parse(text.as_bytes()) {
        Ok(_) => panic!("the plan parsed, but a FileError was expected:\n{text}"),
        Err(e) => e,
    }
}

/// `base` with the whole line `from` replaced by `to` (which may be several
/// lines, or empty to drop the line).
fn swap(base: &str, from: &str, to: &str) -> String {
    let want = format!("{from}\n");
    assert!(base.contains(&want), "no line {from:?} in\n{base}");
    let new = if to.is_empty() {
        String::new()
    } else {
        format!("{to}\n")
    };
    base.replacen(&want, &new, 1)
}

/// `FileError` is `line` with exactly `reason`.
fn is(e: &FileError, line: usize, reason: &str) {
    assert_eq!(e.line, line, "line of {e}");
    assert_eq!(e.to_string(), reason);
}

const HOT_PATHS_WHY: &str = "the hot-path lines are m/86h, m/84h, m/49h, m/44h (each /1h/0h), in that order, then the hot seat's path if hot-seat is given";

#[test]
fn ms_plan_example_parses() {
    let p = plan::parse(PLAN_FULL.as_bytes()).expect("plan-full parses");
    assert_eq!(p.network, "signet");
    assert_eq!(p.plan_id, "3f9a0c1e");
    assert_eq!(p.roots.len(), 1);
    assert_eq!(p.roots[0].letters, vec!['B', 'D']);
    assert_eq!(p.keys.len(), 4);
    assert_eq!(p.keys[3].letter, None);
    assert_eq!(p.keys[3].make, Make::Existing);
    assert_eq!(p.keys[0].make, Make::GrownRoot(1));
    assert_eq!(p.keys[0].seats.len(), 2);
    let hot = p.hot.as_ref().expect("a hot block");
    assert_eq!(
        hot.parent,
        HotParent::Letter {
            letter: 'B',
            words: 12,
            floor: None
        }
    );
    assert_eq!(hot.paths.len(), 4);
    assert!(hot.plate);
    assert_eq!(plan::write(&p), PLAN_FULL.as_bytes());
    for f in [
        PLAN_C,
        PLAN_C_MAIN,
        PLAN_K,
        PLAN_KB,
        PLAN_ROOT,
        PLAN_ROOT_E,
        PLAN_HOTQ,
        PLAN_NONE2,
    ] {
        let p = plan::parse(f.as_bytes()).expect("a fixture parses");
        assert_eq!(plan::write(&p), f.as_bytes());
    }
    // Leg 18: `key_a_line`.
    assert_eq!(p.key_a_line, None);
    let a = swap(PLAN_C, "key C", "key A");
    let pa = plan::parse(a.as_bytes()).expect("key A parses");
    let n = a.lines().position(|l| l == "key A").unwrap() + 1;
    assert_eq!(pa.key_a_line, Some(u32::try_from(n).unwrap()));
    assert_eq!(plan::write(&pa), a.as_bytes());
}

#[test]
fn ms_plan_text_rules() {
    let why = |what: &str| format!("not this file's text: {what}");
    let mut bad_utf8 = PLAN_C.as_bytes().to_vec();
    bad_utf8[PLAN_C.find("bob").unwrap()] = 0xff;
    let e = plan::parse(&bad_utf8).unwrap_err();
    is(&e, 6, &why("not UTF-8"));
    let bom = format!("\u{feff}{PLAN_C}");
    is(&perr(&bom), 1, &why("a byte-order mark"));
    is(
        &perr(&swap(PLAN_C, "person bob", "person\tbob")),
        6,
        &why("a tab"),
    );
    is(
        &perr(&swap(PLAN_C, "person bob", "person bob\r")),
        6,
        &why("a carriage return"),
    );
    is(
        &perr(&swap(PLAN_C, "person bob", "person bob ")),
        6,
        &why("a space at the end of the line"),
    );
    is(
        &perr(PLAN_C.strip_suffix('\n').unwrap()),
        9,
        &why("no line end at the end of the file"),
    );
    is(
        &perr(&PLAN_C.replacen("plan-id 0000000c\n\nkey", "plan-id 0000000c\n\n\nkey", 1)),
        5,
        &why("two empty lines in a row"),
    );
    is(
        &perr(&format!("{PLAN_C}\n")),
        10,
        &why("an empty line at the end"),
    );
}

#[test]
fn ms_plan_magic_and_version() {
    is(
        &perr(&swap(PLAN_C, "refugium-plan 1", "refugium-plans 1")),
        1,
        "it must start with refugium-plan 1",
    );
    is(
        &perr(&swap(PLAN_C, "refugium-plan 1", "refugium-plan 2")),
        1,
        "version 2 is newer than this release reads (1): use a newer release of mr and mr-sitting",
    );
}

#[test]
fn ms_plan_block_rules() {
    is(
        &perr(&swap(PLAN_C, "person bob", "nickname bob")),
        6,
        "unknown line",
    );
    is(
        &perr(&swap(PLAN_C, "person bob", "person bob\nperson bob")),
        7,
        "person is given twice in this block",
    );
    is(
        &perr(&swap(PLAN_C, "role cosigner", "")),
        5,
        "this block has no role line",
    );
    is(&perr(&swap(PLAN_C, "key C", "keys C")), 5, "unknown block");
    let late_root = format!("{PLAN_C}\nroot 1\nletters none\nperson alice\nrole creator\n");
    is(
        &perr(&late_root),
        11,
        "blocks are out of order: the header, then roots, then keys, then record seeds, then the phone wallet",
    );
    // A second `hot` block, and a key after the hot block, are out of order too.
    let two_hot = format!(
        "{PLAN_HOTQ}\n{}",
        &PLAN_HOTQ[PLAN_HOTQ.find("hot ?").unwrap()..]
    );
    is(
        &perr(&two_hot),
        21,
        "blocks are out of order: the header, then roots, then keys, then record seeds, then the phone wallet",
    );
}

#[test]
fn ms_plan_line_order() {
    let swapped = PLAN_C.replacen(
        "person bob\nrole cosigner\n",
        "role cosigner\nperson bob\n",
        1,
    );
    is(
        &perr(&swapped),
        7,
        "person must come before role in this block",
    );
    // A repeated `person` stays ST-FILE-05.
    is(
        &perr(&swap(PLAN_C, "role cosigner", "role cosigner\nperson bob")),
        8,
        "person is given twice in this block",
    );
}

#[test]
fn ms_plan_coin_mismatch() {
    is(
        &perr(&swap(
            PLAN_C,
            "seat @1 m/270028h/1h/1h",
            "seat @1 m/270028h/0h/1h",
        )),
        9,
        "path m/270028h/0h/1h has coin 0h, but network signet uses 1h",
    );
    // A main plan with coin 1.
    is(
        &perr(&swap(
            PLAN_C_MAIN,
            "seat @1 m/270028h/0h/1h",
            "seat @1 m/270028h/1h/1h",
        )),
        9,
        "path m/270028h/1h/1h has coin 1h, but network main uses 0h",
    );
    plan::parse(PLAN_C_MAIN.as_bytes()).expect("plan-c-main parses");
    // Leg 19: a wrong-coin hot-path is ST-PLAN-23, not -10.
    is(
        &perr(&swap(
            PLAN_FULL,
            "hot-path m/86h/1h/0h",
            "hot-path m/86h/0h/0h",
        )),
        40,
        HOT_PATHS_WHY,
    );
    // The value rule is raised at its line, before §4.3's checks (not -11).
    let r = swap(PLAN_ROOT, "letters B,D", "letters B,D,F");
    let r = swap(&r, "seat @2 m/270028h/1h/2h", "seat @2 m/270028h/0h/2h");
    is(
        &perr(&r),
        20,
        "path m/270028h/0h/2h has coin 0h, but network signet uses 1h",
    );
}

#[test]
fn ms_plan_mask_rules() {
    is(
        &perr(&swap(PLAN_ROOT, "letters B,D", "letters B,D,F")),
        6,
        "root 1 lists letter F, but no key grows from root 1 at F",
    );
    is(
        &perr(&swap(PLAN_ROOT, "letters B,D", "letters B")),
        19,
        "key D grows from root 1, whose letters do not list D",
    );
    is(
        &perr(&swap(PLAN_NONE2, "make grown root 2", "make grown root 1")),
        10,
        "root 2 (letters none) grows no key",
    );
    let bad_root = PLAN_ROOT.replacen(
        "role heir\nmake grown root 1",
        "role heir\nmake grown root 2",
        1,
    );
    is(
        &perr(&bad_root),
        19,
        "key D grows from root 2, which this plan does not have",
    );
    // -12 before -11.
    is(
        &perr(&swap(PLAN_ROOT, "letters B,D", "letters B,F")),
        19,
        "key D grows from root 1, whose letters do not list D",
    );
}

#[test]
fn ms_plan_two_keys_one_person() {
    let two = format!(
        "{PLAN_C}\nkey D\nperson bob\nrole cosigner\nmake draws\nseat @2 m/270028h/1h/2h\n"
    );
    let p = plan::parse(two.as_bytes()).expect("same person and role");
    assert_eq!(plan::write(&p), two.as_bytes());
    assert_eq!(p.seed_number(0), Some(1));
    assert_eq!(p.seed_number(1), Some(2));
    assert_eq!(p.seed_number(2), None);
    assert_eq!(plan::parse(PLAN_C.as_bytes()).unwrap().seed_number(0), None);
}

#[test]
fn ms_plan_hot_parent_not_certain() {
    let hot = PLAN_HOTQ
        .replace("dave", "alice")
        .replace("cosigner", "creator");
    let two = swap(
        &hot,
        "hot ?",
        "key ?\nperson alice\nrole creator\nmake existing\nseat @5 m/270028h/1h/5h\n\nhot ?",
    );
    is(
        &perr(&two),
        19,
        "hot-parent alice creator fits more than one brought key of this plan, so the phone wallet's parent is not certain",
    );
    for one in [
        two.replacen("key ?", "key B", 1)
            .replacen("make existing", "make draws", 1),
        two.replace(
            "key ?\nperson alice\nrole creator\nmake existing\nseat @5",
            "key B\nperson alice\nrole creator\nmake draws\nseat @5",
        ),
    ] {
        let p = plan::parse(one.as_bytes()).expect("only one brought parent");
        assert_eq!(p.seed_number(0), Some(1));
        assert_eq!(p.seed_number(1), Some(2));
    }
}

#[test]
fn ms_plan_unique_letters_seats_roles() {
    let with = |key: &str, person: &str, role: &str, seat: &str| {
        format!("{PLAN_C}\nkey {key}\nperson {person}\nrole {role}\nmake draws\nseat {seat}\n")
    };
    is(
        &perr(&with("C", "carol", "heir", "@2 m/270028h/1h/2h")),
        11,
        "letter C is given to two keys",
    );
    is(
        &perr(&with("D", "carol", "heir", "@1 m/270028h/1h/2h")),
        15,
        "seat @1 is given twice",
    );
    plan::parse(with("D", "bob", "cosigner", "@2 m/270028h/1h/2h").as_bytes())
        .expect("one cosigner may hold both keys");
    is(
        &perr(&with("C", "carol", "heir", "@1 m/270028h/1h/2h")),
        11,
        "letter C is given to two keys",
    );
    // The hot-seat shares the seat numbers.
    let hs = swap(
        PLAN_FULL,
        "hot-holder alice",
        "hot-holder alice\nhot-seat @0 m/270028h/1h/5h",
    );
    let hs = swap(
        &hs,
        "hot-path m/44h/1h/0h",
        "hot-path m/44h/1h/0h\nhot-path m/270028h/1h/5h",
    );
    is(&perr(&hs), 37, "seat @0 is given twice");
}

#[test]
fn ms_plan_existing_question_mark() {
    let why = "make existing needs key ?, and key ? needs make existing";
    is(&perr(&swap(PLAN_K, "make existing", "make draws")), 8, why);
    is(&perr(&swap(PLAN_K, "key ?", "key K")), 8, why);
}

#[test]
fn ms_plan_grown_seed_reserved() {
    is(
        &perr(&swap(PLAN_C, "make draws", "make grown seed B")),
        8,
        "make grown seed is not built yet (W-14 stage 5a)",
    );
}

#[test]
fn ms_plan_hot_holder_own_seed() {
    is(
        &perr(&swap(PLAN_FULL, "hot-holder alice", "hot-holder carol")),
        36,
        "the phone wallet's parent is alice's seed, not carol's: a phone wallet grows only from its holder's own seed",
    );
}

#[test]
fn ms_plan_hot_parent_missing() {
    is(
        &perr(&swap(PLAN_FULL, "hot B 12", "hot E 12")),
        35,
        "the phone wallet's parent, seed E, is not a key of this plan",
    );
    is(
        &perr(&swap(
            PLAN_HOTQ,
            "hot-parent dave cosigner",
            "hot-parent erin cosigner",
        )),
        13,
        "hot-parent erin cosigner names no brought key of this plan",
    );
}

/// `plan-hotq.txt` with dave's `role` line and its `hot-parent` line set to
/// `role`, so the row holds before and after the fixture's own role.
fn hotq_role(role: &str) -> String {
    let t = PLAN_HOTQ
        .replacen("role cosigner\n", &format!("role {role}\n"), 1)
        .replacen(
            "hot-parent dave cosigner\n",
            &format!("hot-parent dave {role}\n"),
            1,
        );
    assert!(t.contains(&format!("hot-parent dave {role}\n")));
    t
}

fn hot_parent_heir_why(person: &str) -> String {
    format!(
        "hot-parent {person} heir: the phone wallet's parent cannot be an heir, because mr create refuses such a card; give the parent the role cosigner or executor, on this line and on its key ? block's role line"
    )
}

#[test]
fn ms_plan_hot_parent_heir_refused() {
    let heir = hotq_role("heir");
    is(&perr(&heir), 13, &hot_parent_heir_why("dave"));
    is(
        &perr(&swap(&heir, "hot-parent dave heir", "hot-parent erin heir")),
        13,
        &hot_parent_heir_why("erin"),
    );
    is(
        &perr(&swap(&heir, "hot-path m/86h/1h/0h", "hot-path m/86h/1h/1h")),
        13,
        &hot_parent_heir_why("dave"),
    );
    let long = swap(
        &heir,
        "hot-parent dave heir",
        &format!("hot-parent {} heir", "a".repeat(65)),
    );
    let e = perr(&long);
    assert_eq!(e.line, 13);
    assert!(
        e.to_string().ends_with(
            ": hot-parent is a person's name and a role (creator, cosigner or executor)"
        ),
        "{e}"
    );
}

#[test]
fn ms_plan_hot_parent_other_roles_accepted() {
    for role in ["creator", "cosigner", "executor"] {
        let p = plan::parse(hotq_role(role).as_bytes()).unwrap_or_else(|e| panic!("{role}: {e}"));
        assert_eq!(
            p.hot.as_ref().unwrap().parent,
            HotParent::Brought {
                person: "dave".into(),
                role: role.into()
            }
        );
    }
}

#[test]
fn ms_plan_hot_letter_heir_refused() {
    let why = "hot D: key D has the role heir, and the phone wallet's parent cannot be an heir, because mr create refuses such a card; give key D the role cosigner or executor";
    let d = swap(PLAN_FULL, "hot B 12", "hot D 12");
    is(
        &perr(&swap(&d, "hot-holder alice", "hot-holder carol")),
        35,
        why,
    );
    is(&perr(&d), 35, why);
    let c = swap(
        &swap(PLAN_FULL, "hot B 12", "hot C 12"),
        "hot-holder alice",
        "hot-holder bob",
    );
    for role in ["creator", "cosigner", "executor"] {
        let r = swap(&c, "role cosigner", &format!("role {role}"));
        plan::parse(r.as_bytes()).unwrap_or_else(|e| panic!("hot C 12, key C {role}: {e}"));
    }
}

#[test]
fn ms_plan_hot_paths() {
    let two_swapped = PLAN_FULL.replacen(
        "hot-path m/86h/1h/0h\nhot-path m/84h/1h/0h\n",
        "hot-path m/84h/1h/0h\nhot-path m/86h/1h/0h\n",
        1,
    );
    is(&perr(&two_swapped), 40, HOT_PATHS_WHY);
    let seat = swap(
        PLAN_FULL,
        "hot-holder alice",
        "hot-holder alice\nhot-seat @5 m/270028h/1h/5h",
    );
    let five = |p: &str| format!("{seat}hot-path {p}\n");
    is(
        &perr(&five("m/270028h/1h/6h")),
        45,
        "the last hot-path must be hot-seat's path m/270028h/1h/5h",
    );
    is(
        &perr(&seat),
        35,
        "the last hot-path must be hot-seat's path m/270028h/1h/5h",
    );
    plan::parse(five("m/270028h/1h/5h").as_bytes()).expect("a fifth hot-path that is hot-seat's");
    let three = swap(PLAN_FULL, "hot-path m/44h/1h/0h", "");
    is(&perr(&three), 35, HOT_PATHS_WHY);
    is(
        &perr(&format!("{PLAN_FULL}hot-path m/44h/1h/0h\n")),
        44,
        HOT_PATHS_WHY,
    );
}

#[test]
fn ms_plan_hot_floor_15_refused() {
    is(
        &perr(&swap(PLAN_FULL, "hot-floor none", "hot-floor 15")),
        37,
        "hot-floor: hot-floor is none or 0 to 14",
    );
    let ok = swap(PLAN_FULL, "hot-floor none", "hot-floor 14");
    plan::parse(ok.as_bytes()).expect("hot-floor 14 parses");
}

#[test]
fn ms_plan_root_numbering() {
    let why = "root numbers run 1, 2, 3 and so on, in order";
    // Key D's `grown root 2` then names no root: -26, not -14.
    is(&perr(&swap(PLAN_NONE2, "root 2", "root 3")), 10, why);
    let skip = swap(PLAN_ROOT, "root 1", "root 2");
    is(&perr(&skip), 5, why);
}

#[test]
fn ms_plan_grown_letter_a() {
    is(
        &perr(&swap(PLAN_NONE2, "key B", "key A")),
        18,
        "key A cannot grow from a root: a root's children are B to P",
    );
}

#[test]
fn ms_plan_hot_question_grammar() {
    let p = plan::parse(PLAN_HOTQ.as_bytes()).expect("plan-hotq parses");
    assert_eq!(
        p.hot.as_ref().unwrap().parent,
        HotParent::Brought {
            person: "dave".into(),
            role: "cosigner".into()
        }
    );
    assert_eq!(plan::write(&p), PLAN_HOTQ.as_bytes());
    let e = perr(&swap(PLAN_HOTQ, "hot ?", "hot ? 12"));
    assert_eq!(e.line, 11);
    assert!(e.to_string().starts_with("hot: hot is "), "{e}");
    is(
        &perr(&swap(
            PLAN_HOTQ,
            "hot-parent dave cosigner",
            "hot-parent dave cosigner\nhot-floor-by-letter B=none",
        )),
        14,
        "unknown line",
    );
    is(
        &perr(&swap(PLAN_FULL, "hot-floor none", "")),
        35,
        "this block has no hot-floor line",
    );
    let e = perr(&swap(PLAN_FULL, "hot B 12", "hot B"));
    assert_eq!(e.line, 35);
    assert!(e.to_string().starts_with("hot: hot is "), "{e}");
    is(
        &perr(&swap(
            PLAN_HOTQ,
            "hot-parent dave cosigner",
            "hot-parent dave cosigner\nhot-floor none",
        )),
        14,
        "unknown line",
    );
    is(
        &perr(&swap(
            PLAN_FULL,
            "hot-holder alice",
            "hot-holder alice\nhot-parent alice creator",
        )),
        37,
        "unknown line",
    );
}

// ---- I3 -------------------------------------------------------------------

const ENTROPY_HEX: &str = "2348124feaa7270929eedf857da35e729bf1bd3790789276f24b92e86770f6b6";

fn entropy() -> Vec<u8> {
    (0..32)
        .map(|i| u8::from_str_radix(&ENTROPY_HEX[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn payload_of(plate: Plate, title: &str) -> Payload {
    Payload {
        network: "signet".into(),
        plate,
        title: title.into(),
        ms1: zeroize::Zeroizing::new(mr_codec::root::entropy_plate_string(&entropy()).unwrap()),
    }
}

#[test]
fn ms_payload_roundtrip() {
    let ms1 = mr_codec::root::entropy_plate_string(&entropy()).unwrap();
    assert!(!ms1.contains(' '), "the plate string is bare");
    for (plate, title, word) in [
        (Plate::Root(1), "ROOT 1: OFFLINE PC", "plate root 1"),
        (Plate::Key('C'), "SEED C: DEVICE", "plate key C"),
        (Plate::Hot, "HOT SEED B", "plate hot"),
    ] {
        let p = payload_of(plate, title);
        let bytes = payload::write(&p).expect("a fitting title writes");
        let want =
            format!("refugium-plates 1\nnetwork signet\n\n{word}\ntitle {title}\nms1 {ms1}\n");
        assert_eq!(bytes, want.as_bytes());
        let back = payload::parse(&bytes).expect("the file parses");
        assert_eq!(back, p);
        assert_eq!(payload::write(&back).unwrap(), bytes);
    }
    assert!(payload::write(&payload_of(Plate::Key('C'), "Seed C")).is_err());
    // A second `plate key C` block: ST-FILE-07 at its first line.
    let one =
        String::from_utf8(payload::write(&payload_of(Plate::Key('C'), "SEED C: DEVICE")).unwrap())
            .unwrap();
    let block = &one[one.find("plate key C").unwrap()..];
    let twice = format!("{one}\n{block}");
    let e = payload::parse(twice.as_bytes()).unwrap_err();
    is(&e, 8, "unknown block");
    // Leg 27: both refusals name line 5.
    for title in ["ROOT 1: OFFLINE COMPUTER ONLY", "Seed C"] {
        let reason = "title: title is at most 18 characters, with no lower-case letter";
        let e = payload::write(&payload_of(Plate::Key('C'), title)).unwrap_err();
        is(&e, 5, reason);
        let file =
            format!("refugium-plates 1\nnetwork signet\n\nplate key C\ntitle {title}\nms1 {ms1}\n");
        is(&payload::parse(file.as_bytes()).unwrap_err(), 5, reason);
    }
}

#[test]
fn ms_payload_titles_fit() {
    let mut titles: Vec<String> = (1..=9).map(|n| format!("ROOT {n}: OFFLINE PC")).collect();
    titles.push("ROOT: OFFLINE PC".to_owned());
    for l in 'A'..='P' {
        titles.push(format!("SEED {l}: DEVICE"));
        titles.push(format!("HOT SEED {l}"));
    }
    for t in &titles {
        assert!(t.len() <= 18, "{t}");
        assert!(!t.chars().any(char::is_lowercase), "{t}");
        let bytes = payload::write(&payload_of(Plate::Key('C'), t)).expect("fits");
        assert_eq!(payload::parse(&bytes).expect("reads").title, *t);
    }
    // 19 refused, never cut: root 10 has the numberless short form.
    let e = payload::write(&payload_of(Plate::Root(10), "ROOT 10: OFFLINE PC")).unwrap_err();
    is(
        &e,
        5,
        "title: title is at most 18 characters, with no lower-case letter",
    );
    // 18 fits.
    payload::write(&payload_of(Plate::Root(9), "ROOT 9: OFFLINE PC")).expect("18 fits");
}

// ---- I8, I9 ----------------------------------------------------------------

const I8_CARD: &str = "mr1pq2qzz3cjppatmxgqpqsgqpsfxh9q62f2p0nr6z9ddu2t08vknx6jst3uqj3t3dtvvke9h";

#[test]
fn ms_closing_files_roundtrip() {
    let i8 = format!(
        "refugium-closing-in 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {}\nhandback-sha256 {}\ncard {I8_CARD}\narg --seeds\narg SEEDS_YOU_HOLD\narg --network\n",
        "ab".repeat(32),
        "cd".repeat(32)
    );
    let c = closing::parse_i8(i8.as_bytes()).expect("I8 parses");
    assert_eq!(
        c,
        ClosingIn {
            network: "signet".into(),
            plan_id: "0000000c".into(),
            plan_sha256: "ab".repeat(32),
            handback_sha256: "cd".repeat(32),
            cards: vec![I8_CARD.into()],
            records: Vec::new(),
            args: vec![
                "--seeds".into(),
                "SEEDS_YOU_HOLD".into(),
                "--network".into()
            ],
        }
    );
    assert_eq!(closing::write_i8(&c), i8.as_bytes());
    for result in ["pass", "fail"] {
        let i9 = format!(
            "refugium-closing-out 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {}\nclosing-in-sha256 {}\nresult {result}\n",
            "ab".repeat(32),
            "ef".repeat(32)
        );
        let o = closing::parse_i9(i9.as_bytes()).expect("I9 parses");
        assert_eq!(
            o,
            ClosingOut {
                network: "signet".into(),
                plan_id: "0000000c".into(),
                plan_sha256: "ab".repeat(32),
                closing_in_sha256: "ef".repeat(32),
                pass: result == "pass",
            }
        );
        assert_eq!(closing::write_i9(&o), i9.as_bytes());
    }
    // A `result` other than pass or fail is ST-FILE-09.
    let bad = format!(
        "refugium-closing-out 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {}\nclosing-in-sha256 {}\nresult maybe\n",
        "ab".repeat(32),
        "ef".repeat(32)
    );
    let e = closing::parse_i9(bad.as_bytes()).unwrap_err();
    is(&e, 6, "result: result is pass or fail");
    // rw#144 s1 I-1: `closing-in-sha256` is required, 64 lowercase hex, before `result`.
    let short = format!(
        "refugium-closing-out 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {}\nclosing-in-sha256 abc\nresult pass\n",
        "ab".repeat(32)
    );
    let e = closing::parse_i9(short.as_bytes()).unwrap_err();
    is(
        &e,
        5,
        "closing-in-sha256: closing-in-sha256 is 64 lowercase hex digits",
    );
    let old = format!(
        "refugium-closing-out 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {}\nresult pass\n",
        "ab".repeat(32)
    );
    is(
        &closing::parse_i9(old.as_bytes()).unwrap_err(),
        1,
        "this block has no closing-in-sha256 line",
    );
    // An I8 with no `card` line is ST-FILE-06 at line 1.
    let none = format!(
        "refugium-closing-in 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {}\nhandback-sha256 {}\n",
        "ab".repeat(32),
        "cd".repeat(32)
    );
    is(
        &closing::parse_i8(none.as_bytes()).unwrap_err(),
        1,
        "this block has no card line",
    );
}

/// §T10.1: `handback-sha256`, two `card`, one `record`, three `arg` round-trip; no `card`
/// is ST-FILE-06; a `card` after a `record` is ST-FILE-10; `arg` lines are re-joined in order.
#[test]
fn ms_w1t_i8_grammar() {
    let record = format!("@1=[0badf00d/270028h/1h/1h]{B_XPUB}");
    let head = format!(
        "refugium-closing-in 1\nnetwork signet\nplan-id 0000000c\nplan-sha256 {}\nhandback-sha256 {}\n",
        "ab".repeat(32),
        "cd".repeat(32)
    );
    let good = format!(
        "{head}card {I8_CARD}\ncard {I8_CARD}\nrecord {record}\narg --seeds\narg SEEDS_YOU_HOLD\narg --network\n"
    );
    let c = closing::parse_i8(good.as_bytes()).expect("the full I8 parses");
    assert_eq!(c.handback_sha256, "cd".repeat(32));
    assert_eq!(c.cards, vec![I8_CARD.to_owned(), I8_CARD.to_owned()]);
    assert_eq!(c.records, vec![record.clone()]);
    assert_eq!(c.args, ["--seeds", "SEEDS_YOU_HOLD", "--network"]);
    assert_eq!(closing::write_i8(&c), good.as_bytes());
    // `arg` lines are optional, `record` lines too.
    let bare = format!("{head}card {I8_CARD}\n");
    let c = closing::parse_i8(bare.as_bytes()).expect("card only");
    assert!(c.args.is_empty() && c.records.is_empty());
    assert_eq!(closing::write_i8(&c), bare.as_bytes());
    // No `card`: ST-FILE-06 at line 1.
    is(
        &closing::parse_i8(head.as_bytes()).unwrap_err(),
        1,
        "this block has no card line",
    );
    // A `card` after a `record`: ST-FILE-10 at the card's line (8).
    let late = format!("{head}card {I8_CARD}\nrecord {record}\ncard {I8_CARD}\n");
    is(
        &closing::parse_i8(late.as_bytes()).unwrap_err(),
        8,
        "card must come before record in this block",
    );
}

// ---- §12.4, §3.2, §9.6 --------------------------------------------------------

#[test]
fn ms_verify_code_vector() {
    let sha = "ab".repeat(32);
    assert_eq!(
        mr_codec::sitting::verify_code(&sha, "key C", "deadbeef"),
        "D787-A81C"
    );
    assert_eq!(
        mr_codec::sitting::verify_code(&sha, "root 1", "0badf00d,12345678"),
        "8DA4-EB7F"
    );
}

#[test]
fn ms_exit_codes_pinned() {
    use mr_codec::app::exit_codes::{INVALID, NO, SUCCESS, USAGE};
    assert_eq!((SUCCESS, NO, INVALID, USAGE), (0, 1, 2, 64));
}

/// A §9.6 string as the test keeps it: runs broken by `|` (coins, dice) or
/// ` zzz ` (words), so the published-root scan of `fi2_scan.rs`, which reads
/// every test source, finds no phrase or input in this file; put back here.
fn unbroken(s: &str) -> String {
    s.replace('|', "").replace(" zzz", "")
}

fn bits_of_entropy(e: &[u8]) -> Vec<bool> {
    e.iter()
        .flat_map(|b| (0..8).rev().map(move |i| (b >> i) & 1 == 1))
        .collect()
}

/// 237 bits as 60 hex digits, right-aligned (a root's tail).
fn tail60(bits: &[bool]) -> String {
    assert_eq!(bits.len(), 237);
    let mut v = [0u8; 30];
    for (i, b) in bits.iter().enumerate() {
        if *b {
            let j = 3 + i;
            v[j / 8] |= 1 << (7 - j % 8);
        }
    }
    use std::fmt::Write as _;
    v.iter().fold(String::new(), |mut out, x| {
        let _ = write!(out, "{x:02x}");
        out
    })
}

fn word_bits(words: &str) -> Vec<bool> {
    let list = mr_codec::seeds::SeedLanguage::English.words();
    words
        .split_whitespace()
        .flat_map(|w| {
            let i = list.iter().position(|x| *x == w).expect("a list word");
            (0..11).rev().map(move |b| (i >> b) & 1 == 1)
        })
        .collect()
}

#[test]
fn ms_fixtures_not_published() {
    use mr_codec::bip85::PUBLISHED_TEST_TAILS;
    use sha2::{Digest, Sha256};
    let coins_c = unbroken(
        "TTHHTHTTHTTTTTTHTTHTTHTTHHHHHHHTHTHTHTHTTHHHTTHTTH|HHTTTTHTTHTTHTHTTHHHHTHHHTHHTHHHHHHTTTTHTHTHHHHHTH|HTHTTTHHTHTHHHHTTHHHTTHTHTTHHTHHHHHHTTTHHTHHHHTHTT|HHTHHHHTTHTTTTTHHHHTTTHTTHTTHTTHHHTHHTHHHHTTHTTHTT|HTHHHTTHTTHTHHHTHTTTTHHTTHHHTHHHTTTTHHHHTHHTHTHHTH|HT",
    );
    let dice_hand = unbroken(
        "14213112132144433333241324113213324343424431222442|33142243241332344412344214243211243132132423441321|34321343312324241144233423",
    );
    let pills_words = unbroken(
        "dog zzz negative zzz stem zzz include zzz loyal zzz police zzz swim zzz lyrics zzz unfair zzz stuff zzz topple zzz sample zzz teach zzz tattoo zzz audit zzz mystery zzz resource zzz napkin zzz chair zzz major zzz reveal zzz suspect",
    );
    let words_c = unbroken(
        "cash zzz dog zzz negative zzz stem zzz include zzz loyal zzz police zzz swim zzz lyrics zzz unfair zzz stuff zzz topple zzz sample zzz teach zzz tattoo zzz audit zzz mystery zzz resource zzz napkin zzz chair zzz major zzz reveal zzz suspect zzz swear",
    );
    let root_coins = unbroken(
        "HTTHTHTTHHTHTTTHTTHTHTTTHHTHTTHHTTHTHHHHTTHTTTHHTT|HHHHTHTHTHTTHTHTTHTTTTHTTTHHHHTTHHTHHTTHTTTTHHTTTT|HTHTTHTTHHHHTHHHHHTTTTHTHTTTHHHHTHTTHTHHTTTHHTHHHT|TTTHTHHHTHHHTTTHTHTTHHHTTHHTHHTTHTTHTTHHTHTTHHHTHT|HTHTHTTHHTTHTHHTTHTHTHTHHTHTTHTTHHTHT",
    );
    let root_words = unbroken(
        "anxiety zzz above zzz pledge zzz enforce zzz play zzz vendor zzz pact zzz engage zzz ball zzz curve zzz blue zzz need zzz weapon zzz monster zzz flee zzz thumb zzz reward zzz defy zzz mystery zzz exchange zzz farm zzz grab zzz sponsor zzz drastic",
    );
    let brought_k = unbroken(
        "point zzz day zzz chuckle zzz bottom zzz maze zzz lady zzz security zzz inside zzz proud zzz arm zzz immense zzz original zzz twist zzz fiber zzz bundle zzz sting zzz balance zzz nation zzz mix zzz pluck zzz able zzz goose zzz siren zzz scrap",
    );
    let brought_b = unbroken(
        "behind zzz salute zzz dice zzz decorate zzz hard zzz keen zzz clown zzz slam zzz anxiety zzz crouch zzz clarify zzz library zzz vacuum zzz few zzz announce zzz text zzz digital zzz churn zzz strike zzz engage zzz knife zzz enroll zzz orchard zzz spend",
    );
    let mut tails: Vec<String> = Vec::new();
    // Coins: the first 237 flips as a root's input.
    for c in [&coins_c, &root_coins] {
        let bits: Vec<bool> = c.chars().take(237).map(|x| x == 'H').collect();
        tails.push(tail60(&bits));
    }
    // Dice: the hashed-dice tail of the raw rolls.
    let h = Sha256::digest(dice_hand.as_bytes());
    tails.push(tail60(&bits_of_entropy(&h)[..237]));
    // Pills: 22 words as a root's input.
    tails.push(tail60(&word_bits(&pills_words)[..237]));
    // 24-word phrases: bits 19..256.
    for w in [&words_c, &root_words, &brought_k, &brought_b] {
        tails.push(tail60(&word_bits(w)[19..256]));
    }
    // The entropy hex.
    tails.push(tail60(&bits_of_entropy(&entropy())[19..256]));
    for p in PUBLISHED_TEST_TAILS {
        for t in &tails {
            assert_ne!(p.tail, t, "{} publishes a fixture tail", p.name);
        }
        if let Some((_, input)) = p.input {
            let squeezed: String = input.split_whitespace().collect();
            for s in [&coins_c, &dice_hand, &root_coins] {
                assert_ne!(&squeezed, s, "{} publishes a fixture input", p.name);
            }
            for s in [&pills_words, &words_c, &root_words, &brought_k, &brought_b] {
                assert_ne!(
                    input.split_whitespace().collect::<Vec<_>>(),
                    s.split_whitespace().collect::<Vec<_>>(),
                    "{} publishes a fixture input",
                    p.name
                );
            }
        }
    }
}

// ---- W1T S1: the `hot` line's letter and the `practice` line (§T11.1, §T11.2) ----

/// J1 with a `hot` block (24 words, index 7) whose line reads `hot_line`.
fn j1_with_hot_line(hot_line: &str) -> String {
    let mut hb = handback::parse(J1.as_bytes()).expect("J1");
    hb.hot = Some(handback::Hot {
        letter: 'B',
        words: 24,
        index: 7,
        word1: "C".into(),
        parent_passphrase: false,
        seat: Some(1),
        keys: vec![format!("[fef1645d/270028h/1h/1h]{D_XPUB}")],
        verified: Some(true),
    });
    let text = String::from_utf8(handback::write(&hb)).unwrap();
    let old = text
        .lines()
        .find(|l| l.starts_with("hot "))
        .expect("a hot line")
        .to_owned();
    text.replacen(&format!("{old}\n"), &format!("{hot_line}\n"), 1)
}

#[test]
fn ms_w1t_hot_line_bad_letter() {
    // Both are ST-FILE-09 with §T11.1's rule: a word, and a capital letter past P.
    for bad in [
        "hot B 12 3 orbit",
        "hot B 12 3 Q",
        "hot B 12 3 b",
        "hot B 12 3 CD",
    ] {
        let text = j1_with_hot_line(bad);
        let e = err(text.as_bytes());
        assert_eq!(e.line, line_of(&text, bad), "{bad}");
        assert_eq!(
            e.to_string(),
            "hot: the hot child's letter is one capital letter A to P",
            "{bad}"
        );
    }
    // A bad parent letter, length or index, or a missing field: ST-FILE-09 with the `hot` line's
    // rule (§T11.1, build STOP-B1).
    for bad in [
        "hot b 12 3 C",
        "hot B 18 3 C",
        "hot B 12 03 C",
        "hot B 12 3",
    ] {
        let text = j1_with_hot_line(bad);
        let e = err(text.as_bytes());
        assert_eq!(e.line, line_of(&text, bad), "{bad}");
        assert_eq!(
            e.to_string(),
            "hot: hot is a letter A to P, 12 or 24, an index (0 to 2147483647, no leading zero) and the child's letter A to P",
            "{bad}"
        );
    }
    // The letter itself parses and is written back as it was read.
    for ok in ["A", "C", "P"] {
        let text = j1_with_hot_line(&format!("hot B 12 3 {ok}"));
        let h = handback::parse(text.as_bytes()).expect("a letter parses");
        assert_eq!(h.hot.as_ref().map(|x| x.word1.as_str()), Some(ok));
        assert_eq!(handback::write(&h), text.as_bytes());
    }
}

#[test]
fn ms_w1t_practice_line() {
    let at = J1.find("networked ").expect("networked line");
    let eol = at + J1[at..].find('\n').unwrap() + 1;
    let with = |v: &str| format!("{}practice {v}\n{}", &J1[..eol], &J1[eol..]);
    // `practice yes` parses, is read as set, and is written back at the same place.
    let text = with("yes");
    let h = handback::parse(text.as_bytes()).expect("practice yes parses");
    assert!(h.practice);
    assert_eq!(handback::write(&h), text.as_bytes());
    // The line left out: not a practice hand-back, and the bytes are today's.
    let plain = handback::parse(J1.as_bytes()).expect("J1");
    assert!(!plain.practice);
    assert_eq!(handback::write(&plain), J1.as_bytes());
    // Any other value is ST-FILE-09.
    let bad = with("no");
    let e = err(bad.as_bytes());
    assert_eq!(e.line, line_of(&bad, "practice no"));
    assert_eq!(
        e.to_string(),
        "practice: practice is yes, or the line is left out"
    );
    // The line belongs to the header: after the first block it is an unknown line there.
    let late = format!("{J1}\npractice yes\n");
    assert!(handback::parse(late.as_bytes()).is_err());
}

// ---- ms_w1t_verify_card_passphrase (W1T §T19.4, plan S5) ----

/// Root 1's child `letter` on signet with `pass` as its passphrase.
fn child_with(letter: char, pass: &str) -> mr_codec::seeds::Seed {
    let entropy = mr_codec::root::read_root(1, ROOT1).unwrap();
    let master = mr_codec::root::root_master(&entropy, "").unwrap();
    let child = mr_codec::bip85::grown(
        &master,
        mr_codec::root::coin(mr_codec::Network::Signet),
        letter as u8 - b'A',
    )
    .unwrap();
    mr_codec::seeds::Seed::from_entropy(
        mr_codec::seeds::SeedLanguage::English,
        &mr_codec::root::words_entropy(&child.words).unwrap(),
        pass,
    )
    .unwrap()
}

/// `--keys` value `@seat=[fp/path]xpub` of `seed` at seat `seat`.
fn record_of(seed: &mr_codec::seeds::Seed, seat: u8) -> String {
    let path = format!("m/270028'/1'/{seat}'");
    let xpub = seed
        .xpub_at(&path.parse().unwrap(), mr_codec::Network::Signet)
        .unwrap();
    format!(
        "@{seat}=[{}/{}]{xpub}",
        seed.master_fingerprint(),
        &path[2..]
    )
}

#[test]
fn ms_w1t_verify_card_passphrase() {
    use mr_codec::api::{self, KeyRequest, ScriptedIo, VerifyRequest};
    let (code, card, runs) = on_stack(|| {
        let one = child_with('B', "");
        let two = child_with('D', "x");
        let mut r = j1_request();
        r.keys.keys = vec![record_of(&one, 0), record_of(&two, 1)];
        let o = api::create(r, mr_codec::Network::Signet, &mut ScriptedIo::new(""));
        let code = o.code();
        let card = o.result.ok().and_then(|(_, v)| v).map(|m| m.strings);
        let Some(card) = card else {
            return (code, Vec::new(), Vec::new());
        };
        let words = |s: &mr_codec::seeds::Seed| s.words_text().to_string();
        let both = vec![words(&one), words(&child_with('D', ""))];
        let run = |seeds: Vec<String>, keys: Vec<String>, pass: &[&str]| {
            let mut a = VerifyRequest::default();
            a.card = card.clone();
            a.seeds.seeds = seeds;
            a.keys = KeyRequest {
                keys,
                ..Default::default()
            };
            a.passphrase = strs(pass)
                .into_iter()
                .map(zeroize::Zeroizing::new)
                .collect();
            let o = api::verify(a, mr_codec::Network::Signet, &mut ScriptedIo::new(""));
            let last = o.stdout().lines().last().unwrap_or_default().to_owned();
            let msg = o.result.as_ref().err().map(|f| f.message.clone());
            (o.code(), last, msg)
        };
        let runs = vec![
            run(both.clone(), vec![], &["2=x"]),
            run(vec![words(&one)], vec![record_of(&two, 1)], &[]),
            run(both, vec![], &["3=x"]),
            run(vec![], vec![], &["1=x"]),
        ];
        (code, card, runs)
    });
    assert_eq!(code, 0, "create");
    assert!(!card.is_empty());
    // (1) both seeds, seed 2's passphrase.
    assert_eq!(runs[0].0, 0, "{:?}", runs[0]);
    assert_eq!(runs[0].1, "verify: passed", "{:?}", runs[0]);
    // (2) draft 1's request: seed 2's records only fill the seat.
    assert_eq!(runs[1].0, 0, "{:?}", runs[1]);
    assert!(
        runs[1]
            .1
            .starts_with("verify: passed, but seat @1 is only filled"),
        "{:?}",
        runs[1]
    );
    // (3) a position past the seeds.
    assert_eq!(runs[2].0, 2, "{:?}", runs[2]);
    assert_eq!(
        runs[2].2.as_deref(),
        Some("`--passphrase 3`: there is no seed 3 (2 given)"),
        "{:?}",
        runs[2]
    );
    // (4) a passphrase with no seeds.
    assert_eq!(runs[3].0, 64, "{:?}", runs[3]);
    assert_eq!(
        runs[3].2.as_deref(),
        Some("`--passphrase`: no --seeds given; a passphrase belongs to a seed given with --seeds"),
        "{:?}",
        runs[3]
    );
}

// ---- W1T item 20a: I1's `record-seed` blocks (§T19.7, plan S7) ----

const PLAN_C_REC: &str = include_str!("../../mr-sitting/tests/fixtures/plan-c-rec.txt");

#[test]
fn ms_w1t_plan_record_seed_parse() {
    let p = plan::parse(PLAN_C_REC.as_bytes()).expect("plan-c-rec parses");
    assert_eq!(p.records.len(), 1);
    let r = &p.records[0];
    assert_eq!(r.person, "extra0");
    assert_eq!(r.role, "creator");
    assert_eq!(r.seats.len(), 1);
    assert_eq!(r.seats[0].seat, 0);
    assert_eq!(r.seats[0].path, "m/270028h/1h/0h");
    assert_eq!(plan::write(&p), PLAN_C_REC.as_bytes());
}

#[test]
fn ms_w1t_plan_record_seed_seat_twice() {
    is(
        &perr(&swap(
            PLAN_C_REC,
            "seat @0 m/270028h/1h/0h",
            "seat @1 m/270028h/1h/1h",
        )),
        13,
        "seat @1 is given twice",
    );
}

#[test]
fn ms_w1t_plan_record_seed_coin() {
    is(
        &perr(&swap(
            PLAN_C_REC,
            "seat @0 m/270028h/1h/0h",
            "seat @0 m/270028h/0h/0h",
        )),
        13,
        "path m/270028h/0h/0h has coin 0h, but network signet uses 1h",
    );
}

#[test]
fn ms_w1t_plan_record_seed_order() {
    // Lines 1-4 the header and its empty line, 5-9 `key C`, 10 empty, 11-13 the record block.
    let l: Vec<&str> = PLAN_C_REC.lines().collect();
    assert_eq!((l[4], l[10]), ("key C", "record-seed extra0"));
    let moved = format!(
        "{}\n{}\n\n{}\n",
        l[..4].join("\n"),
        l[10..13].join("\n"),
        l[4..9].join("\n")
    );
    is(
        &perr(&moved),
        9,
        "blocks are out of order: the header, then roots, then keys, then record seeds, then the phone wallet",
    );
}

#[test]
fn ms_w1t_plan_record_seed_person_role() {
    let t = swap(PLAN_C_REC, "record-seed extra0", "record-seed bob");
    let t = swap(&t, "role creator", "role cosigner");
    is(
        &perr(&t),
        11,
        "bob has two keys for role cosigner: one key per person and role",
    );
}

// ---- W1T item 19a: the sealed plates file (§T19.6, plan S9) ----

use mr_codec::sitting::sealed;

const PW6: &str = "huge eye agree please holiday cotton";
const PW12: &str = "huge eye agree please holiday cotton destroy all problem feel unaware coffee";
/// B(`plates`), §T12.3.
const B_PLATES: &str = "6eaa24145336cc618f0833ab6a9bb1969d4453f560113f795d7444618f703012";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn sha(b: &[u8]) -> String {
    use bitcoin::hashes::{Hash, sha256};
    use std::fmt::Write;
    sha256::Hash::hash(b)
        .to_byte_array()
        .iter()
        .fold(String::new(), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
}

#[test]
fn ms_w1t_plates_words() {
    let bits = unhex(B_PLATES);
    let w6 = sealed::words_from_bits(&bits, 6);
    assert_eq!(w6.as_str(), PW6);
    assert_eq!(sealed::check_positions(&w6), (1, 5));
    let w12 = sealed::words_from_bits(&bits, 12);
    assert_eq!(w12.as_str(), PW12);
    assert_eq!(sealed::check_positions(&w12), (4, 11));
    assert_eq!(
        sealed::words_from_bits(&[0; 17], 12).as_str(),
        ["abandon"; 12].join(" ")
    );
    for n in [5usize, 13] {
        let b = bits.clone();
        assert!(
            std::panic::catch_unwind(move || sealed::words_from_bits(&b, n)).is_err(),
            "n = {n} was accepted"
        );
    }
}

// ---- S3 G1: `sitting::blob`, MNEMBLOB v2 (design/SPEC_sitting_kit_day.md K4.2-K4.4, K13) ----
//
// The literals are `me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf` section 14.9
// (lines 2584-2611: the inputs, the salts and ivs, the lengths, the sha256 of each blob and
// the 52 header bytes), pasted as data.

mod blob_rows {
    use super::{sha, unhex};
    use mr_codec::root::entropy_plate_string;
    use mr_codec::sitting::blob::{self, BlobError, REGION_LEN, SealPlate, TitlesError};
    use mr_codec::sitting::sealed::plates_key;
    use zeroize::Zeroizing;

    const BEEF6: &str = "beef beef beef beef beef beef";
    const ZOO12: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo";
    /// V2-A's 52 header bytes (S1b 14.9).
    const V2A_HEADER: &str = "4d4e454d424c4f4202010106000927c0feedfeedfeedfeedfeedfeedfeedfeedfacefacefacefacefaceface00000000000000f2";

    #[test]
    fn line_display_matches_plate_spec() {
        assert_eq!(
            TitlesError::Line(2).to_string(),
            "titles block line 2 is not one of the 59 plate titles"
        );
    }

    #[test]
    fn section_bounds_before_length_and_kdf() {
        for offset in [44, 48] {
            for size in [8190_u32, 8191, 8192] {
                let mut header = unhex(V2A_HEADER);
                header[offset..offset + 4].copy_from_slice(&size.to_be_bytes());
                let error = blob::open(&header, BEEF6).unwrap_err();
                if size <= 8191 {
                    assert!(matches!(error, BlobError::Truncated));
                }
                assert_eq!(
                    matches!(error, BlobError::SectionSize),
                    size > 8191,
                    "offset {offset}, size {size}, got {error}"
                );
            }
        }
    }

    fn hexs(b: &[u8]) -> String {
        use std::fmt::Write;
        b.iter().fold(String::new(), |mut s, x| {
            let _ = write!(s, "{x:02x}");
            s
        })
    }
    fn rep(unit: [u8; 2], n: usize) -> Vec<u8> {
        (0..n).flat_map(|_| unit).collect()
    }
    fn salt(unit: [u8; 2]) -> [u8; 16] {
        rep(unit, 8).try_into().unwrap()
    }
    fn iv(unit: [u8; 2]) -> [u8; 12] {
        rep(unit, 6).try_into().unwrap()
    }
    /// The ms1 string of 32 bytes of `b` (or 16 when `n` is 16).
    fn ms1(b: u8, n: usize) -> Zeroizing<String> {
        Zeroizing::new(entropy_plate_string(&vec![b; n]).expect("encodes"))
    }
    fn plate(title: &str, m: Zeroizing<String>) -> SealPlate {
        SealPlate {
            title: title.into(),
            ms1: m,
        }
    }
    fn v2a_plates() -> Vec<SealPlate> {
        vec![
            plate("SEED A", ms1(0x00, 16)),
            plate("KEEP; DO NOT LOAD", ms1(0xff, 32)),
        ]
    }
    fn v2a_blob() -> Vec<u8> {
        let s = salt([0xfe, 0xed]);
        let key = plates_key(BEEF6, &s, 600_000);
        blob::seal(&v2a_plates(), &key, &s, &iv([0xfa, 0xce]), 6).expect("V2-A seals")
    }
    /// V2-A's header with a zero body of the right length: what a header refusal reads.
    fn v2a_shape() -> Vec<u8> {
        let mut b = unhex(V2A_HEADER);
        b.extend(std::iter::repeat_n(0u8, 242 + 16));
        assert_eq!(b.len(), 310);
        b
    }

    #[test]
    fn ms_kit_blob_vectors() {
        // V2-A: records A16, P; titles SEED A, KEEP; DO NOT LOAD; salt feed x8, iv face x6.
        let s = salt([0xfe, 0xed]);
        let key = plates_key(BEEF6, &s, 600_000);
        assert_eq!(
            hexs(&*key),
            "1fd820f0f39f26c95fb3f37da90a0d7229211fdab999b398ec993a6bba2e8293"
        );
        let a = blob::seal(&v2a_plates(), &key, &s, &iv([0xfa, 0xce]), 6).unwrap();
        assert_eq!(a.len(), 310);
        assert_eq!(
            sha(&a),
            "0e0dc8706b48d1522aaca3a90af983954e6d287284035977181029f94cbac8b2"
        );
        assert_eq!(a[..52], unhex(V2A_HEADER)[..]);
        let o = blob::open(&a, BEEF6).unwrap();
        assert_eq!(o.pw_form, 6);
        assert_eq!(
            *o.secret,
            vec![ms1(0x00, 16).to_string(), ms1(0xff, 32).to_string()]
        );
        assert_eq!(
            o.titles,
            Some(vec!["SEED A".to_string(), "KEEP; DO NOT LOAD".to_string()])
        );
        // V2-B: records A..G (0x00, 0x11 .. 0x66); titles SEED A .. SEED F, HOT SEED G;
        // password zoo x12, salt deaf x8, iv fade x6, pw_form 12.
        let titles = [
            "SEED A",
            "SEED B",
            "SEED C",
            "SEED D",
            "SEED E",
            "SEED F",
            "HOT SEED G",
        ];
        let plates: Vec<SealPlate> = titles
            .iter()
            .enumerate()
            .map(|(i, t)| plate(t, ms1(0x11 * i as u8, 32)))
            .collect();
        let s = salt([0xde, 0xaf]);
        let key = plates_key(ZOO12, &s, 600_000);
        assert_eq!(
            hexs(&*key),
            "f3ff490ac8de9211170403cbfa23f0f3e65f2c941b135afcd1acda721e301243"
        );
        let b = blob::seal(&plates, &key, &s, &iv([0xfa, 0xde]), 12).unwrap();
        assert_eq!(b.len(), 831);
        assert_eq!(
            sha(&b),
            "9b060a4492ce7df8c22db42b9e5c62e66564b0222825b118d47a61399fe6f4ca"
        );
        let o = blob::open(&b, ZOO12).unwrap();
        assert_eq!(o.pw_form, 12);
        assert_eq!(o.secret.len(), 7);
        assert_eq!(
            o.titles.unwrap(),
            titles.iter().map(|t| t.to_string()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn ms_kit_blob_refuses_what_open_refuses() {
        // N-letter: record B (0x11 x32), titled SEED C. N-hot-letter: G (0x66 x32), HOT SEED F.
        let s = salt([0x0b, 0xad]);
        let key = plates_key(BEEF6, &s, 600_000);
        let ivv = iv([0x0c, 0x02]);
        let e = blob::seal(&[plate("SEED C", ms1(0x11, 32))], &key, &s, &ivv, 6).unwrap_err();
        assert_eq!(
            e,
            BlobError::Titles(TitlesError::Letter {
                index: 0,
                title: "SEED C".into(),
                letter: 'B'
            })
        );
        assert_eq!(
            e.to_string(),
            "secret record 0 (records count from 0) is titled SEED C but its seed letter is B"
        );
        let e = blob::seal(&[plate("HOT SEED F", ms1(0x66, 32))], &key, &s, &ivv, 6).unwrap_err();
        assert_eq!(
            e,
            BlobError::Titles(TitlesError::Letter {
                index: 0,
                title: "HOT SEED F".into(),
                letter: 'G'
            })
        );
        assert_eq!(
            e.to_string(),
            "secret record 0 (records count from 0) is titled HOT SEED F but its seed letter is G"
        );
        // plan leg 1: V2-A's inputs with pw_form 5, then 13.
        let sa = salt([0xfe, 0xed]);
        let ka = plates_key(BEEF6, &sa, 600_000);
        let ia = iv([0xfa, 0xce]);
        for (form, text) in [
            (5u8, "password form byte must be 0 or 6 to 12, got 5"),
            (13u8, "password form byte must be 0 or 6 to 12, got 13"),
        ] {
            let e = blob::seal(&v2a_plates(), &ka, &sa, &ia, form).unwrap_err();
            assert_eq!(e, BlobError::PwForm(form));
            assert_eq!(e.to_string(), text);
        }
        // plan leg 2: 14 plates each titled HOT SEED A holding V2-A's first ms1.
        let many: Vec<SealPlate> = (0..14)
            .map(|_| plate("HOT SEED A", ms1(0x00, 16)))
            .collect();
        let e = blob::seal(&many, &ka, &sa, &ia, 6).unwrap_err();
        assert_eq!(
            e,
            BlobError::Budget {
                records: 14,
                block_len: 256
            }
        );
        assert_eq!(
            e.to_string(),
            "14 seed records with a 256-byte titles block do not fit one payload (at most 23 and 253)"
        );
    }

    #[test]
    fn ms_kit_blob_open_refusals() {
        let timed = |bytes: &[u8], words: &str| {
            let t = std::time::Instant::now();
            let e = blob::open(bytes, words).unwrap_err();
            assert!(
                t.elapsed() < std::time::Duration::from_millis(200),
                "{e}: a refusal before the KDF takes under 200 ms"
            );
            e
        };
        let shape = v2a_shape();
        let mut b = shape.clone();
        b[8] = 3;
        assert_eq!(timed(&b, BEEF6).to_string(), "unsupported format version 3");
        let mut b = shape.clone();
        b[11] = 5;
        assert_eq!(
            timed(&b, BEEF6).to_string(),
            "password form byte must be 0 or 6 to 12, got 5"
        );
        let mut b = shape.clone();
        b[12..16].copy_from_slice(&[0x00, 0x09, 0x27, 0xbf]);
        assert_eq!(
            timed(&b, BEEF6).to_string(),
            "iteration count 599999 out of range [600000, 2000000] for a 6 to 12 word password"
        );
        assert_eq!(
            timed(&shape, "beef beef beef beef beef").to_string(),
            "the password has 5 words; this payload's password has 6"
        );
        assert_eq!(
            timed(&shape, "beef beef beef beef beef beff").to_string(),
            "password word 6 is not on the BIP-39 English list"
        );
        // plan leg 1: V2-A with offset 8 = 1.
        let mut b = shape.clone();
        b[8] = 1;
        let e = timed(&b, BEEF6);
        assert_eq!(e, BlobError::Version(1));
        assert_eq!(e.to_string(), "unsupported format version 1");
        // A real V2-A and a word on the list that is not its password: the tag refuses.
        let a = v2a_blob();
        let e = blob::open(&a, "beef beef beef beef beef bacon").unwrap_err();
        assert_eq!(
            e.to_string(),
            "wrong password, or this payload has been altered"
        );
    }

    #[test]
    fn ms_kit_split() {
        let t1 = [
            "SEED A: DEVICE",
            "SEED H: DEVICE",
            "SEED I: DEVICE",
            "SEED P: DEVICE",
        ];
        assert_eq!(blob::split(&t1), vec![0..4]);
        let mut t2: Vec<String> = ('A'..='P').map(|c| format!("SEED {c}: DEVICE")).collect();
        t2.push("ROOT 1: OFFLINE PC".into());
        t2.push("HOT SEED A".into());
        let t2: Vec<&str> = t2.iter().map(String::as_str).collect();
        assert_eq!(blob::split(&t2), vec![0..11, 11..18]);
        assert_eq!(blob::titles_block_len(&t2[..11]), 249);
        let t3 = ["ROOT 1: OFFLINE PC"; 10];
        assert_eq!(blob::split(&t3), vec![0..9, 9..10]);
    }

    /// E-SIT-83: the short plate titles (`ROOT <n>: OFFLINE PC`, `ROOT: OFFLINE PC`,
    /// `SEED <L>: DEVICE`) write as a payload title and seal as a blob title; the full page
    /// titles do not; a stick written with the old titles reads back as before.
    #[test]
    fn moh_p_titles_payload_and_blob_short_forms() {
        use mr_codec::sitting::payload::{self, Plate};
        let key = plates_key(BEEF6, &salt([0xfe, 0xed]), 600_000);
        let seal = |titles: &[&str], recs: Vec<Zeroizing<String>>| {
            let plates: Vec<SealPlate> =
                titles.iter().zip(recs).map(|(t, m)| plate(t, m)).collect();
            blob::seal(&plates, &key, &salt([0xfe, 0xed]), &iv([0xfa, 0xce]), 6)
        };
        // The short forms seal and read back; seed C's entropy 0x20 is the letter C.
        for (title, rec) in [
            ("ROOT 1: OFFLINE PC", ms1(0xff, 32)),
            ("ROOT 9: OFFLINE PC", ms1(0xff, 32)),
            ("ROOT: OFFLINE PC", ms1(0xff, 32)),
            ("SEED C: DEVICE", ms1(0x20, 32)),
        ] {
            let b = seal(&[title], vec![rec]).unwrap_or_else(|e| panic!("{title}: {e}"));
            let o = blob::open(&b, BEEF6).expect("opens");
            assert_eq!(o.titles, Some(vec![title.to_string()]));
        }
        // The old titles still seal.
        seal(&["KEEP; DO NOT LOAD"], vec![ms1(0xff, 32)]).expect("old root title");
        seal(&["SEED C"], vec![ms1(0x20, 32)]).expect("old seed title");
        // The letter of `SEED <L>: DEVICE` is checked against its seed.
        let e = seal(&["SEED B: DEVICE"], vec![ms1(0x20, 32)]).unwrap_err();
        assert!(
            matches!(
                e,
                BlobError::Titles(TitlesError::Letter { letter: 'C', .. })
            ),
            "{e:?}"
        );
        // The full page titles and the 19-character number 10 form are no blob title.
        for t in [
            "ROOT 1: OFFLINE COMPUTER ONLY",
            "SEED C: SIGNING DEVICE ONLY",
            "ROOT 10: OFFLINE PC",
            "ROOT 0: OFFLINE PC",
            "ROOT 1: OFFLINE pc",
            "SEED C: DEVICE ",
        ] {
            let e = seal(&[t], vec![ms1(0x20, 32)]).unwrap_err();
            assert_eq!(e, BlobError::Titles(TitlesError::Line(2)), "{t}");
        }
        // The payload title: the short forms write and read back; the full ones are ST-FILE-09.
        for (plate, t) in [
            (Plate::Root(1), "ROOT 1: OFFLINE PC"),
            (Plate::Root(12), "ROOT: OFFLINE PC"),
            (Plate::Key('C'), "SEED C: DEVICE"),
        ] {
            let bytes = payload::write(&super::payload_of(plate, t)).expect("a short title writes");
            assert_eq!(payload::parse(&bytes).expect("reads").title, t);
        }
        for t in [
            "ROOT 1: OFFLINE COMPUTER ONLY",
            "SEED C: SIGNING DEVICE ONLY",
            "ROOT 10: OFFLINE PC",
        ] {
            let e = payload::write(&super::payload_of(Plate::Root(1), t)).unwrap_err();
            super::is(
                &e,
                5,
                "title: title is at most 18 characters, with no lower-case letter",
            );
        }
        // titles_block_len and split take the short forms by their length.
        assert_eq!(blob::titles_block_len(&["ROOT 1: OFFLINE PC"]), 18 + 7 + 18);
        assert_eq!(blob::titles_block_len(&["SEED C: DEVICE"]), 18 + 7 + 14);
    }

    #[test]
    fn ms_kit_region_image() {
        let shape = v2a_shape();
        let img = blob::region_image(&shape);
        assert_eq!(img.len(), REGION_LEN);
        assert_eq!(img[..310], shape[..]);
        assert!(img[310..].iter().all(|b| *b == 0xff));
        // V2-A's own blob, made by `seal`.
        let a = v2a_blob();
        let img = blob::region_image(&a);
        assert_eq!(img.len(), 65_536);
        assert_eq!(img[..310], a[..]);
        assert!(img[310..].iter().all(|b| *b == 0xff));
    }
}

// ---- S3 G2: `sealed::pack_public` and `open_public` (K4.4, K9.1) ----

/// S1's unsealed vectors S-A, S-G, S-I and S-J (these four of the file's
/// eight), copied from
/// `me:crates/me-cli/testdata/sysw_vectors.json` at mnemonic-engrave commit
/// 53b86c9c6ef91e5690160a6977cae3fc564a31ed (the commit that last changed
/// that file; mnemonic-engrave master was 3e0c0c3eda2412ca0f335ec97b9f3babcca812d3 when
/// they were copied), unchanged.
/// Check with `python3 scripts/check-public-pack-vectors.py PATH_TO_SYSW_VECTORS_JSON`.
const SYSW_VECTORS: &str = include_str!("fixtures/sysw_vectors.json");

#[test]
fn ms_kit_public_pack_vectors() {
    let v: serde_json::Value = serde_json::from_str(SYSW_VECTORS).unwrap();
    let all = v.as_array().unwrap();
    let names: Vec<&str> = all.iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["S-A", "S-G", "S-I", "S-J"]);
    for x in all {
        let name = x["name"].as_str().unwrap();
        let records: Vec<&str> = x["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect();
        let blob = unhex(x["blob"].as_str().unwrap());
        assert_eq!(sealed::pack_public(&records).unwrap(), blob, "{name}: pack");
        let got = sealed::open_public(&blob).unwrap();
        assert_eq!(got, records, "{name}: open");
        let digest = x["digest"].as_str().unwrap();
        let grouped = digest
            .as_bytes()
            .chunks(4)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            sealed::format_hash(&sealed::public_data_hash(&records, false)),
            grouped,
            "{name}: digest"
        );
        // plan leg 1: the blob padded with 0xFF to 65,536 bytes reads the same.
        let mut padded = blob.clone();
        padded.resize(65_536, 0xff);
        assert_eq!(
            sealed::open_public(&padded).unwrap(),
            records,
            "{name}: padded"
        );
    }
}
