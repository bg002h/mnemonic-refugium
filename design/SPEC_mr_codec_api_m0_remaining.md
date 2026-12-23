# SPEC: the `mr-codec` library API, what is left of M0 (`mr-gui-m0-library-api`)

> **Status: GREEN at R0 r3, 2026-11-29 (0 Critical / 0 Important;
> `design/agent-reports/R0-m0-remaining-r3.md`). Earlier rounds:
> `R0-m0-remaining-r1.md`, `R0-m0-remaining-r2.md`, both folded.**
> **Built 2026-11-29 (phases M0R-0 to M0R-5), provisionally, in draft
> PR 254, before Brian's rulings on section 9: the scope stays subject to
> them.** GREEN commits and TRACE rows (`api_m0r::m0r_*`) by phase: M0R-1
> `91f853697` (`api::current`, `api::longest_lead`), 10 rows; M0R-2
> `9220769be` (`api::hand_out`), 16 rows; M0R-3 `09692b21d` and its review
> fold `18594a480` (`api::verify_plate`), 11 + 3 = 14 rows; M0R-4
> `abb42c4e5` (the typed additions to `api::create_typed`), 9 rows: 49
> rows (the plan's 46 = 10 + 16 + 11 + 9, and the fold's 3). M0R-0:
> `47675e2b8`, `07aaeec3c`. Review folds: `1d9e668f5`, `56ac7d2fe`,
> `18594a480`, `694b4e19e`. Reviews:
> `design/agent-reports/whole-diff-mr-M0R-0.md` to `-M0R-4.md`,
> `-M0R-3-r2.md`; the whole round, `whole-diff-mr-M0R-final.md` (0 Critical /
> 0 Important / 8 Minor, the eight folded, not re-reviewed). Golden
> replays: `design/mr-codec-api/golden-M0R.txt`.
> R0 r2 compiled every type
> and function text of sections 3 to 6 as a stub in scratch but the
> closing-checklist hook (section 6.3); no later fold changed a type text.
> R0 r3's six Minors are wording in the plan's steps.
> **Amended 2026-11-29 after the build's whole-diff review of M0R-3**
> (`design/agent-reports/whole-diff-mr-M0R-3.md`, I-1, I-2, m-1, m-4,
> m-5): section 5.2 gains `PlateProblem::KeyGap`; section 5.3 step 5
> gains it after `NoSeatPath` and a second case of `Binding`; section 5.5
> is new. `PlateProblem` is `#[non_exhaustive]`, so the variant is
> additive. No other section changes. The M0R-3 re-review
> (`whole-diff-mr-M0R-3-r2.md`, m-1) qualified one sentence of section 5.5.
> Base: `origin/master` at **`25051a06b`**: every path,
> line number and item name below is at that commit unless it says
> otherwise. Scope is the controller's recommended reading, **pending
> Brian's ruling**: only what the ruled API spec allows and what needs no
> new ruling. Section 9 lists everything left out and the ruling each item
> needs; that one table is the whole list Brian rules on. Build plan: `design/IMPLEMENTATION_PLAN_mr_codec_api_m0_remaining.md`.
>
> This is an API spec for `mr-codec`. It changes no rule of
> `design/SPEC_refugium_mr1.md` ("mr1" below), no card byte, and nothing
> `mr` prints. Where an item rests on mr1 text, the section and the text
> are quoted.

Inputs read for this draft:

- FOLLOWUP `mr-gui-m0-library-api` (`design/FOLLOWUPS.md` L1192-L1208), the
  original ask. Its status line and much of its call list are stale
  (section 1.1).
- `design/SPEC_mr_codec_api.md` ("the API spec"; rulings MD-1 to MD-13,
  2026-10-18). It binds this spec; where the FOLLOWUP and it differ, it
  wins.
- Four verification reports of 2026-11-28 in the project's shared folder,
  `mr-library-api/`: `verify-inventory.md` (what is built),
  `verify-design.md` (contradictions and what needs a ruling),
  `verify-prs.md` (open PRs) and `verify-corpus.md` (the golden replay
  `scripts/golden/`: what it compares, and in its section 6 the three
  things the harness needs before it can be this build's gate). M0-pre is
  that replay (inventory section 1; API spec section 7); the plan's phase
  M0R-0 makes the three harness changes and runs it first.
- refugium-wallet `design/IMPLEMENTATION_PLAN_mr_gui_v1.md` Lane M
  (L993-L1167 at refugium-wallet `4c15de86`), read as intent.

## 0. Summary

Four additions to `mr_codec::api`, each a new call or new typed data beside
what exists. None changes an existing call's result.

| # | Addition | What it gives mr-gui | Section |
|---|---|---|---|
| 1 | `api::current`, `api::longest_lead` | `mr current`'s answer per slot as data; the lead mr1 §7a step (2) tells the holder to rerun at | 3 |
| 2 | `api::hand_out` | An address or member with each guardrail refusal typed by kind, in a receive or a §7a destination mode, and the longest lead on a lock-up window refusal | 4 |
| 3 | `api::verify_plate` | One mk1 plate or key record checked against a card: the seats it fits, whether the card's own key confirms each, and an enumerated problem | 5 |
| 4 | Three fields on `api::TypedOutcome` | Per row, the hand-out consents the row needs and "checked to epoch c" as data; the request's `check_all_epochs` echoed; the closing checklist as items | 6 |

Left out, with the reason and the ruling needed (section 9): the M0a
collect-mode diagnostics model, `create_plan`, cancel and progress, any
cargo feature, M0d's sitting calls, the consent-line parser and the
"consented <date>" composer, the seed-text matcher move, `plates_to_destroy`,
`compromise_plan`, `manual_commands`, a differing-character count, and
MD-4 option (b) for the new calls (whether the caller chose the minimum
lead, as a request field). `manual_commands` and the character count were
on the list to keep and are moved out here; section 9 says why. Section 9
also holds the asked-for items that an existing call already serves
(rows L20 to L27).

## 1. Scope

### 1.1 What is already built

`verify-inventory.md` is the record; in short, at `25051a06b`:

- `api::create`, `create_typed`, `verify`, `export`, `address`,
  `first_receivable_epoch`, `record_plates`, `member_policy`,
  `analyze_create_plan` (`crates/mr-codec/src/api.rs` L100, L232-L441).
- M-1 (`mr-gui-m1-catchup`) is met; its status line is stale.
- M0-pre is the differential replay `scripts/golden/run.sh` (API spec
  section 7), not a stored corpus (MD-7 (a)).
- `mint_mk1` is `api::record_plates`; `export_descriptors` and
  `rebuild_from_plates` are `api::export` (after `api::verify`); the BIP 388
  policy text is `api::member_policy`. This spec adds no call for them;
  they are rows L20 to L22 of section 9, and `mint_mk1`'s owed test is a
  row of the plan's M0R-3.

### 1.2 In

Sections 3 to 6, and their tests (section 8).

### 1.3 Hard rules

The API spec's section 1.3 rules 1 to 4 hold unchanged (no behaviour
change; no change to mr1, to an existing TRACE row or to a vector; entropy
is input only; no cargo feature and no environment read). Its rule 5
reads "Test seeds are signet only"; this spec widens it to the test
fixtures the repository already has: the signet set of `api_parity.rs`
and the M11 `Fx` cards on testnet with `SeedSpec::tag` seeds, which
`api_parity.rs` already runs `api` calls on. No new seed is added, and
none on mainnet. This spec adds:

- **H6. Network and stack.** Every new call takes `network: Network` as a
  required argument, and each call's doc comment carries a `compile_fail`
  doc test of the same call without it, as `api.rs` L17-L24 does for
  `create`. Each runs on the caller's thread and spawns no thread of its
  own; the caller gives the thread at least `mr_codec::par::STACK_BYTES`
  of stack (CLAUDE.md, "API calling convention"). The library's `par`
  workers, which the guard sweeps under these calls start
  (`par::try_for_each_ordered`), take their own `STACK_BYTES` as today. Every test of section 8 runs its
  call on such a thread.
- **H7. Output contract.** `Io` lines still print at once, before the
  report; the report, the exit code and every structured value an existing
  call returns are unchanged (CLAUDE.md, "Output contract"). A new `Io`
  method is a default method that does nothing, so `mr`'s `TerminalIo` and
  every `Io` outside this repository keep compiling and behaving as before.
- **H8. No new `Failure`.** New code constructs no `Failure`: it calls none
  of `Failure::fail`, `Failure::usage` or a struct literal, names no
  constant of `app::exit_codes`, and adds no `Error` variant. A new refusal
  is a variant of a new typed enum. A `Failure` reaches a caller of a new
  call only as the value an existing function returned, passed on
  untouched. Reason: open PR 249 removes `Failure::fail` and re-numbers
  every exit code (section 2); code that makes no `Failure` cannot collide
  with it, and holds under either numbering.
- **H9. New code in new files.** Each new call and its types live in a new
  file under `crates/mr-codec/src/api/`. Edits to existing source files
  are the ones section 2's first table lists, line by line, and no other.
  The files that are not source (TRACE, the trace lists, FOLLOWUPS, the
  changelog, the golden harness) are in section 2's second table.
  `mr-cli/src` changes in one line (section 4.6). No verb of `mr` is rebuilt on a new call in this
  round (section 9, rows L12 and L13).
- **H10. Tests pin no exit code number.** A new test asserts an exit code
  only as zero, as non-zero, or as equal to the code `mr` (or an existing
  `api` call) gives for the same inputs. It pins no kit-note or help text
  that names `--template-preset` (PR 250 renames the flag).

## 2. The open PRs, and where this build touches existing lines

