//! M13b stage 1: `mr upgrade`'s core (spec §7 `upgrade`, §3, §4): reading
//! the md1 card, the refusals that keep an upgrade unambiguous (an
//! unspecified origin, a TLV outside the closed set, a repeated
//! placeholder, a hash fragment, a keyless md1 without a witness, the
//! convention written out for another network), the payload the card embeds
//! (P, the convention's flag and rounds, a Fingerprints TLV added), the
//! (0, 0) equality proof and its prints, a keyed md1, and the list of what
//! to replace.
//!
//! Every key is a record of a public test seed (see `m13b_common`); no test
//! prints or snapshots seed words.

use crate::m11_common;
use crate::m13a_common;
use crate::m13b_common;

use std::collections::BTreeMap;

use m11_common::*;
use m13a_common::{line_starting, lines, ok};
use m13b_common::*;
use mr_codec::Network;

/// The owner-heir md1 at a BIP 48 account per seat, with fingerprints.
fn oh() -> Up {
    Up::new(OH)
}

#[test]
fn m13b_upgrade_flag_md1_card() {
    // The positional md1 card: one string, or a chunk set's strings.
    let u = oh();
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    assert_eq!(c.descriptor().tree, u.descriptor().tree);
    assert!(!c.header.path_convention, "BIP 48 paths stay explicit");
    has(
        &o,
        "md1 card, in the stored numbering: wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1260000))))",
    );
    // A chunked md1 (a card too long for one string) is read from its
    // strings.
    let big = Up::new("wsh(multi(2,@0,@1,@2,@3,@4))").fully_keyed();
    assert!(big.md1().len() > 1, "a chunk set");
    let o = big.run();
    ok(&o);
    // No md1 card: refused by the parser.
    let mut a = u.args();
    a.remove(1);
    let o = mr(&a);
    code(&o, 64);
    // An mr1 card, seed words or anything else in its place: refused by the
    // parser, never echoed.
    let words = mr_codec::corpus_m10a::test_words(0, "m13b");
    for bad in [words.to_string(), "zzzz".to_owned()] {
        let mut a = u.args();
        a[1] = bad.clone();
        let o = mr(&a);
        // Errata E105: seed words as the card read as a secret (8).
        code(&o, if bad == "zzzz" { 2 } else { 8 });
        assert!(!all(&o).contains("zzzz"), "{}", all(&o));
        assert!(
            !all(&o).contains(words.split(' ').nth(3).unwrap()),
            "a word is echoed"
        );
    }
}

#[test]
fn m13b_upgrade_flag_no_min_deposit() {
    // Spec §7 `upgrade`: "no `--min-deposit`: `upgrade` prints no minimum
    // deposit".
    let o = oh().with(&["--min-deposit", "10000"]).run();
    code(&o, 64);
    has(&o, "unexpected argument");
    let o = oh().run();
    ok(&o);
    lacks(&o, "minimum sensible deposit");
}

#[test]
fn m13b_upgrade_unspecified_origin_refused() {
    let mut u = oh();
    u.paths = Paths::Unspecified;
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "the md1 card leaves @0's origin path unspecified (\"supply on restore\"): `upgrade` works only when it is unambiguous; the fix is a new md1 card or `create` on a new account, never a guess (§7)",
    );
    assert_eq!(out(&o), "", "a refused md1 prints nothing");
}

/// The md1 strings of `d` with `field`'s bits (a TLV tag and its 8 bits)
/// appended by hand, for no md-codec writer writes an unknown field. One
/// string, or a chunk set framed as `md_codec::chunk::split` frames it.
fn md1_appended(d: &md_codec::Descriptor, field: Option<(u8, u8)>) -> Vec<String> {
    use md_codec::bitstream::{BitReader, BitWriter};
    use md_codec::chunk::{ChunkHeader, derive_chunk_set_id};

    let (bytes, bits) = md_codec::encode_payload_unadmitted(d).expect("payload");
    let mut r = BitReader::with_bit_limit(&bytes, bits);
    let mut w = BitWriter::new();
    for _ in 0..bits {
        w.write_bits(r.read_bits(1).expect("a bit"), 1);
    }
    if let Some((tag, value)) = field {
        w.write_bits(u64::from(tag), 5);
        md_codec::varint::write_varint(&mut w, 8).expect("fits");
        w.write_bits(u64::from(value), 8);
    }
    let n = w.bit_len();
    let bytes = w.into_bytes();
    if let Ok(s) = md_codec::codex32::wrap_payload(&bytes, n) {
        return vec![s];
    }
    let id = md_codec::identity::compute_md1_encoding_id(d).expect("id");
    let count = bytes.len().div_ceil(40);
    bytes
        .chunks(bytes.len().div_ceil(count))
        .enumerate()
        .map(|(index, piece)| {
            let mut w = BitWriter::new();
            ChunkHeader {
                version: md_codec::Header::VERSION,
                chunk_set_id: derive_chunk_set_id(&id),
                count: count as u8,
                index: index as u8,
            }
            .write(&mut w)
            .expect("chunk header");
            for &b in piece {
                w.write_bits(u64::from(b), 8);
            }
            md_codec::codex32::wrap_payload(&w.into_bytes(), 38 + 8 * piece.len()).expect("fits")
        })
        .collect()
}

