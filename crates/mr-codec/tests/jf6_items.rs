//! Journeys round 6 spec items (spec PR 50, phase JF6, errata E56): the
//! library rows. Each test is one TRACE row; the function name is the
//! row's name.

use md_codec::Descriptor;
use md_codec::chunk::ChunkHeader;
use md_codec::origin_path::{OriginPath, PathDecl, PathDeclPaths};
use mr_codec::Error;
use mr_codec::Network;
use mr_codec::corpus_m6 as c6;
use mr_codec::seatcheck::{self, SeatCheckArg};
use mr_codec::upgrade::{self, KEEP_CAUSE_BITS, KEEP_CAUSE_CHUNKING, KEEP_CAUSE_PATHS};

const SC: &str = "sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef";

#[test]
fn jf6_s50_1_lib_seat_check_parses_its_forms() {
    // Spec §7 L13296-13307: `[<set-id>:]@<i>=sc:<32 hex>` (journeys r7
    // R7-2), the set id full or an 8-hex prefix in any case, the hex
    // grouped or not, either case; the check is kept as `mr` prints it.
    let want = |id: Option<&str>, seat: u32| SeatCheckArg {
        set_id: id.map(str::to_owned),
        seat,
        check: SC.to_owned(),
        former: false,
    };
    assert_eq!(seatcheck::parse(&format!("@1={SC}")), Ok(want(None, 1)));
    assert_eq!(
        seatcheck::parse("@1=sc:0123456789ABCDEF0123456789ABCDEF"),
        Ok(want(None, 1))
    );
    assert_eq!(
        seatcheck::parse(&format!("CCE9C44D82493937:@2={SC}")),
        Ok(want(Some("cce9c44d82493937"), 2))
    );
    assert_eq!(
        seatcheck::parse(&format!("cce9c44d:@0={}", SC.to_uppercase())),
        Ok(want(Some("cce9c44d"), 0))
    );
    assert_eq!(
        seatcheck::parse(&format!("@4294967295={SC}")),
        Ok(want(None, u32::MAX))
    );
}

#[test]
fn jf6_s50_1_lib_seat_check_malformed_values() {
    // Spec §7 L13325-13330: a value not of that form is the parser's usage
    // error, with this reason.
    for bad in [
        "",
        "@1",
        "@1=",
        "1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef",
        "@1=0123-4567-89ab-cdef-0123-4567-89ab-cdef",
        "@1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cde",
        "@1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef0",
        "@1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdeg",
        "@1=sc:01234-567-89ab-cdef-0123-4567-89ab-cdef",
        "@1=sc:0123-4567-89ab-cdef-0123-4567",
        "@x=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef",
        "@4294967296=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef",
        "cce9c44:@1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef",
        "cce9c44d8:@1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef",
        "zce9c44d:@1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef",
        ":@1=sc:0123-4567-89ab-cdef-0123-4567-89ab-cdef",
    ] {
        assert_eq!(seatcheck::parse(bad), Err(seatcheck::FORM), "{bad:?}");
    }
    assert_eq!(
        seatcheck::FORM,
        "it takes the card's set id and a colon (optional on a run of one card), then @<i>=sc: and the seat check's 32 hex digits, as your kit notes give them"
    );
    // A value of 20 hex digits is a former form, not a usage error.
    assert!(
        seatcheck::parse("@1=sc:0123-4567-89ab-cdef-0123")
            .expect("former form")
            .former
    );
    assert_eq!(seatcheck::REPEAT, "a second value for one seat");
    assert_eq!(
        seatcheck::NEEDS_ID,
        "give each value its card's set id, since this run has several cards"
    );
}

