# W-14 stage 2 typed-results build plan

Accepted at spec/plan and independent implementation review (0C/0I), merged
in PR124 at 8bd88d90 after final-head CI. Runtime base:
`ac87bc01b2104fdefeadb4f39423acd58b007032`. The initial signature clarification
is `a1f158cf`; its stub passed check, clippy and rustdoc on Rust 1.85.0.
The architect's disposition is recorded in
`agent-reports/architect-w14-stage2-typed-contract.md` (`1068ce19`): three
questions answered, no prior ruling changed. Its exact clarifications are folded
into the API specification/stub. Those sources govern this plan. This plan
contains no implementation.

First independent reviews are preserved in `29acbb59` (contract, 0C/2I) and
`4e908a81` (plan, 0C/1I/1M). This fold adds the missing seed-reference qualifier,
explicitly limits the no-key path, and adds complete multi-refuge refusal
coverage. Re-review accepted the contract/plan: spec r2 `4d86d575`, plan r2
`f3140f76`. Whole-diff runtime and contract/test reviews accepted e13ad997 at 0C/0I
(reports preserved in db308160 and 06b01de8); the implementation evidence
record indexes complete validation. No implementation fold was requested.

## Scope and contract

Deliver `api::create_typed`, its public types and four default Io callbacks under
API spec §3.7. Structured role, refuge, seed, path and refusal data comes from
the existing decisions and models. Printed output, card bytes, CLI flags,
request behavior, refusal ordering and the existing API remain equivalent.
No dependency or wallet-wire change is required. The toolkit manual pin stays
valid because this work changes no CLI text or flag. Stage 2 GUI implementation
follows this API delivery; later W-14 stages extend its types additively.

The source contract is `design/SPEC_mr_codec_api.md` §3.7 and
`scripts/api-stub/lib_stub.rs`. The six original Typed results TRACE rows are
acceptance obligations, including every fixture/variant named by
`w14s2_typed_matches_print`; a small happy-path sample does not close that row.
Additional rows below cover callback ordering, exact stdout fields, shape-error
metadata and the late-unlock follow-up. All new synthetic inputs use signet and
published test data. Existing historical test fixtures are not reinterpreted as
real wallets.

## Steps and checkpoints

1. **Contract and gate.** Record the architect's decisions; apply exact needed
   corrections to the API spec/stub and this plan. Keep the unrelated frozen
   mr-spec history preamble unchanged. Validate the signature stub and TRACE
   checks, then obtain independent spec/plan review. Persist each review before
   its fold. This phase does not claim production API behavior.
2. **RED API obligations.** Append the named tests to the existing
   `crates/mr-codec/tests/api.rs`, using its large-stack runner. Use reusable
   request/fixture helpers, including the existing CLI fixtures' public keys and
   parameters where applicable. Before the API exists, the expected RED is a
   compile failure for missing typed API symbols. Record that failure once;
   do not call it a runtime assertion failure. Runtime regression/mutation legs
   are still required after compilation succeeds.
3. **Typed data and capture.** Add `api/typed.rs` matching the reviewed stub;
   add `TypedOutcome`, `create_typed`, Capture fields and forwarding in `api.rs`;
   add default no-op methods in `app/io.rs`. Build refuge views using the same
   `kits/refuges.rs` path enumeration, holder aggregation, signing predicates,
   root provenance, first epoch and date calculations as the printed tables.
   Extract shared computations where needed; never reconstruct these facts from
   report prose. Keep one kit per role and per-person spending aggregation.
   Preserve the seed reference's optional fingerprint qualifier, including a
   printed zero fingerprint; it is display data, not verification evidence.
4. **Creation integration.** Prepare complete KitView content and plate lines
   using shared formatting in `app/create/kitrun.rs`, preserving numbering and
   secret-note placeholders. Wire the reviewed callback boundary in `create.rs`.
   Classify gift failures from their Error variant, creator failures from
   computed refuge IDs, shape-file errors at their parser location, and the two
   late-unlock tiers at their guard decisions. Keep all other failures untyped.
   Emit checklist/other-plate callbacks at their corresponding output sites.
5. **GREEN and discrimination.** Run the acceptance rows by exact name and count,
   then the full required gate. Prove that the new tests detect a missing
   callback, wrong failure kind, omitted kit/holder and a wrong spending datum;
   use isolated temporary mutation worktrees/targets and keep their diffs/logs.
   Include a typed-only truncation of QMS3's refused-refuge vector from `[1, 2]`
   to `[1]`, preserving the variant and all CLI/error text. The unmutated control
   passes; the mutation must compile and fail the complete-vector assertion.
   Record revision, mutation diff, selected-test count and assertion failure.
   Do not change legacy golden values to accommodate an unintended output drift.
