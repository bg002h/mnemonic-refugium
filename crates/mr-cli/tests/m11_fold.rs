//! Rows added by the M11 whole-diff review fold
//! (`design/agent-reports/whole-diff-mr-M11.md`; TRACE "Added by the M11
//! review fold").
//!
//! Every card is built from public test seeds (see `m11_common`). Some rows
//! here pass those public test words on the command line, to prove that
//! `mr` never echoes them; no snapshot records them.

use crate::m11_common;

use m11_common::*;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{AccountSeed, BundleEntry, Child, ChildLength, Purpose};
use mr_codec::{Network, tip};
use std::process::{Command, Output, Stdio};

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const OH_TIME: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
const MULTI: &str = "wsh(multi(2,@0,@1,@2))";
/// A hot card: the owner A, the heir B at a deadline, the hot seat @2
/// (letter K, the child 24/0 of A) after a short wait.
const HOT: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1260000)),and_v(v:pkh(@2),older(144)))))";
const MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);
const TIME_AXIS: EpochAxis = EpochAxis {
    delta_height: None,
    delta_time: Some(15_778_800),
    anchor_height: None,
    anchor_time: None,
};

fn tip_of(fx: &Fx) -> (i64, i64) {
    if fx.network == Network::Main {
        MAIN_TIP
    } else {
        TIP
    }
}

/// `mr <verb> <card> --network <fx's> --height --time <tip> <rest>`.
fn verb_at(verb: &str, fx: &Fx, tip: (i64, i64), rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), &[]);
    a.extend([
        "--network".to_owned(),
        fx.network.to_string(),
        "--height".to_owned(),
        tip.0.to_string(),
        "--time".to_owned(),
        tip.1.to_string(),
    ]);
    a.extend(rest.iter().map(|s| (*s).to_owned()));
    mr(&a)
}

fn member(fx: &Fx, rest: &[&str]) -> Output {
    verb_at("member", fx, tip_of(fx), rest)
}

fn address(fx: &Fx, rest: &[&str]) -> Output {
    verb_at("address", fx, tip_of(fx), rest)
}

fn current(fx: &Fx, rest: &[&str]) -> Output {
    verb_at("current", fx, tip_of(fx), rest)
}

fn seeds(fx: &Fx, seats: &[usize]) -> String {
    let specs: Vec<&SeedSpec> = seats.iter().map(|&i| &fx.owners[i]).collect();
    seeds_arg(&specs)
}

/// The hot card with rows; seeds A (the child's parent) and B fill it.
fn hot(template: &str, rows: &[&str]) -> Fx {
    let mut fx = Fx::new(template).rows(rows);
    fx.owners[0] = SeedSpec::tag(0, "A13");
    fx.owners[2] = SeedSpec::child(0, "A13", 24, 0);
    fx.bundle = Some(vec![BundleEntry::Account {
        seed: AccountSeed::Letter {
            letter: 0,
            child: Some(Child {
                length: ChildLength::Words24,
                index: 0,
                child_letter: 10,
            }),
        },
        purpose: Purpose::Bip84,
        account: 0,
    }]);
    fx
}

/// The words of a test seed (public test data).
fn words_of(spec: &SeedSpec) -> String {
    spec.words().expect("words").to_string()
}

/// Every word of `phrase` that the output carries as a whole token, other
/// than those `fixed` (the refusal's own text) carries.
fn echoed(o: &Output, phrase: &str, fixed: &str) -> Vec<String> {
    let text = all(o);
    let tokens: std::collections::BTreeSet<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let own: std::collections::BTreeSet<&str> = fixed
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    phrase
        .split_whitespace()
        .filter(|w| tokens.contains(w) && !own.contains(w))
        .map(str::to_owned)
        .collect()
}

// ---- I-1: a binding never displaces a Pubkeys-TLV-keyed seat -----------------