#[test]
fn jf6_s50_1_lib_seat_check_refusals_once_read() {
    // Spec §7 L13301 and L13337: exit-1 refusals once the card is read.
    assert_eq!(
        Error::SeatCheckNoSeat { p: 2, seat: 7 }.to_string(),
        "`--seat-check` value 2: the card has no seat @7"
    );
    assert_eq!(
        Error::SeatCheckSharedPrefix {
            p: 1,
            first: "cce9c44d82493937".to_owned(),
            second: "cce9c44d00000001".to_owned(),
        }
        .to_string(),
        "`--seat-check` value 1: its set id prefix is that of cards cce9c44d82493937 and cce9c44d00000001: give the full set id"
    );
}

#[test]
fn jf6_s50_4_lib_heir_spends_today_carries_the_seat_map_clause() {
    // Spec §5c L8820-8829: the refusal, then the clause when `--seat-map`
    // gave the letters.
    let e = |clause: &str| Error::HeirSpendsToday {
        name: "bob".to_owned(),
        epoch: 0,
        path: "@0".to_owned(),
        seat_map: clause.to_owned(),
    };
    assert_eq!(
        e("").to_string(),
        "heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@0): the heir never holds a path that spends today"
    );
    assert_eq!(
        e(" (seat @0 has letter B, heir bob's, by `--seat-map B,A`: if the letters are in the wrong order, fix `--seat-map`; if not, give the heir no path that spends today)").to_string(),
        "heir bob's kit spends today: its seeds satisfy a path of slot 0 that is open for a deposit at the tip at epoch 0 (@0): the heir never holds a path that spends today (seat @0 has letter B, heir bob's, by `--seat-map B,A`: if the letters are in the wrong order, fix `--seat-map`; if not, give the heir no path that spends today)"
    );
}

#[test]
fn jf6_s50_6_lib_bits_only_keep_line_and_its_chunking() {
    // Spec §6 L12753-12764: the bits-only head and tail, with the
    // P-against-input causes or "its chunking" when only the strings
    // differ. A path-convention md1 no longer reaches it from the CLI
    // (spec PR 50 item (6)), so the form keeps this library row.
    let lines = |p| mr_codec::guard::upgrade_md1_lines("0123456789abcdef", p);
    let marked = mr_codec::guard::upgrade_md1_marking("0123456789abcdef");
    assert_eq!(
        lines(mr_codec::guard::PrintedMd1::BitsOnly("the chunking"))[2],
        format!(
            "keep only one (0, 0) md1 card, yours or the one printed above, beside each kit's re-mint lines, marked {marked}; it differs from your md1 card only in its bits (the chunking): either engraving re-mints the same card"
        )
    );
    assert_eq!(
        lines(mr_codec::guard::PrintedMd1::Same)[2],
        format!(
            "keep only the (0, 0) md1 card printed above, beside each kit's re-mint lines, marked {marked}"
        )
    );
}

// ---- Build readings of PR 50, item 2: the keep line's causes ---------------
//
// Spec §6 "Upgrade and old md1 copies" (spec PR 53, `68bd8d6`): the causes
// of `upgrade`'s keep line on hand-made md1 bits. TRACE table "Spec PR 50
// build review r1 fold".

const T: Network = Network::Testnet;

/// `template` keyless at `decl`, with a Fingerprints TLV on every seat
/// (else the keep line is the added-fingerprints one).
fn md1(template: &str, decl: impl Fn(u8) -> PathDecl) -> Descriptor {
    let d = c6::raw_keyless(template);
    let n = d.n;
    let mut d = c6::with_decl(&d, decl(n));
    d.tlv.fingerprints = Some((0..n).map(|i| (i, [0x5a, i, 0x01, 0x7e])).collect());
    d
}

/// The path convention written out (round 0 for every seat).
fn convention(d: &Descriptor) -> Descriptor {
    c6::conv(d, None, T)
}

/// The keep line's causes for the given md1 strings.
fn causes(strings: &[String]) -> Vec<&'static str> {
    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
    let input = upgrade::read_md1(&refs).expect("read");
    let md1 = upgrade::admit(&input, T).expect("admit");
    let p = upgrade::payload(&md1, None, T).expect("payload");
    let printed = mr_codec::card::md1_card(&p).expect("md1").strings;
    upgrade::keep_causes(&refs, &input, &md1, &printed, T).expect("causes")
}

