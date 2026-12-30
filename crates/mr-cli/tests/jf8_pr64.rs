//! Journeys round 8 Part C (phase JF8, errata E58 "Part C: spec PR 64
//! build …"): the Build impact of spec PR 64, §4 "Journeys round 8: the spec
//! items, the 499' tail, the open scan", items (2) to (6), (8), (10) to (14).
//! Items (1), (7) and (9) were built in Parts A and B (their rows are
//! `jf8_r8_1_*`, `jf8_a_r*`, `jf8_badv_*`); items (15) and (16) need no
//! build. Each test is one TRACE row; the function name is the row's name,
//! and its `N` the item's number in the Build impact.
//!
//! Every seed is a public test seed (`m11_common`, `m13a_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m12_common;
use crate::m13a_common;

use std::process::Output;

use m11_common::*;
use m13a_common as c13;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;

/// The 2-of-3.
const MULTI: &str = m12_common::MULTI;

/// The owner-heir template.
const OH: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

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

/// Kit `name`'s notes, trimmed.
fn notes(o: &Output, name: &str) -> Vec<String> {
    kit_block(o, name)
        .iter()
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The bag's label line in kit `name`.
fn bag_label(o: &Output, name: &str) -> String {
    kit_block(o, name)
        .into_iter()
        .map(|l| l.trim().to_owned())
        .find(|l| l.starts_with("bag label: "))
        .unwrap_or_else(|| panic!("no bag label: {}", text(o)))
}

/// The `--seat-check` values (`ID:@i=sc:…`) kit `name`'s notes or sheet print,
/// each as `--seat-check` takes it.
fn kit_values(o: &Output, name: &str) -> Vec<String> {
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

/// The minted card's set id.
fn created_id(o: &Output) -> String {
    c13::line_starting(o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned()
}

/// The minted card's digest.
fn created_digest(o: &Output) -> String {
    c13::line_starting(o, "card digest: ")
        .trim_start_matches("card digest: ")
        .to_owned()
}

/// An mk1 plate of `c`'s typed `@j` owner at `path`, untied, with
/// its fingerprint when `fp`.
fn plate_at(_card: &[String], c: &c13::Cr, j: u32, path: &str, fp: bool) -> String {
    let seed = c.owners[j as usize].seed().expect("seed");
    let path: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&path, Network::Testnet).expect("xpub");
    let fp = fp.then(|| seed.master_fingerprint());
    let kc = mk_codec::KeyCard::new(Vec::new(), fp, path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// A plate at `c`'s typed `@j` path holding typed `@k`'s owner's key,
/// stamped with typed `@j`'s owner's fingerprint (a wrong plate that carries
/// the right label: journeys r8 J3's `wrong.plate0`).
fn forged_plate(_card: &[String], c: &c13::Cr, j: u32, k: u32) -> String {
    let path: bitcoin::bip32::DerivationPath = c.path(j).parse().expect("path");
    let xpub = c.owners[k as usize]
        .seed()
        .expect("seed")
        .xpub_at(&path, Network::Testnet)
        .expect("xpub");
    let fp = c.owners[j as usize]
        .seed()
        .expect("seed")
        .master_fingerprint();
    let kc = mk_codec::KeyCard::new(Vec::new(), Some(fp), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// A seed as `--seeds` takes it.
fn ms1(c: &c13::Cr, j: usize) -> String {
    ms1_of(&c.owners[j])
}

/// `mr <verb> CARD --network testnet <tip> <rest>`.
fn run(verb: &str, card: &[String], rest: &[&str]) -> Output {
    let mut v: Vec<String> = vec!["--network".to_owned(), "testnet".to_owned()];
    // `verify` takes no tip (spec §7 `verify`).
    if verb != "verify" {
        v.extend(tip_args());
    }
    v.extend(rest.iter().map(|s| (*s).to_owned()));
    let v: Vec<&str> = v.iter().map(String::as_str).collect();
    mr(&args(verb, card, &v))
}

/// The hand-out member (0, 0).
const SLOT0: [&str; 4] = ["--epoch", "0", "--slot", "0"];

/// `mr address CARD … --index 0`.
fn address(card: &[String], rest: &[&str]) -> Output {
    let mut v: Vec<&str> = SLOT0.to_vec();
    v.extend(["--index", "0"]);
    v.extend_from_slice(rest);
    run("address", card, &v)
}

/// `mr member CARD …` (slot 0).
fn member(card: &[String], rest: &[&str]) -> Output {
    let mut v: Vec<&str> = SLOT0.to_vec();
    v.extend_from_slice(rest);
    run("member", card, &v)
}

/// The `--no-fingerprints` 2-of-3 of alice (creator, A), bob (co-signer,
/// B) and carol (heir, C, sealed).
fn nofp_kits() -> c13::Cr {
    c13::Cr::new(c13::MULTI)
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ])
        .roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"])
}

/// The 2-of-3 of alice (creator, A), bob (co-signer, B) and carol (heir, C,
/// sealed), with fingerprints.
fn fp_kits() -> c13::Cr {
    c13::Cr::new(c13::MULTI).roles(&["alice=creator:A", "bob=cosigner:B", "carol=heir:C"])
}

// ---- (2) the recovery lines carry the kit notes' or the sheet's values ------

#[test]
fn jf8_pr64_2_bag_label_names_the_sheets_values() {
    // Spec §5c bag label (spec PR 64 (2), journeys r8 R8-2, J3 F1): the
    // `export` step takes THEIR_KIT_SEAT_CHECKS, the `--seat-check` arguments
    // on the sheet in the bag, each with its flag, as the sheet prints it.
    let o = fp_kits().run();
    code(&o, 0);
    let (id, digest) = (created_id(&o), created_digest(&o));
    let label = bag_label(&o, "carol");
    let want = format!(
        "once open, run `mr verify MR1_CARD --network testnet --digest {digest}` first, then `mr export MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED) to find this set's funds, HEIGHT and TIME the chain tip's height and time when you run it, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments on the sheet in this bag, each with its flag, as the sheet prints it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"
    );
    assert!(label.contains(&want), "{label}");
    // The sheet prints those values, one per seat carol's seed does not fill.
    let values = kit_values(&o, "carol");
    assert_eq!(values.len(), 2, "{values:?}");
    for (i, v) in values.iter().enumerate() {
        assert!(v.starts_with(&format!("{id}:@{i}=sc:")), "{v}");
    }
}

#[test]
fn jf8_pr64_2_bag_label_passphrase_clause_names_the_value_sources() {
    // Spec §5c bag label, the bracketed tail (spec PR 64 (2)): the extra
    // plate's value is on its label, and a borrowed kit plate comes with that
    // kit's `--seat-check` value for the seat.
    let o = fp_kits().run();
    code(&o, 0);
    let label = bag_label(&o, "carol");
    // Item 10 (e): the bracketed tail is gone; a seed given with its passphrase
    // fills its seats, so the label says only the clause.
    assert!(label.contains("(a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"), "{label}");
    assert!(!label.contains("this bag holds no mk1 plate"), "{label}");
}

#[test]
fn jf8_pr64_2_open_kit_note_names_its_values() {
    // Spec §5c *Heir card modes* open: THEIR_KIT_SEAT_CHECKS the
    // `--seat-check` arguments this kit's notes give, each with its flag.
    let o = fp_kits().with(&["--heir-card", "carol=open"]).run();
    code(&o, 0);
    let digest = created_digest(&o);
    let carol = notes(&o, "carol");
    let want = format!(
        "to find this set's funds, run `mr verify MR1_CARD --network testnet --digest {digest}` first, then `mr export MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and THEIR_KIT_MK1_PLATES this kit's card and mk1 plates, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give, each with its flag, and HEIGHT and TIME the chain tip's height and time when you run it (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds)"
    );
    assert!(carol.iter().any(|n| n.starts_with(&want)), "{carol:#?}");
    // The kit's notes give the values the line names.
    assert_eq!(kit_values(&o, "carol").len(), 2, "{carol:#?}");
}

#[test]
fn jf8_pr64_2_executor_lines_name_the_executor_kits_values() {
    // Spec §5c *Heir card modes* executor:<helper>: the heir's note and the
    // executor's line take EXECUTOR_KIT_SEAT_CHECKS, the `--seat-check`
    // arguments the executor's kit notes give for set <id>.
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    code(&o, 0);
    let (id, digest) = (created_id(&o), created_digest(&o));
    let heir = notes(&o, "bob");
    let want = format!(
        "recovery is `mr verify MR1_CARD --network testnet --digest {digest}`, then `mr export MR1_CARD --network testnet --seeds - --keys EXECUTOR_KIT_PLATES EXECUTOR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and EXECUTOR_KIT_PLATES the card and mk1 plates executor carol's kit holds for you, EXECUTOR_KIT_SEAT_CHECKS the `--seat-check` arguments executor carol's kit notes give for set {id}, each with its flag, and HEIGHT and TIME"
    );
    assert!(heir.iter().any(|n| n.contains(&want)), "{heir:#?}");
    let exec = notes(&o, "carol");
    let want = format!(
        "then `mr export MR1_CARD --network testnet --seeds - --keys EXECUTOR_KIT_PLATES EXECUTOR_KIT_SEAT_CHECKS --height HEIGHT --time TIME` (at its seeds prompt, THEIR_OWN_SEED), MR1_CARD and EXECUTOR_KIT_PLATES this kit's card and mk1 plates, EXECUTOR_KIT_SEAT_CHECKS the `--seat-check` arguments this kit's notes give for set {id}, each with its flag, THEIR_OWN_SEED the heir's seeds"
    );
    assert!(exec.iter().any(|n| n.contains(&want)), "{exec:#?}");
    // The executor's kit holds the values the line names.
    assert!(!kit_values(&o, "carol").is_empty(), "{exec:#?}");
}

#[test]
fn jf8_pr64_2_every_recovery_line_carries_a_seat_check_placeholder() {
    // J3 F1: no heir recovery line used the values. After the fold the bag
    // label, the open kit's note, the executor-mode heir's note and the
    // executor's line each name them.
    let sealed = fp_kits().run();
    code(&sealed, 0);
    assert!(bag_label(&sealed, "carol").contains(" THEIR_KIT_SEAT_CHECKS --height"));
    let open = fp_kits().with(&["--heir-card", "carol=open"]).run();
    code(&open, 0);
    assert!(
        notes(&open, "carol")
            .iter()
            .any(|n| n.contains(" THEIR_KIT_SEAT_CHECKS --height")),
    );
    let ex = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    code(&ex, 0);
    for who in ["bob", "carol"] {
        assert!(
            notes(&ex, who)
                .iter()
                .any(|n| n.contains(" EXECUTOR_KIT_SEAT_CHECKS --height")),
            "{who}"
        );
    }
}

#[test]
fn jf8_pr64_2_untied_report_line_names_the_value() {
    // Spec §5c untied report line (spec PR 64 (2)): the line names the
    // `--seat-check` value the kit notes or the bag sheet give for set <id>,
    // seat @<i>, before the holder's comparison.
    let fx = Fx::new(MULTI).untied();
    let id = fx.card().set_id().to_hex();
    let o = m12_common::export_plates(&fx, &[]);
    code(&o, 0);
    for i in 0..3u8 {
        let want = format!(
            "seat @{i}: filled by plate {}, {} (nothing on this card ties this key to this wallet: give the `--seat-check` value your kit notes or bag sheet give for set {id}, seat @{i}, or compare this seat check with the seat holder's before any deposit)",
            i + 1,
            fx.sc(i)
        );
        assert!(out(&o).contains(&want), "{}", text(&o));
    }
}

#[test]
fn jf8_pr64_2_nothing_found_names_a_foreign_plate() {
    // Spec §6 *How far `create` checks*, §7 `export`'s causes (spec PR 64
    // (2), J3 F1): a scan that finds nothing names a plate of another wallet
    // among `--keys` and the values that refuse it.
    let fx = Fx::new(MULTI).untied();
    let o = m12_common::export_plates(&fx, &[]);
    code(&o, 0);
    let want = "  a plate of another wallet among `--keys`, which a scan of its descriptors finds nothing for: give the `--seat-check` values your kit notes or bag sheet give, which refuse such a plate";
    assert!(out(&o).lines().any(|l| l == want), "{}", text(&o));
}

#[test]
fn jf8_pr64_2_wrong_plate_given_the_sheets_values_is_refused_at_the_key_half() {
    // J3 F1: a wrong plate at seat @0 (carol's key under seat @0's
    // fingerprint) exported a foreign wallet with exit 0, since no recovery
    // line named the sheet's values. Given the sheet's values `export`
    // refuses it at the key half, at once.
    let c = fp_kits();
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let id = created_id(&o);
    let values = kit_values(&o, "carol");
    assert_eq!(values.len(), 2, "{values:?}");
    let wrong0 = forged_plate(&card, &c, 0, 2);
    let p1 = plate_at(&card, &c, 1, &c.path(1), true);
    let carol = ms1(&c, 2);
    let base = ["--seeds", &carol, "--keys", &wrong0, &p1];
    // Without the values: exit 0 and the untied line, which names them.
    let o = run("export", &card, &base);
    code(&o, 0);
    has(
        &o,
        &format!(
            "give the `--seat-check` value your kit notes or bag sheet give for set {id}, seat @0, or compare"
        ),
    );
    // With them: refused at the key half, naming the plate.
    let mut a: Vec<&str> = base.to_vec();
    for v in &values {
        a.extend(["--seat-check", v.as_str()]);
    }
    let o = run("export", &card, &a);
    code(&o, 1);
    has(&o, "seat @0: plate 1 has sc:");
    has(&o, ", not `--seat-check` value 1: its key half differs");
    lacks(&o, "scan of its descriptors");
}

#[test]
fn jf8_pr64_2_new_placeholders_are_named_when_pasted() {
    // R8-27's placeholder rule (journeys r7 R7-11): a placeholder `mr` prints
    // is named when pasted unchanged. The two new ones are words of
    // capitals and `_`, so they are named in `--keys`, where a user who
    // pastes a recovery line unchanged puts them.
    let fx = Fx::new(MULTI).untied();
    for word in ["THEIR_KIT_SEAT_CHECKS", "EXECUTOR_KIT_SEAT_CHECKS"] {
        for verb in ["verify", "export"] {
            let mut a = args(verb, &fx.strings(), &["--network", "testnet"]);
            if verb == "export" {
                a.extend(tip_args());
            }
            a.extend(["--keys".to_owned(), word.to_owned()]);
            let o = mr(&a);
            code(&o, 2);
            has(&o, "this value is a placeholder from `mr`'s printed text");
        }
    }
}

// ---- the advice, followed literally ----------------------------------------

/// `values` as `--seat-check` arguments, each with its flag, in place of
/// THEIR_KIT_SEAT_CHECKS / EXECUTOR_KIT_SEAT_CHECKS.
fn flags_of(values: &[String]) -> Vec<&str> {
    values
        .iter()
        .flat_map(|v| ["--seat-check", v.as_str()])
        .collect()
}

#[test]
fn jf8_pr64_2_an_open_heirs_note_followed_literally_recovers_with_every_seat_tied() {
    // Spec §5c open mode: "run `mr verify MR1_CARD --network <net> --digest
    // DIGEST` first, then `mr export MR1_CARD … --keys THEIR_KIT_MK1_PLATES
    // THEIR_KIT_SEAT_CHECKS …`". Followed as printed: the digest check
    // passes, and `export` given the kit's plates and the kit notes'
    // `--seat-check` arguments ties every plate's seat (no "nothing on this
    // card ties" line).
    let c = fp_kits().with(&["--heir-card", "carol=open"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let digest = created_digest(&o);
    let v = run("verify", &card, &["--digest", &digest]);
    code(&v, 0);
    has(&v, "card digest: matches");
    // The note names the placeholder this step fills in.
    assert!(
        notes(&o, "carol")
            .iter()
            .any(|n| n.contains("--keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS --height")),
        "{:#?}",
        notes(&o, "carol")
    );
    let values = kit_values(&o, "carol");
    assert_eq!(values.len(), 2, "{values:?}");
    let (p0, p1) = (
        plate_at(&card, &c, 0, &c.path(0), true),
        plate_at(&card, &c, 1, &c.path(1), true),
    );
    let seed = ms1(&c, 2);
    let mut a: Vec<&str> = vec!["--seeds", &seed, "--keys", &p0, &p1];
    a.extend(flags_of(&values));
    let e = run("export", &card, &a);
    code(&e, 0);
    has(&e, "seat @0: filled by plate 1, tied by `--seat-check`");
    has(&e, "seat @1: filled by plate 2, tied by `--seat-check`");
    lacks(&e, "nothing on this card ties");
    // Without the values, as the label read before: the same plates, untied.
    let mut a: Vec<&str> = vec!["--seeds", &seed, "--keys", &p0, &p1];
    a.truncate(5);
    let e = run("export", &card, &a);
    code(&e, 0);
    has(&e, "nothing on this card ties this key to this wallet");
}

#[test]
fn jf8_pr64_2_an_executor_heirs_recovery_followed_literally_ties_every_plate() {
    // Spec §5c executor mode: the executor's kit holds the card, a plate of
    // every seat and the values; the heir's `export` as printed, the
    // executor's plates and EXECUTOR_KIT_SEAT_CHECKS in place.
    let c = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"]);
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    // The heir's note names the placeholder this step fills in.
    assert!(
        notes(&o, "bob")
            .iter()
            .any(|n| n.contains("--keys EXECUTOR_KIT_PLATES EXECUTOR_KIT_SEAT_CHECKS --height")),
        "{:#?}",
        notes(&o, "bob")
    );
    let values = kit_values(&o, "carol");
    assert_eq!(values.len(), 3, "{values:?}");
    let plates: Vec<String> = (0..3)
        .map(|j| plate_at(&card, &c, j, &c.path(j), true))
        .collect();
    let seed = ms1(&c, 2);
    let mut a: Vec<&str> = vec!["--seeds", &seed, "--keys", &plates[0], &plates[1]];
    a.extend(flags_of(&values));
    let e = run("export", &card, &a);
    code(&e, 0);
    has(&e, "seat @0: filled by plate 1, tied by `--seat-check`");
    lacks(&e, "nothing on this card ties");
}

#[test]
fn jf8_pr64_11_a_cosigners_checklist_line_followed_literally_passes_with_the_values() {
    // Spec §6: "each co-signer … runs `mr verify MR1_CARD --network <net>
    // --seeds "THEIR_OWN_SEED" --keys THEIR_KIT_MK1_PLATES
    // THEIR_KIT_SEAT_CHECKS` at their kit". On a card without fingerprints
    // bob's seed confirms nothing and his plates are only filled; given the
    // kit notes' values, the line as printed (no record) ends "verify:
    // passed".
    let c = nofp_kits();
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    assert_eq!(checklist_line(&o, COSIGNER), cosigner_line(false));
    let values = kit_values(&o, "bob");
    assert_eq!(values.len(), 2, "{values:?}");
    let (p0, p2) = (
        plate_at(&card, &c, 0, &c.path(0), true),
        plate_at(&card, &c, 2, &c.path(2), true),
    );
    let seed = ms1(&c, 1);
    let mut a: Vec<&str> = vec!["--seeds", &seed, "--keys", &p0, &p2];
    a.extend(flags_of(&values));
    let v = run("verify", &card, &a);
    code(&v, 0);
    assert_eq!(
        out(&v).trim_end().lines().last(),
        Some("verify: passed"),
        "{}",
        text(&v)
    );
    // Without the values the same run ends "passed, but …".
    let v = run("verify", &card, &["--seeds", &seed, "--keys", &p0, &p2]);
    assert_ne!(
        out(&v).trim_end().lines().last(),
        Some("verify: passed"),
        "{}",
        text(&v)
    );
}

// ---- (3) the `--seat-check` refusals' texts ----------------------------------

/// A mainnet twin of `fx`: the same card bytes (the path convention puts the
/// coin type in no byte), so the same set id, with every key different.
fn mainnet_twin(fx: &Fx) -> Fx {
    let mut m = fx.clone();
    m.network = Network::Main;
    m
}

#[test]
fn jf8_pr64_3_key_half_names_another_network() {
    // Spec §5c key half (spec PR 64 (3), journeys r8 R8-4, J4 §4 repro 1): a
    // testnet and a mainnet card of one content share a set id, §3, and
    // differ in every key, so a value copied from the mainnet card's kit
    // differs in its key half; the text names that cause.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let main = mainnet_twin(&fx);
    assert_eq!(fx.card().set_id(), main.card().set_id());
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let v = main.seat_check(1);
    let o = run(
        "verify",
        &fx.strings(),
        &["--keys", &p0, &p1, &p2, "--seat-check", &v],
    );
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @1: plate 2 has {}, not `--seat-check` value 1: its key half differs, so this seat's key is not the one the value was made from, or the value is another seat's or another card's (or this card's on another network); check the value against the seat holder's (and the plate against its label)",
            fx.sc(1)
        ),
    );
}

#[test]
fn jf8_pr64_3_member_names_another_network_in_its_reason() {
    // `member`'s reason in place (spec PR 64 (3)): the same clause, with the
    // recovery verbs' "or leave the value out" only under `--for-spend`.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let main = mainnet_twin(&fx);
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let v = main.seat_check(0);
    let o = member(
        &fx.strings(),
        &["--keys", &p0, &p1, &p2, "--seat-check", &v],
    );
    code(&o, 1);
    has(
        &o,
        "(or this card's on another network); check the value against the seat holder's (and the plate against its label)",
    );
    lacks(&o, "or leave the value out");
}

#[test]
fn jf8_pr64_3_a_value_given_under_the_wrong_seat_is_named() {
    // Spec §5c (spec PR 64 (3), J1 N-2): a value equal in both halves to
    // another seat's seat check is that seat's, given under the wrong seat
    // (J1's value given under `@1`); it was called this seat's wrong key.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let under_1 = format!("@1={}", fx.sc(0));
    let o = run(
        "verify",
        &fx.strings(),
        &["--keys", &p0, &p1, &p2, "--seat-check", &under_1],
    );
    code(&o, 1);
    has(
        &o,
        "seat @1: `--seat-check` value 1 is seat @0's seat check, not seat @1's: give it as `@0=`",
    );
    lacks(&o, "its key half differs");
    // In `member --for-spend` the recovery verbs' ending stays.
    let o = run(
        "member",
        &fx.strings(),
        &[
            "--epoch",
            "0",
            "--slot",
            "0",
            "--for-spend",
            "--keys",
            &p0,
            &p1,
            &p2,
            "--seat-check",
            &under_1,
        ],
    );
    code(&o, 1);
    has(
        &o,
        "give it as `@0=`; or leave the value out: this verb runs without it",
    );
    // The remedy, followed literally: the same value given as `@0=` ties
    // seat @0 and the run goes on.
    let as_0 = format!("@0={}", fx.sc(0));
    let o = run(
        "verify",
        &fx.strings(),
        &["--keys", &p0, &p1, &p2, "--seat-check", &as_0],
    );
    code(&o, 0);
    has(&o, "seat @0: filled by plate 1, tied by `--seat-check`");
}

#[test]
fn jf8_pr64_3_wallet_half_names_the_seats_no_value_names() {
    // Spec §5c wallet half (spec PR 64 (3), J4 M1): the user's own seat is
    // given no value and a forged key sits at another such seat; the value
    // for seat @1 differs in its wallet half, and the text names seats @0
    // and @2 as causes only (it names no key as wrong, review r234 M-1).
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let stranger = other(2, "jf8-pr64-3");
    let forged2 = fx.plate_of(2, &stranger, false, None);
    let (p1, own) = (fx.plate(1), fx.ms1(0));
    let v = fx.seat_check(1);
    let o = run(
        "verify",
        &fx.strings(),
        &["--seeds", &own, "--keys", &p1, &forged2, "--seat-check", &v],
    );
    code(&o, 1);
    let want = format!(
        "seat @1: this run's keys give {}, not `--seat-check` value 1: the key half matches, but a key differs at another seat, or the value was made for another wallet of this template, or it was copied wrong; no value given here names seats @0 and @2 (seed 1 and plate 2): a wrong seed or passphrase there, or another key there than the one the value was made with, would also do this; compare each seat's value with its holder's, and look for the seat whose key half differs; if none does, do not deposit until each holder's full value matches",
        fx.sc_with(1, &[(2, stranger_key(&fx, &stranger, 2))])
    );
    has(&o, &want);
    lacks(&o, "leave the value out");
    // One seat no value names reads "seat @j (what)".
    let v0 = fx.seat_check(0);
    let o = run(
        "verify",
        &fx.strings(),
        &[
            "--seeds",
            &own,
            "--keys",
            &p1,
            &forged2,
            "--seat-check",
            &v,
            "--seat-check",
            &v0,
        ],
    );
    code(&o, 1);
    has(
        &o,
        "no value given here names seat @2 (plate 2): a wrong seed",
    );
}

/// `owner`'s key at seat `i`'s path.
fn stranger_key(fx: &Fx, owner: &SeedSpec, i: u8) -> bitcoin::bip32::Xpub {
    owner
        .seed()
        .expect("seed")
        .xpub_at(&fx.path(i), fx.network)
        .expect("xpub")
}

#[test]
fn jf8_pr64_3_wallet_half_one_digit_typo_is_named_as_copied_wrong() {
    // Spec §5c wallet half (spec PR 64 (3), J8 N5): a one-digit typo in the
    // value's wallet half got no cause; "or it was copied wrong" is one.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let (p0, p1, p2) = (fx.plate(0), fx.plate(1), fx.plate(2));
    let good = fx.sc(1);
    let mut typo: Vec<char> = good.chars().collect();
    let last = typo.len() - 1;
    typo[last] = if typo[last] == '0' { '1' } else { '0' };
    let typo: String = typo.into_iter().collect();
    let values: Vec<String> = vec![
        format!("@0={}", fx.sc(0)),
        format!("@1={typo}"),
        format!("@2={}", fx.sc(2)),
    ];
    let mut a: Vec<&str> = vec!["--keys", &p0, &p1, &p2];
    for v in &values {
        a.extend(["--seat-check", v]);
    }
    let o = run("verify", &fx.strings(), &a);
    code(&o, 1);
    has(
        &o,
        &format!(
            "seat @1: this run's keys give {good}, not `--seat-check` value 2: the key half matches, but a key differs at another seat, or the value was made for another wallet of this template, or it was copied wrong; compare each seat's value with its holder's"
        ),
    );
    // Every seat has a value, so no bracket.
    lacks(&o, "no value given here names");
}

// ---- (4) a value that matches in both halves confirms the seeds -------------

/// The no-fingerprints 2-of-3: seed B (seat @1) given, plates for @0 and @2,
/// `verb` `address` or `member`.
fn bob_run(fx: &Fx, verb: &str, extra: &[&str]) -> Output {
    let (p0, p2, s) = (fx.plate(0), fx.plate(2), fx.ms1(1));
    let mut a: Vec<&str> = vec!["--seeds", &s, "--keys", &p0, &p2];
    a.extend_from_slice(extra);
    match verb {
        "address" => address(&fx.strings(), &a),
        _ => member(&fx.strings(), &a),
    }
}

#[test]
fn jf8_pr64_4_values_confirm_the_seed_and_hand_out() {
    // Spec §5c confirmers, §7 `--seat-check` (spec PR 64 (4), journeys r8
    // R8-5, J4 M2): on a card with no fingerprints bob's seed confirms
    // nothing and the plates are only filled; the kit notes' values for the
    // plates' seats tie the plates and, matching in both halves, confirm
    // bob's seed: `address` hands out.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let (v0, v2) = (fx.seat_check(0), fx.seat_check(2));
    let o = bob_run(&fx, "member", &["--seat-check", &v0, "--seat-check", &v2]);
    code(&o, 0);
    has(&o, "seat @1: confirmed by `--seat-check` value 1");
    has(&o, "seat @0: filled by plate 1, tied by `--seat-check`");
    has(&o, "seat @2: filled by plate 2, tied by `--seat-check`");
    let o = bob_run(&fx, "address", &["--seat-check", &v0, "--seat-check", &v2]);
    code(&o, 0);
    crate::m11_common::has_address(&o, "receive", 0, "");
    // Without the values both verbs refuse.
    for verb in ["member", "address"] {
        let o = bob_run(&fx, verb, &[]);
        code(&o, 2);
    }
}

#[test]
fn jf8_pr64_4_no_value_still_refused() {
    // Q31 stands: with no value nothing confirms the seed, and `member` and
    // `address` refuse it, now naming the kit notes' values.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let s = format!("{},{},{}", fx.ms1(0), fx.ms1(1), fx.ms1(2));
    let o = address(&fx.strings(), &["--seeds", &s]);
    code(&o, 8);
    has(
        &o,
        "seats @0, @1, @2 are unconfirmed: nothing on this card checks their seeds; give their plates or device records, or your kit notes' `--seat-check` values, or pass `--accept-unconfirmed-seeds`",
    );
}

#[test]
fn jf8_pr64_4_a_value_confirms_every_seed_seat_it_covers() {
    // Every seed-filled seat nothing else confirms is confirmed by one value
    // that matches in both halves, whatever seat it names.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let s = format!("{},{},{}", fx.ms1(0), fx.ms1(1), fx.ms1(2));
    let v = fx.seat_check(1);
    let o = member(&fx.strings(), &["--seeds", &s, "--seat-check", &v]);
    code(&o, 0);
    for i in 0..3 {
        has(
            &o,
            &format!("seat @{i}: confirmed by `--seat-check` value 1"),
        );
    }
}

#[test]
fn jf8_pr64_4_a_wrong_plate_is_still_refused_at_the_key_half() {
    // J4's bob2: a forged plate at seat @2 beside the values made from the
    // true keys. The value for seat @2 differs in its key half: every
    // key-half refusal is printed, no wallet-half one, and bob's seed is
    // not confirmed.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let stranger = other(2, "jf8-pr64-4");
    let (p0, p2, s) = (
        fx.plate(0),
        fx.plate_of(2, &stranger, false, None),
        fx.ms1(1),
    );
    let (v0, v2) = (fx.seat_check(0), fx.seat_check(2));
    let o = member(
        &fx.strings(),
        &[
            "--seeds",
            &s,
            "--keys",
            &p0,
            &p2,
            "--seat-check",
            &v0,
            "--seat-check",
            &v2,
        ],
    );
    code(&o, 1);
    has(&o, "seat @2: plate 2 has sc:");
    has(&o, ", not `--seat-check` value 2: its key half differs");
    lacks(
        &o,
        "the key half matches, but a key differs at another seat",
    );
    lacks(&o, "confirmed by `--seat-check`");
}

#[test]
fn jf8_pr64_4_a_value_matching_only_its_key_half_confirms_nothing() {
    // The key half alone is 64 bits, which a forger who also chooses another
    // seat's key can grind (review r234 M-1): a value that differs in its
    // wallet half confirms no seed, and the run is refused.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let stranger = other(2, "jf8-pr64-4b");
    let (p0, p2, s) = (
        fx.plate(0),
        fx.plate_of(2, &stranger, false, None),
        fx.ms1(1),
    );
    let v0 = fx.seat_check(0);
    let o = address(
        &fx.strings(),
        &["--seeds", &s, "--keys", &p0, &p2, "--seat-check", &v0],
    );
    code(&o, 1);
    has(
        &o,
        "the key half matches, but a key differs at another seat",
    );
    lacks(&o, "seat @1: confirmed by");
}

#[test]
fn jf8_pr64_4_a_plate_seat_still_needs_its_own_value() {
    // "A seat a plate or record fills still needs its own value" (Q31's
    // sibling): the value for seat @0 confirms bob's seed but ties only
    // seat @0; seat @2's plate stays untied, and the run is refused for it.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let v0 = fx.seat_check(0);
    let o = bob_run(&fx, "address", &["--seat-check", &v0]);
    code(&o, 2);
    has(
        &o,
        "seat @2: filled by plate 2, but nothing on this card ties this key to this wallet",
    );
    lacks(&o, "seat @0: filled by plate 1, but nothing");
    lacks(&o, "seat @1 is unconfirmed");
}

#[test]
fn jf8_pr64_4_verify_names_the_values_in_its_remedies() {
    // Spec §7 `verify` (spec PR 64 (4)): the refusal of an unconfirmed seed
    // and the warning when no key is given name the kit notes' values.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let all3 = format!("{},{},{}", fx.ms1(0), fx.ms1(1), fx.ms1(2));
    let o = run("verify", &fx.strings(), &["--seeds", &all3]);
    code(&o, 2);
    has(
        &o,
        "seeds not confirmed against any key: add `--keys RECORDS_OR_PLATES` or your kit notes' `--seat-check` values",
    );
    has(
        &o,
        "seats @0, @1, @2 are not confirmed: give their device records, exported at m/270028'/1'/0', m/270028'/1'/1' and m/270028'/1'/2', or mk1 plates with `--keys`, or your kit notes' `--seat-check` values",
    );
    // Given the values (one is enough to confirm the seeds), the run passes.
    let v = fx.seat_check(1);
    let o = run(
        "verify",
        &fx.strings(),
        &["--seeds", &all3, "--seat-check", &v],
    );
    code(&o, 0);
    has(&o, "seat @0: confirmed by `--seat-check` value 1");
    has(&o, "verify: passed");
}

#[test]
fn jf8_pr64_4_a_value_confirms_a_hot_child_filler_too() {
    // Spec §5c confirmers (spec PR 64 (4)): the seat a given seed's hot child
    // fills is confirmed like a seed's seat. A card without fingerprints,
    // its hot seat @0 filled by seed A's child, seat @1 by the heir's plate:
    // nothing confirms the child, and `member` refuses it; the value for the
    // plate's seat confirms it and ties the plate.
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560", "--no-fingerprints"])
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
    c.rounds.insert(1, 1);
    let o = c13::run_with_stdin(&c.args(), DEV);
    code(&o, 0);
    let card = c13::card_strings(&o);
    let id = created_id(&o);
    // `create`'s kit notes: alice's kit holds no seed for seat @1, and its
    // notes give seat @1's value.
    let values = kit_values(&o, "alice");
    let seed_a = ms1(&c, 0);
    let plate1 = plate_at(&card, &c, 1, &c.path(1), false);
    // The child's words: the hot child fills seat @0 (the card's bundle entry
    // names it); `member` is given seed A and derives it.
    let o = member(&card, &["--seeds", &seed_a, "--keys", &plate1]);
    code(&o, 2);
    let e = text(&o);
    assert!(
        e.contains("seat @1: filled by plate 1, but nothing on this card ties"),
        "{e}"
    );
    // The value from `create`'s kit notes (review JF8-C r1 M-4), not the
    // `sc:` the refusal computes over the run's own keys.
    let at1 = format!("{id}:@1=");
    let v = values
        .iter()
        .find(|v| v.starts_with(&at1))
        .unwrap_or_else(|| panic!("no value for seat @1: {values:?}"))
        .clone();
    let o = member(
        &card,
        &["--seeds", &seed_a, "--keys", &plate1, "--seat-check", &v],
    );
    code(&o, 0);
    has(&o, "seat @0: confirmed by `--seat-check` value 1");
    has(&o, "seat @1: filled by plate 1, tied by `--seat-check`");
}

// ---- (5) the extra plate's label carries its seat's value -------------------

/// The creator-only 2-of-3 of seeds A, B and C: an extra plate for every
/// seat.
fn creator_only() -> c13::Cr {
    c13::Cr::new(c13::MULTI).roles(&["alice=creator:A,B,C"])
}

/// The value in an extra plate's label for seat `j`: `sc:…`.
fn label_value(o: &Output, j: u8) -> String {
    let head = format!("extra plate, set {}, seat @{j}, seed ", created_id(o));
    let l = out(o)
        .lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("no label for seat @{j}: {}", text(o)))
        .to_owned();
    let at = l.find(", sc:").expect("a value") + 2;
    l[at..l.find(": keep away").expect("tail")].to_owned()
}

#[test]
fn jf8_pr64_5_label_carries_the_seat_check_the_kit_notes_give() {
    // Spec §5c *Extra plates* (spec PR 64 (5), journeys r8 R8-6, J7 F1; the
    // owner's ruling "On the label"): the label's `sc:<x>` is seat @j's seat
    // check as the kit notes print it. A helper's kit (no seed) gives the
    // value of every seat.
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B,C", "dan=helper"])
        .run();
    code(&o, 0);
    let id = created_id(&o);
    let dan = kit_values(&o, "dan");
    assert_eq!(dan.len(), 3, "{dan:?}");
    for j in 0..3u8 {
        let want = format!("{id}:@{j}={}", label_value(&o, j));
        assert!(dan.contains(&want), "{want} not in {dan:?}");
        let label = format!(
            "extra plate, set {id}, seat @{j}, seed {}, {}: keep away from seed {}",
            ["A", "B", "C"][usize::from(j)],
            label_value(&o, j),
            ["A", "B", "C"][usize::from(j)]
        );
        assert!(out(&o).lines().any(|l| l == label), "{label}");
    }
}

#[test]
fn jf8_pr64_5_a_creator_only_set_that_lost_a_seed_hands_out_given_the_labels_value() {
    // J7 F1: a creator-only set that lost seed C had no value for seat @2's
    // extra plate anywhere (the only kit is the creator's, which holds every
    // seed), so `address` refused the plate as untied. With the label's
    // value it hands out.
    let c = creator_only();
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let id = created_id(&o);
    let extra2 = plate_at(&card, &c, 2, &c.path(2), true);
    let (a, b) = (ms1(&c, 0), ms1(&c, 1));
    let seeds = format!("{a},{b}");
    let o2 = address(&card, &["--seeds", &seeds, "--keys", &extra2]);
    code(&o2, 2);
    has(
        &o2,
        "seat @2: filled by plate 1, but nothing on this card ties this key to this wallet",
    );
    let v = format!("{id}:@2={}", label_value(&o, 2));
    let o3 = address(
        &card,
        &["--seeds", &seeds, "--keys", &extra2, "--seat-check", &v],
    );
    code(&o3, 0);
    crate::m11_common::has_address(&o3, "receive", 0, "");
    let o4 = member(
        &card,
        &["--seeds", &seeds, "--keys", &extra2, "--seat-check", &v],
    );
    code(&o4, 0);
    has(&o4, "seat @2: filled by plate 1, tied by `--seat-check`");
}

#[test]
fn jf8_pr64_5_refusals_name_the_labels_value() {
    // Spec §5c untied refusal and §7 `verify`'s untied ending (spec PR 64
    // (5)): "(for an extra plate, the value on its label)".
    let c = creator_only();
    let o = c.run();
    code(&o, 0);
    let card = c13::card_strings(&o);
    let extra2 = plate_at(&card, &c, 2, &c.path(2), true);
    let seeds = format!("{},{}", ms1(&c, 0), ms1(&c, 1));
    let o2 = address(&card, &["--seeds", &seeds, "--keys", &extra2]);
    code(&o2, 2);
    has(
        &o2,
        ", seat @2 (for an extra plate, the value on its label); if seat @2 is your own seed's, give the seed with `--seeds`",
    );
    let o3 = run("verify", &card, &["--seeds", &seeds, "--keys", &extra2]);
    code(&o3, 0);
    has(
        &o3,
        "and give your kit notes' `--seat-check` value for it, or, for an extra plate, the value on its label (if they give none,",
    );
}

#[test]
fn jf8_pr64_5_placement_ending_where_the_place_holds_every_seats_key() {
    // Spec §5c *Extra plates*, §1a's storage rule (spec PR 64 (5), review
    // r251 M-2): where the seats seed <M> fills and those of the extra plates
    // stored with it are every seat, the label's value gives §1a's offline
    // test at that place, and the placement line ends "; this plate's seat
    // check, with seed <M>, tests seed <M>'s passphrase offline: use a strong
    // passphrase". A two-seed card: each place holds the other seat's key
    // and its own seed's seat.
    let c = c13::Cr::new(OH)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,B"]);
    let o = c.run();
    code(&o, 0);
    let t = out(&o);
    for (j, l, m) in [(0, "A", "B"), (1, "B", "A")] {
        let want = format!(
            "extra mk1 plate for seat @{j} (seed {l}): store it with the creator's copy of seed {m}'s ms1 plate, never with seed {l}'s; if seed {l}'s ms1 plate or its passphrase is lost, the other seeds find every address only with this plate; this plate's seat check, with seed {m}, tests seed {m}'s passphrase offline: use a strong passphrase"
        );
        assert!(t.lines().any(|x| x == want), "{t}");
    }
}

#[test]
fn jf8_pr64_5_placement_has_no_ending_where_the_place_misses_a_seat() {
    // Three seats, three seeds: seed B's place holds B's seat @1 and the
    // extra of seat @0, not seat @2's key, so the label's value gives no
    // offline test there and the line has no ending.
    let o = creator_only().run();
    code(&o, 0);
    let t = out(&o);
    assert!(t.contains("extra mk1 plate for seat @0 (seed A): store it with the creator's copy of seed B's ms1 plate"), "{t}");
    for l in t
        .lines()
        .filter(|l| l.starts_with("extra mk1 plate for seat "))
    {
        assert!(!l.contains("tests seed"), "{l}");
        assert!(l.ends_with("only with this plate"), "{l}");
    }
}

// ---- (6) `verify --against` compares the run's keys with the md1's xpubs ----

/// A plate at seat `i`'s path holding `stranger`'s key under the card's own
/// fingerprint for the seat (a forged plate that carries the right label).
fn forged_fx_plate(fx: &Fx, i: u8, stranger: &SeedSpec) -> String {
    let path = fx.path(i);
    let seed = stranger.seed().expect("seed");
    let xpub = seed.xpub_at(&path, fx.network).expect("xpub");
    let fp = fx.owners[usize::from(i)]
        .seed()
        .expect("seed")
        .master_fingerprint();
    let kc = mk_codec::KeyCard::new(vec![fx.tie()], Some(fp), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

/// The (0, 0) md1 of `fx`, its strings in one value.
fn md1_of(fx: &Fx) -> String {
    fx.card().md1_00().expect("md1").strings.join(" ")
}

#[test]
fn jf8_pr64_6_forged_plates_are_refused_against_the_true_md1() {
    // Spec §7 `verify --against` (spec PR 64 (6), journeys r8 R8-7, J8 N1a):
    // a forged upgrade's card is byte-identical to the true one and its
    // forged plates passed "by fingerprint only" while the run held every
    // seat's key. A key the run seats where the md1 carries an xpub and the
    // card none is compared with it, and a difference is refused.
    let card = Fx::new(MULTI).untied();
    let md1 = md1_of(&Fx::new(MULTI).untied().fully_keyed());
    let stranger = other(0, "jf8-pr64-6");
    let plates: Vec<String> = (0..3)
        .map(|i| forged_fx_plate(&card, i, &stranger))
        .collect();
    let o = run(
        "verify",
        &card.strings(),
        &[
            "--keys",
            &plates[0],
            &plates[1],
            &plates[2],
            "--against",
            &md1,
        ],
    );
    code(&o, 1);
    has(
        &o,
        "member (0, 0) does not match the md1 card at seat @0: the key this run seats there is not the md1 card's xpub",
    );
    lacks(&o, "compared at seats @0, @1 and @2 by fingerprint only");
}

/// A plate at seat `i`'s path holding the true owner's public key under the
/// card's own fingerprint for the seat, with another chain code (0x42 x 32):
/// a forgery that needs no secret, since an xpub's public key is public.
fn same_key_other_chain_code_plate(fx: &Fx, i: u8) -> String {
    let path = fx.path(i);
    let mut xpub = fx.xpub(i);
    xpub.chain_code = bitcoin::bip32::ChainCode::from([0x42u8; 32]);
    let fp = fx.owners[usize::from(i)]
        .seed()
        .expect("seed")
        .master_fingerprint();
    let kc = mk_codec::KeyCard::new(vec![fx.tie()], Some(fp), path, xpub);
    mk_codec::encode(&kc).expect("mk1").join(" ")
}

#[test]
fn jf8_pr64_6_same_key_other_chain_code_is_refused() {
    // Spec §7 `verify --against` (spec PR 64 (6)): the key a run seats is
    // compared with the md1's xpub, "chain code and key alone". A plate with
    // the true public key and another chain code derives other addresses and
    // is refused.
    let card = Fx::new(MULTI).untied();
    let md1 = md1_of(&Fx::new(MULTI).untied().fully_keyed());
    let p0 = same_key_other_chain_code_plate(&card, 0);
    let (p1, p2) = (card.plate(1), card.plate(2));
    let o = run(
        "verify",
        &card.strings(),
        &["--keys", &p0, &p1, &p2, "--against", &md1],
    );
    code(&o, 1);
    has(
        &o,
        "member (0, 0) does not match the md1 card at seat @0: the key this run seats there is not the md1 card's xpub",
    );
}

#[test]
fn jf8_pr64_6_the_runs_own_keys_pass_by_xpub() {
    // J8 N1b (spec PR 64 (6)): on a card without fingerprints the owner's
    // plates and values `--against` the true keyed md1 were refused "cannot
    // be compared" though the run held the matching keys; a match counts as
    // compared by xpub, so the pass is not qualified.
    let card = Fx::new(MULTI).untied().no_fingerprints();
    let md1 = md1_of(&Fx::new(MULTI).untied().no_fingerprints().fully_keyed());
    let (p0, p1, p2) = (card.plate(0), card.plate(1), card.plate(2));
    let (v0, v1, v2) = (card.seat_check(0), card.seat_check(1), card.seat_check(2));
    let o = run(
        "verify",
        &card.strings(),
        &[
            "--keys",
            &p0,
            &p1,
            &p2,
            "--seat-check",
            &v0,
            "--seat-check",
            &v1,
            "--seat-check",
            &v2,
            "--against",
            &md1,
        ],
    );
    code(&o, 0);
    has(
        &o,
        "(0, 0) matches the md1 card: the same template, and each seat's xpub where both carry one, else its fingerprint, and its origin path (the two carry xpubs or fingerprints at different seats)",
    );
    assert_eq!(
        out(&o).trim_end().lines().last(),
        Some("verify: passed"),
        "{}",
        text(&o)
    );
    // Without any key the same seats cannot be compared, and are named.
    let o = run("verify", &card.strings(), &["--against", &md1]);
    code(&o, 2);
    has(
        &o,
        "member (0, 0) cannot be compared with the md1 card at seat @0: the md1 card carries its xpub, and this card neither keys it nor declares its fingerprint",
    );
}

#[test]
fn jf8_pr64_6_a_seat_the_run_holds_no_key_for_is_still_by_fingerprint_only() {
    // The fingerprint-only line stays for a seat the run seats no key at: a
    // fingerprinted card given no key at all, against the keyed md1.
    let card = Fx::new(MULTI).untied();
    let md1 = md1_of(&Fx::new(MULTI).untied().fully_keyed());
    let o = run("verify", &card.strings(), &["--against", &md1]);
    code(&o, 0);
    has(
        &o,
        "verify: passed, but the md1 card was compared at seats @0, @1 and @2 by fingerprint only: the md1 card's xpubs there are not checked, since this card carries none; compare those seats' seat checks with their holders'",
    );
}

// ---- (8) `member --as md1` prints an `md descriptor` command only where md
// ---- can run it ------------------------------------------------------------

/// The md-cli binary to run printed commands under, when one is present
/// (`MR_TEST_MD_BIN`, else `/scratch/cache/ci-tools/bin/md`). With
/// `MR_REQUIRE_TOOLS` set, a missing binary fails the row.
fn md_bin() -> Option<std::path::PathBuf> {
    tool_bin("MR_TEST_MD_BIN", "/scratch/cache/ci-tools/bin/md", "md-cli")
}

/// The tool binary `var` names (else `default`), when it is a file; with
/// `MR_REQUIRE_TOOLS` set, a missing one panics instead of the row falling
/// back to its in-process run (BRIEF 15 item 1).
pub fn tool_bin(var: &str, default: &str, name: &str) -> Option<std::path::PathBuf> {
    let p = std::env::var_os(var)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| default.into());
    if p.is_file() {
        return Some(p);
    }
    assert!(
        std::env::var_os("MR_REQUIRE_TOOLS").is_none(),
        "{name} is required (MR_REQUIRE_TOOLS) but {} is not a file",
        p.display()
    );
    None
}

/// Runs `cmd` through `sh -c` with `bin`'s folder first on PATH: its exit
/// code, stdout and stderr.
pub fn run_tool(bin: &std::path::Path, cmd: &str) -> (i32, String, String) {
    let dir = bin.parent().expect("dir").to_owned();
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let o = std::process::Command::new("sh")
        .args(["-c", cmd])
        .env("PATH", path)
        .output()
        .expect("run the tool");
    (
        o.status.code().expect("exit"),
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
    )
}

/// Run what you print (item T, `mr-repair-remedy-fails-as-printed`): the
/// one backticked `ms repair` command in `printed`, and, when ms-cli is
/// present (`MR_TEST_MS_BIN`, else `/scratch/cache/ci-tools/bin/ms`; with
/// `MR_REQUIRE_TOOLS` set a missing one fails the row), that command run as
/// printed with `plate` on its stdin: its exit code, stdout and stderr.
pub fn ms_repair_as_printed(printed: &str, plate: &str) -> (String, Option<(i32, String, String)>) {
    let cmd = crate::fj2_common::backticked_command(printed, "ms repair");
    let run = tool_bin("MR_TEST_MS_BIN", "/scratch/cache/ci-tools/bin/ms", "ms-cli")
        .map(|bin| run_tool(&bin, &format!("printf '%s\\n' '{plate}' | {cmd}")));
    (cmd, run)
}

/// A printed command line split into words as `sh` splits it, for the
/// quoting printed commands use: blanks separate words, `'…'` is literal,
/// `"…"` is literal where it holds no `$`, `` ` `` or `\`. Any other shell
/// syntax (an unquoted `\ $ ` ; & | < > ( ) { } * ? [ ] ~ # !` or a line
/// break, an unclosed quote) is an error: the in-process runs model no
/// more of the shell than this, and refuse the rest rather than guess.
pub fn sh_words(cmd: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = cmd.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            }
            '\'' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => cur.push(c),
                        None => return Err(format!("unclosed ' in {cmd}")),
                    }
                }
            }
            '"' => {
                in_word = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some(c @ ('$' | '`' | '\\')) => {
                            return Err(format!("`{c}` inside \"…\" is not modelled: {cmd}"));
                        }
                        Some(c) => cur.push(c),
                        None => return Err(format!("unclosed \" in {cmd}")),
                    }
                }
            }
            c if "\\$`;&|<>(){}*?[]~#!\n\r".contains(c) => {
                return Err(format!("unquoted `{c}` is not modelled: {cmd}"));
            }
            c => {
                in_word = true;
                cur.push(c);
            }
        }
    }
    if in_word {
        words.push(cur);
    }
    Ok(words)
}

