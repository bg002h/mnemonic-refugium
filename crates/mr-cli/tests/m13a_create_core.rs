//! M13a stage 1: `mr create`'s core (spec §7 `create`, §3, §4, §5, §5b,
//! §5c): the template or preset through D4, typed and stored numbering and
//! the role table, keys at the path convention and their rounds, the slot
//! table, the epoch axis and its presence rules, the tip, the horizon, the
//! letters, the Fingerprints TLV, the capacity refusal, the admitting
//! encoder's check, and the set id, digest, wallet tie and (0, 0) md1 card.
//!
//! Every key is a record of a public test seed (see `m13a_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m13a_common;

use m11_common::*;
use m13a_common::*;
use mr_codec::Network;
use mr_codec::header::{SeatMap, SeatRound, SlotTable};
use mr_codec::rows::Preset;

/// The OH card with Δ = 52,560 blocks.
fn oh() -> Cr {
    Cr::new(OH).with(&["--delta-blocks", "52560"])
}

// ---- the template and its presets --------------------------------------------

#[test]
fn m13a_create_flag_template() {
    // A positional BIP-388 template in any numbering: the card carries it in
    // the stored numbering.
    let c = Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560"]);
    let o = c.run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert_eq!(
        mr_codec::describe::template_text(card.walk()),
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))"
    );
    has(
        &o,
        "template, in the stored numbering: wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
    );
    // A value that is not a template is refused, never echoed when it is
    // seed material.
    let words = mr_codec::corpus_m10a::test_words(0, "m13a");
    let mut a = oh().args();
    a[1] = words.to_string();
    let o = mr(&a);
    code(&o, 8);
    has(&o, "not a template: the argument looks like seed words");
    assert!(
        !all(&o).contains(words.split(' ').nth(3).unwrap()),
        "a word is echoed"
    );
    // Neither a template nor a preset.
    let mut a = oh().args();
    a.remove(1);
    let o = mr(&a);
    code(&o, 64);
    has(&o, "create needs a template, or --scheme NAME");
}

#[test]
fn m13a_create_flag_template_preset() {
    for (name, _, _) in PRESETS {
        let o = Cr::preset(name).run();
        ok(&o);
        let card = minted(&o, Network::Testnet);
        assert_eq!(
            mr_codec::describe::template_text(card.walk()),
            preset_template(name),
            "{name}"
        );
    }
    let o = Cr::preset("owner-heir")
        .with(&["--scheme", "owner-heir"])
        .run();
    code(&o, 64);
    has(
        &o,
        "error: the argument '--scheme <name>' cannot be used multiple times",
    );
    let mut a = Cr::preset("owner-heir").args();
    a[2] = "no-such".into();
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "`--scheme`: the presets are owner-heir, owner-heir-tr, 2of3-heir, 2of3-heir-tr, 3of5-2heirs, 3of5-2heirs-tr",
    );
    // A template and a preset together are a parser error.
    let mut a = Cr::preset("owner-heir").args();
    a.insert(1, OH.into());
    let o = mr(&a);
    code(&o, 64);
    has(
        &o,
        "error: the argument '[template]' cannot be used with '--scheme <name>'",
    );
}

/// The six presets: name, `wsh` or `-tr`, and their units (spec §7 presets
/// table).
const PRESETS: [(&str, usize, &str); 6] = [
    ("owner-heir", 2, "0 owner, 1 heir"),
    ("owner-heir-tr", 2, "0 owner, 1 heir"),
    ("2of3-heir", 2, "0 quorum, 1 heir"),
    ("2of3-heir-tr", 2, "0 quorum, 1 heir"),
    ("3of5-2heirs", 3, "0 quorum, 1 heir 1, 2 heir 2"),
    ("3of5-2heirs-tr", 3, "0 quorum, 1 heir 1, 2 heir 2"),
];

#[test]
fn m13a_create_vec_presets_six() {
    // Spec §7 presets: the six strings, as `create` expands them, with their
    // unit counts; each parses through D4 and mints.
    for (name, units, _) in PRESETS {
        let o = Cr::preset(name).run();
        ok(&o);
        let card = minted(&o, Network::Testnet);
        assert_eq!(card.walk().units.len(), units, "{name}");
        assert_eq!(
            lines(&o)[0],
            format!(
                "template preset {name}, in the stored numbering: {}",
                preset_template(name)
            )
        );
    }
    // The `-tr` forms carry the Liana-style internal key.
    for name in ["owner-heir-tr", "2of3-heir-tr", "3of5-2heirs-tr"] {
        assert!(preset_template(name).starts_with("tr(UNSPENDABLE(liana),"));
    }
    // 3of5-2heirs names heir 1's per-UTXO duty.
    let help = out(&mr(&["create", "--help"]));
    assert!(help.contains("--scheme"), "{help}");
}

#[test]
fn m13a_create_print_preset_expansion() {
    // "prints the template it expands to, in the stored numbering, before
    // anything else".
    let o = Cr::preset("2of3-heir").run();
    ok(&o);
    assert_eq!(
        lines(&o)[0],
        "template preset 2of3-heir, in the stored numbering: wsh(or_d(thresh(2,pk(@0),s:pk(@1),s:pk(@2)),and_v(v:pkh(@3),after(1260000))))"
    );
}