fn to_bits(bytes: &[u8], len: usize) -> Vec<bool> {
    (0..len)
        .map(|i| (bytes[i / 8] >> (7 - i % 8)) & 1 == 1)
        .collect()
}

fn to_bytes(bits: &[bool]) -> Vec<u8> {
    let mut out = vec![0u8; bits.len().div_ceil(8)];
    for (i, b) in bits.iter().enumerate() {
        if *b {
            out[i / 8] |= 1 << (7 - i % 8);
        }
    }
    out
}

/// `d`'s payload bits with one varint of an origin path component
/// (48) written non-minimally (`l` = 7 in place of 6): the same payload,
/// non-canonical bits. Checked by decoding back to `d`.
fn non_canonical(d: &Descriptor) -> Vec<bool> {
    let (b, n) = md_codec::encode_payload_unadmitted(d).expect("encode");
    let bits = to_bits(&b, n);
    let pat: Vec<bool> = "0110110000".chars().map(|c| c == '1').collect();
    let rep: Vec<bool> = "01110110000".chars().map(|c| c == '1').collect();
    for at in 0..=bits.len() - pat.len() {
        if bits[at..at + pat.len()] != pat[..] {
            continue;
        }
        let mut v = bits[..at].to_vec();
        v.extend_from_slice(&rep);
        v.extend_from_slice(&bits[at + pat.len()..]);
        let bytes = to_bytes(&v);
        if md_codec::decode_payload(&bytes, v.len()).is_ok_and(|x| x == *d) {
            return v;
        }
    }
    panic!("no path varint found")
}

/// One md1 string of `bits`.
fn one(bits: &[bool]) -> Vec<String> {
    vec![md_codec::codex32::wrap_payload(&to_bytes(bits), bits.len()).expect("wrap")]
}

/// `bits` (whole bytes, zero-padded) cut into `count` chunks as `split`
/// cuts its bytes, the chunk set id `d`'s.
fn chunks(d: &Descriptor, bits: &[bool], count: usize) -> Vec<String> {
    let all = to_bytes(bits);
    let id = md_codec::chunk::derive_chunk_set_id(
        &md_codec::identity::compute_md1_encoding_id(d).expect("id"),
    );
    let per = all.len().div_ceil(count);
    (0..count)
        .map(|i| {
            let v = &all[(i * per).min(all.len())..((i + 1) * per).min(all.len())];
            let h = ChunkHeader {
                version: d.wire_version(),
                chunk_set_id: id,
                count: count as u8,
                index: i as u8,
            };
            let mut w = md_codec::bitstream::BitWriter::new();
            h.write(&mut w).expect("header");
            for b in v {
                w.write_bits(u64::from(*b), 8);
            }
            md_codec::codex32::wrap_payload(&w.into_bytes(), 38 + 8 * v.len()).expect("wrap")
        })
        .collect()
}

/// `split`'s chunk count for `bits`.
fn split_count(bits: &[bool]) -> usize {
    (bits.len().div_ceil(8) * 8)
        .div_ceil(md_codec::chunk::SINGLE_STRING_PAYLOAD_BIT_LIMIT)
        .max(1)
}

fn canonical_bits(d: &Descriptor) -> Vec<bool> {
    let (b, n) = md_codec::encode_payload_unadmitted(d).expect("encode");
    to_bits(&b, n)
}

const SMALL: &str = "wsh(pk(@0))";
const BIG: &str = "wsh(multi(2,@0,@1,@2,@3,@4,@5))";

/// [`SMALL`]'s one path as the shared path: the form that `upgrade` writes.
fn small_paths(n: u8) -> PathDecl {
    let mut d = c6::bip48_paths(n);
    if let PathDeclPaths::Divergent(v) = &d.paths {
        d.paths = PathDeclPaths::Shared(v[0].clone());
    }
    d
}

