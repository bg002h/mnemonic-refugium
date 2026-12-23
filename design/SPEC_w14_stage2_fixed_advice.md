# W-14 stage 2: FIXED migration-advice correction

Status: **implemented, independently accepted, merged and installed**.
Specification review r2 is preserved in0cb30a62; build whole-diff reviews
f9612824/a1d46587 both returned0C/0I. Toolkit manual121 mergedc0a99dfb first;
MR127 carried the held spec125/plan126 into master at5b9a17bb after exact-head
CI and mergecheck passed. Installed mr reports5b9a17bb. The inherited FIXED
Critical and owned build debt are closed; the main-spec grammar Minor remains
deferred. Completion evidence: `agent-reports/w14-stage2-fixed-completion/receipt.json`.

**Amended (gift excision, `SPEC_refugium_mr1.md` §14; errata E63).** Brian ruled the
gift refuge out (W23, W24). This note's gift and birthday wording is replaced as
§14 states; the two gift-named acceptance rows are renamed and moved off the
`gift` role. FIXED itself is unchanged.
`SPEC_refugium_mr1.md` remains normative. Historical runtime baseline:
`8bd88d90920cfcdea3447b6b8b6866dd3525c0b0` (typed-results PR124).

## 1. Problem, authority and scope

A FIXED kit says its coins stay where they are, yet its closing checklist tells
the holder to send change and other UTXOs to the current epoch. Moving the
published FIXED fixture from epoch 0 to epoch 1 changes its heir lock from
height 1,260,000 to 1,312,560. The card remains valid while the remaining funds
open later. This is inherited Critical
`w14-fixed-refuge-migration-advice`.

The independent architect disposition is coordinator commit `044904fa`, report
`coordinator/agent-reports/architect-w14-fixed-migration-ownership.md`. It replaces
STOP-A Q2's earlier Minor grade, preserving owner D1/D6 and MD6: FIXED is metadata
in the shapes input and kit notes; it is not a card bit. Card-only `current`
keeps its existing behavior. The frozen W-14 design record is not edited.

This correction covers ordinary rollover advice, its destination clause and
the toolkit manual. It introduces no CLI flag, wire field, address algorithm,
automatic movement, GUI action or public request/result field. Existing
admission, signing-path classification, card identities and typed callback
boundaries remain unchanged. Ordinary payments and necessary recovery from
compromise remain possible. The later GUI consumes the corrected guidance.

## 2. Policy and terms

ETERNAL means the holder intends routine rollover to a later epoch. FIXED
deposits keep their intended epoch, the epoch their depositor chose. FIXED does not mean epoch 0
for every deposit, and a current-epoch calculation does not change that choice.

