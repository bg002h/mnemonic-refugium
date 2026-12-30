//! Rows of the errata E168 to E180 on cards, card chains and the advice after
//! a loss (TRACE section "Later cards, seatings, guardrails of several
//! shapes and the advice after a loss").

use std::process::Output;

#[allow(unused_imports)]
use crate::fj1_common::*;
use crate::fj3_common::{los_args, los_on, out_lines, s_command, s_fill, s_rest, s_run};
use crate::m13b_common::{Paths, Up, W, card_of};

/// Stderr has the line `warning: <text>` this many times.
fn warned(o: &str, text: &str, times: usize) {
    let l = format!("warning: {text}");
    assert_eq!(
        o.lines().filter(|x| *x == l).count(),
        times,
        "{l}\nin:\n{o}"
    );
}

/// Every descriptor that an `export` run scans.
fn scanned(o: &Output) -> std::collections::BTreeSet<String> {
    crate::m12_common::scan_objects(&out(o))
        .iter()
        .map(|x| x["desc"].as_str().expect("a desc").to_owned())
        .collect()
}

/// A shape with an epoch axis of 52,560 blocks: creator @0 alone, heir @1
/// from height 1,100,000.
const AXIS: &str =
    "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1100000))))\nslots none\nepochs\ndelta-blocks 52560";
/// Both of `AXIS`'s seats with @2, no epochs: a successor that replaces @2
/// sweeps it.
const SWEPT: &str = "wsh(multi(2,@0,@1,@2))";

/// N with the shapes `SWEPT` and `AXIS`, `extra` appended.
fn nx(extra: &[&str]) -> Made {
    create(&with_shapes(n_args(extra), &[SWEPT, AXIS]))
}

/// The last epoch of "epochs 0 … <n>" in the line of the shape `id`.
fn scan_end(o: &Output, id: &str) -> u64 {
    let what = &format!(" (id {id}): epochs 0 … ");
    let t = out(o);
    let l = t
        .lines()
        .find(|l| l.contains(what))
        .unwrap_or_else(|| panic!("no scan range for {what} in:\n{}", all(o)));
    let at = l.find("0 … ").expect("a range") + "0 … ".len();
    l[at..]
        .chars()
        .filter(|c| *c != ',')
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .expect("an epoch")
}

/// `mr export` over `cards` with every seat's seed and `rest`.
fn export(cards: &[&Made], rest: &[&str]) -> Output {
    let mut c = Cmd::new("export").card(cards[0]).net();
    for x in &cards[1..] {
        c = c.flag_card(x);
    }
    let seeds = [('B', 0), ('C', 1), ('F', 2), ('H', 2), ('G', 3)].map(|(l, i)| words(l, i));
    c.seeds(&seeds)
        .with(&["--no-child-discovery"])
        .with(rest)
        .go()
}

// ---- errata E168: a carried shape used past the new card's own scan --------

/// The addendum of `n` with a shorter epoch: 26,280 blocks.
fn short_addendum(n: &Made) -> Made {
    let mut a = with_shapes(
        a_args(n, &["--hot-cold-seed"]),
        &[
            "wsh(or_d(multi(2,@0,@3),and_v(v:pk(@1),after(1200000))))\nslots none\nepochs\ndelta-blocks 26280",
        ],
    );
    let at = a
        .iter()
        .position(|x| *x == key('B', 0, 0))
        .expect("@0's key");
    a.insert(at + 1, key('C', 1, 0));
    create(&a)
}

fn e168_text(k: usize, id: &str, old: u64, new: u64) -> String {
    format!(
        "shape {k} (id {id}): with the old cards an address could be taken up to epoch {old}, but today `mr export` with this card alone scans only epochs 0 … {new} of it. If an address past epoch {new} was ever used, write into every kit, beside this card's lines: run `mr export` as those lines say, and then once more with `--epochs 0..{old}` in place of `--height` and `--time`; the coins of both runs count"
    )
}

#[test]
fn e168_carried_shape_far_epoch_warned() {
    let n = nx(&[]);
    let a = short_addendum(&n);
    let made = create(&sa_args(&n, &a, &[]));
    let id = &shape_ids(&made)[1];
    let tip = tip();
    let t: Vec<&str> = tip.iter().map(String::as_str).collect();
    let usual = export(&[&made], &t);
    exit(&usual, 0);
    let new = scan_end(&usual, id);
    let both = export(&[&n, &a], &t);
    let old = scan_end(&both, id);
    assert!(old > new, "{old} > {new}");
    warned(&made.stderr, &e168_text(1, id, old, new), 1);
    // The second run finds the far epoch; the usual one today does not.
    let far = scanned(&export(&[&made], &["--epochs", &format!("0..{old}")]));
    let near = scanned(&usual);
    assert!(near.iter().all(|d| far.contains(d)));
    assert!(far.len() > near.len());
    // Thirteen years later the usual run itself goes past `old`: a fixed
    // range in its place would miss coins.
    let later = export(&[&made], &["--height", "1683280", "--time", "2310000000"]);
    exit(&later, 0);
    assert!(scan_end(&later, id) > old);
}

#[test]
fn e168_second_successor_warned_too() {
    // The far epoch was given by cards that the replaced card replaced.
    let n = nx(&[]);
    let a = short_addendum(&n);
    let s1 = create(&sa_args(&n, &a, &[]));
    let mut v = s(&["--supersedes", &s1.value(), "--card", &n.value()]);
    v.extend(s(&["--card", &a.value(), "--no-other-retired-cards"]));
    v.extend(s(&["--no-other-addenda", "--replace", "@2", "--word1"]));
    v.extend([format!("@2={}", word1('J', 2)), "--keys".to_owned()]);
    v.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('J', 2, 2),
        key('G', 3, 0),
    ]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:J",
        "dan=cosigner:G",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let s2 = create(&v);
    holds(
        &s2.stderr,
        ": with the old cards an address could be taken up to epoch ",
    );
}

#[test]
fn e168_no_addendum_no_word() {
    let n = nx(&[]);
    lacks(&s_(&n).stderr, "an address could be taken up to epoch");
}

// ---- errata E169: a replaced card's advice ---------------------------------

fn e169_current(d: &str, live: &str) -> String {
    format!(
        "card {d} is retired: successor {live} replaces it. When you move funds from here, send them to an address that `mr address` gives on card {live} (with `--kits-updated {live}`). A shape that card {live} carries over has the same addresses there, and its funds may stay. Only while some kit does not have card {live} yet does a routine migration stay inside this card's set (step 5 of that card's order): for that one run this without card {live}"
    )
}

fn e169_member(d: &str, live: &str) -> String {
    format!(
        "card {d} is retired: successor {live} replaces it. In step (3), \"the address `mr address` gave\" is one that it gave on card {live}, never one of this card (only while some kit does not have card {live} yet does a routine migration stay inside this card's set, as step 5 of that card's order says); an heir who spends after the owner sends to a wallet of their own. If a seed of this card may be in other hands, follow `mr procedure a-seed-plate-or-signer-is-stolen` step 3 instead"
    )
}

fn current(cards: &[&Made], rest: &[&str]) -> Output {
    let mut c = Cmd::new("current").card(cards[0]).net();
    for x in &cards[1..] {
        c = c.flag_card(x);
    }
    c.with(&["--lead", "2y"]).with(rest).tip().go()
}

#[test]
fn e169_current_retired_names_successor() {
    let n = nx(&[]);
    let live = s_(&n);
    let o = current(&[&n, &live], &["--shape", "1"]);
    exit(&o, 0);
    holds(&out(&o), &e169_current(&n.digest, &live.digest));
    lacks(&out(&o), "migrate to slot");
    // Without the successor nothing is known of it: as before.
    let o = current(&[&n], &["--shape", "1"]);
    exit(&o, 0);
    holds(&out(&o), "migrate to slot 0 of epoch 1");
    lacks(&out(&o), "is retired");
    // The live card itself.
    let o = current(&[&live, &n], &["--shape", "1"]);
    exit(&o, 0);
    holds(&out(&o), "migrate to slot 0 of epoch 1");
    // The address it sends to.
    let o = Cmd::new("address")
        .card(&live)
        .net()
        .flag_card(&n)
        .with(&["--kits-updated", &live.digest, "--shape", "0"])
        .with(&["--epoch", "0", "--slot", "0", "--index", "0"])
        .seeds(&[words('B', 0), words('C', 1), words('H', 2)])
        .tip()
        .go();
    exit(&o, 0);
    assert_eq!(address_lines(&o), 1);
}

#[test]
fn e169_the_api_says_the_same() {
    use mr_codec::api::{self, ChainRequest, CurrentRequest, LeadValue, SlotResult, TipRequest};
    let n = nx(&[]);
    let live = s_(&n);
    let lead = |days: i64, t: &str| LeadValue {
        seconds: days * 86_400,
        text: t.to_owned(),
    };
    let req = CurrentRequest {
        card: n.strings.clone(),
        chain: ChainRequest {
            card: vec![live.value()],
        },
        shape: Some(1),
        tip: TipRequest {
            height: 1_000_000,
            time: 1_900_000_000,
            accept_tip: false,
        },
        lead: lead(730, "2y"),
        min_lead: lead(30, "30"),
        min_lead_given: false,
        slot: None,
        beyond_horizon: false,
    };
    let answer = std::thread::Builder::new()
        .stack_size(mr_codec::par::STACK_BYTES)
        .spawn(move || api::current(req, NET))
        .expect("a thread")
        .join()
        .expect("no panic")
        .expect("an answer");
    let SlotResult::Epoch {
        migration,
        migrating,
        ..
    } = &answer.slots[0].result
    else {
        panic!("{answer:?}");
    };
    assert_eq!(migration, &e169_current(&n.digest, &live.digest));
    assert!(migrating.is_empty());
}

#[test]
fn e169_open_row_of_a_retired_card() {
    let rows = crate::root_fixtures::write_shapes_file("keep off open\n");
    let open = format!(
        "wsh(or_d(pk(@0),or_d(pk(@2),and_v(v:pk(@1),after(1100000)))))\nslots {rows}\nepochs\ndelta-blocks 52560"
    );
    let n = create(&with_shapes(n_args(&[]), &[SWEPT, &open]));
    let live = s_(&n);
    let row = ["--shape", "1", "--slot", "1"];
    let o = current(&[&n], &row);
    exit(&o, 0);
    holds(&out(&o), "slot 1 is an open row at epoch ");
    holds(&out(&o), "if you are migrating: ");
    let o = current(&[&n, &live], &row);
    exit(&o, 0);
    lacks(&out(&o), "is an open row");
    lacks(&out(&o), "if you are migrating: ");
    holds(&out(&o), &e169_current(&n.digest, &live.digest));
    // The api, which the wallets read, leaves the same lines out.
    use mr_codec::api::{self, ChainRequest, CurrentRequest, LeadValue, SlotResult, TipRequest};
    let migrating = |card: Vec<String>| {
        let req = CurrentRequest {
            card: n.strings.clone(),
            chain: ChainRequest { card },
            shape: Some(1),
            tip: TipRequest {
                height: 1_000_000,
                time: 1_900_000_000,
                accept_tip: false,
            },
            lead: LeadValue {
                seconds: 730 * 86_400,
                text: "2y".to_owned(),
            },
            min_lead: LeadValue {
                seconds: 30 * 86_400,
                text: "30".to_owned(),
            },
            min_lead_given: false,
            slot: Some(1),
            beyond_horizon: false,
        };
        let answer = std::thread::Builder::new()
            .stack_size(mr_codec::par::STACK_BYTES)
            .spawn(move || api::current(req, NET))
            .expect("a thread")
            .join()
            .expect("no panic")
            .expect("an answer");
        match &answer.slots[0].result {
            SlotResult::Epoch { migrating, .. } => migrating.clone(),
            _ => panic!("{answer:?}"),
        }
    };
    assert_eq!(migrating(vec![]).len(), 1);
    assert!(migrating(vec![live.value()]).is_empty());
}

#[test]
fn e169_member_retired_warns() {
    let n = nx(&[]);
    let live = s_(&n);
    let spend = |cards: &[&Made], seeds: &[String], tip: &[&str]| {
        let mut c = Cmd::new("member").card(cards[0]).net();
        for x in &cards[1..] {
            c = c.flag_card(x);
        }
        c.with(&["--shape", "1", "--epoch", "0", "--slot", "0"])
            .with(&["--for-spend", "--as", "descriptor"])
            .seeds(seeds)
            .with(tip)
            .go()
    };
    let now = ["--height", "1000000", "--time", "1900000000"];
    let both = [words('B', 0), words('C', 1)];
    let o = spend(&[&n, &live], &both, &now);
    exit(&o, 0);
    warned(&err(&o), &e169_member(&n.digest, &live.digest), 1);
    lacks(&err(&o), "migrate on spend");
    lacks(&all(&o), "take addresses from the successor");
    let o = spend(&[&n], &both, &now);
    exit(&o, 0);
    holds(&err(&o), "migrate on spend");
    lacks(&err(&o), "is retired");
}

// ---- errata E170: every shape's refusals at once ---------------------------

/// A first card's output over `blocks` and `extra`.
fn first(blocks: &[&str], extra: &[&str]) -> Output {
    create_output(&with_shapes(n_args(extra), blocks))
}

fn three(h: u32, delta: u32) -> String {
    format!(
        "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after({h}))))\nslots none\nepochs\ndelta-blocks {delta}"
    )
}

fn two(h: u32, delta: u32) -> String {
    format!(
        "wsh(or_d(pk(@0),and_v(v:pk(@1),after({h}))))\nslots none\nepochs\ndelta-blocks {delta}"
    )
}