#[test]
fn m13b_upgrade_tlv_outside_set_refused() {
    // A tag this release does not know: refused, naming it, nothing printed.
    let u = oh();
    let d = u.descriptor();
    // The hand framing is the writer's own when no field is appended.
    assert_eq!(md1_appended(&d, None), u.md1());
    let mut a = u.args();
    a.splice(1..1 + u.md1().len(), md1_appended(&d, Some((0x09, 0xab))));
    let o = mr(&a);
    code(&o, 2);
    assert_eq!(out(&o), "", "a refused md1 prints nothing");
    has(&o, "mr: md1 field 0x09 is not one this release reads\n");
}

#[test]
fn m13b_upgrade_repeated_placeholder_refused() {
    // md-codec admits a tree that repeats a placeholder; `upgrade` refuses it
    // before any miniscript parse, with the lexer's text.
    let d = mr_codec::corpus_m6::repeated_tr();
    let mut a = oh().args();
    a.splice(1..2, md1_strings(&d));
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "placeholder @1 occurs 2 times: no BIP 388 signer can register this set's members; give each occurrence its own seat",
    );
}

#[test]
fn m13b_upgrade_hash_fragment_refused() {
    // The same text as `create`, and no override.
    let t = format!(
        "wsh(or_d(pk(@0),and_v(v:pkh(@1),sha256({}))))",
        "11".repeat(32)
    );
    let d = mr_codec::corpus_m6::with_decl(
        &mr_codec::corpus_m6::raw_keyless(&t),
        mr_codec::corpus_m6::bip48_paths(2),
    );
    let mut a = oh().args();
    a.splice(1..2, md1_strings(&d));
    let o = mr(&a);
    code(&o, 2);
    has(
        &o,
        "this template has a hash fragment (sha256): hashlocks are deferred in this release",
    );
}

#[test]
fn m13b_upgrade_keyless_no_witness_refused() {
    let mut u = oh();
    u.witness = W::Off;
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "the md1 card carries no xpub for seats @0, @1: `upgrade` needs a witness of the funded seating, `--witness-md1 KEYED_MD1`, `--witness-descriptor DESCRIPTOR` or `--funded-address ADDRESS --index I`, since the same template and policy id at (0, 0) prove nothing about seating (§4)",
    );
    // A partially keyed md1 needs one too, for its unkeyed seats.
    let mut u = Up::new(MULTI);
    u.keyed = vec![0];
    u.witness = W::Off;
    let o = u.run();
    code(&o, 2);
    has(&o, "the md1 card carries no xpub for seats @1, @2:");
    // A fully keyed md1 needs none.
    let mut u = oh().fully_keyed();
    u.witness = W::Off;
    ok(&u.run());
}

#[test]
fn m13b_upgrade_00_equality() {
    // Member (0, 0) of the new card decodes to the md1's descriptor: same
    // tree, same template id, same policy id (the md1 had fingerprints).
    let u = oh();
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    let m = c.evaluator().member(0, 0).unwrap();
    assert_eq!(*m.tree().unwrap(), u.descriptor().tree);
    assert_eq!(template_id(c.descriptor()), template_id(&u.descriptor()));
    assert_eq!(policy_id(c.descriptor()), policy_id(&u.descriptor()));
    has(
        &o,
        &format!(
            "(0, 0) check: member (0, 0) decodes to the md1 card's descriptor, template id {}",
            template_id(&u.descriptor())
        ),
    );
    has(
        &o,
        &format!("policy id: {}, unchanged", policy_id(&u.descriptor())),
    );
    // The (0, 0) md1 card printed is the md1's own payload.
    let at = lines(&o)
        .iter()
        .position(|l| l == "(0, 0) md1 card:")
        .expect("md1 card");
    assert_eq!(lines(&o)[at + 1].trim(), u.md1()[0]);
}

