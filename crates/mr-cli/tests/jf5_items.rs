//! Journeys round 5 fix log (phase JF5, errata E55): the rows of the
//! journeys round 5 fix list (`/mnt/project-files/journeys/FIXLIST-r5.md`),
//! batch Q1 (Minors R5-3 … R5-9, less the items the build thread owns).
//! Each test is one TRACE row; the function name is the row's name.
//!
//! Every card is built from public test seeds (see `m11_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m12_common::*;
use m13a_common as c13;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::header::ChildLength;

// ---- R5-3: a pre-release (purpose 499) card and plate ----------------------

/// The vector cards that carry purpose number 0 and a non-minimal 270028.
const CARD_PURPOSE_0: &str = "mr1pq2zpqqqpqsgqpsgwzyxsted9mls9zydx";
const CARD_PURPOSE_NON_MINIMAL: &str = "mr1pq2zpq8k0vcspqsgqpsgwzyxvjrwsr3rn89ss";

#[test]
fn jf5_3_purpose_value_refusal_says_pre_release_remint() {
    // J1 N-4, J2 N1, J4 M1, J7 M-1: "purpose number 0: this version's cards
    // carry 270028" said nothing of a pre-release card or a re-mint.
    for verb in ["decode", "verify", "units"] {
        let o = mr(&[verb, CARD_PURPOSE_0, "--network", "testnet"]);
        code(&o, 2);
        has(
            &o,
            "purpose number 0: this version's cards carry 270028; a card a pre-release build minted at the provisional purpose number 499' reads this way",
        );
        has(&o, "re-mint it with this release");
        has(&o, "so move any funds with the old build first");
    }
}

#[test]
fn jf5_3_non_minimal_purpose_refusal_is_not_called_unwritten() {
    // J1 N-4, J7 M-1: a pre-release card whose purpose field reads as a
    // non-minimal varint was told "no release writes it", which is false.
    let o = mr(&["decode", CARD_PURPOSE_NON_MINIMAL, "--network", "testnet"]);
    code(&o, 2);
    has(&o, "the header's purpose number varint is not minimal; ");
    has(&o, "re-mint it with this release");
    lacks(&o, "no release writes it");
}

#[test]
fn jf5_3_repair_does_not_blame_the_engraving() {
    // J2 N1, J4 M1, J7 M-1: `repair` of a card that passes the checksum but
    // carries another purpose number said to check the engraving character
    // by character.
    for card in [CARD_PURPOSE_0, CARD_PURPOSE_NON_MINIMAL] {
        let o = mr(&["repair", card, "--network", "testnet"]);
        has(&o, "re-mint it with this release");
        lacks(&o, "character by character");
        lacks(&o, "against the engraving");
    }
}

/// A plate of seat `i` of `fx`'s owner at `path`, on the card's stub.
fn plate_at_path(fx: &Fx, i: u8, path: &str) -> String {
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(vec![fx.stub()], Some(seed.master_fingerprint()), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn jf5_3_plate_at_499_is_a_pre_release_plate() {
    // J4 M1, J7 M-1: a plate at m/499'/1'/0' was "perhaps a plate of an
    // earlier set". It is a pre-release plate: re-mint it.
    let fx = Fx::new(OH);
    let old = plate_at_path(&fx, 0, "m/499'/1'/0'");
    let s = fx.ms1(1);
    let note = "plate 1 is a plate of a pre-release build (purpose 499'): its path m/499'/1'/0' is seat @0's, but this release's paths begin 270028'; re-mint it with the `mk encode` line `mr create` prints for this seat (m/270028'/1'/0'), and give that plate";
    let o = mr(&args(
        "member",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--epoch",
            "0",
            "--slot",
            "0",
            "--height",
            "1000000",
            "--time",
            "1900000000",
            "--for-spend",
            "--seeds",
            &s,
            "--keys",
            &old,
        ],
    ));
    code(&o, 2);
    has(&o, note);
    lacks(&o, "perhaps a plate of an earlier set");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &s, "--keys", &old],
    ));
    code(&o, 2);
    has(&o, note);
    lacks(&o, "perhaps a plate of an earlier set");
}

// ---- R5-4: `verify --seat-lines` texts -------------------------------------

/// Seat `i`'s seat-key line of the OH card, as the kit notes print it.
fn line_of(fx: &Fx, i: u8, fingerprint: bool) -> String {
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    mr_codec::seatkey::line_text(
        i,
        &format!("letter {}", mr_codec::header::letter_char(i)),
        &format!("m/{}", fx.path(i)),
        &fx.xpub(i),
        fingerprint.then(|| seed.master_fingerprint()),
    )
}

fn verify_lines(seeds: &str, text: &str) -> std::process::Output {
    mr(&[
        "verify",
        "--network",
        "testnet",
        "--seeds",
        seeds,
        "--seat-lines",
        text,
    ])
}

/// A line's last xpub character changed (the base58 checksum fails).
fn xpub_typo(line: &str) -> String {
    let (head, tail) = line.split_once(", xpub ").expect("xpub");
    let (x, rest) = match tail.split_once(", fingerprint ") {
        Some((x, f)) => (x, format!(", fingerprint {f}")),
        None => (tail, String::new()),
    };
    let mut c: Vec<char> = x.chars().collect();
    let n = c.len() - 1;
    c[n] = if c[n] == '1' { '2' } else { '1' };
    format!("{head}, xpub {}{rest}", c.into_iter().collect::<String>())
}

#[test]
fn jf5_4b_seat_line_xpub_typo_names_the_xpub() {
    // J1 N-2, J2 N3, J4 M3, J7 M-6: one mistyped xpub character was "not a
    // seat-key line".
    let fx = Fx::new(OH);
    let bad = xpub_typo(&line_of(&fx, 1, true));
    let o = verify_lines(&fx.ms1(1), &format!("notes\n{bad}"));
    code(&o, 2);
    has(&o, "`--seat-lines` line 2: not a seat-key line");
    has(
        &o,
        "its xpub does not read (a character copied wrong; its checksum fails): compare it with the kit notes, character by character",
    );
    let xpub = fx.xpub(1).to_string();
    lacks(&o, &xpub[..xpub.len() - 1]);
}

#[test]
fn jf5_4b_seat_line_fingerprint_names_the_fingerprint() {
    let fx = Fx::new(OH);
    let l = line_of(&fx, 1, true);
    let (head, _) = l.split_once(", fingerprint ").unwrap();
    let o = verify_lines(&fx.ms1(1), &format!("{head}, fingerprint 6d4a"));
    code(&o, 2);
    has(&o, "`--seat-lines` line 1: not a seat-key line");
    has(
        &o,
        "its fingerprint is not 8 hex digits: compare it with the kit notes",
    );
}

#[test]
fn jf5_4b_seat_line_path_names_the_path() {
    let fx = Fx::new(OH);
    let l = line_of(&fx, 1, true).replace("m/270028'/1'/1'", "m/270028'/1'/zz-secret'");
    let o = verify_lines(&fx.ms1(1), &l);
    code(&o, 2);
    has(&o, "`--seat-lines` line 1: not a seat-key line");
    has(
        &o,
        "its origin path does not read: compare it with the kit notes",
    );
    lacks(&o, "zz-secret");
}

#[test]
fn jf5_4b_seat_line_seat_number_names_the_path_step() {
    let fx = Fx::new(OH);
    let l = line_of(&fx, 1, true).replace("seat @1", "seat @0");
    let o = verify_lines(&fx.ms1(1), &l);
    code(&o, 2);
    has(&o, "`--seat-lines` line 1: not a seat-key line");
    has(
        &o,
        "its seat number does not match its origin path (the path's last step, mod 32, is the seat): compare both with the kit notes",
    );
}

#[test]
fn jf5_4b_seat_lines_file_name_typo_is_named() {
    // J1 N-2, J2 N3: a mistyped file name gave only "no seat-key line
    // given".
    let fx = Fx::new(OH);
    let o = verify_lines(&fx.ms1(1), "jf5-no-such-kit-file.txt");
    code(&o, 2);
    has(
        &o,
        "no seat-key line given: `--seat-lines` names no file that exists here, and its value holds no line that begins \"seat key:\"; check the file name",
    );
    // Text with no seat-key line, given as the value itself.
    let o = verify_lines(&fx.ms1(1), "set id 0123\nnetwork: testnet");
    code(&o, 2);
    has(&o, "mr: no seat-key line given");
}

