# Refugium glossary

One meaning per word.
The owner agreed the first block on 2026-11-02 (Stage 2 GUI journey walk,
W9-W11); the identifier entries were added and reviewed the same day. The
entries under "Sitting and triage" and the kit digest were added on
2026-11-28 and cite mnemonic-refugium master 25051a06.

**Citations.** Lines move with edits, so every line cite here is a claim
about one commit, written `FILE@COMMIT:Lnnnn`: `SPEC@71fa9dcb:L15475` is
line 15475 of `design/SPEC_refugium_mr1.md` at mnemonic-refugium commit
71fa9dcb, and `identity.rs@c8bb97a5:L60` is line 60 of that file in the
section's repo at that commit. To re-check a cite, read the file at that
commit (`git show <commit>:<path>`), never the working tree. The commits
the entries were read at (all origin heads on 2026-11-02):

| repo | branch | commit | date |
|---|---|---|---|
| mnemonic-refugium (SPEC, mr code) | master | 71fa9dcb | 2026-11-02 |
| descriptor-mnemonic (md) | main | c8bb97a5 | 2026-11-02 |
| mnemonic-key (mk) | main | 13b81d3 | 2026-11-02 |
| mnemonic-secret (ms) | master | d12e569 | 2026-11-01 |
| mnemonic-transaction (mt) | main | 0ea8bb9 | 2026-11-02 |
| mnemonic-toolkit | master | 368ec33a | 2026-11-02 |
| refugium-wallet | main | b0086d5 | 2026-11-01 |
| mnemonic-engrave (me) | master | 1b502102 | 2026-11-02 |
| mnemonic-refugium (2026-11-28 entries) | master | 25051a06 | 2026-11-25 |

## The card and its parts