#[test]
fn jf6_s50r1_r2_lib_non_canonical_single_string_reads_its_bits() {
    let d = md1(SMALL, small_paths);
    assert_eq!(causes(&one(&non_canonical(&d))), [KEEP_CAUSE_BITS]);
    // The canonical string: no cause, the general line.
    assert!(causes(&one(&canonical_bits(&d))).is_empty());
}

#[test]
fn jf6_s50r1_r2_lib_non_canonical_chunk_set_of_one_reads_bits_and_chunking() {
    // The worked example: a chunk set of non-canonical bits whose
    // payload fits one string.
    let d = md1(SMALL, small_paths);
    let bits = non_canonical(&d);
    assert_eq!(split_count(&bits), 1);
    assert_eq!(
        causes(&chunks(&d, &bits, 1)),
        [KEEP_CAUSE_BITS, KEEP_CAUSE_CHUNKING]
    );
    // `split`'s own chunk set of one of the canonical bits: the chunking
    // alone.
    let s = md_codec::chunk::split_unadmitted(&d).expect("split");
    assert_eq!(causes(&s), [KEEP_CAUSE_CHUNKING]);
}

#[test]
fn jf6_s50r1_r2_lib_big_non_canonical_chunk_set_cut_as_split_reads_its_bits() {
    let d = md1(BIG, c6::bip48_paths);
    let bits = non_canonical(&d);
    let n = split_count(&bits);
    assert!(n > 1, "{n}");
    assert_eq!(causes(&chunks(&d, &bits, n)), [KEEP_CAUSE_BITS]);
    // `split`'s own chunk set of the canonical bits: no cause.
    let s = md_codec::chunk::split_unadmitted(&d).expect("split");
    assert!(causes(&s).is_empty());
}

#[test]
fn jf6_s50r1_r2_lib_big_chunk_set_cut_once_more_reads_the_chunking() {
    let d = md1(BIG, c6::bip48_paths);
    let bits = canonical_bits(&d);
    let n = split_count(&bits);
    assert!(n > 1, "{n}");
    assert_eq!(causes(&chunks(&d, &bits, n + 1)), [KEEP_CAUSE_CHUNKING]);
    assert!(causes(&chunks(&d, &bits, n)).is_empty());
}

/// `d` (the convention written out, divergent) with seat 0's path as
/// the shared declaration and every other seat's in an
/// OriginPathOverrides TLV.
fn in_overrides(d: &Descriptor) -> Descriptor {
    let PathDeclPaths::Divergent(v) = &d.path_decl.paths else {
        panic!("divergent")
    };
    let mut d = d.clone();
    d.tlv.origin_path_overrides = Some(
        v.iter()
            .enumerate()
            .skip(1)
            .map(|(i, p)| (i as u8, p.clone()))
            .collect(),
    );
    d.path_decl = PathDecl {
        n: d.n,
        paths: PathDeclPaths::Shared(v[0].clone()),
    };
    d
}

#[test]
fn jf6_s50r1_r2_lib_convention_paths_in_overrides_read_the_path_cause() {
    let d = in_overrides(&convention(&md1(BIG, c6::bip48_paths)));
    let bits = canonical_bits(&d);
    let n = split_count(&bits);
    let printed_one = n == 1;
    let s = if printed_one {
        one(&bits)
    } else {
        chunks(&d, &bits, n)
    };
    assert_eq!(causes(&s), [KEEP_CAUSE_PATHS]);
    // Cut into one chunk more than `split` makes: the path cause and
    // the chunking.
    assert_eq!(
        causes(&chunks(&d, &bits, n + 1)),
        [KEEP_CAUSE_PATHS, KEEP_CAUSE_CHUNKING]
    );
    // The convention written out as P⁺ writes it: no path cause.
    let d = convention(&md1(SMALL, c6::bip48_paths));
    assert!(causes(&one(&canonical_bits(&d))).is_empty());
}

