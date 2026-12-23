//! JF8 "run what you print" backfill (errata E58 "JF8 run-what-you-print
//! backfill"; `design/agent-reports/jf8-run-what-you-print.md`). Every advice
//! line JF8 Parts A to D added or changed is run here when no earlier row ran
//! it: the printed command is executed (real `mk`, `md` where the line is such
//! a command) or the lead is followed to the card it makes, and the outcome is
//! asserted: a set id and digest, `mr verify` passing or refusing as intended,
//! or the next step the refusal names. A text pin is not a row of this file.
//! Each test is one TRACE row; the function name is the row's name.
//!
//! Every seed is a public test seed; no test prints a seed word.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;

use std::process::Output;

use m11_common::*;
use m13a_common as c13;

/// The owner-heir template.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// An owner and a 2-of-2 heir path typed out of order: typed `@1` is stored
/// seat 0.
const OH2_TYPED: &str = "wsh(or_d(pk(@1),and_v(v:multi(2,@0,@2),after(1260000))))";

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

/// Kit `name`'s lines, trimmed.
fn kit_lines(o: &Output, name: &str) -> Vec<String> {
    kit_block(o, name)
        .iter()
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The backtick-quoted spans of `t`, in order.
fn spans(t: &str) -> Vec<String> {
    t.split('`').skip(1).step_by(2).map(str::to_owned).collect()
}

/// The minted card's set id and digest, as printed.
fn id_digest(o: &Output) -> (String, String) {
    (
        c13::line_starting(o, "set id: ")
            .trim_start_matches("set id: ")
            .to_owned(),
        c13::line_starting(o, "card digest: ")
            .trim_start_matches("card digest: ")
            .to_owned(),
    )
}

/// The stub `mr decode` prints for `card`: the advice's STUB.
fn decode_stub(card: &[String]) -> String {
    let o = mr(&args("decode", card, &["--network", "testnet"]));
    code(&o, 0);
    let l = c13::line_starting(&o, "(0, 0) stub: ");
    l["(0, 0) stub: ".len().."(0, 0) stub: ".len() + 8].to_owned()
}

/// `mr verify` of `card` on testnet with `rest`.
fn verify(card: &[String], rest: &[&str]) -> Output {
    let mut v = vec!["--network", "testnet"];
    v.extend_from_slice(rest);
    mr(&args("verify", card, &v))
}

// ---- Part B (3): the re-mint sheet's records, followed ---------------------------

#[test]
fn jf8_rp_b3_the_sheets_records_with_the_xpub_filled_in_remint_the_card() {
    // Spec §7 kit notes (spec PR 63 (3)): the sealed heir's sheet prints the
    // records its kit's own seats give in `--keys`, "each XPUB the xpub on
    // this kit's seat-key line for that seat". Followed on a template typed
    // out of order: each printed record, its XPUB filled in from the seat-key
    // line of its path, bound as printed, replaces the creator's key of that
    // seat in the re-mint, which mints the card again (the same set id and
    // digest) and passes `mr verify --digest` with the sheet's digest.
    let c = c13::Cr::new(OH2_TYPED)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:B", "carol=heir:A,C"]);
    let o = c.run();
    code(&o, 0);
    let (id, digest) = id_digest(&o);
    let card = c13::card_strings(&o);
    let lines = kit_lines(&o, "carol");
    let sheet = lines
        .iter()
        .find(|l| l.starts_with("sheet in the bag: to re-mint this card"))
        .expect("the sheet");
    // The records as printed: `"@j=[fp/path]XPUB"`, in backticks.
    let printed: Vec<String> = spans(sheet)
        .into_iter()
        .filter(|s| s.starts_with("\"@"))
        .map(|s| s.trim_matches('"').to_owned())
        .collect();
    assert_eq!(printed.len(), 2, "{sheet}");
    // The seat-key lines give each XPUB by path.
    let xpub_of = |path: &str| -> String {
        let l = lines
            .iter()
            .find(|l| l.starts_with("seat key: ") && l.contains(&format!("origin path {path},")))
            .unwrap_or_else(|| panic!("no seat-key line for {path}: {lines:#?}"));
        let at = l.find(", xpub ").expect("xpub") + ", xpub ".len();
        l[at..].split(',').next().expect("xpub").to_owned()
    };
    let mut remint = c.args();
    let keys_at = remint.iter().position(|a| a == "--keys").expect("--keys");
    for p in &printed {
        let (bind, rec) = p.split_once('=').expect("binding");
        let j: u32 = bind.trim_start_matches('@').parse().expect("typed number");
        let path = rec
            .trim_start_matches('[')
            .split_once('/')
            .expect("fp/path")
            .1
            .split(']')
            .next()
            .expect("path");
        let filled = rec.replace("XPUB", &xpub_of(&format!("m/{path}")));
        // The binding is the typed number of the seat the path belongs to.
        assert_eq!(c.record(j), filled, "{p}");
        remint[keys_at + 1 + j as usize] = format!("{bind}={filled}");
    }
    let again = mr(&remint);
    code(&again, 0);
    assert_eq!(id_digest(&again), (id.clone(), digest.clone()));
    assert_eq!(c13::card_strings(&again), card);
    let v = verify(&c13::card_strings(&again), &["--digest", &digest]);
    code(&v, 0);
    has(&v, "card digest: matches");
}

// ---- Part B (4)(a): the bag step's route, run under mk -------------------------------

/// The `mk encode` command a bag step prints for the seats the creator's
/// seeds fill, placeholders and all.
fn route_command(bag: &str) -> String {
    spans(bag)
        .into_iter()
        .find(|s| s.starts_with("mk encode --xpub XPUB"))
        .unwrap_or_else(|| panic!("no route command: {bag}"))
}

/// `cmd` with its XPUB, FP and PATH filled in from the record
/// `[fingerprint/path]xpub` a seed's signer exports at the seat's path, as
/// the line says; STUB is left for [`jf8_b_advice::follow`].
fn fill_route(cmd: &str, record: &str) -> String {
    let (head, xpub) = record.split_once(']').expect("record");
    let (fp, path) = head
        .trim_start_matches('[')
        .split_once('/')
        .expect("fp/path");
    cmd.split(' ')
        .map(|w| match w {
            "XPUB" => xpub.to_owned(),
            "FP" => fp.to_owned(),
            "\"PATH\"" => format!("\"{path}\""),
            other => other.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The 2-of-3 of alice (creator, A), bob (co-signer, B) and carol (heir, C,
/// sealed): `fp` with the cards' fingerprints, else `--no-fingerprints`.
fn kits(fp: bool) -> c13::Cr {
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"]);
    if fp {
        c
    } else {
        c.with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ])
    }
}

#[test]
fn jf8_rp_b4a_bag_step_route_run_under_mk_mints_the_kit_plate_in_both_forms() {
    // Spec §5c bag step (spec PR 63 (4)(a)): "the mk1 plates of the seats
    // your seeds fill minted again from your seeds at an offline sitting
    // with `mk encode --xpub XPUB --origin-fingerprint FP --origin-path
    // "PATH" --policy-id-stub STUB`, XPUB, FP and PATH from the
    // `[fingerprint/path]xpub` record each seed's signer exports at its
    // seat's path, STUB the (0, 0) stub `mr decode` prints". Followed: the
    // record of seed A at seat @0's path fills the line, STUB comes from `mr
    // decode`, real `mk` runs it (the strings agree with mk-codec's), and
    // the plate is the one the kit's own `kit mk1 plate for seat @0` line
    // mints, so `mr verify` seats it. On a `--no-fingerprints` card the
    // `--privacy-preserving` form (XPUB and PATH only) does the same.
    for fp in [true, false] {
        let c = kits(fp);
        let o = c.run();
        code(&o, 0);
        let card = c13::card_strings(&o);
        let stub = decode_stub(&card);
        let bag = kit_lines(&o, "alice")
            .into_iter()
            .find(|l| l.starts_with("heir carol's bag:"))
            .expect("bag step");
        let route = route_command(&bag);
        assert_eq!(route.contains("--origin-fingerprint FP"), fp, "{route}");
        assert_eq!(route.contains("--privacy-preserving"), !fp, "{route}");
        let plates: Vec<String> = (0..3u32)
            .map(|j| crate::jf8_b_advice::follow(&fill_route(&route, &c.record(j)), &stub))
            .collect();
        // The kit's own line for seat @0 mints the same plate.
        let line = c13::lines(&o)
            .into_iter()
            .find(|l| l.starts_with("kit mk1 plate for seat @0"))
            .expect("kit line");
        let kit_cmd = spans(&line).remove(0);
        assert_eq!(crate::jf8_b_advice::follow(&kit_cmd, ""), plates[0], "{fp}");
        let seed = ms1_of(&c.owners[0]);
        let mut a = vec!["--seeds", seed.as_str(), "--keys"];
        a.extend(plates.iter().map(String::as_str));
        let v = verify(&card, &a);
        code(&v, 0);
        if fp {
            has(&v, "seat @0: confirmed by seed 1");
        }
    }
}

// ---- Part B (4)(b): `create`'s "has no key", followed --------------------------------

/// A record `[fingerprint/path]xpub` of `seed` at `path`.
fn record_at(seed: &mr_codec::seeds::Seed, path: &str) -> String {
    c13::record_of(seed, path, mr_codec::Network::Testnet)
}

#[test]
fn jf8_rp_b4b_create_missing_key_line_followed_with_record_and_with_plate_mints_the_card() {
    // Spec §7 `create` (spec PR 63 (4)(b)): "@1 has no key: give it as `--keys
    // @1=KEY`, KEY its mk1 plate or the `[fingerprint/path]xpub` record its
    // signer exports at PATH". Followed twice with the PATH the line prints:
    // the record of seat 1's seed at that path, and the mk1 plate minted
    // from that record on the card's stub; each mints the card that carries
    // every key (the same set id and digest).
    let mut c = c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"]);
    let full = c.run();
    code(&full, 0);
    let (id, digest) = id_digest(&full);
    let card = c13::card_strings(&full);
    c.no_key.push(1);
    let o = c.run();
    code(&o, 2);
    let t = text(&o);
    let at = t.find("its signer exports at ").expect("the line") + "its signer exports at ".len();
    let path = t[at..].split(';').next().expect("path").to_owned();
    let seed = c.owners[1].seed().expect("seed");
    // The record form: the binding joins the `--keys` list.
    let mut b = c.args();
    let k = b.iter().position(|x| x == "--keys").expect("--keys");
    b.insert(k + 1, format!("@1={}", record_at(&seed, &path)));
    let o = mr(&b);
    code(&o, 0);
    assert_eq!(id_digest(&o), (id.clone(), digest.clone()));
    // The plate form: mint the plate at that path, on the card's stub.
    let stub = decode_stub(&card);
    let cmd = format!(
        "mk encode --xpub {} --origin-fingerprint {} --origin-path \"{path}\" --policy-id-stub STUB",
        record_at(&seed, &path).split_once(']').expect("record").1,
        seed.master_fingerprint()
    );
    let plate = crate::jf8_b_advice::follow(&cmd, &stub);
    let mut b = c.args();
    b.insert(k + 1, format!("@1={plate}"));
    let o = mr(&b);
    code(&o, 0);
    assert_eq!(id_digest(&o), (id, digest));
}

// ---- Part B (9)(a): the rerun line, run ------------------------------------------------

/// The `--network` arguments the rerun line of `o` prints: every
/// backtick-quoted `--network X` of the one line "these plates are for …;
/// rerun with …".
fn rerun_networks(o: &Output) -> Vec<String> {
    let t = text(o);
    let line = t
        .lines()
        .find(|l| l.contains("these plates are for ") && l.contains("; rerun with "))
        .unwrap_or_else(|| panic!("no rerun line: {t}"));
    spans(line)
        .into_iter()
        .filter_map(|s| s.strip_prefix("--network ").map(str::to_owned))
        .collect()
}

#[test]
fn jf8_rp_b9a_the_rerun_line_run_as_printed_seats_the_plates_on_every_network_it_names() {
    // Spec §7 `--network` (spec PR 63 (9)(a)): a run whose plates are at the
    // other coin type's paths prints "these plates are for a test network;
    // rerun with `--network signet`, `--network testnet` or `--network
    // regtest`" once (the seats' notes beside it drop the tail). Followed:
    // each network the line names, given in place of the run's own, ends
    // `verify: passed` and `export` finds the seat (exit 0, plate 1 at seat
    // @0), in both directions (testnet plates on a mainnet run, mainnet
    // plates on a testnet run).
    for main_plates in [false, true] {
        let net = if main_plates {
            mr_codec::Network::Main
        } else {
            mr_codec::Network::Testnet
        };
        let fx = Fx::new(OH).network(net);
        let seeds = m12_common::seeds(&fx, &[1]);
        // The run's own network is the other one.
        let wrong = if main_plates { "testnet" } else { "main" };
        let run = |verb: &str, network: &str| -> Output {
            let mut a = args(
                verb,
                &fx.strings(),
                &[
                    "--network",
                    network,
                    "--seeds",
                    &seeds,
                    "--keys",
                    &fx.plate(0),
                ],
            );
            if verb != "verify" {
                a.extend(tip_args());
            }
            mr(&a)
        };
        for verb in ["verify", "export"] {
            let slip = run(verb, wrong);
            let named = rerun_networks(&slip);
            assert!(!named.is_empty(), "{}", text(&slip));
            if main_plates {
                assert_eq!(named, ["main"], "{}", text(&slip));
            } else {
                assert_eq!(named, ["signet", "testnet", "regtest"], "{}", text(&slip));
            }
            for n in &named {
                let o = run(verb, n);
                code(&o, 0);
                if verb == "verify" {
                    has(&o, "verify: passed");
                } else {
                    has(&o, "plate 1");
                    lacks(&o, "rerun with");
                }
            }
        }
    }
}

// ---- running a printed `mr` command through the shell -----------------------------------

/// Runs the printed command `cmd` (`mr …`, quotes and a `> file` redirect as
/// printed) through `sh -c` in `dir`, with `mr` the binary under test and each
/// `(placeholder, value)` of `fill` replaced first.
///
/// A printed `--seeds -` (errata E92) names its placeholder after the
/// command: the value of the fill whose placeholder names a seed is typed at
/// `mr`'s seeds prompt, on stdin.
fn run_printed(cmd: &str, fill: &[(&str, &str)], dir: &std::path::Path) -> Output {
    let seeds = fill
        .iter()
        .find(|(ph, _)| ph.contains("SEED") && !ph.contains("SEAT"))
        .map(|(_, v)| (*v).to_owned());
    let typed = match seeds {
        Some(v) if cmd.contains(" --seeds -") => format!("{v}\n\n"),
        _ => String::new(),
    };
    run_printed_stdin(cmd, fill, dir, &typed)
}

/// [`run_printed`] with `stdin` as the run's standard input.
fn run_printed_stdin(
    cmd: &str,
    fill: &[(&str, &str)],
    dir: &std::path::Path,
    stdin: &str,
) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut c = cmd.to_owned();
    for (ph, v) in fill {
        c = c.replace(ph, v);
    }
    let rest = c
        .strip_prefix("mr ")
        .unwrap_or_else(|| panic!("not an mr command: {cmd}"));
    let mut child = std::process::Command::new("sh")
        .args(["-c", &format!("\"$MR_BIN\" {rest}")])
        .env("MR_BIN", env!("CARGO_BIN_EXE_mr"))
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run sh");
    {
        let mut i = child.stdin.take().expect("stdin");
        let _ = i.write_all(stdin.as_bytes());
    }
    let mut o = child.wait_with_output().expect("wait for sh");
    // The seeds prompt is not part of what these rows read.
    let e = String::from_utf8_lossy(&o.stderr).replacen(crate::seeds_stdin::PROMPT_LINE, "", 1);
    o.stderr = e.into_bytes();
    o
}

/// A directory of this test's own under the target's scratch area.
fn scratch_dir(name: &str) -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&d).expect("scratch dir");
    d
}