#[test]
fn m11_fold_forspend_binding_keyed_seat_set_aside() {
    // Spec §7 `member`: "A seat the card's Pubkeys TLV keys is filled from
    // it in every mode, and a plate given for it must carry … the same key,
    // or `member` refuses (with `--for-spend` it sets the input aside with
    // `export`'s warning …)". A binding does not change that.
    let fx = Fx::new(MULTI).fully_keyed();
    let a_prime = other(0, "a-prime");
    let wrong = fx.plate_of(0, &a_prime, true, None);
    let (pb, pc) = (fx.plate(1), fx.plate(2));
    let base = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--keys",
            &pb,
            &pc,
        ],
    );
    code(&base, 0);
    let bound = format!("@0={wrong}");
    let o = member(
        &fx,
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--keys",
            &bound,
            &pb,
            &pc,
        ],
    );
    code(&o, 0);
    // The card's member, not the bound plate's key.
    assert_eq!(out(&o), out(&base), "{}", err(&o));
    let other_xpub = a_prime
        .seed()
        .unwrap()
        .xpub_at(&fx.path(0), fx.network)
        .unwrap()
        .to_string();
    assert!(!out(&o).contains(&other_xpub), "{}", out(&o));
    // The warning is true: the plate is set aside, and nothing claims it
    // was seated.
    assert_eq!(
        all(&o)
            .matches(
                "seat 0: the card carries its xpub and plate 1 derives another: set aside, not seated"
            )
            .count(),
        1,
        "{}",
        all(&o)
    );
    lacks(&o, "binds plate 1");
    lacks(&o, "fingerprint-disputed");
    lacks(&o, "the card's fingerprint is used");
}

#[test]
fn m11_fold_forspend_binding_keyed_seat_confirms() {
    // A binding that carries the card's key only confirms the seat.
    let fx = Fx::new(MULTI).fully_keyed();
    let (pa, pb, pc) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let run = |keys: &[&str]| {
        let mut a = vec!["--epoch", "0", "--slot", "0", "--for-spend", "--keys"];
        a.extend_from_slice(keys);
        member(&fx, &a)
    };
    let base = run(&[&pb, &pc]);
    code(&base, 0);
    let bound = format!("@0={pa}");
    let o = run(&[&bound, &pb, &pc]);
    code(&o, 0);
    assert_eq!(out(&o), out(&base));
    lacks(&o, "binds plate 1");
    lacks(&o, "set aside");
}

// ---- I-3: a seed phrase where a card goes is refused, never echoed -----------

#[test]
fn m11_fold_card_arg_seed_phrase_refused() {
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let n = phrase.split_whitespace().count();
    assert_eq!(n, 24);
    let fixed = "a card argument looks like seed words (24 words, not echoed): seeds go in --seeds, and a card is its mr1 strings";
    let tail = [
        "--epoch", "0", "--slot", "0", "--index", "0", "--height", "1", "--time", "1",
    ];
    for verb in ["member", "address"] {
        let mut a = vec![verb, &phrase];
        a.extend_from_slice(&tail);
        let o = mr(&a);
        code(&o, 8);
        has(&o, "looks like seed words (24 words, not echoed)");
        assert!(
            echoed(&o, &phrase, fixed).is_empty(),
            "{verb} echoed {:?}",
            echoed(&o, &phrase, fixed)
        );
    }
    for verb in ["verify", "decode", "units", "repair"] {
        let o = mr(&[verb, &phrase]);
        code(&o, 8);
        has(&o, "looks like seed words (24 words, not echoed)");
        assert!(echoed(&o, &phrase, fixed).is_empty(), "{verb}: {}", all(&o));
    }
    let o = mr(&[
        "current", &phrase, "--height", "1", "--time", "1", "--lead", "1y",
    ]);
    code(&o, 8);
    assert!(echoed(&o, &phrase, fixed).is_empty(), "{}", all(&o));
    // `--seeds=w1 w2 …` unquoted: the second word lands where the card
    // goes, and is refused without being echoed.
    let words: Vec<&str> = phrase.split_whitespace().collect();
    let first = format!("--seeds={}", words[0]);
    let card = fx.strings();
    let mut a: Vec<&str> = vec!["member", &card[0], &first];
    a.extend_from_slice(&words[1..]);
    a.extend_from_slice(&tail[..4]);
    // Run as typed, no `--seeds -` conversion: the card check comes before
    // the seeds' own refusal (errata E92).
    let a: Vec<String> = a.iter().map(|x| (*x).to_owned()).collect();
    let o = crate::seeds_stdin::run_raw(&a, "");
    code(&o, 8);
    has(&o, "looks like seed words (1 word, not echoed)");
    assert!(
        echoed(&o, &phrase, fixed).is_empty(),
        "{:?}",
        echoed(&o, &phrase, fixed)
    );
    // A bare integer is still named as before (it is no secret).
    let o = mr(&["member", "5", "--epoch", "0", "--slot", "0"]);
    code(&o, 2);
    has(&o, "is not an mr1 string");
}

