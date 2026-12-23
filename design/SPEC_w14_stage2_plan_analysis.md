# W-14 stage 2: public-plan analysis API

Status: **specification accepted by independent whole-artifact round 2** of
`8bd52aedea14f0c372cd702ab53ba7c6b2734172`, both slices0C/0I/0M/0N. Reports
were preserved verbatim in `32636c84` and `0d75e992` before this acceptance record.
The tested signature/fixture gate and exact-candidate CI pass; final integration
checks remain required. This accepts the specification only: the new analyzer,
route-specific proof and behavioral tests still await a reviewed slim plan/build.

Build correction accepted after scoped independent review: architect report `architect-w14-plan-hot-needs.md`,
preserved in `9cb6092b`, identifies inherited Important I-1: an admitted hot/quorum2
Needs fixture is impossible under the unchanged hot-seat rules. The correction
below preserves admission and prior owner rulings. R1 review304115d3 accepted
that correction; a separate inherited row-range fixture gap was fixed inbbd8b2ed
and R2 returned0C/0I/0M/0N (report w14-stage2-plan-hot-needs-correction-r2.md,
preserved inaa421189). Runtime build acceptance remains owed.

FIXED excision (mr spec §15, errata E67; W54, W69, W70): the FIXED field and
the creator-cannot-spend override and its retry are removed; the text below is
amended in place, and the Source baseline's "merged FIXED correction" names
that commit only.

Source baseline: MR `5b9a17bb42f2037449ef0e4026f1dddfebf86aca` (merged FIXED
correction). Wallet `f081c7bea12c9328c118575b8fe0ecdfcf054997` still consumes
mr-codec `eddde265af1b68d3d1e3b463c0ce004537af01d1`. These are different inputs.

Authority: coordinator `agent-reports/architect-w14-stage2-presitting-facts.md`
at `4375b697`, all six answers/nine acceptance obligations; frozen
`DESIGN_w14_refugium_roles_seeds.md` §10; and the narrow domain disposition in
`agent-reports/architect-w14-public-plan-domain.md`, preserved at `6f618c7d`.
Source maps are preserved verbatim at `77b4ad56` (normalization) and `7a757b12`
(semantics). They are reconnaissance, not implementation acceptance. The new
contract is API §3.8; §3.7 and the historical main-spec/design preambles stay
intact. The added signature module is `scripts/api-stub/plan.rs`; its types and
fields are normative, as the existing API signature stub is. This document
owns their meaning. A conflict between type and meaning blocks acceptance.

## 1. Domain and authority

The analyzer evaluates one prospective first card, containing one through eight
ordered refuges/shapes, before keys are available. It supports all six current
catalogue presets and structurally supported custom placeholder templates.
Addendum, successor and upgrade contexts return UnsupportedContext, never a
first-card approximation. It accepts no earlier-card strings or admitted
Card/KitCard, even when a source is declared to have an earlier origin.

It takes public declarations, not CreateRequest or secrets; no seed words,
passphrases, ms1 strings, public key bindings, Io, callback, pathname, arbitrary
Walk or spending tree is an API parameter. Custom templates contain placeholders,
not real keys. The function performs no filesystem/network/device/clock access,
never calls create, and returns no card, set ID, digest, display ID, address,
keyed descriptor, kit, plate, executable recovery advice or permission to mint.
Its parser may use the existing internal synthetic placeholder keys; none
escapes or is passed to actual create. An input text snapshot is already public,
resolved content; the caller must resolve every nested rows file before calling.
A snapshot ID without its exact content is not evidence of unchanged input.

Every conclusion is **known under the declared plan**, not admitted or verified.
Declared identity, possession, parentage and independence are not proved by a
matching letter, name, fingerprint or xpub. Planned phrase-group counts include
dependent groups and are not entropy-independence, card, kit or plate counts.
The existing admitted §3.7 seat-reference count (which represents hot by its
parent) has a different meaning and is not compared with this planned count.

Stage 2 includes its existing root-made and held-hot closure. General seat-grown
children/grandchildren and own-root extensions return UnsupportedDependency;
offline seed making belongs to stage 4. No-seat roots, pin-epoch and refugium-of
stay cut. An earlier source declaration imports no admitted chain membership,
layout, carried seat, root mask or hot history floor. Actual create still checks
all applicable history, keys, roots, roles, costs and admission guardrails.

## 2. Call, identity and status rules

The public function is `api::analyze_create_plan(req: &api::plan::PlanRequest,
network: api::Network) -> api::plan::PlanAnalysis`. Call on the existing codec
worker stack of at least `par::STACK_BYTES`. It borrows an immutable request;
its returned `basis` is an exact clone and `network` is the explicit argument.
There is no default network, success exit code, global creator override or
admitted-result wrapper. All added types live in `api::plan`.

PlanId is an opaque u64, including zero. Request, refuge, seat, person, group,
and source/tip IDs occupy separate namespaces. IDs within each list are unique;
a source ID reused with identical content is allowed, but different content
under that ID is InvalidGroups for group data or InvalidTemplate/InvalidRows
for its source. Identity follows neither names nor vector positions. Role
indices preserve request order and are never durable consent identities.
The GUI owns generations and ID allocation; the codec echoes and maps them.