const NO_PASSPHRASE: &str = "check the seed words and its passphrase (no passphrase was given)";

#[test]
fn jf5_4c_fingerprint_refusal_gives_the_passphrase_step() {
    // J7 M-5: a passphrase-seed holder got no next step.
    let fx = Fx::new(OH);
    let wrong = seeds_arg(&[&other(1, "jf5-wrong")]);
    let o = verify_lines(&wrong, &line_of(&fx, 1, true));
    code(&o, 1);
    has(
        &o,
        "seat @1: no given seed of letter B has the line's fingerprint ",
    );
    has(
        &o,
        &format!("a wrong seed or passphrase, or a line copied wrong ({NO_PASSPHRASE})"),
    );
}

#[test]
fn jf5_4c_xpub_refusal_gives_the_passphrase_step() {
    let fx = Fx::new(OH);
    let wrong = seeds_arg(&[&other(1, "jf5-wrong")]);
    let o = verify_lines(&wrong, &line_of(&fx, 1, false));
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @1: seed 1 derives another xpub: a wrong seed or passphrase ({NO_PASSPHRASE}), a line copied wrong, or the card's key at this seat is not seed 1's (the card is wrong: deposit nothing to it)"
        ),
    );
}

#[test]
fn jf5_4c_wrong_kit_seed_refusal_gives_a_next_step() {
    // J7 N-4: the wrong kit's seed got "no given seed has this letter".
    let fx = Fx::new(OH);
    let o = verify_lines(&fx.ms1(0), &line_of(&fx, 1, true));
    code(&o, 2);
    has(&o, "seat @1, letter B: no given seed has this letter");
    has(
        &o,
        "give this kit's own seed for this letter (its ms1 plate is labelled B)",
    );
}

/// The kit notes' lines of kit `name` (the indented lines under `notes:`).
fn kit_notes(o: &std::process::Output, name: &str) -> Vec<String> {
    let ls = c13::lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{}", all(o)));
    let block: Vec<&String> = ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  "))
        .collect();
    let n = block
        .iter()
        .position(|l| l.as_str() == "  notes:")
        .expect("notes");
    block[n + 1..]
        .iter()
        .filter(|l| l.starts_with("    "))
        .map(|l| l[4..].to_owned())
        .collect()
}

/// A hot-seat card: bob (heir C, hot) holds the hot child of seed A at @1.
fn hot_heir_run() -> std::process::Output {
    c13::Cr::new(
        "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})",
    )
    .with(&["--delta-blocks", "52560"])
    .roles(&["alice=creator:A", "bob=heir:C,hot"])
    .hot_seat(1)
    .seeds_of(&[0, 2])
    .with(&["--hot", "@1", "--hot-child", "A:24", "--first-hot-child", "A"])
    .run_in("Alice's phone\n")
}

#[test]
fn jf5_4d_hot_seat_line_without_the_child_names_the_hot_child() {
    // J6 F6: "seat @1, letter L: no given seed has this letter" did not say
    // that seat @1 is the hot child.
    let o = hot_heir_run();
    c13::ok(&o);
    let lines: Vec<String> = kit_notes(&o, "bob")
        .into_iter()
        .filter(|l| l.starts_with("seat key: "))
        .collect();
    assert_eq!(lines.len(), 2, "{lines:#?}");
    let seeds = seeds_arg(&[&SeedSpec::tag(2, c13::TAG)]);
    let v = verify_lines(&seeds, &lines.join("\n"));
    code(&v, 2);
    has(&v, "seat @1, letter ");
    has(&v, ": no given seed has this letter");
    has(
        &v,
        "seat @1 is a hot child: give the hot child's own words (from its ms1 plate in your kit), not its parent seed's",
    );
}

#[test]
fn jf5_4e_network_refusal_names_the_notes_network_line() {
    // J3 N2: an executor-mode heir has no card; the network is on the kit's
    // `network:` line.
    let fx = Fx::new(OH);
    let o = mr(&[
        "verify",
        "--seeds",
        &fx.ms1(1),
        "--seat-lines",
        &line_of(&fx, 1, true),
    ]);
    code(&o, 8);
    has(
        &o,
        "give the network of the kit's card (a kit with no card, an executor-mode heir's, names it on its `network:` line)",
    );
}

// ---- R5-5: `create` without `--network testnet` ---------------------------

#[test]
fn jf5_5_create_other_coin_keys_say_rerun_with_network() {
    // J1 M-1: `create` defaults to mainnet; given test-network records it
    // said "export the key at m/270028'/0'/0'" and never named `--network`.
    let mut c = c13::Cr::preset("owner-heir");
    c.tip = (900_000, 1_749_571_767);
    let mut a = c.args();
    let k = a.iter().position(|x| x == "--network").unwrap();
    a.drain(k..k + 2);
    let o = mr(&a);
    code(&o, 2);
    // mr-batch-2 item 8 (spec §4 *Admission*): the lead names each branch's
    // tip and the re-export.
    has(
        &o,
        "every key is at its seat's path on a test network: if this card is for one, rerun with `--network signet`, `--network testnet` or `--network regtest` and that network's tip in `--height` and `--time`; if not, export each key again at the seat's path this line names for it; ",
    );
    // The lead says it once; the keys do not repeat it (review r1 N6).
    lacks(&o, "it is this seat's path");
    // The other way round: mainnet records on a test network.
    let mut m = c13::Cr::preset("owner-heir");
    m.network = Network::Main;
    let mut a = m.args();
    let k = a.iter().position(|x| x == "--network").unwrap();
    a[k + 1] = "testnet".to_owned();
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "every key is at its seat's path on mainnet: if this card is for mainnet, rerun with `--network main` and a mainnet tip in `--height` and `--time`; if not, export each key again at the seat's path this line names for it; ",
    );
}

// ---- R5-6: the cheap hot wallet's sweep line -------------------------------

const DEV: &str = "Alice's phone\n";

/// The owner-heir hot card (seat @0 the hot child of seed A, which fills no
/// seat), every seat at round `round`; seed A given with `passphrase`.
fn hot_cr(round: u32, passphrase: &str) -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    for j in 0..2 {
        c.rounds.insert(j, round);
    }
    if !passphrase.is_empty() {
        c = c.with(&["--passphrase", "1=-"]);
    }
    c
}

/// The compromised run: a first card (seed A with `pw`), then a second set on
/// round 1 given the first as `--sibling` and `--compromised`; its output and
/// the first card's strings and set id.
fn compromised_run(pw: &str) -> (std::process::Output, Vec<String>, String) {
    let stdin = if pw.is_empty() {
        DEV.to_owned()
    } else {
        format!("{pw}\n{pw}\n{pw}\n{DEV}")
    };
    let o = hot_cr(0, pw)
        .with(&["--first-hot-child", "A"])
        .run_in(&stdin);
    c13::ok(&o);
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let card = c13::card_strings(&o);
    let mut c = hot_cr(1, pw);
    c.sibling = vec![
        "--sibling".into(),
        card.join(" "),
        "--compromised".into(),
        id.clone(),
    ];
    let o = c.run_in(&stdin);
    c13::ok(&o);
    (o, card, id)
}