- **seat `@i`**: one entry in the card's single seat list; a seed's xpub at
  its path. m ≤ 32 seats (SPEC@71fa9dcb:L11083-11084). Under the path convention the
  seat's key sits at `m/270028'/coin'/(32·r + i)'`, so "path = seat"
  (SPEC@71fa9dcb:L11707-11716).
- **letter**: names a seed, never a seat: the top 4 bits of the seed's
  BIP-39 entropy, which is the block of 128 words that word 1 falls in,
  A … P (SPEC@71fa9dcb:L14479-14483; owner r21, SPEC@71fa9dcb:L14471-14473). The seat map goes card
  seat to letter.
- **shape k**: one template plus its own slot table, deltas and anchors:
  "each a complete wallet set as a one-shape card is" (SPEC@71fa9dcb:L11080-11083). One
  wallet, one coin pool. K ≤ 8 shapes per card. Shape 0's template uses
  card seats `@0 … @(n₀−1)` directly; shape k ≥ 1 carries a mapping from
  its local `@j` to card seats (SPEC@71fa9dcb:L11085-11088).
- **refuge**: the holder-facing word for a shape: "this card holds <K>
  refuges: each refuge is a separate wallet with its own addresses; the
  spending paths listed under a refuge are alternatives inside that one
  wallet" (SPEC@71fa9dcb:L16241-16243).
- **spending path**: one branch inside a shape's template, "alternatives
  inside that one wallet" (SPEC@71fa9dcb:L16242-16243).
- **wallet set**: one shape across its epochs and slots: "one miniscript
  template instantiated many times. Every member is the template transformed
  by the card's own slot table" (SPEC@71fa9dcb:L10343-10347). Not the whole card.
- **card**: the backup: K shapes over one seat list, one seat map, one
  bundle list, one purpose number, one rounds field, one set id and one
  digest (SPEC@71fa9dcb:L11082-11085). A card may be one `mr1` string or several chunks.
- **member (k, e, s)**: shape k at epoch e and slot s: the shape's template
  transformed by slot-table row s with the lock values of epoch e, derived on
  chain c = 2·(S_total·e + σ), σ = base_k + s, base_k = Σ_{j<k} S_j
  (SPEC@71fa9dcb:L11088-11090). c is the receive chain, c + 1 the change chain.
- **(0, 0)**, **member (0, 0)**: epoch 0, slot 0 of a shape: the template
  as written, with epoch 0's lock values, on chain c = 2·base_k. "slot 0 is
  the whole template: every path of every wallet on this card"
  (SPEC@71fa9dcb:L25626-25627). The **(0, 0) md1 card** is that member rendered as an
  ordinary md1 card (`upgrade`'s md1 "stays member (0, 0) at `<0;1>`",
  SPEC@71fa9dcb:L11086-11087; `decode` prints shape 0's); the **(0, 0) policy id** is its
  md1 `WalletPolicyId` (SPEC@71fa9dcb:L12327-12329); the **(0, 0) stub** the form-aware 4-byte stub `create`, `upgrade`
  and `decode` print: the first 4 bytes of the (0, 0) policy id on a
  keyed shape, the first 4 bytes of md's template id on a keyless shape
  (SPEC@71fa9dcb:L10860-10870, SPEC@71fa9dcb:L11250-11262), one per shape. Only shape 0's md1 is
  named (0, 0); each shape has its own stub.
- **epoch e**: one step of a shape's absolute locks along its deltas
  (delta_blocks, delta_seconds) from its anchors; "slots change relative
  locks, epochs change absolute ones" (SPEC@71fa9dcb:L11704-11705; §5).
- **slot s**: one row of a shape's slot table, an operation on each unit
  of the template (off, add-wait, add-deadline, keep); slot 0 is the
  template as written (§5a). S_k slots per shape, S_total across the card.
- **room**: slots in [Σ S_k, S_total) kept free for shapes a later addendum
  card adds (SPEC@71fa9dcb:L11090-11093; `create` reserves 16 by default).
- **seed set**: the seeds (letters) one card is over: "one mr1 card per seed
  set" (fold I, SPEC@71fa9dcb:L8987). Later cards of the same seeds are addenda or
  successors (§5d).
- **addendum card** / **successor card**: a later card of the set: an
  addendum adds shapes or seats over the parent's seat list (its own set
  id, a link to the parent's); a successor replaces the card (link to the
  predecessor's digest and set id) (SPEC@71fa9dcb:L11119-11123, SPEC@71fa9dcb:L11128-11135).
- **kit**: what one participant holds: "a kit holds the ms1 plates of the
  letters its `--role` lists, the card, and one mk1 plate for every other
  seat" (SPEC@71fa9dcb:L15751-15755). Only the creator holds every seed (SPEC@71fa9dcb:L15745).
- **role**: `--role <name>=<role>[:<letters>]`, one per participant; the
  letters are the seeds that participant's kit holds (SPEC@71fa9dcb:L15748-15750). Roles
  name seeds, never seats.
- **record**: a key as a signer exports it, `[fingerprint/path]xpub`; the
  form `create --keys` takes beside mk1 plates.
- **plate**: an engraved metal card carrying one string; what kits are made
  of. An **ms1 plate** carries a seed (its words as an ms1 string); an
  **mk1 plate** carries a seat's xpub with its origin and policy-id stubs;
  the `mr1` card's own engraving is named by the card digest ("the identity
  of an engraving"). A **root plate** "stands in for the ms1 plates of
  every seed a root made" (SPEC@71fa9dcb:L10385-10386). An **extra plate** is an mk1
  plate `create` and `upgrade` mint "per seat" when the creator lists every
  seed, "kept outside the kits, each stored with a **different** seed's ms1
  plate" (SPEC@71fa9dcb:L10376-10384), so that one lost ms1 plate or passphrase does not
  lose every xpub. A plate is a key or a seed engraved; a record (above) is
  the same key typed.
- **bundle**: "the plates of one set's participants: `mr1` cards, ms1 seed
  plates and mk1 plates, split into **kits by role**" (SPEC@71fa9dcb:L10363-10365).
- **hot seat**: the one seat whose key is a conventional BIP-85 child (the
  hot child), carrying the child's own letter, which no other seat has
  (SPEC@71fa9dcb:L15506-15509). In exactly one shape (SPEC@71fa9dcb:L11094-11095).
- **root**: in root mode, the one seed (letter A) whose BIP-85 children,
  found by letter, are the creator's seat seeds; one root plate backs them
  all (SPEC@71fa9dcb:L14649-14675, SPEC@71fa9dcb:L14678-14685).
- **path convention**: every key of a card `create` issues sits at
  `m/Pr'/coin'/(32·r + i)'`, Pr = 270028 the purpose number on the card, i
  the seat, r its key round (SPEC@71fa9dcb:L11706-11716). The card carries no origin
  paths; the decoder rebuilds them.

## Sitting and triage

`SITTING` is `design/SPEC_mr_sitting.md`.