#[test]
fn jf6_s50r1_r2_lib_one_seat_divergent_declaration_reads_the_path_cause() {
    let c = convention(&md1(SMALL, c6::bip48_paths));
    let p: OriginPath = match &c.path_decl.paths {
        PathDeclPaths::Shared(p) => p.clone(),
        PathDeclPaths::Divergent(v) => v[0].clone(),
    };
    let d = c6::with_decl(
        &c,
        PathDecl {
            n: 1,
            paths: PathDeclPaths::Divergent(vec![p]),
        },
    );
    assert_eq!(causes(&one(&canonical_bits(&d))), [KEEP_CAUSE_PATHS]);
}

// ---- Nits batch B (errata E56 "Nits batch B"): the library rows -------------

#[test]
fn jf6_n_j7_n5_lib_mixed_case_names_the_next_step() {
    // J7 N-5: the mixed-case refusal had no next step.
    assert_eq!(
        Error::MixedCase.to_string(),
        "the string mixes upper and lower case (BIP 173 forbids mixed case): type it again in one case (all lower case, as `mr create` prints it)"
    );
}

#[test]
fn jf6_n_j7_n4_lib_kit_copy_text_names_the_executor_kit() {
    // J7 N-4: "kits that do not hold seat @0's seed hold its mk1 plate" is
    // false for an executor-mode heir's kit.
    let t = mr_codec::error::kit_copy_text(0);
    assert!(
        t.ends_with(
            "ask for a copy (an executor-mode heir's kit holds none: its executor's kit does)"
        ),
        "{t}"
    );
}

// ---- Spec PR 55 build (journeys round 6 fix-list items 3, 4 and 7) --------

#[test]
fn jf6_s55_3_lib_card_length_words_give_the_runs() {
    // Spec §3 *Card length*: "<n> characters, `mr1` included, in 1 string"
    // or "… in <k> chunks: <runs>", each run "<c> of <len>" in chunk-index
    // order, joined as a list, <n> grouped.
    use mr_codec::kits::card_length_words;
    let s = |n: usize| "q".repeat(n);
    assert_eq!(
        card_length_words(&[s(70)]),
        "70 characters, `mr1` included, in 1 string"
    );
    let six: Vec<String> = (0..5).map(|_| s(93)).chain([s(85)]).collect();
    assert_eq!(
        card_length_words(&six),
        "550 characters, `mr1` included, in 6 chunks: 5 of 93 and 1 of 85"
    );
    assert_eq!(
        card_length_words(&[s(85), s(83)]),
        "168 characters, `mr1` included, in 2 chunks: 1 of 85 and 1 of 83"
    );
    let many: Vec<String> = (0..60).map(|_| s(96)).chain([s(43)]).collect();
    assert_eq!(
        card_length_words(&many),
        "5,803 characters, `mr1` included, in 61 chunks: 60 of 96 and 1 of 43"
    );
    // Runs follow one another in chunk-index order; equal lengths apart are
    // two runs.
    assert_eq!(
        card_length_words(&[s(93), s(85), s(93)]),
        "271 characters, `mr1` included, in 3 chunks: 1 of 93, 1 of 85 and 1 of 93"
    );
    // Every chunk the same length: one run.
    assert_eq!(
        card_length_words(&[s(90), s(90)]),
        "180 characters, `mr1` included, in 2 chunks: 2 of 90"
    );
}

#[test]
fn jf6_s55_4_lib_lead_comes_before_the_first_seat() {
    // Spec §4 *Missing and misplaced keys*: the lead, when given, comes
    // before the first seat's sentence; the notes are kept as they are.
    let lead = "plate 1 and plate 2 are round 0's, and this card's seats @0 and @1 are at round 1: give this set's plates of those seats; ";
    let e = Error::SeatMissing {
        seat: 0,
        letter: 'A',
        record: None,
        also: vec![(1, 'B')],
        notes: vec!["n0".to_owned()],
        also_notes: Box::new(vec!["n1".to_owned()]),
        mint: Box::default(),
        hot: Box::default(),
        lead: lead.into(),
    }
    .to_string();
    assert!(
        e.starts_with(&format!(
            "{lead}seat @0, letter A: no seed and no plate of this set given (n0): give seat @0's seed"
        )),
        "{e}"
    );
    assert!(
        e.ends_with("(seat @1 (letter B) is missing too; n1)"),
        "{e}"
    );
}

