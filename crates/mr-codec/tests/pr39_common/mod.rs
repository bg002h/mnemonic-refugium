//! Helpers for the spec PR 39 rows (§5a "Cheapest form of an added lock"
//! and "No bare `0` or `1` in any text `mr` writes", §9 Q46): a parser of
//! checked forms with the inserted locks marked `@older(v)` / `@after(v)`
//! (the spec harness's notation), rust-miniscript's verdict on a text, a
//! port of Coldcard EDGE 6.6.1X's operator and wrapper list, and the spec
//! review harness's corpus (`REVIEW-mr1-r147.md`, `REVIEW-mr1-r148.md`).
#![allow(dead_code)]

use std::str::FromStr;

use md_codec::tag::Tag;
use miniscript::bitcoin::secp256k1::{Keypair, Secp256k1, SecretKey};
use miniscript::bitcoin::{PublicKey, XOnlyPublicKey};
use miniscript::miniscript::types::{Base, Dissat, Input};
use miniscript::policy::Liftable;
use miniscript::{Descriptor, Miniscript, MiniscriptKey, ScriptContext, Segwitv0, Tap};
use mr_codec::tree::{AbsKind, AfterVal, AsWritten, EBody, ENode, Ids, Lock, RelKind, Renderer};

/// Ids at or above this mark a lock the row inserted.
pub const INSERTED: u32 = 1_000_000;

/// Whether `n` is a lock the row inserted (the corpus's `@` mark).
pub fn inserted(n: &ENode) -> bool {
    matches!(n.body, EBody::Lock(_)) && n.id >= INSERTED
}

// ---- a parser of miniscript bodies into md1-shaped working trees ----------

struct P<'a> {
    toks: Vec<&'a str>,
    i: usize,
    ids: u32,
    ins: u32,
}

fn tokens(t: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let b = t.as_bytes();
    let mut s = 0;
    for (i, c) in t.char_indices() {
        if matches!(c, '(' | ')' | ',' | ':' | '{' | '}') {
            if s < i {
                out.push(&t[s..i]);
            }
            out.push(&t[i..i + 1]);
            s = i + 1;
        }
    }
    if s < b.len() {
        out.push(&t[s..]);
    }
    out
}

/// Single capital letters are keys `A` = 0 … `Z` = 25.
fn key(t: &str) -> u8 {
    let c = t.as_bytes()[0];
    assert!(t.len() == 1 && c.is_ascii_uppercase(), "key {t}");
    c - b'A'
}

