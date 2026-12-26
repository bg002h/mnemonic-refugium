//! Spending cost and the minimum deposit (spec §7 `create` "Spending cost",
//! §6 "Minimum deposit"; plan M9).
//!
//! A path's input weight is 41 non-witness bytes × 4 (outpoint, the
//! scriptSig's length byte and the sequence) plus its satisfaction witness,
//! from rust-miniscript's planner with that path's keys, hashes and locks as
//! its assets. At the rev md-codec pins (ff4732e) the planner's witness for
//! a `wsh()` omits the witness script, so `mr` adds the script and its length
//! prefix. A `thresh` is costed per satisfying subset and a path reports its
//! largest subset (errata E28). For a member with no `thresh`, `mr` checks
//! that its largest path equals `max_weight_to_satisfy()` within that
//! function's 1-WU stack-count convention, each Schnorr signature counted
//! with a sighash byte as that function counts it (the figure printed keeps
//! the default sighash's 64 bytes; errata E52 R2-4); a mismatch is refused
//! ([`Error::CostSelfCheck`]), never printed as a figure. Where a path's
//! cheapest witness leaves one of its signatures or preimages out (a lock it
//! waits for anyway opens the other side of an `or_c` or an `andor`), that
//! function counts a heavier way no signer takes, so there the largest path
//! may only not exceed it. With a `thresh`
//! that function is not exact at the pinned rev (it overestimates by about a
//! signature per multisig sub or nesting level, and may fall short by less
//! than one), so a one-sided backstop holds there instead: the largest path
//! may not exceed it by more than one signature, 73 WU ([`thresh_backstop`],
//! errata E28). A subset the planner cannot satisfy without malleability is
//! refused ([`Error::CostUnsignable`]): a standard signer could not sign it
//! either. A tap path's signatures are offered to the planner in its own
//! leaf only.
//!
//! Keys do not change a weight, so a member is costed with synthetic keys;
//! an unspendable internal key (NUMS or Liana-style) is costed as the NUMS
//! point (it never signs). The figures are owner information, not frozen.

use std::collections::BTreeSet;
use std::str::FromStr;

use bitcoin::secp256k1::{Secp256k1, SecretKey};
use md_codec::tag::Tag;
use md_codec::tree::{InternalKey, Node};
use miniscript::bitcoin::taproot::TapLeafHash;
use miniscript::bitcoin::{absolute, relative};
use miniscript::descriptor::DescriptorType;
use miniscript::miniscript::satisfy::Placeholder;
use miniscript::plan::AssetProvider;
use miniscript::{Descriptor, MiniscriptKey};

use crate::Error;
use crate::paths::{LockKind, Path, Quorum, path_quorums, subset_paths, tree_paths};
use crate::tip::fmt_int;
use crate::tree::{AbsKind, AfterVal, AsWritten, EBody, ENode, Ids, NUMS_X_ONLY_HEX, Renderer};

/// The weight in WU of the 41 non-witness bytes of an input.
pub const INPUT_BASE_WU: u64 = 41 * 4;

/// The feerates the cost lines quote, sat/vB.
pub const FEERATES: [u64; 3] = [5, 20, 100];

/// The sweep sizes the cost lines quote (UTXOs into one output).
pub const SWEEP_COUNTS: [u64; 3] = [1, 5, 20];

/// One path's input weight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathCost {
    /// The path.
    pub path: Path,
    /// How many of its keys sign; with [`PathCost::path`] it names the path
    /// in the lines.
    pub quorum: Quorum,
    /// The input's weight in WU.
    pub weight_wu: u64,
}

