//! Key plates that name a wallet (spec *The wallet a key plate names*): the
//! `mk encode` lines `mr` prints, and what each verb says when the plates
//! given name the wallet that the keys make, another one, or none.
//!
//! Every plate is a signet or testnet test key's. A foreign plate here names
//! another wallet on the same seat paths, as a plate of a second Refugium
//! does.

use crate::fj1_common as c;
use crate::jf8_b_advice::follow;
use crate::m11_common::{Fx, all, args, code, err, has, lacks, mr, other, out, testnet};
use crate::m13a_common::Cr;
use crate::m13b_common::Up;
use bitcoin::bip32::Xpub;
use mr_codec::ties::{CardTies, SHORTER_PLATE, mk_flags, tie_hex};
use std::process::Output;

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";
const TWO_OF_THREE: &str = "wsh(multi(2,@0,@1,@2))";
const THREE_OF_THREE: &str = "wsh(multi(3,@0,@1,@2))";

/// The line of a run whose plates name no wallet.
const NO_WALLET: &str =
    "the key plates name no wallet: nothing on them shows that they are this Refugium's";

/// A tie of no wallet here.
const ODD: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];

/// The text of a shape whose plates name other wallets only.
fn wrong(t: &[u8; 4], plates: &str) -> String {
    let t = tie_hex(t);
    format!(
        "key plates of another wallet may be among these: the keys make {t}, and no plate names it: {plates}. Do not make a plate again with {t}: it is the name of whatever these keys make, right or wrong. Compare each plate with the person who holds its seed."
    )
}

/// How the text goes on in the verb `verb`.
fn go_on(verb: &str) -> String {
    let end = if verb == "upgrade" {
        "; or confirm the keys with --funded-address ADDRESS --index I."
    } else {
        "."
    };
    format!(
        " If you know that these keys belong together, pass --accept-tie-mismatch to mr {verb}, and compare the first two addresses before you trust it{end}"
    )
}

fn names(t: &[u8; 4], k: usize, n: usize) -> String {
    format!(
        "the key plates name this wallet: {} ({k} of {n})",
        tie_hex(t)
    )
}

/// `mr VERB` of `fx`'s card with `plates` and `rest`.
fn run(verb: &str, fx: &Fx, plates: &[String], rest: &[&str]) -> Output {
    let mut a = args(verb, &fx.strings(), rest);
    a.extend(testnet());
    a.push("--keys".to_owned());
    a.extend(plates.iter().cloned());
    mr(&a)
}

/// Another Refugium on the same seat paths: its owners' keys and its tie.
fn foreign(template: &str) -> Fx {
    let mut b = Fx::new(template).no_fingerprints();
    b.owners = (0..b.owners.len() as u8)
        .map(|i| other(i, "foreign"))
        .collect();
    b
}

/// `b`'s plates without fingerprints, each naming `b`'s wallet.
fn plates(b: &Fx) -> Vec<String> {
    (0..b.owners.len() as u8)
        .map(|i| b.plate_of(i, &b.owners[usize::from(i)].clone(), false, None))
        .collect()
}

/// The seat checks of `b`'s keys on `a`'s card, as arguments.
fn checks(a: &Fx, b: &Fx) -> Vec<String> {
    let over: Vec<(u8, Xpub)> = (0u8..).zip(b.xpubs()).collect();
    (0..b.owners.len() as u8)
        .flat_map(|i| {
            [
                "--seat-check".to_owned(),
                format!("@{i}={}", a.sc_with(i, &over)),
            ]
        })
        .collect()
}

/// Whether one of `o`'s lines is `line`.
fn has_line(o: &Output, line: &str) {
    assert!(
        all(o).lines().any(|l| l == line),
        "no line {line:?} in:\n{}",
        all(o)
    );
}

/// A line as the hint under `create`'s commands says to change it: every
/// `--tie` and the value after it left out, `--untied` added once.
fn shorter(cmd: &str) -> String {
    let mut w: Vec<&str> = cmd.split(' ').collect();
    while let Some(at) = w.iter().position(|x| *x == "--tie") {
        w.drain(at..at + 2);
    }
    w.push("--untied");
    w.join(" ")
}