impl P<'_> {
    fn id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }
    fn peek(&self) -> &str {
        self.toks[self.i]
    }
    fn next(&mut self) -> String {
        self.i += 1;
        self.toks[self.i - 1].to_owned()
    }
    fn eat(&mut self, t: &str) {
        assert_eq!(self.next(), t, "at token {}", self.i);
    }
    fn node(&mut self, tag: Tag, kids: Vec<ENode>) -> ENode {
        let id = self.id();
        ENode::new(id, tag, EBody::Children(kids))
    }
    fn expr(&mut self) -> ENode {
        let w = self.next();
        if self.i < self.toks.len() && self.peek() == ":" {
            self.i += 1;
            let mut inner = self.expr();
            for ch in w.chars().rev() {
                inner = match ch {
                    't' => {
                        let one = ENode::new(self.id(), Tag::True, EBody::Empty);
                        self.node(Tag::AndV, vec![inner, one])
                    }
                    'l' => {
                        let zero = ENode::new(self.id(), Tag::False, EBody::Empty);
                        self.node(Tag::OrI, vec![zero, inner])
                    }
                    'u' => {
                        let zero = ENode::new(self.id(), Tag::False, EBody::Empty);
                        self.node(Tag::OrI, vec![inner, zero])
                    }
                    c => {
                        let tag = match c {
                            'a' => Tag::Alt,
                            's' => Tag::Swap,
                            'c' => Tag::Check,
                            'd' => Tag::DupIf,
                            'v' => Tag::Verify,
                            'j' => Tag::NonZero,
                            'n' => Tag::ZeroNotEqual,
                            _ => panic!("wrapper {c}"),
                        };
                        self.node(tag, vec![inner])
                    }
                };
            }
            return inner;
        }
        match w.as_str() {
            "0" => return ENode::new(self.id(), Tag::False, EBody::Empty),
            "1" => return ENode::new(self.id(), Tag::True, EBody::Empty),
            _ => {}
        }
        let ins = w.starts_with('@');
        let name = w.trim_start_matches('@').to_owned();
        self.eat("(");
        let n = match name.as_str() {
            "older" | "after" => {
                let v: u32 = self.next().parse().unwrap();
                let id = if ins {
                    self.ins += 1;
                    INSERTED + self.ins
                } else {
                    self.id()
                };
                let (tag, lock) = if name == "older" {
                    (
                        Tag::Older,
                        Lock::Older {
                            kind: RelKind::Blocks,
                            value: v as u16,
                        },
                    )
                } else {
                    (
                        Tag::After,
                        Lock::After {
                            kind: AbsKind::of_after(v),
                            val: AfterVal::Template { h: v, shift: 0 },
                        },
                    )
                };
                ENode::new(id, tag, EBody::Lock(lock))
            }
            "pk" | "pkh" | "pk_k" => {
                let k = key(&self.next());
                let tag = if name == "pkh" { Tag::PkH } else { Tag::PkK };
                ENode::new(self.id(), tag, EBody::KeyArg { index: k })
            }
            "multi" | "multi_a" | "sortedmulti" | "sortedmulti_a" => {
                let k: u8 = self.next().parse().unwrap();
                let mut indices = Vec::new();
                while self.peek() == "," {
                    self.i += 1;
                    indices.push(key(&self.next()));
                }
                let tag = match name.as_str() {
                    "multi" => Tag::Multi,
                    "multi_a" => Tag::MultiA,
                    "sortedmulti" => Tag::SortedMulti,
                    _ => Tag::SortedMultiA,
                };
                ENode::new(self.id(), tag, EBody::MultiKeys { k, indices })
            }
            "thresh" => {
                let k: u8 = self.next().parse().unwrap();
                let mut children = Vec::new();
                while self.peek() == "," {
                    self.i += 1;
                    children.push(self.expr());
                }
                ENode::new(self.id(), Tag::Thresh, EBody::Variable { k, children })
            }
            _ => {
                let mut kids = vec![self.expr()];
                while self.peek() == "," {
                    self.i += 1;
                    kids.push(self.expr());
                }
                let tag = match name.as_str() {
                    "and_v" => Tag::AndV,
                    "and_b" => Tag::AndB,
                    "andor" => Tag::AndOr,
                    "and_n" => {
                        let zero = ENode::new(self.id(), Tag::False, EBody::Empty);
                        kids.push(zero);
                        Tag::AndOr
                    }
                    "or_b" => Tag::OrB,
                    "or_c" => Tag::OrC,
                    "or_d" => Tag::OrD,
                    "or_i" => Tag::OrI,
                    other => panic!("fragment {other}"),
                };
                self.node(tag, kids)
            }
        };
        self.eat(")");
        // The legacy md1 shape `Check(PkK)` for `c:pk_k(K)` is the same
        // fragment as the bare tag; md1's `PkK` is already `c:pk_k`.
        n
    }
}

/// Parses a miniscript body (keys single capital letters, inserted locks
/// marked `@`) into a working tree under `wsh()` or a one-leaf `tr()`
/// (internal key `Z`).
pub fn parse(ctx: &str, text: &str) -> ENode {
    let toks = tokens(text);
    let mut p = P {
        toks,
        i: 0,
        ids: 0,
        ins: 0,
    };
    let body = p.expr();
    assert_eq!(p.i, p.toks.len(), "trailing tokens in {text}");
    // `c:pk_k(K)` parsed as `Check(PkK)`: md1's own `PkK` already is it.
    let body = collapse_check(body);
    let id = p.id();
    match ctx {
        "wsh" => ENode::new(id, Tag::Wsh, EBody::Children(vec![body])),
        "tr" => ENode::new(
            id,
            Tag::Tr,
            EBody::Tr {
                internal_key: md_codec::tree::InternalKey::Slot(25),
                tree: Some(Box::new(body)),
            },
        ),
        _ => panic!("ctx {ctx}"),
    }
}

fn collapse_check(mut n: ENode) -> ENode {
    if n.tag == Tag::Check
        && matches!(n.children().first(), Some(c) if c.tag == Tag::PkK && c.children().is_empty())
    {
        return n.children()[0].clone();
    }
    for c in n.children_mut() {
        *c = collapse_check(c.clone());
    }
    n
}

/// The body of a parsed tree as text (letter keys), as `mr` renders it.
pub fn body_text(root: &ENode) -> String {
    let key = |i: u8| ((b'A' + i) as char).to_string();
    let liana = || "L".to_owned();
    let full = Renderer {
        key: &key,
        liana: &liana,
        values: &AsWritten,
    }
    .render(root)
    .unwrap();
    strip_top(&full)
}

