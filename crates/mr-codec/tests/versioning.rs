//! The one version rule (`SPEC_versioning_v0_1.md`), `mr1`'s rows.

use bitcoin::hashes::{Hash, sha256};
use mr_codec::eval::EpochAxis;
use mr_codec::header::{
    self, BundleEntry, CardLink, Header, SeatMap, SeatRound, SlotTable, card_flag,
};
use mr_codec::rows::CardRows;
use mr_codec::{Error, Network, card, chunked, codex32, upgrade};

const VECTORS: &str = include_str!("../../../testdata/version-rule.tsv");
const OLD: &str = include_str!("../../../testdata/old-mr1.txt");

struct Row {
    id: &'static str,
    format: &'static str,
    result: &'static str,
    strings: Vec<&'static str>,
    sentence: &'static str,
    corrected: Vec<&'static str>,
}

fn rows() -> Vec<Row> {
    let split = |s: &'static str| s.split(',').filter(|x| !x.is_empty()).collect();
    VECTORS
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let mut f = l.split('\t');
            let mut next = || f.next().unwrap_or("");
            Row {
                id: next(),
                format: next(),
                result: next(),
                strings: split(next()),
                sentence: next(),
                corrected: split(next()),
            }
        })
        .collect()
}

fn row(id: &str) -> Row {
    rows().into_iter().find(|r| r.id == id).expect(id)
}

/// `e`'s text without the `string <i>: ` that says which string it is.
fn codec_text(e: &Error) -> String {
    let t = e.to_string();
    match t.strip_prefix("string ").and_then(|r| r.split_once(": ")) {
        Some((i, rest)) if i.bytes().all(|b| b.is_ascii_digit()) => rest.to_owned(),
        _ => t,
    }
}

/// The strings refuse on every network with `sentence` (any text when empty).
fn refused(strings: &[&str], sentence: &str) -> Result<(), String> {
    for n in Network::ALL {
        match chunked::decode_strings(strings, n) {
            Ok(_) => return Err("read".into()),
            Err(e) if sentence.is_empty() || codec_text(&e) == sentence => {}
            Err(e) => return Err(format!("says `{e}`")),
        }
    }
    Ok(())
}

fn run_row(r: &Row) -> Result<(), String> {
    match r.result {
        "ok" => {
            if Network::ALL
                .iter()
                .any(|&n| chunked::decode_strings(&r.strings, n).is_ok())
            {
                Ok(())
            } else {
                Err(format!(
                    "refused: {:?}",
                    chunked::decode_strings(&r.strings, Network::Main).err()
                ))
            }
        }
        "version" | "mismatch" | "field" | "kind" | "reserved" | "tie" => {
            refused(&r.strings, r.sentence)
        }
        "any" => refused(&r.strings, ""),
        "repair" => {
            refused(&r.strings, "")?;
            let rep = mr_codec::repair::repair_card(&r.strings).map_err(|e| e.to_string())?;
            if rep.strings != r.corrected {
                return Err(format!("corrects to {:?}", rep.strings));
            }
            refused(&r.corrected, r.sentence)
        }
        other => Err(format!("unknown result {other}")),
    }
}

#[test]
fn versioning_vector_file_is_the_pinned_one() {
    assert_eq!(
        sha256::Hash::hash(VECTORS.as_bytes()).to_string(),
        "c57066b2784f7f5e2d212a0816de55df3f4da6f681c06b0cf67db6ca0f58e34f"
    );
    let count = |f: &str| rows().iter().filter(|r| r.format == f).count();
    assert_eq!(
        ["md1", "mr1", "mk1", "mt1", "ms1"].map(count),
        [122, 114, 120, 65, 57]
    );
}