/// Whether `md` and `mk` read a coin type in `path`, and it is not the one of
/// the run's network: they refuse it without `--accept-coin-type-mismatch`.
pub fn other_coin(path: &bitcoin::bip32::DerivationPath, main: bool) -> bool {
    let t = path.to_string().replace('h', "'");
    let v: Vec<&str> = t.split('/').collect();
    ["44'", "48'", "49'", "84'", "86'", "87'", "352'", "270028'"].contains(&v[0])
        && v.get(1) == Some(&if main { "1'" } else { "0'" })
}

/// What md-cli 0.20.3 prints on stdout for a printed `md descriptor`
/// command, computed in-process with md-codec and mk-codec (BRIEF 15 item
/// 1), or why it refuses. It models the two forms `member --as md1` prints
/// and no other: `md descriptor <md1 strings> [--network N]`, rendered from
/// the md1's own keys (md-cli `cmd/build.rs` `build_descriptor`, the phrase
/// path), and `md descriptor <md1 strings> [--network N] --from-mk1 <mk1
/// strings> --seat '@i=<chunk-set-id>' …` with every slot asserted (md-cli
/// `seat::run`: grouping by chunk-set id, the card-set and declaration door
/// checks, `--seat` directives, A2's origin rule, a perfect matching, and
/// `seat/compose.rs`'s composition). Every token is parsed as md's clap
/// parser takes it; one it does not model (an unknown flag, `--x=v`, a `#k`
/// ordinal, a slot left to the matcher) is an error, never ignored. Not
/// modelled, and so not refused here: N1's repeated-placeholder door check
/// and the auto-partition of colliding mk1 groups. Where md-cli is present,
/// [`run_md`] runs both and asserts they agree.
pub fn md_in_process(cmd: &str) -> Result<String, String> {
    use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint};
    use mk_codec::string_layer::{StringLayerHeader, decode_string};
    let w = sh_words(cmd)?;
    let [md, verb, rest @ ..] = w.as_slice() else {
        return Err(format!("not an md command: {cmd}"));
    };
    if md != "md" || verb != "descriptor" {
        return Err(format!("only `md descriptor` is modelled: {cmd}"));
    }
    let mut phrases: Vec<String> = Vec::new();
    let mut from_mk1: Vec<String> = Vec::new();
    let mut seats: Vec<String> = Vec::new();
    let mut accept = false;
    let mut network: Option<bitcoin::Network> = None;
    let mut accept_coin = false;
    let mut it = rest.iter().peekable();
    while let Some(t) = it.next() {
        let value = |v: Option<&String>| -> Result<String, String> {
            v.filter(|v| !v.starts_with('-'))
                .cloned()
                .ok_or_else(|| format!("{t} takes a value: {cmd}"))
        };
        match t.as_str() {
            "--network" => {
                if network.is_some() {
                    return Err(format!("--network given twice: {cmd}"));
                }
                network = Some(match value(it.next())?.as_str() {
                    "mainnet" => bitcoin::Network::Bitcoin,
                    "testnet" => bitcoin::Network::Testnet,
                    "signet" => bitcoin::Network::Signet,
                    "regtest" => bitcoin::Network::Regtest,
                    n => return Err(format!("--network {n} is not md's: {cmd}")),
                });
            }
            "--from-mk1" => {
                // `num_args = 1..`: every following word up to the next flag.
                from_mk1.push(value(it.next())?);
                while let Some(v) = it.next_if(|v| !v.starts_with('-')) {
                    from_mk1.push(v.clone());
                }
            }
            "--seat" => seats.push(value(it.next())?),
            "--accept-tie-mismatch" => accept = true,
            "--accept-coin-type-mismatch" => accept_coin = true,
            f if f.starts_with('-') => {
                return Err(format!("`{f}` is not modelled: {cmd}"));
            }
            p => phrases.push(p.to_owned()),
        }
    }
    let network = network.unwrap_or(bitcoin::Network::Bitcoin);
    if phrases.is_empty() {
        return Err(format!("no md1 strings: {cmd}"));
    }
    let decode = |strings: &[String]| -> Result<md_codec::Descriptor, String> {
        let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
        if refs.len() == 1 {
            md_codec::decode_md1_string(refs[0])
        } else {
            md_codec::reassemble(&refs)
        }
        .map_err(|e| format!("md1: {e}"))
    };
    let strip = |v: &[String]| -> Vec<String> {
        v.iter()
            .map(|s| md_codec::encode::strip_display_separators(s))
            .collect()
    };
    // md's step-1 dedupe (`seat::input::dedupe_strings`).
    let dedupe = |v: &[String]| -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        let mut keys: Vec<String> = Vec::new();
        for s in v {
            let n: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            if !n.is_empty() && !keys.contains(&n.to_lowercase()) {
                keys.push(n.to_lowercase());
                seen.push(n);
            }
        }
        seen
    };
    let descriptor = if from_mk1.is_empty() {
        if !seats.is_empty() {
            return Err(format!("--seat needs --from-mk1: {cmd}"));
        }
        decode(&strip(&phrases))?
    } else {
        let policy = decode(&dedupe(&strip(&phrases)))?;
        if policy.is_wallet_policy() {
            return Err(format!("--from-mk1 beside an md1 that carries keys: {cmd}"));
        }
        // The cards, grouped by chunk-set id (a single string is its own
        // group, which no `--seat` can name).
        let mut groups: Vec<(Option<u32>, Vec<String>)> = Vec::new();
        for s in dedupe(&from_mk1) {
            let d = decode_string(&s).map_err(|e| format!("mk1 {s}: {e}"))?;
            let (h, _) =
                StringLayerHeader::from_5bit_symbols(d.data()).map_err(|e| format!("mk1: {e}"))?;
            let id = match h {
                StringLayerHeader::Chunked { chunk_set_id, .. } => Some(chunk_set_id),
                _ => None,
            };
            match groups.iter_mut().find(|(g, _)| id.is_some() && *g == id) {
                Some((_, v)) => v.push(s),
                None => groups.push((id, vec![s])),
            }
        }
        let mut cards: Vec<(Option<u32>, mk_codec::KeyCard)> = Vec::new();
        for (id, v) in &groups {
            let refs: Vec<&str> = v.iter().map(String::as_str).collect();
            cards.push((
                *id,
                mk_codec::decode(&refs).map_err(|e| format!("mk1: {e}"))?,
            ));
        }
        // The slots' declarations.
        let decls: Vec<(Option<[u8; 4]>, DerivationPath)> =
            md_codec::canonicalize::expand_per_at_n(&policy)
                .map_err(|e| format!("md1: {e}"))?
                .into_iter()
                .map(|e| {
                    let path: Vec<ChildNumber> = e
                        .origin_path
                        .components
                        .iter()
                        .map(|c| {
                            if c.hardened {
                                ChildNumber::Hardened { index: c.value }
                            } else {
                                ChildNumber::Normal { index: c.value }
                            }
                        })
                        .collect();
                    (e.fingerprint, DerivationPath::from(path))
                })
                .collect();
        // Door checks (md-cli `seat/satisfy.rs`).
        for (a, x) in decls.iter().enumerate() {
            for y in &decls[a + 1..] {
                if x.0.is_some() && x == y {
                    return Err(format!("two slots declare one origin: {cmd}"));
                }
            }
        }
        for (a, (_, x)) in cards.iter().enumerate() {
            for (_, y) in &cards[a + 1..] {
                if x.origin_fingerprint.is_some()
                    && x.origin_fingerprint == y.origin_fingerprint
                    && x.origin_path == y.origin_path
                    && x.xpub != y.xpub
                {
                    return Err(format!("two cards, one origin, two xpubs: {cmd}"));
                }
                if x.xpub.public_key == y.xpub.public_key && x.xpub.chain_code == y.xpub.chain_code
                {
                    return Err(format!("two cards carry one xpub: {cmd}"));
                }
            }
        }
        // `--seat '@i=<5 hex digits>'` (md-cli `seat/directive.rs`).
        let mut seated: Vec<Option<usize>> = vec![None; decls.len()];
        let mut pinned: Vec<(u8, u32)> = Vec::new();
        for s in &seats {
            let (lhs, rhs) = s
                .split_once('=')
                .ok_or_else(|| format!("--seat {s}: no `=`: {cmd}"))?;
            let i: u8 = lhs
                .strip_prefix('@')
                .unwrap_or(lhs)
                .parse()
                .map_err(|_| format!("--seat {s}: slot: {cmd}"))?;
            if rhs.contains('#') {
                return Err(format!("--seat {s}: a `#k` ordinal is not modelled: {cmd}"));
            }
            let digits = rhs
                .strip_prefix("0x")
                .or_else(|| rhs.strip_prefix("0X"))
                .unwrap_or(rhs);
            if digits.len() != 5 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("--seat {s}: not a five-digit chunk-set id: {cmd}"));
            }
            let id = u32::from_str_radix(digits, 16).expect("hex");
            if let Some((_, prev)) = pinned.iter().find(|(j, _)| *j == i) {
                if *prev != id {
                    return Err(format!("--seat @{i} named twice: {cmd}"));
                }
                continue;
            }
            pinned.push((i, id));
            let Some(decl) = decls.get(usize::from(i)) else {
                return Err(format!("--seat @{i}: no such slot: {cmd}"));
            };
            let at: Vec<usize> = (0..cards.len())
                .filter(|k| cards[*k].0 == Some(id))
                .collect();
            let [k] = at.as_slice() else {
                return Err(format!("--seat {s}: no card has that id: {cmd}"));
            };
            let card = &cards[*k].1;
            let fits = card.origin_path == decl.1
                && match (decl.0, card.origin_fingerprint) {
                    (Some(want), Some(have)) => Fingerprint::from(want) == have,
                    (Some(_), None) => false,
                    (None, _) => true,
                };
            if !fits {
                return Err(format!("--seat {s}: the card cannot sit in @{i}: {cmd}"));
            }
            seated[usize::from(i)] = Some(*k);
        }
        let Some(assignment) = seated.iter().copied().collect::<Option<Vec<usize>>>() else {
            return Err(format!(
                "a slot not asserted by --seat is not modelled: {cmd}"
            ));
        };
        let mut used = assignment.clone();
        used.sort_unstable();
        used.dedup();
        if used.len() != assignment.len() || cards.len() != decls.len() {
            return Err(format!("no perfect matching: {cmd}"));
        }
        // Composition (md-cli `seat/compose.rs`): the Pubkeys TLV, and an
        // absent fingerprint filled from the seated card.
        let mut d = policy.clone();
        d.tlv.pubkeys = Some(
            assignment
                .iter()
                .enumerate()
                .map(|(slot, k)| {
                    let x = &cards[*k].1.xpub;
                    let mut p = [0u8; 65];
                    p[..32].copy_from_slice(x.chain_code.as_ref());
                    p[32..].copy_from_slice(&x.public_key.serialize());
                    (slot as u8, p)
                })
                .collect(),
        );
        let mut fps = d.tlv.fingerprints.clone().unwrap_or_default();
        let mut filled = false;
        for (slot, k) in assignment.iter().enumerate() {
            let i = slot as u8;
            if fps.iter().any(|(j, _)| *j == i) {
                continue;
            }
            if let Some(fp) = cards[*k].1.origin_fingerprint {
                fps.push((i, fp.to_bytes()));
                filled = true;
            }
        }
        if filled {
            fps.sort_by_key(|(i, _)| *i);
            d.tlv.fingerprints = Some(fps);
        }
        // The verdict on what the cards name.
        let named: Vec<[u8; 4]> = cards
            .iter()
            .flat_map(|(_, c)| c.wallet_ties.clone())
            .collect();
        let own = md_codec::compute_wallet_tie(&d).map_err(|e| format!("md1: {e}"))?;
        if !named.is_empty() && !named.contains(&own) && !accept {
            return Err(format!("no key card names the wallet: {cmd}"));
        }
        d
    };
    if !descriptor.is_wallet_policy() {
        return Err(format!("a keyless template has no concrete form: {cmd}"));
    }
    for e in md_codec::canonicalize::expand_per_at_n(&descriptor).map_err(|e| e.to_string())? {
        let path = mr_codec::hot::derivation_path(&e.origin_path);
        if other_coin(&path, network == bitcoin::Network::Bitcoin) && !accept_coin {
            return Err(format!("network mismatch (coin type) at {path}: {cmd}"));
        }
    }
    md_codec::to_miniscript_descriptor_multipath_with_network(&descriptor, network)
        .map(|d| d.to_string())
        .map_err(|e| format!("render: {e}"))
}