#[test]
fn m13b_upgrade_template_id_invariant() {
    // Adding the Fingerprints TLV leaves the template id, and so the keyless
    // wallet's tie, unchanged (md-codec's `wdt_id_invariant_to_fingerprint_addition`),
    // and changes the policy id.
    let mut u = oh();
    u.md1_fps = false;
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    assert!(c.descriptor().tlv.fingerprints.is_some(), "the TLV added");
    assert_eq!(template_id(c.descriptor()), template_id(&u.descriptor()));
    assert_ne!(policy_id(c.descriptor()), policy_id(&u.descriptor()));
    let tie = mr_codec::ties::tie_hex(
        &md_codec::compute_wallet_tie(&u.clone().fully_keyed().descriptor()).unwrap(),
    );
    has(&o, &format!("wallet tie: {tie} "));
}

#[test]
fn m13b_upgrade_00_check_tlv_added() {
    // With the TLV added, the (0, 0) check compares the descriptor and
    // template id and prints both policy ids.
    let mut u = oh();
    u.md1_fps = false;
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    has(
        &o,
        &format!(
            "policy id: {} on the md1 card, {} on this card (the Fingerprints TLV added; no address changes)",
            policy_id(&u.descriptor()),
            policy_id(c.descriptor())
        ),
    );
    has(
        &o,
        "(0, 0) check: member (0, 0) decodes to the md1 card's descriptor",
    );
    // Without the TLV added (`--no-fingerprints`), one policy id.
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
    has(&o, ", unchanged");
    lacks(&o, "on the md1 card, ");
}

#[test]
fn m13b_upgrade_print_remint() {
    let text = "re-mint every mk1 plate with its origin fingerprint: this card declares fingerprints, and a plate without one fails `verify --keys` (§4)";
    let mut u = oh();
    u.md1_fps = false;
    let o = u.run();
    ok(&o);
    // Every key given is a record: it always carries a fingerprint, but
    // says nothing of the plates engraved from it, so the line is printed
    // (spec L10786-10788; errata E53 Minors review r1, M7).
    has(&o, text);
    lacks(
        &o,
        "every key given is an mk1 plate that carries its own: those plates verify",
    );
    // Not when the md1 already declared fingerprints, nor without the TLV.
    let o = oh().run();
    ok(&o);
    lacks(&o, text);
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
    lacks(&o, text);
}

#[test]
fn m13b_upgrade_print_p_differs() {
    // P equals the input bits: said.
    let o = oh().run();
    ok(&o);
    has(&o, "P equals the md1 card's payload bits");
    // P differs: each cause named. A Fingerprints TLV added.
    let mut u = oh();
    u.md1_fps = false;
    let o = u.run();
    ok(&o);
    has(
        &o,
        "P differs from the md1 card's payload bits: a Fingerprints TLV is added",
    );
    // An md1 whose bits are not md-codec's canonical encoding: one more
    // all-zero data symbol after the payload (md-codec's reader accepts up
    // to 7 zero bits of padding).
    let mut u = Up::new("wsh(pk(@0))");
    u.paths = Paths::Shared;
    let d = u.descriptor();
    let (mut bytes, bits) = md_codec::encode_payload_unadmitted(&d).unwrap();
    let pad = (5 - bits % 5) % 5;
    assert!(pad <= 2, "the fixture's padding leaves room: {pad}");
    bytes.push(0);
    let s = md_codec::codex32::wrap_payload(&bytes, bits + pad + 5).unwrap();
    assert!(md_codec::decode_md1_string(&s).is_ok(), "md-codec reads it");
    let mut a = u.args();
    a[1] = s;
    let o = mr(&a);
    ok(&o);
    has(
        &o,
        "P differs from the md1 card's payload bits: its bits are not md-codec's canonical encoding of its payload (e.g. a non-minimal varint), and P is",
    );
}