#[test]
fn m13a_create_preset_default_delta() {
    // A preset writes delta_blocks = 52,560 unless --delta-blocks is given
    // (W-14 stage 2: one year at the default; before it 65,536), and prints
    // it as a duration band from the preset.
    let o = Cr::preset("owner-heir").run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert_eq!(card.header.axis.delta_height, Some(52_560));
    has(
        &o,
        "Δ = 52,560 blocks ≈ 347 … 383 days at 9.5 to 10.5 minutes per block, from the preset",
    );
    // Given, it is the given value, and the preset's line is not printed.
    let o = Cr::preset("owner-heir")
        .with(&["--delta-blocks", "65536"])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.axis.delta_height,
        Some(65_536)
    );
    lacks(&o, "from the preset");
    // --delta-seconds does not suppress it: with --epochs and an anchor the
    // card carries both deltas, and both are printed.
    let o = Cr::preset("owner-heir")
        .with(&[
            "--accept-set-end",
            "--delta-seconds",
            "39321600",
            "--anchor-time",
            "1950000000",
            "--epochs",
        ])
        .run();
    ok(&o);
    let axis = minted(&o, Network::Testnet).header.axis;
    assert_eq!(axis.delta_height, Some(52_560));
    assert_eq!(axis.delta_time, Some(39_321_600));
    has(&o, "from the preset");
    has(
        &o,
        "1 epoch ≈ 347 … 383 days (heights), ≈ 455.1 days (times)",
    );
}

#[test]
fn m13a_create_slot_table_mandatory() {
    // A template preset fixes no slot table: --slots or --preset is still
    // given explicitly.
    let o = Cr::preset("owner-heir").table(&[]).run();
    code(&o, 64);
    has(&o, "create needs a slot table: --slots FILE");
    has(&o, "there is no default");
    // Both is a parser error.
    let f = scratch("m13a-one.rows", "off keep\n");
    let o = oh().table(&["--slots", &f, "--preset", "none"]).run();
    code(&o, 64);
    has(
        &o,
        "error: the argument '--slots <file>' cannot be used with '--preset <none|classic>'",
    );
}

// ---- numbering and the role table -------------------------------------------

#[test]
fn m13a_create_typed_to_stored_numbering() {
    // Typed @1 appears first, so it is stored @0: its key goes to stored
    // seat 0, keeping the role it was typed into.
    let c = Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560"]);
    let o = c.run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    let fps = card
        .descriptor()
        .tlv
        .fingerprints
        .clone()
        .expect("fingerprints");
    let owner1 = c.owners[1].seed().unwrap().master_fingerprint().to_bytes();
    let owner0 = c.owners[0].seed().unwrap().master_fingerprint().to_bytes();
    assert_eq!(fps, vec![(0, owner1), (1, owner0)]);
    has(&o, "numbering: stored @0 = typed @1, stored @1 = typed @0");
    // The seat map is per stored seat: typed @1's letter B first.
    assert_eq!(card.seat_letters, vec![1, 0]);
}

#[test]
fn m13a_create_print_role_table() {
    let c = Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560"]);
    let o = c.run();
    ok(&o);
    let fp0 = c.owners[1].seed().unwrap().master_fingerprint();
    let row0 = line_starting(&o, "  @0 (typed @1): ");
    assert!(row0.contains("letter B"), "{row0}");
    assert!(row0.contains(&format!("fingerprint {fp0}")), "{row0}");
    assert!(row0.contains("pubkey "), "{row0}");
    assert!(row0.ends_with(": alone"), "{row0}");
    let row1 = line_starting(&o, "  @1 (typed @0): ");
    assert!(row1.ends_with("alone after `after(1260000)`"), "{row1}");
    // The table ends with the stored --keys line.
    let keys = line_starting(
        &o,
        "from now on, in the stored numbering, for `mr verify` and `mr upgrade` (`member`, `address` and `export` take each seat's key from its mk1 plate or seed; `member` and `address` take a record only to confirm a seed): --keys ",
    );
    assert!(
        keys.contains(&format!("@0=[{fp0}/270028'/1'/0']")),
        "{keys}"
    );
    // A key shared by a path is named with the other keys.
    let o = Cr::new(MULTI).run();
    ok(&o);
    let row = line_starting(&o, "  @0 (typed @0): ");
    // A quorum names its threshold (errata E51 item 13).
    assert!(row.ends_with("2 of @0, @1, @2"), "{row}");
}

#[test]
fn m13a_create_print_role_table_paths() {
    // Each key's path m/Pr'/coin'/(32·r + i)', Pr = 270028 (spec PR 35) on testnet.
    let mut c = oh();
    c.rounds.insert(1, 2);
    let o = c.run();
    ok(&o);
    assert!(line_starting(&o, "  @0 (typed @0): ").contains("path m/270028'/1'/0'"));
    assert!(line_starting(&o, "  @1 (typed @1): ").contains("path m/270028'/1'/65'"));
}

// ---- keys, rounds and paths -------------------------------------------------

