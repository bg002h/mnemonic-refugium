//! The evaluator's working tree: an md1 [`Node`] tree whose nodes carry
//! stable ids, and whose locks carry their meaning (kind and origin) rather
//! than a bare number (spec §5a "a lock's kind always comes from the lock (and
//! the swap that made it), never from the number").
//!
//! Also the one miniscript text renderer `mr` uses over md1 trees, and the
//! rust-miniscript typing query the add-wait and removal rewrites need
//! (spec §5a: "decided by the unit's own type").
//!
//! Ids are assigned in pre-order when a template is converted, so a unit keeps
//! its identity while a row rewrites the tree around it (spec §5a step 1:
//! "keyed by original unit identity").

use md_codec::tag::Tag;
use md_codec::tree::{Body, InternalKey, Node};

use crate::Error;

/// An absolute lock's kind (BIP 65: a height below 500,000,000, a time from
/// it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AbsKind {
    /// `after()` of a block height.
    Height,
    /// `after()` of a Unix time.
    Time,
}

impl AbsKind {
    /// The kind's minimum (spec §5a "Minimum of each kind": `after(1)` and
    /// `after(500000000)`).
    pub fn minimum(self) -> i64 {
        match self {
            AbsKind::Height => 1,
            AbsKind::Time => LOCKTIME_THRESHOLD,
        }
    }

    /// Whether `v` is within the kind's range this release admits (spec §5:
    /// "a height below 500,000,000, a time at most 2³¹ − 1").
    pub fn in_range(self, v: i64) -> bool {
        match self {
            AbsKind::Height => (1..LOCKTIME_THRESHOLD).contains(&v),
            AbsKind::Time => (LOCKTIME_THRESHOLD..=MAX_ABSOLUTE_LOCKTIME).contains(&v),
        }
    }

    /// The kind of a template `after(n)`: the BIP 65 threshold.
    pub fn of_after(n: u32) -> AbsKind {
        if i64::from(n) < LOCKTIME_THRESHOLD {
            AbsKind::Height
        } else {
            AbsKind::Time
        }
    }

    /// `height` or `time`.
    pub fn as_str(self) -> &'static str {
        match self {
            AbsKind::Height => "height",
            AbsKind::Time => "time",
        }
    }
}

/// A relative lock's kind (BIP 68: blocks, or units of 512 s when the type
/// flag, bit 22, is set).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelKind {
    /// Block-based `older()`.
    Blocks,
    /// Time-based `older()` (units of 512 s).
    Time,
}

/// BIP 65's height/time threshold.
pub const LOCKTIME_THRESHOLD: i64 = 500_000_000;
/// The largest absolute lock this release admits (spec §3, §5: rust-miniscript's
/// `MAX_ABSOLUTE_LOCKTIME` at ff4732e, BIP 379's `after(n)` bound).
pub const MAX_ABSOLUTE_LOCKTIME: i64 = 0x7FFF_FFFF;
/// BIP 68's type flag.
pub const OLDER_TIME_FLAG: u32 = 1 << 22;

/// What an `after()` is, before evaluation step 2 gives it a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterVal {
    /// A template `after(H)`, shifted `shift` epochs (spec §5a step 2:
    /// `H + (e + j)·Δ_k`).
    Template {
        /// The value at slot 0, epoch 0.
        h: u32,
        /// The shift j (0 when not shifted).
        shift: i64,
    },
    /// A lock made by to-deadline or add-deadline with argument j (spec §5a
    /// step 2: `A_k + (e + j)·Δ_k`).
    Deadline {
        /// The argument j.
        j: i64,
    },
    /// A lock set by `open`: the kind's minimum, not shifted by the epoch.
    Open,
}

/// A lock in the working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lock {
    /// An `after()`.
    After {
        /// Its kind (from the lock, never from the number).
        kind: AbsKind,
        /// What decides its value.
        val: AfterVal,
    },
    /// An `older()`: its 16-bit value field and its kind.
    Older {
        /// Blocks or 512-s units.
        kind: RelKind,
        /// The value field, 1 … 65,535.
        value: u16,
    },
}

impl Lock {
    /// The consensus value of an `older()`.
    pub fn older_consensus(kind: RelKind, value: u16) -> u32 {
        match kind {
            RelKind::Blocks => u32::from(value),
            RelKind::Time => OLDER_TIME_FLAG | u32::from(value),
        }
    }
}