/// One wallet makes one card, however its md1 spells the origin paths: the
/// standard path left out or written, one path shared or repeated for each
/// key, a base path that an override hides. The card holds the shared form
/// where all paths are equal, else one path for each key, and no override.
#[test]
fn m13b_upgrade_writes_one_path_form() {
    use md_codec::{Descriptor, OriginPath, PathComponent, PathDeclPaths};
    let path = |c: &[u32]| OriginPath {
        components: c
            .iter()
            .map(|&value| PathComponent {
                hardened: true,
                value,
            })
            .collect(),
    };
    const SAYS: &str = "its origin paths are written in the one form `upgrade` writes (the shared path where all are equal, else one path for each seat)";
    let check =
        |u: &Up, spelled: Vec<(PathDeclPaths, Vec<(u8, OriginPath)>)>, want: PathDeclPaths| {
            let mut cards = Vec::new();
            for (paths, over) in spelled {
                let mut d: Descriptor = u.descriptor();
                d.path_decl.paths = paths.clone();
                d.tlv.origin_path_overrides = (!over.is_empty()).then(|| over.clone());
                let (bytes, bits) = md_codec::encode_payload_unadmitted(&d).expect("payload");
                let s = md_codec::codex32::wrap_payload(&bytes, bits).expect("md1");
                let mut a = u.args();
                a[1] = s;
                let o = mr(&a);
                ok(&o);
                let c = minted_card(&o, u.network);
                let made = c.descriptor();
                assert_eq!(made.path_decl.paths, want, "{paths:?} {over:?}");
                assert_eq!(made.tlv.origin_path_overrides, None, "{paths:?} {over:?}");
                if paths == want && over.is_empty() {
                    has(&o, "P equals the md1 card's payload bits");
                } else {
                    has(&o, SAYS);
                    has(&o, "your card declares its origin paths in another form");
                }
                cards.push((c.set_id().to_hex(), c.digest().to_hex()));
            }
            cards.dedup();
            assert_eq!(cards.len(), 1, "one wallet, one card: {cards:?}");
        };
    // One key at its standard path.
    let std84 = path(&[84, 0, 0]);
    let mut u = Up::new("wpkh(@0)");
    u.network = Network::Main;
    u.tip = (900_000, 1_760_000_000);
    u.paths = Paths::SharedAt(mr_codec::hot::derivation_path(&std84));
    let shared = PathDeclPaths::Shared(std84.clone());
    check(
        &u,
        vec![
            (shared.clone(), vec![]),
            (PathDeclPaths::Shared(path(&[])), vec![]),
            (PathDeclPaths::Divergent(vec![std84.clone()]), vec![]),
            (
                PathDeclPaths::Shared(path(&[49, 0, 7])),
                vec![(0, std84.clone())],
            ),
        ],
        shared,
    );
    // Two keys at one path, not the wrapper's standard one.
    let one = path(&[48, 1, 0, 2]);
    let mut u = oh();
    u.paths = Paths::Shared;
    let shared = PathDeclPaths::Shared(one.clone());
    check(
        &u,
        vec![
            (shared.clone(), vec![]),
            (
                PathDeclPaths::Divergent(vec![one.clone(), one.clone()]),
                vec![],
            ),
            (
                PathDeclPaths::Shared(path(&[48, 1, 9, 2])),
                vec![(0, one.clone()), (1, one.clone())],
            ),
        ],
        shared,
    );
    // Two keys at two paths.
    let two = [path(&[48, 1, 0, 2]), path(&[48, 1, 1, 2])];
    let u = oh();
    let each = PathDeclPaths::Divergent(two.to_vec());
    check(
        &u,
        vec![
            (each.clone(), vec![]),
            (
                PathDeclPaths::Shared(two[0].clone()),
                vec![(1, two[1].clone())],
            ),
            (
                PathDeclPaths::Divergent(vec![two[0].clone(), path(&[7])]),
                vec![(1, two[1].clone())],
            ),
        ],
        each,
    );
}

#[test]
fn m13b_upgrade_convention_conversion_print() {
    // An md1 whose paths are the Refugium convention written out: the card
    // sets the flag and the rounds instead, and says P differs.
    let mut u = oh();
    u.paths = Paths::Convention(BTreeMap::from([(1, 2)]));
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    assert!(c.header.path_convention);
    assert_eq!(
        c.header.rounds.as_deref(),
        Some(&[mr_codec::header::SeatRound { seat: 1, round: 2 }][..])
    );
    assert_eq!(c.descriptor().tree, u.descriptor().tree);
    assert_eq!(
        mr_codec::card::resolved_paths(c.descriptor()).unwrap(),
        mr_codec::card::resolved_paths(&u.descriptor()).unwrap()
    );
    has(
        &o,
        "P differs from the md1 card's payload bits: the path convention's flag, purpose number and rounds replace its origin paths (§3)",
    );
}