#[test]
fn m11_fold_seed_words_printed_once() {
    // Spec §5c: `mr` prints the expanded words so they can be checked
    // against the backup: once, on stderr, never on stdout.
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let sd = format!("{phrase},{}", ms1_of(&fx.owners[1]));
    let o = member(&fx, &["--epoch", "0", "--slot", "0", "--seeds", &sd]);
    code(&o, 0);
    // The typed words are the canonical sentence: "as given" (secmn-mr-1, R5).
    let line = "seed 1 read as English: as given";
    assert_eq!(err(&o).matches(line).count(), 1, "{}", err(&o));
    assert!(!out(&o).contains(&phrase));
}

// ---- m-2: `member --for-spend` never runs the tip check ----------------------

#[test]
fn m11_fold_forspend_no_tip_check() {
    // Spec §7: "`decode`, `verify` and `member --for-spend` never run it".
    // A mainnet tip whose time disagrees with the anchor by years, and one
    // below the anchor: only the tip line is printed.
    let fx = Fx::new(OH).network(Network::Main);
    let sd = seeds(&fx, &[0, 1]);
    for tip in [(900_000, 1_900_000_000), (800_000, 1_700_000_000)] {
        let o = verb_at(
            "member",
            &fx,
            tip,
            &["--epoch", "0", "--slot", "0", "--for-spend", "--seeds", &sd],
        );
        code(&o, 0);
        has(&o, "this must be the current tip");
        lacks(&o, "--accept-tip");
        lacks(&o, "use a current release");
        lacks(&o, "heir's default scan may not reach");
    }
    // Without --for-spend the same tip is refused.
    let o = verb_at(
        "member",
        &fx,
        (900_000, 1_900_000_000),
        &["--epoch", "0", "--slot", "0", "--seeds", &sd],
    );
    code(&o, 8);
    has(&o, "--accept-tip");
}

// ---- m-3: `#k` follows md's ordinal rule --------------------------------------

/// `owner`'s mk1 plate at seat `i`'s path, forced to chunk-set id `id`.
fn plate_with_id(fx: &Fx, i: u8, id: u32) -> String {
    let seed = fx.owners[usize::from(i)].seed().unwrap();
    let path = fx.path(i);
    let xpub = seed.xpub_at(&path, fx.network).unwrap();
    let kc = mk_codec::KeyCard::new(vec![fx.stub()], Some(seed.master_fingerprint()), path, xpub);
    mk_codec::encode_with_chunk_set_id(&kc, id)
        .expect("mk1")
        .join(" ")
}

