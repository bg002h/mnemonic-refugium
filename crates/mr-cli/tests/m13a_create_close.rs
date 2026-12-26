//! M13a stage 7: `mr create`'s closing prints (spec §6 "Unengraved sets",
//! §7 `create`): the closing list (set id, card digest, role table, md1
//! card and wallet tie) and the closing checklist (the `verify` steps, the extra
//! plates' read-back per seed, the non-English seeds' consent and rehearsal
//! lines, the signer check, the Jade registration cap, the Coldcard line,
//! migrate on spend).
//!
//! Every seed is a public test seed (see `m13a_common`).

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::seeds::SeedLanguage;

/// The owner-heir card, Δ = 52,560 blocks, the creator holding A and the
/// heir B: no extra plates.
fn oh() -> Cr {
    Cr::new(OH)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
}

/// The closing checklist's items (the lines after "closing checklist:").
fn checklist(o: &std::process::Output) -> Vec<String> {
    let ls = lines(o);
    let at = ls
        .iter()
        .position(|l| l == "closing checklist:")
        .unwrap_or_else(|| panic!("no closing checklist in:\n{}", all(o)));
    ls[at + 1..]
        .iter()
        .take_while(|l| l.starts_with("  - "))
        .map(|l| l.trim_start_matches("  - ").to_owned())
        .collect()
}

/// The set id a run printed.
fn set_id(o: &std::process::Output) -> String {
    line_starting(o, "set id: ")
        .trim_start_matches("set id: ")
        .to_owned()
}

#[test]
fn m13a_create_print_closing_checklist() {
    let o = oh().run();
    ok(&o);
    let id = set_id(&o);
    let c = checklist(&o);
    let want = [
        format!(
            "this set is unrecoverable until this card is engraved and `mr verify MR1_CARD --network testnet --set-id {id} --seeds - --keys \"KEY_1\" \"KEY_2\"` (at its seeds prompt, SEEDS_YOU_HOLD) passes, MR1_CARD being this card's strings, SEEDS_YOU_HOLD every seed your role lists, one seed per line (a seed with a passphrase adds `--passphrase-stdin N`, N its position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds), and KEY_1, KEY_2 and so on the record or plate of each seat, one quoted value each"
        ),
        // Spec PR 31 (L9581-L9591): the co-signers' and open heirs' line,
        // then, the heir's card being sealed by default (§5c L6790), the
        // seat-key line with the sealing clause.
        "each co-signer, and each heir whose card is open, runs `mr verify MR1_CARD --network testnet --seeds - --keys THEIR_KIT_MK1_PLATES THEIR_KIT_SEAT_CHECKS` (at its seeds prompt, THEIR_OWN_SEED) at their kit, THEIR_KIT_SEAT_CHECKS the `--seat-check` arguments their kit notes give, each with its flag".to_owned(),
        "each heir whose card is sealed or with an executor runs `mr verify --network testnet --seeds - --seat-lines \"THEIR_KIT_SEAT_LINES\"` (at its seeds prompt, THEIR_OWN_SEED) at their kit, without opening the bag; seal each heir's bag only after your own run above passes with that bag's mk1 plates in `--keys`".to_owned(),
        "`verify --keys` is part of minting for every card: it checks the plates against the card".to_owned(),
        // Spec PR 50 (§7 `create`, review r200 M-5, r201 M-5): §6's
        // signer-screen line, last, in `create`'s wording (once per shape
        // since fold I FI-8); the library's "the last step before the first
        // deposit: …" copy goes.
        signer_check(&o),
    ];
    for w in &want {
        assert!(c.contains(w), "{w:?} not in {c:#?}");
    }
    assert!(c[0].contains(&id));
    assert_eq!(c.last(), Some(&signer_check(&o)));
    assert!(
        !c.iter()
            .any(|l| l.starts_with("the last step before the first deposit")),
        "{c:#?}"
    );
    // Without fingerprints too.
    let o = oh()
        .with(&[
            "--no-fingerprints",
            "--accept-typed-letter",
            "@0",
            "--accept-typed-letter",
            "@1",
        ])
        .run();
    ok(&o);
    assert!(checklist(&o).contains(&want[3]));
}

