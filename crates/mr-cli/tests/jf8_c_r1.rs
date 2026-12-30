//! Whole-diff review JF8-C r1 fold (errata E58 "Part C: review r1 fold",
//! `design/agent-reports/whole-diff-mr-JF8-C-r1.md`): the "seat map
//! unverified" line followed as printed (I-1, M-1) and the seat-check
//! placeholders' refusal (M-3). Each test is one TRACE row.
//!
//! Every seed is a public test seed (`m11_common`, `m13a_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m13a_common;

use std::process::Output;

use m11_common::*;
use m13a_common as c13;
use mr_codec::Network;

/// stdout and stderr, CRLF-normalised.
fn text(o: &Output) -> String {
    all(o).replace("\r\n", "\n")
}

/// The lines of kit `name`'s block in a `create` print, its head included.
fn kit_block(o: &Output, name: &str) -> Vec<String> {
    let t = out(o).replace("\r\n", "\n");
    let head = format!("kit {name} (");
    let mut v = Vec::new();
    let mut inside = false;
    for l in t.lines() {
        if l.starts_with(&head) {
            inside = true;
        } else if inside && !l.starts_with(' ') {
            break;
        }
        if inside {
            v.push(l.to_owned());
        }
    }
    assert!(!v.is_empty(), "no kit {name}: {t}");
    v
}

/// The `--seat-check` values (`ID:@i=sc:…`) kit `name`'s notes print.
pub fn kit_values(o: &Output, name: &str) -> Vec<String> {
    let mut v = Vec::new();
    for l in kit_block(o, name) {
        let mut rest = l.as_str();
        while let Some(at) = rest.find("`--seat-check ") {
            let tail = &rest[at + "`--seat-check ".len()..];
            let end = tail.find('`').expect("closing");
            v.push(tail[..end].to_owned());
            rest = &tail[end..];
        }
    }
    v
}

/// The "seat i: letter L typed, not checked against a seed" line of seat
/// `i`.
pub fn typed_line(o: &Output, i: u8) -> String {
    let head = format!("seat {i}: letter ");
    out(o)
        .lines()
        .find(|l| l.starts_with(&head) && l.contains("typed, not checked against a seed"))
        .unwrap_or_else(|| panic!("no typed line for seat {i}: {}", text(o)))
        .to_owned()
}

/// What a kit gives the printed command's placeholders.
pub struct KitIn<'a> {
    pub seed: String,
    pub plates: Vec<String>,
    pub records: Vec<String>,
    pub values: Vec<String>,
    pub card: &'a [String],
}

/// Runs seat `i`'s "seat map unverified" command exactly as printed, each
/// placeholder replaced by what the kit gives (nothing where it gives
/// nothing; THEIR_SEED the kit's seeds and THEIR_DEVICE_RECORD the device
/// records of the seats they fill, as a kit holding one seed gives one),
/// every other word as printed.
pub fn follow_typed_line(o: &Output, i: u8, k: &KitIn) -> Output {
    let l = crate::seeds_stdin::old_form(&typed_line(o, i));
    let at = l.find("must run `").expect("command") + "must run `".len();
    let cmd = &l[at..at + l[at..].find('`').expect("closing")];
    let words: Vec<&str> = cmd.split_whitespace().collect();
    assert_eq!(&words[..2], &["mr", "verify"], "{l}");
    let mut argv: Vec<String> = vec!["verify".into()];
    for w in &words[2..] {
        match w.trim_matches('"') {
            "MR1_CARD" => argv.extend(k.card.iter().cloned()),
            "THEIR_SEED" => argv.push(k.seed.clone()),
            "THEIR_KIT_PLATES" | "THEIR_KIT_MK1_PLATES" => argv.extend(k.plates.iter().cloned()),
            "THEIR_DEVICE_RECORD" => {
                assert!(!k.records.is_empty(), "no device record: {l}");
                argv.extend(k.records.iter().cloned());
            }
            "THEIR_KIT_SEAT_CHECKS" => {
                for v in &k.values {
                    argv.extend(["--seat-check".to_owned(), v.clone()]);
                }
            }
            other => {
                assert!(!mr_codec::guard::printed_placeholder(other), "{other}: {l}");
                argv.push(other.to_owned());
            }
        }
    }
    mr(&argv)
}