/// Runs a printed `md ...` command line as printed: under md-cli through
/// `sh -c` when one is present, and always in-process ([`md_in_process`]).
/// Where both run they must agree: both exit 0 with the same stdout, or
/// both refuse. Its exit code (the in-process run's: 0, or 1 for a
/// refusal) and its stdout.
pub fn run_md(cmd: &str) -> (i32, String) {
    let ours = md_in_process(cmd);
    if let Some(bin) = md_bin() {
        let (rc, stdout, stderr) = run_tool(&bin, cmd);
        match &ours {
            Ok(s) => {
                assert_eq!(
                    rc, 0,
                    "md-cli refuses what md-codec renders: {cmd}: {stderr}"
                );
                assert_eq!(stdout.trim_end(), s, "md-cli and md-codec differ on {cmd}");
            }
            Err(e) => assert_ne!(
                rc, 0,
                "md-cli runs what the in-process run refuses ({e}): {cmd}: {stdout}"
            ),
        }
    }
    match ours {
        Ok(s) => (0, s),
        Err(e) => (1, e),
    }
}

/// The stdout line that starts `md descriptor `, if any.
pub fn md_line(o: &Output) -> Option<String> {
    out(o)
        .replace("\r\n", "\n")
        .lines()
        .find(|l| l.starts_with("md descriptor "))
        .map(str::to_owned)
}

