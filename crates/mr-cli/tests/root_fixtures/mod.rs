//! test roots: public; never a real root.
//!
//! Root mode's CLI fixtures (spec §5c *Root mode*, "CLI fixtures"; plan
//! `design/IMPLEMENTATION_PLAN_mr_fold_I.md` §3 FI-2 and §6): fresh draws
//! made for this test crate with Python's `secrets` (2026-10-08), used only
//! in test sources and snapshots and shown in no spec or manual text. No
//! `mr` build knows them: there is no cargo feature and no environment
//! switch, so the binary accepts a fixture root exactly as it accepts any
//! fresh root. Every tail here is in [`TEST_FIXTURE_TAILS`], which the scan
//! (`fi2_scan.rs`) reads beside `mr_codec::bip85::PUBLISHED_TEST_TAILS`.
//!
//! Also here: the pointer helpers of plan D2 ([`ptr`], [`assert_text`],
//! [`POINTER_ROWS`]) and the §6 journeys as test helpers ([`Journey`]).
#![allow(dead_code)]

use std::collections::BTreeMap;

use mr_codec::Network;
use mr_codec::root::Source;
use mr_codec::seeds::{Seed, SeedLanguage};

/// A fixture root: 24 English words with letter A and the mask of
/// `letters`.
#[derive(Debug)]
pub struct FixtureRoot {
    /// The plan's name (`FX1` …).
    pub name: &'static str,
    /// The mask's letters, in order.
    pub letters: &'static str,
    /// The 15-bit mask (letter B its top bit).
    pub mask: u16,
    /// The root's 24 words.
    pub words: &'static str,
    /// Its 237-bit tail (entropy bits 19–255), 60 hex digits.
    pub tail: &'static str,
}

/// A fixture `mr root` input: raw draws of one source.
#[derive(Debug)]
pub struct FixtureInput {
    /// The plan's name (`FC237`, `FD92`, `FP22`).
    pub name: &'static str,
    /// The source.
    pub source: Source,
    /// The draws as typed.
    pub input: &'static str,
    /// The tail the draws give, 60 hex digits.
    pub tail: &'static str,
}

/// {B, D}: J1, J1x, J1c, J4, J11, J12.
pub const FX1: FixtureRoot = FixtureRoot {
    name: "FX1",
    letters: "BD",
    mask: 0x5000,
    words: "anxiety ability own sphere oyster original advance lottery borrow vehicle wrong damage above vault spread sphere defense adult genius match reflect round crucial blanket",
    tail: "067868b9e73940fc201a1e3ffa9b8009e3b4c68b39607983c46b4378cd18",
};

/// {B, C, D, E, F, G, H}: J3.
pub const FX2: FixtureRoot = FixtureRoot {
    name: "FX2",
    letters: "BCDEFGH",
    mask: 0x7f00,
    words: "avocado about flower armed expand treat bronze utility team power inject noodle news pattern sketch east general much icon apple sure retreat bike shiver",
    tail: "0d6605e503cf872f82deb529d04b095342b28a2d60d221c1055da170058e",
};

/// {B, C, D, G, H}: J3b's first root.
pub const FX3: FixtureRoot = FixtureRoot {
    name: "FX3",
    letters: "BCDGH",
    mask: 0x7300,
    words: "attack above wash net ugly fade gallery cattle join define bounce offer hollow eternal crop unique knee citizen situate clinic uniform swear soft puzzle",
    tail: "13ddca5ec0a397c12278273069ccb6ce9b0cff6c7b852b26959ed7b73395",
};

/// {E, F}: J3b's second root.
pub const FX4: FixtureRoot = FixtureRoot {
    name: "FX4",
    letters: "EF",
    mask: 0x0c00,
    words: "account above theory drastic three once before comfort that attend eye bomb minor world swallow april board pull debate achieve huge clump distance alarm",
    tail: "1381212e1135050971dfe1d1448c98d3fb76c05718b5a8e100e6ea588fe8",
};

/// {B}: the mask-{B} cases.
pub const FX5: FixtureRoot = FixtureRoot {
    name: "FX5",
    letters: "B",
    mask: 0x4000,
    words: "amount absent bar tower business hand jeans aisle dove mango outdoor sausage lady casual kind drama soda sight cushion current save figure someone extend",
    tail: "1449f311f0d19de82d41d0e674dfd7c8475ea211ce3904d99b0bfcac33c2",
};

/// {D}: the mask-{D} cases.
pub const FX6: FixtureRoot = FixtureRoot {
    name: "FX6",
    letters: "D",
    mask: 0x1000,
    words: "acoustic absent illness afraid merry rural enter high route acoustic permit pelican village pet perfect beyond acquire purpose shine rate belt very forest daring",
    tail: "15c48248bb7b12db5cbc80428cd12f4146e8c0ae0235cf17d9114fe5d6c9",
};