#[test]
fn m11_fold_md1_seat_ordinal_md_rule() {
    // md's `#k` (descriptor-mnemonic md-cli `seat::partition::order_and_seat`):
    // the collided cards of one chunk-set id, ranked by ascending
    // `mk_codec::bytecode::encode_bytecode`, from 1, whatever the supply
    // order.
    let fx = Fx::new(OH);
    let id = 0x1_2345;
    let (p0, p1) = (plate_with_id(&fx, 0, id), plate_with_id(&fx, 1, id));
    for p in [&p0, &p1] {
        assert!(p.contains(' '), "a chunked plate");
    }
    let bytecode = |p: &str| {
        let parts: Vec<&str> = p.split_whitespace().collect();
        mk_codec::bytecode::encode_bytecode(&mk_codec::decode(&parts).unwrap()).unwrap()
    };
    let (k0, k1) = if bytecode(&p0) < bytecode(&p1) {
        (1, 2)
    } else {
        (2, 1)
    };
    for keys in [[&p0, &p1], [&p1, &p0]] {
        // Errata E57: every seat a plate alone fills needs its value.
        let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
        let o = member(
            &fx,
            &[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--as",
                "md1",
                "--keys",
                keys[0],
                keys[1],
                "--seat-check",
                &v0,
                "--seat-check",
                &v1,
            ],
        );
        code(&o, 0);
        has(&o, &format!("--seat '@0={id:05x}#{k0}'"));
        has(&o, &format!("--seat '@1={id:05x}#{k1}'"));
    }
}

// ---- m-4: the retired text at a row that switches the hot path off -----------

#[test]
fn m11_fold_address_compromised_hot_path_off() {
    // Spec §7 `address`: "at a row that switches the hot path `off`, **only**"
    // the retired text; at every other row, the compromised text. The
    // decision reads the hot path (the path the hot key alone signs), not
    // the keys a row drops. With placeholders unique (§4) and decode's rule
    // (D) (a child entry's seat passes the hot-seat test), the two readings
    // agree on every card that decodes, so this row confirms the texts.
    let retired = "this card is retired: its xpubs are the thief's";
    let compromised =
        "this card is compromised: no address of it is a deposit or sweep destination";
    let run = |rows: &[&str], s: &str| {
        let fx = hot(HOT, rows);
        let sd = seeds(&fx, &[0, 1]);
        address(
            &fx,
            &[
                "--epoch",
                "0",
                "--slot",
                s,
                "--index",
                "0",
                "--seeds",
                &sd,
                "--compromised",
            ],
        )
    };
    for (rows, s, want) in [
        (&["keep keep off"][..], "1", retired),
        (&["keep off keep"][..], "1", compromised),
        (&["keep keep scale:2"][..], "1", compromised),
        (&["keep keep off"][..], "0", compromised),
    ] {
        let o = run(rows, s);
        code(&o, 2);
        has(&o, want);
        lacks(
            &o,
            if want == retired {
                compromised
            } else {
                retired
            },
        );
    }
}

// ---- m-6: the stub-mismatch advice names the verb's own flags ----------------

#[test]
fn m11_fold_stub_mismatch_advice_per_verb() {
    let fx = Fx::new(OH);
    let bad = fx.plate_of(0, &fx.owners[0].clone(), true, Some([1, 2, 3, 4]));
    let sd = seeds(&fx, &[1]);
    let m = member(
        &fx,
        &[
            "--epoch", "0", "--slot", "0", "--seeds", &sd, "--keys", &bad,
        ],
    );
    code(&m, 1);
    has(&m, "the mk1 plates are not bound to this card");
    has(&m, "pass `--accept-stub-mismatch` to `mr member` to use it");
    lacks(&m, "--funded-address");
    let a = address(
        &fx,
        &[
            "--epoch", "0", "--slot", "0", "--index", "0", "--seeds", &sd, "--keys", &bad,
        ],
    );
    code(&a, 1);
    has(
        &a,
        "pass `--accept-stub-mismatch` to `mr address` to use it",
    );
    lacks(&a, "--funded-address");
}

// ---- m-9: the bundle checklist is one `;`-joined line ------------------------