Read from the PR heads the reports fetched: PR 249 `9131377b`, PR 246
`464a1f44`, PR 250 `95b7dd50`, PR 248 `3cabbbf1`, and PR 251 `c41080dd`
(docs, a README and two source files this build does not touch; it
matters only for M0R-5's FOLLOWUPS and CHANGELOG edits, second table). Heads can move; the plan
re-checks them before each phase.

New files (no PR touches them): `crates/mr-codec/src/api/epoch.rs`,
`api/handout.rs`, `api/plate.rs`; `crates/mr-cli/tests/api_m0r.rs`;
`design/mr-codec-api/golden-M0R.txt`.

Edits to existing source files, with the nearest hunk of an open PR:

| File | Edit | Lines at base | Nearest open-PR hunk |
|---|---|---|---|
| `crates/mr-codec/src/api.rs` | `pub mod` and `pub use` lines for the three new files, after L94 | L90-L94 | PR 249: L334-L367, L464 |
| `crates/mr-codec/src/api.rs` | the private `use crate::app::member::MemberForm;` becomes `pub use` (a second `use` of the name would not compile, E0252) | L37 | same |
| `crates/mr-codec/src/api.rs` | three fields on `TypedOutcome`; fields, methods and initialisers on `Capture` | L103-L225 | same |
| `crates/mr-codec/src/api.rs` | `member_policy` passes its `io` on | L433 | PR 249: L464 |
| `crates/mr-codec/src/api/typed.rs` | new types appended at the end of the file | after L277 | none |
| `crates/mr-codec/src/app/io.rs` | four default methods after `record_other_plate_lines` | after L57 | PR 249: L84, L179, L184 |
| `crates/mr-codec/src/app/address.rs` | one statement after the `handout::checks(…)?;` call, before the `if` of L138 | after L137 | PR 249: L29, L79, L92, L97, L184; PR 246: L218 |
| `crates/mr-codec/src/app/member.rs` | parameter `io: &mut dyn Io` on `run`; one `use` | L3, L36-L42 | PR 249: L44 (two lines below the signature's last line) |
| `crates/mr-codec/src/app/member.rs` | one statement after the `handout::checks(…)?;` call | after L187 | PR 249: L215; PR 246: L274 |
| `crates/mr-codec/src/app/create.rs` | one `if` statement after `io.record_kits(&typed_kits);` | after L4321 | PR 249: last hunk L3746; PR 250: last hunk L1820 |
| `crates/mr-codec/src/app/create.rs` | the checklist's sources recorded beside its lines | L5043-L5144 | same |
| `crates/mr-codec/src/kits.rs` | `handout_consents` rebuilt on a new public `row_needs` | L4934-L5046 | PR 246: last hunk L4381; PR 250: L4534 |
| `crates/mr-codec/src/current.rs` | `answer` split into `answer_with_facts` and a one-line `answer` | L324-L503 | none (no open PR touches the file) |
| `crates/mr-cli/src/member.rs` | the call at L148 passes a `TerminalIo` | L148 | PR 246: L41-L48, L97, L116 |
| `crates/mr-cli/tests/all.rs` | one `#[path] mod` line | — | PR 246, 249 and 250 each add lines here; R0's trial merges gave no conflict |

Edits to files that are not source. R0 r1 merged a stub of this build
with each PR head: the source files above merged cleanly with PR 249,
246 and 250 (and the merged trees with PR 249 and PR 246 compiled); the
one conflict, with each of the three, was TRACE.

| File | Edit | Where at base | Open-PR hunks |
|---|---|---|---|
| `design/TRACE_mr_v0_1.md` | each phase's rows, as a new section before "## Phase close notes" | before L14851 | PR 246, 248, 249 and 250 each insert at L14850: **a content conflict with each (measured for 246, 249, 250)**, resolved by keeping both blocks, then both trace scripts re-run |
| `scripts/trace-runs-rows.txt` | "not printed" lines appended | after L1011 | PR 246 and PR 248 append at L1011: keep both. PR 250 edits L98, L308 |
| `scripts/golden/run.sh` | M0R-0: one test name added to `not_compared_tests` (L32-L33); one `chmod` line after L22 | L22, L32-L33 | none |
| `design/FOLLOWUPS.md` | M0R-5: the entries `mr-gui-m1-catchup` (L1182) and `mr-gui-m0-library-api` (L1192-L1208) rewritten; new lines appended | L1182-L1208; after L9939 | PR 248, 249 and 250 each append at L9939 (keep both); PR 246 edits L9928-L9929; **PR 251 (`c41080dd`) rewrites L1206, the Status line of `mr-gui-m0-library-api`, inside the entry M0R-5 rewrites**: merge 251 first (`verify-prs.md` L89), or take its line and rewrite from it |
| `design/SPEC_mr_codec_api.md` | M0R-5: one pointer line in its status block | L3-L15 | PR 246: L322-L342, L1439 |
| `CHANGELOG.md` | M0R-5: the new `api` items | top entry | PR 250 inserts at L4, PR 251 at L22: keep both |

Not touched: `error.rs`, `guard.rs`, `handout.rs`, `repair.rs`,
`app/common.rs`, `app/export.rs`, `app/verify.rs`, `app/request.rs`,
`seating.rs`, `plates.rs`, `scripts/golden/diff-wrapper.py`,
`scripts/trace-runs-allowlist.txt`, `scripts/trace-quote-allowlist.txt`,
every `Failure::fail` site, and every file of `mr-cli/src` but `member.rs`
L148.

The one tight spot is `app/member.rs`'s signature: the new parameter is
inserted after L41 (`r: &mut Report,`) and PR 249 rewrites L44. Two
unchanged lines lie between; R0's trial merge with PR 249 was clean
there. A hand check of that hunk after either merge stays a plan step.

## 3. `api::current` and `api::longest_lead` (new file `api/epoch.rs`)

### 3.1 What exists

`mr_codec::current::answer(ev, &Query) -> Result<Outcome, Error>`
(`current.rs` L327) is the whole search. The verb around it (card reading,
the slots to ask, the printing) is `mr-cli/src/current.rs` `run`
(L137-L296). The longest lead is in the library only as text inside two
strings: the refusal "no epoch of slot {s} meets lead …; a lead of at most
{text} still reaches epoch {e}" (`current.rs` L454-L458) and the cap line
"lead {} years: the most the heir's default scan covers" (L399-L402 and
L439-L442).

### 3.2 The lead facts (`current.rs`)

```rust
/// What `answer` knew about the lead and printed only as text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LeadFacts {
    /// The refusal's "a lead of at most <L'> … reaches epoch <E>":
    /// (L' in seconds, E).
    pub at_most: Option<(i64, u64)>,
    /// The cap line's lead achieved, in seconds, before it is rounded to
    /// tenths of a year for printing.
    pub cap: Option<i64>,
}

/// [`answer`], with the lead facts of the same run.
pub fn answer_with_facts(ev: &Evaluator, q: &Query<'_>) -> Result<(Outcome, LeadFacts), Error>;
```

`answer`'s body becomes `answer_with_facts`'s, which sets `cap` at each of
the two places that push the cap line (to `got`) and `at_most` at the one
place that builds the at-most refusal (to `(lead, e)`), and changes nothing
else. `answer(ev, q)` is `answer_with_facts(ev, q).map(|x| x.0)`. A value
that does not fit `i64` saturates. `Outcome`, `Answer` and `Query` keep
their fields, so no caller and no test changes.

### 3.3 `api::current`

```rust
/// A duration as `Query` takes it: seconds, and the text mr's lines repeat.
#[derive(Debug, Clone)]
pub struct LeadValue { pub seconds: i64, pub text: String }

/// `mr current`'s inputs.
#[derive(Debug, Clone)]
pub struct CurrentRequest {
    pub card: Vec<String>,          // the card's strings
    pub chain: ChainRequest,        // `--card`
    pub shape: Option<usize>,       // `--shape`
    pub tip: TipRequest,            // `--height`, `--time`, `--accept-tip`
    pub lead: LeadValue,            // `--lead`
    pub min_lead: LeadValue,        // `--min-lead`
    pub slot: Option<usize>,        // `--slot`
    pub beyond_horizon: bool,       // `--beyond-horizon`
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentAnswer {
    pub shape: usize,               // the shape answered
    pub epochless: bool,            // the card has no epoch axis (`current::EPOCHLESS` prints)
    pub notes: Vec<String>,         // the chain's stderr notes, in mr's order
    pub warnings: Vec<String>,      // the card's, the tip check's, the floored lead's
    pub tip_lines: Vec<String>,     // the tip check's stdout lines ("tip = …")
    pub slots: Vec<SlotAnswer>,     // one per slot asked, in mr's order
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotAnswer {
    pub slot: usize,
    pub own_wallet: bool,           // answered as a marked row (no `slot` given)
    pub result: SlotResult,
    pub facts: mr_codec::current::LeadFacts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotResult {
    /// An epoch. `lines` and `warnings` are `Answer`'s, the paths named by
    /// card seats; `migration` is `current::migration_line`'s line;
    /// `migrating` the lines an open row adds (`handout::migrating_lines`).
    Epoch { epoch: u64, lines: Vec<String>, warnings: Vec<String>,
            boundary: Option<mr_codec::current::Boundary>,
            migration: String, open_row: bool, migrating: Vec<String> },
    /// `current`'s refusal for this slot: its text as `current::answer` gives it.
    Refused { text: String },
    /// `current::TIME_MEMBERS_ENDED`.
    TimeMembersEnded,
}

pub fn current(req: CurrentRequest, network: Network) -> Result<CurrentAnswer, Failure>;
```

It takes no `Io`: `mr current` asks nothing and prints nothing at once
(`mr-cli/src/current.rs` `run` has no `Io`), as `api::record_plates` takes
none.

Steps, each the library call `mr-cli/src/current.rs` makes, in its order
(the line is the CLI's):

1. `app::common::read_chain_cards(&req.card, &req.chain.card, network)?`
   (L138); the card is `cards[0]`.
2. `app::common::chain_checks(&cards, ChainUse::Warn, &mut scratch)?` (L140),
   then `chain::room_line` and, on a card with a link,
   `chain_text::current_later_card` (L142-L150) into `notes`.
3. The card's warnings into `warnings` (L151-L153).
4. `app::common::card_shape` and `printed_shape` (L155-L156).
5. `req.tip.check(network, true, &mut info, &mut scratch)?` (L159); `info`
   is `tip_lines`.
6. `chain::set_evaluator(&cards, 0, shape.index())?` (L168).
7. The slots: `req.slot` alone, or slot 0 and then each row the shape's
   own-wallet field marks (L181-L190).
8. The horizon: the card header's, else `guard::DEFAULT_HORIZON_YEARS`
   (L191-L194).
9. `current::floored_lead` into `warnings` (L197-L204).
10. Per slot, `current::answer_with_facts` on the `Query` of L208-L219,
    with `min_lead_given: app::common::min_lead_given()`, as L215 has it,
    and `min_lead_days: false`.
    An `Err(e)` ends the call: `Err(e.into())` (the existing
    `From<mr_codec::Error> for Failure`). An `Answer` fills `Epoch` as
    L235-L272 print it (`shape.in_card_seats` on each line and warning).

`scratch` is a `Report` the call drops; its notes and warnings are copied
into the answer first.

Steps 1 to 10 are one private function of `api/epoch.rs`,

```rust
fn run_current(parts: CurrentParts<'_>, lead: &dyn Fn(u32) -> LeadValue,
               network: Network) -> Result<(CurrentAnswer, u32), Failure>;
```

where `CurrentParts` borrows the request's other fields, `lead` is
called once at step 8 with the horizon in years, and the `u32` returned
is that horizon. `current` passes `&|_| req.lead.clone()`;
`longest_lead` (section 3.4) passes the horizon lead. So the card is
read once in either call.

**The minimum lead's "(the default)" (MD-4).** MD-4 was ruled (a): the
three process-wide `OnceLock`s stay, and they are unset in a library. The
new calls follow it: `Query::min_lead_given` is
`app::common::min_lead_given()`, which is `false` when unset
(`app/common.rs` L478-L480), the value `api::address` and
`app::member::run` already pass (`app/address.rs` L182, `app/member.rs`
L210). The limit, said in the doc comment of `current`, `longest_lead`
and `hand_out`: in a library, a text that names the minimum lead in force
(`current`'s within-scan refusal, `current.rs` L109) says "(the default)"
after it even when the caller's `min_lead` is not the default, and
leaves off the remedy that refusal ends with when the lead was given, ",
or give the `--min-lead` you meant" (`current.rs` L107-L115). So a
library caller who chose the minimum lead reads "(the default)" and is
not offered that remedy. The number printed is the caller's and every
epoch, lead, verdict and refusal kind is computed from the caller's
value: the flag reaches text only (`current.rs` L394, L425;
`handout.rs` L237-L259). Those two things, the two words and the missing
clause, are the whole of what can be wrong. A request
field that says whether the caller chose the minimum lead is MD-4 option
(b), which needs Brian's ruling (section 9, L19); this spec does not
decide it, and adds no such field to any new call.

What it is not: it does not return `mr current`'s report or exit code, and
it does not label a marked row's refusal as `mr` does (`wallet_label`,
`mr-cli/src/current.rs` L119-L135, stays in `mr-cli`). `mr current` is not
rebuilt on it (section 9, L12).

mr1 rules it serves (§7 `current`, L32155-L32170):

> "Without `--slot`, on a card with own-wallet rows, it also answers for
> each marked row (§6)."

> "no epoch of slot S meets lead L; a lead of at most <L'> still reaches
> epoch <E>"

### 3.4 `api::longest_lead`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeadSource { RefusalAtMost, CapLine, Horizon }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LongestLead { pub seconds: i64, pub source: LeadSource }

#[derive(Debug, Clone)]
pub struct LongestLeadRequest {
    pub card: Vec<String>, pub chain: ChainRequest, pub shape: Option<usize>,
    pub tip: TipRequest, pub slot: usize,
    pub min_lead: LeadValue,
}

/// The lead mr1 §7a step (2) reruns at, or `None` when `current` offers none.
pub fn longest_lead(req: LongestLeadRequest, network: Network) -> Result<Option<LongestLead>, Failure>;
```

mr1 §7a step (2) (L33457-L33470):

> "find the longest lead with `mr current --slot S --lead <horizon>
> --min-lead M`, which prints either the refusal's "a lead of at most
> <L'>" or, when it answers e_hi, the lead achieved on its cap line (§7)"

> "The lead to rerun at is the one `current` prints (*default*, E49): the
> refusal's L'; the lead achieved of the cap line, its years taken at
> 365.25 days and rounded down to whole days, as `mr` rounds the years;
> or, when `current` meets the horizon within e_hi and so prints no cap
> line (…), the horizon itself"

The call is `run_current` (section 3.3) with `slot: Some(req.slot)`,
`beyond_horizon: false` and the lead function h ↦ `LeadValue { seconds:
h × guard::SECONDS_PER_YEAR, text: "{h}y" }`, h the card's horizon in
years, which `run_current` also returns. Its one slot answer is read by
E49's three cases:

| `current`'s result for the slot | `longest_lead` |
|---|---|
| `Refused`, `facts.at_most = Some((l, _))` | `Some(LongestLead { seconds: l, source: RefusalAtMost })` |
| `Epoch`, `facts.cap = Some(got)` | `seconds` = d × 86,400 with d = ⌊t × 36,525 / 1,000⌋ and t = ⌊got × 10 / `SECONDS_PER_YEAR`⌋ (the tenths of a year the line prints, `current.rs` `years_down` L310-L313); `source: CapLine` |
| `Epoch`, `facts.cap = None` | `seconds` = h × `SECONDS_PER_YEAR`; `source: Horizon` |
| any other `Refused`, or `TimeMembersEnded` | `None` |

The second row is the printed years times 365.25 days, rounded down: for
"lead 10.7 years", t = 107 and d = 3,908; for "lead 8.9 years", t = 89
and d = 3,250. The conversion is a private `fn cap_days` of
`api/epoch.rs` with a `#[cfg(test)]` unit test of its own beside it
(section 8). The fourth row is mr1 §7a's "a
row has ended" and the within-scan refusal: "such a row has no S', and its
funds move by "Moving to a new set" (below), as `current` says, not to slot
0" (L33438-L33441).

mr1 says of one figure that it is not this lead (L33470-L33471):

> "the answered member's "deadline …; lead achieved N days" line (§7
> `current`, E52 R2-S3) is not this lead"

The call never reads that line.

## 4. `api::hand_out` (new file `api/handout.rs`)

### 4.1 What exists

`api::address` and the hidden `app::member::run` run every hand-out
guardrail through `handout::checks` (`handout.rs` L78-L189), which returns
`Checks { lines, warnings, refusals: Vec<Error> }` (L44-L51). Each refusal
is `Error::Guardrail { guard, flag, text }` (`error.rs` L4417-L4424):
the guardrail's name (`Guard::name`, `guard.rs` L262-L284), its override
flag, and the text. Both verbs then join the texts into one failure message
(`app/address.rs` L139-L185, `app/member.rs` L190-L216), and the kind is
lost at the API boundary. mr1 §6 (L25419): "Every refusal below names its
override flag and prints why it exists."

### 4.2 Types

```rust
/// Which run this is (mr1 §7a step (2) forbids four consents on a destination).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandOutMode { Receive, Destination }

/// What to hand out. `MemberForm` is `app::member::MemberForm`, which
/// `api.rs` re-exports (its private `use` at L37 becomes `pub use`).
pub enum HandOutWhat { Address(AddressRequest), Member(MemberRequest, MemberForm) }

pub struct HandOutRequest {
    pub mode: HandOutMode,
    pub what: HandOutWhat,
    /// The lead the epoch was chosen at, in seconds (the `--lead` of the
    /// `current` run that gave the epoch; the minimum lead when the epoch
    /// came from `first_receivable_epoch`).
    pub lead_used_seconds: i64,
}

/// The kinds refugium-wallet's Lane M names (UI ruling 2026-10-05 03:25Z).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RefusalKind { OpenMember, Reorder, MissingStoredConsent, ShortWindow, Other }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandOutRefusal {
    pub kind: RefusalKind,
    pub guard: String,   // `Guard::name()`; empty for an error that is not a guardrail's
    pub flag: String,    // the override flag the refusal names; empty likewise
    pub text: String,    // the refusal's text as the verb prints it (card seats)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandedOut {
    Address(String),               // `api::address`'s value
    Policy(RegistrationPolicy),    // `api::member_policy`'s value
    Printed,                       // `--as descriptor` or `--as md1`: the report's stdout holds it
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowLead {
    Longer(LongestLead),   // rerun at this lead: it is longer than the lead used
    NoLonger,              // `current` offers no lead longer than the lead used
    Unknown,               // the lead search itself failed: the longest lead is not known
}

pub struct HandOutRun {
    /// What `api::address` (or `mr member`) returns for the same request:
    /// the same report, code and failure.
    pub outcome: Outcome<Option<HandedOut>>,
    /// The guardrail refusals of the run, in printed order (the open one
    /// first). Empty when no guardrail refused, whatever `outcome` is.
    pub refusals: Vec<HandOutRefusal>,
    /// `Some` exactly when a refusal is of kind `ShortWindow`.
    pub window_lead: Option<WindowLead>,
    /// `handout::index_warning` when an address request's index is 1000
    /// or more, whether or not the run passed (`mr address` prints it
    /// only on a run that passes the guardrails).
    pub index_warning: Option<String>,
}

pub enum HandOut {
    /// A `Destination` run was given a consent mr1 §7a step (2) forbids:
    /// nothing ran. The flags given, in `GuardRequest`'s field order.
    NotRun { forbidden: Vec<&'static str> },
    Ran(HandOutRun),
}

pub fn hand_out(req: HandOutRequest, network: Network, io: &mut dyn Io) -> HandOut;
```

### 4.3 Semantics

1. **Mode.** In `Destination` mode, when the request's `guards` has any of
   `open_slot`, `accept_clamped`, `accept_deadline`, `beyond_horizon` set,
   the call returns `NotRun` naming each as its flag and touches neither
   `io` nor the request's seeds. mr1 §7a step (2) (L33448-L33450):

   > "It never takes `--open-slot`, `--accept-clamped`, `--accept-deadline`
   > or `--beyond-horizon`, and is never derived with `--for-spend`."

   `Receive` mode passes every consent as given. `hand_out` never derives
   with `--for-spend` in either mode (it calls `member::run` with
   `for_spend: false`); a `--for-spend` member is not a hand-out and stays
   with `mr member` (section 9, L13).
2. **The run.** `Address(a)`: exactly `api::address(a, network, io)`'s
   body. `Member(m, form)`: `kits_updated` lower-cased (MD-13), then
   `app::member::run(&m, form, false, network, &mut report, &mut cap)`,
   finished as `api::member_policy` finishes it. The value is
   `Address(addr)`, `Policy(p)`, or `Printed` for the other two forms;
   `None` when the run failed.
3. **Refusals.** Both verbs call, once, right after `handout::checks`
   returns `Ok`, the new `Io` method (section 4.5) with
   `api::handout::refusals_of(&checks, &|t| shape.in_card_seats(t))`.
   `refusals_of` maps each element of `checks.refusals`, in order:

   | `Error::Guardrail.guard` | `flag` | `RefusalKind` |
   |---|---|---|
   | `Guard::Open.name()` | any | `OpenMember` |
   | `Guard::Reorder.name()` | any | `Reorder` |
   | `Guard::Lockup.name()` | any | `MissingStoredConsent` |
   | `Guard::LockupWindow.name()` | any | `ShortWindow` |
   | any other guard (clamped, deadline, beyond horizon) | as given | `Other` |
   | an `Error` that is not `Guardrail` | — | `Other`, `guard` and `flag` empty |

   `text` is `in_card_seats(&error.to_string())`, the string
   `app/address.rs` L147 pushes. A deadline refusal that `--open-slot`
   lifts (`handout.rs` L158-L170: guard "deadline", flag `--open-slot`) is
   `Other` with that flag: the caller reads `flag`, not the kind, to know
   which consent lifts a refusal. The flag is not always in the text:
   when the open test refused too, that deadline refusal's text has no
   "override:" line (`handout.rs` L159-L182, `if !open_refused`) and holds
   `handout::OPEN_LOCK_NOTE` instead. So `flag` is data the text cannot
   always give, and no caller or test may read it back out of `text`. The comparison uses `Guard::…​.name()`,
   never a string literal.
4. **A failure with no refusal.** A run that fails before or after the
   guardrails (an unreadable card, an invalid or ended member, a bare
   `sh()` slot, `--compromised`, a seating failure) has `refusals` empty
   and `outcome.result` an `Err`. That is Lane M's "other": the caller
   shows `outcome`'s text.
5. **The longest lead.** When a refusal is `ShortWindow`, the call runs
   `api::longest_lead` (section 3.4) on five public fields of the
   request, copied one by one before the run consumes it: the card's
   strings, `chain`, `shape`, `slot` and `tip`; with `min_lead` the
   request's `guards.min_lead` days (`text` = `"{n}d"`). It never clones
   or keeps the request itself: the request holds seeds today and, after
   PR 246, passphrase fields, and none of those is copied. The minimum
   lead's "(the default)" is as section 3.3 says, the same in the run
   and in the search. `Some(l)` with `l.seconds > lead_used_seconds`
   gives `WindowLead::Longer(l)`; `Some` otherwise and `None` give
   `NoLonger`. mr1 §7a step (2) (L33462, L33475-L33477):

   > "rerun (1) at that lead when it is longer than the lead used"

   > "When that rerun is refused again, or no longer lead exists, this
   > row's funds move by "Moving to a new set" (below)"

   If `longest_lead` itself returns `Err` (it re-reads the card the run
   just read, so this is not expected), `window_lead` is
   `Some(WindowLead::Unknown)`; the run's own `outcome` is unaffected. A
   caller so tells "no window refusal" (`None`) from "the lead is not
   known" (`Unknown`), and does not send the holder to "Moving to a new
   set" on `Unknown`.
6. **Which consents a caller may offer** is the caller's rule, read from
   the kind (Lane M: "consent now" only for `Reorder` and
   `MissingStoredConsent`; a `ShortWindow` never). mr1 supports the two it
   offers (L33442-L33444, L33453-L33454):

   > "The destination repeats the row's own create-time consents, as §6's
   > hand-out re-tests require (r31 M-1): `--lockup-slot` for a lock-up
   > row"

   > "give `--reorder-slot` to consent now, as `create` would have asked"

   The API returns the kind; it offers nothing and stores nothing.
7. **Index.** `index_warning` is `Some(handout::index_warning(i))` for an
   `Address` request whose `index` i ≥ 1000, the threshold `app/address.rs`
   L213 applies; mr1 §7 `address` (L31885): "warns when I is 1000 or
   more". It is set whether or not the run succeeded, which is more than
   `mr address` does: `app/address.rs` L213 is after the refusal return,
   so `mr` warns only on a run that passes the guardrails. `outcome`
   keeps `mr`'s bytes (section 4.4); this field is data beside it. This
   is Lane M's `index_check`; no call of its own is added (section 9,
   L23).

The epoch is the caller's: `hand_out` takes the epoch in the request and
picks none. A caller gets one from `api::current` (section 3) or
`api::first_receivable_epoch`, both unchanged.

### 4.4 What `hand_out` guarantees, and what it does not

- For the same request, `Ran(r).outcome` has the report, code and failure
  text of `api::address` (or of `mr member --as <form>`), byte for byte.
- Every `refusals[i].text` occurs in the failure's message, in that order.
- `refusals`, `window_lead` and `index_warning` are data beside `outcome`,
  not a copy of it: `index_warning` can be set where `mr address` printed
  no warning (section 4.3 item 7).
- It does not say a wallet is right: an address handed out is still to be
  checked on a signer's screen (`handout::CHECK_ON_SIGNER`, which the
  report carries).