#[test]
fn m13a_create_print_closing_list() {
    let o = oh().run();
    ok(&o);
    let ls = lines(&o);
    let pos = |p: &str| {
        ls.iter()
            .position(|l| l.starts_with(p))
            .unwrap_or_else(|| panic!("no {p:?}"))
    };
    let order = [
        pos("set id: "),
        pos("card digest: "),
        pos("role table ("),
        pos("card:"),
        pos("wallet tie: "),
        pos("(0, 0) md1 card:"),
        pos("closing checklist:"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
    // The checklist records the set id and the digest; bob's card is sealed
    // by default, so the line names the sealed heir's checks (spec PR 31,
    // L9621-L9626).
    let id = set_id(&o);
    let digest = line_starting(&o, "card digest: ")
        .trim_start_matches("card digest: ")
        .to_owned();
    assert!(checklist(&o).contains(&format!(
        "record the set id {id} and the card digest {digest} in every kit, with the horizon and own-wallet marks printed beside them, and check each kit's card with `mr verify MR1_CARD --network testnet --digest {digest}` (a sealed heir's card by the creator before sealing its bag, and by the heir once it is opened, §5c) before the first deposit; in a re-mint, only once the card check above passed with your kit's digest"
    )));
}

/// §6's signer-screen line as `create` prints it, last in the checklist
/// (fold I FI-8, spec §7 `create` *Root mode: day-0 checks*: once per shape,
/// "shape <k> (id <x>)" naming the shape; one shape here).
fn signer_check(o: &std::process::Output) -> String {
    let label = minted(o, mr_codec::Network::Testnet)
        .shape(0)
        .expect("shape 0")
        .label();
    format!(
        "before the first deposit to {label}, register shape 0's policy on a signer and check its first `mr address --shape 0` on the screen"
    )
}

#[test]
fn m13a_create_print_signer_check() {
    let o = oh().run();
    ok(&o);
    assert!(checklist(&o).contains(&signer_check(&o)));
}

#[test]
fn m13a_create_print_jade_16_registrations() {
    let o = oh().run();
    ok(&o);
    assert!(checklist(&o).contains(
        &"a Jade holds at most 16 registrations: delete old members' registrations before registering new ones".to_owned()
    ));
}

/// Spec §7 `create` "The closing checklist" (spec PR 23, `80ec935`; §7a,
/// §9 Q4): the Coldcard line, from the M15 signet rehearsal.
const COLDCARD: &str = "a Coldcard signs as the first registered wallet with the same keys unless you start from the member's own wallet (Settings > Multisig/Miniscript > <wallet> > Sign PSBT, then load the PSBT from microSD, Virtual Disk, NFC or QR) or a host sends that wallet's name over USB; if it refuses ('spk mismatch') or shows another member's name, sign that way; one member per PSBT";

#[test]
fn m13a_create_print_coldcard_first_match() {
    // The line comes right after the Jade line and before migrate on spend.
    let o = oh().run();
    ok(&o);
    let c = checklist(&o);
    let at = c
        .iter()
        .position(|l| l == COLDCARD)
        .unwrap_or_else(|| panic!("no Coldcard line in {c:#?}"));
    assert_eq!(
        c[at - 1],
        "a Jade holds at most 16 registrations: delete old members' registrations before registering new ones",
        "{c:#?}"
    );
    assert_eq!(c[at + 1], mr_codec::handout::MIGRATE_ON_SPEND, "{c:#?}");
    assert_eq!(c.iter().filter(|l| *l == COLDCARD).count(), 1, "{c:#?}");
    // A tap-leaf set has no Jade line; the Coldcard line stands once,
    // after the `verify --keys` line and before migrate on spend (review
    // PR23 r1 M1), the signer check now last (spec PR 50, review r200 M-5).
    let o = Cr::new(LIANA)
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A", "bob=heir:B"])
        .run();
    ok(&o);
    let c = checklist(&o);
    let at = c
        .iter()
        .position(|l| l == COLDCARD)
        .unwrap_or_else(|| panic!("no Coldcard line in {c:#?}"));
    assert_eq!(
        c[at - 1],
        "`verify --keys` is part of minting for every card: it checks the plates against the card",
        "{c:#?}"
    );
    assert_eq!(c.last(), Some(&signer_check(&o)), "{c:#?}");
    assert_eq!(c[at + 1], mr_codec::handout::MIGRATE_ON_SPEND, "{c:#?}");
    assert_eq!(c.iter().filter(|l| *l == COLDCARD).count(), 1, "{c:#?}");
}

#[test]
fn m13a_create_print_migrate_on_spend() {
    let o = oh().run();
    ok(&o);
    assert!(
        checklist(&o).contains(&mr_codec::handout::MIGRATE_ON_SPEND.to_owned()),
        "{:#?}",
        checklist(&o)
    );
}

#[test]
fn m13a_create_print_extra_plate_verify_per_seed() {
    let line = |l: char| {
        format!(
            "run `mr verify MR1_CARD --network testnet --seeds - --keys \"EXTRA_PLATE_1\" \"EXTRA_PLATE_2\"` (at its seeds prompt, EVERY_SEED_BUT_{l}) before storing them (EXTRA_PLATE_1, EXTRA_PLATE_2 and so on: one quoted value for each extra plate), and check each seat it prints against the plate's label"
        )
    };
    // The creator lists every seed: extra plates, one line per seed.
    let o = Cr::new(MULTI).run();
    ok(&o);
    let c = checklist(&o);
    for l in ['A', 'B', 'C'] {
        assert!(c.contains(&line(l)), "{l}: {c:#?}");
    }
    // No extra plate: no line.
    let o = oh().run();
    ok(&o);
    assert!(!checklist(&o).iter().any(|l| l.contains("EVERY_SEED_BUT_")));
    // Spec §5c (stress-2 C1): the hot seat's plate counts as its parent's.
    let o = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "52560"])
        .roles(&["alice=creator:A,B", "bob=heir:B"])
        .hot_seat(0)
        .seeds_of(&[0, 1])
        .with(&[
            "--hot",
            "@0",
            "--hot-child",
            "A:24",
            "--first-hot-child",
            "A",
        ])
        .run_in("phone\n");
    ok(&o);
    let c = checklist(&o);
    let v: Vec<&String> = c.iter().filter(|l| l.contains("EVERY_SEED_BUT_")).collect();
    assert_eq!(v, [&line('A'), &line('B')]);
}