#[test]
fn m11_fold_bundle_checklist_one_line() {
    let mut fx = Fx::new(OH);
    fx.bundle = Some(vec![
        BundleEntry::Card {
            set_id_prefix: 0x3f2a_0b1c,
        },
        BundleEntry::Account {
            seed: AccountSeed::Held,
            purpose: Purpose::Bip84,
            account: 0,
        },
        BundleEntry::Account {
            seed: AccountSeed::Letter {
                letter: 0,
                child: Some(Child {
                    length: ChildLength::Words24,
                    index: 0,
                    child_letter: 10,
                }),
            },
            purpose: Purpose::Bip86,
            account: 0,
        },
    ]);
    let mut a = vec!["decode".to_owned()];
    a.extend(fx.strings());
    a.extend(testnet());
    let o = mr(&a);
    code(&o, 0);
    let text = all(&o);
    assert_eq!(text.matches("also scan:").count(), 1, "{text}");
    // The items in the card's stored order (E45), `;`-joined.
    has(
        &o,
        "also scan: `mr1` set 3f2a0b1c…; BIP 86 account 0 (and BIP 44, 49, 84) of child 24/0 of seed A (letter K), at `m/83696968'/39'/0'/24'/0'` of seed A (with seed A's passphrase, if any; the child has none of its own); BIP 84 account 0 of every seed you hold (at most 16)\n",
    );
    has(
        &o,
        "cards made after this one cannot appear in this list: look for newer cards too",
    );
}

// ---- nits -----------------------------------------------------------------------

#[test]
fn m11_fold_current_min_lead_not_whole_days() {
    // n-1: the longest lead is never printed below `--min-lead`, also when
    // `--min-lead` is not whole days. The time card's longest lead is
    // 2,770.2 days (66,484.9 hours).
    let fx = Fx::new(OH_TIME).axis(TIME_AXIS);
    let o = current(&fx, &["--lead", "10y", "--min-lead", "66482h"]);
    code(&o, 8);
    has(
        &o,
        "no epoch of slot 0 meets lead 10y; a lead of at most 66482h still reaches epoch 12",
    );
    lacks(&o, "2,770 days");
    // Whole days still print as days.
    let o = current(&fx, &["--lead", "10y", "--min-lead", "30d"]);
    has(&o, "a lead of at most 2,770 days still reaches epoch 12");
}

#[test]
fn m11_fold_current_slot0_refusal_labelled() {
    // n-2: without --slot, slot 0's refusal is labelled like a marked
    // row's.
    let fx = Fx::new(OH_TIME).axis(TIME_AXIS);
    let o = current(&fx, &["--lead", "10y", "--min-lead", "3000d"]);
    code(&o, 8);
    has(
        &o,
        &format!(
            "slot 0: this slot ends at {}",
            tip::format_date(2_139_345_600)
        ),
    );
    // With --slot the slot is named by the flag, and the text is as before.
    let o = current(
        &fx,
        &["--lead", "10y", "--min-lead", "3000d", "--slot", "0"],
    );
    code(&o, 8);
    has(&o, "mr: this slot ends at");
}

#[test]
fn m11_fold_slot_count_singular() {
    // n-3.
    let o = current(&Fx::new(OH), &["--lead", "1y", "--slot", "3"]);
    code(&o, 2);
    has(
        &o,
        "slot 3 does not exist: the card has 1 slot; its only slot is 0\n",
    );
}

#[test]
fn m11_fold_member_compromised_after_decode() {
    // n-4: a mistyped card gets its checksum error, not the compromised
    // text.
    let fx = Fx::new(OH);
    let mut card = fx.strings();
    let s = &mut card[0];
    let last = s.pop().unwrap();
    s.push(if last == 'q' { 'p' } else { 'q' });
    let mut a = args(
        "member",
        &card,
        &["--epoch", "0", "--slot", "0", "--compromised"],
    );
    a.extend(testnet());
    a.extend(tip_args());
    a.push("--seeds".into());
    a.push(seeds(&fx, &[0, 1]));
    let o = mr(&a);
    code(&o, 2);
    has(&o, "checksum");
    lacks(&o, "this card is compromised");
}