- It gives a member's descriptors or md1 strings only as the report's
  stdout lines (`Printed`), not as typed values (section 9, L11).

### 4.5 The `Io` method

```rust
/// The guardrail refusals of an `address` or `member` run, called once
/// after the hand-out checks, with an empty slice when none refused. Not
/// called on a run that fails before the checks.
fn record_handout_refusals(&mut self, refusals: &[crate::api::handout::HandOutRefusal]) {
    let _ = refusals;
}
```

A default method (H7). `api.rs`'s `Capture` keeps the slice and passes the
call on to the caller's `Io`, as it does `record_address`.

### 4.6 Edits to moved code

- `app/address.rs`, after L137 (the `)?;` that ends the
  `handout::checks(…)` call) and before L138's
  `if !checks.refusals.is_empty() {`:
  `io.record_handout_refusals(&crate::api::handout::refusals_of(&checks, &|t| shape.in_card_seats(t)));`.
  Outside the `if`, so the method is called once with an empty slice on a
  run no guardrail refuses (section 4.5); a test records the calls.
- `app/member.rs`: `run` gains a last parameter `io: &mut dyn Io`; the
  same statement after L187 (the `)?;` of its `handout::checks(…)` call),
  likewise before the `if` on the refusals.
- Callers of `member::run`: `api.rs` L433 (`member_policy` passes its
  `io`, which it ignores today) and `mr-cli/src/member.rs` L148
  (`&mut crate::terminal::TerminalIo::default()`, as L138 already makes
  one for the policy form). There is no third caller (`grep`, 2026-11-28).