/// The backticked `mk encode` commands of the kit and extra plates' lines.
fn kit_commands(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter(|l| {
            l.starts_with("kit mk1 plate for seat @") || l.starts_with("extra plate for seat @")
        })
        .map(c::mk_cmd_of)
        .collect()
}

#[test]
fn mr_create_prints_tie_and_untied_hint() {
    let one = Cr::new(OH).with(&["--delta-blocks", "52560"]).run();
    code(&one, 0);
    let two = c::n();
    // Seat -> how many shapes use it.
    let cases = [
        (out(&one), vec![1usize, 1]),
        (two.stdout.clone(), vec![2, 2, 1]),
    ];
    for (stdout, uses) in cases {
        let cmds = kit_commands(&stdout);
        assert_eq!(cmds.len(), uses.len(), "{stdout}");
        for (cmd, uses) in cmds.iter().zip(&uses) {
            assert_eq!(cmd.matches(" --tie ").count(), *uses, "{cmd}");
            assert!(!cmd.contains("--untied"), "{cmd}");
            let tied = follow(cmd);
            let short = shorter(cmd);
            assert_eq!(short.matches("--untied").count(), 1);
            let untied = follow(&short);
            assert!(untied.len() < tied.len(), "a shorter plate");
        }
        let ls: Vec<&str> = stdout.lines().collect();
        assert_eq!(ls.iter().filter(|l| **l == SHORTER_PLATE).count(), 1);
        let last = ls
            .iter()
            .rposition(|l| l.contains("`mk encode --xpub") && !l.starts_with(' '))
            .expect("a line");
        let hint = ls.iter().position(|l| *l == SHORTER_PLATE).expect("hint");
        assert!(last < hint, "the sentence stands after the lines");
        lacks(&one, "policy-id-stub");
    }
    assert_eq!(
        SHORTER_PLATE,
        "For a shorter plate that names no Refugium: in a line that has --tie, leave out every --tie and the value after it, and add --untied once. A line that already has --untied stays as it is."
    );
    let first = two
        .stdout
        .lines()
        .find(|l| l.starts_with("kit mk1 plate for seat @0: "))
        .expect("seat @0's line");
    assert_eq!(follow(&c::mk_cmd_of(first)), two.plate(0));
    // The tie line: one tie, and one per shape.
    let t = tie_hex(&tie_line(&one));
    assert!(kit_commands(&out(&one))[0].ends_with(&format!(" --tie {t}")));
    has_line(
        &one,
        &format!("wallet tie: {t} (the --tie {t} of every mk encode line)"),
    );
    let ts = c::ties_of(&two);
    assert_eq!(ts.len(), 2);
    assert_ne!(ts[0], ts[1]);
    assert!(two.stdout.lines().any(|l| l
        == format!(
            "wallet tie: {} (shape 0's), {} (shape 1's); each mk encode line carries the --tie of every shape that uses its seat",
            ts[0], ts[1]
        )));
    // The plates made from the lines name the wallet: `verify` says so.
    let o = c::Cmd::new("verify")
        .card(&two)
        .net()
        .keys(&[two.plate(0), two.plate(1), two.plate(2)])
        .go();
    code(&o, 0);
    has_line(
        &o,
        &format!("the key plates name this wallet: {} (3 of 3)", ts[0]),
    );
    has_line(
        &o,
        &format!("the key plates name this wallet: {} (2 of 2)", ts[1]),
    );
}

