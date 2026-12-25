//! `mr_codec::api::input_weights` judged by Bitcoin Core: random members and
//! spending paths, each input really signed and accepted by a regtest node.
//!
//! One case is a random card, a member (epoch, slot) of it and one signing
//! set (the keys and locks of one way to satisfy the member's script). The
//! signing keys given to Core are that set's and no others, and the
//! transaction's `locktime` and `sequence` open that set's locks and no
//! later ones. The input's weight is read from the signed transaction in the
//! sense of Core's `inputs[].weight` (`GetTransactionInputWeight`): four
//! times its non-witness bytes and its serialised witness, whose item count
//! is one byte also when there is none.

use std::collections::BTreeMap;

use bitcoin::bip32::Xpriv;
use bitcoin::consensus::encode::{deserialize_hex, serialize};
use bitcoin::hashes::Hash as _;
use bitcoin::psbt::Psbt;
use bitcoin::secp256k1::Secp256k1;
use bitcoin::sighash::SighashCache;
use bitcoin::{Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut};
use mr_codec::Network;
use mr_codec::api::{self, InputWeight};
use mr_codec::corpus_m10a::SeedSpec;
use mr_codec::eval::EpochAxis;
use mr_codec::paths::{LockKind, Path, subset_paths};
use mr_codec::tree::{AbsKind, AfterVal, Ids, from_md1};
use serde_json::{Value, json};

use super::{Core, RtCard, strip_checksum, with_private_keys};
use crate::m11_common::Fx;

/// SplitMix64.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn pct(&mut self, p: usize) -> bool {
        self.below(100) < p
    }
    pub fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len())]
    }
}

/// Δ in blocks of every card with an `after()`.
pub const DELTA: u64 = 3000;
/// The highest lock a card uses: `after()` at epoch 2.
pub const TOP: u64 = 2000 + 2 * DELTA;
/// The deepest `older()`.
const OLDER: &[u32] = &[2, 16, 17, 100, 144, 300];
const AFTER: &[u32] = &[120, 127, 128, 200, 255, 256, 1000, 2000];

/// A random template; `k` counts the seats used.
struct Gen<'a> {
    r: &'a mut Rng,
    k: usize,
}