`mr member` and `mr address` print the same bytes: the new statement
prints nothing and `TerminalIo` does nothing with it. The golden replay
shows it.

## 5. `api::verify_plate` (new file `api/plate.rs`)

### 5.1 What exists

`api::record_plates` (`api.rs` L288-L375) already reads a card and keys
and applies the seat rule to a record. The pieces: `app::common::read_card`
(`app/common.rs` L206), `app::common::seating_card` (L604),
`SeatingCard::paths`, `stubs`, `fingerprint` (`seating.rs` L244, L181,
L254), `app::seat::slots` (`app/seat.rs` L450), `app::keys::read`
(`app/keys.rs` L634), `plates::satisfies` (`plates.rs` L1236),
`plates::check_satisfies_in` (L1260), `CardStubSet::matched_by` (L964) and
`shown` (L971), `plates::stub_hex` (L1088), `plates::show_path` (L1364).

### 5.2 Types and call

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StubVerdict {
    NoStub,                     // a key record: it carries none
    Matches,                    // the plate carries one of the card's stubs
    Mismatch { expected: String, carried: Vec<String>, another_card: bool },
}

/// What the card itself says of the key at a seat it fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatTie {
    Confirmed,   // the card keys this seat (Pubkeys TLV) and its key is this key
    Untied,      // the card does not key this seat: nothing on the card says whose key this is
    OtherKey,    // the card keys this seat with a different key
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatFit { pub seat: u8, pub tie: SeatTie }