/// A working-tree node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ENode {
    /// Stable id (template nodes: pre-order index; rewrite nodes: fresh).
    pub id: u32,
    /// The md1 tag.
    pub tag: Tag,
    /// The body.
    pub body: EBody,
}

/// A working-tree body, mirroring md-codec's [`Body`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum EBody {
    Children(Vec<ENode>),
    Variable {
        k: u8,
        children: Vec<ENode>,
    },
    MultiKeys {
        k: u8,
        indices: Vec<u8>,
    },
    Tr {
        internal_key: InternalKey,
        tree: Option<Box<ENode>>,
    },
    KeyArg {
        index: u8,
    },
    Hash256([u8; 32]),
    Hash160([u8; 20]),
    Lock(Lock),
    Empty,
}

/// Allocates ids.
#[derive(Debug, Clone)]
pub struct Ids(pub u32);

impl Ids {
    /// A fresh id.
    pub fn fresh(&mut self) -> u32 {
        let id = self.0;
        self.0 += 1;
        id
    }
}

/// Converts an md1 tree to a working tree, ids in pre-order from 0.
pub fn from_md1(node: &Node, ids: &mut Ids) -> Result<ENode, Error> {
    let id = ids.fresh();
    let body = match &node.body {
        Body::Children(c) => EBody::Children(
            c.iter()
                .map(|n| from_md1(n, ids))
                .collect::<Result<_, _>>()?,
        ),
        Body::Variable { k, children } => EBody::Variable {
            k: *k,
            children: children
                .iter()
                .map(|n| from_md1(n, ids))
                .collect::<Result<_, _>>()?,
        },
        Body::MultiKeys { k, indices } => EBody::MultiKeys {
            k: *k,
            indices: indices.clone(),
        },
        Body::Tr { internal_key, tree } => EBody::Tr {
            internal_key: *internal_key,
            tree: match tree {
                Some(t) => Some(Box::new(from_md1(t, ids)?)),
                None => None,
            },
        },
        Body::KeyArg { index } => EBody::KeyArg { index: *index },
        Body::Hash256Body(h) => EBody::Hash256(*h),
        Body::Hash160Body(h) => EBody::Hash160(*h),
        Body::Timelock(v) => EBody::Lock(match node.tag {
            Tag::After => Lock::After {
                kind: AbsKind::of_after(*v),
                val: AfterVal::Template { h: *v, shift: 0 },
            },
            Tag::Older => {
                // Spec §4 (D, checked with the payload in M6): a template
                // older() may set only the 16-bit value field and the type
                // flag, and its value field is not zero. The evaluator keeps
                // the lock's meaning, so it cannot carry other bits.
                let value = (*v & 0xFFFF) as u16;
                if *v & !(0xFFFF | OLDER_TIME_FLAG) != 0 || value == 0 {
                    return Err(Error::OlderBits(*v));
                }
                let kind = if *v & OLDER_TIME_FLAG != 0 {
                    RelKind::Time
                } else {
                    RelKind::Blocks
                };
                Lock::Older { kind, value }
            }
            other => {
                return Err(Error::Md(format!("a {other:?} node with a timelock body")));
            }
        }),
        Body::Empty => EBody::Empty,
    };
    Ok(ENode {
        id,
        tag: node.tag,
        body,
    })
}

/// How evaluation step 2 values a lock: the absolute locks' values, or `None`
/// for a structural (valueless) conversion.
pub trait LockValues {
    /// The value of an `after()` (unclamped, i64).
    fn after_value(&self, kind: AbsKind, val: AfterVal) -> i64;
}