/// `wsh(X)` → `X`; `tr(Z,X)` → `X`.
pub fn strip_top(full: &str) -> String {
    if let Some(b) = full.strip_prefix("wsh(") {
        return b[..b.len() - 1].to_owned();
    }
    if let Some(b) = full.strip_prefix("tr(Z,") {
        return b[..b.len() - 1].to_owned();
    }
    full.to_owned()
}

// ---- rust-miniscript's verdict ---------------------------------------------

fn sk(c: char) -> SecretKey {
    SecretKey::from_slice(&[(c as u8 - b'A') + 1; 32]).unwrap()
}
fn epk(c: char) -> String {
    PublicKey::new(sk(c).public_key(&Secp256k1::new())).to_string()
}
fn xpk(c: char) -> String {
    let x: XOnlyPublicKey = Keypair::from_secret_key(&Secp256k1::new(), &sk(c))
        .x_only_public_key()
        .0;
    x.to_string()
}
fn subst(s: &str, tr: bool) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_uppercase() {
                if tr { xpk(c) } else { epk(c) }
            } else {
                c.to_string()
            }
        })
        .collect()
}
fn unhex(s: &str, tr: bool) -> String {
    let mut s = s.to_string();
    for c in 'A'..='Z' {
        s = s.replace(&(if tr { xpk(c) } else { epk(c) }), &c.to_string());
    }
    s
}

/// What rust-miniscript (the repo's pinned rev) says of a body: as the
/// spec harness's `rs/` checker reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// The type error, if it does not parse.
    pub error: Option<String>,
    /// Type letters (`Bdues`…).
    pub ty: String,
    /// Miniscript `sanity_check`.
    pub sane: bool,
    /// Descriptor (`wsh()` / `tr()`) `sanity_check`.
    pub dsane: bool,
    /// Script size in bytes.
    pub size: usize,
    /// Maximum satisfaction size.
    pub maxsat: i64,
    /// The lifted policy, normalized and sorted, keys as letters.
    pub lift: String,
}

impl Verdict {
    /// Typed and sane, as a Miniscript and as a Descriptor.
    pub fn ok(&self) -> bool {
        self.error.is_none() && self.sane && self.dsane
    }
}

fn tystr<Pk: MiniscriptKey, Ctx: ScriptContext>(m: &Miniscript<Pk, Ctx>) -> String {
    let t = m.ty;
    let mut s = String::new();
    s.push(match t.corr.base {
        Base::B => 'B',
        Base::K => 'K',
        Base::V => 'V',
        Base::W => 'W',
    });
    match t.corr.input {
        Input::Zero => s.push('z'),
        Input::One => s.push('o'),
        Input::OneNonZero => s.push_str("on"),
        Input::Any => {}
        Input::AnyNonZero => s.push('n'),
    }
    if t.corr.dissatisfiable {
        s.push('d')
    }
    if t.corr.unit {
        s.push('u')
    }
    match t.mall.dissat {
        Dissat::None => s.push('f'),
        Dissat::Unique => s.push('e'),
        Dissat::Unknown => {}
    }
    if t.mall.safe {
        s.push('s')
    }
    if t.mall.non_malleable {
        s.push('m')
    }
    s
}

fn run<Ctx: ScriptContext, Pk: miniscript::FromStrKey>(text: &str, tr: bool) -> Verdict {
    let t = subst(text, tr);
    match Miniscript::<Pk, Ctx>::from_str_insane(&t) {
        Err(e) => Verdict {
            error: Some(unhex(&e.to_string(), tr)),
            ty: String::new(),
            sane: false,
            dsane: false,
            size: 0,
            maxsat: 0,
            lift: String::new(),
        },
        Ok(m) => {
            let d = if tr {
                format!("tr({},{})", xpk('Z'), t)
            } else {
                format!("wsh({t})")
            };
            let dsane = Descriptor::<Pk>::from_str(&d).is_ok_and(|dd| dd.sanity_check().is_ok());
            Verdict {
                error: None,
                ty: tystr(&m),
                sane: m.sanity_check().is_ok(),
                dsane,
                size: m.script_size(),
                maxsat: m.max_satisfaction_size().map(|x| x as i64).unwrap_or(-1),
                lift: m
                    .lift()
                    .map(|p| unhex(&p.normalized().sorted().to_string(), tr))
                    .unwrap_or_else(|e| format!("lifterr {e}")),
            }
        }
    }
}

