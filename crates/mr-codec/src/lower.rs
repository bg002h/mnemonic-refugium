//! The cheapest form of an added lock (spec §5a "Cheapest form of an added
//! lock", §9 Q46; the owner's card choice of 2026-10-05, "Fixed type rule").
//!
//! The add-wait and add-deadline rewrites define a member's **checked form**,
//! which the row check judges. A member is then **written** with each lock
//! `L` (an `older()` or `after()`) that add-wait or add-deadline inserted
//! lowered to a cheaper script by a fixed rule that reads only BIP 379 types
//! and positions, never a sanity or resource check, so every implementation
//! writes the same script (`RECON-mr1-cheapest-wait.md`,
//! `CONSULT-mr1-cheapest-wait.md`; the per-site forms are the spec's, which
//! govern where they differ from the consult's R-A, r148 M-3).
//!
//! The pass runs last, after removals, on the member tree. Sites and their
//! slots' needs are read on the checked form (r147 I-1), each site named by
//! the lock's node there:
//!
//! - *Needs* (BIP 379's type rules, read from the root down): the root's slot
//!   (a `wsh()` body or a tap leaf) needs neither u nor d. The X of an
//!   `or_d`, `or_c` or `andor` (`and_n(X,Y)` being the node `andor(X,Y,0)`),
//!   and every `thresh` child, need both. Both children of an `or_b` need d.
//!   Otherwise a child needs u when its parent's slot does and the parent
//!   takes u from it: the Z of an `or_d`, the Y and Z of an `andor` (the Y of
//!   an `and_n` included, r147 C-1), both children of an `or_i`, the Y of an
//!   `and_v`, and the child of an `a:`, `s:`, `j:`, `l:` or `u:` wrapper. A
//!   child needs d when its parent's slot does and the parent takes d from
//!   it: the Z of an `or_d` or `andor`, both children of an `and_b`, both
//!   children of an `or_i` (other than the constant's sibling in `l:` or
//!   `u:`, which give d), and the child of an `a:`, `s:`, `c:` or `n:`
//!   wrapper. No other child needs either.
//! - *The `or_d` X site* (checked `andor(X,tv:L,Z)`): `andor(X,L,Z)`, or
//!   `andor(X,n:L,Z)` when the slot needs u.
//! - *The `and_n` site* (checked `and_n(X,tv:L)`): needing neither,
//!   `and_v(v:X,L)` when X's last opcode is `CHECKSIG`, `CHECKMULTISIG`,
//!   `EQUAL` or `NUMEQUAL`, else `and_v(v:L,X)`; needing u but not d,
//!   `and_v(v:L,X)`; needing both, `and_n(X,n:L)`; needing d but not u,
//!   `and_n(X,L)`.
//! - *The `and_v` site* (checked `and_v(v:L,X)`): `and_v(v:X,L)` when X is
//!   B-typed, its last opcode has a `VERIFY` form and the slot does not need
//!   u; otherwise unchanged.
//! - *The `or_c` X site* (`andor(X,v:L,Z)`) is unchanged.
//!
//! X's last opcode, which the `and_n` and `and_v` sites read, and its base
//! type, which the `and_v` site reads, are read on the **written** X, after
//! every site inside X is lowered: sites are lowered from the leaves up
//! (spec §5a, the *default* reading of spec PR 40 (2), as the spec reviews'
//! `lower.py` does), so lowering is leaves-up, not in any order; needs stay
//! on the checked form. Only X's last opcode can differ between the two
//! readings, and only for a site on the `and_v` spine of an `and_v` site's
//! X, which no member a row makes has (every site's X lies within its own
//! unit, and a row adds at most one lock to a unit): the spec's unit test of
//! this pass, the checked `and_v(v:older(9),and_v(v:older(5),pk(@0)))` with
//! both locks inserted, is written `and_v(v:older(9),and_v(v:pk(@0),older(5)))`
//! (`pr40_lower_vec_nested_and_v_composite`).

use md_codec::tag::Tag;

use crate::tree::{EBody, ENode, Ids};

/// What a slot needs of the fragment in it: d (dissatisfiable) and u (unit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Needs {
    d: bool,
    u: bool,
}

const NONE: Needs = Needs { d: false, u: false };
const BOTH: Needs = Needs { d: true, u: true };

/// Whether `n` is an `or_i` with a constant `0` child (`l:` or `u:`).
fn is_l_or_u(n: &ENode) -> bool {
    n.tag == Tag::OrI && n.children().iter().any(|c| c.tag == Tag::False)
}