PlanInput::Unentered is not a default or an empty value. Declared(None), an
empty declared collection, Independent and Undetermined are explicit choices
where their field permits them. Fact variants have these meanings:

| Fact | Meaning |
| --- | --- |
| KnownUnderPlan(value) | Exact conditional result for the supplied declarations. An empty collection is a real result, not a failed computation. |
| Incomplete(issues) | A required declaration is unentered. |
| Invalid(issues) | Entered data is malformed, contradictory, out of domain, or cannot describe the claimed structural plan. |
| Unavailable(issues) | Context/dependency/computation is unsupported, no epoch qualifies, or an analysis work limit prevents an exact result. |

Each non-known variant has a nonempty issue vector. Validate independently
entered prerequisites even when another is missing. For a fact with several
blocking prerequisites use Invalid before Incomplete before Unavailable, and
retain all discovered blocking issues, including the other categories. Do not
invent errors in an unentered field. A dependent fact propagates the original
issues and locations, not a fabricated negative answer. Locations carry the
refuge ID when unambiguous, input-list index where needed, field path, and
source ID/one-based line when parsing text. Field paths are request field names,
with dot-separated subfields; list indices have their separate field. Order
issues by request field declaration order, list index, then discovery order;
deduplicate identical issues when combining prerequisites. Diagnostic `detail`
is not a machine predicate or consent basis; code, location and fact variant
are. Existing parser diagnostics may supply detail without a new CLI wording.

Duplicate IDs/names are invalid, never silently repaired. A known group count
can coexist with incomplete provenance: counting declarations is not approving
a graph. A known person count can survive unavailable timing. There is no
`can_mint` bool; later GUI gates inspect every required current fact, including
individual alone cells. Unknown/exhausted facts never become Never, false,
zero quorum, empty paths or an all-seats invented minimum.

## 3. Input schema and defaults

The complete Rust declarations are in `scripts/api-stub/plan.rs`, included by
`api-stub/lib_stub.rs` inside `api::plan`. Its body is a signature stub only.
The following table supplies field semantics not expressible by Rust types.

| Input | Exact interpretation |
| --- | --- |
| context | Declared(FirstCard) is required for computed plan facts. Other declared variants are unavailable. Unentered is incomplete. |
| tip | Caller snapshot ID, height and median time in u32 units; no system clock or zero substitution. Use current `tip::check_tip` in Refuse mode and the policy's explicit accept_tip. Impossible height/genesis and non-overridable failures remain InvalidTip. Refusable tip discrepancy without consent is InvalidTip; permitted warning lines go to `notes` in codec order. |
| policy.room | None defaults to 16; Some(0) is explicit zero. |
| policy.horizon | None means the existing default 10 years. Some accepts 11 through 63 and requires at least one shape with an epoch axis on this first card; mixed axis/axisless shapes are permitted, as current create does. Explicit Some(10) is invalid, not the omission default. |
| policy.min_lead_days | Explicit u32, including zero. The GUI supplies 30 when selecting the existing default. Widen before deriving days × 144 blocks and days × 86400 seconds; use checked arithmetic. |
| template | Catalogue enum maps one-to-one to current TEMPLATE_PRESETS in its listed order. Custom contains immutable placeholder text and a source ID; same grammar/typing/sanity and bare-sh restrictions as the current codec. |
| slots | Explicit None (slot 0 only), Classic, or resolved Rows text. There is no implicit default table. Rows preserve source/line associations, normalize CRLF and use current blank/comment/operation grammar. Rows describe slots 1 onward, with implicit slot 0. |
| axis | All option fields explicitly supplied in Declared(PlanAxis). Omitted delta_blocks receives 52560 only for a catalogue template, even if delta_seconds is also supplied; identical Custom text receives no such default. Zero delta is invalid. An after() kind without its required delta is invalid under the existing evaluator; absence of a delta does not freeze that deadline. epochs only admits an otherwise unused delta; it is not an epoch selector. |
| anchors | Required iff that kind has a delta and no template after() of its kind. A redundant anchor or one without a delta is invalid. Height 1..499999999; time 500000000..2147483647. Validate actual rows' use of each delta; unused needs epochs. |
| own_wallet | Explicit vector of rows, validated and returned ascending without duplicates, with existing create own-wallet semantics and bounds. Slot 0 is not an own-wallet row. This does not supply open-slot or other actual admission consent. |
| name | Explicit optional name. Names are 1..40 Unicode scalar values, no control characters, no leading/trailing ASCII space, unique when present. Preserve exact case/text. A name is metadata; it never changes the symbolic spending script or card bytes. |

A context-independent declaration count is computed whenever its list/IDs are
valid, including known zero in an unfinished plan. Zero refuges makes layout
and required refuge analysis incomplete (Missing at refuges); more than eight
is invalid. The output has one refuge entry in request order even when invalid;
duplicate refuge IDs retain index-qualified diagnostics and never yield an
ambiguous mapping. No empty output is used to hide unanalysed entries.

## 4. Normalization and dependency graph

Share template catalogue expansion, numbering/canonical ordering, row parsing
and structural validation with the actual codec. Shape 0 establishes its current
first-occurrence typed-to-stored map. Each later shape translates known typed
numbers through that map, preserves otherwise unmapped numeric card seats,
canonicalizes sortedmulti/tap branches as current create does, and derives its
local-to-stored map. This is not a generic append allocator. Extend the map
exactly as current first-card create does; require a total one-to-one binding
for every stored seat used by the plan. Do not inherit the admitted view's
missing-map identity fallback. Card/local/typed seats remain distinct.

