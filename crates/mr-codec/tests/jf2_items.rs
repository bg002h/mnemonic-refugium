//! Journeys re-run fix log (phase JF2, errata E52): the library rows of
//! the journeys re-run's fix list. Each batch appends its rows.

use crate::m3_common;
use crate::m9_common;

use std::str::FromStr;

use bitcoin::bip32::{DerivationPath, Fingerprint, Xpriv, Xpub};
use bitcoin::secp256k1::Secp256k1;
use mr_codec::export::conf_note_lines;
use mr_codec::plates::{parse_record, read_key, unhardened_record_warning};
use mr_codec::{Error, Network};

/// A public testnet xpub (a test seed's at `m/499'/1'/0'`, the build's old
/// placeholder purpose: a depth-3 key at child 0', as a seat-0 key at
/// `m/270028'/1'/0'` is; the record tests read only its depth and child).
const TPUB: &str = "tpubDC7PmqTNh61xp4xuiYaAadYX3nzDBAeuGNpc89XMQLnAwquwCxPgrwnPqt3cbfe3aVevVaABgNLETSU2jrBGYNXubxxAc8vJXmCVqNYt92r";

/// The hint a refusal of shell-merged records carries (errata E52 R2-2).
const HINT: &str = "; if a shell merged records, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)";

#[test]
fn jf2_2_read_key_merged_records_hint() {
    // J1 N2: `--keys @0=[fp/270028'/1'/0']X @1=[fp/270028'/1'/1']Y` unquoted
    // reaches `mr` as one value, `[fp/270028/1/0]X @1=[fp/270028/1/1]Y`: two
    // strings, two `]`, no `'`. The refusal names the cause.
    let a = format!("[f422b5bc/270028/1/0]{TPUB}");
    let b = format!("@1=[4b79d969/270028/1/1]{TPUB}");
    let e = read_key(1, &[&a, &b]).unwrap_err().to_string();
    assert!(e.ends_with(HINT), "{e}");
    assert!(
        e.starts_with("key 1: neither an mk1 plate nor a `[fingerprint/path]xpub` record"),
        "{e}"
    );
    // A record whose path lost its `'`s and whose xpub then fails.
    let c = format!("[f422b5bc/270028/1/0]{TPUB}x");
    let e = read_key(1, &[&c]).unwrap_err().to_string();
    assert!(e.ends_with(HINT), "{e}");
    // A refusal with no sign of merging carries no hint.
    for s in [
        "notakey",
        "[f422b5bc/270028'/1'/0']tpubX",
        "[f422b5bc/270028h/1h/0h]tpubX",
    ] {
        let e = read_key(1, &[s]).unwrap_err().to_string();
        assert!(!e.contains("shell"), "{s}: {e}");
    }
    // Records that parse are untouched, in either spelling.
    for p in ["270028'/1'/0'", "270028h/1h/0h"] {
        assert!(read_key(1, &[&format!("[f422b5bc/{p}]{TPUB}")]).is_ok());
    }
}

#[test]
fn jf2_2_unhardened_record_warning() {
    // Review r1 M-2: a record whose path has no hardened step parses; it
    // draws a warning naming the key by its position, never its text
    // (errata E47). Since errata E52 R2-3 the xpub must sit at the path,
    // so a record whose `'`s a shell stripped from a Refugium path is
    // refused instead (`jf2_3_record_depth_child_checked`); the warning is
    // left for a key that really sits at an unhardened path.
    let want = "key 1: the record's path has no hardened step, unlike every Refugium path `m/Pr'/coin'/(32·r + i)'` (spec §3); if a shell stripped its `'`s, quote each record, or write the path with h: an unquoted `'` opens a shell quote (`--keys \"@0=[fp/270028'/1'/0']xpub\"`, or `@0=[fp/270028h/1h/0h]xpub`)";
    let (fp, x) = key_at("m/270028/1/0");
    let k = read_key(1, &[&format!("[{fp}/270028/1/0]{x}")]).unwrap();
    assert_eq!(unhardened_record_warning(&k).as_deref(), Some(want));
    // A path with any hardened step, or none at all, draws none.
    for p in ["270028'/1'/0'", "270028h/1h/0h", "48'/1/0", ""] {
        let (fp, x) = key_at(&format!("m/{p}").trim_end_matches('/').replace('h', "'"));
        let s = if p.is_empty() {
            format!("[{fp}]{x}")
        } else {
            format!("[{fp}/{p}]{x}")
        };
        let k = read_key(1, &[&s]).unwrap();
        assert_eq!(unhardened_record_warning(&k), None, "{p}");
    }
}

// ---- review r2 fold (errata E52 "review r2 fold") ----

/// Core's refusal, as `ArgsManager::GetChainArg` throws it
/// (`src/common/args.cpp` v31.0 L840).
const CORE_REFUSAL: &str = "\"Invalid combination of -regtest, -signet, -testnet, -testnet4 and -chain. Can use at most one.\"";

