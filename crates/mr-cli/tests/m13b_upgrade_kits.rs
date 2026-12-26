//! M13b stage 3: `mr upgrade`'s letters, seeds and kits (spec §1a, §5c,
//! §7 `upgrade`): two funded seeds that share a letter (seated by
//! fingerprint, refused without the Fingerprints TLV), the extra plates
//! (none for a seat the md1 keys), the `0x00` language check against the
//! md1's keys, the seed and letter flags, the capacity refusal's lever
//! and `create` parity.
//!
//! Every seed is a public test seed (see `m13b_common`); no test prints or
//! snapshots its words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use m11_common::*;
use m13a_common::{card_strings, lines, ok};
use m13b_common::*;
use mr_codec::Network;
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::seeds::SeedLanguage;

/// The owner-heir md1 at a BIP 48 account per seat, with fingerprints.
fn oh() -> Up {
    Up::new(OH)
}

/// Spec §5c vector: a funded BIP 48 2-of-3 at one origin path whose seeds
/// C1 and C2 share letter C (testnet's `m/48'/1'/0'/2'`: `upgrade`
/// refuses mainnet while `Pr` is provisional, plan D7), with `--role
/// alice=creator:A,C#<C1> --role bob=cosigner:C#<C2>`.
fn shared() -> Up {
    let mut u = Up::new(MULTI);
    u.owners = vec![
        SeedSpec::tag(0, m13b_common::TAG),
        SeedSpec::tag(2, "m13b-c1"),
        SeedSpec::tag(2, "m13b-c2"),
    ];
    u.paths = Paths::Shared;
    let fp = |i: u8| u.seed(i).master_fingerprint();
    u.roles = Some(vec![
        format!("alice=creator:A,C#{}", fp(1)),
        format!("bob=cosigner:C#{}", fp(2)),
    ]);
    // No seed is given: the three letters are typed (errata E139).
    u.accept_letters()
}

/// The lines of kit `name`'s block, up to its notes.
fn kit(o: &std::process::Output, name: &str) -> Vec<String> {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l.starts_with(&format!("kit {name} (")))
        .unwrap_or_else(|| panic!("no kit {name}:\n{}", out(o)));
    ls[at..]
        .iter()
        .take_while(|l| *l != "  notes:")
        .cloned()
        .collect()
}

/// `mr <verb> <card> --network testnet` with `rest`.
fn on_card(verb: &str, card: &[String], rest: &[String]) -> std::process::Output {
    let mut a = vec![verb.to_owned()];
    a.extend(card.iter().cloned());
    a.extend(testnet());
    a.extend(rest.iter().cloned());
    mr(&a)
}

#[test]
fn m13b_upgrade_shared_letter_nofp_refused() {
    let mut u = shared();
    u.md1_fps = false;
    let o = u
        .clone()
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
            "--accept-typed-letter",
            "@2",
        ])
        .run();
    code(&o, 2);
    has(
        &o,
        "seats @1, @2 have different seeds of letter C: `upgrade` with `--no-fingerprints` cannot seat two seeds that share a letter; keep the Fingerprints TLV",
    );
    lacks(&o, "card:");
    // With the TLV (added, as the md1 lacked it): issued.
    ok(&u.run());
}

#[test]
fn m13b_upgrade_print_shared_letter() {
    let o = shared().run();
    ok(&o);
    has(
        &o,
        "seats @1, @2 share letter C and are told apart only by this card's fingerprints: an heir must give every seed of letter C",
    );
    lacks(&oh().run(), "share letter");
}

#[test]
fn m13b_upgrade_print_seated_by_fp() {
    let o = shared().run();
    ok(&o);
    has(
        &o,
        "on this card, seats @1, @2 are seated by fingerprint: it must carry its Fingerprints TLV",
    );
    let o = oh().run();
    ok(&o);
    lacks(&o, "are seated by fingerprint");
}