/// `member --as md1` of `fx` with `rest`.
pub fn member_md1(fx: &Fx, rest: &[&str]) -> Output {
    let mut a = vec!["--as", "md1"];
    a.extend_from_slice(rest);
    member(&fx.strings(), &a)
}

#[test]
fn jf8_pr64_8_a_seed_filled_seat_on_a_keyless_card_prints_no_command_and_a_note() {
    // Spec §4 `member --as md1` (spec PR 64 (8), journeys r8 R8-12, J1 M-1):
    // md-cli 0.20.3 seats every slot or none, so a card whose seat a seed
    // fills gets no command, and a note names the seat.
    let fx = Fx::new(OH).untied();
    let (p0, s1) = (fx.plate(0), fx.ms1(1));
    let o = member_md1(
        &fx,
        &[
            "--seeds",
            &s1,
            "--keys",
            &p0,
            "--seat-check",
            &fx.seat_check(0),
        ],
    );
    code(&o, 0);
    assert_eq!(md_line(&o), None, "{}", text(&o));
    has(
        &o,
        "no `md descriptor` command: md seats only mk1 plates, and seat @1 is filled by seed 1: give seat @1's mk1 plate to get one (`mr member --as descriptor` prints this member's descriptor)",
    );
    // Two such seats read in the plural.
    let fx = Fx::new(MULTI).untied();
    let s = format!("{},{}", fx.ms1(1), fx.ms1(2));
    let o = member_md1(
        &fx,
        &[
            "--seeds",
            &s,
            "--keys",
            &fx.plate(0),
            "--seat-check",
            &fx.seat_check(0),
        ],
    );
    code(&o, 0);
    has(
        &o,
        "no `md descriptor` command: md seats only mk1 plates, and seats @1 and @2 are filled by seed 1 and seed 2: give those seats' mk1 plates to get one",
    );
}

