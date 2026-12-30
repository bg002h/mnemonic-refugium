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