#[test]
fn m13a_create_flag_keys() {
    // Keys in the typed numbering, bound @j=.
    let o = oh().run();
    ok(&o);
    // An unbound key is refused.
    let mut c = oh();
    c.unbound = vec![1];
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "record 2: create takes every key as `@j=KEY`, in the numbering the template was typed in",
    );
    // A binding to no placeholder.
    let mut a = oh().args();
    let k = a.iter().position(|x| x == "--keys").unwrap();
    a[k + 2] = a[k + 2].replacen("@1=", "@5=", 1);
    let o = mr(&a);
    code(&o, 2);
    has(&o, "`--keys @5`: the template has no placeholder `@5`");
    // A malformed binding is a usage error (the closed list).
    let mut a = oh().args();
    a[k + 2] = a[k + 2].replacen("@1=", "@x=", 1);
    code(&mr(&a), 2);
    // Keys from a file, one @j=<key> per line.
    let c = oh();
    let f = scratch(
        "m13a-keys.txt",
        &format!("@0={}\n@1={}\n", c.record(0), c.record(1)),
    );
    let mut c2 = oh();
    c2.no_key = vec![0, 1];
    let o = c2.with(&["--keys-file", &f]).run();
    ok(&o);
}

#[test]
fn m13a_create_flag_round() {
    // --round <r>: every seat's round.
    let mut c = oh();
    c.rounds.clear();
    let mut a = c.args();
    // Re-key at round 3 for both seats.
    let mut c3 = oh();
    c3.rounds.insert(0, 3);
    c3.rounds.insert(1, 3);
    let k = a.iter().position(|x| x == "--keys").unwrap();
    a[k + 1] = format!("@0={}", c3.record(0));
    a[k + 2] = format!("@1={}", c3.record(1));
    a.extend(["--round".into(), "3".into()]);
    let o = mr(&a);
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert_eq!(
        card.header.rounds,
        Some(vec![
            SeatRound { seat: 0, round: 3 },
            SeatRound { seat: 1, round: 3 }
        ])
    );
    // --round @j=<r>: one seat's, typed numbering.
    let mut c = Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560"]);
    c.rounds.insert(0, 1);
    let o = c.run();
    ok(&o);
    // Typed @0 is stored @1: round 1 there, path 32 + 1.
    assert_eq!(
        minted(&o, Network::Testnet).header.rounds,
        Some(vec![SeatRound { seat: 1, round: 1 }])
    );
    has(&o, "path m/270028'/1'/33'");
    // Both forms together are refused.
    let o = oh().with(&["--round", "1", "--round", "@0=2"]).run();
    code(&o, 64);
    has(&o, "`--round R` sets every seat's round");
}

#[test]
fn m13a_create_key_off_path_refused() {
    // A key not at its seat's path is refused, naming its path and the
    // seat's, and ending with the seat-key pointer (spec §4; spec fold
    // "Seat advice simplified": no export named).
    let mut c = oh();
    c.key_path.insert(1, "m/48'/1'/0'/2'".into());
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "seat @1: record 2 is at m/48'/1'/0'/2', not at this seat's path m/270028'/1'/1'; {POINTER}"
        ),
    );
    lacks(&o, "export the key at");
    // At another round's path.
    let mut c = oh();
    c.key_path.insert(0, "m/270028'/1'/32'".into());
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        &format!(
            "seat @0: record 1 is at m/270028'/1'/32', not at this seat's path m/270028'/1'/0'; {POINTER}"
        ),
    );
    // On the wrong network's coin type.
    let mut c = oh();
    c.key_path.insert(0, "m/270028'/0'/0'".into());
    code(&c.run(), 2);
}

#[test]
fn m13a_create_never_generates_seed() {
    // `mr` never generates a seed: a seat without a key is refused.
    let mut c = oh();
    c.no_key = vec![0, 1];
    let o = c.run();
    code(&o, 2);
    has(&o, "`mr` never generates a seed");
    let mut c = oh();
    c.no_key = vec![1];
    let o = c.run();
    code(&o, 2);
    has(&o, "@1 has no key");
    // And there is no flag that would.
    for f in ["--generate", "--new-seed", "--random"] {
        code(&oh().with(&[f]).run(), 64);
    }
}

// ---- the tip ----------------------------------------------------------------

#[test]
fn m13a_create_flag_height() {
    let o = oh().run();
    ok(&o);
    has(&o, "tip = 1,000,000, ≈ ");
    has(&o, "this must be the current tip");
    let mut a = oh().args();
    let k = a.iter().position(|x| x == "--height").unwrap();
    a.drain(k..k + 2);
    let o = mr(&a);
    code(&o, 2);
    has(&o, "create needs the tip: --height H --time T");
}

#[test]
fn m13a_create_flag_time() {
    let mut a = oh().args();
    let k = a.iter().position(|x| x == "--time").unwrap();
    a.drain(k..k + 2);
    let o = mr(&a);
    code(&o, 2);
    has(&o, "create needs the tip: --height H --time T");
    // The time decides the tip's printed date.
    let mut c = oh();
    c.tip = (1_000_000, 1_900_086_400);
    has(&c.run(), "tip = 1,000,000, ≈ 2030-03-18");
}

#[test]
fn m13a_create_flag_accept_tip() {
    // Off mainnet the tip check only warns (mainnet is refused by D7); the
    // flag is taken and a disagreeing tip still mints.
    let mut c = oh();
    c.network = Network::Signet;
    // A time after signet's genesis block (2020-09-01): an earlier one is
    // refused on every network, `--accept-tip` or not (errata E51 item 8).
    c.tip = (1_000_000, 1_700_000_000);
    let o = c.run();
    ok(&o);
    has(&o, "disagree by");
    let o = c.with(&["--accept-tip"]).run();
    ok(&o);
}