#[test]
fn e170_late_unlock_of_every_shape() {
    let b = [three(1_900_000, 52_560), two(2_500_000, 52_560)];
    let b = [b[0].as_str(), b[1].as_str()];
    let o = first(&b, &[]);
    exit(&o, 8);
    let e = err(&o);
    let head = "paths that open in 2046 or later, by the earliest estimate:";
    holds(&e, &format!("mr: shape 0: {head}\nshape 0: "));
    holds(&e, &format!("\nshape 1: {head}\nshape 1: "));
    holds(&e, "(block 1,900,000)");
    holds(&e, "(block 2,500,000)");
    assert_eq!(e.matches("why: ").count(), 1, "{e}");
    assert_eq!(e.matches("override: ").count(), 1, "{e}");
    holds(&e, "override: --accept-late-unlock");
    lacks(&out(&o), "mr1");
    exit(&first(&b, &["--accept-late-unlock"]), 0);
}

#[test]
fn e170_two_guards_grouped() {
    let b = [three(1_100_000, 10_000), two(1_900_000, 10_000)];
    let b = [b[0].as_str(), b[1].as_str()];
    let o = first(&b, &[]);
    exit(&o, 8);
    let e = err(&o);
    let small = e.find("override: --small-delta").expect("the first guard");
    let late = e
        .find("override: --accept-late-unlock")
        .expect("the second guard");
    assert!(small < late, "{e}");
    // Both shapes' lines of the first guardrail stand before its flag.
    assert!(e.find("\nshape 1: ").expect("shape 1") < small, "{e}");
    for (one, other) in [
        ("--small-delta", "--accept-late-unlock"),
        ("--accept-late-unlock", "--small-delta"),
    ] {
        let o = first(&b, &[one]);
        exit(&o, 8);
        holds(&err(&o), &format!("override: {other}"));
        lacks(&err(&o), &format!("override: {one}"));
    }
    exit(&first(&b, &["--small-delta", "--accept-late-unlock"]), 0);
}

#[test]
fn e170_a_refusal_without_a_flag_comes_after() {
    // Past 2140: no flag. What a flag overrides is said first.
    let b = [three(1_900_000, 52_560), two(9_900_000, 52_560)];
    let b = [b[0].as_str(), b[1].as_str()];
    let o = first(&b, &[]);
    exit(&o, 8);
    holds(&err(&o), "shape 0: ");
    holds(&err(&o), "override: --accept-late-unlock");
    let o = first(&b, &["--accept-late-unlock"]);
    exit(&o, 2);
    holds(&err(&o), "2140");
}

#[test]
fn e170_open_slot_needed_by_one_shape() {
    let rows = crate::root_fixtures::write_shapes_file("keep open\n");
    let open = format!(
        "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1100000))))\nslots {rows}\nepochs\ndelta-blocks 52560\nown-wallet 1"
    );
    let shut = two(1_100_000, 52_560);
    let o = first(&[&open, &shut], &["--open-slot"]);
    exit(&o, 0);
    lacks(&err(&o), "changes nothing");
    let text = "`--open-slot`: no row of this card needs it at `create`; the flag changes nothing";
    let o = first(&[&three(1_100_000, 52_560), &shut], &["--open-slot"]);
    exit(&o, 0);
    warned(&err(&o), text, 1);
    lacks(&err(&o), &format!("shape 0: {text}"));
}

#[test]
fn e170_warnings_name_their_shape() {
    let b = [three(1_100_000, 52_560), two(1_100_000, 105_120)];
    let o = first(&[&b[0], &b[1]], &[]);
    exit(&o, 0);
    for k in [0, 1] {
        holds(
            &err(&o),
            &format!("warning: shape {k}: slot 0 ends at epoch "),
        );
    }
    lacks(&err(&o), "warning: slot 0 ends at epoch ");
    // What is true of every shape alike is said once, as on one shape.
    let b = [three(1_100_000, 52_560), two(1_100_000, 52_560)];
    let o = first(&[&b[0], &b[1]], &[]);
    exit(&o, 0);
    assert_eq!(err(&o).matches("slot 0 ends at epoch ").count(), 1);
    holds(&err(&o), "warning: slot 0 ends at epoch ");
}

#[test]
fn e170_one_shape_as_before() {
    let o = first(&[&three(1_900_000, 10_000)], &[]);
    exit(&o, 8);
    lacks(&err(&o), "shape 0");
    holds(&err(&o), "override: --small-delta");
    // One guardrail at a time, as before.
    lacks(&err(&o), "override: --accept-late-unlock");
    let o = first(&[&three(1_100_000, 52_560)], &["--open-slot"]);
    exit(&o, 0);
    holds(&err(&o), "warning: slot 0 ends at epoch ");
    warned(
        &err(&o),
        "`--open-slot`: no row of this card needs it at `create`; the flag changes nothing",
        1,
    );
}

// ---- errata E171: a seat with no key in the run ----------------------------

#[test]
fn e171_unused_seat_has_no_key_line() {
    let n = n();
    let a = a(&n);
    for i in [1, 2] {
        let l = a
            .lines()
            .into_iter()
            .find(|l| l.starts_with(&format!("  @{i} ")) && l.contains("fingerprint"))
            .expect("the role table's row");
        holds(&l, ", key left out, path m/270028'/1'/");
        assert!(l.ends_with(": on no spending path"), "{l}");
        lacks(&l, "pubkey");
    }
    let line = a
        .lines()
        .into_iter()
        .find(|l| l.contains("--keys \"@0=") && l.contains("from now on"))
        .expect("the stored --keys line");
    let words = shell_words(&line[line.find("--keys ").expect("--keys")..]);
    let keys: Vec<String> = words[1..]
        .iter()
        .filter(|w| w.starts_with('@'))
        .cloned()
        .collect();
    assert_eq!(keys, [key('B', 0, 0), key('G', 3, 0)], "{line}");
    let o = Cmd::new("verify")
        .card(&a)
        .net()
        .flag_card(&n)
        .keys(&keys)
        .go();
    exit(&o, 0);
    holds(&out(&o), "verify: passed");
}

// ---- errata E172: one key at two seats -------------------------------------

/// An upgraded card whose three seats share one path; its plates.
fn shared(fps: bool) -> (Up, Vec<String>, Vec<String>) {
    let mut u = Up::new("wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1260000))))");
    u.paths = Paths::Shared;
    u.md1_fps = fps;
    u.witness = W::Md1;
    if !fps {
        u = u.with(&["--no-fingerprints"]).accept_letters();
    }
    let o = u.run();
    exit(&o, 0);
    let card = card_of(&o);
    let plates = (0..3u8)
        .map(|i| {
            let seed = u.seed(i);
            let kc = mk_codec::KeyCard::new(
                Vec::new(),
                fps.then(|| seed.master_fingerprint()),
                u.path(i),
                u.xpub(i),
            );
            mk_codec::encode(&kc).expect("mk1").join(" ")
        })
        .collect();
    (u, card, plates)
}

const ONE_KEY: &str = "mr: seats @0 and @1 would both get one key, and no wallet of this card has that. If you gave a seat number with a plate (`@i=`), check it. If it is right, or you gave none, `mr` put a plate at a seat by its path alone: give the mk1 plate of every seat with that path, each with its own `@i=`; or, where your seeds fill both seats, leave the plate out";

fn e172_run(verb: &str, card: &[String], keys: &[String], seeds: &[String]) -> Output {
    let mut c = Cmd::new(verb).vals(card).net();
    c = match verb {
        "member" => c
            .with(&["--epoch", "0", "--slot", "0", "--for-spend"])
            .with(&["--as", "descriptor"])
            .tip(),
        _ => c.with(&["--epochs", "0..0", "--accept-unconfirmed-seeds"]),
    };
    if !keys.is_empty() {
        c = c.keys(keys);
    }
    c.seeds(seeds).go()
}

/// The public keys of each `wsh(…)` descriptor in `t`, in order.
fn xpubs(t: &str) -> std::collections::BTreeSet<Vec<String>> {
    t.split(|c: char| c == '"' || c.is_whitespace())
        .filter(|w| w.starts_with("wsh(") && w.contains("tpub"))
        .map(|w| {
            w.match_indices("tpub")
                .map(|(i, _)| {
                    let x: String = w[i..]
                        .chars()
                        .take_while(char::is_ascii_alphanumeric)
                        .collect();
                    let x: bitcoin::bip32::Xpub = x.parse().expect("an xpub");
                    x.public_key.to_string()
                })
                .collect()
        })
        .collect()
}

#[test]
fn e172_wrong_seat_number_refused() {
    for fps in [true, false] {
        let (u, card, plates) = shared(fps);
        let seeds: Vec<String> = (0..3).map(|i| u.seed(i).words_text().to_string()).collect();
        let o = e172_run("member", &card, &[format!("@1={}", plates[0])], &seeds);
        exit(&o, 2);
        has_line(&err(&o), ONE_KEY);
        assert_eq!(out(&o), "");
    }
}

#[test]
fn e172_the_ways_out_run() {
    for fps in [true, false] {
        let (u, card, plates) = shared(fps);
        let seeds: Vec<String> = (0..3).map(|i| u.seed(i).words_text().to_string()).collect();
        let right: Vec<String> = (0..3).map(|i| u.xpub(i).public_key.to_string()).collect();
        let numbered: Vec<String> = plates
            .iter()
            .enumerate()
            .map(|(i, p)| format!("@{i}={p}"))
            .collect();
        for keys in [numbered, Vec::new()] {
            for verb in ["member", "export"] {
                let o = e172_run(verb, &card, &keys, &seeds);
                exit(&o, 0);
                let got = xpubs(&out(&o));
                assert!(got.contains(&right), "{verb}: {got:?} has {right:?}");
            }
        }
    }
}

#[test]
fn e172_export_leaves_it_out() {
    // A card without fingerprints and one right plate with its number: the
    // rule puts it at @0 too.
    let (u, card, plates) = shared(false);
    let seeds: Vec<String> = (0..3).map(|i| u.seed(i).words_text().to_string()).collect();
    let right: Vec<String> = (0..3).map(|i| u.xpub(i).public_key.to_string()).collect();
    let o = e172_run("export", &card, &[format!("@1={}", plates[1])], &seeds);
    exit(&o, 0);
    let got = xpubs(&out(&o));
    assert!(got.contains(&right), "{got:?} has {right:?}");
    for x in &got {
        let one: std::collections::BTreeSet<&String> = x.iter().collect();
        assert_eq!(one.len(), x.len(), "one key at two seats: {x:?}");
    }
    holds(
        &err(&o),
        "1 of 2 candidate seatings left out: it puts one key at two seats, which no wallet of this card does",
    );
    // The plate of @0 with @1's number: no candidate is left.
    let o = e172_run("export", &card, &[format!("@1={}", plates[0])], &seeds);
    exit(&o, 2);
    has_line(&err(&o), ONE_KEY);
    assert!(xpubs(&out(&o)).is_empty());
}

// ---- errata E173: the live card first; `--sibling` cards -------------------

fn older_seat(item: &str, i: u8, now: char, old: char, d: &str) -> String {
    format!(
        "`{item}` names the seed that seat @{i} has now, {now}. On the replaced card {d} seat @{i} was {old}: if what you name is {old}'s, run this again with card {d} as the card and this one with `--card`"
    )
}

#[test]
fn e173_live_card_first_warns() {
    let n = n();
    let live = s_(&n);
    let o = los_on(&[&live, &n], "ms1@2 --held @0");
    exit(&o, 0);
    warned(&err(&o), &older_seat("ms1@2", 2, 'H', 'F', &n.digest), 1);
    let o = los_on(&[&live, &n], "ms1@0 --held @1");
    exit(&o, 0);
    lacks(&err(&o), "On the replaced card");
    // The run that it names.
    let o = los_on(&[&n, &live], "ms1@2 --held @0");
    exit(&o, 0);
    holds(&out(&o), "the ms1 plate of F");
    lacks(&err(&o), "On the replaced card");
}