- **sitting**: the plan-driven session of `mr-sitting sit` on the offline
  computer (SITTING@25051a06:L83-84): it makes the seeds of the plan mr-gui
  exported, and writes the hand-back, "each seed's public keys and
  fingerprints, and no secret", from which mr-gui makes the card
  (glossary.rs@25051a06:L22, in `crates/mr-sitting/src/`). **`mr-sitting`**
  is the program, Linux only (SITTING@25051a06:L30-31); it also checks plates
  and runs `mr root`'s and `mr child`'s jobs. `mr-sitting glossary` prints
  its own terms.
- **`lost-or-stolen`** (`mr lost-or-stolen`): "A stateless triage verb: it
  reads the cards it is given and prints what to do. It writes nothing, keeps
  no state and refuses nothing because of the urge. It works from any kit"
  (SPEC@25051a06:L24022-24025). Its ITEMs name what is lost, stolen or
  destroyed: a carrier of a seat's seed, an ms1 or mk1 plate, a signer, the
  hot device, the root plate, a card copy or the journal
  (SPEC@25051a06:L24050-24065).

## The whole thing (owner's terms, 2026-11-02)

- **Refugium**: everything one seed set's cards back up: the K shapes over
  the one seat list, across every epoch and slot; what a creator designs
  (people, roles, seats, shapes) and what the set id and the chain of cards
  (first card, addenda, successors) belong to. The spec's §1 calls it "their
  Refugium wallet set" (SPEC@71fa9dcb:L10340) and elsewhere "the set".
- **Refugium at epoch e**: the cross-section: every shape's members at one
  epoch (the shapes' lock values at that epoch, each shape on its own chain
  2·(S_total·e + σ)). What `current` reports and what a migration (§7a)
  moves funds between.
- **Refugium wallet set**: the spec's §1 phrase for the whole Refugium
  (SPEC@71fa9dcb:L10340); a synonym of **Refugium**, kept for reading the spec. Not to be
  confused with a shape's **wallet set**.

> The owner first proposed "Refugium" = all shapes at a fixed epoch and
> "Refugium wallet set" = all shapes at all epochs. The glossary makes the
> unqualified word the whole and qualifies the slice ("at epoch e"), because
> the spec's "wallet set" is already per shape and an unqualified "Refugium"
> meaning one epoch would collide with the product's name. Ruled by the
> owner on 2026-11-02: "I agree with your adjustment."

## Seat map and the local maps

Two different maps carry seats, and only one of them is called the seat
map.

- **seat map**: one per card, card seat to letter: "one entry per stored
  `@i`, so m entries with m ≤ 32, each the 4-bit letter of the seed that
  fills that seat" (SPEC@71fa9dcb:L15475-15477). Written out in the header, or omitted and
  implied by the seat=letter header flag when it is the identity A = `@0`,
  B = `@1`, … (SPEC@71fa9dcb:L15493-15497; m ≤ 16 then). It "changes no script, branch or
  seating rule, and it does not enter the set id" (SPEC@71fa9dcb:L15511-15512). Its job:
  let a holder who has seeds but no plates regrow each seat's key: take the
  seed with that letter, derive at the seat's path, compare with the key the
  kit's plate or record carries (SPEC@71fa9dcb:L15735-15741). The letter is the hint; the
  xpub and fingerprint are the proof ("a letter check alone passes on a
  swapped map", SPEC@71fa9dcb:L15740-15742). Two seats with one letter are one seed,
  except on a card `upgrade` issued for a funded wallet whose seeds share
  a letter; there the card's fingerprints tell the seats apart
  (SPEC@71fa9dcb:L15503-15506); two seeds with one letter are refused (SPEC@71fa9dcb:L15557-15564).
- **shape mapping** (the "local map" of shape k): one per shape k ≥ 1 (and
  for shape 0 on an addendum card): the card seat of each local placeholder
  `@0, @1, …` of that shape's payload, in order (SPEC@71fa9dcb:L11176-11178). Nobody types
  it: every shape is typed in card seats and `create` renumbers each
  payload to local placeholders and writes the mapping (typed in card seats: L27796-27797; the renumbering
  and the written mapping: L11226-11230). On
  the wire it is header shape block field (j) n_k − 1 in 5 bits and field
  (k) 5 bits per entry (`crates/mr-codec/src/header.rs` SPEC@71fa9dcb:L1312-1326). It
  enters the shape's display id, the set id and the card digest
  (SPEC@71fa9dcb:L11232-11241): change it and you have a different wallet.
- **the other maps that are not seat maps**: person to letters (the role
  list), letter to seed (arithmetic on the entropy), card seat to key (the
  path convention).

Journey J3's card, three shapes over seven seats, seat map B,C,E,D,F,H,G:

```
roles      alice=creator:B,C,D,E,F,G,H    bob=heir:D    carol=heir:G    person -> letters
letters    B    C    E    D    F    H    G                              seed = its top 4 entropy bits
seat map   @0   @1   @2   @3   @4   @5   @6                             card seat -> letter (4 bits each)
keys       xpub of that seed at m/270028'/coin'/i'                      card seat -> key (path = seat)

shape 0    wsh(or_d(multi(2,@0,@1,@2),and_v(v:pkh(@3),older(52560))))          card seats @0..@3 directly
shape 1    wsh(or_d(multi(3,@0,@1,@2,@4,@5),and_v(v:pkh(@6),older(52560))))    local @0..@5 -> @0 @1 @2 @4 @5 @6
shape 2    wsh(or_d(multi(2,@4,@5),and_v(v:pkh(@3),older(52560))))             local @0 @1 @2 -> @4 @5 @3
```

### The same card on the wire

Built with `mr` at 71fa9dcb on signet from the J3 fixture's seeds (chunked:
3 strings of 80 characters and 1 of 75; content 1096 bits). The header was
annotated by a script that mirrors `header.rs` and consumed exactly its 217
bits.