#[test]
fn m13a_create_flag_min_lead() {
    // --min-lead 0 is admitted (E36); a lead past epoch 0's deadline moves
    // the first receivable epoch, and a lead no epoch meets is refused.
    ok(&oh().with(&["--min-lead", "0"]).run());
    ok(&oh().with(&["--min-lead", "30d"]).run());
    code(&oh().with(&["--min-lead", "x"]).run(), 64);
}

// ---- the slot table ---------------------------------------------------------

#[test]
fn m13a_create_flag_slots() {
    let f = scratch(
        "m13a-slots.rows",
        "# a comment\nkeep scale:-1\n\nshift:1 keep\n",
    );
    let c = Cr::new("wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))");
    let o = c.clone().table(&["--slots", &f]).run();
    // A shift on a unit with no after() is refused; the rows are read.
    code(&o, 2);
    has(&o, "(slot 2), unit 0");
    let f = scratch("m13a-slots2.rows", "keep scale:-1\nkeep set-wait:1008\n");
    let o = c.table(&["--slots", &f]).run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert_eq!(card.header.slots, 3);
    assert!(matches!(card.header.table, SlotTable::Rows(ref r) if r.len() == 2));
    // An unreadable file is a refusal (exit 1).
    let o = oh().table(&["--slots", "/nonexistent/m13a.rows"]).run();
    code(&o, 32);
    has(&o, "`--slots`: cannot read the file");
}

#[test]
fn m13a_create_flag_preset() {
    let o = oh().table(&["--preset", "classic"]).run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert_eq!(card.header.table, SlotTable::Preset(Preset::Classic.id()));
    let o = oh().table(&["--preset", "none"]).run();
    ok(&o);
    assert_eq!(minted(&o, Network::Testnet).header.slots, 1);
    let o = oh().table(&["--preset", "fancy"]).run();
    code(&o, 2);
    has(&o, "the slot-table presets are none and classic");
}

#[test]
fn m13a_create_classic_no_lock_refused() {
    let o = Cr::new(MULTI).table(&["--preset", "classic"]).run();
    code(&o, 2);
    has(&o, "preset classic needs a lock");
    has(&o, "use preset none, or add-wait or add-deadline rows");
}

#[test]
fn m13a_create_row_missing_target_refused() {
    // `open` on a unit with no lock is an operation on a missing target.
    let f = scratch("m13a-missing.rows", "open keep\n");
    let o = oh().table(&["--slots", &f]).run();
    code(&o, 2);
    has(&o, "(slot 1), unit 0: open");
}

// ---- the epoch axis ---------------------------------------------------------

#[test]
fn m13a_create_flag_delta_blocks() {
    let o = oh().run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.axis.delta_height,
        Some(52_560)
    );
    has(&o, "1 epoch ≈ 347 … 383 days");
}

#[test]
fn m13a_create_flag_delta_seconds() {
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
    let o = Cr::new(t)
        .with(&["--delta-seconds", "31536000", "--accept-set-end"])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.axis.delta_time,
        Some(31_536_000)
    );
}

#[test]
fn m13a_create_flag_epochs() {
    // An unused delta is admitted only with --epochs.
    let o = Cr::new(OLDER)
        .with(&["--delta-blocks", "52560", "--anchor-height", "1100000"])
        .run();
    code(&o, 2);
    has(
        &o,
        "mr: `--delta-blocks`: no slot of this table has a height after(), so the delta is used by no slot, a likely mistake; `--epochs` admits it (anchor-only epochs, §4)",
    );
    let o = Cr::new(OLDER)
        .with(&[
            "--delta-blocks",
            "52560",
            "--anchor-height",
            "1100000",
            "--epochs",
        ])
        .run();
    ok(&o);
}

#[test]
fn m13a_create_epochs_anchor_only() {
    // `create --epochs --delta-blocks N --anchor-height A` on an older()-only
    // template: the card carries the delta and its anchor.
    let o = Cr::new(OLDER)
        .with(&[
            "--epochs",
            "--delta-blocks",
            "52560",
            "--anchor-height",
            "1100000",
        ])
        .run();
    ok(&o);
    let axis = minted(&o, Network::Testnet).header.axis;
    assert_eq!(axis.delta_height, Some(52_560));
    assert_eq!(axis.anchor_height, Some(1_100_000));
    // And with the time kind.
    let o = Cr::new(OLDER)
        .with(&[
            "--epochs",
            "--accept-set-end",
            "--delta-seconds",
            "31536000",
            "--anchor-time",
            "1950000000",
        ])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.axis.anchor_time,
        Some(1_950_000_000)
    );
}

#[test]
fn m13a_create_unused_delta_refused() {
    let o = Cr::new(OLDER)
        .with(&["--delta-blocks", "52560", "--anchor-height", "1100000"])
        .run();
    code(&o, 2);
    has(
        &o,
        "`--delta-blocks`: no slot of this table has a height after(), so the delta is used by no slot, a likely mistake; `--epochs` admits it",
    );
    // A to-deadline row uses it.
    let f = scratch("m13a-todeadline.rows", "keep to-deadline:0\n");
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))";
    let o = Cr::new(t)
        .table(&["--slots", &f])
        .with(&["--delta-blocks", "52560", "--anchor-height", "1100000"])
        .run();
    ok(&o);
}

