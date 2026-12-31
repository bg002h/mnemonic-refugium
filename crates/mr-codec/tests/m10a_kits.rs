//! M10a stage D: kits by role (spec §1a "What a Refugium bundle restores",
//! §5c "Kits by role", "Extra plates", the hot-child parent rules and the
//! no-cold-owner-key warning; §7 `create`). One test per TRACE row, named
//! exactly as the row.

use crate::m10a_common;

use std::collections::BTreeSet;

use m10a_common::*;
use mr_codec::Error;
use mr_codec::corpus_m10a::{
    KIT_DIGEST, KIT_OR_D_THRESH, KIT_OWNER_HEIR, KIT_R21I3, KIT_R22I2, KIT_SET_ID, KIT3, KitCase,
    hot_ctx, kits_json,
};
use mr_codec::eval::{EpochAxis, Evaluator};
use mr_codec::kits::{
    self, EVERY_XPUB, EXTRA_PLATES_NOTE, KitCard, Kits, Listed, Ms1Plate, NEVER_STORE,
    NO_COLD_OWNER_KEY, PASSPHRASE_TEST_NOTE, Place, Role, SeedRef,
};
use mr_codec::seeds::{self, SeedLanguage, SeedOptions, read_seeds};
use mr_codec::template::{Keys, parse_template};

const A: u8 = 0;
const B: u8 = 1;
const C: u8 = 2;
const H: u8 = 7;

fn run(case: &KitCase) -> Kits {
    case.run()
        .unwrap_or_else(|e| panic!("{:?}: {e}", case.roles))
}

fn refusal(case: &KitCase) -> String {
    match case.run() {
        Ok(k) => panic!("{:?} accepted: {k:?}", case.roles),
        Err(e) => e.to_string(),
    }
}

fn t3(roles: &[&str]) -> KitCase {
    KitCase::new(KIT3, "A,B,H", roles)
}

/// Spec §5c L3236's card: `--hot @1 --hot-child A:24`, child 24/0 of
/// letter K.
fn r21(roles: &[&str]) -> KitCase {
    KitCase::new(KIT_R21I3, "A,K,H", roles).hot(Some(1), "A", 0, "K")
}

/// [`r21`] with `--heir-holds-hot-path`: the slot-0 rerun with the hot seat
/// held fires there (`pk(@1)` spends now), so an heir listing `hot` needs
/// it (owner ruling 2026-09-29).
fn r21f(roles: &[&str]) -> KitCase {
    let mut c = r21(roles);
    c.heir_holds_hot_path = true;
    c
}

/// Spec §5c L3813's hot-branch card (r41 I-1): `--hot @1 --hot-child A:24
/// --delta-blocks 65536 --height 1250000`, child 24/0 of letter K.
const KIT_AFTER1300000: &str = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})";

fn after13(roles: &[&str]) -> KitCase {
    let mut c = KitCase::new(KIT_AFTER1300000, "A,K,H", roles).hot(Some(1), "A", 0, "K");
    c.tip_height = 1_250_000;
    c.delta_height = Some(65_536);
    c
}

/// Spec §7 `create` L6294's `or_i` card (r39 M-3, r40 I-1): `--hot @0
/// --hot-child A:24`.
const KIT_OR_I_5000: &str =
    "wsh(or_i(and_v(v:pk(@0),older(5000)),and_v(v:pkh(@1),after(1260000))))";

fn or_i(roles: &[&str]) -> KitCase {
    KitCase::new(KIT_OR_I_5000, "K,H", roles).hot(Some(0), "A", 0, "K")
}

/// A three-seat tap tree with the hot seat @1 on its own leaf `hot`, seed
/// A's key alone on another and the heir H's behind `after(1260000)`.
fn hot_leaf(hot: &str, roles: &[&str]) -> KitCase {
    KitCase::new(
        &format!("tr(UNSPENDABLE(liana),{{pk(@0),{{{hot},and_v(v:pk(@2),after(1260000))}}}})"),
        "A,K,H",
        roles,
    )
    .hot(Some(1), "A", 0, "K")
}

fn with_flag(mut c: KitCase) -> KitCase {
    c.heir_holds_hot_path = true;
    c
}

/// The owner-heir preset with `--hot @0 --hot-child A:24`, child 24/1 of
/// letter K (seed A fills no seat).
fn oh_hot(roles: &[&str]) -> KitCase {
    KitCase::new(KIT_OWNER_HEIR, "K,H", roles).hot(Some(0), "A", 1, "K")
}

fn shared_card(roles: &[&str]) -> KitCase {
    let mut c = KitCase::new(KIT3, "A,C,C", roles);
    c.fingerprints = vec![
        Some("aa000001".into()),
        Some("cc000001".into()),
        Some("cc000002".into()),
    ];
    c.verb = "upgrade".into();
    c
}

fn kit<'a>(k: &'a Kits, name: &str) -> &'a kits::Kit {
    k.kit(name).unwrap_or_else(|| panic!("no kit {name}"))
}

fn seed_names(k: &kits::Kit) -> Vec<String> {
    k.ms1.iter().map(Ms1Plate::name).collect()
}

fn fp(s: &str) -> bitcoin::bip32::Fingerprint {
    s.parse().unwrap()
}

fn extras(k: &Kits) -> Vec<(u8, String, String)> {
    k.extras
        .iter()
        .map(|x| {
            (
                x.seat,
                x.seed.to_string(),
                match x.place {
                    Place::WithSeed(m) => m.to_string(),
                    Place::OwnPlace => "own".into(),
                    Place::ExtrasPlace => "extras".into(),
                },
            )
        })
        .collect()
}

fn has(lines: &[String], line: &str) -> bool {
    lines.iter().any(|l| l == line)
}

fn assert_has(lines: &[String], line: &str) {
    assert!(has(lines, line), "missing {line:?} in {lines:#?}");
}

fn ev(text: &str) -> Evaluator {
    let t = parse_template(text, Keys::Synthetic, mr_codec::Network::Testnet).unwrap();
    Evaluator::new(&t.descriptor, EpochAxis::none(), Vec::new()).unwrap()
}

// ---- the role grammar and the one rule ----------------------------------------

/// Spec §5c L3055: one `--role <name>=<role>[:<letters>]` per participant.
#[test]
fn m10a_kit_role_grammar() {
    let r = kits::parse_role("alice=creator:A,B").unwrap();
    assert_eq!(r.name, "alice");
    assert_eq!(r.role, Role::Creator);
    assert_eq!(
        r.listed,
        vec![
            Listed::Seed(SeedRef::letter(A)),
            Listed::Seed(SeedRef::letter(B))
        ]
    );
    let r = kits::parse_role("bob=heir:H,hot").unwrap();
    assert_eq!(r.role, Role::Heir);
    assert_eq!(
        r.listed,
        vec![Listed::Seed(SeedRef::letter(H)), Listed::Hot]
    );
    assert_eq!(r.text(), "bob=heir:H,hot");
    let r = kits::parse_role("dan=co-signer:C#0A1B2C3D").unwrap();
    assert_eq!(r.role, Role::Cosigner);
    assert_eq!(
        r.listed,
        vec![Listed::Seed(SeedRef {
            letter: C,
            fingerprint: Some(fp("0a1b2c3d"))
        })]
    );
    assert_eq!(r.text(), "dan=cosigner:C#0a1b2c3d");
    assert_eq!(
        kits::parse_role("dan=cosigner:c").unwrap().listed,
        vec![Listed::Seed(SeedRef::letter(C))]
    );
    let r = kits::parse_role("carol=helper").unwrap();
    assert_eq!((r.role, r.listed.len()), (Role::Helper, 0));
    for (bad, why) in [
        ("alice", "no `=` after the name"),
        ("=creator:A", "the name is empty"),
        (
            "al+ice=creator:A",
            "the name holds `+`; a name begins with a letter or a digit and holds only the letters A to Z and a to z, the digits 0 to 9, spaces, hyphens, underscores and periods, with no space last and no two in a row (a card holds no names: for a card made with another name, type the name in this form, and the card stays the same)",
        ),
        (
            "alice=owner:A",
            "unknown role `owner` (creator, heir, cosigner, executor or helper)",
        ),
        ("alice=creator:Z", "`Z` is not a letter A … P"),
        (
            "alice=creator:AB",
            "`AB` is not a letter A … P, `LETTER#FINGERPRINT` or `hot`",
        ),
        ("alice=creator:A,A", "`A` is listed twice"),
        (
            "alice=creator:C#xyz",
            "`C#xyz`: `xyz` is not an 8-hex fingerprint",
        ),
        (
            "alice=creator:A,",
            "`` is not a letter A … P, `LETTER#FINGERPRINT` or `hot`",
        ),
        // M10a fold (CD n-2): a trailing `:` with no letters, as for
        // `creator:`.
        (
            "carol=helper:",
            "a trailing `:` with no letters (a helper lists none: write `carol=helper`)",
        ),
    ] {
        assert_eq!(
            kits::parse_role(bad).unwrap_err().to_string(),
            format!("`--role {bad}`: {why}; write `--role NAME=ROLE[:LETTERS]`"),
            "{bad}"
        );
    }
    // One role per participant, and one creator.
    // W-14 stage 2 (note 4): the creator holds no other role.
    assert_eq!(
        refusal(&t3(&["alice=creator:A,B,H", "alice=heir:H"])),
        "role alice=heir: alice is the creator, and the creator holds no other role: give alice one `--role` value, `alice=creator:LETTERS` with every seed alice's kit holds, or, when `--root` or `--root-letters` lets alice regrow a spending path of every refuge, `alice=creator`"
    );
    assert_eq!(
        refusal(&t3(&["alice=creator:A,B,H", "bob=creator:H"])),
        "two creators, alice and bob: one role is the creator"
    );
}

/// Spec §1a L963: one rule makes every kit, the creator's included.
#[test]
fn m10a_kit_one_rule() {
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]));
    for kit in &k.kits {
        let held: Vec<u8> = kit.held.iter().copied().collect();
        let others: Vec<u8> = (0..3).filter(|i| !kit.held.contains(i)).collect();
        assert_eq!(kit.mk1, others, "{}: mk1 for every other seat", kit.name);
        assert_eq!(
            kit.ms1.len(),
            held.len(),
            "{}: one ms1 plate per listed seed here",
            kit.name
        );
    }
    assert_eq!(seed_names(kit(&k, "alice")), ["seed A", "seed B"]);
    assert_eq!(kit(&k, "alice").mk1, [2]);
    assert_eq!(seed_names(kit(&k, "bob")), ["seed H"]);
    assert_eq!(kit(&k, "bob").mk1, [0, 1]);
    assert!(kit(&k, "carol").ms1.is_empty());
    assert_eq!(kit(&k, "carol").mk1, [0, 1, 2]);
}

/// Spec §5c L3058: a kit holds the ms1 plates of the letters its role
/// lists, the card, and one mk1 plate for every other seat; for a shared
/// letter, per seed.
#[test]
fn m10a_kit_rule_contents() {
    let k = run(&t3(&["alice=creator:A,B", "carol=cosigner:H"]));
    assert_eq!(seed_names(kit(&k, "carol")), ["seed H"]);
    assert_eq!(kit(&k, "carol").mk1, [0, 1]);
    assert_eq!(kit(&k, "carol").held, BTreeSet::from([2]));
    // Every kit holds the card: its notes name the digest.
    for kit in &k.kits {
        assert_has(
            &kit.notes,
            &format!("card digest {KIT_DIGEST}: this kit must hold the engraving with this digest"),
        );
    }
    // Spec §5c L3015's vector: seeds C1 and C2 share letter C.
    let k = run(&shared_card(&[
        "alice=creator:A,C#cc000001",
        "bob=cosigner:C#cc000002",
    ]));
    assert_eq!(seed_names(kit(&k, "alice")), ["seed A", "seed C#cc000001"]);
    assert_eq!(kit(&k, "alice").mk1, [2]);
    assert_eq!(seed_names(kit(&k, "bob")), ["seed C#cc000002"]);
    assert_eq!(kit(&k, "bob").mk1, [0, 1]);
}

/// Spec §5c L3071, W-14 stage 2: a creator's letters are mandatory unless
/// the creator holds no seed of the card (`alice=creator`, a creator with no
/// letters); `alice=creator:` is refused in its own words; a seed the creator
/// does not list gets its mk1 plate in the creator's kit.
#[test]
fn m10a_kit_creator_letters_mandatory() {
    let bare = kits::parse_role("alice=creator").expect("a creator with no letters");
    assert_eq!(bare.name, "alice");
    assert_eq!(bare.role, kits::Role::Creator);
    assert!(bare.listed.is_empty());
    assert_eq!(
        kits::parse_role("alice=creator:").unwrap_err().to_string(),
        "role alice=creator: a trailing `:` with no letters: write `alice=creator:LETTERS` for the seeds alice's kit holds, or, when `--root` or `--root-letters` lets alice regrow a spending path of every refuge, `alice=creator`"
    );
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    assert_eq!(kit(&k, "alice").mk1, [2]);
}

/// Spec §5c L3110: a co-signer's letters are mandatory.
#[test]
fn m10a_kit_cosigner_letters_mandatory() {
    assert_eq!(
        kits::parse_role("carol=cosigner").unwrap_err().to_string(),
        "role carol=cosigner lists no seed: its letters are mandatory (`carol=cosigner:LETTERS`)"
    );
    assert!(matches!(
        kits::parse_role("carol=co-signer:"),
        Err(Error::RoleLettersMandatory { .. })
    ));
    assert_eq!(
        kits::parse_role("bob=heir").unwrap_err().to_string(),
        "role bob=heir lists no seed: its letters are mandatory (`bob=heir:LETTERS`)"
    );
}

/// Spec §5c L3111: a helper lists no letters: the card and an mk1 plate for
/// every seat.
#[test]
fn m10a_kit_helper_all_mk1() {
    let k = run(&t3(&["alice=creator:A,B,H", "carol=helper"]));
    let c = kit(&k, "carol");
    assert!(c.ms1.is_empty() && c.held.is_empty());
    assert_eq!(c.mk1, [0, 1, 2]);
    assert!(!c.spends());
    assert_eq!(
        kits::parse_role("carol=helper:A").unwrap_err().to_string(),
        "role carol=helper lists seeds: a helper holds no seed; give it another role"
    );
}

/// Spec §5c L3059: the hot seat counts as held by every kit that lists its
/// parent seed, which takes no mk1 plate for it.
#[test]
fn m10a_kit_hot_held_via_parent() {
    let k = run(&r21(&["alice=creator:A", "bob=heir:H"]));
    let a = kit(&k, "alice");
    assert_eq!(a.held, BTreeSet::from([0, 1]));
    assert_eq!(
        a.mk1,
        [2],
        "no mk1 plate for the hot seat beside its parent"
    );
    assert_eq!(seed_names(a), ["seed A"]);
    let b = kit(&k, "bob");
    assert_eq!(b.mk1, [0, 1]);
}

/// Spec §5c L3066: the `hot` token puts the child's own ms1 plate in the
/// kit, with its label, and no mk1 plate for the hot seat.
#[test]
fn m10a_kit_hot_token_label() {
    let k = run(&r21f(&["alice=creator:A", "bob=heir:H,hot"]));
    let b = kit(&k, "bob");
    assert_eq!(seed_names(b), ["seed H", "hot child 24/0 of seed A"]);
    assert_eq!(b.mk1, [0], "the hot seat is held through `hot`");
    assert_eq!(
        b.ms1[1].label().unwrap(),
        "hot child 24/0 of seed A: also restorable from seed A (with no passphrase, as it was given when this card was made) at that index; the child has no passphrase of its own"
    );
    assert_eq!(b.ms1[1].letter(), 10, "the child's own letter K");
    assert!(b.ms1[0].label().is_none());
    assert_has(
        &k.prints,
        "kit bob: label the plate \"hot child 24/0 of seed A: also restorable from seed A (with no passphrase, as it was given when this card was made) at that index; the child has no passphrase of its own\"",
    );
}

/// Spec §5c L3069: listing the child's own letter is refused, naming `hot`
/// and the parent.
#[test]
fn m10a_kit_child_letter_refused() {
    assert_eq!(
        refusal(&r21(&["alice=creator:A", "bob=heir:H,K"])),
        "role bob lists letter K, the hot child's own: list `hot` to hold child 24/0 of seed A"
    );
    // `hot` without a hot child names nothing.
    assert_eq!(
        refusal(&t3(&["alice=creator:A,B,H", "bob=heir:H,hot"])),
        "`--role bob=heir:H,hot`: `hot` names no hot child: this run has no `--hot-child`; write `--role NAME=ROLE[:LETTERS]`"
    );
}

/// Spec §5c L3015: a shared letter must be written `C#FINGERPRINT`.
#[test]
fn m10a_kit_shared_letter_needs_fp() {
    assert_eq!(
        refusal(&shared_card(&["alice=creator:A,C"])),
        "role alice lists letter C, which seats @1, @2 share with different fingerprints: write it `C#FINGERPRINT`"
    );
    let k = run(&shared_card(&["alice=creator:A,C#cc000001,C#cc000002"]));
    assert_eq!(kit(&k, "alice").held, BTreeSet::from([0, 1, 2]));
    // A letter one seed has may be written either way.
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    assert_eq!(kit(&k, "bob").held, BTreeSet::from([2]));
}

/// [`t3`] with a Fingerprints TLV entry for every seat: no letter is
/// shared, A's seed is `aa000001`, B's `bb000002` and H's `77000003`.
fn t3fp(roles: &[&str]) -> KitCase {
    let mut c = t3(roles);
    c.fingerprints = vec![
        Some("aa000001".into()),
        Some("bb000002".into()),
        Some("77000003".into()),
    ];
    c
}

/// Control for the `L#<8 hex>` rows below: on [`t3fp`]'s card, an heir
/// listing every seed by bare letter is refused.
#[test]
fn m10a_kit_fp_spelling_control_bare() {
    assert_eq!(
        refusal(&t3fp(&["alice=creator:A,B,H", "bob=heir:A,B,H"])),
        "heir bob's kit would hold every seat: the heir never holds every seed"
    );
}