#[test]
fn m11_fold_closed_pipe_clean_exit() {
    // n-5: a reader that closes the pipe early is not a failure: no panic,
    // exit 0 (E45).
    let fx = Fx::new(OH);
    let mut child = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["decode", &fx.strings()[0], "--network", "testnet"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mr");
    drop(child.stdout.take());
    let o = child.wait_with_output().expect("wait");
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(!e.contains("panicked"), "{e}");
    assert_eq!(o.status.code(), Some(0), "{e}");
}

#[test]
fn m11_fold_duration_separators_strict() {
    // n-6: commas only as thousands separators.
    let fx = Fx::new(OH_TIME).axis(TIME_AXIS);
    for bad in ["1,2,3d", "12,34d", ",123d", "1,234,5d", "1.5,0d"] {
        code(&current(&fx, &["--lead", bad]), 64);
    }
    let o = current(&fx, &["--lead", "10y", "--min-lead", "2,770d"]);
    has(&o, "a lead of at most 2,770 days still reaches epoch 12");
}

// ---- r2 review (`agent-reports/whole-diff-mr-M11-r2.md`) --------------------

/// Whether the output carries `secret` (case-insensitive), or any 12-plus
/// character piece of it.
fn leaks(o: &Output, secret: &str) -> bool {
    let text = all(o).to_ascii_lowercase();
    let s = secret.to_ascii_lowercase();
    let b = s.as_bytes();
    text.contains(&s)
        || (0..b.len().saturating_sub(12))
            .any(|i| s.get(i..i + 12).is_some_and(|p| text.contains(p)))
}

#[test]
fn m11_fold_card_arg_never_echoed() {
    // r2 N-I-1, N-m-1: a card argument that does not start `mr1` is never
    // echoed: an ms1 seed string, an mk1 or md1 string, a comma-joined
    // phrase, anything but a bare integer.
    let fx = Fx::new(OH);
    let ms1 = ms1_of(&fx.owners[0]);
    let phrase = words_of(&fx.owners[0]);
    let commas = phrase.replace(' ', ",");
    let mk1 = fx.plate(0);
    let mk1 = mk1.split(' ').next().unwrap().to_owned();
    let md1 = fx.card().md1_00().unwrap().strings[0].clone();
    let other = "not-a-card-zq9x7w2v5k3m8n4p6r1t0y".to_owned();
    let tail: Vec<&str> = vec![
        "--epoch", "0", "--slot", "0", "--index", "0", "--height", "1", "--time", "1", "--lead",
        "1y",
    ];
    for value in [&ms1, &commas, &mk1, &md1, &other] {
        for verb in ["member", "address", "current"] {
            let rest: Vec<&str> = match verb {
                "member" => tail[..4].iter().chain(&tail[6..10]).copied().collect(),
                "address" => tail[..10].to_vec(),
                _ => tail[6..].to_vec(),
            };
            let mut a = vec![verb, value.as_str()];
            a.extend(rest);
            let o = mr(&a);
            // Errata E105: a value that reads as a secret is refused (8).
            let secret = value == &ms1 || value == &commas;
            code(&o, if secret { 8 } else { 2 });
            assert!(!leaks(&o, value), "{verb} echoed {value}: {}", all(&o));
        }
        for verb in ["verify", "decode", "units", "repair"] {
            let o = mr(&[verb, value.as_str()]);
            // `units` reads an md1 card (errata E51 "fix-list Minors and
            // Nits", journey J5 F11): its units, never its string.
            if verb == "units" && value == &md1 {
                code(&o, 0);
                assert!(!leaks(&o, value), "units echoed the md1: {}", all(&o));
                continue;
            }
            assert_ne!(o.status.code(), Some(0), "{verb}");
            // A non-mr1 argument to units is a template, which its parse
            // error may quote; only the seed-like and mk1/md1 ones are
            // refused unechoed there.
            if verb == "units" && value == &other {
                continue;
            }
            assert!(!leaks(&o, value), "{verb} echoed {value}: {}", all(&o));
        }
    }
    // The seed-like ones name the problem.
    let o = mr(&["units", &ms1]);
    code(&o, 8);
    has(&o, "not echoed");
    // A bare integer is still named (the named-flags hint).
    let o = mr(&["member", "5", "--epoch", "0", "--slot", "0"]);
    code(&o, 2);
    has(&o, "`5` is not an mr1 string");
}

#[test]
fn m11_fold_clap_error_never_echoes_seed() {
    // r2 N-m-1: clap's own errors never echo seed material: a phrase or an
    // ms1 string with the verb forgotten, or given as a flag value.
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let ms1 = ms1_of(&fx.owners[0]);
    for value in [&phrase, &ms1, &phrase.replace(' ', ",")] {
        let o = mr(&[value.as_str()]);
        code(&o, 64);
        assert!(!leaks(&o, value), "{}", all(&o));
        assert!(
            echoed(&o, &phrase, "").is_empty() || value == &ms1,
            "{}",
            all(&o)
        );
        let card = fx.strings();
        let o = mr(&["member", &card[0], "--epoch", value.as_str(), "--slot", "0"]);
        code(&o, 2);
        assert!(!leaks(&o, value), "{}", all(&o));
    }
}

#[test]
fn m11_fold_write_error_exits_nonzero() {
    // r2 N-I-2: only a closed pipe ends output quietly; any other write
    // error (a full disk) exits 1 with a message, never 0.
    let full = std::path::Path::new("/dev/full");
    if !full.exists() {
        eprintln!("skipped: no /dev/full here");
        return;
    }
    let fx = Fx::new(OH);
    let sink = std::fs::OpenOptions::new()
        .write(true)
        .open(full)
        .expect("/dev/full");
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .args(["decode", &fx.strings()[0], "--network", "testnet"])
        .stdout(sink)
        .stderr(Stdio::piped())
        .output()
        .expect("run mr");
    let e = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(32), "{e}");
    assert!(e.contains("mr: cannot write the output"), "{e}");
    assert!(!e.contains("panicked"), "{e}");
    // --help too.
    let sink = std::fs::OpenOptions::new()
        .write(true)
        .open(full)
        .expect("/dev/full");
    let o = Command::new(env!("CARGO_BIN_EXE_mr"))
        .arg("--help")
        .stdout(sink)
        .stderr(Stdio::piped())
        .output()
        .expect("run mr");
    let e = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(32), "{e}");
    assert!(e.contains("mr: cannot write the output"), "{e}");
}