// ---- Part B (9)(b), Part D R8-3: the member recipe, run -------------------------------------

#[test]
fn jf8_rp_b9b_member_recipe_steps_run_as_printed_with_the_given_seeds_filled_in() {
    // Spec §7 `member --for-spend` (spec PR 63 (9)(b), journeys r8 R8-3): the
    // recipe's step (1) `mr member … --as descriptor … --seeds
    // "GIVEN_SEED_1,GIVEN_SEED_2" --seat-check ID:@i=… > import.json` and
    // step (4) `mr member … --as policy …` are run as printed, each GIVEN_SEED_n
    // filled in with the n-th seed this run was given. Step (1) writes the
    // JSON of the member's two descriptors; step (4) prints the policy; both
    // exit 0, so the seat the run tied by its `--seat-check` is tied again
    // (a recipe that dropped the value would be refused at the plate's seat).
    let fx = Fx::new(OH);
    let id = card_set_id(&fx.strings());
    let value = format!("{id}:{}", fx.seat_check(1));
    let dir = scratch_dir("jf8_rp_b9b");
    for seats in [vec![0usize], vec![0, 1]] {
        let seeds = m12_common::seeds(&fx, &seats);
        let mut a = vec![
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--height",
            "1000000",
            "--time",
            "1900000000",
            "--seeds",
            &seeds,
        ];
        let plate = fx.plate(1);
        if seats.len() == 1 {
            a.extend(["--keys", &plate, "--seat-check", &value]);
        }
        let o = mr(&args("member", &fx.strings(), &a));
        code(&o, 0);
        let t = text(&o);
        let cmds: Vec<String> = spans(&t)
            .into_iter()
            .filter(|s| s.starts_with("mr member "))
            .collect();
        assert_eq!(cmds.len(), 2, "{t}");
        let given = m12_common::seeds(&fx, &seats);
        let names: Vec<String> = (1..=seats.len())
            .map(|k| format!("GIVEN_SEED_{k}"))
            .collect();
        let list = names.join(",");
        assert!(cmds[0].contains(" --seeds - "), "{}", cmds[0]);
        assert!(t.contains(&format!("(at its seeds prompt, {list})")), "{t}");
        assert!(cmds[0].ends_with("> import.json"), "{}", cmds[0]);
        let fill = |c: &str| -> Output {
            // `--seeds -`: the n-th seed typed for GIVEN_SEED_n, one per line.
            run_printed_stdin(c, &[], &dir, &format!("{}\n\n", given.replace(',', "\n")))
        };
        let _ = std::fs::remove_file(dir.join("import.json"));
        let step1 = fill(&cmds[0]);
        code(&step1, 0);
        let json = std::fs::read_to_string(dir.join("import.json")).expect("import.json");
        let v: serde_json::Value = serde_json::from_str(&json).expect("the JSON of step (1)");
        assert_eq!(v.as_array().map(Vec::len), Some(2), "{json}");
        let step4 = fill(&cmds[1]);
        code(&step4, 0);
        assert!(text(&step4).contains("policy key @"), "{}", text(&step4));
        if seats.len() == 1 {
            // The seat the first run tied by its value is tied again by each
            // step: no "nothing on this card ties" beside the plate's seat.
            for (n, s) in [(1, &step1), (4, &step4)] {
                has(s, "seat @1: filled by plate 1, tied by `--seat-check`");
                assert!(
                    !text(s).contains("nothing on this card ties"),
                    "step ({n}): {}",
                    text(s)
                );
            }
        }
    }
}