/// Spec §5c *Kits by role* (FIX_xr_codec_refusals A): an unshared letter
/// written `L#<8 hex>` with its seats' own fingerprint lists that seed, so
/// an heir listing every seed so is refused as the bare form is.
#[test]
fn m10a_kit_fp_spelling_heir_every_seat_refused() {
    assert_eq!(
        refusal(&t3fp(&[
            "alice=creator:A,B,H",
            "bob=heir:A#aa000001,B#bb000002,H#77000003",
        ])),
        "heir bob's kit would hold every seat: the heir never holds every seed"
    );
}

/// Spec §5c *Kits by role* (FIX_xr_codec_refusals A): `H#<8 hex>` holds
/// H's seat, as bare `H` does.
#[test]
fn m10a_kit_fp_spelling_held() {
    let bare = run(&t3fp(&["alice=creator:A,B,H", "bob=heir:H"]));
    assert_eq!(kit(&bare, "bob").held, BTreeSet::from([2]));
    let k = run(&t3fp(&["alice=creator:A,B,H", "bob=heir:H#77000003"]));
    assert_eq!(kit(&k, "bob").held, BTreeSet::from([2]));
}

/// Spec §5c *Kits by role* (FIX_xr_codec_refusals A): the creator writing
/// seat @1's unshared letter `B#<8 hex>` lists seed B (no "no kit holds
/// seed B" refusal), and its kit holds the seats the bare form's does.
#[test]
fn m10a_kit_fp_spelling_creator_seat_listed() {
    let bare = run(&t3fp(&["alice=creator:A,B,H", "bob=heir:H"]));
    let k = run(&t3fp(&["alice=creator:A,B#bb000002,H", "bob=heir:H"]));
    assert_eq!(kit(&k, "alice").held, kit(&bare, "alice").held);
}

/// Spec §5c *Kits by role* (FIX_xr_codec_refusals A): an unshared letter
/// written with a fingerprint no seat of that letter has is refused as a
/// seed no seat uses.
#[test]
fn m10a_kit_fp_spelling_wrong_fp_refused() {
    assert_eq!(
        refusal(&t3fp(&["alice=creator:A,B,H", "bob=heir:H#deadbeef"])),
        "role bob lists seed H#deadbeef, which no seat of this card uses and no bundle entry names; the seats of this card use letters A, B, H: a seed's letter is the block its word 1 falls in (`letter X: word 1 …`)"
    );
}

/// Spec §5c *Kits by role* (FIX_xr_codec_refusals A, review r1 I-2): a
/// `held` bundle entry admits a letter no seat uses, never a fingerprint no
/// seat of a seated letter has.
#[test]
fn m10a_kit_fp_spelling_wrong_fp_held_entry_refused() {
    let mut c = t3fp(&["alice=creator:A,B,H", "bob=heir:H#deadbeef"]);
    c.bundle = vec!["held:84:0".into()];
    assert_eq!(
        refusal(&c),
        "role bob lists seed H#deadbeef, which no seat of this card uses and no bundle entry names; the seats of this card use letters A, B, H: a seed's letter is the block its word 1 falls in (`letter X: word 1 …`)"
    );
}

/// Spec §5c *Kits by role* (FIX_xr_codec_refusals A, review r2 M-1): a
/// bundle entry that names a letter (`H:84:0`) admits no fingerprint no
/// seat of a seated letter has.
#[test]
fn m10a_kit_fp_spelling_wrong_fp_letter_bundle_refused() {
    let mut c = t3fp(&["alice=creator:A,B,H", "bob=heir:H#deadbeef"]);
    c.bundle = vec!["H:84:0".into()];
    assert_eq!(
        refusal(&c),
        "role bob lists seed H#deadbeef, which no seat of this card uses and no bundle entry names; the seats of this card use letters A, B, H: a seed's letter is the block its word 1 falls in (`letter X: word 1 …`)"
    );
}

/// Spec §5c L3075: an heir whose kit would hold every seat is refused,
/// counting the hot seat as held through its parent or `hot`.
#[test]
fn m10a_kit_heir_every_seat_refused() {
    assert_eq!(
        refusal(&t3(&["alice=creator:A,B,H", "bob=heir:A,B,H"])),
        "heir bob's kit would hold every seat: the heir never holds every seed"
    );
    // Seat @0 is the hot seat: `hot` and H hold both seats.
    assert_eq!(
        refusal(&oh_hot(&["alice=creator:A,H", "bob=heir:H,hot"])),
        "heir bob's kit would hold every seat: the heir never holds every seed"
    );
    // Per seed on a shared letter: C#cc000001 does not hold C2's seat.
    let mut c = shared_card(&[
        "alice=creator:A,C#cc000001,C#cc000002",
        "bob=heir:A,C#cc000001",
    ]);
    c.template = "wsh(multi(3,@0,@1,@2))".into();
    let k = run(&c);
    assert_eq!(kit(&k, "bob").mk1, [2]);
}

/// Spec §5c L3079: an heir whose kit spends at slot 0 today, at the first
/// receivable epoch, is refused with no override; `upgrade` at epoch 0
/// only warns.
#[test]
fn m10a_kit_heir_spends_today_refused() {
    assert_eq!(
        refusal(&KitCase::new(
            "wsh(or_d(pk(@0),pk(@1)))",
            "A,H",
            &["alice=creator:A,H", "bob=heir:H"]
        )),
        "heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@1): the heir never holds a path that spends today"
    );
    // Opens within the short-delay threshold: open. "Within" is closed
    // (errata E31): 2,016 blocks is today, 2,017 is not.
    for older in [2015, 2016] {
        assert!(matches!(
            KitCase::new(
                &format!("wsh(or_d(pk(@0),and_v(v:pkh(@1),older({older}))))"),
                "A,H",
                &["alice=creator:A,H", "bob=heir:H"]
            )
            .run(),
            Err(Error::HeirSpendsToday { .. })
        ));
    }
    run(&KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(2017))))",
        "A,H",
        &["alice=creator:A,H", "bob=heir:H"],
    ));
    // On the time axis the path and the threshold are at 660 s a block
    // (2,016 · 660 s): the `older(2400)` / `older(2000)` pair of the spec.
    run(&heir_time(2400));
    assert!(matches!(
        heir_time(2000).run(),
        Err(Error::HeirSpendsToday { .. })
    ));
    // `--heir-holds-hot-path` does not override it.
    assert!(matches!(
        with_flag(heir_time(2000)).run(),
        Err(Error::HeirSpendsToday { .. })
    ));
    // The owner-heir deadline is far: fine.
    run(&KitCase::new(
        KIT_OWNER_HEIR,
        "A,H",
        &["alice=creator:A,H", "bob=heir:H"],
    ));
    // An heir holding one key of a 2-of-3 alone spends nothing.
    run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    // RB (spec `e69c7f1`, r43 I-2, r44 M-4): the kit satisfies a path when
    // v of its seats, at 660 s, is within the threshold, by §6's counting
    // reading (a hash fragment, ∞ there, is refused by `create`'s template
    // parse in this release, so no kit case carries one). A multi is satisfied by k of its keys, never split: seeds A, B and H
    // satisfy thresh(2, multi(2,A,B,·), H) today; H alone does not.
    let thresh = "wsh(thresh(2,multi(2,@0,@1,@2),a:pk(@3)))";
    assert!(matches!(
        KitCase::new(thresh, "A,B,C,H", &["alice=creator:A,B,C,H", "bob=heir:A,B,H"]).run(),
        Err(Error::HeirSpendsToday { ref path, .. }) if path == "@0 + @1 + @3"
    ));
    run(&KitCase::new(
        thresh,
        "A,B,C,H",
        &["alice=creator:A,B,C,H", "bob=heir:H"],
    ));
    // A large multi is never enumerated (E29's split-multi refusal goes):
    // an heir beside `multi_a(15,…)` over 31 seats is tested at once.
    let big: Vec<String> = (1..=31).map(|i| format!("@{i}")).collect();
    let mut letters = vec!["H".to_owned()];
    letters.extend((1..=31).map(|i| ["A", "B", "C"][i % 3].to_owned()));
    let mut c = KitCase::new(
        &format!("tr(@0,multi_a(15,{}))", big.join(",")),
        "H",
        &["alice=creator:A,B,C,H", "bob=heir:H"],
    );
    c.letters = letters;
    assert!(matches!(c.run(), Err(Error::HeirSpendsToday { ref path, .. }) if path == "@0"));
    // `upgrade` past the epoch-0 deadline: epoch 0 is open, the first
    // receivable epoch (1) is not: a warning.
    let mut up = KitCase::new(KIT_OWNER_HEIR, "A,H", &["alice=creator:A,H", "bob=heir:H"]);
    up.verb = "upgrade".into();
    up.tip_height = 1_300_000;
    let k = run(&up);
    assert_has(
        &k.warnings,
        "heir bob: the heir's kit spends the funds at (0, 0) today: sweep them",
    );
    // `create` at that tip tests the first receivable epoch only.
    up.verb = "create".into();
    assert!(!run(&up).warnings.iter().any(|w| w.contains("(0, 0)")));
}

/// RB review M-4 (errata E39): the spend-today refusal names one minimal
/// set of the heir's seats, found by dropping each seat in ascending seat
/// order while the rest still spends. Where the heir holds two disjoint
/// minimal sets, the order decides which is named: {@0} and {@1} each spend
/// `or_d(pk(@0),or_d(pk(@1),pk(@2)))` alone; @0 is dropped first (the rest,
/// @1, still spends), @1 is then kept, so the refusal names "@1". The
/// vector `m10a_refuse_heir_spends_today_minimal_set` pins the choice.
#[test]
fn m10a_kit_spends_today_minimal_set_order() {
    let case = KitCase::new(
        "wsh(or_d(pk(@0),or_d(pk(@1),pk(@2))))",
        "A,B,H",
        &["alice=creator:A,B,H", "bob=heir:A,B"],
    );
    assert!(matches!(
        case.run(),
        Err(Error::HeirSpendsToday { ref path, .. }) if path == "@1"
    ));
    let j = committed("m10a_refuse_heir_spends_today_minimal_set");
    assert_eq!(j["refusal"].as_str().unwrap(), refusal(&case));
    assert!(j["refusal"].as_str().unwrap().contains("at epoch 0 (@1):"));
    manifest_traces(
        "m10a_refuse_heir_spends_today_minimal_set",
        "m10a_kit_spends_today_minimal_set_order",
    );
}

/// Spec §4 L3583 (r52 M-4; `9c0dc44`): every `create` print that names a
/// seat uses the stored numbering (md-codec's first-occurrence order), the
/// heir spend-today refusal's dropping order and its "(@i + …)" included.
/// A template typed out of first-appearance order: typed @1, @0, @2 are
/// stored seats 0, 1, 2. The library holds the stored numbering only; the
/// typed `@j` printed beside each `@i` is the role table's, M13a's.
#[test]
fn m10a_kit_prints_stored_numbering() {
    let typed = KitCase::new(
        "wsh(or_d(pk(@1),or_d(pk(@0),pk(@2))))",
        "A,B,H",
        &["alice=creator:A,B,H", "bob=heir:A,B"],
    );
    let stored = KitCase::new(
        "wsh(or_d(pk(@0),or_d(pk(@1),pk(@2))))",
        "A,B,H",
        &["alice=creator:A,B,H", "bob=heir:A,B"],
    );
    // Dropping in ascending stored order drops stored @0 (typed @1) first
    // and names stored @1 (typed @0); a typed order would name "(@0)".
    let r = refusal(&typed);
    assert!(r.contains("at epoch 0 (@1):"), "{r}");
    assert_eq!(r, refusal(&stored));
    // The kit notes' seat lines, by stored seat and its letter.
    let ok = |c: &KitCase| {
        let mut c = c.clone();
        c.roles = vec!["alice=creator:A,B,H".into(), "bob=heir:H".into()];
        c.template = c.template.replace("pk(@2)", "and_v(v:pk(@2),older(5000))");
        run(&c)
    };
    let k = ok(&typed);
    let seat_lines: Vec<&String> = kit(&k, "bob")
        .notes
        .iter()
        .filter(|n| n.starts_with("seat @"))
        .collect();
    assert_eq!(seat_lines.len(), 3);
    for (i, l) in ["A", "B", "H"].iter().enumerate() {
        assert!(
            seat_lines[i].starts_with(&format!("seat @{i} (letter {l}): ")),
            "{seat_lines:?}"
        );
    }
    assert_eq!(kit(&k, "bob").notes, kit(&ok(&stored), "bob").notes);
}

/// Spec §5c L3092: at rows s ≥ 1 the same test only prints, in the heir's
/// kit notes and at `create`.
#[test]
fn m10a_kit_heir_spends_today_other_rows_note() {
    let mut c = KitCase::new(KIT_OWNER_HEIR, "A,H", &["alice=creator:A,H", "bob=heir:H"]);
    c.rows = vec!["keep open".into()];
    let k = run(&c);
    let line = "as of tip 900,000, this kit spends deposits at slot 1 today";
    assert_has(&kit(&k, "bob").notes, line);
    assert_has(&k.prints, &format!("kit bob: {line}"));
    assert!(!has(&kit(&k, "alice").notes, line));
    // The same one-sided test at 660 s, "within" closed: a row's wait of
    // 2,016 blocks spends today, 2,017 does not.
    let mut c = KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(5000))))",
        "A,H",
        &["alice=creator:A,H", "bob=heir:H"],
    );
    c.rows = vec!["keep set-wait:2016".into(), "keep set-wait:2017".into()];
    let k = run(&c);
    assert_has(&kit(&k, "bob").notes, line);
    assert!(
        !kit(&k, "bob")
            .notes
            .iter()
            .any(|n| n.contains("slots 1, 2") || n.contains("slots 2"))
    );
    // RB: the same counting reading per row (§6 *Signer paths*), no path
    // enumerated: beside a `multi(10,…)` of 20 seats (C(20, 10) = 184,756
    // signer paths, which the build refused to list), the heir's row-1
    // path still notes.
    let mut c = big_multi_heir();
    c.rows = vec!["keep set-wait:2016".into()];
    let k = run(&c);
    assert_has(&kit(&k, "bob").notes, line);
}

/// A `multi(10,…)` of 20 cold seats (letters A, B, C in turn) beside the
/// heir H's `pkh(@20)` behind `older(5000)`: a template whose signer paths
/// the build refused to enumerate (C(20, 10) = 184,756).
fn big_multi_heir() -> KitCase {
    let keys: Vec<String> = (0..20).map(|i| format!("@{i}")).collect();
    let mut c = KitCase::new(
        &format!(
            "wsh(or_d(multi(10,{}),and_v(v:pkh(@20),older(5000))))",
            keys.join(",")
        ),
        "A",
        &["alice=creator:A,B,C,H", "bob=heir:H"],
    );
    c.letters = (0..20).map(|i| ["A", "B", "C"][i % 3].to_owned()).collect();
    c.letters.push("H".into());
    c
}

/// Spec §5c L3051: only the creator holds every seed; the heir never does.
#[test]
fn m10a_kit_only_creator_every_seed() {
    let k = run(&t3(&["alice=creator:A,B,H"]));
    assert_eq!(kit(&k, "alice").held, BTreeSet::from([0, 1, 2]));
    assert!(matches!(
        t3(&["alice=creator:A,B,H", "bob=heir:A,B,H"]).run(),
        Err(Error::HeirEverySeat(n)) if n == "bob"
    ));
}

/// Spec §5c L3218: a `--hot-child` parent that no role lists is refused,
/// with no override; a role's `hot` does not list the parent.
#[test]
fn m10a_kit_hot_parent_unlisted_refused() {
    assert_eq!(
        refusal(&oh_hot(&["alice=creator:H", "bob=cosigner:hot"])),
        "no kit holds seed A, the hot child's parent: add it to the role that keeps it, as `--role NAME=creator:A`"
    );
    assert_eq!(
        refusal(&oh_hot(&["alice=creator:H"])),
        "no kit holds seed A, the hot child's parent: add it to the role that keeps it, as `--role NAME=creator:A`"
    );
}

/// Spec §5c L3215: a seat whose seed no role lists is refused; a shared
/// letter's seed by `letter#fingerprint`; the hot seat is exempt.
#[test]
fn m10a_kit_seat_unlisted_refused() {
    assert_eq!(
        refusal(&t3(&["alice=creator:A,B"])),
        "no kit holds seed H: add it to the role that keeps it, as `--role NAME=heir:H` for an heir's seed, `--role NAME=cosigner:H` for a co-signer's, or `creator:H` for the creator's kit"
    );
    assert_eq!(
        refusal(&shared_card(&["alice=creator:A,C#cc000001"])),
        "no kit holds seed C#cc000002: add it to the role that keeps it, as `--role NAME=heir:C#cc000002` for an heir's seed, `--role NAME=cosigner:C#cc000002` for a co-signer's, or `creator:C#cc000002` for the creator's kit"
    );
    // The hot seat K is held through its parent: no refusal for K.
    run(&r21(&["alice=creator:A", "bob=heir:H"]));
}

/// Spec §5c L3221: any other given seed that no role lists is warned.
#[test]
fn m10a_kit_seed_in_no_kit_warn() {
    let words: Vec<String> = [(A, "a"), (B, "b"), (H, "h"), (3, "d")]
        .iter()
        .map(|(l, t)| test_words(*l, t))
        .collect();
    let set = read(&words.iter().map(String::as_str).collect::<Vec<_>>());
    let e = ev(KIT3);
    let mut card = KitCard::new(&e, hot_ctx(), &[A, B, H], mr_codec::Network::Testnet);
    card.seeds = Some(&set);
    let roles: Vec<_> = ["alice=creator:A,B", "bob=heir:H"]
        .iter()
        .map(|r| kits::parse_role(r).unwrap())
        .collect();
    let k = kits::build_kits(&card, &roles).unwrap();
    assert_eq!(
        k.warnings
            .iter()
            .filter(|w| w.ends_with("is in no kit"))
            .collect::<Vec<_>>(),
        ["seed D is in no kit"]
    );
}