| bits | part |
|---|---|
| 0..217 | epoch header |
| 217..220 | pad to a 5-bit symbol boundary |
| 220..495 | P_0, shape 0's md1 payload (275 bits) |
| 495..854 | P_1, shape 1's payload (359 bits) |
| 854..1092 | P_2, shape 2's payload (238 bits) |
| 1092..1096 | final pad to a whole byte |

```
000                      version 0
0 0 0 1 0 1 0 0          card flags: horizon, successor, addendum, shape-table=1,
                         bundle, path-convention=1, rounds, seat=letter
010                      K-1 = 2            -> 3 shapes
00010010                 S_total-1 = 18     -> 19 chain slots (1+1+1, plus 16 room)
shape 0 block
  0 0 0 0 1 0            shape flags: delta_blocks, delta_seconds, anchor_height,
                         anchor_time, preset=1, own-wallet
  00010                  U = 2 units
  00000                  S_0-1 = 0          -> 1 slot
  00                     preset id 0 ("slots none")
  1001 100010011         total_bits_0: LP4-ext varint, 9 value bits, = 275
shape 1 block
  0 0 0 0 1 0 / 00010 / 00000 / 00        same flags, U, S, preset
  00101                  n_1-1 = 5          -> 6 local placeholders
  00000 00001 00010 00100 00101 00110     local @0..@5 -> card seats @0 @1 @2 @4 @5 @6
  1001 101100111         total_bits_1 = 359
shape 2 block
  0 0 0 0 1 0 / 00010 / 00000 / 00
  00010                  n_2-1 = 2          -> 3 local placeholders
  00100 00101 00011      local @0 @1 @2 -> card seats @4 @5 @3
                         (no length field: the last payload runs to the final pad)
00110                    m-1 = 6            -> 7 card seats
0001 0010 0100 0011 0101 0111 0110      seat map @0..@6 = B C E D F H G
1111 0101 01111011001100 10000          purpose number 270028 (LP4-ext varint)
000                      pad
```

Each P_k is a keyless md1 payload: the 5-bit md1 header, no path
declaration (elided under the path convention), the template tree in the
shape's local placeholders, then the Fingerprints TLV (one 32-bit master
fingerprint per local key). The card carries no xpub unless it is keyed
(Pubkeys TLV); the xpubs are on the kits' mk1 plates or in the records
given to `create`.

Swapping shapes 1 and 2 of this card keeps every payload's bits, the seat
map and the per-shape display ids, and changes the set id, the digest, the
`--shape k` numbers, the kit notes' refuge numbers and the chains (σ = base_k
+ s), so the same 3-of-5 over the same keys gets different addresses. Shape
order is structure, not presentation.

## Identifiers

Every identifier the constellation prints, stores on a wire format or
compares. Grouped by repo, alphabetical within a repo. `SPEC` is
`design/SPEC_refugium_mr1.md`; mr code paths are
`crates/mr-codec/src/` (codec) and `crates/mr-cli/src/` (cli). Other repos
are read at the commits in the Citations table above (md, mk, mt: origin/main; ms, toolkit, engrave:
origin/master). Hash sizes are the code's, not the printed length.