#[test]
fn jf8_c_r1_i1_a_creator_holding_every_seed_follows_the_seat_map_line_to_exit_0() {
    // Review r1 I-1, Scenario A: a 2-of-3 with fingerprints whose one kit
    // holds every seed. The kit holds no mk1 plate and no value, so the
    // printed command, followed literally, gives `--keys` nothing: it must
    // then print no `--keys` (a bare `--keys` is a usage error, exit 2).
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,B,C"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    assert!(kit_values(&o, "alice").is_empty());
    let seeds = seeds_arg(&[&c.owners[0], &c.owners[1], &c.owners[2]]);
    for i in 0..3u8 {
        let k = KitIn {
            seed: seeds.clone(),
            plates: Vec::new(),
            records: Vec::new(),
            values: Vec::new(),
            card: &card,
        };
        let v = follow_typed_line(&o, i, &k);
        assert_ne!(v.status.code(), Some(2), "{}", text(&v));
        code(&v, 0);
        has(&v, "verify: passed");
        assert!(!typed_line(&o, i).contains("--keys"));
    }
}

#[test]
fn jf8_c_r1_i1_a_hot_card_kit_holding_both_seeds_follows_the_seat_map_line_to_exit_0() {
    // Review r1 I-1 Scenario B and M-1: an owner-heir card without
    // fingerprints, its hot seat @0 filled by seed A's child, alice holding
    // seeds A and B. Her kit holds no mk1 plate and gives no value (the hot
    // seat is hers through its parent), so the line names her device record
    // (§5c: the record "only where the holder's kit notes give no value"),
    // and followed literally the run is no usage error.
    let c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560", "--no-fingerprints"])
        .roles(&["alice=creator:A,B"])
        .hot_seat(0)
        .seeds_of(&[0])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
            "--seat-map",
            "C,B",
            "--accept-typed-letter",
            "@1",
        ]);
    let o = c.run_in("Alice's phone\n");
    code(&o, 0);
    let card = c13::card_strings(&o);
    assert!(kit_values(&o, "alice").is_empty());
    let seeds = seeds_arg(&[&c.owners[0], &c.owners[1]]);
    // Her device records: the hot child's (child 24/0 of seed A) at seat
    // @0's path, and seed B's at seat @1's.
    let child = c.owners[0]
        .seed()
        .expect("seed")
        .bip85_child(mr_codec::header::ChildLength::Words24, 0)
        .expect("child");
    let k = KitIn {
        seed: seeds,
        plates: Vec::new(),
        records: vec![c13::record_of(&child, &c.path(0), c.network), c.record(1)],
        values: Vec::new(),
        card: &card,
    };
    let v = follow_typed_line(&o, 1, &k);
    assert_ne!(v.status.code(), Some(2), "{}", text(&v));
    code(&v, 0);
    let l = typed_line(&o, 1);
    assert!(l.contains("\"THEIR_DEVICE_RECORD\""), "{l}");
}

#[test]
fn jf8_c_r1_i1_a_kit_with_plates_keeps_keys() {
    // The safe default keeps `--keys` where the kit holds plates: bob's kit
    // (seed B) holds the plates of seats @0 and @2, and the command followed
    // with them and his kit notes' values passes.
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,C", "bob=cosigner:B"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let l = typed_line(&o, 1);
    assert!(
        l.contains("--keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`"),
        "{l}"
    );
    let k = KitIn {
        seed: ms1_of(&c.owners[1]),
        plates: vec![fx_plate(&card, &c, 0), fx_plate(&card, &c, 2)],
        records: Vec::new(),
        values: kit_values(&o, "bob"),
        card: &card,
    };
    let v = follow_typed_line(&o, 1, &k);
    code(&v, 0);
    assert_eq!(
        out(&v).trim_end().lines().last(),
        Some("verify: passed"),
        "{}",
        text(&v)
    );
}