#[test]
fn m13a_create_anchor_required_iff() {
    // A template after() of the kind is the anchor: --anchor-height refused.
    let o = oh().with(&["--anchor-height", "1100000"]).run();
    code(&o, 2);
    has(
        &o,
        "`--anchor-height`: the template has a height after(), which is the anchor",
    );
    // A delta of a kind the template has no after() of needs its anchor.
    let o = Cr::new(OLDER)
        .with(&["--epochs", "--delta-blocks", "52560"])
        .run();
    code(&o, 2);
    has(&o, "`--delta-blocks` needs `--anchor-height`");
    // An anchor without its delta.
    let o = Cr::new(OLDER).with(&["--anchor-time", "1950000000"]).run();
    code(&o, 64);
    has(&o, "`--anchor-time` without `--delta-seconds`");
}

#[test]
fn m13a_create_delta_required_iff() {
    // A slot producing an after() needs its kind's delta.
    let o = Cr::new(OH).run();
    code(&o, 2);
    has(&o, "height");
    // No delta: no epoch axis, and create says so.
    let o = Cr::new(MULTI).run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert!(!card.header.axis.has_axis());
    has(
        &o,
        "no epoch axis: this card has one epoch, e = 0, and never ends",
    );
}

#[test]
fn m13a_create_flag_anchor_height() {
    let o = Cr::new(OLDER)
        .with(&[
            "--epochs",
            "--delta-blocks",
            "52560",
            "--anchor-height",
            "1200000",
        ])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.axis.anchor_height,
        Some(1_200_000)
    );
}

#[test]
fn m13a_create_flag_anchor_time() {
    let o = Cr::new(OLDER)
        .with(&[
            "--epochs",
            "--accept-set-end",
            "--delta-seconds",
            "31536000",
            "--anchor-time",
            "1960000000",
        ])
        .run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.axis.anchor_time,
        Some(1_960_000_000)
    );
}

#[test]
fn m13a_create_time_delta_post2038_refused() {
    // A time delta at a tip past 0x7FFF_FFFF is refused, naming 2038, with
    // no override.
    let t = "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1950000000))))";
    let mut c = Cr::new(t).with(&["--delta-seconds", "31536000", "--accept-set-end"]);
    c.tip = (1_500_000, 2_200_000_000);
    let o = c.run();
    code(&o, 2);
    has(&o, "past 0x7FFF_FFFF (2038-01-19)");
    // A height delta at such a tip is not refused for it.
    let mut c = oh();
    c.tip = (1_000_000, 2_200_000_000);
    lacks(&c.run(), "2038-01-19");
}

#[test]
fn m13a_create_flag_horizon() {
    let o = oh().with(&["--horizon", "12"]).run();
    ok(&o);
    assert_eq!(minted(&o, Network::Testnet).header.horizon, Some(12));
    has(
        &o,
        "horizon: 12 years: the heir's default scan covers epochs 0 … ",
    );
    // The default writes no field.
    assert_eq!(minted(&oh().run(), Network::Testnet).header.horizon, None);
}

#[test]
fn m13a_create_horizon_lt11_refused() {
    for y in ["0", "10"] {
        let o = oh().with(&["--horizon", y]).run();
        code(&o, 2);
        has(
            &o,
            "the horizon is at least 11 years; 10 is the default and is written by omitting the field",
        );
    }
    // W-14 stage 1: the field holds 11 … 63 (spec §7 `create`, §3
    // *Horizon*), so 32 is taken and 64 is refused.
    let o = oh().with(&["--horizon", "64"]).run();
    code(&o, 2);
    has(
        &o,
        "`--horizon 64`: the horizon field holds 11 … 63 years (§3)",
    );
    // 11 and 32 print the heir's scan.
    for y in ["11", "32"] {
        let o = oh().with(&["--horizon", y]).run();
        ok(&o);
        has(
            &o,
            &format!("horizon: {y} years: the heir's default scan covers"),
        );
    }
}

// ---- letters and fingerprints -----------------------------------------------

#[test]
fn m13a_create_flag_seat_map() {
    let mut c = oh();
    c.seat_map_off = true;
    let o = c
        .clone()
        .with(&["--seat-map", "C,K"])
        .roles(&["alice=creator:C,K"])
        .run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    assert_eq!(card.header.seat_map, SeatMap::Written(vec![2, 10]));
    // The identity map becomes the seat-letter flag.
    let o = c.clone().with(&["--seat-map", "A,B"]).run();
    ok(&o);
    assert_eq!(
        minted(&o, Network::Testnet).header.seat_map,
        SeatMap::Identity
    );
    // A wrong count, or a letter past P.
    let o = c.clone().with(&["--seat-map", "A"]).run();
    code(&o, 2);
    has(&o, "1 letters for 2 seats");
    let o = c.with(&["--seat-map", "A,Q"]).run();
    code(&o, 2);
    has(&o, "`--seat-map`: item 2 is not a letter A … P");
}

#[test]
fn m13a_create_letter_every_seat() {
    // A letter for every seat: from --seeds, --seat-map or --word1.
    let mut c = oh();
    c.seat_map_off = true;
    let o = c.run();
    code(&o, 2);
    has(&o, "seat @0 has no letter");
}

