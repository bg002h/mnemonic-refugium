//! Rendering a member (plan D11): descriptors, addresses, the BIP 388
//! policy and the member's own md1 descriptor with dropped keys renumbered.
//!
//! **Every verb renders a member through [`render_member`].** md-codec's
//! `derive_address` and `to_miniscript_descriptor*` are reusable except for a
//! `tr()` member with an `UNSPENDABLE(liana)` internal key: they recompute the
//! Liana xpub over the member's own leaves and derive it along the hard-coded
//! `/0` and `/1` (md-codec's private `build_liana_internal_key`), which for a
//! member with c ≥ 2, or with a leaf removed, gives a well-formed, wrong
//! address. The spec (§4): "`mr` takes the xpub from
//! `liana_unspendable_xpub` and derives `/c/*` and `/c+1/*` itself". So
//! `render_member` takes md-codec's conversion and replaces its internal key
//! with the xpub computed **once, over the template as written**, derived
//! along the member's own chain. No other module of `mr` calls md-codec's
//! conversion or address derivation (pinned by a source scan test).

use bitcoin::bip32::{ChildNumber, DerivationPath, Fingerprint, Xpub};
use md_codec::Descriptor;
use md_codec::origin_path::PathDeclPaths;
use md_codec::tree::{Body, InternalKey, Node};
use md_codec::use_site_path::{Alternative, UseSitePath};
use miniscript::descriptor::{
    Descriptor as MsDescriptor, DescriptorPublicKey, DescriptorXKey, Wildcard,
};

use crate::eval::Member;
use crate::tree::{AsWritten, Ids, Renderer, from_md1};
use crate::{Error, Network};

/// The use site `/<c;c+1>/*` of member chain c.
pub fn member_use_site(c: u32) -> UseSitePath {
    UseSitePath {
        multipath: Some(vec![
            Alternative {
                hardened: false,
                value: c,
            },
            Alternative {
                hardened: false,
                value: c + 1,
            },
        ]),
        wildcard_hardened: false,
    }
}

/// The leaf-key occurrences of a `tr()` tree, in tap-tree left-to-right
/// order and each leaf's pre-order (md-codec's `collect_leaf_pubkeys` order),
/// as placeholder indices.
fn leaf_key_occurrences(n: &Node, out: &mut Vec<u8>) {
    match &n.body {
        Body::KeyArg { index } => out.push(*index),
        Body::MultiKeys { indices, .. } => out.extend(indices),
        Body::Children(c) | Body::Variable { children: c, .. } => {
            c.iter().for_each(|x| leaf_key_occurrences(x, out))
        }
        _ => {}
    }
}

/// The `UNSPENDABLE(liana)` xpub of a template, computed once over the
/// leaf-key occurrences of the template **as written** (spec §4, §5a "Keys a
/// slot drops"): `None` when the template's internal key is not Liana's.
/// Needs every leaf key's Pubkeys TLV entry.
pub fn template_liana_xpub(template: &Descriptor, network: Network) -> Result<Option<Xpub>, Error> {
    let Body::Tr {
        internal_key: InternalKey::LianaUnspendable,
        tree,
    } = &template.tree.body
    else {
        return Ok(None);
    };
    let mut occ = Vec::new();
    if let Some(t) = tree {
        leaf_key_occurrences(t, &mut occ);
    }
    let pubkeys = template.tlv.pubkeys.as_deref().unwrap_or(&[]);
    let mut leaf = Vec::with_capacity(occ.len());
    for i in occ {
        let bytes = pubkeys
            .iter()
            .find(|(k, _)| *k == i)
            .map(|(_, b)| b)
            .ok_or(Error::Md(format!("missing pubkey for @{i}")))?;
        let mut pk = [0u8; 33];
        pk.copy_from_slice(&bytes[32..]);
        leaf.push(pk);
    }
    Ok(Some(md_codec::nums::liana_unspendable_xpub(
        &leaf,
        network.to_bitcoin(),
    )))
}

/// A rendered member: its receive and change descriptors (split-chain, spec
/// §7 `member`: "`--as descriptor` gives split-chain, checksummed
/// descriptors").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedMember {
    /// The chain c.
    pub chain: u32,
    /// The receive descriptor, keys at `/c/*`.
    pub receive: MsDescriptor<DescriptorPublicKey>,
    /// The change descriptor, keys at `/c+1/*`.
    pub change: MsDescriptor<DescriptorPublicKey>,
    /// The network.
    pub network: Network,
}

impl RenderedMember {
    /// The two checksummed descriptors, receive then change.
    pub fn split_chain(&self) -> [String; 2] {
        [self.receive.to_string(), self.change.to_string()]
    }

    /// The address at `index` on the receive (or change) chain.
    pub fn address(&self, change: bool, index: u32) -> Result<bitcoin::Address, Error> {
        let d = if change { &self.change } else { &self.receive };
        d.derive_at_index(index)
            .map_err(|e| Error::MemberRender(e.to_string()))?
            .address(self.network.to_bitcoin())
            .map_err(|e| Error::MemberRender(e.to_string()))
    }
}

/// The member's md1 tree, or the refusal every output route gives: an
/// invalid member ([`Error::InvalidMember`]; spec §5: "hand-out verbs refuse
/// it", and it has no script to render) and a key-path-only `tr()` whose
/// internal key is unspendable, NUMS or `UNSPENDABLE(liana)`
/// ([`Error::UnspendableKeyPathOnly`]; it has no spending path, so funds sent
/// to it are burned). The evaluator still returns both kinds of member; the
/// row check that refuses them is M9's.
pub fn renderable_tree(member: &Member) -> Result<&Node, Error> {
    let tree = member.tree()?;
    if let Body::Tr {
        internal_key: InternalKey::NumsPoint | InternalKey::LianaUnspendable,
        tree: None,
    } = &tree.body
    {
        return Err(Error::UnspendableKeyPathOnly {
            epoch: member.epoch,
            slot: member.slot,
        });
    }
    Ok(tree)
}

