//! Fold J, slice J1: the codec rows' cards (TRACE section "Fold J, slice
//! J1"; plan `design/PLAN_build_fold-j1.md`).
//!
//! The six fixture cards N, A, A2, S, SA and R come from
//! `tests/vectors/fold_j1_identity.json` (written by
//! `scripts/fold-j1-identity.py` from the spec's text): [`header`] builds
//! each card's [`Header`] from the JSON's fields, its link fields filled
//! from the JSON's own values of the card it names, and [`card`] writes it
//! with the build and decodes it. [`Spec`] is a writer of the card's
//! grammar written here from the spec text (§3 *Shapes*, the grammar with
//! the successor and addendum links), never from `header.rs`: a refusal
//! row builds with it a header the build would not write.

#![allow(dead_code)]

use md_codec::Descriptor;
use mr_codec::card::{self, BitRun, Card};
use mr_codec::chunked;
use mr_codec::eval::EpochAxis;
use mr_codec::header::{CardLink, Header, SeatMap, SeatRound, ShapeHeader, SlotTable};
use mr_codec::layout::PURPOSE_NUMBER;
use mr_codec::{Error, Network};

/// Every fixture card is a testnet card.
pub const T: Network = Network::Testnet;

/// The JSON document.
pub fn json() -> &'static serde_json::Value {
    static J: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    J.get_or_init(|| {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/vectors/fold_j1_identity.json"
        );
        serde_json::from_str(&std::fs::read_to_string(path).expect("fold_j1_identity.json"))
            .expect("json")
    })
}

/// The JSON entry of card `name` ("N", "A", "A2", "S", "SA", "R").
pub fn entry(name: &str) -> &'static serde_json::Value {
    json()["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no card {name}"))
}