#[test]
fn jf5_6a_passphrase_parent_gets_the_child_route() {
    // J6 F1: `mr export … --seeds "SEED_A" --next 0:A/24/0:86:0` exits 1 for a
    // passphrase-protected parent (export takes no passphrase); the route
    // that works gives the child's words and `--child 1=A/24/0`.
    let (o, card, id) = compromised_run("jf5-parent-pw");
    let l = c13::line_starting(
        &o,
        &format!("set {id} is compromised: move every funded member"),
    );
    // Spec PR 43 (journeys r5 R5-6(b), review r164 M-3), which supersedes
    // E55 R5-6 (a), (b) by agreement: the child route always, MR1_CARD glossed.
    assert!(l.contains("--seeds - --child 1=A/24/0 "), "{l}");
    assert!(!l.contains("SEED_A"), "{l}");
    assert!(
        l.contains("HOT_CHILD_WORDS the lost child's own words, re-derived from seed A with its passphrase, if it has one, by BIP 85 at m/83696968'/39'/0'/24'/0' on a clean signer, never taken from the lost device's backup (§7a)"),
        "{l}"
    );
    // It runs once its capitals are filled.
    let child = SeedSpec::with_passphrase(0, c13::TAG, "jf5-parent-pw")
        .seed()
        .unwrap()
        .bip85_child(ChildLength::Words24, 0)
        .unwrap();
    let words = child.words_text().to_string();
    let cmd = l
        .split("see what it holds with `")
        .nth(1)
        .unwrap()
        .split('`')
        .next()
        .unwrap()
        .to_owned();
    let (h, t) = TIP;
    let mut a: Vec<String> = Vec::new();
    for w in cmd.split(' ').skip(1) {
        match w {
            "MR1_CARD" => a.extend(card.iter().cloned()),
            "\"HOT_CHILD_WORDS\"" => a.push(words.clone()),
            "-" if a.last().map(String::as_str) == Some("--seeds") => a.push(words.clone()),
            "HEIGHT" => a.push(h.to_string()),
            "TIME" => a.push(t.to_string()),
            w => a.push(w.trim_matches('"').to_owned()),
        }
    }
    let r = mr(&a);
    code(&r, 0);
    has(&r, "entry A/24/0:86:0");
}