/// Spec §5c L3221: a listed letter no seat uses and no bundle entry names
/// is refused, unless the card has a `held` entry.
#[test]
fn m10a_kit_listed_letter_unused_refused() {
    assert_eq!(
        refusal(&t3(&["alice=creator:A,B,H,D"])),
        "role alice lists seed D, which no seat of this card uses and no bundle entry names; the seats of this card use letters A, B, H: a seed's letter is the block its word 1 falls in (`letter X: word 1 …`)"
    );
    let mut c = t3(&["alice=creator:A,B,H,D"]);
    c.bundle = vec!["D:84:0".into()];
    run(&c);
    c.bundle = vec!["held:84:0".into()];
    run(&c);
    assert!(matches!(
        shared_card(&["alice=creator:A,C#cc000001,C#cc000009"]).run(),
        Err(Error::ListedLetterUnused { seed, .. }) if seed == "C#cc000009"
    ));
}

/// Spec §5c L3223: a run without a creator is refused.
#[test]
fn m10a_kit_no_creator_refused() {
    assert_eq!(
        refusal(&t3(&["bob=heir:A,B", "carol=cosigner:H"])),
        "no role is the creator: add `--role NAME=creator:LETTERS`, or, when `--root` or `--root-letters` lets the creator regrow a spending path of every refuge, `--role NAME=creator`"
    );
    assert!(matches!(t3(&[]).run(), Err(Error::NoCreator)));
}

/// Spec §1a L999: the notes never suggest putting a seed that fills a cold
/// seat in an heir's or co-signer's kit.
#[test]
fn m10a_kit_never_suggest_cold_seed() {
    let mut c = r21(&["alice=creator:A", "bob=heir:H", "carol=cosigner:H"]);
    c.bundle.push("A:84:0".into());
    let k = run(&c);
    for name in ["bob", "carol"] {
        for n in &kit(&k, name).notes {
            assert!(!n.contains("add seed A"), "{name}: {n}");
            assert!(
                !n.contains("=heir:H,A") && !n.contains(":H,A"),
                "{name}: {n}"
            );
        }
    }
    // Where the rerun passes, the note suggests `hot` (never seed A); on
    // this card the rerun fires, so it suggests nothing (owner ruling
    // 2026-09-29).
    let k = run(&after13(&["alice=creator:A", "bob=heir:H"]));
    assert!(
        kit(&k, "bob")
            .notes
            .iter()
            .any(|n| n.contains("`bob=heir:H,hot`") && !n.contains(":H,A"))
    );
}

/// Spec §1a L1169: a kit never carries an mk1 plate for a seat whose seed it
/// holds.
#[test]
fn m10a_kit_no_mk1_for_own_seed() {
    for case in [
        t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]),
        t3(&["alice=creator:A,B,H", "bob=heir:H"]),
        r21f(&["alice=creator:A", "bob=heir:H,hot"]),
        oh_hot(&["alice=creator:A,H", "bob=heir:H"]),
        shared_card(&["alice=creator:A,C#cc000001", "bob=cosigner:C#cc000002"]),
    ] {
        let k = run(&case);
        for kit in &k.kits {
            for j in &kit.mk1 {
                assert!(
                    !kit.held.contains(j),
                    "{}: mk1 plate of held seat @{j}",
                    kit.name
                );
            }
        }
    }
}

/// Spec §1a L980: every kit, helper included, has every seat's xpub; a
/// helper's kit spends nothing.
#[test]
fn m10a_kit_restores_every_member() {
    for case in [
        t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]),
        r21f(&["alice=creator:A", "bob=heir:H,hot", "carol=helper"]),
        oh_hot(&["alice=creator:A,H", "bob=heir:H"]),
    ] {
        let k = run(&case);
        let n = case.letters.len();
        for kit in &k.kits {
            assert!(kit.restores_every_member(n), "{}", kit.name);
            assert_eq!(kit.spends(), kit.role != Role::Helper, "{}", kit.name);
        }
    }
}

/// Spec §1a L969: when the creator lists every seed, one extra mk1 plate per
/// seat (none for a seat the Pubkeys TLV keys), outside the kits, stored
/// with a different seed's ms1 plate.
#[test]
fn m10a_kit_c1_extra_plates_minted() {
    let k = run(&t3(&["alice=creator:A,B,H", "bob=heir:H"]));
    assert_eq!(k.extras.len(), 3);
    for x in &k.extras {
        assert_ne!(x.place, Place::WithSeed(x.seed));
        for kit in &k.kits {
            assert!(kit.mk1.len() < 3 || kit.name != "alice");
        }
    }
    assert!(kit(&k, "alice").mk1.is_empty());
    let mut keyed = t3(&["alice=creator:A,B,H"]);
    keyed.keyed = vec![1];
    let k = run(&keyed);
    assert_eq!(k.extras.iter().map(|x| x.seat).collect::<Vec<_>>(), [0, 2]);
}

/// Spec §7 `create` L5250: the plates the hot seat adds, by the kit rule.
#[test]
fn m10a_kit_hot_plates_print() {
    let k = run(&r21f(&[
        "alice=creator:A",
        "bob=heir:H,hot",
        "carol=helper",
    ]));
    let lines: Vec<&String> = k
        .prints
        .iter()
        .filter(|p| p.contains("hot seat @1"))
        .collect();
    assert_eq!(
        lines,
        [
            "kit alice: no ms1 plate for hot seat @1: seed A's plate restores it",
            "kit bob: child 24/0's own ms1 plate for hot seat @1",
            "kit carol: the mk1 plate of hot seat @1",
        ]
    );
    // The hot-wallet note of the kit that cannot restore it.
    assert!(
        kit(&k, "carol")
            .notes
            .iter()
            .any(|n| n.starts_with("the cheap hot wallet A/24/0:86:0 is not restorable from this kit (heir bob's kit holds child 24/0's ms1 plate and restores it)"))
    );
}

// ---- the kit vectors ----------------------------------------------------------

fn replay_cases(name: &str) -> serde_json::Value {
    let j = committed(name);
    for c in j["cases"].as_array().unwrap() {
        let case = KitCase::from_json(&c["case"]).unwrap();
        assert_eq!(case.outcome(), c["outcome"], "{name}: {}", c["label"]);
    }
    manifest_traces(name, name);
    j
}

/// Spec §5c L3297: the three role sets; the card bytes are the same.
#[test]
fn m10a_kit_vec_roles_basic() {
    let j = replay_cases("m10a_kit_vec_roles_basic");
    let o = |i: usize| &j["cases"][i]["outcome"];
    assert_eq!(
        o(0)["kits"][0]["ms1"],
        serde_json::json!(["seed A", "seed B"])
    );
    assert_eq!(o(0)["kits"][0]["mk1"], serde_json::json!([2]));
    assert_eq!(o(0)["kits"][1]["ms1"], serde_json::json!(["seed H"]));
    assert_eq!(o(0)["kits"][1]["mk1"], serde_json::json!([0, 1]));
    assert_eq!(o(1)["kits"][0]["mk1"], serde_json::json!([]));
    assert_eq!(o(1)["total"], "2 kit mk1 plates + 3 extra plates");
    assert_eq!(o(2)["kits"][1]["mk1"], serde_json::json!([0, 1, 2]));
    // The kits never touch the card: every case is on one template, one
    // seat map and one digest.
    for i in 0..3 {
        let c = &j["cases"][i]["case"];
        assert_eq!(c["template"], KIT3);
        assert_eq!(c["letters"], serde_json::json!(["A", "B", "H"]));
        assert_eq!(c["digest"], KIT_DIGEST);
    }
}

/// Spec §5c L3291: heir Bob lists H, the hot child's parent.
#[test]
fn m10a_kit_vec_heir_lists_hot_parent_refused() {
    let j = replay_cases("m10a_kit_vec_heir_lists_hot_parent_refused");
    assert_eq!(
        j["cases"][0]["outcome"]["refusal"],
        "heir bob lists seed H, the hot child's parent: that heir would hold the hot path through the parent"
    );
}

/// Spec §5c L3236 (r21 I3).
#[test]
fn m10a_kit_vec_r21i3_hot_kit() {
    let j = replay_cases("m10a_kit_vec_r21i3_hot_kit");
    let o = |i: usize| &j["cases"][i]["outcome"];
    let warnings = o(0)["warnings"].as_array().unwrap();
    assert!(warnings.contains(&serde_json::json!(
        "seed A is a single-sig cold key and a BIP-85 root: the `mr1` specification (§1a) advises against it"
    )));
    // Owner ruling 2026-09-29: Bob's note suggests neither `hot` nor seed A.
    let bob = o(0)["kits"][1]["notes"].as_array().unwrap();
    for n in bob {
        let n = n.as_str().unwrap();
        assert!(!n.contains("`bob=heir:H,hot`"), "{n}");
        assert!(!n.contains(":H,A") && !n.contains("add seed A"), "{n}");
    }
    assert!(bob.iter().any(|n| n.as_str().unwrap().starts_with(
        "the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing; "
    )));
    assert!(
        o(1)["refusal"]
            .as_str()
            .unwrap()
            .starts_with("heir bob lists seed A, the hot child's parent")
    );
    // `bob=heir:H,hot`: refused without the flag, naming it.
    assert_eq!(j["cases"][2]["label"], "bob=heir:H,hot");
    assert_eq!(
        o(2)["refusal"],
        "heir bob's kit would spend deposits at slot 0 today through the hot child: rerun with `--heir-holds-hot-path` to hand it the hot path, or drop `hot`"
    );
    // With `--heir-holds-hot-path`: the kit.
    assert_eq!(
        j["cases"][3]["label"],
        "bob=heir:H,hot --heir-holds-hot-path"
    );
    assert_eq!(j["cases"][3]["case"]["heir_holds_hot_path"], true);
    assert_eq!(
        o(3)["kits"][1]["ms1"],
        serde_json::json!(["seed H", "hot child 24/0 of seed A"])
    );
    assert_eq!(o(3)["kits"][1]["mk1"], serde_json::json!([0]));
    assert!(o(3)["kits"][1]["notes"].as_array().unwrap().contains(&serde_json::json!(
        "this kit's hot child spends the hot path at slot 0, every deposit there, and the cheap hot wallet today"
    )));
    // Cross-check: the slot-0 hot-path warning fires on this card.
    let c = r21(&["alice=creator:A", "bob=heir:H,hot"]);
    let warnings =
        mr_codec::hot::hot_open_slot_warnings(&c.evaluator().unwrap(), 1, &c.ctx().unwrap())
            .unwrap();
    assert!(
        warnings.iter().any(|w| w.starts_with("at slot 0 ")),
        "{warnings:?}"
    );
}

/// Every kits refusal vector replays through the library.
#[test]
fn m10a_kits_refusal_vectors_replay() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors");
    let mut kinds = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if !name.starts_with("m10a_refuse_") || !name.ends_with(".json") {
            continue;
        }
        let stem = name.trim_end_matches(".json");
        let j = committed(stem);
        if j["kind"] != "kits" {
            continue;
        }
        let err = KitCase::from_json(&j["case"]).unwrap().run().unwrap_err();
        assert_eq!(err.to_string(), j["refusal"].as_str().unwrap(), "{stem}");
        kinds.insert(
            format!("{err:?}")
                .split(['(', ' ', '{'])
                .next()
                .unwrap()
                .to_owned(),
        );
        for row in j["trace_rows"].as_array().unwrap() {
            manifest_traces(stem, row.as_str().unwrap());
        }
    }
    let every: BTreeSet<String> = [
        "RoleGrammar",
        "RoleDuplicate",
        "RoleLettersMandatory",
        "HelperLetters",
        "RoleChildLetter",
        "RoleSharedLetterBare",
        "ListedLetterUnused",
        "ListedFingerprintNoSeat",
        "SeatUnlisted",
        "HotParentUnlisted",
        "NoCreator",
        "HeirEverySeat",
        "HeirSpendsToday",
        "HotParentHeir",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    assert_eq!(kinds, every, "every kits refusal kind is vectored");
}

// ---- extra plates (stress-2 C1) -----------------------------------------------

/// Spec §5c L3114: the trigger is the creator listing every seat's seed (a
/// shared letter's seeds by `letter#fingerprint`, the hot seat's parent).
#[test]
fn m10a_c1_trigger_creator_lists_every_seed() {
    assert_eq!(run(&t3(&["alice=creator:A,B,H"])).extras.len(), 3);
    assert!(
        run(&t3(&["alice=creator:A,B", "bob=heir:H"]))
            .extras
            .is_empty()
    );
    assert_eq!(
        run(&shared_card(&["alice=creator:A,C#cc000001,C#cc000002"]))
            .extras
            .len(),
        3
    );
    assert!(
        run(&shared_card(&[
            "alice=creator:A,C#cc000001",
            "bob=cosigner:C#cc000002"
        ]))
        .extras
        .is_empty()
    );
    assert_eq!(
        run(&oh_hot(&["alice=creator:A,H", "bob=heir:H"]))
            .extras
            .len(),
        2
    );
    // `hot` does not list the parent.
    assert!(
        run(&oh_hot(&["alice=creator:H,hot", "carol=cosigner:A"]))
            .extras
            .is_empty()
    );
}

/// Spec §5c L3120: one extra plate per seat, the hot seat included.
#[test]
fn m10a_c1_one_per_seat_incl_hot() {
    let k = run(&oh_hot(&["alice=creator:A,H", "bob=heir:H"]));
    assert_eq!(k.extras.iter().map(|x| x.seat).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(
        k.extras[0].seed,
        SeedRef::letter(A),
        "the hot seat's seed is its parent"
    );
}

/// Spec §5c L3122: an extra plate is not a kit plate.
#[test]
fn m10a_c1_not_a_kit_plate() {
    let k = run(&t3(&["alice=creator:A,B,H"]));
    assert!(kit(&k, "alice").mk1.is_empty());
    assert_eq!(k.kit_mk1_count(), 0);
    assert_eq!(k.extras.len(), 3);
}

/// Spec §5c L3125: seat @j's extra plate goes with the seed of the next
/// seat in seat order, wrapping, whose seed differs; the hot seat's seed
/// counts as its parent's.
#[test]
fn m10a_c1_placement_next_different_seed() {
    // `--same-seed`: seats @0 and @1 are one seed A.
    let k = run(&KitCase::new(KIT3, "A,A,B", &["alice=creator:A,B"]));
    assert_eq!(
        extras(&k),
        [
            (0, "A".into(), "B".into()),
            (1, "A".into(), "B".into()),
            (2, "B".into(), "A".into())
        ]
    );
    // The hot seat @1 is A's child: A's place is never its store.
    let k = run(&KitCase::new(
        "wsh(or_d(multi(2,@0,@2,@3),and_v(v:pkh(@1),older(144))))",
        "A,K,B,C",
        &["alice=creator:A,B,C"],
    )
    .hot(Some(1), "A", 0, "K"));
    assert_eq!(
        extras(&k),
        [
            (0, "A".into(), "B".into()),
            (1, "A".into(), "B".into()),
            (2, "B".into(), "C".into()),
            (3, "C".into(), "A".into())
        ]
    );
}

/// Spec §5c L3129: on a card with one seed, the hot seat's counted as its
/// parent's, each extra plate goes to a place of its own.
#[test]
fn m10a_c1_placement_one_seed() {
    let k = run(&KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(144))))",
        "A,K",
        &["alice=creator:A"],
    )
    .hot(Some(1), "A", 0, "K"));
    assert_eq!(
        extras(&k),
        [(0, "A".into(), "own".into()), (1, "A".into(), "own".into())]
    );
}

/// Spec §5c L3135: the extra plate's label carries the set id and, since
/// journeys r8 R8-6 (errata E58 Part C), its seat's seat check: the library
/// prints it when every seat has a key, and the label alone, given none,
/// stays the set id's.
#[test]
fn m10a_c1_label_text() {
    let k = run(&t3(&["alice=creator:A,B,H"]));
    assert_eq!(
        k.extras[0].label(KIT_SET_ID, None),
        format!("extra plate, set {KIT_SET_ID}, seat @0, seed A: keep away from seed A")
    );
    assert_eq!(
        k.extras[0].label(KIT_SET_ID, Some("sc:1111-2222")),
        format!(
            "extra plate, set {KIT_SET_ID}, seat @0, seed A, sc:1111-2222: keep away from seed A"
        )
    );
    let head = format!("extra plate, set {KIT_SET_ID}, seat @2, seed ");
    assert!(
        k.prints.iter().any(|l| l.starts_with(&head)),
        "{:?}",
        k.prints
    );
}

/// Spec §5c L3137: where each extra plate is stored.
#[test]
fn m10a_c1_placement_print() {
    let k = run(&t3(&["alice=creator:A,B,H"]));
    assert_has(
        &k.prints,
        "extra mk1 plate for seat @0 (seed A): store it with the creator's copy of seed B's ms1 plate, never with seed A's; if seed A's ms1 plate or its passphrase is lost, the other seeds find every address only with this plate",
    );
}

/// Spec §5c L3141: the one-seed placement print.
#[test]
fn m10a_c1_placement_print_one_seed() {
    let k = run(&KitCase::new("wsh(pk(@0))", "A", &["alice=creator:A"]));
    assert_has(
        &k.prints,
        "extra mk1 plate for seat @0 (seed A): store it at a place of its own, away from seed A's ms1 plate",
    );
}

/// Spec §5c L3143: the total counts the extras apart.
#[test]
fn m10a_c1_total_print() {
    let k = run(&t3(&["alice=creator:A,B,H", "bob=heir:H"]));
    assert_eq!(k.total_line(), "2 kit mk1 plates + 3 extra plates");
    assert_has(&k.prints, "2 kit mk1 plates + 3 extra plates");
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    assert_eq!(k.total_line(), "3 kit mk1 plates + 0 extra plates");
}

/// Spec §5c L3144: the creator's kit note for a lost ms1 plate.
#[test]
fn m10a_c1_creator_kitnote() {
    let k = run(&t3(&["alice=creator:A,B,H", "bob=heir:H"]));
    assert_has(&kit(&k, "alice").notes, EXTRA_PLATES_NOTE);
    assert_eq!(
        EXTRA_PLATES_NOTE,
        "if an ms1 plate is lost, give the extra plate of every seat its seed fills to `--keys`"
    );
    assert!(!has(&kit(&k, "bob").notes, EXTRA_PLATES_NOTE));
    assert!(!has(
        &kit(&run(&t3(&["alice=creator:A,B", "bob=heir:H"])), "alice").notes,
        EXTRA_PLATES_NOTE
    ));
}