/// {B, D}: J2.
pub const FX7: FixtureRoot = FixtureRoot {
    name: "FX7",
    letters: "BD",
    mask: 0x5000,
    words: "anxiety about hover amateur wisdom stand garbage reward cruise into either rude horse manual camera tent six flame system night open glare scissors device",
    tail: "0db983dfc5a917e5c534aeb91c5e76dd0ec82efac9cb0b734ac9b2c5b041",
};

/// {B, C, D, G, H, I}: J3c.
pub const FX8: FixtureRoot = FixtureRoot {
    name: "FX8",
    letters: "BCDGHI",
    mask: 0x7380,
    words: "attack leopard sort under match purpose mad approve will mystery scheme game custom essay special fragile almost decrease fame shy blouse impulse all clever",
    tail: "0b3e76688d5ce16856fb324f02af93689a743ae306c72549e3c182e44199",
};

/// Every fixture root.
pub const FIXTURE_ROOTS: [&FixtureRoot; 8] = [&FX1, &FX2, &FX3, &FX4, &FX5, &FX6, &FX7, &FX8];

/// 237 coin flips.
pub const FC237: FixtureInput = FixtureInput {
    name: "FC237",
    source: Source::Coins,
    input: "TTTHTHHTHHTTTHHTHTTTTHTTTHTHHTHTTTHHTHTHHHTTTHTHHHTHHHTHTTHHTHTTTTTHTTTHTTHTTHHHTTHHTTTHHHTTTTTTHHHHTHTTHHHTHHTTTHHHHHHTTTHHTHHTTHHHTHTTTHTHTHHTHHHHHHHTTTHTTHTTTHHHTHHHHHHHTTHHHTTHHHHTTHHHTTTHHTHHHTTTHTHHTHTHHTTTTTHTTHTHTHHHHHHHTTHHHHTTH",
    tail: "02d8d08b46b8bba68224e6381e9d8fc6ce8adfc48efe73ce3716b04afe79",
};

/// 92 dice rolls (the fewest accepted).
pub const FD92: FixtureInput = FixtureInput {
    name: "FD92",
    source: Source::Dice,
    input: "35324311511141422543113431465616556455434512646432235113464453546523222252214312336532453365",
    tail: "06fc6d529c831137df0bc2af07faf55fa5bb53d0ad87fd0f8dd34bbcfc32",
};

/// 22 pill draws.
pub const FP22: FixtureInput = FixtureInput {
    name: "FP22",
    source: Source::Pills,
    input: "they farm planet habit job federal divert payment clog mention wheel salute alert flee fault obtain topic you oblige bean text ridge",
    tail: "1c114cd2f682f01519fea1a5722c7d0bec0c56329f989ca3fccc1139bf6e",
};

/// 22 pill draws: not a fresh draw but rw `design/SPEC_w14s4_root.md`'s
/// gate input P, which `mr root` must accept (its rows A-1 to A-7) and
/// mr-codec's `w14s4_root_texts.rs` holds; listed here so the scan finds it
/// and keeps it out of `src`, the spec and TRACE.
pub const FGP: FixtureInput = FixtureInput {
    name: "FGP",
    source: Source::Pills,
    input: "orbit sudden lamp vessel cradle ozone fiber humble tunnel walnut eager spice ritual blanket canyon mirror pledge zebra harbor velvet quarter anchor",
    tail: "137f623e6f3063e7a2ad6efd53db227d197505d10e8d94d3fe348f215ec2",
};

/// Every fixture input.
pub const FIXTURE_INPUTS: [&FixtureInput; 4] = [&FC237, &FD92, &FP22, &FGP];

/// Every fixture tail (spec §5c: "`TEST_FIXTURE_TAILS`, which **lives in
/// the test crate only**").
pub const TEST_FIXTURE_TAILS: [&str; 12] = [
    FX1.tail, FX2.tail, FX3.tail, FX4.tail, FX5.tail, FX6.tail, FX7.tail, FX8.tail, FC237.tail,
    FD92.tail, FP22.tail, FGP.tail,
];

// ---- the pointer helpers (plan D2) ----------------------------------------

/// The procedure pointer to `NAME` as a row expects it: the literal
/// pointer, `see "NAME" in `mr --help``, which the test writes itself and
/// never reads from `src` (plan D2; FI-10 flipped it from the placeholder).
pub fn ptr(p: &str) -> String {
    format!("see \"{p}\" in `mr --help`")
}