/// The one route from a member to descriptors and addresses (plan D11).
///
/// `template` is the card's template **fully keyed** (every `@N` has its
/// Pubkeys TLV entry; seating (a0) fills it, M10a) in the card's stored
/// numbering; `member` is the evaluator's member of that template. md-codec
/// refuses to derive with any `@N` unkeyed (`MissingPubkey`). Refuses what
/// [`renderable_tree`] refuses.
///
/// **The xpubs in these descriptors are derivation-correct but not for signer
/// registration.** A Pubkeys TLV entry carries only the 33-byte key and the
/// chain code, so each card xpub is serialised as md-codec assembles it:
/// depth and child number from its origin, **parent fingerprint 0**. Every
/// address, script and derivation is right, and Core imports the
/// descriptors, but a signer that compares whole serialised xpubs (Ledger,
/// BitBox02) does not recognise such a key as its own. Registration goes
/// through [`bip388_policy`] with the seated xpubs.
pub fn render_member(
    template: &Descriptor,
    member: &Member,
    network: Network,
) -> Result<RenderedMember, Error> {
    let c = member.chain;
    let mut d = template.clone();
    d.tree = renderable_tree(member)?.clone();
    d.use_site_path = member_use_site(c);
    let liana = template_liana_xpub(template, network)?;
    let is_liana = matches!(
        member.tree()?.body,
        Body::Tr {
            internal_key: InternalKey::LianaUnspendable,
            ..
        }
    );
    let mut out = Vec::with_capacity(2);
    for alt in 0..2u32 {
        let ms = md_codec::to_miniscript::to_miniscript_descriptor_with_network(
            &d,
            alt,
            network.to_bitcoin(),
        )
        .map_err(|e| Error::Md(e.to_string()))?;
        let ms = match (is_liana, &ms, liana) {
            (true, MsDescriptor::Tr(tr), Some(xpub)) => {
                let key = DescriptorPublicKey::XPub(DescriptorXKey {
                    origin: None,
                    xkey: xpub,
                    derivation_path: DerivationPath::from(vec![ChildNumber::Normal {
                        index: c + alt,
                    }]),
                    wildcard: Wildcard::Unhardened,
                });
                MsDescriptor::new_tr(key, tr.tap_tree().cloned())
                    .map_err(|e| Error::MemberRender(e.to_string()))?
            }
            (true, _, _) => {
                return Err(Error::MemberRender(
                    "a Liana internal key outside a tr() template".into(),
                ));
            }
            (false, _, _) => ms,
        };
        out.push(ms);
    }
    let change = out.pop().expect("change");
    let receive = out.pop().expect("receive");
    Ok(RenderedMember {
        chain: c,
        receive,
        change,
        network,
    })
}

/// One entry of the map from a member's placeholder to the card's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyKey {
    /// The card's stored `@i`.
    Card(u8),
    /// The `UNSPENDABLE(liana)` internal key.
    Liana,
}

/// The member's placeholders in first-appearance order (md-codec's canonical
/// walk), as card indices.
fn first_appearance(tree: &Node) -> Vec<u8> {
    let mut ids = Ids(0);
    let e = from_md1(tree, &mut ids).expect("a member tree converts");
    let mut out = Vec::new();
    e.key_order(&mut out);
    out
}

fn remap(n: &mut Node, perm: &dyn Fn(u8) -> u8) {
    match &mut n.body {
        Body::KeyArg { index } => *index = perm(*index),
        Body::MultiKeys { indices, .. } => indices.iter_mut().for_each(|i| *i = perm(*i)),
        Body::Tr { internal_key, tree } => {
            if let InternalKey::Slot(i) = internal_key {
                *internal_key = InternalKey::Slot(perm(*i));
            }
            if let Some(t) = tree {
                remap(t, perm);
            }
        }
        Body::Children(c) | Body::Variable { children: c, .. } => {
            c.iter_mut().for_each(|x| remap(x, perm))
        }
        _ => {}
    }
}