/// Spec §5c L3146: one line per seed naming each of its seats and that
/// seat's place.
#[test]
fn m10a_c1_creator_kitnote_per_seed_places() {
    let k = run(&KitCase::new(
        "wsh(multi(2,@0,@1,@2,@3))",
        "A,B,A,C",
        &["alice=creator:A,B,C"],
    ));
    let notes = &kit(&k, "alice").notes;
    let i = notes.iter().position(|n| n == EXTRA_PLATES_NOTE).unwrap();
    assert_eq!(
        notes[i + 1..i + 4],
        [
            "seed A: @0's with B, @2's with C".to_owned(),
            "seed B: @1's with A".to_owned(),
            "seed C: @3's with A".to_owned(),
        ]
    );
}

/// Spec §5c L3167: minted whenever the creator lists every seed, whatever
/// the paths: they depend on the `--role` inputs only.
#[test]
fn m10a_c1_scope_role_inputs_only() {
    // A 3-of-3 tolerates no seat's loss; the extras are still minted.
    for t in [
        KIT3,
        "wsh(multi(3,@0,@1,@2))",
        "wsh(sortedmulti(1,@0,@1,@2))",
    ] {
        let k = run(&KitCase::new(t, "A,B,H", &["alice=creator:A,B,H"]));
        assert_eq!(
            extras(&k),
            [
                (0, "A".into(), "B".into()),
                (1, "B".into(), "H".into()),
                (2, "H".into(), "A".into())
            ],
            "{t}"
        );
    }
}

/// Spec §5c L3173: no extra plate when the creator does not list every
/// seed; the kit that lists the missing seed holds every seat's xpub.
#[test]
fn m10a_c1_none_when_creator_omits() {
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    assert!(k.extras.is_empty());
    assert!(kit(&k, "bob").restores_every_member(3));
    assert!(!k.prints.iter().any(|p| p.starts_with("extra ")));
}

/// Spec §5c L3177: a fully keyed card mints no extra plate and prints so.
#[test]
fn m10a_c1_fully_keyed_no_extras() {
    let mut c = t3(&["alice=creator:A,B,H"]);
    c.keyed = vec![0, 1, 2];
    let k = run(&c);
    assert!(k.extras.is_empty());
    assert_has(&k.prints, EVERY_XPUB);
    assert_eq!(EVERY_XPUB, "this card carries every xpub: no extra plate");
}

/// Spec §5c L3184: a partially keyed card mints extras for its unkeyed
/// seats only, and prints so.
#[test]
fn m10a_c1_partially_keyed_extras() {
    let mut c = KitCase::new(KIT3, "A,B,C", &["alice=creator:A,B,C"]);
    c.keyed = vec![0];
    let k = run(&c);
    assert_eq!(k.extras.iter().map(|x| x.seat).collect::<Vec<_>>(), [1, 2]);
    assert_has(
        &k.prints,
        "this card carries the xpubs of seat @0: extra plates for seats @1, @2 only",
    );
    assert!(!has(&k.prints, EVERY_XPUB));
}

/// Spec §5c L3312: losing one participant's seed is survivable exactly when
/// some path needs no key of it and every seat of it keeps its xpub
/// outside it.
#[test]
fn m10a_c1_survivable_rule() {
    let lose = |case: &KitCase, kit: &str, l: u8| {
        let k = run(case);
        case.with_card(|card| k.survivable(card, kit, SeedRef::letter(l)))
            .unwrap()
    };
    let only = KitCase::new(KIT3, "A,B,C", &["alice=creator:A,B,C"]);
    assert!(lose(&only, "alice", C), "the extra plate of @2 survives");
    // Without the extras, nothing outside ms1 C carries @2's xpub.
    let mut k = run(&only);
    k.extras.clear();
    assert!(
        !only
            .with_card(|card| k.survivable(card, "alice", SeedRef::letter(C)))
            .unwrap()
    );
    // No path without C.
    let all = KitCase::new("wsh(multi(3,@0,@1,@2))", "A,B,C", &["alice=creator:A,B,C"]);
    assert!(!lose(&all, "alice", C));
    // Another kit's mk1 plate; another kit's copy of the seed.
    let split = t3(&["alice=creator:A,B", "bob=heir:H"]);
    assert!(lose(&split, "bob", H));
    let copy = t3(&["alice=creator:A,B,H", "bob=heir:H"]);
    assert!(lose(&copy, "bob", H));
    // A Pubkeys TLV that keys the seat.
    let mut keyed = KitCase::new(KIT3, "A,B,C", &["alice=creator:A,B,C"]);
    keyed.keyed = vec![0, 1, 2];
    assert!(lose(&keyed, "alice", A));
    // RB (spec `e69c7f1`, E29 with r44 M-2): a path is some signer path
    // satisfied by the other seeds' seats by the counting reading (v
    // finite), never by enumerating them: the 20-seat `multi(10,…)` whose
    // signer paths the build refused to list survives the loss of seed A
    // (its other seats hold 13 of the 20 keys) and of H (the multi needs no
    // key of H).
    let big = big_multi_heir();
    assert!(lose(&big, "alice", A));
    assert!(lose(&big, "bob", H));
    // With `--same-seed`, `multi(2,@0,@1,@2)` with @0 and @1 of seed A
    // does not survive A's loss; B's loss it survives.
    let same = KitCase::new(KIT3, "A,A,B", &["alice=creator:A,B"]);
    assert!(!lose(&same, "alice", A));
    assert!(lose(&same, "alice", B));
}

/// Spec §5c L4805 (r44 M-2): with `--same-seed`, `multi(2,@0,@1,@2)` with
/// @0 and @1 of seed A does not survive A's loss (library level, a given
/// `Ctx`).
#[test]
fn m10a_c1_vec_same_seed_multi2_not_survivable() {
    let j = committed("m10a_c1_vec_same_seed_multi2_not_survivable");
    manifest_traces(
        "m10a_c1_vec_same_seed_multi2_not_survivable",
        "m10a_c1_vec_same_seed_multi2_not_survivable",
    );
    let case = KitCase::from_json(&j["case"]).unwrap();
    assert_eq!(case.template, KIT3);
    assert_eq!(case.letters, ["A", "A", "B"]);
    let k = run(&case);
    let losses = j["losses"].as_array().unwrap();
    assert_eq!(losses.len(), 2);
    for l in losses {
        let letter = l["seed"].as_str().unwrap().as_bytes()[0] - b'A';
        let got = case
            .with_card(|card| k.survivable(card, "alice", SeedRef::letter(letter)))
            .unwrap();
        assert_eq!(serde_json::json!(got), l["survivable"], "{l}");
    }
    assert_eq!(losses[0]["seed"], "A");
    assert_eq!(losses[0]["survivable"], false);
    assert_eq!(losses[1]["seed"], "B");
    assert_eq!(losses[1]["survivable"], true);
}

/// Spec §5c L3299: `creator:A,B,H` mints three extras: @0 with B, @1 with
/// H, @2 with A.
#[test]
#[allow(non_snake_case)] // the TRACE row name, exactly
fn m10a_c1_vec_creator_ABH() {
    let j = replay_cases("m10a_c1_vec_creator_ABH");
    let o = &j["cases"][0]["outcome"];
    assert_eq!(
        o["extras"],
        serde_json::json!([
            {"seat": 0, "seed": "A", "place": "B"},
            {"seat": 1, "seed": "B", "place": "H"},
            {"seat": 2, "seed": "H", "place": "A"},
        ])
    );
    assert_eq!(o["total"], "2 kit mk1 plates + 3 extra plates");
    assert_eq!(o["kits"][0]["mk1"], serde_json::json!([]));
}

/// Spec §5c L3304: creator only, and the recovery with @2's extra plate.
#[test]
fn m10a_c1_vec_creator_only_2of3() {
    let j = replay_cases("m10a_c1_vec_creator_only_2of3");
    let o = &j["cases"][0]["outcome"];
    assert_eq!(o["total"], "0 kit mk1 plates + 3 extra plates");
    assert_eq!(
        o["extras"],
        serde_json::json!([
            {"seat": 0, "seed": "A", "place": "B"},
            {"seat": 1, "seed": "B", "place": "C"},
            {"seat": 2, "seed": "C", "place": "A"},
        ])
    );
    assert!(
        o["prints"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(kits::ONLY_CREATOR_KIT))
    );
    let r = &j["recovery"];
    assert_eq!(r["missing"], serde_json::json!([]));
    let case = mr_codec::corpus_m10a::SeatCase::from_json(&r["case"]).unwrap();
    let s = case.run().unwrap();
    assert!(
        s.missing().is_empty(),
        "every seat is filled: every member derives"
    );
    assert_eq!(
        serde_json::json!(
            s.seats
                .iter()
                .map(|f| f.as_ref().unwrap().filler.text())
                .collect::<Vec<_>>()
        ),
        r["fillers"]
    );
}

/// Spec §5c L3187 (r32 I-1): keyed for `@0` only.
#[test]
fn m10a_c1_vec_partial_keyed() {
    let j = replay_cases("m10a_c1_vec_partial_keyed");
    let o = &j["cases"][0]["outcome"];
    assert_eq!(o["total"], "0 kit mk1 plates + 2 extra plates");
    assert_eq!(o["extras"].as_array().unwrap().len(), 2);
    assert!(
        !o["prints"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(EVERY_XPUB))
    );
}

// ---- the hot-child parent and the no-cold-owner-key warning -------------------

/// Spec §1a L1237: a hot-child parent that an heir lists, or that no role
/// lists, is refused.
#[test]
fn m10a_hot_parent_heir_or_unlisted_refused() {
    assert!(matches!(
        KitCase::new(
            KIT_R22I2,
            "K,A,B,C,H",
            &["alice=creator:A,B,C,H", "bob=heir:H"]
        )
        .hot(Some(0), "H", 0, "K")
        .run(),
        Err(Error::HotParentHeir { .. })
    ));
    assert!(matches!(
        oh_hot(&["alice=creator:H"]).run(),
        Err(Error::HotParentUnlisted('A'))
    ));
}

/// Spec §5c L4255: the reason, with and without `--hot`.
#[test]
fn m10a_hot_parent_heir_listed_refused_reason() {
    assert_eq!(
        refusal(
            &KitCase::new(
                KIT_R22I2,
                "K,A,B,C,H",
                &["alice=creator:A,B,C,H", "bob=heir:H"]
            )
            .hot(Some(0), "H", 0, "K")
        ),
        "heir bob lists seed H, the hot child's parent: that heir would hold the hot path through the parent"
    );
    assert_eq!(
        refusal(&t3(&["alice=creator:A,B,H", "bob=heir:H"]).hot(None, "H", 0, "K")),
        "heir bob lists seed H, the hot child's parent: seed H would be a BIP-85 root in an heir's kit, which holds the cheap hot wallet today (§1a)"
    );
}

/// Spec §1a L1238: a warning for a parent that alone satisfies a cold
/// single-key path.
#[test]
fn m10a_hot_parent_single_key_path_warn() {
    let w = "seed A is a single-sig cold key and a BIP-85 root: the `mr1` specification (§1a) advises against it";
    assert_has(&run(&r21(&["alice=creator:A", "bob=heir:H"])).warnings, w);
    // A in a quorum only: no warning.
    let k = run(&KitCase::new(
        "wsh(or_d(multi(2,@0,@2,@3),and_v(v:pkh(@1),older(144))))",
        "A,K,B,C",
        &["alice=creator:A,B,C"],
    )
    .hot(Some(1), "A", 0, "K"));
    assert!(!has(&k.warnings, w));
    // A parent that fills no seat: no warning.
    assert!(!has(
        &run(&oh_hot(&["alice=creator:A,H", "bob=heir:H"])).warnings,
        w
    ));
}

/// Spec §5c L3238: the warning's text.
#[test]
fn m10a_hot_parent_single_sig_root_warn() {
    let k = run(&r21f(&["alice=creator:A", "bob=heir:H,hot"]));
    assert_eq!(
        k.warnings
            .iter()
            .filter(|w| w.contains("BIP-85 root"))
            .collect::<Vec<_>>(),
        [
            "seed A is a single-sig cold key and a BIP-85 root: the `mr1` specification (§1a) advises against it"
        ]
    );
    // RB (spec `e69c7f1`, E29 with r43 M-8, r44 M-4): it fires when v({σ})
    // is finite for a seat σ of the parent's seed other than the hot seat,
    // by the counting reading. A `multi(1,…)` is satisfied by one key.
    let w = "seed A is a single-sig cold key and a BIP-85 root: the `mr1` specification (§1a) advises against it";
    let m1 = KitCase::new(
        "tr(UNSPENDABLE(liana),{multi_a(1,@0,@1),{pk(@2),and_v(v:pk(@3),after(1260000))}})",
        "A,B,K,H",
        &["alice=creator:A,B", "bob=heir:H"],
    )
    .hot(Some(2), "A", 0, "K");
    assert_has(&run(&m1).warnings, w);
    // Never by enumerating signer paths: beside a `multi_a(10,…)` of 20
    // seats (which the build refused to list), seed A's `pk(@0)` warns, and
    // A only inside that multi does not.
    let keys: Vec<String> = (2..=21).map(|i| format!("@{i}")).collect();
    let letters = |first: &str| {
        let mut l = vec![first.to_owned(), "K".to_owned()];
        l.extend((2..=21).map(|i| ["B", "C"][i % 2].to_owned()));
        l
    };
    let mut big = KitCase::new(
        &format!(
            "tr(UNSPENDABLE(liana),{{pk(@0),{{pk(@1),multi_a(10,{})}}}})",
            keys.join(",")
        ),
        "A",
        &["alice=creator:A,B,C"],
    )
    .hot(Some(1), "A", 0, "K");
    big.letters = letters("A");
    assert_has(&run(&big).warnings, w);
    big.letters = letters("B");
    big.letters[2] = "A".into();
    assert!(!has(&run(&big).warnings, w), "{:?}", run(&big).warnings);
}

/// Spec §5c L4261: a co-signer that lists the parent.
#[test]
fn m10a_hot_parent_cosigner_warn() {
    let k = run(&r21(&["alice=creator:H", "carol=cosigner:A"]));
    assert_has(
        &k.warnings,
        "co-signer carol holds seed A, the hot child's parent, and so the hot path and the cheap hot wallet",
    );
}

/// Spec §5c L4310: per row with the hot path on, no owner-cold path open at
/// once warns; a row with the hot path off is not tested.
#[test]
fn m10a_hot_no_cold_owner_key_warn() {
    let k = run(&oh_hot(&["alice=creator:A,H", "bob=heir:H"]));
    assert!(
        k.warnings
            .iter()
            .any(|w| w.starts_with("at slot 0 no cold owner key can spend"))
    );
    assert_has(&k.warnings, NO_COLD_OWNER_KEY);
    // Slot 1 switches the hot branch off: only slot 0 is tested.
    let mut c = oh_hot(&["alice=creator:A,H", "bob=heir:H"]);
    c.rows = vec!["off keep".into()];
    let k = run(&c);
    let slots: Vec<&String> = k
        .warnings
        .iter()
        .filter(|w| w.contains("no cold owner key can spend"))
        .collect();
    assert_eq!(slots.len(), 1, "{slots:?}");
    assert_has(&k.warnings, NO_COLD_OWNER_KEY);
    // The creator's cold key @0 spends at once: no warning.
    let k = run(&KitCase::new(
        KIT_OR_D_THRESH,
        "A,K,C",
        &["alice=creator:A", "carol=cosigner:C"],
    )
    .hot(Some(1), "A", 0, "K"));
    assert!(
        !k.warnings
            .iter()
            .any(|w| w.contains("cold owner key") || w.contains("cold path"))
    );
    // The cold owner key only in a quorum with a co-signer: warns.
    let k = run(&KitCase::new(
        KIT_OR_D_THRESH,
        "K,B,C",
        &["alice=creator:A,B", "carol=cosigner:C"],
    )
    .hot(Some(0), "A", 0, "K"));
    assert_has(&k.warnings, NO_COLD_OWNER_KEY);
    // No hot seat: no test.
    assert!(!has(
        &run(&t3(&["alice=creator:A,B,H"])).warnings,
        NO_COLD_OWNER_KEY
    ));
    // RB (spec `e69c7f1`, r44 M-4): a row has an owner-cold path when v of
    // the owner-cold seats is finite (at 600 s), one open at once when v =
    // 0, by the counting reading, never by enumerating signer paths: the
    // owner's `multi_a(10,…)` of 20 seats (which the build refused to list)
    // spends at once; with a co-signer on 11 of them it cannot.
    let keys: Vec<String> = (1..=20).map(|i| format!("@{i}")).collect();
    let big = |cosigned: usize| {
        let mut c = KitCase::new(
            &format!(
                "tr(UNSPENDABLE(liana),{{pk(@0),multi_a(10,{})}})",
                keys.join(",")
            ),
            "K",
            &["alice=creator:A,B", "carol=cosigner:C"],
        )
        .hot(Some(0), "A", 0, "K");
        c.letters
            .extend((1..=20).map(|i| if i <= cosigned { "C" } else { "B" }.to_owned()));
        c
    };
    assert!(!has(&run(&big(10)).warnings, NO_COLD_OWNER_KEY));
    assert_has(&run(&big(11)).warnings, NO_COLD_OWNER_KEY);
    // A cold multi satisfied by the owner's keys, never split: A, B and D
    // spend through thresh(2, multi(2,A,B,C), D) at once, although the
    // multi's union needs co-signer C.
    let k = run(&KitCase::new(
        "wsh(or_d(pk(@0),thresh(2,multi(2,@1,@2,@3),a:pk(@4))))",
        "K,A,B,C,D",
        &["alice=creator:A,B,D", "carol=cosigner:C"],
    )
    .hot(Some(0), "A", 0, "K"));
    assert!(!has(&k.warnings, NO_COLD_OWNER_KEY), "{:?}", k.warnings);
}

/// Spec §5c L4324: the warning's text.
#[test]
fn m10a_hot_no_cold_owner_key_text() {
    let k = run(&oh_hot(&["alice=creator:A,H", "bob=heir:H"]));
    assert_eq!(
        k.warnings
            .iter()
            .filter(|w| w.contains("cold owner key"))
            .collect::<Vec<_>>(),
        [
            "at slot 0 no cold owner key can spend: if the hot device is lost, your only recovery for deposits there is racing the thief with the hot key re-derived from seed A to a plain cold single-sig wallet of yours",
            "this set has no cold owner key",
        ]
    );
}