#[test]
fn jf8_pr64_8_plates_for_every_seat_print_the_from_mk1_command_and_md_runs_it() {
    // The command stays where the card keys no seat and the plates fill
    // every seat; run as printed under md-cli 0.20.3 it exits 0.
    let fx = Fx::new(OH).untied();
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let o = member_md1(
        &fx,
        &["--keys", &p0, &p1, "--seat-check", &v0, "--seat-check", &v1],
    );
    code(&o, 0);
    let cmd = md_line(&o).unwrap_or_else(|| panic!("no command: {}", text(&o)));
    assert!(cmd.contains(" --network testnet --from-mk1 "), "{cmd}");
    assert_eq!(cmd.matches("--seat '@").count(), 2, "{cmd}");
    assert!(
        !text(&o).contains("no `md descriptor` command"),
        "{}",
        text(&o)
    );
    let (rc, t) = run_md(&cmd);
    assert_eq!(rc, 0, "{cmd}: {t}");
    assert!(t.contains("wsh(or_d("), "{t}");
}

#[test]
fn jf8_pr64_8_a_partly_keyed_card_prints_no_command_and_the_keyed_note() {
    // A card that keys some seats but not all, the run seating a plate: no
    // command (md refuses `--from-mk1` beside an md1 that carries keys), and
    // a note names the keyed seats.
    let fx = Fx::new(MULTI).untied().keyed(&[0]);
    let (p1, p2) = (fx.plate(1), fx.plate(2));
    let (v1, v2) = (fx.seat_check(1), fx.seat_check(2));
    let o = member_md1(
        &fx,
        &["--keys", &p1, &p2, "--seat-check", &v1, "--seat-check", &v2],
    );
    code(&o, 0);
    assert_eq!(md_line(&o), None, "{}", text(&o));
    has(
        &o,
        "no `md descriptor` command: md seats mk1 plates only into an md1 that keys no seat, and this card keys seat @0 (`mr member --as descriptor` prints this member's descriptor)",
    );
    // Two keyed seats read in the plural.
    let fx = Fx::new(MULTI).untied().keyed(&[0, 1]);
    let p2 = fx.plate(2);
    let o = member_md1(&fx, &["--keys", &p2, "--seat-check", &fx.seat_check(2)]);
    code(&o, 0);
    has(
        &o,
        "and this card keys seats @0 and @1 (`mr member --as descriptor`",
    );
    // No plate seated on a partly keyed card: neither command nor note.
    let fx = Fx::new(MULTI).untied().keyed(&[0]);
    let s = format!("{},{}", fx.ms1(1), fx.ms1(2));
    let o = member_md1(&fx, &["--seeds", &s]);
    code(&o, 0);
    assert_eq!(md_line(&o), None, "{}", text(&o));
    lacks(&o, "no `md descriptor` command");
}

