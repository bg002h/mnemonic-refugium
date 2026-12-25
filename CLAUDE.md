# CLAUDE.md — mnemonic-refugium (`mr`)

Refugium `mr1` cards: `crates/mr-codec` (library, no CLI deps),
`crates/mr-cli` (binary `mr`) and `crates/mr-sitting` (binary `mr-sitting`,
Linux only; spec `design/SPEC_mr_sitting.md`).

@AGENTS.md

## Known hazards

- **API calling convention (mr-codec).** Every `api` call takes an explicit network (there is no network-less call) and must run on a caller thread with at least the codec's `par::STACK_BYTES` of stack (mr-sitting: 1 MiB, measured).
- **Output contract (mr-cli, mr-codec).** `Io` lines print at once, before the report; the report prints at the end. Preserve that split, the exit status and the structured values the `api` returns, so the library and `mr` stay in step.
- **Repair is not verification (mr-cli).** A successful `mr repair` only means the checksum corrected. Its exit code sums bits (errata E105): 16 a correction, plus 4 when no chunk set checks it (a single string), plus 2 when that string is no card; any other result that is no card (a whole chunk set, a clean string) prints nothing and exits 2. A card that decodes is still not the holder's card. The next step is `mr verify --digest`, never an assumption that the wallet is right.
- **Consumers pin mr-codec independently.** refugium-wallet (home of mr-gui) pins mr-codec by git rev in its own `Cargo.lock`. Inspect that pin before assuming this checkout's API is available there.

## Where things are

- **Spec (normative):** `design/SPEC_refugium_mr1.md`. Where the plan and the
  spec disagree, the plan is the defect.
- **Not in this repository:** the plans, follow-ups, wording review, agent
  reports and coordinator notes. The maintainer keeps them in a private
  repository, with the history before this one began. Never commit them here,
  whatever a rule below, a comment or a spec says about filing one; every
  such name points to that private repository. If you cannot reach it, put
  the note in your answer, not in a file here.
- **CI here:** `.github/workflows/ci.yml` (fmt, clippy, tests, windows-check,
  manual-mr) and `trace.yml` only. The `doc` and `regtest` jobs named below are
  not in this repository, so a green CI here says nothing about them.
- **Trace:** `design/TRACE_mr_v0_1.md` — one spec rule = one test row. A phase's
  RED rows are its TRACE rows; test functions carry the row name exactly.

## Process gates (plan §6)

- The plan is frozen at M15; do not re-anchor its phase text. Since spec PR
  36 a spec change reaches the build through, and is recorded by: the spec's
  own "Build impact" notes, the errata E-entries and TRACE rows; from spec PR
  58 on, the spec thread's numbered build-impact note for that PR where it
  wrote one (`handoffs/<round>/spec-prNN-build-impact.md` in the project's
  shared folder; not PR 59); the FOLLOWUPS lines with status `owed-to-build`
  that the audit's rule adds from 2026-10-06, one per build-impact item,
  closed by its GREEN commit; and the quote allowlist's entries (below). The
  plan's status says the same.