/// Asserts that `out` holds the whole expected text `want`.
pub fn assert_text(out: &str, want: &str) {
    assert!(
        out.contains(want),
        "the output does not hold the whole text\n--- want:\n{want}\n--- output:\n{out}"
    );
}

/// The rows whose expected text holds a pointer (plan D2's [ptr] rows),
/// added by the phase that writes each.
pub const POINTER_ROWS: &[&str] = &[
    // FI-3 (`fi3_root_child.rs`).
    "fi_mr_root_destroy_line",
    "fi_mr_child_no_card_print_two_cases",
    "fi_mr_child_procedure_end_wipe_clause",
    // FI-6 (`fi6_create_root.rs`): the root-refusal tail ends each.
    "fi_create_root_t11m_general_and_no_seat_forms",
    "fi_create_root_t20c_cases",
    "fi_create_root_t20c_only_beside_a_matching_seat",
    "fi_create_root_t20c_fact_line_byte_identical_three_causes",
    "fi_create_root_t20c_j2_no_fact_line",
    "fi_create_root_t20r_three_causes",
    "fi_create_root_t20r_mask_b_each_cause",
    "fi_create_root_t20r_fact_line_mask_bd_map_db",
    "fi_create_root_t20r_heir_key_at_mask_d",
    // FI-7 (`fi7_kits.rs`): the kit notes' and re-mint sheet's pointers.
    "fi_kits_creator_root_plate_note_no_restore_note",
    "fi_kits_root_plate_note_two_moved_sentences",
    "fi_kits_offline_guessing_note",
    "fi_kits_layout_note",
    "fi_kits_root_rehearsal_line",
    "fi_kits_creator_notes_t8_destroy_history_off_wipe_lines",
    "fi_kits_j11_line_own_letters_only",
    "fi_kits_later_card_line",
    "fi_kits_key_source_gloss",
    "fi_kits_remint_child_source_and_other_kits_mk1",
    "fi_kits_remint_mismatch_line",
    // FI-8 (`fi8_checklist.rs`): T20, the heir plate check's re-run branch,
    // T8 and the destroy line end with a pointer.
    "fi_checklist_t20_root_opening_and_set_id",
    "fi_checklist_t20_seeds_placeholder_names_other_seeds",
    "fi_checklist_t20_never_leave_a_seed_out",
    "fi_checklist_root_order_destroy_line_last",
    "fi_checklist_heir_plate_check_and_rerun_branch",
    "fi_checklist_t8_line",
    "fi_checklist_t20_j8_heir_passphrase_seed_reexported_without_it",
    // FI-10 (`fi10_pointer.rs`): the refusal tail, the non-root texts and
    // the root-plate note's pointers.
    "fi_root_refusal_tail_byte_for_byte_and_no_remedy_words",
    "fi_seed_rehearsal_line_by_kit_mode",
    "fi_seed_rehearsal_line_identical_with_and_without_passphrase",
    "fi_t22_seed_form_in_create_and_upgrade",
    "fi_root_plate_note_pointers",
];

// ---- the journeys (plan §6) -----------------------------------------------

/// One of the plan's journeys (`design/agent-reports/fold-I-B6-journeys.md`)
/// as `create`'s input. The cast: Alice the creator, Bob and Carol heirs,
/// Dan and Eve co-signers.
#[derive(Debug, Clone)]
pub struct Journey {
    /// Shape 0's template (the positional template when `shapes_file` is
    /// `None`).
    pub template: String,
    /// The `--shapes` file's text (one block per shape, `template` in card
    /// seats and the block's other keys; plan §6), in FI-4's grammar
    /// (`create --help`, `--shapes`).
    pub shapes_file: Option<String>,
    /// The roots, in `--root -` order.
    pub roots: Vec<&'static FixtureRoot>,
    /// `--role` values.
    pub roles: Vec<String>,
    /// `--seat-map`.
    pub seat_map: String,
    /// `--keys` values, `@i=<record>`.
    pub keys: Vec<String>,
    /// Any further arguments.
    pub extra_args: Vec<String>,
}

/// Which seats [`Journey::keys_for`] fills otherwise than with the root's
/// child.
#[derive(Debug, Clone, Default)]
pub struct KeyRun {
    /// The chain's network, when it differs from `create`'s (`mr child` run
    /// on another network: T20r cause (b)).
    pub chain_network: Option<Network>,
    /// A signer passphrase per seat (T20c, T20r cause (c)).
    pub signer_passphrase: BTreeMap<usize, String>,
    /// Seats whose letter is a mask letter but whose key is the owner's own
    /// seed, no root's child (J3c: Carol's own G).
    pub own_seed: Vec<usize>,
}