// ---- Part B (10)(c): the hot letter line's closing sitting, run ----------------------

/// Seed A of the m13a fixtures.
fn seed_a() -> mr_codec::seeds::Seed {
    mr_codec::corpus_m10a::SeedSpec::tag(0, m13a_common::TAG)
        .seed()
        .expect("seed")
}

/// Child 24/`i` of seed A.
fn child_a(i: u32) -> mr_codec::seeds::Seed {
    seed_a()
        .bip85_child(mr_codec::header::ChildLength::Words24, i)
        .expect("child")
}

/// Word 1 of `s`.
fn word1(s: &mr_codec::seeds::Seed) -> String {
    s.words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned()
}

/// The owner-heir hot card's `create` run: hot seat @0 (child of seed A),
/// the heir's seat @1 (seed B), a record run with `word` as child 24/0's
/// word 1 and the real child's records; (the card's strings, the run's
/// output).
fn hot_record_card(word: &str) -> (Vec<String>, Output) {
    let child = child_a(0);
    let c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    let mut a: Vec<String> = vec![
        "--hot-record".into(),
        format!("A/24/0={word}"),
        "--hot-key".into(),
    ];
    a.extend(hot_records(&child, &c.path(0)));
    a.extend(["--hot-parent-passphrase".into(), "no".into()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.with(&refs).run_in("Alice's phone\n");
    code(&o, 0);
    (c13::card_strings(&o), o)
}

/// The hot child's `--hot-key` records: its four accounts and the seat path.
fn hot_records(child: &mr_codec::seeds::Seed, path: &str) -> Vec<String> {
    let coin = mr_codec::Network::Testnet.coin_type();
    [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([path.to_owned()])
        .map(|p| record_at(child, &p))
        .collect()
}

/// The closing sitting as the line names it: `mr verify` of the hot card
/// with seeds A and B and `--hot-record A/24/0` with the child's records.
fn closing_sitting(card: &[String]) -> Output {
    let c = c13::Cr::preset("owner-heir").hot_seat(0);
    let seeds = seeds_arg(&[
        &mr_codec::corpus_m10a::SeedSpec::tag(0, m13a_common::TAG),
        &mr_codec::corpus_m10a::SeedSpec::tag(1, m13a_common::TAG),
    ]);
    let mut a = args(
        "verify",
        card,
        &[
            "--network",
            "testnet",
            "--seeds",
            &seeds,
            "--hot-record",
            "A/24/0",
            "--hot-key",
        ],
    );
    a.extend(hot_records(&child_a(0), &c.path(0)));
    a.extend(["--hot-parent-passphrase", "no", "--first-hot-child", "A"].map(str::to_owned));
    c13::run_with_stdin(&a, "\n")
}

#[test]
fn jf8_rp_b10c_the_hot_letter_line_sends_a_wrong_word_to_the_closing_sitting_that_catches_it() {
    // Spec §5c (spec PR 63 (10)(c)): "hot child 24/0's letter K comes from the
    // word given in `--hot-record` alone, which no online check can confirm:
    // the closing sitting's `mr verify --hot-record` with seed A checks it".
    // Followed with the word right: the sitting passes. Followed with a word
    // of another letter typed in its place (the slip the line is about: the
    // card is minted, with that letter): the same sitting, run as the line
    // names it, refuses, and names the card's parentage as the mismatch.
    let child = child_a(0);
    let right = word1(&child);
    let (card, o) = hot_record_card(&right);
    let line = text(&o)
        .lines()
        .find(|l| l.contains("comes from the word given in `--hot-record` alone"))
        .expect("the letter line")
        .to_owned();
    assert!(
        spans(&line).contains(&"mr verify --hot-record".to_owned()),
        "{line}"
    );
    let v = closing_sitting(&card);
    code(&v, 0);
    has(&v, "verify: passed for hot child 24/0's parentage");
    // A word of another letter: the first child index whose word 1 has one.
    let other = (1..64).map(|i| word1(&child_a(i))).find(|w| {
        let l = |w: &str| mr_codec::seeds::word1_letter(0, w).ok();
        l(w) != l(&right)
    });
    let wrong = other.unwrap_or_else(|| "zoo".to_owned());
    let (bad, _) = hot_record_card(&wrong);
    let v = closing_sitting(&bad);
    code(&v, 1);
    has(&v, "hot child 24/0 of seed A does not match this card");
}

// ---- Part C (2): the sealed heir's bag label, run ------------------------------------------

/// Kit `name`'s mk1 plates as the kit lines mint them: each `kit mk1 plate
/// for seat …` line whose holders name the kit, its `mk encode` command run
/// under mk.
pub(crate) fn kit_plates(o: &Output, name: &str) -> Vec<String> {
    c13::lines(o)
        .into_iter()
        .filter(|l| l.starts_with("kit mk1 plate for seat "))
        .filter(|l| {
            // "(kit carol)", "(kits alice, carol: one plate each)".
            let holders = l.rsplit_once("(kit").expect("holders").1;
            let holders = holders
                .trim_start_matches('s')
                .split(':')
                .next()
                .expect("names");
            holders
                .trim_end_matches(')')
                .split(',')
                .any(|h| h.trim() == name)
        })
        .map(|l| crate::jf8_b_advice::follow(&spans(&l).remove(0), ""))
        .collect()
}

/// The `--seat-check` values (`ID:@i=sc:…`) the notes and sheet of kit `name`
/// print, each as `--seat-check` takes it.
pub(crate) fn kit_values(o: &Output, name: &str) -> Vec<String> {
    crate::jf8_c_r1::kit_values(o, name)
        .into_iter()
        // The bag step's own `@I=sc:X` is a placeholder, not a value.
        .filter(|v| !v.ends_with("@I=sc:X"))
        .collect()
}

#[test]
fn jf8_rp_c2_the_sealed_heirs_bag_label_run_as_printed_ties_every_seat_of_the_bag() {
    // Spec §5c bag label (spec PR 64 (2)): "once open, run `mr verify MR1_CARD
    // --network testnet --digest D` first, then `mr export MR1_CARD --network
    // testnet --seeds "THEIR_OWN_SEED" --keys THEIR_KIT_MK1_PLATES
    // THEIR_KIT_SEAT_CHECKS --height HEIGHT --time TIME`, … THEIR_KIT_SEAT_CHECKS
    // the `--seat-check` arguments on the sheet in this bag, each with its
    // flag". Both commands are run as printed through the shell, the
    // placeholders filled in from what the bag holds (its card, its plates,
    // its sheet's values) and the heir's seed: the digest matches, and
    // `export` ties each plate's seat by the sheet's value.
    let c = kits(true);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let label = kit_lines(&o, "carol")
        .into_iter()
        .find(|l| l.starts_with("bag label: "))
        .expect("bag label");
    let cmds: Vec<String> = spans(&label)
        .into_iter()
        .filter(|s| s.starts_with("mr "))
        .collect();
    assert_eq!(cmds.len(), 2, "{label}");
    let plates = kit_plates(&o, "carol");
    assert_eq!(plates.len(), 2, "{}", text(&o));
    let values = kit_values(&o, "carol");
    assert_eq!(values.len(), 2, "{values:?}");
    let dir = scratch_dir("jf8_rp_c2");
    let card_s = card.join(" ");
    let quoted: Vec<String> = plates.iter().map(|p| format!("\"{p}\"")).collect();
    let flags: Vec<String> = values.iter().map(|v| format!("--seat-check {v}")).collect();
    let fill = |cmd: &str| -> Output {
        run_printed(
            cmd,
            &[
                ("MR1_CARD", &card_s),
                ("THEIR_KIT_MK1_PLATES", &quoted.join(" ")),
                ("THEIR_KIT_SEAT_CHECKS", &flags.join(" ")),
                ("THEIR_OWN_SEED", &ms1_of(&c.owners[2])),
                ("HEIGHT", "1000000"),
                ("TIME", "1900000000"),
            ],
            &dir,
        )
    };
    let v = fill(&cmds[0]);
    code(&v, 0);
    has(&v, "card digest: matches");
    let e = fill(&cmds[1]);
    code(&e, 0);
    has(&e, "seat @0: filled by plate 1, tied by `--seat-check`");
    has(&e, "seat @1: filled by plate 2, tied by `--seat-check`");
    lacks(&e, "nothing on this card ties");
}
// ---- Part C (11): the closing checklist's lines and the move's step (2), run ----------------

/// The closing checklist's lines of a `create` run, without their "  - ".
fn checklist(o: &Output) -> Vec<String> {
    let t = out(o).replace("\r\n", "\n");
    let mut it = t.lines().skip_while(|l| *l != "closing checklist:");
    it.next();
    it.take_while(|l| l.starts_with("  - "))
        .map(|l| l.trim_start_matches("  - ").to_owned())
        .collect()
}

/// The executor-mode fixture: alice (creator, seeds A and B), bob (heir,
/// seed C, executor carol) and carol (helper), whose kit holds every seat's
/// plate and its value.
fn executor_kits() -> c13::Cr {
    c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"])
}

/// The last line of a run's stdout.
fn last_line(o: &Output) -> String {
    out(o).trim_end().lines().last().unwrap_or("").to_owned()
}

#[test]
fn jf8_rp_c11_the_executor_checklist_line_run_as_printed_at_the_executors_kit_passes() {
    // Spec §6 *Unengraved sets* (spec PR 64 (11)): "each executor runs `mr
    // verify MR1_CARD --network testnet --keys THEIR_KIT_PLATES
    // THEIR_KIT_SEAT_CHECKS` at their kit before taking it". Run as printed at
    // carol's kit (the card, the plates of every seat, the values her notes
    // give): it ends `verify: passed`, every seat tied by a value.
    let c = executor_kits();
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o).join(" ");
    let line = checklist(&o)
        .into_iter()
        .find(|l| l.starts_with("each executor runs "))
        .expect("the executor line");
    let cmd = spans(&line).remove(0);
    let plates = kit_plates(&o, "carol");
    assert_eq!(plates.len(), 3, "{}", text(&o));
    let values = kit_values(&o, "carol");
    assert_eq!(values.len(), 3, "{values:?}");
    let quoted: Vec<String> = plates.iter().map(|p| format!("\"{p}\"")).collect();
    let flags: Vec<String> = values.iter().map(|v| format!("--seat-check {v}")).collect();
    let v = run_printed(
        &cmd,
        &[
            ("MR1_CARD", &card),
            ("THEIR_KIT_PLATES", &quoted.join(" ")),
            ("THEIR_KIT_SEAT_CHECKS", &flags.join(" ")),
        ],
        &scratch_dir("jf8_rp_c11"),
    );
    code(&v, 0);
    assert_eq!(last_line(&v), "verify: passed", "{}", text(&v));
}

#[test]
fn jf8_rp_c11_the_passphrase_holders_checklist_line_run_as_printed_reads_the_seat_check_of_its_record()
 {
    // Spec section 18 item 10 (c) (pp-mr-read-verbs P7), replacing spec PR
    // 64 (11)'s command: the passphrase step is one line with no command of
    // its own; "each `mr verify` run above that types seed 1 ... adds
    // `--passphrase-stdin N`". Run as printed at alice's kit, seed A typed
    // with that flag and its passphrase: the closing checklist's first line
    // (SEEDS_YOU_HOLD seed A; KEY_1, KEY_2 and so on the record of seat @0
    // and her kit's plates of seats @1 and @2): exit 0, "verify: passed";
    // the same run with a wrong passphrase: exit 1.
    let mut c =
        c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"]);
    c.owners[0] = mr_codec::corpus_m10a::SeedSpec::with_passphrase(0, "m13a", "jf8-pass");
    let plain = mr_codec::corpus_m10a::SeedSpec::tag(0, "m13a");
    let s = seeds_arg(&[&plain, &c.owners[1].clone(), &c.owners[2].clone()]);
    let o = c
        .clone()
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in("jf8-pass\njf8-pass\n");
    code(&o, 0);
    let card = c13::card_strings(&o).join(" ");
    let lines = checklist(&o);
    let line = lines
        .iter()
        .find(|l| l.starts_with("seed 1 (letter A) has a passphrase"))
        .expect("the passphrase line");
    assert_eq!(
        line,
        "seed 1 (letter A) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds"
    );
    assert!(
        spans(line).iter().all(|s| !s.contains("--network")),
        "{line}"
    );
    let first = lines
        .iter()
        .find(|l| l.starts_with("this set is unrecoverable until"))
        .expect("the first line");
    let cmd = spans(first)
        .into_iter()
        .find(|s| s.starts_with("mr verify ") && s.contains("\"KEY_1\" \"KEY_2\""))
        .expect("command");
    let cmd = format!("{cmd} --passphrase-stdin 1");
    let plates = kit_plates(&o, "alice");
    assert_eq!(plates.len(), 2, "{}", text(&o));
    let keys: Vec<String> = std::iter::once(c.record(0))
        .chain(plates)
        .map(|p| format!("\"{p}\""))
        .collect();
    let fills = [
        ("MR1_CARD", card.as_str()),
        ("\"KEY_1\" \"KEY_2\"", &keys.join(" ")),
    ];
    let seed = seeds_arg(&[&plain]);
    let dir = scratch_dir("jf8_rp_c11");
    let v = run_printed_stdin(&cmd, &fills, &dir, &format!("{seed}\n\njf8-pass\n"));
    code(&v, 0);
    has(&v, "verify: passed");
    let v = run_printed_stdin(&cmd, &fills, &dir, &format!("{seed}\n\njf8-pasz\n"));
    code(&v, 1);
}

#[test]
fn jf8_rp_c11_the_moves_step_2_run_as_printed_at_a_kit_holding_every_plate_passes() {
    // Spec §7 `create`'s move, step (2) (spec PR 64 (11)): "run `mr verify
    // MR1_CARD --network testnet --digest D` and `mr verify MR1_CARD --network
    // testnet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` at each kit,
    // THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments the kit's new notes
    // give". Both commands run as printed at the executor's kit of a `--sibling`
    // card (the new card, every seat's plate, the new notes' values): the
    // digest matches and the second ends `verify: passed`.
    let mut old = c13::Cr::new(c13::MULTI);
    old.owners = (0..3)
        .map(|j| mr_codec::corpus_m10a::SeedSpec::tag(j, "jf8-rp-move"))
        .collect();
    let oo = old.run();
    code(&oo, 0);
    let mut c = executor_kits();
    c.sibling = vec!["--sibling".into(), c13::card_strings(&oo).join(" ")];
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o).join(" ");
    let t = text(&o);
    let at = t
        .find("(2) put the new card and its plates in every kit")
        .expect("step (2)");
    let step = &t[at..at + t[at..].find('\n').expect("end")];
    let cmds: Vec<String> = spans(step)
        .into_iter()
        .filter(|s| s.starts_with("mr "))
        .collect();
    assert_eq!(cmds.len(), 3, "{step}");
    let plates = kit_plates(&o, "carol");
    let values = kit_values(&o, "carol");
    assert_eq!((plates.len(), values.len()), (3, 3), "{t}");
    let quoted: Vec<String> = plates.iter().map(|p| format!("\"{p}\"")).collect();
    let flags: Vec<String> = values.iter().map(|v| format!("--seat-check {v}")).collect();
    let dir = scratch_dir("jf8_rp_c11");
    let fill = |c: &str| {
        run_printed(
            c,
            &[
                ("MR1_CARD", &card),
                ("THEIR_KIT_PLATES", &quoted.join(" ")),
                ("THEIR_KIT_SEAT_CHECKS", &flags.join(" ")),
            ],
            &dir,
        )
    };
    let d = fill(&cmds[0]);
    code(&d, 0);
    has(&d, "card digest: matches");
    // The seedless form, the third: carol's kit (an executor's) holds no
    // seed (mr-batch-2 item 1).
    let v = fill(&cmds[2]);
    code(&v, 0);
    assert_eq!(last_line(&v), "verify: passed", "{}", text(&v));
}

// ---- Part A (1): the plate lead with no seed, both readings followed ----------------------

#[test]
fn jf8_rp_a1_the_plate_lead_with_no_seed_followed_either_way_mints_the_honest_card() {
    // Spec §4 and §5c *If a seat's key is in doubt* (spec fold "Seat advice
    // simplified", ruled "Simplify first", in place of spec PR 64 (1)'s plate
    // lead): the refusal prints each plate's line and the seat-key pointer,
    // and the procedure is what is run as printed. J2's holders' own plates
    // (minted at their typed numbers' paths) and `mr`'s kit plates (bound by
    // their stored numbers), no seed: the procedure's step 3, followed (each
    // holder's export at the path the refusal names as the seat's, bound by
    // the typed number the template gives the holder), mints the honest card
    // both ways, and step 5's `mr verify --digest` passes it.
    let c = crate::jf8_items::j2();
    let (card, typed, kit) = crate::jf8_items::j2_plates(&c);
    let digest = crate::jf8_items::digest_of(&card);
    let by_stored = crate::jf8_items::kit_by_stored(&c, &kit);
    for bind in [
        (0..5u32)
            .map(|j| (j, &typed[j as usize]))
            .collect::<Vec<_>>(),
        (0..5u32)
            .map(|i| (i, &by_stored[i as usize]))
            .collect::<Vec<_>>(),
    ] {
        let o = mr(&crate::jf8_items::with_keys(&c, &bind));
        code(&o, 2);
        let t = text(&o);
        assert!(!t.contains("'s key, letter "), "no seed names a plate: {t}");
        crate::jf8_items::assert_plain(&t);
        let f = crate::jf8_items::followed(&t, &card, &c, &bind);
        let b: Vec<(u32, &String)> = f.iter().map(|(j, p)| (*j, p)).collect();
        let o = mr(&crate::jf8_items::with_keys(&c, &b));
        code(&o, 0);
        assert_eq!(c13::card_strings(&o), card);
        let v = verify(&c13::card_strings(&o), &["--digest", &digest]);
        code(&v, 0);
    }
}

// ---- Part C (3): the value refusals' hints, followed -----------------------------------------

#[test]
fn jf8_rp_c3_the_other_network_and_copied_wrong_hints_followed_tie_the_seat() {
    // Spec §5c key half and wallet half (spec PR 64 (3)): a value whose key
    // half differs is "the value … another card's (or this card's on another
    // network): check the value against the seat holder's"; a value one digit
    // off in its wallet half is "copied wrong". Followed: the holder's own
    // value, the one this card's kit notes give, replaces the mainnet twin's
    // value (J4's repro) and the mistyped one, and each run ties the seat
    // (exit 0, "tied by `--seat-check`").
    let fx = Fx::new(c13::MULTI).no_fingerprints();
    let mut main = fx.clone();
    main.network = mr_codec::Network::Main;
    assert_eq!(fx.card().set_id(), main.card().set_id());
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let run = |value: &str| {
        verify(
            &fx.strings(),
            &["--keys", &p0, &p1, &p2, "--seat-check", value],
        )
    };
    let o = run(&main.seat_check(1));
    code(&o, 1);
    has(
        &o,
        "(or this card's on another network); check the value against the seat holder's",
    );
    let o = run(&fx.seat_check(1));
    code(&o, 0);
    has(&o, "seat @1: filled by plate 2, tied by `--seat-check`");
    // One digit off in the wallet half, every seat given a value.
    let good = fx.sc(1);
    let mut typo: Vec<char> = good.chars().collect();
    let last = typo.len() - 1;
    typo[last] = if typo[last] == '0' { '1' } else { '0' };
    let typo: String = typo.into_iter().collect();
    let all_values =
        |v1: &str| -> Vec<String> { vec![fx.seat_check(0), format!("@1={v1}"), fx.seat_check(2)] };
    let go = |values: &[String]| {
        let mut a: Vec<&str> = vec!["--keys", &p0, &p1, &p2];
        for v in values {
            a.extend(["--seat-check", v]);
        }
        verify(&fx.strings(), &a)
    };
    let o = go(&all_values(&typo));
    code(&o, 1);
    has(&o, "or it was copied wrong");
    let o = go(&all_values(&good));
    code(&o, 0);
    assert_eq!(last_line(&o), "verify: passed", "{}", text(&o));
}

// ---- Part C (8): `member --as md1`'s notes, followed ---------------------------------------------

#[test]
fn jf8_rp_c8_the_md_notes_followed_give_the_command_that_md_runs() {
    // Spec §4 `member --as md1` (spec PR 64 (8)): a seat a seed fills on a
    // keyless card prints "no `md descriptor` command: md seats only mk1
    // plates, and seat @1 is filled by seed 1: give seat @1's mk1 plate to get
    // one (`mr member --as descriptor` prints this member's descriptor)". Both
    // leads are followed: the seed replaced by seat @1's plate (with its
    // value) prints the command, which md-cli runs and exits 0 with the
    // descriptor; and the parenthesis, run as printed (`--as descriptor` in
    // place of `--as md1`), prints the descriptor the note promises.
    let fx = Fx::new(OH);
    let (p0, p1, s1) = (fx.plate(0), fx.plate(1), fx.ms1(1));
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let note =
        crate::jf8_pr64::member_md1(&fx, &["--seeds", &s1, "--keys", &p0, "--seat-check", &v0]);
    code(&note, 0);
    assert_eq!(crate::jf8_pr64::md_line(&note), None);
    has(
        &note,
        "give seat @1's mk1 plate to get one (`mr member --as descriptor` prints this member's descriptor)",
    );
    let given = crate::jf8_pr64::member_md1(
        &fx,
        &["--keys", &p0, &p1, "--seat-check", &v0, "--seat-check", &v1],
    );
    code(&given, 0);
    let cmd =
        crate::jf8_pr64::md_line(&given).unwrap_or_else(|| panic!("no command: {}", text(&given)));
    let (rc, t) = crate::jf8_pr64::run_md(&cmd);
    assert_eq!(rc, 0, "{cmd}: {t}");
    assert!(t.contains("wsh(or_d("), "{t}");
    // The parenthesis: the same run as `--as descriptor`.
    let mut a = args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--as",
            "descriptor",
        ],
    );
    a.extend(tip_args());
    a.extend(["--seeds", &s1, "--keys", &p0, "--seat-check", &v0].map(str::to_owned));
    let d = mr(&a);
    code(&d, 0);
    has(&d, "wsh(or_d(");
}