/// The work-limit test of [`tree_costs`] on a working tree, without
/// costing it ([`Error::TooManyPaths`] when its paths or signing sets pass
/// the limit; errata E52 N-3): `slot0_path_limit` reads it from the
/// template's own walk when member (0, 0) cannot be built.
pub fn path_limit(e: &ENode) -> Result<(), Error> {
    let value = |k: AbsKind, v: AfterVal| match v {
        AfterVal::Template { h, .. } => i64::from(h),
        _ => k.minimum(),
    };
    tree_paths(e, u32::MAX, &BTreeSet::new(), &value)?;
    subset_paths(e, u32::MAX, &BTreeSet::new(), &value)?;
    Ok(())
}

/// Every path's input weight of a member's md1 tree, in path order (a
/// `thresh` path weighing its largest satisfying subset), after the
/// self-check against `max_weight_to_satisfy()` (for a member with a
/// `thresh`, the one-sided [`thresh_backstop`]).
pub fn tree_costs(tree: &Node) -> Result<Vec<PathCost>, Error> {
    Ok(tree_weights(tree)?.into_iter().map(|(c, _)| c).collect())
}

/// Every path's largest input weight of a member's md1 tree, in path order:
/// [`tree_costs`]' figure with a sighash byte on every Schnorr signature
/// (65 bytes, BIP 341), which a signer that names its sighash type writes, and
/// with the 1 WU that an input without a witness weighs beside one with a
/// witness (errata E138). An ECDSA signature is 72 bytes in both, the largest
/// with a low S.
pub fn tree_max_weights(tree: &Node) -> Result<Vec<PathCost>, Error> {
    Ok(tree_weights(tree)?
        .into_iter()
        .map(|(c, max)| PathCost {
            weight_wu: max,
            ..c
        })
        .collect())
}