#[test]
fn jf8_c_r1_m3_a_pasted_seat_check_placeholder_names_the_seat_check_arguments() {
    // Review r1 M-3: THEIR_KIT_SEAT_CHECKS pasted unchanged in the `--keys`
    // position, where the recovery lines print it, is named with its own
    // remedy, the `--seat-check` arguments each with its flag, not "the mk1
    // plates or records". Followed literally at bob's kit, the run passes.
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,C", "bob=cosigner:B"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let (p0, p2) = (fx_plate(&card, &c, 0), fx_plate(&card, &c, 2));
    let seed = ms1_of(&c.owners[1]);
    for ph in ["THEIR_KIT_SEAT_CHECKS", "EXECUTOR_KIT_SEAT_CHECKS"] {
        let v = mr(&args(
            "verify",
            &card,
            &[
                "--network",
                "testnet",
                "--seeds",
                &seed,
                "--keys",
                &p0,
                &p2,
                ph,
            ],
        ));
        code(&v, 2);
        has(
            &v,
            "this value is a placeholder from `mr`'s printed text: in its place put the `--seat-check` arguments the kit notes or bag sheet give, each with its flag, or nothing when they give none",
        );
        lacks(&v, "put the mk1 plates");
    }
    // In its place, bob's kit notes' values, each with its flag.
    let values = kit_values(&o, "bob");
    assert_eq!(values.len(), 2, "{values:?}");
    let mut a: Vec<&str> = vec!["--network", "testnet", "--seeds", &seed, "--keys", &p0, &p2];
    for v in &values {
        a.extend(["--seat-check", v.as_str()]);
    }
    let v = mr(&args("verify", &card, &a));
    code(&v, 0);
    assert_eq!(
        out(&v).trim_end().lines().last(),
        Some("verify: passed"),
        "{}",
        text(&v)
    );
}

/// The mk1 plate of `c`'s typed `@j` owner at its path, with its
/// fingerprint.
pub fn fx_plate(_card: &[String], c: &c13::Cr, j: u32) -> String {
    let seed = c.owners[j as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = c.path(j).parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(Vec::new(), Some(seed.master_fingerprint()), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn jf8_c_r1_i1_one_line_for_two_kits_says_when_to_leave_keys_out() {
    // Review r1 I-1, the shared form: seed A is in alice's kit, which holds
    // every seed and so no plate, and in bob's, which holds the plates of
    // seats @1 and @2. The one line for seat @0 prints `--keys` and says to
    // leave it out where the kit holds no plate and no value; followed so at
    // each kit, the run passes.
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,B,C", "bob=cosigner:A"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let l = typed_line(&o, 0);
    assert!(
        l.contains("--keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), leaving `--keys` out when their kit holds no plate and no value, at their kit before the first deposit"),
        "{l}"
    );
    // bob: his plates and values after `--keys`.
    let k = KitIn {
        seed: ms1_of(&c.owners[0]),
        plates: vec![fx_plate(&card, &c, 1), fx_plate(&card, &c, 2)],
        records: Vec::new(),
        values: kit_values(&o, "bob"),
        card: &card,
    };
    code(&follow_typed_line(&o, 0, &k), 0);
    // alice: no plate and no value, so `--keys` left out.
    let l = crate::seeds_stdin::old_form(&typed_line(&o, 0));
    let at = l.find("must run `").expect("command") + "must run `".len();
    let cmd = &l[at..at + l[at..].find('`').expect("closing")];
    let seeds = seeds_arg(&[&c.owners[0], &c.owners[1], &c.owners[2]]);
    let mut argv: Vec<String> = vec!["verify".into()];
    for w in cmd.split_whitespace().skip(2) {
        match w.trim_matches('"') {
            "MR1_CARD" => argv.extend(card.iter().cloned()),
            "THEIR_SEED" => argv.push(seeds.clone()),
            "--keys" | "THEIR_KIT_PLATES" | "THEIR_KIT_SEAT_CHECKS" => {}
            other => argv.push(other.to_owned()),
        }
    }
    let v = mr(&argv);
    code(&v, 0);
    has(&v, "verify: passed");
}