/// Spec §5c L4331: the softer warning when every owner-cold path is locked.
#[test]
fn m10a_hot_cold_path_locked_text() {
    let k = run(&KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4032))))",
        "K,B",
        &["alice=creator:A,B"],
    )
    .hot(Some(0), "A", 0, "K"));
    assert_has(
        &k.warnings,
        "at slot 0 your cold path opens 4,032 blocks (25 to 31 days) after each deposit: if the hot device is lost, deposits there younger than that can only be raced for",
    );
    assert!(!has(&k.warnings, NO_COLD_OWNER_KEY));
    // RB (spec `e69c7f1`, r43 M-10, M-2): the path that opens first, by its
    // binding lock at 600 s (§6's counting reading): of two cold paths, the
    // 1,000-block one; a time wait as a duration.
    let k = run(&KitCase::new(
        "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(4032)),and_v(v:pkh(@2),older(1000)))))",
        "K,B,C",
        &["alice=creator:A,B,C"],
    )
    .hot(Some(0), "A", 0, "K"));
    assert_has(
        &k.warnings,
        "at slot 0 your cold path opens 1,000 blocks (6 to 8 days) after each deposit: if the hot device is lost, deposits there younger than that can only be raced for",
    );
    let k = run(&KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(4196304))))",
        "K,B",
        &["alice=creator:A,B"],
    )
    .hot(Some(0), "A", 0, "K"));
    assert!(
        k.warnings
            .iter()
            .any(|w| w.starts_with("at slot 0 your cold path opens ")
                && w.contains(" after each deposit")
                && !w.contains("blocks")),
        "{:?}",
        k.warnings
    );
    let c = KitCase::new(KIT_OWNER_HEIR, "K,B", &["alice=creator:A,B"]).hot(Some(0), "A", 0, "K");
    let k = run(&c);
    let date = block_band(1_260_000, c.ctx().unwrap().tip);
    assert_has(
        &k.warnings,
        &format!(
            "at slot 0 your cold path opens at {date}: if the hot device is lost, deposits there younger than that can only be raced for"
        ),
    );
}

/// Spec §5c L4341 (r27 M-1, r28 M-3).
#[test]
fn m10a_hot_vec_no_cold_owner_key() {
    let j = replay_cases("m10a_hot_vec_no_cold_owner_key");
    let w = |i: usize| {
        j["cases"][i]["outcome"]["warnings"]
            .as_array()
            .unwrap()
            .clone()
    };
    assert!(w(0).contains(&serde_json::json!(NO_COLD_OWNER_KEY)));
    assert_eq!(
        j["cases"][0]["outcome"]["extras"],
        serde_json::json!([
            {"seat": 0, "seed": "A", "place": "H"},
            {"seat": 1, "seed": "H", "place": "A"},
        ])
    );
    assert!(
        !w(1)
            .iter()
            .any(|x| x.as_str().unwrap().contains("cold owner key"))
    );
    assert!(w(2).contains(&serde_json::json!(NO_COLD_OWNER_KEY)));
}

/// Spec §5c L4303: child 24/0 of A has letter A, the parent's own: i = 1,
/// map K,H, entry `A/24/1:86:0`; `creator:H` is refused.
#[test]
fn m10a_hot_vec_parent_own_letter() {
    let j = replay_cases("m10a_hot_vec_parent_own_letter");
    let s = &j["search"];
    assert_eq!(s["child_0_letter"], "A");
    assert_eq!(s["index"], 1);
    assert_eq!(s["seat_map"], serde_json::json!(["K", "H"]));
    assert_eq!(s["entry"], "A/24/1:86:0");
    // Independent: the fixture's child letters (m10a_common, Python oracle).
    assert_eq!(A_C0A_C1K, "A214");
    assert_eq!(
        j["cases"][1]["outcome"]["refusal"],
        "no kit holds seed A, the hot child's parent: add it to the role that keeps it, as `--role NAME=creator:A`"
    );
    assert!(j["cases"][0]["outcome"]["kits"].is_array());
}

// ---- kit notes and prints -----------------------------------------------------

/// Spec §5c L2856: every kit note carries the block table.
#[test]
fn m10a_kitnote_block_table() {
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]));
    let table = seeds::block_table();
    assert!(!table.is_empty());
    for kit in &k.kits {
        for line in &table {
            assert_has(&kit.notes, line);
        }
    }
}

/// Spec §5c L3233: a kit's notes name the bundle entries it cannot restore.
#[test]
fn m10a_kitnote_cannot_restore() {
    let mut c = r21(&["alice=creator:A,L", "bob=heir:H"]);
    c.bundle.push("L:84:0".into());
    let k = run(&c);
    let bob: Vec<&String> = kit(&k, "bob")
        .notes
        .iter()
        .filter(|n| n.contains("not restorable from this kit"))
        .collect();
    assert_eq!(bob.len(), 2, "{bob:?}");
    assert!(
        !kit(&k, "alice")
            .notes
            .iter()
            .any(|n| n.contains("not restorable from this kit"))
    );
}

/// Spec §7 `create` L5119: the cheap hot wallet note.
#[test]
fn m10a_kitnote_cheap_wallet_not_restorable() {
    // The rerun fires for Bob here: the clause "or list the hot child …
    // today" is dropped, so the note suggests nothing and names no flag.
    let k = run(&r21(&["alice=creator:A", "bob=heir:H"]));
    assert_has(
        &kit(&k, "bob").notes,
        "the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0",
    );
    // Where the rerun passes, the clause stays, with slot 0's opening
    // when the slot list is empty.
    let c = after13(&["alice=creator:A", "bob=heir:H"]);
    let date = hot_branch_date(&c);
    let k = run(&c);
    assert_has(
        &kit(&k, "bob").notes,
        &format!(
            "the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing, or list the hot child in this kit's role (`bob=heir:H,hot`), which puts child 24/0's own ms1 plate here and spends the hot path at slot 0 from {date} for a deposit at tip 1,250,000 (every deposit to this epoch's slot 0 from then), and this wallet today; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0"
        ),
    );
    // With the slot list non-empty (a row s ≥ 1 opens the hot path).
    let mut c = hot_leaf(
        "and_v(v:pk(@1),older(5000))",
        &["alice=creator:A", "bob=heir:H"],
    );
    c.rows = vec!["keep open keep".into()];
    assert_has(
        &kit(&run(&c), "bob").notes,
        "the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing, or list the hot child in this kit's role (`bob=heir:H,hot`), which puts child 24/0's own ms1 plate here and spends the hot path at slot 1, every deposit there, and this wallet today; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0",
    );
    // RC (E35; R0 r1 I-2 and r2 n-2), (5): in `upgrade` with the hot branch
    // open at (0, 0), the clause carries the lead, in a co-signer's kit
    // (a kit with the suggestion; helpers and some heirs omit it). Bob's
    // `hot` fires `upgrade`'s epoch-0 rerun, so the run carries the flag
    // (r39 I-1, M13b).
    let mut c = with_flag(after13(&[
        "alice=creator:A",
        "bob=heir:H,hot",
        "carol=cosigner:H",
    ]));
    c.template = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1260000)),and_v(v:pk(@2),after(1300000))}})".into();
    c.verb = "upgrade".into();
    c.tip_height = 1_280_000;
    // Re-pinned for journeys r8 J6 §4 (errata E58 Part C): here bob's role
    // lists `hot`, so the wallet has an heir path through bob's kit, which
    // holds the child, and carol's note names it, with no "has no heir path"
    // and no "or list the hot child …" clause.
    assert_has(
        &kit(&run(&c), "carol").notes,
        "the cheap hot wallet A/24/0:86:0 is not restorable from this kit (heir bob's kit holds child 24/0's ms1 plate and restores it): keep in it only what you accept losing; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0",
    );
    let k = run(&r21(&["alice=creator:A", "bob=heir:H"]));
    assert!(
        !kit(&k, "alice")
            .notes
            .iter()
            .any(|n| n.contains("cheap hot wallet"))
    );
    let k = run(&r21f(&["alice=creator:A", "bob=heir:H,hot"]));
    assert!(
        !kit(&k, "bob")
            .notes
            .iter()
            .any(|n| n.starts_with("the cheap hot wallet"))
    );
}

/// Spec §3 L1952: every kit records the card digest, with the set id.
#[test]
fn m10a_kitnote_digest() {
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]));
    for kit in &k.kits {
        assert_eq!(kit.notes[0], format!("set id {KIT_SET_ID}"));
        assert_eq!(
            kit.notes[1],
            format!("card digest {KIT_DIGEST}: this kit must hold the engraving with this digest")
        );
    }
}

/// Spec §5c L2878: for every ms1 plate of every kit, the letter label.
#[test]
fn m10a_kitnote_engrave_letter_label() {
    let k = run(&r21f(&["alice=creator:A", "bob=heir:H,hot"]));
    let labels: Vec<&String> = k
        .prints
        .iter()
        .filter(|p| p.contains("engrave letter"))
        .collect();
    assert_eq!(
        labels,
        [
            "kit alice, ms1 plate of seed A: engrave letter A as a plain label next to this ms1 plate",
            "kit bob, ms1 plate of seed H: engrave letter H as a plain label next to this ms1 plate",
            "kit bob, ms1 plate of hot child 24/0 of seed A: engrave letter K as a plain label next to this ms1 plate",
        ]
    );
}

/// Spec §7 `create` L5128: a lettered or `held` entry on a seed that fills
/// a cold seat.
#[test]
fn m10a_kitnote_entry_no_heir_path() {
    let mut c = t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]);
    c.bundle = vec!["A:84:0".into(), "held:86:0".into()];
    let k = run(&c);
    assert_has(
        &kit(&k, "bob").notes,
        "A:84:0: not restorable from this kit: this account has no heir path",
    );
    assert!(
        !kit(&k, "bob")
            .notes
            .iter()
            .any(|n| n.starts_with("held:86:0"))
    );
    assert_has(
        &kit(&k, "carol").notes,
        "held:86:0: not restorable from this kit: this account has no heir path",
    );
    assert!(
        !kit(&k, "alice")
            .notes
            .iter()
            .any(|n| n.starts_with("A:84:0"))
    );
}

/// Spec §7 `create` L5130: an entry on a seed that fills no seat.
#[test]
fn m10a_kitnote_entry_seatless_seed() {
    let mut c = t3(&["alice=creator:A,B,H,L", "bob=heir:H"]);
    c.bundle = vec!["L:84:0".into()];
    let k = run(&c);
    assert_has(
        &kit(&k, "bob").notes,
        "L:84:0: not restorable from this kit: add seed L's ms1 plate to this kit's role if it should be",
    );
}

/// The lines after the refuges block (W-14 stage 2): the block opens "this
/// card holds " and ends right before the first of AT52 and AT73 here (no
/// card prints AT72).
fn after_refuges(rest: &[String]) -> &[String] {
    assert!(
        rest.first()
            .is_some_and(|l| l.starts_with("this card holds ")),
        "the refuges block follows the block table: {rest:#?}"
    );
    let end = rest
        .iter()
        .position(|l| {
            l.starts_with("If any plate or signer of yours is lost or stolen")
                || l.contains("'s journal is kept with ")
        })
        .expect("AT52 or AT73 after the block");
    &rest[end..]
}

/// Spec §5c L3101: the spend-today kit note's text.
#[test]
fn m10a_kitnote_heir_spends_today() {
    let mut c = KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
        "A,H",
        &["alice=creator:A,H", "bob=heir:H"],
    );
    c.rows = vec!["keep open".into(), "keep off".into(), "keep open".into()];
    let k = run(&c);
    assert_has(
        &kit(&k, "bob").notes,
        "as of tip 900,000, this kit spends deposits at slots 1, 3 today",
    );
    // Its slots come from the 660 s test, "within" closed.
    let mut c = KitCase::new(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(5000))))",
        "A,H",
        &["alice=creator:A,H", "bob=heir:H"],
    );
    c.rows = vec![
        "keep set-wait:2017".into(),
        "keep set-wait:2016".into(),
        "keep open".into(),
    ];
    let k = run(&c);
    assert_has(
        &kit(&k, "bob").notes,
        "as of tip 900,000, this kit spends deposits at slots 2, 3 today",
    );
}

/// Spec §5c L3107: the `hot` listing note.
#[test]
fn m10a_kitnote_hot_spends_today() {
    // The rerun fires on this card: the kit is issued under
    // `--heir-holds-hot-path` (owner ruling 2026-09-29).
    let k = run(&r21f(&["alice=creator:A", "bob=heir:H,hot"]));
    assert_has(
        &kit(&k, "bob").notes,
        "this kit's hot child spends the hot path at slot 0, every deposit there, and the cheap hot wallet today",
    );
    assert!(
        !kit(&k, "alice")
            .notes
            .iter()
            .any(|n| n.starts_with("this kit's hot child"))
    );
    // A row s ≥ 1 that opens the hot path: the slot list names it.
    let mut c = hot_leaf(
        "and_v(v:pk(@1),older(5000))",
        &["alice=creator:A", "bob=heir:H,hot"],
    );
    c.rows = vec!["keep open keep".into()];
    let k = run(&c);
    assert_has(
        &kit(&k, "bob").notes,
        "this kit's hot child spends the hot path at slot 1, every deposit there, and the cheap hot wallet today",
    );
}

fn spanish_card(kept: bool, f: impl FnOnce(&Kits, usize, SeedLanguage)) {
    let a = test_words(A, "a");
    let b = test_words(B, "b");
    let opts = SeedOptions {
        accept_seed_language: BTreeSet::from([3]),
        ..SeedOptions::default()
    };
    let set = read_seeds(&[&a, &b, ES_WORDS], &opts).unwrap();
    let es = set
        .seeds
        .iter()
        .find(|s| s.language() == SeedLanguage::Spanish)
        .unwrap();
    let (pos, letter) = (es.position(), es.letter());
    assert_eq!(
        letter, 15,
        "Trezor spanish[23]'s entropy starts f5: letter P"
    );
    let e = ev(KIT3);
    let mut card = KitCard::new(&e, hot_ctx(), &[A, B, letter], mr_codec::Network::Testnet);
    card.seeds = Some(&set);
    if kept {
        card.seed_language_kept.insert(pos);
    }
    let roles: Vec<_> = ["alice=creator:A,B,P", "bob=heir:P", "carol=helper"]
        .iter()
        .map(|r| kits::parse_role(r).unwrap())
        .collect();
    let k = kits::build_kits(&card, &roles).unwrap();
    let lines = seeds::letter_lines(es);
    for name in ["alice", "bob"] {
        for l in &lines {
            assert_has(&kit(&k, name).notes, l);
        }
    }
    f(&k, pos, SeedLanguage::Spanish);
}

/// Spec §5c L2814: a non-English seed's letter, word 1, index range and the
/// block's 128 words in its list, in the notes of every kit holding it.
#[test]
fn m10a_kitnote_letter_non_english_block() {
    spanish_card(false, |k, _, _| {
        let bob = &kit(k, "bob").notes;
        let line = bob
            .iter()
            .find(|n| n.starts_with("letter P: word 1 "))
            .unwrap();
        assert!(
            line.ends_with("indexes 1920–2047 of the Spanish list"),
            "{line}"
        );
        let words = &bob[bob.iter().position(|n| n == line).unwrap() + 1];
        assert_eq!(words.split(' ').count(), 128);
        assert_eq!(
            words.split(' ').next(),
            Some(SeedLanguage::Spanish.words()[1920])
        );
        assert!(
            !kit(k, "carol")
                .notes
                .iter()
                .any(|n| n.starts_with("letter P"))
        );
    });
}

/// Spec §1a L1070: a `0x00` plate kept with `--seed-language` gets the
/// command in the notes of every kit holding it.
#[test]
fn m10a_kitnote_seed_language_command() {
    // Spec PR 38 (r144 M-3): the note names the plate's letter.
    spanish_card(true, |k, _, lang| {
        let note = seeds::seed_language_kit_note(15, lang);
        assert_eq!(
            note,
            "give the plate of letter P as `--seeds - --seed-language N=spanish --accept-seed-language N` (at its seeds prompt, PLATE), N being its position in `--seeds`; without `--seed-language` `mr` derives another seed"
        );
        assert_has(&kit(k, "alice").notes, &note);
        assert_has(&kit(k, "bob").notes, &note);
        assert!(!has(&kit(k, "carol").notes, &note));
    });
    spanish_card(false, |k, _, lang| {
        assert!(!has(
            &kit(k, "bob").notes,
            &seeds::seed_language_kit_note(15, lang)
        ));
    });
}

/// Spec §1a L1119: the consent warning in every kit holding a non-English
/// seed.
#[test]
fn m10a_kitnote_seed_language_warning() {
    spanish_card(false, |k, pos, lang| {
        let w = seeds::consent_warning(pos, lang);
        assert_has(&kit(k, "alice").notes, &w);
        assert_has(&kit(k, "bob").notes, &w);
        assert!(!has(&kit(k, "carol").notes, &w));
    });
}

/// Spec §5c L3229: the total and the storage advice.
#[test]
fn m10a_kitnote_never_store_with_own_seed() {
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    assert_has(&k.prints, NEVER_STORE);
    assert_eq!(
        NEVER_STORE,
        "never store an mk1 plate with its own seed's ms1 plate: they burn together, and together they give an offline test of that seed's passphrase"
    );
    assert_has(&k.prints, "3 kit mk1 plates + 0 extra plates");
}

/// Spec §5c L4224: the parent's master fingerprint in the creator's kit
/// notes.
#[test]
fn m10a_kitnote_parent_fp() {
    let mut c = oh_hot(&["alice=creator:A,H", "bob=heir:H"]);
    c.hot.as_mut().unwrap().parent_fingerprint = Some("0a1b2c3d".into());
    let k = run(&c);
    let line = "seed A, with its passphrase, has master fingerprint 0a1b2c3d";
    assert_has(&kit(&k, "alice").notes, line);
    assert!(!has(&kit(&k, "bob").notes, line));
    assert!(!has(
        &kit(&run(&oh_hot(&["alice=creator:A,H", "bob=heir:H"])), "alice").notes,
        line
    ));
}

