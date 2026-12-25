//! FIX sec-export-next-shape0-seats: a `--next` member target the row
//! check refuses, on an addendum whose shape 0 writes its mapping, prints
//! its descriptors from shape 0's own `@j` at card seat `mapping[j]` (spec
//! §3 *Shapes*, §7 `export` *Members the row check refuses*). Every
//! fixture runs on signet. Each test is one TRACE row (its name is the
//! row's).

use crate::fj1_common::*;

use md_codec::Descriptor;
use mr_codec::Network;
use mr_codec::card;
use mr_codec::chunked;
use mr_codec::eval::{EpochAxis, Row};
use mr_codec::header::{CardLink, Header, SeatMap, SlotTable};

pub(crate) const SIG: Network = Network::Signet;

/// Shape 0 of the addendum, in its own `@j`: `m11_cross`'s mixing
/// template, its `@1` at card seat 3 (seed G); slot 1's row turns @1's
/// block wait into a height deadline beside its time deadline, a path
/// with both kinds of `after()` at every epoch (a row `create` refuses).
pub(crate) const MIX0: &str =
    "wsh(or_d(pk(@0),and_v(v:pkh(@1),and_v(v:after(1950000000),older(144)))))";

/// The row check's cause for the mixing slot 1.
pub(crate) const MIX_CAUSE: &str = "the row creates timelock mixing on a path (a height and a time after(), or a block and a time older(); BIP 379)";

fn sig(mut v: Vec<String>) -> Vec<String> {
    v.extend(s(&["--network", "signet"]));
    v
}

pub(crate) fn fp_bytes(l: char, seat: usize) -> [u8; 4] {
    let h = fp(&seed(l, seat));
    let mut b = [0u8; 4];
    for (k, x) in b.iter_mut().enumerate() {
        *x = u8::from_str_radix(&h[2 * k..2 * k + 2], 16).expect("hex");
    }
    b
}

/// Fixture N on signet (seats B, C, F; K = 2).
pub(crate) fn n_sig() -> Made {
    create(&sig(n_args(&[])))
}

/// The addendum of `n` (σ_base 2, n_new 1, m 4; seats B, C, F, G): one
/// shape, [`MIX0`] at card seats 0 and 3, slot 1 the mixing row; written
/// by hand (this release's `create` refuses the row).
fn mix_addendum(n: &Made) -> Vec<String> {
    let parent = mr_codec::chunked::decode_strings(&n.strings, SIG).expect("N decodes");
    let seats: Vec<u8> = vec![0, 3];
    let mut d: Descriptor = mr_codec::corpus_m6::keyless(MIX0);
    d.tlv.fingerprints = Some(vec![(0, fp_bytes('B', 0)), (1, fp_bytes('G', 3))]);
    let d = card::with_convention_seat_paths(&d, &seats, None, SIG).expect("seat paths");
    let units = mr_codec::walk::unit_walk(&d).expect("walk").units.len() as u8;
    let row: Row = "keep to-deadline:0".parse().expect("row");
    let h = Header {
        axis: EpochAxis {
            delta_height: Some(52_560),
            delta_time: Some(15_778_800),
            anchor_height: Some(900_000),
            anchor_time: None,
        },
        horizon: None,
        units,
        slots: 2,
        table: SlotTable::Rows(vec![row]),
        own_wallet: None,
        seat_map: SeatMap::Written(vec![1, 2, 5, 6]),
        bundle: None,
        path_convention: true,
        rounds: None,
        more_shapes: Vec::new(),
        room: parent.header.s_total() - 2,
        link: Some(CardLink::Addendum {
            parent_set_id: *parent.set_id().as_bytes(),
            sigma_base: 2,
            n_new: 1,
        }),
        shape0_mapping: Some(seats),
    };
    chunked::encode_card_shapes(&h, &[d], SIG).expect("writes")
}

/// `mr export` of N with the addendum `a` (`--card`), on signet at the
/// fixture tip, given `seeds` (each `(letter, seat)`), with the one target
/// `--next 0:<d8>:<at>`, the addendum's member `at` (`<e>/<s>`).
pub(crate) fn export_target(
    n: &Made,
    a: &[String],
    d8: &str,
    seeds: &[(char, usize)],
    at: &str,
) -> std::process::Output {
    let mut args = s(&["export"]);
    args.extend(n.strings.iter().cloned());
    args.extend(s(&[
        "--card",
        &a.join(" "),
        "--network",
        "signet",
        "--seeds",
    ]));
    args.extend(seeds.iter().map(|&(l, i)| words(l, i)));
    args.extend(s(&["--next", &format!("0:{d8}:{at}")]));
    args.extend(tip());
    let o = run(&args);
    if std::env::var_os("SEC_SHAPE0_DUMP").is_some() {
        eprintln!(
            "exit={:?}\nSTDOUT:\n{}\nSTDERR:\n{}",
            o.status.code(),
            out(&o),
            err(&o)
        );
    }
    o
}