/// [`tree_costs`]' figures, each with [`tree_max_weights`]' beside it.
fn tree_weights(tree: &Node) -> Result<Vec<(PathCost, u64)>, Error> {
    let mut ids = Ids(0);
    let mut e = crate::tree::from_md1(tree, &mut ids)?;
    let value = |k: AbsKind, v: AfterVal| match v {
        AfterVal::Template { h, .. } => i64::from(h),
        _ => k.minimum(),
    };
    let paths = tree_paths(&e, u32::MAX, &BTreeSet::new(), &value)?;
    let subsets = subset_paths(&e, u32::MAX, &BTreeSet::new(), &value)?;
    let quorums = path_quorums(&e, &paths, Some(&subsets));
    let has_thresh = contains_thresh(&e);
    // An unspendable internal key never signs: cost it as the NUMS point,
    // which the renderer writes through its Liana hook as a full key.
    if let EBody::Tr { internal_key, .. } = &mut e.body {
        if *internal_key == InternalKey::NumsPoint {
            *internal_key = InternalKey::LianaUnspendable;
        }
    }
    let secp = Secp256k1::signing_only();
    let pk = |i: u8| -> bitcoin::PublicKey {
        let mut b = [0u8; 32];
        b[31] = i.wrapping_add(1);
        b[30] = u8::from(i == u8::MAX);
        let sk = SecretKey::from_slice(&b).expect("a small nonzero scalar is a valid key");
        bitcoin::PublicKey::new(sk.public_key(&secp))
    };
    let key = |i: u8| pk(i).to_string();
    let liana = || format!("02{NUMS_X_ONLY_HEX}");
    let text = Renderer {
        key: &key,
        liana: &liana,
        values: &AsWritten,
    }
    .render(&e)?;
    let desc = Descriptor::<bitcoin::PublicKey>::from_str(&text)
        .map_err(|err| Error::CostPlan(format!("{text}: {err}")))?;
    let script_wu = witness_script_wu(&desc);
    // A tap path's signatures are offered in its own leaf only, so a key it
    // shares with another leaf cannot lead the planner there (errata E28).
    let leaf_ids = tap_leaf_ids(&e);
    let leaf_hashes: Vec<TapLeafHash> = match &desc {
        Descriptor::Tr(tr) => tr.leaves().map(|l| l.compute_tap_leaf_hash()).collect(),
        _ => Vec::new(),
    };
    if leaf_ids.len() != leaf_hashes.len() {
        return Err(Error::CostPlan(format!(
            "internal: {} tap leaves in the tree, {} in the descriptor",
            leaf_ids.len(),
            leaf_hashes.len()
        )));
    }
    // Each subset's weight, and how much lighter it is than
    // `max_weight_to_satisfy()` counts it ([`sighash_bytes`]).
    // The third value: whether the witness holds every signature and preimage
    // of the subset.
    let weigh = |p: &Path| -> Result<(u64, u64, bool), Error> {
        let mut assets = PathAssets::new(p, &e, &pk);
        if !p.key_path {
            assets.leaf = leaf_ids
                .iter()
                .position(|ids| p.leaves.iter().any(|x| ids.contains(x)))
                .map(|i| leaf_hashes[i]);
        }
        let plan = desc
            .clone()
            .plan(&assets)
            .map_err(|_| Error::CostUnsignable { path: path_text(p) })?;
        let w = (INPUT_BASE_WU - 4)
            .saturating_add(plan.satisfaction_weight() as u64)
            .saturating_add(script_wu)
            .saturating_add(scriptsig_extra_wu(
                &desc,
                plan.scriptsig_size() as u64,
                plan.witness_template().len() as u64,
            ));
        let secrets = plan.witness_template().iter().filter(|x| is_secret(x));
        let all = secrets.count() >= p.keys.len() + assets.hashes.len();
        Ok((w, sighash_bytes(plan.witness_template()), all))
    };
    let mut subset_wu: Vec<(&Path, u64, u64)> = Vec::with_capacity(subsets.len());
    let mut skipped_way = false;
    for p in &subsets {
        let (w, s, all) = weigh(p)?;
        skipped_way |= !all;
        subset_wu.push((p, w, s));
    }
    // An input without a witness still weighs 1 WU for its witness's item
    // count, 0, once another input of the transaction has one (BIP 144), and
    // Bitcoin Core counts it always (`GetTransactionInputWeight`).
    let no_witness = u64::from(desc.desc_type().segwit_version().is_none());
    let mut out = Vec::with_capacity(paths.len());
    for (p, quorum) in paths.into_iter().zip(quorums) {
        // A path is the group of subsets with its locks whose leaves it
        // holds: it weighs what its largest subset weighs (a planner given
        // the union of the group's keys would pick the cheapest).
        let lock_ids = |q: &Path| -> BTreeSet<u32> { q.locks.iter().map(|l| l.node).collect() };
        let (weight_wu, max_wu) = subset_wu
            .iter()
            .filter(|(q, _, _)| {
                lock_ids(q) == lock_ids(&p)
                    && q.key_path == p.key_path
                    && q.leaves.is_subset(&p.leaves)
            })
            .map(|(_, w, s)| (*w, w.saturating_add(*s)))
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
            .ok_or_else(|| {
                Error::CostPlan(format!(
                    "internal: the {} path has no satisfying subset",
                    p.keys_text()
                ))
            })?;
        let cost = PathCost {
            path: p,
            quorum,
            weight_wu,
        };
        out.push((cost, max_wu + no_witness));
    }
    // The self-check is exact only without `thresh`; with one, the
    // one-sided backstop (errata E28). The exact check compares in
    // `max_weight_to_satisfy()`'s convention: each Schnorr signature with
    // its sighash byte (errata E52 R2-4).
    if let Some(largest) = out.iter().map(|(c, _)| c.weight_wu).max() {
        let mw = desc
            .max_weight_to_satisfy()
            .map_err(|err| Error::CostPlan(err.to_string()))?
            .to_wu();
        let counted = subset_wu
            .iter()
            .map(|(_, w, s)| w.saturating_add(*s))
            .max()
            .unwrap_or(largest);
        if has_thresh {
            thresh_backstop(largest, mw)?;
        } else if skipped_way && counted <= INPUT_BASE_WU.saturating_add(mw) {
            // `or_c(pk(A),v:after(T))` on a path that waits for T anyway: a
            // signer leaves A's signature out, and that function, which knows
            // no locks, counts it. The figures printed are the signer's.
        } else {
            self_check(counted, mw)?;
        }
    }
    Ok(out)
}

