//! FIX sec-export-shape-k-refused-targets (errata E117): on a card of two or
//! more shapes `export` names the members the row check refuses in every
//! shape, not in shape 0 only: the "skipped:" line per shape, and a `--next`
//! target's head and descriptors per shape (spec §7 `export` *Members the
//! row check refuses*). Fixtures of `sec_export_shape0.rs`, on signet. Each
//! test is one TRACE row (its name is the row's).

use crate::fj1_common::*;
use crate::sec_export_shape0::{MIX_CAUSE, MIX0, SIG, export_target, fp_bytes, keys_of, n_sig};

use mr_codec::card;
use mr_codec::chunked;
use mr_codec::eval::{EpochAxis, Row};
use mr_codec::header::{CardLink, Header, SeatMap, ShapeHeader, SlotTable};

const EVERY_SEED: &[(char, usize)] = &[('B', 0), ('C', 1), ('F', 2), ('G', 3)];

/// The addendum, its digest's first 8 hex digits and its shapes' labels.
struct Two {
    n: Made,
    a: Vec<String>,
    d8: String,
    label: [String; 2],
}

/// An addendum of N with two shapes, written by hand (this release's
/// `create` refuses the row): [`MIX0`] at card seats 0 and 3, and at card
/// seats 2 and 3. Slot 1 is the mixing row in shape 1, and in shape 0 when
/// `both`; else shape 0 has slot 0 alone.
fn two(both: bool) -> Two {
    let n = n_sig();
    let parent = chunked::decode_strings(&n.strings, SIG).expect("N decodes");
    let desc = |seats: &[u8], fps: [(char, usize); 2]| {
        let mut d = mr_codec::corpus_m6::keyless(MIX0);
        d.tlv.fingerprints = Some(
            (0u8..)
                .zip(fps)
                .map(|(j, (l, i))| (j, fp_bytes(l, i)))
                .collect(),
        );
        card::with_convention_seat_paths(&d, seats, None, SIG).expect("seat paths")
    };
    let ds = [
        desc(&[0, 3], [('B', 0), ('G', 3)]),
        desc(&[2, 3], [('F', 2), ('G', 3)]),
    ];
    let units = mr_codec::walk::unit_walk(&ds[0]).expect("walk").units.len() as u8;
    let row: Row = "keep to-deadline:0".parse().expect("row");
    let axis = |anchor: bool| EpochAxis {
        delta_height: anchor.then_some(52_560),
        delta_time: Some(15_778_800),
        anchor_height: anchor.then_some(900_000),
        anchor_time: None,
    };
    let (table0, slots0) = if both {
        (SlotTable::Rows(vec![row.clone()]), 2)
    } else {
        mr_codec::corpus_m6::none()
    };
    let h = Header {
        axis: axis(both),
        horizon: None,
        units,
        slots: slots0,
        table: table0,
        own_wallet: None,
        seat_map: SeatMap::Written(vec![1, 2, 5, 6]),
        bundle: None,
        path_convention: true,
        rounds: None,
        more_shapes: vec![ShapeHeader {
            axis: axis(true),
            units,
            slots: 2,
            table: SlotTable::Rows(vec![row]),
            own_wallet: None,
            n: ds[1].n,
            mapping: vec![2, 3],
        }],
        room: parent.header.s_total() - 2,
        link: Some(CardLink::Addendum {
            parent_set_id: *parent.set_id().as_bytes(),
            sigma_base: 2,
            n_new: 1,
        }),
        shape0_mapping: Some(vec![0, 3]),
    };
    let a = chunked::encode_card_shapes(&h, &ds, SIG).expect("writes");
    let c = chunked::decode_strings(&a, SIG).expect("A decodes");
    let label = [0, 1].map(|k| c.shape(k).expect("shape").label());
    Two {
        d8: c.digest().to_hex()[..8].to_owned(),
        n,
        a,
        label,
    }
}

impl Two {
    fn head(&self, k: usize) -> String {
        format!(
            "member (0, 1) [card {}, {}] is skipped (owner policy, which `create` refuses: {MIX_CAUSE}); its descriptors, for a recovery by hand with other tools:",
            self.d8, self.label[k]
        )
    }

    fn skip(&self, k: usize, epochs: &str) -> String {
        format!(
            "skipped: slot 1 of card {}, {}, at epochs {epochs} (owner policy, which `create` refuses: {MIX_CAUSE}): no call here takes them; keep this card: its skipped members may hold funds",
            self.d8, self.label[k]
        )
    }

    fn target(&self, seeds: &[(char, usize)], at: &str) -> std::process::Output {
        export_target(&self.n, &self.a, &self.d8, seeds, at)
    }

    /// The oracle: shape `k`'s keys, from the receive descriptor of its
    /// member (0, 0), which the row check passes.
    fn keys(&self, k: usize) -> Vec<String> {
        let o = self.target(EVERY_SEED, "0/0");
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        let t = out(&o);
        let lines: Vec<&str> = t.lines().collect();
        let i = lines
            .iter()
            .position(|l| l.starts_with("member (0, 0) ") && l.ends_with(&self.label[k]))
            .unwrap_or_else(|| panic!("no member (0, 0) of {} in:\n{t}", self.label[k]));
        keys_of(lines[i + 1])
    }
}