/// The member as its own md1 descriptor: the card's keys a row dropped are
/// removed and the rest renumbered by first appearance, as BIP 388 requires
/// and md does (spec §5a "Keys a slot drops"); use site `/<c;c+1>/*`.
/// Returns it with the map from the member's `@i` (position) to the card's
/// stored `@i`. Refuses what [`renderable_tree`] refuses.
pub fn renumber_member(
    template: &Descriptor,
    member: &Member,
) -> Result<(Descriptor, Vec<u8>), Error> {
    let member_tree = renderable_tree(member)?;
    let order = first_appearance(member_tree);
    let pos = |i: u8| order.iter().position(|x| *x == i).expect("used key") as u8;
    let mut tree = member_tree.clone();
    remap(&mut tree, &pos);
    let n = order.len() as u8;
    let remap_tlv = |v: &Option<Vec<(u8, [u8; 4])>>| {
        v.as_ref().map(|v| {
            let mut out: Vec<(u8, [u8; 4])> = v
                .iter()
                .filter(|(i, _)| order.contains(i))
                .map(|(i, b)| (pos(*i), *b))
                .collect();
            out.sort_by_key(|(i, _)| *i);
            out
        })
    };
    let fingerprints = remap_tlv(&template.tlv.fingerprints);
    let pubkeys = template.tlv.pubkeys.as_ref().map(|v| {
        let mut out: Vec<(u8, [u8; 65])> = v
            .iter()
            .filter(|(i, _)| order.contains(i))
            .map(|(i, b)| (pos(*i), *b))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        out
    });
    let origin_path_overrides = template.tlv.origin_path_overrides.as_ref().map(|v| {
        let mut out: Vec<_> = v
            .iter()
            .filter(|(i, _)| order.contains(i))
            .map(|(i, p)| (pos(*i), p.clone()))
            .collect();
        out.sort_by_key(|(i, _)| *i);
        out
    });
    let paths = match &template.path_decl.paths {
        PathDeclPaths::Shared(p) => PathDeclPaths::Shared(p.clone()),
        PathDeclPaths::Divergent(v) => {
            PathDeclPaths::Divergent(order.iter().map(|i| v[*i as usize].clone()).collect())
        }
    };
    let mut d = template.clone();
    d.n = n;
    d.path_decl.n = n;
    d.path_decl.paths = paths;
    d.tree = tree;
    d.use_site_path = member_use_site(member.chain);
    d.tlv.fingerprints = fingerprints;
    d.tlv.pubkeys = pubkeys;
    d.tlv.origin_path_overrides = origin_path_overrides;
    Ok((d, order))
}

/// The printed map from the member's `@i` to the card's stored `@i`, one line
/// per key, then one line per dropped key (*default* wording, spec §5a:
/// "prints the map from the member's `@i` to the card's stored `@i`").
pub fn format_key_map(map: &[PolicyKey], card_keys: u8) -> String {
    let mut lines: Vec<String> = map
        .iter()
        .enumerate()
        .map(|(m, k)| match k {
            PolicyKey::Card(c) => format!("member @{m} = card @{c}"),
            PolicyKey::Liana => format!("member @{m} = UNSPENDABLE(liana)"),
        })
        .collect();
    for c in 0..card_keys {
        if !map.contains(&PolicyKey::Card(c)) {
            lines.push(format!("card @{c} is dropped by this row"));
        }
    }
    lines.join("\n")
}

/// The member as an md1 descriptor (`member --as md1`). md1 refuses the
/// `UNSPENDABLE(liana)` key on any use site but `<0;1>`, so only member
/// (0, 0) of such a template has one (spec §4). Refuses what
/// [`renderable_tree`] refuses.
pub fn member_md1(template: &Descriptor, member: &Member) -> Result<(Descriptor, Vec<u8>), Error> {
    if member.chain != 0
        && matches!(
            renderable_tree(member)?.body,
            Body::Tr {
                internal_key: InternalKey::LianaUnspendable,
                ..
            }
        )
    {
        return Err(Error::LianaMd1OnlyAtOrigin);
    }
    renumber_member(template, member)
}

/// A BIP 388 wallet policy: a descriptor template with `@i/<c;c+1>/*` key
/// placeholders and the key information vector (bip-0388 "Key information
/// vector": an optional `[fingerprint/path]` origin and an xpub).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bip388Policy {
    /// The descriptor template.
    template: String,
    /// The key information vector, `@0` first.
    keys: Vec<String>,
    /// For each policy `@i`, the card key (or the Liana key) it is.
    map: Vec<PolicyKey>,
    /// Whether [`Bip388Policy::for_registration`] gives the policy: no
    /// disputed seat, and at least one carried seat that counts.
    registrable: bool,
    /// The carried card keys (stored `@i`, ascending) given no seed or
    /// plate: **card-only** seats, carried as foreign keys (spec §7
    /// `member`). Ledger (`register_wallet.c`: a key is internal only with
    /// `has_key_origin`, the master fingerprint, and the whole
    /// `serialized_extended_pubkey_t` equal) and BitBox02 (`is_our_key`:
    /// root fingerprint and `Xpub::serialize`) take such a key as another
    /// participant's and register the policy on a device whose own seat it
    /// carries.
    card_only: Vec<u8>,
    /// Every card key's seat, in stored order.
    seats: Vec<PolicySeat>,
    /// The card keys (stored `@i`, ascending) the member uses whose seated
    /// mk1 plate carries another fingerprint than the card declares (a
    /// recovery verb seats it by origin path with a loud warning, spec §4):
    /// neither fingerprint is known to be the signer's, so the policy is
    /// display-only (each [`Seat::disputed`] the member uses).
    disputed: Vec<u8>,
    /// Each seat's letter, when known ([`Bip388Policy::with_letters`]).
    letters: Vec<u8>,
}

impl Bip388Policy {
    /// The descriptor template and key information vector **for a signer**
    /// (spec §7 `member`: "Registrability is decided per signing device").
    /// Refuses a policy with a disputed seat
    /// ([`Error::NotRegistrableFingerprint`], errata E29 §3), then one in
    /// which **no** carried seat counts ([`Error::NotRegistrable`], naming
    /// the card-only seats, the seated ones with no fingerprint, and the
    /// dropped seats that were seeded or plated). This is the only way to
    /// the policy text meant for registration.
    pub fn for_registration(&self) -> Result<(&str, &[String]), Error> {
        if !self.disputed.is_empty() {
            return Err(Error::NotRegistrableFingerprint {
                seats: self.disputed.clone(),
            });
        }
        if !self.seats.iter().any(|s| s.counts) {
            let pick = |f: &dyn Fn(&PolicySeat) -> bool| -> Vec<u8> {
                self.seats.iter().filter(|s| f(s)).map(|s| s.card).collect()
            };
            return Err(Error::NotRegistrable {
                card_only: self.card_only.clone(),
                no_origin: pick(&|s| s.carried_given() && !s.counts),
                dropped: pick(&|s| s.source == SeatSource::Dropped && s.given),
                lines: self.registration_note(),
            });
        }
        Ok((&self.template, &self.keys))
    }

