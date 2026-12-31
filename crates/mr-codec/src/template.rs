//! Template text → md1 [`Descriptor`] (plan D4).
//!
//! `mr` owns only a small `@j` lexer: it refuses a repeated `@j` before any
//! miniscript parse, with the spec's text (§4 step (4), §7 `create`; md-codec
//! would silently split it into two placeholders, and its round trip cannot
//! see that), refuses a hash fragment (§4, r45 M-2), computes the Liana xpub for `UNSPENDABLE(liana)` (md-codec
//! recognises the derived xpub, not the literal text), substitutes a concrete
//! key expression for each `@j`, and calls md-codec's public
//! [`md_codec::descriptor_route::descriptor_from_text`], which rebuilds the
//! md1 tree and self-checks it by round trip.
//!
//! **What this certifies is the template's *shape* only**: that md1 can
//! carry it, with md-codec's canonical placeholder numbering. Typing,
//! sanity and timelock mixing are not checked here (rust-miniscript's
//! descriptor parser accepts a height and a time `after()` on one path);
//! they are the row check's (M6, M9).
//!
//! Keys: `create` passes the real keys (M13a); keyless callers (`units
//! <template>`, the vectors, the tests) pass [`Keys::Synthetic`], md-cli's
//! `substitute_synthetic` pattern.

use std::collections::BTreeMap;
use std::str::FromStr;

use bitcoin::bip32::{ChildNumber, DerivationPath, Xpriv, Xpub};
use md_codec::Descriptor;
use md_codec::nums::{LIANA_UNSPENDABLE_MARKER, liana_unspendable_xpub};
use miniscript::descriptor::DescriptorPublicKey;

use crate::{Error, Network};

/// Where the lexer takes each `@j`'s key.
#[derive(Debug, Clone, Copy)]
pub enum Keys<'a> {
    /// A deterministic synthetic key per `@j` ([`synthetic_key`]).
    Synthetic,
    /// A key expression `[fingerprint/origin]xpub` per typed `@j` (no use
    /// site: the lexer appends `/<0;1>/*`).
    Given(&'a BTreeMap<u32, String>),
}

/// A template made into an md1 descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    /// The canonical md1 descriptor (stored numbering), keyed with the keys
    /// the lexer substituted (Fingerprints and Pubkeys TLVs).
    pub descriptor: Descriptor,
    /// Typed `@j` → stored `@i` (md-codec renumbers by first appearance, spec
    /// §4 "Placeholders out of first-appearance order").
    pub typed_to_stored: BTreeMap<u32, u8>,
    /// The network the keys were rendered for.
    pub network: Network,
}

/// The most keys a card holds (spec §3: a stored placeholder is "`@i` (0 …
/// 31, since m ≤ 32)"). A typed `@j` at or above it is refused by the lexer.
pub const MAX_KEYS: u32 = 32;

/// One `@j` occurrence in the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placeholder {
    j: u32,
    start: usize,
    end: usize,
}

/// The `@j` occurrences of `text`, in text order. A placeholder is `@`
/// followed by a decimal number without leading zeros (BIP 388 "KI") below
/// [`MAX_KEYS`], then
/// either nothing, `/**`, or `/<0;1>/*` (spec §4: every key's use site is
/// exactly `/<0;1>/*`). Anything else after `@j/` is refused.
fn lex(text: &str) -> Result<Vec<Placeholder>, Error> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'@' {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        let d0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let digits = &text[d0..i];
        if digits.is_empty() || (digits.len() > 1 && digits.starts_with('0')) {
            return Err(Error::PlaceholderSyntax(format!(
                "\"{}\" is not a placeholder @j (a number without leading zeros)",
                &text[start..i.min(text.len())]
            )));
        }
        // A number is shown bare only when it is one of 32 bits (at most
        // 10 digits); a longer run is quoted, so `mr` names it by its
        // character and leaves it out (errata E47, review M13a r6 r6-n-2).
        let parsed = digits.parse::<u32>().ok();
        let j = parsed.filter(|j| *j < MAX_KEYS).ok_or_else(|| {
            let what = if parsed.is_some() {
                format!("@{digits}")
            } else {
                format!("\"@{digits}\"")
            };
            Error::PlaceholderSyntax(format!(
                "{what} is out of range: a card holds at most {MAX_KEYS} keys, @0 … @{}",
                MAX_KEYS - 1
            ))
        })?;
        let rest = &text[i..];
        if let Some(suffix) = ["/<0;1>/*", "/**"].iter().find(|s| rest.starts_with(**s)) {
            i += suffix.len();
        } else if rest.starts_with('/') {
            return Err(Error::PlaceholderSyntax(format!(
                "@{j} has a use site other than /<0;1>/* (spec §4)"
            )));
        }
        out.push(Placeholder { j, start, end: i });
    }
    Ok(out)
}