#[test]
fn mr_line_without_all_keys_is_untied() {
    // A successor's kit sheet names the replaced seat's old key, which this
    // run does not have.
    let n = c::n();
    let s = c::s_(&n);
    let lines: Vec<&str> = s
        .stdout
        .lines()
        .filter(|l| l.starts_with("if new to this set, mk1 plate") && l.contains("--xpub XPUB "))
        .collect();
    assert!(!lines.is_empty(), "{}", s.stdout);
    for l in lines {
        let cmd = c::mk_cmd_of(l);
        assert_eq!(cmd.matches("--untied").count(), 1, "{cmd}");
        assert!(!cmd.contains("--tie"), "{cmd}");
        // Filled in with the record its signer exports, it runs.
        let at = cmd.split('"').nth(1).expect("a path").to_owned();
        let rec = c::rec('F', 2, 0);
        assert!(rec.contains(at.trim_start_matches("m/")), "{at}");
        follow(&cmd.replace("XPUB", &c::xpub_of(&rec)));
    }
    // Beside such a line the tie line promises no `--tie` on every line.
    let tie = s
        .stdout
        .lines()
        .find(|l| l.starts_with("wallet tie: "))
        .expect("the tie line");
    assert!(!tie.contains("of every mk encode line"), "{tie}");
    // The advice on a record that does not match.
    let o = mr(&["--help"]);
    let help = out(&o).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(help.contains("mint the mk1 plate again from it with `mk encode --xpub XPUB --origin-fingerprint FP --origin-path \"PATH\" --untied`"));
    // The route takes a path, which may be of the other network.
    assert!(help.contains("`--privacy-preserving` in place of `--origin-fingerprint FP`; add `--accept-coin-type-mismatch` when PATH is on purpose of the other network and `mk` asks for it);"));
    assert!(!help.contains("STUB"));
    // And the ready command for a record that a verb takes no key from.
    let fx = Fx::new(OH);
    let tip = crate::m11_common::tip_args();
    let tip: Vec<&str> = tip.iter().map(String::as_str).collect();
    let o = run("export", &fx, &[fx.record(0), fx.plate(1)], &tip);
    code(&o, 2);
    assert!(err(&o).contains("`mk encode --xpub"), "{}", err(&o));
    let cmd = c::mk_cmd_of(&err(&o));
    assert!(
        cmd.ends_with(" --untied") && !cmd.contains("--tie"),
        "{cmd}"
    );
    follow(&cmd);
}

/// Shape 0 at seats @0 and @1, shape 1 at @1 and @2.
fn overlap() -> c::Made {
    let mut a = c::s(&[
        "--shapes",
        &c::shapes(&["wsh(multi(2,@0,@1))", "wsh(multi(2,@1,@2))"]),
        "--seat-map",
        "B,C,F",
        "--keys",
    ]);
    a.extend([c::key('B', 0, 0), c::key('C', 1, 0), c::key('F', 2, 0)]);
    a.extend(c::roles(&c::N_ROLES));
    a.push("--hot-cold-seed".to_owned());
    c::create(&a)
}

#[test]
fn mr_tie_line_with_one_shape_known() {
    // Shape 0 at seats @0, @1 and shape 1 at @1, @2; the md1 keys @0 and @1.
    let made = overlap();
    let card = made.card();
    let x = |l, i| -> Xpub { c::xpub_of(&c::rec(l, i, 0)).parse().expect("xpub") };
    let ties = CardTies::of_card_with(&card, &|i| match i {
        0 => Some(x('B', 0)),
        1 => Some(x('C', 1)),
        _ => None,
    })
    .expect("ties");
    let all = c::ties_of(&made);
    assert_eq!(
        ties.line(true),
        format!(
            "wallet tie: {} (shape 0's), not known (shape 1's: it needs every seat's key); a mk encode line carries --tie only when the tie of every shape that uses its seat is known, else --untied",
            all[0]
        )
    );
    assert_eq!(mk_flags(&ties.for_seat(0)), format!("--tie {}", all[0]));
    assert_eq!(mk_flags(&ties.for_seat(1)), "--untied");
    // `decode` has no keys but the card's own.
    let o = c::Cmd::new("decode").card(&made).net().go();
    code(&o, 0);
    has_line(&o, "wallet tie: not known, it needs every seat's key");
}