// ---- Part D R8-8: the record offer's `mk encode`, run --------------------------------------------

#[test]
fn jf8_rp_d8_the_record_offers_mk_encode_run_under_mk_gives_a_plate_the_verb_takes() {
    // Spec §7 `export` (journeys r8 R8-8): a record given as a key is refused
    // with "(`mk encode` mints it from the record, once its seat check matches
    // the seat holder's: …): `mk encode --xpub X --origin-fingerprint F
    // --origin-path P --policy-id-stub S`" (`--privacy-preserving` in place of
    // the fingerprint on a `--no-fingerprints` card). The command is run as
    // printed under mk; the plate it prints, given in the record's place,
    // makes `export` exit 0 with the plate at seat @1.
    for nofp in [false, true] {
        let fx = if nofp {
            Fx::new(OH).no_fingerprints()
        } else {
            Fx::new(OH)
        };
        let seeds = m12_common::seeds(&fx, &[0]);
        let export = |key: &str| -> Output {
            let mut a = args("export", &fx.strings(), &["--network", "testnet"]);
            a.extend(tip_args());
            a.extend(
                [
                    "--seeds",
                    &seeds,
                    "--keys",
                    key,
                    "--accept-unconfirmed-seeds",
                ]
                .map(str::to_owned),
            );
            mr(&a)
        };
        let o = export(&fx.record(1));
        code(&o, 2);
        let cmd = spans(&text(&o))
            .into_iter()
            .find(|s| s.starts_with("mk encode --xpub"))
            .unwrap_or_else(|| panic!("no mk encode offer: {}", text(&o)));
        assert_eq!(cmd.contains("--privacy-preserving"), nofp, "{cmd}");
        let plate = crate::jf8_b_advice::follow(&cmd, "");
        let o = export(&plate);
        code(&o, 0);
        has(&o, "plate 1");
        // Without fingerprints seed 1 at seat @0 is checked by nothing.
        assert_eq!(text(&o).contains(W6), nofp, "{}", text(&o));
    }
}