/// Spec §4 step (4), §7 `create` (r44 M-1): a placeholder that occurs more
/// than once is refused before any miniscript parse, in `wsh()` and `tr()`
/// alike. The placeholder named is the first whose second occurrence comes
/// first in text order, with its count of occurrences.
fn check_repeated(places: &[Placeholder]) -> Result<(), Error> {
    let mut seen = BTreeMap::new();
    for p in places {
        if seen.insert(p.j, ()).is_some() {
            return Err(Error::RepeatedPlaceholder {
                index: p.j,
                count: places.iter().filter(|q| q.j == p.j).count(),
            });
        }
    }
    Ok(())
}

/// The four hash fragments (spec §4: `sha256`, `hash256`, `ripemd160`,
/// `hash160`), which md1 carries and `mr` defers.
pub const HASH_FRAGMENTS: [&str; 4] = ["sha256", "hash256", "ripemd160", "hash160"];

/// The first hash fragment of template (or descriptor) text, in text order:
/// a fragment name followed by `(`, at the start of the text or after `(`,
/// `,`, `{` or a wrapper's `:` (spec §4, r45 M-2).
pub fn hash_fragment_in_text(text: &str) -> Option<&'static str> {
    let b = text.as_bytes();
    let mut best: Option<(usize, &'static str)> = None;
    for name in HASH_FRAGMENTS {
        let pat = format!("{name}(");
        for (at, _) in text.match_indices(&pat) {
            let starts = at == 0 || matches!(b[at - 1], b'(' | b',' | b'{' | b':');
            if starts && best.is_none_or(|(b, _)| at < b) {
                best = Some((at, name));
            }
        }
    }
    best.map(|(_, name)| name)
}

/// The first hash fragment of an md1 tree in script order (`sha256`,
/// `hash256`, `ripemd160`, `hash160`; not md1's `RawPkH`), whatever the text
/// it was parsed from (spec §4, r45 M-2). `create`'s parse refuses a
/// template on it after the text scan (RB review M-3), and a card's decode
/// warns on it ([`crate::card::Warning::HashFragment`]).
pub fn hash_fragment_in_tree(n: &md_codec::tree::Node) -> Option<&'static str> {
    use md_codec::tag::Tag;
    use md_codec::tree::Body;
    match n.tag {
        Tag::Sha256 => return Some("sha256"),
        Tag::Hash256 => return Some("hash256"),
        Tag::Ripemd160 => return Some("ripemd160"),
        Tag::Hash160 => return Some("hash160"),
        _ => {}
    }
    match &n.body {
        Body::Children(c) | Body::Variable { children: c, .. } => {
            c.iter().find_map(hash_fragment_in_tree)
        }
        Body::Tr { tree: Some(t), .. } => hash_fragment_in_tree(t),
        _ => None,
    }
}

/// The synthetic key of typed `@j` (keyless callers): the key at
/// `m/Pr'/coin'/j'` of the BIP-32 master of the 32-byte seed `[j+1; 32]`
/// (j < [`MAX_KEYS`], so the byte never wraps; a larger j is refused with
/// [`Error::PlaceholderSyntax`]), as
/// `[fingerprint/Pr'/coin'/j']xpub`. *Default*: any distinct keys serve; this
/// choice is pinned so the vectors are reproducible by the Go port.
pub fn synthetic_key(j: u32, network: Network) -> Result<String, Error> {
    if j >= MAX_KEYS {
        return Err(Error::PlaceholderSyntax(format!(
            "@{j} is out of range: a card holds at most {MAX_KEYS} keys, @0 … @{}",
            MAX_KEYS - 1
        )));
    }
    let secp = bitcoin::secp256k1::Secp256k1::new();
    let seed = [j as u8 + 1; 32];
    let master = Xpriv::new_master(network.to_bitcoin(), &seed).expect("32-byte seed");
    let path = DerivationPath::from(vec![
        ChildNumber::from_hardened_idx(crate::layout::PURPOSE_NUMBER).expect("Pr < 2^31"),
        ChildNumber::from_hardened_idx(network.coin_type()).expect("coin"),
        ChildNumber::from_hardened_idx(j).expect("j < 2^31"),
    ]);
    let xprv = master
        .derive_priv(&secp, &path)
        .expect("hardened derivation");
    let xpub = Xpub::from_priv(&secp, &xprv);
    Ok(format!(
        "[{}/{}'/{}'/{}']{}",
        master.fingerprint(&secp),
        crate::layout::PURPOSE_NUMBER,
        network.coin_type(),
        j,
        xpub
    ))
}

/// The xpub of a key expression `[fp/path]xpub`.
fn xpub_of(key: &str) -> Result<Xpub, Error> {
    match DescriptorPublicKey::from_str(&format!("{key}/0/*")) {
        Ok(DescriptorPublicKey::XPub(x)) => Ok(x.xkey),
        _ => Err(Error::PlaceholderSyntax(format!(
            "\"{key}\" is not an extended key with an origin"
        ))),
    }
}