#[test]
fn versioning_mr_vectors() {
    let mut ran = 0;
    let mut wrong = Vec::new();
    for r in rows().iter().filter(|r| r.format == "mr1") {
        ran += 1;
        if let Err(e) = run_row(r) {
            wrong.push(format!("{}: {e}", r.id));
        }
    }
    assert!(ran >= 114, "{ran} rows ran");
    assert!(
        wrong.is_empty(),
        "{} of {ran} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn versioning_mr_first_character_is_the_version() {
    let mut said = Vec::new();
    for r in rows().iter().filter(|r| r.format == "mr1") {
        if r.result == "ok" {
            let (net, c) = Network::ALL
                .iter()
                .find_map(|&n| Some((n, chunked::decode_strings(&r.strings, n).ok()?)))
                .unwrap_or_else(|| panic!("{} reads", r.id));
            // A set keeps the vector's chunk count, which need not be the
            // writer's fewest.
            let written = if r.strings.len() == 1 {
                chunked::encode_card_strings(&c.header, &c.payload.descriptor, net).unwrap()
            } else {
                let set = chunked::check_set(&r.strings).unwrap();
                chunked::frame(&set.content, Some(r.strings.len())).unwrap()
            };
            for s in &written {
                assert!(s.starts_with("mr1p"), "{}: {s}", r.id);
            }
            assert_eq!(written, r.strings, "{}", r.id);
        } else if let Err(e) = chunked::decode_strings(&r.strings, Network::Main) {
            said.push(e.to_string());
        }
    }
    // The engraved name of a set is `mr1p` and its next five characters.
    let two = row("mr1-ok-two-chunks").strings;
    let content = chunked::check_set(&two).unwrap();
    let mut other = content.content.clone();
    let last = other.len() - 1;
    other[last] ^= 1;
    let other = chunked::frame(&other, Some(2)).unwrap();
    let mixed = [two[0], other[1].as_str()];
    let e = chunked::check_set(&mixed).unwrap_err().to_string();
    for s in [two[0], other[1].as_str()] {
        assert!(e.contains(&s[..9]), "{e} names {}", &s[..9]);
    }
    said.push(e);
    said.push(Error::NotAChunk(1).to_string());
    for t in said {
        assert!(!t.contains("mr1l"), "{t}");
    }
}

/// A header with exactly `flags`, where the card flag rules allow them.
fn flagged(flags: [bool; 8]) -> Option<Header> {
    let successor = flags[card_flag::SUCCESSOR];
    let addendum = flags[card_flag::ADDENDUM];
    let table = flags[card_flag::SHAPE_TABLE];
    let bundle = flags[card_flag::BUNDLE];
    let convention = flags[card_flag::PATH_CONVENTION];
    let rounds = flags[card_flag::ROUNDS];
    if (addendum && (successor || !table || bundle))
        || (!convention && (successor || addendum || table || rounds))
    {
        return None;
    }
    let link = if successor {
        Some(CardLink::Successor {
            pred_digest: [1; 8],
            pred_set_id: [2; 8],
        })
    } else if addendum {
        Some(CardLink::Addendum {
            parent_set_id: [3; 8],
            sigma_base: 1,
            n_new: 0,
        })
    } else {
        None
    };
    Some(Header {
        axis: EpochAxis {
            delta_height: Some(144),
            delta_time: None,
            anchor_height: None,
            anchor_time: None,
        },
        horizon: flags[card_flag::HORIZON].then_some(20),
        units: 1,
        slots: 1,
        table: SlotTable::Preset(0),
        own_wallet: None,
        seat_map: if flags[card_flag::SEAT_LETTER] {
            SeatMap::Identity
        } else {
            SeatMap::from_letters(vec![1])
        },
        bundle: bundle.then(|| vec![BundleEntry::Card { set_id_prefix: 1 }]),
        path_convention: convention,
        rounds: rounds.then(|| vec![SeatRound { seat: 0, round: 1 }]),
        more_shapes: Vec::new(),
        room: u16::from(table),
        link,
        shape0_mapping: addendum.then(|| vec![0]),
    })
}

#[test]
fn versioning_mr_flag_combinations() {
    let mut ran = 0;
    for bits in 0..=255u8 {
        let flags: [bool; 8] = std::array::from_fn(|i| (bits >> i) & 1 == 1);
        let Some(h) = flagged(flags) else { continue };
        assert_eq!(h.card_flags(), flags);
        let written = h
            .encode(&CardRows)
            .unwrap_or_else(|e| panic!("{bits:08b}: {e}"));
        let symbols = written.to_symbols();
        // Version 1 and the chunk flag 0: the first character is `p`, and
        // the next bit is clear.
        assert_eq!(symbols[0], 1, "{bits:08b}");
        assert_eq!(symbols[1] >> 4, 0, "{bits:08b}");
        for (i, &f) in flags.iter().enumerate() {
            assert_eq!(written.bit(6 + i), Some(f), "{bits:08b} flag {i}");
        }
        let read =
            header::decode(&symbols, &CardRows).unwrap_or_else(|e| panic!("{bits:08b}: {e}"));
        assert_eq!(read.header, h.canonical(), "{bits:08b}");
        assert_eq!(read.bit_len, written.bit_len(), "{bits:08b}");
        ran += 1;
    }
    assert_eq!(ran, 80);
}

/// One flipped bit of the version, under a good checksum, is that version's
/// refusal; a changed character under the old checksum is the checksum's.
#[test]
fn versioning_mr_version_bit_flip() {
    let s = row("mr1-ok-single").strings[0];
    let symbols = codex32::unwrap(s).unwrap();
    for bit in 0..5u8 {
        let mut other = symbols.clone();
        other[0] ^= 1 << bit;
        let wrapped = codex32::wrap(&other).unwrap();
        assert_eq!(
            card::decode_string(&wrapped, Network::Main)
                .unwrap_err()
                .to_string(),
            format!(
                "mr1 version {} is not one this release reads (it reads 1)",
                other[0]
            )
        );
        let typed = format!("mr1{}{}", codex32::symbol_char(other[0], false), &s[4..]);
        assert_eq!(
            card::decode_string(&typed, Network::Main).unwrap_err(),
            Error::ChecksumInvalid
        );
    }
}

#[test]
fn versioning_mr_old_cards_refused() {
    let lines: Vec<Vec<&str>> = OLD
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.split_whitespace().collect())
        .collect();
    assert_eq!(lines.len(), 114);
    assert_eq!(lines.iter().map(Vec::len).sum::<usize>(), 215);
    let accepted: Vec<usize> = (0..lines.len())
        .filter(|&i| chunked::decode_strings(&lines[i], Network::Signet).is_ok())
        .collect();
    assert!(
        accepted.is_empty(),
        "{} lines accepted: {accepted:?}",
        accepted.len()
    );
    // Three checks refuse an old card besides the version of its strings:
    // the version in its content, the chunk flag and the set id. So the list
    // above stays refused without the version check. Here is that check
    // alone: chunks that are right in everything but their version.
    let good = row("mr1-ok-two-chunks").strings;
    assert!(chunked::decode_strings(&good, Network::Signet).is_ok());
    for v in (0u8..32).filter(|&v| v != 1) {
        let set: Vec<String> = good
            .iter()
            .map(|s| {
                let mut symbols = codex32::unwrap(s).unwrap();
                symbols[0] = v;
                codex32::wrap(&symbols).unwrap()
            })
            .collect();
        let set: Vec<&str> = set.iter().map(String::as_str).collect();
        let want = format!("mr1 version {v} is not one this release reads (it reads 1)");
        assert_eq!(refused(&set, &want), Ok(()), "{v}");
    }
}