impl Journey {
    /// `create`'s arguments on `network`, at [`tip_args`]'s tip (`create`
    /// always needs one), `--preset none` for a one-template card, a first
    /// card (no sibling on its paths); with `root_mode = false` there
    /// is no `--root -` (FI-3's cards, plain `create --seat-map … --keys
    /// …`).
    pub fn create_args(&self, network: &str, root_mode: bool) -> Vec<String> {
        let mut a = vec!["create".to_owned()];
        match &self.shapes_file {
            Some(text) => {
                a.push("--shapes".into());
                a.push(write_shapes_file(text));
            }
            None => a.push(self.template.clone()),
        }
        a.extend(["--network".to_owned(), network.to_owned()]);
        a.extend(tip_args(network));
        if root_mode {
            for _ in &self.roots {
                a.extend(["--root".to_owned(), "-".to_owned()]);
            }
            // T25 (spec §5e *`--root-first-card`*; Build impact (17)): every
            // journey is its roots' first card.
            if !self.roots.is_empty() {
                a.push("--root-first-card".to_owned());
            }
        }
        if !self.keys.is_empty() {
            a.push("--keys".into());
            a.extend(self.keys.iter().cloned());
        }
        for r in &self.roles {
            a.extend(["--role".to_owned(), r.clone()]);
        }
        a.extend(["--seat-map".to_owned(), self.seat_map.clone()]);
        // `m13a_common::Cr`'s slot table; a shapes file's blocks carry
        // their own.
        if self.shapes_file.is_none() {
            a.extend(["--preset".to_owned(), "none".to_owned()]);
        }
        // A first card: no sibling on these paths.
        a.push("--no-other-cards-on-these-paths".into());
        a.extend(self.extra_args.iter().cloned());
        a
    }

    /// The stdin of a `--root` run (spec §5c *Root mode: stdin*): per root,
    /// its words, an empty line, then its passphrase twice (`passphrases[i]`,
    /// empty when not given).
    pub fn stdin(&self, passphrases: &[&str]) -> String {
        let mut s = String::new();
        for (i, r) in self.roots.iter().enumerate() {
            let p = passphrases.get(i).copied().unwrap_or("");
            s.push_str(&format!("{}\n\n{p}\n{p}\n", r.words));
        }
        s
    }

    /// Every seat's key, as the sitting's signers export them: a seat whose
    /// letter is in a root's mask gets that root's child (with the root's
    /// `passphrase`) at its convention path on `network`; any other lettered
    /// seat the owner's own seed of that letter. The hot seat takes none.
    pub fn keys_from_children(&mut self, network: Network, passphrase: &str) {
        self.keys_for(network, passphrase, &KeyRun::default());
    }

    /// [`Journey::keys_from_children`] with the failure cases of `run`.
    pub fn keys_for(&mut self, network: Network, passphrase: &str, run: &KeyRun) {
        let chain_network = run.chain_network.unwrap_or(network);
        let mut keys = Vec::new();
        for (i, l) in self.seat_map.split(',').enumerate() {
            if l == "hot" {
                continue;
            }
            let letter = l.chars().next().expect("a letter");
            let signer = run.signer_passphrase.get(&i).map_or("", String::as_str);
            let root = self
                .roots
                .iter()
                .find(|r| r.letters.contains(letter))
                .filter(|_| !run.own_seed.contains(&i));
            let seed = match root {
                Some(r) => child_seed(r, letter, chain_network, passphrase, signer),
                None => own_seed(letter, i, signer),
            };
            keys.push(format!("@{i}={}", record(&seed, i, network)));
        }
        self.keys = keys;
    }
}

/// Writes a `--shapes` file (or any test input file) into the test
/// target's own temp dir (never `/tmp`) and returns its path.
pub fn write_shapes_file(text: &str) -> String {
    use bitcoin::hashes::{Hash, sha256};
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("root_fixtures");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let name = sha256::Hash::hash(text.as_bytes()).to_string();
    let path = dir.join(format!("shapes-{}.txt", &name[..16]));
    // Tests run in parallel and several write the same journey's file: a
    // reader must never see it half-written, so write beside it and rename.
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
        let tmp = dir.join(format!(
            "shapes-{}.{}.{:?}.tmp",
            &name[..16],
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&tmp, text).expect("shapes file");
        std::fs::rename(&tmp, &path).expect("shapes file");
    }
    path.to_string_lossy().into_owned()
}