#[test]
fn m13a_create_flag_word1() {
    // --word1 @j=<word> gives one seat's letter from its seed's word 1.
    let mut c = oh();
    c.seat_map_off = true;
    let o = c
        .clone()
        .with(&["--word1", "@0=abandon", "--word1", "@1=bacon"])
        .run();
    ok(&o);
    assert_eq!(minted(&o, Network::Testnet).seat_letters, vec![0, 1]);
    // A word not in the list is refused, naming the nearest.
    let o = c
        .clone()
        .with(&["--word1", "@0=abandonx", "--word1", "@1=bacon"])
        .run();
    code(&o, 2);
    has(&o, "abandon");
    // Typed numbering: on the swapped template typed @0 is stored @1.
    let mut c = Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560"]);
    c.seat_map_off = true;
    let o = c
        .with(&["--word1", "@0=abandon", "--word1", "@1=bacon"])
        .run();
    ok(&o);
    assert_eq!(minted(&o, Network::Testnet).seat_letters, vec![1, 0]);
}

#[test]
fn m13a_create_flag_accept_typed_letter() {
    // Without fingerprints a typed letter nothing confirms is refused
    // unless named.
    let o = oh().with(&["--no-fingerprints"]).run();
    code(&o, 8);
    has(
        &o,
        "pass `--accept-typed-letter @0 --accept-typed-letter @1`",
    );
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
    has(
        &o,
        "on this card a wrong letter cannot be corrected at recovery",
    );
}

#[test]
fn m13a_create_flag_no_fingerprints() {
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
    assert_eq!(
        minted(&o, Network::Testnet).descriptor().tlv.fingerprints,
        None
    );
}

#[test]
fn m13a_create_fp_tlv_default() {
    // Fingerprints TLV on every card by default, from the records.
    let c = oh();
    let o = c.run();
    ok(&o);
    let fps = minted(&o, Network::Testnet)
        .descriptor()
        .tlv
        .fingerprints
        .clone()
        .expect("the TLV");
    assert_eq!(
        fps[0].1,
        c.owners[0].seed().unwrap().master_fingerprint().to_bytes()
    );
    // No Pubkeys TLV: only `upgrade` keys seats.
    assert_eq!(minted(&o, Network::Testnet).descriptor().tlv.pubkeys, None);
}

#[test]
fn m13a_create_seat_fp_required() {
    // A plate without its origin fingerprint and no seed: no fingerprint
    // known for the seat.
    let c = oh();
    let seed = c.owners[0].seed().unwrap();
    let path: bitcoin::bip32::DerivationPath = c.path(0).parse().unwrap();
    let xpub = seed.xpub_at(&path, Network::Testnet).unwrap();
    let kc = mk_codec::KeyCard::new(vec![[0, 0, 0, 0]], None, path, xpub);
    let plate = mk_codec::encode(&kc).unwrap().join(" ");
    let mut a = c.args();
    let k = a.iter().position(|x| x == "--keys").unwrap();
    a[k + 1] = format!("@0={plate}");
    a.push("--accept-tie-mismatch".into());
    let o = mr(&a);
    code(&o, 8);
    has(
        &o,
        "seat 0: no master fingerprint known: give its device record or seed, or re-mint its plate with its origin fingerprint, or pass `--no-fingerprints`",
    );
}

#[test]
fn m13a_create_print_seatmap_unverified() {
    let o = oh().run();
    ok(&o);
    has(&o, "seat map unverified");
}

#[test]
fn m13a_create_print_letter_typed() {
    let o = oh().run();
    ok(&o);
    has(
        &o,
        "seat 1: letter B typed, not checked against a seed (block `avoid` … `cable`)",
    );
    // Typed numbering beside the stored seat.
    let o = Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560"]).run();
    ok(&o);
    has(&o, "seat 0 (typed @1): letter B typed");
}

// ---- the card ---------------------------------------------------------------

#[test]
fn m13a_create_mints_admitting() {
    // The payload md-codec's admitting encoder mints has the bytes the card
    // carries (P is computed unadmitted).
    for c in [
        oh(),
        Cr::new(MULTI),
        Cr::new(LIANA).with(&["--delta-blocks", "52560"]),
    ] {
        let o = c.run();
        ok(&o);
        let d = minted(&o, Network::Testnet).descriptor().clone();
        let admitted = md_codec::encode_payload(&d).expect("admitted");
        let unadmitted = md_codec::encode_payload_unadmitted(&d).expect("unadmitted");
        assert_eq!(admitted, unadmitted);
    }
    // A payload the admitting encoder refuses is refused by the check.
    let f = mr_codec::corpus_m6::f217();
    assert!(matches!(
        mr_codec::card::mint_check(&f),
        Err(mr_codec::Error::MintRefused(_))
    ));
}