/// `mr1-ok-single`'s header, with the path convention off (so the md1 keeps
/// its own paths), over `payload` (md1 bits).
fn carrying(payload: &[bool]) -> String {
    let symbols = codex32::unwrap(row("mr1-ok-single").strings[0]).unwrap();
    let mut h = header::decode(&symbols, &CardRows).unwrap().header;
    h.path_convention = false;
    let mut out = h.encode(&CardRows).unwrap().to_symbols();
    out.extend(
        payload
            .chunks(5)
            .map(|c| (0..5).fold(0u8, |a, i| (a << 1) | u8::from(c.get(i) == Some(&true)))),
    );
    codex32::wrap(&out).unwrap()
}

fn md1_bits(s: &str) -> Vec<bool> {
    let (bytes, n) = md_codec::codex32::unwrap_string(s).unwrap();
    (0..n)
        .map(|i| (bytes[i / 8] >> (7 - i % 8)) & 1 == 1)
        .collect()
}

/// A chunk set whose content has the chunk flag set: md1's sentence, and not
/// a count that no string carries.
#[test]
fn versioning_mr_content_chunk_flag() {
    let two = [
        "mr1puc03qgqxpggyq74anyqqvdu8tchs08ng3",
        "mr1puc03qgxpqsqrqsuygv6alndw57dj5tw",
    ];
    refused(
        &two,
        "malformed header: a chunk where a card header belongs",
    )
    .unwrap();
}

#[test]
fn versioning_mr_carried_md1() {
    for (id, sentence) in [
        (
            "md1-version-2-single",
            "md1 version 2 is not one this release reads (it reads 1)",
        ),
        (
            "md1-field-4-single",
            "md1 field 0x04 is not one this release reads",
        ),
    ] {
        let s = carrying(&md1_bits(row(id).strings[0]));
        assert_eq!(refused(&[&s], sentence), Ok(()), "{id}");
    }
}

#[test]
fn versioning_mr_upgrade_chunk_header_38() {
    let set = row("md1-ok-seven-leaves").strings;
    assert_eq!(set.len(), 3);
    let (bytes, _) = md_codec::codex32::unwrap_string(set[0]).unwrap();
    assert!(
        md_codec::chunk::ChunkHeader::read(&mut md_codec::bitstream::BitReader::with_bit_limit(
            &bytes, 37
        ),)
        .is_err(),
        "a 38-bit header cannot fit in 37 bits"
    );
    let id = md_codec::chunk::ChunkHeader::read(
        &mut md_codec::bitstream::BitReader::with_bit_limit(&bytes, 38),
    )
    .unwrap()
    .chunk_set_id;
    assert_eq!(upgrade::md1_chunk_sets(&set), vec![(id, 3, vec![0, 1, 2])]);
    assert_eq!(upgrade::md1_card_count(&set), 1);
    let got = upgrade::read_md1(&set).unwrap();
    assert_eq!(got.descriptor, md_codec::chunk::reassemble(&set).unwrap());
    assert!(got.chunked && got.split_framed && got.canonical);
}

