# SPEC: the `mr-codec` library API for creating and restoring a wallet

> **Status: DRAFT r2: review r2 folded (2026-10-19), not re-reviewed.**
> Every build step below was replayed as printed, each commit green on the
> pinned toolchain (`design/agent-reports/mr-codec-api-spec-r1-fold.md`;
> B2 to P6 redone for r2, `design/agent-reports/mr-codec-api-spec-r2-fold.md`).
> Author: the spec thread, 2026-10-18, at Brian's direction of the same day. Base: `origin/master` at
> **`f8f8b786`**: every path, line number, item and test name below is at
> that commit unless it says otherwise. Parts of this spec kept in other
> files: `design/SPEC_mr_codec_api_provenance.md` (Appendix P, generated);
> `design/mr-codec-api/moves.tsv` (the move table, generated, normative);
> `design/mr-codec-api/coverage.tsv`, `coverage-tests.tsv` and
> `provenance.tsv` (Appendix P's data); `scripts/api-stub/lib_stub.rs` and
> `cli_stub.rs` (the text of every new type and function, compiled;
> normative where section 3 says so); and the scripts section 11 lists
> (`scripts/api-move-apply.py` makes the move commit C1).
> Section 10 holds the points Brian rules on; the build does not start
> before he has (all ruled, MD-13 (a) included).
> M0's remaining calls: `SPEC_mr_codec_api_m0_remaining.md`.

## 0. Summary

The GUI (`refugium-wallet`) runs on stand-in data because `create`,
`verify`, `export` and `address` live in the `mr` binary, not in a library.
This spec moves those four verbs, and everything they run, from `mr-cli`
into `mr-codec` as `mr_codec::app` (moved code, unchanged), puts a small
documented surface over it, `mr_codec::api` (four calls, one request type
per verb, an `Io` trait for prompts, and an `Outcome` holding exactly what
`mr` prints), and rebuilds `mr` on that surface. Nothing `mr` prints, takes
or writes changes. Every existing test and vector passes unchanged except
three source-scan helpers (section 5.3, must-decide MD-2). New parity tests
show the library and `mr` give byte-identical output, and a differential
run of the whole suite against the base binary shows it for every `mr` run
the tests make (section 7).

The two journeys (Brian, 2026-10-18):

- **Create a wallet**: `api::create` with the seats' key records (from the
  signers), the roles, the slot table and the tip. It returns the card
  (`MintedCard`: strings, set id, digest) and every line `mr create`
  prints (kit notes, plate commands, closing checklist).
- **Restore from a backup**: the holder types the card, the mk1 plates and
  the kit notes' `--seat-check` values; `api::verify` checks them;
  `api::export` returns the watch-only descriptors (`WatchDescriptor`, each
  with its checksum) that the GUI imports into Bitcoin Core as a watch-only
  descriptor wallet; `api::address` gives the address to check on a
  signer's screen. Balance and the unsigned PSBT are Core's
  (`getbalances`, `walletcreatefundedpsbt`) and the GUI's, not mr's.

## 1. Scope

### 1.1 The `mr` code the journeys use