/// 16 or 8 hex digits as bytes.
pub fn hex_bytes(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

/// 16 hex digits as 8 bytes.
pub fn id8(h: &str) -> [u8; 8] {
    hex_bytes(h).try_into().expect("8 bytes")
}

/// The JSON's out value `field` of card `name` (`set_id`, `digest`).
pub fn out(name: &str, field: &str) -> String {
    entry(name)["out"][field].as_str().expect("out").to_owned()
}

/// Card `name`'s carried payloads P_k.
pub fn payloads(name: &str) -> Vec<BitRun> {
    entry(name)["shapes"]
        .as_array()
        .expect("shapes")
        .iter()
        .map(|p| {
            BitRun::new(
                &hex_bytes(p["p_hex"].as_str().unwrap()),
                p["p_bits"].as_u64().unwrap() as usize,
            )
            .expect("P")
        })
        .collect()
}

/// Card `name`'s link, its ids the JSON's values of the card it names.
pub fn link(name: &str) -> Option<CardLink> {
    let l = &entry(name)["header"]["link"];
    if l.is_null() {
        return None;
    }
    if let Some(p) = l["successor"].as_str() {
        return Some(CardLink::Successor {
            pred_digest: id8(&out(p, "digest")),
            pred_set_id: id8(&out(p, "set_id")),
        });
    }
    let p = l["addendum"].as_str().expect("a link");
    Some(CardLink::Addendum {
        parent_set_id: id8(&out(p, "set_id")),
        sigma_base: l["sigma_base"].as_u64().unwrap() as u8,
        n_new: l["n_new"].as_u64().unwrap() as u8,
    })
}

fn mapping(s: &serde_json::Value) -> Option<Vec<u8>> {
    s["mapping"]
        .as_array()
        .map(|a| a.iter().map(|x| x.as_u64().unwrap() as u8).collect())
}

/// Each shape's card seats: its mapping, or 0 … n₀ − 1 for shape 0 of a
/// card that is not an addendum (P_0's md1 n: bits 5 … 9 hold n − 1).
pub fn shape_seats(name: &str) -> Vec<Vec<u8>> {
    let shapes = entry(name)["header"]["shapes"].as_array().unwrap();
    payloads(name)
        .iter()
        .zip(shapes)
        .map(|(p, s)| {
            mapping(s).unwrap_or_else(|| {
                let n = (7..12).fold(0u8, |a, i| (a << 1) | u8::from(p.bit(i) == Some(true))) + 1;
                (0..n).collect()
            })
        })
        .collect()
}

/// Card `name`'s rounds.
pub fn rounds(name: &str) -> Option<Vec<SeatRound>> {
    entry(name)["header"]["rounds"].as_array().map(|a| {
        a.iter()
            .map(|r| SeatRound {
                seat: r[0].as_u64().unwrap() as u8,
                round: r[1].as_u64().unwrap() as u32,
            })
            .collect()
    })
}

/// Card `name`'s payloads in P⁺'s form (each shape's own `@j` at its card
/// seat's convention path, at the card's rounds).
pub fn descriptors(name: &str) -> Vec<Descriptor> {
    let r = rounds(name);
    payloads(name)
        .iter()
        .zip(shape_seats(name))
        .map(|(p, seats)| {
            let pp =
                card::rebuild_pplus_seats(p, PURPOSE_NUMBER, &seats, r.as_deref(), T).expect("P+");
            md_codec::decode_payload(pp.bytes(), pp.bit_len()).expect("decodes")
        })
        .collect()
}

fn table(s: &serde_json::Value) -> (u8, u8, SlotTable) {
    (
        s["units"].as_u64().unwrap() as u8,
        s["slots"].as_u64().unwrap() as u8,
        SlotTable::Preset(s["preset"].as_u64().unwrap() as u8),
    )
}

/// Card `name`'s header, built from the JSON's fields (none of the six
/// cards has a delta, an anchor, a horizon, an own-wallet field or a
/// bundle list).
pub fn header(name: &str) -> Header {
    let hj = &entry(name)["header"];
    let shapes = hj["shapes"].as_array().unwrap();
    let (units, slots, table0) = table(&shapes[0]);
    let more: Vec<ShapeHeader> = shapes[1..]
        .iter()
        .map(|s| {
            let (units, slots, table) = table(s);
            let m = mapping(s).expect("k >= 1 maps");
            ShapeHeader {
                axis: EpochAxis::none(),
                units,
                slots,
                table,
                own_wallet: None,
                n: m.len() as u8,
                mapping: m,
            }
        })
        .collect();
    let slot_sum: u32 = shapes
        .iter()
        .map(|s| s["slots"].as_u64().unwrap() as u32)
        .sum();
    let link = link(name);
    let addendum = matches!(link, Some(CardLink::Addendum { .. }));
    Header {
        axis: EpochAxis::none(),
        horizon: None,
        units,
        slots,
        table: table0,
        own_wallet: None,
        seat_map: match hj["seat_map"].as_array() {
            Some(l) => SeatMap::Written(l.iter().map(|x| x.as_u64().unwrap() as u8).collect()),
            None => SeatMap::Identity,
        },
        bundle: None,
        path_convention: hj["convention"].as_bool().unwrap(),
        rounds: rounds(name),
        more_shapes: more,
        room: (hj["s_total"].as_u64().unwrap() as u32 - slot_sum) as u16,
        link,
        shape0_mapping: if addendum { mapping(&shapes[0]) } else { None },
    }
}

/// Card `name`'s strings, written by the build.
pub fn strings(name: &str) -> Vec<String> {
    chunked::encode_card_shapes(&header(name), &descriptors(name), T)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Card `name`, written by the build and decoded.
pub fn card(name: &str) -> Card {
    chunked::decode_strings(&strings(name), T).unwrap_or_else(|e| panic!("{name}: {e}"))
}

// ---- the spec's grammar, written from the spec text ------------------------

/// Bits, most significant first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct W(pub Vec<bool>);

impl W {
    pub fn put(&mut self, v: u64, n: usize) {
        for k in (0..n).rev() {
            self.0.push((v >> k) & 1 == 1);
        }
    }

    /// md1's LP4-ext varint.
    pub fn varint(&mut self, v: u32) {
        let len = 32 - v.leading_zeros() as usize;
        if len <= 14 {
            self.put(len as u64, 4);
            if len > 0 {
                self.put(u64::from(v), len);
            }
        } else {
            let high = len - 14;
            self.put(15, 4);
            self.put(high as u64, 4);
            self.put(u64::from(v & 0x3FFF), 14);
            self.put(u64::from(v >> 14), high);
        }
    }

    pub fn pad_to(&mut self, unit: usize) {
        while self.0.len() % unit != 0 {
            self.0.push(false);
        }
    }
}

/// A lockless shape block (preset `none`, S = 1): fields (a) … (h), then
/// (j) and (k) when `seats` is `Some` (n written as `n_over` when given),
/// then (l) when `total_bits` is `Some`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub units: u8,
    pub slots: u8,
    pub seats: Option<Vec<u8>>,
    pub n_over: Option<u8>,
    pub total_bits: Option<u32>,
}

impl Block {
    fn write(&self, w: &mut W) {
        // (a): delta_blocks, delta_seconds, anchor_height, anchor_time,
        // preset, own-wallet.
        for b in [false, false, false, false, true, false] {
            w.put(u64::from(b), 1);
        }
        w.put(u64::from(self.units), 5); // (f) U as its value
        w.put(u64::from(self.slots - 1), 5); // (g)
        w.put(0, 2); // (h) preset `none`
        if let Some(seats) = &self.seats {
            let n = self.n_over.unwrap_or(seats.len() as u8);
            w.put(u64::from(n - 1), 5); // (j)
            for &s in seats {
                w.put(u64::from(s), 5); // (k)
            }
        }
        if let Some(t) = self.total_bits {
            w.varint(t); // (l)
        }
    }
}

/// A link as the spec's grammar writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawLink {
    /// pred_digest, pred_set_id.
    Successor([u8; 8], [u8; 8]),
    /// parent_set_id, σ_base, n_new.
    Addendum([u8; 8], u8, u8),
}