#[test]
fn e173_two_old_letters() {
    let n = n();
    let s1 = s_(&n);
    let mut v = s(&["--supersedes", &s1.value(), "--card", &n.value()]);
    v.extend(s(&["--no-other-retired-cards", "--no-other-addenda"]));
    v.extend(s(&["--replace", "@2", "--word1"]));
    v.extend([format!("@2={}", word1('J', 2)), "--keys".to_owned()]);
    v.extend([key('B', 0, 0), key('C', 1, 0), key('J', 2, 2)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:J",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let live = create(&v);
    let o = los_on(&[&live, &s1, &n], "ms1@0 --held @2");
    exit(&o, 0);
    let e = err(&o);
    let h = older_seat("--held @2", 2, 'J', 'H', &s1.digest);
    let f = older_seat("--held @2", 2, 'J', 'F', &n.digest);
    warned(&e, &h, 1);
    warned(&e, &f, 1);
    assert!(e.find(&h) < e.find(&f), "in the order given:\n{e}");
}

/// HS's successor whose hot seat @2 is a child of F (no seat's letter).
fn hs_successor(hs: &Made) -> Made {
    let mut v = s(&[
        "--supersedes",
        &hs.value(),
        "--no-other-addenda",
        "--replace",
        "@2",
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(s(&["--hot-child", "F:24", "--first-hot-child", "F"]));
    v.extend(s(&["--seeds", &words('F', NO_SEAT)]));
    v.extend(roles(&["alice=creator:B,D,F", "bob=heir:D"]));
    create(&v)
}

#[test]
fn e173_hot_child_of_the_replaced_card() {
    let hs = hs();
    let live = hs_successor(&hs);
    let child = |m: &Made| {
        let (p, len, i, x) = hot_entry(m).expect("a hot entry");
        (format!("{p}/{len}/{i}"), x)
    };
    let ((now, x), (old, y)) = (child(&live), child(&hs));
    let letter = |l: u8| mr_codec::header::letter_char(l);
    let text = format!(
        "`hot` names the hot child that this set has now, {now} (letter {}). On the replaced card {} it was {old} (letter {}): if the device held {}, run this again with card {} as the card and this one with `--card`",
        letter(x),
        hs.digest,
        letter(y),
        letter(y),
        hs.digest
    );
    let o = los_on(&[&live, &hs], "hot --held @0");
    exit(&o, 0);
    warned(&err(&o), &text, 1);
    let o = los_on(&[&hs, &live], "hot --held @0");
    exit(&o, 0);
    lacks(&err(&o), "On the replaced card");
}

#[test]
fn e173_old_seat_was_the_hot_seat() {
    // `ms1@2` on HS's successor: seat @2 is the hot seat on both cards, and
    // the run that the warning names says which word to use.
    let hs = hs();
    let live = hs_successor(&hs);
    let o = los_on(&[&live, &hs], "ms1@2 --held @0");
    assert_ne!(o.status.code(), Some(0));
    holds(&err(&o), "`hot`");
}

/// What `n` had where its successor has nothing: the end of a refusal.
fn older_end(n: &Made, was: &str, if_: &str) -> String {
    format!(
        " On the replaced card {} {was}: if {if_}, run this again with card {} as the card and this one with `--card`",
        n.digest, n.digest
    )
}

#[test]
fn e173_seat_that_only_the_replaced_card_has() {
    let n = n();
    // A room successor that leaves @2 out.
    let mut v = with_shapes(r_args(&n, &[]), &[N_BLOCKS[1]]);
    v = swap(v, "carol=cosigner:F", "carol=cosigner:C");
    v.retain(|x| *x != key('F', 2, 1) && x != "--hot-cold-seed");
    let live = create(&v);
    let end = older_end(&n, "seat @2 was F", "what you name is F's");
    for item in ["ms1@2", "signer@2", "@2", "mk1@2"] {
        let o = los_on(&[&live, &n], &format!("{item} --held none"));
        exit(&o, 2);
        has_line(
            &err(&o),
            &format!(
                "mr: `{item}`: card {} has no seat @2; its seats are @0 and @1.{end}",
                live.digest
            ),
        );
    }
    let o = los_on(&[&live, &n], "ms1@0 --held @2");
    exit(&o, 2);
    holds(&err(&o), &end);
    // The run that it names, and the card alone, of which nothing older is
    // known.
    exit(&los_on(&[&n, &live], "ms1@2 --held none"), 0);
    let o = los_on(&[&live], "ms1@2 --held none");
    exit(&o, 2);
    lacks(&err(&o), "On the replaced card");
}

#[test]
fn e173_seat_that_a_given_addendum_has() {
    // The card has no @3, an addendum given has: named first, with the run
    // that answers; then what the replaced cards had there.
    let n = n();
    let a = a(&n);
    let live = |what: char, d: &str| {
        format!(
            " On card {d}, an addendum given here, seat @3 is {what}: if what you name is {what}'s, run this again with card {d} as the card and this one with `--card`"
        )
    };
    for item in ["ms1@3", "signer@3", "@3", "mk1@3"] {
        let o = los_on(&[&n, &a], &format!("{item} --held none"));
        exit(&o, 2);
        let want = format!(
            "mr: `{item}`: card {} has no seat @3; its seats are @0, @1 and @2.{}",
            n.digest,
            live('G', &a.digest)
        );
        has_line(&err(&o), &want);
    }
    exit(&los_on(&[&a, &n], "ms1@3 --held none"), 0);
    // A room successor without @3, its addendum with another seed there, and
    // the two replaced cards.
    let mut v = with_shapes(r_args(&n, &[]), &[N_BLOCKS[0]]);
    v = swap(v, "--no-other-addenda", "--card");
    let at = v.iter().position(|x| x == "--card").expect("the flag") + 1;
    v.insert(at, a.value());
    let r = create(&v);
    let mut v = s(&["--addendum-to", &r.value(), "--card", &n.value()]);
    v.extend(s(&["--card", &a.value(), "--no-other-retired-cards"]));
    v.push("--no-other-addenda".to_owned());
    v.extend(s(&["--shapes", &shapes(&["wsh(multi(2,@0,@3))"])]));
    v.extend(s(&["--word1", &format!("@3={}", word1('J', 3)), "--keys"]));
    v.extend([key('B', 0, 1), key('J', 3, 0)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    v.extend(roles(&["dan=cosigner:J"]));
    v.push("--hot-cold-seed".to_owned());
    let x = create(&v);
    let o = los_on(&[&r, &n, &a, &x], "ms1@3 --held none");
    exit(&o, 2);
    holds(
        &err(&o),
        &format!(
            "its seats are @0, @1 and @2.{}. On the replaced card {} seat @3 was G: ",
            live('J', &x.digest),
            a.digest
        ),
    );
    exit(&los_on(&[&x, &r, &n, &a], "ms1@3 --held none"), 0);
}

/// `hs` or `hn`'s room successor whose shape leaves the hot seat @2 out.
fn without_hot_seat(n: &Made, creator: &str) -> Made {
    let mut v = s(&[
        "--supersedes",
        &n.value(),
        "--no-other-addenda",
        "--room",
        "8",
        "--shapes",
        &shapes(&[crate::root_fixtures::J1_TEMPLATE]),
        "--keys",
    ]);
    v.extend([key('B', 0, 1), key('D', 1, 1)]);
    v.extend(roles(&[&format!("alice=creator:{creator}"), "bob=heir:D"]));
    create(&v)
}

#[test]
fn e173_hot_seat_that_only_the_replaced_card_has() {
    let hs = hs();
    let live = without_hot_seat(&hs, "B,D");
    let (p, len, i, x) = hot_entry(&hs).expect("a hot entry");
    let x = mr_codec::header::letter_char(x);
    let text = format!(
        "mr: `hot`: this card has no hot seat; name the signer by the seat whose seed it held, as `signer@<i>`.{}",
        older_end(
            &hs,
            &format!("the hot child was {p}/{len}/{i} (letter {x})"),
            &format!("the device held {x}")
        )
    );
    let o = los_on(&[&live, &hs], "hot --held @0");
    exit(&o, 2);
    has_line(&err(&o), &text);
    // The run that it names: the device alone spends the old hot wallet.
    let o = los_on(&[&hs, &live], "hot --held @0");
    exit(&o, 0);
    holds(&out(&o), "EMERGENCY");
    holds(
        &out(&o),
        &format!("the hot wallet that is child {len}/{i} of seed {p}"),
    );
}

const SIBLINGS: &str = "the `--sibling` cards are not judged: this run takes only their letters out of the free ones. If a seed or device that you name may also be on one of them, run `mr lost-or-stolen` again with that card as the card, and name the same things by that card's seats";

#[test]
fn e173_sibling_not_judged_said() {
    let n = n();
    // Another set, with seed F alone at its @0.
    let mut v = s(&[
        "--shapes",
        &shapes(&[
            "wsh(or_d(pk(@0),and_v(v:pk(@1),after(1200000))))\nslots none\nepochs\ndelta-blocks 52560",
        ]),
        "--seat-map",
        "F,P",
        "--sibling",
        &n.value(),
        "--keys",
    ]);
    v.extend([
        format!("@0={}", record_at(&seed('F', 2), 0, 0)),
        key('P', 1, 0),
    ]);
    v.extend(roles(&["alice=creator:F", "zoe=heir:P"]));
    let sib = create(&v);
    let run = |with: Option<&Made>| {
        let mut a = los_args(&[&n], "ms1@2 --held @0");
        if let Some(c) = with {
            a.extend(["--sibling".to_owned(), c.value()]);
        }
        let o = crate::fj3_common::los(&a);
        exit(&o, 0);
        out(&o)
    };
    let t = run(Some(&sib));
    assert_eq!(count_line(&t, SIBLINGS), 1, "{t}");
    assert_eq!(count_line(&run(None), SIBLINGS), 0);
    // A card of the chain itself.
    assert_eq!(count_line(&run(Some(&n)), SIBLINGS), 0);
    // The run that it names.
    let o = los_on(&[&sib], "ms1@0 --held none");
    exit(&o, 0);
    holds(&out(&o), "EMERGENCY");
}

// ---- errata E174: what a removed seed still spends alone -------------------

fn removed(l: char, wallets: &str, several: bool) -> String {
    let (its, they) = if several {
        ("their", "they hold")
    } else {
        ("its", "it holds")
    };
    format!(
        "this card does not use seed {l} any more, and whoever has it spends {wallets} with no other key. None of the numbered steps that this run prints moves {its} coins. If seed {l} was stolen, or someone else may know it, move them now, to an address that seed {l} does not sign for. If not, keep a plate that gives seed {l} back (its ms1 plate, or its root's) as long as {they} coins"
    )
}

fn gone_note(entry: &str, l: char) -> String {
    format!(
        "{entry}: not restorable from this kit: this card does not use seed {l} any more, and seed {l} alone spends this account: if someone else may have seed {l}, its coins must be moved; if not, keep a plate that gives seed {l} back for it"
    )
}

#[test]
fn e174_replaced_seed_account_named() {
    let n = create(&n_args(&[
        "--bundle-account",
        "F:84:0",
        "--bundle-account",
        "held:86:1",
    ]));
    let live = s_(&n);
    warned(
        &live.stderr,
        &removed(
            'F',
            "BIP 84 account 0 of seed F and BIP 86 account 1 of seed F",
            true,
        ),
        1,
    );
    holds(&live.stdout, &gone_note("F:84:0", 'F'));
    lacks(&live.stdout, "add seed F's ms1 plate");
    let list = |m: &Made| m.card().header.bundle.clone();
    assert_eq!(list(&live), list(&n), "the list is kept");
    // The next successor: no seat has F, and its note does not come back.
    let mut v = s(&["--supersedes", &live.value(), "--card", &n.value()]);
    v.extend(s(&["--no-other-retired-cards", "--no-other-addenda"]));
    v.extend(s(&["--replace", "@1", "--word1"]));
    v.extend([format!("@1={}", word1('J', 1)), "--keys".to_owned()]);
    v.extend([key('B', 0, 0), key('J', 1, 1), key('H', 2, 1)]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:J",
        "carol=cosigner:H",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let next = create(&v);
    holds(&next.stdout, &gone_note("F:84:0", 'F'));
    lacks(&next.stdout, "add seed F's ms1 plate");
    warned(
        &next.stderr,
        &removed('C', "BIP 86 account 1 of seed C", false),
        1,
    );
}

#[test]
fn e174_seed_that_an_addendum_added() {
    let mut a = with_shapes(n_args(&["--bundle-account", "held:86:1"]), &[SWEPT]);
    a.retain(|x| x != "--hot-cold-seed");
    let n = create(&a);
    let added = create(&a_args(&n, &[]));
    let mut v = s(&["--supersedes", &n.value(), "--card", &added.value()]);
    v.extend(s(&["--replace", "@3", "--word1"]));
    v.extend([format!("@3={}", word1('J', 3)), "--keys".to_owned()]);
    v.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('F', 2, 0),
        key('J', 3, 1),
    ]);
    v.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:F",
        "dan=cosigner:J",
    ]));
    let live = create(&v);
    warned(
        &live.stderr,
        &removed('G', "BIP 86 account 1 of seed G", false),
        1,
    );
    assert_eq!(live.stderr.matches("does not use seed").count(), 1);
}

#[test]
fn e174_kept_seed_no_word() {
    let n = create(&n_args(&["--bundle-account", "B:84:0"]));
    let live = s_(&n);
    lacks(&live.stderr, "does not use seed");
    lacks(&live.stdout, "does not use seed");
}

#[test]
fn e174_seed_of_no_seat_as_before() {
    // A Lightning seed fills no seat of any card: its plate belongs in a kit.
    let n = create(&n_args(&["--bundle-account", "L:84:0"]));
    let live = s_(&n);
    for m in [&n, &live] {
        holds(&m.stdout, "add seed L's ms1 plate to this kit's role");
        lacks(&m.stderr, "does not use seed");
    }
}

/// The warning on the old hot child; `gone`: the card does not use its
/// parent's seed any more.
fn removed_child(m: &Made, gone: bool) -> String {
    let (p, len, i, _) = hot_entry(m).expect("a hot entry");
    let child = format!("child {len}/{i} of seed {p}");
    let steps = "None of the numbered steps that this run prints moves its coins.";
    if gone {
        format!(
            "{child} is not this card's hot child any more, and this card does not use seed {p} any more: whoever has the old device, or seed {p}, spends the hot wallet that is {child} with no other key. {steps} If that device was stolen or lost, or if seed {p} was stolen or someone else may know it, move them now, to an address that neither of them signs for. If not, keep the device, or a plate that gives seed {p} back (its ms1 plate, or its root's), as long as it holds coins"
        )
    } else {
        format!(
            "{child} is not this card's hot child any more, and whoever has the old device spends the hot wallet that is {child} with no other key. {steps} If that device was stolen or lost, move them now, to an address that it does not sign for. If not, keep it, or a plate that gives seed {p} back, as long as it holds coins"
        )
    }
}

#[test]
fn e174_old_hot_child() {
    // E, the parent, fills no seat of the new card, whose child is F's: one
    // warning names the wallet, with both who spend it.
    let hs = hs();
    let live = hs_successor(&hs);
    warned(&live.stderr, &removed_child(&hs, true), 1);
    lacks(&live.stderr, "warning: this card does not use seed");
}

#[test]
fn e174_old_hot_child_beside_an_account() {
    // The parent's account has the seed's warning, without the hot wallet.
    let mut a = hs_args(&["alice=creator:B,D,E", "bob=heir:D"]);
    a.extend(s(&["--bundle-account", "E:84:0"]));
    let hs = create(&a);
    let live = hs_successor(&hs);
    warned(
        &live.stderr,
        &removed('E', "BIP 84 account 0 of seed E", false),
        1,
    );
    warned(&live.stderr, &removed_child(&hs, true), 1);
    holds(&live.stdout, &gone_note("E:84:0", 'E'));
}

#[test]
fn e174_hot_seat_left_out() {
    // A room successor without the hot seat, after the device was lost: the
    // parent fills no seat (HS), or stays at @0 (HN).
    let hs = hs();
    let live = without_hot_seat(&hs, "B,D");
    warned(&live.stderr, &removed_child(&hs, true), 1);
    lacks(&live.stderr, "warning: this card does not use seed");
    let hn = hn();
    let live = without_hot_seat(&hn, "B,D");
    warned(&live.stderr, &removed_child(&hn, false), 1);
    lacks(&live.stderr, "does not use seed");
}

#[test]
fn e174_old_hot_child_of_a_root_made_seed() {
    use crate::fj2_common::{fxkey, fxwords, rh};
    use crate::root_fixtures::FX1;
    // B, the root's child at @0, goes: both holders. It stays: the device.
    let rh = rh();
    let keys = [fxkey(&FX1, 'B', 0, 0), fxkey(&FX1, 'D', 1, 0)];
    let again = |x: &[&str], k: &str, role: &str, w: &str| {
        let mut v = s(&["--supersedes", &rh.value(), "--no-other-addenda"]);
        v.extend(s(&["--root-letters", "B,D", "--replace", "@2"]));
        v.extend(s(x));
        v.extend(s(&["--seeds", "-", "--keys", k, &keys[1]]));
        v.extend(roles(&[role, "bob=heir:D"]));
        create_after(&v, &format!("{w}\n\n"))
    };
    let stays = again(
        &["--hot-child", "B:24"],
        &keys[0],
        "alice=creator:B",
        &fxwords(&FX1, 'B'),
    );
    warned(&stays.stderr, &removed_child(&rh, false), 1);
    lacks(&stays.stderr, "does not use seed");
    let word = format!("@0={}", word1('H', 0));
    let gone = again(
        &[
            "--replace",
            "@0",
            "--word1",
            &word,
            "--hot-child",
            "H:24",
            "--first-hot-child",
            "H",
        ],
        &key('H', 0, 1),
        "alice=creator:H",
        &words('H', 0),
    );
    warned(&gone.stderr, &removed_child(&rh, true), 1);
    lacks(&gone.stderr, "warning: this card does not use seed");
}

#[test]
fn e174_kept_hot_child_no_word() {
    // A room successor that keeps the hot child.
    let hn = hn();
    let mut v = s(&["--supersedes", &hn.value(), "--no-other-addenda"]);
    v.extend(s(&["--room", "8", "--shapes", &hn_shapes()]));
    v.extend(s(&["--hot-child", "B:24", "--seeds", &words('B', 0)]));
    v.extend(["--keys".to_owned(), key('B', 0, 1), key('D', 1, 1)]);
    v.extend(roles(&HN_ROLES));
    let live = create(&v);
    let child = |m: &Made| hot_entry(m).map(|e| (e.0, e.1, e.2));
    assert_eq!(child(&live), child(&hn));
    lacks(&live.stderr, "hot child any more");
    lacks(&live.stderr, "does not use seed");
}

#[test]
fn e174_carried_hot_wallet_of_a_replaced_seed() {
    // A hot child at no seat stays on the list; its parent B at @0 goes.
    let mut a = n_args(&["--hot-child", "B:24", "--first-hot-child", "B"]);
    a.extend(s(&["--seeds", &words('B', 0)]));
    let n = create(&a);
    let mut v = s(&["--supersedes", &n.value(), "--no-other-addenda"]);
    v.extend(s(&["--replace", "@0", "--word1"]));
    v.extend([format!("@0={}", word1('H', 0)), "--keys".to_owned()]);
    v.extend([key('H', 0, 1), key('C', 1, 0), key('F', 2, 0)]);
    v.extend(roles(&[
        "alice=creator:H",
        "bob=heir:C",
        "carol=cosigner:F",
    ]));
    v.push("--hot-cold-seed".to_owned());
    let live = create(&v);
    let child = |m: &Made| hot_entry(m).expect("a hot entry");
    assert_eq!(child(&live), child(&n));
    let (p, len, i, _) = child(&n);
    warned(
        &live.stderr,
        &removed(
            'B',
            &format!("the hot wallet that is child {len}/{i} of seed {p}"),
            false,
        ),
        1,
    );
    lacks(&live.stderr, "hot child any more");
    holds(
        &live.stdout,
        &format!(
            "B/{len}/{i}:86:0: not restorable from this kit: this card does not use seed B any more, and seed B alone, or the hot device alone, spends this account: if someone else may have either, its coins must be moved; if not, keep a plate that gives seed B back for it"
        ),
    );
}

/// A first card whose hot seat @0 is a child of B, which stays at @2.
fn hot_beside_its_parent() -> Made {
    let mut a = s(&[
        "--shapes",
        &shapes(&[
            "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))",
            "wsh(or_d(pk(@2),and_v(v:pkh(@1),older(52560))))",
        ]),
        "--seat-map",
        "hot,C,B",
        "--hot-child",
        "B:24",
        "--hot",
        "@0",
        "--first-hot-child",
        "B",
        "--seeds",
        &words('B', 0),
        "--keys",
    ]);
    a.extend([
        key('C', 1, 0),
        format!("@2={}", record_at(&seed('B', 0), 2, 0)),
    ]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    a.push("--hot-cold-seed".to_owned());
    create(&a)
}

#[test]
fn e174_old_hot_child_of_a_seed_that_stays() {
    let n = hot_beside_its_parent();
    assert_eq!(hot_entry(&n).expect("a hot entry").0, 'B');
    let mut v = s(&["--supersedes", &n.value(), "--no-other-addenda"]);
    v.extend(s(&["--replace", "@0", "--hot-child", "B:24"]));
    v.extend(s(&["--seeds", &words('B', 0), "--keys"]));
    v.extend([
        key('C', 1, 0),
        format!("@2={}", record_at(&seed('B', 0), 2, 0)),
    ]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    v.push("--hot-cold-seed".to_owned());
    let live = create(&v);
    warned(&live.stderr, &removed_child(&n, false), 1);
    lacks(&live.stderr, "does not use seed");
}

/// The successor of `cards[0]`, the older cards after it: `flags`, then the
/// keys, the roles of alice's letters `alice` and `rest`, and the seed `w`.
fn next_of(cards: &[&Made], flags: &[&str], keys: &[String], alice: &str, w: &str) -> Made {
    let mut v = s(&[
        "--supersedes",
        &cards[0].value(),
        "--no-other-retired-cards",
    ]);
    // A third key is that of an addendum given.
    if keys.len() == 2 {
        v.push("--no-other-addenda".to_owned());
    }
    for c in &cards[1..] {
        v.extend(s(&["--card", &c.value()]));
    }
    v.extend(s(flags));
    if !w.is_empty() {
        v.extend(s(&["--seeds", w]));
    }
    v.push("--keys".to_owned());
    v.extend(keys.iter().cloned());
    v.extend(roles(&[&format!("alice=creator:{alice}"), "bob=heir:D"]));
    if keys.len() > 2 {
        v.extend(roles(&["dan=cosigner:G"]));
        v.push("--hot-cold-seed".to_owned());
    }
    create(&v)
}

/// Seat @0's seed B goes and H comes, with a child of H at the hot seat.
fn h_for_b(cards: &[&Made], round: u32, more: &[String]) -> Made {
    let word = format!("@0={}", word1('H', 0));
    let mut keys = vec![key('H', 0, round), key('D', 1, round - 1)];
    keys.extend(more.iter().cloned());
    let mut flags = vec!["--replace", "@0", "--word1", &word];
    let hot = hot_entry(cards[0]).is_some();
    if hot {
        flags.extend(["--replace", "@2", "--hot-child", "H:24"]);
        flags.extend(["--first-hot-child", "H"]);
    }
    let w = if hot { words('H', 0) } else { String::new() };
    next_of(cards, &flags, &keys, "H,D", &w)
}

#[test]
fn e174_hot_child_of_an_older_card() {
    // HN's hot wallet is child 24/0 of B, its successor's child 24/1. Then B
    // goes: whoever has it spends both, and the run has both cards.
    let hn = hn();
    let s1 = hn1(&hn);
    let live = h_for_b(&[&s1, &hn], 1, &[]);
    for c in [&s1, &hn] {
        warned(&live.stderr, &removed_child(c, true), 1);
    }
    // B stays, and the hot seat gets child 24/2: child 24/0 had its word when
    // it left. Then B goes, on the fourth card: all three.
    let keep = [key('B', 0, 0), key('D', 1, 0)];
    let next = ["--replace", "@2", "--hot-child", "B:24"];
    let s2 = next_of(&[&s1, &hn], &next, &keep, "B,D", &words('B', 0));
    warned(&s2.stderr, &removed_child(&s1, false), 1);
    lacks(&s2.stderr, "child 24/0 of seed B is not");
    let live = h_for_b(&[&s2, &hn, &s1], 1, &[]);
    for c in [&s2, &s1, &hn] {
        warned(&live.stderr, &removed_child(c, true), 1);
    }
    // An addendum of the second card in between.
    let more = ["--card", &hn.value(), "--no-other-retired-cards"];
    let a = create(&ah_args(&s1, &more));
    let live = h_for_b(&[&s1, &a, &hn], 1, &[key('G', 3, 0)]);
    for c in [&s1, &hn] {
        warned(&live.stderr, &removed_child(c, true), 1);
    }
    // After a successor without a hot seat, no list but HN's has the child.
    let room = without_hot_seat(&hn, "B,D");
    let live = h_for_b(&[&room, &hn], 2, &[]);
    warned(&live.stderr, &removed_child(&hn, true), 1);
}

// ---- errata E175: right plates of the seats that stay ----------------------

/// `args` with the values of `@i=` replaced by `plate`.
fn with_plate(args: Vec<String>, i: u8, plate: &str) -> Vec<String> {
    let at = format!("@{i}=[");
    let mut done = 0;
    let v = args
        .into_iter()
        .map(|x| {
            if x.starts_with(&at) {
                done += 1;
                format!("@{i}={plate}")
            } else {
                x
            }
        })
        .collect();
    assert_eq!(done, 1, "one record at @{i}");
    v
}

fn e175_note(name: &str, plates: &str) -> String {
    let (are, taken) = if plates.starts_with("plates") {
        (
            "are of seats that stay, and each carries",
            "they are taken. They show",
        )
    } else {
        (
            "is of a seat that stays, and it carries",
            "it is taken. It shows",
        )
    };
    format!(
        "note: no key plate names the wallet of {name}, which this run makes: {plates} {are} the fingerprint that a card given here declares for its seat, so {taken} nothing about the rest of this run. {REMADE}"
    )
}

/// The check that shows a card made again to be the lost one: in the note and
/// in both refusals.
const REMADE: &str = "If this run makes a lost card again, use the new card only when `mr verify` passes on it with the `--keys` line that this run prints, and with the `--digest` and each `--seat-check` value in the lost card's kit notes; where these notes give no `--seat-check` value, also with `--seeds -` and the seed of every seat that the card uses, each with its passphrase if it has one (`--passphrase-stdin N`, N its position among the seeds typed).";

/// The check that [`REMADE`] names, run on `again` with the notes that the
/// card `lost` gave `who`; `seeds` are the seeds of the seats that it uses.
fn e175_check(lost: &Made, again: &Made, who: &str, seeds: &[String]) -> Output {
    let checks = lost.seat_checks(who);
    let mut v = e175_verify(lost, again);
    v.extend(check_args(&checks));
    if !checks.is_empty() {
        return run(&v);
    }
    e175_seeds(v, seeds, &[])
}

/// The check `v` with the seeds, and the passphrases of those that have one:
/// the seed's position and its passphrase.
fn e175_seeds(mut v: Vec<String>, seeds: &[String], passphrases: &[(usize, &str)]) -> Output {
    v.extend(s(&["--seeds", "-"]));
    let mut typed = format!("{}\n\n", seeds.join("\n"));
    for (n, p) in passphrases {
        v.extend(s(&["--passphrase-stdin", &n.to_string()]));
        typed.push_str(&format!("{p}\n"));
    }
    crate::m13a_common::run_with_stdin(&v, &typed)
}

/// `mr verify` of `again` with the `--keys` line that it prints and the
/// digest of `lost`.
fn e175_verify(lost: &Made, again: &Made) -> Vec<String> {
    let l = lines_starting(again, "from now on, in the stored numbering, ").remove(0);
    let keys = l.split_once(": --keys ").expect("the keys").1;
    let mut v = s(&["verify"]);
    v.extend(again.strings.clone());
    v.extend(s(&["--network", "testnet", "--digest", &lost.digest]));
    v.push("--keys".to_owned());
    v.extend(shell_words(keys));
    v
}

/// The names of the kits of `m`.
fn kit_names(m: &Made) -> Vec<String> {
    let name = |l: &str| {
        let (name, rest) = l.strip_prefix("kit ")?.split_once(' ')?;
        rest.starts_with('(').then(|| name.to_owned())
    };
    m.stdout.lines().filter_map(name).collect()
}

/// `args` with every seed in the hands of alice.
fn one_person(args: Vec<String>) -> Vec<String> {
    let mut letters: Vec<String> = Vec::new();
    let mut v = Vec::new();
    let mut args = args.into_iter();
    while let Some(x) = args.next() {
        if x != "--role" {
            v.push(x);
            continue;
        }
        let role = args.next().expect("a role");
        for l in role.split_once(':').expect("the letters").1.split(',') {
            if !letters.iter().any(|x| x == l) {
                letters.push(l.to_owned());
            }
        }
    }
    v.extend(roles(&[&format!("alice=creator:{}", letters.join(","))]));
    v
}

#[test]
fn e175_kept_plates_taken() {
    let n = n();
    let base = s_args(&n, &s(&["--no-other-addenda"]), "bob=heir:C", &[]);
    let v = with_plate(with_plate(base.clone(), 0, &n.plate(0)), 1, &n.plate(1));
    let made = create(&v);
    has_line(&made.stderr, &e175_note("shape 0", "plates 1 and 2"));
    // The carried shape is the wallet that the plates name.
    holds(&made.stdout, "the key plates name this wallet: ");
    assert_eq!(made.strings, create(&base).strings);
}

#[test]
fn e175_addendum_kept_plate_taken() {
    let n = n();
    let made = create(&with_plate(a_args(&n, &[]), 0, &n.plate(0)));
    has_line(&made.stderr, &e175_note("shape 0", "plate 1"));
}

#[test]
fn e175_addendum_without_a_new_seat() {
    // Every shape of an addendum is a new wallet, with or without a new seat.
    let n = n();
    let v = with_plate(with_plate(ax_args(&n), 1, &n.plate(1)), 2, &n.plate(2));
    let made = create(&v);
    has_line(&made.stderr, &e175_note("shape 0", "plates 1 and 2"));
    let a = a(&n);
    let v = with_plate(
        with_plate(a2_args(&n, &a, &[]), 1, &n.plate(1)),
        3,
        &a.plate(3),
    );
    let made = create(&v);
    has_line(&made.stderr, &e175_note("shape 0", "plates 1 and 2"));
}

/// The addendum of `n` with the one shape `shape`, the keys at `kept` seats
/// and a new seat @3 whose seed is G's of seat `g`.
fn e175_addendum(n: &Made, shape: &str, kept: &[(char, u8)], g: usize) -> Vec<String> {
    let mut v = s(&["--addendum-to", &n.value(), "--no-other-addenda"]);
    v.extend(s(&["--shapes", &shapes(&[shape]), "--word1"]));
    v.extend([format!("@3={}", word1('G', g)), "--keys".to_owned()]);
    v.extend(kept.iter().map(|(l, i)| key(*l, *i, 0)));
    v.push(format!("@3={}", record_at(&seed('G', g), 3, 0)));
    v.extend(roles(&A_ROLES));
    v.push("--hot-cold-seed".to_owned());
    v
}

/// The plate of the record `rec` that names the wallets `ties`.
fn tied_plate(rec: &str, ties: &[String]) -> String {
    let (origin, xpub) = rec[1..].split_once(']').expect("a record");
    let (fp, path) = origin.split_once('/').expect("an origin");
    plate_of(&format!(
        "mk encode --xpub {xpub} --origin-fingerprint {fp} --origin-path \"m/{path}\" {}",
        tie_flags(ties)
    ))
}

/// The plate that `card`'s kit notes let a holder of `l` mint for seat `i`:
/// it names `card`'s wallet.
fn bag_plate(card: &Made, l: char, i: u8) -> String {
    let rec = record_at(&seed(l, usize::from(i)), i, 0);
    tied_plate(&rec, &ties_of(card)[..1])
}

#[test]
fn e175_lost_addendum_again_with_a_wrong_key() {
    // The addendum is lost, its bag plates are at hand, and @3 gets the key
    // of another seed. No wallet of N is known without the key of @0: `mr`
    // cannot tell, says so, and the check that it names finds it.
    let n = n();
    let (kept, shape) = ([('C', 1), ('F', 2)], "wsh(multi(2,@1,@2,@3))");
    let lost = create(&e175_addendum(&n, shape, &kept, 3));
    let again = |g: usize| {
        let mut v = e175_addendum(&n, shape, &kept, g);
        for (l, i) in kept {
            v = with_plate(v, i, &bag_plate(&lost, l, i));
        }
        create(&v)
    };
    let right = again(3);
    assert_eq!(right.strings, lost.strings);
    lacks(&right.stderr, "no key plate names the wallet");
    exit(&e175_check(&lost, &right, "bob", &[]), 0);
    let wrong = again(7);
    has_line(&wrong.stderr, &e175_note("shape 0", "plates 1 and 2"));
    exit(&e175_check(&lost, &wrong, "bob", &[]), 1);
    // With both keys of N's shape 1 that wallet of N is known, and the bag
    // plates of its seats do not name it: refused.
    let (kept, shape) = ([('B', 0), ('C', 1)], "wsh(multi(2,@0,@1,@3))");
    let lost = create(&e175_addendum(&n, shape, &kept, 3));
    for (g, status) in [(3, 0), (7, 1)] {
        let mut v = e175_addendum(&n, shape, &kept, g);
        for (l, i) in kept {
            v = with_plate(v, i, &bag_plate(&lost, l, i));
        }
        let o = create_output(&v);
        exit(&o, status);
        assert_eq!(
            err(&o).contains("key plates of another wallet may be among these"),
            g == 7
        );
    }
}

#[test]
fn e175_name_of_no_card_given_refused() {
    // The same where every key of N is in the run: N's wallets are known, and
    // the plates name none of them.
    let n = n();
    let kept = [('B', 0), ('C', 1), ('F', 2)];
    let shape = "wsh(multi(2,@0,@1,@2,@3))";
    let lost = create(&e175_addendum(&n, shape, &kept, 3));
    let given = |g: usize, card: &Made| {
        let mut v = e175_addendum(&n, shape, &kept, g);
        for (l, i) in kept {
            let plate = if card.digest == n.digest {
                n.plate(i)
            } else {
                bag_plate(card, l, i)
            };
            v = with_plate(v, i, &plate);
        }
        v
    };
    assert_eq!(create(&given(3, &lost)).strings, lost.strings);
    let mut v = given(7, &lost);
    let o = create_output(&v);
    exit(&o, 1);
    let e = err(&o);
    holds(
        &e,
        "Of these, plates 1, 2 and 3 hold the right keys of seats that stay, but with the keys of this run no card given makes ",
    );
    holds(
        &e,
        &format!(
            ". Either a card of this set that is not given does: give it with `--card`, unless this run makes a card again that is older than it. Or another key or a shape of this run is wrong, and such a name is right for a card given, or for the card that this run makes again. {REMADE} If you know that these keys belong together, pass --accept-tie-mismatch to mr create, "
        ),
    );
    lacks(&e, "taken");
    v.push("--accept-tie-mismatch".to_owned());
    exit(&create_output(&v), 0);
    // N's own plates name N's wallets.
    let made = create(&given(3, &n));
    has_line(&made.stderr, &e175_note("shape 0", "plates 1, 2 and 3"));
    assert_eq!(made.strings, lost.strings);
}

const CANNOT_TELL: &str = " This run makes that wallet, so a right plate of a seat that stays names an older card's wallet too: `mr` cannot tell the two apart, because a master fingerprint is missing for at least one seat of the new card, on a card or on a plate. ";

#[test]
fn e175_no_fingerprints_still_refused() {
    let np = np();
    let v = with_plate(a_args(&np, &[]), 0, &np.plate(0));
    let o = create_output(&v);
    exit(&o, 1);
    holds(&err(&o), &format!("{CANNOT_TELL}{REMADE}"));
    let mut v = v;
    v.push("--accept-tie-mismatch".to_owned());
    exit(&create_output(&v), 0);
}

#[test]
fn e175_new_seat_without_a_fingerprint_refused() {
    // The digest of the new card cannot show a wrong key at @3.
    let n = n();
    let args = |g: usize| {
        let mut v = e175_addendum(&n, "wsh(multi(2,@1,@2,@3))", &[('C', 1), ('F', 2)], g);
        let k = format!("@3={}", record_at(&seed('G', g), 3, 0));
        let zero = crate::fj2_common::zero_fp(&record_at(&seed('G', g), 3, 0));
        v = swap(v, &k, &format!("@3={zero}"));
        v.extend(s(&["--accept-typed-letter", "@3"]));
        v
    };
    let made = create(&args(3));
    assert_eq!(made.digest, create(&args(7)).digest);
    let flag = "`--accept-tie-mismatch` (only if the run refuses the mk1 plates minted for a card before this one)";
    holds(&made.stdout, flag);
    let mut v = with_plate(with_plate(args(7), 1, &n.plate(1)), 2, &n.plate(2));
    let o = create_output(&v);
    exit(&o, 1);
    holds(&err(&o), &format!("{CANNOT_TELL}{REMADE}"));
    lacks(&err(&o), "taken");
    v.push("--accept-tie-mismatch".to_owned());
    let o = create_output(&v);
    exit(&o, 0);
    holds(
        &err(&o),
        "Compare the first two addresses with ones you know",
    );
}

/// One row of the table of SPEC §2 *ties*, *Older plates in `create`*: a run
/// that makes a card again, with a right plate of @0 and one doubtful key.
struct Row {
    what: &'static str,
    /// The record of @0.
    plate: String,
    /// The card before.
    parent: Made,
    /// The run's arguments, with the right doubtful key or a wrong one.
    args: Box<dyn Fn(bool) -> Vec<String>>,
    /// Whether every seat that the new card uses has a declared fingerprint.
    declared: bool,
    /// Whether every wallet of the card before is known.
    known: bool,
    /// Whether the doubtful key is in another shape than the plate, so that
    /// the plate's own shape is right with a wrong one too.
    apart: bool,
    /// The seeds of the seats that the new card uses.
    seeds: Vec<String>,
}

/// N with one shape, and 00000000 for the seats `blank`.
fn n_blank(blank: &[u8]) -> Made {
    let mut v = with_shapes(n_args(&[]), &["wsh(multi(2,@0,@1,@2))"]);
    for (l, i) in [('B', 0), ('C', 1), ('F', 2)] {
        if blank.contains(&i) {
            v = swap(v, &key(l, i, 0), &zeroed(l, usize::from(i), i, 0));
            v.extend(s(&["--accept-typed-letter", &format!("@{i}")]));
        }
    }
    create(&v)
}

/// "@i=" and the record of `l`'s seed number `n`, with 00000000.
fn zeroed(l: char, n: usize, i: u8, round: u32) -> String {
    format!(
        "@{i}={}",
        crate::fj2_common::zero_fp(&record_at(&seed(l, n), i, round))
    )
}

/// An addendum of `n`: `blocks`, and the seats' (letter, seat, seed number,
/// whether its fingerprint is given).
fn e175_add(n: &Made, blocks: &[&str], seats: &[(char, u8, usize, bool)]) -> Vec<String> {
    let mut v = s(&["--addendum-to", &n.value(), "--no-other-addenda"]);
    v.extend(s(&["--shapes", &shapes(blocks), "--hot-cold-seed"]));
    let mut rs = roles(&["alice=creator:B", "bob=heir:C", "carol=cosigner:F"]);
    let mut keys = s(&["--keys"]);
    for &(l, i, g, fp) in seats {
        if i > 2 {
            v.extend(s(&["--word1", &format!("@{i}={}", word1(l, g))]));
            rs.extend(roles(&[&format!("p{i}=cosigner:{l}")]));
        }
        if !fp {
            v.extend(s(&["--accept-typed-letter", &format!("@{i}")]));
        }
        keys.push(if fp {
            format!("@{i}={}", record_at(&seed(l, g), i, 0))
        } else {
            zeroed(l, g, i, 0)
        });
    }
    v.extend(keys);
    v.extend(rs);
    v
}

/// The rows. A wrong key is that of the same letter's seed number 7.
fn e175_rows() -> Vec<Row> {
    const THREE: &[&str] = &["wsh(multi(2,@0,@1,@3))"];
    const FOUR: &[&str] = &["wsh(multi(2,@0,@1,@2,@3))"];
    const APART: &[&str] = &["wsh(multi(2,@0,@3))", "wsh(multi(2,@1,@3))"];
    const NEW_APART: &[&str] = &["wsh(multi(2,@0,@3))", "wsh(multi(2,@1,@4))"];
    const BCG: &[(char, usize)] = &[('B', 0), ('C', 1), ('G', 3)];
    const BCFG: &[(char, usize)] = &[('B', 0), ('C', 1), ('F', 2), ('G', 3)];
    const BCGH: &[(char, usize)] = &[('B', 0), ('C', 1), ('G', 3), ('H', 4)];
    let no = |right: bool, n: usize| if right { n } else { 7 };
    let mut rows = Vec::new();
    let mut add = |what: &'static str,
                   blank: &[u8],
                   declared,
                   known,
                   f: fn(&Made, usize, usize) -> Vec<String>,
                   at: usize,
                   seats: &[(char, usize)]| {
        let parent = n_blank(blank);
        let p = parent.clone();
        // `at`: the doubtful seat; the other of the two keeps its right key.
        let args = Box::new(move |right: bool| {
            let d = no(right, at);
            f(&p, if at == 1 { d } else { 1 }, if at == 1 { 3 } else { d })
        });
        let plate = record_at(&seed('B', 0), 0, 0);
        rows.push(Row {
            what,
            plate,
            parent,
            args,
            declared,
            known,
            apart: what.ends_with("without the plate"),
            seeds: seats.iter().map(|(l, n)| words(*l, *n)).collect(),
        });
    };
    add(
        "all declared, a key of the card before missing",
        &[],
        true,
        false,
        |p, _, g| {
            e175_add(
                p,
                THREE,
                &[('B', 0, 0, true), ('C', 1, 1, true), ('G', 3, g, true)],
            )
        },
        3,
        BCG,
    );
    add(
        "all declared, every key of the card before",
        &[],
        true,
        true,
        |p, _, g| {
            e175_add(
                p,
                FOUR,
                &[
                    ('B', 0, 0, true),
                    ('C', 1, 1, true),
                    ('F', 2, 2, true),
                    ('G', 3, g, true),
                ],
            )
        },
        3,
        BCFG,
    );
    add(
        "a seat that stays, blank on both cards",
        &[1],
        false,
        false,
        |p, c, g| {
            e175_add(
                p,
                THREE,
                &[('B', 0, 0, true), ('C', 1, c, false), ('G', 3, g, true)],
            )
        },
        1,
        BCG,
    );
    add(
        "the same, every key of the card before",
        &[1],
        false,
        true,
        |p, c, g| {
            e175_add(
                p,
                FOUR,
                &[
                    ('B', 0, 0, true),
                    ('C', 1, c, false),
                    ('F', 2, 2, true),
                    ('G', 3, g, true),
                ],
            )
        },
        1,
        BCFG,
    );
    add(
        "the same, in a shape without the plate",
        &[1],
        false,
        false,
        |p, c, g| {
            e175_add(
                p,
                APART,
                &[('B', 0, 0, true), ('C', 1, c, false), ('G', 3, g, true)],
            )
        },
        1,
        BCG,
    );
    add(
        "a new seat, blank",
        &[],
        false,
        false,
        |p, _, g| {
            e175_add(
                p,
                THREE,
                &[('B', 0, 0, true), ('C', 1, 1, true), ('G', 3, g, false)],
            )
        },
        3,
        BCG,
    );
    add(
        "a new seat, blank, in a shape without the plate",
        &[],
        false,
        false,
        |p, _, g| {
            e175_add(
                p,
                NEW_APART,
                &[
                    ('B', 0, 0, true),
                    ('C', 1, 1, true),
                    ('G', 3, 3, true),
                    ('H', 4, if g == 3 { 4 } else { g }, false),
                ],
            )
        },
        3,
        BCGH,
    );
    add(
        "an unused seat, blank on the card before",
        &[2],
        true,
        false,
        |p, _, g| {
            e175_add(
                p,
                THREE,
                &[('B', 0, 0, true), ('C', 1, 1, true), ('G', 3, g, true)],
            )
        },
        3,
        BCG,
    );
    rows
}

/// The rows of a successor, of a hot seat and of a root's seeds.
fn e175_more_rows() -> Vec<Row> {
    use crate::fj2_common::{fxrec, ra_args};
    use crate::root_fixtures::FX1;
    let mut rows = Vec::new();
    // @2 is replaced: its old key is missing, so no wallet of the card before
    // is known.
    for (what, blank1, blank2) in [
        ("a replaced seat, declared", false, false),
        ("a replaced seat, blank", false, true),
        ("a replaced seat, and one that stays is blank", true, false),
    ] {
        let mut a = with_shapes(n_args(&[]), &["wsh(multi(2,@0,@1,@2))"]);
        if blank1 {
            a = swap(a, &key('C', 1, 0), &zeroed('C', 1, 1, 0));
            a.extend(s(&["--accept-typed-letter", "@1"]));
        }
        let parent = create(&a);
        let p = parent.clone();
        let args = Box::new(move |right: bool| {
            let mut v = s_args(&p, &s(&["--no-other-addenda"]), "bob=heir:C", &[]);
            if blank1 {
                let n = if right { 1 } else { 7 };
                v = swap(v, &key('C', 1, 0), &zeroed('C', n, 1, 0));
                v.extend(s(&["--accept-typed-letter", "@1"]));
                return v;
            }
            let n = if right { 2 } else { 7 };
            let new = format!("@2={}", record_at(&seed('H', n), 2, 1));
            let new = if blank2 { zeroed('H', n, 2, 1) } else { new };
            v = swap(v, &key('H', 2, 1), &new);
            v = swap(
                v,
                &format!("@2={}", word1('H', 2)),
                &format!("@2={}", word1('H', n)),
            );
            if blank2 {
                v.extend(s(&["--accept-typed-letter", "@2"]));
            }
            v
        });
        rows.push(Row {
            what,
            plate: record_at(&seed('B', 0), 0, 0),
            parent,
            args,
            declared: !blank1 && !blank2,
            known: false,
            apart: false,
            seeds: vec![words('B', 0), words('C', 1), words('H', 2)],
        });
    }
    // The hot seat @2 stays; @1 is replaced.
    for (what, declared) in [
        ("a hot seat that stays, declared", true),
        ("a hot seat that stays, no card with fingerprints", false),
    ] {
        let blocks = ["wsh(or_d(multi(2,@0,@1),and_v(v:pkh(@2),older(52560))))"];
        let mut a = with_shapes(hs_args(&["alice=creator:B,D,E", "bob=heir:D"]), &blocks);
        let typed = ["--accept-typed-letter", "@0", "--accept-typed-letter", "@1"];
        if !declared {
            a.push("--no-fingerprints".to_owned());
            a.extend(s(&typed));
        }
        let parent = create(&a);
        let p = parent.clone();
        let args = Box::new(move |right: bool| {
            let n = if right { 1 } else { 7 };
            let mut v = s(&["--supersedes", &p.value(), "--no-other-addenda"]);
            v.extend(s(&["--replace", "@1", "--word1"]));
            v.extend([format!("@1={}", word1('H', n)), "--seeds".to_owned()]);
            v.extend([words('E', NO_SEAT), "--keys".to_owned(), key('B', 0, 0)]);
            let hot = child(&seed('E', NO_SEAT), 0);
            v.push(format!("@2={}", record_at(&hot, 2, 0)));
            v.push(format!("@1={}", record_at(&seed('H', n), 1, 1)));
            v.extend(roles(&["alice=creator:B,E", "bob=heir:H"]));
            if !declared {
                v.extend(s(&typed));
            }
            v
        });
        rows.push(Row {
            what,
            plate: record_at(&seed('B', 0), 0, 0),
            parent,
            args,
            declared,
            known: false,
            apart: false,
            // The hot seat's seed is its parent's words or its own.
            seeds: vec![
                words('B', 0),
                words('H', 1),
                if declared {
                    words('E', NO_SEAT)
                } else {
                    child(&seed('E', NO_SEAT), 0).words_text().to_string()
                },
            ],
        });
    }
    // @0 and @1 are a root's children.
    let parent = crate::fj2_common::rn();
    let p = parent.clone();
    rows.push(Row {
        what: "a root's child stays, declared",
        plate: fxrec(&FX1, 'B', 0, 0),
        parent,
        args: Box::new(move |right: bool| {
            // `create` adds these two itself.
            let v = drop_flag(ra_args(&p, &[]), "--network", 1);
            let v = drop_flag(v, "--no-other-cards-on-these-paths", 0);
            if right {
                return v;
            }
            let v = swap(
                v,
                &key('G', 2, 0),
                &format!("@2={}", record_at(&seed('G', 7), 2, 0)),
            );
            swap(
                v,
                &format!("@2={}", word1('G', 2)),
                &format!("@2={}", word1('G', 7)),
            )
        }),
        declared: true,
        known: false,
        apart: false,
        seeds: vec![crate::fj2_common::fxwords(&FX1, 'B'), words('G', 2)],
    });
    rows
}

/// What a run of the table says, and the check that it names; with `one`,
/// where one person holds every seed.
fn e175_row(r: &Row, one: bool) {
    let args = |right| {
        let v = (r.args)(right);
        if one { one_person(v) } else { v }
    };
    let lost = create(&args(true));
    // The re-mint sheet of an addendum goes by the same rule.
    let addendum = args(true)[0] == "--addendum-to";
    let sheet = lost.stdout.contains(
        "`--accept-tie-mismatch` (only if the run refuses the mk1 plates minted for a card before this one)",
    );
    assert_eq!(sheet, addendum && !r.declared, "{}", r.what);
    let older = ties_of(&r.parent)[0].clone();
    let own = ties_of(&lost)[0].clone();
    for right in [true, false] {
        let base = args(right);
        let other = "01020304".to_owned();
        let last = if right {
            ("none", None)
        } else {
            ("another", Some(&other))
        };
        for (name, tie) in [
            ("the lost card's wallet", Some(&own)),
            ("the older card's", Some(&older)),
            last,
        ] {
            let what = format!("{}, right {right}, the plate names {name}", r.what);
            let ties: Vec<String> = tie.into_iter().cloned().collect();
            let mut v = with_plate(base.clone(), 0, &tied_plate(&r.plate, &ties));
            let o = create_output(&v);
            let e = err(&o);
            let kept = e.contains("is of a seat that stays, and it carries");
            let judged = tie.is_some() && !((right || r.apart) && tie == Some(&own));
            let refusal = if !judged || r.declared && (tie == Some(&older) || !r.known) {
                None
            } else if r.declared {
                Some(
                    "holds the right key of a seat that stays, but with the keys of this run no card given makes ",
                )
            } else {
                Some(CANNOT_TELL)
            };
            assert_eq!(kept, judged && refusal.is_none(), "{what}\n{e}");
            if let Some(t) = refusal {
                assert_eq!(o.status.code(), Some(1), "{what}\n{e}");
                assert!(e.contains(t) && e.contains(REMADE), "{what}\n{e}");
                v.push("--accept-tie-mismatch".to_owned());
            }
            let again = create(&v);
            let said = again.stderr.contains(REMADE);
            assert_eq!(said, judged, "{what}\n{}", again.stderr);
            if !said {
                continue;
            }
            // The words, followed with the notes of each kit alone.
            let kits = kit_names(&lost);
            assert_eq!(kits.len() == 1, one, "{kits:?}");
            for who in kits {
                assert_eq!(lost.seat_checks(&who).is_empty(), one, "{what}, {who}");
                let o = e175_check(&lost, &again, &who, &r.seeds);
                assert_eq!(
                    o.status.code(),
                    Some(i32::from(!right)),
                    "{what}, {who}\n{}",
                    err(&o)
                );
            }
        }
    }
}

#[test]
fn e175_table_of_the_addendum() {
    for r in e175_rows() {
        e175_row(&r, false);
        e175_row(&r, true);
    }
}

#[test]
fn e175_table_of_the_successor_the_hot_seat_and_the_root() {
    for r in e175_more_rows() {
        e175_row(&r, false);
        e175_row(&r, true);
    }
}

#[test]
fn e175_seat_declared_on_one_card_only() {
    let blocks = ["wsh(multi(2,@0,@1,@3))"];
    let seats = |c: usize, fp: bool| [('B', 0, 0, true), ('C', 1, c, fp), ('G', 3, 3, true)];
    let refused = |v: Vec<String>, status: i32| {
        let o = create_output(&v);
        exit(&o, 1);
        holds(&err(&o), &format!("{CANNOT_TELL}{REMADE}"));
        let mut v = v;
        v.push("--accept-tie-mismatch".to_owned());
        let o = create_output(&v);
        exit(&o, status);
        o
    };
    // One card has 00000000 for @1, the other its fingerprint: refused with
    // the flag too, as before, since two cards of a set may not differ.
    for (n, fp) in [(n_blank(&[1]), true), (n_blank(&[]), false)] {
        let v = e175_add(&n, &blocks, &seats(1, fp));
        let o = refused(with_plate(v, 0, &n.plate(0)), 2);
        holds(&err(&o), "seat @1's Fingerprints entry differs");
    }
    // The plate of that seat itself, which carries 00000000 as the card does.
    let n = n_blank(&[1]);
    let v = e175_add(&n, &blocks, &seats(1, false));
    let plate = n.plate(1);
    refused(with_plate(v, 1, &plate), 0);
}

/// The record `of`, with the xpub of the record `x`.
fn with_xpub(of: &str, x: &str) -> String {
    let (head, _) = of.split_once(']').expect("a record");
    let (_, xpub) = x.split_once(']').expect("a record");
    format!("{head}]{xpub}")
}

#[test]
fn e175_check_without_a_seat_check() {
    // Alice holds both seats of the addendum: her notes have no seat check,
    // and the digest covers no key.
    let n = n_blank(&[]);
    let run_of = |k3: &str, blank: bool| {
        let mut v = e175_add(
            &n,
            &["wsh(or_d(pk(@0),and_v(v:pkh(@3),older(52560))))"],
            &[('B', 0, 0, true), ('G', 3, 3, true)],
        );
        v = swap(v, "alice=creator:B", "alice=creator:B,G");
        v.truncate(v.len() - 2);
        v = swap(v, &key('G', 3, 0), &format!("@3={k3}"));
        if blank {
            v.extend(s(&["--accept-typed-letter", "@3"]));
        }
        v
    };
    let seeds = [words('B', 0), words('G', 3)];
    let (right, other) = (rec('G', 3, 0), record_at(&seed('G', 7), 3, 0));
    let wrong = with_xpub(&right, &other);
    for blank in [true, false] {
        let of = |r: &str| {
            if blank {
                crate::fj2_common::zero_fp(r)
            } else {
                r.to_owned()
            }
        };
        let lost = create(&run_of(&of(&right), blank));
        assert!(lost.seat_checks("alice").is_empty());
        assert!(!lost.seat_checks("bob").is_empty());
        for (k3, status) in [(&right, 0), (&wrong, 1)] {
            let mut v = with_plate(run_of(&of(k3), blank), 0, &n.plate(0));
            if blank {
                let o = create_output(&v);
                exit(&o, 1);
                holds(&err(&o), &format!("{CANNOT_TELL}{REMADE}"));
                v.push("--accept-tie-mismatch".to_owned());
            }
            let again = create(&v);
            holds(&again.stderr, REMADE);
            exit(&run(&e175_verify(&lost, &again)), 0);
            for who in ["alice", "bob"] {
                exit(&e175_check(&lost, &again, who, &seeds), status);
            }
        }
    }
}

#[test]
fn e175_check_asks_for_the_passphrase() {
    // One person holds every seed; those of @1 and @3 have a passphrase, and
    // the card has 00000000 there. A key that was exported without it agrees
    // with the seed typed without it.
    use mr_codec::seeds::Seed;
    let zero = |x: &Seed, i: u8| {
        let r = record_at(x, i, 0);
        format!("@{i}={}", crate::fj2_common::zero_fp(&r))
    };
    let with = |l: char, n: usize, p: &str| seed(l, n).with_passphrase(p).expect("a seed");
    let (c, g) = (with('C', 1, "first words"), with('G', 3, "other words"));
    let mut v = with_shapes(n_args(&[]), &["wsh(multi(2,@0,@1,@2))"]);
    v = swap(v, &key('C', 1, 0), &zero(&c, 1));
    v.extend(s(&["--accept-typed-letter", "@1"]));
    let n = create(&v);
    // `one`: every seed is alice's, so no kit has a seat check.
    let run_of = |c: &Seed, g: &Seed, one: bool| {
        let seats = [('B', 0, 0, true), ('C', 1, 1, false), ('G', 3, 3, false)];
        let v = e175_add(&n, &["wsh(multi(2,@0,@1,@3))"], &seats);
        let v = swap(v, &zeroed('C', 1, 1, 0), &zero(c, 1));
        let mut v = swap(v, &zeroed('G', 3, 3, 0), &zero(g, 3));
        v.push("--same-seed".to_owned());
        if one { one_person(v) } else { v }
    };
    let seeds = [words('B', 0), words('C', 1), words('G', 3)];
    let both = [(2, "first words"), (3, "other words")];
    let (c0, g0) = (seed('C', 1), seed('G', 3));
    // The key at @1, the key at @3, and the check without and with the
    // passphrases.
    for (k1, k3, without, status) in [
        (&c, &g, 1, 0),
        (&c, &g0, 1, 1),
        (&c0, &g, 1, 1),
        (&c0, &g0, 0, 1),
    ] {
        for one in [true, false] {
            let lost = create(&run_of(&c, &g, one));
            let v = run_of(k1, k3, one);
            let mut v = with_plate(v, 0, &tied_plate(&rec('B', 0, 0), &ties_of(&n)));
            v.push("--accept-tie-mismatch".to_owned());
            let again = create(&v);
            assert_eq!(again.digest, lost.digest);
            holds(&again.stderr, REMADE);
            if one {
                assert!(lost.seat_checks("alice").is_empty());
                let v = e175_verify(&lost, &again);
                exit(&run(&v), 0);
                exit(&e175_seeds(v.clone(), &seeds, &[]), without);
                exit(&e175_seeds(v, &seeds, &both), status);
                continue;
            }
            // A seat check covers the key: no seed, no passphrase.
            for who in kit_names(&lost) {
                assert!(!lost.seat_checks(&who).is_empty(), "{who}");
                exit(&e175_check(&lost, &again, &who, &[]), status);
            }
        }
    }
}

#[test]
fn e175_older_plates_after_a_second_replacement() {
    // N, then S with a new seed at @2. N's plates name N's wallet alone, and
    // a shape that S made is of the new run too: S's own, beside an addendum
    // to S, and one that a second successor carries on.
    let note =
        |name: &str, plates: &str| e175_note(name, plates).replace(", which this run makes", "");
    let other = record_at(&seed('K', 7), 2, 1);
    let wrong = format!("@2={}", with_xpub(&rec('H', 2, 1), &other));
    let seen = |args: Vec<String>, notes: &[String]| {
        let made = create(&args);
        for n in notes {
            has_line(&made.stderr, n);
        }
        assert_eq!(
            made.stderr.matches("no key plate names").count(),
            notes.len()
        );
        lacks(&made.stderr, "warning: key plate");
        made
    };

    let n1 = n_blank(&[]);
    let s1 = s_(&n1);
    let mut a = s(&["--addendum-to", &s1.value(), "--card", &n1.value()]);
    a.extend(s(&["--no-other-addenda", "--no-other-retired-cards"]));
    a.extend(s(&["--shapes", &shapes(&["wsh(multi(2,@0,@1,@2,@3))"])]));
    a.extend(s(&["--word1", &format!("@3={}", word1('G', 3)), "--keys"]));
    a.extend([
        key('B', 0, 0),
        key('C', 1, 0),
        key('H', 2, 1),
        key('G', 3, 0),
    ]);
    a.extend(roles(&[
        "alice=creator:B",
        "bob=heir:C",
        "carol=cosigner:H",
    ]));
    a.extend(roles(&["dan=cosigner:G"]));
    a.push("--hot-cold-seed".to_owned());
    let lost = create(&a);
    let old = |a: &[String]| with_plate(with_plate(a.to_vec(), 0, &n1.plate(0)), 1, &n1.plate(1));
    let two = "plates 1 and 2";
    let of_s1 = note(&format!("shape 0 of card {}", s1.digest), two);
    let again = seen(old(&a), &[e175_note("shape 0", two), of_s1.clone()]);
    assert_eq!(again.strings, lost.strings);
    exit(&e175_check(&lost, &again, "dan", &[]), 0);
    // With S's plate at @2 the shape of S is right, and N's plates beside it
    // get no warning: the note has spoken of them.
    let v = with_plate(old(&a), 2, &s1.plate(2));
    let again = seen(v, &[e175_note("shape 0", "plates 1, 2 and 3")]);
    assert_eq!(again.strings, lost.strings);
    // Beside a wrong key at @1, S's plate at @2 names a wallet that N cannot
    // have named there: refused.
    let other = with_xpub(&rec('C', 1, 0), &record_at(&seed('K', 7), 1, 0));
    let v = with_plate(a.clone(), 0, &n1.plate(0));
    let v = swap(v, &key('C', 1, 0), &format!("@1={other}"));
    let o = create_output(&with_plate(v, 2, &s1.plate(2)));
    exit(&o, 1);
    holds(
        &err(&o),
        &format!(
            " Of these, plates 1 and 3 hold the right keys of seats that stay, but with the keys of this run no card given makes {}. Either a card of this set that is not given does: ",
            ties_of(&s1)[0]
        ),
    );
    // A wrong key at @2 with the right fingerprint: the check finds it.
    let v = swap(old(&a), &key('H', 2, 1), &wrong);
    let again = seen(v, &[e175_note("shape 0", two), of_s1]);
    assert_eq!(again.digest, lost.digest);
    exit(&e175_check(&lost, &again, "dan", &[]), 1);

    let mut v = with_shapes(
        n_args(&[]),
        &[
            "wsh(multi(2,@0,@1,@2))",
            "wsh(or_d(pk(@0),and_v(v:pkh(@2),older(52560))))",
        ],
    );
    let parts = ["bob=heir:C", "carol=cosigner:F"];
    v = swap(
        swap(v, parts[0], "bob=cosigner:C"),
        parts[1],
        "carol=heir:F",
    );
    let n2 = create(&v);
    let v = s_args(&n2, &s(&["--no-other-addenda"]), "bob=cosigner:C", &[]);
    let s2 = create(&swap(v, "carol=cosigner:H", "carol=heir:H"));
    let mut a = s(&["--supersedes", &s2.value(), "--card", &n2.value()]);
    a.extend(s(&["--no-other-addenda", "--no-other-retired-cards"]));
    a.extend(s(&[
        "--replace",
        "@1",
        "--word1",
        &format!("@1={}", word1('J', 1)),
    ]));
    a.extend(s(&[
        "--keys",
        &key('B', 0, 0),
        &key('H', 2, 1),
        &key('J', 1, 1),
    ]));
    a.extend(roles(&[
        "alice=creator:B",
        "bob=cosigner:J",
        "carol=heir:H",
    ]));
    a.push("--hot-cold-seed".to_owned());
    let lost = create(&a);
    let old = |a: &[String]| with_plate(a.to_vec(), 0, &n2.plate(0));
    // Shape 1 is one wallet on both cards: one note.
    let notes = [e175_note("shape 0", "plate 1"), note("shape 1", "plate 1")];
    let again = seen(old(&a), &notes);
    assert_eq!(again.strings, lost.strings);
    let v = with_plate(old(&a), 2, &s2.plate(2));
    let again = seen(v, &[e175_note("shape 0", "plates 1 and 2")]);
    assert_eq!(again.strings, lost.strings);
    let v = swap(old(&a), &key('H', 2, 1), &wrong);
    let again = seen(v, &notes);
    exit(&e175_check(&lost, &again, "bob", &[]), 1);
}

#[test]
fn e175_changed_seat_still_refused() {
    // A plate at the replaced seat that names a third wallet.
    let n = n();
    let mut a = with_shapes(n_args(&[]), &["wsh(sortedmulti(2,@0,@1,@2))"]);
    a = swap(a, "B,C,F", "K,L,H");
    a = swap(a, &key('B', 0, 0), &key('K', 0, 0));
    a = swap(a, &key('C', 1, 0), &key('L', 1, 0));
    a = swap(a, &key('F', 2, 0), &key('H', 2, 1));
    a = swap(a, "alice=creator:B", "alice=creator:K");
    a = swap(a, "bob=heir:C", "bob=heir:L");
    a = swap(a, "carol=cosigner:F", "carol=cosigner:H");
    a.retain(|x| x != "--hot-cold-seed");
    a.extend(s(&["--round", "@2=1"]));
    let other = create(&a);
    let v = with_plate(
        with_plate(
            s_args(&n, &s(&["--no-other-addenda"]), "bob=heir:C", &[]),
            0,
            &n.plate(0),
        ),
        2,
        &other.plate(2),
    );
    let o = create_output(&v);
    exit(&o, 1);
    holds(&err(&o), "key plates of another wallet may be among these");
    lacks(&err(&o), "cannot tell the two apart");
    let mut v = v;
    v.push("--accept-tie-mismatch".to_owned());
    exit(&create_output(&v), 0);
}

#[test]
fn e175_printed_command_with_the_new_letter() {
    let n = n();
    let o = los_on(&[&n], "ms1@2 --held @0,@1");
    exit(&o, 0);
    holds(
        &out(&o),
        "one `--role` for each person, as the re-mint sheet of your kit notes lists them, with each replaced seat's new letter in place of its old one;",
    );
    let l = out_lines(&o)
        .into_iter()
        .find(|l| l.starts_with("seat @2: fresh letter "))
        .expect("the fresh letter");
    let l = l
        .trim_start_matches("seat @2: fresh letter ")
        .chars()
        .next()
        .expect("a letter");
    let mut pre = vec!["--keys".to_owned()];
    pre.extend([format!("@0={}", n.plate(0)), format!("@1={}", n.plate(1))]);
    let carol = format!("carol=cosigner:{l}");
    let filled = s_fill(
        &s_command(&o),
        &[(2, rec(l, 2, 1))],
        &[(2, word1(l, 2))],
        "",
        &s_rest(
            &pre,
            &["alice=creator:B", "bob=heir:C", &carol],
            &["--hot-cold-seed"],
        ),
    );
    let ran = s_run(&filled, DEVICE);
    exit(&ran, 0);
}

// ---- errata E176: slot 0 that ends early -----------------------------------

const TWO_TIMES: &str =
    "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),after(1900000000)),and_v(v:pkh(@2),after(2140000000)))))";

fn e176(template: &str, rest: &[&str]) -> Output {
    let mut a = s(&[
        "create",
        template,
        "--preset",
        "none",
        "--seat-map",
        "B,C,F",
    ]);
    a.push("--keys".to_owned());
    a.extend([key('B', 0, 0), key('C', 1, 0), key('F', 2, 0)]);
    a.extend(roles(&["alice=creator:B", "bob=heir:C", "carl=heir:F"]));
    a.extend(s(&["--network", "testnet", "--height", "900000"]));
    a.extend(s(&[
        "--time",
        "1750000000",
        "--no-other-cards-on-these-paths",
    ]));
    a.extend(s(rest));
    crate::m13a_common::run_with_stdin(&a, DEVICE)
}

#[test]
fn e176_slot0_short_refused() {
    let o = e176(TWO_TIMES, &["--delta-seconds", "31536000"]);
    exit(&o, 8);
    holds(
        &err(&o),
        "slot 0 ends at epoch 0 (time 1,900,000,000, ≈ 2030-03-17), before the tip plus the horizon (10 years)",
    );
    holds(&err(&o), "override: --accept-set-end");
    let o = e176(
        TWO_TIMES,
        &["--delta-seconds", "31536000", "--accept-set-end"],
    );
    exit(&o, 0);
    holds(
        &all(&o),
        "slot 0 ends at epoch 0 (≈ 2030-03-17): funds at this slot then leave by a new set, §7a",
    );
    // A delta that the owner mistyped.
    let heights = TWO_TIMES
        .replace("1900000000", "1000000")
        .replace("2140000000", "1100000");
    let o = e176(&heights, &["--delta-blocks", "499500000"]);
    exit(&o, 8);
    holds(&err(&o), "override: --accept-set-end");
    let o = e176(&heights, &["--delta-blocks", "52560"]);
    exit(&o, 0);
}

// ---- errata E177: a partly keyed md1 and room ------------------------------

/// `uk()` with only the seats `keyed` in the md1's Pubkeys TLV and `room`.
fn uk_some(keyed: &[u8], room: &str) -> Made {
    use mr_codec::corpus_m6 as c6;
    let letters = ['B', 'C', 'F'];
    let md1 = |keys: &[u8]| {
        let decl = mr_codec::card::convention_path_decl(3, None, NET).expect("the convention");
        let mut d = c6::with_decl(&c6::raw_keyless("wsh(multi(2,@0,@1,@2))"), decl);
        d.tlv.fingerprints = Some(
            (0..3u8)
                .map(|i| {
                    let x = seed(letters[usize::from(i)], usize::from(i));
                    (i, x.master_fingerprint().to_bytes())
                })
                .collect(),
        );
        d.tlv.pubkeys = (!keys.is_empty()).then(|| {
            keys.iter()
                .map(|&i| (i, account_key(&rec(letters[usize::from(i)], i, 0))))
                .collect()
        });
        mr_codec::card::md1_card(&d).expect("md1 card").strings
    };
    let mut a = vec!["upgrade".to_owned()];
    a.extend(md1(keyed));
    a.extend(s(&["--network", "testnet", "--room", room]));
    a.extend(s(&["--preset", "none", "--no-other-cards-on-these-paths"]));
    a.extend(s(&["--seat-map", "B,C,F"]));
    for i in ["@0", "@1", "@2"] {
        a.extend(s(&["--accept-typed-letter", i]));
    }
    if keyed.len() < 3 {
        a.push("--keys".to_owned());
        a.extend(
            (0..3u8)
                .filter(|i| !keyed.contains(i))
                .map(|i| key(letters[usize::from(i)], i, 0)),
        );
        a.extend(["--witness-md1".to_owned(), md1(&[0, 1, 2]).join(" ")]);
    }
    a.extend(roles(&N_ROLES));
    a.extend(tip());
    let o = crate::m13a_common::run_with_stdin(&a, DEVICE);
    made_from(&a, &o)
}

const ROOM_PARTLY: &str = "`--room`: the md1 card has the key of seat @0 but not of seat @1 and seat @2, so no later addendum of this set can use seat @1 and seat @2: `create --addendum-to` refuses it. It can use seat @0 and new seats. To use those seats later too, make the md1 card again with each of those seats' keys (`md encode` with one more `--key @i=XPUB` for each) and run `upgrade` with that one, before you engrave this card";

#[test]
fn e177_upgrade_room_partly_keyed_warns() {
    warned(&uk_some(&[0], "4").stderr, ROOM_PARTLY, 1);
    for (keyed, room) in [(&[0, 1, 2][..], "4"), (&[][..], "4"), (&[0][..], "0")] {
        lacks(&uk_some(keyed, room).stderr, "`--room`: the md1 card has");
    }
}

/// The addendum of `parent` over seat `i` and the new seat @3 (letter G).
fn add_on(parent: &Made, i: u8, round: u32) -> Vec<String> {
    let l = ['B', 'C', 'F'][usize::from(i)];
    let v = with_shapes(a_args(parent, &[]), &[&format!("wsh(multi(2,@{i},@3))")]);
    swap(v, &key('B', 0, 0), &key(l, i, round))
}

#[test]
fn e177_addendum_on_unkeyed_seat_refused() {
    let u = uk_some(&[0], "4");
    let o = create_output(&add_on(&u, 1, 0));
    exit(&o, 2);
    has_line(
        &err(&o),
        &format!(
            "mr: seat @1: card {} carries the keys of some of its seats only, and none for seat @1, so no addendum of this set can use seat @1. Use only seat @0 and new seats, or make a room successor (`mr create --supersedes` with `--room`): an addendum of that card can use every seat",
            u.digest
        ),
    );
    lacks(&err(&o), "malformed");
    exit(&create_output(&add_on(&u, 0, 0)), 0);
}

#[test]
fn e177_the_ways_it_names_run() {
    // A room successor, then an addendum on each old seat.
    let u = uk_some(&[0], "4");
    let mut v = with_shapes(r_args(&u, &[]), &[SWEPT]);
    v.retain(|x| x != "--hot-cold-seed");
    let r = create(&v);
    for i in 0..3 {
        let mut v = add_on(&r, i, 1);
        v.extend(["--card".to_owned(), u.value()]);
        v.push("--no-other-retired-cards".to_owned());
        exit(&create_output(&v), 0);
    }
    // The md1 with every key.
    let full = uk_some(&[0, 1, 2], "4");
    exit(&create_output(&add_on(&full, 1, 0)), 0);
}

// ---- errata E178: the card behind a `--sibling` card -----------------------

/// A first card of its own with seeds P and `l`'s record `k` at @1.
fn beside(l: char, k: &str, siblings: &[&Made]) -> Output {
    let mut v = s(&[
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))"]),
        "--seat-map",
        &format!("P,{l}"),
    ]);
    for c in siblings {
        v.extend(["--sibling".to_owned(), c.value()]);
    }
    v.push("--keys".to_owned());
    v.extend([key('P', 0, 0), k.to_owned()]);
    v.extend(roles(&["alice=creator:P", &format!("bob=heir:{l}")]));
    create_output(&v)
}

#[test]
fn e178_replaced_card_behind_a_sibling() {
    let n = n();
    let r = r(&n);
    let text = format!(
        "`--sibling` set {}: this card replaced card {} (set {}), which is not given, so `create` cannot see whether this card uses a key of that one again. If you have it, give it with `--sibling` too, and each card that it replaced",
        r.set_id, n.digest, n.set_id
    );
    let o = beside('C', &key('C', 1, 0), &[&r]);
    exit(&o, 0);
    warned(&err(&o), &text, 1);
    // Done as told: the older card shows the key.
    let o = beside('C', &key('C', 1, 0), &[&r, &n]);
    exit(&o, 2);
    holds(&err(&o), "collides with set");
    // Another seed: both cards given, no word.
    let o = beside('K', &key('K', 1, 0), &[&n, &r]);
    exit(&o, 0);
    lacks(&err(&o), "is not given");
}

#[test]
fn e178_addendum_without_its_first_card() {
    let n = n();
    let a = a(&n);
    let o = beside('K', &key('K', 1, 0), &[&a]);
    exit(&o, 0);
    holds(
        &err(&o),
        &format!(
            ": this card is an addendum of set {}, whose first card is not given, so `create` cannot see whether this card uses a key of that one again. If you have it, give it with `--sibling` too, and each card that it replaced",
            n.set_id
        ),
    );
    let o = beside('K', &key('K', 1, 0), &[&a, &n]);
    exit(&o, 0);
    lacks(&err(&o), "is not given");
}

// ---- errata E179: `--epochs` over cards with and without epochs ------------

/// A first card without epochs and its addendum with an epoch axis.
fn mixed() -> (Made, Made) {
    let mut v = s(&[
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),and_v(v:pk(@1),older(52560))))"]),
        "--seat-map",
        "B,C",
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('C', 1, 0)]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
    let q = create(&v);
    let mut v = s(&["--addendum-to", &q.value(), "--no-other-addenda"]);
    v.extend(s(&[
        "--shapes",
        &shapes(&["wsh(or_d(pk(@0),and_v(v:pk(@2),after(1200000))))\nslots none\nepochs\ndelta-blocks 52560"]),
        "--word1",
        &format!("@2={}", word1('G', 3)),
        "--keys",
    ]));
    v.extend([
        key('B', 0, 0),
        format!("@2={}", record_at(&seed('G', 3), 2, 0)),
    ]);
    v.extend(roles(&["alice=creator:B", "bob=heir:C", "dan=cosigner:G"]));
    (q, create(&v))
}