/// Spec §1a L1171: every kit holding a seed carries the passphrase-test
/// note, except with `--no-fingerprints`.
#[test]
fn m10a_kitnote_passphrase_test_warning() {
    let mut c = t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]);
    let k = run(&c);
    assert_has(&kit(&k, "alice").notes, PASSPHRASE_TEST_NOTE);
    assert_has(&kit(&k, "bob").notes, PASSPHRASE_TEST_NOTE);
    assert!(!has(&kit(&k, "carol").notes, PASSPHRASE_TEST_NOTE));
    c.card_fingerprints = false;
    let k = run(&c);
    assert!(
        k.kits
            .iter()
            .all(|kit| !has(&kit.notes, PASSPHRASE_TEST_NOTE))
    );
}

/// Spec §7 `create` L10422-10428: per row, the hand-out consents it needs.
#[test]
fn m10a_kitnote_row_handout_consents() {
    let mut c = KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B", "bob=heir:H"]);
    c.rows = vec!["add-wait:4320".into()];
    c.tip_height = 1_200_000;
    let k = run(&c);
    let a = &kit(&k, "alice").notes;
    assert_has(a, "slot 0: a hand-out needs no consent");
    assert_has(
        a,
        "slot 1: a hand-out needs `--lockup-slot`, which the card does not record",
    );
    assert!(!kit(&k, "bob").notes.iter().any(|n| n.contains("hand-out")));
}

/// Spec §5c L3212: a letter in two roles' lists.
#[test]
fn m10a_kitnote_seed_in_two_kits() {
    let k = run(&t3(&["alice=creator:A,B,H", "bob=heir:H"]));
    assert_has(
        &k.prints,
        "seed H is in two kits: each copy is a theft target",
    );
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    assert!(!k.prints.iter().any(|p| p.contains("two kits")));
}

/// The `create` lines that name a seed held in two kits, in order.
fn two_kits(k: &Kits) -> Vec<&str> {
    k.prints
        .iter()
        .filter(|p| p.contains("two kits"))
        .map(String::as_str)
        .collect()
}

/// Secret M/N B4 (architect 227-M-1): two roles listing `hot` put the hot
/// child's ms1 plate in two kits, and the theft line covers it. A warning,
/// so nothing is refused.
#[test]
fn mr_twokits_hot_child_two_kits() {
    let k = run(&r21f(&["alice=creator:A,hot", "bob=heir:H,hot"]));
    assert_eq!(
        two_kits(&k),
        ["hot child 24/0 is in two kits: each copy is a theft target"]
    );
    // One role listing `hot`: no line.
    let k = run(&r21f(&["alice=creator:A", "bob=heir:H,hot"]));
    assert!(two_kits(&k).is_empty(), "{:?}", k.prints);
}

/// Spec §5c L17024: on an unshared letter `B` and `B#<fp>` are one seed, so
/// the two-kits line prints.
#[test]
fn xr_s12_kits_two_kits_fp_spelling() {
    let k = run(&t3fp(&["alice=creator:A,B,H", "carol=cosigner:B#bb000002"]));
    assert_eq!(
        two_kits(&k),
        ["seed B is in two kits: each copy is a theft target"]
    );
}

/// The line spells the seed as the first role's list writes it.
#[test]
fn sec_twokits_first_list_spelling() {
    let k = run(&t3fp(&["alice=creator:A,B#bb000002,H", "carol=cosigner:B"]));
    assert_eq!(
        two_kits(&k),
        ["seed B#bb000002 is in two kits: each copy is a theft target"]
    );
}

/// One line per seed, however many roles list it and however they spell it.
#[test]
fn sec_twokits_one_line_per_seed() {
    let k = run(&t3fp(&[
        "alice=creator:A,B,H",
        "carol=cosigner:B#bb000002",
        "dave=cosigner:B#bb000002",
    ]));
    assert_eq!(
        two_kits(&k),
        ["seed B is in two kits: each copy is a theft target"]
    );
}

/// The extra-plate verify line leaves the plate's own seed out of the seeds
/// prompt however the creator's list spells it.
#[test]
fn sec_twokits_extra_plate_prompt_fp_spelling() {
    let k = run(&t3fp(&["alice=creator:A,B#bb000002,H", "carol=cosigner:B"]));
    let lines: Vec<&String> = k
        .prints
        .iter()
        .filter(|p| p.starts_with("for seed B: "))
        .collect();
    assert_eq!(lines.len(), 1, "{:#?}", k.prints);
    assert!(
        lines[0].contains("(at its seeds prompt, SEED_A,SEED_H)"),
        "{}",
        lines[0]
    );
}

/// One seed listed twice in one role is refused.
#[test]
fn xr_s12_kits_same_seed_twice_in_one_role() {
    assert_eq!(
        refusal(&t3fp(&["alice=creator:A,B,B#bb000002,H", "bob=heir:A"])),
        "`--role` value 1: item 3 of the letters names the same seed as item 2; write `--role NAME=ROLE[:LETTERS]`"
    );
}

/// Control: two seeds on a shared letter may both be listed by one role.
#[test]
fn xr_s12_kits_same_seed_twice_control_shared() {
    let k = run(&shared_card(&["alice=creator:A,C#cc000001,C#cc000002"]));
    assert_eq!(kit(&k, "alice").held, BTreeSet::from([0, 1, 2]));
}

/// Control: two seeds on a shared letter in two roles are not one seed.
#[test]
fn sec_twokits_shared_letter_two_seeds_no_line() {
    let k = run(&shared_card(&[
        "alice=creator:A,C#cc000001",
        "bob=cosigner:C#cc000002",
    ]));
    assert!(two_kits(&k).is_empty(), "{:#?}", k.prints);
}

/// Control: the same seed of a shared letter in two roles prints the line.
#[test]
fn sec_twokits_shared_letter_same_seed_line() {
    let k = run(&shared_card(&[
        "alice=creator:A,C#cc000001,C#cc000002",
        "bob=cosigner:C#cc000002",
    ]));
    assert_eq!(
        two_kits(&k),
        ["seed C#cc000002 is in two kits: each copy is a theft target"]
    );
}

/// A role's per-item refusals win over the "listed twice" refusal.
#[test]
fn sec_twokits_same_seed_twice_after_per_item_refusals() {
    let msg = refusal(&t3fp(&["alice=creator:A,B,B#bb000002,P", "bob=heir:A"]));
    assert!(!msg.contains("listed twice"), "{msg}");
    assert!(msg.contains("lists seed P"), "{msg}");
}

/// The kits JSON of a vector case is what the library builds now.
#[test]
fn m10a_kits_json_shape() {
    let k = run(&t3(&["alice=creator:A,B", "bob=heir:H"]));
    let j = kits_json(&k);
    assert_eq!(j["kits"][1]["role"], "heir");
    assert_eq!(j["total"], "3 kit mk1 plates + 0 extra plates");
}

// ---- M10a whole-diff fold (CD m-4, m-6) --------------------------------------

/// CD m-4 (errata E29 §4, owner to confirm): the extra plates need the
/// creator to list every seat's seed, not a hot-child parent that fills no
/// seat: a co-signer may hold the cheap wallet's parent.
#[test]
fn m10a_c1_seatless_hot_parent_extras() {
    let c = KitCase::new(KIT3, "B,C,H", &["alice=creator:B,C,H", "carol=cosigner:A"])
        .hot(None, "A", 1, "K");
    let k = run(&c);
    assert_eq!(
        extras(&k),
        vec![
            (0, "B".into(), "C".into()),
            (1, "C".into(), "H".into()),
            (2, "H".into(), "B".into()),
        ]
    );
    // Carol's co-signer kit carries the mk1 plate of every seat.
    assert_eq!(k.total_line(), "3 kit mk1 plates + 3 extra plates");
}

/// CD m-6: the four extra-plate cases the reviewer recomputed by hand from
/// the spec rules, asserted as literals through the library (the vectors
/// are regression pins; these are the oracle).
#[test]
fn m10a_c1_independent_check() {
    // `creator:A,B,H` with `bob=heir:H`.
    let k = run(&t3(&["alice=creator:A,B,H", "bob=heir:H"]));
    assert_eq!(
        extras(&k),
        vec![
            (0, "A".into(), "B".into()),
            (1, "B".into(), "H".into()),
            (2, "H".into(), "A".into()),
        ]
    );
    assert_eq!(k.total_line(), "2 kit mk1 plates + 3 extra plates");
    // Creator only, 2-of-3 A, B, C.
    let k = run(&KitCase::new(KIT3, "A,B,C", &["alice=creator:A,B,C"]));
    assert_eq!(
        extras(&k),
        vec![
            (0, "A".into(), "B".into()),
            (1, "B".into(), "C".into()),
            (2, "C".into(), "A".into()),
        ]
    );
    assert_eq!(k.total_line(), "0 kit mk1 plates + 3 extra plates");
    // Owner-heir with hot @0 (a child of A): @0's plate is labelled with
    // its parent A and goes with H; @1's with A.
    let k = run(&oh_hot(&["alice=creator:A,H"]));
    assert_eq!(
        extras(&k),
        vec![(0, "A".into(), "H".into()), (1, "H".into(), "A".into())]
    );
    // Keyed @0: extras for @1 and @2 only, A's place used although A's
    // seat is keyed.
    let mut keyed = KitCase::new(KIT3, "A,B,C", &["alice=creator:A,B,C"]);
    keyed.keyed = vec![0];
    let k = run(&keyed);
    assert_eq!(
        extras(&k),
        vec![(1, "B".into(), "C".into()), (2, "C".into(), "A".into())]
    );
    assert_eq!(k.total_line(), "0 kit mk1 plates + 2 extra plates");
    assert_has(
        &k.prints,
        "this card carries the xpubs of seat @0: extra plates for seats @1, @2 only",
    );
}

// ---- RA stage D: the 660 s heir test, the hot rerun and the kit notes ---------

/// Spec §5c L3732's heir path at tip time 1,787,000,000: `and_v(v:pk(@H),
/// and_v(v:after(1700000000),older(<older>)))`. A zero lead in seconds and a
/// time delta of 87,000,000 s put the anchored time `after()` at the tip
/// itself at the first receivable epoch (1), where it does not bind (E36,
/// r50 I-1: at the tip, not past; the anchor rule shifts a template
/// `after()` to at least the tip plus the lead).
fn heir_time(older: u32) -> KitCase {
    let mut c = KitCase::new(
        &format!("wsh(or_d(pk(@0),and_v(v:pk(@1),and_v(v:after(1700000000),older({older})))))"),
        "A,H",
        &["alice=creator:A,H", "bob=heir:H"],
    );
    c.tip_time = Some(1_787_000_000);
    c.lead_seconds = Some(0);
    c.delta_time = Some(87_000_000);
    c
}

/// Height `h` as the hot child's note and the cold path's line print it
/// since W-14 stage 2: "block <H> (estimated between <e> and <l>)", the
/// band of `tip::height_band` (spec §6 *Dates are estimates*).
fn block_band(h: i64, tip: mr_codec::eval::Tip) -> String {
    let (e, l) = mr_codec::tip::height_band(h, tip);
    format!(
        "block {} (estimated between {e} and {l})",
        mr_codec::tip::fmt_int(i128::from(h))
    )
}

/// Height 1,300,000 from the case's tip as the notes print it (the date
/// band).
fn hot_branch_date(c: &KitCase) -> String {
    block_band(1_300_000, c.ctx().unwrap().tip)
}

fn hot_note(k: &Kits, name: &str) -> Vec<String> {
    kit(k, name)
        .notes
        .iter()
        .filter(|n| n.starts_with("this kit's hot child"))
        .cloned()
        .collect()
}

/// Spec §5c L3732 (r35 M-7, r36 N-6): the heir path with `older(2400)` at
/// tip time 1,787,000,000 passes the spend-today test at 660 s for path and
/// threshold (2,400 · 660 s = 1,584,000 s > 2,016 · 660 s).
#[test]
fn m10a_kit_vec_heir_older2400_passes() {
    let c = heir_time(2400);
    let ev = c.evaluator().unwrap();
    let ctx = c.ctx().unwrap();
    assert_eq!(ctx.tip.time, 1_787_000_000);
    assert_eq!(
        ev.try_first_receivable_epoch(ctx.tip, ctx.lead).unwrap(),
        Some(1)
    );
    // The anchored time lock sits at the tip at that epoch.
    let m = ev.member(1, 0).unwrap();
    assert!(m.locks.iter().any(|l| l.value == 1_787_000_000), "{m:?}");
    let k = run(&c);
    assert_eq!(kit(&k, "bob").ms1, [Ms1Plate::Seed(SeedRef::letter(H))]);
    let j = replay_cases("m10a_kit_vec_heir_older2400_passes");
    assert!(j["cases"][0]["outcome"]["kits"].is_array());
    assert_eq!(j["cases"][0]["case"]["tip_time"], 1_787_000_000);
}

/// Spec §5c L3736: the same heir path with `older(2000)` is refused (2,000 ·
/// 660 s = 1,320,000 s, within 2,016 · 660 s), with no override.
#[test]
fn m10a_kit_vec_heir_older2000_refused() {
    let text = "heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 1 (@1): the heir never holds a path that spends today";
    assert_eq!(refusal(&heir_time(2000)), text);
    let j = replay_cases("m10a_kit_vec_heir_older2000_refused");
    assert_eq!(j["cases"][0]["outcome"]["refusal"], text);
}

/// Spec §5c L4396 (r43 M-6): the same heir path with `older(2016)` is
/// refused (2,016 · 660 s, the threshold itself: "within" is closed, E31),
/// with the E36 library inputs.
#[test]
fn m10a_kit_vec_heir_older2016_refused() {
    let text = "heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 1 (@1): the heir never holds a path that spends today";
    let c = heir_time(2016);
    let ctx = c.ctx().unwrap();
    assert_eq!((ctx.tip.time, ctx.lead.seconds), (1_787_000_000, 0));
    assert_eq!(c.delta_time, Some(87_000_000));
    assert_eq!(refusal(&c), text);
    assert!(matches!(
        with_flag(heir_time(2016)).run(),
        Err(Error::HeirSpendsToday { .. })
    ));
    run(&heir_time(2017));
}

/// Spec §5c L4668 (errata E37, RB R0 r1 m-6, RA whole-diff m-1): the heir
/// checks run per check across every heir role (the every-seat rule, then
/// the test without `hot`, then the `hot` rerun), so the refusal reported
/// does not depend on role order.
#[test]
fn m10a_kit_heir_tests_all_before_rerun() {
    // Four seats, `--hot @1`: carol's `pk(@2)` spends now; bob's rerun
    // with the hot seat held would fire too.
    let t = "tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),{pk(@2),and_v(v:pk(@3),after(1260000))}}})";
    let case = |roles: &[&str], flag: bool| {
        let mut c = KitCase::new(t, "A,K,B,H", roles).hot(Some(1), "A", 0, "K");
        c.heir_holds_hot_path = flag;
        c
    };
    for flag in [false, true] {
        for roles in [
            ["alice=creator:A,B", "bob=heir:H,hot", "carol=heir:B"],
            ["alice=creator:A,B", "carol=heir:B", "bob=heir:H,hot"],
        ] {
            let c = case(&roles, flag);
            assert!(
                matches!(c.run(), Err(Error::HeirSpendsToday { ref name, .. }) if name == "carol"),
                "{roles:?} flag {flag}: {:?}",
                c.run()
            );
        }
    }
    // One heir holds every seat, the other spends today: the every-seat
    // rule is reported in both orders.
    for roles in [
        ["alice=creator:A,H", "bob=heir:A,H", "carol=heir:A"],
        ["alice=creator:A,H", "carol=heir:A", "bob=heir:A,H"],
    ] {
        let c = KitCase::new(KIT_OWNER_HEIR, "A,H", &roles);
        assert!(
            matches!(c.run(), Err(Error::HeirEverySeat(ref n)) if n == "bob"),
            "{roles:?}: {:?}",
            c.run()
        );
    }
}

/// Spec §5c L3761 (r39 M-2): the every-seat rule is checked first; a role
/// it refuses never gets the rerun's message, with or without the flag.
#[test]
fn m10a_kit_hot_rerun_every_seat_first() {
    for c in [
        or_i(&["alice=creator:A", "bob=heir:H,hot"]),
        oh_hot(&["alice=creator:A,H", "bob=heir:H,hot"]),
    ] {
        assert!(
            matches!(c.run(), Err(Error::HeirEverySeat(ref n)) if n == "bob"),
            "{:?}",
            c.run()
        );
        assert!(matches!(with_flag(c).run(), Err(Error::HeirEverySeat(ref n)) if n == "bob"));
    }
}

/// Spec §5c L3764: the slot-0 test rerun with the hot seat held (same tip,
/// epoch and 660 s) refuses without `--heir-holds-hot-path`, naming it.
#[test]
fn m10a_kit_hot_rerun_refused() {
    let text = "heir bob's kit would spend deposits at slot 0 today through the hot child: rerun with `--heir-holds-hot-path` to hand it the hot path, or drop `hot`";
    assert_eq!(refusal(&r21(&["alice=creator:A", "bob=heir:H,hot"])), text);
    assert!(matches!(
        r21(&["alice=creator:A", "bob=heir:H,hot"]).run(),
        Err(Error::HeirHotPath { ref name }) if name == "bob"
    ));
    // The hot branch opens within 2,016 · 660 s (closed): 2,016 blocks
    // fires, 2,017 does not.
    let roles = ["alice=creator:A", "bob=heir:H,hot"];
    assert_eq!(
        refusal(&hot_leaf("and_v(v:pk(@1),older(2016))", &roles)),
        text
    );
    run(&hot_leaf("and_v(v:pk(@1),older(2017))", &roles));
    // Without `hot` the role is not rerun.
    run(&r21(&["alice=creator:A", "bob=heir:H"]));
}