/// A card header in the spec's grammar (§3 *Shapes*, "The card's grammar").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub horizon: Option<u8>,
    pub floor: bool,
    /// The successor and addendum flags, each forced when `Some`;
    /// otherwise each follows `link`.
    pub successor_flag: Option<bool>,
    pub addendum_flag: Option<bool>,
    pub link: Option<RawLink>,
    pub shape_table: Option<(u8, u16)>,
    pub blocks: Vec<Block>,
    /// The written seat map; `None` sets seat = letter.
    pub seat_map: Option<Vec<u8>>,
    /// The bundle list's bits (count included).
    pub bundle: Option<Vec<bool>>,
    pub convention: bool,
    pub rounds: Option<Vec<(u8, u32)>>,
}

impl Spec {
    pub fn card_flags(&self) -> [bool; 8] {
        [
            self.horizon.is_some(),
            self.successor_flag
                .unwrap_or(matches!(self.link, Some(RawLink::Successor(..)))),
            self.addendum_flag
                .unwrap_or(matches!(self.link, Some(RawLink::Addendum(..)))),
            self.shape_table.is_some(),
            self.bundle.is_some(),
            self.convention,
            self.rounds.is_some(),
            self.seat_map.is_none(),
        ]
    }

    pub fn bits(&self) -> W {
        let mut w = W::default();
        w.put(1, 5);
        w.put(0, 1);
        for b in self.card_flags() {
            w.put(u64::from(b), 1);
        }
        if let Some(y) = self.horizon {
            w.put(u64::from(y), 5);
            w.put(u64::from(self.floor), 1);
        }
        match self.link {
            Some(RawLink::Successor(d, s)) => {
                w.put(u64::from_be_bytes(d), 64);
                w.put(u64::from_be_bytes(s), 64);
            }
            Some(RawLink::Addendum(p, sigma, n_new)) => {
                w.put(u64::from_be_bytes(p), 64);
                w.put(u64::from(sigma), 8);
                w.put(u64::from(n_new), 5);
            }
            None => {}
        }
        if let Some((k, total)) = self.shape_table {
            w.put(u64::from(k - 1), 3);
            w.put(u64::from(total - 1), 8);
        }
        for b in &self.blocks {
            b.write(&mut w);
        }
        if let Some(m) = &self.seat_map {
            w.put((m.len() - 1) as u64, 5);
            for &l in m {
                w.put(u64::from(l), 4);
            }
        }
        if let Some(b) = &self.bundle {
            w.0.extend(b);
        }
        if self.convention {
            w.varint(PURPOSE_NUMBER);
        }
        if let Some(r) = &self.rounds {
            w.put((r.len() - 1) as u64, 5);
            for &(seat, round) in r {
                w.put(u64::from(seat), 5);
                w.varint(round);
            }
        }
        w
    }

    /// The card's strings: header ‖ pad to 5 bits ‖ P_0 ‖ … ‖ P_{K−1} ‖
    /// final pad (one string when it fits 80 symbols, else framed chunks).
    pub fn strings(&self, ps: &[BitRun]) -> Vec<String> {
        let mut w = self.bits();
        w.pad_to(5);
        for p in ps {
            w.0.extend(p.to_bits());
        }
        let mut single = w.clone();
        single.pad_to(5);
        let symbols: Vec<u8> = single
            .0
            .chunks(5)
            .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
            .collect();
        if symbols.len() <= 80 {
            return vec![mr_codec::codex32::wrap(&symbols).expect("wraps")];
        }
        w.pad_to(8);
        let bytes: Vec<u8> =
            w.0.chunks(8)
                .map(|c| c.iter().fold(0u8, |a, &b| (a << 1) | u8::from(b)))
                .collect();
        chunked::frame(&bytes, None).expect("frames")
    }

    /// Decodes this header over `ps`.
    pub fn decode(&self, ps: &[BitRun]) -> Result<Card, Error> {
        chunked::decode_strings(&self.strings(ps), T)
    }
}