6. **Whole-diff review and integration.** On the final implementation head, run
   independent review in at most two complementary slices: data/decision
   correctness and contract/test discrimination. Re-grade inherited findings
   whose affected text changes. Resolve Critical/Important findings, file Minor/
   Nit follow-ups with an owner, and revalidate affected gates after any fold.
   Deliver and integrate only with the repository's final-head CI/review checks.
   Update the coordinator and implementation handoffs before beginning GUI work.

Each RED/GREEN boundary is a signed, pushed checkpoint. Record exact revisions
and check results in the implementation report; do not merge RED checkpoints.
One implementation owner writes this phase. Reviewers write only their own
reports unless given a separate, nonoverlapping assignment.

## Acceptance inventory

All rows are registered through the existing `api` module in `codec_tests`.
The coverage source is the indicated API-spec paragraph plus the full TRACE
Rule cell; expected data is not duplicated in this plan.

<!-- gate-rows-begin -->
| Test | Count | Contract/coverage source |
|---|---|---|
| `w14s2_typed_kitview_refuges` | 1 | §3.7 types table; QMSF kit/refuge/path/seat fields |
| `w14s2_typed_alone_spend` | 1 | §3.7 alone/needs; X, QOH, TS and helper rows |
| `w14s2_typed_creator_verdict` | 1 | §3.7 creator verdict; Holds, one/two-root Regrow and admitted Never in every kit |
| `w14s2_typed_failure_kind` | 1 | §3.7 failure; QMS `[1]`, QMS3 `[1, 2]`, exit 1, empty kits, one complete forwarded refusal, accepted override control and unchanged result/deferred/immediate stderr |
| `w14s2_typed_band` | 1 | §3.7 opening parts; exact QOH band and unlocked path |
| `w14s2_typed_matches_print` | 1 | Entire original TRACE fixture/variant matrix plus qualified same-letter seed references; API/result/text parity |
| `w14s2_typed_callback_order` | 1 | §3.7 clarified callback boundary, forwarding, early refusal, no-key refusal with no callbacks, and complete captured kits |
| `w14s2_typed_late_unlock` | 1 | §3.7 LateUnlock/Past2140, shape identity, override, precedence and API/text parity |
| `w14s2_typed_shapes_errors` | 1 | §3.7 invalid/duplicate name/fixed metadata; unrelated shape errors remain untyped |
| `w14s2_typed_stdout_fields` | 1 | §3.7 exact string boundaries, notes placeholder, per-role plate ownership, checklist and same-letter fingerprint qualifiers |
<!-- gate-rows-end -->

These ten rows form W14S2API: the six previously owed API rows plus four new
clarification rows. Existing phase W14S2 retains its 89 implemented CLI/codec
rows, including the eight late-unlock rows. The full suite keeps all of them.
No existing test expectation or fixture value is scheduled to change. Any
necessary change must first be justified against the unchanged-output contract.

## Validation coverage

The phase gate is `scripts/gate-w14s2-api.sh`: invoke it with `bash` and the
argument `spec` for the specification gate, or `implementation` for the product
gate. `GATE_LOG_DIR` selects the retained evidence directory. It uses
`scripts/w14s2-api-inventory.py` to compare this table, TRACE and nextest's
compiled JSON discovery; `scripts/test_w14s2_api_inventory.py` rejects missing,
duplicate, ignored, unselected and misplaced tests with adversarial fixtures.
The phase gate has a specification mode (inventory, signature stub,
TRACE quotes/runs and checker self-tests) and an implementation mode adding
compiled test discovery, all ten exact API rows, full nextest, doctests, fmt,
clippy, rustdoc and vendor checks. A missing, duplicated, ignored or unselected
required test fails the implementation inventory. The CI test job exercises
that inventory, so deleting a required test cannot silently reduce coverage.
Before implementation the compiled inventory deliberately fails because the
ten tests have not been written. Its absence failure is not a runtime RED.
The existing Core regtest and toolkit-manual jobs remain required alongside
Linux/Windows CI; skipped jobs are reported as skipped and accepted only under
the repository's run-decision policy.

The gate does not prove that assertions implement their Rule cells, that an
expected datum was derived independently, or that mutation cases fail for the
right reason. Independent review and the recorded discriminating cases cover
those questions. Spec-mode success is not implementation completion. Signature
stub success alone does not establish production signature/behavior parity.

STOP-A's bounded source argument is preserved in
`agent-reports/w14-stage2-typed-analysis-limit-recon.md`. Using the same admitted
slot-0 refuge pipeline retains its prerequisites. This phase does not add a new
analysis-limit behavior or close unrelated FIXED migration advice by assertion.