/// Spec §5c L3768 (r39 I-1): the rerun decides only where the test without
/// `hot` passes; a role that fires that test is refused by it alone, with
/// no override, the flag neither needed nor admitted for it.
#[test]
fn m10a_kit_hot_rerun_scope() {
    let c = hot_leaf("pk(@1)", &["alice=creator:A", "bob=heir:H,hot"]);
    let mut own = c.clone();
    own.template = "tr(UNSPENDABLE(liana),{pk(@0),{pk(@1),pk(@2)}})".into();
    assert!(matches!(
        own.run(),
        Err(Error::HeirSpendsToday { ref name, .. }) if name == "bob"
    ));
    assert!(matches!(
        with_flag(own).run(),
        Err(Error::HeirSpendsToday { ref name, .. }) if name == "bob"
    ));
    // `upgrade` at epoch 0 only warns for the test without `hot`; the rerun
    // is `create`'s (M13b writes `upgrade`'s), so the flag changes nothing.
    let mut up = after13(&["alice=creator:A", "bob=heir:H,hot"]);
    up.template = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1300000)),and_v(v:pk(@2),after(1260000))}})".into();
    up.verb = "upgrade".into();
    up.tip_height = 1_270_000;
    let k = run(&up);
    assert_has(
        &k.warnings,
        "heir bob: the heir's kit spends the funds at (0, 0) today: sweep them",
    );
    // The flag changes no kit, print or warning; only its own report,
    // "admitted none" (M13a's library half, spec §5c r39 M-4), differs.
    let unreported = |mut x: Kits| {
        assert_eq!(x.admitted, Some(Vec::new()), "admitted none");
        x.admitted = None;
        x
    };
    assert_eq!(unreported(run(&with_flag(up.clone()))), k);
    // Where the test without `hot` passes and the rerun passes, the flag
    // changes nothing either.
    let a = after13(&["alice=creator:A", "bob=heir:H,hot"]);
    assert_eq!(unreported(run(&with_flag(a.clone()))), run(&a));
}

/// Spec §5c L3767 (r39 M-1): `--heir-holds-hot-path` admits every heir role
/// the rerun refuses, and nothing else (the every-seat rule included).
#[test]
fn m10a_kit_hot_rerun_flag_admits() {
    let roles = ["alice=creator:A", "bob=heir:H,hot", "dave=heir:H,hot"];
    assert!(matches!(
        r21(&roles).run(),
        Err(Error::HeirHotPath { ref name }) if name == "bob"
    ));
    let k = run(&r21f(&roles));
    for name in ["bob", "dave"] {
        assert_eq!(
            seed_names(kit(&k, name)),
            ["seed H", "hot child 24/0 of seed A"]
        );
    }
    assert!(matches!(
        with_flag(or_i(&["alice=creator:A", "bob=heir:H,hot"])).run(),
        Err(Error::HeirEverySeat(_))
    ));
}

/// Spec §5c L3863 (r39 N-4): the rerun looks at slot 0 only: `--hot-child`
/// without `--hot`, and a hot path opened only by a row s ≥ 1, need no flag.
#[test]
fn m10a_kit_hot_rerun_slot0_only() {
    let no_hot = KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B", "bob=heir:H,hot"])
        .hot(None, "A", 0, "K");
    let k = run(&no_hot);
    assert_eq!(
        seed_names(kit(&k, "bob")),
        ["seed H", "hot child 24/0 of seed A"]
    );
    let mut row = hot_leaf(
        "and_v(v:pk(@1),older(5000))",
        &["alice=creator:A", "bob=heir:H,hot"],
    );
    row.rows = vec!["keep open keep".into()];
    let k = run(&row);
    assert_has(
        &kit(&k, "bob").notes,
        "this kit's hot child spends the hot path at slot 1, every deposit there, and the cheap hot wallet today",
    );
}

/// Spec §5c L3776 (r39 N-3): where the test without `hot` passes, the rerun
/// fires exactly when `create`'s slot-0 hot-path warning fires.
#[test]
fn m10a_kit_hot_rerun_eq_slot0_warning() {
    let roles = ["alice=creator:A", "bob=heir:H,hot"];
    let mut cases = vec![
        r21(&roles),
        after13(&roles),
        hot_leaf("and_v(v:pk(@1),older(2015))", &roles),
        hot_leaf("and_v(v:pk(@1),older(2016))", &roles),
        hot_leaf("and_v(v:pk(@1),older(2017))", &roles),
        hot_leaf("and_v(v:pk(@1),older(4196304))", &roles),
        hot_leaf("and_v(v:pk(@1),older(4198304))", &roles),
    ];
    let mut row = hot_leaf("and_v(v:pk(@1),older(5000))", &roles);
    row.rows = vec!["keep open keep".into()];
    cases.push(row);
    let mut fired = 0;
    for c in &cases {
        // The test without `hot` passes.
        let mut plain = c.clone();
        plain.roles = vec!["alice=creator:A".into(), "bob=heir:H".into()];
        run(&plain);
        let rerun = matches!(c.run(), Err(Error::HeirHotPath { .. }));
        let warn =
            mr_codec::hot::hot_open_slot_warnings(&c.evaluator().unwrap(), 1, &c.ctx().unwrap())
                .unwrap()
                .iter()
                .any(|w| w.starts_with("at slot 0 "));
        assert_eq!(rerun, warn, "{}: {:?}", c.template, c.rows);
        fired += usize::from(rerun);
    }
    assert_eq!(fired, 4, "r21, older(2015), older(2016), 2,000 · 512 s");
}

/// Spec §5c L3784 (r40 M-3, r41 I-1, r42 N-2, N-3): the empty-slot-list
/// form, "at slot 0 <after N days | from <date>> for a deposit at tip
/// <height>", with its parentheticals; N and M at 9 minutes a block,
/// rounded down, M in hours under a day; a time lock at its own date; a
/// time `older` from its seconds.
#[test]
fn m10a_kitnote_hot_empty_list_form() {
    let roles = ["alice=creator:A", "bob=heir:H,hot"];
    // An absolute lock alone: "from <date>" and "(every deposit …)".
    let c = after13(&roles);
    let date = hot_branch_date(&c);
    assert_eq!(
        hot_note(&run(&c), "bob"),
        [format!(
            "this kit's hot child spends the hot path at slot 0 from {date} for a deposit at tip 1,250,000 (every deposit to this epoch's slot 0 from then), and the cheap hot wallet today"
        )]
    );
    // An absolute lock later than the relative one: "(from then, …
    // <M> after it)", M under a day in hours (144 · 540 s = 21.6 hours).
    let mut both = after13(&roles);
    both.template = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),and_v(v:after(1300000),older(144))),and_v(v:pk(@2),after(1260000))}})".into();
    assert_eq!(
        hot_note(&run(&both), "bob"),
        [format!(
            "this kit's hot child spends the hot path at slot 0 from {date} for a deposit at tip 1,250,000 (from then, every deposit to this epoch's slot 0 144 blocks (21 to 27 hours) after it), and the cheap hot wallet today"
        )]
    );
    // A relative lock alone: "after N days" (5,000 · 540 s = 31.25 days).
    assert_eq!(
        hot_note(
            &run(&hot_leaf("and_v(v:pk(@1),older(5000))", &roles)),
            "bob"
        ),
        [
            "this kit's hot child spends the hot path at slot 0 after 5,000 blocks (31 to 39 days) for a deposit at tip 900,000, and the cheap hot wallet today"
        ]
    );
    // A time `older` from its seconds: 4,000 · 512 s = 23.7 days.
    assert_eq!(
        hot_note(
            &run(&hot_leaf("and_v(v:pk(@1),older(4198304))", &roles)),
            "bob"
        ),
        [
            "this kit's hot child spends the hot path at slot 0 after 23 days for a deposit at tip 900,000, and the cheap hot wallet today"
        ]
    );
    // A time lock at its own timestamp's date.
    let mut time = hot_leaf("and_v(v:pk(@1),after(1800000000))", &roles);
    time.delta_height = Some(52_560);
    time.delta_time = Some(31_536_000);
    assert_eq!(
        hot_note(&run(&time), "bob"),
        [format!(
            "this kit's hot child spends the hot path at slot 0 from {} for a deposit at tip 900,000 (every deposit to this epoch's slot 0 from then), and the cheap hot wallet today",
            mr_codec::tip::format_date(1_800_000_000)
        )]
    );
    // RC (E35, r50 M-2; R0 r1 I-2), (1): two paths the hot seat alone signs
    // at slot 0, whose earliest opening differs between 660 s and 540 s.
    // No template `mr` admits has two (errata E43). In sane miniscript
    // every disjunction needs a child that requires a signature and a
    // `thresh(k)` at least n − k such subs, so a fragment has at most one
    // keyless satisfaction; the hot placeholder occurs once (§4) and hash
    // fragments are refused, so at most one path is the hot seat's alone.
    // (A sane `thresh(3,pk(H),s:pk(X),s:pk(Y),sln:older(100),sln:older(200))`
    // holds both locks, but on its one hot-only path.) Three shapes that
    // would carry the pair are refused, so the 660-s choice cannot bind;
    // the chosen path's own opening at 9 minutes is pinned below (the
    // height path) and above (older(5000): 31 days, where 660 s would
    // read 38).
    for (hot, why) in [
        (
            "and_v(v:pk(@1),or_i(after(905000),older(4200304)))",
            "Miniscript is malleable",
        ),
        (
            "thresh(2,pk(@1),sln:after(905000),sln:older(4200304))",
            "All spend paths must require a signature",
        ),
        (
            "or_i(and_v(v:pk(@1),after(905000)),and_v(v:pk(@1),older(4200304)))",
            "placeholder @1 occurs 2 times",
        ),
    ] {
        let mut two = hot_leaf(hot, &roles);
        two.delta_height = Some(52_560);
        let r = refusal(&two);
        assert!(r.contains(why), "{hot}: {r}");
    }
    // The height path, alone, reads as the date band.
    let mut one = hot_leaf("and_v(v:pk(@1),after(905000))", &roles);
    one.delta_height = Some(52_560);
    let tip = one.ctx().unwrap().tip;
    assert_eq!(
        hot_note(&run(&one), "bob"),
        [format!(
            "this kit's hot child spends the hot path at slot 0 from {} for a deposit at tip 900,000 (every deposit to this epoch's slot 0 from then), and the cheap hot wallet today",
            block_band(905_000, tip)
        )]
    );
    assert!(tip.time + 2_700_000 < 1_703_000_000);
    // (2) An absolute lock at the tip with a relative lock: "after N days",
    // N the relative lock. The §5c heir-vector inputs put the anchored
    // after(1700000000) at the tip itself at epoch 1 (Δ = 87,000,000 s, a
    // zero lead in seconds); older(5000) is 5,000 · 540 s = 31.25 days.
    let mut at_tip = hot_leaf(
        "and_v(v:pk(@1),and_v(v:after(1700000000),older(5000)))",
        &roles,
    );
    at_tip.delta_height = Some(52_560);
    at_tip.delta_time = Some(87_000_000);
    at_tip.tip_time = Some(1_787_000_000);
    at_tip.lead_seconds = Some(0);
    let ctx = at_tip.ctx().unwrap();
    assert_eq!(
        at_tip
            .evaluator()
            .unwrap()
            .try_first_receivable_epoch(ctx.tip, ctx.lead)
            .unwrap(),
        Some(1)
    );
    assert_eq!(
        hot_note(&run(&at_tip), "bob"),
        [
            "this kit's hot child spends the hot path at slot 0 after 5,000 blocks (31 to 39 days) for a deposit at tip 900,000, and the cheap hot wallet today"
        ]
    );
    // (3) An absolute lock after the tip but earlier than the tip plus the
    // relative lock: after(1702600000) is 2,600,000 s after the tip,
    // older(5000) 2,700,000 s at 9 minutes: "after 31 days".
    let mut short = hot_leaf(
        "and_v(v:pk(@1),and_v(v:after(1702600000),older(5000)))",
        &roles,
    );
    short.delta_height = Some(52_560);
    short.delta_time = Some(31_536_000);
    assert_eq!(
        hot_note(&run(&short), "bob"),
        [
            "this kit's hot child spends the hot path at slot 0 after 5,000 blocks (31 to 39 days) for a deposit at tip 900,000, and the cheap hot wallet today"
        ]
    );
}

/// Spec §5c L3792 (r42 M-1): in `upgrade`, when the hot branch is open at
/// (0, 0), the note is led by "this kit's hot child spends the hot path at
/// (0, 0) today".
#[test]
fn m10a_kitnote_hot_upgrade_00_today() {
    // The hot branch open at (0, 0) fires `upgrade`'s epoch-0 rerun for
    // bob's `hot`, so the run carries the flag (r39 I-1, M13b).
    let mut c = with_flag(after13(&["alice=creator:A", "bob=heir:H,hot"]));
    c.template = "tr(UNSPENDABLE(liana),{pk(@0),{and_v(v:pk(@1),after(1260000)),and_v(v:pk(@2),after(1300000))}})".into();
    c.verb = "upgrade".into();
    c.tip_height = 1_280_000;
    let tip = c.ctx().unwrap().tip;
    let k = run(&c);
    assert_eq!(
        hot_note(&k, "bob"),
        [
            "this kit's hot child spends the hot path at (0, 0) today".to_owned(),
            format!(
                "this kit's hot child spends the hot path at slot 0 from {} for a deposit at tip 1,280,000 (every deposit to this epoch's slot 0 from then), and the cheap hot wallet today",
                block_band(1_260_000 + 65_536, tip)
            ),
        ]
    );
    // `create` at the same tip tests the first receivable epoch only.
    c.verb = "create".into();
    assert!(
        !hot_note(&run(&c), "bob")
            .iter()
            .any(|n| n.contains("(0, 0)"))
    );
    // RC (E35; R0 r1 I-2), (4): the lead is a sentence of its own, also at
    // first receivable epoch 0. older(144) opens 144 · 660 s after the
    // deposit, within 2016 · 660 s: the hot branch is open at slot 0 (and
    // at (0, 0)); after(1260000) at tip 900,000 is receivable at epoch 0.
    let mut c = with_flag(hot_leaf(
        "and_v(v:pk(@1),older(144))",
        &["alice=creator:A", "bob=heir:H,hot"],
    ));
    c.verb = "upgrade".into();
    let ctx = c.ctx().unwrap();
    assert_eq!(
        c.evaluator()
            .unwrap()
            .try_first_receivable_epoch(ctx.tip, ctx.lead)
            .unwrap(),
        Some(0)
    );
    assert_eq!(
        hot_note(&run(&c), "bob"),
        [
            "this kit's hot child spends the hot path at (0, 0) today",
            "this kit's hot child spends the hot path at slot 0, every deposit there, and the cheap hot wallet today",
        ]
    );
}

/// Spec §5c L3809 (r41 M-1): on a card with `--hot-child` but no `--hot`,
/// only "this kit's hot child spends the cheap hot wallet today".
#[test]
fn m10a_kitnote_hot_no_hot_form() {
    let c = KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B", "bob=heir:H,hot"])
        .hot(None, "A", 0, "K");
    let k = run(&c);
    assert_eq!(
        hot_note(&k, "bob"),
        ["this kit's hot child spends the cheap hot wallet today"]
    );
    assert!(
        !kit(&k, "bob")
            .notes
            .iter()
            .any(|n| n.contains("the hot path"))
    );
}

/// Spec §5c L3813 (r41 I-1, r42 M-5): the three-seat `after(1300000)`
/// hot-branch card: `bob=heir:H,hot` admitted without the flag, the "from
/// <date> … (every deposit to this epoch's slot 0 from then)" note; with the
/// flag, the same kit.
#[test]
fn m10a_kit_vec_hot_branch_after1300000() {
    let j = replay_cases("m10a_kit_vec_hot_branch_after1300000");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    assert_eq!(cases[0]["case"]["template"], KIT_AFTER1300000);
    assert_eq!(cases[0]["case"]["delta_height"], 65_536);
    assert_eq!(cases[0]["case"]["tip_height"], 1_250_000);
    assert_eq!(cases[1]["case"]["heir_holds_hot_path"], true);
    assert_eq!(cases[0]["outcome"]["kits"], cases[1]["outcome"]["kits"]);
    let c = after13(&["alice=creator:A", "bob=heir:H,hot"]);
    let date = hot_branch_date(&c);
    let bob = &cases[0]["outcome"]["kits"][1];
    assert_eq!(bob["mk1"], serde_json::json!([0]));
    assert!(bob["notes"].as_array().unwrap().contains(&serde_json::json!(format!(
        "this kit's hot child spends the hot path at slot 0 from {date} for a deposit at tip 1,250,000 (every deposit to this epoch's slot 0 from then), and the cheap hot wallet today"
    ))));
    // 50,000 blocks after the tip: the band is the tip's time plus 50,000
    // blocks at 570 s (329.9 days) and at 630 s (364.6 days).
    let tip = c.ctx().unwrap().tip;
    assert_eq!(
        date,
        format!(
            "block 1,300,000 (estimated between {} and {})",
            mr_codec::tip::format_date(tip.time + 50_000 * 570),
            mr_codec::tip::format_date(tip.time + 50_000 * 630)
        )
    );
    // No slot-0 hot-path warning; seed A is a single-sig BIP-85 root.
    assert!(
        mr_codec::hot::hot_open_slot_warnings(&c.evaluator().unwrap(), 1, &c.ctx().unwrap())
            .unwrap()
            .is_empty()
    );
    assert!(
        cases[0]["outcome"]["warnings"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(
                "seed A is a single-sig cold key and a BIP-85 root: the `mr1` specification (§1a) advises against it"
            ))
    );
}

/// Spec §5c L5156: `owner-heir --hot @0`: no `hot` suggestion (`hot` with H
/// would hold every seat); `bob=heir:H,hot` refused by the every-seat rule,
/// with and without the flag.
#[test]
fn m10a_kit_vec_owner_heir_hot_every_seat() {
    let j = replay_cases("m10a_kit_vec_owner_heir_hot_every_seat");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for n in cases[0]["outcome"]["kits"][1]["notes"].as_array().unwrap() {
        assert!(!n.as_str().unwrap().contains("`bob=heir:H,hot`"), "{n}");
    }
    for i in [1, 2] {
        assert_eq!(
            cases[i]["outcome"]["refusal"],
            "heir bob's kit would hold every seat: the heir never holds every seed"
        );
    }
    assert_eq!(cases[2]["case"]["heir_holds_hot_path"], true);
}