- TRACE's quotes are checked against the current spec by
  `python3 scripts/trace-quote-check.py` (stdlib only; its tests:
  `python3 scripts/test_trace_quote_check.py`), locally and in CI's `trace`
  workflow. A new miss, a stale allowlist entry or an unreadable quote fails
  it; known misses are in `scripts/trace-quote-allowlist.txt`, keyed by test
  name. Only a PR that changes spec text a row quotes adds entries, one per
  row it strands (`--write-allowlist`, then check the diff adds only those);
  a PR that writes or changes TRACE rows fixes their quotes and drops their
  entries, never adds one. TRACE's line numbers are not checked.
  `python3 scripts/trace-runs-check.py` (same workflow; definitions and
  its claim in its header) fails a printed-command row whose test runs
  nothing printed. The printed-command rows are those
  `scripts/trace-runs-rows.txt` lists "printed": a PR that writes a TRACE
  row about a command `mr` prints lists it there, and a row its advisory
  check flags that the list does not hold fails ("not printed" for a row
  about no printed command). Its known misses,
  `scripts/trace-runs-allowlist.txt`, only shrink: a PR that writes or
  changes such a row or its test makes the test run the printed command and
  drops the row's entry, never adds one, with three exceptions. A spec PR
  whose printed-command rows' tests a later build writes adds one "test not
  found" line per such row, in a commented block naming the FOLLOWUP that
  owes them (`owed-to-build`, one item per row); the build commit that
  writes a row's test drops its line, or, only for a row the FOLLOWUP marks
  as partial-command advice (the advised words put in a command the test
  types, which the check's definition 2 cannot judge), puts the row's "runs
  nothing printed" line in its place. A build plan's own new row of that
  kind, listed and marked so as an item of that FOLLOWUP (of one the plan
  files, where the spec owes none), gets its "runs nothing printed" line in
  the commit that writes the row. The build adds no other line.
- Before building against a moved spec or baseline (md-codec rev, miniscript
  rev), re-check them; a GREEN expires when its inputs move.
- One implementer per phase, in a git worktree (never under `/tmp`), TDD: RED
  rows first, GREEN in the same phase.
- Phase close: `cargo nextest run --locked`, `cargo test --locked --doc`,
  `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
  --document-private-items --all-features` (CI's doc job; rustdoc rejects a
  bare `<k>` in a doc comment),
  `bash ci/repro/vendor-freshness.sh`, `python3 scripts/trace-quote-check.py`,
  and the phase's TRACE rows run by exact
  name (`-E 'test(/(^|::)<row>$/)'`), with the matched count quoted against
  TRACE in the phase-close commit. A short or empty count is a FAIL. Without
  nextest: `cargo test --locked -p <crate> --test <cli_tests|codec_tests|sitting_tests> --
  --exact <file>::<row>` (each test's name is `<file>::<row>`, see below).
- Integration tests build as ONE binary per crate: `tests/all.rs` lists every
  `tests/*.rs` file by `#[path]` (`cli_tests`, `codec_tests`, `sitting_tests`; except
  for the separate test binaries in each crate’s Cargo.toml). For example,
  `scrub_residue` uses its own global allocator. Run it with
  `cargo nextest run --locked -p mr-codec --test scrub_residue` or, without
  nextest, `cargo test --locked -p mr-codec --test scrub_residue`. A new test file goes in `tests/` as before AND gets a
  `#[path] mod` line in `all.rs` (the `every_test_file_is_listed` test fails
  otherwise). A shared helper dir `<name>/mod.rs` is declared once in `all.rs`;
  test files reach it with `use crate::<name>;`, never `mod <name>;`. insta
  snapshots are named `cli_tests__<file>__<name>.snap`. From M14 on, the gate
  also runs the `#[ignore]`d Bitcoin Core rows: `scripts/regtest-spend/run.sh
  <core-bin-dir>` (it sets `MR_BITCOIN_BIN` and `MR_REQUIRE_BITCOIND=1` and
  passes `--run-ignored all`). The public CI does not run this step (plan §6
  step 7).
- After each phase: a mandatory whole-diff adversarial review. Its report
  goes to the private repository, never into this one.
- External protocol facts (BIP-39, BIP-85, BIP-93 BCH, BIP-388, Core RPC) are
  checked against their authoritative source text.
- Provisional values live only in `mr_codec::layout`; every vector that
  depends on one is tagged in the corpus manifest. None is open now (Q1,
  Q11 and Q35 closed; the purpose number is 270028, spec PR 35).
- md-codec is a git dependency (plan D2). After any dependency change run
  `cargo vendor --locked vendor/`, commit `vendor/`, and run the
  vendor-freshness script (it grounds both git sources against upstream).
- Any `mr` flag change updates the toolkit manual's `mr` chapter in lockstep.
- A PR that changes `mr` flags or printed text also bumps the one-line pin
  `ci/toolkit-manual.rev`. Merge the toolkit PR holding the matching manual
  change first, then set the pin to toolkit `master` (that merge commit or
  later) before the mr PR is offered for merge. CI's `manual-mr` job refuses
  a pin that is not on toolkit master's first-parent history, and lints that
  commit's `45-mr.md` and the `mr` lines of `cli-subcommands.list` against
  the `mr` the PR builds. It checks verbs and flag-table flags only, not
  printed text (toolkit FOLLOWUPS `verify-examples-skips-mr`) and not flags
  in synopses or examples.
- `mr --version` prints the commit it was built from (`crates/mr-cli/build.rs`,
  e.g. `mr 0.1.0-alpha.5 (ee692025)`; `mr-sitting --version` prints the
  same stamp); README "Install / update" has the reinstall line to run
  after a build PR merges.

## Tests and builds

- Use `cargo nextest run --locked` (parallel); fall back to
  `cargo test --locked --workspace` only where nextest is not installed.
  Capture a run once to a file and grep it; never run a suite twice for counts.
- Never use `--release` for speed: `[profile.test]`/`[profile.dev]` are
  `opt-level = 2`, which keeps debug assertions and overflow checks.
- `/tmp` may be a small tmpfs: keep `target/` and worktrees off it.