#[test]
fn m11_fold_clap_scrub_keeps_verbs_and_values() {
    // r3 N3-m-1: the scrub replaces only the user's own seed-looking
    // values, never a verb's name or clap's text: six verbs are BIP-39
    // words, and `sign` is a prefix of `signet`.
    for verb in [
        "member", "address", "current", "verify", "repair", "upgrade",
    ] {
        let o = mr(&[verb, "--network", "signet", "--network", "signet"]);
        code(&o, 64);
        let e = err(&o);
        assert!(e.contains(&format!("Usage: mr {verb} ")), "{e}");
        assert!(e.contains("'--network <NETWORK>'"), "{e}");
        assert!(!e.contains("not echoed"), "{e}");
    }
    let fx = Fx::new(OH);
    let o = mr(&["decode", &fx.strings()[0], "--network", "sign"]);
    code(&o, 64);
    let e = err(&o);
    assert!(e.contains("signet"), "{e}");
    assert!(!e.contains(">et"), "{e}");
    // A phrase with the verb forgotten is still replaced.
    let phrase = words_of(&fx.owners[0]);
    let o = mr(&[phrase.as_str()]);
    code(&o, 64);
    assert!(!leaks(&o, &phrase), "{}", all(&o));
    has(&o, "not echoed");
}