/// rust-miniscript's verdict on a body in `ctx` (`wsh` or `tr`).
pub fn verdict(ctx: &str, body: &str) -> Verdict {
    if ctx == "tr" {
        run::<Tap, XOnlyPublicKey>(body, true)
    } else {
        run::<Segwitv0, PublicKey>(body, false)
    }
}

// ---- Coldcard EDGE 6.6.1X's operator and wrapper list -----------------------

/// `shared/miniscript.py` L875-899 (tag `2026-08-31T1606-v6.6.1X`,
/// `RECON-mr1-no-bare-01.md` §1).
pub const CC_OPERATORS: [&str; 23] = [
    "pk_k",
    "pk_h",
    "older",
    "after",
    "sha256",
    "hash256",
    "ripemd160",
    "hash160",
    "andor",
    "and_v",
    "and_b",
    "and_n",
    "or_b",
    "or_c",
    "or_d",
    "or_i",
    "thresh",
    "multi",
    "sortedmulti",
    "multi_a",
    "sortedmulti_a",
    "pk",
    "pkh",
];

/// `WRAPPER_NAMES` (L1171-1172): `a s c t d v j n l u`.
pub const CC_WRAPPERS: &str = "asctdvjnlu";

/// Operators whose arguments are not fragments.
fn cc_leaf_args(op: &str) -> bool {
    matches!(
        op,
        "pk_k"
            | "pk_h"
            | "pk"
            | "pkh"
            | "older"
            | "after"
            | "sha256"
            | "hash256"
            | "ripemd160"
            | "hash160"
            | "multi"
            | "sortedmulti"
            | "multi_a"
            | "sortedmulti_a"
    )
}

/// Reads one fragment as Coldcard's `Miniscript.read_from` does (L174-192):
/// the text up to `(` is `[wrappers:]operator`, split on its one colon; a
/// token with no `(` (a bare `0` or `1`) is "Missing operator" or "Unknown
/// operator"; each wrapper letter must be in the wrapper list.
fn cc_fragment(s: &str, i: &mut usize) -> Result<(), String> {
    let b = s.as_bytes();
    let start = *i;
    while *i < b.len() && !matches!(b[*i], b'(' | b',' | b')') {
        *i += 1;
    }
    let head = &s[start..*i];
    if *i >= b.len() || b[*i] != b'(' {
        return Err(format!("Missing operator / Unknown operator '{head}'"));
    }
    let parts: Vec<&str> = head.split(':').collect();
    let (wrappers, op) = match parts[..] {
        [op] => ("", op),
        [w, op] => (w, op),
        _ => return Err(format!("too many values to unpack: {head}")),
    };
    if !CC_OPERATORS.contains(&op) {
        return Err(format!("Unknown operator '{op}'"));
    }
    if let Some(w) = wrappers.chars().find(|c| !CC_WRAPPERS.contains(*c)) {
        return Err(format!("Unknown wrapper {w}"));
    }
    *i += 1; // (
    let mut first = true;
    loop {
        if b.get(*i) == Some(&b')') {
            *i += 1;
            return Ok(());
        }
        if !first {
            if b.get(*i) != Some(&b',') {
                return Err(format!("expected , in {op}"));
            }
            *i += 1;
        }
        let leaf = cc_leaf_args(op) || (op == "thresh" && first);
        if leaf {
            let st = *i;
            while *i < b.len() && !matches!(b[*i], b',' | b')') {
                *i += 1;
            }
            if st == *i {
                return Err(format!("empty argument in {op}"));
            }
        } else {
            cc_fragment(s, i)?;
        }
        first = false;
    }
}

/// Whether Coldcard's grammar reads a miniscript body whole.
pub fn coldcard_body(body: &str) -> Result<(), String> {
    let mut i = 0;
    cc_fragment(body, &mut i)?;
    if i != body.len() {
        return Err(format!("trailing {:?}", &body[i..]));
    }
    Ok(())
}