Across formats: the **chunk-set id** is a 20-bit framing field of every
chunked string, matched within one card only; each format derives it its
own way (mr: a hash of the content; md: the top bits of the encoding id;
mk: the top bits of the bytecode hash, or the toolkit's stub XOR slot; mt:
the top bits of the txid; ms: none), see the per-repo entries. It is never
a set id, a digest or an identity check.

### mr1 (mnemonic-refugium)

- **card digest** (mr: `card digest: <16 hex>`; flags `verify --digest`,
  `export --next`). Names one engraving: "The identity of an **engraving**"
  (SPEC@71fa9dcb:L12352-12355; fold I, SPEC@71fa9dcb:L11238-11239). Computed as the first 8
  bytes (64 bits) of `SHA-256("mr1/card" ‖ u32be(Lh) ‖ H ‖ Σ_k
  (u32be(total_bits_k) ‖ P_k) ‖ pad)` (layout.rs@71fa9dcb:L272, identity.rs@71fa9dcb:L12, 157).
  It covers all card content, including what the set id leaves out, and is
  the same for a single string and a chunked engraving of one content. Not
  on the wire: computed. A successor header stores the predecessor's as
  `pred_digest`, 64 bits (SPEC@71fa9dcb:L11113-11122). Printed at decode.rs@71fa9dcb:L60,
  member.rs@71fa9dcb:L176 and in kit notes (mr-codec kits.rs@71fa9dcb:L4169). Not the set id: two
  cards with different seat maps share a set id and differ in digest.
- **kit digest** (`KIT_DIGEST` in the card check of `create` and
  `upgrade`): not an identifier of its own but the **card digest** a kit's
  notes record, "the card digest your kit notes give, never <digest>, the
  one this run prints" (guard.rs@25051a06:L3178; SPEC@25051a06:L26590-26598,
  errata E101). A re-minted card is checked against it with `mr verify
  MR1_CARD --digest KIT_DIGEST`.
- **chunk-set id** (mr: chunk header field; md, mk and mt carry the same
  field, see those entries). 20 bits in the 37-bit chunk header: "a 20-bit
  **chunk-set id**, the first 20 bits of `SHA-256("mr1/chunks" ‖ content)`"
  (SPEC@71fa9dcb:L12188-12199; layout.rs@71fa9dcb:L244, chunked.rs@71fa9dcb:L20, 165). On the wire: yes.
  Not the set id or digest: "The chunk-set id is framing, neither the set id
  nor the card digest" (SPEC@71fa9dcb:L12188-12199).
- **(0, 0) policy id** (mr prints `(0, 0) policy id: <hex>`; md calls the
  same value `WalletPolicyId`). "The set id is shown alongside the
  **epoch-0 slot-0 policy id**, which is the ordinary md1 `WalletPolicyId`
  of the embedded template (of P⁺ under the path convention)"
  (SPEC@71fa9dcb:L12327-12329); computed by `md_codec::compute_wallet_policy_id`
  (decode.rs@71fa9dcb:L56-58). Not on the wire. Two cards with the same template and
  different deltas or tables have equal (0, 0) policy ids; the set id
  tells them apart (SPEC@71fa9dcb:L12352-12355).
- **per-shape display id** (mr: `shape k (id 3f2a9c01)`). Names one shape.
  "first 32 bits of `SHA-256("mr1/shape" ‖ B_k)`, B_k = fields a–h with the
  own-wallet flag cleared ‖ u8(n_k) ‖ the mapping as n_k 5-bit card seats
  (shape 0: 0 … n₀ − 1) ‖ u16be(total_bits_k) ‖ P_k, MSB-first, one zero
  pad; printed "shape k (id 3f2a9c01)" beside every address, member and
  block" (SPEC@71fa9dcb:L11238-11242). Not on the wire (layout.rs@71fa9dcb:L204,
  identity.rs@71fa9dcb:L310, card.rs@71fa9dcb:L1154, 4 bytes). Fold J leaves a first card's
  display ids unchanged (SPEC@71fa9dcb:L11136).