/// Card `name`'s header as the spec's grammar writes it (the build should
/// write exactly this).
pub fn spec(name: &str) -> Spec {
    let hj = &entry(name)["header"];
    let ps = payloads(name);
    let shapes = hj["shapes"].as_array().unwrap();
    let addendum = matches!(link(name), Some(CardLink::Addendum { .. }));
    let blocks = shapes
        .iter()
        .enumerate()
        .map(|(k, s)| Block {
            units: s["units"].as_u64().unwrap() as u8,
            slots: s["slots"].as_u64().unwrap() as u8,
            seats: if k >= 1 || addendum { mapping(s) } else { None },
            n_over: None,
            total_bits: (k + 1 < shapes.len()).then(|| ps[k].bit_len() as u32),
        })
        .collect();
    Spec {
        horizon: None,
        floor: false,
        successor_flag: None,
        addendum_flag: None,
        link: link(name).map(|l| match l {
            CardLink::Successor {
                pred_digest,
                pred_set_id,
            } => RawLink::Successor(pred_digest, pred_set_id),
            CardLink::Addendum {
                parent_set_id,
                sigma_base,
                n_new,
            } => RawLink::Addendum(parent_set_id, sigma_base, n_new),
        }),
        shape_table: Some((shapes.len() as u8, hj["s_total"].as_u64().unwrap() as u16)),
        blocks,
        seat_map: hj["seat_map"]
            .as_array()
            .map(|l| l.iter().map(|x| x.as_u64().unwrap() as u8).collect()),
        bundle: None,
        convention: true,
        rounds: hj["rounds"].as_array().map(|a| {
            a.iter()
                .map(|r| (r[0].as_u64().unwrap() as u8, r[1].as_u64().unwrap() as u32))
                .collect()
        }),
    }
}

/// Asserts `r` is refused with exactly `want` and its text.
#[track_caller]
pub fn refused(r: Result<Card, Error>, want: Error, text: &str) {
    match r {
        Ok(_) => panic!("decoded; want {want:?}"),
        Err(e) => {
            assert_eq!(e, want, "{e}");
            assert_eq!(e.to_string(), text);
        }
    }
}

/// 4 bytes as 8 lower-case hex digits.
pub fn hex4(b: [u8; 4]) -> String {
    format!("{:08x}", u32::from_be_bytes(b))
}

pub mod hand;
pub use hand::wide_check_cases;

/// A raw addendum of `parent` in the spec's grammar (for the refusal rows):
/// σ_base `sigma`, `n_new` seats, the seat map `letters` (`None`: seat =
/// letter), each shape `(template in its own @j, its card seats)` keyless,
/// preset `none`, S_total the parent's; a parent seat's fingerprint the
/// parent's, a new seat's `[0xA0 + s, 0, 0, 1]`. Returns the header and
/// the payloads P_k.
pub fn raw_addendum(
    parent: &Card,
    sigma: u8,
    n_new: u8,
    letters: Option<Vec<u8>>,
    shapes: &[(&str, &[u8])],
) -> (Spec, Vec<BitRun>) {
    let pf: Vec<Option<[u8; 4]>> = parent
        .card_seats()
        .fingerprints
        .iter()
        .map(|f| f.map(|f| f.to_bytes()))
        .collect();
    let mut blocks = Vec::new();
    let mut ps = Vec::new();
    for (k, (t, seats)) in shapes.iter().enumerate() {
        let mut d = mr_codec::corpus_m6::keyless(t);
        d.tlv.fingerprints = Some(
            seats
                .iter()
                .enumerate()
                .map(|(j, &s)| {
                    let f = pf.get(usize::from(s)).copied().flatten();
                    (j as u8, f.unwrap_or([0xA0 + s, 0, 0, 1]))
                })
                .collect(),
        );
        let d = card::with_convention_seat_paths(&d, seats, None, T).expect("seat paths");
        let p = card::carried_bits(&d, true).expect("carried");
        blocks.push(Block {
            units: mr_codec::walk::unit_walk(&d).expect("walk").units.len() as u8,
            slots: 1,
            seats: Some(seats.to_vec()),
            n_over: None,
            total_bits: (k + 1 < shapes.len()).then(|| p.bit_len() as u32),
        });
        ps.push(p);
    }
    let spec = Spec {
        horizon: None,
        floor: false,
        successor_flag: None,
        addendum_flag: None,
        link: Some(RawLink::Addendum(*parent.set_id().as_bytes(), sigma, n_new)),
        shape_table: Some((shapes.len() as u8, parent.header.s_total())),
        blocks,
        seat_map: letters,
        bundle: None,
        convention: true,
        rounds: None,
    };
    (spec, ps)
}

/// A one-entry bundle list's bits: a kind-2 entry of seed `parent`'s
/// BIP-85 child 24/0 with child letter `child`, BIP 84, account 0.
pub fn child_bundle(parent: u8, child: u8) -> Vec<bool> {
    let mut w = W::default();
    w.put(0, 4); // one entry
    w.put(2, 2); // kind 2
    w.put(0, 1); // held = 0
    w.put(u64::from(parent), 4);
    w.put(1, 1); // the child flag
    w.put(1, 1); // 24 words
    w.put(0, 4); // index 0
    w.put(u64::from(child), 4);
    w.put(2, 2); // BIP 84
    w.varint(0);
    w.0
}