/// Converts a working tree back to md1, valuing each `after()` with `values`
/// and clamping at the kind's minimum (spec §5a step 3). A value outside its
/// kind's range is refused ([`Error::LockOutOfRange`]), never written or
/// saturated: a height at 500,000,000 or above would read as a time (spec
/// §5a: "a lock's kind always comes from the lock …, never from the
/// number"). Such a member is invalid and has no md1 tree.
pub fn to_md1(node: &ENode, values: &dyn LockValues) -> Result<Node, Error> {
    let kids =
        |c: &[ENode]| -> Result<Vec<Node>, Error> { c.iter().map(|n| to_md1(n, values)).collect() };
    let body = match &node.body {
        EBody::Children(c) => Body::Children(kids(c)?),
        EBody::Variable { k, children } => Body::Variable {
            k: *k,
            children: kids(children)?,
        },
        EBody::MultiKeys { k, indices } => Body::MultiKeys {
            k: *k,
            indices: indices.clone(),
        },
        EBody::Tr { internal_key, tree } => Body::Tr {
            internal_key: *internal_key,
            tree: match tree {
                Some(t) => Some(Box::new(to_md1(t, values)?)),
                None => None,
            },
        },
        EBody::KeyArg { index } => Body::KeyArg { index: *index },
        EBody::Hash256(h) => Body::Hash256Body(*h),
        EBody::Hash160(h) => Body::Hash160Body(*h),
        EBody::Lock(Lock::After { kind, val }) => {
            let v = values.after_value(*kind, *val).max(kind.minimum());
            match u32::try_from(v) {
                Ok(n) if kind.in_range(v) => Body::Timelock(n),
                _ => {
                    return Err(Error::LockOutOfRange {
                        kind: kind.as_str(),
                        value: v,
                    });
                }
            }
        }
        EBody::Lock(Lock::Older { kind, value }) => {
            Body::Timelock(Lock::older_consensus(*kind, *value))
        }
        EBody::Empty => Body::Empty,
    };
    let tag = match &node.body {
        EBody::Lock(Lock::After { .. }) => Tag::After,
        EBody::Lock(Lock::Older { .. }) => Tag::Older,
        _ => node.tag,
    };
    Ok(Node { tag, body })
}

/// Values every `after()` at a fixed placeholder of its kind: for typing, where
/// only the lock's type matters (BIP 379: `after` and `older` are B, z, f, m
/// whatever their value).
pub struct TypingValues;

impl LockValues for TypingValues {
    fn after_value(&self, kind: AbsKind, _val: AfterVal) -> i64 {
        kind.minimum()
    }
}

impl ENode {
    /// A leaf node.
    pub fn new(id: u32, tag: Tag, body: EBody) -> ENode {
        ENode { id, tag, body }
    }

    /// A one-child wrapper.
    pub fn wrap(id: u32, tag: Tag, inner: ENode) -> ENode {
        ENode {
            id,
            tag,
            body: EBody::Children(vec![inner]),
        }
    }

    /// The children the unit walk and the rewrites see (tap trees and `thresh`
    /// included; multi-family nodes have none).
    pub fn children(&self) -> &[ENode] {
        match &self.body {
            EBody::Children(c) | EBody::Variable { children: c, .. } => c,
            EBody::Tr { tree: Some(t), .. } => std::slice::from_ref(t),
            _ => &[],
        }
    }

    /// Mutable [`ENode::children`].
    pub fn children_mut(&mut self) -> &mut [ENode] {
        match &mut self.body {
            EBody::Children(c) | EBody::Variable { children: c, .. } => c,
            EBody::Tr { tree: Some(t), .. } => std::slice::from_mut(t.as_mut()),
            _ => &mut [],
        }
    }

    /// The node with id `id`, if any.
    pub fn find(&self, id: u32) -> Option<&ENode> {
        if self.id == id {
            return Some(self);
        }
        self.children().iter().find_map(|c| c.find(id))
    }

    /// The path of child indices from `self` to the node with id `id`.
    pub fn path_to(&self, id: u32) -> Option<Vec<usize>> {
        if self.id == id {
            return Some(Vec::new());
        }
        for (i, c) in self.children().iter().enumerate() {
            if let Some(mut p) = c.path_to(id) {
                p.insert(0, i);
                return Some(p);
            }
        }
        None
    }

    /// The node at `path`.
    pub fn at(&self, path: &[usize]) -> &ENode {
        path.iter().fold(self, |n, &i| &n.children()[i])
    }

    /// Mutable [`ENode::at`].
    pub fn at_mut(&mut self, path: &[usize]) -> &mut ENode {
        let mut n = self;
        for &i in path {
            n = &mut n.children_mut()[i];
        }
        n
    }

    /// Every lock node's id in the subtree, in pre-order.
    pub fn lock_ids(&self, out: &mut Vec<u32>) {
        if matches!(self.body, EBody::Lock(_)) {
            out.push(self.id);
        }
        for c in self.children() {
            c.lock_ids(out);
        }
    }