impl Gen<'_> {
    fn seat(&mut self) -> String {
        self.k += 1;
        format!("@{}", self.k - 1)
    }
    fn seats(&mut self, n: usize) -> String {
        (0..n).map(|_| self.seat()).collect::<Vec<_>>().join(",")
    }
    /// `name(k,@a,@b,…)`.
    fn multi(&mut self, name: &str, most: usize) -> String {
        let n = 2 + self.r.below(most - 1);
        let k = 1 + self.r.below(n);
        format!("{name}({k},{})", self.seats(n))
    }
    fn lock(&mut self) -> String {
        if self.r.pct(50) {
            format!("after({})", self.r.pick(AFTER))
        } else {
            format!("older({})", self.r.pick(OLDER))
        }
    }
    /// `thresh(k,pk(…),s:pk(…),…)`, its last sub now and then a lock.
    fn thresh(&mut self) -> String {
        let n = 2 + self.r.below(3);
        let k = 1 + self.r.below(n);
        let mut subs = vec![format!("pk({})", self.seat())];
        for i in 1..n {
            let s = if i == n - 1 && k > 1 && self.r.pct(40) {
                format!("sln:older({})", self.r.pick(OLDER))
            } else if self.r.pct(30) {
                format!("a:pkh({})", self.seat())
            } else {
                format!("s:pk({})", self.seat())
            };
            subs.push(s);
        }
        format!("thresh({k},{})", subs.join(","))
    }
    /// An expression a signer can leave unsatisfied (`B`, `d`, `u`).
    fn open(&mut self, multi: &str) -> String {
        match self.r.below(4) {
            0 => format!("pk({})", self.seat()),
            1 => format!("pkh({})", self.seat()),
            2 => self.multi(multi, 4),
            _ => self.thresh(),
        }
    }
    /// Keys behind a lock.
    fn locked(&mut self, multi: &str) -> String {
        let v = match self.r.below(4) {
            0 => format!("v:pk({})", self.seat()),
            1 => format!("v:pkh({})", self.seat()),
            2 => format!("v:{}", self.multi(multi, 3)),
            _ => {
                let a = self.seat();
                let b = self.seat();
                return format!("and_v(v:pk({a}),and_v(v:pkh({b}),{}))", self.lock());
            }
        };
        format!("and_v({v},{})", self.lock())
    }
    /// A script body.
    fn body(&mut self, multi: &str) -> String {
        match self.r.below(8) {
            0 => self.open(multi),
            1 => self.locked(multi),
            2 => {
                let a = self.open(multi);
                format!("or_d({a},{})", self.locked(multi))
            }
            3 => {
                let a = self.locked(multi);
                format!("or_i({a},{})", self.open(multi))
            }
            4 => {
                let a = self.seat();
                let l = self.lock();
                format!("andor(pk({a}),{l},{})", self.locked(multi))
            }
            5 => {
                let a = self.open(multi);
                let b = self.locked(multi);
                format!("or_d({a},or_i({b},{}))", self.locked(multi))
            }
            6 => {
                // A lock that may stand in for a signature.
                let a = self.seat();
                let l = self.lock();
                format!("and_v(or_c(pk({a}),v:{l}),{})", self.open(multi))
            }
            _ => {
                let a = self.seat();
                format!("and_v(v:pk({a}),{})", self.open(multi))
            }
        }
    }
    fn leaves(&mut self, n: usize) -> String {
        if n == 1 {
            return match self.r.below(4) {
                0 => format!("pk({})", self.seat()),
                1 => self.multi("sortedmulti_a", 5),
                _ => self.body("multi_a"),
            };
        }
        let a = 1 + self.r.below(n - 1);
        let l = self.leaves(a);
        format!("{{{l},{}}}", self.leaves(n - a))
    }
    fn template(&mut self) -> String {
        match self.r.below(20) {
            0 => format!("wpkh({})", self.seat()),
            1 => format!("pkh({})", self.seat()),
            2 => format!("sh(wpkh({}))", self.seat()),
            3 => format!("sh({})", self.multi("multi", 6)),
            4 => format!("sh({})", self.multi("sortedmulti", 6)),
            5 => format!("wsh({})", self.multi("sortedmulti", 12)),
            6 => format!("wsh({})", self.multi("multi", 12)),
            7 => format!("sh(wsh({}))", self.multi("sortedmulti", 6)),
            8 => format!("sh(wsh({}))", self.body("multi")),
            9 => format!("tr({})", self.seat()),
            10..=13 => format!("wsh({})", self.body("multi")),
            _ => {
                let i = if self.r.pct(35) {
                    "NUMS".to_owned()
                } else {
                    self.seat()
                };
                let n = 1 + self.r.below(4);
                format!("tr({i},{})", self.leaves(n))
            }
        }
    }
}

/// One case.
pub struct Case {
    pub template: String,
    pub epoch: u64,
    pub slot: usize,
    card: RtCard,
    weights: Vec<InputWeight>,
    ways: Vec<Path>,
    /// The way signed, by its place in `ways`.
    way: usize,
    /// The member's receive descriptor and the index paid to.
    desc: String,
    index: u32,
    pub address: String,
}