#[test]
fn jf8_pr64_8_a_fully_keyed_card_prints_the_plain_command_and_md_runs_it() {
    // A card that keys every seat: the plain `md descriptor <md1 strings>
    // --network <N>`, which needs no plate, printed whatever the run gives;
    // run as printed under md-cli 0.20.3 it renders the descriptor from the
    // md1's own keys.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let o = member_md1(&fx, &[]);
    code(&o, 0);
    let cmd = md_line(&o).unwrap_or_else(|| panic!("no command: {}", text(&o)));
    assert!(cmd.ends_with(" --network testnet"), "{cmd}");
    assert!(
        !cmd.contains("--from-mk1") && !cmd.contains("--seat"),
        "{cmd}"
    );
    assert!(
        !text(&o).contains("no `md descriptor` command"),
        "{}",
        text(&o)
    );
    let (rc, t) = run_md(&cmd);
    assert_eq!(rc, 0, "{cmd}: {t}");
    assert!(t.contains("wsh(multi(2,"), "{t}");
    // The same with plates given.
    let o = member_md1(&fx, &["--keys", &fx.plate(1)]);
    code(&o, 0);
    assert_eq!(md_line(&o), Some(cmd), "{}", text(&o));
}

#[test]
fn jf8_pr64_8_a_changed_md_command_is_refused_with_or_without_md() {
    // BRIEF 15 item 1 (review r1 I-1, run-what-you-print review I-1/I-2):
    // the in-process run takes the whole printed line, so a word md would
    // refuse fails the row whether or not md-cli is installed; where it
    // is, md-cli refuses it too.
    let refused = |bad: &str| {
        let (rc, t) = run_md(bad);
        assert_ne!(rc, 0, "{bad}: {t}");
    };
    // The plain command of a fully keyed card.
    let fx = Fx::new(MULTI).untied().fully_keyed();
    let plain = md_line(&member_md1(&fx, &[])).expect("plain command");
    assert_eq!(run_md(&plain).0, 0, "{plain}");
    let first = plain.split(' ').nth(2).expect("an md1 string");
    for bad in [
        format!("{plain} --bogus"),
        plain.replace("--network testnet", "--network bogusnet"),
        plain.replacen(first, "", 1),
        format!("{plain} '"),
    ] {
        refused(&bad);
    }
    // The `--from-mk1` command of a keyless card.
    let fx = Fx::new(OH).untied();
    let (p0, p1) = (fx.plate(0), fx.plate(1));
    let (v0, v1) = (fx.seat_check(0), fx.seat_check(1));
    let o = member_md1(
        &fx,
        &["--keys", &p0, &p1, "--seat-check", &v0, "--seat-check", &v1],
    );
    let seated = md_line(&o).expect("from-mk1 command");
    assert_eq!(run_md(&seated).0, 0, "{seated}");
    let seat = |i: u8| -> String {
        let pat = format!("--seat '@{i}=");
        let at = seated.find(&pat).expect("seat") + pat.len();
        seated[at..at + 5].to_owned()
    };
    let (s0, s1) = (seat(0), seat(1));
    for bad in [
        format!("{seated} --bogus"),
        seated.replace(&format!("@0={s0}'"), &format!("@0={s0}0'")),
        seated.replace(&format!("@0={s0}'"), "@0=00000'"),
        seated
            .replace(&format!("@0={s0}'"), &format!("@0={s1}'"))
            .replacen(&format!("@1={s1}'"), &format!("@1={s0}'"), 1),
        seated.replace(" --from-mk1 ", " "),
    ] {
        refused(&bad);
    }
}

// ---- (10) the mk1 "cannot be corrected" refusal names the string's length ---

/// The OH card's plate for seat 0, its strings.
fn plate_strings() -> Vec<String> {
    Fx::new(OH)
        .untied()
        .plate(0)
        .split(' ')
        .map(str::to_owned)
        .collect()
}

/// `verify` of the OH card with the plate `strings` as one `--keys` value.
fn verify_plate(strings: &[String]) -> Output {
    let fx = Fx::new(OH).untied();
    let joined = strings.join(" ");
    run("verify", &fx.strings(), &["--keys", &joined])
}

const MK_TAIL: &str = "count the engraved characters and compare them with the plate: each string of an mk1 plate but its last has 111";

#[test]
fn jf8_pr64_10_a_character_left_out_names_the_count() {
    // Spec §3 *Error correction* (spec PR 64 (10), journeys r8 R8-19, J7 F4):
    // a string with a character left out is 110 characters for 111; the
    // refusal names the count and the length every string but the last has.
    let mut v = plate_strings();
    assert_eq!(v[0].len(), 111, "the first string of a plate");
    v[0].remove(30);
    let o = verify_plate(&v);
    code(&o, 2);
    has(
        &o,
        "key 1, string 1 of 2: the mk1 checksum does not verify and cannot be corrected: more than 4 substitutions, or a character left out or added (which `mk repair` does not correct): count its characters and check each against the plate; `mk repair` corrects up to 4 substituted characters; string 1 has 110 characters, `mk1` included, spaces and hyphens not counted: count the engraved characters and compare them with the plate: each string of an mk1 plate but its last has 111",
    );
}

#[test]
fn jf8_pr64_10_a_string_cut_short_names_the_count() {
    let mut v = plate_strings();
    v[0].truncate(40);
    let o = verify_plate(&v);
    code(&o, 2);
    has(
        &o,
        "key 1, string 1 of 2: the mk1 checksum does not verify and cannot be corrected",
    );
    has(
        &o,
        &format!(
            "; string 1 has 40 characters, `mk1` included, spaces and hyphens not counted: {MK_TAIL}"
        ),
    );
}

#[test]
fn jf8_pr64_10_one_text_whichever_order_the_strings_are_typed_in() {
    // Review r245 M-6: <j> counts the strings as typed, which may be in any
    // order (E54 R4-6), so the text is one for every string, and a plate's
    // last string typed first is named by its place as typed.
    let v = plate_strings();
    let last_len = v[1].len();
    assert_ne!(last_len, 111, "the last string is the short one");
    let mut typed_first = vec![v[1].clone(), v[0].clone()];
    typed_first[0].remove(20);
    let o = verify_plate(&typed_first);
    code(&o, 2);
    has(
        &o,
        "key 1, string 1 of 2: the mk1 checksum does not verify and cannot be corrected",
    );
    has(
        &o,
        &format!(
            "; string 1 has {} characters, `mk1` included, spaces and hyphens not counted: {MK_TAIL}",
            last_len - 1
        ),
    );
    // A string typed in groups: spaces are not counted.
    let mut grouped = v.clone();
    grouped[0].remove(30);
    let spaced: String = grouped[0]
        .as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("ascii"))
        .collect::<Vec<_>>()
        .join(" ");
    let fx = Fx::new(OH).untied();
    let o = run(
        "verify",
        &fx.strings(),
        &["--keys", &format!("{spaced} {}", v[1])],
    );
    code(&o, 2);
    has(
        &o,
        "; string 1 has 110 characters, `mk1` included, spaces and hyphens not counted",
    );
}

#[test]
fn jf8_pr64_10_a_correctable_string_keeps_its_text_with_no_count() {
    // The count belongs to the refusal beyond correction only: a string with
    // substitutions keeps the "typed or engraved wrong" text.
    let mut v = plate_strings();
    let mut c: Vec<char> = v[0].chars().collect();
    c[8] = if c[8] == 'q' { 'p' } else { 'q' };
    v[0] = c.into_iter().collect();
    let o = verify_plate(&v);
    code(&o, 2);
    has(
        &o,
        "key 1, string 1 of 2: the mk1 checksum does not verify: a character was typed or engraved wrong",
    );
    lacks(&o, "characters, `mk1` included");
}

// ---- (11) the closing checklist and the move's step (2) take the values ----

/// The closing checklist's lines of a `create` run, without their "  - ".
fn checklist(o: &Output) -> Vec<String> {
    let t = out(o).replace("\r\n", "\n");
    let mut it = t.lines().skip_while(|l| *l != "closing checklist:");
    it.next();
    it.take_while(|l| l.starts_with("  - "))
        .map(|l| l.trim_start_matches("  - ").to_owned())
        .collect()
}

/// The checklist line that starts `start`.
fn checklist_line(o: &Output, start: &str) -> String {
    checklist(o)
        .into_iter()
        .find(|l| l.starts_with(start))
        .unwrap_or_else(|| panic!("no checklist line {start:?}: {}", text(o)))
}

/// The co-signer and open-heir line, with the record in or out.
fn cosigner_line(record: bool) -> String {
    format!(
        "each co-signer, and each heir whose card is open, runs `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES {}THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED) at their kit, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments their kit notes give, each with its flag",
        if record {
            "\"THEIR_DEVICE_RECORD\" "
        } else {
            ""
        }
    )
}

const COSIGNER: &str = "each co-signer, and each heir whose card is open, runs ";

#[test]
fn jf8_pr64_11_checklist_line_on_a_card_with_fingerprints_has_no_record() {
    // Spec §6 *Unengraved sets* (spec PR 64 (11), journeys r8 J4 §5): the
    // line for co-signers and open heirs takes THEIR_KIT_SEAT_CHECKS, glossed;
    // "THEIR_DEVICE_RECORD" only where the card declares no fingerprint for a
    // seat such a holder's seed fills and that holder's kit notes give no
    // value, so a card with fingerprints prints none.
    let o = fp_kits().run();
    code(&o, 0);
    assert_eq!(checklist_line(&o, COSIGNER), cosigner_line(false));
}

#[test]
fn jf8_pr64_11_checklist_line_on_a_no_fingerprints_card_with_kit_values_has_no_record() {
    // Without fingerprints, bob's seed confirms nothing, but his kit notes
    // give values for the seats he holds no seed for, and a value that
    // matches in both halves confirms a seed (R8-5): no record adds a check.
    let o = nofp_kits().run();
    code(&o, 0);
    assert_eq!(checklist_line(&o, COSIGNER), cosigner_line(false));
    assert!(!kit_values(&o, "bob").is_empty());
}

#[test]
fn jf8_pr64_11_checklist_line_prints_the_record_where_nothing_else_confirms() {
    // A `--no-fingerprints` card whose co-signer holds every seed: no seat
    // for his kit notes to give a value for, and nothing declared for the
    // seats his seeds fill: the record is the check, and the line prints it.
    let o = c13::Cr::new(c13::MULTI)
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ])
        .roles(&["alice=creator:A,B,C", "bob=cosigner:A,B,C"])
        .run();
    code(&o, 0);
    assert_eq!(checklist_line(&o, COSIGNER), cosigner_line(true));
    assert!(kit_values(&o, "bob").is_empty());
}

#[test]
fn jf8_pr64_11_executor_line_takes_the_kit_values() {
    // Spec §6 *Unengraved sets*: "each executor runs `mr verify MR1_CARD
    // --network <net> --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` at their
    // kit before taking it".
    let o = c13::Cr::new(c13::MULTI)
        .roles(&["alice=creator:A,B", "bob=heir:C", "carol=helper"])
        .with(&["--heir-card", "bob=executor:carol"])
        .run();
    code(&o, 0);
    assert_eq!(
        checklist_line(&o, "each executor runs "),
        "each executor runs `mr verify MR1_CARD --network testnet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` at their kit before taking it: its mk1 plates are the only ones its executor-mode heirs will have"
    );
}

#[test]
fn jf8_pr64_11_passphrase_holders_line_takes_the_kit_values() {
    // Spec §6 *Unengraved sets*: the passphrase seed's holder runs `mr verify
    // MR1_CARD --network <net> --keys THEIR_KIT_MK1_PLATES
    // "THEIR_DEVICE_RECORD" THEIR_KIT_SEAT_CHECKS` at their kit.
    let mut c = c13::Cr::new(c13::MULTI);
    c.owners[0] = SeedSpec::with_passphrase(0, "m13a", "jf8-pass");
    let plain = SeedSpec::tag(0, "m13a");
    let s = seeds_arg(&[&plain, &c.owners[1].clone(), &c.owners[2].clone()]);
    let o = c
        .with(&["--seeds", &s, "--passphrase", "1=-"])
        .run_in("jf8-pass\njf8-pass\n");
    code(&o, 0);
    let l = checklist_line(&o, "seed 1 (letter A) has a passphrase");
    // Spec section 18 item 10 (c): one line, no command of its own; the
    // holder's run is their kit's own `mr verify` line, with the flag.
    assert_eq!(
        l,
        "seed 1 (letter A) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds"
    );
    assert!(!l.contains("THEIR_DEVICE_RECORD"), "{l}");
}

/// The "seat i: letter L typed, not checked against a seed" line of seat
/// `i`.
fn typed_line(o: &Output, i: u8) -> String {
    let head = format!("seat {i}: letter ");
    out(o)
        .lines()
        .find(|l| l.starts_with(&head) && l.contains("typed, not checked against a seed"))
        .unwrap_or_else(|| panic!("no typed line for seat {i}: {}", text(o)))
        .to_owned()
}