    /// Every placeholder index in the subtree, in first-appearance pre-order
    /// (a `tr()` internal key slot first), md-codec's canonical walk.
    pub fn key_order(&self, out: &mut Vec<u8>) {
        let mut push = |i: u8| {
            if !out.contains(&i) {
                out.push(i);
            }
        };
        match &self.body {
            EBody::KeyArg { index } => push(*index),
            EBody::MultiKeys { indices, .. } => indices.iter().for_each(|i| push(*i)),
            EBody::Tr {
                internal_key: InternalKey::Slot(i),
                ..
            } => push(*i),
            _ => {}
        }
        for c in self.children() {
            c.key_order(out);
        }
    }

    /// Whether this is the constant `0` or `1`.
    pub fn is_constant(&self) -> bool {
        matches!(self.tag, Tag::False | Tag::True)
    }
}

/// Whether a tag is a single-child miniscript wrapper.
pub fn is_wrapper(tag: Tag) -> bool {
    matches!(
        tag,
        Tag::Alt
            | Tag::Swap
            | Tag::Check
            | Tag::DupIf
            | Tag::Verify
            | Tag::NonZero
            | Tag::ZeroNotEqual
    )
}

/// Whether a tag is a split (spec §5a: "`or_b`, `or_c`, `or_d` or `or_i` …, or
/// an `andor(X,Y,Z)`").
pub fn is_split(tag: Tag) -> bool {
    matches!(tag, Tag::OrB | Tag::OrC | Tag::OrD | Tag::OrI | Tag::AndOr)
}

/// Whether a tag is a conjunction the walk descends through.
pub fn is_conjunction(tag: Tag) -> bool {
    matches!(tag, Tag::AndV | Tag::AndB)
}

/// The miniscript script context of a unit (it decides typing and which
/// fragments are legal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptCtx {
    /// `sh()` (legacy P2SH).
    Legacy,
    /// `wsh()` and `sh(wsh())`.
    Segwitv0,
    /// A tap leaf.
    Tap,
}

/// Renders a working tree as miniscript / descriptor text. Keys are written
/// by `key`; the Liana internal key by `liana`. Values come from `values`.
/// md1's constant nodes are written the way rust-miniscript prints them
/// (spec §5a "No bare `0` or `1` in any text `mr` writes", §9 Q46):
/// `and_v(X,1)` as `t:X`, `or_i(0,X)` as `l:X`, `or_i(X,0)` as `u:X` and
/// `andor(X,Y,0)` as `and_n(X,Y)`, with wrapper letters joined into one
/// prefix and one colon (`tv:older(3)`, `sln:older(144)`, `vj:`, never
/// `t:v:`). A constant anywhere else (such as `andor(X,0,Z)`) is written
/// bare ([`bare_constants`]).
pub struct Renderer<'a> {
    /// Writes placeholder `@i`.
    pub key: &'a dyn Fn(u8) -> String,
    /// Writes the `UNSPENDABLE(liana)` internal key.
    pub liana: &'a dyn Fn() -> String,
    /// Values `after()` locks.
    pub values: &'a dyn LockValues,
}

/// The BIP-341 NUMS H-point's x coordinate (bip-0341, "Constructing and
/// spending Taproot outputs": `lift_x(0x50929b74…803ac0)`).
pub const NUMS_X_ONLY_HEX: &str =
    "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