- **seat check** (mr: `sc:` + 32 hex in eight groups of four, e.g.
  `sc:fe28-2294-e1d5-c4f0-146d-9d55-9651-902f`; flag
  `--seat-check <[SET_ID:]@I=sc:HEX>`, app/common.rs@71fa9dcb:L675-683). Lets a holder
  compare a device record against a plate, "`sc:` and 32 hex digits (128
  bits) in two halves" (SPEC@71fa9dcb:L31496-31525). Key half: first 8 bytes of
  SHA-256 over `mr1/sc-key` ‖ set id (8 bytes) ‖ seat index i ‖ 32-byte
  chain code ‖ 33-byte key. Wallet half: first 8 bytes of SHA-256 over
  `mr1/sc-wallet` ‖ set id ‖ i ‖ n ‖ every seat's chain code and key
  (render.rs@71fa9dcb:L619-634, 704-710). Not on the wire. Not the removed `kc:` key
  check or the header's former `mr1/keycheck`, "removed, §9 Q14"
  (SPEC@71fa9dcb:L31496-31525).
- **set id** (mr: `set id: <16 hex>`; flags `--compromised`, `--hot-on`
  take an 8-hex prefix, SPEC@71fa9dcb:L27538). Names a template: "The set id names a
  template, its deltas, anchors and slot table, not a user: two users with
  the same keyless template, deltas and table share it" (SPEC@71fa9dcb:L12329-12331),
  and "**The set id names a set, not an engraving.**" (SPEC@71fa9dcb:L12343-12350).
  Computed (fold I, SPEC@71fa9dcb:L11231-11237) as the first 64 bits of
  `SHA-256("mr1/set" ‖ B)`, B being the header with the horizon, bundle,
  seat-letter and own-wallet fields cleared or omitted, the seat map and
  bundle list omitted, then `u16be(total_bits_k) ‖ P_k` per shape (layout.rs@71fa9dcb:L159,
  identity.rs@71fa9dcb:L254, card.rs@71fa9dcb:L1023). Not on the wire: computed. Stored in
  successor links as `pred_set_id` and in addenda as `parent_set_id`, 64
  bits each (SPEC@71fa9dcb:L11113-11122). Printed at decode.rs@71fa9dcb:L55, member.rs@71fa9dcb:L175 and mr-codec kits.rs@71fa9dcb:L3058. Not a
  wallet and not an engraving (see above); the seat map, horizon,
  own-wallet field and bundle list are outside it.
- **bundle-list entry** (mr header field). Points at a sibling card:
  kind 0 an mr1 card "by the first 32 bits of its set id"; kind 1 an md1
  card "by the first 32 bits of its `WalletPolicyId` (as `md decode` prints
  it)"; kind 2 a standard single-sig account (SPEC@71fa9dcb:L11480-11490;
  header.rs@71fa9dcb:L372-375, 1643, 1686). On the wire: yes. Kit notes print
  `md1 <8 hex>` (mr-codec kits.rs@71fa9dcb:L1860).
- **master fingerprint** (mr: 8 hex, Fingerprints TLV; shared with md,
  mk and BIP-32). The 4-byte BIP-32 fingerprint of a seed's master key.
  Written on every card unless `--no-fingerprints`. At recovery a key
  satisfies a seat "when its origin path equals the slot's and, if the slot
  declares a fingerprint, the key's plate carries that same fingerprint"
  (SPEC@71fa9dcb:L12804-12806); `create` refuses a seat map that disagrees with the
  keys' fingerprints, "equal fingerprint must go with equal letter, and
  different fingerprints with different letters", while `00000000` "decides
  nothing, §9 Q38" (SPEC@71fa9dcb:L15570-15577). `decode` prints "seat fingerprints
  (the Fingerprints TLV): @0 <8 hex>, @1 <8 hex>, …" (SPEC@71fa9dcb:L31218-31222).
  "A declared fingerprint ties no plate either: it confirms a seed, which
  derives it with its own passphrase, while a plate or record carries it as
  a free 4-byte label beside any xpub" (SPEC@71fa9dcb:L10851-10853).
- **letter** is also an identifier (A … P, the top 4 bits of BIP-39
  entropy; seat-map entries are 4 bits each on the wire). Defined in the
  first block.
- **device record** (mr: `[fingerprint/path]xpub`, accepted by `--keys`,
  `--keys-file`, `--sibling-keys`). A key record from a signing device. It
  carries no stub and so "prove[s] nothing about plates" (SPEC@71fa9dcb:L10912).
  `verify --keys` prints each plate's seat check "for the device record"
  (SPEC@71fa9dcb:L13031-13032).