/// The receive and change lines under `head`, without their "  receive: "
/// and "  change: ".
fn pair_under(o: &std::process::Output, head: &str) -> [String; 2] {
    let t = out(o);
    let lines: Vec<&str> = t.lines().collect();
    let i = lines
        .iter()
        .position(|l| *l == head)
        .unwrap_or_else(|| panic!("no head {head:?} in:\n{t}"));
    let rc = lines[i + 1]
        .strip_prefix("  receive: ")
        .expect("receive line");
    let ch = lines[i + 2]
        .strip_prefix("  change: ")
        .expect("change line");
    [rc.to_owned(), ch.to_owned()]
}

/// Each key of `desc`, `[<origin>]<xpub>`, in order, without its
/// `/<chain>/*` steps.
pub(crate) fn keys_of(desc: &str) -> Vec<String> {
    desc.split('[')
        .skip(1)
        .map(|k| {
            let close = k.find(']').expect("a key origin");
            let end = k[close..].find('/').map_or(k.len(), |x| close + x);
            format!("[{}", &k[..end])
        })
        .collect()
}

/// N on signet, the addendum, its digest's first 8 hex digits, the
/// refused target's head, and the oracle: the keys of member (0, 0)'s
/// receive descriptor, which `export` fills from shape 0's mapping
/// (`member_descs`), given the seeds of shape 0's two seats.
fn setup() -> (Made, Vec<String>, String, String, Vec<String>) {
    let n = n_sig();
    let a = mix_addendum(&n);
    let ad = mr_codec::chunked::decode_strings(&a, SIG).expect("A decodes");
    let d8 = ad.digest().to_hex()[..8].to_owned();
    let head = format!(
        "member (0, 1) [card {d8}] is skipped (owner policy, which `create` refuses: {MIX_CAUSE}); its descriptors, for a recovery by hand with other tools:"
    );
    let o = export_target(&n, &a, &d8, &[('B', 0), ('G', 3)], "0/0");
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let t = out(&o);
    let lines: Vec<&str> = t.lines().collect();
    let i = lines
        .iter()
        .position(|l| l.starts_with(&format!("member (0, 0) [card {d8}]: ")))
        .unwrap_or_else(|| panic!("no member (0, 0) label in:\n{t}"));
    let want = keys_of(lines[i + 1]);
    assert_eq!(want.len(), 2, "{}", lines[i + 1]);
    assert!(
        want[0].starts_with(&format!("[{}/270028h/1h/0h]", fp(&seed('B', 0))))
            && want[1].starts_with(&format!("[{}/270028h/1h/3h]", fp(&seed('G', 3)))),
        "{want:?}"
    );
    (n, a, d8, head, want)
}

/// TRACE `sec_export_next_shape0_seats_shape_seeds`: given the seeds of
/// shape 0's two seats only (card seats 0 and 3; N's seats 1 and 2 are
/// in no shape of the addendum), the refused target's pair prints, its
/// keys shape 0's `@0` at card seat 0 and `@1` at card seat 3.
#[test]
fn sec_export_next_shape0_seats_shape_seeds() {
    let (n, a, d8, head, want) = setup();
    let o = export_target(&n, &a, &d8, &[('B', 0), ('G', 3)], "0/1");
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    for desc in pair_under(&o, &head) {
        assert_eq!(keys_of(&desc), want, "{desc}");
    }
}

/// TRACE `sec_export_next_shape0_seats_every_seed`: given every card
/// seat's seed, the refused target's pair has the same keys, never card
/// seat 1's key at shape 0's `@1`.
#[test]
fn sec_export_next_shape0_seats_every_seed() {
    let (n, a, d8, head, want) = setup();
    let o = export_target(
        &n,
        &a,
        &d8,
        &[('B', 0), ('C', 1), ('F', 2), ('G', 3)],
        "0/1",
    );
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    for desc in pair_under(&o, &head) {
        assert_eq!(keys_of(&desc), want, "{desc}");
    }
}

#[test]
fn parent_only_record_names_the_unused_path() {
    let a = mix_addendum(&n_sig());
    let e =
        mr_codec::api::record_plates(a, vec![rec('C', 1, 0)], SIG, mr_codec::api::PlateUse::Cut)
            .unwrap_err();
    assert!(
        e.message.contains("not used by this card") && e.message.contains("parent"),
        "{}",
        e.message
    );
}