// ---- Part D R8-20: the wrong seed's hint, followed -----------------------------------------------

#[test]
fn jf8_rp_d20_the_wrong_seed_refusal_followed_with_the_right_seed_passes() {
    // Spec §7 (journeys r8 R8-20): "seed 2 has fingerprint F, not the card's G
    // for seat @1; seed 2 and plate 2 give different keys: a wrong plate, a
    // wrong seed or a wrong passphrase; drop one or fix it". The fingerprint
    // names the seed as the wrong one; fixed (the card's own seed given in its
    // place) the same run passes with the seat confirmed by the seed.
    let fx = Fx::new(OH);
    let wrong = other(1, "jf8rp-wrong-family");
    let plates = [fx.plate(0), fx.plate(1)];
    let run = |s1: &mr_codec::corpus_m10a::SeedSpec| {
        let seeds = seeds_arg(&[&fx.owners[0], s1]);
        verify(
            &fx.strings(),
            &["--seeds", &seeds, "--keys", &plates[0], &plates[1]],
        )
    };
    let o = run(&wrong);
    code(&o, 1);
    let fp = wrong.seed().expect("seed").master_fingerprint();
    let card_fp = fx.owners[1].seed().expect("seed").master_fingerprint();
    has(
        &o,
        &format!("seed 2 has fingerprint {fp}, not the card's {card_fp} for seat @1"),
    );
    let o = run(&fx.owners[1]);
    code(&o, 0);
    has(&o, "seat @1: confirmed by seed 2 (plate 2 agrees)");
}