/// The node ids of each tap leaf of a `tr()` tree, in the descriptor's
/// order (depth first, left to right); empty for any other tree.
fn tap_leaf_ids(n: &ENode) -> Vec<BTreeSet<u32>> {
    fn ids(n: &ENode, out: &mut BTreeSet<u32>) {
        out.insert(n.id);
        for c in n.children() {
            ids(c, out);
        }
    }
    fn leaves(n: &ENode, out: &mut Vec<BTreeSet<u32>>) {
        if n.tag == Tag::TapTree {
            for c in n.children() {
                leaves(c, out);
            }
        } else {
            let mut s = BTreeSet::new();
            ids(n, &mut s);
            out.push(s);
        }
    }
    let mut out = Vec::new();
    if let EBody::Tr { tree: Some(t), .. } = &n.body {
        leaves(t, &mut out);
    }
    out
}

/// Whether a working tree has a `thresh`.
fn contains_thresh(n: &ENode) -> bool {
    n.tag == Tag::Thresh || n.children().iter().any(contains_thresh)
}

/// The witness script and its length prefix, in WU, which the planner at
/// the pinned rev leaves out of a `wsh()` witness.
fn witness_script_wu(desc: &Descriptor<bitcoin::PublicKey>) -> u64 {
    match desc.desc_type() {
        DescriptorType::Wsh | DescriptorType::ShWsh => {
            let len = desc.explicit_script().map_or(0, |s| s.len() as u64);
            len + varint_len(len)
        }
        _ => 0,
    }
}

/// The scriptSig bytes the planner leaves out, in WU (spec §7 *Spending
/// cost*, build readings of PRs 48 and 49, items 11 and 12; checked against
/// rust-miniscript's `Sh::max_weight_to_satisfy`, `descriptor/sh.rs` in the
/// vendored source). `scriptsig` is the planner's `Plan::scriptsig_size`,
/// `items` its satisfaction's item count.
///
/// - A bare `sh()`: the planner counts the satisfaction's pushes and the
///   varint of their count, never the redeemScript rs; the scriptSig is the
///   pushes, push_opcode_size(|rs|) and rs, L bytes after varint(L), so it
///   adds push_opcode_size(|rs|) + |rs| + varint(L) − varint(items) bytes,
///   non-witness, at 4 WU each.
/// - `sh(wsh(…))` and `sh(wpkh(…))`: the planner counts 35 and 23 bytes
///   with the length byte, leaving out the 0x22 or 0x16 push opcode of the
///   witness program; one byte, 4 WU.
fn scriptsig_extra_wu(desc: &Descriptor<bitcoin::PublicKey>, scriptsig: u64, items: u64) -> u64 {
    match desc.desc_type() {
        DescriptorType::Sh => {
            let rs = desc.explicit_script().map_or(0, |s| s.len() as u64);
            let pushes = scriptsig.saturating_sub(varint_len(items));
            let l = pushes + push_opcode_len(rs) + rs;
            4 * (push_opcode_len(rs) + rs + varint_len(l)).saturating_sub(varint_len(items))
        }
        DescriptorType::ShWsh | DescriptorType::ShWpkh => 4,
        _ => 0,
    }
}

/// The opcode that pushes `n` bytes: 1 byte up to 75, 2 up to 255, 3 up to
/// 65,535 (rust-miniscript's `push_opcode_size`).
fn push_opcode_len(n: u64) -> u64 {
    match n {
        0..=75 => 1,
        76..=0xff => 2,
        0x100..=0xffff => 3,
        _ => 5,
    }
}