- **template-id stub** and **policy-id stub**: see the md and mk entries;
  an mr1 plate stub ties the plate to the template, not the wallet
  ("a plate to the template, not to the wallet", SPEC@71fa9dcb:L10836-10837; stub
  forms SPEC@71fa9dcb:L11030-11040, per-shape SPEC@71fa9dcb:L11250-11262).

### md1 (descriptor-mnemonic)

- **chunk-set id** (md: `chunk-set-id: 0x<5 hex>`, encode.rs@c8bb97a5:L208). The top
  20 bits of the `Md1EncodingId`, MSB-first (chunk.rs@c8bb97a5:L177), in the chunk
  header (chunk.rs@c8bb97a5:L25). On the wire: yes.
- **Md1EncodingId** (md: `md1-encoding-id:`, inspect.rs@c8bb97a5:L103-147). 16 bytes:
  the first 16 bytes of SHA-256 over the canonical bit-packed payload
  (identity.rs@c8bb97a5:L40). Encoding-sensitive. Not on the wire.
- **WalletDescriptorTemplateId** (md: `wallet-descriptor-template-id:`;
  toolkit: "template id"). 16 bytes over the use-site-path declaration,
  tree and UseSitePathOverrides TLV; it "Excludes the header, origin-path-decl,
  `Fingerprints` TLV, HRP, and BCH checksum" (identity.rs@c8bb97a5:L56-60, 76). Key-stable.
  Not on the wire.
- **WalletPolicyId** (md: `wallet-policy-id:`, with
  `wallet-policy-id-fingerprint:`; mr: "(0, 0) policy id"). 16 bytes:
  SHA-256(canonical template tree bytes ‖ per-@N records)[0..16]
  (identity.rs@c8bb97a5:L127, 191). "Stable across origin- and use-site-elision;
  presence-significant on fingerprint and xpub axes". Not on the wire.
- All three are specified "each rendered as a 12-word BIP 39 phrase"
  (design/SPEC_v0_13_wallet_policy.md@c8bb97a5:L167-183, §5); md-cli prints 32 hex
  digits instead (format/text.rs@c8bb97a5:L321-352). See open question 1.
- **policy-id-fingerprint** (md: `policy-id-fingerprint: 0x…`, encode.rs@c8bb97a5:L233;
  text.rs@c8bb97a5:L347). The first 4 bytes of the `WalletPolicyId`; the same bytes
  an mk1 stub carries when the md1 card is keyed.

### mk1 (mnemonic-key)

- **chunk-set id** (mk: `--chunk-set-id`, 20 bits). Default: top 20 bits of
  SHA-256(canonical bytecode), MSB-first (string_layer/chunk.rs@13b81d3:L45-54). An
  encoder may use any other value; decoders accept any 20-bit value and only
  mismatch-check it within one card (bip-mnemonic-key.mediawiki@13b81d3:L317-329).
  mk-cli warns when a declared id differs from the derived one
  (cmd/mod.rs@13b81d3:L66-150; me-cli csid_warn.rs@1b502102:L28). The toolkit instead derives
  `stub XOR slot` (see toolkit). On the wire: yes.
- **origin fingerprint** (mk: `--origin-fingerprint`, 4 bytes, optional; the
  master fingerprint of the seed, key_card.rs@13b81d3:L40, consts.rs@13b81d3:L63). Header flag
  bit 2 clear means omitted (privacy mode). On the wire: yes, optionally.
- **policy-id stub** (mk: `--policy-id-stub`, 4 bytes, 8 hex;
  key_card.rs@13b81d3:L34, consts.rs@13b81d3:L60; mr: "policy-id stub"). The top 4 bytes of a
  16-byte md identity, form-aware: the `WalletPolicyId` for a keyed md1, the
  `WalletDescriptorTemplateId` for a keyless one (key_card.rs@13b81d3:L26-33;
  bip-mnemonic-key.mediawiki@13b81d3:L426-433). On the wire: yes, `stub_count` (1 to
  255) stubs. "an indexing aid -- not a cryptographic primitive". Not the md1
  bytecode hash (same lines). mr prints the (0, 0) stub for minting
  (SPEC@71fa9dcb:L10862-10870).

### ms1 (mnemonic-secret)