/// Whether Coldcard's grammar reads every miniscript body of a descriptor or
/// BIP 388 policy text (`wsh(…)`, `sh(wsh(…))`, `tr(K,{…})` with each tap
/// leaf a body; `tr(K)` has none). Any other text fails (review N-5).
pub fn coldcard_text(text: &str) -> Result<(), String> {
    let t = text.split('#').next().unwrap();
    if let Some(b) = t.strip_prefix("sh(wsh(") {
        return coldcard_body(&b[..b.len() - 2]);
    }
    if let Some(b) = t.strip_prefix("wsh(") {
        return coldcard_body(&b[..b.len() - 1]);
    }
    if let Some(b) = t.strip_prefix("tr(") {
        let b = &b[..b.len() - 1];
        // The internal key runs to the first top-level comma.
        let Some(comma) = b.find(',') else {
            return Ok(());
        };
        let tree = &b[comma + 1..];
        for leaf in tap_leaves(tree) {
            coldcard_body(&leaf)?;
        }
        return Ok(());
    }
    // Review N-5: any other text (`sh(<miniscript>)`, `wpkh(…)`, a bare
    // body) is not one this check reads, so it fails rather than passing
    // silently.
    Err(format!("not a wsh(, sh(wsh( or tr( text: {t}"))
}

/// The leaves of a tap tree text `{a,{b,c}}` (or a single leaf).
fn tap_leaves(t: &str) -> Vec<String> {
    let t = t.trim();
    if !t.starts_with('{') {
        return vec![t.to_owned()];
    }
    let inner = &t[1..t.len() - 1];
    let mut depth = 0i32;
    for (i, c) in inner.char_indices() {
        match c {
            '(' | '{' => depth += 1,
            ')' | '}' => depth -= 1,
            ',' if depth == 0 => {
                let mut v = tap_leaves(&inner[..i]);
                v.extend(tap_leaves(&inner[i + 1..]));
                return v;
            }
            _ => {}
        }
    }
    panic!("tap tree {t}")
}

// ---- the spec review harness's corpus (corpus.py) ---------------------------

/// B-typed parent positions (`#` the unit).
pub const B_POS: [(&str, &str); 45] = [
    ("top", "#"),
    ("or_d.X", "or_d(#,pk(P))"),
    ("or_d.Z", "or_d(pk(P),#)"),
    ("or_c.X", "and_v(or_c(#,v:pk(P)),pk(Q))"),
    ("or_b.X", "or_b(#,a:pk(P))"),
    ("or_b.Z", "or_b(pk(P),a:#)"),
    ("thresh.X1", "thresh(2,#,s:pk(P),s:pk(Q))"),
    ("thresh.a:", "thresh(2,pk(P),s:pk(Q),a:#)"),
    ("thresh.s:", "thresh(2,pk(P),s:#,s:pk(Q))"),
    ("andor.X", "andor(#,pk(P),pk(Q))"),
    ("andor.Y", "andor(pk(P),#,pk(Q))"),
    ("andor.Z", "andor(pk(P),pk(Q),#)"),
    ("and_n.X", "and_n(#,pk(P))"),
    ("and_b.X", "and_b(#,a:pk(P))"),
    ("and_b.Y", "and_b(pk(P),a:#)"),
    ("and_v.X", "and_v(v:#,pk(P))"),
    ("and_v.Y", "and_v(v:pk(P),#)"),
    ("or_i.X", "or_i(#,pk(P))"),
    ("l:@or_d.Z", "or_d(pk(P),l:#)"),
    ("j:@or_d.Z", "or_d(pk(P),j:#)"),
    ("or_i@or_d.X", "or_d(or_i(#,pk(P)),pk(Q))"),
    ("u:@or_d.X", "or_d(u:#,pk(P))"),
    ("and_n.Y@top", "and_n(pk(P),#)"),
    ("and_n.Y@or_d.X", "or_d(and_n(pk(P),#),pk(Q))"),
    ("and_n.Y@thresh", "thresh(2,and_n(pk(P),#),s:pk(Q),s:pk(R))"),
    ("and_n.Y@andor.X", "andor(and_n(pk(P),#),pk(Q),pk(R))"),
    ("l:@or_b.X", "or_b(l:#,a:pk(P))"),
    ("al:@or_b.Z", "or_b(pk(P),al:#)"),
    ("u:@or_b.X", "or_b(u:#,a:pk(P))"),
    ("l:@thresh", "thresh(2,l:#,s:pk(P),s:pk(Q))"),
    ("or_i@or_b.X", "or_b(or_i(pk(P),#),a:pk(Q))"),
    ("andor.Z@or_d.X", "or_d(andor(pk(P),pk(Q),#),pk(R))"),
    ("andor.Y@or_d.X", "or_d(andor(pk(P),#,pk(Q)),pk(R))"),
    ("or_d.Z@or_d.X", "or_d(or_d(pk(P),#),pk(Q))"),
    ("and_b.X@or_d.X", "or_d(and_b(#,a:pk(P)),pk(Q))"),
    ("and_b.Y@or_b", "or_b(and_b(pk(P),a:#),a:pk(Q))"),
    ("n:@or_b.X", "or_b(n:#,a:pk(P))"),
    ("s:@or_b.Z", "or_b(pk(P),s:#)"),
    ("n:@top", "n:#"),
    ("n:@or_d.X", "or_d(n:#,pk(P))"),
    ("j:@or_b.X", "or_b(j:#,a:pk(P))"),
    ("or_d.Z@thresh.s", "thresh(2,pk(P),s:or_d(pk(Q),#),s:pk(R))"),
    ("andor.Y@or_b", "or_b(andor(pk(P),#,pk(Q)),a:pk(R))"),
    (
        "or_d.Z@and_b@or_d.X",
        "or_d(and_b(pk(P),a:or_d(pk(Q),#)),pk(R))",
    ),
    ("and_n.Y@and_n.Y", "and_n(pk(P),and_n(pk(Q),#))"),
];

