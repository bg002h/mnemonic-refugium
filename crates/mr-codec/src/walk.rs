//! The unit walk (spec §5a "Units" and "Branches").
//!
//! Computed from the decoded md1 tree alone, so every implementation
//! rebuilds it identically: pre-order, left to right, over the tree exactly
//! as md1 encodes it (`Body::Children` and tap-leaf order); the root unit,
//! when present, comes after the last branch. Frozen per `mr` version (spec
//! §3 "Versioning").

use md_codec::Descriptor;
use md_codec::tag::Tag;
use md_codec::tree::{Body, InternalKey};

use crate::Error;
use crate::tree::{
    AbsKind, AsWritten, EBody, ENode, Ids, Lock, RelKind, ScriptCtx, from_md1, is_conjunction,
    is_split, is_wrapper, render_display,
};

/// The unit cap (spec §5a: "A template has U units, 1 ≤ U ≤ 16 (D)").
pub const MAX_UNITS: usize = 16;

/// What kind of unit (spec §5a "Units").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    /// A branch: an alternative of a split whose subtree contains no split
    /// the walk would reach.
    Branch,
    /// The root unit of a template with branches: the locks outside every
    /// branch.
    RootLocks,
    /// The root unit of a branchless template whose body is miniscript: the
    /// whole script.
    RootWholeScript,
    /// The root unit of a template with no miniscript (key-path-only `tr()`,
    /// `wpkh`, top-level `pkh`, `sh(wpkh)`): the key path or the one key.
    RootScriptless,
}

/// A branch's alternative: one node, or the (X, Y) pair of an `andor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alt {
    /// A single node (by id).
    Node(u32),
    /// The (X, Y) pair of an `andor`, by the ids of X and Y.
    Pair {
        /// X's id.
        x: u32,
        /// Y's id.
        y: u32,
    },
}

impl Alt {
    /// The id that identifies the alternative (X's for a pair).
    pub fn id(self) -> u32 {
        match self {
            Alt::Node(id) => id,
            Alt::Pair { x, .. } => x,
        }
    }
}

/// One unit of a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// Its index in unit order.
    pub index: usize,
    /// Its kind.
    pub kind: UnitKind,
    /// For a branch: the id of its split (a `tr()` node for a tap leaf).
    pub split: Option<u32>,
    /// For a branch: the split's tag (`Tag::Tr` for a tap leaf).
    pub split_tag: Option<Tag>,
    /// For a branch: its position among the split's alternatives.
    pub position: usize,
    /// For a branch: its alternative.
    pub alt: Option<Alt>,
    /// For a whole-script root unit: the script node's id.
    pub node: Option<u32>,
    /// The ids of the locks the unit owns, in pre-order.
    pub lock_ids: Vec<u32>,
    /// Whether the alternative is the constant `0` or `1` (takes only keep).
    pub constant: bool,
    /// Whether the unit's node is a `sortedmulti` or `sortedmulti_a` (takes no
    /// added lock).
    pub sorted: bool,
    /// The unit as text (`@i` keys; a pair as `X,Y`; root locks joined by
    /// `,`; a script-less root as its descriptor).
    pub text: String,
    /// The kinds of its `after()`s, in pre-order.
    pub after_kinds: Vec<AbsKind>,
    /// The kinds of its `older()`s, in pre-order.
    pub older_kinds: Vec<RelKind>,
}

impl Unit {
    /// Whether the unit holds any lock.
    pub fn has_lock(&self) -> bool {
        !self.lock_ids.is_empty()
    }
}

/// A template's walk: the working tree (ids assigned) and its units.
#[derive(Debug, Clone)]
pub struct Walk {
    /// The whole descriptor as a working tree, ids in pre-order.
    pub root: ENode,
    /// The next free id.
    pub next_id: u32,
    /// The script context every unit lives in.
    pub ctx: ScriptCtx,
    /// The units, in unit order.
    pub units: Vec<Unit>,
    /// The id of the miniscript body (whole-script root), when the template
    /// has one outside a tap tree.
    pub script_root: Option<u32>,
}

/// The walk's view of a template's top level.
enum Top<'a> {
    /// A miniscript body in this context.
    Script(&'a ENode, ScriptCtx),
    /// A `tr()` with its leaves.
    Tap(&'a ENode, Vec<&'a ENode>),
    /// No miniscript.
    Scriptless,
}