// ---- Part A (1): the re-mint note's digest check, run as printed ----------------------------

#[test]
fn jf8_rp_a1_the_remint_notes_digest_check_run_as_printed_passes_the_card_and_refuses_a_swap() {
    // Spec §7 kit notes (spec PR 64 (1)): "check the re-minted card with `mr
    // verify MR1_CARD --network testnet --digest D` before you use it: D is this
    // kit's digest, never the one the re-mint itself prints" (kept; the
    // procedure's step 5). The command is run as printed, MR1_CARD the card's
    // strings: it matches the honest card, and it refuses a swapped card
    // (J2's kit plates re-minted at their stored numbers' paths by the
    // holder whose kit plate was bound there, the swap the procedure's step 3
    // does not give).
    let c = crate::jf8_items::j2();
    let (card, _, kit) = crate::jf8_items::j2_plates(&c);
    let honest = c.run();
    code(&honest, 0);
    let note = kit_lines(&honest, "alice")
        .into_iter()
        .find(|l| l.starts_with("to re-mint this card if it is lost"))
        .expect("the re-mint note");
    let cmd = spans(&note)
        .into_iter()
        .find(|s| s.starts_with("mr verify MR1_CARD"))
        .expect("the check");
    let dir = scratch_dir("jf8_rp_a1");
    let check = |strings: &[String]| run_printed(&cmd, &[("MR1_CARD", &strings.join(" "))], &dir);
    let ok = check(&card);
    code(&ok, 0);
    has(&ok, "card digest: matches");
    let _ = kit;
    // The swap: each holder's key at the path of the seat their kit plate
    // was bound to, bound there.
    let swapped: Vec<(u32, String)> = (0..5u32)
        .map(|i| {
            let owner = crate::jf8_items::kit_seat(&c, i);
            (
                i,
                crate::jf8_items::plate_at(&card, &c, owner, &stored(&c, i)),
            )
        })
        .collect();
    let b: Vec<(u32, &String)> = swapped.iter().map(|(j, p)| (*j, p)).collect();
    let swap = mr(&crate::jf8_items::with_keys(&c, &b));
    code(&swap, 0);
    let swapped = c13::card_strings(&swap);
    assert_ne!(swapped, card);
    let bad = check(&swapped);
    code(&bad, 1);
    has(&bad, "card digest");
}

// ---- Part D R8-25: the pre-release path's remedy, followed ---------------------------------------

#[test]
fn jf8_rp_d25_the_pre_release_paths_remedy_followed_gives_a_plate_export_takes() {
    // Spec §3 (journeys r8 R8-25): a record at a pre-release path is refused with
    // "its path m/499'/1'/1' is a pre-release build's (purpose 499'), and this
    // release's path for seat @1 is m/P'/1'/1': export seat @1's key again at
    // that path and mint its plate from that, the `mk encode` line `mr create`
    // prints for the seat". Followed: the key exported again at the path the
    // line names (a record at m/P'/1'/1'), its plate minted with `mk encode`
    // under mk on the card's stub, given in the old record's place: `export`
    // exits 0 with the plate at seat @1.
    let fx = Fx::new(OH);
    let seeds = m12_common::seeds(&fx, &[0]);
    let seed = fx.owners[1].seed().expect("seed");
    let old = record_at(&seed, "m/499'/1'/1'");
    let export = |key: &str| -> Output {
        let mut a = args("export", &fx.strings(), &["--network", "testnet"]);
        a.extend(tip_args());
        a.extend(["--seeds", &seeds, "--keys", key].map(str::to_owned));
        mr(&a)
    };
    let o = export(&old);
    code(&o, 2);
    let t = text(&o);
    let at = t
        .find("this release's path for seat @1 is ")
        .expect("the line")
        + "this release's path for seat @1 is ".len();
    let new = t[at..].split(':').next().expect("path").to_owned();
    // The key exported again at that path, its plate minted from the record.
    let rec = record_at(&seed, &new);
    let cmd = format!(
        "mk encode --xpub {} --origin-fingerprint {} --origin-path \"{new}\" --policy-id-stub STUB",
        rec.split_once(']').expect("record").1,
        seed.master_fingerprint()
    );
    let plate = crate::jf8_b_advice::follow(&cmd, &decode_stub(&fx.strings()));
    let o = export(&plate);
    code(&o, 0);
    has(&o, "plate 1");
}

// ---- Part D R8-8: a record confirms a seed in member and address -------------------------------