#[test]
fn mr_a_mint_check_refuses_authoring_rules() {
    // MD-01: a policy that is no miniscript is admitted by the raw encoder
    // but refused by md-codec's authoring check.
    let untyped = md_codec::decode_md1_string("md1pgfcu49nhed7d0ncqpsfv2z5wyk3r4k03dd9h")
        .expect("historical card");
    assert!(md_codec::encode_payload_unadmitted(&untyped).is_ok());
    assert!(matches!(
        mr_codec::card::mint_check(&untyped),
        Err(mr_codec::Error::MintRefused(_))
    ));
    // MD-02: a key on the card with no recorded origin.
    let mut keyed = md_codec::decode_md1_string("md1pqqgqpsqw3qj3kpgceney").expect("keyless card");
    let mut key = [0u8; 65];
    key[32] = 0x02;
    key[33..].copy_from_slice(&[
        0x79, 0xbe, 0x66, 0x7e, 0xf9, 0xdc, 0xbb, 0xac, 0x55, 0xa0, 0x62, 0x95, 0xce, 0x87, 0x0b,
        0x07, 0x02, 0x9b, 0xfc, 0xdb, 0x2d, 0xce, 0x28, 0xd9, 0x59, 0xf2, 0x81, 0x5b, 0x16, 0xf8,
        0x17, 0x98,
    ]);
    keyed.tlv.pubkeys = Some(vec![(0, md_codec::AccountKey::with_unknown_parent(key))]);
    assert!(md_codec::encode_payload(&keyed).is_ok());
    assert!(matches!(
        mr_codec::card::mint_check(&keyed),
        Err(mr_codec::Error::MintRefused(_))
    ));
}

#[test]
fn mr_a_create_refuses_over_limit_template() {
    // A `wsh()` template over Core's 201-opcode limit type-checks but no
    // spend can satisfy it: create refuses it (exit 2) and names the real
    // cause. 97 nested locks (200 opcodes) still mint.
    let template = |n: u32| {
        let mut i = String::from("older(500)");
        for v in 1..=n {
            i = format!("and_v(v:older({v}),{i})");
        }
        format!("wsh(or_d(pk(@0),and_v(v:pk(@1),{i})))")
    };
    let run = |t: &str| {
        mr(&[
            "--network",
            "signet",
            "create",
            t,
            "--preset",
            "none",
            "--height",
            "324700",
            "--time",
            "1790985704",
            "--keys",
            "@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ",
            "@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn",
            "--seat-map",
            "B,P",
            "--role",
            "owner=creator:B,P",
            "--no-other-cards-on-these-paths",
        ])
    };
    let o = run(&template(98));
    code(&o, 2);
    assert!(
        err(&o).lines().any(|l| l
            == "mr: slot 0, epoch 0: the member is not valid miniscript policy: not sane miniscript: At least one spend path exceeds the resource limits(stack depth/satisfaction size..)"),
        "{}",
        err(&o)
    );
    ok(&run(&template(97)));
}

#[test]
fn m13a_create_roundtrip_decodes() {
    // Every card create issues decodes, as the same card.
    let f = scratch("m13a-rt.rows", "keep shift:1\nkeep shift:2\n");
    for c in [
        oh(),
        oh().table(&["--preset", "classic"]),
        oh().table(&["--slots", &f]),
        Cr::new(MULTI),
        Cr::new(LIANA).with(&["--delta-blocks", "52560"]),
        Cr::preset("3of5-2heirs"),
        Cr::new(OH_SWAPPED).with(&["--delta-blocks", "52560", "--horizon", "15"]),
    ] {
        let o = c.run();
        ok(&o);
        let strings = card_strings(&o);
        let card = minted(&o, Network::Testnet);
        let set_id = line_starting(&o, "set id: ");
        assert_eq!(set_id, format!("set id: {}", card.set_id().to_hex()));
        let mut a = vec!["decode".to_owned()];
        a.extend(strings);
        a.extend(["--network".into(), "testnet".into()]);
        let d = mr(&a);
        code(&d, 0);
        has(&d, &set_id);
    }
}

#[test]
fn m13a_create_print_digest() {
    let o = oh().run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    let ls = lines(&o);
    let at = ls.iter().position(|l| l.starts_with("set id: ")).unwrap();
    assert_eq!(
        ls[at + 1],
        format!("card digest: {}", card.digest().to_hex())
    );
}

/// A template of 16 tap leaves, each `pk(@k)` under `locks` older() locks.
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
    // One file per call: several tests use it in parallel.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    scratch(
        &format!("m13a-big-{}-{k}.rows", std::process::id()),
        &rows.join("\n"),
    )
}

#[test]
fn m13a_create_card_over_capacity_refused() {
    // Content over 64 × 45 = 2,880 bytes is refused up front, with the size
    // and the bound; just under it mints as a chunked card.
    let f = big_rows();
    let o = Cr::new(&big(18)).table(&["--slots", &f]).run();
    code(&o, 2);
    has(&o, "over the chunked capacity of 64 × 45 = 2,880 bytes");
    let o = Cr::new(&big(14)).table(&["--slots", &f]).run();
    ok(&o);
    assert!(card_strings(&o).len() > 50);
}