impl Renderer<'_> {
    /// Renders `node` to text. Refuses an `after()` whose value (after the
    /// clamp at its kind's minimum) is outside its kind's range: such a value
    /// would read as the other kind, or not fit a lock at all (spec §5a: "a
    /// lock's kind always comes from the lock …, never from the number").
    pub fn render(&self, node: &ENode) -> Result<String, Error> {
        let mut out = String::new();
        let mut bad = None;
        self.go(node, &mut out, &mut bad);
        match bad {
            None => Ok(out),
            Some((kind, value)) => Err(Error::LockOutOfRange {
                kind: kind.as_str(),
                value,
            }),
        }
    }

    /// Display text for a member that has no script (an invalid member): an
    /// out-of-range `after()` is written `after(<out of range: <kind>
    /// <value>>)`, which no miniscript parser accepts, so the text can name
    /// the member without ever passing for its script.
    pub fn render_display(&self, node: &ENode) -> String {
        let mut out = String::new();
        self.go(node, &mut out, &mut None);
        out
    }

    fn go(&self, node: &ENode, out: &mut String, bad: &mut Option<(AbsKind, i64)>) {
        use std::fmt::Write as _;
        if wrapper_form(node).is_some() {
            // Join the wrapper letters (`t:`, `l:` and `u:` included), as
            // rust-miniscript writes them: one prefix, one colon.
            let mut cur = node;
            while let Some((letter, inner)) = wrapper_form(cur) {
                out.push(letter);
                cur = inner;
            }
            out.push(':');
            self.go(cur, out, bad);
            return;
        }
        let kids = node.children();
        if node.tag == Tag::AndOr && kids.len() == 3 && kids[2].tag == Tag::False {
            // `andor(X,Y,0)` is rust-miniscript's `and_n(X,Y)`.
            out.push_str("and_n(");
            self.go(&kids[0], out, bad);
            out.push(',');
            self.go(&kids[1], out, bad);
            out.push(')');
            return;
        }
        let name = match node.tag {
            Tag::Wpkh => Some("wpkh"),
            Tag::Pkh => Some("pkh"),
            Tag::Wsh => Some("wsh"),
            Tag::Sh => Some("sh"),
            Tag::AndV => Some("and_v"),
            Tag::AndB => Some("and_b"),
            Tag::AndOr => Some("andor"),
            Tag::OrB => Some("or_b"),
            Tag::OrC => Some("or_c"),
            Tag::OrD => Some("or_d"),
            Tag::OrI => Some("or_i"),
            _ => None,
        };
        if let (Some(name), EBody::KeyArg { index }) = (name, &node.body) {
            // Top-level wpkh(@i) / pkh(@i).
            let _ = write!(out, "{name}({})", (self.key)(*index));
            return;
        }
        if let Some(name) = name {
            out.push_str(name);
            out.push('(');
            for (i, k) in kids.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                self.go(k, out, bad);
            }
            out.push(')');
            return;
        }
        match (&node.tag, &node.body) {
            (Tag::Tr, EBody::Tr { internal_key, tree }) => {
                out.push_str("tr(");
                match internal_key {
                    InternalKey::Slot(i) => out.push_str(&(self.key)(*i)),
                    InternalKey::NumsPoint => out.push_str(NUMS_X_ONLY_HEX),
                    InternalKey::LianaUnspendable => out.push_str(&(self.liana)()),
                }
                if let Some(t) = tree {
                    out.push(',');
                    self.go(t, out, bad);
                }
                out.push(')');
            }
            (Tag::TapTree, _) => {
                out.push('{');
                self.go(&kids[0], out, bad);
                out.push(',');
                self.go(&kids[1], out, bad);
                out.push('}');
            }
            (
                Tag::Multi | Tag::SortedMulti | Tag::MultiA | Tag::SortedMultiA,
                EBody::MultiKeys { k, indices },
            ) => {
                let name = match node.tag {
                    Tag::Multi => "multi",
                    Tag::SortedMulti => "sortedmulti",
                    Tag::MultiA => "multi_a",
                    _ => "sortedmulti_a",
                };
                let _ = write!(out, "{name}({k}");
                for i in indices {
                    out.push(',');
                    out.push_str(&(self.key)(*i));
                }
                out.push(')');
            }
            (Tag::PkK, EBody::KeyArg { index }) => {
                let _ = write!(out, "pk({})", (self.key)(*index));
            }
            (Tag::PkH, EBody::KeyArg { index }) => {
                let _ = write!(out, "pkh({})", (self.key)(*index));
            }
            (Tag::Thresh, EBody::Variable { k, children }) => {
                let _ = write!(out, "thresh({k}");
                for c in children {
                    out.push(',');
                    self.go(c, out, bad);
                }
                out.push(')');
            }
            (_, EBody::Lock(Lock::After { kind, val })) => {
                let v = self.values.after_value(*kind, *val).max(kind.minimum());
                if kind.in_range(v) {
                    let _ = write!(out, "after({v})");
                } else {
                    bad.get_or_insert((*kind, v));
                    let _ = write!(out, "after(<out of range: {} {v}>)", kind.as_str());
                }
            }
            (_, EBody::Lock(Lock::Older { kind, value })) => {
                let _ = write!(out, "older({})", Lock::older_consensus(*kind, *value));
            }
            (Tag::True, _) => out.push('1'),
            (Tag::False, _) => out.push('0'),
            (Tag::Sha256 | Tag::Hash256, EBody::Hash256(h)) => {
                let n = if node.tag == Tag::Sha256 {
                    "sha256"
                } else {
                    "hash256"
                };
                let _ = write!(out, "{n}({})", hex(h));
            }
            (Tag::Hash160 | Tag::Ripemd160, EBody::Hash160(h)) => {
                let n = if node.tag == Tag::Hash160 {
                    "hash160"
                } else {
                    "ripemd160"
                };
                let _ = write!(out, "{n}({})", hex(h));
            }
            (Tag::RawPkH, EBody::Hash160(h)) => {
                let _ = write!(out, "expr_raw_pkh({})", hex(h));
            }
            (Tag::Check, EBody::Children(c)) if c.first().is_some_and(is_bare_key) => {
                // The legacy md1 wire shape `Check(PkK|PkH)` (pre-v0.30
                // md-cli cards) is the same fragment as the bare key tag,
                // which already means `c:pk_k` / `c:pk_h`; md-codec's
                // `to_miniscript` collapses it the same way.
                self.go(&c[0], out, bad);
            }
            (t, _) => {
                let _ = write!(out, "<unrenderable {t:?}>");
            }
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    use bitcoin::hex::DisplayHex;
    bytes.to_lower_hex_string()
}