    /// The descriptor template and key information vector **for display
    /// only**, whether or not the policy is registrable: to show a user what
    /// the member is and which keys are card-only. Never hand this to a
    /// signer; use [`Bip388Policy::for_registration`].
    pub fn display_only(&self) -> (&str, &[String]) {
        (&self.template, &self.keys)
    }

    /// For each policy `@i`, the card key (or the Liana key) it is.
    pub fn map(&self) -> &[PolicyKey] {
        &self.map
    }

    /// Whether [`Bip388Policy::for_registration`] gives the policy.
    pub fn registrable(&self) -> bool {
        self.registrable
    }

    /// The card-only keys (stored `@i`, ascending): carried, given no seed
    /// or plate. They do not by themselves make the policy unregistrable.
    pub fn card_only(&self) -> &[u8] {
        &self.card_only
    }

    /// The disputed keys (stored `@i`, ascending): used card keys whose
    /// plate's fingerprint differs from the card's.
    pub fn disputed(&self) -> &[u8] {
        &self.disputed
    }

    /// Every card key's seat, in stored order.
    pub fn seats(&self) -> &[PolicySeat] {
        &self.seats
    }

    /// The registration note's per-seat lines (spec §7 `member`, r43 M-3),
    /// which the refusal repeats ([`Error::NotRegistrable`]): the carried
    /// card-only seats, "seats <…> come from the card: a signer holding one
    /// of them cannot register this policy; give its seed or plate"; each
    /// carried seat seeded or plated with no known master fingerprint, "seat
    /// \<i\>: plate k carries no master fingerprint: a signer holding it cannot
    /// register this policy; give its seed"; and each seat given a seed or
    /// plate whose key the member drops, "seat \<i\> (letter \<L\>): not in this
    /// member" (r36 M-1; the letter when [`Bip388Policy::with_letters`] gave
    /// it). A seed always gives a master fingerprint, so a no-fingerprint seat
    /// is a plated one; a seeded one would read "seat \<i\>: its seed carries
    /// no master fingerprint: …", which no caller produces.
    pub fn registration_note(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.card_only.is_empty() {
            let list: Vec<String> = self.card_only.iter().map(u8::to_string).collect();
            out.push(if list.len() == 1 {
                format!(
                    "seat {} comes from the card: a signer holding it cannot register this policy; give its seed or plate",
                    list[0]
                )
            } else {
                format!(
                    "seats {} come from the card: a signer holding one of them cannot register this policy; give its seed or plate",
                    list.join(", ")
                )
            });
        }
        for s in self.seats.iter().filter(|s| s.carried_given() && !s.counts) {
            let giver = match s.source {
                SeatSource::Plated(k) => format!("plate {k}"),
                _ => "its seed".to_owned(),
            };
            out.push(format!(
                "seat {}: {giver} carries no master fingerprint: a signer holding it cannot register this policy; give its seed",
                s.card
            ));
        }
        for s in self
            .seats
            .iter()
            .filter(|s| s.source == SeatSource::Dropped && s.given)
        {
            out.push(match self.letters.get(usize::from(s.card)) {
                Some(&l) => format!(
                    "seat {} (letter {}): not in this member",
                    s.card,
                    crate::header::letter_char(l)
                ),
                None => format!("seat {}: not in this member", s.card),
            });
        }
        out
    }

    /// The policy with each seat's letter (the card's seat map), which the
    /// dropped-seat lines of [`Bip388Policy::registration_note`] name.
    pub fn with_letters(mut self, letters: &[u8]) -> Self {
        self.letters = letters.to_vec();
        self
    }

    /// A shape's policy renumbered to card seats (spec §3 *Shapes*: the
    /// shape's `@j` sits at card seat `seats[j]`), with the card's seat
    /// checks (`checks`, indexed by card seat; none, or an empty entry,
    /// leaves a seat's check empty) and the card's seat map.
    pub fn into_card_seats(
        mut self,
        seats: &[u8],
        checks: Option<&[String]>,
        letters: &[u8],
    ) -> Self {
        let to = |j: u8| seats.get(usize::from(j)).copied().unwrap_or(j);
        for k in &mut self.map {
            if let PolicyKey::Card(j) = k {
                *k = PolicyKey::Card(to(*j));
            }
        }
        for s in &mut self.seats {
            s.card = to(s.card);
            s.seat_check = checks
                .and_then(|c| c.get(usize::from(s.card)))
                .cloned()
                .unwrap_or_default();
        }
        self.seats.sort_by_key(|s| s.card);
        for v in [&mut self.card_only, &mut self.disputed] {
            for c in v.iter_mut() {
                *c = to(*c);
            }
            v.sort_unstable();
        }
        self.letters = letters.to_vec();
        self
    }

    /// The seats the member drops (stored `@i`, ascending): not in the
    /// policy's key vector, so they count for no signer.
    pub fn dropped(&self) -> Vec<u8> {
        self.seats
            .iter()
            .filter(|s| s.source == SeatSource::Dropped)
            .map(|s| s.card)
            .collect()
    }
}