#[test]
fn m13a_create_capacity_refusal_print() {
    let f = big_rows();
    let o = Cr::new(&big(18)).table(&["--slots", &f]).run();
    code(&o, 2);
    // (Fold I: the header's 8 + 6 flags and `create`'s shape table, 13 bits
    // more than the twelve flags, take the content from 3,112 bytes to
    // 3,114.)
    has(
        &o,
        "this card's content is 3,114 bytes (header and pad 1,203 bytes, payload P 1,911 bytes), 234 bytes over the chunked capacity of 64 × 45 = 2,880 bytes: shrink the slot table (fewer rows or the `classic` preset), or leave out the Fingerprints TLV (4 bytes a seat) with `--no-fingerprints`",
    );
    // Without the TLV the lever names the slot table only.
    let mut c = Cr::new(&big(20)).table(&["--slots", &f]);
    c.extra.push("--no-fingerprints".into());
    for j in 0..16 {
        c.extra
            .extend(["--accept-typed-letter".into(), format!("@{j}")]);
    }
    let o = c.run();
    code(&o, 2);
    has(
        &o,
        "shrink the slot table (fewer rows or the `classic` preset)",
    );
    lacks(&o, "--no-fingerprints`");
}

#[test]
fn m13a_create_repeated_placeholder_refused() {
    // The lexer's refusal, before any miniscript parse, in wsh() and tr().
    for t in [
        "wsh(or_d(pk(@0),and_v(v:pk(@0),older(5000))))",
        "tr(UNSPENDABLE(liana),{pk(@0),and_v(v:pk(@0),older(5000))})",
    ] {
        // No key: the template is refused before any key is read.
        let mut c = Cr::new(t);
        c.no_key = vec![0];
        c.seat_map_off = true;
        c.roles = Some(vec!["alice=creator:A".into()]);
        let o = c.run();
        code(&o, 2);
        has(
            &o,
            "placeholder @0 occurs 2 times: no BIP 388 signer can register this set's members",
        );
    }
}

#[test]
fn m13a_create_removed_flags_rejected() {
    // Spec §7 create "Removed": the parser rejects each.
    for f in [
        &["--hot-seed", "x"][..],
        &["--hot-passphrase", "x"],
        &["--accept-12-word", "hot"],
        &["--hot-letter", "K"],
        &["--fingerprints"],
        &["--seat-map-from-fingerprints"],
        &["--single-owner"],
        &["--no-seat-map"],
        &["--no-mk1"],
        &["--range", "0..1"],
        &["--accept-stub"],
        &["--accept-stub-mismatch"],
        &["--accept-stubs"],
        &["--hot-on-lower"],
        &["--no-retired-child"],
    ] {
        let o = oh().with(f).run();
        code(&o, 64);
        if f[0] == "--accept-12-word" {
            // Still a flag, of seed positions: `hot` is not one (the value
            // is named by its position, review M13a r5, errata E47).
            has(
                &o,
                "error: invalid value for '--accept-12-word <n>' at position",
            );
        } else {
            // A word near a flag of today is not echoed.
            let t = match f[0] {
                "--accept-stub-mismatch" => "error: unexpected argument at position".to_owned(),
                f => format!("error: unexpected argument '{f}' found"),
            };
            has(&o, &t);
        }
    }
}

#[test]
fn m13a_create_sibling_mandatory() {
    let mut c = oh();
    c.sibling.clear();
    let o = c.run();
    code(&o, 64);
    has(
        &o,
        "the sibling question is mandatory: pass every existing mr1 or md1 card of yours on these origin paths with --sibling CARD, or attest there is none with --no-other-cards-on-these-paths",
    );
}

#[test]
fn m13a_create_flag_no_other_cards_on_these_paths() {
    // The attestation answers the sibling question.
    let o = oh().run();
    ok(&o);
}

#[test]
fn m13a_create_flag_accept_tie_mismatch() {
    // A plate that names another wallet, with none that names the one being
    // made, is refused, unless the flag.
    let c = oh();
    let seed = c.owners[0].seed().unwrap();
    let path: bitcoin::bip32::DerivationPath = c.path(0).parse().unwrap();
    let xpub = seed.xpub_at(&path, Network::Testnet).unwrap();
    let kc = mk_codec::KeyCard::new(
        vec![[0xde, 0xad, 0xbe, 0xef]],
        Some(seed.master_fingerprint()),
        path,
        xpub,
    );
    let plate = mk_codec::encode(&kc).unwrap().join(" ");
    let mut a = c.args();
    let k = a.iter().position(|x| x == "--keys").unwrap();
    a[k + 1] = format!("@0={plate}");
    let o = mr(&a);
    code(&o, 1);
    has(
        &o,
        "plate 1 names deadbeef. Do not make a plate again with ",
    );
    has(&o, "pass --accept-tie-mismatch to mr create, and compare");
    a.push("--accept-tie-mismatch".into());
    let o = mr(&a);
    ok(&o);
    has(&o, "Accepted by --accept-tie-mismatch.");
}

#[test]
fn m13a_create_print_tie_and_md1_00() {
    let c = oh();
    let o = c.run();
    ok(&o);
    let card = minted(&o, Network::Testnet);
    let ties = mr_codec::ties::CardTies::of_card_with(&card, &|i| {
        let rec = c.record(u32::from(i));
        rec.split_once(']')?.1.parse().ok()
    })
    .unwrap();
    let t = mr_codec::ties::tie_hex(&ties.shapes[0].tie.known().unwrap());
    has(
        &o,
        &format!("wallet tie: {t} (the --tie {t} of every mk encode line)"),
    );
    let md1 = card.md1_00().unwrap();
    let ls = lines(&o);
    let at = ls.iter().position(|l| l == "(0, 0) md1 card:").unwrap();
    assert_eq!(ls[at + 1], format!("  {}", md1.strings[0]));
}