#[test]
fn versioning_mr_set_faults() {
    let two = row("mr1-ok-two-chunks").strings;
    let single = row("mr1-ok-single").strings[0];
    let e = chunked::decode_strings(&[two[0], single], Network::Signet).unwrap_err();
    assert_eq!(
        e.to_string(),
        "string 1 (strings count from 0, as in `mr repair`) is a single-string card, not a chunk of a \
         chunk set: read it on its own, and give the chunk set without it"
    );
    let e = chunked::decode_strings(&[two[0]], Network::Signet).unwrap_err();
    assert_eq!(e, Error::LoneChunk { index: 0, count: 2 });
    assert!(e.to_string().contains("give all 2 chunks together"), "{e}");
    let four = row("mr1-ok-four-chunks").strings;
    let e = chunked::decode_strings(&[two[0], four[1]], Network::Signet).unwrap_err();
    assert!(
        matches!(e, Error::ChunkSetIdMismatch { index: 1, .. }),
        "{e}"
    );
}

/// R64: the mr1 spec's header, versioning and chunked-form passages say the new layout.
/// The version rule's refusals are picked by variant: a text that only holds
/// the rule's words (a part of the holder's string, a path, a name) is not one.
#[test]
fn versioning_version_text_by_variant() {
    use mr_codec::error::{version_text, version_text_or};
    let words = "mk version 9 is not one this release reads (it reads 0)";
    let other = Error::KeyInput {
        position: 1,
        reason: words.to_owned(),
    };
    assert_eq!(version_text(&other), None);
    assert_eq!(version_text_or(&other, "fixed"), "fixed");
    let unread = Error::KeyUnread {
        position: 1,
        text: words.to_owned(),
    };
    assert_eq!(version_text(&unread), Some(unread.to_string()));
    assert_eq!(version_text_or(&unread, "fixed"), unread.to_string());
}

#[test]
fn versioning_mr_spec_text() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../design/SPEC_refugium_mr1.md"
    );
    let spec = std::fs::read_to_string(path).expect("the mr1 spec");
    let between = |from: &str, to: &str| {
        let at = spec.find(from).expect(from);
        let len = spec[at..].find(to).expect(to);
        spec[at..at + len]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let header = between("- **Header fields, in order:**", "presence flag for each");
    let versions = between("- **Versioning.**", "- **String layer and checksum**");
    let chunked = between("- **Chunked form**", "- **Bit packing**");
    let all = [header.as_str(), &versions, &chunked].join(" ");
    for gone in [
        "**3 bits**",
        "3-bit",
        "version 7",
        "37-bit",
        "chunk version",
        "`mr1l",
        "exactly 4 and 8",
        "version 12",
    ] {
        assert!(!all.contains(gone), "still there: {gone}");
    }
    for (part, new) in [
        (&header, "**5 bits**"),
        (&header, "**version 1**; no number is reserved"),
        (&versions, "the ones its md-codec reads"),
        (&chunked, "a **38-bit chunk header**"),
        (&chunked, "every `mr1` string begins `mr1p`"),
        (
            &chunked,
            "The first character does not tell a chunk from a single card",
        ),
        (&chunked, "`mr1p` and the next five characters"),
    ] {
        assert!(part.contains(new), "missing: {new}");
    }
    // The card grammar, the decode order and the md1 layout `upgrade` writes.
    let grammar = between("card  := header", "card flags 8 bits");
    let order = between("**Decode order.**", "field by field (§3) (the bundle list");
    let layout = between("**Which form** (stress-2 ENCODING M4)", "vector: a (0, 0)");
    for gone in ["3 bits", "37 bits", "37-bit", "version 15", "7 refused"] {
        for part in [&grammar, &order, &layout] {
            assert!(!part.contains(gone), "still there: {gone}");
        }
    }
    for (part, new) in [
        (&grammar, "version 5 bits = 1"),
        (&order, "too short for 38 bits"),
        (&order, "the version of every string"),
        (&layout, "38-bit chunk header"),
    ] {
        assert!(part.contains(new), "missing: {new}");
    }
}