/// The first problem found, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PlateProblem {
    NoSeatPath,                               // its origin path is no seat's
    KeyGap { why: String },                   // its xpub cannot be the key at its path on this network (`plates::xpub_gap`)
    NoSeatFingerprint,                        // at its path, no seat declares its fingerprint
    Binding { seat: u8, why: String },        // given `@i=` and seat i is absent, not satisfied, or the card keys another seat it fits with this key
    KeyMismatch { seat: u8 },                 // the card keys the seat it fits with a different key
    StubMismatch,                             // a plate with none of the card's stubs
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlateCheck {
    pub is_plate: bool,                       // an mk1 plate (else a key record)
    pub fingerprint: Option<String>,          // 8 hex digits
    pub path: String,                         // `plates::show_path`
    pub bound: Option<u8>,                    // the `@i=` given
    pub at_path: Vec<(u8, Option<String>)>,   // each card seat at this path, its declared fingerprint
    pub seats: Vec<SeatFit>,                  // the card seats the key satisfies (mr1 §4), each with its tie
    pub stub: StubVerdict,
    pub problem: Option<PlateProblem>,        // `None`: no problem found; read `seats[..].tie` for what the card confirms
    pub warnings: Vec<String>,                // what reading the value warned
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlateVerdict {
    Unreadable { text: String },              // `app::keys::read` refused the value: its message
    NotOne { keys: usize },                   // the value read as 0 or as 2 or more keys
    Read(PlateCheck),
}

pub fn verify_plate(card: Vec<String>, plate: String, network: Network) -> Result<PlateVerdict, Failure>;
```

`plate` is one `--keys` value: an mk1 plate's strings separated by spaces,
or one `[fingerprint/path]xpub` record, with or without `@i=`.

### 5.3 Semantics

1. `app::common::read_card(&card, network)?`: a card that does not read is
   the call's `Err`, the `Failure` `mr` gives for it, passed on (H8). Then
   `seating_card`, `paths()?`, `stubs()?`, `app::seat::slots(&sc)?`, as
   `record_plates` L294-L298.
2. `app::keys::read("--keys", &[plate], None, &mut report)`: an `Err(f)`
   is `Ok(Unreadable { text: f.message })` (the `Failure` is read, not
   made). A result that holds other than one key is `NotOne`.
3. For the one key k: `at_path` = the slots with `path == k.path`;
   `seats` = those `plates::satisfies(k, slot)` holds for. mr1 §4
   (L12841-L12843):

   > "A key *satisfies* a slot when its origin path equals the slot's and,
   > if the slot declares a fingerprint, the key's plate carries that same
   > fingerprint"

   Each such seat i gets its `tie` from the card's own key,
   `SeatingCard::keyed_xpub(i)` (`seating.rs` L270): `None` is `Untied`;
   `Some(x)` is `Confirmed` when x and k's xpub have the same public key
   and chain code (the comparison of `seating.rs` L2375-L2377; the card
   does not carry the parent fingerprint), else `OtherKey`. The
   comparison needs nothing the call does not hold: no seed, no
   `--seat-check` value. mr1 §4 (L12844-L12847):

   > "A plate the rule seats at a seat the card does not key, by path or
   > by fingerprint, whatever its stub, fills an untied seat, not a
   > confirmed one"

4. `stub`: for a record, `NoStub`. For a plate with stubs S: `Matches`
   when `set.matched_by(S)`, else `Mismatch` with `expected =
   set.shown()`, `carried` = S through `stub_hex`, and `another_card` by
   the rule of `plates::check_stubs_on` (L1152-L1166): the card declares
   at least one fingerprint other than `00000000` and the plate's is none
   of them. mr1 §2 (L10895-L10899):

   > "a mismatched plate whose fingerprint is none the card declares
   > (`00000000` left out; never on a card without the Fingerprints TLV) is
   > called another card's"

5. `problem`, the first that holds: `NoSeatPath` (`at_path` empty);
   `KeyGap` (`plates::xpub_gap(&k.xpub, &k.path, network, k.fingerprint)`
   is `Some(why)`: an xpub of another network, or one whose depth, child
   number or, at depth 1, parent fingerprint does not fit its path.
   `plates::seat_keys_in`, `plates.rs` L1765-L1781, sets such a key at a
   slot's path aside and seats it nowhere, so `mr verify` does not count
   it for any seat; `seats` is left as step 3 made it, and the problem
   speaks. On a card that keys the seat `mr verify` can still pass, since
   the card's own key fills the seat, and prints "is the card's key, but
   … set aside, not seated"; `KeyGap` holds there too);
   `NoSeatFingerprint` (`seats` empty); `Binding` (an `@i=` naming no seat
   of the card, `why` = "this card has no seat @i"; or
   `check_satisfies_in(k, slot_i, &slots, None)` returning
   `Error::BindingNotSatisfying`, `why` its `why`; or the key satisfies
   seat i, seat i's tie is `Untied`, and another entry of `seats` is
   `Confirmed`, the lowest such seat j: `why` = "the card keys seat @j
   with this key". The seating rule seats a key at the seat the card keys
   with it whatever the binding, and `mr verify` refuses that binding in
   every set. A bound seat whose tie is `OtherKey` stays `KeyMismatch`);
   `KeyMismatch` (with
   `@i=` given: seat i's tie is `OtherKey`, `seat` = i; with none given:
   every entry of `seats` is `OtherKey`, `seat` = the lowest; a key that
   also fits a seat the card confirms or does not key has no
   `KeyMismatch`, and its `OtherKey` seats still show in `seats`);
   `StubMismatch`.

### 5.4 What it is not

It is not `verify`. It reads no `--seat-check` value and no seed, so it
ties no seat the card does not key: at an `Untied` seat a plate with no
problem can still be another seed's key at the same path, on a card
without fingerprints. Only `Confirmed` says the card holds this key. A
caller shows a tick for `Confirmed` and something weaker for `Untied`.
The set-level check stays `api::verify`, and mr1's rule stands (§2,
L10893-L10894): "`verify` **fails** on it (a mismatched plate must be
re-minted before engraving, §7 minting check)". The doc comment says so
in these words: "no problem by path, fingerprint, the card's key where it
has one, and stub; an untied seat is not confirmed; run `api::verify` on
the whole set before a deposit". Typed failing seats and plates from `api::verify` itself
are not in this round (section 9, L10).

### 5.5 Limits found by the build's review (M0R-3, 2026-11-29)

- **`KeyGap` and the second `Binding` case** (step 5) were added after
  the review found `problem: None` for a value `mr verify` will not seat:
  a key in another network's form, and `@i=` at an unkeyed seat while the
  card keys another seat at that path with the same key. The rule the
  fold holds to: `verify_plate` does not report no problem where `mr
  verify` refuses the value on what the card and the value themselves
  say. A binding among untied seats at one origin path is decided by the
  set's other keys (mr1 §4 step (3)) and is `api::verify`'s to refuse
  (section 5.4; the M0R-3 re-review's m-1,
  `design/agent-reports/whole-diff-mr-M0R-3-r2.md`). The other way round
  is allowed (a `KeyGap` on a card that keys the seat, where `mr verify`
  passes on the card's own key).
- **`PlateVerdict::NotOne` is reached by no input today.**
  `app::keys::read` merges one value into one text and reads one key or
  fails, so 0 or 2 keys come back as `Unreadable` with `mr`'s text
  (empty, a space, `@0=` alone, two records, two plates, half a plate:
  all `Unreadable`). The variant is kept for a reader that may change;
  the code cannot index blind. No row is owed for it.
- **`PlateCheck::warnings` was found non-empty for no one-value input.**
  `keys::read`'s one warning is the unhardened-record warning, and the
  unhardened record tried is refused outright. The field is kept on the
  same ground as `NotOne`.
- **`Unreadable.text` is `app::keys::read`'s message, not always `mr
  verify`'s.** `mr verify` reads keys with the card's fingerprints
  (`KeyRequest::read_for`, `app/verify.rs` L614); `verify_plate` uses the
  plain `keys::read`, as step 2 and `record_plates` do. They differ for a
  seat-key line without a fingerprint on a card without fingerprints:
  `mr verify` answers with the record to give (`@0=[00000000/…]…`),
  `verify_plate` with "this line has no fingerprint: …". Both refuse.
  Reading with the card's fingerprints is left to a later round.

## 6. Typed additions to `api::create_typed`

### 6.1 Row needs and "checked to epoch c"

What exists: `kits::handout_consents(card: &KitCard) -> Result<Vec<String>, Error>`
(`kits.rs` L4936-L5046, private) builds the creator kit notes' per-row
lines from the guard verdicts and `guard::capped_row` (`guard.rs` L1047).
mr1 §7 `create` (L29183-L29186, L29197-L29199):

> "in the creator's kit notes, per row, the hand-out consents that row
> needs (`--lockup-slot`, `--lockup-no-window`, `--reorder-slot`,
> `--open-slot`), which the card does not record"

> "each line ending ", checked to epoch <c>; a later epoch is checked at
> hand-out, which may then need `--reorder-slot`""

New, in `api/typed.rs` (appended) and `kits.rs`:

```rust
/// One row's hand-out needs, as the creator's kit note states them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowNeeds {
    pub shape: usize,               // the shape k
    pub shape_tagged: bool,         // the card has two or more shapes (the line begins `shape <k>: `)
    pub slot: usize,
    pub needs: Vec<&'static str>,   // the flags the line names, in its order
    pub reorder_later: Option<Vec<u64>>, // `Some`: the line has the clause "at … the order of paths changes", these its epochs; `None`: no such clause
    pub checked_to: Option<u64>,    // c of ", checked to epoch <c>"; `None` when the cap did not stop the row
    pub window_may_refuse_later: bool, // the line ends with the short-lock-up-window tail
    pub line: String,               // the kit-note line, as printed (before the kit's indent)
}