/// Root `r`'s child `letter` on `network` (walk 2b, spec §5c), the root read
/// with `passphrase`, loaded on a signer with `signer_passphrase`.
pub fn child_seed(
    r: &FixtureRoot,
    letter: char,
    network: Network,
    passphrase: &str,
    signer_passphrase: &str,
) -> Seed {
    let e = mr_codec::root::read_root(1, r.words).expect("a fixture root");
    let x = mr_codec::root::root_master(&e, passphrase).expect("root master");
    let n = letter as u8 - b'A';
    assert!(r.mask & (1 << (15 - n)) != 0, "a mask letter");
    let l = mr_codec::bip85::grown(&x, mr_codec::root::coin(network), n).expect("walk 2b");
    let child = mr_codec::root::words_entropy(&l.words).expect("its words");
    Seed::from_entropy(SeedLanguage::English, &child, signer_passphrase).expect("the child")
}

/// An owner's own seed of `letter` at seat `seat`, no root's child: entropy
/// from a hash of a label, never a literal.
pub fn own_seed(letter: char, seat: usize, signer_passphrase: &str) -> Seed {
    use bitcoin::hashes::{Hash, sha256};
    let mut e = sha256::Hash::hash(format!("root_fixtures own seed {letter} @{seat}").as_bytes())
        .to_byte_array();
    e[0] = (e[0] & 0x0f) | ((letter as u8 - b'A') << 4);
    Seed::from_entropy(SeedLanguage::English, &e, signer_passphrase).expect("own seed")
}

/// A device record `[fingerprint/path]xpub` of `seed` at seat `seat`'s
/// convention path (round 0) on `network`.
pub fn record(seed: &Seed, seat: usize, network: Network) -> String {
    let p = mr_codec::card::convention_path(seat as u8, 0, network).expect("path");
    let path = mr_codec::card::path_text(&p);
    let dp: bitcoin::bip32::DerivationPath = path.parse().expect("path");
    let xpub = seed.xpub_at(&dp, network).expect("xpub");
    format!(
        "[{}/{}]{xpub}",
        seed.master_fingerprint(),
        path.trim_start_matches("m/")
    )
}

/// J1's template.
pub const J1_TEMPLATE: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
/// OH's template (J1d, J4d).
pub const OH_TEMPLATE: &str = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))";

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// A `--shapes` file of `blocks` (FI-4's grammar: blocks separated by an
/// empty line, one `key value` per line); a block with no `slots` line
/// gets `slots none`, as `--preset none` is a one-template journey's.
fn shapes<S: AsRef<str>>(blocks: &[S]) -> String {
    let b: Vec<String> = blocks
        .iter()
        .map(|x| {
            let x = x.as_ref();
            if x.lines().any(|l| l.starts_with("slots ")) {
                x.to_owned()
            } else {
                format!("{x}\nslots none")
            }
        })
        .collect();
    b.join("\n\n") + "\n"
}

/// J1: first card, owner + heir; FX1 {B, D}.
pub fn j1() -> Journey {
    Journey {
        template: J1_TEMPLATE.into(),
        shapes_file: None,
        roots: vec![&FX1],
        roles: strings(&["alice=creator:B,D", "bob=heir:D"]),
        seat_map: "B,D".into(),
        keys: Vec::new(),
        extra_args: Vec::new(),
    }
}

/// J1x's failure cases (journeys L32–46).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum J1x {
    /// Alice's signer took a passphrase before `create` (T20c).
    SignerPassphraseAtCreate,
    /// The passphrase slipped in when she reloaded after `create` (T20,
    /// exit 1): the card's keys are J1's; the T20 export is
    /// [`signer_reload_record`].
    SignerPassphraseAfterCreate,
    /// One passphrase typed into `mr child`, another into `create` (T20r
    /// cause (a)): the keys are made with [`J1X_CHILD_PASSPHRASE`], and
    /// `create`'s stdin carries [`J1X_CREATE_PASSPHRASE`].
    TwoPassphrases,
    /// `mr child` run on signet against `create` on mainnet (T20r cause
    /// (b)).
    ChildOnSignet,
    /// FX5 {B}, one child seat, with the given T20r cause.
    MaskBOnly(Cause),
    /// `create`'s printed fingerprint written by hand over a reloaded
    /// signer's export that took a passphrase (`same_fp`): the card's keys
    /// are J1's; the T20 export is [`signer_reload_record`].
    HandWrittenFingerprint,
}

/// T20r's causes (P1 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// (a) two passphrases.
    A,
    /// (b) another network.
    B,
    /// (c) a signer passphrase.
    C,
}

/// The passphrase J1x's `mr child` was given (cause (a)).
pub const J1X_CHILD_PASSPHRASE: &str = "first try";
/// The passphrase J1x's `create` is given (cause (a)).
pub const J1X_CREATE_PASSPHRASE: &str = "second try";
/// The passphrase a J1x signer took out of habit (T20c, cause (c)).
pub const J1X_SIGNER_PASSPHRASE: &str = "habit";