#[test]
fn jf8_rp_d8_a_record_confirms_a_seed_in_the_verbs_the_refusal_names() {
    // Spec §7 `export`'s refusal (journeys r8 R8-8): "a `[fingerprint/path]xpub`
    // record is a key only in `create`, `upgrade` and `verify`, and confirms a
    // seed in `member` and `address`". Run: the verbs the refusal names as
    // confirming a seed are run on a `--no-fingerprints` card, where the two
    // seeds confirm nothing by themselves: each is refused without the records
    // and, given each seat's record, confirms both seeds and exits 0.
    let fx = Fx::new(OH).no_fingerprints();
    let seeds = m12_common::seeds(&fx, &[0, 1]);
    let tip = tip_args();
    let refusal = {
        let mut a = args("export", &fx.strings(), &["--network", "testnet"]);
        a.extend(tip.iter().cloned());
        // Seed 1 only: seat @1's record fills no seat of a given seed.
        a.extend(
            [
                "--seeds",
                &m12_common::seeds(&fx, &[0]),
                "--keys",
                &fx.record(1),
            ]
            .map(str::to_owned),
        );
        mr(&a)
    };
    code(&refusal, 2);
    let t = text(&refusal);
    let at =
        t.find(", and confirms a seed in ").expect("the claim") + ", and confirms a seed in ".len();
    let verbs: Vec<String> = spans(&t[at..t[at..].find(':').expect("end") + at])
        .into_iter()
        .collect();
    assert_eq!(verbs, ["member", "address"], "{t}");
    for verb in &verbs {
        let run = |with_records: bool| -> Output {
            let mut a = args(
                verb,
                &fx.strings(),
                &["--network", "testnet", "--epoch", "0", "--slot", "0"],
            );
            if verb == "address" {
                a.extend(["--index", "0"].map(str::to_owned));
            }
            a.extend(tip.iter().cloned());
            a.extend(["--seeds", &seeds].map(str::to_owned));
            if with_records {
                a.extend(["--keys".to_owned(), fx.record(0), fx.record(1)]);
            }
            mr(&a)
        };
        let o = run(false);
        code(&o, 8);
        has(&o, "unconfirmed");
        let o = run(true);
        code(&o, 0);
        if verb == "member" {
            has(&o, "seat @0: confirmed by record");
            has(&o, "seat @1: confirmed by record");
        }
    }
}

// ---- defect found by running the checklist line: a kit with no plate ---------------------------

#[test]
fn jf8_rp_c11_the_cosigner_line_at_a_kit_holding_no_plate_says_to_leave_keys_out_and_runs() {
    // Spec §6 *Unengraved sets* (spec PR 64 (11)): "each co-signer, and each heir
    // whose card is open, runs `mr verify MR1_CARD --network testnet --seeds
    // "THEIR_OWN_SEED" --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` at
    // their kit". A co-signer whose kit holds every seed holds no mk1 plate, and
    // the line as printed, its placeholders filled in with nothing, is `--keys`
    // with no value: a usage error, exit 2 ("a value is required for '--keys'"),
    // the defect JF8-C r1 I-1 fixed for the seat-map line only. The line says to
    // leave `--keys` out for such a kit, and followed so the run passes. A card
    // whose co-signers all hold a plate keeps the spec's text.
    let c = c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:A,B,C"]);
    let o = c.run();
    code(&o, 0);
    assert!(
        kit_lines(&o, "bob").iter().any(|l| l == "mk1 plates: none"),
        "{}",
        text(&o)
    );
    let card = c13::card_strings(&o).join(" ");
    let line = checklist(&o)
        .into_iter()
        .find(|l| l.starts_with("each co-signer, and each heir whose card is open, runs "))
        .expect("the co-signer line");
    assert!(
        line.contains("` (at its seeds prompt, THEIR_OWN_SEED), leaving `--keys` and THEIR_KIT_MK1_PLATES out when their kit holds no mk1 plate, at their kit"),
        "{line}"
    );
    // Followed at bob's kit: every seed, no plate, no value: `--keys` and its
    // placeholder left out.
    let cmd = spans(&line).remove(0);
    let seeds = seeds_arg(&[&c.owners[0], &c.owners[1], &c.owners[2]]);
    let left_out = cmd
        .replace(" --keys THEIR_KIT_MK1_PLATES", "")
        .replace(" THEIR_KIT_SEAT_CHECKS", "");
    let dir = scratch_dir("jf8_rp_c11");
    let v = run_printed(
        &left_out,
        &[("MR1_CARD", &card), ("THEIR_OWN_SEED", &seeds)],
        &dir,
    );
    code(&v, 0);
    assert_eq!(last_line(&v), "verify: passed", "{}", text(&v));
    // As printed, with nothing to fill in, it is the usage error.
    let bare = run_printed(
        &cmd,
        &[
            ("MR1_CARD", &card),
            ("THEIR_OWN_SEED", &seeds),
            ("THEIR_KIT_MK1_PLATES", ""),
            ("THEIR_KIT_SEAT_CHECKS", ""),
        ],
        &dir,
    );
    code(&bare, 64);
    // Every co-signer's kit holds a plate: the spec's text, no clause.
    let o = kits(true).run();
    code(&o, 0);
    let line = checklist(&o)
        .into_iter()
        .find(|l| l.starts_with("each co-signer, and each heir whose card is open, runs "))
        .expect("the co-signer line");
    assert!(!line.contains("leaving `--keys`"), "{line}");
}

// ---- Part C (12)(a): the kits the cannot-restore note names, looked in -------------------------

#[test]
fn jf8_rp_c12_the_kits_the_cannot_restore_note_names_hold_the_childs_ms1_plate() {
    // Spec §7 `create` kit notes (spec PR 64 (12)(a)): "the cheap hot wallet
    // A/24/1:86:0 is not restorable from this kit (heir bob's kit holds child
    // 24/1's ms1 plate and restores it): keep in it only what you accept
    // losing; the creator restores it from seed A … at child 24/1". The lead is
    // followed to the kits it names: each heir the note names (one, then two)
    // holds an ms1 plate of that very child in their kit, and the creator's kit
    // holds seed A's.
    let tr = "tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})";
    let run = |roles: &[&str]| {
        let c = c13::Cr::new(tr)
            .with(&["--delta-blocks", "52560"])
            .roles(roles)
            .hot_seat(1)
            .seeds_of(&[0, 2])
            .with(&[
                "--hot",
                "@1",
                "--hot-child",
                "A:24",
                "--first-hot-child",
                "A",
                "--heir-holds-hot-path",
            ]);
        let o = c.run_in("Alice's phone\n");
        code(&o, 0);
        o
    };
    for roles in [
        vec!["alice=creator:A", "bob=heir:C,hot", "carol=helper"],
        vec![
            "alice=creator:A",
            "bob=heir:C,hot",
            "dave=heir:C,hot",
            "carol=helper",
        ],
    ] {
        let o = run(&roles);
        let note = kit_lines(&o, "carol")
            .into_iter()
            .find(|l| l.starts_with("the cheap hot wallet "))
            .expect("the note");
        let at = note
            .find(" is not restorable from this kit (")
            .expect("the claim");
        let claim = &note[at..note[at..].find(')').expect("end") + at];
        let child = claim
            .split("child ")
            .nth(1)
            .and_then(|r| r.split("'s ms1 plate").next())
            .expect("the child")
            .to_owned();
        // The heirs the claim names: "heir bob's kit", "heirs bob and dave's kits".
        let names: Vec<String> = claim
            .trim_start_matches(" is not restorable from this kit (heir")
            .trim_start_matches('s')
            .split(" hold")
            .next()
            .expect("names")
            .split(" kit")
            .next()
            .expect("names")
            .trim_end_matches("'s")
            .split(" and ")
            .map(|n| n.trim().trim_end_matches("'s").to_owned())
            .collect();
        assert_eq!(names.len(), roles.len() - 2, "{claim}");
        for h in &names {
            assert!(
                kit_lines(&o, h)
                    .iter()
                    .any(|l| l.starts_with("ms1 plates: ")
                        && l.contains(&format!("hot child {child} of seed A"))),
                "{h}: {claim}\n{}",
                text(&o)
            );
        }
        assert!(
            kit_lines(&o, "alice")
                .iter()
                .any(|l| l == "ms1 plates: seed A"),
            "{}",
            text(&o)
        );
        // And the creator's way: child 24/1 of seed A is the very child the heirs' plates
        // are of (their seat key line names its fingerprint).
        let child_fp = seed_a()
            .bip85_child(mr_codec::header::ChildLength::Words24, 1)
            .expect("child")
            .master_fingerprint()
            .to_string();
        assert!(
            kit_lines(&o, &names[0])
                .iter()
                .any(|l| l.contains(&format!("fingerprint {child_fp}"))),
            "{}",
            text(&o)
        );
    }
}

// ---- Part D R8-29: the chunk clause's list entry, looked up -----------------------------------