/// Refuses `UNSPENDABLE(liana)` anywhere but as the root `tr()`'s first
/// argument, structurally (md-cli's `validate_marker_position`, F-641).
fn check_marker_position(text: &str) -> Result<(), Error> {
    let tree = miniscript::expression::Tree::from_str(text)
        .map_err(|e| Error::TemplateShape(e.to_string()))?;
    let root = tree.root();
    let allowed = (root.name() == "tr")
        .then(|| root.first_child().map(|c| c.name_pos()))
        .flatten();
    let nodes: Vec<usize> = root
        .pre_order_iter()
        .filter(|n| {
            n.name() == "UNSPENDABLE"
                && n.n_children() == 1
                && n.first_child().map(|c| c.name()) == Some("liana")
        })
        .map(|n| n.name_pos())
        .collect();
    for (pos, _) in text.match_indices(LIANA_UNSPENDABLE_MARKER) {
        if !nodes.contains(&pos) || Some(pos) != allowed {
            return Err(Error::MarkerPosition);
        }
    }
    Ok(())
}

/// Template text → md1 descriptor (plan D4). Refuses, before any miniscript
/// parse, a repeated placeholder ([`Error::RepeatedPlaceholder`], spec §4
/// step (4)) and a hash fragment ([`Error::HashFragment`], spec §4, no
/// override); then a misplaced `UNSPENDABLE(liana)`, a `@j` with no key, and
/// any text md-codec cannot carry.
pub fn parse_template(text: &str, keys: Keys<'_>, network: Network) -> Result<Template, Error> {
    let text = text.trim();
    if text.contains('#') {
        return Err(Error::PlaceholderSyntax(
            "a template carries no checksum".into(),
        ));
    }
    let places = lex(text)?;
    check_repeated(&places)?;
    if let Some(fragment) = hash_fragment_in_text(text) {
        return Err(Error::HashFragment(fragment));
    }
    let mut key_of = BTreeMap::new();
    for p in &places {
        let k = match keys {
            Keys::Synthetic => synthetic_key(p.j, network)?,
            Keys::Given(m) => m.get(&p.j).cloned().ok_or(Error::MissingKey(p.j))?,
        };
        key_of.insert(p.j, k);
    }
    // Distinct keys (BIP 388): md-codec would merge two typed @j with one key
    // into one placeholder. Keys are compared by their public key.
    let mut by_key: BTreeMap<[u8; 33], u32> = BTreeMap::new();
    for (j, k) in &key_of {
        let pk = xpub_of(k)?.public_key.serialize();
        if let Some(first) = by_key.insert(pk, *j) {
            return Err(Error::DuplicateKey { first, second: *j });
        }
    }
    let marker_at = text.find(LIANA_UNSPENDABLE_MARKER);
    let liana = match marker_at {
        None => None,
        Some(at) => {
            // Leaf-key occurrences in tap-tree left-to-right order: every
            // placeholder after the internal key, in text order (the order of
            // rust-miniscript's `TapTree::leaves` and `iter_pk`; md-codec's
            // round trip recognises the key only by full byte equality, so a
            // wrong order is refused, never wrong).
            let mut pubkeys = Vec::new();
            for p in places.iter().filter(|p| p.start > at) {
                pubkeys.push(xpub_of(&key_of[&p.j])?.public_key.serialize());
            }
            Some(liana_unspendable_xpub(&pubkeys, network.to_bitcoin()))
        }
    };
    // Substitute, back to front so offsets stay valid.
    let mut out = text.to_owned();
    for p in places.iter().rev() {
        out.replace_range(p.start..p.end, &format!("{}/<0;1>/*", key_of[&p.j]));
    }
    if liana.is_some() {
        check_marker_position(&out)?;
        let xpub = liana.expect("liana");
        out = out.replacen(LIANA_UNSPENDABLE_MARKER, &format!("{xpub}/<0;1>/*"), 1);
    }
    let descriptor = md_codec::descriptor_route::descriptor_from_text(&out)
        .map_err(|e| Error::TemplateShape(e.to_string()))?;
    // The text scan above names the fragment in the lexer's terms; the parsed
    // tree is the authority, whatever the text's spelling (RB review M-3).
    if let Some(fragment) = hash_fragment_in_tree(&descriptor.tree) {
        return Err(Error::HashFragment(fragment));
    }
    // Typed → stored, by key.
    let mut typed_to_stored = BTreeMap::new();
    let pubkeys = descriptor.tlv.pubkeys.clone().unwrap_or_default();
    for (j, key) in &key_of {
        let x = xpub_of(key)?;
        let mut want = [0u8; 65];
        want[..32].copy_from_slice(x.chain_code.as_ref());
        want[32..].copy_from_slice(&x.public_key.serialize());
        let i = pubkeys
            .iter()
            .find(|(_, b)| b.key == want)
            .map(|(i, _)| *i)
            .ok_or_else(|| Error::TemplateShape(format!("key of @{j} not found after parsing")))?;
        typed_to_stored.insert(*j, i);
    }
    Ok(Template {
        descriptor,
        typed_to_stored,
        network,
    })
}