#[test]
fn mr_verify_foreign_plate() {
    let a = Fx::new(TWO_OF_THREE).no_fingerprints();
    let b = foreign(THREE_OF_THREE);
    let o = run("verify", &a, &plates(&b), &[]);
    code(&o, 1);
    let keys: Vec<(u8, Xpub)> = (0u8..).zip(b.xpubs()).collect();
    let t = a.tie_with(&keys);
    let theirs = tie_hex(&b.tie());
    let text = wrong(
        &t,
        &format!("plate 1 names {theirs}; plate 2 names {theirs}; plate 3 names {theirs}"),
    );
    has_line(&o, &format!("mr: {text}"));
    // No override in `verify`, and none is offered.
    lacks(&o, "--accept-tie-mismatch");
    code(
        &run("verify", &a, &plates(&b), &["--accept-tie-mismatch"]),
        64,
    );
    // The same keys on plates that name this wallet, and it passes.
    let own: Vec<String> = (0..3)
        .map(|i| b.plate_of(i, &b.owners[usize::from(i)].clone(), false, Some(t)))
        .collect();
    let o = run("verify", &a, &own, &[]);
    code(&o, 0);
    has_line(&o, &names(&t, 3, 3));
}

/// `create`'s arguments with each key a plate that names `tie`.
fn create_with(cr: &Cr, tie: Option<[u8; 4]>) -> (Vec<String>, [u8; 4]) {
    let mut a = cr.args();
    let at = a.iter().position(|x| x == "--keys").expect("--keys") + 1;
    let t = tie_line(&cr.run());
    for (j, owner) in cr.owners.iter().enumerate() {
        let seed = owner.seed().expect("seed");
        let path: bitcoin::bip32::DerivationPath = cr.path(j as u32).parse().expect("path");
        let kc = mk_codec::KeyCard::new(
            tie.into_iter().collect(),
            Some(seed.master_fingerprint()),
            path.clone(),
            seed.xpub_at(&path, cr.network).expect("xpub"),
        );
        a[at + j] = format!("@{j}={}", mk_codec::encode(&kc).expect("mk1").join(" "));
    }
    (a, t)
}

/// The tie that the run `o` prints for a card of one shape.
fn tie_line(o: &Output) -> [u8; 4] {
    let s = out(o);
    let l = s
        .lines()
        .find_map(|l| l.strip_prefix("wallet tie: "))
        .expect("the tie line");
    hex4(&l[..8])
}

fn hex4(t: &str) -> [u8; 4] {
    let mut b = [0u8; 4];
    for (k, x) in b.iter_mut().enumerate() {
        *x = u8::from_str_radix(&t[2 * k..2 * k + 2], 16).expect("hex");
    }
    b
}