/// Values every lock as the template writes it (a template `after(H)` as `H`;
/// a lock a row made at its kind's minimum): the text of a template's units.
pub struct AsWritten;

impl LockValues for AsWritten {
    fn after_value(&self, kind: AbsKind, val: AfterVal) -> i64 {
        match val {
            AfterVal::Template { h, .. } => i64::from(h),
            AfterVal::Deadline { .. } | AfterVal::Open => kind.minimum(),
        }
    }
}

/// The one-letter wrapper `node` is written as, and the node under it
/// (rust-miniscript's Display): a single-child wrapper (a `Check` over a bare
/// key tag is that key, not a wrapper), `and_v(X,1)` as `t`, `or_i(X,0)` as
/// `u` and `or_i(0,X)` as `l` (in that order, as rust-miniscript checks them).
fn wrapper_form(node: &ENode) -> Option<(char, &ENode)> {
    let kids = node.children();
    if is_wrapper(node.tag) {
        if node.tag == Tag::Check && kids.first().is_some_and(is_bare_key) {
            return None;
        }
        let letter = match node.tag {
            Tag::Alt => 'a',
            Tag::Swap => 's',
            Tag::Check => 'c',
            Tag::DupIf => 'd',
            Tag::Verify => 'v',
            Tag::NonZero => 'j',
            _ => 'n',
        };
        return kids.first().map(|k| (letter, k));
    }
    match (node.tag, kids) {
        (Tag::AndV, [x, one]) if one.tag == Tag::True => Some(('t', x)),
        (Tag::OrI, [x, zero]) if zero.tag == Tag::False => Some(('u', x)),
        (Tag::OrI, [zero, x]) if zero.tag == Tag::False => Some(('l', x)),
        _ => None,
    }
}

/// The ids of the constant `0` and `1` nodes the renderer writes bare: every
/// constant except the `1` of `and_v(X,1)`, the `0` of `or_i(X,0)` or
/// `or_i(0,X)` and the `0` of `andor(X,Y,0)`, which it writes as `t:`, `u:`,
/// `l:` and `and_n` (spec §5a "No bare `0` or `1`": "A template constant
/// anywhere else (such as `andor(X,0,Z)`) still prints bare"). In pre-order.
pub fn bare_constants(node: &ENode) -> Vec<u32> {
    fn go(n: &ENode, sugared: bool, out: &mut Vec<u32>) {
        if n.is_constant() && !sugared {
            out.push(n.id);
        }
        let kids = n.children();
        // The child the renderer folds into its parent's sugar, if any.
        let folded: Option<usize> = match (n.tag, kids) {
            (Tag::AndV, [_, one]) if one.tag == Tag::True => Some(1),
            (Tag::OrI, [_, zero]) if zero.tag == Tag::False => Some(1),
            (Tag::OrI, [zero, _]) if zero.tag == Tag::False => Some(0),
            (Tag::AndOr, [_, _, zero]) if zero.tag == Tag::False => Some(2),
            _ => None,
        };
        for (i, c) in kids.iter().enumerate() {
            go(c, folded == Some(i), out);
        }
    }
    let mut out = Vec::new();
    go(node, false, &mut out);
    out
}