#[test]
fn jf5_6a_member_given_the_child_gets_the_child_route() {
    // J6 F1: in `member`, a run given the child's own words printed
    // `--seeds "SEED_A"`.
    let fx = hot_fx();
    // Seat 3 is child 24/0 of seed A: its own words, not the parent.
    let s = [3usize, 1, 2]
        .iter()
        .map(|&i| {
            let spec = &fx.owners[i];
            if spec.0.matches('/').count() == 3 {
                spec.words().expect("words").to_string()
            } else {
                seeds_arg(&[spec])
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    let o = {
        let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
        let tip = tip_args();
        rest.extend(tip.iter().map(String::as_str));
        let p0 = fx.plate(0);
        rest.extend(["--seeds", &s, "--keys", &p0, "--compromised", "--for-spend"]);
        mr(&args("member", &fx.strings(), &rest))
    };
    code(&o, 0);
    let l = all(&o)
        .lines()
        .find(|l| l.starts_with("the cheap hot wallet A/24/0:86:0: the thief can drain it at once"))
        .unwrap_or_else(|| panic!("no cheap hot wallet line:\n{}", all(&o)))
        .to_owned();
    // Spec PR 43 (journeys r5 R5-6(b), review r164 M-3), which supersedes
    // E55 R5-6 (a), (b) by agreement: the child route always, MR1_CARD glossed.
    assert!(l.contains("--seeds - --child 1=A/24/0 "), "{l}");
    assert!(!l.contains("SEED_A"), "{l}");
}

#[test]
fn jf5_6b_create_line_fills_the_network_and_names_the_card() {
    // J6 F3: `--network NETWORK` for a value the run knows, and "MR1_CARD"
    // never said it is the compromised card.
    let (o, _card, id) = compromised_run("");
    let l = c13::line_starting(
        &o,
        &format!("set {id} is compromised: move every funded member"),
    );
    assert!(l.contains(" --network testnet "), "{l}");
    assert!(!l.contains("NETWORK"), "{l}");
    // Spec PR 43 (journeys r5 R5-6(b), review r164 M-3), which supersedes
    // E55 R5-6 (a), (b) by agreement: the child route always, MR1_CARD glossed.
    assert!(
        l.contains(&format!(
            "MR1_CARD being the strings of compromised set {id}'s card"
        )),
        "{l}"
    );
    assert!(l.contains("--seeds -"), "{l}");
}

#[test]
fn jf5_6b_member_line_fills_the_card_network_and_tip() {
    // J6 F3: `member --for-spend`'s runbook printed the card and the tip
    // elsewhere but placeholders in its cheap wallet line.
    let fx = hot_fx();
    let s = seeds(&fx, &[0, 1, 2]);
    let mut rest: Vec<&str> = vec!["--network", "testnet", "--epoch", "0", "--slot", "0"];
    let tip = tip_args();
    rest.extend(tip.iter().map(String::as_str));
    rest.extend(["--seeds", &s, "--compromised", "--for-spend"]);
    let o = mr(&args("member", &fx.strings(), &rest));
    code(&o, 0);
    let l = all(&o)
        .lines()
        .find(|l| l.starts_with("the cheap hot wallet A/24/0:86:0: the thief can drain it at once"))
        .unwrap_or_else(|| panic!("no cheap hot wallet line:\n{}", all(&o)))
        .to_owned();
    // Spec PR 43 (journeys r5 R5-6(b), review r164 M-3), which supersedes
    // E55 R5-6 (a), (b) by agreement: the child route always, MR1_CARD glossed.
    // The network and tip are filled in; the card is MR1_CARD, glossed.
    let id = fx.card().set_id().to_hex();
    assert!(
        l.contains(&format!(
            "`mr export MR1_CARD --network testnet --seeds - --child 1=A/24/0 --height {} --time {} --next 0:A/24/0:86:0` (at its seeds prompt, HOT_CHILD_WORDS), MR1_CARD being the strings of compromised set {id}'s card",
            TIP.0, TIP.1
        )),
        "{l}"
    );
    for cap in ["NETWORK", "HEIGHT", "TIME"] {
        assert!(!l.contains(cap), "{cap} in {l}");
    }
}

#[test]
fn jf5_6c_two_compromised_sets_on_one_device_name_the_wallet_once() {
    // J6 F4: `--hot-on` makes two sets share child 24/0; the cheap wallet
    // was named twice.
    let dev = DEV;
    let first = |round: u32| {
        let o = hot_cr(round, "")
            .with(&["--first-hot-child", "A"])
            .run_in(dev);
        c13::ok(&o);
        (
            c13::line_starting(&o, "set id: ")
                .trim_start_matches("set id: ")
                .to_owned(),
            c13::card_strings(&o).join(" "),
        )
    };
    let (id1, card1) = first(0);
    // A second set on the same device (`--hot-on`), its own round.
    let mut c = hot_cr(1, "");
    c.sibling = vec![
        "--sibling".into(),
        card1.clone(),
        "--hot-on".into(),
        id1.clone(),
    ];
    let o = c.run_in(dev);
    c13::ok(&o);
    let id2 = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let card2 = c13::card_strings(&o).join(" ");
    let mut c = hot_cr(2, "");
    c.sibling = vec![
        "--sibling".into(),
        card1,
        "--sibling".into(),
        card2,
        "--compromised".into(),
        id1.clone(),
        "--compromised".into(),
        id2.clone(),
    ];
    let o = c.run_in(dev);
    c13::ok(&o);
    let n = all(&o)
        .lines()
        .filter(|l| l.contains("the thief can drain the cheap hot wallet A/24/0:86:0 at once"))
        .count();
    assert_eq!(n, 1, "{}", all(&o));
    // Both sets are still named compromised.
    for id in [&id1, &id2] {
        c13::line_starting(
            &o,
            &format!("set {id} is compromised: move every funded member"),
        );
    }
}

// ---- R5-7: a forgotten passphrase a given card proves ----------------------

#[test]
fn jf5_7_forgotten_hot_parent_passphrase_leads_with_the_hot_child() {
    // J6 F2: seed A given without the passphrase its cold card proves it has;
    // the only warning was the letter collision, with the passphrase hint at
    // its tail. It leads with the hot child.
    let mut cold = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"]);
    cold.owners[0] = SeedSpec::with_passphrase(0, c13::TAG, "jf5-pass");
    cold.rounds.insert(0, 1);
    cold.rounds.insert(1, 1);
    let o = cold.run();
    c13::ok(&o);
    let id = c13::line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    let sibling = c13::card_strings(&o).join(" ");
    let fp = SeedSpec::with_passphrase(0, c13::TAG, "jf5-pass")
        .seed()
        .unwrap()
        .master_fingerprint();
    let mut hot = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    hot.sibling = vec!["--sibling".into(), sibling];
    let o = hot.run_in(DEV);
    c13::ok(&o);
    let w = err_lines_of(&o)
        .into_iter()
        .find(|l| l.starts_with("warning: hot child 24/"))
        .unwrap_or_else(|| panic!("no hot-child warning:\n{}", all(&o)));
    assert!(
        w.contains(&format!(
            " is derived from seed 1 with no passphrase, but set {id}'s seat @0 has letter A with fingerprint {fp}: if that is seed 1, its passphrase is missing, and this child is the child of seed 1 with no passphrase, which its words, as printed, spend: anyone holding seed 1's words or plate can now derive this child without the passphrase; rerunning with `--passphrase 1=-` gives the child of seed 1 with its passphrase, a child the passphrase guards"
        )),
        "{w}"
    );
    // Spec PR 49 (6): no "stop" in a run that exits 0.
    assert!(!w.contains("stop"), "{w}");
    // The spec's letter line (a seed that fills no seat) follows, unchanged,
    // and the hot-child line leads.
    let all_lines = err_lines_of(&o);
    let hot_at = all_lines
        .iter()
        .position(|l| l.starts_with("warning: hot child 24/"))
        .unwrap();
    let letter_at = all_lines
        .iter()
        .position(|l| l.starts_with("warning: seed 1 has letter A, as set "))
        .expect("the letter line");
    assert!(hot_at < letter_at, "{all_lines:#?}");
}

fn err_lines_of(o: &std::process::Output) -> Vec<String> {
    c13::err_lines(o)
}

// ---- R5-8 (b): the re-mint note and seed-tied consents ---------------------

#[test]
fn jf5_8b_remint_note_omits_seed_tied_consents() {
    // J7 M-3: `--accept-12-word 2` / `--accept-seed-language 1` by position
    // made a keys-only re-mint fail; they shape no byte of the card.
    let english = mr_codec::seeds::SeedLanguage::English;
    let s0 = c13::seed_in(0, c13::TAG, 16, english, "");
    let s1 = c13::seed_in(1, c13::TAG, 16, english, "");
    let mut c = c13::Cr::preset("owner-heir");
    for (i, s) in [(0u32, &s0), (1, &s1)] {
        let path = c.path(i);
        c.record_over.insert(i, c13::record_of(s, &path, c.network));
        c.letter_over.insert(i, (b'A' + s.letter()) as char);
    }
    let (p0, p1) = (s0.words_text().to_string(), s1.words_text().to_string());
    let o = c
        .with(&[
            "--seeds",
            &p0,
            "--seeds",
            &p1,
            "--accept-12-word",
            "1",
            "--accept-12-word",
            "2",
        ])
        .run();
    c13::ok(&o);
    let note: Vec<String> = c13::lines(&o)
        .into_iter()
        .filter(|l| l.contains("mr create"))
        .filter(|l| l.contains("--delta-blocks") || l.contains("--role"))
        .collect();
    assert!(!note.is_empty(), "no re-mint note in:\n{}", all(&o));
    for l in &note {
        assert!(!l.contains("--accept-12-word"), "{l}");
        assert!(!l.contains("--accept-seed-language"), "{l}");
    }
}

// ---- R5-9: unquoted mk1 plates in groups of 1 or 2 -------------------------

fn groups_of(s: &str, n: usize) -> Vec<String> {
    s.as_bytes()
        .chunks(n)
        .map(|c| std::str::from_utf8(c).unwrap().to_owned())
        .collect()
}

/// `verify` of the OH card with seat 0 and 1's plates typed unquoted: each
/// string of each plate split into groups of `n`, every group its own value.
fn verify_unquoted(n: usize) -> std::process::Output {
    let fx = Fx::new(OH);
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    for i in 0..2u8 {
        for s in fx.plate(i).split(' ') {
            a.extend(groups_of(s, n));
        }
    }
    mr(&a)
}

#[test]
fn jf5_9_unquoted_plate_in_groups_of_two_is_read() {
    // J3 M1, J4 N6: `mk 1q px …` typed unquoted was "neither an mk1 plate
    // nor a record".
    let o = verify_unquoted(2);
    code(&o, 0);
    has(&o, "verify: passed");
}

#[test]
fn jf5_9_unquoted_plate_in_groups_of_one_is_read() {
    // J3 M1: `m k 1 q p …` typed unquoted.
    let o = verify_unquoted(1);
    code(&o, 0);
    has(&o, "verify: passed");
}

// ---- batch Q2 (R5-10, R5-11, R5-13, R5-14, R5-15, Nits) --------------------

/// A new card with seat @1 at round 1, and the first round's plate of that
/// seat on the new card's stub (as `jf4_items::replaced_seat`).
fn replaced_seat() -> (c13::Cr, Vec<String>, String) {
    let old = c13::Cr::preset("owner-heir");
    let mut new = c13::Cr::preset("owner-heir");
    new.rounds.insert(1, 1);
    let o = new.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let cd = mr_codec::chunked::decode_strings(&card, Network::Testnet).expect("card");
    let stub = mr_codec::plates::card_stub(cd.descriptor()).expect("stub");
    let seed = old.owners[1].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = old.path(1).parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let kc = mk_codec::KeyCard::new(vec![stub], Some(seed.master_fingerprint()), path, xpub);
    let plate = mk_codec::encode(&kc).expect("mk1").join(" ");
    (new, card, plate)
}

// ---- R5-10: export's stdout carries the earlier-set note -------------------

#[test]
fn jf5_10_export_stdout_names_the_earlier_set_plate() {
    // J7 M-4: the earlier-set text was on stderr only; the stdout line (and
    // the heir file, which holds stdout) said "set aside (above)" of
    // nothing it holds.
    let (c, card, stale) = replaced_seat();
    let s = ms1_of(&c.owners[0]);
    let mut a = args("export", &card, &[]);
    a.extend(
        ["--network", "testnet", "--seeds", &s, "--keys", &stale]
            .iter()
            .map(|x| (*x).to_owned()),
    );
    a.extend(tip_args());
    let o = mr(&a);
    let so = out(&o).replace("\r\n", "\n");
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let note = format!(
        "plate 1 is a plate of an earlier set: its path m/{p}'/1'/1' is seat @1's in round 0, and this card's seat @1 is at round 1 (m/{p}'/1'/33')"
    );
    assert!(so.contains(&note), "stdout:\n{so}");
}

// ---- R5-11: member and address warn of a record at no seat's path ----------

/// Seat 1's device record at `path` (a path no seat of the OH card has).
fn record_at(fx: &Fx, i: u8, path: &str) -> String {
    let seed = fx.owners[usize::from(i)].seed().expect("seed");
    let p: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&p, fx.network).expect("xpub");
    format!(
        "[{}/{}]{xpub}",
        seed.master_fingerprint(),
        path.trim_start_matches("m/")
    )
}

#[test]
fn jf5_11_member_and_address_warn_of_a_record_at_no_seat() {
    // J4 M2: `verify` printed "record at …: no seat of this card"; `member`
    // and `address` accepted the run with no word, so a co-signer believed
    // his record confirmed a seat it never touched.
    let fx = Fx::new(OH);
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let rec = record_at(&fx, 1, &format!("m/{p}'/1'/97'"));
    let s = fx.ms1(1);
    let want = format!("record at m/{p}'/1'/97': no seat of this card");
    for verb in ["verify", "member", "address"] {
        let o = run_read(
            verb,
            &fx.strings(),
            &[
                "--seeds",
                &s,
                "--keys",
                &fx.plate(0),
                &rec,
                "--seat-check",
                &fx.seat_check(0),
            ],
        );
        code(&o, 0);
        has(&o, &want);
    }
}

/// `mr <verb> <card> <rest>` as `jf4_items::run_read`.
fn run_read(verb: &str, card: &[String], tail: &[&str]) -> std::process::Output {
    let mut v = vec!["--network".to_owned(), "testnet".to_owned()];
    if verb != "verify" {
        v.extend(["--epoch", "0", "--slot", "0"].map(str::to_owned));
        v.extend(tip_args());
    }
    if verb == "address" {
        v.extend(["--index", "0"].map(str::to_owned));
    }
    v.extend(tail.iter().map(|s| (*s).to_owned()));
    let r: Vec<&str> = v.iter().map(String::as_str).collect();
    mr(&args(verb, card, &r))
}

// ---- R5-13: an open row's refusal does not send the user to `mr current` ---

#[test]
fn jf5_13_open_row_refusal_names_no_current_line() {
    // J5 M1: the open row's own lock refusal ended "take its epoch from `mr
    // current …`", which answers the same refused epoch: a loop.
    let fx = Fx::new(OH).rows(&["keep open"]);
    let all: Vec<usize> = (0..2).collect();
    let sd = seeds(&fx, &all);
    let mut a = args("address", &fx.strings(), &["--network", "testnet"]);
    a.extend(tip_args());
    a.extend(
        [
            "--epoch", "0", "--slot", "1", "--index", "0", "--seeds", &sd,
        ]
        .iter()
        .map(|x| (*x).to_owned()),
    );
    let o = mr(&a);
    code(&o, 8);
    let e = err(&o);
    assert!(e.contains("override: --open-slot"), "{e}");
    assert!(
        !e.contains("FIXED or ETERNAL is not stored on this card:"),
        "{e}"
    );
    assert!(!e.contains("mr current"), "{e}");
}

// ---- R5-14: a --witness-descriptor of another template ---------------------

#[test]
fn jf5_14_witness_descriptor_of_another_template_is_named() {
    // J5 M2: a witness descriptor whose template differs (a lock off by one)
    // was told "a new md1 card or `create` on a new account"; `--witness-md1`
    // of another template was told it is another wallet's card.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    let good = u.wallet_descriptor(false);
    let body = good.split('#').next().unwrap();
    let at = body.find("after(").expect("a lock") + "after(".len();
    let end = at + body[at..].find(')').unwrap();
    let n: u64 = body[at..end].parse().expect("lock");
    let bad = format!("{}{}{}", &body[..at], n + 1, &body[end..]);
    u.witness = m13b_common::W::Raw(vec!["--witness-descriptor".into(), bad]);
    let o = u.run();
    code(&o, 1);
    has(
        &o,
        "witnessed seating another template; the rule's seating @0=record 1 @1=record 2; `--witness-descriptor` is another wallet's descriptor (its template differs from the md1 card's): give this wallet's descriptor",
    );
    lacks(&o, "create` on a new account");
    // The same witness with the right lock is accepted.
    u.witness = m13b_common::W::Descriptor { change: false };
    code(&u.run(), 0);
}

// ---- R5-15: upgrade sibling texts -----------------------------------------

#[test]
fn jf5_15a_bare_copy_with_unbound_sibling_keys_says_bind() {
    // J5 M4: a fingerprint-less copy of the md1 being upgraded, with
    // `--sibling-keys` given unbound, was refused "one key on two cards …
    // the fix is `create` on a new account"; bound with `@i=` it works.
    let mut u = m13b_common::Up::new(m13b_common::OH);
    u.paths = m13b_common::Paths::SharedAt("m/48'/1'/7'/2'".parse().unwrap());
    // Letters typed at one path (errata E-LTR-1).
    u = u.accept_letters();
    let mut bare = u.clone();
    bare.md1_fps = false;
    let id = {
        let d = bare.descriptor();
        let t = if d.is_wallet_policy() {
            m13b_common::policy_id(&d)
        } else {
            m13b_common::template_id(&d)
        };
        t[..8].to_owned()
    };
    let mut run = u.clone();
    run.sibling = vec![
        "--sibling".into(),
        bare.md1().join(" "),
        "--sibling-keys".into(),
        u.record(1),
        u.record(0),
    ];
    let o = run.run_in("Alice's phone\n");
    code(&o, 2);
    has(
        &o,
        &format!(
            "`--sibling` md1 {id} has the md1 being upgraded's template and origin paths and declares no fingerprints, and its `--sibling-keys` fill its seats @0 and @1 at m/48'/1'/7'/2' unbound, so nothing tells it from another wallet with those keys in other seats: leave the card out, or {POINTER}"
        ),
    );
    lacks(&o, "create` on a new account");
}

#[test]
fn jf5_15b_every_kit_move_names_an_md1_plainly() {
    // J5 M4: "mark the old ones 'old set md1 a235ee75 at m/48'/1'/1'/2''"
    // said "set" of an md1 and nested the path's apostrophes in single
    // quotes.
    let mut a = m13b_common::Up::new(c13::OH);
    a.paths = m13b_common::Paths::Shared;
    let mut c = c13::Cr::new(c13::OH).with(&["--delta-blocks", "52560"]);
    c.sibling = vec!["--sibling".into(), a.md1().join(" ")];
    let o = c.run();
    code(&o, 0);
    let t = all(&o).replace("\r\n", "\n");
    let line = t
        .lines()
        .find(|l| l.contains("write the new set id and digest lines"))
        .expect("the every-kit line");
    assert!(!line.contains("old set md1"), "{line}");
    assert!(!line.contains("'old md1"), "{line}");
    // An md1 kit has no set lines to mark (errata E56 "Nits batch B").
    assert!(line.contains("mark the old md1 card \"old md1 "), "{line}");
    assert!(line.ends_with("\" while the old card stays"), "{line}");
}

// ---- Nits ------------------------------------------------------------------

/// `[fingerprint/path]xpub` of the stale (round 0) seat @1 record, and its
/// plate, on the new card of `replaced_seat`.
fn stale_record() -> String {
    let old = c13::Cr::preset("owner-heir");
    old.record(1)
}

#[test]
fn jf5_n_reorder_slot_is_named_once_in_a_kit_line() {
    // J2 N6, J4 N3, J5 N5: "a hand-out needs `--reorder-slot` … a later
    // epoch is checked at hand-out, which may then need `--reorder-slot`".
    const LONG_SLEEP: &str =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))";
    let f = scratch("jf5_reorder_row", "keep keep shift:+1\n");
    let o = c13::Cr::new(LONG_SLEEP)
        .table(&["--slots", &f])
        .with(&[
            "--delta-blocks",
            "52560",
            "--accept-set-end",
            "--reorder-slot",
        ])
        .run();
    code(&o, 0);
    let notes = out(&o).replace("\r\n", "\n");
    let l = notes
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("slot 1: a hand-out needs"))
        .unwrap_or_else(|| panic!("{notes}"));
    assert_eq!(
        l,
        "slot 1: a hand-out needs `--reorder-slot`, which the card does not record, checked to epoch 18; a later epoch is checked at hand-out"
    );
}