/// Where a seat of a [`Bip388Policy`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatSource {
    /// Carried, given a seed (or a seed's child).
    Seeded,
    /// Carried, given plate (or record) `k`, by its position among the keys
    /// given ([`Seat::plate`]; RA whole-diff n-3: the texts say "plate k").
    Plated(usize),
    /// Carried, filled from the card alone: a foreign key.
    CardOnly,
    /// Not carried: the member drops the key (still checked when seated).
    Dropped,
}

impl PolicySeat {
    /// Carried in the policy and given a seed or plate.
    pub fn carried_given(&self) -> bool {
        matches!(self.source, SeatSource::Seeded | SeatSource::Plated(_))
    }
}

/// One card key's seat in a [`Bip388Policy`] (spec §7 `member`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicySeat {
    /// The card key (stored `@i`).
    pub card: u8,
    /// Where it comes from.
    pub source: SeatSource,
    /// Whether a seed or plate was given for it.
    pub given: bool,
    /// Whether it counts toward registrability: carried, given, with a known
    /// master fingerprint (errata E34).
    pub counts: bool,
    /// The key information text the policy carries (none when dropped).
    pub key_info: Option<String>,
    /// Its seat check over every card key ([`seat_check_over`]; empty from
    /// [`bip388_policy`], which has no set id).
    pub seat_check: String,
}

/// One seat's key as a seat check reads it (spec §7 `member`): its 32-byte
/// chain code and 33-byte compressed public key, the order of a Pubkeys TLV
/// entry.
pub type SeatKey = ([u8; 32], [u8; 33]);

/// An xpub's [`SeatKey`]: its chain code and key alone.
pub fn seat_key(x: &Xpub) -> SeatKey {
    (x.chain_code.to_bytes(), x.public_key.serialize())
}

/// A seat's **seat check** (spec §7 `member`, journeys r7 R7-2): `sc:` and
/// 32 lower-case hex digits in eight groups of four, the key half first.
/// The key half is the first 8 bytes of SHA-256(`"mr1/sc-key"` ‖ set id ‖
/// i ‖ cc_i ‖ key_i); the wallet half the first 8 bytes of
/// SHA-256(`"mr1/sc-wallet"` ‖ set id ‖ i ‖ n ‖ cc_0 ‖ key_0 ‖ … ‖
/// cc_{n−1} ‖ key_{n−1}), `keys` every seat's key in stored order (n its
/// length, one byte), i and n one byte each.
pub fn seat_check_over(set_id: &[u8; 8], i: u8, keys: &[SeatKey]) -> String {
    use bitcoin::hashes::{Hash, HashEngine, sha256};
    let (cc, key) = &keys[usize::from(i)];
    let mut k = sha256::Hash::engine();
    k.input(b"mr1/sc-key");
    k.input(set_id);
    k.input(&[i]);
    k.input(cc);
    k.input(key);
    let mut w = sha256::Hash::engine();
    w.input(b"mr1/sc-wallet");
    w.input(set_id);
    w.input(&[i, keys.len() as u8]);
    for (cc, key) in keys {
        w.input(cc);
        w.input(key);
    }
    let kh = sha256::Hash::from_engine(k).to_byte_array();
    let wh = sha256::Hash::from_engine(w).to_byte_array();
    let hex = format!(
        "{}{}",
        bitcoin::hex::DisplayHex::to_lower_hex_string(&kh[..8]),
        bitcoin::hex::DisplayHex::to_lower_hex_string(&wh[..8])
    );
    let groups: Vec<&str> = (0..8).map(|g| &hex[4 * g..4 * g + 4]).collect();
    format!("sc:{}", groups.join("-"))
}

/// [`seat_check_over`] from each seat's xpub, in stored order.
pub fn seat_check_xpubs(set_id: &[u8; 8], i: u8, keys: &[Xpub]) -> String {
    let k: Vec<SeatKey> = keys.iter().map(seat_key).collect();
    seat_check_over(set_id, i, &k)
}

/// Each seat's seat check, when every seat has a key (a `None` makes the
/// whole result `None`: a seat check covers every seat's key, spec §7
/// `member`).
pub fn seat_checks_of(set_id: &[u8; 8], keys: &[Option<Xpub>]) -> Option<Vec<String>> {
    seat_checks_used(set_id, keys, &std::collections::BTreeSet::new())
}

/// Each seat's seat check over the seats not in `unused`, ascending (an
/// addendum's: spec §5d *Its seat checks*): `None` when such a seat has
/// no key; an entry for a seat in `unused` is the empty string, which no
/// caller prints. The key half of seat i hashes i and seat i's key; the
/// wallet half hashes i, the number of used seats and their keys in
/// ascending card-seat order. With `unused` empty it is
/// [`seat_checks_of`]'s.
pub fn seat_checks_used(
    set_id: &[u8; 8],
    keys: &[Option<Xpub>],
    unused: &std::collections::BTreeSet<u8>,
) -> Option<Vec<String>> {
    let mut used: Vec<(u8, SeatKey)> = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        if unused.contains(&(i as u8)) {
            continue;
        }
        used.push((i as u8, seat_key(&(*k)?)));
    }
    let all: Vec<SeatKey> = used.iter().map(|(_, k)| *k).collect();
    Some(
        (0..keys.len())
            .map(
                |i| match used.iter().position(|(s, _)| usize::from(*s) == i) {
                    Some(at) => seat_check_used(set_id, at, &used, &all),
                    None => String::new(),
                },
            )
            .collect(),
    )
}