/// Whether `n` is a bare key tag (`PkK` or `PkH` over a key argument).
fn is_bare_key(n: &ENode) -> bool {
    matches!(
        (n.tag, &n.body),
        (Tag::PkK | Tag::PkH, EBody::KeyArg { .. })
    )
}

/// A plain renderer: `@i` keys, `UNSPENDABLE(liana)`, locks valued by
/// `values`. Refuses an out-of-range `after()` ([`Renderer::render`]).
pub fn render_plain(node: &ENode, values: &dyn LockValues) -> Result<String, Error> {
    plain(values).render(node)
}

/// [`render_plain`] as display text, an out-of-range `after()` marked
/// ([`Renderer::render_display`]): for unit texts and invalid members.
pub fn render_display(node: &ENode, values: &dyn LockValues) -> String {
    plain(values).render_display(node)
}

fn plain(values: &dyn LockValues) -> Renderer<'_> {
    Renderer {
        key: &|i: u8| format!("@{i}"),
        liana: &|| md_codec::nums::LIANA_UNSPENDABLE_MARKER.to_owned(),
        values,
    }
}

/// The miniscript type properties the rewrites read (BIP 379 "Correctness
/// properties" and "Malleability"): base type B, u (unit), d
/// (dissatisfiable), e (non-malleably dissatisfiable, rust-miniscript's
/// `Dissat::Unique`) and s (safe). Read from rust-miniscript's own type
/// checker at the pinned rev.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Typing {
    /// Base type B.
    pub b: bool,
    /// Base type V.
    pub v: bool,
    /// u.
    pub u: bool,
    /// d.
    pub d: bool,
    /// e.
    pub e: bool,
    /// s.
    pub s: bool,
}

/// The text of a subtree with synthetic keys `K<i>`, for typing.
pub fn typing_text(node: &ENode) -> Result<String, Error> {
    let key = |i: u8| format!("K{i}");
    let liana = || "KL".to_owned();
    Renderer {
        key: &key,
        liana: &liana,
        values: &TypingValues,
    }
    .render(node)
}

/// The text of a whole member with synthetic keys `K<i>` and its locks
/// valued as written, for rust-miniscript's type and sanity checks.
pub fn typing_text_valued(node: &ENode) -> Result<String, Error> {
    let key = |i: u8| format!("K{i}");
    let liana = || "KL".to_owned();
    Renderer {
        key: &key,
        liana: &liana,
        values: &AsWritten,
    }
    .render(node)
}

/// Types a miniscript fragment (any base type) in `ctx` with rust-miniscript.
pub fn type_of(node: &ENode, ctx: ScriptCtx) -> Result<Typing, Error> {
    use miniscript::expression::FromTree;
    use miniscript::miniscript::types::{Base, Dissat};
    let text = typing_text(node)?;
    let tree = miniscript::expression::Tree::from_str(&text)
        .map_err(|e| Error::Typing(format!("{text}: {e}")))?;
    fn ty<C: miniscript::ScriptContext>(
        root: miniscript::expression::TreeIterItem,
    ) -> Result<miniscript::miniscript::types::Type, miniscript::Error> {
        let ms = <miniscript::Miniscript<String, C> as FromTree>::from_tree(root)?;
        Ok(ms.ty)
    }
    let t = match ctx {
        ScriptCtx::Legacy => ty::<miniscript::Legacy>(tree.root()),
        ScriptCtx::Segwitv0 => ty::<miniscript::Segwitv0>(tree.root()),
        ScriptCtx::Tap => ty::<miniscript::Tap>(tree.root()),
    }
    .map_err(|e| Error::Typing(format!("{text}: {e}")))?;
    Ok(Typing {
        b: t.corr.base == Base::B,
        v: t.corr.base == Base::V,
        u: t.corr.unit,
        d: t.corr.dissatisfiable,
        e: t.mall.dissat == Dissat::Unique,
        s: t.mall.safe,
    })
}