#[test]
fn jf5_n_heir_card_refusals_list_the_role_names() {
    // J1 N-3: "names no heir role" and "the executor names no helper role"
    // listed no names; the roles are printed on every kit already. W-14
    // stage 2 (errata E62 item 3): an executor role without letters is a
    // helper's like.
    let run = |vals: &[&str]| {
        let mut c = c13::Cr::new(c13::MULTI).roles(&[
            "alice=creator:A,B",
            "bob=heir:C",
            "carol=helper",
            "dave=cosigner:A",
        ]);
        for v in vals {
            c = c.with(&["--heir-card", v]);
        }
        c.run_in("")
    };
    let o = run(&["bobb=open"]);
    code(&o, 2);
    has(
        &o,
        "mr: `--heir-card` value 1: names no heir role (heir roles: bob)",
    );
    let o = run(&["bob=executor:dave"]);
    code(&o, 2);
    has(
        &o,
        "mr: `--heir-card` value 1: the executor names no helper role and no executor role without letters (helper roles and executor roles without letters: carol)",
    );
    // No such role at all.
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B,C"])
        .with(&["--heir-card", "bob=open"])
        .run_in("");
    code(&o, 2);
    has(
        &o,
        "mr: `--heir-card` value 1: names no heir role (the run declares no heir role)",
    );
}

#[test]
fn jf5_n_stub_line_is_not_a_runnable_looking_command() {
    // J1 N-7: "(0, 0) stub: S (`mk encode --policy-id-stub S`)" fails when
    // run (mk wants --xpub and --origin-path too).
    let fx = Fx::new(OH);
    let o = mr(&args("decode", &fx.strings(), &["--network", "testnet"]));
    code(&o, 0);
    let stub = mr_codec::plates::stub_hex(&fx.stub());
    has(
        &o,
        &format!("(0, 0) stub: {stub} (the `--policy-id-stub {stub}` of every `mk encode` line)"),
    );
    lacks(&o, "(`mk encode --policy-id-stub");
    let o = c13::Cr::preset("owner-heir").run();
    code(&o, 0);
    has(&o, "(the `--policy-id-stub ");
    lacks(&o, "(`mk encode --policy-id-stub");
}