/// Spec §7 `create` L6294 (r39 M-3, r40 I-1): the `or_i` `older(5000)` hot
/// branch: the rerun passes, but `hot` with H holds every seat, so no
/// suggestion and `bob=heir:H,hot` refused.
#[test]
fn m10a_kit_vec_or_i_older5000() {
    let j = replay_cases("m10a_kit_vec_or_i_older5000");
    let cases = j["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    assert_eq!(cases[0]["case"]["template"], KIT_OR_I_5000);
    assert!(cases[0]["outcome"]["kits"][1]["notes"].as_array().unwrap().contains(
        &serde_json::json!("the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0")
    ));
    for i in [1, 2] {
        assert_eq!(
            cases[i]["outcome"]["refusal"],
            "heir bob's kit would hold every seat: the heir never holds every seed"
        );
    }
}

/// Spec §7 `create` L6291 (r40 M-1, r21 N4, r39 M-3): an heir's
/// cheap-wallet note drops "or list the hot child … today" when its rerun
/// fires or its role with `hot` would hold every seat.
#[test]
fn m10a_kitnote_heir_no_hot_suggestion() {
    let lists = |c: &KitCase| {
        kit(&run(c), "bob")
            .notes
            .iter()
            .any(|n| n.starts_with("the cheap hot wallet") && n.contains("or list the hot child"))
    };
    let roles = ["alice=creator:A", "bob=heir:H"];
    assert!(!lists(&r21(&roles)), "the rerun fires");
    assert!(!lists(&or_i(&roles)), "`hot` would hold every seat");
    assert!(
        !lists(&oh_hot(&["alice=creator:A,H", "bob=heir:H"])),
        "`hot` would hold every seat"
    );
    assert!(lists(&after13(&roles)), "the rerun passes");
    // The creator's and a co-signer's notes are not an heir's.
    let k = run(&r21(&["alice=creator:A", "bob=heir:H", "carol=cosigner:H"]));
    assert!(
        kit(&k, "carol").notes.iter().any(
            |n| n.contains("or list the hot child in this kit's role (`carol=cosigner:H,hot`)")
        )
    );
}

/// Spec §7 `create` L6286 (r41 M-1): on a card without `--hot`, the
/// cheap-wallet note names no hot path.
#[test]
fn m10a_kitnote_cheap_wallet_no_hot_form() {
    let c =
        KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B", "bob=heir:H"]).hot(None, "A", 0, "K");
    assert_has(
        &kit(&run(&c), "bob").notes,
        "the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing, or list the hot child in this kit's role (`bob=heir:H,hot`), which puts child 24/0's own ms1 plate here and spends this wallet today; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0",
    );
}

/// Spec §7 `create` L7240 (RB R0 r1 m-5; E29 folded): a helper's
/// cheap-wallet note omits the "or list the hot child … today" clause,
/// since a helper lists nothing.
#[test]
fn m10a_kitnote_cheap_wallet_helper_no_clause() {
    for c in [
        KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B,H", "carol=helper"])
            .hot(None, "A", 0, "K"),
        after13(&["alice=creator:A,H", "carol=helper"]),
    ] {
        let k = run(&c);
        let notes: Vec<&String> = kit(&k, "carol")
            .notes
            .iter()
            .filter(|n| n.starts_with("the cheap hot wallet"))
            .collect();
        assert_eq!(
            notes,
            [
                "the cheap hot wallet A/24/0:86:0 has no heir path and is not restorable from this kit: keep in it only what you accept losing; the creator restores it from seed A (with no passphrase, as it was given when this card was made) at child 24/0"
            ],
            "{:?}",
            c.roles
        );
    }
}

/// The line every kit's notes carry (spec §7 `create` L6471).
const PRIVACY: &str = "whoever holds this kit can see every address and balance of this set, now and in future, as with the heir file";
/// See [`PRIVACY`] (L6475).
const READ_BY_MR: &str = "this card is read by `mr`, a computer program (https://github.com/bg002h/mnemonic-refugium); its format is the `mr1` specification, kept there too: that address can be gone when this kit is needed, so keep a copy of both with the kits";

/// Spec §7 `create` L7693 "**Placement in a kit's notes**" (r50 M-3, r51
/// M-2; build items (8), (11)): anchored on the block table in every kit.
/// In the creator's kit the hand-out consent lines come first; in every kit
/// next (first in a kit other than the creator's) privacy, the origin paths
/// and "read by `mr`"; then the parent-plate line; then the block table.
/// Every other kit-note line (set id, digest, passphrase test, language
/// lines, the creator's parent fingerprint, hot-child notes, other rows,
/// cannot-restore, extra plates) sits before that run. The lines the rule
/// names but the library does not emit are M13a's.
#[test]
fn m10a_kitnote_placement_order() {
    let table = seeds::block_table();
    let mut seen = BTreeSet::new();
    let cases = [
        r21(&["alice=creator:A", "bob=heir:H", "carol=cosigner:H"]),
        r21f(&["alice=creator:A", "bob=heir:H,hot", "carol=cosigner:H"]),
        t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]),
        after13(&["alice=creator:A", "bob=heir:H,hot", "carol=cosigner:H"]),
    ];
    for c in &cases {
        let k = run(c);
        for kit in &k.kits {
            let notes = &kit.notes;
            let creator = kit.role == Role::Creator;
            let consent = |n: &String| n.starts_with("slot ") && n.contains(": a hand-out needs");
            let origin = |n: &String| n.starts_with("seat @") && n.contains("): origin path m/");
            let parent = |n: &String| n.contains("'s plate alone spends the hot path (child ");
            let p = notes
                .iter()
                .position(|n| n == PRIVACY)
                .unwrap_or_else(|| panic!("no privacy line: {notes:#?}"));
            // The run: [consents] privacy, origin paths, read-by-mr,
            // [parent plate], the block table, to the end.
            let mut i = p;
            let mut start = p;
            while start > 0 && consent(&notes[start - 1]) {
                start -= 1;
            }
            assert_eq!(creator, start < p, "{}: consents {notes:#?}", kit.name);
            i += 1;
            let o = i;
            while i < notes.len() && origin(&notes[i]) {
                i += 1;
            }
            assert!(i > o, "{}: no origin path {notes:#?}", kit.name);
            assert_eq!(notes[i], READ_BY_MR, "{}", kit.name);
            i += 1;
            if parent(&notes[i]) {
                seen.insert("parent plate");
                i += 1;
            }
            let j = i + table.len();
            assert_eq!(&notes[i..j], &table[..], "{}: block table", kit.name);
            // Fold J slice J3 (spec §5f *Kit notes*): after the block table,
            // AT52 in a co-signer's kit, then AT73 in every kit (no AT72: no
            // card here prints AT53).
            let mut j3 = Vec::new();
            if kit.role == Role::Cosigner {
                j3.push("If any plate or signer of yours is lost or stolen, tell alice the same day, even if you rarely sign. If you cannot reach alice, tell bob");
            }
            j3.push("alice's journal is kept with alice's kit notes and a card copy. If something is lost or stolen, read its first page");
            // W-14 stage 2 (step 3, spec §5c *The refuges in the kit notes*):
            // the refuges block sits between the block table and those lines.
            assert_eq!(
                after_refuges(&notes[j..]),
                &j3[..],
                "{}: J3's kit lines last",
                kit.name
            );
            // Every other line sits before the run and is none of its kinds.
            for n in &notes[..start] {
                assert!(
                    !(consent(n)
                        || origin(n)
                        || parent(n)
                        || n == PRIVACY
                        || n == READ_BY_MR
                        || table.contains(n)),
                    "{}: {n:?} outside the run {notes:#?}",
                    kit.name
                );
                if n.starts_with("this kit's hot child") {
                    seen.insert("hot-child note");
                }
                if n.starts_with("the cheap hot wallet") {
                    seen.insert("cannot-restore");
                }
                if n.starts_with("set id ") {
                    seen.insert("set id");
                }
            }
            seen.insert(match kit.role {
                Role::Creator => "creator kit",
                Role::Heir => "heir kit",
                Role::Cosigner => "co-signer kit",
                Role::Helper => "helper kit",
                // W-14 stage 2 (D7): the new tokens read as the kinds this
                // run's roles never give them.
                Role::Executor => "executor kit",
            });
        }
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        [
            "cannot-restore",
            "co-signer kit",
            "creator kit",
            "heir kit",
            "helper kit",
            "hot-child note",
            "parent plate",
            "set id",
        ]
    );
}

/// Spec §7 `create` L6471 (stress-2 FUNDS M5): in every kit.
#[test]
fn m10a_kitnote_privacy_line() {
    for c in [
        t3(&["alice=creator:A,B", "bob=heir:H", "carol=helper"]),
        r21(&["alice=creator:A", "bob=heir:H", "carol=cosigner:H"]),
    ] {
        let k = run(&c);
        for kit in &k.kits {
            assert_has(&kit.notes, PRIVACY);
        }
    }
}

/// Spec §7 `create` L6473 (stress-2 RECOVERY M6): each seat's origin path,
/// `m/Pr'/coin'/(32·r + i)'` written out (Q35: `Pr` from `layout`), in
/// every kit.
#[test]
fn m10a_kitnote_seat_origin_paths() {
    let pr = mr_codec::layout::PURPOSE_NUMBER;
    let k = run(&r21(&["alice=creator:A", "bob=heir:H", "carol=helper"]));
    for kit in &k.kits {
        let lines: Vec<&String> = kit
            .notes
            .iter()
            .filter(|n| n.contains("origin path"))
            .collect();
        assert_eq!(
            lines,
            [
                &format!("seat @0 (letter A): origin path m/{pr}'/1'/0'"),
                &format!("seat @1 (letter K): origin path m/{pr}'/1'/1'"),
                &format!("seat @2 (letter H): origin path m/{pr}'/1'/2'"),
            ],
            "{}",
            kit.name
        );
    }
    // A seat's round and the network are written out.
    let e = ev(KIT3);
    let mut card = KitCard::new(&e, hot_ctx(), &[A, B, H], mr_codec::Network::Testnet);
    card.seats[2].round = 1;
    card.network = mr_codec::Network::Main;
    let roles: Vec<_> = ["alice=creator:A,B", "bob=heir:H"]
        .iter()
        .map(|r| kits::parse_role(r).unwrap())
        .collect();
    let k = kits::build_kits(&card, &roles).unwrap();
    assert_has(
        &kit(&k, "bob").notes,
        &format!("seat @2 (letter H): origin path m/{pr}'/0'/34'"),
    );
}

/// Spec §7 `create` L6475 (stress-2 RECOVERY M6): in every kit.
#[test]
fn m10a_kitnote_read_by_mr() {
    // A creator's, an heir's, a co-signer's and a helper's kit.
    let k = run(&t3(&[
        "alice=creator:A,B",
        "bob=heir:H",
        "carol=cosigner:B",
        "dan=helper",
    ]));
    assert_eq!(k.kits.len(), 4);
    for kit in &k.kits {
        assert_has(&kit.notes, READ_BY_MR);
    }
}

/// Spec §7 `create` L6479 (stress-2 FUNDS M3, r38 N-7): the kit that holds a
/// hot child's parent.
#[test]
fn m10a_kitnote_parent_plate_spends_hot() {
    let line = "seed A's plate alone spends the hot path (child 24/0): store it at least as safely as the hot device, and treat every member whose hot path is open, at once or once its lock expires, as open to a thief of that plate";
    let k = run(&r21(&["alice=creator:A", "bob=heir:H", "carol=cosigner:A"]));
    assert_has(&kit(&k, "alice").notes, line);
    assert_has(&kit(&k, "carol").notes, line);
    assert!(!has(&kit(&k, "bob").notes, line));
    // No hot path, no line.
    let c =
        KitCase::new(KIT3, "A,B,H", &["alice=creator:A,B", "bob=heir:H"]).hot(None, "A", 0, "K");
    assert!(
        !kit(&run(&c), "alice")
            .notes
            .iter()
            .any(|n| n.contains("plate alone spends the hot path"))
    );
}

// ---- spec PR 38 (§9 Q45, r144 M-3) -------------------------------------------

/// Spec §1a (L3984-L3990 at `c3b90a1`, r144 M-3): the `--seed-language` kit
/// note names the plate's letter, "give the plate of letter <L> as
/// `--seeds PLATE …`", in every kit that holds the seed.
#[test]
fn pr38_kitnote_seed_language_names_letter() {
    spanish_card(true, |k, _, _| {
        let note = "give the plate of letter P as `--seeds - --seed-language N=spanish --accept-seed-language N` (at its seeds prompt, PLATE), N being its position in `--seeds`; without `--seed-language` `mr` derives another seed";
        assert_has(&kit(k, "alice").notes, note);
        assert_has(&kit(k, "bob").notes, note);
        assert!(
            !kit(k, "carol")
                .notes
                .iter()
                .any(|n| n.contains("give the plate"))
        );
        assert!(
            !kit(k, "bob")
                .notes
                .iter()
                .any(|n| n.contains("give this plate"))
        );
    });
}

/// Spec §7 `create` *The ms1 restore note* (L11906-L11941 at `c3b90a1`,
/// §9 Q45): with `KitCard::ms1_restore_note` set (as `create` and `upgrade`
/// set it) the note is printed word for word, once, in the notes of every
/// kit that holds an ms1 plate, and in no other kit; the library's default
/// prints none (the M10a kit vectors are unchanged).
#[test]
fn pr38_kitnote_ms1_restore_note() {
    let a = test_words(A, "a");
    let b = test_words(B, "b");
    let set = read_seeds(&[&a, &b], &SeedOptions::default()).unwrap();
    let e = ev(KIT3);
    let roles: Vec<_> = ["alice=creator:A,C", "bob=heir:B", "carol=helper"]
        .iter()
        .map(|r| kits::parse_role(r).unwrap())
        .collect();
    let mut card = KitCard::new(&e, hot_ctx(), &[A, B, C], mr_codec::Network::Testnet);
    card.seeds = Some(&set);
    let k = kits::build_kits(&card, &roles).unwrap();
    for name in ["alice", "bob", "carol"] {
        assert!(
            !kit(&k, name).notes.iter().any(|n| n.contains("ms1 string")),
            "{name}"
        );
    }
    card.ms1_restore_note = true;
    let k = kits::build_kits(&card, &roles).unwrap();
    assert!(
        kits::MS1_RESTORE_NOTE
            .starts_with("to put a seed on a signer, enter its words, never its ms1 string: ")
    );
    assert!(kits::MS1_RESTORE_NOTE.ends_with("written as 4 digits ('12' as 0012)."));
    for name in ["alice", "bob"] {
        let n = kit(&k, name)
            .notes
            .iter()
            .filter(|n| *n == kits::MS1_RESTORE_NOTE)
            .count();
        assert_eq!(n, 1, "{name}");
    }
    assert!(!has(&kit(&k, "carol").notes, kits::MS1_RESTORE_NOTE));
}

/// Spec §3 *Card length*, test vectors (FOLLOWUPS
/// `mr-card-length-in-codec-vectors`, build readings of PR 55, item 5
/// (b)): the kits of `m10a_kit_vec_roles_basic`'s template and letters
/// with the roles `alice=creator:A,B`, `bob=heir:H` and `carol=helper`,
/// each string's length an input, in three cases: one string of 96, 61
/// strings (60 of 96 and 1 of 43), and the one string with `--heir-card
/// bob=executor:carol`. Every kit's digest line ends "; card length: " and
/// the words; bob's, in case 3, is the executor-mode form.
#[test]
fn m10a_kit_vec_card_length() {
    let j = replay_cases("m10a_kit_vec_card_length");
    let words = [
        "96 characters, `mr1` included, in 1 string",
        "5,803 characters, `mr1` included, in 61 chunks: 60 of 96 and 1 of 43",
        "96 characters, `mr1` included, in 1 string",
    ];
    assert_eq!(j["cases"].as_array().unwrap().len(), 3);
    for (i, w) in words.iter().enumerate() {
        let c = &j["cases"][i]["case"];
        assert_eq!(c["template"], KIT3, "case {i}");
        assert_eq!(c["letters"], serde_json::json!(["A", "B", "H"]), "case {i}");
        assert_eq!(
            c["roles"],
            serde_json::json!(["alice=creator:A,B", "bob=heir:H", "carol=helper"]),
            "case {i}"
        );
        let want_lens: Vec<usize> = match i {
            1 => std::iter::repeat_n(96, 60).chain([43]).collect(),
            _ => vec![96],
        };
        assert_eq!(c["card_lengths"], serde_json::json!(want_lens), "case {i}");
        let kits = j["cases"][i]["outcome"]["kits"].as_array().unwrap();
        assert_eq!(kits.len(), 3, "case {i}");
        for kit in kits {
            let lines: Vec<&str> = kit["notes"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|n| n.as_str())
                .filter(|n| n.starts_with("card digest "))
                .collect();
            assert_eq!(lines.len(), 1, "case {i}, {}", kit["name"]);
            assert!(
                lines[0].ends_with(&format!("; card length: {w}")),
                "case {i}, {}: {}",
                kit["name"],
                lines[0]
            );
        }
    }
    // Case 3: bob's kit is in the executor-mode form, the others' the plain.
    let kits = j["cases"][2]["outcome"]["kits"].as_array().unwrap();
    let digest_line = |name: &str| -> String {
        kits.iter().find(|k| k["name"] == name).unwrap()["notes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|n| n.as_str())
            .find(|n| n.starts_with("card digest "))
            .unwrap()
            .to_owned()
    };
    assert!(digest_line("bob").contains("is with executor carol"));
    assert!(digest_line("alice").contains("this kit must hold the engraving"));
    assert_eq!(
        j["cases"][2]["case"]["heir_cards"],
        serde_json::json!(["bob=executor:carol"])
    );
    // Cases 1 and 2 give no card modes: bob's kit is open.
    for i in 0..2 {
        assert!(!digest_line_of(&j, i, "bob").contains("is with executor"));
    }
}

/// The digest line of kit `name` in case `i` of a kit vector.
fn digest_line_of(j: &serde_json::Value, i: usize, name: &str) -> String {
    j["cases"][i]["outcome"]["kits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["name"] == name)
        .unwrap()["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n.as_str())
        .find(|n| n.starts_with("card digest "))
        .unwrap()
        .to_owned()
}