fn varint_len(n: u64) -> u64 {
    match n {
        0..=0xfc => 1,
        0xfd..=0xffff => 3,
        0x1_0000..=0xffff_ffff => 5,
        _ => 9,
    }
}

/// The assets of one path: its keys' signatures, its hashes' preimages and
/// its locks.
struct PathAssets {
    keys: BTreeSet<bitcoin::PublicKey>,
    /// A tap path's own leaf: signatures are offered there only.
    leaf: Option<TapLeafHash>,
    key_path: Option<bitcoin::PublicKey>,
    hashes: BTreeSet<String>,
    older: Vec<relative::LockTime>,
    after: Vec<absolute::LockTime>,
}

impl PathAssets {
    fn new(p: &Path, tree: &ENode, pk: &dyn Fn(u8) -> bitcoin::PublicKey) -> PathAssets {
        let mut hashes = BTreeSet::new();
        for id in &p.leaves {
            match tree.find(*id).map(|n| (n.tag, &n.body)) {
                Some((Tag::Sha256 | Tag::Hash256, EBody::Hash256(h))) => {
                    hashes.insert(hex(h));
                }
                Some((Tag::Ripemd160 | Tag::Hash160, EBody::Hash160(h))) => {
                    hashes.insert(hex(h));
                }
                _ => {}
            }
        }
        let mut older = Vec::new();
        let mut after = Vec::new();
        for l in &p.locks {
            let v = u32::try_from(l.value).unwrap_or(u32::MAX);
            match l.kind {
                crate::paths::LockKind::Blocks => {
                    older.push(relative::LockTime::from_height(v as u16));
                }
                crate::paths::LockKind::Seconds => {
                    older.push(relative::LockTime::from_512_second_intervals(v as u16));
                }
                _ => after.push(absolute::LockTime::from_consensus(v)),
            }
        }
        let keys: BTreeSet<bitcoin::PublicKey> = p.keys.iter().map(|i| pk(*i)).collect();
        PathAssets {
            leaf: None,
            key_path: if p.key_path {
                keys.iter().next().copied()
            } else {
                None
            },
            keys: if p.key_path { BTreeSet::new() } else { keys },
            hashes,
            older,
            after,
        }
    }
}

fn hex(b: &[u8]) -> String {
    use std::fmt::Write as _;
    b.iter().fold(String::new(), |mut out, x| {
        let _ = write!(out, "{x:02x}");
        out
    })
}

/// A Schnorr signature with the default sighash: 64 bytes (BIP 341: "If
/// omitted, the resulting signatures are 64 bytes, and a SIGHASH_DEFAULT
/// mode is implied"; BIP 342 for a tap leaf's).
const SCHNORR_SIG: usize = 64;

/// A Schnorr signature as `max_weight_to_satisfy()` counts it: 65 bytes,
/// the sighash byte appended (rust-miniscript `extra_props.rs`: `pk_k`'s
/// and `pk_h`'s 66 and `multi_a`'s `66 * k`, each with its push; "Assumes
/// all Schnorr signatures are 66 bytes, including push opcode and sighash
/// suffix", `descriptor/tr/mod.rs`).
const SCHNORR_SIG_MAX: usize = 65;

/// How many bytes lighter a plan's witness is than
/// `max_weight_to_satisfy()` counts it: one per Schnorr signature, which
/// the planner sizes at [`SCHNORR_SIG`] (the default sighash, what a
/// signer produces) and that function at [`SCHNORR_SIG_MAX`] (errata E52
/// R2-4, journey J2 N1). For one signature this offsets the stack count
/// that function leaves out; for `k` signatures (a `multi_a(k,…)`, or a
/// leaf with `k` `pk`s) the gap is `k - 1`, which the exact self-check
/// refused. ECDSA signatures are 73 bytes in both conventions.
fn sighash_bytes(template: &[Placeholder<bitcoin::PublicKey>]) -> u64 {
    template
        .iter()
        .map(|p| match p {
            Placeholder::SchnorrSigPk(_, _, size) | Placeholder::SchnorrSigPkHash(_, _, size) => {
                SCHNORR_SIG_MAX.saturating_sub(*size) as u64
            }
            _ => 0,
        })
        .sum()
}