#[test]
fn jf2_1_conf_note_drop_only_own_network() {
    // Review r2 M-1: dropping the printed option is right only when
    // bitcoin.conf selects the run's own network (for a testnet run, a
    // testnet4 one too: owner ruling, a testnet4 node takes `-testnet4`).
    // A file that selects another network is refused the same way, but
    // the node is on another chain: the note says so and keeps the option.
    // Review r3 N-1 (errata E52 "R2-3, R2-5 batch"): the note is three
    // lines, each headed `bitcoin.conf:`, none starting `printf `.
    let want = |net: &str, sel: &str, flag: &str, other: &str| {
        vec![
            format!(
                "bitcoin.conf: if yours selects {net} ({sel}), Core refuses a second choice: {CORE_REFUSAL}"
            ),
            format!(
                "bitcoin.conf: then drop `{flag}` from each call here, and the file's choice applies"
            ),
            format!(
                "bitcoin.conf: if yours selects another network (another `chain=` line, or a line such as `{other}`), do not drop `{flag}`: that node is on another network than this run, and a scan there would read the wrong chain"
            ),
        ]
    };
    assert!(conf_note_lines(Network::Main).is_empty());
    assert_eq!(
        conf_note_lines(Network::Signet),
        want("signet", "a `chain=signet` line", "-signet", "testnet4=1")
    );
    assert_eq!(
        conf_note_lines(Network::Testnet),
        want(
            "testnet or testnet4",
            "a `chain=test` or `chain=testnet4` line, or `testnet4=1`",
            "-testnet",
            "signet=1"
        )
    );
    assert_eq!(
        conf_note_lines(Network::Regtest),
        want("regtest", "a `chain=regtest` line", "-regtest", "signet=1")
    );
    for n in Network::ALL {
        for l in conf_note_lines(n) {
            assert!(
                l.chars().count() <= 240,
                "{} characters: {l}",
                l.chars().count()
            );
            assert!(!l.starts_with("printf "), "{l}");
        }
    }
}

// ---- R2-3: a record's xpub must sit at its path ----

/// A fixed test seed's master fingerprint and its xpub at `path` (testnet).
fn key_at(path: &str) -> (Fingerprint, Xpub) {
    let secp = Secp256k1::new();
    let m = Xpriv::new_master(bitcoin::NetworkKind::Test, &[7u8; 32]).unwrap();
    let p = DerivationPath::from_str(path).unwrap();
    let x = Xpub::from_priv(&secp, &m.derive_priv(&secp, &p).unwrap());
    (m.fingerprint(&secp), x)
}

#[test]
fn jf2_3_record_depth_child_checked() {
    // J4 N1: `[fp/270028'/1'/1']` followed by the xpub at m/84'/1'/0' (depth
    // 3, child 0') was taken as the seat's key, and the card minted. Spec
    // §7 `create` L8805-8808: "a key at any other path is refused, naming
    // the path to export it at". The record's xpub must sit at its path:
    // its depth is the path's length and its child number the path's last
    // step (mk-codec's own check, `bytecode/encode.rs`, which `mk encode`
    // applies to the printed command). Named by position (errata E47).
    let (fp, x) = key_at("m/84'/1'/0'");
    let e = read_key(2, &[&format!("[{fp}/270028'/1'/1']{x}")])
        .unwrap_err()
        .to_string();
    assert_eq!(
        e,
        "key 2: the record's xpub is at depth 3, child 0', not at m/270028'/1'/1' (depth 3, child 1'): the device exported another path; export the key at m/270028'/1'/1'"
    );
    // A depth that differs, with the same child.
    let e = read_key(1, &[&format!("[{fp}/270028'/0']{x}")])
        .unwrap_err()
        .to_string();
    assert_eq!(
        e,
        "key 1: the record's xpub is at depth 3, child 0', not at m/270028'/0' (depth 2, child 0'): the device exported another path; export the key at m/270028'/0'"
    );
    // A child that differs only in hardening.
    let (fp, y) = key_at("m/270028'/1'/0");
    let e = read_key(1, &[&format!("[{fp}/270028'/1'/0']{y}")])
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("is at depth 3, child 0, not at m/270028'/1'/0' (depth 3, child 0')"),
        "{e}"
    );
    // The master's empty path: depth 0, child 0 (as mk-codec reads it).
    let e = read_key(1, &[&format!("[{fp}]{x}")])
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("is at depth 3, child 0', not at m (depth 0, child 0)"),
        "{e}"
    );
    let (mfp, mx) = key_at("m");
    assert!(read_key(1, &[&format!("[{mfp}]{mx}")]).is_ok());
    // A key at its path, in either spelling, is read.
    let (fp, z) = key_at("m/270028'/1'/1'");
    for p in ["270028'/1'/1'", "270028h/1h/1h", "270028'/1h/1'"] {
        let k = read_key(1, &[&format!("[{fp}/{p}]{z}")]).unwrap();
        assert_eq!(k.xpub, z);
    }
    // A Refugium record whose `'`s a shell stripped: refused, with the
    // shell hint (errata E52 R2-2).
    let e = read_key(1, &[&format!("[{fp}/270028/1/1]{z}")])
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("key 1: the record's path has no hardened step, but its xpub's last step is hardened: if a shell stripped its `'`s"),
        "{e}"
    );
    assert!(!e.contains("export the key at"), "{e}");
    // The one hint, not also the merged-records one (errata E54 J4 N2).
    assert!(e.ends_with(mr_codec::plates::STRIPPED_RECORD_HINT), "{e}");
    assert_eq!(e.matches("quote each record").count(), 1, "{e}");
    // `parse_record`, which every verb's `--keys` reaches, refuses alike.
    assert!(parse_record(1, &format!("[{fp}/270028'/1'/0']{z}")).is_err());
}

// ---- R2-5: an mk1 plate's checksum verifies, never corrects ----

/// An mk1 plate that names one wallet of the test seed at `path`: its strings.
fn plate_at(path: &str) -> Vec<String> {
    let (fp, x) = key_at(path);
    let kc = mk_codec::KeyCard::new(
        vec![[1, 2, 3, 4]],
        Some(fp),
        DerivationPath::from_str(path).unwrap(),
        x,
    );
    mk_codec::encode(&kc).unwrap()
}

/// `s` with the data-part character at `at` (after `mk1`) substituted.
fn substitute(s: &str, at: usize) -> String {
    let mut c: Vec<char> = s.chars().collect();
    let i = 3 + at;
    c[i] = if c[i] == 'q' { 'p' } else { 'q' };
    c.into_iter().collect()
}

fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