PlanSeat lists exactly those effective typed bindings, once each, with stable
seat IDs. Reject gaps, collisions, out-of-range numbers and extra/unreferenced
seat declarations. Maximum 32 stored seats and 16 template units per shape,
with the existing template restrictions. Shared seats retain one ID across
refuges. `mappings` is ascending by stored seat, and every path/seat ID can be
joined through it. Each normalized template is in shape-local placeholders,
with an explicit local_to_stored vector; no key-bearing descriptor escapes.
Names, group IDs or later vector positions are not a substitute for this map.

Rows must pass canonical-table/width/count/operation, member validity and writer
row checks needed for these facts. Merely using recovery-tolerant from_walk is
insufficient. Share the neutral structural portion of writer_table; its early
spending-cost enumeration is not the draft path-analysis contract. Do not let
that enumeration erase an otherwise exact Groups/Tree answer after signing-set
overflow. The actual writer retains its present cost/admission checks and order.
After epoch selection, validate row bounds/member validity at that epoch as
writer_policy does, without substituting an epoch for NoQualifyingEpoch.

Derived layout: base is zero; slot_count is 1..32 for each shape; slot_base is
the sum of preceding shape slot counts; total_slots is their sum plus room and
must be at most 256. A caller cannot override base/total. Return effective room,
horizon, deltas and their Explicit/CreateDefault/CatalogueDefault provenance.
Absent custom delta is Explicit(None). Store canonical row operations for rows
1 onward, even when the chosen table is a preset. Original input choice/text
remains in basis. An unentered/invalid earlier shape withholds mappings, total
layout and all later facts depending on them; it cannot silently disappear.

| Output | Required prerequisites |
| --- | --- |
| counts.refuges/people/groups | Their entered list's identity/name validity, independently of timing/provenance; no aggregate secret-independence claim. |
| normalized refuge | Its public structural fields, current/preceding normalization needed for numbering and slot base; invalid metadata makes this record invalid. |
| mappings | All templates and explicit seat IDs/typed bindings; group assignment is not needed to number a seat. |
| layout | All shape slot counts, policy, normalized axes/horizon constraints; context must be first-card. |
| tip | Entered tip, explicit network, policy accept_tip and existing tip validation. |
| timing | Normalized refuge, layout, tip and lead. |
| paths | Those prerequisites plus Selected(epoch), exact slot-0 evaluation and complete ID mapping; people/groups/holdings are not needed. |
| seats | Paths plus entered seat-group bindings, relevant group provenance/letters and role holdings. |
| alone/needs/creator | Paths plus complete supported group graph and relevant people/roles/holdings; one cell may separately exhaust collaborator search. |
| counts.paths | Every refuge's paths known; never a sum with unavailable refuges silently omitted. |

Required dependencies are conservative at list/graph granularity: a missing
role's holdings withholds all holder conclusions, not just that person's row.
It does not erase independent script paths, declaration counts or normalization.
Unsupported non-first-card context withholds all computed structural/spending
facts while independently valid declaration counts can remain known.

## 5. People, groups and supported closure

Person names follow existing role-name grammar: nonempty, no whitespace or
`, : # =`. Distinct person IDs cannot share a name; one person may have several
roles. Roles preserve first-occurrence person order for output/tie breaks;
there is exactly one creator role and its person has no other role. Repeating
a person/role is invalid. Every role references a declared person; every person
has at least one role. Helpers hold no groups. Heir and cosigner roles
have nonempty explicit holdings; creator and executor may explicitly hold none.
Missing role/holdings data is incomplete. Unknown group references, duplicate
holdings within a role or direct holdings of a Root source are invalid. Root
sources belong implicitly to the creator under stage 2's root mode. This API
neither creates kits nor declares role/bundle admission complete.

Each PlanGroup denotes one intended phrase group. IDs, not letters, deduplicate.
Independent groups have A..P letters; equal letters for distinct IDs do not
merge them or verify fingerprint qualification. A Root has no seat letter.
RootChild names that Root, a B..P child letter, current/earlier origin and a
PlanIndex. The existing root derivation is 24 words; no new length choice is
introduced. HotChild names an ordinary Independent or seated RootChild parent,
12 or 24 words, current/earlier origin and an index; its letter may explicitly
be None until selected. Unentered letter/provenance is different from that
explicit pending hot letter. None is invalid for an ordinary group.