/// Whether a witness item is a signature or a preimage.
fn is_secret(p: &Placeholder<bitcoin::PublicKey>) -> bool {
    matches!(
        p,
        Placeholder::EcdsaSigPk(_)
            | Placeholder::EcdsaSigPkHash(_)
            | Placeholder::SchnorrSigPk(..)
            | Placeholder::SchnorrSigPkHash(..)
            | Placeholder::Sha256Preimage(_)
            | Placeholder::Hash256Preimage(_)
            | Placeholder::Ripemd160Preimage(_)
            | Placeholder::Hash160Preimage(_)
    )
}

impl AssetProvider<bitcoin::PublicKey> for PathAssets {
    fn provider_lookup_ecdsa_sig(&self, pk: &bitcoin::PublicKey) -> bool {
        self.keys.contains(pk)
    }

    fn provider_lookup_tap_key_spend_sig(&self, pk: &bitcoin::PublicKey) -> Option<usize> {
        (self.key_path == Some(*pk)).then_some(SCHNORR_SIG)
    }

    fn provider_lookup_tap_leaf_script_sig(
        &self,
        pk: &bitcoin::PublicKey,
        leaf: &TapLeafHash,
    ) -> Option<usize> {
        (self.keys.contains(pk) && self.leaf.is_none_or(|l| l == *leaf)).then_some(SCHNORR_SIG)
    }

    fn provider_lookup_sha256(&self, h: &<bitcoin::PublicKey as MiniscriptKey>::Sha256) -> bool {
        self.hashes.contains(&h.to_string())
    }

    fn provider_lookup_hash256(&self, h: &<bitcoin::PublicKey as MiniscriptKey>::Hash256) -> bool {
        self.hashes.contains(&h.to_string())
    }

    fn provider_lookup_ripemd160(
        &self,
        h: &<bitcoin::PublicKey as MiniscriptKey>::Ripemd160,
    ) -> bool {
        self.hashes.contains(&h.to_string())
    }

    fn provider_lookup_hash160(&self, h: &<bitcoin::PublicKey as MiniscriptKey>::Hash160) -> bool {
        self.hashes.contains(&h.to_string())
    }

    fn check_older(&self, s: relative::LockTime) -> bool {
        self.older.iter().any(|o| s.is_implied_by(*o))
    }

    fn check_after(&self, l: absolute::LockTime) -> bool {
        self.after.iter().any(|a| l.is_implied_by(*a))
    }
}

/// The self-check (spec §7: "checks that its largest path equals
/// `max_weight_to_satisfy()` (within that function's 1-WU stack-count
/// convention)"): `largest_wu` against [`INPUT_BASE_WU`] plus rust-miniscript's
/// `max_weight_to_satisfy` in WU. A mismatch is [`Error::CostSelfCheck`].
pub fn self_check(largest_wu: u64, satisfy_wu: u64) -> Result<(), Error> {
    if largest_wu.abs_diff(INPUT_BASE_WU.saturating_add(satisfy_wu)) <= 1 {
        Ok(())
    } else {
        Err(Error::CostSelfCheck {
            largest: largest_wu,
            max_weight: satisfy_wu,
        })
    }
}

/// A path named for a refusal: its keys and then its locks, `@0 with
/// older(144)`.
fn path_text(p: &Path) -> String {
    let mut text = p.keys_text();
    for (i, l) in p.locks.iter().enumerate() {
        text.push_str(if i == 0 { " with " } else { " and " });
        text.push_str(&match l.kind {
            LockKind::Height | LockKind::Time => format!("after({})", l.unclamped),
            LockKind::Blocks => format!("older({})", l.value),
            LockKind::Seconds => format!("older({} × 512 s)", l.value),
        });
    }
    text
}