// kits.rs
pub fn row_needs(card: &KitCard) -> Result<Vec<crate::api::typed::RowNeeds>, Error>;
```

`reorder_later` is the loop's own `Option<Vec<u64>>` (`kits.rs` L4961),
kept as it is: the line's wording turns on `is_some()` ("needs no consent
at present" and the clause), not on the list being non-empty, so a plain
list could not rebuild the line.

`row_needs` is `handout_consents`'s loop with each decision kept as a
field and the line composed from the fields by the same branches;
`handout_consents` becomes `Ok(row_needs(card)?.into_iter().map(|r| r.line).collect())`.
Its one caller (`kits.rs` L3417) is unchanged, so every kit note is byte
for byte what it was (the golden replay and the M10a kit vectors show it).
A row with a slot refusal has no entry, as it has no line (L4942-L4944).

`app/create.rs`, after L4321:

```rust
if io.wants_row_needs() {
    io.record_row_needs(&mr_codec::kits::row_needs(&kc)?);
}
```

`kc` is the `KitCard` of L3872 that `build_kits` took at L4216.
`Io::wants_row_needs` is a new default method that returns `false`
(section 6.4); only the `Capture` of `api::create_typed` returns `true`.
The reason is time, not bytes: `row_needs` runs the row sweeps again
(`guard::lockup_window_verdict` is a `par` sweep and is not memoised,
`guard.rs` L2095-L2106), and the golden replay compares bytes only. With
the question asked first, `mr create` and `api::create` run exactly the
sweeps they run today, and one `create_typed` call pays one more pass of
the rows; the doc comment of `create_typed` says so. (R0's other remedy,
computing the rows once in `build_kits` and carrying them in `Kits`, is
not taken: it edits `build_kits` and `kit_notes`, which PR 246 rewrites.
It is the better shape once PR 246 has merged; a FOLLOWUPS line records
it at M0R-5.)

The `?` is not expected to add a failure: `build_kits` has already run
the same verdict functions on the same `KitCard` to write the notes
(`kits.rs` L3417). If it did fail, a `create_typed` run fails with the
`Error`'s own text through the existing `From`, before the mint; no
other caller reaches the line.

**What `needs` means, and what it does not.** It is what the line says: a
hand-out from this row needs these flags, by `create`'s own verdicts, up to
`checked_to`. It is not a record that anyone consented. The API infers no
consent from a need (the inference "the creator must have consented, since
`create` would have refused" and its limit at "checked to epoch <c>" are
not mr1 text; section 9, L6). For the same reason the result does not
echo the run's `--lockup-slot`, `--lockup-no-window` and `--reorder-slot`
beside `needs` (section 6.2). `--open-slot` appears in `needs` when the
line names it, and a caller still asks for it at every hand-out.

### 6.2 `check_all_epochs`, echoed

`TypedOutcome` gains `check_all_epochs: bool`: `api::create_typed` copies
`CreateRequest::check_all_epochs` (`app/request.rs` L146) before the run.
It is there to explain `checked_to`: with it true no row has a
`checked_to` (mr1 §6 *How far `create` checks*; `guard::capped_row` then
returns `None`).

r0 of this spec also echoed the run's three consent flags
(`--lockup-slot`, `--lockup-no-window`, `--reorder-slot`) and called them
Lane M's "the hand-out consents the draft carries". They are dropped. The
caller set those flags and still holds them; and a result that pairs "the
run was given `--lockup-slot`" with "row s needs `--lockup-slot`" is the
two halves of "a need means the creator consented", the inference section
9's L6 leaves to an mr1 spec PR. Lane M's item is in L6.

### 6.3 The closing checklist as items

What exists: `app/create.rs` L5043-L5144 builds `close: Vec<String>` from
these sources in this order, prints each as `"  - {line}"` and passes the
printed lines to `io.record_closing_checklist` (L5144). mr1 §7 `create`
*The closing checklist* (L29760-L29773) gives the order; among its
members: "the Jade 16-registration line (above)" and "§7a's
migrate-on-spend text (not on an epoch-less card)".

```rust
/// Which part of mr1 §7 *The closing checklist* an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChecklistSource {
    UnengravedSet,          // `guard::Unengraved::lines_on_chain` (L5043-L5067)
    RootCheck,              // `rootrun::checklist_lines` (L5084-L5091)
    SeedLanguageConsent,    // the `consent` lines (L5093)
    Jade16,                 // `JADE_16` (L5095)
    ColdcardFirstMatch,     // `handout::COLDCARD_FIRST_MATCH` (L5097)
    MigrateOnSpend,         // `handout::MIGRATE_ON_SPEND` (L5101)
    HotCheck,               // the `checklist` lines: the hot device and parentage checks (L5103)
    SeatCheckStep,          // `seat_check_step` (L5108-L5112)
    HeirSeatLine,           // the per-heir cardless-run line (L5113-L5123)
    SignerScreen,           // `error::signer_screen_line`, one per shape (L5128-L5130)
    DestroyRoot,            // the destroy line of a `--root` run (L5131-L5137)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistItem {
    pub source: ChecklistSource,
    pub shape: Option<usize>,   // `Some(k)` for `SignerScreen`, else `None`
    pub text: String,           // the printed line less its leading "  - "
}
```

`app/create.rs` keeps a `Vec<(ChecklistSource, Option<usize>)>` beside
`close`, one entry per line, and after L5144 calls
`io.record_closing_items(&items)`. Invariant, tested: `items.len()` equals
the printed lines' count and `format!("  - {}", items[i].text)` equals
`closing_checklist[i]`.

What this does not do: it does not split an item into a command and its
arguments, and it gives the lines of `UnengravedSet` one source. Lane M
asks for "structured items, not shell lines" without saying what an item
holds (`verify-design.md` M8); a finer split needs that said, and would cut
into `guard::Unengraved`, which PR 246 rewrites (section 9, L14).

### 6.4 `TypedOutcome` and `Io`

```rust
pub struct TypedOutcome {
    // … the five existing fields, unchanged …
    /// Each row's hand-out needs; empty before the kits are prepared.
    pub rows: Vec<typed::RowNeeds>,
    /// The request's `--check-all-epochs`.
    pub check_all_epochs: bool,
    /// The closing checklist's items; empty when it did not print.
    pub closing_items: Vec<typed::ChecklistItem>,
}

// trait Io, default methods:
/// Whether this `Io` wants `record_row_needs` (it costs one more pass of
/// the row sweeps). Asked once per `create` run.
fn wants_row_needs(&self) -> bool { false }
fn record_row_needs(&mut self, rows: &[crate::api::typed::RowNeeds]) { let _ = rows; }
fn record_closing_items(&mut self, items: &[crate::api::typed::ChecklistItem]) { let _ = items; }
```

`Capture` answers `wants_row_needs` from a field of its own, set only by
`create_typed`; it does not ask the caller's `Io`. It keeps the rows and
passes `record_row_needs` on, as it does `record_kits`.

As for the existing fields, a later failure does not retract a callback
already made (`api.rs` L187-L198), and "Captured data is not a success
certificate: always inspect the outcome" (L106). `api::create` and its
result are unchanged. refugium-wallet does not call `create_typed` today
(inventory section 2), so the three added public fields break no caller.

## 7. Asked for, and served by what exists

r0 kept a table here of Lane M items for which nothing is built. It was
outside the list Brian rules on. Its rows are now section 9's L20 to L27,
so that dropping them is ruled on with the rest. One of them owes a test,
which this build adds: `mint_mk1` is `api::record_plates`, and
`verify-design.md` I9 resolves it as "drops `mint_mk1` and adds a test
that `record_plates` equals the `mk encode` lines of `api::create` for
every kit plate of a named set". The existing
`api_record_plates_match_mk_encode` (`crates/mr-codec/tests/api_record_plates.rs`
L34) compares with `mk encode` itself. An `mk encode` line of a `create`
run holds a command, not a plate (no `mk1…` string is printed), so the
new row runs each printed command, in process and under `mk` where it is
installed, and compares the plate it mints with `record_plates`' for
that seat (plan, M0R-3). It is this build's one row about a command `mr`
prints, and is listed "printed" in `scripts/trace-runs-rows.txt`.

## 8. Tests and the golden replay

All new TRACE-row tests are in one new file,
`crates/mr-cli/tests/api_m0r.rs`, listed in `crates/mr-cli/tests/all.rs`
(so each test is `api_m0r::<row>` in the `cli_tests` binary). It is in
`mr-cli`'s tree because the fixtures are there and because each test can
run both the library call and `mr`, as `api_parity.rs` does
(`CARGO_BIN_EXE_mr` exists only for `mr-cli`'s tests). The plan lists
every row with its TRACE line. Two tests are not TRACE rows and not in
that file, since the functions they test are private: the `#[cfg(test)]`
unit tests `cap_days_rounds_down` beside `cap_days` in `api/epoch.rs`
(3,908 days for 10.7 years, 3,250 for 8.9, 0 for 0), and
`window_lead_of_maps` beside the private function of `api/handout.rs`
that turns `longest_lead`'s result and the lead used into a `WindowLead`
(it is the only test of `WindowLead::Unknown`: no fixture makes
`longest_lead` fail on a card the run has just read).