#[test]
fn jf5_n_two_card_export_names_the_card_of_a_set_aside_plate() {
    // J1 N-8: "warning: plate at …: no seat of this card" twice, for two
    // cards, naming neither.
    let one = Fx::new(OH);
    let two = Fx::new(OH).rows(&["keep open"]);
    let d1 = one.card().digest().to_hex()[..8].to_owned();
    let d2 = two.card().digest().to_hex()[..8].to_owned();
    let p = mr_codec::layout::PURPOSE_NUMBER;
    // A stranger's plate at a path no seat has, of no earlier round and
    // with no fingerprint the cards declare.
    let mut other = Fx::new(OH);
    other.owners[0] = SeedSpec::tag(0, "jf5-n8");
    let stray = plate_at_path(&other, 0, &format!("m/{p}'/2'/5'"));
    let mut rest: Vec<String> = vec!["--card".into(), two.strings().join(" "), "--keys".into()];
    rest.push(stray);
    let v: Vec<&str> = rest.iter().map(String::as_str).collect();
    let o = export_tip(&one, &v);
    let e = err(&o).replace("\r\n", "\n");
    let want = format!("m/{p}'/2'/5': no seat of this card");
    assert!(
        e.contains(&format!("warning: card 1 [{d1}]: plate at {want}")),
        "{e}"
    );
    assert!(
        e.contains(&format!("warning: card 2 [{d2}]: plate at {want}")),
        "{e}"
    );
    // One card: no prefix.
    let o = export_tip(
        &one,
        &[
            "--keys",
            &plate_at_path(&other, 0, &format!("m/{p}'/2'/5'")),
        ],
    );
    assert!(
        err(&o).contains(&format!("warning: plate at {want}")),
        "{}",
        err(&o)
    );
}

#[test]
fn jf5_n_spend_line_seeds_are_in_given_order() {
    // J3 N1: the spend line listed seeds in seat order ("GIVEN_SEED_2,
    // GIVEN_SEED_1"), which reads as a typo beside the `--seeds` order.
    let fx = Fx::new(OH);
    let s = seeds(&fx, &[1, 0]);
    let o = export_tip(&fx, &["--seeds", &s, "--no-child-discovery"]);
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let cmd = t
        .lines()
        .find(|l| l.starts_with("mr member "))
        .unwrap_or_else(|| panic!("{t}"));
    assert!(cmd.ends_with("--seeds -"), "{cmd}");
    let head = t
        .lines()
        .find(|l| l.starts_with("spend line of "))
        .unwrap_or_else(|| panic!("{t}"));
    let (a, b) = (head.find("GIVEN_SEED_1"), head.find("GIVEN_SEED_2"));
    assert!(a.is_some() && b.is_some() && a < b, "{head}");
}

#[test]
fn jf5_n_record_of_another_set_asks_for_a_plate() {
    // J4 N1: member/address told a record of an earlier set "give this
    // set's record", but a record supplies no key there.
    let (c, card, _) = replaced_seat();
    let s = ms1_of(&c.owners[0]);
    let rec = stale_record();
    for verb in ["member", "address"] {
        let o = run_read(verb, &card, &["--seeds", &s, "--keys", &rec]);
        code(&o, 2);
        has(
            &o,
            "give this set's plate (a record only confirms a seed here)",
        );
        lacks(&o, "give this set's record");
    }
}

#[test]
fn jf5_n_one_confirmation_is_singular() {
    // J4 N4: "at least 1 confirmations".
    let fx = Fx::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(1))))");
    let s = fx.ms1(1);
    let o = run_read(
        "member",
        &fx.strings(),
        &["--for-spend", "--seeds", &s, "--keys", &fx.plate(0)],
    );
    code(&o, 0);
    has(&o, "at least 1 confirmation, counting");
    lacks(&o, "1 confirmations");
}

#[test]
fn jf5_n_network_note_names_a_record() {
    // J4 N8: "these plates are for mainnet" of a device record.
    let fx = Fx::new(OH);
    let main = Fx::new(OH).network(Network::Main);
    let s = fx.ms1(1);
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &main.record(1),
        ],
    ));
    // Plate 1 seats @0 on testnet: the record is the odd key, and a rerun on
    // mainnet would break the plate (errata E56 R6-3).
    has(
        &o,
        "this record is for mainnet, while the other keys are on a test network: keep `--network` as it is, and export it again at the seat's path on a test network",
    );
    lacks(&o, "these plates are for mainnet");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            &main.plate(1),
        ],
    ));
    has(
        &o,
        "this plate is for mainnet, while the other keys are on a test network: keep `--network` as it is, and export it again at the seat's path on a test network",
    );
    // With nothing else seated, the spec's note stands (one plate, plural).
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &s,
            "--keys",
            &main.plate(1),
        ],
    ));
    has(
        &o,
        "these plates are for mainnet; rerun with `--network main`",
    );
}

#[test]
fn jf5_n_reorder_refusal_names_the_check_cap() {
    // J5 N4: "epochs 0-22" read as the whole range; 22 is only the cap.
    const LONG_SLEEP: &str =
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(10000)),and_v(v:pkh(@2),after(1260000)))))";
    let f = scratch("jf5_reorder_refuse", "keep keep shift:+1\n");
    let o = c13::Cr::new(LONG_SLEEP)
        .table(&["--slots", &f])
        .with(&["--delta-blocks", "52560", "--accept-set-end"])
        .run();
    code(&o, 8);
    let e = err(&o);
    assert!(
        e.contains("epochs 0-18 (checked to epoch 18)") || e.contains("(checked to epoch 18)"),
        "{e}"
    );
}

#[test]
fn jf5_n_tip_refusal_leads_with_the_disagreement() {
    // J5 N6: a mainnet tip refusal's headline was the tip echo.
    let fx = Fx::new(OH).network(Network::Main);
    let o = mr(&args(
        "current",
        &fx.strings(),
        &[
            "--network",
            "main",
            "--height",
            "916000",
            "--time",
            "1700000000",
            "--lead",
            "30",
        ],
    ));
    code(&o, 8);
    let e = err(&o).replace("\r\n", "\n");
    assert!(
        e.starts_with("mr: tip height 916,000 and time 1,700,000,000"),
        "{e}"
    );
    assert!(e.contains("tip = 916,000"), "{e}");
}

/// The first hot child's set (S1 of the jf rows): its strings, set id and
/// card digest.
fn mint_s1() -> (String, String, String) {
    let o = oh_hot(0)
        .with(&["--first-hot-child", "A"])
        .run_in("Alice's phone\n");
    c13::ok(&o);
    let id = c13::line_starting(&o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned();
    let digest = c13::line_starting(&o, "card digest: ")
        .trim_start_matches("card digest: ")
        .to_owned();
    (c13::card_strings(&o).join(" "), id, digest)
}

fn oh_hot(r: u32) -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    for j in 0..2 {
        c.rounds.insert(j, r);
    }
    c
}

#[test]
fn jf5_n_compromised_digest_prefix_is_told_to_use_the_set_id() {
    // J6 F5: `--compromised` given a given card's digest prefix said the
    // card is not given.
    let (s1, id, digest) = mint_s1();
    let d8 = &digest[..8];
    for flag in ["--compromised", "--hot-on"] {
        let o = oh_hot(1)
            .with(&["--sibling", &s1, flag, d8])
            .run_in("Alice's phone\n");
        code(&o, 2);
        has(
            &o,
            &format!(
                "`{flag} {d8}` is the card digest of the given set {id}: `{flag}` takes the set id"
            ),
        );
        lacks(&o, "names a card that is not given");
    }
}

#[test]
fn jf5_n_no_seat_line_dropped_when_an_earlier_set_note_names_the_plate() {
    // J7 N-1: "warning: plate at m/…: no seat of this card" right after
    // "plate 1 is a plate of an earlier set: …" for the same plate.
    let (c, card, stale) = replaced_seat();
    let s = ms1_of(&c.owners[0]);
    let p = mr_codec::layout::PURPOSE_NUMBER;
    let o = run_read(
        "member",
        &card,
        &["--for-spend", "--seeds", &s, "--keys", &stale],
    );
    code(&o, 2);
    has(&o, "plate 1 is a plate of an earlier set");
    lacks(&o, &format!("plate at m/{p}'/1'/1': no seat of this card"));
}