/// J1x: J1's failure cases, keys made for a mainnet `create`.
pub fn j1x(case: J1x) -> Journey {
    let mut j = j1();
    let mut run = KeyRun::default();
    let mut passphrase = "";
    let cause = match case {
        J1x::SignerPassphraseAtCreate => Some(Cause::C),
        J1x::TwoPassphrases => Some(Cause::A),
        J1x::ChildOnSignet => Some(Cause::B),
        J1x::MaskBOnly(c) => {
            j.roots = vec![&FX5];
            j.roles = strings(&["alice=creator:B", "bob=heir:D"]);
            Some(c)
        }
        J1x::SignerPassphraseAfterCreate | J1x::HandWrittenFingerprint => None,
    };
    match cause {
        Some(Cause::A) => passphrase = J1X_CHILD_PASSPHRASE,
        Some(Cause::B) => run.chain_network = Some(Network::Signet),
        Some(Cause::C) => {
            run.signer_passphrase
                .insert(0, J1X_SIGNER_PASSPHRASE.to_owned());
        }
        None => {}
    }
    j.keys_for(Network::Main, passphrase, &run);
    j
}

/// Seat @0's record on mainnet from a signer reloaded with
/// [`J1X_SIGNER_PASSPHRASE`] (J1x's after-`create` cases).
pub fn signer_reload_record() -> String {
    let s = child_seed(&FX1, 'B', Network::Main, "", J1X_SIGNER_PASSPHRASE);
    record(&s, 0, Network::Main)
}

/// J1c (B5's SB4-I1 variant): J1 plus seat @2, letter C, a seed of Alice's
/// that no root made (C in no mask), given by `--keys @2=` only.
pub fn j1c() -> Journey {
    Journey {
        // @2 on a branch of its own, so the template stays in first
        // appearance order (typed and stored numbers equal).
        template: "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),pk(@2))))".into(),
        roles: strings(&["alice=creator:B,C,D", "bob=heir:D"]),
        seat_map: "B,D,C".into(),
        ..j1()
    }
}

/// J2: 2-of-3 + heir; seats @0 B Alice, @1 Dan (`dan` ∈ {A, B, C}), @2 Eve
/// (E), @3 D Bob; FX7 {B, D}.
pub fn j2(dan: char) -> Journey {
    Journey {
        template: "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(52560))))".into(),
        shapes_file: None,
        roots: vec![&FX7],
        roles: vec![
            "alice=creator:B,D".into(),
            "bob=heir:D".into(),
            format!("dan=cosigner:{dan}"),
            "eve=cosigner:E".into(),
        ],
        seat_map: format!("B,{dan},E,D"),
        keys: Vec::new(),
        extra_args: Vec::new(),
    }
}

/// J3's three shapes.
pub const J3_SHAPES: [&str; 3] = [
    "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(52560))))",
    "wsh(or_d(multi(3,@0,@1,@2,@4,@5),and_v(v:pkh(@6),older(52560))))",
    "wsh(or_d(multi(2,@4,@5),and_v(v:pkh(@3),older(52560))))",
];

/// J3: 3-of-5 + two heirs across three shapes; FX2.
pub fn j3() -> Journey {
    Journey {
        template: J3_SHAPES[0].into(),
        shapes_file: Some(shapes(&J3_SHAPES.map(|t| format!("template {t}")))),
        roots: vec![&FX2],
        roles: strings(&["alice=creator:B,C,D,E,F,G,H", "bob=heir:D", "carol=heir:G"]),
        seat_map: "B,C,E,D,F,H,G".into(),
        keys: Vec::new(),
        extra_args: Vec::new(),
    }
}

/// J3b: J3's card from two roots, FX3 {B, C, D, G, H} and FX4 {E, F}.
pub fn j3b() -> Journey {
    Journey {
        roots: vec![&FX3, &FX4],
        ..j3()
    }
}

/// J3c's cases (journeys L72–81).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum J3c {
    /// Alice's old C given in `--seeds` while the mask lists C.
    OldCInSeeds,
    /// The mask lists I, which no seat takes (T11m).
    LetterINoSeat,
    /// Carol's own G by `--keys @6=` (T20c).
    CarolOwnG,
}

/// J3c: J3 with FX8 {B, C, D, G, H, I}, keys made for a mainnet `create`.
pub fn j3c(case: J3c) -> Journey {
    let mut j = Journey {
        roots: vec![&FX8],
        ..j3()
    };
    let mut run = KeyRun::default();
    match case {
        J3c::OldCInSeeds => {
            j.extra_args = vec![
                "--seeds".into(),
                own_seed('C', 1, "").words_text().to_string(),
            ];
        }
        J3c::LetterINoSeat => {}
        J3c::CarolOwnG => run.own_seed.push(6),
    }
    j.keys_for(Network::Main, "", &run);
    j
}