#[test]
fn m13b_upgrade_convention_network_refusal() {
    // The convention written out with mainnet's coin type, upgraded on
    // testnet: refused, naming both causes.
    let mut u = oh();
    u.paths = Paths::ConventionCoin(0);
    let o = u.run();
    code(&o, 8);
    has(
        &o,
        "the md1 card's origin paths are the Refugium path convention written out with coin type 0', not testnet's: with the path-convention flag clear the card would be that convention written out (§3), and with the flag set its rebuilt paths would use testnet's coin type and member (0, 0) would not be this md1's wallet",
    );
}

#[test]
fn m13b_upgrade_keyed_md1() {
    // A fully keyed md1: no key needed, embedded keyed, no extra plate.
    let u = oh().fully_keyed();
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    assert_eq!(c.descriptor().tlv.pubkeys, u.descriptor().tlv.pubkeys);
    has(&o, "this card carries every xpub: no extra plate");
    // Its wallet tie is the md1's own, and no longer its policy id's first
    let tie = mr_codec::ties::tie_hex(
        &md_codec::compute_wallet_tie(&u.clone().fully_keyed().descriptor()).unwrap(),
    );
    assert_ne!(
        tie,
        policy_id(&u.descriptor())[..8].to_owned(),
        "not the policy id's"
    );
    has(&o, &format!("wallet tie: {tie} "));
    // A partially keyed md1: the keyed seat from the TLV, the others from
    // their keys; extra plates for the unkeyed seats only.
    let mut u = Up::new(MULTI);
    u.keyed = vec![0];
    let o = u.run();
    ok(&o);
    let c = minted_card(&o, Network::Testnet);
    assert_eq!(c.descriptor().tlv.pubkeys, u.descriptor().tlv.pubkeys);
    has(
        &o,
        "this card carries the xpubs of seat @0: extra plates for seats @1, @2 only",
    );
    // A key given for a keyed seat must be the md1's.
    let mut u = oh().fully_keyed();
    u.keys_for_keyed = vec![0];
    u.record_over.insert(0, u.clone().record_other(0));
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "`@0`: the md1 card carries this seat's xpub, and record 1 is another key: `upgrade` keeps the md1's keys",
    );
}

#[test]
fn m13b_upgrade_keyed_seat_same_key_other_chain_code_refused() {
    // As the "key given for a keyed seat" refusal of the row above, with the
    // md1's own public key at the seat under another chain code
    // (`uprun::same_key` compares chain code and key).
    let mut u = oh().fully_keyed();
    u.keys_for_keyed = vec![0];
    let r = u.record(0);
    let at = r.find(']').expect("record") + 1;
    let mut x: bitcoin::bip32::Xpub = r[at..].parse().expect("xpub");
    x.chain_code = bitcoin::bip32::ChainCode::from([0x42u8; 32]);
    u.record_over.insert(0, format!("{}{x}", &r[..at]));
    let o = u.run();
    code(&o, 2);
    has(
        &o,
        "`@0`: the md1 card carries this seat's xpub, and record 1 is another key: `upgrade` keeps the md1's keys",
    );
}

#[test]
fn m13b_upgrade_reproduce_md1_addresses() {
    // A keyed md1: the new card's member (0, 0) derives the md1 wallet's own
    // addresses.
    let u = oh().fully_keyed();
    let o = u.run();
    ok(&o);
    has(
        &o,
        "member (0, 0) derives the md1 card's own addresses (receive and change, index 0)",
    );
    let c = minted_card(&o, Network::Testnet);
    let m = c.evaluator().member(0, 0).unwrap();
    let rm = mr_codec::render::render_member(c.descriptor(), &m, Network::Testnet).unwrap();
    assert_eq!(
        rm.address(false, 0).unwrap().to_string(),
        u.address(0, false)
    );
    assert_eq!(rm.address(true, 3).unwrap().to_string(), u.address(3, true));
}

#[test]
fn m13b_upgrade_print_replace_md1() {
    let o = oh().run();
    ok(&o);
    let id = line_starting(&o, "set id: ")["set id: ".len()..].to_owned();
    for l in mr_codec::guard::upgrade_md1_lines(&id, mr_codec::guard::PrintedMd1::Same) {
        has(&o, &l);
    }
    // After the card, before the closing checklist.
    let ls = lines(&o);
    let at = |p: &str| ls.iter().position(|l| l.starts_with(p)).unwrap();
    assert!(at("the old md1 still decodes") > at("(0, 0) md1 card:"));
    assert!(at("the old md1 still decodes") < at("closing checklist:"));
    let _ = line_starting(&o, "replace every copy of the md1 card");
}