/// What child `i` of `n` needs, when `n`'s own slot needs `slot` (the
/// *Needs* list of spec §5a).
fn child_needs(n: &ENode, i: usize, slot: Needs) -> Needs {
    let kids = n.children();
    match n.tag {
        // A script's root: a wsh()/sh() body or a tap leaf.
        Tag::Wsh | Tag::Sh | Tag::Tr | Tag::TapTree => NONE,
        Tag::OrD | Tag::OrC | Tag::AndOr if i == 0 => BOTH,
        Tag::Thresh => BOTH,
        Tag::OrB => Needs { d: true, u: false },
        Tag::OrD => slot,
        Tag::OrC => NONE,
        // and_n(X,Y) = andor(X,Y,0): Y takes u; the constant Z needs nothing.
        Tag::AndOr if kids.get(2).is_some_and(|z| z.tag == Tag::False) => {
            if i == 1 {
                Needs {
                    d: false,
                    u: slot.u,
                }
            } else {
                NONE
            }
        }
        Tag::AndOr if i == 1 => Needs {
            d: false,
            u: slot.u,
        },
        Tag::AndOr => slot,
        Tag::OrI => Needs {
            // l: and u: give d themselves; a plain or_i, read conservatively,
            // passes d to both children.
            d: slot.d && !is_l_or_u(n),
            u: slot.u,
        },
        Tag::AndV if i == 1 => Needs {
            d: false,
            u: slot.u,
        },
        Tag::AndB => Needs {
            d: slot.d,
            u: false,
        },
        Tag::Alt | Tag::Swap => slot,
        Tag::NonZero => Needs {
            d: false,
            u: slot.u,
        },
        Tag::Check | Tag::ZeroNotEqual => Needs {
            d: slot.d,
            u: false,
        },
        _ => NONE,
    }
}

/// The kinds of site (spec §5a, each named by its node in the checked form).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Site {
    /// `andor(X,tv:L,Z)`.
    OrDX,
    /// `and_n(X,tv:L)`.
    AndN,
    /// `and_v(v:L,X)`.
    AndV,
}

/// `v:L` with `L` an inserted lock.
fn is_v_lock(n: &ENode, inserted: &dyn Fn(&ENode) -> bool) -> bool {
    n.tag == Tag::Verify
        && n.children()
            .first()
            .is_some_and(|l| matches!(l.body, EBody::Lock(_)) && inserted(l))
}

/// `tv:L` (the node `and_v(v:L,1)`) with `L` an inserted lock.
fn is_tv_lock(n: &ENode, inserted: &dyn Fn(&ENode) -> bool) -> bool {
    matches!((n.tag, n.children()), (Tag::AndV, [v, one]) if one.tag == Tag::True && is_v_lock(v, inserted))
}

/// The site `n` is, read on the checked form. The `or_c` X site
/// (`andor(X,v:L,Z)`) and a removal's `and_v(v:X,v:L)` are unchanged, so not
/// named here.
fn site(n: &ENode, inserted: &dyn Fn(&ENode) -> bool) -> Option<Site> {
    match (n.tag, n.children()) {
        (Tag::AndOr, [_, y, z]) if is_tv_lock(y, inserted) => Some(if z.tag == Tag::False {
            Site::AndN
        } else {
            Site::OrDX
        }),
        (Tag::AndV, [v, x]) if x.tag != Tag::True && is_v_lock(v, inserted) => Some(Site::AndV),
        _ => None,
    }
}

/// BIP 379's base type letter of a fragment (md1's `PkK`/`PkH` are the
/// B-typed `pk()`/`pkh()`).
fn base(n: &ENode) -> char {
    let kids = n.children();
    match n.tag {
        Tag::Verify | Tag::OrC => 'V',
        Tag::Alt | Tag::Swap => 'W',
        Tag::AndV | Tag::AndOr => kids.get(1).map_or('B', base),
        Tag::OrI => kids.first().map_or('B', base),
        _ => 'B',
    }
}

/// Whether a fragment's last opcode is `CHECKSIG`, `CHECKMULTISIG`, `EQUAL`
/// or `NUMEQUAL`, which a `v:` turns into its `VERIFY` form (rust-bitcoin's
/// `push_verify`).
fn ends_verifiable(n: &ENode) -> bool {
    let kids = n.children();
    match n.tag {
        Tag::PkK | Tag::PkH | Tag::Check | Tag::RawPkH => true,
        Tag::Multi | Tag::SortedMulti => true,
        Tag::MultiA | Tag::SortedMultiA => true,
        Tag::Thresh => true,
        Tag::Sha256 | Tag::Hash256 | Tag::Ripemd160 | Tag::Hash160 => true,
        Tag::AndV => kids.get(1).is_some_and(ends_verifiable),
        Tag::Swap => kids.first().is_some_and(ends_verifiable),
        _ => false,
    }
}

fn take(n: &mut ENode) -> ENode {
    std::mem::replace(n, ENode::new(u32::MAX, Tag::False, EBody::Empty))
}

fn verify(ids: &mut Ids, x: ENode) -> ENode {
    ENode::wrap(ids.fresh(), Tag::Verify, x)
}