**RED.** Each phase's RED commit holds the phase's types as section 3 to
6 give them and each new function with a `todo!()` body (the API spec's
method, `SPEC_mr_codec_api.md` L1247-L1252), so `cli_tests` compiles and
each row fails by its own panic. Existing functions are not stubbed:
`current::answer`, `handout_consents` and the moved verbs keep their
bodies at RED. The plan names, per phase, the rows that pass at RED
(guard rows) and the rows that must fail.

Fixtures, all existing and all on test networks (checked 2026-11-28):

- `crates/mr-cli/tests/m11_common/mod.rs`: `Fx` (L117; testnet by default,
  L174), `Fx::strings`, `plate`, `record`, `seat_check`, `TIP`
  (L56: 1,000,000 / 1,900,000,000).
- The cards the M11 tests build from `Fx`: `OH`
  (`m11_address.rs` L15), `oh(&["add-wait:144 keep"])`
  (`m11_address_flag_lockup_no_window`, L654-L661: a lock-up row whose
  window is short at `--min-lead 2000`), `m11_address_refusals_open_first`,
  `m11_address_flag_accept_deadline` (L672), `m11_address_flag_beyond_horizon`
  (L684), `time_card()` (`m11_current.rs` L80;
  `m11_current_lead_unmet_longest_lead` L315: "a lead of at most 2,770
  days still reaches epoch 12"), `m11_current_ehi_cap_print` (L290: "lead
  10.7 years"), `oh(&["keep shift:-24"])` (L304: the within-scan refusal).
- E49's cap-line case at the horizon lead: `Fx::new(OH).rows(&["keep
  shift:-2"])`, slot 1. R0 r1 ran it: `mr current --slot 1 --lead 10y`
  prints "lead 8.9 years: the most the heir's default scan covers", and
  the stub's `longest_lead` gave `CapLine`, 280,800,000 s (3,250 days).
- A keyed seat: `Fx::new(OH).keyed(&[0])` (`m11_common/mod.rs` L184), and
  `Fx::plate_of` (L326) for another owner's key at a seat's path.
- `crates/mr-cli/tests/fj3_common`: `m_rvr("add-deadline-height:0 keep", …)`
  (`api_parity_member_policy_refuses_lockup_no_window`, `api_parity.rs`
  L791-L802).
- The signet set of `api_parity.rs` L12-L24 (`REC0`, `REC1`, `CARD`,
  `PLATE0`, `PLATE1`, `SC0`, `SC1`), the wallets bacon and zebra.
- For section 6: the `create` runs of `pr49_build.rs` L316-L324 (a row
  that needs `--lockup-slot`, `--lockup-no-window` and `--reorder-slot`)
  and `jf5_items.rs` L1045 ("checked to epoch 18").

A test that needs a `CreateRequest` for a run the CLI tests make by flags
builds the request by hand and first asserts parity: `create_typed`'s
`outcome.stdout()` equals `mr create`'s stdout for the same flags. Only
then does it read the typed fields, against that stdout.

Three `CreateRequest` builders the section 6 rows need exist only as
private functions of other test files, which `api_m0r.rs` cannot call:
`create_owner_heir` (`crates/mr-cli/tests/api_parity.rs` L93), and
`typed_qms` (L133) and `typed_root` (L241) of
`crates/mr-codec/tests/api.rs`, a different crate's test binary.
`api_m0r.rs` carries its own copy of each (`m0r_owner_heir`,
`m0r_two_shapes`, `m0r_root`), with the helpers they use, on the same
public seeds and the same network. That is new test code (the plan
says so in M0R-4); no existing test file is edited, and each
copy's request goes through the parity step above before a typed field
is read, so a copy that drifts from `mr create` fails there.

The same holds for five small `Fx` builders, private to sibling test
modules: `oh()`, `marked()` and `time_card()` of `m11_current.rs`
(L76-L94) and `oh()`, `marked()` of `m11_address.rs`. Each is two to
eight lines on `Fx`'s public fields; `api_m0r.rs` has its own copies,
and the rows that use them compare with `mr`'s own output on the same
card.

**Golden replay.** `bash scripts/golden/run.sh <baseline mr> <filter>
<floor>` with the baseline built from `25051a06b` (or the later master
the phase is rebased on; the plan records which). `<filter>` is `all()`
less the machine's baseline failing set: the tests that fail on that
machine in a plain run of the untouched baseline, recorded by name in
M0R-0. In the cloud container that set is five `mr-sitting` tests that
cannot pass as root there (R0 r2); on a machine where the suite is green
it is empty and the filter is `all()`. The phase-close gate's suite line
passes when the candidate's failing set equals the recorded one (plan
section 1.1). The replay passes when
`run.sh` **exits 0** and prints `differ: 0`, with "compared" at or above
the floor recorded on the same machine with the same filter. The corpus
digest is recorded with each run's `test<TAB>digest` lines; a digest
that differs between two runs is examined per test and is not by itself
a failure (plan section 1.2). `differ: 0` alone is not a pass:
`run.sh` also exits 1 when a test fails or when it compared fewer runs
than the floor, and a run that compared little differs little. It needs
`cargo nextest` (0.9.146, CI's pin) and has no `cargo test` form: under
`cargo test` the wrapper gets no test names (`verify-corpus.md` section
3). At `25051a06b` the harness does not exit 0 against an untouched
checkout until the plan's M0R-0 has made `verify-corpus.md` section 6's
changes to `scripts/golden/run.sh`. The new tests' own `mr` runs are
compared too. The replay is the proof for H7 and for "`mr member` and
`mr address` unchanged" (section 4.6) and "every kit note unchanged"
(section 6.1).

## 9. Left out

Each row: the item, why it is out, and what would let it in. "Ruling"
means Brian's; "spec PR" means a change to mr1 by the spec thread. This
table is the whole list Brian rules on: rows L1 to L19 are left out for
the reason given; rows L20 to L27 are asked-for items that an existing or
a new call already serves, listed so that building no call of that name
is ruled on too.

| # | Item | Why it is out | What it needs |
|---|---|---|---|
| L1 | M0a: one result with every refusal, warning and note at once ("N problems give N"); typed opening dates and safe gap on a `create` lock-up refusal | MD-6 (a) put the model off. `create` stops at its first refusal and later checks rely on earlier ones; running on is a behaviour change in admission code, which hard rule 1 forbids | A ruling that reopens MD-6: collect mode per check with a stated list of checks safe to continue past, or one refusal per run with more `FailureKind`s (`verify-design.md` I4, question 1) |
| L2 | `create_plan` | MD-5 (a). `api::analyze_create_plan` is a different thing (public plan, first cards only) | A ruling that reopens MD-5 |
| L3 | Cancel flag and progress | MD-11 (a) | A ruling that reopens MD-11 |
| L4 | Any cargo feature (`serde` behind a feature, `sitting`) | API spec hard rule 4; test `fi_root_no_fixture_list_or_feature_in_src`; W-14 design decision "MD13 (c)" (not the API spec's MD-13) | Nothing: void |
| L5 | M0d: `seat_records`, `hot_child`, `verify_set` with seeds at a sitting, plate loading, child re-check, the seed form of `letter_check`, `hot_public_record`, `hot_floor`, the `#[used]` marker, the compile-fail test | No caller since W2 phase D: `mr-sitting` and `mr_codec::sitting` do the sitting; mr-gui has no hot wallet (`verify-design.md` C2, I1) | Void as written. `hot_public_record` and `hot_floor` belong under the wallet's `w2-hot-wallet-spend` |
| L5b | A passphrase on `verify`'s card form, `member`, `address`, `export` | It is FOLLOWUP `mr-m11-passphrase-prompt` and open PR 246, which builds it | PR 246's own gates |
| L6 | The parser of the kit notes' consent lines; the "consented <date>" composer; any rule "a need means the creator consented" | The composed line is not mr1 text; the lines state needs, not consents; the grammar has changed five times and the parser would have to say which versions it reads (`verify-design.md` C3). Funds safety: the output switches off hand-out refusals | A spec PR to mr1 §7 that fixes the composed line and its date form (or leaves it to the wallet), states the needs-means-consented rule and its "checked to epoch <c>" limit, and keys the result by shape and slot. Section 6.1's `RowNeeds` gives the same facts at mint time without a parser. Also here: Lane M's "the hand-out consents the draft carries" in `create`'s result. The three flags are the caller's own; echoing them beside `RowNeeds::needs` would hand a caller both halves of the needs-means-consented inference, so the echo waits on the same spec PR (section 6.2) |
| L7 | The seed-shaped-text matcher moved into the library with parameters | Built in the wallet under PMD-7r (`refugium-view/src/field_guard.rs`); widening past the English list is a change to PMD-7r (`verify-design.md` I6) | A ruling to change PMD-7r, with each test's expected verdict written |
| L8 | `plates_to_destroy` | No mr1 rule; its inputs are the wallet's wizard state; UI §8.2's dependency rule predates per-shape stubs (`verify-design.md` I5) | A ruling: a library call, or library facts with the comparison in the wallet; then either an mr1 plate-dependency rule or an enumerated table of changes |
| L9 | `compromise_plan` | Predates mr1 §5f and `mr lost-or-stolen`; whether it is that verb as an API call is not said (`verify-design.md` I7). Wrapping it moves about 2,000 lines of `mr-cli/src/lost_or_stolen*`, which PR 248 edits | A ruling on what the call is; then its own spec |
| L10 | Typed failing seats and plates from `api::verify` | `verify` reports by exit code and lines; typing them means hooks through `app/verify.rs` and `seating.rs`, both rewritten by PR 246 and PR 249 | PR 246 and PR 249 merged; then a small spec. `verify_plate` (section 5) covers the per-plate half now |
| L11 | A member's descriptors and md1 strings as typed values (`HandedOut::Printed` today) | The hook belongs beside `r.lines(output)` (`app/member.rs` L699), inside PR 246's hunk L681-L716 | PR 246 merged |
| L12 | `mr current` rebuilt on `api::current` | It deletes lines PR 249 edits (`mr-cli/src/current.rs` L229-L237, L285, L288) and adds a failure path (H8) | PR 249 merged |
| L13 | `mr member`'s non-policy forms and `mr address` rebuilt on `api::hand_out`; `--for-spend` through an API call | Not needed for byte parity (they run the same moved code); a rebuild is a refactor of `mr-cli` the constraints rule out this round | PR 246 and PR 249 merged; then decide whether it is wanted at all |
| L14 | A closing-checklist item split into command and arguments, or finer sources inside `UnengravedSet` | The structure is not specified (`verify-design.md` M8); it cuts into `guard::Unengraved`, which PR 246 rewrites | The structure said (the UI spec's or a ruling), and PR 246 merged |
| L15 | `manual_commands` | **Moved out of the kept list.** Lane M gives one phrase ("the mr1 §7a commands filled in for a setup") and no input, output or source rule (`verify-design.md` I7). What exists already: `error::procedure_pages()` (the pages `mr procedure` prints), `handout::current_command` (`handout.rs` L1876) and the §7a recipe `mr member --for-spend` prints (`handout::spend_recipe`, L1213). A call that composes commands `mr` itself never prints would add printed commands with no mr1 text and no TRACE quote, and the "run what you print" rule would have nothing to list | A ruling, or UI-spec text for U5, naming which §7a steps, for which run, in which form; and whether such commands count as printed commands under `scripts/trace-runs-check.py` |
| L16 | A differing-character count "over `repair`" | **Moved out of the kept list.** mr1 §3 gives `repair` one meaning, corrected positions of one string, and that count is already data: `repair::Repair::corrections` (`repair.rs` L46-L66). The wallet's need is a distance between a plate string and what a holder typed (`whole_diff`, `refugium-view/src/create/late.rs` L575), a UI rule with no mr1 text. `repair.rs` is also rewritten by PR 249 (+150 lines) | A ruling on which of the two is meant; if the two-string distance, an mr1 or UI-spec rule for it. Nothing blocks the wallet meanwhile |
| L17 | The agent journey corpus as a golden input | The harness wraps the test suite only; a journey corpus input does not exist as a file | A decision that it is wanted, and the corpus |
| L18 | Promoting `app::common::read_card_any_network` and `app::create::TEMPLATE_PRESETS` out of the hidden `app` module | Not asked for; the wallet reaches them today | A request |
| L19 | MD-4 option (b) for the new calls: a request field saying whether the caller chose the minimum lead (`min_lead_given`) on `api::current`, `api::longest_lead` and `api::hand_out` | MD-4 was ruled (a): the process-wide `OnceLock`s stay. r0 put the field on `current` alone, which decided (b) for one call and left `hand_out` mixed. Under (a) a library caller's within-scan refusal says "(the default)" after a minimum lead the caller chose, and leaves off its closing remedy ", or give the `--min-lead` you meant" (section 3.3): two wrong words and one missing clause in a refusal text, no wrong number, epoch or verdict. `api::address` has the same limit today | A ruling that reopens MD-4 for these calls (and then for `api::address` and `member_policy`, so that all agree), or that accepts the wording limit |
| L20 | `mint_mk1` | `api::record_plates` is it (`verify-design.md` I9). No "M15 mk1 vectors" exist to test against (I3 item 2). The test I9 asks for is built (section 7; plan M0R-3) | A ruling that the name is dropped |
| L21 | `export_descriptors`, `rebuild_from_plates` | `api::verify` then `api::export` (API spec L39-L46) | The same |
| L22 | BIP 388 policy text, `member --as policy` | `api::member_policy`; `api::hand_out` with form `Policy` | The same |
| L23 | `index_check` | `HandOutRun::index_warning` (section 4.3 item 7); `handout::index_warning` (`handout.rs` L1356) is public | The same |
| L24 | `letter_check`, the seed-free form | `seeds::word1_letter` (`seeds.rs` L1633), `block_bounds` (L1442) and `block_table` (L1450) are public and the wallet calls the last two already. The form that takes a seed belongs to `mr-sitting` (L5) | The same |
| L25 | `build_kits` | `kits::build_kits`; its typed view is `TypedOutcome::kits` | The same |
| L26 | "checked to epoch c" and `--check-all-epochs` in the result | Built: sections 6.1 and 6.2. The draft's consents in the result are not (L6) | Nothing for the first two |
| L27 | A lock-up refusal of `create` carrying opening dates and safe gap | In the refusal's text today; a typed form is a new `FailureKind` payload, which is the M0a question | L1's ruling |

## 10. Checks run for this draft, and what was not checked

R0 r1 (2026-11-28, `design/agent-reports/R0-m0-remaining-r1.md` section
0) compiled r0's types and calls as a stub, ran the probes this fold
cites (the E49 cases, the refusal kinds, the trial merges with PR 246,
249 and 250) and ran both trace scripts on the plan's rows. This fold
(2026-11-29) changed documents only: it re-read the code lines it newly
cites and re-checked every mr1 quote and plan `Line` cell by script. It
compiled nothing and ran no test.

Run by the author for r0, 2026-11-28, read-only:

- Every file and line cited in sections 2 to 6 was read at `25051a06b`.
- The hunk positions of section 2 were read from
  `git diff -U0 origin/master...refs/pr/<N>` for PR 246, 248, 249, 250 at
  the heads named there.
- `member::run` has two callers (`grep -rn 'member::run('`).
- Each fixture of section 8 exists under the name given (`grep`).
- Each mr1 passage quoted was read at the line given.

Not run:

- The texts this fold changed have not been compiled: `run_current` and
  the request types without `min_lead_given` (3.3, 3.4),
  `WindowLead::Unknown` (4.2), `SeatTie`, `SeatFit` and
  `PlateProblem::KeyMismatch` (5.2), `RowNeeds::reorder_later` as an
  `Option`, `Io::wants_row_needs` and `TypedOutcome::check_all_epochs`
  (6). R0 r2 then compiled all of these, with `kits::row_needs` as a
  real refactor of `handout_consents` and the row-needs statement after
  `app/create.rs` L4321 (`cargo check --locked --workspace
  --all-targets` clean), and ran the source-scan tests on that tree (66
  passed). **One text is still compiled by nobody: the closing-checklist
  hook** of section 6.3 (the sources kept beside `close` over
  `app/create.rs` L5043-L5144, and `record_closing_items`); R0 r1
  compiled its types only. The plan's M0R-4 STOP covers it.
- The golden replay has not exited 0 anywhere yet: at `25051a06b` it
  cannot, before M0R-0's harness changes (section 8). No gate of the plan
  has been run end to end.
- `SeatTie::OtherKey` and `KeyMismatch` were probed by R0 r2 on the
  row's fixture and on its fallback: `OtherKey`, `KeyMismatch { seat: 0
  }`, and `mr verify` fails the same set.
- R0 r2 ran `run.sh` with M0R-0's two changes three times: the two
  changes work, `differ: 0` each time, and exit 1 each time for five
  baseline `mr-sitting` failures. With the failing-set rule and the
  filter of section 8, R0 r3 ran M0R-0 in scratch and the replay exited
  0 twice (`differ: 0`, 17,760 compared).
- No Bitcoin Core behaviour is involved and none was checked.
- The source-scan tests (`fi2_scan.rs`, `m13a_fold_r5_single_writer_source_scan`
  and the `scripts/api-move-check.py` family) were not run against the new
  file names; the plan runs the full suite at each phase close.

## 11. STOP conditions for the implementer

Stop and report, do not work around, when:

1. A step would change a byte `mr` prints, an exit code, a card or a
   vector (the golden replay differs, or an existing test or snapshot
   needs an edit).
2. A step needs a `Failure` made in new code, a new `Error` variant, or
   an edit to a file section 2 lists as not touched.
3. An existing TRACE row or its quote would change, or
   `python3 scripts/trace-quote-check.py` reports a new miss.
4. `row_needs`'s line for any row differs from `handout_consents`'s at
   the base for the same card (section 6.1).
5. A `refusals[i].text` is not found in the failure message (section 4.4).
6. A fixture a row names does not give the case the row needs (R0 r1
   probed the `ShortWindow` refusal and E49's three cases and the `None`
   case on the fixtures named; R0 r2 probed `KeyMismatch`).
7. A PR head named in section 2 has moved so that a hunk now touches a
   line this build edits.
8. Anything in section 9 turns out to be needed to finish a kept item.
9. `kc` is not usable at `app/create.rs` L4321 as section 6.1 writes it,
   or `row_needs` would have to be called on a path `mr create` or
   `api::create` runs.
10. `scripts/golden/run.sh`, run with the machine's filter, does not
    exit 0 against an untouched checkout after M0R-0's two changes: no
    phase after M0R-0 starts.
11. The candidate's failing set differs from the machine's recorded
    baseline failing set, by a test more or a test fewer, or a phase row
    is in it.