#[test]
fn jf8_pr64_11_seat_map_unverified_line_with_fingerprints() {
    // Spec §5c "seat map unverified" (spec PR 64 (11)): the command takes
    // THEIR_KIT_SEAT_CHECKS, the arguments their kit notes give, each with its
    // flag.
    let o = fp_kits().run();
    code(&o, 0);
    let l = typed_line(&o, 0);
    assert!(
        l.ends_with("the holder of that seed must run `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds) at their kit before the first deposit"),
        "{l}"
    );
}

#[test]
fn jf8_pr64_11_seat_map_unverified_line_without_fingerprints_narrows_the_record() {
    // On a card without fingerprints the form is `THEIR_KIT_MK1_PLATES
    // "THEIR_DEVICE_RECORD" THEIR_KIT_SEAT_CHECKS`, the record printed only
    // where the holder's kit notes give no value (review r246 M-4).
    let flags = [
        "--no-fingerprints",
        "--accept-typed-letter",
        "@0",
        "--accept-typed-letter",
        "@1",
        "--accept-typed-letter",
        "@2",
    ];
    // Each seed in its own kit: every holder's notes give values (seat @2's
    // seed is a sealed heir's, whose line is the seat-line check).
    let o = nofp_kits().run();
    code(&o, 0);
    for i in 0..2 {
        let l = typed_line(&o, i);
        assert!(
            l.contains("--keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds) at their kit before the first deposit; on this card a wrong letter cannot be corrected at recovery"),
            "{l}"
        );
        assert!(!l.contains("THEIR_DEVICE_RECORD"), "{l}");
    }
    // One kit holds every seed: no value in its notes, so the record stays.
    let o = c13::Cr::new(c13::MULTI)
        .with(&flags)
        .roles(&["alice=creator:A,B,C"])
        .run();
    code(&o, 0);
    let l = typed_line(&o, 1);
    assert!(
        l.contains("--keys THEIR_KIT_MK1_PLATES \"THEIR_DEVICE_RECORD\" THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_SEED; a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds) at their kit before the first deposit"),
        "{l}"
    );
}

#[test]
fn jf8_pr64_11_the_sibling_move_step_2_takes_the_kit_values() {
    // Spec §7 `create`'s move, step (2) (spec PR 64 (11)): "and run `mr
    // verify MR1_CARD --network <net> --keys THEIR_KIT_PLATES
    // THEIR_KIT_SEAT_CHECKS` at each kit, THEIR_KIT_SEAT_CHECKS the
    // `--seat-check` arguments the kit's new notes give".
    let mut old = c13::Cr::new(MULTI);
    old.owners = (0..3).map(|j| SeedSpec::tag(j, "jf8-pr64-11")).collect();
    let o = old.run();
    code(&o, 0);
    let mut c = c13::Cr::new(MULTI);
    c.sibling = vec!["--sibling".into(), c13::card_strings(&o).join(" ")];
    let o = c.run();
    code(&o, 0);
    let digest = created_digest(&o);
    has(
        &o,
        &format!(
            "and at each kit run `mr verify MR1_CARD --network testnet --digest {digest}` and, at a kit that holds a seed, the `mr verify` line the closing checklist below gives its holder, or, at a kit that holds none (a helper's, or an executor's without letters), `mr verify MR1_CARD --network testnet --keys THEIR_KIT_PLATES THEIR_KIT_SEAT_CHECKS`, each with the new card's plates only (never those step (4) keeps for the old set) and THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments the kit's new notes give"
        ),
    );
}

// ---- (12) `--heir-holds-hot-path` kits and `--hot-on`'s parent confirmation --

/// The hot device's name, answered on stdin.
const DEV: &str = "Alice's phone\n";

/// Spec §5c r21 I3's tap tree with `--hot @1`: `pk(@1)` spends now; seed A
/// is the creator's, seed C the heir's.
fn r21(roles: &[&str]) -> c13::Cr {
    c13::Cr::new("tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})")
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
        ])
}

#[test]
fn jf8_pr64_12_a_kit_that_cannot_restore_the_wallet_names_the_heirs_kit() {
    // Spec §7 `create` kit notes (spec PR 64 (12)(a), journeys r8 J6 §4): when
    // an heir's role lists `hot`, the cheap hot wallet has an heir path
    // through that heir's kit, which holds the child: the note in every kit
    // that cannot restore it names that kit, with no "has no heir path" and
    // no "or list the hot child …" clause.
    let o = r21(&["alice=creator:A", "bob=heir:C,hot", "carol=helper"]).run_in(DEV);
    code(&o, 0);
    let carol = notes(&o, "carol");
    let want = "the cheap hot wallet A/24/1:86:0 is not restorable from this kit (heir bob's kit holds child 24/1's ms1 plate and restores it): keep in it only what you accept losing; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/1";
    assert!(carol.iter().any(|n| n == want), "{carol:#?}");
    assert!(
        !carol
            .iter()
            .any(|n| n.contains("has no heir path") || n.contains("or list the hot child")),
        "{carol:#?}"
    );
    // The heir's own kit holds the child and says nothing of the sort.
    assert!(
        !notes(&o, "bob")
            .iter()
            .any(|n| n.starts_with("the cheap hot wallet")),
        "{:#?}",
        notes(&o, "bob")
    );
}

#[test]
fn jf8_pr64_12_several_heirs_are_listed_as_one_and_list() {
    // "heirs <name> and <name′>" for several, the list as §1a's.
    let o = r21(&[
        "alice=creator:A",
        "bob=heir:C,hot",
        "dave=heir:C,hot",
        "carol=helper",
    ])
    .run_in(DEV);
    code(&o, 0);
    let carol = notes(&o, "carol");
    assert!(
        carol.iter().any(|n| n.starts_with(
            "the cheap hot wallet A/24/1:86:0 is not restorable from this kit (heirs bob and dave's kits hold child 24/1's ms1 plate and restore it): keep in it only what you accept losing;"
        )),
        "{carol:#?}"
    );
}

#[test]
fn jf8_pr64_12_a_role_that_lists_no_hot_keeps_the_no_heir_path_text() {
    // Without an heir whose role lists `hot` the wallet has no heir path, and
    // the text is the old one.
    let c = c13::Cr::new("tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),and_v(v:pk(@2),after(1260000))}})")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:C", "carol=helper"])
        .hot_seat(1)
        .seeds_of(&[0, 2])
        .with(&[
            "--hot",
            "@1",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ]);
    let o = c.run_in(DEV);
    code(&o, 0);
    let carol = notes(&o, "carol");
    assert!(
        carol.iter().any(|n| n.starts_with(
            "the cheap hot wallet A/24/1:86:0 has no heir path and is not restorable from this kit"
        )),
        "{carol:#?}"
    );
}

/// The owner-heir preset, Δ = 52,560 blocks, owners A (typed @0) and B.
fn oh() -> c13::Cr {
    c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
}

/// A cheap-wallet-only card: `--hot-child A:24` and no hot seat, seed A
/// filling seat @0.
fn oh_cheap() -> c13::Cr {
    let mut c = oh().with(&["--hot-child", "A:24", "--first-hot-child", "A"]);
    c.seat_map_off = true;
    c.seeds_of(&[0, 1])
}

/// The sharing form's run: a new owner-heir card with `--hot-child A:24` and
/// `--hot-on <id>`, no hot seat, the cheap-wallet card S given as `--sibling`.
fn sharing(s_card: &[String], id: &str, round: bool) -> c13::Cr {
    let mut c = oh().with(&["--hot-child", "A:24", "--hot-on", id]);
    c.seat_map_off = true;
    if round {
        for j in 0..2 {
            c.rounds.insert(j, 1);
        }
    }
    let mut c = c.seeds_of(&[0, 1]);
    c.sibling = vec!["--sibling".into(), s_card.join(" ")];
    c
}

#[test]
fn jf8_pr64_12_hot_on_asks_nothing_where_a_cold_seat_confirms_the_parent() {
    // Spec §5c *Parent confirmation for (i)* (spec PR 64 (12)(b), J6 §4): on
    // any card a seat of the parent's letter whose declared master
    // fingerprint is the given parent's confirms it, as a hot seat does:
    // `--hot-on` on a cheap-wallet-only card asked the own-card question
    // while seed A filled its seat @0 under that fingerprint. It asks
    // nothing now (no answer is on stdin).
    let s = oh_cheap();
    let o = s.run_in(DEV);
    code(&o, 0);
    let (s_card, id) = (c13::card_strings(&o), created_id(&o));
    let o = sharing(&s_card, &id, true).run_in("");
    code(&o, 0);
    lacks(&o, "your own card");
    has(
        &o,
        &format!(
            "set {id} has no hot seat: its child 24/0 is taken as this one by its entry, confirmed as seed A's by a seat of letter A on that card whose key or declared fingerprint is seed A's"
        ),
    );
    lacks(&o, "unconfirmed");
}

#[test]
fn jf8_pr64_12_hot_on_still_asks_where_nothing_confirms_the_parent() {
    // A card without fingerprints and without its `--sibling-keys`: a letter
    // match alone is 1 in 16 evidence, so the sharing form refuses without
    // the owner's yes.
    let s = oh_cheap().with(&["--no-fingerprints"]);
    let o = s.run_in(DEV);
    code(&o, 0);
    let (s_card, id) = (c13::card_strings(&o), created_id(&o));
    let o = sharing(&s_card, &id, true).run_in("no\n");
    code(&o, 2);
    has(&o, &format!("set {id} is not counted as your own card"));
}

// ---- (13) one refusal for an untied seat and an unconfirmed seed; the re-mint
// ---- note's `--accept-typed-letter` ------------------------------------------

#[test]
fn jf8_pr64_13_an_untied_seat_and_an_unconfirmed_seed_are_refused_in_one_run() {
    // Spec §5c (spec PR 64 (13), journeys r7 J1 N-4): `member` and `address`
    // refuse once, printing the untied lines first, then the unconfirmed
    // seeds' text, which names the kit notes' values (J1's `address` on its
    // `--no-fingerprints` card with no values).
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    for verb in ["member", "address"] {
        let o = bob_run(&fx, verb, &[]);
        code(&o, 2);
        let e = err(&o);
        let untied0 = e
            .find(
                "seat @0: filled by plate 1, but nothing on this card ties this key to this wallet",
            )
            .expect("untied @0");
        let untied2 = e
            .find(
                "seat @2: filled by plate 2, but nothing on this card ties this key to this wallet",
            )
            .expect("untied @2");
        let seeds = e
            .find("seat @1 is unconfirmed: nothing on this card checks its seed; give its plate or device records, or your kit notes' `--seat-check` values, or pass `--accept-unconfirmed-seeds`")
            .expect("unconfirmed");
        assert!(untied0 < untied2 && untied2 < seeds, "{e}");
        // One refusal: the seeds' text once, in the one message.
        assert_eq!(e.matches("is unconfirmed").count(), 1, "{e}");
    }
}

#[test]
fn jf8_pr64_13_the_values_hand_out_and_the_seed_consent_lifts_only_the_seeds_half() {
    // With the kit notes' values both halves clear; `--accept-unconfirmed-seeds`
    // lifts only the seeds' half and the untied seats are still refused.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let (v0, v2) = (fx.seat_check(0), fx.seat_check(2));
    let o = bob_run(&fx, "address", &["--seat-check", &v0, "--seat-check", &v2]);
    code(&o, 0);
    let o = bob_run(&fx, "address", &["--accept-unconfirmed-seeds"]);
    code(&o, 2);
    has(
        &o,
        "seat @0: filled by plate 1, but nothing on this card ties this key to this wallet",
    );
    lacks(&o, "is unconfirmed");
}

#[test]
fn jf8_pr64_13_an_unconfirmed_seed_alone_keeps_the_library_refusal() {
    // No untied seat: the seeds' refusal alone, as before.
    let fx = Fx::new(MULTI).untied().no_fingerprints();
    let s = format!("{},{},{}", fx.ms1(0), fx.ms1(1), fx.ms1(2));
    let o = member(&fx.strings(), &["--seeds", &s]);
    code(&o, 8);
    lacks(&o, "but nothing on this card ties");
    has(&o, "seats @0, @1, @2 are unconfirmed:");
}

#[test]
fn jf8_pr64_13_the_remint_note_names_accept_typed_letter_for_seats_a_seed_checked() {
    // Spec §7 kit notes (spec PR 64 (13), journeys r7 J1 N-5): on a
    // `--no-fingerprints` card the re-mint note adds `--accept-typed-letter
    // @<j>` for each seat whose letter the run confirmed by a given seed,
    // glossed; a re-mint from the note, which gives no seed, was refused. The
    // note is followed literally: its flags re-mint the card with the digest
    // the run recorded.
    let build = |extra: &[&str]| {
        let mut c = c13::Cr::new(MULTI).with(&["--no-fingerprints"]).with(extra);
        c.seat_map_off = true;
        c
    };
    let first = build(&[]).seeds_of(&[0, 1, 2]).run();
    code(&first, 0);
    let digest = created_digest(&first);
    let note = notes(&first, "alice")
        .into_iter()
        .find(|n| n.starts_with("to re-mint this card if it is lost"))
        .expect("the re-mint note");
    let mut flags: Vec<String> = Vec::new();
    for j in 0..3u32 {
        let gloss = format!(
            "`--accept-typed-letter @{j}` (this run checked seat @{j}'s letter against its seed; a re-mint without that seed takes it as typed, and the digest the re-mint must give checks it again)"
        );
        assert!(note.contains(&gloss), "{note}");
        flags.extend(["--accept-typed-letter".to_owned(), format!("@{j}")]);
    }
    // The re-mint, as the note says: no seeds, the seat map as the note
    // gives it, the flags the note names.
    let refs: Vec<&str> = flags.iter().map(String::as_str).collect();
    let mut again = build(&refs);
    again.seat_map_off = false;
    let o = again.run();
    code(&o, 0);
    assert_eq!(created_digest(&o), digest);
    // Without the note's flags the same re-mint is refused.
    let mut bare = build(&[]);
    bare.seat_map_off = false;
    let o = bare.run();
    code(&o, 8);
    has(&o, "letters typed, not checked against a seed");
}