#[test]
fn m11_fold_units_never_quotes_secret() {
    // r3 N3-m-2: `units` names only the kind of a bare non-template value
    // (a key, WIF, hex, seed words joined by anything) and never quotes
    // one inside a template's parse error; a fragment name is still named.
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let secrets = [
        "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi".to_owned(),
        "tprv8ZgxMBicQKsPd9TeAdPADNnSyH9SSUUbTVeFszDE23Ki6TBB5nCefAdHkK8Fm3qMQR6sHwA56zqRmKmxnHk37JkiFzvncDqoKmPWubu7hDF".to_owned(),
        "L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ".to_owned(),
        "000102030405060708090a0b0c0d0e0f".to_owned(),
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f".to_owned(),
        phrase.replace(' ', "-"),
        phrase.replace(' ', "."),
        format!("wsh(pk({}))", phrase.replace(' ', "-")),
        "wsh(pk(000102030405060708090a0b0c0d0e0fzz))".to_owned(),
    ];
    for s in &secrets {
        let o = mr(&["units", s.as_str()]);
        assert_ne!(o.status.code(), Some(0), "{s}");
        assert!(!leaks(&o, s), "units echoed {s}: {}", all(&o));
        if s.contains('-') || s.contains('.') {
            assert!(!leaks(&o, &phrase), "{}", all(&o));
        }
        // A bare value is named by its kind; a template's error here
        // quotes nothing of it.
        if !s.contains('(') {
            has(&o, "not echoed");
        }
    }
    // The unknown name is not a public value: named by its character
    // (review M13a r5, errata E47).
    let o = mr(&["units", "wsh(foo(@0/**))"]);
    assert_ne!(o.status.code(), Some(0));
    has(&o, "template: at character 5:");
    assert!(!all(&o).contains("foo"), "{}", all(&o));
}

#[test]
fn m11_fold_seed_language_value_not_echoed() {
    // r3 N3-m-3: a phrase given as `--seed-language`'s `<lang>` part is
    // not echoed by its parse error.
    let fx = Fx::new(OH);
    let phrase = words_of(&fx.owners[0]);
    let card = fx.strings();
    let lang = format!("1={phrase}");
    let o = mr(&[
        "member",
        &card[0],
        "--epoch",
        "0",
        "--slot",
        "0",
        "--seeds",
        "x",
        "--seed-language",
        &lang,
    ]);
    code(&o, 2);
    assert!(!leaks(&o, &phrase), "{}", all(&o));
    has(&o, "not echoed");
}

#[cfg(unix)]
#[test]
fn m11_fold_stdout_closed_known_limit() {
    // r3 N3-n-2, once a known limit (E45): with stdout closed (`>&-`),
    // Rust's runtime reopens fd 1 on /dev/null before `main`. `mr`'s probe
    // runs earlier, from the initializer list (`out::probe_std_fds`), so a
    // closed stdout is a write error like any other: exit 32 (errata E105,
    // R8) with "mr: cannot write the output: …", no panic (exit-code survey
    // 2026-11-26, defect 1).
    let sh = std::path::Path::new("/bin/sh");
    if !sh.exists() {
        eprintln!("skipped: no /bin/sh here");
        return;
    }
    let fx = Fx::new(OH);
    let o = Command::new(sh)
        .args([
            "-c",
            "exec \"$0\" decode \"$1\" --network testnet >&-",
            env!("CARGO_BIN_EXE_mr"),
            &fx.strings()[0],
        ])
        .stderr(Stdio::piped())
        .output()
        .expect("run sh");
    let e = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(32), "{e}");
    assert_eq!(
        e.lines().last(),
        Some("mr: cannot write the output: Bad file descriptor (os error 9)"),
        "{e}"
    );
    assert!(!e.contains("panicked"), "{e}");
}