/// [`seat_check_over`] for the used seat at position `at` of `used`: the
/// key half hashes the seat's number and key, the wallet half the seat's
/// number, `all.len()` and every used key.
fn seat_check_used(set_id: &[u8; 8], at: usize, used: &[(u8, SeatKey)], all: &[SeatKey]) -> String {
    use bitcoin::hashes::{Hash, HashEngine, sha256};
    let (i, (cc, key)) = (&used[at].0, &used[at].1);
    let mut k = sha256::Hash::engine();
    k.input(b"mr1/sc-key");
    k.input(set_id);
    k.input(&[*i]);
    k.input(cc);
    k.input(key);
    let mut w = sha256::Hash::engine();
    w.input(b"mr1/sc-wallet");
    w.input(set_id);
    w.input(&[*i, all.len() as u8]);
    for (cc, key) in all {
        w.input(cc);
        w.input(key);
    }
    let kh = sha256::Hash::from_engine(k).to_byte_array();
    let wh = sha256::Hash::from_engine(w).to_byte_array();
    let hex = format!(
        "{}{}",
        bitcoin::hex::DisplayHex::to_lower_hex_string(&kh[..8]),
        bitcoin::hex::DisplayHex::to_lower_hex_string(&wh[..8])
    );
    let groups: Vec<&str> = (0..8).map(|g| &hex[4 * g..4 * g + 4]).collect();
    format!("sc:{}", groups.join("-"))
}

/// Spec §7 `member` (journeys r7 R7-2, review r233 M-1): printed once, on
/// stderr, by a run that holds no key for the seats `missing`, in place of
/// each ", sc:…" it would print.
pub fn no_seat_check_line(missing: &[u8]) -> String {
    let seats: Vec<String> = missing.iter().map(|i| format!("@{i}")).collect();
    match seats.as_slice() {
        [one] => format!(
            "no seat check printed: seat {one} has no key in this run, and a seat check covers every seat's key"
        ),
        _ => format!(
            "no seat check printed: seats {} have no key in this run, and a seat check covers every seat's key",
            crate::seeds::and_list(&seats)
        ),
    }
}

/// A seat's key as a seed or an mk1 plate gives it, for
/// [`bip388_policy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seat {
    /// The seat's full xpub at the key's origin: real depth, parent
    /// fingerprint and child number.
    pub xpub: Xpub,
    /// The seat's master fingerprint (a seed gives it; an mk1 plate carries
    /// its origin fingerprint). Must equal the card's Fingerprints TLV entry
    /// when the card has one; used as the key's origin fingerprint when the
    /// card has none (`create --no-fingerprints`).
    ///
    /// **Trusted, not checked, below depth 1.** On a card with no
    /// fingerprints and an origin two or more levels deep, nothing on the
    /// card or in the xpub can confirm this value (the xpub's parent
    /// fingerprint is not the master's). A wrong one yields a policy the
    /// signer will not recognise as its own. Callers must take it only from
    /// the seed itself or the mk1 plate, never from typed input (M3 review
    /// r3 m-A; FOLLOWUPS `mr-bip388-seated-xpubs`).
    pub master_fingerprint: Option<Fingerprint>,
    /// Whether the seat's mk1 plate carries another origin fingerprint than
    /// the card declares (a recovery verb seats it by path with a loud
    /// warning, spec §4). A used disputed seat makes the policy display-only
    /// ([`Bip388Policy::disputed`]), whichever route builds it (the M10a
    /// fold, r3-m-1).
    pub disputed: bool,
    /// The plate (or record) that gave the seat, by its position among the
    /// keys given (`plate k` in the texts), or `None` when a seed (or a
    /// seed's child) gave it (RA whole-diff n-3: spec §7 `member` names a
    /// plated seat with no master fingerprint as "plate k").
    pub plate: Option<usize>,
}

/// The member as a BIP 388 policy (`member --as policy`). Placeholders are
/// numbered by first appearance (bip-0388: "`@i` never appears for the first
/// time before an occurrence of `@j` for some `j < i`"); the
/// `UNSPENDABLE(liana)` internal key is a key placeholder, `@0`, whose key
/// information is its xpub with no origin (spec §7 presets: "It is a key
/// placeholder in a BIP 388 policy"). A bare NUMS internal key is refused,
/// and so is whatever [`renderable_tree`] refuses. Needs a fully keyed
/// template.
///
/// **Seats.** `seated[i]` is card key `@i`'s [`Seat`] (stored numbering):
/// its full xpub as a seed or an mk1 plate gives it (real depth, parent
/// fingerprint and child number, which the card cannot carry) and,
/// optionally, its master fingerprint. **Every** given seat is checked,
/// including one for a key this member drops, else
/// [`Error::SeatedXpubMismatch`]:
/// - the same 33-byte key and chain code as the card's Pubkeys TLV entry,
///   and the network;
/// - a non-empty origin fixes the depth (its length) and the child number
///   (its last component); at depth 1 the parent fingerprint is the master
///   fingerprint, when the card or the seat gives one;
/// - an empty origin means the key is the master itself (BIP 32: depth 0,
///   child 0, parent fingerprint `0x00000000`);
/// - a seat's master fingerprint must equal the card's, when the card has
///   one.
///
/// A used key's key information is `[fingerprint/origin]` and the seated xpub
/// **byte for byte**, the fingerprint the card's or else the seat's.
/// `seated` may be shorter than the card's key count (missing entries are
/// `None`), never longer.
///
/// A used card key with no seat is **card-only** (spec §7 `member`): carried
/// as a foreign key, the card's key and chain code with `network`'s version,
/// depth 0, parent fingerprint 0 and child number 0, with the card's origin
/// `[fp/path]` when the card has fingerprints and none otherwise. A seated
/// key with no fingerprint from the card or the seat is carried with no
/// origin and does not count (errata E34). The policy is registrable when at
/// least one carried seat counts (seated, with a fingerprint);
/// [`Bip388Policy::for_registration`] refuses it otherwise, and only
/// [`Bip388Policy::display_only`] shows it. A seat the member drops is
/// checked but counts for nothing ([`Bip388Policy::dropped`]). **M10a and
/// M11 supply the seats from the seeds or mk1 plates** (FOLLOWUPS
/// `mr-bip388-seated-xpubs`).
///
/// A used card key whose seat is [`Seat::disputed`] (its plate's origin
/// fingerprint differs from the card's) is **disputed**: the policy is
/// produced, [`Bip388Policy::for_registration`] refuses it
/// ([`Error::NotRegistrableFingerprint`]) and only
/// [`Bip388Policy::display_only`] shows it.
///
/// Key origins come from md-codec's `expand_per_at_n`, the resolution its
/// descriptor route uses, so the OriginPathOverrides TLV is honoured exactly
/// as in [`render_member`].
pub fn bip388_policy(
    template: &Descriptor,
    member: &Member,
    network: Network,
    seated: &[Option<Seat>],
) -> Result<Bip388Policy, Error> {
    bip388_policy_in(template, member, network, seated, None)
}