/// The tolerance of the `thresh` backstop: one signature.
pub const THRESH_TOLERANCE_WU: u64 = 73;

/// The one-sided backstop for a member with a `thresh` (errata E28): there
/// `max_weight_to_satisfy()` is not exact, and it overestimates by about a
/// signature per multisig sub or nesting level, so the largest path may not
/// exceed [`INPUT_BASE_WU`] plus that figure by more than one signature
/// ([`THRESH_TOLERANCE_WU`]); any amount under it passes. Over it is
/// [`Error::CostSelfCheck`].
pub fn thresh_backstop(largest_wu: u64, satisfy_wu: u64) -> Result<(), Error> {
    if largest_wu
        <= INPUT_BASE_WU
            .saturating_add(satisfy_wu)
            .saturating_add(THRESH_TOLERANCE_WU)
    {
        Ok(())
    } else {
        Err(Error::CostSelfCheck {
            largest: largest_wu,
            max_weight: satisfy_wu,
        })
    }
}

/// A weight in vB, exactly: `68.0`, `57.5`, `104.5`, `108.75`.
pub fn vbytes_text(wu: u64) -> String {
    let frac = ["0", "25", "5", "75"][(wu % 4) as usize];
    format!("{}.{frac}", fmt_int(i128::from(wu / 4)))
}

/// The fee of `wu` at `rate` sat/vB, rounded up to a whole sat.
pub fn fee_sat(wu: u64, rate: u64) -> u64 {
    wu.saturating_mul(rate).div_ceil(4)
}

/// The weight of a sweep of `n` inputs of `input_wu` to one output (spec §7:
/// "10.5 + N × input + 43 vB").
pub fn sweep_wu(n: u64, input_wu: u64) -> u64 {
    42u64
        .saturating_add(n.saturating_mul(input_wu))
        .saturating_add(172)
}

/// The spending-cost lines of a member: per path, its vB, its fee at 5, 20
/// and 100 sat/vB, and the sweep of 1, 5 and 20 UTXOs.
pub fn cost_lines(costs: &[PathCost]) -> Vec<String> {
    costs
        .iter()
        .map(|c| {
            let w = c.weight_wu;
            let fees: Vec<String> = FEERATES
                .iter()
                .map(|r| fmt_int(i128::from(fee_sat(w, *r))))
                .collect();
            let sweeps: Vec<String> = SWEEP_COUNTS
                .iter()
                .map(|n| vbytes_text(sweep_wu(*n, w)))
                .collect();
            format!(
                "the {} path: {} vB; fee at 5 / 20 / 100 sat/vB: {} sat; sweep of 1 / 5 / 20 \
                 UTXOs: {} vB",
                c.quorum.path_text(&c.path),
                vbytes_text(w),
                fees.join(" / "),
                sweeps.join(" / ")
            )
        })
        .collect()
}

/// The minimum sensible deposit for a member whose largest input weight is
/// `wu`: ten times that weight at 100 sat/vB (spec §6).
pub fn min_deposit_sat(wu: u64) -> u64 {
    // 10 × (wu / 4) vB × 100 sat/vB.
    wu.saturating_mul(250)
}

/// The minimum-deposit line (spec §6): "minimum sensible deposit ≈ N sat",
/// or with `--min-deposit` "minimum sensible deposit N sat (set by
/// `--min-deposit`; the reference is M sat)".
pub fn min_deposit_line(largest_wu: u64, set: Option<u64>) -> String {
    let reference = fmt_int(i128::from(min_deposit_sat(largest_wu)));
    match set {
        None => format!("minimum sensible deposit ≈ {reference} sat"),
        Some(n) => format!(
            "minimum sensible deposit {} sat (set by `--min-deposit`; the reference is \
             {reference} sat)",
            fmt_int(i128::from(n))
        ),
    }
}