#[test]
fn jf6_s55_7_lib_truncated_purpose_header_says_to_remint() {
    // Spec §3 *Purpose number on the card*: "the card header ends inside
    // its purpose number field; " and the re-mint sentence; any other field
    // keeps its text.
    let t = Error::HeaderTruncated(mr_codec::header::PURPOSE_FIELD).to_string();
    assert_eq!(
        t,
        format!(
            "the card header ends inside its purpose number field; {}",
            mr_codec::error::PRE_RELEASE_REMINT
        )
    );
    let other = Error::HeaderTruncated("horizon").to_string();
    assert_eq!(other, "the card header ends inside its horizon field");
}

// ---- Spec PR 55 build, review r1 fold (`agent-reports/whole-diff-mr-JF6-s55-r1-A.md`)

#[test]
fn jf6_s55_r1_lib_card_length_words_literals() {
    // Review A M-2: literal inputs, one string, two runs, one run of four and
    // a total over 999.
    use mr_codec::kits::card_length_words;
    assert_eq!(
        card_length_words(&["mr1qpzry9x8"]),
        "11 characters, `mr1` included, in 1 string"
    );
    assert_eq!(
        card_length_words(&["mr1qpzry", "mr1qpzry", "mr1qp"]),
        "21 characters, `mr1` included, in 3 chunks: 2 of 8 and 1 of 5"
    );
    assert_eq!(
        card_length_words(&["mr1qpz", "mr1qpz", "mr1qpz", "mr1qpz"]),
        "24 characters, `mr1` included, in 4 chunks: 4 of 6"
    );
    let hundred = format!("mr1{}", "q".repeat(97));
    let ten: Vec<&str> = (0..10).map(|_| hundred.as_str()).collect();
    assert_eq!(
        card_length_words(&ten),
        "1,000 characters, `mr1` included, in 10 chunks: 10 of 100"
    );
}

/// A seating of `template`'s card (convention paths, or one shared path)
/// for `verb`, with each seat's own plate and the paths of the plates of
/// `moved` set by `path_of`.
fn moved_seating(
    template: &str,
    verb: mr_codec::plates::SeatVerb,
    shared: bool,
    moved: &[usize],
    path_of: impl Fn(usize) -> &'static str,
    keep: &[usize],
) -> (
    mr_codec::seating::SeatingCard,
    Result<mr_codec::seating::Seating, Error>,
) {
    use mr_codec::corpus_m10a::{KeySpec, SeatCase, SeedSpec};
    let n = template.matches('@').count();
    let mut case = SeatCase::new(
        template,
        (0..n as u8).map(|i| SeedSpec::tag(i, "s55r1")).collect(),
        verb,
    );
    case.shared_path = shared;
    case.keys = (0..n as u8).map(KeySpec::plate).collect();
    let card = case.card().expect("card");
    let mut keys = case.key_inputs_for(&card).expect("keys");
    for &k in moved {
        keys[k].path = path_of(k).parse().expect("path");
    }
    let keys: Vec<_> = keys
        .into_iter()
        .enumerate()
        .filter(|(k, _)| moved.contains(k) || keep.contains(k))
        .map(|(_, k)| k)
        .collect();
    let mut inputs = mr_codec::seating::SeatingInputs::new(verb);
    inputs.keys = &keys;
    let r = mr_codec::seating::seat(&card, &inputs);
    (card, r)
}