#[test]
fn m13b_upgrade_vec_shared_letter_bip48() {
    // The card decodes; Alice's kit holds ms1 A and C1 and the mk1 plate of
    // C2's seat; Bob's holds ms1 C2 and the mk1 plates of A's and C1's
    // seats; each kit's `verify` passes, and `export` from either kit seats
    // both C seats by fingerprint.
    let u = shared();
    let o = u.run();
    ok(&o);
    // No seed is given: without the three consents exit 8 (errata E139).
    let mut bare = u.clone();
    bare.extra.clear();
    bare.consent = false;
    code(&bare.run(), 8);
    let card = card_strings(&o);
    let c = minted_card(&o, Network::Testnet);
    assert_eq!(c.seat_letters, vec![0, 2, 2]);
    assert!(kit(&o, "alice").contains(&"  mk1 plates: seat @2".to_owned()));
    assert!(kit(&o, "bob").contains(&"  mk1 plates: seats @0, @1".to_owned()));
    let kits = [
        (vec![0u8, 1], vec![2u8]), // alice
        (vec![2], vec![0, 1]),     // bob
    ];
    for (seeds, plates) in kits {
        let specs: Vec<&SeedSpec> = seeds.iter().map(|i| &u.owners[usize::from(*i)]).collect();
        let mut rest = vec!["--seeds".to_owned(), seeds_arg(&specs), "--keys".to_owned()];
        rest.extend(plates.iter().map(|i| u.plate(*i, true)));
        let v = on_card("verify", &card, &rest);
        ok(&v);
        let mut rest = rest.clone();
        rest.extend(tip_args());
        let e = on_card("export", &card, &rest);
        ok(&e);
    }
}

#[test]
fn m13b_upgrade_mints_extra_plates() {
    // One extra plate per seat, as `create` mints them.
    let u = oh();
    let o = u.run();
    ok(&o);
    has(&o, "0 kit mk1 plates + 2 extra plates");
    let tie = mr_codec::ties::tie_hex(
        &md_codec::compute_wallet_tie(&u.clone().fully_keyed().descriptor()).unwrap(),
    );
    for i in 0..2u8 {
        has(
            &o,
            &format!(
                "extra plate for seat @{i}: `mk encode --xpub {} --origin-fingerprint {} --origin-path \"m/{}\" --tie {tie}`",
                u.xpub(i),
                u.seed(i).master_fingerprint(),
                u.path(i)
            ),
        );
    }
}

#[test]
fn m13b_upgrade_vec_partial_keyed_extras() {
    // Spec §5c vector (r32 I-1): a 2-of-3 md1 keyed for @0 only, with
    // `--role alice=creator:A,B,C`: extra plates for @1 and @2, none for
    // @0, and never "this card carries every xpub".
    let mut u = Up::new(MULTI);
    u.keyed = vec![0];
    let o = u.run();
    ok(&o);
    has(&o, "0 kit mk1 plates + 2 extra plates");
    has(&o, "extra plate for seat @1: ");
    has(&o, "extra plate for seat @2: ");
    lacks(&o, "extra plate for seat @0: ");
    lacks(&o, "this card carries every xpub");
    // With ms1 A lost, `verify --seeds B,C` fills @0 from the Pubkeys TLV
    // and passes (the card's fingerprints confirm B and C).
    let card = card_strings(&o);
    let bc = seeds_arg(&[&u.owners[1], &u.owners[2]]);
    ok(&on_card("verify", &card, &["--seeds".into(), bc.clone()]));
    // A seed of letter A that is not A: an extra seed, and seat 0 has no
    // given seed with its fingerprint.
    let other = SeedSpec::tag(0, "m13b-other");
    let a2 = seeds_arg(&[&other, &u.owners[1], &u.owners[2]]);
    let v = on_card("verify", &card, &["--seeds".into(), a2]);
    code(&v, 1);
    has(&v, "seat @0, letter A: no given seed has its fingerprint");
}