fn e179(cards: [&Made; 2], range: &str) -> Output {
    Cmd::new("export")
        .card(cards[0])
        .net()
        .flag_card(cards[1])
        .seeds(&[words('B', 0), words('C', 1), words('G', 3)])
        .with(&["--no-child-discovery", "--epochs", range])
        .go()
}

#[test]
fn e179_range_from_zero_over_both() {
    let (q, qa) = mixed();
    for (cards, k) in [([&q, &qa], 1), ([&qa, &q], 2)] {
        let o = e179(cards, "0..5");
        exit(&o, 0);
        warned(
            &err(&o),
            &format!("`--epochs`: card {k} has no epoch axis: only its epoch 0 is scanned"),
            1,
        );
        // Both cards at epoch 0, then five more epochs of the one with an
        // axis, each with its receive and its change chain.
        let few = scanned(&e179(cards, "0..0")).len();
        let many = scanned(&o).len();
        assert_eq!(many - few, 10, "{few} to {many}");
    }
}

#[test]
fn e179_start_above_zero_names_the_range_that_runs() {
    let (q, qa) = mixed();
    for (cards, k) in [([&q, &qa], 1), ([&qa, &q], 2)] {
        let o = e179(cards, "5..9");
        exit(&o, 2);
        assert_eq!(out(&o), "");
        has_line(
            &err(&o),
            &format!(
                "mr: card {k} has no epoch axis: its only epoch is 0, so a range over these cards starts at 0: give `--epochs 0..9`"
            ),
        );
        exit(&e179(cards, "0..9"), 0);
    }
    // No card with epochs: as before.
    let o = Cmd::new("export")
        .card(&q)
        .net()
        .seeds(&[words('B', 0), words('C', 1)])
        .with(&["--epochs", "0..5"])
        .go();
    exit(&o, 2);
    holds(
        &err(&o),
        "this card has no epoch axis: its only epoch is 0; use --epochs 0..0",
    );
}