#[test]
fn mr_every_refusing_verb_refuses() {
    let odd = "plate 1 names deadbeef; plate 2 names deadbeef";
    let accepted = " Accepted by --accept-tie-mismatch. Compare the first two addresses with ones you know before you trust it.";
    // `create`.
    let cr = Cr::new(OH).with(&["--delta-blocks", "52560"]);
    let (mut a, t) = create_with(&cr, Some(ODD));
    let o = mr(&a);
    code(&o, 1);
    has_line(&o, &format!("mr: {}{}", wrong(&t, odd), go_on("create")));
    a.push("--accept-tie-mismatch".into());
    let o = mr(&a);
    code(&o, 0);
    has_line(&o, &format!("warning: {}{accepted}", wrong(&t, odd)));
    // `upgrade`, and a funded witness in place of the flag.
    let mut u = Up::new(OH);
    u.axis = vec!["--delta-blocks".into(), "52560".into()];
    let t = tie_line(&u.run());
    for i in 0..2 {
        let kc = mk_codec::KeyCard::new(
            vec![ODD],
            Some(u.seed(i).master_fingerprint()),
            u.path(i),
            u.xpub(i),
        );
        u.record_over
            .insert(i, mk_codec::encode(&kc).expect("mk1").join(" "));
    }
    let o = u.run();
    let text = wrong(&t, odd);
    if err(&o).contains("The funded witness confirms the keys.") {
        // The fixture's own witness is a funded address.
        code(&o, 0);
        has_line(
            &o,
            &format!("warning: {text} The funded witness confirms the keys."),
        );
    } else {
        code(&o, 1);
        has_line(&o, &format!("mr: {text}{}", go_on("upgrade")));
        let o = u.with(&["--accept-tie-mismatch"]).run();
        code(&o, 0);
        has_line(&o, &format!("warning: {text}{accepted}"));
    }
    // `member`, `address` and `member --for-spend`; then `export`.
    let a = Fx::new(OH).no_fingerprints();
    let mut b = foreign(OH);
    b.owners = a.owners.clone();
    let ps: Vec<String> = (0..2)
        .map(|i| b.plate_of(i, &b.owners[usize::from(i)].clone(), false, Some(ODD)))
        .collect();
    let text = wrong(&a.tie(), odd);
    let checks = checks(&a, &b);
    let at = ["--epoch", "0", "--slot", "0"];
    let tip = crate::m11_common::tip_args();
    let cases: [(&str, &str, &[&str]); 3] = [
        ("member", "member", &[]),
        ("address", "address", &["--index", "0"]),
        ("member", "member --for-spend", &["--for-spend"]),
    ];
    for (verb, name, more) in cases {
        let mut rest: Vec<&str> = at.to_vec();
        rest.extend(more);
        rest.extend(tip.iter().map(String::as_str));
        let o = run(verb, &a, &ps, &rest);
        code(&o, 1);
        has_line(&o, &format!("mr: {text}{}", go_on(name)));
        rest.push("--accept-tie-mismatch");
        rest.extend(checks.iter().map(String::as_str));
        let o = run(verb, &a, &ps, &rest);
        code(&o, 0);
        has_line(&o, &format!("warning: {text}{accepted}"));
    }
    let rest: Vec<&str> = tip.iter().map(String::as_str).collect();
    let o = run("export", &a, &ps, &rest);
    code(&o, 0);
    has_line(&o, &format!("warning: {text}"));
    lacks(&o, "--accept-tie-mismatch");
}

/// `text` without the lines on ties.
fn but_ties(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.starts_with("the key plates name "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn mr_untied_plate_changes_no_seat_verdict() {
    for fps in [true, false] {
        let mut fx = Fx::new(TWO_OF_THREE);
        fx.fingerprints = fps;
        let untied: Vec<String> = (0..3).map(|i| fx.untied_plate(i, fps)).collect();
        let tied: Vec<String> = (0..3)
            .map(|i| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), fps, None))
            .collect();
        let (u, t) = (
            run("verify", &fx, &untied, &[]),
            run("verify", &fx, &tied, &[]),
        );
        code(&u, 0);
        code(&t, 0);
        assert_eq!(but_ties(&out(&u)), but_ties(&out(&t)));
        for i in 0..3 {
            has(&u, &format!("seat @{i}: filled by plate {}", i + 1));
        }
        assert_eq!(out(&u).lines().filter(|l| *l == NO_WALLET).count(), 1);
        lacks(&u, "the key plates name this wallet");
        // A seat that needs its seat check still does.
        let at = ["--epoch", "0", "--slot", "0", "--open-slot"];
        let tip = crate::m11_common::tip_args();
        let rest: Vec<&str> = at
            .into_iter()
            .chain(tip.iter().map(String::as_str))
            .collect();
        let (u, t) = (
            run("member", &fx, &untied, &rest),
            run("member", &fx, &tied, &rest),
        );
        assert_ne!(u.status.code(), Some(0));
        assert_eq!(u.status.code(), t.status.code());
        assert_eq!(err(&u), err(&t));
        has(&u, "--seat-check");
    }
}