Do not roll a FIXED refuge's other, unspent outputs forward as routine
maintenance. When an ordinary spend leaves change in that refuge, keep the
source member's epoch and spending policy. Do not change epoch, shape or slot
solely to evade an address refusal. An explicit deadline override, when needed
and intentionally chosen, admits the same requested epoch; it is not an
instruction to choose a new one. Existing relative-wait explanations remain
applicable to newly created outputs. No unchanged-opening-time guarantee is
made for a new output with a per-deposit wait. This follows the output-age
semantics in [BIP 68](https://github.com/bitcoin/bips/blob/master/bip-0068.mediawiki#specification),
checked against its primary source on 2026-10-31.

The card does not establish FIXED/ETERNAL. A card-only command must make its
rollover advice conditional on the kit's choice, even when the supplied seeds
identify an owner rather than an heir. If that choice is unknown, confirm it
before choosing a rollover destination. Heir-only and compromised-card
destinations retain their existing distinct rules; FIXED is not a reason to
leave funds exposed to a compromised key.

## 3. Exact ordinary-rollover text

Replace the ordinary `MIGRATE_ON_SPEND` text by this single logical line:

> migrate on spend: ETERNAL refuges only. Check the refuge's kit notes before following this advice; if its choice is unknown, confirm it first. For an ETERNAL refuge, when you spend from an older epoch anyway, send the change and this member's other UTXOs to the current epoch at the same slot (slot 0 when `mr address` refuses that slot as open, §7a) in the same transaction; migrate in a low-fee period after the new epoch opens, not at the deadline; a consolidating sweep links this member's UTXOs on chain and, in `wsh`, reveals the heir key and deadline. FIXED funds are not rolled forward (§7a).

This retains the existing ETERNAL slot fallback, fee and privacy information.
It does not apply that fallback to FIXED. References to this text in the
normative specification and manual must carry the same limitation.

## 4. Create and upgrade checklist

At the existing migration item's position, after the Coldcard instruction and
before the following checklist items, derive an advice block from the current
card's shape metadata and each shape's own epoch-axis presence. Do not use the
existence of another shape's axis to give an epoch-less shape rollover advice.

For each FIXED shape with an epoch axis, ascending by shape number, emit one
checklist item (with the existing item indentation and prefix):

> refuge <k> is fixed: no routine rollover. Leave other unspent outputs at their intended epoch. Any change kept in this refuge stays at the source member's epoch and policy. Ordinary payments and recovery from compromise are still possible (§7a).

Then handle shapes with an epoch axis that are not marked FIXED in this run:

| Current metadata | Ordinary-rollover item |
| --- | --- |
| No such shape | Omit it. |
| At least one such shape, no FIXED shape on this card | Emit §3 once. |
| At least one such shape and any FIXED shape on this card | Emit §3 once, prefixed by `refuge <k>: ` for one eligible shape or `refuges <k-list>: ` for several; list only the eligible shapes, ascending, separated by comma-space. |

An entirely epoch-less card gets no new advice-block items. Existing per-refuge
FIXED notes remain, including for epoch-less shapes. The block is scoped to
the card being emitted: a later card must not infer missing metadata from
older cards, names, display IDs or fingerprints. The conditional kit-choice
qualification in §3 still applies when metadata is unavailable on a carry-over
or upgrade path. Unmarked metadata is not cryptographic evidence of an earlier
holder's choice.

`create_typed` returns precisely the corrected printed checklist items, in the
same order and with the same `  - ` prefix. Existing kit notes, `RefugeView::fixed`
and callback positions keep their contracts. No independent GUI-only rewrite
may conceal a contradictory CLI instruction.

## 5. Card-only spending recipe

Changing the trailing migration paragraph alone is insufficient. The stock
Core recipe's DESTINATION clause must also avoid treating the current epoch as
the automatic destination of an ordinary owner/co-signer run.

For a non-compromised, axis-bearing recipe classified as owner/co-signer or
unknown holder, add this line after the recipe heading/network configuration
notes and before step (1), with the actual source member's epoch and slot:

> destination choice: FIXED or ETERNAL is not stored on this card. Before returning funds to this refuge, check its kit notes: FIXED keeps epoch <e>, slot <s>, this run's shape (on a card of two or more shapes, give `mr address` this run's `--shape` on this card; without it, `mr address` gives shape 0; on a live card that replaces a retired source card, give the live card's shape that replaces this run's, whatever its number) and the same spending policy; ETERNAL may use the current epoch. If the choice is unknown, stop and confirm it. An address refusal is not permission to choose a later epoch or a different policy (§7a). For an ordinary owner/co-signer spend from a retired source card, §5f's live-card recovery destination takes precedence; never return funds to that retired card.

The owner/co-signer DESTINATION clause becomes:

> the address chosen for this spend; when returning funds to a refuge with epochs, keep FIXED funds at the source member's shape, epoch and policy, or use the current epoch for ETERNAL rollover; confirm this choice from the kit notes before selecting a rollover destination (§7a). For an ordinary owner/co-signer spend from a retired source card, §5f's live-card recovery destination takes precedence; never return funds to that retired card.

The unknown-holder clause first retains its heir alternative, then the
ordinary-spend rule:

> if you are an heir spending after the owner, an address of a wallet of your own, never this card's; otherwise, the address chosen for this spend; when returning funds to a refuge with epochs, keep FIXED funds at the source member's shape, epoch and policy and use the current epoch only for ETERNAL rollover confirmed by the kit notes (§7a). For an ordinary owner/co-signer spend from a retired source card, §5f's live-card recovery destination takes precedence; never return funds to that retired card.

The known heir and compromised DESTINATION clauses, their separate guidance,
signer/path classification, lock fields and actual Core command construction
remain unchanged. A non-compromised axis-bearing member still prints §3 in
its existing location; its first words restrict it to ETERNAL. Epoch-less
members get no migration item or new destination-choice line. The ordinary
DESTINATION clause's explicit “with epochs” qualification still permits their
normal address choice.

These are text changes, not new signer authority or a stored policy inference.
Preserve the public enum/signature surface; an internal variant name must not
be used as evidence that a card chose ETERNAL.

## 5a. Dependent migration, deadline and retired-card guidance

All routine migration instructions in normative §7a are for kit-confirmed
ETERNAL refuges, including the per-funded-member duty, deadline schedule,
current-epoch destination, slot fallback and prohibition on reusing relict
addresses. They do not apply to FIXED deposits/change. Keep factual opening
information and the distinct ordinary-payment, heir and recovery rules.
Migration inside an old, uncompromised set is likewise conditional on ETERNAL.
Card-only `current` retains its computation and output; the advice directing a
holder to that query must not use its answer as proof of their choice.

The non-ended branch of `handout::deadline_current_line`, reached after a
deadline refusal in `address` and non-spending `member`, becomes this line:

> FIXED or ETERNAL is not stored on this card: confirm the choice from the kit notes. For ETERNAL receiving or rollover, take the epoch for this slot from <current command>. For FIXED funds, keep the intended shape, epoch and policy: check that this run's `--shape` (shape 0 without it) is the source member's shape, or, on a live card that replaces the source's card, the shape that replaces it; `--accept-deadline`, if intentionally chosen, retries that same member, and other guardrails still apply (§7a).

Replace <current command> with the same concrete backticked output currently
produced by `current_command`; do not print a placeholder or change its argv.
Keep the ended-slot branch, the refusal/consent behavior and all other guards.
The test executes the retained query for the ETERNAL option and an explicitly
consented same-member request for the FIXED option. Neither text nor test helper
performs an automatic consent/retry or treats the query as recorded kit choice.

The retired-card page `an-heir-finds-a-chain-in-the-kit` (§5f) retains its known
heir and unknown-heir external-wallet alternatives. Replace only its ordinary
owner/co-signer selector and explanation with:

> when it gives the ordinary owner/co-signer destination without the heir alternative (you sign on the owner's path, with the other keys), send it to an address `mr address` gives on the live card, never to the retired card that held it. This retired-card recovery rule takes precedence over the ordinary FIXED/ETERNAL return-funds and migrate-on-spend advice; those instructions do not authorize returning funds to the retired card.

The retirement sentence added to §5's choice line and ordinary destination
clauses expressly applies to the ordinary owner/co-signer route. It does not
override a known heir's external wallet or the unknown-holder heir alternative.
Preserve chain completeness, successor admission, kit-distribution checks and
shape replacement mapping; source/live shape numbers need not coincide. The
runtime page in `crates/mr-codec/src/fold_j_pages.in` and the toolkit manual must
carry the same rule. A substring replacement in the old test is not proof that
a holder can follow this page to the right live-card or external destination.

## 6. Acceptance obligations

New fixtures use signet and published test material. Expectations must be
independent of the new advice helper, not only CLI/typed text equality.

<!-- fixed-rows-begin -->
| Test row | Kind | Required result |
| --- | --- | --- |
| `w14s2_fixed_all_fixed` | O | One FIXED axis-bearing shape 0: exactly its §4 item and no ordinary-rollover item. Two distinct FIXED axis-bearing shapes 0 and 1: exactly their §4 items in that order, no ordinary-rollover item, existing FIXED kit notes retained. Restoring the unconditional axis-only checklist item must fail this row. |
| `w14s2_fixed_eternal` | O | One or several unmarked axis-bearing shapes: exactly one unprefixed §3 item, no FIXED item; the independent expected string includes the ETERNAL limitation and kit-choice condition. |
| `w14s2_fixed_mixed` | O | Shared seats do not merge policy: FIXED shape 0 plus unmarked axis-bearing shape 1 yields the shape-0 §4 item followed by §3 prefixed refuge 1: . Adding distinct unmarked axis-bearing shape 2 changes that prefix to refuges 1, 2: . An epoch-less FIXED shape does not get a §4 item but still causes eligible shape numbers to be printed. |
| `w14s2_fixed_epochless` | O | All epoch-less, both with and without FIXED metadata: no §3/§4 items. A mixed card with epoch-less shape 0 and FIXED axis-bearing shape 1 gets only the shape-1 §4 item; its epoch-less member gets no new destination-choice or migration line. |
| `w14s2_fixed_epoch0_destination_runs` | W | Execute the published signet FIXED heir create (`--role bob=heir:H`, generic `after(1260000)` fixture) plus member/address operations, using an index for address and intentional same-epoch deadline consent where required. Epoch 0 receive and change descriptors retain after(1260000); prohibited epoch 1 gives after(1312560), distinct addresses. Follow the corrected choice to epoch 0, not the current epoch. No real transaction is made. |
| `w14s2_fixed_epoch1_destination_runs` | W | Execute a member/address journey with intended epoch 1: retain after(1312560), not epoch-0 after(1260000) or epoch-2 after(1365120). Assert the choice line names epoch 1 and source slot, and the chosen receive/change policy is preserved. |
| `w14s2_fixed_seatless_creator_runs` | W | Execute a FIXED seatless-creator case (`--role alice=creator`, `--role bob=cosigner:A`, `--accept-creator-cannot-spend`, exit 0) and the FIXED heir fixture's heir-only holder case; retain genuine opening facts and inherited co-signer/heir classification. For a known heir-only route, §5 adds no choice line and the external no-change destination remains. Execute an appropriate source member operation and retain the existing printed recovery-command execution coverage. Retain the retired-source known-heir page journey and its external no-change destination, separately from the ordinary owner/co-signer live-card route. |
| `w14s2_fixed_owner_destination_runs` | W | Execute an owner/co-signer axis-bearing spending recipe: exactly one §5 choice line before step (1), actual source epoch/slot, exact qualified owner DESTINATION. Follow its FIXED option via an executed same-epoch address operation; retain the ETERNAL option. Removing either FIXED limitation or using the current epoch in the concrete line must fail. Add a retired FIXED-source owner/co-signer journey: execute the page's member operation with its real chain and held-seat inputs, recognize the new ordinary clause, and derive the allowed live-card destination with required consents and replacement mapping. The source-epoch line must not override retirement. |
| `w14s2_fixed_unknown_destination_runs` | W | Execute the same card with public plates only: exact unknown-holder DESTINATION, heir alternative first and FIXED/ETERNAL kit choice, plus concrete source epoch/slot before step (1). Follow each admitted ordinary option via member/address operations; no key or display identity infers FIXED/ETERNAL. Removing the FIXED limitation must fail. On a retired source, an unknown-holder heir-page reader still follows the heir alternative to an external wallet, never the live-card ordinary branch or the retired source; execute the page/member operation and assert its selector and precedence independently. |
| `w14s2_fixed_compromised_runs` | W | Execute an admitted compromised-card recovery recipe using existing public signet test data: no ordinary migration or new choice line; exact inherited external DESTINATION and destination rule; preserve signing paths and command lock fields. Follow the existing printed recovery command with all required inputs, retaining its expected exit/result. |
| `w14s2_fixed_address_refusal` | P | At the FIXED deadline the requested source address refuses without consent, admits the same source epoch with intentional deadline consent, and matches its source policy. Exercise a distinct refusal (for example a slot whose paths cannot receive); neither the new text nor its execution helper retries a different epoch/shape/slot to conceal it. Assert the full §5a conditional refusal advice from both address and non-spending member consumers. Execute the retained printed current command with its real required inputs for ETERNAL, and separately retry the intended FIXED source member with explicit deadline consent. Independently retain epoch-0/1 locks 1260000/1312560; removing the FIXED qualification must fail even if identity/current parity still passes. |
| `w14s2_fixed_typed_parity` | A | On signet all-FIXED, all-unmarked, mixed and epoch-less create requests, assert independent §3/§4 expected items, order and two-space dash prefix, then CLI/existing API/typed result/checklist callback equality. Keep kit notes, RefugeView::fixed and callback counts/order unchanged. |
| `w14s2_fixed_card_current_unchanged` | A | The same public input differing only in FIXED metadata produces byte-identical card strings/set id/digest; execute current on both with identical public tip/lead inputs and assert identical outcome/output. The kit/checklist distinguishes the metadata; signatures and ordinary admission remain unchanged. |
| `w14s2_fixed_later_metadata` | O | Execute a later-card create and an upgrade with absent earlier FIXED metadata: no inferred FIXED item; any ordinary migration item retains the kit-choice condition. Also exercise available current shape metadata independently of older card names/IDs. Existing lineage/admission checks still apply; no new flag or inference. |
<!-- fixed-rows-end -->

These fourteen rows belong to **W14S2FIX**, independently of the ten accepted
W14S2API rows. The typed-parity row belongs to `crates/mr-codec/tests/api.rs`;
the other thirteen belong to a registered CLI integration module. A row may
have multiple cases; the gate counts exact compiled test names, not cases.

Execute any printed commands whose words change, and follow the corrected
destination choice through executed member/address operations. Keep the
existing Core recipe execution coverage; this repair changes no Core command
construction. If implementation changes one, it owes execution of that change.
Preserve complete runtime regression coverage, signatures, TRACE and the
owning repositories' existing gates. The slim plan must name exact tests,
discovery/count checks, RED reasons and the mutation assertions. No funds
movement on a real wallet is needed or authorized for these tests.

## 7. Delivery and dependencies

Fold the minimal normative §7a and affected recipe/checklist wording before
independent specification review. Update the corresponding TRACE obligations
and record build ownership without changing the frozen history preamble.
Then independently review the slim plan, implement test-first, and obtain
whole-diff acceptance at 0C/0I with final-head validation.

Update mnemonic-toolkit's mr chapter in lockstep. Merge the reviewed toolkit
manual first, then pin that master merge in MR's `ci/toolkit-manual.rev`.
The later GUI specification must start after this correction and the separate
public-plan analysis API both merge; it must consume the accepted correction
and preserve per-refuge FIXED choices in checklists and routine actions.

The inherited Critical closes only after the correction, tests, independent
review and required manual integration are accepted. This draft closes none
of those obligations.

## 8. Build impact and inherited tests

1. Change the advice predicate/block in `mr-codec/src/app/create.rs`, the
   ordinary text, destination clauses, choice line and deadline-current advice
   in `mr-codec/src/handout.rs`, and the retired-card page in
   `mr-codec/src/fold_j_pages.in`. Paths are relative to `crates/`. Preserve
   current-command argv, Core construction and public fields/signatures.
2. Write the fourteen W14S2FIX tests before the implementation and prove their
   intended failures. Run the complete regression gate, the two advice mutants
   above, a mutant that substitutes epoch zero in the nonzero intended-epoch case,
   and a mutant restoring the unconditional deadline-current remedy. Retired
   page cases must reject the old ordinary selector or a missing retirement
   precedence while preserving both heir alternatives.
3. Update old expected advice only: CLI tests in `fi_final.rs`, `m11_member.rs`,
   `m13a_create_close.rs`, `jf_items.rs`, `jf3_items.rs`, `fj3_member.rs`,
   `fj3_pages.rs`, `pr34_journeys_r4.rs`, and codec `jf3_items.rs`; deadline-helper expectations in CLI
   `m11_address.rs`, `jf4_items.rs`, `jf5_items.rs`, `jf6_items.rs`,
   `jf8_b_advice.rs` and `jf8_pr63.rs`; snapshots in
   CLI `m11_golden.rs` and any other existing run that contains these exact
   changed lines. Preserve each test's other assertions. The slim plan records
   exact discovered names/snapshots and all required execution helpers.
4. Seven unchanged legacy TRACE rows quote spec text this erratum removes:
   `m11_member_migrate_on_spend_text`, `jf15_member_forspend_migrate_every_run`,
   `jf15_member_forspend_heir_sweep_line`,
   `jf15_member_forspend_cosigner_no_heir_line`, and
   `jf15_member_forspend_heir_line_any_min_lead`,
   `m14_regtest_migration_per_member`, and
   `m11_member_print_migration_deadline`. The spec-only quote exceptions
   name exactly these rows. The build re-quotes them to §7a's qualified text,
   updates affected expectations, and removes their quote exceptions. Where
   re-quoting touches a printed-command row, execute its advice/printed command
   and remove its old run exception too; do not add legacy run exceptions.
5. Update toolkit's mr chapter for the same FIXED/ETERNAL distinction,
   same-epoch change and later/card-only metadata limitations. Preserve ordinary
   payments and compromise recovery. Merge toolkit first and then update MR's
   manual pin. The inherited Critical is not closed by a spec-only merge.

The specification gate checks the seven exact text blocks against the normative
body, the unchanged frozen preamble, the fourteen-row inventory, TRACE quotes
and run classification, checker tests, whitespace and the docs/CI guard. Its
PASS is not a runtime, regression, fixture or design-acceptance claim. The
published signet reproduction is preserved in coordinator evidence; no new
executable command block is asserted by this focused specification. A later
build's gate must discover and execute the exact new rows, not merely count
this table.


## 9. Round-1 response scope

C-1 extends the original correction to all dependent routine migration duties
and deadline-current refusal advice; `current` itself stays unchanged. I-1
repairs the executable retired-card page and makes the ordinary recovery rule's
precedence explicit. Its added sentence is qualified to ordinary owner/co-signer
spending so it cannot override either heir alternative. The fourteen named rows
remain; their cases expand and the address-refusal row now owes execution of
its printed query. Legacy quotes newly stranded by the normative erratum remain
explicitly owed to the build. Both Minor findings are recorded in FOLLOWUPS:
main-spec grammar upkeep is deferred; RED/control accounting belongs to the
slim plan and does not manufacture baseline failures for working controls.


## 10. Known specification-before-build CI and landing

On response candidate `cc4f957c`, Linux ran 4,461 tests: 4,458 passed,
three failed and 34 were skipped. Windows ran 4,442: 4,439 passed, the same
three failed and 34 were skipped. The failures read the normative page text
and compare it with the still-unchanged executable page:

- `fi10_pointer::fi_help_prints_the_thirteen_procedures_word_for_word`
- `fj3_pages::fj3_proc_list_and_help`
- `fj3_pages::fj3_proc_page_heir_chain`

All three are owned by build impact (1)/(3): update the retired page and its
exact rendering, preserving and strengthening the actual recovery journey.
They must pass at GREEN; keep their assertions active. All other required jobs
passed; macOS was skipped with a successful run decision. The retained CI
receipt is `agent-reports/w14-stage2-fixed-spec-ci-red.json`. This explicitly
is a RED runtime gate, not specification implementation acceptance.

Apply the established W-14 landing mechanism (coordinator architect report
`architect-2026-10-28-pr112-landing.md`, preserved in `389b1ab2`, and the stage-2
author brief): after independent specification acceptance, hold PR125 unmerged,
branch its slim plan and build from their reviewed predecessors, and land all
three through the build PR's single green merge. Toolkit's reviewed manual
merges first, then MR pins that master commit. The build earns full validation,
0C/0I whole-diff review and final-head CI before merge. Prove the held spec/plan
heads are ancestors of master before closing their PRs and deleting merged
remote heads. Keep local worktrees and branches. If master moves, merge it into
the build branch and revalidate affected inputs; do not rebase the reviewed
spec/plan history or merge a RED specification to master.