Root indices, when supplied, lie in this network's existing Walk-2b window:
270028 + 4096 × coin through that value + 4095 (coin is the current codec's
network coin). Hot indices are 0..15. Supplied indices are declarations, not
proof of a successful search. Two distinct IDs cannot claim the same
(parent/root, word length, index) deterministic child. Within this request/network, each pair (root group ID, planned child letter)
identifies at most one RootChild group ID. Distinct IDs claiming that pair are
InvalidRoot regardless of Current/Earlier origin, Undetermined indices, or
equal/unequal supplied indices; locate the second child's declaration and never
merge them silently. Reusing this root child across seats uses one group ID.
Supplied-index consistency still applies across different letters. This rule
neither merges independent groups by letter nor verifies a supplied index from
a secret root. Pending indices do not prove equality of different supported
relationships; different planned root-child letters remain conditional.
Root masks are disjoint by letter. Their letter-based meaning also forbids
declaring a root-made letter as another independent group on this card: that
would contradict the actual mask, not establish fingerprint disambiguation.
Independent groups may still share a letter when no root mask claims it. Each
root must grow at least one non-hot
seat, and every declared root child must fill a non-hot seat. Root-made letters
retain the current T6 cosigner/no-role restrictions. These are InvalidRoot when
entered data contradicts them, Incomplete when necessary holdings are missing.

A root never fills a seat. An unseated hot parent is permitted only when it is
Independent. There is at most one active hot-child group and one hot seat; its
known letter differs from the parent and other occupied letters, as current hot
selection requires. Missing hot letter does not prevent topology-only closure;
letter-dependent output/validation stays incomplete until it is supplied.
Cycles, hot-as-parent and unsupported depth are not generic graph closure:
contradictions are invalid; explicitly deferred kinds are unavailable. An unused
Root or RootChild/HotChild is invalid. An otherwise unused, fully declared
Independent group is retained and counts once, granting no seat or kit.

Before returning holder conclusions, the sole HotChild seat must occur in exactly
one refuge and pass the existing hot-seat test on that refuge's normalized walk,
using its local seat number. A declared structural contradiction is InvalidHot at
groups.origin and the HotChild's group-list index, with the refuge ID when uniquely
attributable; valid independent counts, normalization, mappings, timing and script
paths remain available under §4. Missing prerequisites stay incomplete. A pending
child letter or index does not waive this structural requirement. Actual history,
derived keys and admission remain outside this public structural check.

A Root with a letter, or bound to one or more seats, is InvalidRoot at the
Root's groups.origin and group-list index, not at groups.letter or seats.group.
A RootChild whose root is undeclared, or is an Independent, RootChild or
HotChild group (itself included), is InvalidRoot; a HotChild whose parent is
undeclared, or is a Root or HotChild group (itself included), is InvalidHot;
each at that child's groups.origin and group-list index. A RootChild parent
that fills no seat breaks its own seat rule instead: InvalidRoot at its
groups.origin. An undeclared group ID in seats.group or roles.held_groups stays
InvalidGroups at that field and list index.

Count all uniquely declared group IDs, including roots and hot children, once.
Examples: one group reused by three seats in two refuges counts 1; two independent
B groups count 2; root R, its cold B and D, and B's hot child H count 4; adding an
unused independent F counts 5. Missing multiplicity/identity is incomplete;
duplicate IDs are invalid; incomplete provenance does not erase a known list
count. None of these counts certifies a valid graph or real distinct secrets.

Closure is exactly the current stage-2 rule. Combine a person's direct holdings
across roles. An ordinary holding grants every seat bound to that group. Holding
a cold parent or its hot child grants the hot seat; hot-only possession grants
no parent. Creator additionally obtains root-made non-hot seats. Root regrowth
of a cold parent alone does not transitively add its unheld hot child. Do not
extend closure merely because a derivation could physically be performed.

Index Undetermined with complete supported provenance permits conditional
topology facts. It is not admitted SeedForm::Root(index: None), which means an
earlier-card root. Current versus Earlier stays explicit even when an index is
pending. Later chosen index/provenance joins the comparison basis; actual key
arrival always invalidates GUI consent. No recovery command is printed for an
undetermined or unverified draft relationship.

## 6. Spending, ordering and creator facts

Evaluate slot 0 at the explicitly selected provisional first-receivable epoch.
Return collapsed paths in current member_paths order, numbered from 1; path
seat IDs and seat rows follow ascending stored seat. Quorum is the exact fewest
signing seats, never a count of people, phrases or independent entropy sources.
Who has current typed meaning, including RequiredWith's stored seat numbers.
Path conditions preserve raw locks and Opens preserves the actual typed display
projection. Holder rows retain all (person ID, request role index) matches in
role order. They are declarations and not a fresh kit or verified seed column.

Alone rows are in first-role person order. signs_nothing is true precisely when
the person's closed seat set is disjoint from all refuge seats, with empty
cells. Otherwise one cell per path: Alone if satisfied; Never if disjoint from
that path or no combination of other people suffices; With uses the fewest
other people and the lexicographically first role-order index list on a tie.
Before searching, a failed all-people union test establishes Never exactly.
For a remaining combination search, allow at most PLAN_COLLABORATOR_STEPS
(65536) candidate subsets per cell, cardinality then lexicographic order. The
first satisfying subset is exact. Exhaustion before a proof gives that cell
Unavailable(CollaboratorLimit), not a larger With list or Never. A proved answer
on the 65536th candidate is allowed. Actual reporting keeps its existing
unbounded semantics when sharing this helper.