#[test]
fn m13b_upgrade_seed_0x00_non_english_refused() {
    // Seat 0's seed is Spanish; its `0x00` plate read in English matches no
    // key the md1 gives for the seat (its fingerprint, or its xpub on a
    // keyed md1) while the Spanish reading does.
    for keyed in [false, true] {
        let mut u = oh();
        u.seed_over
            .insert(0, Recipe::of(0, SeedLanguage::Spanish, ""));
        if keyed {
            u = u.fully_keyed();
        }
        let plate = ms1_of(&u.owners[0]);
        let p2 = ms1_of(&u.owners[1]);
        let o = u.clone().with(&["--seeds", &plate, "--seeds", &p2]).run();
        code(&o, 2);
        has(
            &o,
            "seed 1: re-back up seed 1 as a `0x02` plate with ms-cli from ms-codec 0.3.0 on, so the plate names its language; or keep this plate with `--seed-language 1=spanish`",
        );
        assert!(!all(&o).contains(&plate), "the plate is never echoed");
        let o = u
            .with(&[
                "--seeds",
                &plate,
                "--seeds",
                &p2,
                "--seed-language",
                "1=spanish",
                "--accept-seed-language",
                "1",
            ])
            .run();
        ok(&o);
    }
}

#[test]
fn m13b_upgrade_flag_seat_map() {
    ok(&oh().run());
    // One letter per seat.
    let o = oh().with(&["--seat-map", "A"]).run();
    code(&o, 64);
    let mut u = oh();
    u.seat_map_off = true;
    let o = u.clone().with(&["--seat-map", "A"]).run();
    code(&o, 2);
    has(
        &o,
        "`--seat-map A`: 1 letters for 2 seats; give one letter per stored seat",
    );
    // A map that swaps the letters disagrees with the seeds given.
    let o = u
        .with(&[
            "--seat-map",
            "B,A",
            "--seeds",
            &seeds_arg(&[&oh().owners[0], &oh().owners[1]]),
        ])
        .run();
    code(&o, 2);
}

#[test]
fn m13b_upgrade_flag_word1() {
    // `--word1 @i=<word>` gives one seat's letter from its seed's word 1
    // (`@i`, the md1's numbering).
    let mut u = oh();
    u.seat_map_off = true;
    let first = |i: usize| {
        u.owners[i]
            .words()
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .to_owned()
    };
    let (w0, w1) = (first(0), first(1));
    let o = u
        .clone()
        .with(&[
            "--word1",
            &format!("@0={w0}"),
            "--word1",
            &format!("@1={w1}"),
        ])
        .accept_letters()
        .run();
    ok(&o);
    assert_eq!(minted_card(&o, Network::Testnet).seat_letters, vec![0, 1]);
    assert!(!out(&o).contains(&format!("={w0}")), "word 1 is not echoed");
    // A seat the md1 does not have.
    let o = u
        .with(&[
            "--word1",
            &format!("@0={w0}"),
            "--word1",
            &format!("@7={w1}"),
        ])
        .run();
    code(&o, 2);
    has(&o, "`--word1 @7`: the template has no placeholder `@7`");
}

#[test]
fn m13b_upgrade_flag_accept_typed_letter() {
    let mut u = oh();
    u.md1_fps = false;
    let o = u.clone().with(&["--no-fingerprints"]).run();
    code(&o, 8);
    has(
        &o,
        "seats @0 (letter A) and @1 (letter B): letters typed, not checked against a seed: on this card a wrong letter cannot be corrected at recovery; give their seeds, or pass `--accept-typed-letter @0 --accept-typed-letter @1`",
    );
    let o = u
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
        .run();
    ok(&o);
}

#[test]
fn m13b_upgrade_flag_role() {
    let mut u = oh();
    u.roles = Some(Vec::new());
    let o = u.run();
    code(&o, 64);
    has(
        &o,
        "upgrade needs a --role per participant: NAME=creator|heir|cosigner|executor:SEEDS, NAME=creator, NAME=executor or NAME=helper",
    );
    let o = oh().roles(&["alice=creator:A,B", "bob=heir:B"]).run();
    ok(&o);
    has(&o, "kit bob (heir):");
    // A bare shared letter is refused: it must be `C#<fingerprint>`.
    let o = shared().roles(&["alice=creator:A,C"]).run();
    code(&o, 2);
}

