# Refugium architecture

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Backward compatibility and availability are not guaranteed.

Refugium describes families of Bitcoin wallets parametrically: an `mr1` card stores
templates, seats, epoch rules and recovery metadata from which member wallets are
reconstructed. This overview says who owns what, how the pieces depend on one another,
which invariants hold, and where a change usually starts. It names no versions,
revisions, dates or counts, because those change with every commit; read manifests,
lockfiles, CI definitions and the specifications for them. It complements the normative
specification and the user manual, and where it disagrees with the code or the
specifications they win.

**Scope.** The `mr` CLI, the `mr-sitting` offline program, the `mr-codec` library and
the `mr-gui` desktop wallet. The
`ms1`, `mk1` and `md1` formats it builds on are described in the
[constellation guide](https://github.com/bg002h/mnemonic-toolkit/tree/master/docs/architecture).
The separate `mnemonic-gui` utility is a different application. Device and firmware
integration is not described here.

## Repositories and crates

| Repository | Crate (binary) | Owns |
| --- | --- | --- |
| mnemonic-refugium | [`mr-codec`](../../crates/mr-codec) | The card format and wallet mathematics: framing, headers, cards, epochs, seats, identity, descriptor and address rendering, guards, repair; and the application layer (`app`) behind the `api` surface. No CLI dependencies |
| mnemonic-refugium | [`mr-cli`](../../crates/mr-cli) (`mr`) | Argument parsing and ordering, terminal interaction, final stream writes, CLI-only verbs; also a library target (`mr_cli`) that `mr-sitting` reuses |
| mnemonic-refugium | [`mr-sitting`](../../crates/mr-sitting) (`mr-sitting`) | The offline Sitting, Linux only: the plan-driven session that makes a plan's seeds and plates and writes the hand-back, plate checks, the closing check, `root` and `child` (sharing `mr`'s bodies), and writing or erasing the SeedHammer's payloads through picotool |
| [refugium-wallet](https://github.com/bg002h/refugium-wallet/tree/main/crates) | `refugium-node` | The Bitcoin Core client: RPC, credentials, connection checks, jobs |
| refugium-wallet | `refugium-view` | GUI-free view models, state machines, request construction, gates and effectful runners for each screen |
| refugium-wallet | `mr-gui` | The launcher, Slint wiring, worker threads, presentation and platform integration |
| refugium-wallet | `mr-gui-ui` | The Slint-generated UI module, compiled once in its own crate that `mr-gui` links |

`mr-gui` is a binary in refugium-wallet, not a third repository.

## Dependencies

```mermaid
flowchart TD
  CLI["mr-cli (mr)"] --> CODEC["mr-codec"]
  SIT["mr-sitting"] --> CLI
  SIT --> CODEC
  GUI -.->|"starts in a terminal; plan, hand-back and kit payload plan files"| SIT
  SIT -->|"picotool, BOOTSEL"| SH["SeedHammer"]
  GUI["mr-gui"] --> VIEW["refugium-view"]
  GUI --> UI["mr-gui-ui"]
  GUI --> NODE["refugium-node"]
  GUI --> CODEC
  VIEW --> NODE
  VIEW --> CODEC
  CODEC --> FMT["md-codec / mk-codec / ms-codec / miniscript"]
  NODE -->|"loopback JSON-RPC, cookie auth"| CORE["Bitcoin Core"]
```

`mr-gui` does not link `mr-sitting`: it exports the plan, starts `mr-sitting sit` in a
terminal (or shows the command to copy) and reads the files it writes back, through
the readers and writers of `mr_codec::sitting`, so both sides parse one format.

The wallet takes `mr-codec` by git revision, not from a path, so the GUI can lag
`mnemonic-refugium`; a new codec API is unavailable to it until that pin is moved on
purpose. Both workspaces repeat the same rust-miniscript git patch, because a
dependency's patch table does not configure its consumer. `mnemonic-refugium` keeps its
`md-codec` revision equal to [`mnemonic-engrave`](https://github.com/bg002h/mnemonic-engrave/tree/master/crates/me-cli)'s
so one descriptor codec serves an app that links both, but neither repository depends
on `mnemonic-engrave`.

## Main flows

**Card to member wallet.** Framing admits strings and chunks, `header` and `card`
recover exact-bit payloads, shapes, seats and paths, a template is interpreted at an
epoch, and `lower` and `render` produce member descriptors and addresses. Guards add
operational admission checks. Chains and addenda evaluate through the chain module,
so deriving from an isolated card can miss chain context.

**Offline Sitting.** mr-gui exports a plan; `mr-sitting sit`, on an offline computer,
makes the plan's seeds (drawn, grown from a root or brought), has their plates written
or engraved, and writes a hand-back of public keys and fingerprints from which mr-gui
mints the card. A closing check then reads the card back and works out each seat's
key again from the seeds the sitting holds. After the sitting, mr-gui saves a kit
payload plan of the public cards, and `mr-sitting kit-write` writes it to the
SeedHammer; `kit-wipe` and `erase-sealed` overwrite or erase its payloads. The
normative text is [SPEC_mr_sitting.md](../../design/SPEC_mr_sitting.md).

**Identity.** The set id excludes horizon, bundle, seat-letter and own-wallet
metadata; the card digest covers every field. Equal set ids do not prove identical
plates. Filling a seat with a public key is likewise not the same as tying that key to
the intended wallet: seating, seat checks, wallet ties, fingerprints and optional
seed evidence each play a part.

**Repair and verify.** Repair finds checksum-clean strings and then explains the card;
its success is not wallet authentication. Verify compares the requested digest or set
id, ground truth and the supplied seat, key and seed evidence, and may report
qualified results. Keep report text and conditions, not only exit codes. Rules that
limit minting a new card must not reject recovering or exporting an existing one.

**Application API.** The `api` module is the supported surface; `app` holds the policy
it runs and is hidden from documentation. Each call takes a request, an explicit
network and an `Io` implementation, and returns an `Outcome` with a report and either
an exit code and value or a failure. The CLI and GUI are adapters over it, with parity
tests for selected cases. Callers run it on a thread with `par::STACK_BYTES` of stack;
the API does not create that thread. Secret-bearing requests use zeroizing storage,
which is not a complete erasure guarantee. Read `api.rs` on the checkout you will
change for the current calls.

**GUI.** `mr-gui` starts a launcher that supervises a UI child process and falls back
between renderers. Slint callbacks enter Rust controllers; blocking work runs on
worker threads through `worker::mr_call`, which supplies the required stack. View
models decide gates and invalidation; they are GUI-free, not effect-free. The
connected round runs Create (mint through the API), Restore (verify first, then a
Core watch wallet), Balance, Receive and Send. Some screens, such as the dashboard
and older wizard, still use fixtures; check source and the wallet's UI specification,
not a screen's appearance, for what is real.

**Core and state.** `refugium-node` calls Core only inside a job the holder started,
with a one-job lock and centralised reply classification; there is no background
polling. Its method set has no signing, finalization or broadcast, so Send only
builds and saves an unsigned PSBT. Core owns the watch-wallet files. The application
keeps remembered cookie paths, scan records and a few convenience settings (the
local settings, the grid's settings and the last save file's path) under the
platform config directory, and writes user-selected files such as password-sealed
save files of Create and Restore work, kit notes, kit payload plans, the Sitting's
plan and PSBTs. There is no encrypted profile store.

## Invariants

- `mr-codec` has no CLI dependency; application policy lives in it so the CLI and GUI
  cannot drift.
- Printed commands must run as printed; the TRACE rows for them are checked to
  execute what they print.
- Set id differs from digest, seat filled from seat tied, repair from verification.
- A spec change reaches the build through its build-impact notes, the errata and
  TRACE rows; the original implementation plan is frozen.
- Tests and documentation use synthetic inputs, never an operator's wallet material.

## Where to change X

| Change | Primary owner | Follow-through |
| --- | --- | --- |
| Card bits, epochs, seats, identity | `mr-codec` domain modules | Normative spec, TRACE, independent vectors, recovery cases |
| Roles, refuges, timelocks, public-plan analysis | `mr-codec` `kits/` and `plan_analysis/`, spending | Spec, typed API results, GUI consumer pin |
| Shared create, verify, export, address behavior | `mr-codec` `api` and `app` | CLI adapters and parity tests, GUI consumer pin |
| CLI flags and verb wiring | `mr-cli` (`main.rs` and each verb's arguments) | Flag-coverage tests, [toolkit `mr` manual chapter](https://github.com/bg002h/mnemonic-toolkit/tree/master/docs/manual/src/40-cli-reference) and the manual revision pin |
| Printed advice, refusals, kit and handout text | `mr-codec`: `app/` reports, `kits/`, `error`, `handout`, `plates`, the `*_text` modules and the `*.in` pages; `mr-cli` only for flag help and CLI-only verbs | TRACE row and printed-command run, insta snapshots, toolkit `mr` manual chapter and revision pin |
| GUI gates, state and invalidation | `refugium-view` | Scripted-Core and model tests, Slint callbacks |
| RPC, credentials, jobs | `refugium-node` | Failure transitions, transport and regtest tests |
| Layout, interaction, launcher | `mr-gui` | Accessibility, headless UI, platform and screenshot checks |
| Offline Sitting behavior | `mr-sitting`; the sitting files in `mr-codec` `sitting` | [SPEC_mr_sitting.md](../../design/SPEC_mr_sitting.md) and its [TRACE](../../design/TRACE_mr_sitting.md), the wallet's Sitting screens, the toolkit `mr-sitting` manual chapter |
| Device firmware behavior | Future integration owners | Current plans and the verified firmware handoff |

## Specifications and further reading

- Normative: [SPEC_refugium_mr1.md](../../design/SPEC_refugium_mr1.md), with
  [TRACE](../../design/TRACE_mr_v0_1.md) rows (one rule, one test) and
  [errata](../../design/SPEC_ERRATA_mr_v0_1.md).
- API contract: [SPEC_mr_codec_api.md](../../design/SPEC_mr_codec_api.md).
- Offline Sitting: [SPEC_mr_sitting.md](../../design/SPEC_mr_sitting.md) and
  [the kit day](../../design/SPEC_sitting_kit_day.md).
- The wallet's
  [specification](https://github.com/bg002h/refugium-wallet/blob/main/design/SPEC_ui_refugium_wallet.md),
  [framework decisions](https://github.com/bg002h/refugium-wallet/blob/main/design/SPEC_framework_slint.md)
  and [plan](https://github.com/bg002h/refugium-wallet/blob/main/design/IMPLEMENTATION_PLAN_mr_gui_v1.md).
- Process, gates and instruction loading: each repository's `AGENTS.md` and `CLAUDE.md`.

## Keeping this guide useful

Update it when an owner, a dependency edge or an invariant changes, not for commits.
Put undecided questions in [OPEN_QUESTIONS.md](OPEN_QUESTIONS.md). Check links with
`python3 docs/architecture/check.py`; it validates paths, not claims, so review the
diagram and owner table against the manifests when editing them.