#[test]
fn jf2_5_plate_checksum_per_string() {
    // J7 N1: `mk_codec::decode` corrects up to 4 substitutions per string,
    // so a mis-engraved plate passed `verify`. Spec §3 L4011-4016: a
    // reading verb "verifies only and refuses a string that is not a valid
    // codeword; it never corrects silently", as `mr` already does for its
    // own cards, md1 (`--against`) and ms1. Each string is checked, named
    // by its place in the plate, and `mk repair` named.
    // Every mk1 plate with an xpub is chunked (its 73-byte compact xpub
    // fills more than one string): string 1 is in the long code, the last
    // in the long or the regular one, by the path's length. Both codes are
    // checked.
    let code = |s: &String| mk_codec::string_layer::decode_string(s).unwrap().code;
    let long = mk_codec::string_layer::BchCode::Long;
    let regular = mk_codec::string_layer::BchCode::Regular;
    let plates = [plate_at("m/270028'/1'/0'"), plate_at("m/48'/1'/0'/2'")];
    assert_eq!(plates[0].iter().map(code).collect::<Vec<_>>(), [long, long]);
    assert_eq!(
        plates[1].iter().map(code).collect::<Vec<_>>(),
        [long, regular]
    );
    let corrected = |k: usize, j: usize| {
        format!(
            "key {k}, string {j} of 2: the mk1 checksum does not verify: a character was typed or engraved wrong (`mk repair` corrects up to 4 substituted characters and names them); check what you typed against the plate, then type it again, or re-engrave the plate if the plate itself is wrong"
        )
    };
    let uncorrectable = |j: usize| {
        format!(
            "key 1, string {j} of 2: the mk1 checksum does not verify and cannot be corrected: more than 4 substitutions, or a character left out or added (which `mk repair` does not correct): count its characters and check each against the plate; `mk repair` corrects up to 4 substituted characters"
        )
    };
    for p in &plates {
        // The clean plate is read.
        assert!(read_key(1, &refs(p)).is_ok());
        for j in 0..2 {
            for subs in [1usize, 4] {
                let mut q = p.clone();
                for n in 0..subs {
                    q[j] = substitute(&q[j], 5 + 7 * n);
                }
                // The decoder alone would take it.
                assert!(mk_codec::decode(&refs(&q)).is_ok());
                let e = read_key(3, &refs(&q)).unwrap_err().to_string();
                assert_eq!(e, corrected(3, j + 1), "string {j}, {subs} substitutions");
                assert!(matches!(
                    read_key(3, &refs(&q)),
                    Err(Error::PlateChecksum {
                        position: 3,
                        string,
                        of: 2,
                        uncorrectable: false
                    }) if string == j + 1
                ));
            }
            // A character left out: the string cannot be corrected (J7 N7).
            let mut q = p.clone();
            q[j].remove(20);
            let e = read_key(1, &refs(&q)).unwrap_err().to_string();
            assert_eq!(e, uncorrectable(j + 1), "string {j}");
        }
    }
    // Five substitutions: beyond the code (or, rarely, a wrong codeword
    // within 4 of it, which is refused as corrected).
    let mut q = plates[1].clone();
    for n in 0..5 {
        q[1] = substitute(&q[1], 2 + 9 * n);
    }
    let e = read_key(1, &refs(&q)).unwrap_err().to_string();
    assert!(
        e.starts_with("key 1, string 2 of 2: the mk1 checksum does not verify"),
        "{e}"
    );
    let p = &plates[0];
    // Upper case is the same plate (BIP 173 form); its checksum verifies.
    let up: Vec<String> = p.iter().map(|s| s.to_uppercase()).collect();
    assert!(read_key(1, &refs(&up)).is_ok());
}

// ---- R2-4: a tap leaf with k >= 3 signatures is costed and checked exactly ----