/// V-typed parent positions.
pub const V_POS: [(&str, &str); 6] = [
    ("t:top", "t:#"),
    ("and_v.X", "and_v(#,pk(P))"),
    ("or_c.Z", "and_v(or_c(pk(P),#),pk(Q))"),
    ("andor.Y(V)", "and_v(andor(pk(P),#,v:pk(Q)),pk(R))"),
    ("andor.Z(V)", "and_v(andor(pk(P),v:pk(Q),#),pk(R))"),
    ("or_i(V)", "and_v(or_i(#,v:pk(P)),pk(Q))"),
];

pub const WSH_X: [&str; 12] = [
    "pk(A)",
    "pkh(A)",
    "multi(2,A,B,C)",
    "thresh(2,pk(A),s:pk(B),s:pk(C))",
    "and_b(pk(A),s:pk(B))",
    "n:pk(A)",
    "or_d(pk(A),pk(B))",
    "andor(pk(A),pk(B),pk(C))",
    "and_n(pk(A),pk(B))",
    "multi(1,A,B)",
    "or_b(pk(A),s:pk(B))",
    "c:pk_k(A)",
];
pub const TR_X: [&str; 10] = [
    "pk(A)",
    "pkh(A)",
    "multi_a(2,A,B,C)",
    "thresh(2,pk(A),s:pk(B),s:pk(C))",
    "and_b(pk(A),s:pk(B))",
    "n:pk(A)",
    "or_d(pk(A),pk(B))",
    "andor(pk(A),pk(B),pk(C))",
    "and_n(pk(A),pk(B))",
    "multi_a(1,A,B)",
];
pub const V_UNITS: [&str; 8] = [
    "and_v(v:pk(A),older(4032))",
    "and_v(v:pkh(A),after(1400000))",
    "and_v(v:multi(2,A,B,C),older(4032))",
    "thresh(2,pk(A),s:pk(B),sln:older(4032))",
    "and_v(v:pk(A),pk(B))",
    "j:and_v(v:pk(A),pk(B))",
    "and_v(v:pk(A),multi(2,B,C,D))",
    "or_i(pk(A),pk(B))",
];
pub const V_UNITS_TR: [&str; 6] = [
    "and_v(v:pk(A),older(4032))",
    "and_v(v:multi_a(2,A,B,C),older(4032))",
    "and_v(v:pk(A),pk(B))",
    "thresh(2,pk(A),s:pk(B),sln:older(4032))",
    "and_v(v:pk(A),multi_a(2,B,C,D))",
    "or_i(pk(A),pk(B))",
];