| Journey step | `mr` verb | Entry at the base | What it pulls in |
|---|---|---|---|
| Create | `mr create` | `crates/mr-cli/src/create.rs:run` (L1865-L1879) | `create.rs`'s pipeline (`run_mapped`, `run_numbered`, …), all of `create/*.rs`, `keys.rs`, most of `seat.rs`, `common.rs`'s card reading, report and texts, `vocab.rs` |
| Restore: check the set | `mr verify` | `verify.rs:run` (L593-L987) | `verify.rs`, `verify/parentage.rs` (the parentage form reruns `create`'s history rules) |
| Restore: watch descriptors | `mr export` | `export.rs:run` (L762-L2040) | `export.rs` less its `--heir-file` OS code |
| Restore: address check | `mr address` | `address.rs:run` (L70-L339) | `address.rs`, `handout.rs`'s `TipArgs` and `GuardArgs` methods |

(A line range here and in `moves.tsv` starts at the item's first doc
comment or attribute.) `mr upgrade` runs `create`'s pipeline
(`create::run_upgrade`), so it rides on the moved code; it is not part of
the API. What the library already holds stays where it is:
`mr_codec::current`, `mr_codec::kits`, `mr_codec::handout`,
`mr_codec::export`.

### 1.2 In and out

IN:
- the golden corpus (P1): every `mr` run of the test suite compared, byte
  for byte, between the base binary and the build (section 7);
- `api::create` (the GUI plan's M0b `create`) and, from M0c, only what
  restore needs: `api::verify`, `api::export` (the GUI plan's
  `export_descriptors`) and `api::address`;
- `mr` rebuilt on them, with parity tests.

The GUI plan's lane M (`refugium-wallet/design/IMPLEMENTATION_PLAN_mr_gui_v1.md`
L965-L1032) is the seed, read as intent: its M-1 (catch-up to mr1 PRs 32
to 35) is done, master carrying those and every later PR to `f8f8b786`; its
M0-pre is section 7; its M0b and M0c are cut as below.

OUT (later rounds): hand-out (`hand_out`, M0c's structured guards),
`mint_mk1` and M0e, M0d's sittings, M0f/M0g, every fold J screen,
`create_plan` as a call of its own (MD-5), the M0a diagnostics model
(MD-6). The API keeps every behaviour `mr` has today, fold J included: each
request has a field for every flag of its verb (section 3.6), so nothing is
lost; the GUI leaves the fold J fields empty this round.

### 1.3 Hard rules

1. **No behaviour change.** No `mr` flag, help text, printed text, exit
   code, card byte or file the tool writes changes. A step that would change
   one is a STOP (section 12). The one text that does change is the location
   in a panic's line (`mr: internal error (a bug) at <file>:<line>`), which
   names the moved file; it changes with any edit of a file today, and no
   test or spec rule pins it.
2. **No change** to `design/SPEC_refugium_mr1.md`, any TRACE row or any
   vector. `python3 scripts/trace-quote-check.py` stays 0 new / 0 stale.
3. **Entropy is input only.** `mr` has no RNG (`create` reads typed root
   entropy, `create/rootrun.rs:read_roots`). The API takes entropy only as
   supplied input, a root or seed the caller types (through `Io` or a
   request field). Nothing here generates a seed, salt, nonce or random
   value. Tests and examples use only the signet test wallets bacon, flag,
   gas, slice, summer, they and zebra, typed in.
4. **No cargo feature and no environment read** in `crates/*/src`, and no
   `[features]` table in the three manifests: the test
   `fi_root_no_fixture_list_or_feature_in_src` (`crates/mr-cli/tests/fi2_scan.rs`)
   refuses both (spec fold I).
5. Test seeds are signet only.

## 2. Architecture after the build

### 2.1 Layout

```
crates/mr-codec/src/
  lib.rs            + `extern crate self as mr_codec;`, `pub mod api;`,
                      `#[doc(hidden)] pub mod app;`
  api.rs            NEW (P5): the documented surface (section 3)
  app/mod.rs        NEW (C1): `#![allow(missing_docs)]`, R-LINT's lines and
                    the `pub mod` lines
  app/common.rs     from mr-cli common.rs (67 items)
  app/create.rs     from create.rs (48 items)
  app/create/*.rs   whole: chainrun, hotrun, kitrun, platelead, policy,
                    rootrun, seedrun, shapes, sibling, uprun
  app/verify.rs     from verify.rs (23 items)
  app/verify/parentage.rs   whole
  app/export.rs     from export.rs (55 items)
  app/address.rs    from address.rs (2 items)
  app/keys.rs, app/vocab.rs whole
  app/seat.rs       from seat.rs (24 items)
  app/handout.rs    from handout.rs (2 impl blocks)
  app/exit_codes.rs from exit_codes.rs (6 constants)
  app/root.rs       from root.rs (`ask_root_passphrase`); W-14 stage 4 adds, from
                    mr-cli's root.rs, `NONE_WARNING`, `TOSS_RULE`, `ENGRAVE`, `mask_of_letters`,
                    `mask_letters`, and the new `plate_letters_line` and `screen_fingerprint_line`
  app/request.rs    born in mr-cli (B1), moved whole (C1)
  app/io.rs         born in mr-cli (B2, B3), moved whole (C1); P5 adds
                    `ScriptedIo` and `NO_HEIR_FILE`
  (all of app/ arrives in the one pure-move commit C1)
crates/mr-cli/src/
  main.rs, out.rs, noecho.rs, the other verbs: unchanged but for section 4
  terminal.rs       NEW (B2): `TerminalIo`, `mr`'s `Io`
  common.rs, create.rs, verify.rs, export.rs, address.rs, seat.rs,
  handout.rs, exit_codes.rs, root.rs: what stays (section 6.2), each with
                    one re-export of its `app` module (rule R-MOD)
  keys.rs, vocab.rs, request.rs, io.rs: R-MOD's `//!` line and re-export only
```

The destination of every top-level item is `design/mr-codec-api/moves.tsv`
(normative: 501 items move, 102 stay; the `-` rows are `use` and `mod`
lines, which rules R-USE and R-MOD settle). Its generator is
`scripts/api-moves.py` (`--check` re-derives it from the base).

### 2.2 Two modules

- `mr_codec::app` is the moved code. It is `#[doc(hidden)]`, and its
  `mod.rs` carries `#![allow(missing_docs)]`: the moved items were a
  binary's, with no public docs to give. `mr-cli` uses it through the
  re-exports; the GUI never names it.
- `mr_codec::api` is the surface the GUI uses (section 3), documented. It
  and `app/io.rs`, `app/request.rs` are the only code that is not a move.
  `mr`'s four verbs call it (section 4), so `mr` is rebuilt on it.

`mr-codec` gains no dependency: the moved code uses `bitcoin`, `md-codec`,
`mk-codec`, `serde_json`, `unicode-normalization` and `zeroize`, all in
`mr-codec`'s manifest already. Nothing that needs `clap`, a terminal, a
file descriptor or the process moves: the clap structs and value parsers,
the prompts (`common::ask`, `ask_until_empty`, `ask_secret`, `noecho.rs`),
the writer (`out.rs`) and `--heir-file`'s OS code stay in `mr-cli`.

### 2.3 `extern crate self as mr_codec;`

The moved code names the library `mr_codec::…` (it was a dependent
crate's). C1 adds `extern crate self as mr_codec;` to
`crates/mr-codec/src/lib.rs`, after its `//!` lines, so those paths resolve
inside `mr-codec` unedited. (`scripts/api-stub-check.sh` adds the same line
and compiles.)

### 2.4 Process-wide values (MD-4)

`common.rs`'s `NETWORK_GIVEN`, `MIN_LEAD_GIVEN` and `SEAT_CHECK_POSITIONS`
are `OnceLock`s that `main` sets once from argv. They move as they are, and
`main` keeps setting them through the re-export. A program that never sets
them gets `network_given()` true (the network counts as typed),
`min_lead_given()` false (the default lead) and no argv positions (a
`--seat-check` usage error then names the value by its index). The GUI
never sets them, so the API behaves as `mr` does with `--network` typed and
no `--min-lead` typed.

### 2.5 Stack

`mr` runs each verb on a thread with `mr_codec::par::STACK_BYTES` of stack.
The API spawns no thread (one would lose the test hooks of section 6.6), so
a caller runs each `api` call on such a thread; `api.rs`'s module doc says
so, and the tests of section 8 do it.

## 3. The API

The normative text of every new type and function is
`scripts/api-stub/lib_stub.rs`: module `api` (for `api.rs`), `app::io` (for
`app/io.rs`), `app::request` (for `app/request.rs`), `app::root` (the moved
`ask_root_passphrase`'s new body) and `app::common`'s `Stream`, `Printed`
and `Report::printed`. The build copies those bodies verbatim, `stub::`
read as `crate::`, and drops the stand-ins (`app::common`'s `Failure` and
`Report`, the `todo!()` functions), which are the moved items themselves.
This section explains them; where it and the stub differ, the stub is the
text and the difference is a defect to report.

### 3.1 The four calls

```rust
pub fn create(req: CreateRequest, network: Network, io: &mut dyn Io) -> Outcome<Option<MintedCard>>;
pub fn verify(req: VerifyRequest, network: Network, io: &mut dyn Io) -> Outcome<()>;
pub fn export(req: ExportRequest, network: Network, io: &mut dyn Io) -> Outcome<Vec<WatchDescriptor>>;
pub fn address(req: AddressRequest, network: Network, io: &mut dyn Io) -> Outcome<Option<String>>;
```

Each takes its request by value (MD-13 (a); the request is dropped, and its
secrets scrubbed, when the call returns), and runs the moved verb,
`app::<verb>::run(&req, network, &mut report, &mut capture)`, where `capture` is a private `Io` that passes every call on
to `io` and keeps the `record_*` values; then, as `main` does, it drops the
report's usage-quiet trailer lines when the result is a usage failure (code
2).

- `api::verify` first lower-cases `set_id` and `digest`, and
  `api::address` `kits_updated` (`make_ascii_lowercase`, the value
  `verify.rs:parse_id` and `common.rs:parse_kits_updated` give), so a value
  in either case gives `mr`'s outcome (MD-13 (a); T13).
- The network is required, never an `Option`: there is no network-less
  call. (`mr` maps a missing `--network` to mainnet before it calls.)
- The value is the verb's product: `create` the minted card (`None` when
  the run fails before the mint); `verify` nothing (the exit code says
  passed, 0, or failed, 1); `export` the descriptors listed under
  `descriptors:` (empty when it lists none); `address` the address (`None`
  when it refuses).
- On `Err` the value is dropped: a refusal after the mint returns no card,
  as `mr` prints the refusal and exits 1.

### 3.2 `Outcome<T>`

`report: Report` (the moved `Report`) and `result: Result<(u8, T),
Failure>` (the moved `Failure`). `code()` is the exit code. `stdout()` is
every byte `mr` prints on stdout: each `Printed` line of stream `Stdout` and
a `\n`. `stderr()` is every byte `mr` prints on stderr **after** the lines
its `Io` printed at once: each `Stderr` line of `printed()` and a `\n`,
then, on `Err(f)`, `mr: {f.message}\n`. It holds the seed-print channel
(secret), so it is a `Zeroizing<String>`. For a run of `mr` with stdin `S`
and the same inputs, `mr`'s stdout is `outcome.stdout()` and its stderr is
`io.stderr()` (a `ScriptedIo` given `S`) followed by `outcome.stderr()`.

`Report::printed()` (B4, in `app/common.rs` after C1) lists, in order,
every line `Report::write` prints: the seed prints (`seed_print: true`),
the notes, the warnings (each `warning: {w}`), the stdout lines, the
trailer. It is the one place that order is written down: `mr`'s
`ReportWrite::write` (section 4.3) and `Outcome` both read it.

### 3.3 `Io`

| Method | Where the moved code calls it (base lines) | `TerminalIo` (`mr`) | `ScriptedIo` |
|---|---|---|---|
| `ask(q)` | `create/hotrun.rs` L565, L632, L908: an own-card question, the hot device's name | `common::ask(q)` | prints `q` and a space; reads one line; `None` at the end, else prints `\n` and returns the line less its `\n`/`\r` |
| `ask_until_empty(q)` | `create/rootrun.rs` L240: a root of `create --root -` | `common::ask_until_empty(q)` | prints `q` and a space; reads lines to the first blank line or the end; prints `\n`; `None` when it read no line |
| `ask_secret(q)` | `create/hotrun.rs` L479; `verify/parentage.rs` L302, L306, L319; the moved `ask_root_passphrase` (called at `create/rootrun.rs` L246) | `common::ask_secret(q)` | as `ask` (a stdin that is not a terminal: no echo change, no warning) |
| `stderr_line(l)` | `create/rootrun.rs` L253-L265 (the root fingerprint line, T24's warning); `create.rs` L2662 ("checking the slot table: …"); the moved `ask_root_passphrase` (T22) | `out::Sink::stderr().line(format_args!("{l}"))` | appends `l` and `\n` to `stderr()` |
| `stdout_is_terminal()` | `export.rs` L1827, L1844, L1929, and L3629 through a parameter (B2) | `out::stdout_is_terminal()` | the field `terminal_out` (default `false`) |
| `heir_file_check(p)` | `export.rs` L773, before anything prints | `export::heir_check(p)`, the plan kept | `Err(Failure::io(NO_HEIR_FILE))` |
| `heir_file_write(p, b)` | `export.rs` L1984-L1990 | the kept plan, `export::write_heir`, errors mapped as L1985-L1990 map them | `Err(Failure::io(NO_HEIR_FILE))` |
| `record_minted(c)` | `create.rs`, right after L3862 (`let set_id = c.set_id().to_hex();`) | default (nothing) | default; the API's capture keeps it |
| `record_descriptors(d)` | `export.rs`, right before L1947 (`list_descs(&descs, false, r);`) | default | default; kept |
| `record_address(a)` | `address.rs`, right before L323 (the `address (…): {addr}` line) | default | default; kept |

`NO_HEIR_FILE` is "`--heir-file` is not available through the library:
leave `heir_file` unset" (library only; `mr` never prints it).
`ScriptedIo`'s fields are `stdin`, `at`, `said` (what `stderr()` returns)
and the public `terminal_out`: the names `stderr` and `stdout_terminal`
would put `,stderr` and `,stdout` into `app/io.rs`, which
`m13a_fold_r5_single_writer_source_scan` refuses once P2 has it read the
`app` tree (it scans `app/io.rs` as `io.rs`).
`ScriptedIo::new(stdin)` holds `stdin` as the bytes a pipe would: each
answer a line ending `\n`. Its reads are `BufRead::read_line`'s over that
text, so a `ScriptedIo` given `S` answers exactly as `mr` does with `S`
piped in, and its `stderr()` is every byte `mr` prints at once on stderr,
in order.

### 3.4 `MintedCard` and `WatchDescriptor`

`MintedCard { strings, set_id, digest }`: `strings` the card's strings as
`mr` prints them under `card:` (`create.rs`'s `strings`), `set_id` and
`digest` 16 lower-case hex digits (`c.set_id().to_hex()`,
`c.digest().to_hex()`). `WatchDescriptor { label, descriptor, change,
discovery }`: one per `Desc` of `export.rs`'s `descs` at L1947, in order;
`label` is `Desc::label` (empty for a member's change chain: its label line
is the receive chain's, `export.rs` L3158), `descriptor` is `Desc::desc` as
printed, with its `#` checksum, `change` and `discovery` are `Desc`'s. A
watch-only wallet imports each `descriptor` with `importdescriptors`,
inactive, as `export`'s own text says; the import, its timestamps and
ranges are the GUI's.

### 3.5 Example: the restore of section 8.3

```rust
let req = ExportRequest {
    card: vec![CARD.into()],
    keys: KeyRequest { keys: vec![format!("@0={PLATE0}"), format!("@1={PLATE1}")], ..Default::default() },
    seat_checks: SeatCheckRequest {
        seat_check: vec![seatcheck::parse(SC0).unwrap(), seatcheck::parse(SC1).unwrap()],
    },
    height: Some(324_700),
    time: Some(1_790_985_704),
    ..Default::default()
};
let o = mr_codec::api::export(req, Network::Signet, &mut ScriptedIo::new(""));
assert_eq!(o.code(), 0);
let descriptors = o.result.unwrap().1; // 34 WatchDescriptor
```

### 3.6 Requests

One request per verb and per flag group, each the twin of a clap struct of
`mr-cli`, with **the same field names and types**, so the moved code reads
`a.<field>` exactly as before, except that the twins of the four read verbs
(`ExportArgs`, `AddressArgs`, `MemberArgs`, `VerifyArgs`) also hold three parsed
fields, `passphrase_stdin` and `passphrase_file` (each `Vec<String>`) and
`passphrase_exact` (`bool`, errata E196), which stay
in `mr-cli` and have no request field (spec §18 item 8):

| Request (`app/request.rs`) | Twin (stays in `mr-cli`) | Fields | Derives | `Default` | `Drop` scrubs |
|---|---|---|---|---|---|
| `CreateRequest` | `create.rs:CreateArgs` | 71 | none | by hand: `min_lead: 30`, the rest the field type's | `passphrase`, `word1`, `hot_record` |
| `VerifyRequest` | `verify.rs:VerifyArgs` | 24 | `Default` | derived | `hot_record`, `passphrase` |
| `ExportRequest` | `export.rs:ExportArgs` | 19 | `Default` | derived | (its `SeedRequest`) |
| `AddressRequest` | `address.rs:AddressArgs` | 19 | `Default` | derived | (its `SeedRequest`) |
| `KeyRequest` | `seat.rs:KeyArgs` | 2 | `Debug, Default, Clone` | derived | none |
| `SeedRequest` | `seat.rs:SeedArgs` | 3 | `Default`; `Debug` by hand (the seed count only) | derived | `seeds` |
| `SeatCheckRequest` | `seat.rs:SeatCheckArgs` | 1 | `Debug, Default, Clone` | derived | none |
| `ChainRequest` | `common.rs:ChainArgs` | 1 | `Debug, Default, Clone` | derived | none |
| `TipRequest` | `handout.rs:TipArgs` | 3 | `Debug, Default, Clone, Copy` | derived | none |
| `GuardRequest` | `handout.rs:GuardArgs` | 8 | `Debug, Clone` | by hand: `min_lead: 30` | none |

A flattened group (`#[command(flatten)] keys: KeyArgs`) is the nested
request (`keys: KeyRequest`). The `#[arg(skip)]` fields
(`shape_flag_order`, `card_order`, `key_owner`, and the read verbs'
`passphrase` and `passphrase_flag`) are plain fields that `mr`
fills from its parser. `card_order` may be empty: every `--sibling`, then
every `--bundle-card` (`create/sibling.rs` L885-L893). `key_owner` has
exactly one entry per `sibling_keys` value, `Some(i)` its card's index in
the card order (with `card_order` empty, the siblings are indices
`0..sibling.len()` and the bundle cards follow); an empty `key_owner` with
`sibling_keys` set has no defined outcome (the keys would be dropped, and a
cross-card check skipped). `shape_flag_order` matters only to a successor
(`supersedes` set): it lists, in the order a command line would give them,
the `CARRY_OVER_FLAGS` ids of every such field the request sets
(`create.rs:shape_flag_order`); a successor request that sets one of those
fields and leaves `shape_flag_order` empty has no defined outcome (it would
skip a refusal `mr` gives). `ExportRequest::child` holds the moved
`app::export::ChildArg`. `min_lead: 30` is the clap default `"30"` of both
twins (`create.rs` L169, `handout.rs` L103); no other twin field has a clap
`default_value`, so every other default is the field type's. The field
counts are the twins' (`scripts/api-items --fields`); `cli_stub.rs`'s
`take_request` patterns name every field with no `..`, so a missing or
extra field fails `scripts/api-stub-check.sh`.

**What a field holds.** A request field holds what `mr`'s parser hands the
verb, not raw text; the API does not re-run the parser. The caller passes,
for each field, a value its flag's parser accepts and returns unchanged:
`seat_check` through `mr_codec::seatcheck::parse`; `hot_parent_fp` as
`mr_codec::hotrecord::parse_parent_fp(s)?.to_string()`; `index` at most
2,147,483,647; card fields beginning `mr1`; `set_id`, `digest` and
`kits_updated` as 16 hex digits in either case (`api::verify` and
`api::address` lower-case them, section 3.1; MD-13 (a)); and only the
combinations the twin's `requires`/`conflicts_with`/`required` rules admit.
A request outside these has no defined outcome.

**Secrets are heap-held (Brian, 2026-10-18).** Every secret field in a
request is a heap-held `Zeroizing` type (`Zeroizing<String>` or
`Zeroizing<Vec<u8>>`), never an inline array or other inline secret, so
that passing a request by value moves only a pointer. The secret fields
this spec gives the requests mirror their twins' types, which the moved
code reads unchanged: `CreateRequest`'s `passphrase`, `word1` and
`hot_record` and `VerifyRequest`'s `passphrase` (`Vec<String>`),
`VerifyRequest`'s `hot_record` (`Option<String>`) and `SeedRequest`'s
`seeds` (`Vec<String>`). They hold their bytes on the heap, as the rule
requires, and the request's `Drop` scrubs them (the table above); none is
inline. A build step that would add an inline secret to a request is a
STOP (section 12). (Secret-handling defects do not gate; this rule binds
the build.)

`CreateRequest`, `VerifyRequest` and `SeedRequest` implement `Drop` (they
scrub secrets), so Rust refuses `..Default::default()` in their literals
(E0509): a test builds one with `let mut a = CreateRequest::default();` and
assigns the fields it names (`a.seeds.seeds = …` for a `SeedRequest`).

`SeedView<'a>` (`seeds`, `seed_language`, `accept_seed_language`, each a
borrowed slice) is either twin's seeds, borrowed: `seat.rs`'s seed reading
(`impl SeedArgs` at the base) becomes `impl SeedView<'_>` (B1), and both
`SeedRequest` (`view`, `read`, `read_mapped`, `read_with`) and `SeedArgs`
(section 4.1) reach it through `view()`, so no seed is copied.

### 3.7 Typed results (W-14 stage 2)

**Status.** Specified by the W-14 stage 2 spec PR (mr spec §11.2; its
TRACE sub-block *Typed results*), built by its own PR after stage 2's
mr build merges and before stage 2's GUI plan (owner 2026-10-27, RF
L229, L233 (5); the architect's answer (7), coordinator
`agent-reports/architect-2026-10-28-w14s2-md.md`; FOLLOWUPS
`w14-stage2-typed-results`). Normative text: `scripts/api-stub/lib_stub.rs`,
`api::create_typed`, `api::TypedOutcome`, `api::typed` and the four
`Io` methods `record_kits`, `record_failure`,
`record_closing_checklist` and `record_other_plate_lines` (section 3's rule: where this
section and the stub differ, the stub is the text). Stages 3 and 5 add
to these types (new `SeedForm` and `FailureKind` variants, a regrower);
none removes a field.

**Why.** The GUI reads `mr`'s results as data, not by parsing printed
lines: W-14 adds a role (`Executor`) that today's GUI parser of
the kit headers drops (memory `typed-results-after-w14`).

**The call.** `api::create_typed(req, network, io)` runs `create` as
`api::create` does and returns `TypedOutcome { outcome, kits,
failure_kind, closing_checklist, other_plate_lines }`: `outcome` is what `api::create`
returns for the same
call; `kits` the kits the run built (`Io::record_kits`, called once,
after the role checks and fallible report preparation pass, immediately before
the report's epoch-axis block; empty when the run fails before that point).
Earlier template/numbering lines can already be in the report. Complete kit-content, notes
and plate lines are prepared before this callback; the callback does not print
them or move the existing printed output. Preparing these views reuses the
existing kit/refuge facts and stdout formatting. It adds no admission check and
does not advance, defer or reorder an existing refusal, warning, secret-channel
write or printed line. A later failure does not retract a callback already made.
The other-plate-lines and closing-checklist callbacks remain at their respective
printing sites. `failure_kind` is the kind of the refusal
(`Io::record_failure`, called once just before the `Err` it names) when
the run refused with one of `FailureKind`'s kinds, `None` otherwise;
`closing_checklist` the closing checklist's item lines as printed
(`Io::record_closing_checklist`, called once when `create` prints them;
empty when it prints none); `other_plate_lines` the plate lines no kit's
`plate_lines` holds, as printed (`Io::record_other_plate_lines`, called
once when `create` prints them).
`mr` (`TerminalIo`) keeps the four methods' default (nothing), so `mr`'s
output is unchanged by them.

**Typed-results build clarification.** The callback point above resolves
FOLLOWUPS `w14-stage2-typed-results`'s Important timing question (spec review
r1 S3 M1). The two plate/checklist callbacks occur at their existing output
sites, once each when that part of the report prints. `KitView::lines`,
`KitView::notes`, `KitView::plate_lines`, `closing_checklist` and
`other_plate_lines` preserve the corresponding stdout lines' leading spaces,
including the checklist's `  - ` prefix. The notes field excludes the
`  notes:` heading. A note redirected to the secret channel contributes the
same stdout placeholder to `notes`; it does not copy that secret-channel line
into this field. Root/child secret plate strings on stderr are not stdout plate
lines. Empty result collections do not imply that the whole run succeeded:
the caller always checks `outcome.result`.

`KitView::lines`, `notes`, `plate_lines`, `TypedOutcome::closing_checklist`
and `other_plate_lines` preserve the corresponding stdout line text and
order, without the stream's terminating newline or whitespace trimming.
Apply exactly the numbering substitutions used by that line's existing
printer, including `(typed @j)` where printed. In `notes`, a hidden note is
`    (a letter line naming a seed's word 1: printed on stderr)`.

Failure metadata is recorded where the existing refusal is chosen, before its
error propagates; it is never inferred from the refusal's printed message.
`ShapesLine` covers invalid or duplicate `name` entries, with the actual
file line and block, not other shape-file errors. The two existing late-unlock
refusals have distinct kinds: `LateUnlock { shape }` for the refusal that
`--accept-late-unlock` can override, and `Past2140 { shape }` for the hard
refusal. `shape` is the zero-based failing shape, including 0 on a one-shape
card. Their existing ordering and exit code 1 are unchanged; an earlier
unrelated refusal has no late-unlock kind, and an accepted run has no failure
kind. These additions implement the late-unlock API follow-up from the stage 2
build ruling, without adding a new admission rule.
Shape traversal and guard order are unchanged: the first refusal actually
selected determines the kind. Record `Past2140` only at the hard-refusal
branch, and `LateUnlock` only when the final late-unlock verdict refuses.
Failure while obtaining that verdict is not itself a late-unlock refusal.
Record the kind once before the selected error propagates; retain subsequent
message/numbering mapping unchanged. The flag suppresses only `LateUnlock`.

**The types, mapped to the printed lines** (mr spec §5c *Kits by role*,
*The refuges in the kit notes*, *A refuge the creator holds no seat of*):

| Type | Field | The printed datum |
|---|---|---|
| `KitView` | `name`, `role` | the kit header "kit <name> (<role>)" (`RoleKind`; `Executor { letters }`) |
| | `ms1_plates` | the engraved letters in the kit's stdout ms1 plate-label instructions, ascending, one per held plate, retaining repeats; a hot child's own engraved letter, not its parent's |
| | `mk1_plates`, `root_plates` | card seats; root numbers, ascending |
| | `card_mode` | the heir kit's card mode (`CardModeView`) |
| | `lines` | the kit block's lines between its header and "  notes:" (the plates lines, a later card's new-kit lines, the md1 line, the bag lines, "  card: none (…)"), as printed |
| | `plate_lines` | the plate lines (the stdout lines after the last kit's notes, through "if this set replaces another, keep the old set's extra plates …") that name this kit: each that begins "kit <name>, ", "kit <name>: " or "for <name>'s kit: ", or names it in "(kit <name>)" or "(kits <names>: one plate each)", <name> as the plate lines write it, as printed |
| | `notes` | every kit-notes line, as printed |
| | `refuges` | the refuges block, one `RefugeView` per shape |
| `TypedOutcome` | `closing_checklist` | the closing checklist's item lines, as printed |
| | `other_plate_lines` | the plate lines no kit's `plate_lines` holds, as printed |
| `RefugeView` | `shape`, `display_id`, `name` | "refuge <k><q> (shape <k>, id <display id>)" |
| | `epoch` | E, the tables' "(epoch <E>)" |
| | `paths` | the "spending path <j>: <who>, <when>" lines (`PathView`: `seats` with their holders, `quorum` m, `who` its <who> form (`Who::Alone`, `Together`, `AnyOf`, `RequiredWith { required, of }`, `AtLeast`), `opens` the <when> parts as `Opens::Band`, `TimeLock`, `AfterEachDeposit` (its text, for a block `older()`, `hot::blocks_wait_text`'s "<N> blocks (<A> to <B> <unit>)", errata E88, mr spec §17), empty for "any time") |
| | `seats` | the @i table's rows (`SeatView`: `seat`, `holder` (name, role) or `None` for "(no role lists it)", `seed` (`SeedForm::Own`, `Root { index }`, `Root { index: None }` for "on an earlier card", `Hot`), `seed_fingerprint`, `paths`). `seed` and `seed_fingerprint` together retain the @i table's seed column. For `Own` and `Root`, the letter is qualified by `#fingerprint` exactly when `KitCard::seat_seed` supplies that qualifier. `Hot` keeps its existing parent/length/index form and has no qualifier. Populate these values from the existing seat facts, without parsing a printed line. |
| | `alone` | the alone-spend table's rows (`AloneRow`: `cells` `Alone`, `With(names)`, `Never`; empty `cells` for "signs nothing") |
| | `needs` | the "needs <m> keys, yet <name> alone can spend it" lines (`NeedsLine`: `held`, `from_roots`) |
| | `creator` | `CreatorVerdict::Holds` (neither text), `Regrow { path, letters_per_root }` (W-REGROW's <j> and one `--letters` per root), `Never` (W-LOUD: the creator can never spend it; the run warns; mr spec §5c, errata E69); the same in every kit's `RefugeView` (the texts print on stderr and in the creator's kit only) |
| `FailureKind` | `ShapesLine { line, block }` | a `--shapes` `name` refusal |
| | `LateUnlock { shape }` | the 2046-or-later refusal that `--accept-late-unlock` can override |
| | `Past2140 { shape }` | the post-2140 refusal with no override |
| | (all variants) | `FailureKind` is `#[non_exhaustive]` (W-14 stage 3): a caller matches it with a wildcard arm; the empty-mask refusal of `mr root` (T4m) and its error variant are gone |

**Coverage of stage 2's GUI screens** (design note §7.2 rows 1, 2, 4, 5,
7, 8 and §5.6's Refugium page):

This table maps GUI data to fields produced by a fully supplied create run
that reaches `Io::record_kits`; it is not a pre-sitting or template-only
evaluation contract. A request that fails for missing keys returns its
existing outcome, empty typed collections and no typed failure kind. It
does not provide the refuge tables or creator verdicts needed before the
sitting. How screens 2, 4 and 5 obtain their pre-sitting facts is an open
input to the stage 2 GUI specification and must be resolved before that
specification or plan claims those screens are covered. This limitation
does not change the agreed callback boundary or authorize a new analysis
route.

| Screen | Datum | Field |
|---|---|---|
| 1 People | each person's roles, one kit per (person, role) | `KitView::name`, `KitView::role` |
| 2 Refuges | "Refuge <name>: one wallet, <n> spending paths"; the running line's refuge, path, seed and people counts | `RefugeView::name`, `RefugeView::paths.len()`; `kits[0].refuges.len()`, the sum of `paths.len()`; count distinct `(letter, seed_fingerprint)` seed references from the seat rows; `Own` and `Root` supply their letter and qualifier, while `Hot` supplies its parent's letter with no qualifier, as `KitCard::seat_seed` does. The hot child is not counted as a separate seed. This count describes the reported seed references, not independent proof of distinct secret material. People: the distinct `KitView::name` (the card count is the GUI's own). |
| 4 Dates and waits | each path's band; the Δ line's band | `PathView::opens` (`Opens::Band`); any other height's band by `mr_codec::tip::height_band`; Δ's band by `mr_codec::guard::delta_duration` |
| 5 Who can spend | the @i table, the alone-spend table, the needs lines; W-REGROW's line, W-LOUD's line | `RefugeView::seats`, `alone`, `needs`; `RefugeView::creator` (`Regrow`, `Never`) |
| 7 Check and mint | the card; a refusal's kind | `TypedOutcome::outcome` (`MintedCard`); `TypedOutcome::failure_kind` |
| 8 Kits and the Refugium page | each kit's contents, notes and plate lines; the handover checklist; the page's people, seeds, refuges and alone-spend union | `KitView` (plates, `card_mode`, `lines`, `plate_lines`, `notes`, `refuges`); `TypedOutcome::closing_checklist`, `TypedOutcome::other_plate_lines` |

**Request.** `CreateRequest` (§3.6) gains the field `accept_late_unlock: bool` (the twin of `--accept-late-unlock`, mr spec §6 *Late unlocks are refused*, errata E62 item 12) and the field `accept_kept_seed: Vec<String>` (the twin of `--accept-kept-seed`, mr spec §5d *A replaced seed at another seat*, errata E163), and the `--shapes` file's
`name` line reaches the run through its `shapes` path as
today's keys do (the `accept_creator_cannot_spend` field and the `fixed`
line are removed, mr spec §15, errata E67); §3.6's field count is a record of PR 104's build and is
not edited.

### 3.8 Public-plan analysis (W-14 stage 2 prerequisite)

The distinct `api::analyze_create_plan` and `api::plan` contract is specified in
[SPEC_w14_stage2_plan_analysis.md](SPEC_w14_stage2_plan_analysis.md), including
its explicit current acceptance status. The complete signature types live in
`scripts/api-stub/plan.rs`, included by the main stub; the signature check
compiles them but does not implement or prove their algorithms.

This call analyzes a declared prospective first-card plan before keys exist.
It returns conditional public facts and normalized numbering/timing/identity
associations, with incomplete, invalid and unavailable facts distinct from
known results. It admits/mints nothing and has no Io, secrets or external effects.
Actual create/create_typed is still required with real inputs; section 3.7's
refusal/callback contract and MD-5's supplied-request behavior are unchanged.
Planned phrase-group counts include roots and hot children once per declared
stable group ID; section 3.7's admitted seed-reference count has a different
meaning. The GUI cannot equate those two counts or infer verified independence.

The API prerequisite must pass its own specification, plan, implementation and
independent whole-diff gates before the later GUI spec uses its merged revision.
The GUI owns consent/generations, binding snapshots and the final-success gate.

### 3.9 The epoch-move boundary in `current::Answer` (W-14 stage 2 S2)

**Status.** Specified by mr spec §16 item 4 (the W-14 stage 2 S2 spec PR,
branch `spec/w14s2-s2`), from the architect's ruling S6
(`design/agent-reports/architect-w14s2-s2-stops.md@79ff961b`); the owner's
W103 (fold 4) dropped the `Query::heir_seats` field that S17 had ruled in
here, so this section adds to `Answer` only. Built with §16 (FOLLOWUPS
`w14s2-s2-build-impact` item (7)). `mr_codec::current` stays outside `api`
(section 1.1); this section adds to its typed result only.

**The field.** `mr_codec::current::Answer` (`crates/mr-codec/src/current.rs@afac5572:L150-158`,
fields `epoch`, `lines`, `warnings`) gains a fourth public field,
`boundary: Option<Boundary>`, and `mr_codec::current` gains the public
type `Boundary` with three public fields: `height: i64` (the boundary
B_s(e), a block height, the unit of `Tip::height`), `path_i: usize` and
`path_j: usize` (the pair that gives it, numbered from 1 as the kit
notes and §16's texts number spending paths). `Boundary` derives what
`Answer` derives (`Debug`, `Clone`, `PartialEq`, `Eq`) and also `Copy`.

**Its value.** For an `Outcome::Answer`, `boundary` is the boundary of
the answered member (slot s at `Answer::epoch`), as mr spec §16 item 4
defines it for `current`, with j any path of the member that has a height
`after()` (`current` is given no heir seats), and `None` when that member
has none (also on a set with no epoch axis). It is set whenever the member
has a boundary, whether or not the tip has reached it, so a typed caller
sees it early; `current`'s answer never moves for it (§16 item 5). On mr spec §16's card
CARD_V, slot 0, `--lead 30d`: at heights 371,179 and 371,180 alike,
`epoch` 0 and `Some(Boundary { height: 371180, path_i: 3, path_j: 4 })`;
at 371,180 `warnings` also holds §16 item 5's warning (row
`w14s2s2_current_answer_boundary`). On a tie between pairs `Boundary`
names the smallest `path_j`, then the smallest `path_i` (§16 item 4, S12).

**What does not change.** `Outcome`'s variants, `Answer`'s other three
fields, `Query` (it gains no field) and `mr current`'s printed output
apart from §16 item 5 (its warning): `mr` prints `boundary` nowhere.

### 3.10 The first receivable epoch (`api::first_receivable_epoch`)

**Status.** Ruled: the architect settled this draft's three open points on
2026-11-11 (coordinator repository,
`agent-reports/architect-api-first-epoch-stops.md`), and review r1's
points on 2026-11-11 (`agent-reports/architect-api-first-epoch-r1.md`:
the value on an anchor-only kind, card N). Ruled by Brian on
2026-11-11 (the wallet's Receive and Send's change use the earliest epoch
`mr` will still hand out, per refuge); the call is the architect's ruling
Q2 item 1 (coordinator repository,
`agent-reports/architect-receive-refuges-epochs.md`). Base `origin/master`
at **`fe4e09b8`**: every path, line number and text in this section is at
that commit. Built by one build PR (FOLLOWUPS `rw-receive-first-epoch`).
Checked by `scripts/api-first-epoch-spec-gate.sh` (below). Amended by
errata E89 (2026-11-19; mr spec §17 Build impact (8), FOLLOWUPS
`mr-wait-range-bi-7`): no receivable epoch is an answer, `Ok(None)` with
code 0, not a refusal (the screens-plan ruling I-1).

**Why.** The wallet needs, per refuge, the earliest epoch `mr` still hands
out: spec §5's first receivable epoch, at slot 0. The codec holds that number as
`Evaluator::try_first_receivable_epoch` (`crates/mr-codec/src/eval.rs:968`),
which `create` prints as "earliest epoch the tool will hand out (≥ 30
days)" (`crates/mr-codec/src/app/create/policy.rs:244`), but no `api` call
returns it, and `Outcome` carries a code and text, not a refusal kind
(`crates/mr-codec/src/api.rs:39-44`), so a caller would have to probe
`address` epoch by epoch and match English text.

**The call** (in `crates/mr-codec/src/api.rs`, after `address`):

```rust
pub fn first_receivable_epoch(
    req: FirstReceivableEpochRequest,
    network: Network,
    io: &mut dyn Io,
) -> Outcome<Option<u64>>;
```

Its doc comment: "The card's first receivable epoch on the shape at the
tip, at slot 0 (`Evaluator::try_first_receivable_epoch` at `min_lead`,
spec §5), the epoch `mr create` prints as the earliest it will hand out;
where the shape's deadlines are its `after()` locks, the earliest epoch
`mr address` hands out at slot 0 without `--accept-deadline`. `None`,
code 0, when no epoch is receivable (errata E89), and `None` when it
refused; it refuses as `mr address` does on the card, the chain, the
shape and the tip. It takes no
`--kits-updated`: `mr address` refuses a retired or later card at the
hand-out." The request is taken by value
(MD-13 (a)), the network is required (section 3.1), and it runs on a
caller thread of at least `par::STACK_BYTES` (section 2.5). `io` is taken
for the calling convention: none of the steps below calls an `Io` method,
so `io` receives nothing (the wrapper names it once, `let _ = io;`, below).

**The request** (in `crates/mr-codec/src/app/request.rs`, after
`TipRequest`; re-exported by `api`'s `pub use crate::app::request::{…}`
list, `crates/mr-codec/src/api.rs:29-32`; named for its function, as
`create`'s, `verify`'s, `export`'s and `address`'s requests are:
`CreateRequest`, `VerifyRequest`, `ExportRequest`, `AddressRequest`):

```rust
#[derive(Debug, Clone)]
pub struct FirstReceivableEpochRequest {
    pub card: Vec<String>,
    pub chain: ChainRequest,
    pub shape: Option<usize>,
    pub tip: TipRequest,
    pub min_lead: u32,
}
```

| Field | Type | Default | Holds (as `AddressRequest`'s field of that name, `crates/mr-codec/src/app/request.rs:430-470`) |
|---|---|---|---|
| `card` | `Vec<String>` | empty | the card's strings (one, or each chunk of a chunked card) |
| `chain` | `ChainRequest` | `ChainRequest::default()` | the other cards of the chain (`--card`) |
| `shape` | `Option<usize>` | `None` | the shape k (`None` reads as 0, as `address`'s `--shape`) |
| `tip` | `TipRequest` | `TipRequest::default()` | the tip (`height`, `time`, `accept_tip`) |
| `min_lead` | `u32` | `30` | the minimum lead in days: `GuardRequest::min_lead`'s default and meaning |

`Default` is by hand (`min_lead: 30`, every other field its type's
default), as `GuardRequest`'s is. No field is secret, so there is no
`Drop` and a literal may use `..Default::default()`. Section 3.6's rule
*What a field holds* applies to every field. Field doc comments: those of
`AddressRequest`'s `card`, `chain`, `shape` and `tip`, and for `min_lead`
`GuardRequest::min_lead`'s, "The minimum lead, in days (default 30)."

**What it runs.** The body is a new `pub fn first_receivable_epoch(a:
&FirstReceivableEpochRequest, network: Network, r: &mut Report) ->
Result<Option<u64>, Failure>` in `crates/mr-codec/src/app/address.rs`,
after `run`. It runs, in this order, `address`'s own steps
(`crates/mr-codec/src/app/address.rs`, lines cited), each with its `?`, so
each refuses with `address`'s code and text (step 3 cannot refuse; step 8
answers no epoch with `None` and refuses on no request, errata E89):

1. `let cards = crate::app::common::read_chain_cards(&a.card,
   &a.chain.card, network)?;` (`address.rs:18`).
2. `let ch = crate::app::common::chain_checks(&cards,
   crate::app::common::ChainUse::Refuse, r)?;` (`address.rs:20`).
3. `crate::app::common::chain_handout_steps(&ch, &cards, None, false,
   r)?;`: `address.rs:21` with `handout` false, so it writes the AT1/AT2
   note only and returns `Ok` (`crates/mr-codec/src/app/common.rs:507-512`).
4. `for w in &cards[0].warnings { r.warn(w.to_string()); }`
   (`address.rs:38-40`).
5. `let shape = crate::app::common::card_shape(&cards[0], a.shape)?;`
   (`address.rs:42`).
6. `let mut info = Vec::new(); let tip = a.tip.check(network, true, &mut
   info, r)?; r.lines(info);` (`address.rs:45-47`).
7. `let ev = mr_codec::chain::set_evaluator(&cards, 0, shape.index())?;`
   (`address.rs:49`).
8. `Ok(ev.try_first_receivable_epoch(tip,
   mr_codec::eval::Lead::from_days(a.min_lead))?)`: the lead `address`
   uses (`GuardRequest::lead`, `crates/mr-codec/src/app/handout.rs:62-63`;
   `Lead::from_days`, `crates/mr-codec/src/guard.rs:104`: days × 86,400
   seconds, blocks that divided by 600 and rounded up), and `None`
   returned as the answer (errata E89), not refused as the codec's other
   callers of the function refuse it (`crates/mr-codec/src/guard.rs:660`).

It does not run `address`'s keys check (`address.rs:24`), its `--network`
hand-out checks (`address.rs:27`, `:37`), its AT6 and AT3 (`address.rs:21`
in its hand-out form: a retired card, or a later card whose digest is not
`kits_updated`, `crates/mr-codec/src/app/common.rs:514-523`), the member,
the `--compromised` rows or any guardrail: the call reads no key and hands
out nothing, and `address` at the value refuses on those as at any epoch
(row `api_first_epoch_chain_cards`). `api::first_receivable_epoch` is
`address`'s wrapper without the capture
(`crates/mr-codec/src/api.rs:279-290`): `let _ = io;` (the calling
convention's parameter, which no step uses: without it `unused_variables`
fails clippy `-D warnings`), `let mut report = Report::default();`, then
the body, then on `Ok(e)` `finish(report,
Ok(0), e)` and on `Err(f)` `finish(report, Err(f), None)`
(`finish`, `crates/mr-codec/src/api.rs:218`, so a usage failure drops the
report's usage-quiet trailer lines as every call does). The value is
`None` on a refusal, as `address`'s is, and, code 0, when no epoch is
receivable (errata E89): `outcome.result` tells them apart, `Ok((0,
None))` against `Err(_)`.

**Its value.** `Some(e)`: e is the smallest epoch whose deadlines `D_k(e)`
are all at least `min_lead` after the tip and not past, a height deadline above the tip (spec §5, E90: for each kind the
header carries, the template's smallest `after()` of that kind, or the
header's anchor where the template has none, plus e·Δ), for this shape
over the set (with its addenda, `set_evaluator`), the epoch `create`
prints as "earliest epoch the tool will hand out". It is slot 0's: slot
0 is the template (spec §5a), the call takes no slot, and Receive and
the change step hand out at slot 0; a row's shift, to-deadline or
add-deadline can move another slot's locks. Where every deadline is a
template `after()` (cards A, B, C and T below), at every tip of the rows
below `mr address` at slot 0 and epoch e is not refused on the deadline
guardrail and at e − 1 it is ("mr: deadline: …"). On an anchor-only kind
(`mr create --epochs`: a delta and an anchor, no `after()` of that kind
in the template; card N below) the deadline is the anchor's, which no
lock carries and the deadline guardrail does not check (spec §6 checks a
member's absolute locks): `address` also hands out below the value (N's
rows), and the value is still the call's, the epoch `create` prints
there; a deposit below it sits at a valid member that the heir's default
scan covers. The value promises the deadline
guardrail only: `address` at e may still refuse on another guardrail
(beyond the heir's default scan, an open or lock-up slot, …), as it does
at any epoch. A card with no epoch axis gives `Some(0)` at every tip.
`Error::TipLeadOverflow` (`crates/mr-codec/src/error.rs:4408`) cannot
arise from any request: the tip check refuses a height from 500,000,000
on, and a `u32` time plus 4,294,967,295 days in seconds fits an `i64`
(row `api_first_epoch_none` runs that largest lead); it would refuse
through `?`, code 2, as any `Error`.

**`None`: no receivable epoch left** (every existing epoch's deadline is
closer than `min_lead` or past; where the deadlines are locks, `address`
refuses every epoch, the last on its deadline and the next as "does not
exist"; on an anchor-only kind `address` still hands out there, and only
a tip near height 500,000,000 reaches it). The call answers it,
`Ok((0, None))`, code 0, with the report of steps 1 to 6 and no `mr:`
line (errata E89); `mr create` on the same card and tip refuses it,
code 8, with `Error::NoReceivableEpoch`'s text
(`crates/mr-codec/src/error.rs:4335`; rows `api_first_epoch_none`, `mr
create`): "no epoch of this set is receivable at this tip: every
deadline is past or within --min-lead". The call adds no text. Before
E89 step 8 refused with that text, code 1, and a caller told it from a
refusal only by the text.

**The outcome.** On `Ok`: `code()` 0, the value, and the report holds
exactly what steps 1 to 6 write, nothing else: the chain's AT1/AT2 line
first among the stderr notes (`crates/mr-codec/src/app/common.rs:507-509`;
on cards A, B, C, N and T below "this set may have addenda: 16 slots of room are
free; an addendum card, if one exists, names set <set id>; keep every card
of this set together in every kit and give each to `mr` with `--card`"),
the card's warnings and the tip check's warnings (each `warning: …`), and
on stdout the tip line (`mr_codec::tip::tip_line`, "tip = <height>, ≈
<date>; this must be the current tip"), never prefixed "shape k: " (as on
`address`'s refusals: `address` prefixes only after it prints an address,
`address.rs:282-284`). On `Err`: at steps 1, 2 and 5 to 7, the code and
text `address` gives for the same card, chain, shape and tip where
`address`'s checks at `address.rs:24-37` pass, and the same
report up to that step; at step 8 (only an `Error` of
`try_first_receivable_epoch`, which no request reaches: no epoch left is
`Ok`, errata E89), the report of steps 1 to 6 and its `mr:` line.

**Refusals** (each `outcome.stderr()` ends `mr: <text>\n`):

| Step | Code | Text | Source |
|---|---|---|---|
| 1, a card string that does not decode | 2 | `read_card`'s text, e.g. "the mr1 checksum does not verify (mr repair corrects up to 4 substituted characters); the string has 76 characters, `mr1` included: a character left out or added fails the checksum and `mr repair` cannot correct it, so count the engraved characters and compare them with 76, and with the card length on your kit notes' digest line, where it has one (the `card length` line `mr create` or `mr upgrade` printed)" | `crates/mr-codec/src/error.rs:3061`, `crates/mr-codec/src/app/common.rs:357` |
| 2, the chain does not read, or its first warning | the error's class (2 for two successors) | `Chain::read`'s error, or the first of `Chain::warnings()` | `crates/mr-codec/src/app/common.rs:549-554` |
| 5, a shape past the last (T14) | 2 | "this card has <K> shapes: give `--shape` 0 … <K−1>", then one line per shape, "<label>: seats @i, …" | `crates/mr-codec/src/error.rs:4607`, `crates/mr-codec/src/app/common.rs:1581-1596` |
| 6, a height from 500,000,000 on | 2 | "tip height <h> is not a block height: a block height is below 500,000,000, and a value from 500,000,000 on is a unix time; did you swap `--height` and `--time`? give the tip's block height as `--height` and its median time past as `--time`" | `crates/mr-codec/src/error.rs:4364` |
| 6, a time before the network's genesis | 2 | "tip time <t> (<date>) is before this network's genesis block (<date>, time <g>): did you swap `--height` and `--time`? give the tip's median time past, unix seconds, as `--time`" | `crates/mr-codec/src/error.rs:4377` |
| 6, on mainnet only: a tip below this release's anchor, or off it by more than 180 days without `accept_tip` | 2 (below the anchor), 8 (off it) | the tip check's text (`Error::TipBelowAnchor`, or the tip guardrail's refusal) | `crates/mr-codec/src/app/handout.rs:34-35`, `crates/mr-codec/src/tip.rs:207-232` |

**What does not change.** No `mr` verb, flag or printed line: `mr` does
not call `first_receivable_epoch`, so there is no toolkit manual change
and no `ci/toolkit-manual.rev` bump. The other calls, `Outcome`, `Io` and
the existing requests are unchanged. The signature stub
(`scripts/api-stub/lib_stub.rs`) holds the request and its `Default` (at
the end of its `app::request`), the name in its `api` re-export list, a
`todo!("section 3.10's steps")` stand-in for the body in its `app::address`, and
the call (after its `api::address`), added with this section and
checked by `bash scripts/api-stub-check.sh`; the build copies them in
the same commit as `api.rs` (section 3's rule: where this section and the
stub differ, the stub is the text).

**Fixtures.** Seven signet cards made from the test seeds bacon, zebra,
flag and gas (24 words each) at tip (330,000, 1,794,268,800): A, the
preset `owner-heir`/`classic` (one refuge, epoch-0 deadline 1,260,000);
B, two refuges, "Everyday" `wsh(pk(@0))` (no epoch axis) and "Vault"
`wsh(or_i(multi(2,@1,@2),and_v(v:pkh(@3),after(435120))))`, delta 52,560;
C, refuge 0 "Middle" `wsh(and_v(v:pkh(@0),after(330001)))`, delta 52,560,
whose epoch 0 is already within 30 days at Mint, and refuge 1 "Middle 2"
`wsh(multi(2,@0,@1))` (no epoch axis); D, an addendum of A, one refuge
"Joint" `wsh(multi(2,@0,@1))` (no epoch axis; digest f17e7fb74e4b5deb);
S, A's successor, seat @1 replaced by flag at round 1 (digest
338381cf18602798), which retires A; N, anchor-only epochs (`mr create
--epochs`: `wsh(multi(2,@0,@1))`, delta 52,560 blocks, anchor height
340,000, no `after()`, so its epoch-0 deadline 340,000 is no lock); T, a
time-lock epoch axis (`wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000))))`,
delta 31,536,000 seconds). A row's tip time is 1,794,268,800
+ 600 × (height − 330,000) unless it says otherwise. The gate expands
each `fixture-words` name into its words and each `fixture-arg` name into
one argument, and writes each `file` block to a file whose path replaces
its name.

```text
fixture-words: A_CARD = mr1ppgpq30yd2rzsggl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkg9yptw4vm6mac
fixture-words: B_CARD = mr1phnlnsgqy9pzyyzq8kuter2scsqyzyxx9t074anyqyqpqqxpzstgy6dgjsn7uxlzjwche7x mr1phnlnsgxqqsgyqqcyerqs3fnfwdsqp4rkq97vgcl39qpqkrtrn5hfcsdmqy7pm5pacfhwn9
fixture-words: C_CARD = mr1pcz88sgqy9pzx9u34gvyq3rggyqpqpprl6hkvsqyqpqqxpye5kmqq0lppxpyn7yl0x mr1pcz88sgypgfzy95zdx5fvqpqggqpsgvzzshsjdx5fvq46wyrwcqpxlclentfpqdv
fixture-stdin: A_SEEDS = bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon|zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra|
fixture-stdin: B_SEEDS = bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon|flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag|gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas gas|zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra|
fixture-stdin: C_SEEDS = bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon|zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra|
fixture-words: A_SC = --seat-check eacef72a84913ab7:@0=sc:46f3-3e69-f0e6-098d-fb2b-0d32-6683-d4a5 --seat-check eacef72a84913ab7:@1=sc:01ed-9fb1-c905-eada-ea53-0d3e-4620-a428
fixture-words: B_SC = --seat-check 9ebd5d9f7ed60b59:@0=sc:29ad-6d53-f227-01bc-927d-f4f4-be3a-ae6e --seat-check 9ebd5d9f7ed60b59:@1=sc:44de-f963-2c5a-88ec-3881-46a1-aacf-8b79 --seat-check 9ebd5d9f7ed60b59:@2=sc:c70b-fefc-8b07-96c3-9107-15d0-f650-09b6 --seat-check 9ebd5d9f7ed60b59:@3=sc:0309-6c8c-c4d3-e5cc-a6eb-8779-d643-4452
fixture-words: C_SC = --seat-check e901e3d640e53189:@0=sc:b459-0873-2b13-987a-c930-639e-6ed1-14dc --seat-check e901e3d640e53189:@1=sc:7de9-9bfc-b1eb-0445-f4c6-c406-b51d-50a9
fixture-words: A_KEYS = --keys @0=[9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ @1=[5d388376/270028'/1'/1']tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn
fixture-words: B_KEYS = --keys @0=[9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ @1=[8c7e2500/270028'/1'/1']tpubDCMDpeEUw9snFSDK38jXSCy1sqs3vLfmdZ8tmz2wybJUJcvftcyMohzYZtCRbZma3PefyvS6hc5nqVg9G3sBH6QvEBEN3Q5hCMDa1B14y8D @2=[0586b1ce/270028'/1'/2']tpubDDQahmSW66Kts9yGPWvbmKx4KtV8ADBaCesf2JPDgDbhYDbtFaqW3iSDJL1JjdhzRYDBXiFCRGe6w9MrBhrHLZNqLXjmJB5yy3qdg78YksW @3=[5d388376/270028'/1'/3']tpubDCNt3mHoq5qgbtSseWrgu9NZQugzxD6ptgjnvxQBhuMuE9RwxYurwnNPVeSKgR7ua28eH1cm2XmcmFff9QCtsKKHwBGJBdzk5zenfY52vaK
fixture-words: C_KEYS = --keys @0=[9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ @1=[5d388376/270028'/1'/1']tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn
fixture-words: D_CARD = mr1prf6kw7u4gfyf6kugsqgqgyqpqpprl6hkvspqggqpsgvzzshsjdx5fvq46wyrwchytumlzqlq9dy
fixture-words: S_CARD = mr1pu5frqgqy4jklq23v8g9mg9w4nhh92zfzw4hqsghjx4p3gyy2l27cehw8vp5dc0r9y mr1pu5frqgyeqqzxzqssqrqnq5fnfwmqqfnncqtcfxn2ykqvv0cjsq57ngwqxsrtzrd
fixture-arg: S_CARD_ARG = mr1pu5frqgqy4jklq23v8g9mg9w4nhh92zfzw4hqsghjx4p3gyy2l27cehw8vp5dc0r9y mr1pu5frqgyeqqzxzqssqrqnq5fnfwmqqfnncqtcfxn2ykqvv0cjsq57ngwqxsrtzrd
fixture-stdin: S_SEEDS = bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon|flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag flag|
fixture-words: D_SC = --seat-check c652bf2f42c56497:@0=sc:4261-1bb3-cdc1-1dd1-078b-deab-496c-c3c5 --seat-check c652bf2f42c56497:@1=sc:9096-a545-746d-59e9-7fd0-bdf9-7ac5-285e
fixture-words: S_SC = --seat-check 93555976a70c30e4:@0=sc:dc60-cabf-ce99-c7e0-a699-243a-abea-bc54 --seat-check 93555976a70c30e4:@1=sc:8e57-e4d4-3ef6-f051-bcfd-5e5f-92b8-9810
fixture-words: S_KEYS = --keys @0=[9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ @1=[8c7e2500/270028'/1'/33']tpubDCMDpeEUw9soep6dAneeyipdnczPfjTkiPxRWKSNY3i6rBummcgjLVJnZZ4wpJPJQuRJwhjPGxUw5SEjc2spuJpdoufN4w17jJSbizdBTCF
fixture-words: N_CARD = mr1ppgqs40yd2r7hqg9qgqz8l40veqpqggqpsgvzzshsjdx5fvq46wyrwc809en3c4njpee
fixture-stdin: N_SEEDS = bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon|zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra|
fixture-words: N_SC = --seat-check 33acc959c90c0af1:@0=sc:8d39-15b3-6c15-4763-96c0-9429-96ce-1682 --seat-check 33acc959c90c0af1:@1=sc:1db3-c6a4-1e6c-49f5-dd85-7d2e-e733-184d
fixture-words: T_CARD = mr1ppgqsfqrcfnsqgqprl6hkvspqggqpsfs2ye5hdkkjwjqq9uynf4ztq9wn3qmkl630h9nmtxmp2
fixture-stdin: T_SEEDS = bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon|zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra|
fixture-words: T_SC = --seat-check eb6924e94b3e6c01:@0=sc:c05b-eb62-e8b3-e087-09d6-ee16-f980-d94b --seat-check eb6924e94b3e6c01:@1=sc:43c8-db03-5950-6179-5346-5db9-9eab-1631
file: B_SHAPES
template wsh(pk(@0))
slots none
name Everyday

template wsh(or_i(multi(2,@1,@2),and_v(v:pkh(@3),after(435120))))
slots none
delta-blocks 52560
name Vault
end-file
file: C_SHAPES
template wsh(and_v(v:pkh(@0),after(330001)))
slots none
delta-blocks 52560
name Middle

template wsh(multi(2,@0,@1))
slots none
name Middle 2
end-file
file: D_SHAPES
template wsh(multi(2,@0,@1))
slots none
name Joint
end-file
```

The cards are remade by these runs (the gate runs them; `mr create` is
deterministic):

```text
row: make_A
cmd: mr create --network signet --template-preset owner-heir --delta-blocks 52560 --preset classic --role alice=creator:B --role bob=heir:P --seat-map B,P --height 330000 --time 1794268800 --no-other-cards-on-these-paths A_KEYS --seeds -
stdin: A_SEEDS
exit: 0
stdout-has: set id: eacef72a84913ab7
stdout-words: A_CARD

row: make_B
cmd: mr create --network signet --shapes B_SHAPES --role alice=creator:B --role carol=cosigner:F --role dan=cosigner:G --role bob=heir:P --seat-map B,F,G,P --height 330000 --time 1794268800 --no-other-cards-on-these-paths B_KEYS --seeds -
stdin: B_SEEDS
exit: 0
stdout-has: set id: 9ebd5d9f7ed60b59
stdout-words: B_CARD

row: make_C
cmd: mr create --network signet --shapes C_SHAPES --role alice=creator:B --role bob=cosigner:P --seat-map B,P --height 330000 --time 1794268800 --no-other-cards-on-these-paths C_KEYS --seeds -
stdin: C_SEEDS
exit: 0
stdout-has: set id: e901e3d640e53189
stdout-words: C_CARD
stdout-has: earliest epoch the tool will hand out (≥ 30 days): 1

row: make_D
cmd: mr create --network signet --addendum-to A_CARD --no-other-addenda --no-other-cards-on-these-paths --shapes D_SHAPES --role alice=creator:B --role bob=heir:P --height 330000 --time 1794268800 --hot-cold-seed A_KEYS --seeds -
stdin: A_SEEDS
exit: 0
stdout-has: set id: c652bf2f42c56497
stdout-has: card digest: f17e7fb74e4b5deb
stdout-words: D_CARD

row: make_S
cmd: mr create --network signet --supersedes A_CARD --no-other-addenda --replace @1 --word1 @1=flag --role alice=creator:B --role bob=heir:F --height 330000 --time 1794268800 --no-other-cards-on-these-paths S_KEYS --seeds -
stdin: S_SEEDS
exit: 0
stdout-has: set id: 93555976a70c30e4
stdout-has: card digest: 338381cf18602798
stdout-words: S_CARD
stdout-has: earliest epoch the tool will hand out (≥ 30 days): 0

row: make_N
cmd: mr create --network signet wsh(multi(2,@0,@1)) --preset none --delta-blocks 52560 --anchor-height 340000 --epochs --role alice=creator:B --role bob=cosigner:P --seat-map B,P --height 330000 --time 1794268800 --no-other-cards-on-these-paths C_KEYS --seeds -
stdin: C_SEEDS
exit: 0
stdout-has: set id: 33acc959c90c0af1
stdout-words: N_CARD
stdout-has: earliest epoch the tool will hand out (≥ 30 days): 0

row: make_N (at 335,681: create's number is 1)
cmd: mr create --network signet wsh(multi(2,@0,@1)) --preset none --delta-blocks 52560 --anchor-height 340000 --epochs --role alice=creator:B --role bob=cosigner:P --seat-map B,P --height 335681 --time 1797677400 --no-other-cards-on-these-paths C_KEYS --seeds -
stdin: C_SEEDS
exit: 0
stdout-words: N_CARD
stdout-has: earliest epoch the tool will hand out (≥ 30 days): 1

row: make_T
cmd: mr create --network signet wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000)))) --preset none --delta-seconds 31536000 --role alice=creator:B --role bob=heir:P --seat-map B,P --height 330000 --time 1794268800 --no-other-cards-on-these-paths C_KEYS --seeds -
stdin: C_SEEDS
exit: 0
stdout-has: set id: eb6924e94b3e6c01
stdout-words: T_CARD
stdout-has: earliest epoch the tool will hand out (≥ 30 days): 0

row: make_T (at time 1,797,408,001: create's number is 1)
cmd: mr create --network signet wsh(or_d(pk(@0),and_v(v:pkh(@1),after(1800000000)))) --preset none --delta-seconds 31536000 --role alice=creator:B --role bob=heir:P --seat-map B,P --height 335000 --time 1797408001 --no-other-cards-on-these-paths C_KEYS --seeds -
stdin: C_SEEDS
exit: 0
stdout-words: T_CARD
stdout-has: earliest epoch the tool will hand out (≥ 30 days): 1
```

**Value rows.** Each line is one call: the request's `card` the card's
strings, `shape`, `tip { height, time, accept_tip: false }` and
`min_lead` ("30 (default)": the request's default, not set). "Value" is
what the call returns. The last two columns are the real `mr address`
runs at the value and at the value − 1, this command with E the epoch, K
the shape when it is `Some(K)` and L the `min_lead` when it is not the
default (the gate runs every one). At the value − 1 it is refused on
the deadline (`exit 8`) on every card but N, where it hands out (`exit
0` and that epoch's member line):

```text
template: mr address CARD_CARD --seeds - --network signet --epoch E --slot 0 --index 0 --height H --time T [--shape K] [--min-lead L] CARD_SC
template-stdin: CARD_SEEDS
```

<!-- gate:value-rows -->
| Row | Card | `shape` | `tip.height` | `tip.time` | `min_lead` | Value | `address` at the value | `address` at the value − 1 |
|---|---|---|---|---|---|---|---|---|
| `api_first_epoch_outcome_lines` | A | `None` | 330000 | 1794268800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id f1209f83)" | — |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1255000 | 2349268800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id f1209f83)" | — |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1255199 | 2349388200 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id f1209f83)" | — |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1255200 | 2349388800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id f1209f83)" | — |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1255500 | 2349568800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id f1209f83)" | — |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1255680 | 2349676800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id f1209f83)" | — |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1255681 | 2349677400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 66, receive chain; shape 0 (id f1209f83)" | exit 8, "mr: deadline: height 1,260,000 (estimated between 2044-07-14 and 2044-07-17): closer than --min-lead to the tip" |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1259999 | 2352268200 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 66, receive chain; shape 0 (id f1209f83)" | exit 8, "mr: deadline: height 1,260,000 (estimated between 2044-07-16 and 2044-07-16): closer than --min-lead to the tip" |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1260000 | 2352268800 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 66, receive chain; shape 0 (id f1209f83)" | exit 8, "mr: deadline: height 1,260,000 (reached): already past" |
| `api_first_epoch_one_refuge_sweep` | A | `None` | 1260001 | 2352269400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 66, receive chain; shape 0 (id f1209f83)" | exit 8, "mr: deadline: height 1,260,000 (reached): already past" |
| `api_first_epoch_late_start_sweep` | C | `None` | 330000 | 1794268800 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 36, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 330,001 (estimated between 2026-11-10 and 2026-11-10): closer than --min-lead to the tip" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 377561 | 1822805400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 36, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 330,001 (reached): already past" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 377760 | 1822924800 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 36, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 330,001 (reached): already past" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 377761 | 1822925400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 36, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 330,001 (reached): already past" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 378061 | 1823105400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 36, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 330,001 (reached): already past" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 378241 | 1823213400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 36, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 330,001 (reached): already past" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 378242 | 1823214000 | 30 (default) | `Some(2)` | exit 0, "member (2, 0): chain 72, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 382,561 (estimated between 2027-11-08 and 2027-11-11): closer than --min-lead to the tip" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 382560 | 1825804800 | 30 (default) | `Some(2)` | exit 0, "member (2, 0): chain 72, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 382,561 (estimated between 2027-11-10 and 2027-11-10): closer than --min-lead to the tip" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 382561 | 1825805400 | 30 (default) | `Some(2)` | exit 0, "member (2, 0): chain 72, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 382,561 (reached): already past" |
| `api_first_epoch_late_start_sweep` | C | `Some(0)` | 382562 | 1825806000 | 30 (default) | `Some(2)` | exit 0, "member (2, 0): chain 72, receive chain; shape 0 (id 9a9ab377)" | exit 8, "mr: deadline: height 382,561 (reached): already past" |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 430120 | 1854340800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 2, receive chain; shape 1 (id eeb896d7)" | — |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 430319 | 1854460200 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 2, receive chain; shape 1 (id eeb896d7)" | — |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 430320 | 1854460800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 2, receive chain; shape 1 (id eeb896d7)" | — |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 430620 | 1854640800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 2, receive chain; shape 1 (id eeb896d7)" | — |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 430800 | 1854748800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 2, receive chain; shape 1 (id eeb896d7)" | — |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 430801 | 1854749400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 38, receive chain; shape 1 (id eeb896d7)" | exit 8, "mr: deadline: height 435,120 (estimated between 2028-11-07 and 2028-11-10): closer than --min-lead to the tip" |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 435119 | 1857340200 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 38, receive chain; shape 1 (id eeb896d7)" | exit 8, "mr: deadline: height 435,120 (estimated between 2028-11-08 and 2028-11-09): closer than --min-lead to the tip" |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 435120 | 1857340800 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 38, receive chain; shape 1 (id eeb896d7)" | exit 8, "mr: deadline: height 435,120 (reached): already past" |
| `api_first_epoch_second_refuge_sweep` | B | `Some(1)` | 435121 | 1857341400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 38, receive chain; shape 1 (id eeb896d7)" | exit 8, "mr: deadline: height 435,120 (reached): already past" |
| `api_first_epoch_shapes` | B | `None` | 330000 | 1794268800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id db2033ce)" | — |
| `api_first_epoch_shapes` | B | `Some(0)` | 330000 | 1794268800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id db2033ce)" | — |
| `api_first_epoch_shapes` | B | `Some(1)` | 330000 | 1794268800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 2, receive chain; shape 1 (id eeb896d7)" | — |
| `api_first_epoch_shapes` | C | `Some(1)` | 330000 | 1794268800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 2, receive chain; shape 1 (id 6cf3888d)" | — |
| `api_first_epoch_min_lead` | A | `None` | 1252000 | 2347468800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id f1209f83)" | — |
| `api_first_epoch_min_lead` | A | `None` | 1252000 | 2347468800 | 60 | `Some(1)` | exit 0, "member (1, 0): chain 66, receive chain; shape 0 (id f1209f83)" | exit 8, "mr: deadline: height 1,260,000 (estimated between 2044-07-13 and 2044-07-19): closer than --min-lead to the tip" |
| `api_first_epoch_min_lead` | A | `None` | 1260000 | 2352268800 | 0 | `Some(1)` | exit 0, "member (1, 0): chain 66, receive chain; shape 0 (id f1209f83)" | exit 8, "mr: deadline: height 1,260,000 (reached): already past" |
| `api_first_epoch_min_lead` | A | `None` | 1260001 | 2352269400 | 0 | `Some(1)` | exit 0, "member (1, 0): chain 66, receive chain; shape 0 (id f1209f83)" | exit 8, "mr: deadline: height 1,260,000 (reached): already past" |
| `api_first_epoch_anchor_only` | N | `None` | 335680 | 1797676800 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id fc90dae8)" | — |
| `api_first_epoch_anchor_only` | N | `None` | 335681 | 1797677400 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 34, receive chain; shape 0 (id fc90dae8)" | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id fc90dae8)" |
| `api_first_epoch_anchor_only` | N | `None` | 338000 | 1799068800 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 34, receive chain; shape 0 (id fc90dae8)" | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id fc90dae8)" |
| `api_first_epoch_time_lock` | T | `None` | 335000 | 1797408000 | 30 (default) | `Some(0)` | exit 0, "member (0, 0): chain 0, receive chain; shape 0 (id b217f4b7)" | — |
| `api_first_epoch_time_lock` | T | `None` | 335000 | 1797408001 | 30 (default) | `Some(1)` | exit 0, "member (1, 0): chain 34, receive chain; shape 0 (id b217f4b7)" | exit 8, "mr: deadline: time 1,800,000,000 (≈ 2027-01-15): closer than --min-lead to the tip" |
<!-- /gate:value-rows -->

**Other rows** (the gate runs each command; the call's expected outcome is
in the test list below):

```text
row: api_first_epoch_outcome_lines (address's first lines on A at 330,000)
cmd: mr address A_CARD --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800 A_SC
stdin: A_SEEDS
exit: 0
stdout-has: tip = 330,000, ≈ 2026-11-10; this must be the current tip
stderr-has: this set may have addenda: 16 slots of room are free; an addendum card, if one exists, names set eacef72a84913ab7; keep every card of this set together in every kit and give each to `mr` with `--card`

row: api_first_epoch_none (largest lead: the last epoch refused on its deadline)
cmd: mr address A_CARD --seeds - --network signet --epoch 9488 --slot 0 --index 0 --height 330000 --time 1794268800 --min-lead 4294967295 A_SC
stdin: A_SEEDS
exit: 8
stderr-has: mr: deadline: height 499,949,280 (estimated after the year 9999): closer than --min-lead to the tip

row: api_first_epoch_none (largest lead: no epoch after the last)
cmd: mr address A_CARD --seeds - --network signet --epoch 9489 --slot 0 --index 0 --height 330000 --time 1794268800 --min-lead 4294967295 A_SC
stdin: A_SEEDS
exit: 2
stderr-has: mr: epoch 9489 does not exist on this card: the last valid epoch is 9,488 (spec §5)

row: api_first_epoch_none (tip past the last deadline: epoch 0 refused)
cmd: mr address A_CARD --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 499950000 --time 4294967295 A_SC
stdin: A_SEEDS
exit: 8
stderr-has: mr: deadline: height 1,260,000 (reached): already past

row: api_first_epoch_none (tip past the last deadline: the last epoch refused)
cmd: mr address A_CARD --seeds - --network signet --epoch 9488 --slot 0 --index 0 --height 499950000 --time 4294967295 A_SC
stdin: A_SEEDS
exit: 8
stderr-has: mr: deadline: height 499,949,280 (reached): already past

row: api_first_epoch_shape_past_last
cmd: mr address B_CARD --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800 --shape 2 B_SC
stdin: B_SEEDS
exit: 2
stderr-has: this set may have addenda: 16 slots of room are free; an addendum card, if one exists, names set 9ebd5d9f7ed60b59; keep every card of this set together in every kit and give each to `mr` with `--card`
stderr-has: mr: this card has 2 shapes: give `--shape` 0 … 1
stderr-has: shape 0 (id db2033ce): seats @0
stderr-has: shape 1 (id eeb896d7): seats @1, @2, @3

row: api_first_epoch_card_refused (A's string, last character c made q)
cmd: mr address mr1ppgpq30yd2rzsggl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkg9yptw4vm6maq --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800
stdin: A_SEEDS
exit: 2
stderr-has: mr: the mr1 checksum does not verify (mr repair corrects up to 4 substituted characters); the string has 76 characters, `mr1` included: a character left out or added fails the checksum and `mr repair` cannot correct it, so count the engraved characters and compare them with 76, and with the card length on your kit notes' digest line, where it has one (the `card length` line `mr create` or `mr upgrade` printed)

row: api_first_epoch_tip_refused (height)
cmd: mr address A_CARD --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 500000000 --time 4294967295 A_SC
stdin: A_SEEDS
exit: 2
stderr-has: mr: tip height 500,000,000 is not a block height: a block height is below 500,000,000, and a value from 500,000,000 on is a unix time; did you swap `--height` and `--time`? give the tip's block height as `--height` and its median time past as `--time`

row: api_first_epoch_tip_refused (time)
cmd: mr address A_CARD --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 0 A_SC
stdin: A_SEEDS
exit: 2
stderr-has: mr: tip time 0 (1970-01-01) is before this network's genesis block (2020-09-01, time 1,598,918,400): did you swap `--height` and `--time`? give the tip's median time past, unix seconds, as `--time`

row: api_first_epoch_none (mr create at the largest lead)
cmd: mr create --network signet --template-preset owner-heir --delta-blocks 52560 --preset classic --role alice=creator:B --role bob=heir:P --seat-map B,P --height 330000 --time 1794268800 --min-lead 4294967295 --no-other-cards-on-these-paths A_KEYS --seeds -
stdin: A_SEEDS
exit: 8
stderr-has: mr: no epoch of this set is receivable at this tip: every deadline is past or within --min-lead

row: api_first_epoch_none (mr create at a tip past the last deadline)
cmd: mr create --network signet --template-preset owner-heir --delta-blocks 52560 --preset classic --role alice=creator:B --role bob=heir:P --seat-map B,P --height 499950000 --time 4294967295 --no-other-cards-on-these-paths A_KEYS --seeds -
stdin: A_SEEDS
exit: 8
stderr-has: mr: no epoch of this set is receivable at this tip: every deadline is past or within --min-lead

row: api_first_epoch_chain_cards (D first: AT3 without its digest)
cmd: mr address D_CARD --card A_CARD --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800 D_SC A_SC
stdin: A_SEEDS
exit: 8
stderr-has: this set may have more addenda: 15 slots of room are free; an additional addendum card, if one exists, names set eacef72a84913ab7; keep every card of this set together in every kit and give each to `mr` with `--card`
stderr-has: mr: every kit must hold the card with digest f17e7fb74e4b5deb before an address is taken from it: an heir whose kit lacks it never finds these funds. Give `--kits-updated f17e7fb74e4b5deb` only after every holder has told you that `mr verify --digest f17e7fb74e4b5deb` passed at their kit; mailing the card is not enough. To register this card on a signer to sign, run `mr member` with `--for-spend --as policy` instead: it needs no `--kits-updated`. To watch this card's funds, import the descriptors `mr export` prints, given every card of this set with `--card`: your node hands out no address from them, so that needs no `--kits-updated`

row: api_first_epoch_chain_cards (D first, its digest given)
cmd: mr address D_CARD --card A_CARD --kits-updated f17e7fb74e4b5deb --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800 D_SC A_SC
stdin: A_SEEDS
exit: 0
stdout-has: address (receive, index 0, shape 0 (id 6cf3888d)): tb1qej85d8aq6m2mmmxc2ughhfsa4h84f460hs4n6skd9x5cwaqvcpwq52kq9u

row: api_first_epoch_chain_cards (S first: AT3 without its digest)
cmd: mr address S_CARD --card A_CARD --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800 S_SC A_SC
stdin: S_SEEDS
exit: 8
stderr-has: this set may have addenda: 16 slots of room are free; an addendum card, if one exists, names set 93555976a70c30e4; keep every card of this set together in every kit and give each to `mr` with `--card`
stderr-has: mr: every kit must hold the card with digest 338381cf18602798 before an address is taken from it: an heir whose kit lacks it never finds these funds. Give `--kits-updated 338381cf18602798` only after every holder has told you that `mr verify --digest 338381cf18602798` passed at their kit; mailing the card is not enough. To register this card on a signer to sign, run `mr member` with `--for-spend --as policy` instead: it needs no `--kits-updated`. To watch this card's funds, import the descriptors `mr export` prints, given every card of this set with `--card`: your node hands out no address from them, so that needs no `--kits-updated`

row: api_first_epoch_chain_cards (S first, its digest given)
cmd: mr address S_CARD --card A_CARD --kits-updated 338381cf18602798 --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800 S_SC A_SC
stdin: S_SEEDS
exit: 0
stdout-has: address (receive, index 0, shape 0 (id d1df8ac7)): tb1q00sj2s2qm0v8u6pehm30rc2395chp8x9jdzv6pm6ezrq4afnz0xssn4084

row: api_first_epoch_chain_cards (A retired by S: AT6)
cmd: mr address A_CARD --card S_CARD_ARG --kits-updated 56f815161d05da0a --seeds - --network signet --epoch 0 --slot 0 --index 0 --height 330000 --time 1794268800 A_SC S_SC
stdin: A_SEEDS
exit: 2
stderr-has: this set may have addenda: 16 slots of room are free; an addendum card, if one exists, names set 93555976a70c30e4; keep every card of this set together in every kit and give each to `mr` with `--card`
stderr-has: mr: card 56f815161d05da0a is retired: successor 338381cf18602798 replaces it; take addresses from the successor (`--kits-updated 338381cf18602798`)
```

**Code the section quotes** (the gate checks each text is on that line):

```text
quote: crates/mr-codec/src/eval.rs:968 = pub fn try_first_receivable_epoch(&self, tip: Tip, lead: Lead) -> Result<Option<u64>, Error> {
quote: crates/mr-codec/src/guard.rs:104 = pub fn from_days(days: u32) -> Lead {
quote: crates/mr-codec/src/app/handout.rs:63 = Lead::from_days(self.min_lead)
quote: crates/mr-codec/src/app/create/policy.rs:244 = "earliest epoch the tool will hand out (≥ {} days): {first}",
quote: crates/mr-codec/src/api.rs:218 = fn finish<T>(mut report: Report, result: Result<u8, Failure>, value: T) -> Outcome<T> {
quote: crates/mr-codec/src/app/address.rs:18 = let cards = crate::app::common::read_chain_cards(&a.card, &a.chain.card, network)?;
quote: crates/mr-codec/src/app/address.rs:20 = let ch = crate::app::common::chain_checks(&cards, crate::app::common::ChainUse::Refuse, r)?;
quote: crates/mr-codec/src/app/address.rs:21 = crate::app::common::chain_handout_steps(&ch, &cards, a.kits_updated.as_deref(), true, r)?;
quote: crates/mr-codec/src/app/address.rs:38 = for w in &card.warnings {
quote: crates/mr-codec/src/app/address.rs:42 = let shape = crate::app::common::card_shape(&card, a.shape)?;
quote: crates/mr-codec/src/app/address.rs:46 = let tip = a.tip.check(network, true, &mut info, r)?;
quote: crates/mr-codec/src/app/address.rs:49 = let ev_set = mr_codec::chain::set_evaluator(&cards, 0, shape.index())?;
quote: crates/mr-codec/src/app/address.rs:283 = r.prefix_out_from(from, &shape.label(), &format!("shape {}: ", shape.index()));
quote: crates/mr-codec/src/app/common.rs:507 = if let Some(l) = mr_codec::chain::room_line(ch, cards) {
quote: crates/mr-codec/src/app/common.rs:514 = if ch.is_retired(0) {
quote: crates/mr-codec/src/app/common.rs:522 = return Err(Failure::fail(mr_codec::chain_text::at3_gate(&d(0))));
quote: crates/mr-codec/src/app/common.rs:357 = "; the string has {n} characters, `mr1` included: a character left out or added fails the checksum and `mr repair` cannot correct it, so count the engraved characters and compare them with {n}, and with {KIT_LENGTH_POINTER}"
quote: crates/mr-codec/src/error.rs:3061 = #[error("the mr1 checksum does not verify (mr repair corrects up to 4 substituted characters)")]
quote: crates/mr-codec/src/error.rs:4607 = #[error("this card has {shapes} shapes: give `--shape` 0 … {}", shapes.saturating_sub(1))]
quote: crates/mr-codec/src/error.rs:4364 = "tip height {} is not a block height: a block height is below 500,000,000, and a value \
quote: crates/mr-codec/src/error.rs:4377 = "tip time {} ({}) is before this network's genesis block ({}, time {}): did you swap \
quote: crates/mr-codec/src/error.rs:4408 = "the {kind} tip {} plus the lead {} overflows; no chain reaches such a tip",
quote: crates/mr-codec/src/error.rs:3247 = "epoch {epoch} does not exist on this card: the last valid epoch is {} (spec §5)",
quote: crates/mr-codec/src/chain_text.rs:105 = "this set may have addenda: {room} slots of room are free; an addendum card, if one exists, names set {set_id}; keep every card of this set together in every kit and give each to `mr` with `--card`"
quote: crates/mr-codec/src/tip.rs:94 = "tip = {}, ≈ {}; this must be the current tip",
quote: crates/mr-codec/src/guard.rs:2368 = "deadline: height {} ({})",
quote: crates/mr-codec/src/guard.rs:2387 = format!("{text}: already past")
quote: crates/mr-codec/src/guard.rs:2390 = format!("{text}: closer than --min-lead to the tip")
quote: crates/mr-codec/src/error.rs:4335 = "no epoch of this set is receivable at this tip: every deadline is past or within --min-lead"
quote: crates/mr-codec/src/guard.rs:660 = .ok_or(Error::NoReceivableEpoch)?;
quote: crates/mr-codec/src/app/common.rs:510 = if !handout {
quote: crates/mr-codec/src/app/common.rs:516 = return Err(Failure::fail(mr_codec::chain_text::at6_handout(
quote: crates/mr-codec/src/chain_text.rs:1169 = "card {d} is retired: successor {live} replaces it; take addresses from the successor (`--kits-updated {live}`)"
quote: crates/mr-codec/src/chain_text.rs:1156 = "every kit must hold the card with digest {d} before an address is taken from it: an heir whose kit lacks it never finds these funds.
```

**Tests** (the build adds them; RED first). One new file,
`crates/mr-codec/tests/api_first_epoch.rs`, listed in
`crates/mr-codec/tests/all.rs` as `#[path = "api_first_epoch.rs"] mod
api_first_epoch;`. Its constants are the fixtures above: `A_CARD`,
`B_CARD`, `C_CARD`, `D_CARD`, `S_CARD`, `N_CARD`, `T_CARD` (each a
`&[&str]` of the card's strings), the seeds `A_SEEDS`, `B_SEEDS`,
`C_SEEDS`, `S_SEEDS`, `N_SEEDS`, `T_SEEDS` (one `&str` each, seeds separated by commas, as `SeedRequest::seeds`' one
value) and the seat checks (each
through `mr_codec::seatcheck::parse`). Every call runs on a thread of
`mr_codec::par::STACK_BYTES` (as `crates/mr-codec/tests/api.rs`'s
`on_stack`), with `Network::Signet` and a fresh `ScriptedIo::new("")`.
Two helpers: `first(card, shape, height, time, min_lead: Option<u32>)`
builds the request (`min_lead` `None`: the default, not set) and returns
the call's `Outcome<Option<u64>>`; `addr(card, seeds, checks, shape,
epoch, height, time, min_lead: Option<u32>)` returns `api::address`'s
outcome for an `AddressRequest` with that card, `epoch`, `slot` 0,
`index` 0, `shape`, `seeds.seeds = vec![seeds]`, `seat_checks`,
`tip { height, time, accept_tip: false }` and, when `Some`,
`guards.min_lead` (`addr` builds `let mut a = AddressRequest { card,
epoch, slot: 0, index: 0, shape, tip, kits_updated, ..Default::default()
};` and then assigns `a.chain.card`, `a.seeds.seeds`,
`a.seat_checks.seat_check` and, when `Some`, `a.guards.min_lead`: a
`SeedRequest` literal cannot use `..Default::default()` (it implements
`Drop`, section 3.6), and `let mut a = AddressRequest::default();`
followed by assignments fails clippy's `field_reassign_with_default`). Both
also take the chain's other cards (`chain.card`, each card's strings
joined by one space; empty but in row `api_first_epoch_chain_cards`), and
`addr` takes `kits_updated` (`None` but where that row gives it).
In full, with the parameters in this order:
`first(card: &'static [&'static str], others: &'static [&'static [&'static str]], shape: Option<usize>, height: u32, time: u32, min_lead: Option<u32>)`,
which returns the call's outcome and the `ScriptedIo`'s `stderr()` (the rows
assert it empty), and
`addr(card: &'static [&'static str], others: &'static [&'static [&'static str]], seeds: &'static str, checks: &'static [&'static str], shape: Option<usize>, epoch: u64, height: u32, time: u32, min_lead: Option<u32>, kits_updated: Option<&'static str>)`,
declared `#[allow(clippy::too_many_arguments)]` (ten parameters; clippy's
limit is seven). `others` is the chain's other cards, each one card's
strings; the references are `'static` because every call runs on its own
thread.

"Checks a value row" means, for one line of the value-row table: the
call's `code()` is 0 and its value the line's Value; its `stdout()` is
`mr_codec::tip::tip_line(req.tip.tip())` (the request's `TipRequest`, `crates/mr-codec/src/app/handout.rs:10`) and `"\n"`; its `stderr()` is the card's AT1
note (the fixture runs' "this set may have addenda: …" line with the
card's set id) plus `"\n"`; the `stderr()` of the `ScriptedIo` given to
the call is empty;
`addr` at the value has code 0 and its `stdout()` holds the line's member
line as a whole line (it names the shape, so `address`'s "shape k: "
prefix leaves it as it is); and, where the
last column is not "—", `addr` at the value − 1 has that column's exit
code, and on `exit 8` its `stderr()` holds that column's `mr:` line as a
whole line, on `exit 0` (card N) its `stdout()` that column's member
line.

| Test (= TRACE row) | What it checks |
|---|---|
| `api_first_epoch_outcome_lines` | Checks its value row (A at 330,000); also `stdout()` is exactly "tip = 330,000, ≈ 2026-11-10; this must be the current tip\n" and `stderr()` exactly the AT1 note for set eacef72a84913ab7 and "\n", as the row `api_first_epoch_outcome_lines` of *Other rows* prints them. |
| `api_first_epoch_one_refuge_sweep` | Checks each of its 9 value rows (A, `shape` `None`). |
| `api_first_epoch_late_start_sweep` | Checks each of its 10 value rows (C: at Mint, `Some(1)` with `shape` `None`; the sweep with `Some(0)`). |
| `api_first_epoch_second_refuge_sweep` | Checks each of its 9 value rows (B, `Some(1)`). |
| `api_first_epoch_shapes` | Checks each of its 4 value rows (B with `None`, `Some(0)`, `Some(1)`; C with `Some(1)`), each `Some(0)`. |
| `api_first_epoch_min_lead` | Checks each of its 4 value rows: A at 1,252,000 gives `Some(0)` with the default and `Some(1)` with 60; with 0, `Some(1)` at 1,260,000 (the deadline at the tip is past, E90) and at 1,260,001. |
| `api_first_epoch_anchor_only` | Checks each of its 3 value rows (N, `shape` `None`): `Some(0)` at 335,680; `Some(1)` at 335,681 and 338,000, where `addr` at 0 also hands out (the value is the anchor's deadline, as `create` prints it). |
| `api_first_epoch_time_lock` | Checks each of its 2 value rows (T at height 335,000): `Some(0)` at time 1,797,408,000 (the deadline 30 days on), `Some(1)` at 1,797,408,001. |
| `api_first_epoch_shape_past_last` | B, `shape` `Some(2)`, tip (330,000, 1,794,268,800): `code()` 2; `stdout()` empty; `stderr()` exactly the four `stderr-has` lines of its *Other rows* row in that order, the last three with `mr: ` on the first only, each followed by "\n"; and equal to `addr`'s `stderr()` for the same card, shape and tip at epoch 0; `ScriptedIo` stderr empty. |
| `api_first_epoch_card_refused` | `card` the one string of its *Other rows* row, tip (330,000, 1,794,268,800): `code()` 2, `stdout()` empty, `stderr()` exactly its `mr:` line and "\n", equal to `addr`'s. |
| `api_first_epoch_tip_refused` | A at (500,000,000, 4,294,967,295) and at (330,000, 0): each `code()` 2, `stdout()` empty, `stderr()` the AT1 note for set eacef72a84913ab7, "\n", the row's `mr:` line and "\n", equal to `addr`'s. |
| `api_first_epoch_none` | A at (330,000, 1,794,268,800) with `min_lead` 4,294,967,295, and A at (499,950,000, 4,294,967,295) with the default: each `result` `Ok((0, None))` (errata E89), `code()` 0, `stdout()` the tip line and "\n", `stderr()` beginning with the AT1 note for set eacef72a84913ab7 and "\n", with no `mr:` line (at the first tip exactly that line; at the second the tip check's two `warning: ` lines after it), `ScriptedIo` stderr empty; and `addr` at epoch 9,488 refused on its deadline and at 9,489 refused as "does not exist", as its *Other rows* rows print. |
| `api_first_epoch_chain_cards` | At (330,000, 1,794,268,800), `card` D with `chain` A, S with `chain` A, and A with `chain` S (A retired): each `code()` 0, value `Some(0)`, `stdout()` exactly "tip = 330,000, ≈ 2026-11-10; this must be the current tip\n", `stderr()` exactly the `stderr-has` room note of its *Other rows* row and "\n" (D: "this set may have more addenda: …"), `ScriptedIo` stderr empty; and `addr` on the same cards at epoch 0 with `kits_updated` `None`, code 1, its `stderr()` holding the row's AT3 or AT6 `mr:` line as a whole line, and on D and S with `kits_updated` its digest, code 0. |
| `api_first_epoch_card_warning` | Card F217 (the four strings of the vector `m6_pay_vec_f217_decode`: two seats on one origin path) at (330,000, 1,794,268,800): `code()` 0, value `Some(0)`, `stderr()` holds as a whole line "warning: @0 and @1 share the origin path m/48'/1'/0'/2': mk1 plates cannot be told apart by path, so seating needs fingerprints or seeds (spec §4)" (step 4). |
| `api_first_epoch_chain_value_follows_first_card` | At height 1,255,681, time 2,349,677,400: `card` D with `chain` A gives value `Some(0)`, `card` A with `chain` D gives `Some(1)` (the value is card 0's evaluator over the set, step 7). |
| `api_first_epoch_chain_warning_refused` | `card` S with `chain` A and S2 (S2: a second successor of A, made by `mr create --supersedes A_CARD --no-other-addenda --replace @1 --word1 @1=gas` with seeds bacon and gas, set id d6db4b065f4eefa8, card digest 8cd2d65c637947e5; `Chain::warnings()` holds AT7 and `Chain::read` succeeds) at (330,000, 1,794,268,800): `result` is `Err`, `code()` 2, value `None`, `stderr()` holds as a whole line "mr: two successors of card 56f815161d05da0a: 338381cf18602798 and 8cd2d65c637947e5; a set has one live chain: give only the cards of this set's chain, and ask the creator which successor is live"; `addr` on the same cards has the same failure code, message and `stderr()`; `ScriptedIo` stderr empty. |

**TRACE rows** (the build copies them into `design/TRACE_mr_v0_1.md`, a
new sub-block *First receivable epoch* after the *Typed results* block,
in its API form; codec rows, not printed-command rows; the build adds one
line at the end of `scripts/trace-runs-rows.txt`, `["api_first_epoch_chain_cards",
"not printed"]` (its test holds `address`'s AT3 text, which names `mr
verify`, and the advisory check flags it), and no other; phase `APIFE`).
In TRACE's phase table the build also adds the first line below as a row
before the **Total** row, adds 16 to the Total's Rows and A cells (n the
Total at the build's base: 3,736 and A 512 at `fe4e09b8`, so 3,752 and
528), and adds the second line, with n and n + 16 written out, as a
paragraph after the W14S2API tally paragraph ("W14S2API adds ten to this
tally: …"):

```text
| **APIFE** | API first receivable epoch (`api::first_receivable_epoch`, API §3.10) | **16** | 0 | 0 | 0 | 0 | 0 | 0 | 16 | — | 0 |
APIFE adds sixteen A rows (API §3.10, `api::first_receivable_epoch`): the Total n to **n + 16**.
```

The rows:

| Spec § | Line | Quote | Rule (short) | Kind | Phase | Test-row prefix | Gate |
|---|---|---|---|---|---|---|---|
| API §3.10 | — | (API first receivable epoch: outcome) | A at 330,000: `Some(0)`, code 0, stdout the tip line, stderr the AT1 note, no `Io` call | A | APIFE | api_first_epoch_outcome_lines | |
| API §3.10 | — | (API first receivable epoch: one refuge) | A's 9 sweep tips: the value, `address` at it not refused on the deadline, at value − 1 refused on it | A | APIFE | api_first_epoch_one_refuge_sweep | |
| API §3.10 | — | (API first receivable epoch: refuge starting at epoch 1) | C at Mint `Some(1)`; C shape 0's 9 sweep tips, the same checks | A | APIFE | api_first_epoch_late_start_sweep | |
| API §3.10 | — | (API first receivable epoch: second refuge) | B shape 1's 9 sweep tips, the same checks | A | APIFE | api_first_epoch_second_refuge_sweep | |
| API §3.10 | — | (API first receivable epoch: shapes) | B `None`/`Some(0)`/`Some(1)` and C `Some(1)` at 330,000: `Some(0)` | A | APIFE | api_first_epoch_shapes | |
| API §3.10 | — | (API first receivable epoch: min_lead) | A at 1,252,000 default `Some(0)`, 60 `Some(1)`; 0 at 1,260,000 and at 1,260,001 `Some(1)` (E90) | A | APIFE | api_first_epoch_min_lead | |
| API §3.10 | — | (API first receivable epoch: anchor-only) | N's 3 tips: the anchor's deadline, as `create` prints it; `address` at value − 1 also hands out | A | APIFE | api_first_epoch_anchor_only | |
| API §3.10 | — | (API first receivable epoch: time lock) | T at time 1,797,408,000 `Some(0)`, at 1,797,408,001 `Some(1)`: the lead's time half | A | APIFE | api_first_epoch_time_lock | |
| API §3.10 | — | (API first receivable epoch: shape past the last) | B `Some(2)`: code 2, T14's lines, as `address` | A | APIFE | api_first_epoch_shape_past_last | |
| API §3.10 | — | (API first receivable epoch: card refused) | a string with a bad checksum: code 2, `read_card`'s text, as `address` | A | APIFE | api_first_epoch_card_refused | |
| API §3.10 | — | (API first receivable epoch: tip refused) | height 500,000,000 and time 0: code 2, the tip check's texts, as `address` | A | APIFE | api_first_epoch_tip_refused | |
| API §3.10 | — | (API first receivable epoch: none left) | the largest lead and a tip past the last deadline: `Ok((0, None))`, code 0, no `mr:` line (errata E89) | A | APIFE | api_first_epoch_none | |
| API §3.10 | — | (API first receivable epoch: later and retired cards) | D and S first, A retired by S: `Some(0)`, code 0, no AT3/AT6; `address` refuses them without the digest | A | APIFE | api_first_epoch_chain_cards | |
| API §3.10 | — | (API first receivable epoch: card warnings) | the outcome's sentence "the card's warnings and the tip check's warnings (each `warning: …`)": card F217 at 330,000 gives `Some(0)`, code 0 and its shared-origin-path warning line | A | APIFE | api_first_epoch_card_warning | |
| API §3.10 | — | (API first receivable epoch: the first card's evaluator) | "(`set_evaluator`)" at step 7, card 0: at 1,255,681 / 2,349,677,400 D first with A gives `Some(0)`, A first with D `Some(1)` | A | APIFE | api_first_epoch_chain_value_follows_first_card | |
| API §3.10 | — | (API first receivable epoch: chain warning refused) | step 2's outcome, "the code and text `address` gives for the same card, chain, shape and tip": S with A and S2 (two successors of A, an AT7 warning, not a read error): code 2, value `None`, and the failure's code and text equal `address`'s | A | APIFE | api_first_epoch_chain_warning_refused | |

**RED rows.** The RED commit adds the test file, the `all.rs` line, the
request and the call with body `unimplemented!("api::first_receivable_epoch")`
(in the RED commit the stub's `todo!("section 3.10's steps")` is written
`unimplemented!("api::first_receivable_epoch")` in
`app::address::first_receivable_epoch`, after the line `let _ = (a, network, r);`
(without it the RED commit warns of three unused variables); the stub's text otherwise);
the GREEN commit writes the body. Run:
`cargo nextest run --locked -p mr-codec --test codec_tests -j 8 --no-fail-fast -E
'test(/(^|::)api_first_epoch_/)'`.

| Row | RED (expected output) | GREEN |
|---|---|---|
| each of the sixteen tests above | `FAIL`, the panic "not implemented: api::first_receivable_epoch" | `PASS` |
| the run | "16 tests run: 0 passed, 16 failed" | "16 tests run: 16 passed" |

**Build gate.** Full CI of `mnemonic-refugium` (section 5.8), with
`bash scripts/api-stub-check.sh` for the stub and this section's gate
(`bash scripts/api-first-epoch-spec-gate.sh`), which still passes after
the build (it runs `mr` only).

### 3.11 Record plates (`api::record_plates`)

If a record is at no seat path of the card, identify its unused path and direct a parent-only seat to its parent card.

**Status.** Ruled by the architect on 2026-11-20 (coordinator repository,
`agent-reports/architect-d1b-finish-keys.md`, Q1 and Q3), class B. The
build is the scratch change that ruling ran, applied to `origin/master`.
Rows in `crates/mr-codec/tests/api_record_plates.rs`.

**Why.** `export` refuses a record as a key by rule (spec §2); the refusal
prints the `mk encode` command that mints the record's plate. A caller that
holds the records of a card it just minted (the wallet's Create finish) needs
that plate as a value. What it is for decides what it names (`PlateUse`,
errata E153).

**The call** (in `crates/mr-codec/src/api.rs`, after `export`):

```rust
pub fn record_plates(
    card: Vec<String>,
    keys: Vec<String>,
    network: Network,
    purpose: PlateUse,
) -> Result<Vec<String>, Failure>;

pub enum PlateUse { Cut, Read }
```

`Cut` is for plates that are made and kept: each names the wallet of every
shape that uses its seat, by the keys of the call, and is untied where the
call lacks one of a shape's keys. `Read` is for a check of a restore, and any
call that only reads the key: always untied. A plate made there from a record
would name the wallet that the keys at hand make, and so vouch for another
wallet's plate beside it.

Its doc comment: "The mk1 plate for each of `keys` on `card`, as one value of
its strings separated by spaces: for a `[fingerprint/path]xpub` record the
plate that a `mk encode` line for it makes, tied or untied by `purpose`; an
mk1 plate as given. A key's `@i=` binding is kept. Refuses as `export` reads the card and the keys, a record
at no seat path of the card, and a record that satisfies no seat at its path
(spec §4); never puts the card's fingerprint on a record. Prints nothing;
mints no card."

The command that `export`'s refusal of a record prints is `--untied`: that
run may lack a key.
The call runs on a caller thread of at least `par::STACK_BYTES` (section 2.5).

Before minting a record's plate, the call checks it against the seats at its path. A record that satisfies (spec §4)
at least one seat at its path is minted as before. A seat that declares no fingerprint is satisfied by any record at
its path, so a card without fingerprints checks nothing. A record that satisfies none of them is refused (code 1),
with no plate for any key, and the records are checked one at a time in the order given, each against the off-seat rule, then the seats at its
path, then its `@i=` seat, so the first record any check refuses decides the message; a record bound `@i=` is checked
against seat @i: where the card has no seat @i it is refused (code 2) with `record k: it is bound to seat
@i, but this card has no seat @i`, and where it does not satisfy seat @i (spec §4) it is refused (code 1) with `record
k: it is bound to seat @i, but it does not satisfy seat @i (<why>)`, where <why> is the `why` field of the
`Error::BindingNotSatisfying` that `plates::check_satisfies_in(k, <seat @i's slot>, <every slot>, None)` returns (its
`tail`, the seat-key pointer that names `mr --help`, is not used). This check runs after the check above, so a record
that satisfies no seat at its path gets the text below. The message of the check above is, for record k (its 1-based
position among the keys) carrying fingerprint F at path P (written `m/...`, as `mr` writes paths):

- where a seat at P declares `00000000` (seat i the lowest such): `record k: at seat @i's path P it carries
  fingerprint F, and the card declares master fingerprint 00000000 for seat @i: give it as `[00000000/Q]XPUB`, the
  record its signer exports at P with 00000000 in place of its fingerprint` (Q is P without its leading `m/`);
- else, where one seat i is at P and declares C: `record k: at seat @i's path P it carries fingerprint F, but the card
  declares C for seat @i: most likely another wallet's record, or the seat's seed exported without its passphrase`;
- else (several seats at P, none declaring `00000000`): `record k: it carries fingerprint F, which no seat at P
  declares (@i C, @j D): most likely another wallet's record, or the seat's seed exported without its passphrase`, the
  list giving each seat at P that declares a fingerprint, in seat order, `@<seat> <fingerprint>`, joined by `, `.

An mk1 plate given passes unchanged, as before (`export` and `verify` check it). The off-seat refusal (`record k: it
is at no seat path of this card`) comes first for a record at no seat path.

`mr`'s printed text does not change.

**Rows** (`'test(/(^|::)api_record_plates_/)'`):

| Row | RED (expected output) | GREEN |
|---|---|---|
| `api_record_plates_match_mk_encode` | `error[E0425]`: cannot find function `record_plates` in module `api` | `PASS`: the owner-heir card's two records give mk 0.16.0's plates, `@i=` kept |
| `api_record_plates_keep_plates` | the same | `PASS`: an mk1 plate given passes unchanged |
| `api_record_plates_refuse_off_seat_record` | the same | `PASS`: a record at no seat path (its xpub at that path's depth and child) is refused with `record 1: it is at no seat path of this card` |
| `api_record_plates_export_with_seat_checks` | the same | `PASS`: the plates and the Mint's two seat checks give two descriptors from `export`, and no seat prints "nothing on this card ties this key" |
| `api_record_plates_no_fingerprints_card_mints_privacy_preserving` (in `crates/mr-cli/tests/jf8_d_items.rs`, which holds the no-fingerprints card builder) | the same | `PASS`: a record on a `--no-fingerprints` card gives a plate with no origin fingerprint |
| `api_record_plates_refuse_foreign_fingerprint_record` | `FAIL`: `Ok([...mk1 plate...])` | `Err((1, "record 1: at seat @0's path m/270028'/1'/0' it carries fingerprint deadbeef, but the card declares 9a6a2580 for seat @0: most likely another wallet's record, or the seat's seed exported without its passphrase"))` |
| `api_record_plates_refuse_real_fingerprint_on_zero_seat` (in `crates/mr-cli/tests/jf_items.rs`) | `FAIL`: `Ok(...)` | `Err((1, "record 1: at seat @0's path m/270028'/1'/0' it carries fingerprint f422b5bc, and the card declares master fingerprint 00000000 for seat @0: give it as `[00000000/270028'/1'/0']XPUB`, the record its signer exports at m/270028'/1'/0' with 00000000 in place of its fingerprint"))` |
| `api_record_plates_zero_record_on_zero_seat_mints` (in `crates/mr-cli/tests/jf_items.rs`) | PASS (guard) | `Ok`, one plate whose mk1 origin fingerprint is `00000000` |
| `api_record_plates_refuse_foreign_fingerprint_shared_path` (in `crates/mr-cli/tests/jf7_importants.rs`) | `FAIL`: `Ok(...)` | `Err((1, "record 1: it carries fingerprint ce2c74e7, which no seat at m/48'/1'/0'/2' declares (@0 5bd0c5f2, @1 59ead534, @2 55b5e34b): most likely another wallet's record, or the seat's seed exported without its passphrase"))` (the card's three seats all at m/48'/1'/0'/2', fingerprints as `mr decode` of the fixture card prints them: `seat fingerprints (the Fingerprints TLV): @0 5bd0c5f2, @1 59ead534, @2 55b5e34b`) |
| `api_record_plates_refuse_misbound_record` | `FAIL`: `Ok(["@1=mk1qpe88w..."])` | `Err((1, "record 1: it is bound to seat @1, but it does not satisfy seat @1 (its path is m/270028'/1'/0', the seat's m/270028'/1'/1')"))` |
| `api_record_plates_refuse_misbound_shared_path` (in `crates/mr-cli/tests/jf7_importants.rs`) | `FAIL`: `Ok(["@0=mk1qpu0hu..."])` | `Err((1, "record 1: it is bound to seat @0, but it does not satisfy seat @0 (the card declares fingerprint 5bd0c5f2 for it; record 1 carries fingerprint 59ead534, which the card declares for seat @1)"))` |
| `api_record_plates_refuse_binding_to_no_seat` | `FAIL`: `Ok(["@7=mk1qpe88w..."])` | `Err((1, "record 1: it is bound to seat @7, but this card has no seat @7"))` |
| `api_record_plates_shared_path_own_record_mints` (in `crates/mr-cli/tests/jf7_importants.rs`) | PASS (guard) | `Ok`, one plate |
| `api_record_plates_first_refused_record_decides` (in `crates/mr-cli/tests/jf7_importants.rs`) | PASS (guard) | on the shared-path MULTI card, `[seat @0's record, a foreign record at @1's path]` gives `Err((1, "record 2: it carries fingerprint ce2c74e7, which no seat at m/48'/1'/0'/2' declares (@0 5bd0c5f2, @1 59ead534, @2 55b5e34b): most likely another wallet's record, or the seat's seed exported without its passphrase"))`, and `[@0=<seat @1's record>, a foreign record at @2's path]` gives `Err((1, "record 1: it is bound to seat @0, but it does not satisfy seat @0 (the card declares fingerprint 5bd0c5f2 for it; record 1 carries fingerprint 59ead534, which the card declares for seat @1)"))` |
| `api_record_plates_zero_text_names_lowest_zero_seat` (in `crates/mr-cli/tests/jf7_importants.rs`) | PASS (guard) | on the shared-path MULTI card with @1 and @2 declaring 00000000, a foreign record gives `Err((1, "record 1: at seat @1's path m/48'/1'/0'/2' it carries fingerprint 9de14dd1, and the card declares master fingerprint 00000000 for seat @1: give it as `[00000000/48'/1'/0'/2']XPUB`, the record its signer exports at m/48'/1'/0'/2' with 00000000 in place of its fingerprint"))` |

Plant (ties replaced by `[0; 4]`): `_match_mk_encode` and `_keep_plates` fail.
Plant (the off-seat rule removed): `_refuse_off_seat_record` fails. Plant (export
given no seat checks): `_export_with_seat_checks` fails. Plant (the api call
passes `true` for the card's fingerprints flag):
`_no_fingerprints_card_mints_privacy_preserving` fails.

### 3.12 The registration policy (`api::member_policy`)

**Status.** Draft for review (2026-11-21). The call is the architect's ruling
on Create step 8 (coordinator repository,
`agent-reports/architect-create-6-9-r1.md` I-7: a new `api::member_policy`,
the library form of `mr member --as policy`; `agent-reports/architect-create-6-9-r2.md`
I-R2-4: the wallet's step 8 calls it with `guards.min_lead` 180, every guard
consent false, `tip.accept_tip` false and every other field at its
default; a refused call writes no file). The wallet's side is
refugium-wallet `design/SPEC_create_6_9.md` C9-6 item 3 and C9-20 item 7
(branch `spec/create-6-9`, `adb0b4d`). Base `origin/master` at
**`da1115c1`**: every path, line number and text in this section is at that
commit. Built by one build PR (work item `mr-api-member-policy`). Checked by
`scripts/api-member-policy-spec-gate.sh` (below). Rows in
`crates/mr-codec/tests/api_member_policy.rs`, `crates/mr-cli/tests/api_parity.rs`
and `crates/mr-cli/tests/fi4_shapes.rs`; TRACE phase **APIMP**.

**Why.** The wallet writes each signer's BIP 388 registration file on the
computer that minted the card (rw C9-6 item 3). The wallet may not derive a
member itself (rw UI spec §4.1), and the only full route from a card, its
keys, a shape, an epoch, a slot and a tip to the registration policy is
`mr member --as policy`: `crates/mr-cli/src/member.rs:90` (`run`), its
seating, its hand-out guardrails (`crates/mr-cli/src/member.rs:224-264`)
and its `Form::Policy` arm (`crates/mr-cli/src/member.rs:462-576`), which
prints `Bip388Policy::for_registration`'s template and key information
vector (`crates/mr-codec/src/render.rs:405`), for a shape k > 0 through
`Seating::bip388_policy_shape` (`crates/mr-codec/src/seating.rs:1373`).
That code is in `mr-cli`, so no `api` call reaches it.

BIP 388 (bitcoin/bips `bip-0388.mediawiki`, master at `cfff9719`): "A
''wallet policy'' is composed of a ''wallet descriptor template'', together
with a vector of ''key information items''." (L126), and each element of the
key information vector is "a <tt>KEY_INFO</tt> expression, containing an
extended public key, and (optionally) its key origin" (L180). The value
below is that pair, as `mr` prints it; the field names `desc_template` and
`keys_info` are the Coldcard file form's (rw C9-6 item 3), not BIP 388's.

```text
bip-quote: 126 = A ''wallet policy'' is composed of a ''wallet descriptor template'', together with a vector of ''key information items''.
bip-quote: 180 = containing an extended public key, and (optionally) its key origin
bip-quote: 185 = zero or more <tt>/NUM'</tt> or <tt>/NUM</tt> path elements
```

**The call** (in `crates/mr-codec/src/api.rs`, after
`first_receivable_epoch`):

```rust
pub fn member_policy(
    req: MemberRequest,
    network: Network,
    io: &mut dyn Io,
) -> Outcome<Option<RegistrationPolicy>>;
```

Its doc comment: "`mr member --as policy` (without `--for-spend`): the
registration policy it prints, as `Bip388Policy::for_registration` gives
it. `None` when it refused; it refuses where `mr member --as policy` refuses,
with the same code and text, and its report holds what `mr member --as
policy` prints. `kits_updated` is lower-cased first, as `mr`'s parser does
(MD-13)." The request is taken by value (MD-13 (a); its `SeedRequest` is
scrubbed when the call returns), the network is required (section 3.1), and
it runs on a caller thread of at least `par::STACK_BYTES` (section 2.5).
`io` is taken for the calling convention, as section 3.10's is: `member`
asks nothing and prints nothing at once, so `io` receives nothing (the
wrapper names it once, `let _ = io;`).

**The request** (in `crates/mr-codec/src/app/request.rs`, after
`AddressRequest`; added to `api`'s `pub use crate::app::request::{…}` list,
`crates/mr-codec/src/api.rs:29-32`). It is `MemberArgs`'
(`crates/mr-cli/src/member.rs:33`) twin less `--as` (`form`) and
`--for-spend` (`for_spend`), as section 3.6 makes a twin: the same field
names, types and order, each flattened group its request type.

```rust
/// `mr member`'s inputs, one field per flag of `MemberArgs` less `--as` and
/// `--for-spend`. Holds a `SeedRequest`, so no `Clone` and no `Debug`.
#[derive(Default)]
pub struct MemberRequest {
    pub card: Vec<String>,
    pub epoch: u64,
    pub shape: Option<usize>,
    pub slot: usize,
    pub keys: KeyRequest,
    pub seeds: SeedRequest,
    pub passphrase: Vec<Zeroizing<String>>,
    pub passphrase_flag: Vec<&'static str>,
    pub tip: TipRequest,
    pub guards: GuardRequest,
    pub accept_tie_mismatch: bool,
    pub accept_unconfirmed_seeds: bool,
    pub seat_checks: SeatCheckRequest,
    pub min_deposit: Option<u64>,
    pub compromised: bool,
    pub chain: ChainRequest,
    pub kits_updated: Option<String>,
}
```

```text
fields: MemberArgs - form for_spend = card epoch shape slot keys seeds tip guards accept_tie_mismatch accept_unconfirmed_seeds seat_checks min_deposit compromised chain kits_updated
```

Each field's doc comment is its `MemberArgs` twin's doc comment, verbatim;
the six flattened groups (`keys`, `seeds`, `tip`, `guards`, `seat_checks`,
`chain`), which have none there, take `AddressRequest`'s doc comments for
the same fields. The
`Default` is derived: `GuardRequest::default()` gives `min_lead` 30, the
clap default, and no other `MemberArgs` field has a `default_value`.
Section 3.6 *What a field holds* applies unchanged: a field holds what `mr`'s
parser hands the verb (`seeds` after `--seeds -` is read: one value, the
seeds joined by commas, `crates/mr-cli/src/common.rs:1033-1059`;
`seat_check` through `mr_codec::seatcheck::parse`; `kits_updated` as 16 hex
digits in either case), and a request outside what the parser admits has no
defined outcome. `compromised` is kept (it is a `MemberArgs` field): without
`--for-spend` it always refuses (`crates/mr-cli/src/member.rs:121-123`).

**The value** (in `crates/mr-codec/src/app/member.rs`; re-exported by
`api`):

```rust
/// A BIP 388 wallet policy for registration on a signer: the template and
/// the key information vector `Bip388Policy::for_registration` gave, as
/// `mr member --as policy` prints them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationPolicy {
    /// The wallet descriptor template: the `policy template: ` line's text.
    pub desc_template: String,
    /// The key information vector, `@0` first: the `policy key @<i>: `
    /// lines' texts, in order.
    pub keys_info: Vec<String>,
}
```

The value is `Some` exactly when the result is `Ok`; then the code is 0,
`desc_template` is the text after `policy template: ` on stdout, and
`keys_info[i]` the text after `policy key @<i>: ` (each line printed by
`crates/mr-cli/src/member.rs:572-575`, `Ok` arm of `for_registration` at
`crates/mr-cli/src/member.rs:518-519`). The hardened step is written `'`, as
`mr` prints it (BIP 388 L185: "zero or more <tt>/NUM'</tt> or <tt>/NUM</tt>
path elements"). On `Err` the value is `None`.

**The move.** `member`'s run moves from `mr-cli` to `mr-codec`, as
`address`'s did (section 4.1):

1. New module `crates/mr-codec/src/app/member.rs` (`pub mod member;` in
   `crates/mr-codec/src/app/mod.rs`, after `pub mod keys;`). It holds:
   `RegistrationPolicy`; `pub enum MemberForm { Descriptor, Md1, Policy }`
   (`#[derive(Clone, Copy, Debug, PartialEq, Eq)]`, no clap); and `member.rs`'s
   `run` (`crates/mr-cli/src/member.rs:90-758`) with every private item
   below it (`SEEDS_NOTE`, `consent_flags`, `md_lines`, `md_command`,
   `seat_directives`, `directive_texts`, `quoted_keys`, `key_map_of_shape`,
   and the `#[cfg(test)] mod tests` with its two tests, names unchanged).
   `run`'s signature becomes
   `pub fn run(a: &MemberRequest, form: MemberForm, for_spend: bool, network: Network, r: &mut Report) -> Result<(u8, Option<RegistrationPolicy>), Failure>`.
2. The moved text changes only as follows: `a: &MemberArgs` reads
   `a: &MemberRequest` (in `run` and `consent_flags`); `a.form` reads `form`
   and `Form::` reads `MemberForm::`; `a.for_spend` reads `for_spend`;
   `a.keys.request()` (`crates/mr-cli/src/member.rs:114`) reads `a.keys`, as
   `crates/mr-codec/src/app/address.rs:24` passes it, and `a.seeds.count()`
   (`crates/mr-cli/src/member.rs:609`) reads `a.seeds.view().count()` (the
   request types have no `request` and no `count`);
   `crate::common::`, `crate::seat::`, `crate::handout::`, `crate::keys::`
   and `crate::exit_codes::` read `crate::app::common::`, `crate::app::seat::`,
   `crate::app::handout::`, `crate::app::keys::` and `crate::app::exit_codes::`
   (each already re-exported by its `mr-cli` twin, so no item moves with
   them); `use` lines follow; the `Ok` arm of `policy.for_registration()`
   also sets the value, `Some(RegistrationPolicy { desc_template:
   t.to_owned(), keys_info: k.to_vec() })`, and the `--for-spend`
   display-only arm and every other form leave it `None`; the last line
   returns `Ok((crate::app::exit_codes::SUCCESS, value))`. No printed text,
   order of checks or exit code changes.
3. `crates/mr-cli/src/member.rs` keeps its module doc, `Form` (its doc
   comments are `--help` text) and `MemberArgs` unchanged, and gains, as
   `address.rs` has them (`crates/mr-cli/src/address.rs:74-128`):
   `impl MemberArgs { pub fn take_request(&mut self) -> MemberRequest }`,
   which moves the 15 fields (`take`, the groups through their own
   `take_request`) and leaves `form` and `for_spend`; and
   `pub fn run_args(a: &mut MemberArgs, network: Network, r: &mut Report) -> Result<u8, Failure>`:
   with `form` `Form::Policy` and `for_spend` false it calls
   `mr_codec::api::member_policy(a.take_request(), network, &mut crate::terminal::TerminalIo::default())`,
   sets `*r = o.report` and returns `o.result.map(|(code, _)| code)`;
   otherwise it calls `mr_codec::app::member::run(&a.take_request(), form, for_spend, network, r)`
   with `form` mapped one-to-one (`Form::Descriptor` to
   `MemberForm::Descriptor`, and so on) and returns the code.
   `crates/mr-cli/src/lib.rs:177` becomes
   `Command::Member(mut a) => member::run_args(&mut a, cli.network, r),`.
4. `api::member_policy`'s body: `lower(&mut req.kits_updated);`, `let _ = io;`,
   a fresh `Report`, `crate::app::member::run(&req, MemberForm::Policy, false,
   network, &mut report)`, then `finish(report, Ok(code), value)` on `Ok((code,
   value))` and `finish(report, Err(f), None)` on `Err(f)`
   (`crates/mr-codec/src/api.rs:218`: a usage failure drops the usage-quiet
   trailer lines, as `main` does).

`mr member`'s flags, `--help` and printed text do not change, so the
toolkit manual and `ci/toolkit-manual.rev` do not change.

**Equivalence.** For the same inputs, `api::member_policy`'s `code()`,
`stdout()` and `stderr()` are the exit code and the stdout and stderr bytes
of `mr --network <network> member <the request's flags> --as policy`, with
three kinds of text excepted, each set by `mr`'s `main` from the command
line and never by a library caller (section 2.4): a text that reads
`min_lead_given()` (the library reads `false`: `--min-lead` not typed; it
appears only in `current::within_scan_refusal`'s "(the default)" tail,
`crates/mr-codec/src/current.rs:107-114`, reached from a deadline refusal on a
slot whose epochs within the heir's scan all fall short,
`crates/mr-codec/src/handout.rs:229-286`) and a text that reads
`rerun_form()` (the library reads `Bare`: `RERUN_NAMES_TIP` unset,
`crates/mr-codec/src/app/common.rs:462-470`; the coin-type and network
reruns name no tip); and a `--seat-check` usage error's position
(`SEAT_CHECK_POSITIONS`, section 2.4: the call names the value by its index
among the seat checks, `mr` by its position on the command line). Where `mr` reads seeds from stdin, its stderr starts
with the prompt line `main` prints (`crates/mr-cli/src/common.rs:1012`, then
one space and a newline), which the call does not print; the rest is equal.
The rows below hold this byte for byte on runs that print neither excepted
text.

**Refusals.** The call adds no refusal and drops none: every refusal is
`mr member --as policy`'s, with its code and text (`Failure`'s `code` and
`message`, `stderr()`'s last line `mr: <message>`). The ones a wallet meets,
each a row below:

| Case | Code | `mr:` line (at `da1115c1`) | Row |
|---|---|---|---|
| no keys and no seeds on a card that does not key every seat | 2 | `mr: member needs the keys: --keys MK1_PLATES or --seeds -` (`crates/mr-cli/src/member.rs:114-118`) | `api_member_policy_needs_keys` |
| `compromised` | 8 | `mr: ` and `handout::COMPROMISED_MEMBER` (`crates/mr-codec/src/handout.rs:874`) | `api_member_policy_refuses_compromised` |
| a record given as a key (records confirm a seat; only a seed or a plate fills one) | 2 | begins `mr: seat @0, letter B: no seed and no plate given (record 1 at its path confirms a seat a seed fills, and never supplies its key here): ` | `api_member_policy_refuses_records` |
| a deadline closer than `guards.min_lead` days to the tip | 8 | `mr: deadline: <deadline>: closer than --min-lead to the tip`, then the guardrail's lines and `deadline_current_line`'s (`crates/mr-cli/src/member.rs:238-264`) | `api_member_policy_refuses_deadline_within_min_lead`, `api_parity_member_policy_deadline_refused` |
| a later card without `kits_updated` | 8 | begins `mr: every kit must hold the card with digest <digest> before an address is taken from it` | `api_member_policy_kits_updated_either_case` |

A plate nothing ties (no `seat_checks`) is refused too (measured:
`mr: seat @0: filled by plate 1, but nothing on this card ties this key to
this wallet: …`); a wallet that holds a Mint's records passes
`api::record_plates`' plates and the Mint's `--seat-check` values (row
`api_member_policy_from_record_plates`).

**The wallet's call (rw C9-6 item 3, ruled I-R2-4).** `MemberRequest {
card, keys, seat_checks, shape: k (None for 0), epoch: e, slot: 0, tip:
TipRequest { height, time, accept_tip: false }, guards: GuardRequest {
min_lead: 180, ..Default::default() }, ..Default::default() }`: every guard
consent (`open_slot`, `accept_clamped`, `reorder_slot`, `lockup_slot`,
`lockup_no_window`, `accept_deadline`, `beyond_horizon`) false. This
section adds nothing for it: the guards are the request's, applied as
`mr member` applies its flags (`a.guards.lead()` and `a.guards.consents()`,
`crates/mr-cli/src/member.rs:224-235`). With `min_lead` 180 an epoch whose
first deadline is under 180 days and over 30 days from the tip is refused
(code 8, value `None`); at `min_lead` 30 the same epoch gives the policy.

**Fixtures** (signet; the rw Mint card and keys of
`crates/mr-codec/tests/api_record_plates.rs`, mr-gui's owner-heir preset
Mint; `D_CARD`, `A_CARD`, `A_SEEDS` and `D_THEN_A_SC` of
`crates/mr-codec/tests/api_first_epoch.rs`, verbatim):

```text
fixture-arg: GCARD = mr1ppgqs30yd2rzqqgl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkjra00f9wjrukv
fixture-arg: REC0 = @0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ
fixture-arg: REC1 = @1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn
fixture-arg: PLATE0 = @0=mk1ppftf6pqpjdx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7sunj7vf7rlrrece3ewtw3r0 mk1ppftf6ppqnymu87dk285xpcr597g4eyzh29tyvrw9ejqgqhkrlw43s0dmzrjhavp078mwhgwft5545atav44dek2qrxugr48k
fixture-arg: PLATE1 = @1=mk1ppys35pqp3wn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7j2jq4ujh5zq5mwuqjcx7faql mk1ppys35ppc2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv3jgg6wf52zy0s8apt506v4d
fixture-arg: GSC0 = d4b55973d663a7a1:@0=sc:8c9f-1fd4-c9cf-b12d-3f25-c97f-8c2e-fde1
fixture-arg: GSC1 = d4b55973d663a7a1:@1=sc:a63b-8905-6a60-0b1a-aad8-f6b0-3712-bd7f
fixture-arg: DCARD = mr1prf6kw7u4gfyf6kugsqgqgyqpqpprl6hkvspqggqpsgvzzshsjdx5fvq46wyrwchytumlzqlq9dy
fixture-arg: ACARD = mr1ppgpq30yd2rzsggl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkg9yptw4vm6mac
fixture-arg: DSC0 = c652bf2f42c56497:@0=sc:4261-1bb3-cdc1-1dd1-078b-deab-496c-c3c5
fixture-arg: DSC1 = c652bf2f42c56497:@1=sc:9096-a545-746d-59e9-7fd0-bdf9-7ac5-285e
fixture-arg: ASC0 = eacef72a84913ab7:@0=sc:46f3-3e69-f0e6-098d-fb2b-0d32-6683-d4a5
fixture-arg: ASC1 = eacef72a84913ab7:@1=sc:01ed-9fb1-c905-eada-ea53-0d3e-4620-a428
fixture-stdin: ASEEDS = bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon|zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra|
```

(`fixture-stdin`: the lines, `|` a newline, ending with the empty line;
in a request, `seeds.seeds` is `[A_SEEDS]`, the two seeds joined by one
comma.) The tips: T1 = (324,700, 1,790,985,704), section 8.2's; T2 =
(1,245,000, 2,343,165,704), T1 moved on 920,300 blocks of 600 s, about 104
days before the deadline height 1,260,000; T3 = (330,000, 1,794,268,800),
section 3.10's chain tip.

The value `V1` (GCARD at epoch 0, slot 0):

```text
value: V1.desc_template = wsh(or_d(pk(@0/<0;1>/*),and_v(v:pkh(@1/<0;1>/*),after(1260000))))
value: V1.keys_info[0] = [9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ
value: V1.keys_info[1] = [5d388376/270028'/1'/1']tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn
```

What `mr` prints for each row's inputs at the base (run by the gate):

```text
row: cli_value
cmd: mr --network signet member GCARD --keys PLATE0 PLATE1 --seat-check GSC0 --seat-check GSC1 --epoch 0 --slot 0 --height 324700 --time 1790985704 --min-lead 180 --as policy
exit: 0
stdout-has: policy (for registration on a signer holding one of seats @0, @1):
stdout-has: policy template: wsh(or_d(pk(@0/<0;1>/*),and_v(v:pkh(@1/<0;1>/*),after(1260000))))
stdout-has: policy key @0: [9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ
stdout-has: policy key @1: [5d388376/270028'/1'/1']tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn

row: cli_deadline_180
cmd: mr --network signet member GCARD --keys PLATE0 PLATE1 --seat-check GSC0 --seat-check GSC1 --epoch 0 --slot 0 --height 1245000 --time 2343165704 --min-lead 180 --as policy
exit: 8
stdout-is-empty
stderr-is: this set may have addenda: 16 slots of room are free; an addendum card, if one exists, names set d4b55973d663a7a1; keep every card of this set together in every kit and give each to `mr` with `--card`
stderr-is: mr: deadline: height 1,260,000 (estimated between 2044-07-09 and 2044-07-20): closer than --min-lead to the tip
stderr-is: to spend from this member rather than hand it out, run `mr member` with `--for-spend`, which skips this guardrail
stderr-is: why: a deadline already past or this close protects nothing
stderr-is: override: --accept-deadline
stderr-is: to hand out a member of this slot, take its epoch from `mr current mr1ppgqs30yd2rzqqgl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkjra00f9wjrukv --network signet --height 1245000 --time 2343165704 --lead L --slot 0 --min-lead 180`

row: cli_deadline_30
cmd: mr --network signet member GCARD --keys PLATE0 PLATE1 --seat-check GSC0 --seat-check GSC1 --epoch 0 --slot 0 --height 1245000 --time 2343165704 --min-lead 30 --as policy
exit: 0
stdout-has: policy template: wsh(or_d(pk(@0/<0;1>/*),and_v(v:pkh(@1/<0;1>/*),after(1260000))))
stdout-has: slot 0 at epoch 0: deadline height 1,260,000 (estimated between 2044-07-09 and 2044-07-20)

row: cli_records
cmd: mr --network signet member GCARD --keys REC0 REC1 --seat-check GSC0 --seat-check GSC1 --epoch 0 --slot 0 --height 324700 --time 1790985704 --min-lead 180 --as policy
exit: 2
stdout-is-empty
stderr-starts: mr: seat @0, letter B: no seed and no plate given (record 1 at its path confirms a seat a seed fills, and never supplies its key here): 

row: cli_untied_plates
cmd: mr --network signet member GCARD --keys PLATE0 PLATE1 --epoch 0 --slot 0 --height 324700 --time 1790985704 --min-lead 180 --as policy
exit: 2
stdout-is-empty
stderr-starts: mr: seat @0: filled by plate 1, but nothing on this card ties this key to this wallet: 

row: cli_compromised
cmd: mr --network signet member GCARD --keys PLATE0 PLATE1 --seat-check GSC0 --seat-check GSC1 --epoch 0 --slot 0 --height 324700 --time 1790985704 --min-lead 180 --as policy --compromised
exit: 8
stdout-is-empty
stderr-has: mr: this card is compromised: its members are sources to sweep, never wallets to register or fund; §7a: to sweep one, rerun with `--for-spend`

row: cli_needs_keys
cmd: mr --network signet member GCARD --epoch 0 --slot 0 --height 324700 --time 1790985704 --min-lead 180 --as policy
exit: 2
stdout-is-empty
stderr-has: mr: member needs the keys: --keys MK1_PLATES or --seeds -

row: cli_kits_updated_upper
cmd: mr member DCARD --card ACARD --kits-updated F17E7FB74E4B5DEB --seeds - --network signet --epoch 0 --slot 0 --height 330000 --time 1794268800 --min-lead 180 --as policy --seat-check DSC0 --seat-check DSC1 --seat-check ASC0 --seat-check ASC1
stdin: ASEEDS
exit: 0
stdout-has: policy template: wsh(multi(2,@0/<34;35>/*,@1/<34;35>/*))
stdout-has: policy key @0: [9a6a2580/270028'/1'/0']tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ
stdout-has: policy key @1: [5d388376/270028'/1'/1']tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn

row: cli_kits_updated_none
cmd: mr member DCARD --card ACARD --seeds - --network signet --epoch 0 --slot 0 --height 330000 --time 1794268800 --min-lead 180 --as policy --seat-check DSC0 --seat-check DSC1 --seat-check ASC0 --seat-check ASC1
stdin: ASEEDS
exit: 8
stdout-is-empty
stderr-starts: mr: every kit must hold the card with digest f17e7fb74e4b5deb before an address is taken from it: 
```

(`stdout-has`/`stderr-has`: a whole line of that stream; `stderr-is`: the
stream is exactly these lines, in order; `stderr-starts`: the stream's
one line that begins `mr: ` begins with the text; `stdout-is-empty`: no byte on stdout.
The gate drops the seeds prompt line before it compares stderr, as
`crates/mr-cli/tests/seeds_stdin/mod.rs` does.)

The code the rows rest on (checked by the gate at `da1115c1`):

```text
quote: crates/mr-cli/src/member.rs:90 = pub fn run(a: &MemberArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
quote: crates/mr-cli/src/member.rs:462 = Form::Policy => {
quote: crates/mr-cli/src/member.rs:518 = let (template, keys_info, head) = match policy.for_registration() {
quote: crates/mr-cli/src/member.rs:572 = output.push(format!("policy template: {template}"));
quote: crates/mr-cli/src/member.rs:574 = output.push(format!("policy key @{i}: {k}"));
quote: crates/mr-cli/src/member.rs:229 = a.guards.lead(),
quote: crates/mr-cli/src/member.rs:114 = if seat::no_keys(&a.keys.request(), &a.seeds.view())
quote: crates/mr-cli/src/member.rs:609 = let n_seeds = a.seeds.count();
quote: crates/mr-codec/src/app/address.rs:24 = if seat::no_keys(&a.keys, &a.seeds.view()) {
quote: crates/mr-cli/src/member.rs:232 = &a.guards.consents(),
quote: crates/mr-cli/src/member.rs:258 = crate::common::min_lead_given(),
quote: crates/mr-cli/src/member.rs:758 = Ok(crate::exit_codes::SUCCESS)
quote: crates/mr-cli/src/lib.rs:177 = Command::Member(a) => member::run(&a, cli.network, r),
quote: crates/mr-cli/src/address.rs:120 = pub fn run_args(a: &mut AddressArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
quote: crates/mr-codec/src/render.rs:405 = pub fn for_registration(&self) -> Result<(&str, &[String]), Error> {
quote: crates/mr-codec/src/seating.rs:1373 = pub fn bip388_policy_shape(
quote: crates/mr-codec/src/api.rs:218 = fn finish<T>(mut report: Report, result: Result<u8, Failure>, value: T) -> Outcome<T> {
quote: crates/mr-codec/src/api.rs:345 = pub fn first_receivable_epoch(
quote: crates/mr-codec/src/handout.rs:874 = pub const COMPROMISED_MEMBER: &str =
quote: crates/mr-codec/src/current.rs:109 = if given { "" } else { " (the default)" },
quote: crates/mr-codec/src/app/common.rs:478 = pub fn min_lead_given() -> bool {
quote: crates/mr-codec/src/app/common.rs:464 = pub fn rerun_form() -> mr_codec::plates::Rerun {
quote: crates/mr-cli/src/common.rs:1012 = pub const SEEDS_PROMPT: &str =
exists: crates/mr-codec/src/app/request.rs :: ^pub struct AddressRequest \{$
exists: crates/mr-codec/src/app/request.rs :: ^pub struct GuardRequest \{$
exists: crates/mr-codec/src/app/request.rs :: ^pub struct SeedRequest \{$
exists: crates/mr-codec/src/app/seat.rs :: ^    pub fn read_for\(&self, card: &Card, r: &mut Report\)
exists: crates/mr-codec/src/app/handout.rs :: ^    pub fn consents\(&self\) -> Consents \{$
exists: crates/mr-codec/src/api.rs :: ^pub fn record_plates\($
exists: crates/mr-codec/src/api.rs :: ^fn lower\(v: &mut Option<String>\) \{$
exists: crates/mr-cli/src/address.rs :: ^    pub fn take_request\(&mut self\) -> AddressRequest \{$
exists: crates/mr-cli/src/terminal.rs :: ^pub struct TerminalIo
exists: crates/mr-cli/tests/seeds_stdin/mod.rs :: ^pub const PROMPT_LINE: &str =
absent: crates/mr-codec/src/app/mod.rs :: ^pub mod member;$
absent: crates/mr-codec/src/api.rs :: member_policy
```

**Rows.** Codec rows in `crates/mr-codec/tests/api_member_policy.rs` (new;
a `#[path] mod api_member_policy;` line in `crates/mr-codec/tests/all.rs`
before `api_record_plates`, the file's alphabetical order), each on a thread of `STACK_BYTES` with a
`ScriptedIo::new("")` whose stderr stays empty, network `Signet`. `R1` is
the request `card: [GCARD]`, `keys.keys: [PLATE0, PLATE1]`,
`seat_checks: [GSC0, GSC1]` (through `seatcheck::parse`), `epoch: 0`,
`slot: 0`, `tip: T1` (`accept_tip: false`), `guards.min_lead: 180`, every
other field default. Parity rows in `crates/mr-cli/tests/api_parity.rs`
assert section 8.2's equalities (exit code, stdout bytes, stderr bytes,
here `mr`'s stderr equal to `outcome.stderr()`, the call printing nothing
at once). Filter: `'test(/(^|::)api_(member_policy|parity_member_policy)(_|$)/)'`,
**16** rows.

| Row | File | RED (expected output) | GREEN |
|---|---|---|---|
| `api_member_policy_registration_value` | codec | the test binary does not compile: ``error[E0432]: unresolved imports `mr_codec::api::MemberRequest`, `mr_codec::api::RegistrationPolicy` `` and ``error[E0425]: cannot find function `member_policy` in module `api` `` (measured at `da1115c1` with this row's imports and call) | `R1`: `code()` 0; the value `Some(V1)`; `stdout()` has the whole lines `policy template: ` + `V1.desc_template` and `policy key @<i>: ` + `V1.keys_info[i]`, i = 0, 1 |
| `api_member_policy_from_record_plates` | codec | the same | `R1` with `keys.keys` = `api::record_plates([GCARD], [REC0, REC1], Signet)`'s value: `code()` 0, the value `Some(V1)` |
| `api_member_policy_refuses_records` | codec | the same | `R1` with `keys.keys: [REC0, REC1]`: `code()` 2, value `None`, `stdout()` empty, the failure's message begins `seat @0, letter B: no seed and no plate given (record 1 at its path confirms a seat a seed fills, and never supplies its key here): ` |
| `api_member_policy_refuses_deadline_within_min_lead` | codec | the same | `R1` at `tip: T2`: `code()` 8, value `None`, `stdout()` empty, `stderr()` exactly row `cli_deadline_180`'s six `stderr-is` lines, each ended by a newline; the same request with `guards.min_lead: 30`: `code()` 0, value `Some(V1)` |
| `api_member_policy_refuses_compromised` | codec | the same | `R1` with `compromised: true`: `code()` 8, value `None`, `stdout()` empty, the failure's message equal to `mr_codec::handout::COMPROMISED_MEMBER` |
| `api_member_policy_needs_keys` | codec | the same | `R1` with no keys and no seat checks: `code()` 2, value `None`, `stdout()` empty, the failure's message `member needs the keys: --keys MK1_PLATES or --seeds -` |
| `api_member_policy_kits_updated_either_case` | codec | the same | `card: D_CARD`, `chain.card: [A_CARD]`, `seeds.seeds: [A_SEEDS]`, `seat_checks: D_THEN_A_SC`, `tip: T3`, `guards.min_lead: 180`, epoch 0, slot 0: with `kits_updated` `Some("F17E7FB74E4B5DEB")` and `Some("f17e7fb74e4b5deb")` each `code()` 0 with equal `stdout()`, equal `stderr()` and the value `Some(RegistrationPolicy { desc_template: "wsh(multi(2,@0/<34;35>/*,@1/<34;35>/*))", keys_info: V1.keys_info })`; with `None`, `code()` 8, value `None`, the failure's message begins `every kit must hold the card with digest f17e7fb74e4b5deb before an address is taken from it: ` |
| `api_parity_member_policy` | parity | the same (the `mr-cli` test binary) | row `cli_value`'s argv, no stdin, against `R1`: exit 0 both; the three equalities; value `Some(V1)` |
| `api_parity_member_policy_deadline_refused` | parity | the same | row `cli_deadline_180`'s argv against `R1` at `tip: T2`: exit 8 both; the three equalities; value `None` |
| `api_member_policy_shape_one_matches_cli` | `fi4_shapes.rs` | the same | `member(Some(1), j4_card(), &["--as", "policy"])` (that file's helper: tip `TIP`, seeds B and D, network testnet) against the request `card: j4_card()`, `shape: Some(1)`, `epoch: 0`, `slot: 0`, `tip` (1,000,000, 1,900,000,000), `seeds.seeds: [<seed B's words>,<seed D's words>]` (`seeds_bd()`'s value), guards default, network `Testnet`: exit 0 both; `mr`'s stdout equals `stdout()`; `mr`'s stderr (the harness drops the prompt line) equals `stderr()`; the value's `desc_template` is `wsh(or_d(pk(@0/<2;3>/*),or_i(and_v(v:pkh(@1/<2;3>/*),older(52560)),pk(@2/<2;3>/*))))` and its three `keys_info` are the run's `policy key @0:` to `@2:` texts |
| `api_member_policy_refuses_beyond_horizon` | codec | the same | `R1` with `epoch: 1`: `code()` 8, value `None`, `stdout()` empty, the message begins `epoch 1 is beyond the heir's default scan: ` |
| `api_parity_member_policy_refuses_open_slot` | parity | the same | fj3 fixture RVR (`m_rvr("keep open", "", &[])`, testnet, tip `TIP`, seeds B, C, F) at `--shape 1 --epoch 1 --slot 1` with `accept_deadline` true: exit 8 both; the three equalities; the value `None`; stderr holds `the @1 path opens within the short-delay threshold of the deposit` |
| `api_parity_member_policy_refuses_accept_clamped` | parity | the same | RVR `"keep shift:-30"` (created with `--accept-deadline`) at the same place with `open_slot` and `accept_deadline` true: exit 8 both; the equalities; the value `None`; stderr holds `the @1 path has a lock clamped at its minimum` |
| `api_parity_member_policy_refuses_reorder_slot` | parity | the same | RVR `"off keep"` (created with `--reorder-slot --lockup-slot`) at the same place with `lockup_slot` true: exit 8 both; the equalities; the value `None`; stderr holds `the row removes every path opening before the @1 path at slot 0` |
| `api_parity_member_policy_refuses_lockup_slot` | parity | the same | the same card with `reorder_slot` true: exit 8 both; the equalities; the value `None`; stderr holds `the @1 path is estimated to open between` |
| `api_parity_member_policy_refuses_lockup_no_window` | parity | the same | RVR `"add-deadline-height:0 keep"` (created with `--lockup-slot --lockup-no-window --reorder-slot`) at the same place with `lockup_slot` and `reorder_slot` true: exit 8 both; the equalities; the value `None`; stderr holds `does not open --min-lead before the @1 path for a deposit at the tip` |

The RED of every row is one compile failure of its test binary (the rows
cannot run before `member_policy`, `MemberRequest` and `RegistrationPolicy`
exist); the build sees it, then GREEN.

Plants (each run against the build; each named row must fail):
- the call passes `for_spend` true: `_refuses_deadline_within_min_lead`
  (it skips the deadline guardrail) and `_refuses_compromised` fail;
- the call uses `GuardRequest::default()` in place of `req.guards`:
  `_refuses_deadline_within_min_lead` fails (code 0 at `min_lead` 30);
- the value is never set (left `None` on the `Ok` arm), or its
  `keys_info` reversed: `_registration_value` fails (`Some(V1)` expected);
- `kits_updated` not lower-cased: `_kits_updated_either_case` fails (code 1
  on the upper case);
- `run_args` drops the report (`*r` not set): every `mr member --as policy`
  test of the existing suite and `api_parity_member_policy` fail;
- the shape passed as `None`: `_shape_one_matches_cli` fails (shape 0's
  two-key template);
- the call sets one consent true (`req.guards.<consent> = true` in
  `member_policy`), one plant per consent: `open_slot` makes
  `api_parity_member_policy_refuses_open_slot` fail, `accept_clamped` makes
  `_refuses_accept_clamped` fail, `reorder_slot` makes `_refuses_reorder_slot`
  fail, `lockup_slot` makes `_refuses_lockup_slot` fail, `lockup_no_window`
  makes `_refuses_lockup_no_window` fail, `beyond_horizon` makes
  `api_member_policy_refuses_beyond_horizon` fail, and `accept_deadline`
  makes `_refuses_deadline_within_min_lead` and
  `api_parity_member_policy_deadline_refused` fail; each of the six new
  rows is the only row that fails on its plant;
- the record-input refusal removed (a record read as a key):
  `_refuses_records` fails.

**Tests that change.** None. Every existing `mr member` test and golden
(`crates/mr-cli/tests/m11_member.rs`, `m11_golden.rs`, `fi4_shapes.rs` and
the rest that run `member`) passes unchanged, and no snapshot is
re-blessed: the move changes no printed byte. The two unit tests of
`member.rs` move with it, names unchanged.

**What this section does not decide.** The wallet's inputs: rw C9-6 item 3
names "its keys (`finish_source.keys`)"; for a Mint made from records those
are refused (row `api_member_policy_refuses_records`), and the inputs that
work are `api::record_plates`' plates with the Mint's seat checks (row
`api_member_policy_from_record_plates`). Which the wallet passes is rw's
spec (coordinator report `agent-reports/spec-mr-api-member-policy.md`,
STOP-1).

### 3.13 Input weights (`api::input_weights`)

**Status.** Built. The names and the shape below are proposed.
Rows in `crates/mr-codec/tests/api_input_weights.rs`.

**Why.** Bitcoin Core cannot size an input it has no solving data for, a taproot script path above all, so a caller
that funds a spend from a member must give each input's weight, and a figure that is too small pays too little fee.

**The call** (in `crates/mr-codec/src/api.rs`, after `record_plates`):

```rust
pub struct InputWeight {
    pub path: crate::paths::Path,
    pub weight_wu: u64,
}

pub fn input_weights(
    card: Vec<String>,
    shape: Option<usize>,
    epoch: u64,
    slot: usize,
    network: Network,
) -> Result<Vec<InputWeight>, Failure>;
```

One entry per spending path of member (`epoch`, `slot`), in the order `mr member` lists them, its keys by card seat.
`weight_wu` is the whole input: outpoint, sequence, scriptSig and witness, the value Core's `inputs[].weight` takes
("The maximum weight for this input, including the weight of the outpoint and sequence number"). It is the largest a
standard signature gives: a Schnorr signature 65 bytes, its sighash byte included (BIP 341), one more than the figure
`mr member` prints; an ECDSA signature 72 bytes (low S); for a `thresh` the largest set of signatures. An input without a
witness (`pkh`, `sh(multi)`, `sh(sortedmulti)`) has 1 WU for the empty witness's item count, which a transaction with a
witness at another input carries (BIP 144) and Core counts always (`GetTransactionInputWeight`), so its figure is 1 more
than `mr member`'s (errata E138). The caller picks the path it signs by, or the largest entry.

**The judge.** `m14_regtest_input_weights` (`scripts/regtest-spend/run.sh`) draws random members and paths, signs an
input of each with Bitcoin Core or rust-bitcoin, has Core accept the spend, and compares: the figure is never below the
input's weight. It is above it by the bytes that the signatures made are shorter than the largest, 1 WU a byte in a
witness and 4 in a scriptSig, and at a `thresh` by what the set signed weighs less than the path's largest.

The call takes no key and no seed, prints nothing and hands nothing out, so no guardrail runs. It refuses what `mr
member --for-spend` refuses of the card, the shape and the member. `mr`'s printed text does not change. It runs on a
caller thread of at least `par::STACK_BYTES` (section 2.5).

## 4. `mr` rebuilt on the API

### 4.1 The twins

Each clap struct of section 3.6 stays in `mr-cli` with its attributes and
doc comments untouched (they are `mr --help`). B1 adds to each one new
`impl` block, `cli_stub.rs`'s block for it (`impl crate::<file>::<XArgs> {`
… `}`) copied verbatim, placed right after the struct's closing `}` (before
any existing `impl` block of it), with a blank line before it:

- `pub fn take_request(&mut self) -> XRequest`, all ten: an exhaustive
  destructuring `let XArgs { f1, f2, … } = self;` (no `..`) and
  `XRequest { f1: take(f1), …, nested: nested.take_request() }`
  (`std::mem::take`: the secrets moved, never copied). For `ExportArgs`,
  less the stub's `ChildArg` conversion: its two lines (the `// The stub
  has its own ChildArg …` comment and the `child: take(child).into_iter()…`
  line) become `child: take(child),` (the build's `ExportArgs::child` and
  `ExportRequest::child` hold the same `ChildArg`).
- `pub fn request(&self) -> XRequest` for `KeyArgs`, `SeatCheckArgs`,
  `TipArgs`, `GuardArgs` (public values: a copy). In `TipArgs::request` and
  `GuardArgs::request` each field is copied, `f: *f`, not `f.clone()` (all
  their fields are `Copy`; `clippy::clone_on_copy`); `KeyArgs::request` and
  `SeatCheckArgs::request` keep `.clone()`. (`cli_stub.rs` holds exactly
  this; `scripts/api-stub-check.sh` runs clippy on it.)
- `pub fn view(&self) -> SeedView<'_>` for `SeedArgs`.
- The wrappers: one per method that staying `mr-cli` code calls on a twin
  (`git grep` at the base finds exactly these): `TipArgs::tip`,
  `TipArgs::check` (`member.rs` L155, L156, L158; `current.rs` L159);
  `GuardArgs::lead`, `GuardArgs::consents` (`member.rs` L229, L232, L253,
  L675); `KeyArgs::read_for` (`member.rs` L318); `SeedArgs::read`,
  `SeedArgs::count` (`member.rs` L319, L599; and `main.rs`'s test
  `m11_fold_report_debug_redacted`, which calls `read`);
  `SeatCheckArgs::for_chain`, `SeatCheckArgs::for_card` (`member.rs` L332,
  L334). They go at the end of that new block, after a blank line, with
  exactly this text:

```rust
// in `impl crate::handout::TipArgs`, after its `request`:
    /// [`TipRequest::tip`] on this run's values.
    pub fn tip(&self) -> Tip {
        self.request().tip()
    }

    /// [`TipRequest::check`] on this run's values.
    pub fn check(
        &self,
        network: Network,
        refuse: bool,
        info: &mut Vec<String>,
        r: &mut Report,
    ) -> Result<Tip, Failure> {
        self.request().check(network, refuse, info, r)
    }

// in `impl crate::handout::GuardArgs`, after its `request`:
    /// [`GuardRequest::consents`] on this run's values.
    pub fn consents(&self) -> Consents {
        self.request().consents()
    }

    /// [`GuardRequest::lead`] on this run's values.
    pub fn lead(&self) -> Lead {
        self.request().lead()
    }

// in `impl crate::seat::KeyArgs`, after its `request`:
    /// [`KeyRequest::read_for`] on this run's values.
    pub fn read_for(&self, card: &Card, r: &mut Report) -> Result<Keys, Failure> {
        self.request().read_for(card, r)
    }

// in `impl crate::seat::SeedArgs`, after its `view`:
    /// [`SeedView::count`] on this run's seeds.
    pub fn count(&self) -> usize {
        self.view().count()
    }

    /// [`SeedView::read`] on this run's seeds.
    pub fn read(&self, r: &mut Report) -> Result<Option<SeedSet>, Failure> {
        self.view().read(r)
    }

// in `impl crate::seat::SeatCheckArgs`, after its `request`:
    /// [`SeatCheckRequest::for_chain`] on this run's values.
    pub fn for_chain(
        &self,
        cards: &[(String, usize)],
        leave_out: bool,
        r: &mut Report,
    ) -> Result<Vec<mr_codec::seatcheck::CardChecks>, Failure> {
        self.request().for_chain(cards, leave_out, r)
    }

    /// [`SeatCheckRequest::for_card`] on this run's values.
    pub fn for_card(
        &self,
        card: &Card,
        leave_out: bool,
        r: &mut Report,
    ) -> Result<mr_codec::seatcheck::CardChecks, Failure> {
        self.request().for_card(card, leave_out, r)
    }
```

Each file that gains a block also gains, after the last `use crate::…` line
of its first `use` group, the lines `use crate::request::{…};` and
`use std::mem::take;`, the `{…}` being: `create.rs` `CreateRequest`;
`verify.rs` `VerifyRequest`; `export.rs` `{ExportRequest, SeedRequest}`;
`address.rs` `AddressRequest`; `seat.rs`
`{KeyRequest, SeatCheckRequest, SeedRequest, SeedView}`; `handout.rs`
`{GuardRequest, TipRequest}`; `common.rs` `ChainRequest` (a single name
without braces). These also serve step 3's renamed moved code.

### 4.2 `TerminalIo` (`crates/mr-cli/src/terminal.rs`, B2)

The whole file, which `mod terminal;` in `main.rs` (name order, after
`mod seat;`) declares. (Errata E196 adds a private field `edge` and the
constructor `TerminalIo::reading`: `verify` and `child --check` use it, and
their `ask_secret` answers then lose the spaces at their ends as spec §18
item 2 step 6 (e) says. `TerminalIo::default()` stays as here. The library
strips nothing: another `Io` hands on the passphrase it means.)

```rust
//! `mr`'s `Io` (design/SPEC_mr_codec_api.md section 4.2): the terminal
//! prompts of `common.rs` and the writer of `out.rs`, unchanged.

use zeroize::Zeroizing;

use crate::common::Failure;
use crate::io::Io;

/// `mr`'s `Io`: the terminal prompts of `common.rs` and the writer of
/// `out.rs`, unchanged.
#[derive(Default)]
pub struct TerminalIo {
    /// The `--heir-file` plan `heir_file_check` made, which
    /// `heir_file_write` takes.
    heir: Option<crate::export::HeirPlan>,
}

impl Io for TerminalIo {
    fn ask(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        crate::common::ask(question)
    }

    fn ask_until_empty(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        crate::common::ask_until_empty(question)
    }

    fn ask_secret(&mut self, question: &str) -> Result<Option<Zeroizing<String>>, Failure> {
        crate::common::ask_secret(question)
    }

    fn stderr_line(&mut self, line: &str) {
        crate::out::Sink::stderr().line(format_args!("{line}"));
    }

    fn stdout_is_terminal(&self) -> bool {
        crate::out::stdout_is_terminal()
    }

    fn heir_file_check(&mut self, path: &std::path::Path) -> Result<(), Failure> {
        self.heir = Some(crate::export::heir_check(path)?);
        Ok(())
    }

    fn heir_file_write(&mut self, path: &std::path::Path, bytes: &[u8]) -> Result<bool, Failure> {
        let plan = self.heir.take().expect("checked with the path");
        crate::export::write_heir(path, plan, bytes).map_err(|e| match e {
            crate::export::HeirWriteError::Refused(m) => Failure::fail(m),
            crate::export::HeirWriteError::Io(e) => {
                Failure::fail(format!("cannot write the heir file (`--heir-file`): {e}"))
            }
        })
    }
}
```

B2 makes `HeirPlan`, `HeirWriteError`, `heir_check` and `write_heir`
`pub(crate)` (private at the base: `enum HeirPlan`, `enum HeirWriteError`,
`fn heir_check(`, `fn write_heir(` each gain `pub(crate) `); nothing else
about them changes.

### 4.3 The other `mr-cli` changes

- `main.rs`, `fn run`: `Command::Create(a) => create::run(&a, cli.network, r)`
  becomes `Command::Create(mut a) => create::run_args(&mut a, cli.network, r)`,
  and the same for `Verify`, `Export` and `Address`. `mod io;`, `mod
  request;` and `mod terminal;` are added in name order, `mod io;` and
  `mod request;` each with `#[allow(dead_code)]` on the line before (a
  binary reads none of `MintedCard`'s fields; P5 removes the two lines).
  `use common::{CardString, Failure, Report};`
  gains `ReportWrite` (B4). No other line of `main.rs` changes; its tests
  do not.
- `run_args` (B2, in each of the four verbs' files, right after the twin's
  new `impl` block, a blank line before it), until P5:

```rust
/// Runs `mr <verb>` on its parsed flags (design/SPEC_mr_codec_api.md section 4.3).
pub fn run_args(a: &mut XArgs, network: Network, r: &mut Report) -> Result<u8, Failure> {
    run(&a.take_request(), network, r, &mut crate::terminal::TerminalIo::default())
}
```

  (`<verb>` and `XArgs` the file's: `create`/`CreateArgs`,
  `verify`/`VerifyArgs`, `export`/`ExportArgs`, `address`/`AddressArgs`;
  `address.rs`'s, until B3, ends `run(&a.take_request(), network, r)`);
  from P5, its body is

```rust
    let o = mr_codec::api::<verb>(a.take_request(), network, &mut crate::terminal::TerminalIo::default());
    *r = o.report;
    o.result.map(|(code, _)| code)
```
  (`r` is the empty report `main` made; the API has already dropped the
  usage-quiet lines of a usage failure, so `main`'s own `drop_usage_quiet`
  finds none.)
- `upgrade.rs` L356 `let (ca, raw) = a.split();` becomes
  `let (mut ca, raw) = a.split();`, and L357 becomes
  `crate::create::run_upgrade(&ca.take_request(), &raw, network, r, &mut crate::terminal::TerminalIo::default())`.
- `member.rs` L114: `seat::no_keys(&a.keys, &a.seeds)` becomes
  `seat::no_keys(&a.keys.request(), &a.seeds.view())`.
- `root.rs` L130 and `child.rs` L136: `ask_root_passphrase(` becomes
  `ask_root_passphrase(&mut crate::terminal::TerminalIo::default(), `.
- `common.rs`: `Report::write` becomes `ReportWrite::write` (B4):

```rust
/// `Report::write`, which prints through `out.rs` and so stays in `mr`.
pub trait ReportWrite {
    /// Prints the report: every line of `Report::printed`, in its order. A
    /// closed pipe is not an error: printing to it stops, with no panic
    /// (n-5); any other stdout write error fails the run
    /// ([`crate::out::WRITE_ERROR`]; E45). The seed prints go to the
    /// seed-print channel; every other line is the verb's own text, printed
    /// as it is (`crate::out`; review M13a r5).
    fn write(&self);
}

impl ReportWrite for Report {
    fn write(&self) {
        let mut e = Sink::stderr();
        let mut o = Sink::stdout();
        for p in self.printed() {
            match p.stream {
                Stream::Stderr if p.seed_print => e.secret_line(&p.text),
                Stream::Stderr => e.line(format_args!("{}", p.text)),
                Stream::Stdout => o.line(format_args!("{}", p.text)),
            }
        }
    }
}
```

(`Sink::stdout()` made before the stderr lines rather than after them is
the same: making a `Sink` writes nothing.)

## 5. The build, in order

One implementer, in the worktree `/scratch/code/shibboleth/mr-build-codec-api`
on branch `build/mr-codec-api` from the merge of this spec (never under
`/tmp`). Every step below is its own commit, in this order, and each builds
and passes the gate of section 5.8 before the next starts. Commit messages
start with the step (`P3 B1: request types`). A step that cannot be done
exactly as written is a STOP (section 12).

Every command in this section runs on the pinned toolchain (section 5.8's
first paragraph). Each change commit (P2, B1 to B5, P5, P6) ends with
`cargo fmt --all` before the gate; C1 is made by its script (section 5.5).

**Finding a site.** Line numbers in P3 and P4 are at `f8f8b786`, and the
earlier steps move them (B1 alone adds about 1,200 lines). Find each site by
its quoted text, or by its enclosing item as `moves.tsv` names it; a quoted
text that is not found exactly once where the step says is the STOP, not a
line number that moved. A step that quotes no text names its site by item.
A quoted text is matched with all whitespace, line breaks included, removed
from both it and the source (rustfmt wraps long statements: B2 step 3's
`e.line(format_args!("{}", text::root_fingerprint_line(…)));` is ten lines
in `rootrun.rs`); found exactly once that way is found.

### 5.1 P0: baseline

1. Check that no commit after `f8f8b786` on `origin/master`, other than this
   spec's, touches `crates/` or `design/TRACE_mr_v0_1.md`
   (`git log --oneline f8f8b786..origin/master -- crates design/TRACE_mr_v0_1.md`
   lists only this spec's commits). Otherwise STOP: `moves.tsv` and every
   line number here are at `f8f8b786`.
2. `cargo build --offline --locked --manifest-path scripts/api-items/Cargo.toml --target-dir scripts/api-items/target`
   (needs `syn` 2.0.119 in the local cargo registry; a missing crate is a
   STOP), then `python3 scripts/api-moves.py --base f8f8b786 --check` and
   `python3 scripts/api-provenance.py --base f8f8b786 --check` pass
   (`moves.tsv: ok`, `provenance: ok`).
3. `git worktree add --detach /scratch/code/shibboleth/mr-api-baseline f8f8b786`;
   in it, on the pinned toolchain, `cargo build --locked -p mr-cli`. The
   baseline binary is
   `/scratch/code/shibboleth/mr-api-baseline/target/debug/mr`.
4. The gate (section 5.8) on the branch's first commit; an empty commit
   `P0: baseline` quotes its test counts.

### 5.2 P1: the golden corpus

1. `bash scripts/golden/run.sh /scratch/code/shibboleth/mr-api-baseline/target/debug/mr`
   at the P0 head. It prints `mr runs`, `compared`, `differ` (must be 0),
   `not compared` (each run listed with why) and `corpus digest`. At the
   base: `mr runs: 15548; compared: 15525; differ: 0; not compared: 23`.
2. Run it again: `differ: 0` and the same digest. (The digest covers the
   runs' outputs, which hold the checkout's paths, so it is the same for two
   runs in one checkout and differs from section 7's, which was taken in
   another.)
3. Commit `design/mr-codec-api/golden-P1.txt` holding both runs' printed
   lines verbatim (`P1: golden corpus baseline`).

From here, "byte-identical" means `scripts/golden/run.sh` against the
baseline binary prints `differ: 0`, with every test passing and `compared`
at least the count `golden-P1.txt` records (section 5.8).

### 5.3 P2: the source-scan helpers (MD-2)

Three tests pin the layout of `crates/mr-cli/src` (file names and counts),
which the moves change though nothing they guard does:
`m13a_fold_r4_single_writer_source_scan` (helper `sources()`,
`crates/mr-cli/tests/m13a_fold_r4.rs` L675-L700),
`m13a_fold_r5_single_writer_source_scan` (helper `sources()`,
`m13a_fold_r5.rs` L509-L534) and `m12_fold_usage_error_closed_list`
(helper `sources(dir)`, `m12_fold_e45.rs` L76-L99). One commit
(`P2: source scans read the app tree`) changes only those three helpers, so
that each returns, sorted by name, every `.rs` file of `crates/mr-cli/src`
and of `crates/mr-codec/src/app` (when it exists), a file of `app` named by
its path under `app/`, and two files of one name joined into one entry, the
CLI's text first. Every assertion stays as it is.

In both `sources()` helpers, the five lines from
`let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");`
to `out` (before the closing `}`) become:

```rust
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = Vec::new();
    for root in [manifest.join("src"), manifest.join("../mr-codec/src/app")] {
        if root.is_dir() {
            walk(&root, &root, &mut out);
        }
    }
    // design/SPEC_mr_codec_api.md P2: the code moved into `mr-codec`'s `app`
    // tree is scanned as the CLI file it came from.
    let mut joined: std::collections::BTreeMap<String, String> = Default::default();
    for (name, text) in out {
        joined.entry(name).or_default().push_str(&text);
    }
    joined.into_iter().collect()
```

and `m12_fold_e45.rs`'s `sources` becomes:

```rust
fn sources(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    // design/SPEC_mr_codec_api.md P2: the code moved into `mr-codec`'s `app`
    // tree is scanned as the CLI file it came from.
    for root in [dir.to_path_buf(), dir.join("../../mr-codec/src/app")] {
        if !root.is_dir() {
            continue;
        }
        let mut stack = vec![root.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let name = p
                        .strip_prefix(&root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    let text = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
                    out.push((name, text));
                }
            }
        }
    }
    let mut joined: std::collections::BTreeMap<String, String> = Default::default();
    for (name, text) in out {
        joined.entry(name).or_default().push_str(&text);
    }
    joined.into_iter().collect()
}
```

At P2 the `app` folder does not exist, so the three tests read what they
read today. (Checked by this spec's author: with exactly these texts at the
base, the three tests and `m13a_fold_r5_single_writer_scan_bites` pass and
`cargo fmt --all --check` is clean.) After the moves, their pinned counts
hold because the moved text keeps its patterns under its old file name;
any count that changes is a finding of that commit, a STOP.

### 5.4 P3: preparation inside `mr-cli` (change commits B1 to B5)

No B commit moves code between crates. Each keeps every test and the
golden corpus byte-identical, and each is one commit (a smaller one would
leave a new item unused, which `-D warnings` refuses in a binary).

**B1, request types.**
1. New file `crates/mr-cli/src/request.rs`: the stub's `app::request`
   module body (its lines less the module's 8-space indent), its three
   `use` lines replaced by `use crate::common::{Failure, Report};`,
   `use crate::export::ChildArg;` and
   `use mr_codec::seeds::{SeedOptions, SeedSet};`, under the two `//!`
   lines "The inputs of `create`, `verify`, `export` and `address`" /
   "(design/SPEC_mr_codec_api.md section 3.6)." and a blank line; in
   `main.rs`, `#[allow(dead_code)]` and `mod request;` between `mod repair;`
   and `mod root;` (section 4.3).
2. The new `impl` blocks on the twins, with their `use` lines (section 4.1).
3. The rename, only in the code lines (not comment lines) of the items
   `moves.tsv` sends to `app/`, by word: `CreateArgs` becomes
   `CreateRequest` (30 places), `VerifyArgs` becomes `VerifyRequest` (4),
   `ExportArgs` becomes `ExportRequest` (1), `AddressArgs` becomes
   `AddressRequest` (1); `SeedArgs` (4): the two parameters of
   `export.rs:language_flags` (`args: &SeedArgs`) and `spend_command`
   (`seed_args: &SeedArgs`) become `&SeedRequest`; the six moved `impl`
   blocks change their self type (`create.rs`'s `impl CreateArgs` at L335
   to `impl CreateRequest`; `seat.rs`'s `impl SeatCheckArgs` to
   `impl SeatCheckRequest`, `impl KeyArgs` to `impl KeyRequest`,
   `impl SeedArgs` to `impl SeedView<'_>`; `handout.rs`'s `impl TipArgs` to
   `impl TipRequest`, `impl GuardArgs` to `impl GuardRequest`), which is
   `SeatCheckArgs` (1), `KeyArgs` (1 of 2), `SeedArgs` (1 of 4), `TipArgs`
   (1) and `GuardArgs` (1); and `seat.rs:no_keys` becomes
   `pub fn no_keys(keys: &KeyRequest, seeds: &SeedView<'_>) -> bool` (body
   unchanged; the last `KeyArgs` and `SeedArgs`), whose two moved callers
   (`export.rs` L846, `address.rs` L78: `no_keys(&a.keys, &a.seeds)`) pass
   `&a.seeds.view()`. `verify/parentage.rs` L161's `CreateArgs::default()`
   is one of the 30 (its `min_lead` becomes 30, which nothing on the
   parentage path reads). The `use` lines of the files that move whole
   follow: `use super::{CreateArgs, …}` / `use super::CreateArgs;` becomes
   `CreateRequest` in `create/hotrun.rs`, `chainrun.rs`, `rootrun.rs`,
   `sibling.rs` and `seedrun.rs`; `verify/parentage.rs`'s
   `use super::VerifyArgs;` becomes `use super::VerifyRequest;`, and its
   `use crate::create::{CreateArgs, hotrun, sibling};` becomes
   `use crate::create::{hotrun, sibling};` and
   `use crate::request::CreateRequest;`. `main.rs` calls
   `run(&a.take_request(), cli.network, r)` with `Command::Create(mut a)`
   and so on, until B2. (The counts are a word count of each name over the
   moving items' code lines at the base, comments and strings excluded; a
   count that differs is a STOP.)
4. Five doc links follow their methods (rustdoc refuses them otherwise):
   in `seat.rs`, L122 `` [`SeatCheckArgs::resolve`] `` becomes
   `` [`SeatCheckRequest::resolve`] ``; L243, L258 and L273
   `` [`KeyArgs::read`] `` become `` [`KeyRequest::read`] ``; L317
   `` [`SeedArgs::read_mapped`] `` becomes `` [`SeedView::read_mapped`] ``.
   No other comment changes.
5. Two moved lines that R-PATH (section 6.3) would push past rustfmt's
   width are shortened now, so C1 moves them unchanged: `export.rs` L2028
   `crate::common::seating_card(&c.card, network)` becomes
   `seating_card(&c.card, network)`, and L24
   `use crate::common::{CardString, Failure, Report, read_card};` gains
   `seating_card` (`…, read_card, seating_card};`); `seat.rs` L149
   `Err(crate::common::seat_check_usage(p, reason))` becomes
   `Err(seat_check_usage(p, reason))`, and L17
   `use crate::common::{Failure, Report};` becomes
   `use crate::common::{Failure, Report, seat_check_usage};`.
6. `member.rs` L114, and `upgrade.rs` L356-L357 (section 4.3) without the
   `TerminalIo` argument, which B2 adds.
7. The wrappers (section 4.1).

Staying files name the items of `request.rs` (and, from B2, `io.rs`) only
through `use` lines (`use crate::request::CreateRequest;`), never by an
inline path, so C1's re-exports keep them resolving.

**B2, `Io`.**
1. New file `crates/mr-cli/src/io.rs`: the stub's `app::io` body (less the
   module's indent) less `MintedCard`, `WatchDescriptor`, the three
   `record_*` methods, `NO_HEIR_FILE` and `ScriptedIo` (B3 and P5 add
   them), its `use` lines replaced by `use crate::common::Failure;` and
   `use zeroize::Zeroizing;`, under the two `//!` lines "What a run asks of
   the program around it (design/SPEC_mr_codec_api.md" / "section 3.3)."
   and a blank line; in `main.rs`, `#[allow(dead_code)]` and `mod io;`
   between `mod handout;` and `mod keys;`.
2. The parameter `io: &mut dyn Io`, last, on `create.rs`'s `run`,
   `run_upgrade`, `run_mapped`, `run_numbered`; `create/rootrun.rs`'s
   `read_roots`; `create/hotrun.rs`'s `plan`, `plan_from_record`,
   `own_card_questions`, `finish`; `verify.rs`'s `run`, `run_parentage`;
   `verify/parentage.rs`'s `run`; `export.rs`'s `run` (not yet
   `address.rs`'s `run`, which would not use it: B3). `finish` then has
   eight parameters: `#[allow(clippy::too_many_arguments)]` goes on the
   line before `fn finish(`. Each caller passes its own `io`, last: the
   twelve calls the compiler reports (E0061): `run` and `run_upgrade` to
   `run_mapped`; `run_mapped` to `run_numbered`; `run_numbered` to
   `rootrun::read_roots` and `hotrun::plan`; `plan` to `plan_from_record`,
   `own_card_questions` and `finish`; `plan_from_record` to `finish`;
   `verify.rs`'s `run` to `run_parentage`; `run_parentage` to
   `parentage::run`; `parentage::run` to `hotrun::own_card_questions`.
   `export.rs`'s `exhaustive_size_warning` takes a third parameter
   `on_terminal: bool` instead (named so: a parameter `stdout_is_terminal`
   puts `,stdout` into `export.rs`, which
   `m13a_fold_r5_single_writer_source_scan` refuses); its caller
   (`exhaustive_size_warning(a.exhaustive, &r.out)`) passes
   `io.stdout_is_terminal()`, and its
   `let keep = if crate::out::stdout_is_terminal() {` becomes
   `let keep = if on_terminal {`.
3. Every call site of section 3.3's second column calls `io.<method>` in
   place of the free function: in `create/hotrun.rs` and
   `verify/parentage.rs` `ask(` and `ask_secret(` become `io.ask(` and
   `io.ask_secret(`; `create/rootrun.rs`'s `ask_until_empty(` becomes
   `io.ask_until_empty(`; `create.rs`'s
   `crate::out::Sink::stderr().line(format_args!(` (the "checking the slot
   table" line) becomes `io.stderr_line(&format!(`; in `rootrun.rs`, the
   line `let mut e = Sink::stderr();` goes, the statement
   `e.line(format_args!("{}", text::root_fingerprint_line(n, &fp.to_string(), &network.to_string(), base(coin(network)))));`
   becomes
   `io.stderr_line(&text::root_fingerprint_line(n, &fp.to_string(), &network.to_string(), base(coin(network))));`
   and `e.line(format_args!("{}", text::t24_label_warning(n)));` becomes
   `io.stderr_line(&text::t24_label_warning(n));` (both return a `String`;
   `format!("{}", …)` around them is `clippy::useless_format`); the three
   `remedy_copy_on_stderr(crate::out::stdout_is_terminal())` become
   `remedy_copy_on_stderr(io.stdout_is_terminal())`; L773's
   `let heir_target = a.heir_file.as_deref().map(heir_check).transpose()?;`
   becomes `if let Some(p) = a.heir_file.as_deref() { io.heir_file_check(p)?; }`;
   L1984-L1990 (`let plan = heir_target.expect(…);` to `})?;`, seven
   lines) become `let replaced = io.heir_file_write(path, text.as_bytes())?;`.
   `use crate::io::Io;` goes after the last `use crate::…` line of the
   first `use` group of `create.rs`, `create/rootrun.rs`,
   `create/hotrun.rs`, `verify.rs`, `verify/parentage.rs`, `export.rs` and
   `root.rs`. The `use` lines follow the compiler's unused-import
   diagnostics, nothing else: `create/hotrun.rs` loses `ask` and
   `ask_secret`, `create/rootrun.rs` loses `ask_until_empty` and the line
   `use crate::out::Sink;`, `root.rs` and `verify/parentage.rs` lose
   `ask_secret`.
4. `root.rs`'s `ask_root_passphrase` takes `io: &mut dyn Io` first, with
   the stub's `app::root` body; its three callers pass an `io`
   (`rootrun.rs` L246 its own, as the first argument; `root.rs` L130 and
   `child.rs` L136 as section 4.3).
5. New file `crates/mr-cli/src/terminal.rs` (section 4.2) and `mod
   terminal;` in `main.rs`; `run_args` (section 4.3, the pre-P5 form) in
   the four verbs' files and `main.rs`'s four arms (`address.rs`'s, until
   B3, calls `run(&a.take_request(), network, r)`); `upgrade.rs` L357's
   `TerminalIo` argument; the four `pub(crate)` changes of section 4.2.

**B3, the values** (one commit): `MintedCard`, `WatchDescriptor` and the
three `record_*` methods (stub text) added to `io.rs` (the methods at the
end of `trait Io`, the two structs after it); `address.rs`'s `run` takes
`io: &mut dyn Io` last, `use crate::io::Io;` is added as in B2, and its
`run_args` passes a `TerminalIo` (section 4.3); and the three calls:
`io.record_minted(&MintedCard { strings: strings.clone(), set_id: set_id.clone(), digest: c.digest().to_hex() });`
on the line after `create.rs`'s `let set_id = c.set_id().to_hex();`,
`io.record_descriptors(&descs.iter().map(|d| WatchDescriptor { label: d.label.clone(), descriptor: d.desc.clone(), change: d.change, discovery: d.discovery }).collect::<Vec<_>>());`
on the line before `export.rs`'s `list_descs(&descs, false, r);`, and
`io.record_address(&addr.to_string());` on the line before `address.rs`'s
comment `// Plan D9 (c): the display id inside the parenthesis, the address the`;
`create.rs`'s `use crate::io::Io;` becomes `use crate::io::{Io, MintedCard};`
and `export.rs`'s `use crate::io::{Io, WatchDescriptor};`.

**B4, the printed order** (one commit): `Stream`, `Printed` and
`Report::printed` (stub text, from `/// B4: which stream a printed line
goes to.` to the end of its `impl Report`) added to `common.rs` right after
`impl Report`; `fn write` and its doc comment removed from `impl Report`;
`ReportWrite` (section 4.3) added right after
`impl std::fmt::Debug for Report`; `main.rs`'s `use` line.

**B5, the test hooks** (one commit, MD-3): `#[cfg(test)]` becomes
`#[cfg(any(test, debug_assertions))]` on exactly four lines: in
`common.rs`, the one before `let card = match TEST_LOWERING` (in
`read_card_any_network`) and the one before the `thread_local!` that holds
`TEST_LOWERING`; in `export.rs`, the one before `TEST_MEMBER_SKIPS.with(`
(in `member_skips`) and the one before the `thread_local!` that holds
`TEST_MEMBER_SKIPS`.

### 5.5 P4: the move (one pure-move commit, C1)

C1 moves every item `moves.tsv` sends to `app/`, all in one commit. It is
made by a script, not by hand, so it holds no choice:

1. At the P3 head (B5 committed, a clean tree, `scripts/api-items` built
   as P0 step 2), `python3 scripts/api-move-apply.py`. It moves the items
   in order, `git mv`s the files that move whole (`keys.rs`, `vocab.rs`,
   `request.rs`, `io.rs`, `create/*.rs`, `verify/parentage.rs`), writes the
   remnants, `app/mod.rs` and `lib.rs`'s lines, applies rules R-USE to
   R-LINT from the compiler's diagnostics, runs `cargo fmt --all`, and
   prints each R-USE, R-VIS, R-DOC and R-LINT edit with a count line. At
   the base it prints exactly this (in this or another order); a different
   list, or an exit other than 0, is a STOP:
   - `api-move-apply: moved 231 items of the split files and 15 whole files; 8 R-VIS, 4 R-DOC, 1 R-LINT`
   - R-VIS: `app/create.rs` `pub mod uprun;` (staying `upgrade.rs` names
     `crate::create::uprun::UpgradeRaw`), `pub const CARRY_OVER_FLAGS`,
     `pub fn run_upgrade(`, `pub fn role_why(`; `app/export.rs`
     `pub static TEST_MEMBER_SKIPS`, `pub fn skipped_lines(`,
     `pub fn count_members(`; `app/common.rs` `pub fn starts(`;
   - R-DOC: `app/common.rs` (two) and `app/create.rs` (one)
     `` [`crate::out`] ``; `app/seat.rs` `` [`SeatCheckArgs::for_card`] ``;
   - R-LINT: `rustdoc::private_intra_doc_links` (6 links);
   - 25 `R-USE … dropped` lines, each a `use` path an app file cannot
     reach: `clap::Args` (7), `clap::builder::TypedValueParser as _`,
     `crate::out::Sink` (2), `crate::app::seat::KeyArgs` (4),
     `crate::app::seat::SeedArgs` (4), `crate::app::handout::GuardArgs`,
     `crate::app::handout::TipArgs`, `crate::app::handout::parse_days`,
     `crate::app::common::CardString` (3),
     `crate::app::common::ask_until_empty` (unused imports, which rustc's
     suggestion removes, are not listed).
2. `git add -A`; commit `P4 C1: the move`, its message naming the R-LINT
   lint and the R-VIS and R-DOC edits.
3. `python3 scripts/api-move-check.py HEAD` prints
   `api-move-check: ok (23686 lines moved, in order)`, then the gate.

It is one commit because the moved code is one knot: the request types,
their `impl` blocks (which must sit in the crate that defines the type)
and the code that takes them name one another across `common.rs`,
`keys.rs`, `seat.rs`, `handout.rs`, `create.rs`, `create/policy.rs` and the
rest, so no smaller commit builds.

What the script writes: `app/mod.rs` is `#![allow(missing_docs)]`, R-LINT's
lines, a blank line and `pub mod address;`, `pub mod common;`,
`pub mod create;`, `pub mod exit_codes;`, `pub mod export;`,
`pub mod handout;`, `pub mod io;`, `pub mod keys;`, `pub mod request;`,
`pub mod root;`, `pub mod seat;`, `pub mod verify;`, `pub mod vocab;`.
`lib.rs` gains, after its `//!` lines, a blank line and
`extern crate self as mr_codec;`, and, before `pub mod bch;`,
`#[doc(hidden)]` and `pub mod app;`. Each `app/<f>` of a split file is the
origin's top-level `use` lines (R-PATH applied, then pruned by R-USE), a
blank line, and the moved items in their order, one blank line apart, with
`create.rs`'s and `verify.rs`'s submodule `mod` lines among them as they
were (visibility kept but for R-VIS). Each remnant keeps its `//!` lines,
then R-MOD's header line, a blank line, `#[allow(unused_imports)]` and
`pub use mr_codec::app::<m>::*;`, then what stays. A file that moves whole
keeps, at its old path, its remnant (`keys.rs`, `vocab.rs`, `request.rs`,
`io.rs`), so `main.rs`'s `mod` lines do not change; the `create/` and
`verify/` folders go (their files are reached through `create.rs`'s and
`verify.rs`'s re-exports).

### 5.6 P5: the API

P5 is one commit (`P5: the API`): step 1's tests are written first and seen
to fail to compile, and that output goes in the commit message as the RED
record; steps 2 to 4 follow in the same commit, which passes the gate.

1. RED: `crates/mr-codec/tests/api.rs` with the tests T1 to T11 and T13 of
   section 8.1, listed in `crates/mr-codec/tests/all.rs` (`#[path = "api.rs"]` and
   `mod api;`, before `b1_summary.rs`'s two lines); then
   `cargo nextest run --locked -p mr-codec --no-run` fails with
   `error[E0432]: unresolved imports` of `mr_codec::api`.
2. GREEN: `crates/mr-codec/src/api.rs`, the stub's `api` module body (less
   its 4-space indent and its `use super::stub;` line), `stub::` read as
   `crate::` (its `//!` lines, T12's doc tests among them, become the
   file's); `pub mod api;` in `lib.rs` before `#[doc(hidden)]`
   (`pub mod app;`), in the name order of the `pub mod` lines; `NO_HEIR_FILE`
   and `ScriptedIo` with its two `impl` blocks (stub text, from
   `/// The refusal `ScriptedIo` gives` to the end of the module) appended to
   `app/io.rs` after a blank line.
3. The API's re-exports put the docs of `Report`'s and `SeedView`'s moved
   methods on its pages, where rustdoc checks their links, so three moved
   links lose their brackets as R-DOC would: `app/common.rs`'s two
   `` [`Report::write`] `` (in the docs of `first_notes` and
   `drop_usage_quiet`) and `app/seat.rs`'s `` [`SeedArgs::read`] `` (the
   doc of `read_mapped`).
4. `run_args` in the four files takes its P5 form (section 4.3), and
   `main.rs`'s two `#[allow(dead_code)]` lines go.

### 5.7 P6: parity

P6 is one commit (`P6: parity`): `crates/mr-cli/tests/api_parity.rs` with
the tests PAR-1 to PAR-9 of section 8.2, listed in
`crates/mr-cli/tests/all.rs` (`#[path = "api_parity.rs"]` and
`mod api_parity;`, before `b1_items.rs`'s two lines). Each is expected to
pass at once (the API is already `mr`'s code): the RED run,
`cargo nextest run --locked -p mr-cli -E 'test(/^api_parity::/)'`, goes in
the commit message (`9 tests run: 9 passed`); a test that fails is a
finding, reported before anything is changed.

### 5.8 The gate (every commit; full CI)

Every cargo command in this spec (the gate, P0 step 3's baseline build,
`scripts/golden/run.sh`, `scripts/api-move-apply.py`) runs on the pinned
toolchain, CI's (`rust-toolchain.toml`: 1.85.0): in a shell where
`PATH=$HOME/.rustup/toolchains/1.85.0-x86_64-unknown-linux-gnu/bin:$PATH`.
Check once per session that `cargo --version`, `cargo clippy --version` and
`cargo fmt --version` print `cargo 1.85.0`, `clippy 0.1.85` and
`rustfmt 1.8.0`. (`cargo +1.85.0` is not enough: cargo finds a system
`cargo-clippy` first, and a newer clippy is red at the base.)

`cargo nextest run --locked --workspace --all-targets --all-features --no-fail-fast`,
`cargo test --locked --workspace --doc --all-features`,
`cargo fmt --all --check`,
`cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`,
`RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items --all-features`,
`bash ci/repro/vendor-freshness.sh`, `python3 scripts/trace-quote-check.py`,
`python3 scripts/test_trace_quote_check.py`, and from P1 on
`bash scripts/golden/run.sh <baseline> 'all()' <P1 compared>`, where
`<P1 compared>` is the `compared` count `golden-P1.txt` records (15,525 at
the base): it must print `differ: 0`, and it fails when it compares fewer
runs (a STOP). At P4's close and at P6's, also the regtest rows on the
Core CI pins, fetched and SHA-256-checked by CI's own script (from the
worktree's top; `bash -c` because the login shell may be fish):
`bash -c 'bin=$(bash ci/regtest/get-core.sh /scratch/code/shibboleth/mr-build-core) && bash scripts/regtest-spend/run.sh "$bin"'`,
which must print `31 tests run: 31 passed` (the machine's own `bitcoind` is
Core 25, which fails 29 of the 31 rows on their version check). A failed
fetch is a STOP. Each run is captured once to a file and grepped. Before the build leaves draft,
also: CI green on the head for every job of `.github/workflows/ci.yml` and
`trace.yml` (push the head to a `ci/**` branch), the Windows `test` leg
included.

The counts each green gate printed in the replay (pinned toolchain):
P0 to B5 and C1 `4207 tests run: 4207 passed, 34 skipped`; P5 4,219 (the
12 tests of `api.rs`, T13 included) and 3 doc tests (T12's two); P6 4,228; golden
`compared: 15525; differ: 0` through P5 and `compared: 15534` at P6 (the
nine parity tests' runs).

## 6. The moves

### 6.1 Where each item goes

An item `moves.tsv` marks `app/<file>` goes to
`crates/mr-codec/src/app/<file>`, at the same relative path as under
`crates/mr-cli/src/`, in the order it had there. Of the items B adds to a
moving file, only `common.rs`'s `Stream`, `Printed` and `printed` move
(with `impl Report`); `take_request`, `request`, `view`, the wrappers,
`run_args`, `ReportWrite` and `TerminalIo` stay. `request.rs` and `io.rs`
move whole.

### 6.2 What stays (`scripts/api-moves.py`'s STAY sets are their text)

- `create.rs`: `CreateArgs`, its `impl` at L351 (`record_order`),
  `shape_flag_order`, `parse_hot_record`, `parse_hot_key`,
  `parse_hot_parent_fp`, `card_order`, `Drop for CreateArgs`.
- `verify.rs`: `VerifyArgs`, `Drop for VerifyArgs`, `impl VerifyArgs`
  (`record_order`), `parse_hot_record`, `parse_id`, `parse_set_id`,
  `parse_digest`.
- `export.rs`: `ExportArgs`, `parse_child`, `parse_epochs`, `parse_next`,
  the `--heir-file` OS code (30 items, `HeirKind` at L140 to `blocking` at
  L642) and `mod tests` (its heir-file tests).
- `address.rs`: `AddressArgs`. `handout.rs`: `TipArgs`, `parse_days`,
  `GuardArgs`. `exit_codes.rs`: `mod tests`. `root.rs`: everything but
  `ask_root_passphrase`.
- `seat.rs`: `SeedArgs` with its `Debug` and `Drop`, `parse_seed_language`,
  `KeyArgs`, `SeatCheckArgs`, `parse_seat_check`.
- `common.rs` (32 items): the clap value parsers and argv helpers
  (`ChainArgs`, the `parse_*` functions, `number`, `text_not_placeholder`,
  `seat_check_positions`, `CardString`, `RepairString`, `SiblingCard`,
  `Md1String` and their impls, `clap_message` and its helpers,
  `grammar_names`, `REMOVED_FLAGS`) and the prompts `ask`,
  `ask_until_empty`, `ask_secret`. An item of `common.rs` moves when a
  moved item names it (in code, in a format string or in a doc link),
  transitively.

### 6.3 What C1 may change (checked by `scripts/api-move-check.py`)

Only these:
- **R-USE** `use` lines: each `app/<f>` starts with a copy of every
  top-level `use` line of `crates/mr-cli/src/<f>`, and each remnant keeps
  its own; then the compiler's diagnostics decide, nothing else: a `use`
  path that does not resolve in an app file (E0432, E0433) goes (a grouped
  `use` is first split into one statement per path), and an unused import
  goes as rustc suggests. `api-move-check.py` checks that every path of a
  top-level `use` line added to `app/<f>` is a path of a top-level `use`
  line of `crates/mr-cli/src/<f>` at the parent (R-PATH read back), that
  every `use` path added to a mr-cli file was removed from that file (the
  re-export aside), that every path of a top-level `use` of a mr-cli file
  the commit changes is still a path of a top-level `use` of that file or
  of its `app/<f>` (the origin compiles with no unused import, so each path
  has a user on one side; at the base none is dropped from both), and
  compares a `use` line inside an item like any moved line. Which side a
  path may leave is the compiler's part.
- **R-PATH** in all moved text, comments included, `crate::X` for X one of
  `address`, `common`, `create`, `exit_codes`, `export`, `handout`, `io`,
  `keys`, `request`, `root`, `seat`, `verify`, `vocab` becomes
  `crate::app::X`. `mr_codec::` and `super::` paths stay. (A doc link
  `` [`crate::common::X`] `` is therefore rewritten by R-PATH; R-DOC unlinks
  only what still does not resolve.)
- **R-VIS** a moved item, method, field or module that a staying file
  reaches becomes `pub` (from private, `pub(crate)` or `pub(super)`):
  exactly those the compiler reports private (E0603, E0624, E0616, E0451)
  or cannot find through the remnant's glob re-export, which skips what is
  not `pub` (E0425, E0412, E0422, E0432 on a staying `use` line).
- **R-DOC** in a moved doc comment, a link `` [`x`] `` that rustdoc reports
  broken becomes `` `x` ``. Rule references (spec §, errata E-numbers,
  review ids) never change.
- **R-LINT** a clippy lint that fires on moved code in `mr-codec` and did
  not fire on it in `mr-cli` (one that reads an item's visibility) gets an
  `#![allow(clippy::<lint>)]` line in `app/mod.rs`; rustdoc's
  `private_intra_doc_links` (a moved doc links an item that is private,
  which a library's documentation reports and a binary's does not) gets
  `#![allow(rustdoc::private_intra_doc_links)]` there. Each is named in the
  commit message. No other lint fix.
- **R-MOD** `mod` and `pub mod` lines; `app/mod.rs`; `lib.rs`'s three
  lines (section 5.5); and in each remnant one `#[allow(unused_imports)]`
  line, one `pub use mr_codec::app::<m>::*;` line (`<m>` the module path,
  `create` for `create.rs`) and a one-line `//!` header: for a file that
  keeps items, "`mr`'s part of this module; the rest is
  `mr_codec::app::<m>`."; for one that moves whole (`keys.rs`, `vocab.rs`,
  `request.rs`, `io.rs`), "Moved to `mr_codec::app::<m>`." A split file's
  existing `//!` lines stay in its remnant, the header after them, and its
  `app/<f>` gets no `//!` line. A whole-moved file's `//!` lines move with
  it and are compared like any moved line.
- **Order.** For each origin file, the moved lines keep their order: the
  lines removed from `crates/mr-cli/src/<f>` and those added to
  `crates/mr-codec/src/app/<f>` are the same sequence once the lines the
  rules above admit are left out.
- **R-FMT** C1 ends with `cargo fmt --all`, which may reorder or reflow
  `use` lines only. A moved line it would reflow is a STOP: B1 step 5
  shortened the two lines R-PATH pushes past the width at the base, and the
  replay found no other.

A diagnostic these rules do not settle (any other compile error, lint or
doc warning, any test or golden difference) is a STOP: the move is not
pure. `scripts/api-move-check.py` checks all of it but the compiler's part
(which items R-USE, R-VIS, R-DOC and R-LINT touch); `--self-test` shows it
passes a pure move and fails each of: a changed line, a swapped pair, an
edited or dropped `//!` line, a `//!` line copied into a split file's
`app/<f>`, a deleted `lib.rs` line, an added line in either crate, a
deleted line, a line moved to another file, a file outside the move, a
remnant header with another text, an added `use` line, a deleted `use`
line and an added function-local `use`.

### 6.4 History

C1 is a pure move so that `git log --follow` (whole files) and
`git blame -C -C` (items) reach the old history. Build reviewers check it
with `git blame -C -C -- crates/mr-codec/src/app/<file>` on a sample of
lines, which must name pre-move commits. Doc comments keep their rule
references. The build reviewers' brief includes Appendix P
(`design/SPEC_mr_codec_api_provenance.md`), the `moves.tsv` row of each
moved item, and this section.

### 6.5 Unit tests that move

The unit tests inside moved items move with them and keep their names. A
test's path changes (from `mr-cli`'s `create::rootrun::tests::…` to
`mr-codec`'s `app::create::rootrun::tests::…`); a TRACE row names a test by
its last segment, which the phase-close filter `test(/(^|::)<row>$/)`
matches either way. They are `seats_lines_skip_hot_seat`,
`shapes_canonical_order`, `jf2_n2_remedy_lines_once_on_terminal`,
`pr51_item9_hot_on_names_other_child_text` and
`pr51_item9_search_passes_over_text` (Appendix P.3). The unit tests of
`main.rs`, `member.rs`, `exit_codes.rs` and `export.rs`'s `mod tests` stay
in `mr-cli`, unchanged.

### 6.6 The test hooks (MD-3)

`common::TEST_LOWERING` and `export::TEST_MEMBER_SKIPS` are thread-locals
that `main.rs`'s in-process tests (`pr41_*`, `pr41m_*`, `pr48_*`) set before
they run a verb. After the move the verb is `mr-codec`'s code, which
`mr-cli`'s `cfg(test)` does not reach, so B5 gates them
`cfg(any(test, debug_assertions))`: present in every debug build (as the
tests run), absent from the release build `cargo install` makes, which is
the `mr` that ships. The tests reach them through the re-exports,
unchanged.

## 7. The golden corpus

`scripts/golden/diff-wrapper.py` and `scripts/golden/run.sh` (in this spec's
PR; their headers are their text). `run.sh <baseline> [filter [minimum]]`
builds the checkout's tests, puts the wrapper in place of the `mr` binary
they run, in cargo's own target directory (`cargo metadata`, so a
`CARGO_TARGET_DIR` set elsewhere is the one wrapped; the artefact keeps its
mtime, so cargo sees it fresh), runs the workspace suite once, and puts the
real binary back. It fails when a compared run differs, a test fails, or it
compared fewer runs than `minimum` (with no minimum: when it compared
none), so a run that wrapped nothing cannot pass. The wrapper runs each `mr` run twice,
the baseline binary and the candidate, with the same argv, cwd, environment
and stdin bytes; compares exit code, stdout, stderr and any `--heir-file`
written (the file put back between the two runs when the first changed
it); logs the result; and gives the test the candidate's output. A run is
not compared, and is listed with why, when stdin is not a pipe, a file or
`/dev/null`, or stdout or stderr is not a pipe or a file (a terminal,
`/dev/full`, a closed stream: the test is about that stream); when its
`--heir-file` exists and is not a readable regular file (a FIFO, a socket,
a folder, `/proc/self/fd/N`); when it is `--version` or `-V` (its line names
the commit); and for the two tests `run.sh` lists, which check how much of
stdin `mr` reads (`pr51_build::pr54_sitting_passphrase_with_no_reads_nothing_from_stdin`,
`pr51_build::pr54_sitting_empty_passphrase_value_is_no_passphrase`). Each
not-compared run still runs the candidate, and its test still asserts on
it.

This compares every run of the current suite with the base binary at
every gate, which is stronger than a stored corpus (MD-7). P1's two runs,
committed, are the record.

Validation (this spec's author, at `f8f8b786`, baseline = candidate = the
base binary): two full runs, each 4,207 tests run, 4,207 passed; 15,548
`mr` runs, 15,525 compared, 0 differ, 23 not compared; the same corpus
digest both times
(`b54faa889096cbec06ff4310e6b1155210e43c144ef7bcc23e2e3a62c389d091`; the
digest covers outputs that hold the checkout's paths, so another checkout
gets another digest, stable between its own runs).

## 8. New tests

### 8.1 API tests (P5): `crates/mr-codec/tests/api.rs`, listed in `tests/all.rs`

Each name is its test function's.

- **T1 `api_scripted_ask_reads_one_line`**: `ScriptedIo::new("Alice's phone\nrest\n")`;
  `ask("name:")` gives `Some("Alice's phone")` and `stderr()` is
  `"name: \n"`; `ask("q:")` gives `Some("rest")`; `ask("q2:")` gives
  `None`, and `stderr()` is `"name: \nq: \nq2: "`.
- **T2 `api_scripted_ask_until_empty`**: stdin `"a b\nc\n\nnext\n"`;
  `ask_until_empty("root 1:")` gives `Some("a b\nc\n")`, `stderr()`
  `"root 1: \n"`; then `ask("x")` gives `Some("next")`.
- **T3 `api_scripted_ask_until_empty_at_end`**: stdin `""`;
  `ask_until_empty("r:")` gives `None`, and `stderr()` is `"r: \n"` (the
  line end is printed at the end of input too, as
  `common::ask_until_empty` prints it).
- **T4 `api_scripted_ask_secret_is_ask`**: stdin `"pw\n"`;
  `ask_secret("p:")` gives `Some("pw")`, `stderr()` `"p: \n"`.
- **T5 `api_scripted_heir_file_refused`**: `heir_file_check` and
  `heir_file_write` give `Err` with code 32 and message `NO_HEIR_FILE`.
- **T6 `api_report_printed_order`**: a report with one seed print (through
  `Report::take_seed_prints`), notes `["n"]`, warnings `["w"]`, out `["o"]`
  and trailer `["t"]` gives `printed()` texts, in order, the seed print,
  `"n"`, `"warning: w"`, `"o"`, `"t"`; streams Stderr, Stderr, Stderr,
  Stdout, Stderr; `seed_print` true for the first only.
- **T7 `api_outcome_renders_failure`**: an `Outcome` with that report and
  `Err(Failure::fail("no"))` has `stdout()` `"o\n"`, `stderr()`
  `"<the seed print>\nn\nwarning: w\nt\nmr: no\n"` and `code()` 1.
- **T8 `api_create_owner_heir`**: PAR-1's request through `api::create`:
  `code()` 0 and value
  `Some(MintedCard { strings: vec!["mr1ppgpq30yd2rzsggl74anyqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmkg9yptw4vm6mac"], set_id: "eacef72a84913ab7", digest: "56f815161d05da0a" })`.
- **T9 `api_export_owner_heir`**: PAR-3's request: 34 descriptors, 17 with
  `change` false; the first is section 8.3's first descriptor, with label
  `member (0, 0) [card 0af3092e]: chain 0, change chain 1; @0 any time; @1 from height 1,260,000 (estimated between 2043-08-25 and 2045-06-04); shape 0 (id 41a87051)`
  and `change` false; the second has label `""` and `change` true.
- **T10 `api_address_owner_heir`**: PAR-4's request: value
  `Some("tb1qpa9tgjmjwlauwrnny0c5g5am9xgxmcznk4pgyx5pav2gavml3tlstfsw2n")`.
- **T11 `api_export_heir_file_refused`**: PAR-3's request with
  `heir_file: Some("x".into())`: `Err` with code 32 and message
  `NO_HEIR_FILE`; `stdout()` empty.
- **T12** two doc tests in `api.rs`'s module doc (the stub's text), the
  same setup in both. The first, fenced `` ```no_run ``, must compile:
  ```rust
  use mr_codec::api::{self, CreateRequest, Network, ScriptedIo};
  let req = CreateRequest::default();
  let mut io = ScriptedIo::new("");
  let _ = api::create(req, Network::Signet, &mut io);
  ```
  The second, fenced `` ```compile_fail ``, is the same four lines with the
  last one `let _ = api::create(req, &mut io);` (no network) and must not
  compile. The first shows the second fails only for the missing argument
  (checked: with `create`'s network parameter removed, both doc tests
  fail).

- **T13 `api_verify_digest_upper_case`** (MD-13 (a)): PAR-2's request with
  `digest: Some("0AF3092ECC3E776C".into())` (the restore set's own digest,
  upper case) through `api::verify`: `code()` 0 and `stdout()`'s last line
  `verify: passed`.

T8 to T11 and T13 run on a thread of `mr_codec::par::STACK_BYTES` with
`ScriptedIo::new("")`.

### 8.2 Parity tests (P6): `crates/mr-cli/tests/api_parity.rs`, listed in `tests/all.rs`

Each runs `mr` (`env!("CARGO_BIN_EXE_mr")`) with the argv and stdin given,
and the API with the request given (a literal in the test, every field not
named left `Default`; for `CreateRequest`, `VerifyRequest` and `SeedRequest`,
`default()` then assignments, section 3.6) and `ScriptedIo::new(stdin)`, on a thread of
`STACK_BYTES`, and asserts: `mr`'s exit code equals `outcome.code()`; its
stdout bytes equal `outcome.stdout()`; its stderr bytes equal
`io.stderr()` followed by `outcome.stderr()`; and the expectation in the
table. The values: the tip `324700` / `1790985704`; `BACON24` and `ZEBRA24`
the word `bacon` (or `zebra`) 24 times, space-separated (the signet test
wallets of `tests/m15_offline.rs`); `REC0` and `REC1` the records
`m15_offline::record("bacon", 0)` and `record("zebra", 1)` give, which are
`@0=[9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ`
and
`@1=[5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn`;
`CARD`, `PLATE0`, `PLATE1`, `SC0` and `SC1` as section 8.3.

| Test | `mr` argv (after `mr`) | stdin | Expect |
|---|---|---|---|
| PAR-1 `api_parity_create_owner_heir` | `--network signet create --template-preset owner-heir --preset classic --height 324700 --time 1790985704 --keys REC0 REC1 --role owner=creator:B --role heir=heir:P --seat-map B,P --no-other-cards-on-these-paths` | none | exit 0; the `MintedCard` of T8 |
| PAR-2 `api_parity_verify_restore` | `--network signet verify CARD --keys @0=PLATE0 @1=PLATE1 --seat-check SC0 --seat-check SC1` | none | exit 0; stdout's last line `verify: passed` |
| PAR-3 `api_parity_export_restore` | `--network signet export CARD --keys @0=PLATE0 @1=PLATE1 --seat-check SC0 --seat-check SC1 --height 324700 --time 1790985704` | none | exit 0; the descriptors of T9 |
| PAR-4 `api_parity_address_restore` | `--network signet address CARD --keys @0=PLATE0 @1=PLATE1 --seat-check SC0 --seat-check SC1 --epoch 0 --slot 0 --index 0 --height 324700 --time 1790985704` | none | exit 0; the address of T10, and the stdout line `address (receive, index 0, shape 0 (id 41a87051)): tb1qpa9tgjmjwlauwrnny0c5g5am9xgxmcznk4pgyx5pav2gavml3tlstfsw2n` |
| PAR-5 `api_parity_create_hot_child` | `create --template-preset owner-heir --network signet --height 324700 --time 1790985704 --keys REC1 --preset none --no-other-cards-on-these-paths --role alice=creator:B --role bob=heir:P --hot @0 --hot-child B:24 --first-hot-child B --seeds -` | `BACON24\nZEBRA24\n\nAlice's phone\n` | exit 0; set id `8cb7e9698b2658a4`, digest `89994a842d7d0cc7`; `io.stderr()` is `name of the device that will hold child 24/0 of seed B (a free label such as "Alice's phone", never on the card): \n` |
| PAR-6 `api_parity_create_needs_keys` | `--network signet create --template-preset owner-heir --preset classic --height 324700 --time 1790985704 --seeds - --role owner=creator:B --role heir=heir:P --no-other-cards-on-these-paths` | `BACON24\nZEBRA24\n\n` | exit 2; stderr's last line starts `mr: create needs a key for every seat: --keys @j=KEY` |
| PAR-7 `api_parity_verify_against_empty` | `--network signet verify CARD --against ""` | none | exit 2; stderr ends `mr: --against needs an md1 card\n` |
| PAR-8 `api_parity_verify_plates_swapped` | `--network signet verify CARD --keys @0=PLATE1 @1=PLATE0` | none | exit 2; stderr's last line starts ``mr: `@0=`: plate 1 is at m/270028'/1'/1', not at seat @0's path`` |
| PAR-9 `api_parity_verify_wrong_digest` | `--network signet verify CARD --digest 0000000000000000` | none | exit 1; stderr ends `mr: the card digest is 0af3092ecc3e776c, not 0000000000000000: this is not that engraving\n` |

A request field takes a flag's value as `mr`'s parser hands it over: a
`--seat-check` value through `mr_codec::seatcheck::parse`, a `--keys` value
as the string typed (`@0=` and the plate's strings separated by spaces),
`--seeds` as one `String` per value typed. `mr` takes seeds only as
`--seeds -` (errata E92): where the argv has it, the stdin column gives `mr`
the seeds, one per line, then an empty line; the API request holds them as
one value, `BACON24,ZEBRA24`, and the prompt's line on `mr`'s stderr is left
out of the comparison.

### 8.3 The restore set (signet; the test wallets bacon and zebra)

PAR-1's card as it is made with `--delta-blocks 65536`
(without that flag the preset gives Δ 52,560: T8's card), its plates (`mk encode` of PAR-1's two `kit mk1 plate for
seat` lines with `mk` 0.13.0, the pinned `/scratch/cache/ci-tools/bin/mk`
and `~/.cargo/bin/mk` giving the same strings; a plate's two strings joined
by one space) and
its kit notes' seat checks:

- `CARD` = `mr1ppgpq30xqqzpgyy0l27ejqpqggqpsfs2ye5hdsqyeeuq9uynf4ztq9wn3qmk8ftvxvvlyll7l`
- `PLATE0` = `mk1ppftf6pqpjdx5fvqlcpue0vssqygrqyqsqygpqyqsqyqgdv8eutaeecz7qknq3hrhwuhnmh73lskjz9v2ghy7sunj7vf7rlrrece3ewtw3r0 mk1ppftf6ppqnymu87dk285xpcr597g4eyzh29tyvrw9ejqgqhkrlw43s0dmzrjhavp078mwhgwft5545atav44dek2qrxugr48k`
- `PLATE1` = `mk1ppys35pqp3wn3qmklcpue0vssqygrqyqsqygrqyqsqyqgdv8eucqhdw0x6u65620g08tmhcu86w4a6jz8xu7j2jq4ujh5zq5mwuqjcx7faql mk1ppys35ppc2shapn4vlvfgzszmv90fvh5r8gzfckx099fg9pwrdc7szuznkqum7msg7m4pgqsmv3jgg6wf52zy0s8apt506v4d`
- `SC0` = `52f7710efc8c50c5:@0=sc:c0f3-5a95-fdc4-ec4b-442a-5ae6-1848-91e8`
- `SC1` = `52f7710efc8c50c5:@1=sc:c6f0-01a3-fdf9-223b-2add-585d-e558-1757`
- export's first descriptor: `wsh(or_d(pk([9a6a2580/270028h/1h/0h]tpubDCCa6we38HRkaGX8Xt358NCHb2rmXZumb67Bh7JUP2nikAVaWnc6cQ4Ko2raVGuYmYTuQi7PiuvmvPPTdrsyWLydUyRuopMRyBXG3UCUZmZ/0/*),and_v(v:pkh([5d388376/270028h/1h/1h]tpubDCNt3mHoq5qgWM9DZioZUvebRTzW5HAC1fuYdGa81eKEkJvKjgcJqyY4SuxpQKE2SZ3LeUCLPvC5euRZLT8vzhLSHNLRQthM3h8gUvAJthn/0/*),after(1260000))))#fzpap682`

Every value in sections 8.1 to 8.3 is what `mr` 0.1.0-alpha.8 (commit
`c1cd4f4f`) and its API tests give, from the same published test seeds and
keys as at the first draft (section 11 records that draft's run). A test
that finds another value at RED is a STOP.

## 9. Provenance

Appendix P (`design/SPEC_mr_codec_api_provenance.md`, generated by
`python3 scripts/api-provenance.py --base f8f8b786 --write`) has one row per
moved item: its origin `file:item` and line range at `f8f8b786`; how many
tests execute it and how many of those are TRACE rows; the commits
`git log -L` lists for its range; and the `design/agent-reports/` files that
name one of those commits (by a 7- to 40-digit prefix), or that name a
commit range holding it (`A..B` or `A...B`, `git diff A B`, or a
``base `A` `` in the report's first 15 lines with another commit B named
there; A an ancestor of the commit and the commit an ancestor of B, both
inclusive), or that a commit's message names; subfolders of
`design/agent-reports/` included. (With the ranges, 0 of the 501 rows name
no report, against 109 without them; the 72 rows of fold I build code, PR
#75, list that build's whole-diff reviews `whole-diff-mr-fold-I-final-A.md`,
`-final-B.md` or `-final-r2.md`.) P.1 gives each file's `git log --follow` count, P.3 the unit
tests that move. The test names are in `design/mr-codec-api/coverage.tsv`
(item to test ids) and `coverage-tests.tsv` (id to name); every commit and
report is in `provenance.tsv`. The build reviewers get Appendix P in their
brief (section 6.4).

"Executes" is per-test coverage of `mr-cli`'s source
(`scripts/api-coverage/run.sh`: an instrumented build, one profile per
test): a test covers an item when its run executed a function whose first
line is inside the item's range (a closure counts for its function). A
`const`, `static`, `struct` or `enum` has no function, so its row shows 0;
its users' rows carry its tests. `git log -L` follows a range within its
file: history from before code arrived in that file (an earlier move
between files) is reached through `git log --follow` and `git blame -C -C`,
not through the row.

## 10. Must-decide (Brian rules; the build waits)

**Ruled 2026-10-18 (Brian: "I agree with your recommendations"): every
item below is decided as its recommendation, (a), MD-10 included; MD-13,
added by the r1 fold, ruled (a) by Brian the same day. The
build builds (a) throughout; MD-2 (a) is Brian's allowance to change the
three source-scan tests' helpers, every assertion kept.**

- **MD-1 Where the code lives.** (a) `mr-codec`, as `app` (moved) and `api`
  (surface) [this spec]; (b) a new crate `mr-app` between `mr-codec` and
  `mr-cli`, same layout, `mr-codec` left the format library; (c) no move:
  `mr-cli` becomes a library and a binary and the GUI depends on it
  (linking `clap`). **Recommend (a)**: the brief asks for `mr-codec` and
  the GUI gets one library. (c) is the cheapest and keeps every line's
  history in place (no pure-move commits, no MD-2, no MD-3), but puts
  `clap` and argv parsing in the GUI's library; (b) costs a crate for no
  rule it enforces.
- **MD-2 The three source-scan tests (section 5.3).** They pin
  `crates/mr-cli/src`'s file names and counts, which the moves change.
  (a) Change only their source-reading helpers, to read the CLI tree and
  the `app` tree as one, every assertion kept [this spec]; (b) no move (MD-1
  (c)); (c) rewrite their assertions to the new layout. **Recommend (a)**:
  what they guard (one writer, closed lists of sites) is unchanged and (a)
  keeps them guarding it, the moved code included. It is a test change,
  which the brief's "every existing CLI test passes unchanged" forbids
  unless Brian allows it.
- **MD-3 The test hooks (section 6.6).** (a) `cfg(any(test,
  debug_assertions))` [this spec]; (b) always compiled (a thread-local the
  shipped binary never sets); (c) move the in-process `main.rs` tests that
  use them into `mr-codec` (they would change). **Recommend (a)**: the
  release build that ships has no hook, as today; a debug build's hook is
  never set outside a test.
- **MD-4 Process-wide values (section 2.4).** (a) keep the three
  `OnceLock`s [this spec]; (b) move them into the requests.
  **Recommend (a)** this round: byte-identical by construction, and the
  GUI's case (network typed, no lead typed) is the unset state; (b) changes
  every reader and is a design change for a later round.
- **MD-5 `create_plan`.** (a) no separate call: `create` has no side
  effect (it prints and writes nothing), so the GUI's plan step calls
  `create` and shows its outcome, and the mint is the same call [this
  spec]; (b) a `create_plan` that stops before the mint. **Recommend
  (a)**: (b) needs a cut through `run_numbered` that `mr` has no flag for,
  which would be new behaviour.
- **MD-6 M0a's diagnostics model.** (a) not now: `Outcome` gives `mr`'s
  exact lines, refusal and code, which create and restore need [this
  spec]; (b) the minimal subset (a kind per refusal). **Recommend (a)**:
  create and verify are expressed without it; per-diagnostic kinds are
  M0c's hand-out work.
- **MD-7 The golden corpus (section 7).** (a) differential replay against
  the base binary at every gate, P1's counts and digest committed [this
  spec]; (b) store every run's inputs and outputs in the repository (about
  11,100 distinct argv lists, 7.2 MB of argv alone, before stdin, input
  files and outputs). **Recommend (a)**: it compares the whole current
  suite every time and stores nothing large.
- **MD-8 `address` in this round.** (a) in [this spec]: restore's address
  check before a first deposit, two items; (b) out: the GUI shows Core's
  addresses from the exported descriptors. **Recommend (a)**.
- **MD-9 Requests mirror every flag.** (a) one field per flag, fold J's
  included [this spec]; (b) a GUI-shaped subset. **Recommend (a)**: the
  brief's "must not lose any behaviour", and the moved code reads the
  fields as they are. (The GUI plan's "the API carries exactly the flags
  A9a's table offers" then binds the GUI's call sites, not the library.)
- **MD-11 M0b's cancel flag and progress.** (a) out this round: a call runs
  to its end, as `mr` does, and the GUI runs it on a worker thread [this
  spec]; (b) in: a cancel flag the guard sweep reads and a progress
  callback, which is new behaviour. **Recommend (a)**.
- **MD-12 A Core import test of `export`'s descriptors.** (a) leave it to
  the GUI plan's A1, which owns the watch wallet [this spec]; (b) add an
  `#[ignore]`d regtest row here that imports PAR-3's 34 descriptors into a
  watch-only wallet. **Recommend (a)**: the descriptors are `mr export`'s,
  whose `scantxoutset` calls the M14 rows already run on Core.
- **MD-13 (ruled (a), 2026-10-18) Upper-case values in a request.** `mr`'s parsers
  lower-case `--set-id`, `--digest` (`verify.rs:parse_id`) and
  `--kits-updated` (`common.rs:parse_kits_updated`), and the moved code
  compares lower-case: `api::verify` given the restore set's own digest in
  upper case exits 1 ("this is not that engraving"), where
  `mr verify --digest` with the same text passes. Review r1 (api I-1) asks
  that the API lower-case them before the call, but the calls take
  `&VerifyRequest` / `&AddressRequest`, and both requests hold secrets and
  have no `Clone`, so the API cannot pass a lower-cased request without
  changing a signature or copying secrets. (a) The four calls take their
  request by value (`req: VerifyRequest`); `api::verify` and `api::address`
  lower-case the three fields in place before the run; T13
  `api_verify_digest_upper_case` (PAR-2's request with
  `digest: Some("0AF3092ECC3E776C")`: code 0, stdout's last line
  `verify: passed`); `run_args` passes `a.take_request()`; (b) the same with
  `&mut` requests (the caller's request is lower-cased in place); (c) no
  code change: section 3.6's precondition (the caller lower-cases) stands,
  and the GUI plan's call sites own it; (d) the API copies the request,
  secrets included, into a lower-cased one. **Recommend (a)**: it removes
  the wrong verdict at its source, copies no secret, and costs one line per
  call site; (c) leaves a wrong verdict one forgotten `to_ascii_lowercase`
  away.
- **MD-10 No root-mode parity test.** `create --root` takes a root of
  any letter, with a warning for a letter other than A (W-14 stage 3,
  G10a: such a plate names no letter), but the seven signet test wallets
  all stay out of root mode (bacon B, flag F, gas G, slice M, summer N,
  they O, zebra P; the entropy rule keeps them off a root plate). (a) no root-mode
  parity test: root mode is covered by the existing suite and the golden
  run, and `Io`'s prompt path by PAR-5 [this spec]; (b) use a fixture root
  of `crates/mr-cli/tests/root_fixtures` (public test data, but not one of
  the seven the entropy rule names). **Recommend (a)**; Brian may prefer
  (b).

## 11. Machine checks run for this draft (2026-10-18, at `f8f8b786`)

- `python3 scripts/api-moves.py --base f8f8b786 --check`: `moves.tsv: ok`
  (501 items move, 102 stay).
- `bash scripts/api-coverage/run.sh` (instrumented `mr-cli`, one profile per
  test): 3,000 cli_tests run, 2,999 passed, 1 failed under instrumentation
  (`m13a_fold_r2::m13a_fold_r2_ignored_signal_stays_ignored`, a pty and
  signal-timing test, 25.9 s; it passes uninstrumented, section 7), 3
  skipped; 2,994 test runs collected; 2,990 tests cover a moving item.
- `python3 scripts/api-provenance.py --base f8f8b786 --check`:
  `provenance: ok`.
- `bash scripts/api-stub-check.sh` (it puts the pinned 1.85.0 first on
  PATH itself): `api stub: cargo check, clippy -D warnings and doc -D
  warnings (1.85.0) passed`; with one `clone_on_copy` put back it exits
  101. It does NOT check the moved code (it compiles in `mr-cli` today),
  the `todo!()` bodies, the wrappers of section 4.1 (they would collide
  with the methods B1 moves away), `TerminalIo`'s heir methods (they need
  B2's visibility change), `run_args`, or anything at run time; the replay
  did.
- `python3 scripts/api-move-check.py --self-test`:
  `api-move-check self-test: ok (1 pass case, 15 fail cases)`.
- The replay (r1 fold, 2026-10-18; `design/agent-reports/mr-codec-api-spec-r1-fold.md`
  lists its commits): every step of section 5 applied as printed in the
  kept worktree `/scratch/code/shibboleth/mr-api-r1fold-replay` (branch
  `replay/mr-codec-api-r1fold`), each commit green on section 5.8's gate
  with the counts it gives; `api-move-check.py` passes the real C1 and fails
  four mutations of it; the golden gate fails at `compared: 0`, at a short
  count and with `CARGO_TARGET_DIR` set elsewhere against a baseline that
  always differs. The r2 fold (2026-10-19;
  `design/agent-reports/mr-codec-api-spec-r2-fold.md` lists the commits,
  branch `replay/mr-codec-api-r2fold` in the same worktree) redid B2 to P6
  as printed, each green with the same counts; `api-move-check.py` passes
  the redone C1 (23686 lines) and fails eleven mutations of it (an added,
  an edited and a deleted `use` line, top level and function-local, an
  added `use` in `main.rs`, and r1's four); section 5.8's regtest command
  (Core 31.1 from `ci/regtest/get-core.sh`) gave `31 tests run: 31 passed`
  at C1 and at P6. Not run: CI's Windows leg.
- `python3 scripts/api-spec-check.py --base f8f8b786 --tests <list>` (the
  list is `cargo nextest list --workspace` at the base): 78 line citations
  inside their files (each printed with its text, and read), the 14 existing
  tests named here found, the 20 new test names free, the move counts
  `moves.tsv`'s: `0 misses`.
- `bash scripts/golden/run.sh <base binary>`, baseline = candidate: section
  7's counts, twice, the same digest.
- Section 5.3's helper texts at the base: the three tests and
  `m13a_fold_r5_single_writer_scan_bites` pass, `cargo fmt --all --check`
  clean.
- The values of section 8: printed by the base binary; the plates by `mk`
  0.13.0 (the pinned `/scratch/cache/ci-tools/bin/mk`, and `~/.cargo/bin/mk`,
  byte-identical).
- B1's counts (30, 4, 1, 1): a word count of each twin name over the moving
  items' code lines at the base, comments excluded.
- The move's closure: every `crate::` path of each moving item at the base
  names a moving module, except `crate::out`, which B2 and B4 remove
  (this is how `vocab.rs` was found to move: `common.rs`'s `parser_text`
  reads `crate::vocab::PARSER_WORDS`).
- `python3 scripts/trace-quote-check.py`: 0 new, 0 stale (189 allowlisted
  pieces, as before); `python3 scripts/test_trace_quote_check.py`: OK.

## 12. STOP conditions for the implementer

Stop and ask, changing nothing further, when: a step's text cannot be
applied exactly; a count or name here differs from the checkout, or a
quoted site is not found exactly once (section 5's *Finding a site*; a
line number moved by an earlier step is not a STOP); C1 needs an edit
rules R-USE to R-FMT do not give, or `api-move-apply.py` prints another
list than section 5.5's; any test, snapshot or golden run differs, or the
golden run compares fewer runs than `golden-P1.txt` records; a step would
add an inline secret (not a heap-held `Zeroizing` type) to a request
(section 3.6); `mr`'s help, a flag or a printed text
would change; `SPEC_refugium_mr1.md`, TRACE or a vector would change; any
step seems to need randomness (Brian: "we are probably doing something
wrong"); or a must-decide of section 10 is still open.