/// OH with typed @0 a Spanish seed given as its `0x00` plate kept with
/// `--seed-language`.
fn spanish() -> Cr {
    let seed = seed_in(0, m13a_common::TAG, 32, SeedLanguage::Spanish, "");
    let mut c = oh();
    let path = c.path(0);
    c.record_over.insert(0, record_of(&seed, &path, c.network));
    c.letter_over.insert(0, (b'A' + seed.letter()) as char);
    let plate = ms1_of(&c.owners[0]);
    let p2 = ms1_of(&c.owners[1]);
    c.with(&[
        "--seeds",
        &plate,
        "--seeds",
        &p2,
        "--seed-language",
        "1=spanish",
        "--accept-seed-language",
        "1",
    ])
}

#[test]
fn m13a_create_print_seed_language_checklist() {
    let o = spanish().run();
    ok(&o);
    let c = checklist(&o);
    assert!(
        c.contains(&mr_codec::seeds::consent_warning(1, SeedLanguage::Spanish)),
        "{c:#?}"
    );
    // An English run has none.
    let o = oh().run();
    ok(&o);
    assert!(!checklist(&o).iter().any(|l| l.contains("BIP-39 phrase")));
}

#[test]
fn m13a_create_print_seed_language_rehearsal() {
    let o = spanish().run();
    ok(&o);
    assert!(checklist(&o).contains(
        &"rehearse on signet a spend by the path of seat @0 (seed 1, Spanish), on the signer that will hold it".to_owned()
    ));
    let o = oh().run();
    ok(&o);
    assert!(
        !checklist(&o)
            .iter()
            .any(|l| l.contains("rehearse on signet"))
    );
}