/// J4's second shape: J1's template plus `@2`, the hot seat, on a branch
/// of its own (the hot-seat test, spec §5c: its branch holds that one key;
/// FI-4: `multi(1,@0,@2)` fails rule 3).
pub const J4_SHAPE_1: &str = "wsh(or_d(pk(@0),or_i(and_v(v:pkh(@1),older(52560)),pk(@2))))";

/// J4: J1's template plus `@2` in a second shape; the hot child.
pub fn j4() -> Journey {
    Journey {
        template: J1_TEMPLATE.into(),
        shapes_file: Some(shapes(&[
            format!("template {J1_TEMPLATE}"),
            format!("template {J4_SHAPE_1}"),
        ])),
        seat_map: "B,D,hot".into(),
        extra_args: strings(&[
            "--hot-child",
            "B:24",
            "--hot",
            "@2",
            "--first-hot-child",
            "B",
        ]),
        ..j1()
    }
}

/// The tip a journey's `create` passes: on mainnet the mainnet tests' own
/// (`MAIN_TIP` of `m11_member.rs` and others, which this release's tip
/// check accepts), else `m13a_common::Cr`'s (`m11_common::TIP`).
pub fn tip_args(network: &str) -> Vec<String> {
    let (h, t) = if network == "main" {
        MAIN_TIP
    } else {
        crate::m11_common::TIP
    };
    vec![
        "--height".into(),
        h.to_string(),
        "--time".into(),
        t.to_string(),
    ]
}

/// The mainnet tip of the mainnet tests (`m11_member.rs`, `jf4_items.rs`).
pub const MAIN_TIP: (i64, i64) = (900_000, 1_749_571_767);

/// J4d (RB6-I1): J4 with an epoch axis and an absolute lock: both shapes
/// take OH's heir branch, each block with `delta-blocks 52560`; no
/// `--root` (the tip is [`Journey::create_args`]'s).
pub fn j4d() -> Journey {
    let shape_1 = J4_SHAPE_1.replace("older(52560)", "after(1260000)");
    Journey {
        template: OH_TEMPLATE.into(),
        shapes_file: Some(shapes(&[
            format!("template {OH_TEMPLATE}\ndelta-blocks 52560"),
            format!("template {shape_1}\ndelta-blocks 52560"),
        ])),
        ..j4()
    }
}

/// J1d (RB6-I1): the K = 1 guard, J1 with OH's template and
/// `--delta-blocks 52560`.
pub fn j1d() -> Journey {
    Journey {
        template: OH_TEMPLATE.into(),
        extra_args: strings(&["--delta-blocks", "52560"]),
        ..j1()
    }
}

/// J8: J3's card with Carol's own seed, letter K (in no mask), by `--keys
/// @6=`, keys made for a mainnet `create`; her kit is sealed.
pub fn j8() -> Journey {
    let mut j = Journey {
        roles: strings(&["alice=creator:B,C,D,E,F,G,H", "bob=heir:D", "carol=heir:K"]),
        seat_map: "B,C,E,D,F,H,K".into(),
        ..j3()
    };
    j.keys_from_children(Network::Main, "");
    j
}

/// J11: J1's creator kit (the J11 line, `mr child --letters B`).
pub fn j11() -> Journey {
    j1()
}

/// J12: J1's re-mint from the printed sheet, with no card.
pub fn j12() -> Journey {
    j1()
}

// ---- the hand-back builders (W1 phase 0, `design/PLAN_w1_phase0.md` §6) ------