#[test]
fn m13b_upgrade_flag_seeds() {
    let u = oh();
    let s = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let o = u.clone().with(&["--seeds", &s]).run();
    ok(&o);
    lacks(&o, "seat map unverified");
    assert!(!out(&o).contains(&s), "seeds are never echoed");
    let o = u.run();
    ok(&o);
    has(&o, "seat map unverified");
}

#[test]
fn m13b_upgrade_flag_passphrase() {
    let pw = "correct-horse-m13b";
    let mut u = oh();
    u.seed_over
        .insert(0, Recipe::of(0, SeedLanguage::English, pw));
    let p = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let o = u
        .clone()
        .with(&["--seeds", &p, "--passphrase", "1=-"])
        .run_in(&format!("{pw}\n{pw}\n"));
    ok(&o);
    lacks(&o, "seat 0: letter A typed");
    assert!(!all(&o).contains(pw), "the passphrase is never printed");
    let o = u.with(&["--passphrase", "1=-"]).run();
    code(&o, 64);
    has(&o, "`--passphrase`: no --seeds given");
    assert!(!all(&o).contains(pw));
}

#[test]
fn m13b_upgrade_flag_accept_12_word() {
    let mut u = oh();
    let r = Recipe {
        bytes: 16,
        ..Recipe::of(0, SeedLanguage::English, "")
    };
    let words = r.seed().words_text().to_string();
    u.seed_over.insert(0, r);
    let p2 = ms1_of(&u.owners[1]);
    let o = u.clone().with(&["--seeds", &words, "--seeds", &p2]).run();
    code(&o, 8);
    has(
        &o,
        "seed 1 has 12 words: a chosen word 1 leaves 117 random bits: make a 24-word seed instead, or pass `--accept-12-word 1` only if its word 1 came at random",
    );
    let o = u
        .with(&["--seeds", &words, "--seeds", &p2, "--accept-12-word", "1"])
        .run();
    ok(&o);
    assert!(!out(&o).contains(&words));
}

/// Seat 0 Spanish, its `0x00` plate and seat 1's plate.
fn spanish() -> (Up, String, String) {
    let mut u = oh();
    u.seed_over
        .insert(0, Recipe::of(0, SeedLanguage::Spanish, ""));
    let plate = ms1_of(&u.owners[0]);
    let p2 = ms1_of(&u.owners[1]);
    (u, plate, p2)
}

#[test]
fn m13b_upgrade_flag_seed_language() {
    let (u, plate, p2) = spanish();
    let o = u
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &p2,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
    lacks(&o, "seat 0: letter A typed");
}

#[test]
fn m13b_upgrade_flag_accept_seed_language() {
    let (u, plate, p2) = spanish();
    let o = u
        .clone()
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &p2,
            "--seed-language",
            "1=spanish",
        ])
        .run();
    code(&o, 8);
    has(&o, "--accept-seed-language 1");
    let o = u
        .with(&[
            "--seeds",
            &plate,
            "--seeds",
            &p2,
            "--seed-language",
            "1=spanish",
            "--accept-seed-language",
            "1",
        ])
        .run();
    ok(&o);
}

#[test]
fn m13b_upgrade_flag_no_fingerprints() {
    // An md1 without fingerprints: the card leaves the TLV out.
    let mut u = oh();
    u.md1_fps = false;
    let o = u
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
        .run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    assert!(c.descriptor().tlv.fingerprints.is_none());
    // An md1 with fingerprints keeps them: refused.
    let o = oh().with(&["--no-fingerprints"]).run();
    code(&o, 2);
    has(
        &o,
        "`--no-fingerprints`: the md1 card carries a Fingerprints TLV, and without it member (0, 0) would have another policy id than the md1's wallet; `upgrade` keeps the md1's fingerprints (§7)",
    );
    assert_eq!(out(&o), "", "refused before the first line");
}