/// [`bip388_policy`] with the card's set id, under which each seat's
/// [`PolicySeat::seat_check`] is computed over every card key (spec §7
/// `member`, journeys r7 R7-2); without one (`None`) every seat check is
/// empty.
pub fn bip388_policy_in(
    template: &Descriptor,
    member: &Member,
    network: Network,
    seated: &[Option<Seat>],
    set_id: Option<&[u8; 8]>,
) -> Result<Bip388Policy, Error> {
    if seated.len() > usize::from(template.n) {
        return Err(Error::MemberRender(format!(
            "{} seated xpubs for a card of {} keys",
            seated.len(),
            template.n
        )));
    }
    let (d, order) = renumber_member(template, member)?;
    let liana = template_liana_xpub(template, network)?;
    let is_liana = matches!(
        d.tree.body,
        Body::Tr {
            internal_key: InternalKey::LianaUnspendable,
            ..
        }
    );
    if matches!(
        d.tree.body,
        Body::Tr {
            internal_key: InternalKey::NumsPoint,
            ..
        }
    ) {
        return Err(Error::NumsNotBip388);
    }
    let shift = u8::from(is_liana);
    let c = member.chain;
    let key = |i: u8| format!("@{}/<{c};{}>/*", i + shift, c + 1);
    let liana_ph = || format!("@0/<{c};{}>/*", c + 1);
    let mut ids = Ids(0);
    let e = from_md1(&d.tree, &mut ids)?;
    let text = Renderer {
        key: &key,
        liana: &liana_ph,
        values: &AsWritten,
    }
    .render(&e)?;
    // Every card key, in stored numbering (the renumbered member's keys are
    // these, remapped): md-codec's own origin resolution. Resolved against
    // the whole template, not the member's tree; the two agree unless the
    // card's baseline path is empty, which mr never writes (M3 review r3
    // n-A).
    let card_keys = md_codec::canonicalize::expand_per_at_n(template)
        .map_err(|e| Error::Md(e.to_string()))?
        .iter()
        .map(CardKey::of)
        .collect::<Result<Vec<_>, _>>()?;
    for (i, seat) in seated.iter().enumerate() {
        if let Some(seat) = seat {
            card_keys[i].check(i as u8, seat, network)?;
        }
    }
    // Each seat's seat check over every card key (spec §7 `member`,
    // journeys r7 R7-2): a seated key equals its card key, checked above.
    let all_keys: Vec<SeatKey> = card_keys
        .iter()
        .map(|k| (k.chain_code, k.public_key.serialize()))
        .collect();
    let check_of = |i: u8| {
        set_id
            .map(|id| seat_check_over(id, i, &all_keys))
            .unwrap_or_default()
    };
    let mut keys = Vec::new();
    let mut map = Vec::new();
    let mut card_only = Vec::new();
    let mut disputed = Vec::new();
    if is_liana {
        keys.push(liana.expect("liana template").to_string());
        map.push(PolicyKey::Liana);
    }
    let mut seats: Vec<Option<PolicySeat>> = vec![None; card_keys.len()];
    for card in &order {
        let seat = seated.get(usize::from(*card)).copied().flatten();
        let ck = &card_keys[usize::from(*card)];
        let (info, counts) = ck.key_info(seat, network);
        keys.push(info.clone());
        map.push(PolicyKey::Card(*card));
        if seat.is_none() {
            card_only.push(*card);
        }
        if seat.is_some_and(|s| s.disputed) {
            disputed.push(*card);
        }
        seats[usize::from(*card)] = Some(PolicySeat {
            card: *card,
            source: match seat {
                Some(Seat { plate: Some(k), .. }) => SeatSource::Plated(k),
                Some(_) => SeatSource::Seeded,
                None => SeatSource::CardOnly,
            },
            given: seat.is_some(),
            counts,
            key_info: Some(info),
            seat_check: check_of(*card),
        });
    }
    // The keys the member drops: checked above, counted for nothing.
    let seats: Vec<PolicySeat> = seats
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            s.unwrap_or_else(|| PolicySeat {
                card: i as u8,
                source: SeatSource::Dropped,
                given: seated.get(i).copied().flatten().is_some(),
                counts: false,
                key_info: None,
                seat_check: check_of(i as u8),
            })
        })
        .collect();
    card_only.sort_unstable();
    disputed.sort_unstable();
    Ok(Bip388Policy {
        template: text,
        keys,
        map,
        registrable: disputed.is_empty() && seats.iter().any(|s| s.counts),
        card_only,
        seats,
        disputed,
        letters: Vec::new(),
    })
}