#[test]
fn jf8_rp_d29_the_chunk_clause_names_the_list_entry_that_is_the_chunks_true_length() {
    // Spec §3 (journeys r8 R8-29): a chunk's length refusal says "string i is
    // the nth string given … compare its length with its own chunk's entry in
    // the kit's `card length` line (the chunks in the card's order, `2 of 64`
    // being two chunks of 64) …; it is chunk i when the strings are typed in
    // the card's order". The lead is followed for every chunk of a multi-chunk
    // card: the strings typed in the card's order with one character cut from
    // string i, the clause's chunk number i, the kit's `card length` line
    // (the library's words, as `create` prints them) expanded to one length per
    // chunk in the card's order: its entry i is the length string i has before
    // the cut, and the cut string is one short of it.
    let fx = Fx::new(c13::MULTI).fully_keyed();
    let strings = fx.strings();
    assert!(strings.len() > 1, "a chunked card");
    let words = mr_codec::kits::card_length_words(&strings);
    let list = words.split_once(": ").expect("the list").1;
    let mut per_chunk: Vec<usize> = Vec::new();
    for run in list.replace(" and ", ", ").split(", ") {
        let (count, len) = run.split_once(" of ").expect("N of L");
        let len: usize = len.parse().expect("length");
        per_chunk.extend(std::iter::repeat_n(
            len,
            count.parse::<usize>().expect("count"),
        ));
    }
    assert_eq!(per_chunk.len(), strings.len(), "{words}");
    for (i, s) in strings.iter().enumerate() {
        let mut cut = strings.clone();
        let at = s.len() - 5;
        cut[i].remove(at);
        let o = verify(&cut, &[]);
        code(&o, 2);
        let t = text(&o);
        assert!(
            t.contains(&format!(
                "it is chunk {i} when the strings are typed in the card's order"
            )),
            "{t}"
        );
        assert_eq!(per_chunk[i], s.chars().count(), "chunk {i}: {words}");
        assert_eq!(cut[i].chars().count() + 1, per_chunk[i], "chunk {i}");
    }
}

// ---- Part A (1): the record lead, followed ----------------------------------------------------

#[test]
fn jf8_rp_a1_the_record_lead_followed_as_printed_mints_the_honest_card_and_the_other_reading_is_caught()
 {
    // Spec §4 and §5c *If a seat's key is in doubt* (spec fold "Seat advice
    // simplified", in place of E56 R6-2's record lead): J2's holders exported
    // their keys as records at their TYPED numbers' paths and bound them by
    // those numbers, every seed given. The refusal names each record, the
    // two paths and its seed, and the seat-key pointer; the procedure's step
    // 1, followed (each holder's export at "this seat's path"), gives the
    // records at the stored seats' paths, and bound by the typed numbers
    // they mint the honest card, `mr verify --digest` passing it.
    let mut c = crate::jf8_items::j2().seeds_of(&[0, 1, 2, 3, 4]);
    c.seat_map_off = true;
    let (card, _, _) = crate::jf8_items::j2_plates(&c);
    let at_typed: Vec<String> = (0..5u32)
        .map(|j| record_of_owner(&c, j, &convention(j as u8)))
        .collect();
    let at_stored: Vec<String> = (0..5u32)
        .map(|j| record_of_owner(&c, j, &stored(&c, j)))
        .collect();
    let bind: Vec<(u32, &String)> = (0..5u32).map(|j| (j, &at_typed[j as usize])).collect();
    let o = mr(&crate::jf8_items::with_keys(&c, &bind));
    code(&o, 2);
    let t = text(&o);
    crate::jf8_items::assert_plain(&t);
    let exported: Vec<(u32, String)> = (0..5u32)
        .map(|j| {
            let path = crate::jf8_items::follow(&t, j);
            assert_eq!(path, stored(&c, j), "typed @{j}");
            (j, record_of_owner(&c, j, &path))
        })
        .collect();
    let b: Vec<(u32, &String)> = exported.iter().map(|(j, p)| (*j, p)).collect();
    assert_eq!(
        b.iter().map(|(_, p)| (*p).clone()).collect::<Vec<_>>(),
        at_stored
    );
    let o = mr(&crate::jf8_items::with_keys(&c, &b));
    code(&o, 0);
    assert_eq!(c13::card_strings(&o), card);
    let v = verify(
        &c13::card_strings(&o),
        &["--digest", &crate::jf8_items::digest_of(&card)],
    );
    code(&v, 0);
}

/// A record of typed `@j`'s owner at `path`.
fn record_of_owner(c: &c13::Cr, j: u32, path: &str) -> String {
    record_at(&c.owners[j as usize].seed().expect("seed"), path)
}

/// The convention path of seat number `i` (round 0, testnet): the path of
/// the seat whose STORED number is `i`, which is where a key exported at its
/// TYPED number `i` lands.
fn convention(i: u8) -> String {
    let p = mr_codec::card::convention_path(i, 0, mr_codec::Network::Testnet).expect("path");
    mr_codec::card::path_text(&p)
}

/// Typed `@j`'s own (stored seat's) path.
fn stored(c: &c13::Cr, j: u32) -> String {
    convention(c.typed_to_stored()[&j])
}

// ---- Part C (14): "type it again", followed --------------------------------------------------

#[test]
fn jf8_rp_c14_the_parentage_refusal_type_it_again_followed_with_the_right_passphrase_passes() {
    // Spec §7 `verify`, the parentage refusal (spec PR 64 (14), journeys r8
    // R8-15(b)): with the passphrase typed wrong and a given card's seat of
    // letter A carrying the right master fingerprint, the refusal leads "if
    // that is seed A, the passphrase typed here is wrong; type it again". Followed:
    // the same sitting with the right passphrase passes, "verify: passed for hot
    // child 24/i's parentage".
    let (cold, hot, records, i) = crate::jf8_pr64::parentage_fixture(true);
    let o = crate::jf8_pr64::sitting(&cold, &hot, &records, i, "yes", Some("not-the-passphrase"));
    code(&o, 1);
    has(&o, "the passphrase typed here is wrong; type it again; ");
    let o = crate::jf8_pr64::sitting(&cold, &hot, &records, i, "yes", Some(crate::jf8_pr64::PW));
    code(&o, 0);
    has(
        &o,
        &format!("verify: passed for hot child 24/{i}'s parentage"),
    );
}

// ---- Part D R8-19: the plate length the refusal names, counted -------------------------------------

#[test]
fn jf8_rp_d19_the_length_the_refusal_says_every_string_but_the_last_has_is_the_plates_and_the_intact_plate_passes()
 {
    // Spec §3 *Error correction* (spec PR 64 (10), journeys r8 R8-19): "string 1
    // has 110 characters, `mk1` included, spaces and hyphens not counted: count
    // the engraved characters and compare them with the plate: each string of an
    // mk1 plate but its last has N". Followed: N is read off the refusal and
    // every plate of a 3-seat card is counted as the lead says (each string but
    // the last N characters, the last fewer), the refusal's own count of a
    // string with a character left out is the count of that string, and the
    // plate engraved right passes.
    let fx = Fx::new(c13::MULTI);
    for i in 0..3u8 {
        let plate = fx.plate(i);
        let strings: Vec<&str> = plate.split(' ').collect();
        assert!(strings.len() > 1, "a chunked plate");
        let mut cut: Vec<String> = strings.iter().map(|s| (*s).to_owned()).collect();
        cut[0].remove(30);
        let o = verify(&fx.strings(), &["--keys", &cut.join(" ")]);
        code(&o, 2);
        let t = text(&o);
        has(
            &o,
            "string 1 has 110 characters, `mk1` included, spaces and hyphens not counted",
        );
        let at = t
            .find("each string of an mk1 plate but its last has ")
            .expect("the lead")
            + "each string of an mk1 plate but its last has ".len();
        let n: usize = t[at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .expect("the length");
        let (last, rest) = strings.split_last().expect("strings");
        for s in rest {
            assert_eq!(s.chars().count(), n, "plate {i}: {t}");
        }
        assert!(last.chars().count() < n, "plate {i}");
        assert_eq!(
            strings[0].chars().count() - 1,
            110,
            "the cut string is one short"
        );
        let o = verify(&fx.strings(), &["--keys", &plate]);
        assert!(!text(&o).contains("cannot be corrected"), "{}", text(&o));
    }
}

/// Spec section 18 item 6's warning (architect P3 ruling).
const W6: &str = "warning: nothing on this card checks these seeds: a wrong seed or passphrase gives descriptors that find nothing; check with `mr verify MR1_CARD --network testnet --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, THESE_SEEDS), KEY_1, KEY_2 and so on a record or plate for each seat those seeds fill, one quoted value each";