fn top(root: &ENode) -> Result<Top<'_>, Error> {
    match (&root.tag, &root.body) {
        (Tag::Wpkh | Tag::Pkh, EBody::KeyArg { .. }) => Ok(Top::Scriptless),
        (Tag::Wsh, EBody::Children(c)) => Ok(Top::Script(&c[0], ScriptCtx::Segwitv0)),
        (Tag::Sh, EBody::Children(c)) => match (&c[0].tag, &c[0].body) {
            (Tag::Wsh, EBody::Children(g)) => Ok(Top::Script(&g[0], ScriptCtx::Segwitv0)),
            (Tag::Wpkh, _) => Ok(Top::Scriptless),
            _ => Ok(Top::Script(&c[0], ScriptCtx::Legacy)),
        },
        (Tag::Tr, EBody::Tr { tree: None, .. }) => Ok(Top::Scriptless),
        (Tag::Tr, EBody::Tr { tree: Some(t), .. }) => {
            let mut leaves = Vec::new();
            flatten_taptree(t, &mut leaves);
            Ok(Top::Tap(root, leaves))
        }
        (t, _) => Err(Error::Md(format!("unsupported top-level {t:?}"))),
    }
}

/// Flattens nested `TapTree` nodes into leaves, left to right (spec §5a:
/// "`{A,{B,C}}` and `{{A,B},C}` give the same three alternatives").
pub fn flatten_taptree<'a>(n: &'a ENode, out: &mut Vec<&'a ENode>) {
    if n.tag == Tag::TapTree {
        for c in n.children() {
            flatten_taptree(c, out);
        }
    } else {
        out.push(n);
    }
}

/// Whether the walk would reach a split in `n` (it does not enter `thresh`
/// or any multi fragment).
pub fn reaches_split(n: &ENode) -> bool {
    is_split(n.tag)
        || ((is_conjunction(n.tag) || is_wrapper(n.tag)) && n.children().iter().any(reaches_split))
}

/// A split's alternatives, in order: each child of an `or_*`; the pair and Z
/// of an `andor`.
pub fn alternatives(split: &ENode) -> Vec<Alt> {
    let c = split.children();
    if split.tag == Tag::AndOr {
        vec![
            Alt::Pair {
                x: c[0].id,
                y: c[1].id,
            },
            Alt::Node(c[2].id),
        ]
    } else {
        c.iter().map(|n| Alt::Node(n.id)).collect()
    }
}

struct Builder<'a> {
    root: &'a ENode,
    units: Vec<Unit>,
}

impl Builder<'_> {
    fn emit(&mut self, split: &ENode, split_tag: Tag, position: usize, alt: Alt) {
        let nodes: Vec<&ENode> = match alt {
            Alt::Node(id) => vec![self.root.find(id).expect("alt node")],
            Alt::Pair { x, y } => vec![
                self.root.find(x).expect("pair x"),
                self.root.find(y).expect("pair y"),
            ],
        };
        let mut lock_ids = Vec::new();
        for n in &nodes {
            n.lock_ids(&mut lock_ids);
        }
        let text = nodes
            .iter()
            .map(|n| render_display(n, &AsWritten))
            .collect::<Vec<_>>()
            .join(",");
        let constant = matches!(alt, Alt::Node(_)) && nodes[0].is_constant();
        let sorted = matches!(alt, Alt::Node(_))
            && matches!(nodes[0].tag, Tag::SortedMulti | Tag::SortedMultiA);
        let unit = Unit {
            index: self.units.len(),
            kind: UnitKind::Branch,
            split: Some(split.id),
            split_tag: Some(split_tag),
            position,
            alt: Some(alt),
            node: None,
            lock_ids,
            constant,
            sorted,
            text,
            after_kinds: Vec::new(),
            older_kinds: Vec::new(),
        };
        self.units.push(unit);
    }

    fn walk(&mut self, n: &ENode) {
        if is_split(n.tag) {
            for (pos, alt) in alternatives(n).into_iter().enumerate() {
                let nodes: Vec<&ENode> = match alt {
                    Alt::Node(id) => vec![self.root.find(id).expect("alt")],
                    Alt::Pair { x, y } => {
                        vec![self.root.find(x).expect("x"), self.root.find(y).expect("y")]
                    }
                };
                if nodes.iter().any(|m| reaches_split(m)) {
                    for m in nodes {
                        self.walk(m);
                    }
                } else {
                    self.emit(n, n.tag, pos, alt);
                }
            }
        } else if is_conjunction(n.tag) || is_wrapper(n.tag) {
            for c in n.children() {
                self.walk(c);
            }
        }
    }
}