#[test]
fn m13b_upgrade_flag_same_seed() {
    // Two seats of one multi filled by one seed (at two accounts).
    let mut u = Up::new(MULTI);
    u.owners[1] = u.owners[0].clone();
    let o = u.clone().run();
    code(&o, 8);
    has(
        &o,
        "seats @0 and @1 hold one seed (equal master fingerprints) inside one multi fragment: one seed then supplies several of the signatures the path requires, so the quorum is weaker than it looks; pass `--same-seed` to accept",
    );
    ok(&u.with(&["--same-seed"]).run());
}

/// A tr() template of 16 seats with `locks` `older()`s per leaf.
fn big(locks: usize) -> String {
    let mut leaves = Vec::new();
    for k in 0..16 {
        let mut inner = format!("pk(@{k})");
        for m in 0..locks {
            inner = format!("and_v(v:older({}),{inner})", 60000 + k * 100 + m);
        }
        leaves.push(inner);
    }
    fn tree(v: &[String]) -> String {
        if v.len() == 1 {
            return v[0].clone();
        }
        let mid = v.len() / 2;
        format!("{{{},{}}}", tree(&v[..mid]), tree(&v[mid..]))
    }
    format!("tr(UNSPENDABLE(liana),{})", tree(&leaves))
}

/// 31 set-wait rows over 16 units.
fn big_rows() -> String {
    let rows: Vec<String> = (1..=31)
        .map(|s| vec![format!("set-wait:{}", 1000 + s); 16].join(" "))
        .collect();
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    scratch(
        &format!("m13b-big-{}-{k}.rows", std::process::id()),
        &rows.join("\n"),
    )
}

#[test]
fn m13b_upgrade_capacity_refusal_lever() {
    // The lever is the slot table, and `--no-fingerprints` only when
    // `upgrade` adds the Fingerprints TLV the md1 lacked.
    let f = big_rows();
    let up = |fps: bool| {
        let mut u = Up::new(&big(18)).table(&["--slots", &f]);
        u.md1_fps = fps;
        // The refusal comes before the witness is checked: any funded
        // address of the network stands in.
        u.witness = W::Raw(vec![
            "--funded-address".into(),
            oh().address(0, false),
            "--index".into(),
            "0".into(),
        ]);
        u
    };
    let o = up(false).run();
    code(&o, 2);
    has(
        &o,
        "over the chunked capacity of 64 × 45 = 2,880 bytes: shrink the slot table (fewer rows or the `classic` preset), or leave out the Fingerprints TLV (4 bytes a seat) with `--no-fingerprints`",
    );
    lacks(&o, "card:");
    let o = up(true).run();
    code(&o, 2);
    has(
        &o,
        "over the chunked capacity of 64 × 45 = 2,880 bytes: shrink the slot table (fewer rows or the `classic` preset)",
    );
    lacks(&o, "--no-fingerprints`");
}

/// `--no-fingerprints` with a typed-letter consent for each of the 16 seats.
fn nofp_16() -> Vec<String> {
    let mut v = vec!["--no-fingerprints".to_owned()];
    for i in 0..16 {
        v.extend(["--accept-typed-letter".to_owned(), format!("@{i}")]);
    }
    v
}

/// The capacity refusal of an over-capacity `upgrade` that adds the
/// Fingerprints TLV, whose 16 seats share one origin path: with the flag
/// §4's rule seats them by canonical order and refuses, so the refusal names
/// the slot table only (architect xr-create-shapes-capacity-lever Q2).
#[test]
fn m13b_upgrade_capacity_lever_withheld_where_rule_refusal_follows() {
    let f = big_rows();
    let mut u = Up::new(&big(16)).table(&["--slots", &f]);
    u.paths = Paths::Shared;
    u.md1_fps = false;
    let c = nofp_16();
    let c: Vec<&str> = c.iter().map(String::as_str).collect();
    let o = u.clone().with(&c).run();
    code(&o, 2);
    has(
        &o,
        "the heir's seating rule seats record 10 at @0, not record 1",
    );
    // Sixteen letters typed at one path (errata E139).
    let o = u.accept_letters().run();
    code(&o, 2);
    has(
        &o,
        "over the chunked capacity of 64 × 45 = 2,880 bytes: shrink the slot table (fewer rows or the `classic` preset)",
    );
    lacks(&o, "--no-fingerprints`");
}