#[test]
fn jf8_pr64_13_a_consent_the_run_named_is_not_listed_twice() {
    // A seat the run's own `--accept-typed-letter` names is listed once, with
    // no gloss, and the seats a seed checked that it did not name are glossed.
    let mut c = c13::Cr::new(MULTI).with(&["--no-fingerprints", "--accept-typed-letter", "@0"]);
    c.seat_map_off = true;
    let o = c.seeds_of(&[0, 1, 2]).run();
    code(&o, 0);
    let note = notes(&o, "alice")
        .into_iter()
        .find(|n| n.starts_with("to re-mint this card if it is lost"))
        .expect("the re-mint note");
    assert_eq!(
        note.matches("`--accept-typed-letter @0`").count(),
        1,
        "{note}"
    );
    assert!(
        !note.contains("`--accept-typed-letter @0` (this run"),
        "{note}"
    );
    assert!(
        note.contains("`--accept-typed-letter @1` (this run checked seat @1's letter"),
        "{note}"
    );
    assert!(
        note.contains("`--accept-typed-letter @2` (this run checked seat @2's letter"),
        "{note}"
    );
}

#[test]
fn jf8_pr64_13_a_card_with_fingerprints_names_no_such_consent() {
    // The clause is for a card without fingerprints: with them a seed's letter
    // is corrected at recovery and nothing is accepted.
    let mut c = c13::Cr::new(MULTI);
    c.seat_map_off = true;
    let o = c.seeds_of(&[0, 1, 2]).run();
    code(&o, 0);
    let note = notes(&o, "alice")
        .into_iter()
        .find(|n| n.starts_with("to re-mint this card if it is lost"))
        .expect("the re-mint note");
    assert!(!note.contains("--accept-typed-letter"), "{note}");
}

// ---- (14) the parentage form's pass line, refusal lead and record paths ----

/// Seed A's test passphrase.
pub const PW: &str = "jf8-pr64-pass";

/// Seed A without and with [`PW`].
pub(crate) fn seed_a(pw: bool) -> mr_codec::seeds::Seed {
    let spec = if pw {
        SeedSpec::with_passphrase(0, c13::TAG, PW)
    } else {
        SeedSpec::tag(0, c13::TAG)
    };
    spec.seed().expect("seed")
}

/// Child 24/`i` of `parent`.
pub(crate) fn child_of(parent: &mr_codec::seeds::Seed, i: u32) -> mr_codec::seeds::Seed {
    parent
        .bip85_child(mr_codec::header::ChildLength::Words24, i)
        .expect("child")
}

/// The owner-heir hot card's builder: hot seat @0 (child A/24), seat @1 the
/// heir's (letter B) at round 1.
fn oh_hot() -> c13::Cr {
    let mut c = c13::Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .hot_seat(0)
        .with(&["--hot", "@0", "--hot-child", "A:24"]);
    c.rounds.insert(1, 1);
    c
}

/// A cold owner-heir card whose seat @0's seed is A with [`PW`], and the hot
/// card minted from child A/24/i of A with `pw` (no passphrase when false),
/// with the sitting's arguments: (cold card strings, hot card strings, the
/// records, the index).
pub fn parentage_fixture(child_with_pw: bool) -> (Vec<String>, Vec<String>, Vec<String>, u32) {
    let mut cold = c13::Cr::preset("owner-heir").with(&["--delta-blocks", "52560"]);
    cold.owners[0] = SeedSpec::with_passphrase(0, c13::TAG, PW);
    let o = cold.run();
    code(&o, 0);
    let cold_card = c13::card_strings(&o);
    let parent = seed_a(child_with_pw);
    let i = (0..16)
        .find(|&i| ![0u8, 1].contains(&child_of(&parent, i).letter()))
        .expect("index");
    let child = child_of(&parent, i);
    let w1 = child
        .words_text()
        .split_whitespace()
        .next()
        .expect("word")
        .to_owned();
    let c = oh_hot().seeds_of(&[1]);
    let coin = c.network.coin_type();
    let records: Vec<String> = [86, 84, 49, 44]
        .map(|x| format!("m/{x}'/{coin}'/0'"))
        .into_iter()
        .chain([c.path(0)])
        .map(|p| c13::record_of(&child, &p, c.network))
        .collect();
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!("A/24/{i}={w1}"),
        "--hot-key".into(),
    ];
    a.extend(records.iter().cloned());
    a.extend([
        "--hot-parent-passphrase".into(),
        if child_with_pw { "yes" } else { "no" }.into(),
    ]);
    if child_with_pw {
        a.extend([
            "--hot-parent-fp".into(),
            parent.master_fingerprint().to_string(),
        ]);
    }
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.with(&refs).run_in(DEV);
    code(&o, 0);
    (cold_card, c13::card_strings(&o), records, i)
}

/// The sitting: `verify` of the hot card with seeds A and B (A given
/// `passphrase`, if any), the record, `yes` or `no` for the parent's
/// passphrase, and the cold card as `--sibling`.
pub fn sitting(
    cold: &[String],
    hot: &[String],
    records: &[String],
    i: u32,
    parent_passphrase: &str,
    passphrase: Option<&str>,
) -> Output {
    sitting_on(
        "testnet",
        cold,
        hot,
        records,
        i,
        parent_passphrase,
        passphrase,
    )
}

/// [`sitting`] on `--network <network>` (the hot card is the same strings on
/// any network; mr-batch-3 item (6) runs it on `main` too).
pub fn sitting_on(
    network: &str,
    cold: &[String],
    hot: &[String],
    records: &[String],
    i: u32,
    parent_passphrase: &str,
    passphrase: Option<&str>,
) -> Output {
    let c = oh_hot().seeds_of(&[1]);
    let seeds = seeds_arg(&[&SeedSpec::tag(0, c13::TAG), &c.owners[1]]);
    let mut v = args("verify", hot, &["--network", network, "--seeds", &seeds]);
    v.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}"),
        "--hot-key".to_owned(),
    ]);
    v.extend(records.iter().cloned());
    v.extend(
        [
            "--hot-parent-passphrase",
            parent_passphrase,
            "--first-hot-child",
            "A",
        ]
        .map(str::to_owned),
    );
    v.extend(["--sibling".to_owned(), cold.join(" ")]);
    // `verify` takes no `--passphrase` (errata E91): seed A's passphrase is
    // given at the prompt, which asks it twice.
    let p = passphrase.unwrap_or("");
    let stdin = if passphrase.is_some() {
        format!("{p}\n{p}\n")
    } else {
        format!("{p}\n")
    };
    c13::run_with_stdin(&v, &stdin)
}

#[test]
fn jf8_pr64_14_the_pass_line_says_do_not_add_it_while_the_warning_stands() {
    // Spec §7 `verify`, the parentage pass (spec PR 64 (14), journeys r7 J6
    // N1, r8 R8-14, review r245 N-2): seed A is given with no passphrase, the
    // given cold card's seat of letter A carries another fingerprint (so
    // this run warns that the fingerprint is not the one to keep), and the
    // line read "add this line to the creator's kit notes" beside the
    // warning. It names the parent as given with no passphrase and says not
    // to add it.
    let (cold, hot, records, i) = parentage_fixture(false);
    let o = sitting(&cold, &hot, &records, i, "no", None);
    code(&o, 0);
    has(
        &o,
        "its passphrase is missing, and the fingerprint this run prints for seed A is not the one to keep",
    );
    let fp = seed_a(false).master_fingerprint();
    has(
        &o,
        &format!(
            "seed A (no passphrase) has master fingerprint {fp}: do not add it to the creator's kit notes until the warning above is resolved"
        ),
    );
    lacks(&o, "add this line to the creator's kit notes");
    lacks(&o, "with its passphrase, has master fingerprint");
    has(
        &o,
        &format!("verify: passed for hot child 24/{i}'s parentage"),
    );
}

#[test]
fn jf8_pr64_14_a_parent_given_with_a_passphrase_keeps_its_line() {
    // Seed A given with its passphrase (the child was made from it) and no
    // card disagreeing: "seed A, with its passphrase, has master fingerprint
    // <fp>: add this line to the creator's kit notes", as before.
    let (cold, hot, records, i) = parentage_fixture(true);
    let o = sitting(&cold, &hot, &records, i, "yes", Some(PW));
    code(&o, 0);
    let fp = seed_a(true).master_fingerprint();
    has(
        &o,
        &format!(
            "seed A, with its passphrase, has master fingerprint {fp}: add this line to the creator's kit notes"
        ),
    );
    lacks(&o, "(no passphrase)");
}

#[test]
fn jf8_pr64_14_a_wrong_passphrase_that_a_given_card_disproves_leads_the_refusal() {
    // Spec §7 `verify`, the parentage refusal (spec PR 64 (14), journeys r7 J6
    // N2, r8 R8-15(b)): the child was made from seed A with its passphrase;
    // the sitting types another one, and a given card's seat of letter A
    // carries the right master fingerprint. The refusal leads with the cause
    // the given card already shows.
    let (cold, hot, records, i) = parentage_fixture(true);
    let o = sitting(&cold, &hot, &records, i, "yes", Some("not-the-passphrase"));
    code(&o, 1);
    let typed = SeedSpec::with_passphrase(0, c13::TAG, "not-the-passphrase")
        .seed()
        .expect("seed")
        .master_fingerprint();
    let right = seed_a(true).master_fingerprint();
    let t = text(&o);
    let want = format!("seed A as given here has master fingerprint {typed}, but set ");
    assert!(t.contains(&want), "{t}");
    assert!(
        t.contains(&format!(
            "'s seat @0 has letter A with fingerprint {right}: if that is seed A, the passphrase typed here is wrong; type it again; hot child 24/{i} of seed A does not match this card and its record: its "
        )),
        "{t}"
    );
    // A parent given with no passphrase gets the run's warning, not the lead.
    let o = sitting(&cold, &hot, &records, i, "no", None);
    let t = text(&o);
    assert!(!t.contains("the passphrase typed here is wrong"), "{t}");
}

#[test]
fn pp_rv_parentage_given_wrong_refusal() {
    // Spec section 18 item 11 (e): the run of
    // `jf8_pr64_14_a_wrong_passphrase_that_a_given_card_disproves_leads_the_refusal`
    // with no passphrase typed and `--passphrase-file A=<file>` added: the
    // lead reads "given here" and ends "run this check again with seed A's
    // right passphrase".
    let (cold, hot, records, i) = parentage_fixture(true);
    let f = scratch(
        "pp_rv_parentage_given_wrong_refusal",
        "not-the-passphrase\n",
    );
    let c = oh_hot().seeds_of(&[1]);
    let seeds = seeds_arg(&[&SeedSpec::tag(0, c13::TAG), &c.owners[1]]);
    let mut v = args("verify", &hot, &["--network", "testnet", "--seeds", &seeds]);
    v.extend([
        "--hot-record".to_owned(),
        format!("A/24/{i}"),
        "--hot-key".to_owned(),
    ]);
    v.extend(records.iter().cloned());
    v.extend(
        [
            "--hot-parent-passphrase",
            "yes",
            "--first-hot-child",
            "A",
            "--passphrase-file",
        ]
        .map(str::to_owned),
    );
    v.push(format!("A={f}"));
    v.extend(["--sibling".to_owned(), cold.join(" ")]);
    let o = c13::run_with_stdin(&v, "");
    code(&o, 1);
    let right = seed_a(true).master_fingerprint();
    let t = text(&o);
    assert!(
        t.contains(&format!(
            "'s seat @0 has letter A with fingerprint {right}: if that is seed A, the passphrase given here is wrong; run this check again with seed A's right passphrase; hot child 24/{i} of seed A does not match this card and its record: its "
        )),
        "{t}"
    );
    assert!(!t.contains("typed here is wrong"), "{t}");
    assert!(!t.contains("type it again"), "{t}");
}

#[test]
fn jf8_pr64_14_a_record_at_the_other_coin_types_path_is_named_so() {
    // Spec §5c (d) (spec PR 64 (14), journeys r7 J6 N3): a `--hot-key` record
    // at the other coin type's path (mainnet's, on a testnet run) is named so,
    // with the rerun, as §7 `--network` names a plate's.
    let child = child_of(&seed_a(false), 1);
    let mut a: Vec<String> = vec![
        "--first-hot-child".into(),
        "A".into(),
        "--hot-record".into(),
        format!(
            "A/24/1={}",
            child.words_text().split_whitespace().next().expect("word")
        ),
        "--hot-key".into(),
    ];
    let c = oh_hot().seeds_of(&[1]);
    for p in ["m/86'/0'/0'", "m/84'/1'/0'", "m/49'/1'/0'", "m/44'/1'/0'"] {
        a.push(c13::record_of(&child, p, c.network));
    }
    a.push(c13::record_of(&child, &c.path(0), c.network));
    a.extend(["--hot-parent-passphrase".into(), "no".into()]);
    let refs: Vec<&str> = a.iter().map(String::as_str).collect();
    let o = c.with(&refs).run_in(DEV);
    code(&o, 2);
    // mr-batch-2 item 8, B2-MD1: in `create` the line names the records' own
    // fix and each branch's tip (`p13s_hot_key_coin_text`'s line).
    has(
        &o,
        "mr: `--hot-key` record 1 is at m/86'/0'/0', a path the record does not use: give the hot child's records at m/86'/1'/0', m/84'/1'/0', m/49'/1'/0', m/44'/1'/0', m/270028'/1'/0' only: m/86'/0'/0' is this record's path on mainnet: export the hot child's records again at the paths this line names for them; if this card is for mainnet instead, export every key and every `--hot-key` record again on mainnet and rerun with `--network main` and a mainnet tip in `--height` and `--time`",
    );
}
