//! FIX seat-swap-verify (errata E101): the rows of TRACE section "FIX
//! seat-swap-verify (errata E101)". Every `create` and `upgrade` run's
//! closing checklist carries the card check, just before its "record the
//! set id" item (owner ruling 2026-11-23, product point P6, option (b)).
//! Fixtures run on signet and testnet, with public test seeds.

use crate::fj1_common::*;

/// The card check's opening, both forms.
const HEAD: &str = "`mr` cannot tell which seat a holder belongs at: a wrong plan or seat map mints a card, and a `--role` that swaps two letters mints kits, that pass every other check. So, before engraving";

/// The role-table clause, both forms.
const PLAN: &str = "read the role table this run prints against your own plan: each seat's letter, and each holder's seeds, as you planned them";

/// The card check of a run that is not `--root`, on `net`, `d` the run's
/// own card digest.
fn item(net: &str, d: &str) -> String {
    format!(
        "  - {HEAD}: if this run re-mints a lost card, check it with `mr verify MR1_CARD --network {net} --digest KIT_DIGEST`, KIT_DIGEST the card digest your kit notes give, never {d}, the one this run prints, and if that check fails, engrave nothing, record nothing and correct the input that differs. On every run, {PLAN}"
    )
}

/// The card check of a `--root` run (a root run is never a re-mint).
fn root_item() -> String {
    format!("  - {HEAD}, {PLAN}")
}

const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

/// F1: the owner-heir card on signet, seeds B at @0 and D at @1 by their
/// records, the seat map `map`.
fn f1_args(map: &str) -> Vec<String> {
    let mut v = s(&[
        OH,
        "--preset",
        "none",
        "--delta-blocks",
        "52560",
        "--network",
        "signet",
        "--seat-map",
        map,
        "--keys",
    ]);
    v.extend([key('B', 0, 0), key('D', 1, 0)]);
    v.extend(roles(&["alice=creator:B,D"]));
    v
}

fn f1(map: &str) -> Made {
    let a = f1_args(map);
    let o = create_output(&a);
    made_from(&a, &o)
}

/// The closing checklist's items (each "  - …" line after "closing
/// checklist:").
fn closing(stdout: &str) -> Vec<String> {
    let ls: Vec<&str> = stdout.lines().collect();
    let at = ls
        .iter()
        .position(|l| *l == "closing checklist:")
        .expect("a closing checklist");
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .map(|l| (*l).to_owned())
        .collect()
}

/// `want` is in the checklist once, as the item just before the "record
/// the set id" item.
fn just_before_record(stdout: &str, want: &str) {
    let c = closing(stdout);
    assert_eq!(
        c.iter().filter(|l| *l == want).count(),
        1,
        "the card check once:\n{want}\nin:\n{}",
        c.join("\n")
    );
    let at = c.iter().position(|l| l == want).expect("the card check");
    assert!(
        c.get(at + 1)
            .is_some_and(|l| l.starts_with("  - record the set id ")),
        "the record item follows the card check:\n{}",
        c.join("\n")
    );
}

/// The card check's command as printed: the backticked span of the card
/// check that starts with `mr verify`, with MR1_CARD and KIT_DIGEST filled
/// in, run.
fn run_card_check(stdout: &str, card: &[String], kit_digest: &str) -> std::process::Output {
    let line = stdout
        .lines()
        .find(|l| l.starts_with("  - `mr` cannot tell which seat"))
        .expect("a card check in the closing checklist");
    let cmd = line
        .split('`')
        .find(|p| p.starts_with("mr verify "))
        .expect("a printed `mr verify` command");
    assert!(
        cmd.contains("KIT_DIGEST"),
        "the command takes the kit's digest: {cmd}"
    );
    let args: Vec<String> = cmd
        .split_whitespace()
        .skip(1)
        .flat_map(|w| match w {
            "MR1_CARD" => card.to_vec(),
            "KIT_DIGEST" => vec![kit_digest.to_owned()],
            other => vec![other.to_owned()],
        })
        .collect();
    mr(&args)
}

#[test]
fn ssv_card_check_first_create() {
    let mut args = f1_args("B,D");
    let network = args.iter().position(|a| a == "--network").unwrap();
    args[network + 1] = "testnet".to_owned();
    let testnet = made_from(&args, &create_output(&args));
    just_before_record(&testnet.stdout, &item("testnet", &testnet.digest));
    let checked = run_card_check(&testnet.stdout, &testnet.strings, &testnet.digest);
    assert!(checked.status.success(), "{}", all(&checked));

    let f = f1("B,D");
    just_before_record(&f.stdout, &item("signet", &f.digest));
    // The printed command runs as printed (KIT_DIGEST: this run's digest).
    let o = run_card_check(&f.stdout, &f.strings, &f.digest);
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    assert!(
        out(&o).lines().any(|l| l.starts_with(NO_KEY_AT)),
        "{}",
        all(&o)
    );
}

#[test]
fn ssv_card_check_runs_on_remint() {
    let kit = f1("B,D");
    // (a) a re-mint from the same inputs: the printed check passes.
    let same = f1("B,D");
    assert_eq!(same.digest, kit.digest);
    let o = run_card_check(&same.stdout, &same.strings, &kit.digest);
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    assert!(
        out(&o).lines().any(|l| l == "card digest: matches"),
        "{}",
        all(&o)
    );
    assert!(
        out(&o).lines().any(|l| l.starts_with(NO_KEY_AT)),
        "{}",
        all(&o)
    );
    // (b) a re-mint with the seat map swapped: same set id, another card;
    // its own item names its own digest, and the printed check, given the
    // kit's digest, fails.
    let swapped = f1("D,B");
    assert_eq!(swapped.set_id, kit.set_id);
    assert_ne!(swapped.digest, kit.digest);
    just_before_record(&swapped.stdout, &item("signet", &swapped.digest));
    let o = run_card_check(&swapped.stdout, &swapped.strings, &kit.digest);
    assert_eq!(o.status.code(), Some(1), "{}", all(&o));
    assert_eq!(
        err(&o).lines().last().unwrap_or(""),
        format!(
            "mr: the card digest is {}, not {}: this is not that engraving",
            swapped.digest, kit.digest
        )
    );
}

#[test]
fn ssv_card_check_root() {
    let mut j = crate::root_fixtures::j1();
    j.keys_from_children(mr_codec::Network::Signet, "");
    let o = crate::m13a_common::run_with_stdin(&j.create_args("signet", true), &j.stdin(&[""]));
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    let so = out(&o);
    just_before_record(&so, &root_item());
    assert!(!so.contains("if this run re-mints a lost card"), "{so}");
}

#[test]
fn ssv_card_check_upgrade() {
    let up = crate::m13b_common::Up {
        network: mr_codec::Network::Signet,
        ..crate::m13b_common::Up::new(OH)
    };
    let o = up.run();
    assert_eq!(o.status.code(), Some(0), "{}", all(&o));
    let c = crate::m13b_common::minted_card(&o, mr_codec::Network::Signet);
    let d = c.digest().to_hex();
    just_before_record(&out(&o), &item("signet", &d));
    // The printed command runs as printed (KIT_DIGEST: this run's digest).
    let strings = crate::m13b_common::card_of(&o);
    let v = run_card_check(&out(&o), &strings, &d);
    assert_eq!(v.status.code(), Some(0), "{}", all(&v));
    assert!(
        out(&v).lines().any(|l| l.starts_with(NO_KEY_AT)),
        "{}",
        all(&v)
    );
}