/// The receive and change lines under the one line equal to `head`.
fn pair_under(t: &str, head: &str) -> [String; 2] {
    let lines: Vec<&str> = t.lines().collect();
    let at: Vec<usize> = (0..lines.len()).filter(|&i| lines[i] == head).collect();
    assert_eq!(at.len(), 1, "head {head:?} in:\n{t}");
    let pair = |i: usize, lead: &str| lines[i].strip_prefix(lead).expect(lead).to_owned();
    [
        pair(at[0] + 1, "  receive: "),
        pair(at[0] + 2, "  change: "),
    ]
}

/// TRACE `sec_export_shapek_target_every_shape`: a target both shapes refuse
/// prints a head and a pair for each, each with its own shape's keys.
#[test]
fn sec_export_shapek_target_every_shape() {
    let c = two(true);
    let o = c.target(EVERY_SEED, "0/1");
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert_ne!(c.keys(0), c.keys(1));
    for k in 0..2 {
        for d in pair_under(&t, &c.head(k)) {
            assert_eq!(keys_of(&d), c.keys(k), "{d}");
        }
    }
}

/// TRACE `sec_export_shapek_target_shape1_alone`: a target only shape 1 has
/// (shape 0 has slot 0 alone) prints shape 1's head and pair, exit 0; it was
/// "nothing to export".
#[test]
fn sec_export_shapek_target_shape1_alone() {
    let c = two(false);
    let o = c.target(EVERY_SEED, "0/1");
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let t = out(&o);
    for d in pair_under(&t, &c.head(1)) {
        assert_eq!(keys_of(&d), c.keys(1), "{d}");
    }
    assert!(!t.contains(&c.head(0)), "{t}");
}

/// TRACE `sec_export_shapek_target_seat_missing`: with shape 1's seat @2
/// given nothing, its target gets the head that names the seat, and the run
/// is refused with the cause.
#[test]
fn sec_export_shapek_target_seat_missing() {
    let c = two(false);
    let o = c.target(&[('B', 0), ('G', 3)], "0/1");
    assert_ne!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    let t = out(&o);
    let head = format!(
        "member (0, 1) [card {}, {}] is skipped (owner policy, which `create` refuses: {MIX_CAUSE}); no descriptor can be written for it: no seating fills it (seat @2 missing)",
        c.d8, c.label[1]
    );
    assert!(t.lines().any(|l| l == head), "{t}");
    assert!(
        t.contains(&format!(
            "no member the `--next` targets name is emitted: (0, 1) of {} the row check refuses it (owner policy; no descriptor can be written for it)",
            c.label[1]
        )),
        "{t}{}",
        err(&o)
    );
}

/// TRACE `sec_export_shapek_skip_line_every_shape`: a plain run names the
/// refused slot of each shape, on stdout, as a warning, and in the heir
/// file, where the line ends at "may hold funds".
#[test]
fn sec_export_shapek_skip_line_every_shape() {
    for both in [true, false] {
        let c = two(both);
        let heir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("sec_export_shapek_{both}.txt"));
        let _ = std::fs::remove_file(&heir);
        let mut args = s(&["export"]);
        args.extend(c.n.strings.iter().cloned());
        args.extend(s(&[
            "--card",
            &c.a.join(" "),
            "--network",
            "signet",
            "--heir-file",
            heir.to_str().expect("path"),
            "--seeds",
        ]));
        args.extend(EVERY_SEED.iter().map(|&(l, i)| words(l, i)));
        args.extend(tip());
        let o = run(&args);
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        assert!(
            out(&o).contains("do not take this run as empty, and keep this card"),
            "{}",
            out(&o)
        );
        assert!(
            err(&o).lines().any(|line| line.contains(&c.label[1])
                && line.contains("owner policy, which `create` refuses; recovery")),
            "{}",
            err(&o)
        );
        let file = std::fs::read_to_string(&heir).expect("the heir file");
        for k in 0..2 {
            let lead = format!("skipped: slot 1 of card {}, {}, at", c.d8, c.label[k]);
            let t = out(&o);
            let found: Vec<&str> = t.lines().filter(|l| l.starts_with(&lead)).collect();
            if k == 0 && !both {
                assert!(found.is_empty(), "{found:?}");
                continue;
            }
            assert_eq!(found.len(), 1, "{lead:?} in:\n{t}");
            let epochs = found[0]
                .split(" at epochs ")
                .nth(1)
                .and_then(|x| x.split(" (").next())
                .expect("epochs");
            assert_eq!(epochs, "0 … 12", "{k}");
            let short = c.skip(k, epochs);
            let long = format!(
                "{short}; for a member's descriptor, run `mr export SAME_ARGUMENTS --next 0:{}:EPOCH/1`, EPOCH one of those epochs",
                c.d8
            );
            assert_eq!(found[0], long);
            assert!(err(&o).contains(&long), "{}", err(&o));
            assert!(file.lines().any(|l| l == short), "{file}");
        }
    }
}