#[test]
fn mr_tied_plate_changes_no_seat_verdict() {
    let fx = Fx::new(TWO_OF_THREE).no_fingerprints();
    let ps = plates(&fx);
    let o = run("verify", &fx, &ps, &[]);
    code(&o, 0);
    has_line(&o, &names(&fx.tie(), 3, 3));
    for i in 0..3 {
        has(&o, &format!("seat @{i}: filled by plate {}", i + 1));
        lacks(&o, &format!("seat @{i}: confirmed"));
    }
    lacks(&o, NO_WALLET);
}

#[test]
fn mr_plate_is_seated_whatever_it_names() {
    let fx = Fx::new(TWO_OF_THREE);
    let mut b = foreign(THREE_OF_THREE);
    b.fingerprints = true;
    let right: Vec<String> = (0..3).map(|i| fx.plate(i)).collect();
    // Seat @1's own plate, and another Refugium's at its path.
    for odd in [
        b.plate_of(1, &b.owners[1].clone(), true, None),
        b.untied_plate(1, true),
    ] {
        let mut ps = right.clone();
        ps.push(odd);
        let o = run("verify", &fx, &ps, &[]);
        assert_ne!(o.status.code(), Some(0), "{}", all(&o));
        lacks(&o, "set aside before seating");
        has(&o, "plate 4");
    }
    // Records alone: nothing on ties.
    let recs: Vec<String> = (0..3).map(|i| fx.record(i)).collect();
    let o = run("verify", &fx, &recs, &[]);
    code(&o, 0);
    lacks(&o, "the key plates");
    // A record beside untied plates is not one of them.
    let o = run(
        "verify",
        &fx,
        &[
            fx.record(0),
            fx.untied_plate(1, true),
            fx.untied_plate(2, true),
        ],
        &[],
    );
    code(&o, 0);
    has_line(&o, NO_WALLET);
    // Nor in a count.
    let o = run(
        "verify",
        &fx,
        &[fx.record(0), fx.plate(1), fx.plate(2)],
        &[],
    );
    code(&o, 0);
    has_line(&o, &names(&fx.tie(), 2, 2));
}

#[test]
fn mr_never_says_remint_with_t() {
    let a = Fx::new(TWO_OF_THREE).no_fingerprints();
    let b = foreign(THREE_OF_THREE);
    let tip = crate::m11_common::tip_args();
    let rest: Vec<&str> = tip.iter().map(String::as_str).collect();
    let keys: Vec<(u8, Xpub)> = (0u8..).zip(b.xpubs()).collect();
    let t = tie_hex(&a.tie_with(&keys));
    for (verb, rest) in [("verify", &[][..]), ("export", &rest[..])] {
        let o = run(verb, &a, &plates(&b), rest);
        has(&o, &format!("Do not make a plate again with {t}: "));
        for l in all(&o).lines().filter(|l| l.contains(&t)) {
            for word in ["re-mint", "mint "] {
                assert!(!l.contains(word), "{l}");
            }
        }
        lacks(&o, "re-mint");
    }
}

#[test]
fn mr_one_right_plate_beside_a_wrong_one() {
    let fx = Fx::new(TWO_OF_THREE).no_fingerprints();
    let own = |i: u8, tie| fx.plate_of(i, &fx.owners[usize::from(i)].clone(), false, tie);
    // The second plate has this wallet's key and names another wallet only.
    let ps = [own(0, None), own(1, Some(ODD)), fx.untied_plate(2, false)];
    let o = run("verify", &fx, &ps, &[]);
    code(&o, 0);
    has_line(&o, &names(&fx.tie(), 1, 3));
    has_line(
        &o,
        "warning: key plate 2 names another wallet (deadbeef), not one that these keys make. Compare the first two addresses with ones you know before you trust it.",
    );
    // An untied plate gets no line of its own.
    lacks(&o, "plate 3 names");
    lacks(&o, "name no wallet");
    // Now with a key that is not this Refugium's: the keys make a wallet
    // that no plate names, whatever the first plate says.
    let x = other(1, "foreign");
    let ps = [
        own(0, None),
        fx.plate_of(1, &x, false, Some(ODD)),
        own(2, None),
    ];
    let o = run("verify", &fx, &ps, &[]);
    code(&o, 1);
    let key = x
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(1), fx.network)
        .expect("xpub");
    let t = tie_hex(&fx.tie());
    has_line(
        &o,
        &format!(
            "mr: {}",
            wrong(
                &fx.tie_with(&[(1, key)]),
                &format!("plate 1 names {t}; plate 2 names deadbeef; plate 3 names {t}")
            )
        ),
    );
}