/// A random card and a member of it, or why the draw was no card (`mr`'s
/// refusal; the caller counts them).
pub fn draw(r: &mut Rng) -> Result<Case, String> {
    let mut g = Gen { r, k: 0 };
    let template = g.template();
    if g.k > 14 {
        return Err("more than 14 seats".into());
    }
    let has_after = template.contains("after(");
    let mut fx = Fx::new(&template).network(Network::Regtest);
    fx.axis = EpochAxis {
        delta_height: has_after.then_some(DELTA as u32),
        delta_time: None,
        anchor_height: None,
        anchor_time: None,
    };
    let t = template.clone();
    mr_codec::template::parse_template(&t, mr_codec::template::Keys::Synthetic, Network::Regtest)
        .map_err(|e| format!("template: {e}"))?;
    let (d, letters) = fx.descriptor();
    // Now and then a second slot, a row that opens or moves one unit's lock.
    let units = mr_codec::walk::unit_walk(&d)
        .map_err(|e| format!("units: {e}"))?
        .units
        .len();
    let mut encoded = None;
    if r.pct(40) {
        let mut row = vec!["keep"; units];
        row[r.below(units)] = r.pick(&["open", "add-wait:50", "set-wait:20", "off"]);
        fx.rows = vec![row.join(" ")];
        let h = fx.header(&d, &letters);
        encoded = mr_codec::chunked::encode_card_strings(&h, &d, Network::Regtest).ok();
    }
    let slots = 1 + usize::from(encoded.is_some());
    let strings = match encoded {
        Some(s) => s,
        None => {
            fx.rows = Vec::new();
            let h = fx.header(&d, &letters);
            mr_codec::chunked::encode_card_strings(&h, &d, Network::Regtest)
                .map_err(|e| format!("card: {e}"))?
        }
    };
    let epoch = if has_after { r.below(3) as u64 } else { 0 };
    let slot = r.below(slots);
    let weights = api::input_weights(strings.clone(), None, epoch, slot, Network::Regtest)
        .map_err(|f| format!("input_weights: {}", f.message))?;
    let card = mr_codec::chunked::decode_strings(&strings, Network::Regtest)
        .map_err(|e| format!("decode: {e}"))?;
    let m = card
        .evaluator()
        .member(epoch, slot)
        .map_err(|e| format!("member: {e}"))?;
    let e = from_md1(m.tree().map_err(|e| e.to_string())?, &mut Ids(0))
        .map_err(|e| format!("tree: {e}"))?;
    let value = |k: AbsKind, v: AfterVal| match v {
        AfterVal::Template { h, .. } => i64::from(h),
        _ => k.minimum(),
    };
    let ways = subset_paths(&e, u32::MAX, &Default::default(), &value)
        .map_err(|e| format!("paths: {e}"))?;
    let way = r.below(ways.len());
    Ok(Case {
        template,
        epoch,
        slot,
        card: RtCard {
            strings,
            seeds: fx.owners.clone(),
            min_lead: super::MIN_LEAD.into(),
        },
        weights,
        ways,
        way,
        desc: String::new(),
        index: r.below(20) as u32,
        address: String::new(),
    })
}

/// The lock values a transaction must have for a way: (`nLockTime`, blocks
/// of `nSequence`).
fn locks(p: &Path) -> (u32, Option<u32>) {
    let mut at = 0;
    let mut wait = None;
    for l in &p.locks {
        let v = u32::try_from(l.value).expect("lock value");
        match l.kind {
            LockKind::Height => at = at.max(v),
            LockKind::Blocks => wait = Some(wait.unwrap_or(0).max(v)),
            LockKind::Time | LockKind::Seconds => panic!("no time lock is drawn"),
        }
    }
    (at, wait)
}

/// The weight `input_weights` gives for `way`.
fn weight_of(c: &Case, way: &Path) -> u64 {
    let ids = |p: &Path| p.locks.iter().map(|l| l.node).collect::<Vec<_>>();
    let sorted = |mut v: Vec<u32>| {
        v.sort_unstable();
        v
    };
    let mut hit = c.weights.iter().filter(|w| {
        w.path.key_path == way.key_path
            && sorted(ids(&w.path)) == sorted(ids(way))
            && way.leaves.is_subset(&w.path.leaves)
    });
    let w = hit
        .next()
        .unwrap_or_else(|| panic!("{}: no weight for {way:?}", c.template));
    w.weight_wu
}