/// The composites: nested sites, mirrored `or_i` pairs, removals, `v:`/`n:`
/// over an `and_v` site and the §5a vectors (corpus.py's list).
pub const COMPOSITES: [(&str, &str); 52] = [
    (
        "wsh",
        "or_d(or_i(andor(pk(A),tv:@older(144),and_v(v:pk(W),n:older(9))),andor(pk(C),tv:@older(288),pk(D))),pk(Q))",
    ),
    (
        "wsh",
        "or_d(or_i(andor(pk(C),tv:@older(288),pk(D)),andor(pk(A),tv:@older(144),and_v(v:pk(W),n:older(9)))),pk(Q))",
    ),
    (
        "wsh",
        "thresh(2,and_n(pk(A),tv:@older(144)),s:pk(P),s:pk(Q))",
    ),
    ("wsh", "and_n(multi(2,A,B,C),tv:@older(144))"),
    ("tr", "and_n(multi_a(2,A,B,C),tv:@older(144))"),
    (
        "wsh",
        "or_d(andor(pk(A),tv:@older(144),pk(W)),and_n(pk(H),tv:@after(1325536)))",
    ),
    (
        "wsh",
        "andor(and_n(pk(A),tv:@older(144)),pk(P),and_n(pkh(H),tv:@after(1325536)))",
    ),
    (
        "tr",
        "andor(and_n(multi_a(2,A,B,C),tv:@older(144)),pk(P),and_n(pk(H),tv:@after(1325536)))",
    ),
    (
        "wsh",
        "andor(pk(K),tv:@older(3),and_v(v:pkh(H),after(1325536)))",
    ),
    (
        "wsh",
        "and_n(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288))",
    ),
    (
        "tr",
        "and_n(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288))",
    ),
    (
        "wsh",
        "and_v(v:@older(288),andor(pk(A),tv:@older(144),pk(B)))",
    ),
    (
        "wsh",
        "or_d(and_n(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288)),pk(C))",
    ),
    (
        "wsh",
        "andor(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288),pk(C))",
    ),
    (
        "wsh",
        "or_d(andor(andor(pk(A),tv:@older(144),pk(B)),tv:@older(288),pk(C)),pk(D))",
    ),
    (
        "wsh",
        "and_n(or_d(pk(A),and_n(pk(B),tv:@older(144))),tv:@older(288))",
    ),
    (
        "wsh",
        "or_i(and_n(pk(A),tv:@older(144)),and_n(pk(B),tv:@older(288)))",
    ),
    (
        "wsh",
        "or_i(and_n(pk(B),tv:@older(288)),and_n(pk(A),tv:@older(144)))",
    ),
    (
        "wsh",
        "or_b(or_i(and_n(pk(A),tv:@older(144)),and_n(pk(B),tv:@older(288))),a:pk(C))",
    ),
    ("wsh", "or_d(pk(O),and_n(pk(H),tv:@after(1325536)))"),
    (
        "wsh",
        "or_d(pk(O),and_v(v:@after(1325536),and_v(v:pk(H),pk(G))))",
    ),
    (
        "wsh",
        "or_d(and_n(pk(P),andor(pk(A),tv:@older(144),pk(B))),pk(Q))",
    ),
    (
        "wsh",
        "and_n(pk(P),andor(pk(A),tv:@older(144),and_v(v:pk(B),pk(C))))",
    ),
    ("wsh", "or_d(and_n(pk(P),and_v(v:@older(144),pk(A))),pk(Q))"),
    (
        "wsh",
        "or_d(and_n(pk(P),and_n(pk(A),tv:@older(144))),pk(Q))",
    ),
    (
        "wsh",
        "thresh(2,pk(P),s:and_n(pk(Q),and_n(pk(A),tv:@older(144))),s:pk(R))",
    ),
    ("wsh", "and_n(multi(2,A,B,C),tv:@older(144))"),
    ("wsh", "or_b(and_n(pk(A),tv:@older(144)),a:pk(P))"),
    (
        "wsh",
        "or_d(andor(andor(pk(A),tv:@older(144),pk(B)),pk(X),pk(C)),pk(D))",
    ),
    (
        "wsh",
        "or_d(or_d(andor(pk(A),tv:@older(144),pk(B)),pk(C)),pk(D))",
    ),
    ("wsh", "and_n(pk(A),tv:@older(144))"),
    ("wsh", "or_d(and_n(pk(A),tv:@older(144)),pk(D))"),
    (
        "wsh",
        "thresh(2,and_n(pk(A),tv:@older(144)),s:pk(B),s:pk(C))",
    ),
    ("tr", "and_n(pk(A),tv:@older(144))"),
    ("wsh", "and_n(pkh(A),tv:@after(1325536))"),
    ("wsh", "or_b(pk(P),a:and_n(pkh(A),tv:@after(1325536)))"),
    ("wsh", "and_v(v:and_v(v:@older(144),pk(A)),pk(B))"),
    ("wsh", "n:and_v(v:@older(144),pk(A))"),
    ("wsh", "or_d(pk(B),n:and_v(v:@older(144),pk(A)))"),
    ("wsh", "or_d(and_n(pk(A),and_v(v:@older(144),pk(B))),pk(D))"),
    ("tr", "or_d(and_n(pk(A),and_v(v:@older(144),pk(B))),pk(D))"),
    (
        "wsh",
        "or_d(andor(pk(P),and_n(pk(A),tv:@older(144)),pk(Q)),pk(R))",
    ),
    (
        "tr",
        "or_d(andor(pk(P),and_n(pk(A),tv:@older(144)),pk(Q)),pk(R))",
    ),
    (
        "wsh",
        "or_d(pk(A),and_v(v:@older(144),and_v(v:pk(B),pk(C))))",
    ),
    (
        "tr",
        "or_d(pk(A),and_v(v:@older(144),and_v(v:pk(B),pk(C))))",
    ),
    (
        "tr",
        "andor(pk(K),tv:@older(3),and_v(v:pk(H),after(1325536)))",
    ),
    (
        "tr",
        "thresh(2,and_n(pk(A),tv:@older(144)),s:pk(P),s:pk(Q))",
    ),
    ("tr", "or_b(and_n(pk(A),tv:@older(144)),a:pk(P))"),
    (
        "tr",
        "or_d(or_d(andor(pk(A),tv:@older(144),pk(B)),pk(C)),pk(D))",
    ),
    (
        "wsh",
        "thresh(2,pk(P),s:and_n(pk(A),tv:@older(144)),s:or_d(pk(Q),and_n(pk(B),tv:@older(288))))",
    ),
    (
        "wsh",
        "thresh(3,and_n(pk(A),tv:@older(144)),s:pk(P),s:and_n(pk(B),tv:@older(288)),sdv:@older(9))",
    ),
    (
        "wsh",
        "and_v(v:@older(288),and_v(v:@older(144),and_v(v:pk(B),pk(C))))",
    ),
];