#[test]
fn jf5_n_all_keep_row_says_what_to_do() {
    // J7 N-2: the all-keep refusal had no next step.
    let f = scratch("jf5_allkeep", "keep keep\n");
    let o = c13::Cr::new(OH)
        .table(&["--slots", &f])
        .with(&["--delta-blocks", "52560"])
        .run();
    code(&o, 2);
    has(
        &o,
        "the heir would scan it for nothing: drop the row, or give it an operation (`mr units` lists them)",
    );
}

#[test]
fn jf5_n_word_not_in_list_says_to_check_the_backup() {
    // J7 N-5: "word 1 is not in the English list, the list the other words
    // are in" had no next step.
    let fx = Fx::new(OH);
    let words = mr_codec::corpus_m10a::test_words(0, TAG);
    let mut w: Vec<&str> = words.split_whitespace().collect();
    w[3] = "qqqqqq";
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &w.join(" ")],
    ));
    code(&o, 2);
    has(
        &o,
        "word 4 is not in the English list, the list the other words are in: check word 4 against your backup",
    );
    let mut w: Vec<&str> = words.split_whitespace().collect();
    w[1] = "qqqqqq";
    w[8] = "xxxxxx";
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &["--network", "testnet", "--seeds", &w.join(" ")],
    ));
    has(
        &o,
        "words 2 and 9 are not in the English list, the list most of the words are in: check them against your backup",
    );
}

// ---- Batch Q3: spec PR 43 review Minors ------------------------------------

#[test]
fn jf5_q3_no_seed_header_does_not_advise_a_passphrased_seed() {
    // PR 43 review r1 M-1: the header of a spend line that gives no seed
    // told every heir to add her seed with `--seeds`, though `export` takes
    // no passphrase and so cannot take the passphrased seed an executor-mode
    // heir was told to leave out. Both no-seed headers say so.
    let fx = Fx::new(OH);
    let o = export_plates(&fx, &["--no-child-discovery"]);
    code(&o, 0);
    let h = lines_with(&out(&o).replace("\r\n", "\n"), "spend line of ");
    assert_eq!(h.len(), 1, "{}", out(&o));
    assert!(
        h[0].contains("`--seeds -` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position, and its passphrase on the line after the empty line that ends the seeds), or the recipe counts every plate as a signer; "),
        "{}",
        h[0]
    );
    let fx = Fx::new(OH).fully_keyed();
    let o = export_tip(&fx, &["--no-child-discovery"]);
    code(&o, 0);
    let h = lines_with(&out(&o).replace("\r\n", "\n"), "spend line of ");
    assert_eq!(h.len(), 1, "{}", out(&o));
    assert!(
        h[0].contains("`--seeds -` (at its seeds prompt, THEIR_OWN_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position, and its passphrase on the line after the empty line that ends the seeds), or the recipe says of every path that nothing you gave signs it; "),
        "{}",
        h[0]
    );
}

#[test]
fn jf5_q3_hot_child_warning_names_an_heir_when_the_library_has_no_card_modes() {
    // PR 43 review r1 M-2: `KitCard::heir_modes` is `None` for a library
    // caller that sets none, and the warning that an heir's kit holds the
    // hot child skipped every heir then; such an heir behaves as open (spec
    // §5c: "in every card mode, open included").
    use mr_codec::corpus_m10a::{KIT_R21I3, KitCase};
    let mut c = KitCase::new(KIT_R21I3, "A,K,H", &["alice=creator:A", "bob=heir:H,hot"]).hot(
        Some(1),
        "A",
        0,
        "K",
    );
    c.heir_holds_hot_path = true;
    let k = c.run().expect("kits");
    let w: Vec<&String> = k
        .warnings
        .iter()
        .filter(|w| w.starts_with("heir bob's kit holds hot child "))
        .collect();
    assert_eq!(w.len(), 1, "{:?}", k.warnings);
    assert!(
        w[0].ends_with("it can watch and spend the cheap hot wallet"),
        "{}",
        w[0]
    );
}

#[test]
fn jf5_q3_seed_given_twice_names_one_given_seed() {
    // PR 43 review r2 M-4: a seed given twice put a second GIVEN_SEED_n on
    // the spend line that the header does not explain. The line keeps the
    // seed's first position only.
    let fx = Fx::new(OH);
    let p = plates(&fx);
    let ms1 = fx.ms1(1);
    let twice = format!("{ms1},{ms1}");
    let mut rest: Vec<&str> = vec!["--seeds", &twice, "--keys"];
    rest.extend(p.iter().map(String::as_str));
    rest.push("--no-child-discovery");
    let o = export_tip(&fx, &rest);
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let cmd = t
        .lines()
        .find(|l| l.starts_with("mr member "))
        .unwrap_or_else(|| panic!("{t}"));
    assert!(cmd.contains(" --seeds - "), "{cmd}");
    assert!(!cmd.contains("GIVEN_SEED_2"), "{cmd}");
    // The card-keyed seat takes the same route.
    let fx = Fx::new(OH).keyed(&[1]);
    let (p0, ms1) = (fx.plate(0), fx.ms1(1));
    let twice = format!("{ms1},{ms1}");
    let o = export_tip(
        &fx,
        &["--seeds", &twice, "--keys", &p0, "--no-child-discovery"],
    );
    code(&o, 0);
    let t = out(&o).replace("\r\n", "\n");
    let cmd = t
        .lines()
        .find(|l| l.starts_with("mr member "))
        .unwrap_or_else(|| panic!("{t}"));
    assert!(cmd.contains(" --seeds - "), "{cmd}");
    assert!(!cmd.contains("GIVEN_SEED_2"), "{cmd}");
}

// ---- Review r1 fold (batches Q1 + Q2): whole-diff-mr-JF5-minors-r1 ---------

/// `create` of the owner-heir preset with typed `@0`'s key the OH card's
/// plate of seat 0, bound as `@0=`, each of its strings typed in groups of
/// `n` characters, every group its own value (`n` 0: the plate whole, as one
/// quoted value); the other seat's key stays a record.
fn create_bound_plate(n: usize) -> std::process::Output {
    let c = c13::Cr::preset("owner-heir");
    let fx = Fx::new(OH);
    let mut a = c.args();
    let k = a.iter().position(|x| x == "--keys").expect("--keys") + 1;
    assert!(a[k].starts_with("@0="), "{:?}", a[k]);
    let vals: Vec<String> = if n == 0 {
        vec![format!("@0={}", fx.plate(0))]
    } else {
        let mut gs: Vec<String> = fx
            .plate(0)
            .split(' ')
            .flat_map(|s| groups_of(s, n))
            .collect();
        gs[0] = format!("@0={}", gs[0]);
        gs
    };
    a.splice(k..k + 1, vals);
    mr(&a)
}

const NOT_A_KEY: &str = "neither an mk1 plate nor a `[fingerprint/path]xpub` record";

#[test]
fn jf5_q3r1_m1_create_reads_a_bound_plate_in_groups_of_one_or_two() {
    // Review r1 M1: R5-9 held for an unbound plate only; a plate bound as
    // `@0=m k 1 q p …` (groups of 1) or `@0=mk 1q px …` (groups of 2) was
    // "neither an mk1 plate nor a record", and `create` takes bound keys only.
    let whole = create_bound_plate(0);
    lacks(&whole, NOT_A_KEY);
    assert_eq!(whole.status.code(), Some(0), "the whole plate is read");
    for n in [1usize, 2] {
        let o = create_bound_plate(n);
        lacks(&o, NOT_A_KEY);
        assert_eq!(o.status.code(), whole.status.code(), "groups of {n}");
    }
}

#[test]
fn jf5_q3r1_m1_a_string_that_does_not_verify_still_takes_the_groups() {
    // Review r1 M6 (R5-9): after a string whose checksum does not verify the
    // next groups continue it, as before: the refusal names the string's
    // checksum, in a key of both strings, never "neither an mk1 plate nor a
    // record".
    let fx = Fx::new(OH);
    let plate = fx.plate(0);
    let strings: Vec<&str> = plate.split(' ').collect();
    let mut chars: Vec<char> = strings[strings.len() - 1].chars().collect();
    let end = chars.len() - 1;
    chars[end] = if chars[end] == 'q' { 'p' } else { 'q' };
    let bad: String = chars.into_iter().collect();
    let mut a = args("verify", &fx.strings(), &["--network", "testnet", "--keys"]);
    for s in &strings[..strings.len() - 1] {
        a.extend(groups_of(s, 2));
    }
    a.extend(groups_of(&bad, 2));
    let o = mr(&a);
    code(&o, 2);
    lacks(&o, NOT_A_KEY);
    has(&o, "key 1, string 2 of 2: the mk1 checksum does not verify");
}