// ---- errata E180: five small ones ------------------------------------------

#[test]
fn e180_set_id_line() {
    let n = n();
    let id = |c: &Made, rest: &[&str]| Cmd::new("verify").card(c).net().with(rest).go();
    let long = "set id: matches (a set id does not cover the seat letters, the horizon, the own-wallet marks or the bundle list: `--digest` compares the whole card)";
    let o = id(&n, &["--set-id", &n.set_id]);
    exit(&o, 0);
    has_line(&out(&o), long);
    let o = id(&n, &["--set-id", &n.set_id, "--digest", &n.digest]);
    exit(&o, 0);
    has_line(&out(&o), "set id: matches");
    lacks(&out(&o), long);
    // Another letter at @2: the same set id, another card.
    let mut v = swap(n_args(&[]), "B,C,F", "B,C,G");
    v = swap(v, "carol=cosigner:F", "carol=cosigner:G");
    let g = create(&v);
    assert_eq!(g.set_id, n.set_id);
    let o = id(&g, &["--set-id", &n.set_id]);
    exit(&o, 0);
    has_line(&out(&o), long);
    exit(&id(&g, &["--digest", &n.digest]), 1);
}

#[test]
fn e180_shapes_commas() {
    let run = |v: &str| {
        first(
            &[&format!(
                "wsh(or_d(multi(2,@0,@1),and_v(v:pk(@2),after(1100000))))\nslots none\nepochs\ndelta-blocks {v}"
            )],
            &[],
        )
    };
    for v in [
        "5,25,60",
        "52560,",
        ",52560",
        "0,052,560",
        "52,5600",
        "+52560",
    ] {
        let o = run(v);
        exit(&o, 2);
        holds(
            &err(&o),
            "`delta-blocks` takes a whole number, with commas only between groups of three digits (`52560` or `52,560`)",
        );
    }
    let ids: Vec<String> = ["52560", "52,560"]
        .iter()
        .map(|v| {
            let o = run(v);
            exit(&o, 0);
            out(&o)
                .lines()
                .find(|l| l.starts_with("set id: "))
                .expect("a set id")
                .to_owned()
        })
        .collect();
    assert_eq!(ids[0], ids[1]);
}