fn and_v(ids: &mut Ids, a: ENode, b: ENode) -> ENode {
    ENode::new(ids.fresh(), Tag::AndV, EBody::Children(vec![a, b]))
}

/// `L` out of `tv:L` (`and_v(v:L,1)`).
fn lock_of_tv(tv: &mut ENode) -> ENode {
    take(&mut tv.children_mut()[0].children_mut()[0])
}

/// Writes the site `n` (its children already written) for a slot needing
/// `slot`.
fn write_site(n: &mut ENode, kind: Site, slot: Needs, ids: &mut Ids) {
    match kind {
        Site::OrDX => {
            let kids = n.children_mut();
            let l = lock_of_tv(&mut kids[1]);
            kids[1] = if slot.u {
                ENode::wrap(ids.fresh(), Tag::ZeroNotEqual, l)
            } else {
                l
            };
        }
        Site::AndN => {
            let id = n.id;
            let kids = n.children_mut();
            let l = lock_of_tv(&mut kids[1]);
            let x = take(&mut kids[0]);
            *n = match (slot.d, slot.u) {
                (false, false) if ends_verifiable(&x) => {
                    let vx = verify(ids, x);
                    and_v(ids, vx, l)
                }
                (false, _) => {
                    let vl = verify(ids, l);
                    and_v(ids, vl, x)
                }
                (true, u) => {
                    let y = if u {
                        ENode::wrap(ids.fresh(), Tag::ZeroNotEqual, l)
                    } else {
                        l
                    };
                    let zero = ENode::new(ids.fresh(), Tag::False, EBody::Empty);
                    ENode::new(id, Tag::AndOr, EBody::Children(vec![x, y, zero]))
                }
            };
        }
        Site::AndV => {
            let swap = {
                let x = &n.children()[1];
                base(x) == 'B' && ends_verifiable(x) && !slot.u
            };
            if swap {
                let kids = n.children_mut();
                let l = take(&mut kids[0].children_mut()[0]);
                let x = take(&mut kids[1]);
                kids[0] = verify(ids, x);
                kids[1] = l;
            }
        }
    }
}

fn go(n: &mut ENode, slot: Needs, inserted: &dyn Fn(&ENode) -> bool, ids: &mut Ids) {
    // Read on the checked form: the site and every child's needs, before any
    // child is written.
    let kind = site(n, inserted);
    let needs: Vec<Needs> = (0..n.children().len())
        .map(|i| child_needs(n, i, slot))
        .collect();
    for (c, need) in n.children_mut().iter_mut().zip(needs) {
        go(c, need, inserted, ids);
    }
    if let Some(kind) = kind {
        write_site(n, kind, slot, ids);
    }
}

/// The member's **written form** (spec §5a "Cheapest form of an added
/// lock"): the checked tree `checked` with every lock node for which
/// `inserted` holds (a lock add-wait or add-deadline inserted) lowered by
/// the fixed type rule. `inserted` is asked only of lock nodes. New nodes
/// take ids from `ids`. A tree with no inserted lock is returned as is.
pub fn written_form(checked: &ENode, inserted: &dyn Fn(&ENode) -> bool, ids: &mut Ids) -> ENode {
    let mut w = checked.clone();
    go(&mut w, NONE, inserted, ids);
    w
}

/// [`written_form`] for the evaluator ([`crate::eval::Lowering`]): every lock
/// node at or above `limit`, the first id a row's rewrite allocates, is one
/// the row inserted (to-wait and to-deadline change a template lock in
/// place, keeping its id).
pub fn lower_member(checked: &ENode, limit: u32, ids: &mut Ids) -> ENode {
    written_form(checked, &|n| n.id >= limit, ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock(id: u32) -> ENode {
        ENode::new(
            id,
            Tag::Older,
            EBody::Lock(crate::tree::Lock::Older {
                kind: crate::tree::RelKind::Blocks,
                value: 144,
            }),
        )
    }

    #[test]
    fn site_names_only_inserted_locks() {
        let mut ids = Ids(100);
        let v = ENode::wrap(1, Tag::Verify, lock(50));
        let one = ENode::new(2, Tag::True, EBody::Empty);
        let tv = ENode::new(3, Tag::AndV, EBody::Children(vec![v, one]));
        let x = ENode::new(4, Tag::PkK, EBody::KeyArg { index: 0 });
        let zero = ENode::new(5, Tag::False, EBody::Empty);
        let n = ENode::new(6, Tag::AndOr, EBody::Children(vec![x, tv, zero]));
        assert_eq!(site(&n, &|l| l.id >= 50), Some(Site::AndN));
        assert_eq!(site(&n, &|l| l.id >= 60), None);
        let w = written_form(&n, &|l| l.id >= 50, &mut ids);
        assert_eq!(w.tag, Tag::AndV);
        assert_eq!(w.children()[0].tag, Tag::Verify);
        assert_eq!(w.children()[1].id, 50);
    }
}