/// Seats `@0 … @(n-1)` as a key list.
fn seats(n: usize) -> String {
    (0..n)
        .map(|i| format!("@{i}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// `text` with `@i` as a real key (`i` up to 31) and `NUMS` as the H point,
/// for rust-miniscript's own figure.
fn keyed(text: &str) -> String {
    use bitcoin::secp256k1::SecretKey;
    let secp = Secp256k1::new();
    let mut out = text.to_owned();
    // Longest index first, so `@1` does not eat `@10`'s prefix.
    for i in (0..32u8).rev() {
        let mut b = [0u8; 32];
        b[31] = i + 1;
        let pk = bitcoin::PublicKey::new(SecretKey::from_slice(&b).unwrap().public_key(&secp));
        out = out.replace(&format!("@{i}"), &pk.to_string());
    }
    out.replace("NUMS", &format!("02{}", mr_codec::tree::NUMS_X_ONLY_HEX))
}

/// Slot 0's member's every path weight, after the cost self-check.
fn costs(text: &str) -> Result<Vec<u64>, Error> {
    let axis = if text.contains("after(") {
        m9_common::hx(52_560)
    } else {
        m9_common::NONE
    };
    let e = m9_common::ev(text, axis, &[]);
    Ok(
        mr_codec::cost::tree_costs(e.member(0, 0).unwrap().tree().unwrap())?
            .into_iter()
            .map(|c| c.weight_wu)
            .collect(),
    )
}

/// rust-miniscript's `max_weight_to_satisfy()` of `text` (vendored source,
/// `descriptor/tr/mod.rs` and `segwitv0.rs`: the witness only, the stack
/// count left out as a difference from an empty witness; a Schnorr
/// signature counted at 66 bytes, `extra_props.rs` `pk_k` and `multi_a`:
/// `(n - k) + 66 * k`; an ECDSA one at 73).
fn max_weight(text: &str) -> u64 {
    miniscript::Descriptor::<bitcoin::PublicKey>::from_str(&keyed(text))
        .unwrap()
        .max_weight_to_satisfy()
        .unwrap()
        .to_wu()
}

#[test]
fn jf2_4_tap_leaf_signatures_cost_exact() {
    // J2 N1: `tr(…,multi_a(3,…))` was refused "spending cost self-check:
    // the largest path weighs 601 WU, max_weight_to_satisfy gives 439 WU".
    // The planner's figure is right: BIP 341 L139 and BIP 342 L116, a
    // signature with the default sighash is 64 bytes (65 with its push);
    // `max_weight_to_satisfy` counts each Schnorr signature at 66 (a
    // sighash byte), and leaves out the stack count (1 WU). The two cancel
    // for one signature and differ by k - 1 for k.
    //
    // Hand counts (WU; 164 for the 41 non-witness bytes; one leaf, so the
    // control block is 33 with its length 34; BIP 387 L43 / BIP 342 L77:
    // `<pk> CHECKSIG <pk> CHECKSIGADD … <k> NUMEQUAL`, a key push 33, each
    // CHECKSIG(ADD) 1, `<k>` and NUMEQUAL 1 each, witness one item per key,
    // a signature or the empty vector):
    // - multi_a(3,5): script 5 · 34 + 2 = 172 (173 with its length); count 1
    //   + 3 · 65 + 2 empty + 173 + 34 = 405: 569.
    // - multi_a(8,15): script 15 · 34 + 2 = 512 (515: a length of 3 bytes
    //   from 253 on); 1 + 8 · 65 + 7 + 515 + 34 = 1,077: 1,241.
    // - and_v(v:pk,and_v(v:pk,pk)): script 34 · 3 = 102 (103); 1 + 3 · 65 +
    //   103 + 34 = 333: 497.
    // - J2's two leaves (the multi_a(3,5) leaf with a sibling, the control
    //   block 65 with its length 66): 1 + 197 + 173 + 66 = 437: 601.
    // - wsh(multi(3,5)), for contrast (ECDSA 73 on both sides): script 1 +
    //   5 · 34 + 1 + 1 = 173 (174); count 1 + dummy 1 + 3 · 73 + 174 = 395:
    //   559. wsh(multi(8,15)): script 1 + 15 · 34 + 2 = 513 (516); 1 + 1 +
    //   8 · 73 + 516 = 1,102: 1,266.
    let tap = [
        (format!("tr(NUMS,multi_a(3,{}))", seats(5)), 569u64, 3u64),
        (format!("tr(NUMS,sortedmulti_a(3,{}))", seats(5)), 569, 3),
        (format!("tr(NUMS,multi_a(8,{}))", seats(15)), 1_241, 8),
        (format!("tr(NUMS,sortedmulti_a(8,{}))", seats(15)), 1_241, 8),
        (
            "tr(NUMS,and_v(v:pk(@0),and_v(v:pk(@1),pk(@2))))".to_owned(),
            497,
            3,
        ),
        (
            format!(
                "tr(NUMS,{{multi_a(3,{}),and_v(v:pk(@5),after(1260000))}})",
                seats(5)
            ),
            601,
            3,
        ),
        (format!("tr(NUMS,multi_a(2,{}))", seats(3)), 435, 2),
    ];
    for (text, want, k) in &tap {
        let w = costs(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(w.iter().max(), Some(want), "{text}: {w:?}");
        // Against rust-miniscript's own figure: each signature 1 byte
        // heavier there, and the stack count's 1 WU lighter.
        assert_eq!(want + k, 164 + max_weight(text) + 1, "{text}");
    }
    for (text, want) in [
        (format!("wsh(multi(3,{}))", seats(5)), 559u64),
        (format!("wsh(multi(8,{}))", seats(15)), 1_266),
    ] {
        let w = costs(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(w.iter().max(), Some(&want), "{text}: {w:?}");
        assert_eq!(want, 164 + max_weight(&text) + 1, "{text}");
    }
}

// ---- R2-7: the closing checklist's step for a passphrase seed -------------

#[test]
fn jf2_7_passphrase_seed_lines() {
    // J4 N7, J6 N1: the read verbs take no passphrase yet (FOLLOWUP
    // `mr-m11-passphrase-prompt`), so a set whose seed has one gets a
    // records-only step for it beside spec §6's lines (L8226-8236): its
    // seats confirmed by their device records, or, for the hot child's
    // parent, the hot child's own words given in its place.
    use mr_codec::guard::{PassphraseSeed, passphrase_seed_lines};
    let lines = passphrase_seed_lines(
        Network::Signet,
        &[
            PassphraseSeed {
                seed: 2,
                letter: 'B',
                seats: vec![1, 3],
                hot_seat: None,
                closed_holder: false,
                loose_holder: true,
                zero_seats: Vec::new(),
                exact: false,
            },
            PassphraseSeed {
                seed: 1,
                letter: 'A',
                seats: Vec::new(),
                hot_seat: Some(0),
                closed_holder: false,
                loose_holder: true,
                zero_seats: Vec::new(),
                // Errata E196: its passphrase has an edge.
                exact: true,
            },
        ],
    );
    assert_eq!(
        lines,
        vec![
            "seed 2 (letter B) has a passphrase: each `mr verify` run above that types seed 2, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds".to_owned(),
            "seed 1 (letter A) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N` and `--passphrase-exact`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds".to_owned(),
        ]
    );
    assert!(passphrase_seed_lines(Network::Signet, &[]).is_empty());
}

// ---- R2-6 (review r1 I-1): two seats of one letter -------------------------

/// Seats @0 and @1 both of letter A (letters are 16 values: a shared
/// letter is common), seat @0's seed given right and a wrong seed of
/// letter A for seat @1: the refusal names the wrong seed, never seat
/// @0's own (errata E52 "Minors M1: review r1 fold").
fn same_letter_case(keyed: Vec<u8>) -> mr_codec::corpus_m10a::SeatCase {
    use mr_codec::corpus_m10a::{SeatCase, SeedSpec};
    let mut s = SeatCase::new(
        "wsh(multi(2,@0,@1,@2))",
        vec![
            SeedSpec::tag(0, "a"),
            SeedSpec::tag(0, "a-two"),
            SeedSpec::tag(2, "c"),
        ],
        mr_codec::plates::SeatVerb::Verify,
    );
    s.keyed = keyed;
    s
}

fn same_letter_refusal(keyed: Vec<u8>, seeds: Vec<mr_codec::corpus_m10a::SeedSpec>) -> Error {
    let mut s = same_letter_case(keyed);
    s.seeds = seeds;
    s.run().unwrap_err()
}

fn assert_names_wrong_seed(e: &Error) {
    use mr_codec::corpus_m10a::SeedSpec;
    let fp = |s: &SeedSpec| s.seed().unwrap().master_fingerprint().to_string();
    match e {
        Error::SeatNoFingerprintSeed {
            seat,
            letter,
            seed,
            seed_fp,
            card_fp,
            ..
        } => {
            assert_eq!((*seat, *letter), (1, 'A'), "{e}");
            assert_eq!(*seed, 2, "{e}");
            assert_eq!(seed_fp, &fp(&SeedSpec::tag(0, "a-wrong")), "{e}");
            assert_eq!(card_fp, &fp(&SeedSpec::tag(0, "a-two")), "{e}");
        }
        other => panic!("{other}"),
    }
    assert!(!e.to_string().contains(&fp(&SeedSpec::tag(0, "a"))), "{e}");
}

#[test]
fn jf2_6_same_letter_seats_name_wrong_seed() {
    use mr_codec::corpus_m10a::SeedSpec;
    let right = SeedSpec::tag(0, "a");
    let wrong = SeedSpec::tag(0, "a-wrong");
    let c = SeedSpec::tag(2, "c");
    // The right seed for @0 given first, then the wrong one for @1.
    let e = same_letter_refusal(Vec::new(), vec![right.clone(), wrong.clone(), c.clone()]);
    assert_names_wrong_seed(&e);
}

#[test]
fn jf2_6_same_letter_keyed_seat_names_wrong_seed() {
    use mr_codec::corpus_m10a::SeedSpec;
    let right = SeedSpec::tag(0, "a");
    let wrong = SeedSpec::tag(0, "a-wrong");
    let c = SeedSpec::tag(2, "c");
    // Seat @1 keyed: (a0)'s keyed-seat check refuses it.
    let e = same_letter_refusal(vec![1], vec![right.clone(), wrong.clone(), c.clone()]);
    assert_names_wrong_seed(&e);
    // With no wrong seed of the letter (seat @0's seed only), no seed is
    // named: the refusal has no tail.
    let e = same_letter_refusal(vec![1], vec![right, c]);
    assert!(
        matches!(
            e,
            Error::SeatNoFingerprintSeed {
                seat: 1,
                seed: 0,
                ..
            }
        ),
        "{e}"
    );
    assert!(
        e.to_string().ends_with("no given seed has its fingerprint"),
        "{e}"
    );
}

#[test]
fn jf2_7_passphrase_hot_parent_with_seats() {
    // Review r1 N-3: a passphrase seed that fills a cold seat and is the
    // hot child's parent kept only the records-only clause; the hot seat
    // then needs the hot child's own words, which its step says.
    use mr_codec::guard::{PassphraseSeed, passphrase_seed_lines};
    let lines = passphrase_seed_lines(
        Network::Testnet,
        &[PassphraseSeed {
            seed: 1,
            letter: 'A',
            seats: vec![1],
            hot_seat: Some(0),
            closed_holder: false,
            loose_holder: true,
            zero_seats: Vec::new(),
            exact: false,
        }],
    );
    assert_eq!(
        lines,
        vec![
            "seed 1 (letter A) has a passphrase: each `mr verify` run above that types seed 1, and each run of its holder's at their kit, adds `--passphrase-stdin N`, N its position among the seeds that run types, and takes its passphrase on the line after the empty line that ends the seeds".to_owned(),
        ]
    );
}

// ---- R2-6 (review r2 I-1, N-1): a seed that fills a seat is never named ----

/// The hot shape of review r2 I-1: keyed cold seat @0 of letter A, hot
/// seat @3 whose child's parent P (`A13`) also has letter A. P fills hot
/// seat @3 through its child, so it is never named at seat @0's refusal
/// (errata E52 "Minors M1: review r2 fold").
fn hot_parent_case(
    template: &str,
    owners: Vec<mr_codec::corpus_m10a::SeedSpec>,
    keyed: Vec<u8>,
    seeds: Vec<mr_codec::corpus_m10a::SeedSpec>,
    verb: mr_codec::plates::SeatVerb,
) -> mr_codec::corpus_m10a::SeatCase {
    use mr_codec::corpus_m10a::{SeatCase, SeedSpec};
    let child = SeedSpec::child(0, "A13", 24, 0);
    let mut s = SeatCase::new(template, owners, verb);
    s.keyed = keyed;
    s.hot = Some(mr_codec::seating::HotEntry {
        parent: 0,
        length: mr_codec::header::ChildLength::Words24,
        index: 0,
        child_letter: child.seed().unwrap().letter(),
    });
    s.seeds = seeds;
    s
}

fn fp_of(s: &mr_codec::corpus_m10a::SeedSpec) -> String {
    s.seed().unwrap().master_fingerprint().to_string()
}

#[test]
fn jf2_6_hot_parent_never_named() {
    use mr_codec::corpus_m10a::SeedSpec;
    use mr_codec::plates::SeatVerb;
    let (a, b, c) = (
        SeedSpec::tag(0, "a"),
        SeedSpec::tag(1, "b"),
        SeedSpec::tag(2, "c"),
    );
    let p = SeedSpec::tag(0, "A13");
    let w = SeedSpec::tag(0, "a-wrong");
    let owners = vec![
        a.clone(),
        b.clone(),
        c.clone(),
        SeedSpec::child(0, "A13", 24, 0),
    ];
    const T: &str = "wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(144))))";
    for verb in [SeatVerb::Verify, SeatVerb::Member] {
        for keyed in [vec![0], vec![0, 3]] {
            // Seat @0's seed not held, the hot parent given: no seed named.
            let e = hot_parent_case(
                T,
                owners.clone(),
                keyed.clone(),
                vec![p.clone(), b.clone(), c.clone()],
                verb,
            )
            .run()
            .unwrap_err();
            assert!(
                matches!(
                    e,
                    Error::SeatNoFingerprintSeed {
                        seat: 0,
                        seed: 0,
                        ..
                    }
                ),
                "{verb:?} {keyed:?}: {e}"
            );
            assert!(
                e.to_string().ends_with("no given seed has its fingerprint"),
                "{e}"
            );
            assert!(!e.to_string().contains(&fp_of(&p)), "{e}");
            // A truly wrong seed of letter A given too: it is named.
            let e = hot_parent_case(
                T,
                owners.clone(),
                keyed.clone(),
                vec![p.clone(), w.clone(), b.clone(), c.clone()],
                verb,
            )
            .run()
            .unwrap_err();
            match &e {
                Error::SeatNoFingerprintSeed {
                    seat,
                    seed,
                    seed_fp,
                    card_fp,
                    ..
                } => {
                    assert_eq!((*seat, *seed), (0, 2), "{verb:?} {keyed:?}: {e}");
                    assert_eq!(seed_fp, &fp_of(&w), "{e}");
                    assert_eq!(card_fp, &fp_of(&a), "{e}");
                }
                other => panic!("{verb:?} {keyed:?}: {other}"),
            }
            assert!(!e.to_string().contains(&fp_of(&p)), "{e}");
        }
    }
}

#[test]
fn jf2_6_used_seed_never_named() {
    // The old fallback: every undeclared seed of the letter already used
    // (here the hot parent P, which hot seat @0 used before keyed seat @1
    // of letter A is checked). No seed is named.
    use mr_codec::corpus_m10a::SeedSpec;
    use mr_codec::plates::SeatVerb;
    let p = SeedSpec::tag(0, "A13");
    let (b, c) = (SeedSpec::tag(1, "b"), SeedSpec::tag(2, "c"));
    let owners = vec![
        SeedSpec::child(0, "A13", 24, 0),
        SeedSpec::tag(0, "a"),
        b.clone(),
        c.clone(),
    ];
    const T: &str = "wsh(or_i(and_v(v:pkh(@0),older(144)),multi(2,@1,@2,@3)))";
    for verb in [SeatVerb::Verify, SeatVerb::Member] {
        let e = hot_parent_case(
            T,
            owners.clone(),
            vec![0, 1],
            vec![p.clone(), b.clone(), c.clone()],
            verb,
        )
        .run()
        .unwrap_err();
        assert!(
            matches!(
                e,
                Error::SeatNoFingerprintSeed {
                    seat: 1,
                    seed: 0,
                    ..
                }
            ),
            "{verb:?}: {e}"
        );
        assert!(!e.to_string().contains(&fp_of(&p)), "{e}");
    }
}

#[test]
fn jf2_6_no_card_fingerprint_no_tail() {
    // Review r2 N-1: a hand-built card whose Fingerprints TLV skips keyed
    // seat @0: the refusal there names no seed (no "not the card's :").
    use mr_codec::corpus_m10a::SeedSpec;
    use mr_codec::plates::SeatVerb;
    let mut s = same_letter_case(vec![0]);
    s.seeds = vec![
        SeedSpec::tag(0, "a-wrong"),
        SeedSpec::tag(0, "a-two"),
        SeedSpec::tag(2, "c"),
    ];
    s.verb = SeatVerb::Verify;
    let mut card = s.card().unwrap();
    if let Some(v) = card.descriptor.tlv.fingerprints.as_mut() {
        v.retain(|(k, _)| *k != 0);
    }
    // The seating view's card seats follow the edited payload (plan fold I
    // D3: seating reads its seats from `seats`).
    card.seats = mr_codec::card::CardSeats::of_descriptor(&card.descriptor).unwrap();
    let e = s.run_on(&card).unwrap_err();
    assert!(
        matches!(
            e,
            Error::SeatNoFingerprintSeed {
                seat: 0,
                seed: 0,
                ..
            }
        ),
        "{e}"
    );
    assert!(!e.to_string().contains("not the card's"), "{e}");
}

// ---- Batch M2: R2-10 ----

#[test]
fn jf2_10_row_width_text_singular() {
    // J2 N6: "1 operations for 2 units" is "1 operation for 2 units".
    use mr_codec::Error;
    let t = |got, want| Error::RowWidth { slot: 2, got, want }.to_string();
    assert_eq!(t(1, 2), "slot 2: the row has 1 operation for 2 units");
    assert_eq!(t(3, 1), "slot 2: the row has 3 operations for 1 unit");
    assert_eq!(t(0, 2), "slot 2: the row has 0 operations for 2 units");
}

// ---- Batch M3 (R2-25 .. R2-29, R2-S1 .. R2-S6) --------------------------------------

use mr_codec::eval::Tip;
use mr_codec::guard::Outcome;
use mr_codec::tip::{TipMode, check_tip};

fn m3_tip(height: i64, time: i64) -> Tip {
    Tip { height, time }
}

#[test]
fn jf2_27_testnet_tip_one_line_no_release_advice() {
    // J1 N6, J3 N5: testnet3's min-difficulty blocks decouple height from
    // time and its anchor is genesis, so no release is "current": one line,
    // no release advice and no `--accept-tip` suggestion (spec L8548-8550).
    for mode in [TipMode::Refuse, TipMode::WarnOnly] {
        let v = check_tip(Network::Testnet, m3_tip(4_800_000, 1_760_000_000), mode).unwrap();
        assert_eq!(v.outcome, Outcome::Warn, "{mode:?}");
        assert_eq!(v.lines.len(), 2, "{:?}", v.lines);
        assert_eq!(
            v.lines[1],
            "test chains do not keep 10-minute blocks: the tip check and the dates are rough; check the tip by hand"
        );
        let all = v.lines.join("\n");
        for bad in ["disagree", "current release", "--accept-tip", "anchor"] {
            assert!(!all.contains(bad), "{all}");
        }
        // Nothing to override: `apply` neither refuses nor adds a print.
        assert_eq!(v.apply(false).unwrap().len(), 2);
    }
    // A testnet tip that agrees with the anchor says nothing more.
    let v = check_tip(
        Network::Testnet,
        m3_tip(10, 1_296_688_602 + 6_000),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.lines.len(), 1);
}

#[test]
fn jf2_27_signet_and_mainnet_keep_the_check() {
    // Signet keeps 10-minute blocks (the §7a rehearsal is built on it) and
    // mainnet is the check's reason: both still refuse or warn as before.
    let v = check_tip(
        Network::Signet,
        m3_tip(1_000_000, 1_700_000_000),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Warn);
    let all = v.lines.join("\n");
    assert!(
        all.contains("disagree by") && all.contains("check `--height` and `--time`"),
        "{all}"
    );
    let v = check_tip(
        Network::Main,
        m3_tip(850_000, 1_739_571_767),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
}

#[test]
fn jf2_28_negative_anchor_age_says_check_time() {
    // J5 M-3: a `--time` before the anchor was "anchor is -157 days old".
    let v = check_tip(
        Network::Main,
        m3_tip(916_000, 1_700_000_000),
        TipMode::Refuse,
    )
    .unwrap();
    assert_eq!(v.outcome, Outcome::Refuse);
    let all = v.lines.join("\n");
    assert!(
        all.contains(
            "the tip's time is 157 days before this release's anchor (2024-04-20): check `--time`"
        ),
        "{all}"
    );
    assert!(
        !all.contains("-157") && !all.contains("days old") && !all.contains("current release"),
        "{all}"
    );
    // A positive age keeps the old text.
    let v = check_tip(
        Network::Main,
        m3_tip(850_000, 1_739_571_767),
        TipMode::Refuse,
    )
    .unwrap();
    assert!(v.lines.join("\n").contains("days old at this tip"));
}

#[test]
fn jf2_s6_mistyped_ms1_checksum_names_next_step() {
    // J7 F7: "invalid short checksum (input withheld)" gave no next step.
    let good = ms_codec::encode(
        ms_codec::Tag::ENTR,
        &ms_codec::Payload::Entr(vec![0x5a; 32]),
    )
    .expect("ms1");
    let mut bad: Vec<char> = good.chars().collect();
    let at = bad.len() - 20;
    bad[at] = if bad[at] == 'q' { 'p' } else { 'q' };
    let bad: String = bad.into_iter().collect();
    let e = match mr_codec::seeds::read_ms1(1, &bad) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("a mistyped plate is refused"),
    };
    assert_eq!(
        e,
        "seed 1: the ms1 plate does not verify: check it character by character against its engraving; `ms repair --ms1 -` corrects substitutions (after entering the ms1 string press Enter, then ctrl+d, or ctrl+z then Enter on Windows)"
    );
    // The mistyped plate is not echoed.
    assert!(!e.contains(&bad[10..30]), "{e}");
}

#[test]
fn jf2_n3_slot0_path_limit_without_member_00() {
    // M2 review r1 N-3: `slot0_path_limit` read member (0, 0)'s tree and
    // was silent when it could not be built. The path count does not depend
    // on the epoch, so the template's own tree answers.
    use mr_codec::eval::EpochAxis;
    use mr_codec::rows::writer_table;
    use mr_codec::walk::unit_walk;
    let keys: Vec<String> = (1..15).map(|i| format!("s:pk(@{i})")).collect();
    let t = format!(
        "wsh(or_d(thresh(8,pk(@0),{}),and_v(v:pkh(@15),after(1260000))))",
        keys.join(",")
    );
    let w = unit_walk(&m3_common::tpl(&t).descriptor).unwrap();
    assert_eq!(
        mr_codec::cost::path_limit(&w.root),
        Err(Error::TooManyPaths(4096))
    );
    // Every axis, among them the ones that leave member (0, 0) unbuilt.
    for axis in [
        EpochAxis::none(),
        EpochAxis {
            delta_height: Some(52_560),
            ..EpochAxis::none()
        },
        EpochAxis {
            delta_height: Some(52_560),
            delta_time: Some(15_778_800),
            anchor_height: None,
            anchor_time: Some(7),
        },
        EpochAxis {
            delta_height: Some(52_560),
            delta_time: None,
            anchor_height: Some(600_000_000),
            anchor_time: None,
        },
    ] {
        assert_eq!(
            writer_table(&w, axis, Vec::new()).map(|_| ()),
            Err(Error::TooManyPaths(4096)),
            "{axis:?}"
        );
    }
    // A template within the limit is not refused by it.
    let small = unit_walk(&m3_common::tpl("wsh(multi(2,@0,@1,@2))").descriptor).unwrap();
    assert!(mr_codec::cost::path_limit(&small.root).is_ok());
}

// ---- nits batch B (R2-43, R2-51, R2-55, R2-S4) ----

#[test]
fn jf2_43_lone_chunk_names_missing_chunks() {
    // J7 N8: `decode` said "(indexes from 0) … supply all 2 chunks" where
    // `repair` names the chunks that are missing; one wording.
    assert_eq!(
        Error::LoneChunk { index: 0, count: 2 }.to_string(),
        "this string is chunk 0 of a 2-chunk card (chunks are numbered from 0), not a card on its own: chunk 1 is missing; give all 2 chunks together"
    );
    assert_eq!(
        Error::LoneChunk { index: 1, count: 4 }.to_string(),
        "this string is chunk 1 of a 4-chunk card (chunks are numbered from 0), not a card on its own: chunks 0, 2-3 are missing; give all 4 chunks together"
    );
}

#[test]
fn jf2_51_time_members_ended_names_next_step() {
    // J5 N-4: the post-2038 answer of `current` names what to do.
    let t = mr_codec::current::TIME_MEMBERS_ENDED;
    assert!(
        t.ends_with("; move the funds to a new set on new origin paths"),
        "{t}"
    );
}

#[test]
fn jf2_55_seat_missing_names_seat_at() {
    // J7 F14: "seat 3" beside "@3".
    let e = Error::SeatMissing {
        seat: 3,
        letter: 'K',
        record: None,
        also: Vec::new(),
        notes: Vec::new(),
        also_notes: Box::default(),
        mint: Box::default(),
        hot: Box::default(),
        lead: Box::default(),
    }
    .to_string();
    assert!(
        e.starts_with("seat @3, letter K: no seed and no plate given: give seat @3's seed"),
        "{e}"
    );
}

#[test]
fn jf2_s4_duplicate_key_text() {
    // J2 F12: "BIP 388 refuses duplicate keys" explained nothing to a user
    // who gave one key twice.
    let e = Error::DuplicatePlateKey {
        a: "plate 1".into(),
        b: "plate 2".into(),
    }
    .to_string();
    assert_eq!(
        e,
        "plate 1 and plate 2 carry the same key: the same key is given twice; drop one"
    );
}

// ---- Nits A+B review r1 fold (whole-diff-mr-JF2-nits-AB-r1.md) ----

#[test]
fn jf2_r1m4_seat_no_fingerprint_seed_names_seat_at() {
    // r1 M-4: "seat @0, letter A: ... give seat 0's mk1 plate" mixed the two
    // numberings in one sentence.
    let e = Error::SeatNoFingerprintSeed {
        given: false,
        seat: 0,
        letter: 'A',
        seed: 1,
        seed_fp: "a6d0f3e7".into(),
        card_fp: "d4f2f9fd".into(),
        no_passphrase: true,
        mint: String::new(),
        language: String::new(),
    }
    .to_string();
    assert!(e.starts_with("seat @0, letter A: "), "{e}");
    // (Errata E53 batch N1, M-j: the kit sentence follows the flag.)
    assert!(
        e.contains("give seat @0's mk1 plate with `--keys` (kits that do not hold seat @0's seed hold its mk1 plate; a set made without kits has an extra mk1 plate for seat @0, stored with another seed's ms1 plate (§1a): ask for a copy (an executor-mode heir's kit holds none: its executor's kit does))"),
        "{e}"
    );
    assert!(!e.contains("seat 0"), "{e}");
}

#[test]
fn jf2_r1m5_height_when_open_keyed_on_the_row() {
    // r1 M-5: "(any time, an open row)" is the row's, not a height <= 1's:
    // a template written `after(1)` is no open row.
    use mr_codec::eval::Tip;
    let tip = Tip {
        height: 1_000_000,
        time: 1_900_000_000,
    };
    assert_eq!(
        mr_codec::tip::height_when(1, tip, true),
        "any time, an open row"
    );
    assert_eq!(
        mr_codec::tip::height_when(0, tip, true),
        "any time, an open row"
    );
    assert_eq!(mr_codec::tip::height_when(1, tip, false), "reached");
    assert_eq!(mr_codec::tip::height_when(900_000, tip, false), "reached");
}

#[test]
fn jf2_r1i1_sendall_line_never_lacks_inputs() {
    // r1 I-1: a printed `sendall` sweeps the swept member's UTXOs only, so
    // every printed line names `inputs`, whatever the path's lock: no lock,
    // an absolute lock, a relative lock, or both.
    use mr_codec::handout::{RecipeCall, spend_recipe};
    for template in [
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1312560))))",
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),older(52560))))",
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1312560),older(100)))))",
        "wsh(multi(2,@0,@1,@2))",
    ] {
        let axis = if template.contains("after(") {
            mr_codec::eval::EpochAxis {
                delta_height: Some(1000),
                delta_time: None,
                anchor_height: None,
                anchor_time: None,
            }
        } else {
            mr_codec::eval::EpochAxis::none()
        };
        let ev = m3_common::ev_ok(template, axis, &[]);
        let call = RecipeCall {
            network: Network::Regtest,
            head: "mr member CARD".into(),
            tail: "--height 1 --time 2".into(),
            seeds_at: String::new(),
            range: [0, 999],
        };
        let lines = spend_recipe(
            &ev,
            0,
            0,
            &[],
            false,
            &call,
            mr_codec::handout::SweepTo::Current,
            &mr_codec::handout::Signing {
                signers: &std::collections::BTreeSet::new(),
                by_seeds: false,
            },
            &mr_codec::paths::CardSeatMap::new(vec![0, 1, 2]),
        )
        .expect("recipe");
        let sendall: Vec<_> = lines
            .iter()
            .filter(|l| l.contains("-named sendall"))
            .collect();
        assert!(!sendall.is_empty(), "{template}: {lines:#?}");
        for l in sendall {
            assert!(
                l.contains("options='{\"inputs\":[{\"txid\":\"TXID\",\"vout\":VOUT"),
                "{l}"
            );
            assert!(l.ends_with("'"), "no prose on a command line: {l}");
        }
    }
}