/// What the card says of one key: its origin, key, chain code and master
/// fingerprint.
struct CardKey {
    idx: u8,
    path: Vec<ChildNumber>,
    public_key: bitcoin::secp256k1::PublicKey,
    chain_code: [u8; 32],
    fingerprint: Option<Fingerprint>,
}

impl CardKey {
    fn of(k: &md_codec::canonicalize::ExpandedKey) -> Result<CardKey, Error> {
        let bytes = k
            .xpub
            .ok_or(Error::Md(format!("missing pubkey for @{}", k.idx)))?;
        let path = k
            .origin_path
            .components
            .iter()
            .map(|c| {
                if c.hardened {
                    ChildNumber::Hardened { index: c.value }
                } else {
                    ChildNumber::Normal { index: c.value }
                }
            })
            .collect();
        let mut chain_code = [0u8; 32];
        chain_code.copy_from_slice(&bytes[..32]);
        Ok(CardKey {
            idx: k.idx,
            path,
            public_key: bitcoin::secp256k1::PublicKey::from_slice(&bytes[32..])
                .map_err(|e| Error::Md(e.to_string()))?,
            chain_code,
            fingerprint: k.fingerprint.map(Fingerprint::from),
        })
    }

    /// Checks that `seat` is this card key (see [`bip388_policy`]).
    fn check(&self, card: u8, seat: &Seat, network: Network) -> Result<(), Error> {
        debug_assert_eq!(card, self.idx);
        let bad = |reason: String| Error::SeatedXpubMismatch { key: card, reason };
        let x = &seat.xpub;
        if x.public_key != self.public_key || x.chain_code.to_bytes() != self.chain_code {
            return Err(bad(
                "another key or chain code than the card's Pubkeys entry".into(),
            ));
        }
        if x.network != network.to_bitcoin().into() {
            return Err(bad(format!("an xpub of another network than {network:?}")));
        }
        if let (Some(c), Some(s)) = (self.fingerprint, seat.master_fingerprint) {
            if c != s {
                return Err(bad(format!(
                    "master fingerprint {s}, but the card's is {c}"
                )));
            }
        }
        let fp = self.fingerprint.or(seat.master_fingerprint);
        match self.path.last() {
            None => {
                // BIP 32: the master key has depth 0, child number 0 and
                // parent fingerprint 0x00000000.
                if x.depth != 0
                    || x.child_number != (ChildNumber::Normal { index: 0 })
                    || x.parent_fingerprint != Fingerprint::default()
                {
                    return Err(bad(format!(
                        "the card's origin is empty (the master key), but the xpub has depth {}, child number {} and parent fingerprint {}",
                        x.depth, x.child_number, x.parent_fingerprint
                    )));
                }
            }
            Some(last) => {
                if usize::from(x.depth) != self.path.len() {
                    return Err(bad(format!(
                        "depth {}, but the card's origin has {} components",
                        x.depth,
                        self.path.len()
                    )));
                }
                if x.child_number != *last {
                    return Err(bad(format!(
                        "child number {}, but the card's origin ends in {last}",
                        x.child_number
                    )));
                }
                if let (1, Some(f)) = (self.path.len(), fp) {
                    if x.parent_fingerprint != f {
                        return Err(bad(format!(
                            "parent fingerprint {}, but the master fingerprint is {f}",
                            x.parent_fingerprint
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    /// `[fp/path]xpub` for this key, and whether it counts toward
    /// registrability (a checked seat and a fingerprint). With a seat, its
    /// xpub byte for byte; without, a **foreign key** (spec §7 `member`):
    /// the card's key and chain code with `network`'s version, depth 0,
    /// parent fingerprint 0 and child number 0 (md-codec's reconstruction
    /// re-serialised for the network). The fingerprint is the card's, else
    /// the seat's; with neither the key has no origin.
    fn key_info(&self, seat: Option<Seat>, network: Network) -> (String, bool) {
        let xpub = match seat {
            Some(s) => s.xpub,
            None => Xpub {
                network: network.to_bitcoin().into(),
                depth: 0,
                parent_fingerprint: Fingerprint::default(),
                child_number: ChildNumber::Normal { index: 0 },
                public_key: self.public_key,
                chain_code: self.chain_code.into(),
            },
        };
        let fp = self.fingerprint.or(seat.and_then(|s| s.master_fingerprint));
        let text = match fp {
            Some(f) => {
                let p = self.path.iter().fold(String::new(), |mut s, c| {
                    s.push('/');
                    s.push_str(&c.to_string());
                    s
                });
                format!("[{f}{p}]{xpub}")
            }
            None => xpub.to_string(),
        };
        (text, seat.is_some() && fp.is_some())
    }
}

/// libwally's `wally_descriptor_get_depth` of a policy template (Jade's
/// depth test): every fragment is one node, and every argument of one (a
/// key, a number) a node below it; wrappers (`v:`, `s:`, …) add none. Over
/// the policy's text that is its deepest parenthesis nesting plus one.
/// Pinned by vectors taken from libwally 1.5.6 (`wallycore`), not
/// re-derived.
pub fn jade_depth(policy: &str) -> u32 {
    let (mut depth, mut max) = (0u32, 0u32);
    for c in policy.chars() {
        match c {
            '(' => {
                depth += 1;
                max = max.max(depth);
            }
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    max + 1
}