/// The same refusal where seats @1 and @2 are two seeds of letter B: with
/// the flag `upgrade` refuses two seeds sharing a letter, so the refusal
/// names the slot table only (r47 I-1).
#[test]
fn m13b_upgrade_capacity_lever_withheld_where_shared_letter_refusal_follows() {
    let f = big_rows();
    let mut u = Up::new(&big(18)).table(&["--slots", &f]);
    u.md1_fps = false;
    u.owners[2] = SeedSpec::tag(1, "zzx0");
    let c = nofp_16();
    let c: Vec<&str> = c.iter().map(String::as_str).collect();
    let o = u.clone().with(&c).run();
    code(&o, 2);
    has(
        &o,
        "seats @1, @2 have different seeds of letter B: `upgrade` with `--no-fingerprints` cannot seat two seeds that share a letter",
    );
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "over the chunked capacity of 64 × 45 = 2,880 bytes: shrink the slot table (fewer rows or the `classic` preset)",
    );
    lacks(&o, "--no-fingerprints`");
}

#[test]
fn m13b_upgrade_create_parity() {
    // An md1 whose paths are the path convention written out, with
    // fingerprints: `upgrade` issues the card `create` issues for the same
    // template, keys, table, tip and roles, but for the room (spec §3
    // *Shapes*, fold I: "`create` reserves 16 by default, *default*;
    // `upgrade` 0"): the same header but its room, the same payload.
    let mut u = oh();
    u.paths = Paths::Convention(Default::default());
    let o = u.run();
    ok(&o);
    let mut a = vec![
        "create".to_owned(),
        OH.to_owned(),
        "--network".into(),
        "testnet".into(),
    ];
    a.extend(tip_args());
    a.extend([
        "--keys".to_owned(),
        format!("@0={}", u.record(0)),
        format!("@1={}", u.record(1)),
    ]);
    a.extend(u.axis.iter().cloned());
    a.extend(u.table.iter().cloned());
    a.extend(u.sibling.iter().cloned());
    a.extend(["--seat-map".to_owned(), u.seat_map()]);
    a.extend([
        "--role".to_owned(),
        format!("alice=creator:{}", u.letters()),
    ]);
    let c = mr(&a);
    ok(&c);
    let (up, cr) = (
        minted_card(&o, Network::Testnet),
        minted_card(&c, Network::Testnet),
    );
    assert_eq!((up.header.room, cr.header.room), (0, 16));
    let mut roomless = cr.header.clone();
    roomless.room = 0;
    assert_eq!(up.header, roomless);
    assert_eq!(up.payload, cr.payload);
    // The 16-entry bundle refusal, as in `create`.
    let mut args: Vec<String> = Vec::new();
    for n in 0..17 {
        args.push("--bundle-account".into());
        args.push(format!("A:84:{n}"));
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = oh().with(&refs).run();
    code(&o, 2);
    has(&o, "the bundle list holds at most 16 entries: 17 given");
    // `create` refuses two seeds that share a letter; `upgrade` admits them.
    ok(&shared().run());
}

#[test]
fn fix_pp_upgrade_argv_refused_prompt_passes() {
    let pw = "correct-horse-m13b";
    let mut u = oh();
    u.seed_over
        .insert(0, Recipe::of(0, SeedLanguage::English, pw));
    let p = seeds_arg(&[&u.owners[0], &u.owners[1]]);
    let o = u
        .clone()
        .with(&["--seeds", &p, "--passphrase", &format!("1={pw}")])
        .run();
    code(&o, 8);
    has(
        &o,
        "`--passphrase` value 1: type the passphrase at its prompt, never on the command line",
    );
    assert!(!all(&o).contains(pw));
    let o = u
        .clone()
        .with(&["--seeds", &p, "--passphrase", "1=-"])
        .run_in(&format!("{pw}\n{pw}\n"));
    ok(&o);
    lacks(&o, "seat 0: letter A typed");
    assert!(!all(&o).contains(pw));
}