#[test]
fn jf6_s55_r1_lib_shared_path_lead_names_a_key_once() {
    // Review C M-1: seats at one shared origin path (an upgraded md1's): one
    // key of another round has a note at every missing seat; the lead names
    // it once.
    let (_, r) = moved_seating(
        "wsh(multi(2,@0,@1,@2))",
        mr_codec::plates::SeatVerb::Member,
        true,
        &[0],
        |_| "m/48'/1'/0'/34'",
        &[2],
    );
    let Err(Error::SeatMissing { lead, .. }) = r else {
        panic!("{r:?}");
    };
    assert_eq!(
        &*lead,
        "plate 1 is round 1's, and this card's seats @0 and @1 are at round 0: give this set's plates of those seats; "
    );
}

#[test]
fn jf6_s55_r1_lib_filled_descriptor_drops_a_lead_of_other_seats() {
    // Review C M-3: a seating that refuses later keeps its lead only for the
    // missing seats it was built from.
    let paths = |k: usize| match k {
        0 => "m/270028'/1'/32'",
        _ => "m/270028'/1'/33'",
    };
    let (card, r) = moved_seating(
        "wsh(multi(2,@0,@1,@2))",
        mr_codec::plates::SeatVerb::ForSpend,
        false,
        &[0, 1],
        paths,
        &[2],
    );
    let mut s = r.expect("for-spend seats with a warning");
    let lead = "plate 1 and plate 2 are round 1's, and this card's seats @0 and @1 are at round 0: give this set's plates of those seats; ";
    let Err(Error::SeatMissing { lead: got, .. }) = s.filled_descriptor(&card.descriptor) else {
        panic!("refused");
    };
    assert_eq!(&*got, lead);
    // Seat @0 filled since (here by hand): seat @1 alone is missing, and the
    // lead, about @0 and @1, is not said.
    s.seats[0] = s.seats[2].clone();
    let Err(Error::SeatMissing {
        seat, lead: got, ..
    }) = s.filled_descriptor(&card.descriptor)
    else {
        panic!("refused");
    };
    assert_eq!(seat, 1);
    assert_eq!(&*got, "");
}

#[test]
fn jf6_s55_r1_lib_binding_after_seating_drops_a_stale_lead() {
    // Review r1 D M-1: `member --for-spend` seats, then applies its `@i=`
    // bindings; a binding that fills seat @0 leaves seat @1 missing alone,
    // and the refusal must not lead with "seats @0 and @1".
    use mr_codec::corpus_m10a::{KeySpec, SeatCase, SeedSpec};
    use mr_codec::plates::SeatVerb;
    let mut case = SeatCase::new(
        "wsh(multi(2,@0,@1,@2))",
        (0..3u8).map(|i| SeedSpec::tag(i, "s55r1")).collect(),
        SeatVerb::ForSpend,
    );
    case.keys = (0..3u8).map(KeySpec::plate).collect();
    let card = case.card().expect("card");
    let own = case.key_inputs_for(&card).expect("keys");
    // Plates 1 and 2: seats @0 and @1 at round 1; plate 3: seat @2's own;
    // plate 4: seat @0's own, given only as its binding.
    let mut keys = own.clone();
    keys[0].path = "m/270028'/1'/32'".parse().expect("path");
    keys[1].path = "m/270028'/1'/33'".parse().expect("path");
    let mut seated_keys = keys.clone();
    seated_keys.truncate(3);
    let mut inputs = mr_codec::seating::SeatingInputs::new(SeatVerb::ForSpend);
    inputs.keys = &seated_keys;
    let mut s = mr_codec::seating::seat(&card, &inputs).expect("for-spend seats");
    let mut all = seated_keys.clone();
    let mut fourth = own[0].clone();
    fourth.position = 4;
    all.push(fourth);
    let bindings = std::collections::BTreeMap::from([(0u8, 4usize)]);
    s.apply_bindings(&card, &bindings, &all).expect("binding");
    let Err(Error::SeatMissing { seat, lead, .. }) = s.filled_descriptor(&card.descriptor) else {
        panic!("refused");
    };
    assert_eq!(seat, 1);
    assert_eq!(&*lead, "");
}