#[test]
fn e180_renumbered_command_runs() {
    let blocks = |a: u8, b: u8| {
        [
            format!("wsh(or_d(pk(@{a}),and_v(v:pkh(@{b}),older(52560))))"),
            format!("wsh(or_d(pk(@{a}),and_v(v:pkh(@{b}),older(60000))))"),
        ]
    };
    let run = |b: [String; 2], map: &str, keys: [String; 2]| {
        let mut v = s(&["--shapes", &shapes(&[&b[0], &b[1]]), "--seat-map", map]);
        v.push("--keys".to_owned());
        v.extend(keys);
        v.extend(roles(&["alice=creator:B", "bob=heir:C"]));
        create_output(&v)
    };
    let at = |i: u8, l: char, home: usize| format!("@{i}={}", record_at(&seed(l, home), i, 0));
    // Creator B typed as @1, heir C as @0.
    let o = run(blocks(1, 0), "C,B", [at(0, 'C', 1), at(1, 'B', 0)]);
    exit(&o, 2);
    holds(
        &err(&o),
        "(`--keys`, `--round`, `--word1`, `--hot`, `--accept-typed-letter`) the same number for the same seat; if you gave `--seat-map`, put its letters in the new order, seat @0's first",
    );
    let o = run(blocks(0, 1), "B,C", [at(0, 'B', 0), at(1, 'C', 1)]);
    exit(&o, 0);
}