Needs rows use the existing path-major, person-minor order for each quorum >=2
path that a person alone satisfies. The witness starts with that person's
closed seats on the path and drops seats ascending whenever satisfaction
survives. It is inclusion-minimal, not promised minimum-cardinality. Return
witness group IDs once in first retained-seat order in held_groups, and
root/letter associations in root-declaration order with letters ascending.
Only a creator's root-attributed seats go into from_roots; a noncreator directly
holding a root child still has that child in held_groups. A retained hot seat
contributes the hot child's group and letter, even when access comes from holding
its parent. Do not replace that witness group with the parent. Preserve current
root attribution; this witness is not a list of phrases the person directly holds.
A pending hot letter is not invented: resolve it and reanalyze at the actual
binding boundary before the final letter projection in section 9.

An admitted hot-containing path needs only its hot key, so the public Needs
emission predicate never produces a hot witness. The child-not-parent identity
rule still binds the shared neutral witness projection. Test it below the
quorum-based emission predicate with a supplied retained-seat witness, explicitly
as an internal projection fixture rather than a supported public plan or admitted
card. Never construct an admitted KitCard to reach that test seam.

Creator Holds means at least one held seat of this refuge, not alone quorum.
Otherwise search paths in returned order for the first path whose seat set is
nonempty and wholly contained in the creator's closed set. Return Regrow with
that path's number and root/letter associations. Return NoHeldSeatOrRegrowPath
only if no such path exists; an earlier unqualified path does not stop the
search. This is the conditional W-LOUD classification. It
must not be paraphrased as an Alone result: a creator with only two root-made
seats of a sole 2-of-3 path can be Alone yet fail this all-seats Regrow predicate.
Missing provenance or exhausted analysis cannot establish the negative case.
Planned W-REGROW is qualified information without a
checkbox or executable recovery command; the later GUI owns W-LOUD presentation.

## 7. Timing and bounds

Use try_first_receivable_epoch, preserving its error/None/Some distinction.
No axis selects epoch 0 under existing semantics. None becomes a known
PlanEpoch::NoQualifyingEpoch, with dependent paths Unavailable(NoQualifyingEpoch),
not epoch 0 and not known empty paths. Public arithmetic/domain/row failures
are invalid; computation exhaustion is unavailable. Required timing data may
be incomplete without making an independent person count incomplete.