/// The hand-back a `mr-sitting` session would write for journey `j` on
/// `network` (spec §18.1), built with `handback::write`'s value type: one
/// `root` block per journey root (its letters, a `child` line per letter a
/// seat takes), one `key` block per seat letter in seat order (its person and
/// role: the last `--role` listing the letter), every `verified yes`.
/// `own` gives a grown letter's own passphrase (J1p: `D` and `own-pass-D`):
/// its `child` and key `fingerprint` and its records are made with it.
pub fn handback_of(
    j: &Journey,
    network: Network,
    plan_id: &str,
    own: &[(char, &str)],
) -> mr_codec::sitting::handback::HandBack {
    use mr_codec::sitting::handback::{Child, HandBack, Key, Record, Root};
    let own_of = |l: char| own.iter().find(|(c, _)| *c == l).map_or("", |(_, p)| *p);
    let letters: Vec<char> = {
        let mut v: Vec<char> = Vec::new();
        for l in j.seat_map.split(',').filter(|l| *l != "hot") {
            let c = l.chars().next().expect("a letter");
            if !v.contains(&c) {
                v.push(c);
            }
        }
        v
    };
    let mut roots = Vec::new();
    for (k, r) in j.roots.iter().enumerate() {
        let e = mr_codec::root::read_root(1, r.words).expect("a fixture root");
        let x = mr_codec::root::root_master(&e, "").expect("root master");
        let mut children = Vec::new();
        for c in r.letters.chars().filter(|c| letters.contains(c)) {
            let n = c as u8 - b'A';
            let g = mr_codec::bip85::grown(&x, mr_codec::root::coin(network), n).expect("walk 2b");
            let seed = child_seed(r, c, network, "", own_of(c));
            children.push(Child {
                letter: c,
                index: g.index,
                fingerprint: seed.master_fingerprint().to_string(),
            });
        }
        roots.push(Root {
            number: u32::try_from(k + 1).expect("a root number"),
            letters: r.letters.chars().collect(),
            children,
            verified: true,
        });
    }
    let mut keys = Vec::new();
    for &c in &letters {
        let (person, role) = j
            .roles
            .iter()
            .rev()
            .find_map(|x| {
                let (who, rest) = x.split_once('=')?;
                let (role, ls) = rest.split_once(':')?;
                ls.split(',')
                    .any(|l| l == c.to_string())
                    .then_some((who, role))
            })
            .unwrap_or(("nobody", "heir"));
        let mut fingerprint = String::new();
        let mut records = Vec::new();
        for (i, l) in j.seat_map.split(',').enumerate() {
            if l != c.to_string() {
                continue;
            }
            let root = j.roots.iter().find(|r| r.letters.contains(c));
            let seed = match root {
                Some(r) => child_seed(r, c, network, "", own_of(c)),
                None => own_seed(c, i, ""),
            };
            fingerprint = seed.master_fingerprint().to_string();
            let rec = record(&seed, i, network);
            let (head, xpub) = rec.split_once(']').expect("a record");
            let (fp, path) = head
                .trim_start_matches('[')
                .split_once('/')
                .expect("a path");
            records.push(Record {
                seat: u32::try_from(i).expect("a seat"),
                fingerprint: fp.to_owned(),
                path: path.replace('\'', "h"),
                xpub: xpub.to_owned(),
            });
        }
        keys.push(Key {
            letter: c,
            person: person.to_owned(),
            role: role.to_owned(),
            fingerprint,
            records,
            verified: true,
        });
    }
    HandBack {
        network: network.to_string(),
        plan_id: plan_id.to_owned(),
        plan_sha256: "0".repeat(64),
        made_by_version: "0.1.0".into(),
        made_by_commit: "00000000".into(),
        networked: false,
        roots,
        keys,
        hot: None,
        practice: false,
    }
}

/// Writes `bytes` to a file in the test target's own temp dir (named by their
/// hash) and returns its path.
pub fn write_bytes_file(prefix: &str, bytes: &[u8]) -> String {
    use bitcoin::hashes::{Hash, sha256};
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("root_fixtures");
    std::fs::create_dir_all(&dir).expect("temp dir");
    let name = sha256::Hash::hash(bytes).to_string();
    let path = dir.join(format!("{prefix}-{}.txt", &name[..16]));
    if std::fs::read(&path).ok().as_deref() != Some(bytes) {
        let tmp = dir.join(format!(
            "{prefix}-{}.{}.{:?}.tmp",
            &name[..16],
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&tmp, bytes).expect("hand-back file");
        std::fs::rename(&tmp, &path).expect("hand-back file");
    }
    path.to_string_lossy().into_owned()
}

impl Journey {
    /// The `--root-record` command of this journey (spec §18.1): its
    /// `create` command with the root source `--root-record <path>` in the
    /// place of every `--root -`, and `--root-first-card`.
    pub fn record_args(&self, network: &str, path: &str) -> Vec<String> {
        let mut a = self.create_args(network, false);
        a.extend([
            "--root-record".to_owned(),
            path.to_owned(),
            "--root-first-card".to_owned(),
        ]);
        a
    }
}

/// The `--root-record` run of `j` on signet with the hand-back `hb` (written
/// to the temp dir), `stdin` after the roots (none are read).
pub fn run_record(
    j: &Journey,
    hb: &mr_codec::sitting::handback::HandBack,
    stdin: &str,
) -> std::process::Output {
    let path = write_bytes_file("handback", &mr_codec::sitting::handback::write(hb));
    crate::m13a_common::run_with_stdin(&j.record_args("signet", &path), stdin)
}