/// What the case showed.
pub struct Judged {
    pub kind: &'static str,
    /// The figure for the way signed, and for the heaviest way these keys
    /// and locks open.
    pub given: u64,
    pub most: u64,
    /// The input's weight in the signed transaction.
    pub real: u64,
    /// The signatures in it, by scheme.
    pub ecdsa: usize,
    pub schnorr: usize,
    /// Whether the way signed is the only one these keys and locks open.
    pub only: bool,
    pub thresh: bool,
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn unbase64(s: &str) -> Vec<u8> {
    let v = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64"),
    };
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.trim_end_matches('=').bytes() {
        acc = (acc << 6) | u32::from(v(c));
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

impl Case {
    /// The member's descriptor from `mr member --for-spend`, and Core's
    /// address of it.
    pub fn address_from(&mut self, core: &Core) -> Result<(), String> {
        let (e, s) = (self.epoch.to_string(), self.slot.to_string());
        let o = self.card.run(
            core,
            "member",
            &[
                "--epoch",
                &e,
                "--slot",
                &s,
                "--for-spend",
                "--as",
                "descriptor",
            ],
        );
        if o.status.code() != Some(0) {
            return Err(format!(
                "member: {}",
                crate::m11_common::err(&o).lines().last().unwrap_or("?")
            ));
        }
        let j: Value = serde_json::from_str(&crate::m11_common::out(&o)).expect("json");
        self.desc = j[0]["desc"].as_str().expect("desc").to_owned();
        self.address = core.derive(&self.desc, self.index, self.index).remove(0);
        Ok(())
    }

    /// Signs a spend of `prev`'s output `vout` by the way drawn and reads the
    /// input's weight from the finished transaction.
    pub fn judge(&self, core: &Core, r: &mut Rng, prev: &Transaction, vout: u32) -> Judged {
        let way = &self.ways[self.way];
        let (at, wait) = locks(way);
        let sequence = match wait {
            Some(w) => Sequence(w),
            None => Sequence::ENABLE_LOCKTIME_NO_RBF,
        };
        let spent = prev.output[vout as usize].clone();
        let tx = Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::from_consensus(at),
            input: vec![TxIn {
                previous_output: OutPoint::new(prev.compute_txid(), vout),
                script_sig: ScriptBuf::new(),
                sequence,
                witness: Default::default(),
            }],
            output: vec![TxOut {
                value: spent.value - Amount::from_sat(20_000),
                script_pubkey: ScriptBuf::new_p2wsh(&bitcoin::WScriptHash::from_byte_array(
                    [7; 32],
                )),
            }],
        };
        let legacy = self.template.starts_with("pkh(")
            || self.template.starts_with("sh(multi(")
            || self.template.starts_with("sh(sortedmulti(");
        let mut psbt = Psbt::from_unsigned_tx(tx).expect("psbt");
        psbt.inputs[0].non_witness_utxo = Some(prev.clone());
        if !legacy {
            psbt.inputs[0].witness_utxo = Some(spent.clone());
        }
        // The keys of this way alone.
        let mine: Vec<SeedSpec> = way
            .keys
            .iter()
            .map(|i| self.card.seeds[usize::from(*i)].clone())
            .collect();
        let (private, n) = with_private_keys(strip_checksum(&self.desc), &mine);
        assert!(
            n >= mine.len(),
            "{}: {n} keys of {}",
            self.template,
            mine.len()
        );
        let sum = core
            .try_rpc_stdin(&["getdescriptorinfo"], &[&private])
            .unwrap_or_else(|e| panic!("getdescriptorinfo: {e}"));
        let d = json!([{
            "desc": format!("{private}#{}", sum["checksum"].as_str().unwrap()),
            "range": [self.index, self.index],
        }])
        .to_string();
        let taproot = self.template.starts_with("tr(");
        // Half of the ECDSA inputs are signed by rust-bitcoin in place of
        // Core, which makes its signatures one byte shorter ("low R").
        let own = !taproot && r.pct(50);
        let kind = if taproot && r.pct(50) {
            "ALL"
        } else {
            "DEFAULT"
        };
        let finalize = if own { "false" } else { "true" };
        let got = core
            .try_rpc_stdin(
                &["descriptorprocesspsbt"],
                &[&base64(&psbt.serialize()), &d, kind, "true", finalize],
            )
            .unwrap_or_else(|e| panic!("{}: descriptorprocesspsbt: {e}", self.template));
        let hex = if own {
            let mut p = Psbt::deserialize(&unbase64(got["psbt"].as_str().unwrap())).expect("psbt");
            self.sign_again(&mut p, &mine);
            let f = core
                .try_rpc_stdin(&["finalizepsbt"], &[&base64(&p.serialize())])
                .unwrap_or_else(|e| panic!("finalizepsbt: {e}"));
            f["hex"].as_str().map(str::to_owned)
        } else {
            got["hex"].as_str().map(str::to_owned)
        };
        let hex = hex.unwrap_or_else(|| {
            panic!(
                "{} epoch {} slot {}: not complete with {} at {at} after {wait:?}",
                self.template,
                self.epoch,
                self.slot,
                way.keys_text()
            )
        });
        core.accept(&hex).unwrap_or_else(|e| {
            panic!(
                "{} epoch {} slot {}: Core refuses the spend: {e}",
                self.template, self.epoch, self.slot
            )
        });
        let tx: Transaction = deserialize_hex(&hex).expect("tx");
        let i = &tx.input[0];
        // By Core's own total: the rest of this transaction is 4 + 4 bytes
        // of version and locktime, two counts and one output, and with a
        // witness 2 bytes of marker and flag.
        let total = core.decode(&hex)["weight"].as_u64().expect("weight");
        let rest = 4 * (4 + 4 + 1 + 1 + serialize(&tx.output[0]).len() as u64);
        let real = if i.witness.is_empty() {
            total - rest + 1
        } else {
            total - rest - 2
        };
        let mut items: Vec<Vec<u8>> = i.witness.iter().map(<[u8]>::to_vec).collect();
        for x in i.script_sig.instructions().flatten() {
            if let bitcoin::script::Instruction::PushBytes(b) = x {
                items.push(b.as_bytes().to_vec());
            }
        }
        let ecdsa = items
            .iter()
            .filter(|w| (68..=73).contains(&w.len()) && w[0] == 0x30 && !taproot)
            .count();
        let schnorr = items
            .iter()
            .filter(|w| taproot && (w.len() == 64 || w.len() == 65))
            .count();
        // Every way these keys and this transaction open.
        let open: Vec<&Path> = self
            .ways
            .iter()
            .filter(|p| {
                let (a, w) = locks(p);
                p.keys.is_subset(&way.keys)
                    && p.key_path == way.key_path
                    && a <= at
                    && w.is_none_or(|w| wait.is_some_and(|x| w <= x))
            })
            .collect();
        Judged {
            kind: match self.template.split(['(', '@']).next().unwrap() {
                "sh" if self.template.starts_with("sh(wsh(") => "sh(wsh)",
                "sh" if self.template.starts_with("sh(wpkh(") => "sh(wpkh)",
                "sh" => "sh(multi)",
                "pkh" => "pkh",
                "wpkh" => "wpkh",
                "wsh" => "wsh",
                _ if way.key_path => "tr key path",
                _ => "tr leaf",
            },
            given: weight_of(self, way),
            most: open.iter().map(|p| weight_of(self, p)).max().unwrap(),
            real,
            ecdsa,
            schnorr,
            only: open.len() == 1,
            thresh: self.template.contains("thresh("),
        }
    }

    /// Replaces each ECDSA signature by rust-bitcoin's own, whose R is not
    /// ground, so that about half of them have the full 72 bytes.
    fn sign_again(&self, p: &mut Psbt, seeds: &[SeedSpec]) {
        let secp = Secp256k1::new();
        let mut keys = BTreeMap::new();
        for s in seeds {
            let s = s.seed().expect("seed");
            keys.insert(
                s.master_fingerprint(),
                Xpriv::new_master(Network::Regtest.to_bitcoin(), s.seed_bytes()).expect("master"),
            );
        }
        let tx = p.unsigned_tx.clone();
        let mut cache = SighashCache::new(&tx);
        let (msg, ty) = p.sighash_ecdsa(0, &mut cache).expect("sighash");
        let input = &mut p.inputs[0];
        for (pk, sig) in &mut input.partial_sigs {
            let (fp, path) = &input.bip32_derivation[&pk.inner];
            let k = keys[fp].derive_priv(&secp, path).expect("derive");
            sig.signature = secp.sign_ecdsa(&msg, &k.private_key);
            sig.sighash_type = ty;
        }
    }
}