/// One corpus member: its context, site, unit, lock, position and checked
/// body (the inserted locks marked `@`).
#[derive(Debug, Clone)]
pub struct Case {
    pub ctx: &'static str,
    pub site: &'static str,
    pub unit: String,
    pub lock: &'static str,
    pub pos: &'static str,
    pub checked: String,
}

/// The corpus: sites A (the `or_d` X), B (`and_n`), C (the `or_c` X) and V
/// (`and_v`) × units × positions × `wsh`/`tr` × `older`/`after`, then the
/// composites.
pub fn corpus() -> Vec<Case> {
    let mut out = Vec::new();
    for lock in ["older(144)", "after(1325536)"] {
        let l = format!("@{lock}");
        let ctxs: [(&str, &[&str], &[&str]); 2] =
            [("wsh", &WSH_X, &V_UNITS), ("tr", &TR_X, &V_UNITS_TR)];
        for (ctx, xs, vu) in ctxs {
            for x in xs {
                let zs: &[&str] = if ctx == "wsh" {
                    &["pk(W)", "and_v(v:pkh(H),after(1325536))"]
                } else {
                    &["pk(W)"]
                };
                for z in zs {
                    for (pn, p) in B_POS {
                        out.push(Case {
                            ctx,
                            site: "A",
                            unit: (*x).into(),
                            lock,
                            pos: pn,
                            checked: p.replace('#', &format!("andor({x},tv:{l},{z})")),
                        });
                    }
                }
                for (pn, p) in B_POS {
                    out.push(Case {
                        ctx,
                        site: "B",
                        unit: (*x).into(),
                        lock,
                        pos: pn,
                        checked: p.replace('#', &format!("and_n({x},tv:{l})")),
                    });
                }
                for (pn, p) in V_POS {
                    out.push(Case {
                        ctx,
                        site: "C",
                        unit: (*x).into(),
                        lock,
                        pos: pn,
                        checked: p.replace('#', &format!("andor({x},v:{l},v:pk(W))")),
                    });
                }
            }
            for x in vu.iter().chain(xs.iter()) {
                for (pn, p) in B_POS {
                    out.push(Case {
                        ctx,
                        site: "V",
                        unit: (*x).into(),
                        lock,
                        pos: pn,
                        checked: p.replace('#', &format!("and_v(v:{l},{x})")),
                    });
                }
            }
        }
    }
    for (ctx, t) in COMPOSITES {
        out.push(Case {
            ctx,
            site: "COMP",
            unit: "-".into(),
            lock: "-",
            pos: "-",
            checked: t.into(),
        });
    }
    out
}

/// The written form of a checked body, as `mr` lowers it.
pub fn lower_body(ctx: &str, checked: &str) -> String {
    let tree = parse(ctx, checked);
    let mut ids = Ids(2_000_000);
    let w = mr_codec::lower::written_form(&tree, &inserted, &mut ids);
    body_text(&w)
}

/// A checked body without its `@` marks.
pub fn unmarked(checked: &str) -> String {
    checked.replace('@', "")
}