#[test]
fn mr_addendum_with_base_plates() {
    const PARENT: &str = "no plate names this addendum's wallets: the plates were made for the parent card; give the parent card with --card, and with --keys the mk1 plate of each new seat as well, your own new seat's too, and no record of a seat whose plate you give: the older plates name the older card";
    let n = c::n();
    let ax = c::ax(&n);
    let ps = [n.plate(0), n.plate(1), n.plate(2)];
    let verify = |cards: &[&c::Made], keys: &[String]| {
        let mut cmd = c::Cmd::new("verify").card(&ax).net();
        for x in cards {
            cmd = cmd.flag_card(x);
        }
        cmd.keys(keys).go()
    };
    let o = verify(&[&n], &ps);
    code(&o, 0);
    let ts = c::ties_of(&n);
    has_line(
        &o,
        &format!("the key plates name this wallet: {} (3 of 3)", ts[0]),
    );
    // The addendum is right by the base card: it adds no line of its own.
    lacks(&o, &c::ties_of(&ax)[0]);
    lacks(&o, "name no wallet");
    // Without the base card.
    let o = verify(&[], &ps[1..]);
    code(&o, 2);
    has_line(&o, &format!("mr: {PARENT}"));
    // Untied plates name nothing, so nothing says whose they are.
    let untied: Vec<String> = [('C', 1u8), ('F', 2)]
        .iter()
        .map(|&(l, i)| {
            let r = c::rec(l, i, 0);
            c::plate_of(&format!(
                "mk encode --xpub {} --origin-fingerprint {} --origin-path \"{}\" --untied",
                c::xpub_of(&r),
                c::fp(&c::seed(l, usize::from(i))),
                c::path(i, 0)
            ))
        })
        .collect();
    let o = verify(&[], &untied);
    code(&o, 0);
    has_line(&o, NO_WALLET);
    lacks(&o, PARENT);
}

#[test]
fn no_checked_word_for_untied() {
    let fx = Fx::new(TWO_OF_THREE);
    let untied: Vec<String> = (0..3).map(|i| fx.untied_plate(i, true)).collect();
    let o = run("verify", &fx, &untied, &[]);
    code(&o, 0);
    let two = overlap();
    let some = c::Cmd::new("verify")
        .card(&two)
        .net()
        .keys(&[
            two.plate(0),
            c::plate_of(&shorter(&two.mk_line("kit mk1 plate for seat @1:"))),
            c::plate_of(&shorter(&two.mk_line("kit mk1 plate for seat @2:"))),
        ])
        .go();
    code(&some, 0);
    let lines: Vec<String> = [&o, &some]
        .iter()
        .flat_map(|o| all(o).lines().map(str::to_owned).collect::<Vec<_>>())
        .filter(|l| l.contains("name no wallet") || l.contains("was not compared"))
        .collect();
    // The second run's plates name shape 0's wallet and nothing of shape 1's.
    assert_eq!(
        lines,
        vec![
            NO_WALLET.to_owned(),
            "the key plates of shape 1 name no wallet: nothing on them shows that they are this Refugium's".to_owned()
        ]
    );
    for l in lines.iter().map(String::as_str).chain([SHORTER_PLATE]) {
        for word in [
            "checked",
            "confirmed",
            "matches",
            "verified",
            "belongs to this",
            "✓",
        ] {
            assert!(!l.contains(word), "{word:?} in {l:?}");
        }
    }
}