#[test]
fn e180_letter_a_last_beside_a_root() {
    let rn = crate::fj2_common::rn();
    let o = los_on(&[&rn], "@0 --root-letters B,D --held @0");
    exit(&o, 0);
    holds(&out(&o), "seat @0: fresh letter C: ");
    lacks(&out(&o), "fresh letter A");
    // Without `--root-letters` `mr` knows of no root.
    let o = los_on(&[&rn], "@0 --held @0");
    exit(&o, 0);
    holds(&out(&o), "seat @0: fresh letter A: ");
}

#[test]
fn e180_no_letter_left() {
    // Fourteen seats with letters B … O; three new seeds: P, A and, at @2,
    // the used letter E.
    let ls: Vec<char> = ('B'..='O').collect();
    let list = |f: &dyn Fn(usize) -> String| (0..13).map(f).collect::<Vec<_>>().join(",");
    let block = format!(
        "wsh(or_d(multi(13,{}),and_v(v:pk(@13),after(1200000))))\ndelta-blocks 52560",
        list(&|i| format!("@{i}"))
    );
    let letters: Vec<String> = ls.iter().map(char::to_string).collect();
    let mut v = s(&["--shapes", &shapes(&[&block]), "--seat-map"]);
    v.extend([letters.join(","), "--keys".to_owned()]);
    v.extend(ls.iter().enumerate().map(|(i, l)| key(*l, i as u8, 0)));
    v.extend(roles(&[
        &format!("alice=creator:{}", letters[..13].join(",")),
        "bob=heir:O",
    ]));
    let n = create(&v);
    let mut v = s(&["--supersedes", &n.value(), "--no-other-addenda"]);
    for (i, l) in [(0, 'P'), (1, 'A'), (2, 'E')] {
        v.extend(s(&["--replace", &format!("@{i}"), "--word1"]));
        v.push(format!("@{i}={}", word1(l, i)));
    }
    v.push("--keys".to_owned());
    v.extend([key('P', 0, 1), key('A', 1, 1), key('E', 2, 1)]);
    v.extend((3..14).map(|i| key(ls[i], i as u8, 0)));
    v.extend(roles(&["alice=creator:B", "bob=heir:O"]));
    let o = create_output(&v);
    exit(&o, 2);
    let e = err(&o);
    holds(
        &e,
        &format!(
            "mr: seed letter E at seat @2 is already used by card {} given to this run: a letter is never reused within a chain while its plates are kept. No letter is left for seat @2: the other new seeds of this run take the last free ones. ",
            n.digest
        ),
    );
    holds(&e, "`mr procedure a-new-set-when-letters-run-out`");
    lacks(&e, "free letters: .");
    lacks(&e, "Make a new seed at a free letter");
}