Keep normalized room/total/base, horizon, deltas, anchors and own-wallet
alongside the selected epoch and tip ID/values. A lock reached at that
tip (reached as `SPEC_refugium_mr1.md` §6 *Ranges and bounds* defines
it: a time lock equal to the tip's median time is not) remains in
conditions with reached=true even though current Opens omits it; an
unreached one has reached=false and Opens names it.
Height locks and time locks are distinct. WaitBlocks uses encoded block units;
WaitSeconds is the exact decoded seconds (encoded relative units ×512), not a
height estimate. For conditions retain the strongest value of each kind, in order: height,
time, block wait, time wait when present. This is the effective conjunction,
not a node-ID serialization. Opens keeps the existing projection: height/time
when unreached, followed by one relative-wait display for the larger converted
wait; the distinct raw block/time waits remain in conditions. The codec's date conventions remain those of the source:
height band endpoints use 570/630 seconds per block; relative block display
uses 540 seconds; absolute time formats as current typed output does. These are
estimates about policy conditions, not a promise about a funded UTXO or opening
date. Each delta duration field calls current guard::delta_duration with only its
respective delta present; absent delta returns None, not the no-delta string.

Analysis is not a dry-run admission guarantee. In particular both current actual
late-unlock tiers still run across all applicable slots, with the hard past-2140
refusal before the overridable late-unlock refusal. No draft status suppresses
these or sets accept_late_unlock. The API returns
facts useful for review even where a later spending-cost/admission check may
refuse; it does not label such a plan mintable.

## 8. New-route analysis-limit proof

A successful admitted-card STOP-A proof is not a proof for these public inputs.
The implementation must establish each of the following for its own route and
preserve concrete evidence in the build receipt:

1. Template parsing/normalization and unit_walk produce fresh unique node IDs;
   clone slot 0 into one immutable evaluator/tree, with all IDs below that walk's
   template ID limit. Check complete local-to-stored-to-ID mappings. Do not accept
   caller trees or use a missing-map identity fallback.
2. Call member_key_sets on that exact tree. Its successful collapsed member_paths
   enumeration must precede interpreting signing-set overflow. Distinguish the
   collapsed 4096-path cap from the signing-set 4096-set cap.
3. Signing-set overflow may have an exact Groups or Tree solution. Prove counting
   states fit the collapsed bound on the same unique-ID tree: independent child
   ID universes make union composition injective, and the counted lock sets are
   supported by unrestricted collapsed walking. Include intermediate threshold
   DP states, not just the final result. A counting error is unavailable, not
   None interpreted as unsatisfiable, `.unwrap_or(path.keys.len())`, or false.
4. Strengthen the internal counting-result distinction where necessary so a
   missing lock witness, exhaustion and tree error cannot be confused. On a
   proved analyzed path, impossible invariant failures become
   Unavailable(InternalInvariant); never emit a plausible default.
5. Collapsed exhaustion is Unavailable(CollapsedPathLimit). Near-limit recurrence
   probes that are not representable/admissible templates are labelled internal
   proof tests; they do not masquerade as supported public fixtures. Independently
   exercise representable threshold overflow with exact expected results.
6. Bound collaborator search separately (§6); STOP-A proves no bound on subsets
   of people. Mutate exhaustion to Never, quorum to all seats, path failure to
   empty, missing-map to identity and absent epoch to zero; each compiled mutant
   must fail a named behavioral row while the control passes.

Reuse shared neutral codec computations, including actual typed reporting's
path/quorum, holder closure, needs and creator predicates. Do not construct an
admitted KitCard from pretend inputs or duplicate a policy interpreter in the
GUI. Extraction must preserve actual admission order, callback boundaries and
output; no fallible preparation moves earlier just to satisfy draft analysis.

## 9. Comparison and later GUI ownership

PlanAnalysis supplies basis, normalized fields, ID maps and facts. It is not a
key-verification or consent service and has no comparator accepting secret
CreateRequest. The GUI's later specification owns the frozen actual input/key
snapshot, rebuilding the effective public declarations/mapping, generations,
per-refuge confirmations, worker replies and final result gate.

Before actual creation, real public bindings are matched to stable seat IDs,
not letters/names. Refresh the tip, reconstruct the effective public request
(including every file's resolved contents), rerun analysis and invalidate consent
on key arrival/replacement even if the resulting script facts match. Store exact
public key records in the GUI's frozen actual-request basis, not this API.
Changing source ID alone need not claim semantics changed, but content equality,
input generation and binding checks remain mandatory. Network, context, person/
role/holding, supported provenance/index, template/order/mappings, timing choices,
name and effective epoch/conditions all participate in reviewed basis.
Display-only reorder with identical mappings is distinct from input reorder.

Final comparison projects actual typed results as follows; compare every kit's
copy for consistency, not only an arbitrary successful-looking callback:

| Planned fact | Actual counterpart and qualification |
| --- | --- |
| Refuge ID/order/name | Explicit frozen ID-to-shape map, RefugeView.shape/name; new display IDs are additions, never draft comparands. |
| Normalized inputs/layout | Frozen effective CreateRequest/scalar and resolved file inputs, mapped through the returned typed/stored/local associations; final typed output alone cannot reconstruct every original choice. |
| Epoch/paths/quorum/Who/Opens | RefugeView.epoch and every PathView, in path order, stored seats translated through the explicit mapping. Raw reached conditions absent from typed Opens are compared through the frozen normalized policy/epoch/tip, not invented output fields. |
| Seat holders/provenance | SeatView and exact role/group-to-actual seed-reference bindings. Fingerprints and resolved derivation indices are additions requiring reanalysis/qualification, not evidence that a public declaration was verified. Root numbers map to ordered root IDs; hot's parent-based SeedForm is not its child's group identity. |
| Alone/needs/creator | Translate person names via the unique frozen name-to-ID mapping and root numbers via root IDs; compare all ordered facts and witness attribution using the Needs projection below. NoHeldSeatOrRegrowPath has no returned view to compare: W-LOUD refuses the run (mr spec §15). |
| Group count | No equality to §3.7's seed-reference count; compare the declaration/binding inventory instead. Extra unused declared groups are not assumed kit contents. |

For comparison with NeedsLine.held, map each group in PlanNeeds.held_groups to
its chosen retained seat-seed letter, deduplicate equal letters and sort
ascending, matching actual reason_parts. Group order and multiplicity remain in
PlanNeeds: neither is inferred back from the actual lossy letter vector. Compare
group identity and multiplicity separately through the frozen group-to-seat and
actual-binding inventory. This includes a root child's group held directly by
a noncreator; it is not removed merely because its origin is RootChild. Map
from_roots IDs to actual root numbers and compare their ascending letter lists
separately. A parent-held hot witness maps to the child's group/letter, never
the parent's; pending hot letters must be resolved and reanalyzed first.
Thus stored-seat witness [D,B] projects to [B,D], and distinct independent B
groups project to the one letter [B] without being merged as groups. The later
GUI specification owns executing this exact projection in its final-result gate;
the API's admitted ordinary parity fixtures pin both representations independently.
Hot closure/seat attribution and empty Needs are pinned using an admitted hot
fixture; the child-not-parent witness projection is pinned separately at the
shared neutral seam described in §6.

Actual create_typed runs on fully supplied frozen inputs. Its refusals retain
their normal gates.

Only final success, the expected minted value and consistent final semantic
facts permit minted/kit state. Early captured values on failure are unusable for
saving/handover/funding/engraving. On divergence retain diagnostics, invalidate
affected confirmations and return to review. Consent is per stable refuge:
shared changes invalidate all affected refuges; remove/recreate, rename, actual
input reorder and stale replies cannot transfer it. Tip changes require rerun;
retention requires unchanged displayed conditions and consent basis. Reopening
an unchanged screen/display-only reorder does not erase consent. The later GUI
phase owns executing these UI/orchestration tests; this API phase cannot claim
them delivered or demand cold words online to verify public bindings.

## 10. Independent fixtures and required rows

All fixtures are public synthetic signet data. Default Q is tip ID 900,
height 1250000, median time 1800000000, lead 30 days, room None, horizon None,
accept_tip=false; off-mainnet anchor warnings are retained. Explicit None slot
table, no own-wallet rows, unnamed refuge unless stated. IDs are
chosen by the fixture, never minted identities. Ordinary groups have distinct
IDs and explicit Independent origin. Each case declares its people/roles and
holdings; a negative case omits only the stated prerequisite.

Catalogue cases pin path seat sets/quorums independently of shared reporting:
owner-heir variants have paths ({0},1),({1},1); 2of3-heir variants
({0,1,2},2),({3},1); 3of5-2heirs variants ({0,1,2,3,4},3),({5},1),({6},1). These numbers are
stored seats of catalogue identity normalization. At Q their first epoch is 0.
Use one creator holding every ordinary group for no-W-LOUD positive controls;
role variation cases below test the actual closure, not that convenience.

| Row (phase W14S2PLAN) | Independent expectation / required cases |
| --- | --- |
| w14s2_plan_catalogue | All six catalogue choices return the pinned paths/quorums, one refuge each, layout S+16, default delta52560 and no minted output. Raw identical Custom text has no default delta; its absolute locks without explicit delta are InvalidAxis, not an epochless success. |
| w14s2_plan_mapping | F0=`wsh(or_d(pk(@1),and_v(v:pkh(@0),after(1260000))))` with explicit delta52560; F1=`wsh(sortedmulti(1,@2,@1))`; F2=`tr(@0,{pk(@2),and_v(v:pk(@1),older(52560))})`. Known typed map1→0,0→1,2→2; local vectors [0,1],[0,2],[1,0,2]; shared seat IDs retained; three refuges, six total collapsed paths, layout3+16. Change order/content and require changed association/basis. A literal that aliases a known stored seat must not invent another stable seat. |
| w14s2_plan_people_groups | Alice creator holds A, Bob cosigner holds B plus bare executor role, Carol cosigner holds C: 3 people/4 roles/3 groups. Same B group at three seats/two refuges counts1, two distinct B IDs count2; root+two cold children+one hot counts4, unused independent adds1. No kit-count or entropy claim. |
| w14s2_plan_partial | Vary context, tip, policy, template, rows, group, origin and holdings to Unentered independently; exact dependent facts incomplete, unrelated counts/path facts preserved by §4. Explicit empty holdings differ. Mixed invalid+missing+unsupported selects Invalid with all discovered issues; no unknown becomes zero/Never/empty. |
| w14s2_plan_invalid | Duplicate IDs/names, unknown references, mapping gaps/collisions, malformed custom/row op or width, >8 shapes/>32 seats/>16 units/>32 slots/>256total, invalid name/axis/horizon/own row, helper holding, missing/duplicate creator and creator second role all fail with the named category. Empty refuge list is incomplete; no silent pruning. Distinct RootChild IDs sharing one root/letter are InvalidRoot even before indices are selected; reuse one group ID for shared seats. |
| w14s2_plan_holds_not_alone | Sole 2-of-3 path, creator holds only one independent seat: creator Holds, creator cell With(first sufficient other person), not Alone. Other people separate; ties follow role order. |
| w14s2_plan_regrow | Seatless creator with root R growing the sole path's B seat: Regrow(path1,R:B), creator Alone and heir holds B. Two roots filling a 2-of-2 path return both root/letter associations. Sole 2-of-3 with only B,D root-made and independent F: creator Alone but no full-path Regrow; exact negative classification preserved. Later-path control: `wsh(or_i(pk(@0),and_v(v:pk(@1),after(1260000))))`, delta52560, independent A@0 held by a cosigner, root R's B@1 held by an heir, creator holds none: ordered paths{0},{1}, creator closure{1}, Regrow(path2,R:B). An unqualified path1 must not stop the search. |
| w14s2_plan_root_hot | Root R grows seated B,D; B is parent of sole hot H seat. Creator's root closure includes B,D but not unheld H; directly holding B or H grants H; hot-only grants no B. Missing root/parent provenance incomplete; unsupported SeatGrown/Grandchild/OwnRoot unavailable; unused root/root-grown unseated parent invalid. Use structurally valid hot branches. Hot in a root-only multisig unit, a multikey branch, an enclosing other-key conjunction, a threshold-hidden branch or more than one refuge is InvalidHot; known independent script paths/counts survive. Pending hot letter/index has the same structural boundary. |
| w14s2_plan_pending_indices | Complete root/hot relationship with Undetermined index supports topology facts; supplying legal index updates basis. Earlier is distinct from Current+Undetermined. Duplicate deterministic child, invalid root-window/hot index/word length and known letter collision invalid. Pending hot letter does not block topology but cannot be displayed as verified/chosen. Distinct child IDs for one root/letter are InvalidRoot with both indices pending, one pending, unequal legal indices274124/274125, or mixed Current/Earlier origin; locate the second child. A single shared B group at two seats is valid and its holder obtains both seats. Declaration counts can remain known while graph-dependent facts are Invalid. |
| w14s2_plan_timing | Custom `wsh(or_i(and_v(v:pk(@0),after(1260000)),and_v(v:pkh(@1),after(1312560))))` with explicit delta52560 at Q: epoch0 locks1260000/1312560; at height1260000: epoch1 locks1312560/1365120. Custom after(1250100), explicit delta52560 and lead0 at Q retains height+100 and band T+57000..T+63000; at height1250100 with lead0 reached=true and no Band in Opens. 144-block wait displays 77760 seconds of duration; time-wait unit512 retained as seconds, and combined height/time/wait conditions keep kind/order. |
| w14s2_plan_no_epoch | Public custom after(499999999), delta52560, valid tip height499999999, lead30: known NoQualifyingEpoch, unavailable dependent paths; never Selected(0). Missing/invalid tip distinct. Row member/range failure is not no-epoch success. |
| w14s2_plan_limits | Representable 8-of-16 threshold: 12870 signing subsets, one collapsed path, exact quorum8 after set overflow; variant 8-of-(15keys+older) has two collapsed paths with exact minima8/7. Internal lock-set recurrences 7-of-14=3432 versus7-of-15=6435 and products64×64=4096 versus64×65=4160 test cap boundaries, with representability explicitly separate. |
| w14s2_plan_invariants | Internally assert unique IDs and immutable same-tree/mapping prerequisites; fault injection for missing mapping, reused IDs, counting failure and collapsed exhaustion returns unavailable, never fabricated facts. Compile-fail client cannot supply Walk/Path/Card/CreateRequest or omit network. |
| w14s2_plan_collaborators | Small exhaustive independent set oracle verifies minimum/ties and never proofs. Deterministic search-step hook exercises exact answer at budget, exhaustion one before answer, impossible all-person union and signs_nothing; only exhausted cells unavailable. No STOP-A claim for this search. |
| w14s2_plan_needs | One person's two held groups on a 2-of-3 path: quorum2, Alone, held witness in stored order; mixed direct/root witness and multiple-role union; redundant-seat deletion pins inclusion-minimal behavior and root attribution. With stored seats D/B/F and a 2-of-3 path, holder of D/B has planned witness[D_id,B_id] and actual held letters[B,D]. Two distinct B groups retain two planned IDs but project to[B]. A declared hot seat on a 2-of-2 threshold is InvalidHot for holder facts, with independent script paths retained; a structurally valid hot branch has quorum1 and contributes no Needs row. The internal child-not-parent projection case belongs to the private companion identified in the build plan, not an admitted hot/quorum2 fixture. |
| w14s2_plan_actual_parity | Public ordinary fixtures with real synthetic signet bindings: map normalized draft to actual accepted create_typed and compare all shared facts plus independent expectations. Refused create without keys remains refused/empty typed kits. Actual raw/typed/CLI output and refusal/callback order unchanged, including no-epoch, both late tiers and post-callback failure. Key-only root cases retain actual qualifications, no fabricated proof. Pin admitted needs projections independently for reversed D/B order and distinct same-letter B groups; do not compare raw ID-order to the deduplicated actual letter list. A separately admitted parent-held hot fixture pins child seat attribution, closure, quorum1 and empty Needs in every kit; the neutral hot-witness projection is not claimed as actual admission parity. |
| w14s2_plan_comparison_basis | Snapshot clone/normalization distinguish network, indices/origin, roles/holdings, template order, rows contents, room/horizon/lead/name/tip; pending additions do not impersonate old values. Public-key change is explicitly later GUI ownership, not an API promise to accept or compare keys. |

Fixture preflight executes only existing codec primitives/independent arithmetic
and signature constructors before review. It cannot call the unimplemented API.
The slim plan turns every row above into behavioral RED/GREEN tests, records
exact discovered counts, and carries fault/mutant checks. A static PASS is not
runtime proof. GUI-specific architect obligations 6–9 remain separate GUI rows:
actual-key mapping, renewed consent/generations, complete global-override set,
identical retry and final-success gate across real/fake CreateApi seams.

## 11. Build impact and acceptance

1. Add only this distinct API/types; normalize immutable public inputs and
   implement per-fact partial/error/dependency rules. Tests cover catalogue and
   multi-refuge facts independently, including original numbering fixtures.
2. Share neutral normalization, path/holder/timing/creator computations with
   actual reporting; preserve actual output/admission/callback order. Renew the
   route-specific analysis-limit proof and test bounded collaborator search.
3. Implement every W14S2PLAN row, independent expected values and compiled
   negative mutants; maintain required current CLI/API/core suites and CI gates.
4. Preserve comparison projections and all later GUI obligations in the handoff;
   update its consumer pin only in the GUI phase after this API merges.

Each numbered item has an owned owed-to-build FOLLOWUPS record until its GREEN
commit and independent whole-diff acceptance. Specification review covers the
whole artifact/types/fixture/gate/TRACE surface, not only prose. The next plan
is slim and carries step order, coverage map, tests that change and executable
gate; it adds no new product decisions or implementation bodies. No runtime
source, dependency, card format, CLI flag or printed text changes in this spec
phase. Machine checks state their exclusions and must reject deliberately bad
signatures, missing rows and changed expected values before review. Two
complementary independent reviewers, zero Critical/Important, and the applicable
final-head checks are required before each artifact is accepted.

The committed specification gate is `bash scripts/gate-w14s2-plan-spec.sh`.
It checks 17 row bindings/6 catalogue variants/four owned debts, seven static
negative probes, Rust1.85 signature check/clippy/doc, six existing-primitives/fixture-shape
oracle tests, a deliberately wrong fixture assertion, and compile-fail calls
for a secret-bearing request and omitted network. It does not call the new API,
prove its graph/closure/counting algorithm, run the whole production suite or
accept GUI behavior. The mapping preflight uses independently spelled canonical
later templates; it does not test the future multi-shape normalizer. The build
still owes that behavioral row. The internal lock-set arithmetic probes are
not public-template admission claims.