/// The unit walk of a template (spec §5a): its branches in pre-order, then
/// the root unit when there is one. Refuses a template of more than 16 units
/// (D).
pub fn unit_walk(template: &Descriptor) -> Result<Walk, Error> {
    let mut ids = Ids(0);
    let root = from_md1(&template.tree, &mut ids)?;
    let mut b = Builder {
        root: &root,
        units: Vec::new(),
    };
    let (ctx, script_root) = match top(&root)? {
        Top::Scriptless => {
            let text = render_display(&root, &AsWritten);
            b.units.push(Unit {
                index: 0,
                kind: UnitKind::RootScriptless,
                split: None,
                split_tag: None,
                position: 0,
                alt: None,
                node: Some(root.id),
                lock_ids: Vec::new(),
                constant: false,
                sorted: false,
                text,
                after_kinds: Vec::new(),
                older_kinds: Vec::new(),
            });
            let ctx = if matches!(root.body, EBody::Tr { .. }) {
                ScriptCtx::Tap
            } else {
                ScriptCtx::Segwitv0
            };
            (ctx, None)
        }
        Top::Tap(tr, leaves) => {
            for (pos, leaf) in leaves.iter().enumerate() {
                if reaches_split(leaf) {
                    b.walk(leaf);
                } else {
                    b.emit(tr, Tag::Tr, pos, Alt::Node(leaf.id));
                }
            }
            // A tr() with leaves always has a branch; locks all sit in leaves,
            // but a lock beside an inner split in a leaf belongs to no branch.
            let mut all = Vec::new();
            for leaf in &leaves {
                leaf.lock_ids(&mut all);
            }
            push_root_locks(&mut b, all);
            (ScriptCtx::Tap, None)
        }
        Top::Script(body, ctx) => {
            b.walk(body);
            let mut all = Vec::new();
            body.lock_ids(&mut all);
            if b.units.is_empty() {
                let text = render_display(body, &AsWritten);
                b.units.push(Unit {
                    index: 0,
                    kind: UnitKind::RootWholeScript,
                    split: None,
                    split_tag: None,
                    position: 0,
                    alt: None,
                    node: Some(body.id),
                    lock_ids: all,
                    constant: false,
                    sorted: matches!(body.tag, Tag::SortedMulti | Tag::SortedMultiA),
                    text,
                    after_kinds: Vec::new(),
                    older_kinds: Vec::new(),
                });
            } else {
                push_root_locks(&mut b, all);
            }
            (ctx, Some(body.id))
        }
    };
    let mut units = b.units;
    for u in &mut units {
        for id in &u.lock_ids {
            match root.find(*id).map(|n| &n.body) {
                Some(EBody::Lock(Lock::After { kind, .. })) => u.after_kinds.push(*kind),
                Some(EBody::Lock(Lock::Older { kind, .. })) => u.older_kinds.push(*kind),
                _ => {}
            }
        }
    }
    if units.len() > MAX_UNITS {
        return Err(Error::TooManyUnits(units.len()));
    }
    Ok(Walk {
        root,
        next_id: ids.0,
        ctx,
        units,
        script_root,
    })
}

/// The number of units each tap leaf holds, in leaf order; empty without a
/// tap tree.
pub fn leaf_units(walk: &Walk) -> Vec<usize> {
    let Ok(Top::Tap(_, leaves)) = top(&walk.root) else {
        return Vec::new();
    };
    leaves
        .into_iter()
        .map(|leaf| {
            if !reaches_split(leaf) {
                return 1;
            }
            let mut b = Builder {
                root: &walk.root,
                units: Vec::new(),
            };
            b.walk(leaf);
            b.units.len()
        })
        .collect()
}

/// Adds the root unit of a template with branches when a lock lies outside
/// every branch.
fn push_root_locks(b: &mut Builder<'_>, all: Vec<u32>) {
    let owned: Vec<u32> = b.units.iter().flat_map(|u| u.lock_ids.clone()).collect();
    let outside: Vec<u32> = all.into_iter().filter(|id| !owned.contains(id)).collect();
    if outside.is_empty() {
        return;
    }
    let text = outside
        .iter()
        .map(|id| render_display(b.root.find(*id).expect("lock"), &AsWritten))
        .collect::<Vec<_>>()
        .join(",");
    b.units.push(Unit {
        index: b.units.len(),
        kind: UnitKind::RootLocks,
        split: None,
        split_tag: None,
        position: 0,
        alt: None,
        node: None,
        lock_ids: outside,
        constant: false,
        sorted: false,
        text,
        after_kinds: Vec::new(),
        older_kinds: Vec::new(),
    });
}

/// Whether the template's `tr()` internal key is spendable (a real key), for
/// the key-path notice (spec §5a "Taproot key path").
pub fn tr_internal_key(template: &Descriptor) -> Option<InternalKey> {
    match &template.tree.body {
        Body::Tr { internal_key, .. } => Some(*internal_key),
        _ => None,
    }
}