#[test]
fn jf5_q3r1_m1_the_next_plate_in_groups_of_one_starts_a_string() {
    // Review r1 M6 (R5-9): `m` after a complete string starts the next
    // string, and the plate after a complete plate its own key: two plates
    // in groups of 1 give two keys (verify passes only when both read).
    let o = verify_unquoted(1);
    code(&o, 0);
    has(&o, "verify: passed");
    let o = verify_unquoted(2);
    code(&o, 0);
    has(&o, "verify: passed");
}

#[test]
fn jf5_q3r1_m2_repair_of_a_corrected_pre_release_card_keeps_the_caveat() {
    // Review r1 M2: the repair note dropped its whole check clause when the
    // card is refused at the purpose number, including the miscorrection
    // caveat that matters when `mr repair` changed characters: a string with
    // more errors than 4 can be corrected to another valid string. Only the
    // "check against the engraving" clause goes.
    let mut chars: Vec<char> = CARD_PURPOSE_0.chars().collect();
    let at = chars.len() - 9;
    chars[at] = if chars[at] == 'q' { 'p' } else { 'q' };
    let damaged: String = chars.into_iter().collect();
    let o = mr(&["repair", &damaged, "--network", "testnet"]);
    has(&o, "re-mint it with this release");
    has(
        &o,
        "`mr repair` corrects up to 4 substitutions per string, and a string with more errors can be corrected to another valid string",
    );
    lacks(&o, "character by character");
    lacks(&o, "against the engraving");
    // Undamaged: nothing was corrected, so the caveat does not apply.
    let o = mr(&["repair", CARD_PURPOSE_0, "--network", "testnet"]);
    lacks(&o, "corrects up to 4 substitutions");
}

#[test]
fn jf5_q3r1_m3a_remint_advice_says_which_route_moves_funds() {
    // Review r1 M3 (a): "(`mr create`, or `mr upgrade` of its (0, 0) md1),
    // moving any funds with the old build first" read as one instruction for
    // both routes. `create` makes a new wallet on 270028' paths, so funds
    // move first; `upgrade` of the md1 keeps the md1's paths and keys.
    for card in [CARD_PURPOSE_0, CARD_PURPOSE_NON_MINIMAL] {
        let o = mr(&["decode", card, "--network", "testnet"]);
        code(&o, 2);
        has(
            &o,
            "`mr create` mints a new wallet on this release's paths, so move any funds with the old build first; `mr upgrade` of its (0, 0) md1 keeps that one wallet's own paths and keys, so coins at its (0, 0) addresses stay; move any coins at the card's other members with the old build first",
        );
        lacks(&o, "moving any funds with the old build first");
        lacks(&o, "so its funds stay");
    }
}

#[test]
fn jf5_q3r1_m3b_fingerprint_only_note_does_not_claim_the_path() {
    // Review r1 M3 (b): a plate at m/499'/1'/5' that carries seat @0's
    // fingerprint was told "its path m/499'/1'/5' is seat @0's", but the
    // path is not the seat's; only the fingerprint is.
    let fx = Fx::new(OH);
    let odd = plate_at_path(&fx, 0, "m/499'/1'/5'");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &fx.ms1(1),
            "--keys",
            &odd,
        ],
    ));
    code(&o, 2);
    has(
        &o,
        "plate 1 is a plate of a pre-release build (purpose 499'): it carries seat @0's fingerprint at m/499'/1'/5', but this release's paths begin 270028'; re-mint it with the `mk encode` line `mr create` prints for this seat (m/270028'/1'/0'), and give that plate",
    );
    lacks(&o, "is seat @0's, but");
}

#[test]
fn jf5_q3r1_m6_record_at_499_is_told_to_export_again() {
    // Review r1 M6 (R5-3): the record branch of the pre-release note.
    let fx = Fx::new(OH);
    let rec = record_at(&fx, 0, "m/499'/1'/0'");
    let o = mr(&args(
        "verify",
        &fx.strings(),
        &[
            "--network",
            "testnet",
            "--seeds",
            &fx.ms1(1),
            "--keys",
            &rec,
        ],
    ));
    code(&o, 2);
    has(
        &o,
        "record 1 is a record of a pre-release build (purpose 499'): its path m/499'/1'/0' is seat @0's, but this release's paths begin 270028'; export the key again at m/270028'/1'/0' and give that record",
    );
}

#[test]
fn jf5_q3r1_m6_member_open_row_refusal_names_no_current_line() {
    // Review r1 M6 (R5-13): the open row's own refusal, on `member` as on
    // `address` (`jf5_13_open_row_refusal_names_no_current_line`).
    let fx = Fx::new(OH).rows(&["keep open"]);
    let all: Vec<usize> = (0..2).collect();
    let sd = seeds(&fx, &all);
    let mut a = args("member", &fx.strings(), &["--network", "testnet"]);
    a.extend(tip_args());
    a.extend(
        ["--epoch", "0", "--slot", "1", "--seeds", &sd]
            .iter()
            .map(|x| (*x).to_owned()),
    );
    let o = mr(&a);
    code(&o, 8);
    let e = err(&o);
    assert!(e.contains("override: --open-slot"), "{e}");
    assert!(
        !e.contains("FIXED or ETERNAL is not stored on this card:"),
        "{e}"
    );
    assert!(!e.contains("mr current"), "{e}");
}

#[test]
fn jf5_q3r1_n1_tip_refusal_remedy_follows_the_disagreement() {
    // Review r1 N1: after the J5 N6 swap the order was disagreement, tip
    // echo, remedy, so "if the tip is right, use a current release" read as
    // an answer to the echo. The remedy follows the disagreement it explains
    // and the echo ends the lines.
    let fx = Fx::new(OH).network(Network::Main);
    let o = mr(&args(
        "current",
        &fx.strings(),
        &[
            "--network",
            "main",
            "--height",
            "916000",
            "--time",
            "1700000000",
            "--lead",
            "30",
        ],
    ));
    code(&o, 8);
    let e = err(&o).replace("\r\n", "\n");
    let (d, r, t) = (
        e.find("disagree by"),
        e.find("the tip's time is "),
        e.find("tip = 916,000"),
    );
    assert!(d.is_some() && r.is_some() && t.is_some(), "{e}");
    assert!(d < r && r < t, "{e}");
}

#[test]
fn jf5_q3r1_n6_create_other_coin_remedy_is_said_once_when_the_lead_has_it() {
    // Review r1 N6: with every key at the other coin type the lead names the
    // remedy and each key repeated it. The per-key remedy stays where the
    // lead does not say it (a mix of causes).
    const REMEDY: &str =
        "rerun with `--network signet`, `--network testnet` or `--network regtest`";
    let mut c = c13::Cr::preset("owner-heir");
    c.tip = (900_000, 1_749_571_767);
    let mut a = c.args();
    let k = a.iter().position(|x| x == "--network").unwrap();
    a.drain(k..k + 2);
    let o = mr(&a);
    code(&o, 2);
    assert_eq!(err(&o).matches(REMEDY).count(), 1, "{}", err(&o));
    has(&o, "every key is at its seat's path on a test network: ");
    // One key at the other coin, one off for another cause: no lead, and the
    // coin key keeps its own remedy.
    let mut m = c13::Cr::preset("owner-heir");
    m.network = Network::Main;
    m.tip = (900_000, 1_749_571_767);
    let other = m.path(0).replacen("/0'/", "/1'/", 1);
    m.key_path.insert(0, other);
    m.key_path.insert(1, "m/84'/1'/0'".to_owned());
    let o = mr(&m.args());
    code(&o, 2);
    assert_eq!(err(&o).matches(REMEDY).count(), 1, "{}", err(&o));
    lacks(&o, "every key is at its seat's path");
    has(&o, "it is this seat's path on a test network: ");
}