#[test]
fn mr_member_md1_command_runs_with_tied_plates() {
    // The plates name the wallet of member (0, 0); md works out the tie of
    // the member it is given, so for another one the command says so.
    let mut fx = Fx::new(OH);
    fx.axis.delta_height = Some(52_560);
    let plates: Vec<String> = (0..2).map(|i| fx.plate(i)).collect();
    let untied: Vec<String> = (0..2).map(|i| fx.untied_plate(i, true)).collect();
    let checks = checks(&fx, &fx);
    let tip = crate::m11_common::tip_args();
    for (epoch, keys, consent) in [
        ("0", &plates, false),
        ("1", &plates, true),
        ("1", &untied, false),
    ] {
        let mut rest = vec!["--epoch", epoch, "--slot", "0", "--as", "md1"];
        rest.extend(tip.iter().map(String::as_str));
        rest.extend(checks.iter().map(String::as_str));
        let o = run("member", &fx, keys, &rest);
        code(&o, 0);
        let cmd = crate::jf8_pr64::md_line(&o).expect("the md command");
        assert_eq!(
            cmd.contains(" --accept-tie-mismatch"),
            consent,
            "epoch {epoch}: {cmd}"
        );
        let (rc, t) = crate::jf8_pr64::run_md(&cmd);
        assert_eq!(rc, 0, "{cmd}: {t}");
        // Why the command lifts md's refusal is said wherever it does.
        assert_eq!(
            all(&o).matches(MD_CONSENT_WHY).count(),
            usize::from(consent)
        );
        if consent {
            let (rc, _) = crate::jf8_pr64::run_md(&cmd.replace(" --accept-tie-mismatch", ""));
            assert_ne!(rc, 0, "md takes it without the consent");
        }
    }
}

/// What `member --as md1` says of the consent in its md command.
const MD_CONSENT_WHY: &str = "the md command carries --accept-tie-mismatch: the key plates name the wallet they were made for, not this member's own, and md refuses such plates without it. mr has judged the same plates in this run: if it warned of them, settle that first";

#[test]
fn mr_member_does_not_call_one_wallet_the_other() {
    // Two wallets with no key in common on one card. The plates of the first
    // name it; those of the second name nothing. `member` leads its lines
    // with "shape 1: " there, and what the plates of the first name is not
    // the second.
    let mut a = c::s(&[
        "--shapes",
        &c::shapes(&["wsh(multi(2,@0,@1))", "wsh(multi(2,@2,@3))"]),
        "--seat-map",
        "B,C,F,N",
        "--keys",
    ]);
    a.extend([
        c::key('B', 0, 0),
        c::key('C', 1, 0),
        c::key('F', 2, 0),
        c::key('N', 3, 0),
    ]);
    a.extend([
        "--role".into(),
        "ann=creator:B,C".into(),
        "--role".into(),
        "bob=cosigner:F,N".into(),
    ]);
    let made = c::create(&a);
    let ts = c::ties_of(&made);
    let checks: Vec<String> = (0..4)
        .flat_map(|i| ["--seat-check".to_owned(), c::sheet_value(&made, i)])
        .collect();
    let untied = |i: u8| follow(&shorter(&kit_commands(&made.stdout)[usize::from(i)]));
    for shape in ["0", "1"] {
        let o = c::Cmd::new("member")
            .card(&made)
            .net()
            .tip()
            .with(&[
                "--epoch",
                "0",
                "--slot",
                "0",
                "--shape",
                shape,
                "--as",
                "descriptor",
            ])
            .vals(&checks)
            .keys(&[made.plate(0), made.plate(1), untied(2), untied(3)])
            .go();
        code(&o, 0);
        has_line(
            &o,
            &format!("the key plates name this wallet: {} (2 of 2)", ts[0]),
        );
        has_line(
            &o,
            "the key plates of shape 1 name no wallet: nothing on them shows that they are this Refugium's",
        );
        lacks(&o, "shape 0: the key plates");
        lacks(&o, "shape 1: the key plates");
    }
}