- **codex32 identifier** (ms: 4 characters after the threshold, wire
  positions `sep+2 .. sep+6`, envelope.rs@d12e569:L20). In v0.1 singles it
  is the type tag (`entr`, `hash`, consts.rs@d12e569:L36, 48); the reserved
  `seed`, `xprv`, `prvk` are never emitted (consts.rs@d12e569:L71). In K-of-N shares
  it is a random 4-character codex32 id that skips the blocklist
  (shares.rs@d12e569:L37-50, consts.rs@d12e569:L80). On the wire: yes. Not a digest of the secret.
- **share index** (ms: 1 character at `sep+6`; `s` for an unshared secret,
  consts.rs@d12e569:L23, envelope.rs@d12e569:L21). For shares: one of the 31 non-`s` bech32
  characters (shares.rs@d12e569:L28). On the wire: yes.
- **threshold** (1 digit at `sep+1`; `0` for a single, `2`-`9` for shares).
  Listed for completeness; it is a parameter, not a name.

### mt1 (mnemonic-transaction)

- **chunk-set id** (mt: `chunk_set_id`, 20 bits, W_SET_ID). "Top 20 bits of
  the transaction's txid, in its display form (§10.13 c)" (mt-codec
  string_layer/header.rs@0ea8bb9:L31; consts.rs@0ea8bb9:L45). On the wire: yes. Not a check of
  identity: `verify` compares the FULL txid, because the 20-bit id "is a
  **20-bit** check: 1 in 1,048,576 by accident, and **under a second to
  construct deliberately**" (SPEC_mt_v0_1.md@0ea8bb9:L515-520; mt-cli main.rs@0ea8bb9:L101-104).
- **txid** (mt: printed beside every report). The content id "**is** the
  txid (§10.13 c)" (SPEC_mt_v0_1.md@0ea8bb9:L511). Computed from the transaction;
  not stored in the wire format except through its top 20 bits.

### mnemonic-toolkit (`mnemonic`)

- **bundle-binding stub** (toolkit: `bundle_binding_stub`, cmd/bundle.rs@368ec33a:L1270;
  shown on engraving cards). The 4-byte stub of a reassembled md1: the
  `WalletPolicyId` prefix for a keyed card, the
  `WalletDescriptorTemplateId` prefix for a keyless one; "the single source
  of truth for the stub". Same value as the mk1 policy-id stub.
- **mk1 chunk-set id (toolkit derivation)** (synthesize.rs@368ec33a:L77-94). Top 20
  bits of the stub, XORed with the cosigner slot index so that cosigners with
  the same xpub still get distinct ids; the leading 16 bits stay equal
  across slots. Differs from mk-codec's payload-derived default; the mk
  BIP allows any 20-bit value and records this derivation as a note
  (`bip/bip-mnemonic-key.mediawiki`@13b81d3:L317-329, note L327).

### Other repos

- **refugium-wallet**: no identifier of its own. `mr-gui` and
  `refugium-view` show the set id and card digest (restore/texts.rs@b0086d5:L34-41;
  create/texts.rs@b0086d5:L199-201), and name the Core watch-only wallet
  `watch-` + the set id's first 8 characters (restore/run.rs@b0086d5:L30-34). `RowId`
  (create/mod.rs@b0086d5:L127) is a UI row key, not a card id.
- **mnemonic-engrave** (`me`): reuses the mk1 chunk-set id and prints it as
  `0x%05x` in manifests (me-cli manifest.rs@1b502102:L100) and `{:05x}` in warnings
  (csid_warn.rs@1b502102:L28). No id of its own.

### Retired or superseded

- **`kc:` key check** and **`mr1/keycheck`**: the r36 header key check, replaced
  by the seat check (changelog, SPEC@71fa9dcb:L1086-1135, SPEC@71fa9dcb:L1169; named removed at
  SPEC@71fa9dcb:L31496-31525).

### Naming points open for the owner

- One value, several printed names: md's `WalletPolicyId` (printed
  `wallet-policy-id:`) is mr's "(0, 0) policy id", and its first 4 bytes on a keyed card (of the
  template id on a keyless one) are
  md's `policy-id-fingerprint`, mk's `--policy-id-stub` and mr's "stub".
  This glossary keeps each tool's printed name and says they are one value;
  unifying the printed names would be a text change in three tools.
- Spelling of the stub: the mk BIP writes "Policy ID stub", the flag is
  `--policy-id-stub`, the mr spec says "stub". The glossary uses
  "policy-id stub".
- md's spec says each 16-byte id is "rendered as a 12-word BIP 39 phrase";
  md-cli prints 32 hex digits. The glossary states both until one is
  chosen.
